use super::{Queue, QueueError, Space};
use rusqlite::{Transaction, TransactionBehavior, params};
use std::collections::{HashMap, HashSet};

/// Result of one scoped prune. Files are never deleted by this operation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TreePrune {
    /// Nested folders removed because they contained no entries.
    pub folders_removed: usize,
    /// Folders kept because they are not reachable from the root through folders.
    pub inconsistent_folders: usize,
}

impl Queue {
    /// Remove nested folders that no longer contain entries, innermost first, in one
    /// account/room. Root-level folders are never removed: an empty top-level folder
    /// may be intentional, while an empty nested folder is not represented in the UI.
    ///
    /// Folders that cannot be reached from the root through folder rows (parent missing,
    /// parent is a file, parent in another scope, or a cycle) are kept and counted, and
    /// their subtrees are left untouched. Files are never deleted or re-parented, so a
    /// file with a stale parent keeps its row and keeps its folder non-empty. Folder
    /// titles feed the FTS index, so the index is rebuilt in the same transaction.
    /// A removal is committed only when this returns `Ok`.
    pub fn prune_empty_folders(&mut self, space: Space) -> Result<TreePrune, QueueError> {
        if space.account <= 0 || space.room <= 0 {
            return Err(QueueError::InvalidInput);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let rows = load_entries(&tx, space)?;
        let folders: HashMap<i64, Option<i64>> = rows
            .iter()
            .filter(|row| row.is_folder)
            .map(|row| (row.object, row.parent))
            .collect();
        let anchored = anchored_folders(&folders);
        let inconsistent_folders = folders.len() - anchored.len();

        let mut children: HashMap<i64, usize> = folders.keys().map(|object| (*object, 0)).collect();
        for row in rows.iter().filter(|row| !row.is_folder) {
            if let Some(count) = row.parent.and_then(|parent| children.get_mut(&parent)) {
                *count += 1;
            }
        }
        for (&object, parent) in &folders {
            if let Some(count) = parent.and_then(|parent| children.get_mut(&parent)) {
                *count += 1;
            }
        }

        let mut removable: HashMap<i64, Option<i64>> = folders
            .iter()
            .filter(|(object, parent)| anchored.contains(object) && parent.is_some())
            .map(|(object, parent)| (*object, *parent))
            .collect();
        let mut removed: Vec<i64> = Vec::new();
        loop {
            let mut batch: Vec<i64> = removable
                .iter()
                .filter(|(object, _)| children.get(object).copied() == Some(0))
                .map(|(object, _)| *object)
                .collect();
            if batch.is_empty() {
                break;
            }
            batch.sort_unstable();
            for object in batch {
                let parent = removable.remove(&object).ok_or(QueueError::CorruptState)?;
                if let Some(parent) = parent {
                    let count = children.get_mut(&parent).ok_or(QueueError::CorruptState)?;
                    *count = count.saturating_sub(1);
                }
                removed.push(object);
            }
        }
        for object in &removed {
            let changed = tx.execute(
                "DELETE FROM entries WHERE account=?1 AND space=?2 AND object=?3 AND is_folder=1",
                params![space.account, space.room, object],
            )?;
            if changed != 1 {
                return Err(QueueError::CorruptState);
            }
        }
        if !removed.is_empty() {
            // The `entries` triggers maintain the index per row; a rebuild keeps it
            // consistent for the scope after a batch delete.
            tx.execute(
                "INSERT INTO entry_search (entry_search) VALUES ('rebuild')",
                [],
            )?;
        }
        tx.commit()?;
        Ok(TreePrune {
            folders_removed: removed.len(),
            inconsistent_folders,
        })
    }
}

struct Entry {
    object: i64,
    parent: Option<i64>,
    is_folder: bool,
}

fn load_entries(tx: &Transaction<'_>, space: Space) -> Result<Vec<Entry>, QueueError> {
    let mut query =
        tx.prepare("SELECT object, parent, is_folder FROM entries WHERE account=?1 AND space=?2")?;
    let rows = query.query_map(params![space.account, space.room], |row| {
        Ok(Entry {
            object: row.get(0)?,
            parent: row.get(1)?,
            is_folder: row.get(2)?,
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Folders reachable from the root through folder rows only.
fn anchored_folders(folders: &HashMap<i64, Option<i64>>) -> HashSet<i64> {
    let mut child_folders: HashMap<i64, Vec<i64>> = HashMap::new();
    let mut anchored = HashSet::new();
    let mut pending: Vec<i64> = Vec::new();
    for (&object, parent) in folders {
        match parent {
            None => {
                anchored.insert(object);
                pending.push(object);
            }
            Some(parent) => child_folders.entry(parent).or_default().push(object),
        }
    }
    while let Some(parent) = pending.pop() {
        for child in child_folders.remove(&parent).unwrap_or_default() {
            if anchored.insert(child) {
                pending.push(child);
            }
        }
    }
    anchored
}
