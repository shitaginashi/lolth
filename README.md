# Lolth — Orchestrator / Crawler

Lolth is the orchestration layer for the DS0P pipeline. It crawls pipeline state, evaluates what work is ready, and drives the end-to-end DAG by ordering the specialized workers. It coordinates the pipeline; it does not own the workers’ domain logic.

## Pipeline responsibility

Lolth is responsible for coordinating this flow:

1. Order **Sisyphus** harvest runs and track their resulting state.
2. Trigger **Kuma** projections and precursor generation from harvested material.
3. Dispatch **Herald** edits and audits, including `sancheck` and `prune`.
4. Validate and stage eligible `3_<id>_<XX>.json` payloads in `depot/ready`.
5. Order **Envoy** to publish ready payloads and track the outcome.

Lolth crawls the pipeline’s state and advances work through the DAG. Harvesting, projection, editing/auditing, and external publishing remain responsibilities of their respective workers.

## Status and scope

This repository is an early proof-of-concept scaffold, not a complete implementation of the orchestration flow above. The existing harvest schemas, Rust trend/FSM code, and Python publish-payload compiler are partial or legacy components; they do not yet implement the full Sisyphus → Kuma → Herald → Envoy orchestration described here. In particular, do not treat a documented stage as production behavior unless its implementation and integration have been verified.

## Local validation

From the repository root, run:

```bash
cargo test --manifest-path src/domain_2_trend/Cargo.toml
python -m unittest discover -s tests -v
python -m py_compile src/domain_3_publish/publish_compiler.py
sqlite3 :memory: < schemas/taxonomy_master.sql
```
