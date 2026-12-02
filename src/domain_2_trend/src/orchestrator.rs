//! Lolth orchestration contracts: plan the DAG from observed worker state.
//!
//! This layer is pure. A future runner supplies fresh snapshots after each
//! worker action and owns subprocess invocation, retries, and atomic file moves.
use crate::kuma::Axis;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueSnapshot {
    pub ready_payloads: usize,
    pub staging_payloads: usize,
    pub precursor_yamls: usize,
    pub pending_observations: usize,
    pub projected_emit_eligible: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub target_ready: usize,
    pub harvest_batch: usize,
    pub emit_limit: usize,
    pub axis: Option<Axis>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    CrawlDepot,
    Harvest { limit: usize },
    KumaStatus,
    KumaProject { axis: Option<Axis> },
    KumaEmit { limit: usize, axis: Option<Axis> },
    HeraldProcessPrecursors,
    ValidateAndPromoteBankedJson,
    PublishViaEnvoy,
}

/// Build the next bounded action batch from a fresh snapshot. Call again after
/// actions mutate state; do not assume one stale snapshot predicts later stages.
pub fn plan_tick(snapshot: &QueueSnapshot, limits: Limits) -> Vec<Action> {
    let mut actions = vec![Action::CrawlDepot];
    if snapshot.ready_payloads < limits.target_ready {
        actions.push(Action::Harvest { limit: limits.harvest_batch });
    }
    actions.push(Action::KumaStatus);
    if snapshot.pending_observations > 0 {
        actions.push(Action::KumaProject { axis: limits.axis });
        actions.push(Action::KumaStatus);
    }
    if snapshot.projected_emit_eligible > 0 {
        actions.push(Action::KumaEmit { limit: limits.emit_limit, axis: limits.axis });
    }
    if snapshot.precursor_yamls > 0 { actions.push(Action::HeraldProcessPrecursors); }
    if snapshot.staging_payloads > 0 { actions.push(Action::ValidateAndPromoteBankedJson); }
    if snapshot.ready_payloads > 0 || snapshot.staging_payloads > 0 { actions.push(Action::PublishViaEnvoy); }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits() -> Limits { Limits { target_ready: 4, harvest_batch: 5, emit_limit: 2, axis: None } }

    #[test]
    fn empty_pipeline_orders_supply_before_projection_and_egress() {
        let snapshot = QueueSnapshot { ready_payloads: 0, staging_payloads: 0, precursor_yamls: 0, pending_observations: 3, projected_emit_eligible: 0 };
        assert_eq!(plan_tick(&snapshot, limits()), vec![
            Action::CrawlDepot,
            Action::Harvest { limit: 5 },
            Action::KumaStatus,
            Action::KumaProject { axis: None },
            Action::KumaStatus,
        ]);
    }

    #[test]
    fn existing_work_is_drained_without_unnecessary_harvest() {
        let snapshot = QueueSnapshot { ready_payloads: 4, staging_payloads: 1, precursor_yamls: 2, pending_observations: 0, projected_emit_eligible: 3 };
        let actions = plan_tick(&snapshot, limits());
        assert!(!actions.iter().any(|a| matches!(a, Action::Harvest { .. })));
        assert!(actions.contains(&Action::KumaEmit { limit: 2, axis: None }));
        assert!(actions.contains(&Action::HeraldProcessPrecursors));
        assert!(actions.contains(&Action::ValidateAndPromoteBankedJson));
        assert_eq!(actions.last(), Some(&Action::PublishViaEnvoy));
    }
}
