use super::{Queue, QueueError, Space};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use std::collections::BTreeSet;

/// One field of the sync model. Title and parent are independent LWW fields;
/// presence carries tombstones so a stale replay can never resurrect an object.
const TITLE: i64 = 1;
const PARENT: i64 = 2;
const PRESENCE: i64 = 3;

const PUT: i64 = 1;
const RENAME: i64 = 2;
const MOVE: i64 = 3;
const DELETE: i64 = 4;

/// One operation from a space's opaque sync log. The same `op_id` may arrive many
/// times; only the first copy is recorded.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyncOp {
    /// Target object. Positive; the same ID in another account/room is a different object.
    pub object: i64,
    pub op_id: [u8; 16],
    pub writer: [u8; 32],
    /// Hybrid logical clock value. Must be positive; ties fall back to `writer`.
    pub hlc: i64,
    pub kind: SyncKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SyncKind {
    /// Create or overwrite an object as a file or folder with this title at the root.
    Put { title: String, is_folder: bool },
    /// Change the title only. A rename never resurrects a tombstone.
    Rename { title: String },
    /// Change the parent only. `None` is the root; a rename never moves.
    Move { parent: Option<i64> },
    /// Tombstone the object. A later Put with a higher clock is the only resurrection.
    Delete,
}

/// What one batch did. Counts are per call, never persisted.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SyncSummary {
    /// Operations newly recorded and currently visible in `entries`.
    pub applied: usize,
    /// Operations superseded by a higher (hlc, writer) stamp on every field they set.
    pub superseded: usize,
    /// Operations already present in the log, skipped without re-applying.
    pub duplicates: usize,
    /// Distinct objects whose `entries` row was written, updated or removed.
    pub projected: usize,
}

impl Queue {
    /// Apply a batch of sync operations for one account/room in a single transaction.
    /// The result depends only on the set of operations, not their order: every field
    /// keeps the highest `(hlc, writer)` stamp, and an invalid operation rejects the
    /// whole batch without changing the log or the index.
    pub fn apply_sync_ops(
        &mut self,
        space: Space,
        ops: &[SyncOp],
    ) -> Result<SyncSummary, QueueError> {
        if space.account <= 0 || space.room <= 0 {
            return Err(QueueError::InvalidInput);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut summary = SyncSummary::default();
        let mut touched: BTreeSet<i64> = BTreeSet::new();
        let mut frontiers: Vec<([u8; 32], i64)> = Vec::new();

        for op in ops {
            validate_op(op)?;
            if seen(&tx, space, &op.op_id)? {
                summary.duplicates += 1;
                continue;
            }
            let applied = apply_one(&tx, space, op)?;
            record_frontier(&mut frontiers, op.writer, op.hlc);
            if applied {
                summary.applied += 1;
            } else {
                summary.superseded += 1;
            }
            touched.insert(op.object);
        }
        for object in &touched {
            if project(&tx, space, *object)? {
                summary.projected += 1;
            }
        }
        for (writer, hlc) in frontiers {
            advance_frontier(&tx, space, &writer, hlc)?;
        }
        tx.commit()?;
        Ok(summary)
    }

    /// Highest hybrid clock accepted for this writer in this space, or zero.
    pub fn sync_frontier(&self, space: Space, writer: &[u8; 32]) -> Result<i64, QueueError> {
        if space.account <= 0 || space.room <= 0 {
            return Err(QueueError::InvalidInput);
        }
        Ok(self
            .db
            .query_row(
                "SELECT through FROM sync_checkpoints
                 WHERE account=?1 AND space=?2 AND writer=?3",
                params![space.account, space.room, &writer[..]],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
            .unwrap_or(0))
    }
}

fn validate_op(op: &SyncOp) -> Result<(), QueueError> {
    if op.hlc <= 0 || op.object <= 0 {
        return Err(QueueError::InvalidInput);
    }
    match &op.kind {
        SyncKind::Put { title, .. } | SyncKind::Rename { title } => validate_title(title),
        SyncKind::Move { parent } => {
            if let Some(parent) = parent {
                if *parent <= 0 || *parent == op.object {
                    return Err(QueueError::InvalidInput);
                }
            }
            Ok(())
        }
        SyncKind::Delete => Ok(()),
    }
}

fn validate_title(title: &str) -> Result<(), QueueError> {
    if title.len() > 255 || title.trim().is_empty() || title.chars().any(char::is_control) {
        return Err(QueueError::InvalidInput);
    }
    Ok(())
}

fn seen(tx: &Transaction<'_>, space: Space, op_id: &[u8; 16]) -> Result<bool, QueueError> {
    Ok(tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM sync_ops
             WHERE account=?1 AND space=?2 AND op_id=?3)",
        params![space.account, space.room, &op_id[..]],
        |row| row.get::<_, bool>(0),
    )?)
}

