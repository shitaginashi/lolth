# Lolth — Pipeline Orchestrator and State Crawler

Lolth is the bounded, deterministic DAG coordinator for the DS0P pipeline. **Moirai owns the clock and wake cadence; Lolth owns what happens during a tick.** Lolth crawls the depot and worker manifests, applies backpressure, invokes the stage owners in order, and moves validated artifacts between queue states.

This README describes the **target contracts and current implementation status separately**. The pipeline has not completed a live run or an end-to-end run. Significant integration and verification work remains before an end-to-end attempt; the fact that a stage is described here does not mean it is implemented or production-ready.

## System boundary

```text
Moirai (schedule, lock, wake)
  └─ Lolth (crawl state, backpressure, DAG, artifact lifecycle)
       ├─ Sisyphus (harvest observations)
       ├─ Kuma (status / project / emit; DB and precursor state)
       ├─ Herald (precursor YAML → edit → audit → banked JSON)
       └─ publish stage → Envoy (platform egress and receipts)
```

Lolth coordinates workers; it does not absorb their domain logic.

| Component | Owns | Boundary with Lolth |
| --- | --- | --- |
| **Moirai** | Schedule, systemd/timer cadence, global run lock, and wake-up context | Starts Lolth for a bounded crawl tick. |
| **Lolth** | Queue inspection, demand/backpressure decisions, stage ordering, subprocess contracts, artifact validation and atomic queue transitions | Does not directly access pipeline SQLite databases, edit content, read publishing credentials, or perform external network I/O. |
| **Sisyphus** | Harvesting observations into the harvest store | Lolth orders a harvest and checks its result. |
| **Kuma** | Pure R/W CLI over `harvester.db`, `taxonomy.db`, and required sidecars; reports status, projects observations, emits precursor artifacts | Lolth invokes `status`, `project`, and `emit`, parses structured manifests, and acts on reported artifacts. It does not duplicate Kuma's DB logic. |
| **Herald** | Hydrates Stage 1 precursor YAML, edits it, audits it (`sancheck` / `prune`), and banks Stage 3 JSON | Lolth dispatches work, checks outputs/contracts, and promotes passing banked artifacts. |
| **Envoy** | External publishing, cadence/quota enforcement, telemetry/receipts, and failure quarantine | Lolth's internal final stage is named **`publish`**; that stage invokes Envoy and interprets its exit status. “publish” is the pipeline stage, “Envoy” is the worker. |

## One bounded Lolth crawl

A normal crawl is demand-driven and proceeds conceptually as follows:

1. Inspect depot queue depth and artifact/manifest state.
2. If supply is below the configured target, order Sisyphus to harvest.
3. Ask Kuma for status. When eligible unprojected observations exist, order projection, then request emitted precursors only as needed. Kuma's stdout manifest is the contract; Lolth must not scrape log text or query the databases itself.
4. Dispatch eligible Stage 1 precursors to Herald. Herald hydrates each precursor as YAML, applies the edit and audit steps, and banks a Stage 3 JSON artifact.
5. Validate artifact names, structure, and audit outcome. Atomically promote only passing `3_<precursor-id>_<destination>.json` artifacts from staging to `depot/ready`.
6. Invoke the internal `publish` stage, which delegates egress to Envoy. Track clean skips, dispatches, and failures according to worker exit codes and receipts.
7. Preserve or clean up precursor artifacts only according to an explicit consumed/retained lifecycle rule; do not delete inputs merely because a downstream process was launched.

Actual ordering, limits, retries, and skip behavior must follow the implemented CLI and worker contracts. A dry run must not publish or perform destructive artifact/database mutations.

## Kuma register and projection contract

Kuma's ten buckets are numbered **0–9**:

- **0** — pending/unprojected observations.
- **1–8** — the eight legal Bagua registers, `1 = KUN` through `8 = QIAN`. These are the only legal values for a `--register` filter.
- **9** — ineffable/failure outcome; it is a status bucket, not an emit-eligible Bagua register.

