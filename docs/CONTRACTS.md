# Phase 0 runtime contracts

## Authority and ownership

**Lolth is the actor and owns the pipeline schedule, client registry, and bounded DAG.** Moirai may provide a timer/wakeup mechanism, but its schedule file is reference input, not a second scheduling authority. Sisyphus is an invoked harvest executor. **Kuma is passive/receptive:** it accepts explicit `status`, `project`, and `emit` requests and does not poll, schedule itself, register clients, or autonomously trigger work.

Lolth owns the canonical client/source registry. It reconciles configured clients and passes the eligible client set to Sisyphus when a scheduled harvest action is due. It does not duplicate Kuma's projection logic or write Kuma-owned state except by issuing Kuma requests. Any legacy client-registration path in Kuma is to be removed during the migration; no active Kuma client-registration implementation has been found in the inspected code.

## Canonical harvest database

Phase 0 adopts Sisyphus's implemented `harvester.db` schema as the canonical contract. The file is SQLite at `${DATA_ROOT}/harvester.db`.

| Table | Current schema owner | Purpose |
|---|---|---|
| `sources` | Sisyphus implementation; registry ownership migrates to Lolth | Source/client identity, surface, endpoint, rate limit, backoff, and last status |
| `seeds` | Sisyphus implementation; registry ownership migrates to Lolth | X/Y/Z seed, lane, query term, dampening, and active state |
| `targets` | Sisyphus | Unique source/native-item record and retained text/URL/raw payload |
| `observations` | Sisyphus creates; Kuma projects on request | Observation status, engagement, projection register, axis, and timestamps |

Canonical Sisyphus observation status values are `PENDING`, `SCORED`, `REJECTED`, and `DAMPENED`. Kuma's projection register is a separate field/state, never a substitute for observation status. The exact column migration for that register is a Phase 1 task and must be applied transactionally with backup/fixture coverage.

Compatibility aliases from the older Kuma bridge (`t_src`, `t_seed`, `t_tgt`, `t_obs`) refer to the canonical `sources`, `seeds`, `targets`, and `observations` tables. They are not separate DDL tables and must not be recreated as duplicate sources of truth.

## Lolth-owned schedule

The 8-hour grid in Moirai's `schedule_contract.yml` is retained as a useful reference for Lolth's schedule policy:

- baseline: 8 hours
- active/watch: 4 hours
- elevated pressure: 3 hours
- high-pressure floor: 2 hours; never schedule more frequently

The pure Lolth policy currently models these intervals. A timer may wake Lolth, but Lolth calculates whether a harvest is due from its schedule state and last-run timestamp. Low queue depth alone does not bypass cadence. Publisher hierarchy/pressure semantics remain inputs to define; do not infer unspecified behavior.

## Kuma state contract

- `0`: pending/unprojected.
- `1–8`: legal Bagua projections and the only valid emit register filters.
- `9`: ineffable/failure; status-visible but never emit-eligible.
- Axes: `X`, `Y`, and `Z`.

Kuma performs these requested domain operations only: read-only `status`, requested `project`, and requested `emit`. It does not own client registration or scheduling. The normative flags/manifests are in the Kuma contract; implementation has not yet been migrated.

## Stage artifacts and runtime paths

- `1_<hyphenated-precursor-id>.yml`: YAML.
- Herald intermediate edit/audit files: YAML where specified.
- `3_<precursor-id>_<destination>.json`: JSON for contracted presort/banked payloads.
- Envoy-ready names use lowercase `bs` or `ma` and lowercase hyphenated precursor IDs.
- Default data root: `/home/kuro/data`, overridable by `--data-root`.
- Databases: `harvester.db`, `taxonomy.db`; sidecars in `sidecars/`; queues under `depot/{staging,ready,dispatched,failed}/`.

## Status

The schema family and ownership boundaries are frozen; the register column/schema migration, Lolth client-registry implementation, schedule persistence, Kuma passive adapter, scoring policy, and worker execution remain incomplete. No live or complete end-to-end run has been verified.
