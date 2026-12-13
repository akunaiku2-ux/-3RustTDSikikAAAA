#![forbid(unsafe_code)]

uniffi::setup_scaffolding!();

/// A synthetic DTO-shaped value to check the generated async Kotlin entry point.
#[uniffi::export]
pub async fn completed_bytes(done: i64, total: i64) -> i64 {
    if done >= 0 && done <= total { done } else { -1 }
}
