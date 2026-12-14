# H3 T6a Deterministic Public Races

Status: full delta/raw/native readback accepted; coverage scope only.

Prerequisite T5d source/raw/native accepted. Parent H3 PLAN169+ already freezes
multi-thread test runtime2workers, first-clock gate10s, RAII release, public
operations only. Scope3 existing protocol coverage cases on each backend,
GREEN-on-add; no new production behavior or false RED.

Current storage DEV Tokio already has macros/rt-multi-thread (observed Cargo.toml);
reuse, NO Cargo/lock edit/download. Workspace stays rt/time/sync. TestStore.store
is already Arc<EditStore>; Arc::clone while TestStore/TempDir live. PG helper
returns owned EditStore; wrap Arc::new. No keyring Clone or pool getter.

## Files And Interfaces

Test-only same directory files, each ASCII/imports top/<200L:
- revoke/actors.rs: root module, enum Order{TouchFirst,RevokeFirst,Repeat},
  static label method,3-case wrappers for each adapter, child declarations.
- revoke/actors_run.rs: `run(edit:Arc<EditStore>, inspect:&Inspect, order:Order)`.
- revoke/actors_clock.rs: GateClock/Release/CountingClock adapters only.
- revoke/actors_pg.rs: cfg embedded-pg await_blocked helper, no production hook.
Use existing path style for same-directory child includes; parent revoke.rs only
adds #[path="revoke/actors.rs"] mod actors. No standalone test framework.

GateClock::pair()->(Arc<Self>,Release), `pub(super) entered:tokio::sync::Notify`.
SessionClock increments AtomicUsize SeqCst; first call notify_one (retains permit)
then Mutex<mpsc::Receiver<()>>::recv_timeout(10s), errors->SessionClockError.
Every successful call returns1001, later calls never block.
Release owns Option<Sender<()>>, open() takes+sends once, Drop invokes open;
closed receiver never panics. CountingClock::new(fail:bool), reads()->usize:
each call increments AtomicUsize SeqCst, returns Err if fail else Ok1002.
This is external injected time, not production observation.

## Controller And Cleanup

Fresh sealed_fixture gen7/rev9, baseline public restore@1000 no-op before tasks.
Spawn FIRST with tokio::spawn: owned Arc store/gate, construct its own ring/policy,
public touch if TouchFirst else public revoke_cookie. Map evidence to ().
Controller retains Notify/gate and Release, waits started with timeout10s.
Only after gate entry launch SECOND: revoke_cookie for TouchFirst/Repeat, touch
for RevokeFirst; normal own ring/policy + CountingClock(fail=Repeat).

SQLite: keep second future pinned, poll EXACTLY once via poll_fn that immediately
returns Poll::Ready(inner.poll(cx)); record Pending + reads0, ALWAYS release gate.
If that single poll is Ready, retain its result; never repoll completed future.
If Pending await same future with30s bound. This proves Pending/clock order,
NOT independently observed SQLite BUSY/SQLSTATE.

PG: join second future(timeout30s) with observer(timeout5s including acquire/
query/yield loop); record bool blocked + second reads before release, ALWAYS
release even on observer error/timeout. No sleep-based scheduling.

After all wait paths call release.open() idempotently, join FIRST with30s bound.
On timeout request abort and await its cancellation with10s bound; never silently
drop a live handle. No assertion/expect after spawning until cleanup/join attempt
has completed. If start wait fails, don't spawn second; release+join first then
fail with static label. Preserve error/timeout observations and assert only
after cleanup. No detached tasks, panic before release or unbounded sync waits.

Root-authored observer SQL, ONLY own ephemeral local PG instance:
```sql
SELECT EXISTS (
 SELECT 1 FROM pg_stat_activity
 WHERE datname=current_database() AND pid<>pg_backend_pid()
 AND state='active' AND wait_event_type='Lock' AND query ILIKE 'SELECT%'
 AND position('of_browser_session' in query)>0
)
```
First actor is idle in transaction while clock blocked; own instance has no
other actor/observer. EXISTS proves waiter, not an exact count/SQLSTATE counter.
Only labels/typed outcomes printed, never URL/cookie/claims/cipher.

## Exact Oracles After Join

