use super::{Queue, QueueError, Space};
use rusqlite::params;

#[derive(Debug, Eq, PartialEq)]
pub struct SearchHit {
    pub object: i64,
    pub title: String,
}

impl Queue {
    pub fn index_title(&self, space: Space, object: i64, title: &str) -> Result<(), QueueError> {
        if space.account <= 0
            || space.room <= 0
            || object <= 0
            || title.len() > 255
            || title.trim().is_empty()
            || title.chars().any(char::is_control)
        {
            return Err(QueueError::InvalidInput);
        }
        self.db.execute(
            "INSERT INTO entries (account, space, object, title) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (account, space, object) DO UPDATE SET title = excluded.title",
            params![space.account, space.room, object, title],
        )?;
        Ok(())
    }

    pub fn search_titles(&self, space: Space, input: &str) -> Result<Vec<SearchHit>, QueueError> {
        if space.account <= 0 || space.room <= 0 || input.len() > 256 {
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
             WHERE entry_search MATCH ?1 AND e.account=?2 AND e.space=?3 ORDER BY e.object LIMIT 50",
        )?;
        let rows = query.query_map(params![terms, space.account, space.room], |row| {
            Ok(SearchHit {
                object: row.get(0)?,
                title: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
