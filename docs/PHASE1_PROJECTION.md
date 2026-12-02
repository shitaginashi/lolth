# Phase 1 projection checkpoint

The supplied deterministic 10-bucket projection function is implemented as pure Rust logic in `src/domain_2_trend/src/kuma.rs`.

## Locked formula

- Inputs are optional inner XYZ and optional outer-heat XYZ triples.
- Every provided coordinate must be finite and in `[0, 1]`.
- Missing outer heat defaults to `(0, 0, 0)`.
- Inner and outer Y coordinates are independently multiplied by the supplied Y dampening factor and clamped to `[0, 1]` before thresholding.
- Each axis is `1` when its effective value is greater than or equal to the threshold, otherwise `0`.
- Bit order is X/Y/Z, with X as the most significant bit. The mapping is 000→KUN/1, 001→GEN/2, 010→KAN/3, 011→XUN/4, 100→ZHEN/5, 101→LI/6, 110→DUI/7, 111→QIAN/8.
- The selected ten-bucket register is the **inner** trigram register. Outer heat contributes the upper three bits of `hex_code` and its name in `hex_key`, but does not override the selected register.
- `evaluated=false` maps to register 9 (`untested_or_skipped`). Invalid inner/outer coordinates map to register 9 with the supplied failure reason. Both triples zero-energy maps to register 9 (`ineffable:zero_energy_all_axes`).
- Otherwise the result is 1–8 and includes inner/outer yao triples, registers, six-bit code, and `0xNN[o:OUTER/i:INNER]` key.

## Coverage and limits

Unit tests cover all eight bitmasks, Y dampening, outer-heat encoding, invalid and degenerate inputs, register filtering, pending projection, and precursor ID syntax. This is formula parity only. It does not implement Kuma's DB adapter, schema migration, CLI, sidecar loading, YAML precursor emission, or serialization of the manifest. No DB or external I/O is performed by this module.

Next gate: review the checked-in truth table against the source formula, then design and test a reversible register persistence migration before adding the passive `status/project/emit` adapter.
