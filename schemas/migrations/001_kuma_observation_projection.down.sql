# Reversible migration companion.
# SQLite cannot DROP COLUMN on every supported runtime, so this rebuild preserves
# canonical Sisyphus columns and deliberately discards Kuma-only projection state.

BEGIN;
PRAGMA foreign_keys = OFF;

ALTER TABLE observations RENAME TO observations_kuma_001;

CREATE TABLE observations (
    obs_id INTEGER PRIMARY KEY AUTOINCREMENT,
    target_id INTEGER NOT NULL REFERENCES targets(target_id),
    seed_id TEXT NOT NULL REFERENCES seeds(seed_id),
    status TEXT NOT NULL DEFAULT 'PENDING'
        CHECK (status IN ('PENDING', 'SCORED', 'REJECTED', 'DAMPENED')),
    score REAL NOT NULL DEFAULT 0.0,
    y_raw REAL,
    y_dampened REAL,
    notes TEXT NOT NULL DEFAULT '',
    observed_at TEXT NOT NULL
);

INSERT INTO observations (
    obs_id, target_id, seed_id, status, score, y_raw, y_dampened, notes, observed_at
)
SELECT
    obs_id, target_id, seed_id, status, score, y_raw, y_dampened, notes, observed_at
FROM observations_kuma_001;

DROP TABLE observations_kuma_001;

CREATE INDEX IF NOT EXISTS idx_obs_status_observed
    ON observations (status, observed_at, obs_id);
CREATE INDEX IF NOT EXISTS idx_obs_target_id
    ON observations (target_id, obs_id);

PRAGMA foreign_keys = ON;
COMMIT;
