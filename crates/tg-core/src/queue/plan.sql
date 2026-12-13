-- 1-byte version and at most 32,768 records of 40 bytes each.
-- Existing jobs retain their v1 fingerprint; absent plan bytes cannot be inferred.
ALTER TABLE jobs ADD COLUMN plan_bytes BLOB CHECK (
    plan_bytes IS NULL OR (
        upload_plan IS NOT NULL AND length(plan_bytes) BETWEEN 1 AND 1310721
        AND (length(plan_bytes) - 1) % 40 = 0
    )
);
PRAGMA user_version = 6;
