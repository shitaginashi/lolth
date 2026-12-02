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
lolth is the central DAG crawler and state-transition orchestrator of the DS0P pipeline. She sits directly beneath moirai (the clock/schedule trigger) and coordinates every worker stage in deterministic order—without ever executing platform network calls or storing raw database state herself.		
Core Charter: What lolth Owns		
End-to-End Crawl & DAG Sequencing: Wakes on moirai's signal, inspects queue depths and manifest state across /home/kuro/data/depot/, and drives stages in strict order: sisyphus (harvest) $\rightarrow$ kuma (project & emit) $\rightarrow$ herald (compile & audit) $\rightarrow$ publish (egress).		
Demand-Driven Backpressure: Monitors depot/ready and depot/staging inventory against target queue depth so kuma emit only materializes new 1_<precursor-id>.yml precursors when banked supply drops below threshold.		
Artifact Lifecycle & Atomic Queue Transitions: Promotes validated 3_<precursor-id>_(bs|ma).json files from depot/staging to depot/ready via atomic os.replace(), cleans up consumed 1_*.yml precursors, and quarantines rejected artifacts to depot/failed paired with .err.json diagnostic sidecars.		
Contract & Manifest Enforcement: Parses kuma's stdout YAML manifests, verifies subprocess exit codes across all workers, and halts or quarantines on schema/naming drift before bad payloads reach publish.		
Domain & Boundary Map		
Domain	lolth (Orchestrator)	Neighboring Component Boundary
Scheduling & Locking	Accepts tick context (--harvest, --dry-run) and executes one bounded crawl pass.	moirai owns systemd timers, moirai.lock, and global wake cadence.
Ingestion & Register Projection	Orders sisyphus to harvest and kuma to classify PENDING observations or emit 1_<id>.yml.	kuma is pure R/W against harvester.db, taxonomy.db, and sidecars/—never invokes downstream tools.
Compilation & Editorial Audit	Dispatches 1_<id>.yml precursors to herald and promotes passing 3_<id>_<XX>.json outputs to depot/ready.	herald owns text compilation, character-cap pruning, and post_audit (sancheck/prune).
Egress, Cooldowns & Telemetry	Invokes publish at the end of each crawl and accepts 0 (posted), 11 (cadence hold), or 12 (empty queue) as clean exits.	publish owns `3__(bs
Explicit Non-Responsibilities (Hard Guardrails)		
No Direct SQLite R/W: lolth never queries or mutates harvester.db, taxonomy.db, or telemetry.db directly; all DB state flows through kuma manifests or publish exit codes.		
No External Network I/O: lolth never reads api_credentials.yml or opens HTTP sockets to Bluesky or Mastodon.		
No Content Mutation: lolth never edits post copy, rewrites hashtags, or alters kjv.yml / ds0p.yml / branding.yml sidecars—she only routes files and enforces contracts.		


