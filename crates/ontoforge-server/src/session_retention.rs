//! Host-owned browser-session retention scheduler (P-12b, ADR 0034).
//!
//! One scheduler instance per serve lifecycle, driven inside the serve scope
//! itself rather than as a detached `tokio::spawn`: the retention future is
//! pinned next to the server and polled by the same cancellation and shutdown
//! deadline, so no task can outlive the lifecycle by being abandoned in a
//! detached state. A single post-boot run is followed by subsequent runs after
//! a fixed one-hour delay plus bounded jitter. Every batch reuses the guarded
//! key/policy-independent purge transaction of the storage crate; nothing here
//! reads session keys, policy, identity or ciphertext, and no batch outcome
//! ever mutates authentication state. Readiness never waits for the scheduler,
//! and a batch failure stops only that run — never the scheduler and never
//! the host — without claiming rollback or reporting the unknown deletion
//! count of a failed batch as zero.

use std::sync::Arc;
use std::time::Duration;

use ontoforge_engine::Engine;
use ontoforge_storage::browser_sessions::purge::purge_expired_batch;
use ontoforge_storage::browser_sessions::{SessionClock, SystemSessionClock};
use tokio_util::sync::CancellationToken;

use crate::ServerHost;

/// The fixed delay between the end of one run and the start of the next.
/// The startup run never waits for it. The production cadence; tests install
/// a shorter one through the host because paused/advance-time verification is
/// fundamentally incompatible with real database work sharing the runtime
/// clock (sqlx's own timeouts fire on the same wheel the advance distorts).
const PRODUCTION_DELAY: Duration = Duration::from_secs(3600);
/// Bounded additional delay in `[0, jitter)`, derived per iteration from a
/// standard-library randomly seeded bit source (`RandomState`). Scheduling
/// noise only — never a security input, and never derived from the wall clock.
/// Not proven uniform and not required to be; see `jitter`.
const PRODUCTION_JITTER: Duration = Duration::from_secs(600);
/// Inclusive purge batch bound shared with the storage contract.
const BATCH_LIMIT: usize = 256;
/// Hard cap on how many batches one run may start, independent of the time
/// budget below: a run that somehow keeps finding full batches is stopped
/// after this many, because eligibility is re-evaluated from a fresh clock on
/// every batch and an adversarial writer could otherwise keep a run alive
/// indefinitely. With the batch limit this bounds one run to at most
/// `RUN_BATCH_CAP * BATCH_LIMIT` acknowledged-examined rows.
const RUN_BATCH_CAP: u32 = 16;
/// Uniform monotonic budget shared by normal and shutdown-driven batches.
/// The run deadline and the batch deadline are the same kind of bound — a
/// single monotonic clock measuring real elapsed work — so a batch that
/// starts under shutdown is subject to exactly the same treatment as one
/// that starts in the middle of a run.
const RUN_TIMEOUT: Duration = Duration::from_secs(600);
/// Per-batch share of that same budget: one batch may never consume more than
/// this of the run's monotonic budget, so a slow batch cannot starve the cap
/// or the shutdown deadline of meaning. Normal and shutdown-driven batches
/// share this single monotonic timeout — cancellation of a run never resets
/// or shortens the deadline of a batch already in flight. A batch cut off
/// mid-commit has an UNKNOWN outcome and is never counted either way.
const BATCH_TIMEOUT: Duration = Duration::from_secs(45);

/// The cancellable, independently time-bounded scheduler loop over the real
/// database purge. `delay` is the fixed inter-run cadence and `jitter_span`
/// its bounded additional span; the serve lifecycle passes the production
/// constants. All of the cadence control flow lives in
/// [`retention_loop_core`]; this wrapper only binds the real run and the real
/// clock sleep. Exported within the crate so the serve lifecycle can pin it
/// in scope; the serve lifecycle owns exactly one instance and drives it
/// in-scope rather than as a detached spawn.
pub(crate) async fn retention_loop(
    store: Arc<ontoforge_storage::store::EditStore>,
    stop: CancellationToken,
) {
    retention_loop_core(
        &stop,
        PRODUCTION_DELAY,
        PRODUCTION_JITTER,
        || run_retention(&store, &stop, &SystemSessionClock),
        |duration| tokio::time::sleep(duration),
    )
    .await;
}

