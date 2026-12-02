# Hydra rollout plan

This document tracks the phased replacement of Lolth's legacy three-domain scaffold and migration of Kuma's documented state/projection behavior. A phase is complete only when its exit criteria are tested; a code commit or passing unit test alone does not establish worker integration or live readiness.

## Operating principle

- **Moirai owns schedule and global locking.** Lolth consumes the schedule decision; it must not create a competing poll loop.
- **Lolth owns one bounded tick.** Select one next action from a fresh snapshot, execute it, refresh state, then decide again. Never carry forward pending/projected/queue counts across a mutating worker call.
- **Workers own their domain state.** In particular, Kuma owns database projection, Herald owns content/edit/audit, and Envoy owns external publishing.
- **Iolaus rule:** each phase must leave a tested, reversible boundary. Do not remove the legacy implementation until its replacement has fixture parity and a safe cutover plan.

## Schedule inputs from Moirai

Moirai's `schedule_contract.yml` uses an 8-hour grid. Its harvest posture describes a baseline every 1 interval (8h), watch-ramp checks at 0.5 (4h), elevated pressure at 0.375 (3h), and a high-pressure ceiling of 0.25 (2h; no faster churn). Lolth should receive a `harvest_due` decision for the current tick from Moirai/configuration and enforce a bounded batch; it should not infer cadence from queue depth alone. The publisher hierarchy is `scheduled`, `banked`, `custom`, and `preempt_on_pressure_spike` is a scheduling policy input. Preserve these as inputs/contracts until their exact runtime semantics are implemented and tested.

## Phases and exit gates

### Phase 0 — Contract freeze and safety baseline

- Freeze canonical runtime paths, process names/arguments, artifact schemas, JSON/YAML serialization boundaries, exit codes, and dry-run semantics.
- Resolve Kuma-vs-Lolth harvest DB schema (`t_obs` family versus `harvest_candidates`) and migration/ownership strategy.
- Keep an explicit inventory of legacy code; no destructive cleanup during this phase.

**Exit:** contract fixtures exist for Kuma status/project/emit manifests, Herald outputs, Envoy inputs/receipts, and Moirai invocation. Schema decision is recorded and migration is reproducible on a copy.

### Phase 1 — Kuma domain parity, no live I/O

- Implement Kuma register status (0 pending, 1–8 Bagua, 9 ineffable/failure), axis counts, projection decision interface, emit selection/limits, ID validation, and stable manifests.
- Port actual Bagua/Sancai formulas only from authoritative existing source/fixtures; do not invent missing scoring semantics.
- Build pure tests and isolated SQLite/YAML fixture tests, including no-match, bad schema, lock timeout, malformed IDs, dry-run, and failure-to-9.

**Exit:** fixture outputs match the agreed Kuma contract; DB updates are transactional and dry-run makes no DB/filesystem mutation.

### Phase 2 — Lolth bounded decision loop

- Use `next_action` from the current state snapshot and progress; execute at most one action then refresh affected state.
- Apply Moirai-provided `harvest_due`, batch limits, and tick limits. Record action events and stable run IDs.
- Define retry/idempotency and crash-recovery behavior for every mutating action.

**Exit:** deterministic simulated ticks cover empty supply, harvest, pending projection, precursor emission, Herald rejection, promotion, publisher skip, and worker failure without real external effects.

### Phase 3 — Artifact lifecycle and worker adapters

- Implement Sisyphus, Kuma, Herald, and Envoy adapters with argument-vector subprocess invocation (no shell interpolation), timeouts, exit-code mapping, and stdout manifest parsing.
- Persist Stage 1 and Herald intermediate YAML as YAML. Keep JSON only for presort where contracted and Stage 3 banked egress payloads.
- Validate hashes/schema before atomic promotion into `depot/ready`; quarantine invalid artifacts without losing audit context.
- Define when precursors are marked consumed, archived, or retained; do not delete based merely on dispatch.

**Exit:** adapter contract tests and filesystem fault-injection tests pass on a disposable data root; retries do not duplicate posts or consume inputs incorrectly.

### Phase 4 — Controlled dry-run rehearsal

- Exercise the complete path with fixtures and fake workers, then with actual local workers in dry-run mode.
- Verify no publish network writes, no unexpected DB mutation, no credential exposure, and correct manifest/receipt reconciliation.
- Review exact ready payloads and intended destinations manually.

**Exit:** clean, repeatable dry-run with a recorded artifact inventory and approved capped scope for a later live check.

### Phase 5 — Bounded live canary

- Only after explicit operator approval, publish a single reviewed canary under Envoy's cadence and daily-cap controls.
- Verify remote receipt and local ledger, reconcile artifacts, then pause and inspect telemetry before increasing volume.

**Exit:** canary is reconciled end-to-end. This is not implied by dry-run success.

## Current checkpoint

The repo currently has pure register and manifest contracts plus a single-action planning function. They are scaffolding, not Kuma parity or a working Lolth runner. The next engineering phase is **Phase 0 contract freeze**, especially deciding the canonical DB schema and locating authoritative Bagua/Sancai scoring rules. The planner now yields one action at a time; it requires a runner to refresh snapshots and progress after every action.

No live or complete end-to-end run has been verified. Do not describe the system as ready for one until the gates above are met.
