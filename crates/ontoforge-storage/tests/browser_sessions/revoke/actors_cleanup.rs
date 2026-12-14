//! T6a task-cleanup seam: every spawned actor handle is consumed through
//! `join_task`, which encodes join outcome instead of panicking so callers
//! can always release gates and join remaining handles before asserting.

use std::time::Duration;

/// Closed outcome of joining a spawned task. A cancelled task whose
/// cancellation was awaited inside `cancel` is `TimedOut`; one that still
/// did not settle is `CancelTimedOut`. Neither is a success.
pub(super) enum Joined<T> {
    Value(T),
    Failed,
    TimedOut,
    CancelTimedOut,
}

/// Joins `task` for up to `wait`; on timeout requests abort and awaits the
/// cancellation for up to `cancel`, never panicking and never silently
/// dropping a live handle.
pub(super) async fn join_task<T>(
    mut task: tokio::task::JoinHandle<T>,
    wait: Duration,
    cancel: Duration,
) -> Joined<T> {
    match tokio::time::timeout(wait, &mut task).await {
        Ok(Ok(value)) => Joined::Value(value),
        Ok(Err(_)) => Joined::Failed,
        Err(_) => {
            task.abort();
            match tokio::time::timeout(cancel, &mut task).await {
                Ok(_) => Joined::TimedOut,
                Err(_) => Joined::CancelTimedOut,
            }
        }
    }
}

mod smoke {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    /// Deterministic cleanup proof on a test-owned pending task: wait
    /// timeout -> abort -> awaited cancellation -> destructor ran.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn join_task_cancels_pending() {
        struct DropGuard(Arc<AtomicBool>);
        impl Drop for DropGuard {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }
        let dropped = Arc::new(AtomicBool::new(false));
        let started = Arc::new(tokio::sync::Notify::new());
        let task = {
            let dropped = dropped.clone();
            let started = started.clone();
            tokio::spawn(async move {
                let _guard = DropGuard(dropped);
                started.notify_one();
                std::future::pending::<()>().await;
            })
        };
        let started_seen = tokio::time::timeout(Duration::from_secs(1), started.notified())
            .await
            .is_ok();
        let joined = join_task(task, Duration::from_millis(10), Duration::from_secs(1)).await;
        assert!(started_seen, "pending task must start");
        assert!(
            matches!(joined, Joined::TimedOut),
            "wait timeout must abort and await cancellation"
        );
        assert!(
            dropped.load(Ordering::SeqCst),
            "cancelled task must drop its guard"
        );
    }
}
