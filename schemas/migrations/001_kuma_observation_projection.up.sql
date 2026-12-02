# This migration adds Kuma projection state to canonical Sisyphus observations.
# Apply transactionally after backing up harvester.db. It is additive and does
# not replace Sisyphus' existing observation status lifecycle.

ALTER TABLE observations ADD COLUMN kuma_register INTEGER NOT NULL DEFAULT 0
    CHECK (kuma_register BETWEEN 0 AND 9);
ALTER TABLE observations ADD COLUMN kuma_inner_x REAL;
ALTER TABLE observations ADD COLUMN kuma_inner_y REAL;
ALTER TABLE observations ADD COLUMN kuma_inner_z REAL;
ALTER TABLE observations ADD COLUMN kuma_outer_x REAL;
ALTER TABLE observations ADD COLUMN kuma_outer_y REAL;
ALTER TABLE observations ADD COLUMN kuma_outer_z REAL;
ALTER TABLE observations ADD COLUMN kuma_inner_yao TEXT;
ALTER TABLE observations ADD COLUMN kuma_outer_yao TEXT;
ALTER TABLE observations ADD COLUMN kuma_inner_register INTEGER
    CHECK (kuma_inner_register IS NULL OR kuma_inner_register BETWEEN 1 AND 8);
ALTER TABLE observations ADD COLUMN kuma_outer_register INTEGER
    CHECK (kuma_outer_register IS NULL OR kuma_outer_register BETWEEN 1 AND 8);
ALTER TABLE observations ADD COLUMN kuma_hex_code INTEGER;
ALTER TABLE observations ADD COLUMN kuma_hex_key TEXT;
ALTER TABLE observations ADD COLUMN kuma_projection_reason TEXT;
ALTER TABLE observations ADD COLUMN kuma_projected_at TEXT;
ALTER TABLE observations ADD COLUMN kuma_emitted_at TEXT;
ALTER TABLE observations ADD COLUMN kuma_emit_id TEXT;
ALTER TABLE observations ADD COLUMN kuma_evaluated INTEGER NOT NULL DEFAULT 1
    CHECK (kuma_evaluated IN (0, 1));

CREATE INDEX IF NOT EXISTS idx_observations_kuma_register
    ON observations (kuma_register, observed_at, obs_id);
CREATE INDEX IF NOT EXISTS idx_observations_kuma_emit
    ON observations (kuma_emitted_at, kuma_register, obs_id);
