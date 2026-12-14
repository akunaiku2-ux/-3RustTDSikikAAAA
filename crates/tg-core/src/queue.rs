mod download;
mod folders;
mod index;
mod recovery;
mod snapshot;
mod status;
mod sync;
mod tree;
mod upload;
mod worker;

pub use download::{SavedByteRange, SavedDownload, SavedDownloadError};
pub use folders::FolderDelete;
pub use index::{FolderEntry, SearchHit};
pub use recovery::RecoveryStep;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
pub use snapshot::{SnapshotAudit, SnapshotPolicy, SnapshotReferencePage};
pub use status::QueueOverview;
use std::path::Path;
use std::sync::Arc;
pub use sync::{SyncKind, SyncOp, SyncSummary, validate_op as validate_sync_op};
pub use tree::TreePrune;
pub use upload::UploadStep;
use worker::{ClaimMode, Dispatch};
pub use worker::{SnapshotIdle, SnapshotTick};

const READY: i64 = 0;
const RUNNING: i64 = 1;
const DONE: i64 = 2;
const REVIEW: i64 = 3;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Space {
    pub account: i64,
    pub room: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JobState {
    Ready,
    Running,
    Done,
    NeedsReview,
    SourceBlocked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Job {
    pub id: i64,
    pub space: Space,
    pub object: i64,
    pub confirmed_parts: i64,
    pub state: JobState,
}

#[derive(Debug)]
pub struct Lease {
    job: Job,
    generation: i64,
    upload: bool,
    snapshot_key: Option<String>,
    owner: Arc<()>,
}

impl Lease {
    pub fn job(&self) -> Job {
        self.job
    }
}

#[derive(Debug)]
pub enum QueueError {
    InvalidInput,
    UnsupportedSchema,
    CorruptState,
    ClockRegressed,
    StaleLease,
    Storage(rusqlite::Error),
}

impl std::fmt::Display for QueueError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::InvalidInput => "invalid queue input",
            Self::UnsupportedSchema => "unsupported queue schema",
            Self::CorruptState => "corrupt queue state",
            Self::ClockRegressed => "queue clock moved backwards",
            Self::StaleLease => "lease no longer active",
            Self::Storage(_) => "queue storage failed",
        };
        f.write_str(message)
    }
}

impl std::error::Error for QueueError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Storage(error) => Some(error),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for QueueError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(error)
    }
}

/// Synchronous SQLite owner. Call from a blocking worker, never from Android's UI.
/// One global dispatch lane. Expired transfers require reconciliation unless the
/// current snapshot claim durably proves no store dispatch.
pub struct Queue {
    db: Connection,
    owner: Arc<()>,
}

