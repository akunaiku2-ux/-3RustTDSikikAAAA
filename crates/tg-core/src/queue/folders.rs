use super::index::validate_title;
use super::{FolderEntry, Queue, QueueError, Space};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};

/// A folder chain deeper than this cannot come from this app; treat it as corrupt
/// instead of walking a crafted or damaged cycle forever.
const MAX_DEPTH: usize = 4096;

/// Result of an explicit folder delete. Files are never deleted by this operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FolderDelete {
    /// Direct children (files and sub-folders) moved up to the deleted folder's parent.
    pub children_moved: usize,
}

impl Queue {
    /// Delete one folder row in one account/room. Direct children keep their rows and
    /// move to the deleted folder's parent; sub-folder subtrees are left intact.
    /// Deleting a root folder therefore moves its children to the root. Files are
    /// never deleted, and nothing outside the requested scope is read or written.
    /// A folder whose stored parent is itself is refused as corrupt instead of
    /// guessing a repair. The title index is rebuilt in the same transaction.
    pub fn delete_folder(
        &mut self,
        space: Space,
        folder: i64,
    ) -> Result<FolderDelete, QueueError> {
        validate_scope(space, folder)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let parent = match folder_parent(&tx, space, folder)? {
            Some(parent) => parent,
            None => return Err(QueueError::InvalidInput),
        };
        if parent == Some(folder) {
            return Err(QueueError::CorruptState);
        }
        if let Some(parent) = parent {
            if folder_parent(&tx, space, parent)?.is_none() {
                return Err(QueueError::CorruptState);
            }
        }
        let moved = tx.execute(
            "UPDATE entries SET parent=?4
             WHERE account=?1 AND space=?2 AND parent=?3 AND object<>?3",
            params![space.account, space.room, folder, parent],
        )?;
        let removed = tx.execute(
            "DELETE FROM entries WHERE account=?1 AND space=?2 AND object=?3 AND is_folder=1",
            params![space.account, space.room, folder],
        )?;
        if removed != 1 {
            return Err(QueueError::CorruptState);
        }
        // `entries` only has insert/update title triggers; a row delete needs an
        // explicit rebuild so the folder title stops matching in search.
        tx.execute(
            "INSERT INTO entry_search (entry_search) VALUES ('rebuild')",
            [],
        )?;
        tx.commit()?;
        Ok(FolderDelete {
            children_moved: moved,
        })
    }

    /// Move a folder under another folder, or to the root with `None`, within the
    /// same account/room. The new parent must be an existing folder in that scope,
    /// and must not be the folder itself or one of its descendants. Moving to the
    /// current parent is accepted and changes nothing. Children keep their parents.
    pub fn move_folder(
        &mut self,
        space: Space,
        folder: i64,
        new_parent: Option<i64>,
    ) -> Result<(), QueueError> {
        validate_scope(space, folder)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if folder_parent(&tx, space, folder)?.is_none() {
            return Err(QueueError::InvalidInput);
        }
        if let Some(parent) = new_parent {
            if parent <= 0 || folder_parent(&tx, space, parent)?.is_none() {
                return Err(QueueError::InvalidInput);
            }
            // Walk up from the new parent: reaching the folder means a cycle.
            let mut cursor = Some(parent);
            let mut steps = 0usize;
            while let Some(current) = cursor {
                if current == folder {
                    return Err(QueueError::InvalidInput);
                }
                steps += 1;
                if steps > MAX_DEPTH {
                    return Err(QueueError::CorruptState);
                }
                cursor = match folder_parent(&tx, space, current)? {
                    Some(parent) => parent,
                    None => return Err(QueueError::CorruptState),
                };
            }
        }
        let changed = tx.execute(
            "UPDATE entries SET parent=?4
             WHERE account=?1 AND space=?2 AND object=?3 AND is_folder=1",
            params![space.account, space.room, folder, new_parent],
        )?;
        if changed != 1 {
            return Err(QueueError::InvalidInput);
        }
        tx.commit()?;
        Ok(())
    }

    /// Change the title of any indexed entry, file or folder. The existing title
    /// trigger maintains search, so the entry is found under its new name and no
    /// longer under the old one.
    pub fn rename_entry(&self, space: Space, object: i64, title: &str) -> Result<(), QueueError> {
        validate_title(space, object, title)?;
        let changed = self.db.execute(
            "UPDATE entries SET title=?4 WHERE account=?1 AND space=?2 AND object=?3",
            params![space.account, space.room, object, title],
        )?;
        if changed != 1 {
            return Err(QueueError::InvalidInput);
        }
        Ok(())
    }

    /// Folder chain from the root down to `folder`, inclusive. An entry that is not a
    /// folder, is in another scope, or has a parent chain that leaves the scope or
    /// does not end at the root is refused rather than rendered as a partial path.
    pub fn folder_path(&self, space: Space, folder: i64) -> Result<Vec<FolderEntry>, QueueError> {
        validate_scope(space, folder)?;
        let mut path: Vec<FolderEntry> = Vec::new();
        let mut cursor = Some(folder);
        while let Some(current) = cursor {
            if path.len() >= MAX_DEPTH {
                return Err(QueueError::CorruptState);
            }
            let (title, parent) = self
                .db
                .query_row(
                    "SELECT title, parent FROM entries
                     WHERE account=?1 AND space=?2 AND object=?3 AND is_folder=1",
                    params![space.account, space.room, current],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?)),
                )
                .optional()?
                .ok_or(QueueError::InvalidInput)?;
            if parent == Some(current) {
                return Err(QueueError::CorruptState);
            }
            path.push(FolderEntry {
                object: current,
                title,
                is_folder: true,
            });
            cursor = parent;
        }
        path.reverse();
        Ok(path)
    }
}

fn validate_scope(space: Space, object: i64) -> Result<(), QueueError> {
    if space.account <= 0 || space.room <= 0 || object <= 0 {
        return Err(QueueError::InvalidInput);
    }
    Ok(())
}

/// `Some(parent)` for an existing folder row (where the row's parent may be `None`),
/// `None` when no folder with that object exists in the scope.
fn folder_parent(
    tx: &Transaction<'_>,
    space: Space,
    folder: i64,
) -> Result<Option<Option<i64>>, QueueError> {
    Ok(tx
        .query_row(
            "SELECT parent FROM entries
             WHERE account=?1 AND space=?2 AND object=?3 AND is_folder=1",
            params![space.account, space.room, folder],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?)
}
