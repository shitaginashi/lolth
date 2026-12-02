# Lolth — Pipeline Orchestrator and State Crawler

Lolth is the bounded DAG coordinator for the DS0P pipeline. **Moirai owns the clock, cadence, and global run lock; Lolth owns the work within one tick.** Lolth observes pipeline state, applies backpressure, orders domain workers, validates artifact contracts, and controls safe queue transitions. Worker-owned database and content logic stays in its worker domain.

> **Status: not end-to-end ready.** No live post or complete end-to-end run has been verified. This is the intended architecture and contract map, not a claim that the runner or worker integrations are complete. Significant implementation and controlled testing remain before an end-to-end attempt.

## Pipeline boundaries

```text
Moirai (schedule / lock / wake)
  └─ Lolth (crawl state / backpressure / one-action-at-a-time DAG / artifact lifecycle)
       ├─ Sisyphus (harvest)
       ├─ Kuma (status / project / emit; state and Bagua projection)
       ├─ Herald (precursor YAML → edit → audit → banked JSON)
       └─ publish stage → Envoy (external egress / receipts)
```

Moirai's `schedule_contract.yml` is the schedule source of truth. It describes an 8-hour grid, with harvest baseline 8h, active/watch 4h, elevated-pressure 3h, and a hard minimum interval of 2h. Moirai supplies whether harvest is due; Lolth applies a bounded batch and does not poll more frequently just because the queue is low.

## Worker ownership

- **Lolth:** crawls depot and worker state; selects one bounded next action from a fresh snapshot; refreshes state after each mutating action; validates and moves artifacts.
- **Sisyphus:** harvests observations.
- **Kuma:** reads/writes harvest and taxonomy state; provides status, projects observations into Bagua registers, and emits Stage 1 precursor YAML.
- **Herald:** hydrates precursor YAML, edits, runs `sancheck`/`prune` audits, and banks Stage 3 JSON.
- **Envoy:** owns external publishing, cadence/quotas, telemetry, receipts, and failure quarantine. Lolth's final stage is called `publish` and delegates to Envoy.

## Kuma register semantics

Kuma's ten buckets are 0–9: `0` is pending/unprojected; `1–8` are legal Bagua registers (`1 = KUN`, `8 = QIAN`) and the only valid emit register filters; `9` is ineffable/failure and is never emit-eligible. Kuma's `status`, `project`, and `emit` CLI contract and structured manifests are specified in [kuma.md](https://github.com/shitaginashi/kuma/blob/main/kuma.md).

YAML files (`1_*.yml` precursors and `.yml` edit/state artifacts) stay YAML. JSON remains in use for presort where specified and for Stage 3 banked egress payloads (`3_<precursor-id>_<destination>.json`). Kuma manifest output is structured data; Lolth consumes the manifest, not log strings. The full phase gates and Moirai schedule mapping are in [docs/ROLL_OUT.md](docs/ROLL_OUT.md).

## Current checkpoint and safety

The repository currently contains pure Kuma register/manifest contracts and a pure one-action planning function. It does **not** contain the working DB adapter, actual Bagua/Sancai scoring policy, Kuma CLI, Lolth subprocess runner, or verified Herald/Envoy integration. The harvest schema mismatch remains unresolved (`t_obs`/`t_tgt`/`t_src`/`t_seed` versus Lolth's `harvest_candidates`). Legacy trend/compiler scaffolds remain until replacement parity is established.

No live post or complete end-to-end run has been verified. Follow the [Hydra phased rollout](docs/ROLL_OUT.md); do not attempt an end-to-end or live run until its readiness gates pass.

## Local checks

```bash
cargo test --manifest-path src/domain_2_trend/Cargo.toml
python -m unittest discover -s tests -v
python -m py_compile src/domain_3_publish/publish_compiler.py
sqlite3 :memory: < schemas/taxonomy_master.sql
```

These checks cover only local scaffolds; they do not prove DB compatibility, worker integration, end-to-end behavior, or live-publishing readiness.
