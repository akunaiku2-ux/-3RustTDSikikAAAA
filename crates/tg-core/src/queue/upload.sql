ALTER TABLE jobs ADD COLUMN upload_plan BLOB CHECK (upload_plan IS NULL OR length(upload_plan)=32);
PRAGMA user_version = 3;
