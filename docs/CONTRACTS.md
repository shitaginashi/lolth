## Projection policy (pure domain logic)

Lolth's Kuma-domain implementation now includes the supplied `project_10bucket` rule as a pure function. It validates finite unit coordinates, applies Y dampening before thresholding, maps the inner XYZ yao bits to registers 1–8, retains outer-heat bits for the hexagram code/key, and maps skipped, invalid, or all-zero-energy inputs to register 9. The selected register is the **inner** trigram register; outer heat does not override it.

This completes only the deterministic scoring rule supplied for this phase. It does not implement Kuma's database adapter, sidecar loading, CLI, project transaction, or precursor YAML emission. The next gate is to freeze fixtures and then add the passive R/W adapter against canonical `harvester.db`; no source polling, client registry, or scheduler belongs in Kuma.

Suggested domain fixtures include: default Y dampening, explicit undampened Y, outer heat affecting hex but not selected bucket, missing/invalid coordinates, non-finite numbers, skipped evaluation, and total zero energy.

### Phase 1 — Kuma domain parity, no live I/O (updated)

- Implement the provided 10-bucket projection formula as pure logic; do not extend it with invented scoring semantics.
- Freeze reference fixtures for bit ordering, register mapping, Y dampening, outer heat/hex key, and register-9 reasons.
- Implement the passive `status`, `project`, and `emit` domain adapter only after the projection register's schema/transaction migration is reviewed.
- Kuma must not poll, schedule, register clients, or autonomously trigger. Lolth owns client registry, scheduling, and dispatch.

**Exit:** exact reference fixtures pass; adapter dry-run performs no writes; normal project is transactional; emit is bounded/idempotent and only selects registers 1–8.