impl Queue {
    pub fn open(path: &Path) -> Result<Self, QueueError> {
        let mut db = Connection::open(path)?;
        let schema = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version = schema.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))?;
        if !(0..=10).contains(&version) {
            return Err(QueueError::UnsupportedSchema);
        }
        if version == 0 {
            schema.execute_batch(include_str!("queue/schema.sql"))?;
        }
        if version <= 1 {
            schema.execute_batch(include_str!("queue/index.sql"))?;
        }
        if version <= 2 {
            schema.execute_batch(include_str!("queue/upload.sql"))?;
        }
        if version <= 3 {
            schema.execute_batch(include_str!("queue/folders.sql"))?;
        }
        if version <= 4 {
            schema.execute_batch(include_str!("queue/status.sql"))?;
        }
        if version <= 5 {
            schema.execute_batch(include_str!("queue/plan.sql"))?;
        }
        if version <= 6 {
            schema.execute_batch(include_str!("queue/snapshot.sql"))?;
        }
        if version <= 7 {
            schema.execute_batch(include_str!("queue/source-state.sql"))?;
        }
        if version <= 8 {
            schema.execute_batch(include_str!("queue/guarded-claim.sql"))?;
        }
        if version <= 9 {
            schema.execute_batch(include_str!("queue/sync.sql"))?;
        }
        schema.commit()?;
        let mode = db.query_row("PRAGMA journal_mode = WAL", [], |row| {
            row.get::<_, String>(0)
        })?;
        if mode != "wal" {
            return Err(QueueError::Storage(rusqlite::Error::InvalidQuery));
        }
        db.pragma_update(None, "synchronous", "FULL")?;
        Ok(Self {
            db,
            owner: Arc::new(()),
        })
    }

    pub fn enqueue(&self, space: Space, object: i64) -> Result<i64, QueueError> {
        if space.account <= 0 || space.room <= 0 || object <= 0 {
            return Err(QueueError::InvalidInput);
        }
        let id = self.db.query_row(
            "INSERT INTO jobs (account, space, object) VALUES (?1, ?2, ?3) RETURNING id",
            params![space.account, space.room, object],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    pub fn get(&self, space: Space, id: i64) -> Result<Option<Job>, QueueError> {
        let values = self.db.query_row(
            "SELECT object, checkpoint, state, source_blocked FROM jobs WHERE id=?1 AND account=?2 AND space=?3",
            params![id, space.account, space.room],
            |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)?, row.get::<_, bool>(3)?)),
        ).optional()?;
        values
            .map(|(object, confirmed_parts, state, blocked)| {
                Ok(Job {
                    id,
                    space,
                    object,
                    confirmed_parts,
                    state: job_state(state, blocked)?,
                })
            })
            .transpose()
    }

    pub fn claim(&mut self, now: i64, lease_seconds: i64) -> Result<Option<Lease>, QueueError> {
        match self.claim_at(now, lease_seconds, ClaimMode::Any)? {
            Dispatch::Claimed(lease) => Ok(Some(lease)),
            Dispatch::Idle(_) => Ok(None),
        }
    }

    fn claim_at(
        &mut self,
        now: i64,
        lease_seconds: i64,
        mode: ClaimMode,
    ) -> Result<Dispatch, QueueError> {
        let lease_until = deadline(now, lease_seconds)?;
        let owner = Arc::clone(&self.owner);
        let (tx, cooldown) = self.at_time(now)?;
        tx.execute(
            "UPDATE jobs SET state=CASE WHEN guarded_claim=1 AND store_started=0 THEN ?1 ELSE ?2 END,
             lease_until=NULL, guarded_claim=0 WHERE state=?3 AND lease_until<=?4",
            params![READY, REVIEW, RUNNING, now],
        )?;
        let dispatch = if now < cooldown || cooldown == i64::MAX {
            Dispatch::Idle(SnapshotIdle::CoolingDown { until: cooldown })
        } else if let Some(lease) = claim_one(&tx, lease_until, owner, mode)? {
            Dispatch::Claimed(lease)
        } else {
            Dispatch::Idle(worker::idle_reason(&tx)?)
        };
        tx.commit()?;
        Ok(dispatch)
    }

    /// Record exactly one more confirmed part; the active lease is checked atomically.
    pub fn confirm_part(&mut self, lease: &Lease, now: i64, count: i64) -> Result<(), QueueError> {
        self.check_owner(lease)?;
        if count <= 0 || lease.upload {
            return Err(QueueError::InvalidInput);
        }
        let (tx, _) = self.at_time(now)?;
        let changed = tx.execute(
            "UPDATE jobs SET checkpoint=?1 WHERE id=?2 AND generation=?3 AND state=?4
             AND lease_until>?5 AND checkpoint=?1-1",
            params![count, lease.job.id, lease.generation, RUNNING, now],
        )?;
        require_one(changed)?;
        tx.commit()?;
        Ok(())
    }

    pub fn finish(&mut self, lease: &Lease, now: i64) -> Result<(), QueueError> {
        self.check_owner(lease)?;
        if lease.upload {
            return Err(QueueError::InvalidInput);
        }
        let (tx, _) = self.at_time(now)?;
        change_lease(&tx, lease, now, DONE)?;
        tx.commit()?;
        Ok(())
    }

    /// Only use for an explicit provider refusal (no ambiguous publication).
    /// Slot and deadline are committed together, so another account cannot bypass the wait.
    pub fn flood_wait(&mut self, lease: &Lease, now: i64, seconds: i64) -> Result<(), QueueError> {
        self.check_owner(lease)?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        record_refusal_hold(&tx, now, seconds)?;
        // Persist the provider wait even if the lease expired during the call.
        tx.execute(
            "UPDATE jobs SET state=?1, lease_until=NULL, guarded_claim=0
             WHERE id=?2 AND generation=?3 AND state IN (?4, ?5)",
            params![READY, lease.job.id, lease.generation, RUNNING, REVIEW],
        )?;
        tx.commit()?;
        Ok(())
    }

    fn check_owner(&self, lease: &Lease) -> Result<(), QueueError> {
        if Arc::ptr_eq(&self.owner, &lease.owner) {
            Ok(())
        } else {
            Err(QueueError::StaleLease)
        }
    }

    fn at_time(&mut self, now: i64) -> Result<(Transaction<'_>, i64), QueueError> {
        if now < 0 {
            return Err(QueueError::InvalidInput);
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (cooldown, previous) = tx.query_row(
            "SELECT cooldown_until, last_clock FROM gate WHERE singleton=1",
            [],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )?;
        if now < previous {
            return Err(QueueError::ClockRegressed);
        }
        tx.execute("UPDATE gate SET last_clock=?1 WHERE singleton=1", [now])?;
        Ok((tx, cooldown))
    }
}

