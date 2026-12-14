-- Offline sync log: one immutable row per accepted operation, per-field
-- last-writer-wins stamps, and the materialized projection in `entries`.
CREATE TABLE sync_ops (
    id INTEGER PRIMARY KEY,
    account INTEGER NOT NULL CHECK (account > 0),
    space INTEGER NOT NULL CHECK (space > 0),
    op_id BLOB NOT NULL CHECK (length(op_id) = 16),
    writer BLOB NOT NULL CHECK (length(writer) = 32),
    hlc INTEGER NOT NULL CHECK (hlc > 0),
    kind INTEGER NOT NULL CHECK (kind BETWEEN 1 AND 4),
    object INTEGER NOT NULL CHECK (object > 0),
    applied INTEGER NOT NULL DEFAULT 1 CHECK (applied IN (0, 1)),
    UNIQUE (account, space, op_id)
) STRICT;
CREATE INDEX sync_ops_order ON sync_ops (account, space, hlc, writer, id);
-- Log rows are append-only, except that a not-applied row may become applied once.
CREATE TRIGGER sync_ops_immutable BEFORE UPDATE ON sync_ops
WHEN OLD.account <> NEW.account OR OLD.space <> NEW.space OR OLD.op_id <> NEW.op_id
  OR OLD.writer <> NEW.writer OR OLD.hlc <> NEW.hlc OR OLD.kind <> NEW.kind
  OR OLD.object <> NEW.object OR (OLD.applied = 1 AND NEW.applied = 0)
BEGIN
    SELECT RAISE(ABORT, 'sync ops are immutable');
END;
CREATE TRIGGER sync_ops_no_delete BEFORE DELETE ON sync_ops
BEGIN
    SELECT RAISE(ABORT, 'sync ops are immutable');
END;

-- field 1 = title, 2 = parent (NULL means root), 3 = presence (1 present, 0 gone).
CREATE TABLE sync_fields (
    account INTEGER NOT NULL CHECK (account > 0),
    space INTEGER NOT NULL CHECK (space > 0),
    object INTEGER NOT NULL CHECK (object > 0),
    field INTEGER NOT NULL CHECK (field BETWEEN 1 AND 3),
    hlc INTEGER NOT NULL CHECK (hlc > 0),
    writer BLOB NOT NULL CHECK (length(writer) = 32),
    title TEXT CHECK (field = 1 OR title IS NULL),
    parent INTEGER CHECK ((field = 2 OR parent IS NULL) AND (parent IS NULL OR parent > 0)),
    present INTEGER CHECK (
        (field = 3) = (present IS NOT NULL) AND (present IS NULL OR present IN (0, 1))
    ),
    PRIMARY KEY (account, space, object, field),
    CHECK (field <> 1 OR title IS NOT NULL)
) STRICT;

-- is_folder is fixed by the first insert for an object; a tie goes to the higher writer.
CREATE TABLE sync_objects (
    account INTEGER NOT NULL CHECK (account > 0),
    space INTEGER NOT NULL CHECK (space > 0),
    object INTEGER NOT NULL CHECK (object > 0),
    is_folder INTEGER NOT NULL CHECK (is_folder IN (0, 1)),
    hlc INTEGER NOT NULL CHECK (hlc > 0),
    writer BLOB NOT NULL CHECK (length(writer) = 32),
    PRIMARY KEY (account, space, object)
) STRICT;

CREATE TABLE sync_checkpoints (
    account INTEGER NOT NULL CHECK (account > 0),
    space INTEGER NOT NULL CHECK (space > 0),
    writer BLOB NOT NULL CHECK (length(writer) = 32),
    through INTEGER NOT NULL DEFAULT 0 CHECK (through >= 0),
    ops INTEGER NOT NULL DEFAULT 0 CHECK (ops >= 0),
    PRIMARY KEY (account, space, writer)
) STRICT;
PRAGMA user_version = 10;