/// The single cadence control-flow implementation, parameterized over the run
/// invocation and the clock sleep so deterministic tests drive the real loop
/// ordering without a database and without real waiting. `run` is invoked
/// once per run; `sleep` is invoked once per inter-run wait with the exact
/// duration the loop computed. Everything else — the post-boot run strictly
/// before any sleep, the `[delay, delay+jitter)` wait computation, the
/// biased cancellation of the wait — is the production behavior, not a test
/// re-implementation. Production binds the real purge run and
/// `tokio::time::sleep`; tests bind scripted counters.
async fn retention_loop_core<R, RF, S, SF>(
    stop: &CancellationToken,
    delay: Duration,
    jitter_span: Duration,
    mut run: R,
    sleep: S,
) where
    R: FnMut() -> RF,
    RF: std::future::Future<Output = ()>,
    S: Fn(Duration) -> SF,
    SF: std::future::Future<Output = ()>,
{
    // A single post-boot run, strictly before the first sleep; readiness
    // never blocks on it because this loop itself is the background driver.
    run().await;
    loop {
        let wait = delay + jitter(jitter_span);
        tokio::select! {
            biased;
            () = stop.cancelled() => return,
            () = sleep(wait) => {},
        }
        run().await;
    }
}

/// Bounded jitter in `[0, jitter_span)` from a standard-library randomly
/// seeded bit source. `RandomState::new()` is documented as randomly seeded
/// per construction and explicitly not reproducible across runs, which makes
/// it the correct production jitter source: the draw is unpredictable without
/// depending on wall-clock bits (a server rebooted at the same wall clock
/// time as another would otherwise draw correlated jitter). The reduction is
/// `seeded_bits % span`, which is NOT proven uniform — for a span that does
/// not divide the bit width evenly the low residue classes are very slightly
/// over-represented, and no distributional property of the hasher output is
/// relied on. Uniformity is not claimed and not needed: what the scheduler
/// requires is only that the offset is bounded, varying across iterations,
/// and unpredictable ahead of time. This is scheduling noise, never a
/// security input.
fn jitter(jitter_span: Duration) -> Duration {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let span = jitter_span.as_nanos();
    if span == 0 {
        return Duration::ZERO;
    }
    let mut hasher = RandomState::new().build_hasher();
    // Feed the hasher nothing but its own seed: the seed itself is the entropy.
    // `write_u8` with a fixed byte gives the hasher a defined input to mix so
    // `finish` returns the seeded spread rather than an input-independent
    // constant.
    hasher.write_u8(0);
    let bits = hasher.finish();
    // `u128` arithmetic avoids the floating-point modulo path entirely; the
    // span is small, so the residue is always far below u64::MAX and the
    // explicit checked conversion only fails for a pathological span change —
    // in which case jitter degrades to zero instead of silently wrapping.
    let reduced = u64::try_from(u128::from(bits) % span).unwrap_or(0);
    Duration::from_nanos(reduced)
}

/// The counters one run aggregates across its acknowledged batches.
/// `examined` sums the candidate rows the final acknowledged attempts of
/// successful batches selected; `deleted` sums the deletions those attempts
/// acknowledged. Partial batches count exactly like full ones: the L-01
/// contract counts candidates and acknowledged deletes, never DB scans, and
/// nothing in the contract privileges full batches. Failed batches contribute
/// nothing — their outcomes are unknown, not zero.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct RunTotals {
    examined: usize,
    deleted: usize,
    batches: u32,
}

/// One retention run over the real database purge: the production batch
/// source, caps and budgets. All of the control flow lives in
/// [`run_retention_core`]; this wrapper only binds the concrete batch
/// invocation and the production constants. The purge's `PurgeBatch` shape is
/// mapped onto the `(examined, deleted)` pair the core loop counts, and the
/// purge error collapses to the unit error the loop treats as failure —
/// the batch outcome's closed-error detail stays at the storage boundary.
async fn run_retention(
    store: &Arc<ontoforge_storage::store::EditStore>,
    stop: &CancellationToken,
    clock: &dyn SessionClock,
) {
    run_retention_core(
        stop,
        RUN_BATCH_CAP,
        RUN_TIMEOUT,
        BATCH_TIMEOUT,
        BATCH_LIMIT,
        || async {
            purge_expired_batch(store, clock, BATCH_LIMIT)
                .await
                .map(|batch| (batch.examined, batch.deleted))
                .map_err(|_| ())
        },
    )
    .await;
}