/// Provider refusals are evidence even if another connection advanced the clock
/// after this response was sampled. Start the full hold no earlier than that clock;
/// ordinary claims and result transitions still reject a regressing clock.
fn record_refusal_hold(tx: &Transaction<'_>, now: i64, seconds: i64) -> Result<(), QueueError> {
    if now < 0 || seconds <= 0 {
        return Err(QueueError::InvalidInput);
    }
    let previous = tx.query_row("SELECT last_clock FROM gate WHERE singleton=1", [], |row| {
        row.get::<_, i64>(0)
    })?;
    let observed = now.max(previous);
    let until = observed.saturating_add(seconds);
    require_one(tx.execute(
        "UPDATE gate SET last_clock=?1, cooldown_until=MAX(cooldown_until, ?2) WHERE singleton=1",
        params![observed, until],
    )?)
}

fn job_state(state: i64, blocked: bool) -> Result<JobState, QueueError> {
    if blocked {
        return if state == READY {
            Ok(JobState::SourceBlocked)
        } else {
            Err(QueueError::CorruptState)
        };
    }
    match state {
        READY => Ok(JobState::Ready),
        RUNNING => Ok(JobState::Running),
        DONE => Ok(JobState::Done),
        REVIEW => Ok(JobState::NeedsReview),
        _ => Err(QueueError::CorruptState),
    }
}

fn deadline(now: i64, seconds: i64) -> Result<i64, QueueError> {
    if now < 0 || seconds <= 0 {
        return Err(QueueError::InvalidInput);
    }
    now.checked_add(seconds).ok_or(QueueError::InvalidInput)
}

fn claim_one(
    tx: &Transaction<'_>,
    lease_until: i64,
    owner: Arc<()>,
    mode: ClaimMode,
) -> Result<Option<Lease>, QueueError> {
    let lease = tx
        .query_row(
            "UPDATE jobs SET state=?1, lease_until=?2, generation=generation+1, store_started=0,
         guarded_claim=(snapshot_key IS NOT NULL)
         WHERE id=(SELECT id FROM jobs WHERE state=?3 AND source_blocked=0 ORDER BY id LIMIT 1)
         AND (NOT ?5 OR snapshot_key IS NOT NULL)
         AND NOT EXISTS (SELECT 1 FROM jobs WHERE state IN (?1, ?4))
         RETURNING id, account, space, object, checkpoint, generation,
                   upload_plan IS NOT NULL, snapshot_key",
            params![
                RUNNING,
                lease_until,
                READY,
                REVIEW,
                mode == ClaimMode::SnapshotOnly
            ],
            |row| {
                Ok(Lease {
                    job: Job {
                        id: row.get(0)?,
                        space: Space {
                            account: row.get(1)?,
                            room: row.get(2)?,
                        },
                        object: row.get(3)?,
                        confirmed_parts: row.get(4)?,
                        state: JobState::Running,
                    },
                    generation: row.get(5)?,
                    upload: row.get(6)?,
                    snapshot_key: row.get(7)?,
                    owner: Arc::clone(&owner),
                })
            },
        )
        .optional()?;
    Ok(lease)
}

fn change_lease(
    tx: &Transaction<'_>,
    lease: &Lease,
    now: i64,
    state: i64,
) -> Result<(), QueueError> {
    require_one(tx.execute(
        "UPDATE jobs SET state=?1, lease_until=NULL, guarded_claim=0
         WHERE id=?2 AND generation=?3 AND state=?4
         AND lease_until>?5",
        params![state, lease.job.id, lease.generation, RUNNING, now],
    )?)
}

fn require_one(changed: usize) -> Result<(), QueueError> {
    if changed == 1 {
        Ok(())
    } else {
        Err(QueueError::StaleLease)
    }
}
