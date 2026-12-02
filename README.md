# Lolth — Pipeline Actor and Schedule Owner

Lolth is the active pipeline actor. It owns client/source registration, schedule/cadence decisions, bounded DAG planning, pipeline-state crawling, and worker dispatch. **Moirai may provide a timer or process wakeup; Lolth decides what work is due and what to do next.**

> **Not end-to-end ready.** No live post or complete end-to-end run has been verified. This is the current target architecture and implementation-status map, not a readiness claim.

## Ownership map

```text
Timer / host wake (optional Moirai)
  └─ Lolth (registry + schedule + crawl + bounded DAG)
       ├─ Sisyphus (invoked harvesting client)
       ├─ Kuma (passive/receptive state & projection domain: status/project/emit)
       ├─ Herald (precursor YAML → edit → audit → bank JSON)
       └─ publish action → Envoy (external egress)
```

- **Lolth acts.** It owns the client registry and schedule. It crawls state, chooses one bounded action, invokes the relevant worker, refreshes state, and replans.
- **Sisyphus executes harvest requests** using the client set Lolth provides. It owns harvest mechanics, not pipeline scheduling.
- **Kuma is Lolth's web:** passive/receptive, invoked only for explicit `status`, `project`, or `emit` requests. It owns Bagua projection behavior and its requested state writes. It does not register clients, poll sources, schedule work, or run autonomously.
- **Herald** hydrates YAML precursors, edits, audits with `sancheck`/`prune`, and banks JSON payloads.
- **Envoy** owns external publishing, cadence/quotas, telemetry, receipts, and quarantine. Lolth names the DAG stage `publish` and delegates it to Envoy.

## Schedule policy

Lolth's schedule uses Moirai's `schedule_contract.yml` as a reference: baseline 8h; active/watch 4h; elevated pressure 3h; high-pressure minimum 2h. The pure cadence intervals are modeled in the Lolth planner; the production scheduler, durable last-run state, and rules for selecting a pressure class are not implemented. Queue depth alone does not override cadence. The host timer may wake Lolth but is not a second schedule authority.

## Kuma's ten register buckets

- `0`: pending/unprojected.
- `1–8`: legal Bagua projections and the only valid emit register filters (`1 = KUN`, `8 = QIAN`).
- `9`: ineffable/failure, visible in status but never eligible for emit.

Kuma accepts requests; Lolth owns when to request them. Kuma's current source implementation is legacy heuristic scaffolding, not verified 10-bucket projection parity.

## Serialization and queues

- `1_<hyphenated-precursor-id>.yml` and specified intermediate `.yml` artifacts are YAML.
- Presort JSON and `3_<precursor-id>_<destination>.json` banked payloads remain JSON.
- `depot/staging` is not publish-ready. Validate and atomically promote only passing banked JSON into `depot/ready`.
- Envoy's current destination names are lowercase `bs` and `ma`; precursor IDs are lowercase, hyphenated, no underscores.

## Current implementation and next gate

Phase 0 contracts adopt Sisyphus's `harvester.db` (`sources`, `seeds`, `targets`, `observations`) and explicitly separate Sisyphus observation status from Kuma's projection register. Old Kuma `t_*` table names are aliases, not separate DB tables.

Present in Lolth: pure register/manifest types and single-action planner with 8/4/3/2-hour cadence intervals. Still absent: actual Bagua/Sancai scoring, projection-register schema migration, Kuma's passive DB adapter/CLI, Lolth's persisted client registry and scheduler, worker adapters, and end-to-end tests. Legacy trend/compiler scaffolds remain non-production.

See [`docs/CONTRACTS.md`](docs/CONTRACTS.md) for frozen interfaces and [`docs/ROLL_OUT.md`](docs/ROLL_OUT.md) for Hydra phase gates. No live or complete end-to-end run has been verified.
