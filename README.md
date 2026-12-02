# Lolth — Pipeline Orchestrator and State Crawler

Lolth is the bounded DAG coordinator for the DS0P pipeline. **Moirai owns the clock, cadence, and global run lock; Lolth owns the work within one tick.** Lolth observes pipeline state, applies backpressure, orders domain workers, validates artifact contracts, and controls safe queue transitions. Worker-owned database and content logic stays in its worker domain.

> **Status: not end-to-end ready.** No live post or complete end-to-end run has been verified. This is the intended architecture and contract map, not a claim that the runner or worker integrations are complete. Significant implementation and controlled testing remain before an end-to-end attempt.

## Pipeline boundaries

```text
Moirai (schedule / lock / wake)
  └─ Lolth (crawl state / backpressure / DAG / artifact lifecycle)
       ├─ Sisyphus (harvest)
       ├─ Kuma (status / project / emit; state and Bagua projection)
       ├─ Herald (precursor YAML → edit → audit → banked JSON)
       └─ publish stage → Envoy (external egress / receipts)
```

- **Moirai** schedules and wakes Lolth for a bounded tick.
- **Lolth** makes orchestration decisions and manages pipeline artifact flow. It must not duplicate Kuma's database logic or perform network publishing itself.
- **Sisyphus** owns harvesting.
- **Kuma** owns read/write state and projection: it reads the harvest/taxonomy databases and required sidecars, projects observations, and emits Stage 1 precursor YAML.
- **Herald** owns precursor hydration, content edits, `sancheck`/`prune` audits, and Stage 3 JSON banking.
- **Envoy** owns external publishing, cadence and quotas, telemetry, receipts, and failed-payload quarantine. Lolth calls this final DAG step `publish` and delegates it to Envoy.

## Tick planning and worker order

Lolth's conceptual bounded tick:

1. Crawl depot queues and manifests.
2. If ready supply is below target, order a bounded Sisyphus harvest.
3. Query Kuma `status`; if register-0 pending work exists, invoke `project`, then refresh status.
4. If projected, emit-eligible observations exist, invoke Kuma `emit` with a bounded limit and optional axis/register filters.
5. Dispatch emitted Stage 1 precursor YAML to Herald. Herald hydrates YAML, edits, audits, and banks JSON.
6. Validate banked JSON and audit result, then atomically promote passing `3_<precursor-id>_<destination>.json` files from staging to `depot/ready`.
7. Run the internal `publish` stage by invoking Envoy; interpret its exit code and receipts.
8. Preserve source/precursor artifacts until an explicit consumed/retention policy permits cleanup.

This order is demand-driven. A fresh snapshot is required after each worker that changes state; a plan made from stale queue counts must not be treated as an execution guarantee. Dry-run must not mutate DB state, move/delete artifacts, or publish.

The pure planning contract currently lives in `src/domain_2_trend/src/orchestrator.rs`. It plans actions from supplied snapshots but does not yet execute subprocesses, implement retries, or perform file transitions.

## Kuma state/projection contract

Kuma's ten buckets are numbered **0–9**:

- `0`: pending / not projected.
- `1–8`: the eight legal Bagua registers (`1 = KUN`, `8 = QIAN`). These are the only legal values for an emit `--register` filter.
- `9`: ineffable or failed projection. It is a status bucket, not emit-eligible.

The migrated pure contract in `src/domain_2_trend/src/kuma.rs` defines these states, status counts by register and Sancai axis (`X`, `Y`, `Z`), a projection-policy boundary, and emit eligibility. It does **not** invent the still-unspecified scoring formulas or database schema.

The worker CLI contract remains:

- `kuma status`: read-only counts by register and axis.
- `kuma project`: process register-0 pending observations, assign 1–8 or 9, and update state.
- `kuma emit`: write `1_<hyphenated-precursor-id>.yml` files and mark source observations emitted.

See the [Kuma CLI contract](https://github.com/shitaginashi/kuma/blob/main/kuma.md) for arguments, limits, sidecar requirements, structured manifests, and exit codes. Lolth must parse the manifest, not log messages. The actual Kuma CLI and its DB adapter have not yet been migrated or verified here.

## Serialization and artifact rules

- `1_<precursor-id>.yml`: Stage 1 precursor, serialized as YAML.
- Herald edit/state `.yml` files remain YAML.
- `3_<precursor-id>_<destination>.json`: Stage 3 banked egress payload, serialized as JSON. Presort may also use JSON where its own contract requires it.
- Current Envoy filename contract accepts lowercase `bs` or `ma`; precursor IDs are lowercase letters/digits joined by hyphens, with no underscores.
- The Kuma `--out-dir` default is `depot/staging`; only validated and audited Stage 3 payloads enter `depot/ready`.
- Promotion must be an atomic same-filesystem move. Record hashes and failure reasons; do not remove precursor inputs just because a worker was invoked.

## Migration status and roadblocks

Both roadblocks are active; neither should be hidden by calling a scaffold “integrated.”

### Kuma → Lolth

- **Migrated as pure contracts:** register 0–9 model, legal 1–8 emit filter, register/axis status counting, injected projection-policy seam, emit eligibility, and Kuma manifest data types.
- **Not migrated:** actual Bagua/Sancai decision formulas, database schema/transactions, sidecar loading, `status/project/emit` executable, YAML artifact materialization, and structured manifest I/O. The current Kuma Rust/Python implementation is an older heuristic scaffold, not the documented behavior.
- **Schema blocker:** Kuma's bridge refers to `t_obs`, `t_tgt`, `t_src`, and `t_seed`; Lolth's checked-in harvest schema defines `harvest_candidates`. These are not interchangeable. The owning schema/adapter contract must be migrated rather than guessed.

### Lolth legacy architecture → orchestrator

- **Reworked at the contract/core level:** Lolth is defined as coordinator, not as the old three-domain “harvest/trend/publish engine.” Pure planning and Kuma state contracts now live separately from I/O.
- **Not migrated:** deployable Lolth CLI, worker process adapters, fresh-state orchestration loop, robust retry/idempotency and recovery, Herald integration, secure Envoy handoff, atomic queue promotion, telemetry reconciliation, and end-to-end tests.
- Existing `src/domain_3_publish/` code is a legacy payload compiler scaffold; it is not the canonical Herald or Envoy worker.

## Readiness gates before an end-to-end attempt

1. Agree and implement the canonical harvest/taxonomy DB schemas and migration path.
2. Port Kuma's actual projection policy and transaction semantics; test all ten states, axis filters, limits, dry-run, malformed IDs, and failure-to-9 behavior.
3. Implement and test deterministic Kuma CLI manifests and exit-code handling.
4. Implement Lolth's refresh-after-each-stage runner, bounded retries, idempotency, and crash recovery.
5. Verify Herald's YAML → edit → audit → JSON contract and Envoy's ready-queue/receipt contract with fixtures.
6. Exercise queue promotion, failure quarantine, and dry-run on an isolated data root.
7. Complete a full no-network dry-run rehearsal and explicitly review its planned actions before any approved, bounded live test.

## Local checks

```bash
cargo test --manifest-path src/domain_2_trend/Cargo.toml
python -m unittest discover -s tests -v
python -m py_compile src/domain_3_publish/publish_compiler.py
sqlite3 :memory: < schemas/taxonomy_master.sql
```

The Rust tests cover only pure contracts/planning; these checks do not prove DB compatibility, worker integration, end-to-end behavior, or live-publishing readiness.