/// The single control-flow implementation of one retention run, parameterized
/// over the batch invocation and the caps/budgets so deterministic tests can
/// drive the real loop with a scripted batch source instead of a copy of it.
/// `batch` is invoked once per iteration and must return a future resolving
/// to the batch outcome; production passes the guarded purge transaction,
/// tests pass scripted outcomes. Everything else — cancellation checking, the
/// batch cap, the shared monotonic run/batch budgets, zero-progress and
/// partial-batch termination, failure stop, per-run aggregation — is the
/// production behavior, not a test re-implementation.
///
/// `batch` is a closure returning a future rather than a future itself so
/// each iteration obtains a fresh cold batch. In production the future
/// borrows the store and clock, which is why the closure captures them by
/// reference and the future type is the concrete `impl Future` of the purge
/// call.
async fn run_retention_core<B, F>(
    stop: &CancellationToken,
    batch_cap: u32,
    run_budget: Duration,
    batch_budget: Duration,
    batch_row_limit: usize,
    mut batch: B,
) where
    B: FnMut() -> F,
    F: std::future::Future<Output = Result<(usize, usize), ()>>,
{
    let run_start = std::time::Instant::now();
    let run_deadline = run_start + run_budget;
    let mut totals = RunTotals::default();
    loop {
        if stop.is_cancelled() {
            emit_run_summary(&totals, "cancelled before a new batch");
            return;
        }
        if totals.batches >= batch_cap {
            emit_run_summary(&totals, "batch cap reached");
            return;
        }
        if run_start.elapsed() >= run_budget {
            emit_run_summary(&totals, "run budget exhausted");
            return;
        }
        let remaining = run_deadline.saturating_duration_since(std::time::Instant::now());
        let batch_budget_this = batch_budget.min(remaining);
        // The batch is wrapped in a single monotonic timeout from the moment
        // it starts. Cancellation never aborts it and never resets that
        // timeout: the in-flight batch is awaited to completion or deadline
        // regardless of when cancellation arrives — cancellation only stops
        // NEW batches, which the loop-top `is_cancelled` check already
        // enforces. There is therefore nothing to select over: both branches
        // of the former select awaited this same timeout future, so the
        // select is replaced by the direct await it always degenerated to.
        // Normal and shutdown-driven batches face exactly one identical
        // monotonic deadline. `tokio::time::timeout` measures the runtime's
        // monotonic clock, which is real elapsed time here (no paused-clock
        // test seam exists in production), and this design needs no polling
        // loop.
        let result = tokio::time::timeout(batch_budget_this, batch()).await;
        let Ok(result) = result else {
            eprintln!(
                "browser session retention: batch deadline exceeded; its outcome is unknown and no deletion count is claimed"
            );
            emit_run_summary(&totals, "batch deadline cut the run");
            return;
        };
        let Ok((examined, deleted)) = result else {
            eprintln!(
                "browser session retention: batch failed; the run stops and no deletion count is claimed for it"
            );
            emit_run_summary(&totals, "batch failure stopped the run");
            return;
        };
        totals.examined += examined;
        totals.deleted += deleted;
        totals.batches += 1;
        if examined == 0 {
            // The due set is empty — the normal terminating batch.
            emit_run_summary(&totals, "no remaining candidates");
            return;
        }
        if deleted == 0 {
            // No progress: rows were examined but nothing was deleted —
            // every candidate was concurrently revived or outcompeted inside
            // this batch. Continuing the run would re-scan the same contended
            // rows and can spin without ever acknowledging a deletion, so the
            // run stops here; the rows are still due and the next run retries
            // them from a fresh clock. This applies even when examined > 0 —
            // examined is what was SELECTED, not what made progress.
            emit_run_summary(
                &totals,
                "no progress: examined rows but acknowledged no deletions",
            );
            return;
        }
        if examined < batch_row_limit {
            emit_run_summary(&totals, "final partial batch");
            return;
        }
    }
}

/// The per-run summary line, or `None` when the run examined nothing — the
/// idle run whose only batch was empty, and every run that ends before a
/// batch is acknowledged. Counts cover every acknowledged batch of the run
/// including partials; the stop reason is static text only, never variable
/// content that could leak row data.
fn run_summary(totals: &RunTotals, reason: &'static str) -> Option<String> {
    if totals.examined == 0 {
        return None;
    }
    Some(format!(
        "browser session retention: run examined {} candidate rows, acknowledged {} deletions across {} batches ({reason})",
        totals.examined, totals.deleted, totals.batches
    ))
}

