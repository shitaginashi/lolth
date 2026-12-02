# Phase 1 checkpoint — passive Kuma adapter

Phase 1 now includes the pure projection truth table plus a passive CLI adapter:

- `status` reads register/axis counts.
- `project` applies the 10-bucket formula to pending observations within the supplied limit and optional axis.
- `emit` validates the limit/register/axis/precursor ID, writes Stage 1 YAML, and marks source observations emitted.
- `--dry-run` performs projection selection/manifest rendering without DB or YAML writes.
- No command polls, wakes, schedules, or registers sources/clients.

Before mutating a real database, back it up and apply `schemas/migrations/001_kuma_observation_projection.up.sql`. The reversible companion rebuilds `observations` and removes Kuma-only state.

The adapter cannot be production-ready until it is exercised against a real fixture database and the coordinate-source contract for inner/outer XYZ is agreed. The formula does not invent vector derivation.
