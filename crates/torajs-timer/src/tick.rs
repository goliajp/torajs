//! One turn of the loop over the immediates and the timers, in bun's
//! order: first the immediates queued before the turn began, then the
//! timers due by the time the immediates are done. An immediate or a
//! timer set during the turn waits for the next one, so a callback that
//! keeps setting them cannot hold the loop in one turn, and the loop
//! polls its descriptors between turns.
//!
//! The turn is a small state machine kept in three atomics; the timer
//! source asks it what to run next ([`Turn::next`]).

use std::sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering};

/// Where a turn is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    /// Between turns.
    Idle = 0,
    /// Running the immediates queued when the turn began.
    Immediates = 1,
    /// Running the timers due at the cutoff.
    Timers = 2,
}

/// What the source runs next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Step {
    /// The immediate at the front of the queue.
    Immediate,
    /// The earliest timer, which is due.
    Timer,
    /// Nothing: the turn is over.
    End,
}

static PHASE: AtomicU8 = AtomicU8::new(Phase::Idle as u8);
static LEFT: AtomicUsize = AtomicUsize::new(0);
static CUTOFF: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub(crate) struct Turn {
    pub(crate) phase: Phase,
    /// Immediates of this turn not run yet.
    pub(crate) left: usize,
    /// The time the timers of this turn are due by.
    pub(crate) cutoff: u64,
}

impl Turn {
    #[cfg(test)]
    pub(crate) const fn new() -> Turn {
        Turn {
            phase: Phase::Idle,
            left: 0,
            cutoff: 0,
        }
    }

    pub(crate) fn take() -> Turn {
        let phase = match PHASE.load(Ordering::Relaxed) {
            0 => Phase::Idle,
            1 => Phase::Immediates,
            _ => Phase::Timers,
        };
        Turn {
            phase,
            left: LEFT.load(Ordering::Relaxed),
            cutoff: CUTOFF.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn put_back(self) {
        PHASE.store(self.phase as u8, Ordering::Relaxed);
        LEFT.store(self.left, Ordering::Relaxed);
        CUTOFF.store(self.cutoff, Ordering::Relaxed);
    }

    /// The next step, given the queue length (read when a turn begins),
    /// the earliest armed expiry, and the clock (read once a turn, when
    /// its immediates are done and some timer is armed: with none, the
    /// cutoff would have no reader).
    pub(crate) fn next(
        &mut self,
        queued: usize,
        earliest: Option<u64>,
        now: impl FnOnce() -> u64,
    ) -> Step {
        if self.phase == Phase::Idle {
            self.left = queued;
            self.phase = Phase::Immediates;
        }
        if self.phase == Phase::Immediates {
            if self.left > 0 {
                self.left -= 1;
                return Step::Immediate;
            }
            if earliest.is_none() {
                self.phase = Phase::Idle;
                return Step::End;
            }
            self.cutoff = now();
            self.phase = Phase::Timers;
        }
        if earliest.is_some_and(|when| when <= self.cutoff) {
            return Step::Timer;
        }
        self.phase = Phase::Idle;
        Step::End
    }
}
