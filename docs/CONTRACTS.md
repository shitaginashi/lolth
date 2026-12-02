# Phase 0 runtime contracts

## Canonical harvest database

Phase 0 adopts Sisyphus's implemented `harvester.db` schema as the canonical contract. The file is SQLite at `${DATA_ROOT}/harvester.db`.

### Canonical tables

| Table | Owner | Required purpose |
|---|---|---|
| `sources` | Sisyphus | configured polling source, surface, endpoint, rate limit, backoff, and last status |
| `seeds` | Sisyphus | X/Y/Z seed, lane, query term, dampening, and active state |
| `targets` | Sisyphus | unique source/native-item record and retained text/URL/raw payload |
| `observations` | Sisyphus | each scored/harvest observation, state, engagement, and timestamps |

Canonical state values:

- Source status is operational prose such as `READY`, `INACTIVE_PROVISIONED`, `OK`, `NO_RSS_FEEDS`, or `MISSING_MA_TOKEN`.
- Observation status is `PENDING`, `SCORED`, `REJECTED`, or `DAMPENED`.
- Kuma's register bucket is separate projection state. It is not an observation-status replacement.

### Canonical aliases

The following aliases are compatibility names, not separate DDL tables:

- `t_src` → `sources`
- `t_seed` → `seeds`
- `t_tgt` → `targets`
- `t_obs` → `observations`

Old Kumabridge SQL and `alias_ssot.py` table aliases must map to the canonical names. No migration creates duplicate source tables unless a reproducible one-time backfill is explicitly approved.

## Kuma state contract

Register values remain:

- `0`: pending/unprojected.
- `1–8`: legal emit-eligible Bagua projections.
- `9`: ineffable/failure, never emit-eligible.

Canonical axis values are `X`, `Y`, and `Z`. Kuma `status`, `project`, and `emit` must accept the data-root, out-dir, limit, register, axis, precursor-ID, dry-run, and format rules in `Kuma/kuma.md`.

## Stage artifacts

- `1_<hyphenated-precursor-id>.yml`: YAML.
- Herald intermediate edit/audit files: YAML where specified.
- `3_<precursor-id>_<destination>.json`: JSON presort/banked payload.
- Envoy-ready names use `bs` or `ma` and lowercase hyphenated precursor IDs.

## Runtime paths

The canonical data root is `/home/kuro/data` unless a caller supplies `--data-root` or an equivalent explicit override.

- `/home/kuro/data/harvester.db`
- `/home/kuro/data/taxonomy.db`
- `/home/kuro/data/sidecars/`
- `/home/kuro/data/depot/staging/`
- `/home/kuro/data/depot/ready/`
- `/home/kuro/data/depot/dispatched/`
- `/home/kuro/data/depot/failed/`

## Moirai → Lolth invocation contract

Moirai supplies schedule context; Lolth executes no independent clock. The current Moirai trigger invokes Lolth with `--data-root`, `--target-ready`, `--emit-limit`, optional `--harvest`, and optional `--dry-run`.

The 8-hour schedule grid supplies a cadence decision, not a reason to poll faster:

- baseline: 8 hours
- active/watch: 4 hours
- elevated pressure: 3 hours
- high-pressure minimum: 2 hours

Phase 0 must preserve the existing invocation and exit-code surface until a replacement CLI is separately specified and tested.

## Status of this freeze

This document resolves table naming and separates observation status from Kuma projection register. Actual Bagua/Sancai projection formulas, Kuma projection persistence, Sisyphus/Lolth CLI integration, and live end-to-end behavior remain unimplemented and require Phase 1 fixtures plus operator approval.
