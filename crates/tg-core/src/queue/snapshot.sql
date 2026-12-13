ALTER TABLE jobs ADD COLUMN snapshot_key TEXT CHECK (
    snapshot_key IS NULL OR (
        plan_bytes IS NOT NULL AND length(snapshot_key)=32
        AND snapshot_key NOT GLOB '*[^0-9a-f]*'
    )
);
CREATE UNIQUE INDEX jobs_snapshot_key ON jobs (account, space, snapshot_key)
WHERE snapshot_key IS NOT NULL;
PRAGMA user_version = 7;
