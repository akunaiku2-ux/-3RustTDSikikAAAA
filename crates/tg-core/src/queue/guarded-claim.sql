-- A zero store marker proves no I/O only on snapshot claims issued by this schema.
-- Migrated active leases have no guard and still need reconciliation on expiry.
ALTER TABLE jobs ADD COLUMN guarded_claim INTEGER NOT NULL DEFAULT 0 CHECK (
    guarded_claim IN (0, 1) AND (guarded_claim=0 OR (state=1 AND snapshot_key IS NOT NULL))
);
PRAGMA user_version = 9;