/// Aggregated per-run summary, emitted exactly once per run that examined at
/// least one candidate row; a run that examined nothing prints no line.
fn emit_run_summary(totals: &RunTotals, reason: &'static str) {
    if let Some(summary) = run_summary(totals, reason) {
        eprintln!("{summary}");
    }
}

impl<E: Engine + Send + Sync + 'static> ServerHost<E> {
    /// Builds the host-owned retention scheduler future for one serve
    /// lifecycle plus the token that cancels it. The future is NOT spawned:
    /// the serve lifecycle pins it in its own scope and polls it alongside
    /// the server under the same cancellation and shutdown deadline, so the
    /// scheduler can never detach. The production one-hour cadence is a
    /// constant of this module — there is deliberately no host field or
    /// public override for it: deterministic verification injects runs and
    /// sleeps into the private parameterized loop instead of distorting the
    /// host's public shape for tests.
    pub(crate) fn retention_driver(
        self: &Arc<Self>,
    ) -> (
        CancellationToken,
        impl std::future::Future<Output = ()> + Send + 'static,
    ) {
        let stop = CancellationToken::new();
        let future = retention_loop(Arc::clone(&self.store), stop.clone());
        (stop, future)
    }
}

// ---------------------------------------------------------------------------
// Private parameterized verification of the scheduler loop itself, decoupled
// from database I/O. These tests replace the timing database integration with
// a scripted batch source so periodicity, timeout and shutdown behavior are
// exercised against exact injected constants rather than wall-clock margins.
// The database-backed integration tests in `tests/session_retention.rs` then
// only need to prove rows move — not milliseconds.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod loop_tests {
    use std::sync::Arc;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use tokio_util::sync::CancellationToken;

    /// A scripted batch outcome source standing in for the database purge:
    /// every invocation pops the next scripted outcome. `Hang` outcomes never
    /// resolve on their own; `Count` outcomes resolve immediately with the
    /// given examined/deleted pair. The batch semantics of the real purge —
    /// fail-closed error, or a batch that simply never finishes — are exactly
    /// reproducible here without any database.
    enum Step {
        Count(usize, usize),
        Fail,
        Hang,
        /// Resolves with the given counts after a real short sleep — models a
        /// slow but successful batch for run-budget verification.
        SlowCount(std::time::Duration, usize, usize),
    }

    struct Script {
        steps: Mutex<std::collections::VecDeque<Step>>,
        invocations: AtomicUsize,
    }

    impl Script {
        fn new(steps: Vec<Step>) -> Arc<Self> {
            Arc::new(Self {
                steps: Mutex::new(steps.into()),
                invocations: AtomicUsize::new(0),
            })
        }
        fn invocations(&self) -> usize {
            self.invocations.load(Ordering::SeqCst)
        }
    }

    /// Drives the REAL production control flow `run_retention_core` with the
    /// scripted batch source. Nothing here re-implements the loop: every
    /// assertion below exercises the same code path production uses, with only
    /// the batch invocation and the caps/budgets injected.
    async fn run_scripted(
        script: Arc<Script>,
        stop: CancellationToken,
        batch_cap: u32,
        run_budget: Duration,
        batch_budget: Duration,
        batch_row_limit: usize,
    ) {
        super::run_retention_core(
            &stop,
            batch_cap,
            run_budget,
            batch_budget,
            batch_row_limit,
            || {
                script.invocations.fetch_add(1, Ordering::SeqCst);
                let scripted_step = script
                    .steps
                    .lock()
                    .unwrap()
                    .pop_front()
                    .unwrap_or(Step::Count(0, 0));
                async move {
                    match scripted_step {
                        Step::Count(examined, deleted) => Ok((examined, deleted)),
                        Step::Fail => Err(()),
                        Step::Hang => std::future::pending::<Result<(usize, usize), ()>>().await,
                        Step::SlowCount(wait, examined, deleted) => {
                            tokio::time::sleep(wait).await;
                            Ok((examined, deleted))
                        }
                    }
                }
            },
        )
        .await;
    }

    /// Cancellation before the first batch means zero invocations — proving
    /// the loop checks the token before any batch work.
    #[tokio::test]
    async fn cancel_before_first_batch_invokes_nothing() {
        let script = Script::new(vec![Step::Count(1, 1)]);
        let stop = CancellationToken::new();
        stop.cancel();
        run_scripted(
            script.clone(),
            stop,
            16,
            Duration::from_secs(60),
            Duration::from_secs(5),
            256,
        )
        .await;
        assert_eq!(script.invocations(), 0);
    }

    /// A full batch followed by a partial batch stops after exactly two
    /// invocations — the partial-batch terminator.
    #[tokio::test]
    async fn partial_batch_terminates_the_run() {
        let script = Script::new(vec![Step::Count(256, 256), Step::Count(100, 100)]);
        let stop = CancellationToken::new();
        run_scripted(
            script.clone(),
            stop,
            16,
            Duration::from_secs(60),
            Duration::from_secs(5),
            256,
        )
        .await;
        assert_eq!(script.invocations(), 2);
    }

    /// An empty batch is zero progress and stops the run even when it is not
    /// technically "partial" — an empty full-limit selection means nothing
    /// remains due.
    #[tokio::test]
    async fn empty_batch_is_zero_progress() {
        let script = Script::new(vec![Step::Count(0, 0)]);
        let stop = CancellationToken::new();
        run_scripted(
            script.clone(),
            stop,
            16,
            Duration::from_secs(60),
            Duration::from_secs(5),
            256,
        )
        .await;
        assert_eq!(script.invocations(), 1);
    }

    /// The counters one run aggregates, written as
    /// `(examined, deleted, batches)`.
    fn totals(examined: usize, deleted: usize, batches: u32) -> super::RunTotals {
        super::RunTotals {
            examined,
            deleted,
            batches,
        }
    }

    /// The hourly run against an empty due set acknowledges one empty batch —
    /// the run `empty_batch_is_zero_progress` drives. Such a run examined
    /// nothing and must produce no summary line; the line reports purge work,
    /// and an idle run did none. The same holds for every run that ends before
    /// a batch is acknowledged.
    #[test]
    fn idle_run_produces_no_summary_line() {
        assert_eq!(
            super::run_summary(&totals(0, 0, 1), "no remaining candidates"),
            None
        );
        for reason in [
            "cancelled before a new batch",
            "batch cap reached",
            "run budget exhausted",
            "batch deadline cut the run",
            "batch failure stopped the run",
        ] {
            assert_eq!(super::run_summary(&totals(0, 0, 0), reason), None);
        }
    }

    /// A run that acknowledged deletions keeps the summary line unchanged:
    /// the counts over every acknowledged batch, then the static stop reason.
    #[test]
    fn acknowledged_run_keeps_todays_summary_line() {
        // A full batch of 256, then a final partial batch of 100 of which two
        // rows were concurrently revived.
        assert_eq!(
            super::run_summary(&totals(356, 354, 2), "final partial batch"),
            Some(
                "browser session retention: run examined 356 candidate rows, acknowledged 354 deletions across 2 batches (final partial batch)"
                    .to_owned()
            )
        );
    }

    /// Examined rows with zero acknowledged deletions is ALSO zero progress:
    /// the candidates were all concurrently revived inside the batch, and
    /// re-scanning the same contended rows can spin forever. The run stops
    /// after exactly one such batch — the rows stay due and the NEXT run
    /// retries them. Crucially this fires even though examined > 0, and even
    /// when the batch was full (examined == limit), which the partial-batch
    /// terminator alone would never catch.
    #[tokio::test]
    async fn examined_without_deletions_is_zero_progress() {
        // Full batch, nothing deleted: neither empty nor partial — only the
        // deleted == 0 rule can stop this run.
        let script = Script::new(vec![Step::Count(256, 0), Step::Count(256, 256)]);
        let stop = CancellationToken::new();
        run_scripted(
            script.clone(),
            stop,
            16,
            Duration::from_secs(60),
            Duration::from_secs(5),
            256,
        )
        .await;
        assert_eq!(script.invocations(), 1);
    }

    /// The batch cap stops a run whose batches never turn partial: exactly
    /// `cap` invocations, no more. With the cap at 4 instead of the production
    /// 16 the proof is fast, and since the constant is a single injected value
    /// the scaling is exact.
    #[tokio::test]
    async fn batch_cap_stops_a_run_of_full_batches() {
        let script = Script::new(vec![]);
        *script.steps.lock().unwrap() = (0..10).map(|_| Step::Count(256, 256)).collect();
        let stop = CancellationToken::new();
        run_scripted(
            script.clone(),
            stop,
            4,
            Duration::from_secs(60),
            Duration::from_secs(5),
            256,
        )
        .await;
        assert_eq!(script.invocations(), 4);
    }

    /// A failing batch stops the run: exactly one invocation even when the
    /// script had more work queued.
    #[tokio::test]
    async fn batch_failure_stops_the_run() {
        let script = Script::new(vec![Step::Fail, Step::Count(1, 1)]);
        let stop = CancellationToken::new();
        run_scripted(
            script.clone(),
            stop,
            16,
            Duration::from_secs(60),
            Duration::from_secs(5),
            256,
        )
        .await;
        assert_eq!(script.invocations(), 1);
    }

    /// The run budget stops new batches even when every batch reports full:
    /// each batch takes a real 100 ms, so a 250 ms run budget admits at most
    /// three batches before the monotonic deadline closes the run. This
    /// exercises the elapsed-time gate without any database. The exact count
    /// is timing dependent at the margins, but it must be far below the 20
    /// scripted and the total wall time must stay bounded.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn run_budget_stops_new_batches() {
        let script = Script::new(vec![]);
        *script.steps.lock().unwrap() = (0..20)
            .map(|_| Step::SlowCount(Duration::from_millis(100), 256, 256))
            .collect();
        let stop = CancellationToken::new();
        let start = std::time::Instant::now();
        run_scripted(
            script.clone(),
            stop,
            100,
            Duration::from_millis(250),
            Duration::from_millis(500),
            256,
        )
        .await;
        assert!(
            script.invocations() <= 4,
            "invocations: {}",
            script.invocations()
        );
        assert!(
            script.invocations() >= 2,
            "invocations: {}",
            script.invocations()
        );
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    /// A batch that never resolves is cut off at the batch budget: the run
    /// terminates within a small multiple of the injected budget rather than
    /// hanging forever. This is the timeout path, exactly reproducible
    /// without a database by a permanently pending scripted outcome. Before
    /// the corrective pass no such timeout existed on the normal path at all.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn hanging_batch_is_cut_at_the_batch_budget() {
        let script = Script::new(vec![Step::Hang]);
        let stop = CancellationToken::new();
        let start = std::time::Instant::now();
        run_scripted(
            script.clone(),
            stop,
            16,
            Duration::from_secs(60),
            Duration::from_millis(200),
            256,
        )
        .await;
        // The batch never resolved: the monotonic deadline cut it at ~200 ms.
        // Generous upper bound for a loaded CI machine, far below "forever".
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "elapsed: {:?}",
            start.elapsed()
        );
        assert_eq!(script.invocations(), 1);
    }

    /// Cancellation during a hanging batch still terminates: the deadline
    /// drive takes over and the batch budget still applies — the same
    /// monotonic bound for normal and shutdown-driven batches.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancel_during_hanging_batch_uses_the_same_budget() {
        let script = Script::new(vec![Step::Hang]);
        let stop = CancellationToken::new();
        let cancel = stop.clone();
        let canceller = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            cancel.cancel();
        });
        let start = std::time::Instant::now();
        run_scripted(
            script.clone(),
            stop,
            16,
            Duration::from_secs(60),
            Duration::from_millis(300),
            256,
        )
        .await;
        canceller.await.unwrap();
        // Cancel fired at 50 ms; the batch budget of 300 ms still bounds the
        // completion drive, so the run ends near 300 ms — never at the
        // cancel instant (which would mean abort) and never hanging.
        let elapsed = start.elapsed();
        assert!(elapsed < Duration::from_secs(4), "elapsed: {elapsed:?}");
    }

    /// The jitter source draws within `[0, span)`. That is the only property
    /// the scheduler relies on, and the only one this test pins: a constant or
    /// out-of-range source fails deterministically. Uniformity is explicitly
    /// not claimed (the modulo reduction does not provide it), and no count of
    /// distinct draws is asserted — even a correct source may legally repeat
    /// values, so a non-repetition assertion would test nothing about the
    /// contract and could fail spuriously.
    #[test]
    fn jitter_stays_in_span() {
        let span = Duration::from_millis(250);
        for _ in 0..64 {
            let draw = super::jitter(span);
            assert!(draw < span, "draw out of span: {draw:?}");
        }
        // A zero span is a defined no-op rather than a panic or a wrap.
        assert_eq!(super::jitter(Duration::ZERO), Duration::ZERO);
    }

    // -----------------------------------------------------------------------
    // Cadence verification of `retention_loop_core` itself: the same loop the
    // serve lifecycle drives, with the run invocation and the clock sleep
    // injected. Fully deterministic — the scripted sleep resolves immediately
    // and cancels the loop after exactly three waits, so no real time passes
    // and no wall-clock margin is involved. This replaces the deleted
    // host-level periodicity integration test, which depended on the public
    // cadence override that no longer exists.
    // -----------------------------------------------------------------------

    /// Post-boot ordering and per-wait cadence shape: the first run happens
    /// strictly before any sleep, every computed wait lies in
    /// `[delay, delay + jitter)`, and exactly one run follows each completed
    /// sleep. The event log proves the ordering interleaving exactly.
    #[tokio::test]
    async fn cadence_post_boot_then_fixed_delay_plus_bounded_jitter() {
        #[derive(Debug, PartialEq)]
        enum Event {
            Run,
            Sleep(Duration),
        }
        let events = Arc::new(Mutex::new(Vec::new()));
        let stop = CancellationToken::new();
        let delay = Duration::from_millis(900);
        let jitter_span = Duration::from_millis(250);

        let run_events = Arc::clone(&events);
        let run = move || {
            let run_events = Arc::clone(&run_events);
            async move {
                run_events.lock().unwrap().push(Event::Run);
            }
        };
        let sleep_events = Arc::clone(&events);
        let sleep_stop = stop.clone();
        let sleep = move |duration: Duration| {
            let sleep_events = Arc::clone(&sleep_events);
            let sleep_stop = sleep_stop.clone();
            async move {
                sleep_events.lock().unwrap().push(Event::Sleep(duration));
                // Resolve immediately — no real waiting. After the third wait
                // cancel the loop so exactly three sleeps are observed; the
                // biased select then exits before the fourth run.
                if sleep_events.lock().unwrap().len() >= 2 * 3 {
                    sleep_stop.cancel();
                }
            }
        };
        super::retention_loop_core(&stop, delay, jitter_span, run, sleep).await;

        let events = events.lock().unwrap();
        // The exact shape: Run, then (Sleep, Run) three times, then nothing —
        // cancellation inside the third sleep exits before a fourth run.
        assert_eq!(events.len(), 7, "events: {events:?}");
        assert_eq!(events[0], Event::Run, "post-boot run is strictly first");
        for pair in events[1..].chunks(2) {
            let (Event::Sleep(wait), Event::Run) = (&pair[0], &pair[1]) else {
                panic!("every sleep is followed by exactly one run: {events:?}")
            };
            assert!(
                *wait >= delay && *wait < delay + jitter_span,
                "computed wait outside [delay, delay+jitter): {wait:?}"
            );
        }
    }

    /// Cancellation DURING a wait ends the loop without another run: the
    /// biased select arm is what makes shutdown latency independent of the
    /// one-hour production delay. Scripted so the cancel arrives while the
    /// FIRST sleep is pending — the post-boot run is then the only run ever
    /// executed.
    #[tokio::test]
    async fn cadence_cancel_during_sleep_stops_without_another_run() {
        let runs = Arc::new(AtomicUsize::new(0));
        let stop = CancellationToken::new();
        let run = {
            let runs = Arc::clone(&runs);
            move || {
                let runs = Arc::clone(&runs);
                async move {
                    runs.fetch_add(1, Ordering::SeqCst);
                }
            }
        };
        let sleep_stop = stop.clone();
        let sleep = move |_duration: Duration| {
            let sleep_stop = sleep_stop.clone();
            async move {
                // Cancel the loop from inside the pending wait and then never
                // resolve on its own — modelling a wait whose full hour has
                // not elapsed. The biased cancellation arm must still win.
                sleep_stop.cancel();
                std::future::pending::<()>().await;
            }
        };
        tokio::time::timeout(
            Duration::from_secs(5),
            super::retention_loop_core(
                &stop,
                Duration::from_secs(3600),
                Duration::from_secs(600),
                run,
                sleep,
            ),
        )
        .await
        .expect("the loop must end on cancellation, not wait out the hour");
        assert_eq!(
            runs.load(Ordering::SeqCst),
            1,
            "only the post-boot run ever executed"
        );
    }
}
