ALTER TABLE entries ADD COLUMN parent INTEGER CHECK (parent IS NULL OR parent > 0);
ALTER TABLE entries ADD COLUMN is_folder INTEGER NOT NULL DEFAULT 0 CHECK (is_folder IN (0, 1));
CREATE INDEX entries_children ON entries (account, space, parent, object);
PRAGMA user_version = 4;
