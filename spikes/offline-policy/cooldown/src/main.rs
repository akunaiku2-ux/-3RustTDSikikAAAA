#![forbid(unsafe_code)]

use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Time(u64);

#[derive(Clone, Copy)]
enum Outcome {
    Sent,
    FloodWait(u64),
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Blocked(Time),
    Sent,
}

// One conservative global lane, with no alternate account on FLOOD_WAIT.
// The persisted representation in this fixture is a deadline value, not a database.
struct Lane {
    retry_at: Time,
}

impl Lane {
    fn dispatch(&mut self, now: Time, send: impl FnOnce() -> Outcome) -> Step {
        if now.0 < self.retry_at.0 {
            return Step::Blocked(self.retry_at);
        }
        match send() {
            Outcome::Sent => Step::Sent,
            Outcome::FloodWait(seconds) => {
                self.retry_at = Time(now.0.saturating_add(seconds.max(1)));
                Step::Blocked(self.retry_at)
            }
        }
    }
}

fn main() {
    let mut outcomes = VecDeque::from([Outcome::FloodWait(901), Outcome::Sent]);
    let mut send = || match outcomes.pop_front() {
        Some(result) => result,
        None => panic!("unexpected transport invocation"),
    };
    let mut lane = Lane { retry_at: Time(0) };
    assert_eq!(lane.dispatch(Time(100), &mut send), Step::Blocked(Time(1001)));
    let mut restarted = Lane { retry_at: lane.retry_at };
    assert_eq!(restarted.dispatch(Time(99), &mut send), Step::Blocked(Time(1001)));
    assert_eq!(restarted.dispatch(Time(1000), &mut send), Step::Blocked(Time(1001)));
    assert_eq!(restarted.dispatch(Time(1001), &mut send), Step::Sent);
    assert!(outcomes.is_empty());
}
