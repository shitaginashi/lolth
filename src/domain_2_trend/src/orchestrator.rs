//! Lolth-owned scheduling and orchestration decisions from fresh observations.
//!
//! `next_action` returns at most one action. Execute it, record the result, refresh
//! changed state, then ask again. Kuma receives explicit requests; it does not own
//! cadence, client registration, polling, or autonomous execution.
use crate::kuma::Axis;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarvestCadence {
    Baseline,
    ActiveWatch,
    ElevatedPressure,
    HighPressure,
}

impl HarvestCadence {
    pub const fn interval_hours(self) -> f64 {
        match self {
            Self::Baseline => 8.0,
            Self::ActiveWatch => 4.0,
            Self::ElevatedPressure => 3.0,
            Self::HighPressure => 2.0,
        }
    }
}

/// Lolth decides whether harvesting is due. Moirai may wake the process, but is
/// not the source of scheduling policy. Clamp elapsed time at zero so clock skew
/// cannot make a harvest due early.
pub fn harvest_due(cadence: HarvestCadence, elapsed_hours: f64) -> bool {
    elapsed_hours.is_finite() && elapsed_hours.max(0.0) >= cadence.interval_hours()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueSnapshot {
    pub ready_payloads: usize,
    pub staging_payloads: usize,
    pub precursor_yamls: usize,
    pub pending_observations: usize,
    pub projected_emit_eligible: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub target_ready: usize,
    pub harvest_batch: usize,
    pub emit_limit: usize,
    pub axis: Option<Axis>,
    pub harvest_cadence: HarvestCadence,
    pub elapsed_since_harvest_hours: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickProgress {
    pub depot_crawled: bool,
    pub clients_reconciled: bool,
    pub harvest_attempted: bool,
    pub kuma_status_fresh: bool,
    pub projection_attempted: bool,
    pub emit_attempted: bool,
    pub herald_attempted: bool,
    pub promotion_attempted: bool,
    pub publish_attempted: bool,
}

impl Default for TickProgress {
    fn default() -> Self {
        Self {
            depot_crawled: false,
            clients_reconciled: false,
            harvest_attempted: false,
            kuma_status_fresh: false,
            projection_attempted: false,
            emit_attempted: false,
            herald_attempted: false,
            promotion_attempted: false,
            publish_attempted: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    CrawlDepot,
    ReconcileLolthClientRegistry,
    Harvest { limit: usize },
    KumaStatus,
    KumaProject { axis: Option<Axis> },
    KumaEmit { limit: usize, axis: Option<Axis> },
    HeraldProcessPrecursors,
    ValidateAndPromoteBankedJson,
    PublishViaEnvoy,
}

/// Pick one bounded action. Client registration/reconciliation is Lolth-owned;
/// Sisyphus receives the configured client set for harvesting. Kuma is invoked
/// only for requested status, project, and emit operations.
pub fn next_action(snapshot: &QueueSnapshot, limits: Limits, progress: &TickProgress) -> Option<Action> {
    if !progress.depot_crawled { return Some(Action::CrawlDepot); }
    if !progress.clients_reconciled { return Some(Action::ReconcileLolthClientRegistry); }
    if harvest_due(limits.harvest_cadence, limits.elapsed_since_harvest_hours)
        && !progress.harvest_attempted
        && snapshot.ready_payloads < limits.target_ready
    {
        return Some(Action::Harvest { limit: limits.harvest_batch });
    }
    if !progress.kuma_status_fresh { return Some(Action::KumaStatus); }
    if snapshot.pending_observations > 0 && !progress.projection_attempted {
        return Some(Action::KumaProject { axis: limits.axis });
    }
    if snapshot.projected_emit_eligible > 0 && !progress.emit_attempted {
        return Some(Action::KumaEmit { limit: limits.emit_limit, axis: limits.axis });
    }
    if snapshot.precursor_yamls > 0 && !progress.herald_attempted {
        return Some(Action::HeraldProcessPrecursors);
    }
    if snapshot.staging_payloads > 0 && !progress.promotion_attempted {
        return Some(Action::ValidateAndPromoteBankedJson);
    }
    if snapshot.ready_payloads > 0 && !progress.publish_attempted {
        return Some(Action::PublishViaEnvoy);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(cadence: HarvestCadence, elapsed: f64) -> Limits {
        Limits { target_ready: 4, harvest_batch: 5, emit_limit: 2, axis: None, harvest_cadence: cadence, elapsed_since_harvest_hours: elapsed }
    }
    fn empty_snapshot() -> QueueSnapshot {
        QueueSnapshot { ready_payloads: 0, staging_payloads: 0, precursor_yamls: 0, pending_observations: 3, projected_emit_eligible: 0 }
    }
    fn after_registry() -> TickProgress {
        TickProgress { depot_crawled: true, clients_reconciled: true, ..TickProgress::default() }
    }

    #[test]
    fn cadence_intervals_match_schedule_contract_and_never_churn_below_two_hours() {
        for (cadence, expected) in [(HarvestCadence::Baseline, 8.0), (HarvestCadence::ActiveWatch, 4.0), (HarvestCadence::ElevatedPressure, 3.0), (HarvestCadence::HighPressure, 2.0)] {
            assert_eq!(cadence.interval_hours(), expected);
            assert!(!harvest_due(cadence, expected - 0.01));
            assert!(harvest_due(cadence, expected));
        }
        assert!(!harvest_due(HarvestCadence::HighPressure, f64::NAN));
        assert!(!harvest_due(HarvestCadence::HighPressure, -1.0));
    }

    #[test]
    fn registry_is_reconciled_before_scheduled_harvest_or_worker_requests() {
        let snapshot = empty_snapshot();
        let progress = TickProgress { depot_crawled: true, ..TickProgress::default() };
        assert_eq!(next_action(&snapshot, limits(HarvestCadence::Baseline, 9.0), &progress), Some(Action::ReconcileLolthClientRegistry));
        let progress = TickProgress { clients_reconciled: true, ..progress };
        assert_eq!(next_action(&snapshot, limits(HarvestCadence::Baseline, 9.0), &progress), Some(Action::Harvest { limit: 5 }));
    }

    #[test]
    fn projection_requires_fresh_status_and_forces_refresh_before_emit() {
        let snapshot = empty_snapshot();
        let mut progress = TickProgress { depot_crawled: true, clients_reconciled: true, harvest_attempted: true, ..TickProgress::default() };
        assert_eq!(next_action(&snapshot, limits(HarvestCadence::Baseline, 0.0), &progress), Some(Action::KumaStatus));
        progress.kuma_status_fresh = true;
        assert_eq!(next_action(&snapshot, limits(HarvestCadence::Baseline, 0.0), &progress), Some(Action::KumaProject { axis: None }));
        progress.projection_attempted = true;
        progress.kuma_status_fresh = false;
        assert_eq!(next_action(&snapshot, limits(HarvestCadence::Baseline, 0.0), &progress), Some(Action::KumaStatus));
        progress.kuma_status_fresh = true;
        let refreshed = QueueSnapshot { projected_emit_eligible: 2, pending_observations: 0, ..snapshot };
        assert_eq!(next_action(&refreshed, limits(HarvestCadence::Baseline, 0.0), &progress), Some(Action::KumaEmit { limit: 2, axis: None }));
    }

    #[test]
    fn harvest_is_not_due_just_because_ready_queue_is_low() {
        let snapshot = empty_snapshot();
        let progress = TickProgress { depot_crawled: true, clients_reconciled: true, ..TickProgress::default() };
        assert_eq!(next_action(&snapshot, limits(HarvestCadence::Baseline, 1.0), &progress), Some(Action::KumaStatus));
    }

    #[test]
    fn downstream_steps_are_ordered_and_bounded_once_per_tick() {
        let snapshot = QueueSnapshot { ready_payloads: 1, staging_payloads: 1, precursor_yamls: 1, pending_observations: 0, projected_emit_eligible: 0 };
        let progress = TickProgress { depot_crawled: true, clients_reconciled: true, harvest_attempted: true, kuma_status_fresh: true, ..TickProgress::default() };
        assert_eq!(next_action(&snapshot, limits(HarvestCadence::Baseline, 0.0), &progress), Some(Action::HeraldProcessPrecursors));
        let progress = TickProgress { herald_attempted: true, ..progress };
        assert_eq!(next_action(&snapshot, limits(HarvestCadence::Baseline, 0.0), &progress), Some(Action::ValidateAndPromoteBankedJson));
        let progress = TickProgress { promotion_attempted: true, ..progress };
        assert_eq!(next_action(&snapshot, limits(HarvestCadence::Baseline, 0.0), &progress), Some(Action::PublishViaEnvoy));
        let progress = TickProgress { publish_attempted: true, ..progress };
        assert_eq!(next_action(&snapshot, limits(HarvestCadence::Baseline, 0.0), &progress), None);
    }
}
