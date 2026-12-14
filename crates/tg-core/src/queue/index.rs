use super::{Queue, QueueError, Space};
use rusqlite::params;

#[derive(Debug, Eq, PartialEq)]
pub struct SearchHit {
    pub object: i64,
    pub title: String,
}

#[derive(Debug, Eq, PartialEq)]
pub struct FolderEntry {
    pub object: i64,
    pub title: String,
    pub is_folder: bool,
}

impl Queue {
    pub fn index_title(&self, space: Space, object: i64, title: &str) -> Result<(), QueueError> {
        validate_title(space, object, title)?;
        let changed = self.db.execute(
            "INSERT INTO entries (account, space, object, title) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (account, space, object) DO UPDATE SET title = excluded.title
             WHERE entries.is_folder=0",
            params![space.account, space.room, object, title],
        )?;
        changed_one(changed)
    }

    /// Return the first page of literal title matches within one space.
    pub fn search_titles(&self, space: Space, input: &str) -> Result<Vec<SearchHit>, QueueError> {
        self.search_titles_page(space, input, 0)
    }

    /// Return at most 50 matches ordered by object ID. Pass zero for the first
    /// page, then the last returned object ID using the same space and query.
    /// Pages are not a snapshot: reload from zero after changes to the index.
    pub fn search_titles_page(
        &self,
        space: Space,
        input: &str,
        after: i64,
    ) -> Result<Vec<SearchHit>, QueueError> {
        if space.account <= 0 || space.room <= 0 || input.len() > 256 || after < 0 {
            return Err(QueueError::InvalidInput);
        }
        let terms = input
            .split_whitespace()
            .map(|term| format!("\"{}\"", term.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" AND ");
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let mut query = self.db.prepare(
            "SELECT e.object, e.title FROM entry_search JOIN entries AS e ON e.row_id=entry_search.rowid
             WHERE entry_search MATCH ?1 AND e.account=?2 AND e.space=?3 AND e.object>?4
             ORDER BY e.object LIMIT 50",
        )?;
        let rows = query.query_map(params![terms, space.account, space.room, after], |row| {
            Ok(SearchHit {
                object: row.get(0)?,
                title: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

impl Queue {
    /// Parent is immutable for folders in this slice: cycles cannot be constructed.
    pub fn create_folder(
        &self,
        space: Space,
        object: i64,
        parent: Option<i64>,
        title: &str,
    ) -> Result<(), QueueError> {
        validate_title(space, object, title)?;
        let changed = self.db.execute(
            "INSERT INTO entries (account, space, object, title, parent, is_folder)
             SELECT ?1, ?2, ?3, ?4, ?5, 1
             WHERE ?5 IS NULL OR EXISTS (SELECT 1 FROM entries
                WHERE account=?1 AND space=?2 AND object=?5 AND is_folder=1)
             ON CONFLICT (account, space, object) DO NOTHING",
            params![space.account, space.room, object, title, parent],
        )?;
        changed_one(changed)
    }

    pub fn move_file(
        &self,
        space: Space,
        object: i64,
        parent: Option<i64>,
    ) -> Result<(), QueueError> {
        let changed = self.db.execute(
            "UPDATE entries SET parent=?4 WHERE account=?1 AND space=?2 AND object=?3
             AND is_folder=0 AND (?4 IS NULL OR EXISTS (SELECT 1 FROM entries
                WHERE account=?1 AND space=?2 AND object=?4 AND is_folder=1))",
            params![space.account, space.room, object, parent],
        )?;
        changed_one(changed)
    }

    /// One page of direct children. `None` is the root; pass the last object as the next cursor.
    pub fn list_children(
        &self,
        space: Space,
        parent: Option<i64>,
        after: i64,
    ) -> Result<Vec<FolderEntry>, QueueError> {
        if space.account <= 0 || space.room <= 0 || after < 0 || parent.is_some_and(|id| id <= 0) {
            return Err(QueueError::InvalidInput);
        }
        let mut query = self.db.prepare(
            "SELECT object, title, is_folder FROM entries
             WHERE account=?1 AND space=?2 AND parent IS ?3 AND object>?4 ORDER BY object LIMIT 50",
        )?;
        let rows = query.query_map(params![space.account, space.room, parent, after], |row| {
            Ok(FolderEntry {
                object: row.get(0)?,
                title: row.get(1)?,
                is_folder: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

pub(super) fn validate_title(space: Space, object: i64, title: &str) -> Result<(), QueueError> {
    if space.account <= 0
        || space.room <= 0
        || object <= 0
        || title.len() > 255
        || title.trim().is_empty()
        || title.chars().any(char::is_control)
    {
        return Err(QueueError::InvalidInput);
    }
    Ok(())
}

fn changed_one(changed: usize) -> Result<(), QueueError> {
    if changed == 1 {
        Ok(())
    } else {
        Err(QueueError::InvalidInput)
    }
}
