//! Lolth orchestration decisions from fresh observations.
//!
//! `next_action` returns at most one action. The runner must execute it, record
//! the outcome, refresh the relevant state, and call again. This avoids planning
//! project/emit/publish work from queue counts that a prior stage may invalidate.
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
    /// Supplied by Moirai's schedule policy; Lolth does not implement a second clock.
    pub harvest_due: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TickProgress {
    pub depot_crawled: bool,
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
    Harvest { limit: usize },
    KumaStatus,
    KumaProject { axis: Option<Axis> },
    KumaEmit { limit: usize, axis: Option<Axis> },
    HeraldProcessPrecursors,
    ValidateAndPromoteBankedJson,
    PublishViaEnvoy,
}

/// Pick one bounded action. After completion, update progress, refresh affected
/// state, then call again. Failed workers should be handled by the runner's error
/// policy rather than silently marking the stage complete.
pub fn next_action(snapshot: &QueueSnapshot, limits: Limits, progress: &TickProgress) -> Option<Action> {
    if !progress.depot_crawled { return Some(Action::CrawlDepot); }
    if limits.harvest_due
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

    fn limits(harvest_due: bool) -> Limits {
        Limits { target_ready: 4, harvest_batch: 5, emit_limit: 2, axis: None, harvest_due }
    }
    fn empty_snapshot() -> QueueSnapshot {
        QueueSnapshot { ready_payloads: 0, staging_payloads: 0, precursor_yamls: 0, pending_observations: 3, projected_emit_eligible: 0 }
    }

    #[test]
    fn crawl_and_scheduled_harvest_are_separate_bounded_actions() {
        let snapshot = empty_snapshot();
        let mut progress = TickProgress::default();
        assert_eq!(next_action(&snapshot, limits(true), &progress), Some(Action::CrawlDepot));
        progress.depot_crawled = true;
        assert_eq!(next_action(&snapshot, limits(true), &progress), Some(Action::Harvest { limit: 5 }));
        progress.harvest_attempted = true;
        assert_eq!(next_action(&snapshot, limits(true), &progress), Some(Action::KumaStatus));
    }

    #[test]
    fn projection_requires_fresh_status_and_forces_refresh_before_emit() {
        let snapshot = empty_snapshot();
        let mut progress = TickProgress { depot_crawled: true, harvest_attempted: true, ..TickProgress::default() };
        assert_eq!(next_action(&snapshot, limits(false), &progress), Some(Action::KumaStatus));
        progress.kuma_status_fresh = true;
        assert_eq!(next_action(&snapshot, limits(false), &progress), Some(Action::KumaProject { axis: None }));
        progress.projection_attempted = true;
        progress.kuma_status_fresh = false;
        assert_eq!(next_action(&snapshot, limits(false), &progress), Some(Action::KumaStatus));
        progress.kuma_status_fresh = true;
        let refreshed = QueueSnapshot { projected_emit_eligible: 2, pending_observations: 0, ..snapshot };
        assert_eq!(next_action(&refreshed, limits(false), &progress), Some(Action::KumaEmit { limit: 2, axis: None }));
    }

    #[test]
    fn harvest_is_never_due_just_because_ready_queue_is_low() {
        let snapshot = empty_snapshot();
        let progress = TickProgress { depot_crawled: true, ..TickProgress::default() };
        assert_eq!(next_action(&snapshot, limits(false), &progress), Some(Action::KumaStatus));
    }

    #[test]
    fn downstream_steps_are_ordered_and_bounded_once_per_tick() {
        let snapshot = QueueSnapshot { ready_payloads: 1, staging_payloads: 1, precursor_yamls: 1, pending_observations: 0, projected_emit_eligible: 0 };
        let progress = TickProgress { depot_crawled: true, harvest_attempted: true, kuma_status_fresh: true, ..TickProgress::default() };
        assert_eq!(next_action(&snapshot, limits(false), &progress), Some(Action::HeraldProcessPrecursors));
        let progress = TickProgress { herald_attempted: true, ..progress };
        assert_eq!(next_action(&snapshot, limits(false), &progress), Some(Action::ValidateAndPromoteBankedJson));
        let progress = TickProgress { promotion_attempted: true, ..progress };
        assert_eq!(next_action(&snapshot, limits(false), &progress), Some(Action::PublishViaEnvoy));
        let progress = TickProgress { publish_attempted: true, ..progress };
        assert_eq!(next_action(&snapshot, limits(false), &progress), None);
    }
}
