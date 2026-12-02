# Hydra rollout plan

Phased replacement of Lolth's legacy architecture and migration of Kuma's domain logic. A phase closes only when its exit criteria are tested; a code commit alone does not establish worker integration or live readiness.

## Authority and roles

- **Lolth is the actor:** owns client registration, schedule/cadence decisions, bounded DAG, state crawl, and worker dispatch.
- **Moirai may wake Lolth:** timer/hosting mechanism only; its `schedule_contract.yml` is reference input for Lolth's schedule policy, not the schedule authority.
- **Sisyphus:** invoked harvest executor; receives eligible client/source configuration from Lolth.
- **Kuma is Lolth's web:** passive/receptive domain service. It runs only when Lolth explicitly requests `status`, `project`, or `emit`. It owns projection semantics/state mutation, but no client registration, polling, cadence, or autonomous trigger.
- **Herald:** precursor hydration, edit, audit, and Stage 3 JSON banking.
- **Envoy:** external publishing, cadence/quota enforcement, telemetry, receipts, and failure quarantine; Lolth's DAG action is named `publish`.

Iolaus rule: each phase leaves a tested, reversible boundary. Retain legacy code until replacement parity and a safe cutover plan are proven.

## Schedule reference

Lolth uses the schedule intervals described by Moirai's `schedule_contract.yml`: baseline 8h, active/watch 4h, elevated pressure 3h, and a hard minimum interval of 2h. Implemented pure policy maps these cadence classes to elapsed-time checks. The conditions that choose a pressure class and publisher preemption/hierarchy rules must be frozen before those behaviors are activated. Queue depth alone must not trigger extra harvesting.

## Phases and exit gates

### Phase 0 — Contract freeze and safety baseline (closed with known follow-ups)

- Canonical DB family is Sisyphus's `harvester.db`: `sources`, `seeds`, `targets`, `observations`.
- Kuma's legacy `t_*` names are aliases only, not duplicate tables.
- Separate observation status from Kuma's register state (0 pending, 1–8 Bagua, 9 ineffable/failure).
- Lolth owns client registry and schedule; Kuma is passive/receptive.

**Known follow-ups:** schema migration for the projection register and an approved DB backup/rollback strategy remain required before mutating any operational database.

### Phase 1 — Kuma domain parity, no live I/O (next)

- Remove client registration, autonomous polling/scheduling, and unrelated orchestration from Kuma. Preserve only requested `status`, `project`, and `emit` domain behavior.
- Port actual Bagua/Sancai formulas only from authoritative source/fixtures; do not invent missing scoring semantics.
- Implement the register-state persistence adapter against canonical `observations` and `taxonomy.db` with transactions.
- Test all registers, axis filters, limits, ID validation, empty result, schema mismatch, lock contention, dry-run no-mutation, and failure-to-9.

**Exit:** fixture outputs match the Kuma CLI contract; projection and emit are repeatable/idempotent; dry-run leaves DB and filesystem unchanged.

### Phase 2 — Lolth registry and bounded scheduler

- Implement Lolth-owned client/source registry and schedule state; migrations are reversible and never run implicitly against production data.
- Derive harvest due from Lolth's selected cadence and last-run time (8/4/3/2-hour intervals); timer wakeups do not themselves authorize harvest.
- Use one-action-at-a-time planning; execute one action, refresh affected snapshots, and replan.
- Pass selected client configuration to Sisyphus. Kuma receives only explicit operation requests.
- Define stable run IDs, bounded batches, idempotency, retries, and crash recovery.

**Exit:** deterministic simulated ticks cover schedules, registration changes, harvest, projection, emit, Herald rejection, promotion, publisher skip, and failures with no real external effects.

### Phase 3 — Adapters and artifact lifecycle

- Implement subprocess adapters using argument vectors, bounded timeouts, structured stdout manifests, and exit-code mapping.
- Keep precursor/edit/state `.yml` serialized as YAML. Use JSON for presort and Stage 3 banked egress payloads only where contracted.
- Verify hashes/schema and audit result before atomic promotion into `depot/ready`.
- Preserve inputs until explicit consumed/archive policy; quarantine with audit context.

**Exit:** adapter and filesystem fault-injection tests pass on disposable data roots; retries do not duplicate or lose work.

### Phase 4 — Controlled dry-run rehearsal

- Run fixtures/fake workers first, then actual local workers in dry-run mode.
- Verify no network writes, unexpected DB mutations, credential exposure, or manifest/receipt mismatch.
- Review exact ready payloads and destinations.

**Exit:** repeatable, isolated, no-network rehearsal and approved capped scope for a later live canary.

### Phase 5 — Bounded live canary

Only with explicit operator approval: publish one reviewed canary under Envoy controls, reconcile remote receipt/local ledger, pause, inspect telemetry.

**Exit:** reconciled canary; dry-run success alone never implies this gate.

## Current checkpoint

Pure register contracts, one-action planning, and cadence interval checks exist. They do not constitute a working scheduler, client registry, Kuma service, DB migration, or worker integration. Phase 1 is blocked on authoritative Bagua/Sancai scoring rules and an explicit schema migration plan.

No live post or complete end-to-end run has been verified.
