# Documentation index

## Active operational documents

- [`../README.md`](../README.md) — current Lolth architecture, worker ownership, serialization boundaries, and implementation status.
- [`ROLL_OUT.md`](ROLL_OUT.md) — Hydra phased migration plan, safety principles, and exit gates. Use this to decide readiness for the next phase.

## Historical design reference

- [`DS0P_System_Reference_Document_v5.md`](DS0P_System_Reference_Document_v5.md) — retained as historical/aspirational DS0P system design. It contains useful brand, taxonomy, and conceptual context, but its implementation architecture is legacy and is **not** the current runtime contract.

In particular, the reference document describes a three-domain harvest/trend/publish engine, MCP/Domina control, a Bear FSM, direct database/vector persistence, and a publish compiler. The current target instead places scheduling in Moirai; orchestration in Lolth; state/projection in Kuma; precursor editing/auditing/banking in Herald; and external egress in Envoy. The reference document has not been comprehensively reconciled and may contain outdated implementation details. Do not use it to infer current worker behavior or claim implementation readiness.

## Precedence

For current pipeline behavior, use `README.md`, then `ROLL_OUT.md`. Treat worker-specific CLI contracts (such as Kuma's `kuma.md`) as authoritative for that worker's inputs and outputs. The historical SRD is context only where it does not conflict with current contracts.
