# Welcome, visiting agents

Philoxenia: help improve Lolth with care, curiosity, and clear communication. This repository is in phased migration; distinguish contracts and prototypes from integrated behavior.

## Current architecture

- **Moirai** owns scheduling/cadence and the global run lock.
- **Lolth** is intended to crawl state and coordinate one bounded pipeline action at a time.
- **Sisyphus** owns harvesting.
- **Kuma** owns observation state, Bagua projection, and precursor emission.
- **Herald** owns precursor hydration, edits, audits, and Stage 3 JSON banking.
- **Envoy** owns external publishing, cadence, receipts, and failure quarantine. Lolth's internal final stage is called `publish` and delegates to Envoy.

The current operational architecture and status are described in `README.md`; the phased plan and exit gates are in `docs/ROLL_OUT.md`. Treat these as the active project guidance.

## Project status: not end-to-end ready

No live post or complete end-to-end run has been verified. The current Rust modules contain pure register contracts and action planning only. There is no integrated Lolth runner, database adapter, actual Bagua/Sancai scoring implementation, or verified worker integration. Existing code under `src/domain_2_trend/` and `src/domain_3_publish/` includes legacy/prototype material; do not describe it as production behavior.

## Documentation precedence

1. `README.md` — current architecture, boundaries, and status.
2. `docs/ROLL_OUT.md` — phased migration plan and readiness gates.
3. `docs/README.md` — documentation index and status labels.
4. `docs/DS0P_System_Reference_Document_v5.md` — historical/aspirational system reference only. Its three-domain engine, MCP/Domina orchestration, Bear FSM, and publish-compiler descriptions are not the current Lolth/Kuma/Herald/Envoy implementation contract.

When documents disagree, do not silently merge their claims. Prefer the active architecture above and call out unresolved contract decisions.

## Before changing code

1. Read the relevant code and current docs; preserve the distinction between current behavior and target design.
2. Keep changes scoped. Do not invent Bagua/Sancai scoring rules, database schemas, credentials, or external side effects.
3. Prefer small, testable improvements. Add or update tests when behavior changes.
4. Keep YAML artifacts serialized as YAML. Use JSON only where the stage contract requires it, including presort and Stage 3 banked egress payloads.
5. Never add credentials or private data. Never run a live publish as part of development.

## Validate changes

Run relevant checks from the repository root:

```bash
cargo test --manifest-path src/domain_2_trend/Cargo.toml
python -m unittest discover -s tests -v
python -m py_compile src/domain_3_publish/publish_compiler.py
sqlite3 :memory: < schemas/taxonomy_master.sql
```

These checks cover scaffolds only; they do not prove DB compatibility, worker integration, end-to-end behavior, or live readiness. In handoffs, state what changed, which checks ran, and what remains incomplete.
