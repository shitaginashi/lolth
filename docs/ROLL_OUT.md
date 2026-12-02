## Phase 1 checkpoint — projection formula supplied

The pure 10-bucket projection rule has been implemented in `src/domain_2_trend/src/kuma.rs` from the supplied reference: Bagua bit ordering, Y dampening, outer-heat hex code/key, validation, and register-9 fallback. Unit tests cover these cases. No DB schema migration, Kuma CLI, sidecar I/O, or live worker integration has been added. Next: review fixtures/formula semantics, then design the projection register migration separately before touching DB-backed state.
