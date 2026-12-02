from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import sqlite3
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Iterable, Sequence

import yaml

RC_OK = 0
RC_RUNTIME = 1
RC_USAGE = 2
RC_CONFIG_MISSING = 20
RC_DB_FAULT = 22

Y_DAMPEN = 0.25
THRESHOLD = 0.5
REGISTER_NAMES = {
    1: "KUN", 2: "GEN", 3: "KAN", 4: "XUN",
    5: "ZHEN", 6: "LI", 7: "DUI", 8: "QIAN",
}


def utc_now() -> str:
    return datetime.now(timezone.utc).isoformat()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def valid_precursor_id(value: str) -> bool:
    return bool(re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", value or ""))


def slug_precursor_id(value: str) -> str:
    slug = re.sub(r"[^a-z0-9]+", "-", (value or "").lower()).strip("-")
    return slug or "observation"


def valid_unit(value: object) -> bool:
    if isinstance(value, bool):
        return False
    try:
        number = float(value)
    except (TypeError, ValueError):
        return False
    return math.isfinite(number) and 0.0 <= number <= 1.0


def to_yao(xyz: Sequence[object], y_dampen: float = Y_DAMPEN, threshold: float = THRESHOLD) -> tuple[int, int, int]:
    x = float(xyz[0])
    y = min(1.0, max(0.0, float(xyz[1]) * y_dampen))
    z = float(xyz[2])
    return (1 if x >= threshold else 0, 1 if y >= threshold else 0, 1 if z >= threshold else 0)


def bits_to_int(bits: tuple[int, int, int]) -> int:
    return (bits[0] << 2) | (bits[1] << 1) | bits[2]


def project_10bucket(
    vector_id: str,
    inner_xyz: list[object] | None,
    outer_heat_xyz: list[object] | None = None,
    y_dampen: float = Y_DAMPEN,
    threshold: float = THRESHOLD,
    evaluated: bool = True,
) -> dict:
    result = {
        "vector_id": vector_id,
        "inner_xyz": inner_xyz,
        "outer_heat_xyz": outer_heat_xyz,
        "bucket": 0,
        "reason": "unevaluated",
        "inner_yao": None,
        "outer_yao": None,
        "inner_reg": None,
        "outer_reg": None,
        "hex_code": None,
        "hex_key": None,
    }
    if not evaluated:
        result.update(bucket=9, reason="untested_or_skipped")
        return result
    if not isinstance(inner_xyz, list) or len(inner_xyz) != 3 or not all(valid_unit(v) for v in inner_xyz):
        result.update(bucket=9, reason="fail:invalid_inner_xyz")
        return result

    outer = outer_heat_xyz if isinstance(outer_heat_xyz, list) and len(outer_heat_xyz) == 3 else [0.0, 0.0, 0.0]
    if not all(valid_unit(v) for v in outer):
        result.update(bucket=9, reason="fail:invalid_outer_heat_xyz")
        return result

    inner_values = [float(v) for v in inner_xyz]
    outer_values = [float(v) for v in outer]
    if sum(inner_values) == 0.0 and sum(outer_values) == 0.0:
        result.update(bucket=9, reason="ineffable:zero_energy_all_axes")
        return result

    inner_bits = to_yao(inner_values, y_dampen, threshold)
    outer_bits = to_yao(outer_values, y_dampen, threshold)
    inner_reg = bits_to_int(inner_bits) + 1
    outer_reg = bits_to_int(outer_bits) + 1
    hex_code = (bits_to_int(outer_bits) << 3) | bits_to_int(inner_bits)

    result.update(
        inner_xyz=inner_values,
        outer_heat_xyz=outer_values,
        bucket=inner_reg,
        reason=f"ok:reg={REGISTER_NAMES[inner_reg]}({inner_reg})",
        inner_yao=inner_bits,
        outer_yao=outer_bits,
        inner_reg=inner_reg,
        outer_reg=outer_reg,
        hex_code=hex_code,
        hex_key=f"0x{hex_code:02x}[o:{REGISTER_NAMES[outer_reg]}/i:{REGISTER_NAMES[inner_reg]}]",
    )
    return result


def open_db(db_path: Path) -> sqlite3.Connection:
    if not db_path.is_file():
        raise FileNotFoundError(f"Missing harvester DB: {db_path}")
    try:
        conn = sqlite3.connect(f"file:{db_path.resolve()}?mode=rw", uri=True, timeout=10)
    except sqlite3.Error as exc:
        raise RuntimeError(f"SQLite open failed: {exc}") from exc
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA busy_timeout=10000")
    return conn


def require_projection_schema(conn: sqlite3.Connection) -> None:
    required = {"sources", "seeds", "targets", "observations"}
    found = {row[0] for row in conn.execute("SELECT name FROM sqlite_master WHERE type='table'")}
    missing_tables = required - found
    if missing_tables:
        raise RuntimeError("schema mismatch: missing tables " + ", ".join(sorted(missing_tables)))

    columns = {row[1] for row in conn.execute("PRAGMA table_info(observations)")}
    required_columns = {"obs_id", "target_id", "seed_id", "status", "observed_at", "kuma_register", "kuma_inner_x", "kuma_inner_y", "kuma_inner_z", "kuma_outer_x", "kuma_outer_y", "kuma_outer_z", "kuma_evaluated", "kuma_projected_at", "kuma_emitted_at"}
    missing_columns = required_columns - columns
    if missing_columns:
        raise RuntimeError("schema mismatch: missing observation columns " + ", ".join(sorted(missing_columns)))


def load_required_sidecars(sidecars_dir: Path) -> dict:
    out = {}
    for name in ("kjv.yml", "ds0p.yml", "branding.yml"):
        path = sidecars_dir / name
        if not path.is_file():
            raise FileNotFoundError(f"Missing required sidecar: {path}")
        out[name] = yaml.safe_load(path.read_text(encoding="utf-8")) or {}
    return out


def dump_manifest(manifest: dict, fmt: str) -> None:
    if fmt == "json":
        print(json.dumps(manifest, sort_keys=False, ensure_ascii=False))
    else:
        print(yaml.safe_dump(manifest, sort_keys=False, allow_unicode=True).strip())


def status_command(conn: sqlite3.Connection, axis: str | None, fmt: str) -> int:
    where = ""
    params: list[object] = []
    if axis:
        if axis not in ("X", "Y", "Z"):
            print("Invalid --axis", file=sys.stderr)
            return RC_USAGE
        where = " WHERE s.axis = ?"
        params.append(axis)

    rows = conn.execute(
        """
        SELECT o.kuma_register AS register, s.axis AS axis, COUNT(*) AS count
        FROM observations o
        JOIN seeds s ON s.seed_id = o.seed_id
        """ + where + "\nGROUP BY o.kuma_register, s.axis ORDER BY o.kuma_register, s.axis",
        params,
    ).fetchall()

    counts = {str(n): 0 for n in range(10)}
    axes = {"X": 0, "Y": 0, "Z": 0}
    for row in rows:
        counts[str(row["register"])] += row["count"]
        if row["axis"] in axes:
            axes[row["axis"]] += row["count"]

    manifest = {
        "manifest_version": "1.0",
        "command": "status",
        "dry_run": False,
        "timestamp_utc": utc_now(),
        "register_counts": counts,
        "axis_counts": axes,
        "errors": [],
    }
    dump_manifest(manifest, fmt)
    return RC_OK


def project_command(conn: sqlite3.Connection, limit: int, axis: str | None, register: int | None, dry_run: bool, fmt: str) -> int:
    if limit <= 0:
        print("--limit must be greater than zero", file=sys.stderr)
        return RC_USAGE
    if axis not in (None, "X", "Y", "Z"):
        print("Invalid --axis", file=sys.stderr)
        return RC_USAGE
    if register not in (None,):
        print("--register is emit-only", file=sys.stderr)
        return RC_USAGE

    clauses = ["o.kuma_register = 0"]
    params: list[object] = []
    if axis:
        clauses.append("s.axis = ?")
        params.append(axis)
    sql = """
        SELECT o.obs_id, o.kuma_inner_x, o.kuma_inner_y, o.kuma_inner_z,
               o.kuma_outer_x, o.kuma_outer_y, o.kuma_outer_z,
               o.kuma_evaluated
        FROM observations o JOIN seeds s ON s.seed_id = o.seed_id
        WHERE """ + " AND ".join(clauses) + " ORDER BY o.obs_id LIMIT ?"
    params.append(limit)

    rows = conn.execute(sql, params).fetchall()
    pending_before = conn.execute("SELECT COUNT(*) FROM observations WHERE kuma_register = 0").fetchone()[0]
    results = []

    conn.execute("BEGIN")
    try:
        for row in rows:
            inner = None
            if all(row[name] is not None for name in ("kuma_inner_x", "kuma_inner_y", "kuma_inner_z")):
                inner = [row["kuma_inner_x"], row["kuma_inner_y"], row["kuma_inner_z"]]
            outer = None
            if all(row[name] is not None for name in ("kuma_outer_x", "kuma_outer_y", "kuma_outer_z")):
                outer = [row["kuma_outer_x"], row["kuma_outer_y"], row["kuma_outer_z"]]
            projection = project_10bucket(str(row["obs_id"]), inner, outer, Y_DAMPEN, THRESHOLD, bool(row["kuma_evaluated"]))

            if not dry_run:
                inner_yao = ",".join(str(v) for v in projection["inner_yao"]) if projection["inner_yao"] is not None else None
                outer_yao = ",".join(str(v) for v in projection["outer_yao"]) if projection["outer_yao"] is not None else None
                conn.execute("""
                    UPDATE observations SET
                        kuma_register = ?, kuma_inner_register = ?, kuma_outer_register = ?,
                        kuma_inner_yao = ?, kuma_outer_yao = ?, kuma_hex_code = ?,
                        kuma_hex_key = ?, kuma_projection_reason = ?, kuma_projected_at = ?
                    WHERE obs_id = ? AND kuma_register = 0
                """, (
                    projection["bucket"], projection["inner_reg"], projection["outer_reg"],
                    inner_yao, outer_yao, projection["hex_code"], projection["hex_key"],
                    projection["reason"], utc_now(), row["obs_id"],
                ))
            results.append({"obs_id": row["obs_id"], "result": projection})
        conn.commit()
    except Exception:
        conn.rollback()
        raise

    pending_after = conn.execute("SELECT COUNT(*) FROM observations WHERE kuma_register = 0").fetchone()[0]
    projected_available = conn.execute("SELECT COUNT(*) FROM observations WHERE kuma_register BETWEEN 1 AND 8 AND kuma_emitted_at IS NULL").fetchone()[0]
    manifest = {
        "manifest_version": "1.0",
        "command": "project",
        "dry_run": dry_run,
        "timestamp_utc": utc_now(),
        "db_state": {
            "pending_before": pending_before,
            "pending_after": pending_after,
            "projected_available": projected_available,
        },
        "projections": results,
        "errors": [],
    }
    dump_manifest(manifest, fmt)
    return RC_OK


def emit_command(conn: sqlite3.Connection, out_dir: Path, limit: int, axis: str | None, register: int | None, precursor_id: str | None, dry_run: bool, fmt: str) -> int:
    if limit <= 0:
        print("--limit must be greater than zero", file=sys.stderr)
        return RC_USAGE
    if axis not in (None, "X", "Y", "Z"):
        print("Invalid --axis", file=sys.stderr)
        return RC_USAGE
    if register is not None and register not in range(1, 9):
        print("--register must be in 1..=8", file=sys.stderr)
        return RC_USAGE
    if precursor_id is not None and not valid_precursor_id(precursor_id):
        print("--precursor-id must match [a-z0-9]+(?:-[a-z0-9]+)*", file=sys.stderr)
        return RC_USAGE

    clauses = ["o.kuma_register BETWEEN 1 AND 8", "o.kuma_emitted_at IS NULL"]
    params: list[object] = []
    if axis:
        clauses.append("s.axis = ?")
        params.append(axis)
    if register is not None:
        clauses.append("o.kuma_register = ?")
        params.append(register)

    sql = """
        SELECT o.obs_id, o.kuma_register, o.kuma_hex_key, o.kuma_projection_reason,
               s.seed_id, s.axis, s.query_term, s.lane, t.url, t.text_excerpt,
               t.external_native_id
        FROM observations o
        JOIN seeds s ON s.seed_id = o.seed_id
        JOIN targets t ON t.target_id = o.target_id
        WHERE """ + " AND ".join(clauses) + " ORDER BY o.obs_id LIMIT ?"
    params.append(limit)
    rows = conn.execute(sql, params).fetchall()

    artifacts = []
    pending_before = conn.execute("SELECT COUNT(*) FROM observations WHERE kuma_register = 0").fetchone()[0]

    conn.execute("BEGIN")
    try:
        for row in rows:
            pid = precursor_id or slug_precursor_id(str(row["query_term"] or row["seed_id"]))
            filename = f"1_{pid}.yml"
            path = out_dir / filename
            source_obs_ids = [row["obs_id"]]
            doc = {
                "stage": 1,
                "id": pid,
                "emitted_at": utc_now(),
                "gates": {"allow_template_to_publish": False, "web_sense_eligible": False},
                "trend": {
                    "register": row["kuma_register"],
                    "hex_key": row["kuma_hex_key"],
                    "reason": row["kuma_projection_reason"],
                    "axis": row["axis"],
                },
                "observations": [{
                    "obs_id": row["obs_id"],
                    "seed_id": row["seed_id"],
                    "lane": row["lane"],
                    "q_term": row["query_term"],
                    "external_native_id": row["external_native_id"],
                    "url": row["url"],
                    "excerpt": row["text_excerpt"],
                }],
            }

            if not dry_run:
                out_dir.mkdir(parents=True, exist_ok=True)
                tmp = path.with_suffix(path.suffix + ".tmp")
                tmp.write_text(yaml.safe_dump(doc, sort_keys=False, allow_unicode=True), encoding="utf-8")
                tmp.replace(path)
                now = utc_now()
                conn.execute("UPDATE observations SET kuma_emitted_at = ?, kuma_emit_id = ? WHERE obs_id = ?", (now, pid, row["obs_id"]))

            artifacts.append({
                "precursor_id": pid,
                "filename": filename,
                "path": str(path),
                "sha256": sha256_file(path) if (not dry_run and path.is_file()) else hashlib.sha256(yaml.safe_dump(doc, sort_keys=False, allow_unicode=True).encode()).hexdigest(),
                "register": row["kuma_register"],
                "axis": row["axis"],
                "source_obs_ids": source_obs_ids,
            })
        conn.commit()
    except Exception:
        conn.rollback()
        raise

    pending_after = conn.execute("SELECT COUNT(*) FROM observations WHERE kuma_register = 0").fetchone()[0]
    projected_available = conn.execute("SELECT COUNT(*) FROM observations WHERE kuma_register BETWEEN 1 AND 8 AND kuma_emitted_at IS NULL").fetchone()[0]
    manifest = {
        "manifest_version": "1.0",
        "command": "emit",
        "dry_run": dry_run,
        "timestamp_utc": utc_now(),
        "db_state": {"pending_before": pending_before, "pending_after": pending_after, "projected_available": projected_available},
        "artifacts": artifacts,
        "errors": [],
    }
    dump_manifest(manifest, fmt)
    return RC_OK


def main() -> int:
    parser = argparse.ArgumentParser(prog="kuma")
    sub = parser.add_subparsers(dest="command", required=True)

    status = sub.add_parser("status")
    status.add_argument("--data-root", type=Path, default=Path("/home/kuro/data"))
    status.add_argument("--axis", choices=["X", "Y", "Z"])
    status.add_argument("--format", choices=["yaml", "json"], default="yaml")

    project = sub.add_parser("project")
    project.add_argument("--data-root", type=Path, default=Path("/home/kuro/data"))
    project.add_argument("--out-dir", type=Path, default=None)
    project.add_argument("--limit", type=int, default=5)
    project.add_argument("--axis", choices=["X", "Y", "Z"])
    project.add_argument("--dry-run", action="store_true")
    project.add_argument("--format", choices=["yaml", "json"], default="yaml")

    emit = sub.add_parser("emit")
    emit.add_argument("--data-root", type=Path, default=Path("/home/kuro/data"))
    emit.add_argument("--out-dir", type=Path, default=None)
    emit.add_argument("--limit", type=int, default=5)
    emit.add_argument("--register", type=int)
    emit.add_argument("--axis", choices=["X", "Y", "Z"])
    emit.add_argument("--precursor-id")
    emit.add_argument("--dry-run", action="store_true")
    emit.add_argument("--format", choices=["yaml", "json"], default="yaml")

    args = parser.parse_args()
    data_root = args.data_root

    try:
        if args.command in ("project", "emit"):
            load_required_sidecars(data_root / "sidecars")
        conn = open_db(data_root / "harvester.db")
        require_projection_schema(conn)
        try:
            if args.command == "status":
                return status_command(conn, args.axis, args.format)
            if args.command == "project":
                return project_command(conn, args.limit, args.axis, None, args.dry_run, args.format)
            out_dir = args.out_dir or (data_root / "depot" / "staging")
            return emit_command(conn, out_dir, args.limit, args.axis, args.register, args.precursor_id, args.dry_run, args.format)
        finally:
            conn.close()
    except (FileNotFoundError, RuntimeError) as exc:
        print(str(exc), file=sys.stderr)
        if isinstance(exc, FileNotFoundError):
            return RC_CONFIG_MISSING
        return RC_DB_FAULT
    except sqlite3.Error as exc:
        print(f"SQLite fault: {exc}", file=sys.stderr)
        return RC_DB_FAULT


if __name__ == "__main__":
    raise SystemExit(main())
