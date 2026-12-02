-- Legacy Lolth harvest staging schema.
-- This document predates Sisyphus' implemented harvester.db contract.
-- Canonical tables and status names are frozen in docs/CONTRACTS.md.
-- Do not use this file for new worker integration until migration planning replaces it.

CREATE TABLE IF NOT EXISTS harvest_runs (
    run_id TEXT PRIMARY KEY,
    started_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    completed_at DATETIME,
    targets_scraped INTEGER NOT NULL DEFAULT 0,
    candidates_ingested INTEGER NOT NULL DEFAULT 0,
    run_status TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS harvest_candidates (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sample_uid TEXT UNIQUE NOT NULL,
    domain_category TEXT NOT NULL,
    source_platform TEXT NOT NULL,
    credit_uri TEXT NOT NULL,
    title TEXT NOT NULL,
    raw_body TEXT,
    alt_text_description TEXT,
    author_handle TEXT,
    run_id TEXT,
    harvested_at DATETIME DEFAULT CURRENT_TIMESTAMP,
    processing_status TEXT NOT NULL DEFAULT 'pending',
    FOREIGN KEY (run_id) REFERENCES harvest_runs(run_id)
);
