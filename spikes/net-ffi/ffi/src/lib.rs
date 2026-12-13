#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicU32, Ordering};

uniffi::setup_scaffolding!();

/// A synthetic DTO-shaped value to check the generated async Kotlin entry point.
#[uniffi::export]
pub async fn completed_bytes(done: i64, total: i64) -> i64 {
    if done >= 0 && done <= total { done } else { -1 }
}

static LIVE_READS: AtomicU32 = AtomicU32::new(0);

struct ReadLease;

impl Drop for ReadLease {
    fn drop(&mut self) {
        LIVE_READS.fetch_sub(1, Ordering::SeqCst);
    }
}

#[uniffi::export]
pub fn live_reads() -> u32 {
    LIVE_READS.load(Ordering::SeqCst)
}

#[uniffi::export]
pub async fn pending_read() {
    LIVE_READS.fetch_add(1, Ordering::SeqCst);
    let _lease = ReadLease;
    std::future::pending::<()>().await;
}
