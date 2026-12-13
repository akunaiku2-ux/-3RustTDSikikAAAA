-- Local preflight failure occupies no dispatch slot and carries no remote ambiguity.
ALTER TABLE jobs ADD COLUMN source_blocked INTEGER NOT NULL DEFAULT 0 CHECK (
    source_blocked IN (0, 1) AND (source_blocked=0 OR (state=0 AND snapshot_key IS NOT NULL))
);
-- Set on the active generation immediately before store I/O, cleared on a new claim.
ALTER TABLE jobs ADD COLUMN store_started INTEGER NOT NULL DEFAULT 0 CHECK (
    store_started IN (0, 1) AND (store_started=0 OR upload_plan IS NOT NULL)
);
CREATE INDEX jobs_dispatch ON jobs (state, source_blocked, id);
PRAGMA user_version = 8;
