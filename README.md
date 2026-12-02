# Lolth — Orchestrator / Crawler

Lolth is the orchestration layer for the DS0P pipeline. It crawls pipeline state, evaluates what work is ready, and drives the end-to-end DAG by ordering the specialized workers. It coordinates the pipeline; it does not own the workers’ domain logic.

## Pipeline responsibility

Lolth is responsible for coordinating this flow:

1. Order **Sisyphus** harvest runs and track their resulting state.
2. Run the **Kuma trend/projection domain** against harvested state and its taxonomy/sidecar inputs.
3. Dispatch **Herald** edits and audits, including `sancheck` and `prune`.
4. Validate and stage eligible `3_<id>_<XX>.json` payloads in `depot/ready`.
5. Order **Envoy** to publish ready payloads and track the outcome.

Lolth crawls the pipeline’s state and advances work through the DAG. Harvesting, editing/auditing, and external publishing remain responsibilities of their respective workers.

## Kuma migration status

Kuma’s in-memory Bear Mode FSM has been migrated into `src/domain_2_trend/src/kuma_engine.rs` as a pure analytical core. Its current behavior preserves Kuma’s heuristic 3-axis vector, threshold filtering, magnitude ranking, and coarse hexagram selection. It performs no database or filesystem access; Lolth will own the adapters and orchestration around it.

This is a partial code migration, not feature parity with the intended Kuma contract. The requested 10-bucket register and full Bagua/Sancai projections are not present in the Kuma implementation inspected, and therefore have not been invented here. The original Kuma bridge reads `t_obs`/`t_tgt`/`t_src`/`t_seed`, while Lolth’s checked-in harvest schema defines `harvest_candidates`; that schema/interface mismatch must be resolved before migrating database reads and precursor/state writes. The bridge and Kuma repository are left untouched for now.

## Status and scope

Lolth and the migrated trend engine are proof-of-concept scaffolds, not production behavior. The existing harvest schemas, trend code, and Python publish-payload compiler are partial or legacy components; they do not yet implement the full Sisyphus → Kuma → Herald → Envoy orchestration. Do not treat a documented stage as production behavior unless its implementation and integration have been verified.

## Local validation

From the repository root, run:

```bash
cargo test --manifest-path src/domain_2_trend/Cargo.toml
python -m unittest discover -s tests -v
python -m py_compile src/domain_3_publish/publish_compiler.py
sqlite3 :memory: < schemas/taxonomy_master.sql
```
