CREATE TABLE entries (
    row_id INTEGER PRIMARY KEY,
    account INTEGER NOT NULL CHECK (account > 0),
    space INTEGER NOT NULL CHECK (space > 0),
    object INTEGER NOT NULL CHECK (object > 0),
    title TEXT NOT NULL,
    UNIQUE (account, space, object)
) STRICT;
CREATE VIRTUAL TABLE entry_search USING fts5(title, content='entries', content_rowid='row_id');
CREATE TRIGGER entry_insert AFTER INSERT ON entries BEGIN
    INSERT INTO entry_search (rowid, title) VALUES (new.row_id, new.title);
END;
CREATE TRIGGER entry_update AFTER UPDATE OF title ON entries BEGIN
    INSERT INTO entry_search (entry_search, rowid, title) VALUES('delete', old.row_id, old.title);
    INSERT INTO entry_search (rowid, title) VALUES (new.row_id, new.title);
END;
PRAGMA user_version = 2;