Always assert observed Pending/PGblocked and second pre-release reads0.
Both task completion wrappers must succeed (no timeout/JoinError).
- TouchFirst: first Ok, second Ok, markerSome1002, literal revBE11,
  last_activity1001/idle1301; other fields original.
- RevokeFirst: first Ok, second InvalidSession, markerSome1001/revBE10,
  every other field original. Clock1002 keeps old session otherwise eligible,
  so expiry cannot mask denial.
- Repeat: both Ok, markerSome1001/revBE10, every other field original,
  second clock reads STILL0 after completion despite failing clock.
Use existing cookie::assert_fixture on original fixture, only alter expected
last_activity/idle for TouchFirst, independent literal revision/marker. Rows1,
cipher unchanged. All cases subsequent public restore@1100 -> InvalidSession.

## Narrow Verification

#[tokio::test(flavor="multi_thread",worker_threads=2)] wrappers
revoke_races_sqlite loops3 orders with fresh TestStore each; revoke_races_pg
(cfg+ignored,cached18.6.1) starts one owned server and fresh store/schema per
order. Print3 static order labels. Expected2 wrappers/6 protocol cases, not
ordinary generation replacement, exact conflict/SQLSTATE counts, ACK loss,
server restart, new auth behavior or final H3 acceptance.

Native pre-edit intent/start in t6a-native-home; before snapshots/full unified
diff, all raw attempts unique/no overwrite. fmt/diffcheck only beyond those2
wrappers; final full session gate still reserved. Genuine semantic failure
reports to lead, not weakened tests/new production hook. No runtime source/
Cargo/model/network/token/globalconfig/commit/push changes. Nativeactive until
lead full diff/raw review.

## Full-Diff Review Rework (Lead, Native Still Active)

Read427L delta + final SQLite/PG raw: six happy-path orders accepted as coverage,
but cleanup not accepted. drive_second_sqlite timeout expect and PG second
JoinError/timeout panic occur BEFORE join_first, dropping FIRST handle on failure.
join_first can also ignore failed cancellation-join. No assertion after spawning
until BOTH actor cleanup outcomes recorded. No unbounded abort-await.

Add test-only actors_cleanup.rs (<200L), shared exact interface:
`Joined<T>{Value(T),Failed,TimedOut,CancelTimedOut}`;
`join_task<T>(task:JoinHandle<T>, wait:Duration, cancel:Duration)->Joined<T>`.
Wait mut handle under timeout. Normal Ok(joined): Value(T) or Failed on JoinError.
Timeout: abort; bounded await same handle; if resolved return TimedOut (timeout
not success, regardless cancellation result), else CancelTimedOut. Never panic/
expect or silently treat unjoined cancellation as joined.

SQLite second is unspawned: return Option<Result<(),SessionStoreError>> or
Joined<Result<...>>, timeout encoded not panic. Keep EXACT one poll and retain
Ready value, release before awaiting. PG drive_second passes PgPool directly
from if-let backend branch (no unreachable panic), observer own task permitted,
second actor own task permitted (successful schedule retained).
Observer join_task wait5s/cancel1s, false on non-Value(true), no unbounded waits.
Record blocked/pre_reads then release ALWAYS. Actor join_task wait30s/cancel10s.
Drive SECOND returns outcome, never panics. Main always release.open, then join
FIRST, only THEN unwrap/assert every recorded status/result. Startup timeout
also release+join FIRST before assertions. GateClock mutex poison maps
SessionClockError rather than unwrap. No new production logic/hook.

One deterministic cleanup smoke in actors_cleanup.rs, #[tokio::test]:
spawn pending::<()> task that owns local Drop guard setting Arc<AtomicBool>
SeqCst and notifies started via notify_one. Wait started timeout1s (record bool,
no early assert), then join_task(wait10ms,cancel1s). AFTER cleanup assert started,
Joined::TimedOut and drop flag true. Proves aborted task joined/resource released.
Same2 actor wrappers + this1 smoke only. No baseline/H2/full rerun; no fake SUT
RED. Keep original427L diff/all diagnostics/attempts, new unified-review.diff/
review logs unique. PG inline-versus-spawn observed execution difference is
test-harness scheduling evidence, not confirmed production deadlock/root cause.