fn record_frontier(frontiers: &mut Vec<([u8; 32], i64)>, writer: [u8; 32], hlc: i64) {
    match frontiers.iter_mut().find(|(known, _)| *known == writer) {
        Some((_, through)) => *through = (*through).max(hlc),
        None => frontiers.push((writer, hlc)),
    }
}

fn advance_frontier(
    tx: &Transaction<'_>,
    space: Space,
    writer: &[u8; 32],
    hlc: i64,
) -> Result<(), QueueError> {
    tx.execute(
        "INSERT INTO sync_checkpoints (account, space, writer, through)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (account, space, writer)
         DO UPDATE SET through = MAX(through, excluded.through)",
        params![space.account, space.room, &writer[..], hlc],
    )?;
    Ok(())
}

fn apply_one(tx: &Transaction<'_>, space: Space, op: &SyncOp) -> Result<bool, QueueError> {
    let kind = match &op.kind {
        SyncKind::Put { .. } => PUT,
        SyncKind::Rename { .. } => RENAME,
        SyncKind::Move { .. } => MOVE,
        SyncKind::Delete => DELETE,
    };
    tx.execute(
        "INSERT INTO sync_ops (account, space, op_id, writer, hlc, kind, object, applied)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0)",
        params![
            space.account,
            space.room,
            &op.op_id[..],
            &op.writer[..],
            op.hlc,
            kind,
            op.object
        ],
    )?;
    let all_won = match &op.kind {
        SyncKind::Put { title, is_folder } => {
            let won_object = set_object(tx, space, op, *is_folder)?;
            let won_title = set_field(
                tx,
                space,
                op,
                Field {
                    id: TITLE,
                    title: Some(title.as_str()),
                    parent: None,
                    present: None,
                },
            )?;
            let won_present = set_field(
                tx,
                space,
                op,
                Field {
                    id: PRESENCE,
                    title: None,
                    parent: None,
                    present: Some(1),
                },
            )?;
            won_object && won_title && won_present
        }
        SyncKind::Rename { title } => set_field(
            tx,
            space,
            op,
            Field {
                id: TITLE,
                title: Some(title.as_str()),
                parent: None,
                present: None,
            },
        )?,
        SyncKind::Move { parent } => set_field(
            tx,
            space,
            op,
            Field {
                id: PARENT,
                title: None,
                parent: Some(*parent),
                present: None,
            },
        )?,
        SyncKind::Delete => set_field(
            tx,
            space,
            op,
            Field {
                id: PRESENCE,
                title: None,
                parent: None,
                present: Some(0),
            },
        )?,
    };
    tx.execute(
        "UPDATE sync_ops SET applied=?1 WHERE account=?2 AND space=?3 AND op_id=?4",
        params![all_won, space.account, space.room, &op.op_id[..]],
    )?;
    Ok(all_won)
}

struct Field<'a> {
    id: i64,
    title: Option<&'a str>,
    parent: Option<Option<i64>>,
    present: Option<i64>,
}

