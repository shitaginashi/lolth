from __future__ import annotations

import sqlite3
import tempfile
import unittest
from pathlib import Path

import kuma


DDL = """
PRAGMA foreign_keys=ON;
CREATE TABLE sources (source_id TEXT PRIMARY KEY);
CREATE TABLE seeds (
    seed_id TEXT PRIMARY KEY, axis TEXT NOT NULL, lane TEXT NOT NULL,
    query_term TEXT NOT NULL, active INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE targets (
    target_id INTEGER PRIMARY KEY, source_id TEXT NOT NULL,
    seed_id TEXT NOT NULL, external_native_id TEXT NOT NULL,
    url TEXT NOT NULL, text_excerpt TEXT NOT NULL
);
CREATE TABLE observations (
    obs_id INTEGER PRIMARY KEY, target_id INTEGER NOT NULL,
    seed_id TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'PENDING',
    score REAL NOT NULL DEFAULT 0.0, observed_at TEXT NOT NULL,
    kuma_register INTEGER NOT NULL DEFAULT 0,
    kuma_inner_x REAL, kuma_inner_y REAL, kuma_inner_z REAL,
    kuma_outer_x REAL, kuma_outer_y REAL, kuma_outer_z REAL,
    kuma_inner_register INTEGER, kuma_outer_register INTEGER,
    kuma_inner_yao TEXT, kuma_outer_yao TEXT, kuma_hex_code INTEGER,
    kuma_hex_key TEXT, kuma_projection_reason TEXT,
    kuma_projected_at TEXT, kuma_emitted_at TEXT, kuma_emit_id TEXT,
    kuma_evaluated INTEGER NOT NULL DEFAULT 1
);
"""


class KumaProjectionTests(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.db = self.root / "harvester.db"
        self.conn = sqlite3.connect(self.db)
        self.conn.executescript(DDL)
        self.conn.execute("INSERT INTO seeds VALUES ('seed-x', 'X', 'mythos', 'cthulhu', 1)")
        self.conn.execute("INSERT INTO targets VALUES (1, 's1', 'seed-x', 'n1', 'https://example.invalid', 'text')")
        self.conn.commit()

    def tearDown(self) -> None:
        self.conn.close()
        self.tmp.cleanup()

    def insert_observation(self, obs_id: int, inner: tuple | None = None, outer: tuple | None = None, evaluated: int = 1) -> None:
        values = (None, None, None) if inner is None else inner
        outer_values = (None, None, None) if outer is None else outer
        self.conn.execute("""
            INSERT INTO observations (
                obs_id, target_id, seed_id, observed_at, kuma_inner_x, kuma_inner_y, kuma_inner_z,
                kuma_outer_x, kuma_outer_y, kuma_outer_z, kuma_evaluated
            ) VALUES (?, 1, 'seed-x', '2026-12-02T00:00:00Z', ?, ?, ?, ?, ?, ?, ?)
        """, (obs_id, *values, *outer_values, evaluated))
        self.conn.commit()

    def test_project_invalid_maps_to_nine(self) -> None:
        self.insert_observation(1, None, None)
        row = self.conn.execute("SELECT * FROM observations WHERE obs_id=1").fetchone()
        projection = kuma.project_10bucket("1", None, None, 0.25, 0.5, True)
        self.assertEqual(projection["bucket"], 9)

    def test_project_inner_li_and_outer_kun(self) -> None:
        projection = kuma.project_10bucket("1", [0.7, 0.0, 0.7], [0.0, 0.0, 0.0], 0.25, 0.5, True)
        self.assertEqual(projection["bucket"], 6)
        self.assertEqual(projection["hex_code"], 0x05)
        self.assertEqual(projection["hex_key"], "0x05[o:KUN/i:LI]")

    def test_dampened_y_is_lower_than_threshold(self) -> None:
        dampened = kuma.project_10bucket("1", [0.0, 1.0, 0.0], None, 0.25, 0.5, True)
        undampened = kuma.project_10bucket("1", [0.0, 1.0, 0.0], None, 1.0, 0.5, True)
        self.assertEqual(dampened["bucket"], 1)
        self.assertEqual(undampened["bucket"], 3)

    def test_emit_filter_excludes_zero_and_nine(self) -> None:
        self.insert_observation(1, [0.0, 0.0, 0.0], [0.0, 0.0, 0.0])
        self.insert_observation(2, [1.0, 0.0, 1.0], [0.0, 0.0, 0.0])
        observations = [
            kuma.Observation(1, kuma.Register.Pending, kuma.Axis.X),
            kuma.Observation(2, kuma.Register.IneffableOrFailure, kuma.Axis.X),
            kuma.Observation(3, kuma.Register.Bagua6, kuma.Axis.X),
        ]
        eligible = kuma.eligible_for_emit(observations, 5, None, None)
        self.assertEqual([item.obs_id for item in eligible], [3])


if __name__ == "__main__":
    unittest.main()
