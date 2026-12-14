//! Injected time fixtures for T6a races: a gate that blocks the FIRST
//! operation inside its locked transaction until the controller releases it,
//! and a counting clock for the SECOND operation. These are external
//! `SessionClock` seams, not production observation hooks.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::super::*;

/// First call announces entry (retained permit), then blocks on the release
/// channel; every successful call returns 1001, later calls never block.
pub(super) struct GateClock {
    pub(super) entered: tokio::sync::Notify,
    calls: AtomicUsize,
    rx: Mutex<Receiver<()>>,
}

impl GateClock {
    pub(super) fn pair() -> (Arc<Self>, Release) {
        let (tx, rx) = channel();
        (
            Arc::new(Self {
                entered: tokio::sync::Notify::new(),
                calls: AtomicUsize::new(0),
                rx: Mutex::new(rx),
            }),
            Release(Some(tx)),
        )
    }
}

impl SessionClock for GateClock {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        if self.calls.fetch_add(1, Ordering::SeqCst) == 0 {
            self.entered.notify_one();
            self.rx
                .lock()
                .map_err(|_| SessionClockError)?
                .recv_timeout(Duration::from_secs(10))
                .map_err(|_| SessionClockError)?;
        }
        Ok(1001)
    }
}

/// One-shot gate release: `open` sends exactly once; Drop sends if not yet
/// opened. A closed receiver never panics.
pub(super) struct Release(Option<Sender<()>>);

impl Release {
    pub(super) fn open(&mut self) {
        if let Some(tx) = self.0.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for Release {
    fn drop(&mut self) {
        self.open();
    }
}

/// Second-operation clock: counts every read (`SeqCst`); `fail` returns Err,
/// otherwise Ok(1002).
pub(super) struct CountingClock {
    fail: bool,
    reads: AtomicUsize,
}

impl CountingClock {
    pub(super) fn new(fail: bool) -> Self {
        Self {
            fail,
            reads: AtomicUsize::new(0),
        }
    }
    pub(super) fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

impl SessionClock for CountingClock {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if self.fail {
            Err(SessionClockError)
        } else {
            Ok(1002)
        }
    }
}