/// LWW per field: replace the stored stamp only when `(hlc, writer)` is strictly
/// greater, or when the field has no stamp yet. Returns whether this op holds it.
fn set_field(
    tx: &Transaction<'_>,
    space: Space,
    op: &SyncOp,
    field: Field<'_>,
) -> Result<bool, QueueError> {
    let current: Option<(i64, Vec<u8>)> = tx
        .query_row(
            "SELECT hlc, writer FROM sync_fields
             WHERE account=?1 AND space=?2 AND object=?3 AND field=?4",
            params![space.account, space.room, op.object, field.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let wins = match &current {
        None => true,
        Some((hlc, writer)) => beats(op.hlc, &op.writer, *hlc, writer),
    };
    if wins {
        tx.execute(
            "INSERT INTO sync_fields
                (account, space, object, field, hlc, writer, title, parent, present)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (account, space, object, field) DO UPDATE SET
                hlc=excluded.hlc, writer=excluded.writer, title=excluded.title,
                parent=excluded.parent, present=excluded.present",
            params![
                space.account,
                space.room,
                op.object,
                field.id,
                op.hlc,
                &op.writer[..],
                field.title,
                field.parent.flatten(),
                field.present
            ],
        )?;
    }
    Ok(wins)
}

fn set_object(
    tx: &Transaction<'_>,
    space: Space,
    op: &SyncOp,
    is_folder: bool,
) -> Result<bool, QueueError> {
    let current: Option<(i64, Vec<u8>)> = tx
        .query_row(
            "SELECT hlc, writer FROM sync_objects
             WHERE account=?1 AND space=?2 AND object=?3",
            params![space.account, space.room, op.object],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let wins = match &current {
        None => true,
        Some((hlc, writer)) => beats(op.hlc, &op.writer, *hlc, writer),
    };
    if wins {
        tx.execute(
            "INSERT INTO sync_objects (account, space, object, is_folder, hlc, writer)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (account, space, object) DO UPDATE SET
                is_folder=excluded.is_folder, hlc=excluded.hlc, writer=excluded.writer",
            params![
                space.account,
                space.room,
                op.object,
                is_folder,
                op.hlc,
                &op.writer[..]
            ],
        )?;
    }
    Ok(wins)
}

/// Total order over stamps: higher clock wins, and equal clocks fall to the higher
/// writer bytes. Deterministic across machines and independent of arrival order.
fn beats(hlc: i64, writer: &[u8; 32], current_hlc: i64, current_writer: &[u8]) -> bool {
    (hlc, &writer[..]) > (current_hlc, current_writer)
}

/// Recompute the `entries` row for one object from its winning stamps.
/// Returns whether the row changed something visible.
fn project(tx: &Transaction<'_>, space: Space, object: i64) -> Result<bool, QueueError> {
    let present: Option<i64> = field_value(tx, space, object, PRESENCE, "present")?;
    let title: Option<String> = field_value(tx, space, object, TITLE, "title")?;
    let parent = field_parent(tx, space, object)?;
    let is_folder: Option<bool> = tx
        .query_row(
            "SELECT is_folder FROM sync_objects
             WHERE account=?1 AND space=?2 AND object=?3",
            params![space.account, space.room, object],
            |row| row.get::<_, bool>(0),
        )
        .optional()?;
    let visible = present == Some(1) && title.is_some() && is_folder.is_some();
    let existing = tx
        .query_row(
            "SELECT title, parent, is_folder FROM entries
             WHERE account=?1 AND space=?2 AND object=?3",
            params![space.account, space.room, object],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    row.get::<_, bool>(2)?,
                ))
            },
        )
        .optional()?;
    if !visible {
        if existing.is_some() {
            tx.execute(
                "DELETE FROM entries WHERE account=?1 AND space=?2 AND object=?3",
                params![space.account, space.room, object],
            )?;
            rebuild_index(tx)?;
            return Ok(true);
        }
        return Ok(false);
    }
    let title = title.ok_or(QueueError::CorruptState)?;
    let is_folder = is_folder.ok_or(QueueError::CorruptState)?;
    let parent = match parent {
        Some(parent) if parent <= 0 => None,
        other => other,
    };
    if existing == Some((title.clone(), parent, is_folder)) {
        return Ok(false);
    }
    tx.execute(
        "INSERT INTO entries (account, space, object, title, parent, is_folder)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (account, space, object) DO UPDATE SET
            title=excluded.title, parent=excluded.parent, is_folder=excluded.is_folder",
        params![
            space.account,
            space.room,
            object,
            title,
            parent,
            is_folder
        ],
    )?;
    Ok(true)
}

fn field_value<T: rusqlite::types::FromSql>(
    tx: &Transaction<'_>,
    space: Space,
    object: i64,
    field: i64,
    column: &str,
) -> Result<Option<T>, QueueError> {
    let sql = format!(
        "SELECT {column} FROM sync_fields
         WHERE account=?1 AND space=?2 AND object=?3 AND field=?4"
    );
    let values: Option<Option<T>> = tx
        .query_row(
            &sql,
            params![space.account, space.room, object, field],
            |row| row.get::<_, Option<T>>(0),
        )
        .optional()?;
    Ok(values.flatten())
}

/// `Some(parent)` when a parent stamp exists (the value itself may be `None` = root).
fn field_parent(
    tx: &Transaction<'_>,
    space: Space,
    object: i64,
) -> Result<Option<i64>, QueueError> {
    let row: Option<Option<i64>> = tx
        .query_row(
            "SELECT parent FROM sync_fields
             WHERE account=?1 AND space=?2 AND object=?3 AND field=?4",
            params![space.account, space.room, object, PARENT],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?;
    Ok(row.flatten())
}

fn rebuild_index(tx: &Transaction<'_>) -> Result<(), QueueError> {
    tx.execute(
        "INSERT INTO entry_search (entry_search) VALUES ('rebuild')",
        [],
    )?;
    Ok(())
}