Kuma's documented CLI contract is:

- `kuma status`: read-only counts by register and Sancai seed axis (`X`, `Y`, `Z`).
- `kuma project`: evaluate pending register-0 observations, assign a Bagua register (1–8 or 9), and update the database state.
- `kuma emit`: materialize projected observations as Stage 1 `1_<hyphenated-precursor-id>.yml` files and mark their source observations emitted.

Kuma uses `harvester.db`, `taxonomy.db`, and `sidecars/{kjv.yml,ds0p.yml,branding.yml}` under `--data-root`; emitted artifacts default to `depot/staging`. Its structured stdout manifest is the machine interface for Lolth. The normative flags, exit codes, manifest fields, dry-run rules, naming constraints, and output format are documented in [Kuma's CLI contract](https://github.com/shitaginashi/kuma/blob/main/kuma.md).

**Serialization is stage-specific:** `.yml` precursor and edit/state artifacts contain YAML, not JSON disguised with a YAML extension. JSON remains in use for presort where required and for Herald's banked Stage 3 payloads consumed by Envoy. Keep each filename, serialization, and schema aligned with its stage contract.

## Artifact and queue conventions

- Stage 1 precursor: `1_<hyphenated-precursor-id>.yml` (YAML).
- Herald edit/audit intermediates: YAML where the stage contract specifies `.yml`.
- Stage 3 banked egress payload: `3_<precursor-id>_<destination>.json` (JSON); current Envoy naming expects lowercase `bs` or `ma`.
- Queue areas are under the configured data root, conventionally `depot/staging`, `depot/ready`, `depot/dispatched`, and `depot/failed`.
- Validate before promotion. Use an atomic rename within the same filesystem for staging-to-ready transitions, and retain failure reasons and hashes for audit/retry.
- Precursor IDs use lowercase letters/digits and hyphens; underscores are not valid in the current egress naming contract.

## Current implementation status

**No live post and no end-to-end pipeline run have been completed.** The README is an architecture/contract map, not a runbook claiming readiness.

What is present in this repository today:

- Harvest and taxonomy SQL schemas.
- A Rust trend scaffold and the migrated Kuma heuristic FSM core in `src/domain_2_trend/`.
- A legacy/partial Python payload compiler in `src/domain_3_publish/` and its tests.
- An early Lolth README/architecture contract.

What remains before an end-to-end attempt:

- Replace the old in-memory Kuma FSM integration assumption with the actual Kuma CLI contract, including the 0–9 register semantics and structured manifest parsing.
- Resolve and test the harvest DB/schema boundary between Sisyphus/Kuma and Lolth's checked-in `harvest_candidates` schema; do not silently assume their schemas match.
- Implement the Lolth crawler/DAG runner, backpressure rules, subprocess error handling, and safe artifact lifecycle.
- Integrate and verify Herald's precursor YAML → edit → audit → bank JSON contract and Envoy's publish interface.
- Validate real sidecars, schemas, filesystem permissions, queue transitions, dry-run behavior, retries, and telemetry in a controlled environment.
- Run stage-level tests and a dry-run rehearsal before any live publishing; then perform an explicitly approved, bounded live test.

The Rust heuristic vectors, thresholds, and coarse hexagram projection are still prototype behavior. They are **not** Kuma's specified 10-bucket/Bagua implementation, and must not be presented as such. The old compiler is not the canonical Herald or Envoy implementation.

## Local checks

From the repository root, the currently documented checks are:

```bash
cargo test --manifest-path src/domain_2_trend/Cargo.toml
python -m unittest discover -s tests -v
python -m py_compile src/domain_3_publish/publish_compiler.py
sqlite3 :memory: < schemas/taxonomy_master.sql
```

These checks cover only the checked-in scaffold and schemas; they do not prove worker integration, a successful end-to-end run, or live-publishing readiness.
