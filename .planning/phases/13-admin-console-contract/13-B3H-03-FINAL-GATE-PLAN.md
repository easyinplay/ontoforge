# H3 Final Functional Gate

Status: functional raw/repair diff/native readback accepted; peer review pending.
Functional verification task ONLY; independent exact-model review still pending,
so no H3/Phase13/UAT/release completion. Source frozen unless lead authorizes
specific fixes. Native pre-start before verification, no source edits expected.

## Exact Commands (One Broad Pass Only)

Repo cwd, all Cargo offline/locked, unset ONTOFORGE_PG_URL per command (do not
print any env). Own pinned cached18.6.1 fixture only, no download/shared DB.
Unique stdout+stderr log per command/attempt with explicit EXIT marker:

1. session-sqlite:
   `cargo test --offline --locked -p ontoforge-storage --test browser_sessions -- --test-threads=1`
2. session-pg:
   `cargo test --offline --locked -p ontoforge-storage --features embedded-pg --test browser_sessions -- --ignored --test-threads=1`
3. sql-exit:
   `cargo test --offline --locked -p ontoforge-storage --test sql_exit_guard`
4. conformance-create:
   `cargo test --offline --locked -p ontoforge-storage --test conformance_sqlite commit_set_creates_edit_row -- --exact`
5. conformance-stale:
   `cargo test --offline --locked -p ontoforge-storage --test conformance_sqlite stale_def_version_rejected -- --exact`
6. session-rr:
   `cargo test --offline --locked -p ontoforge-storage --features embedded-pg --lib sql_exit::session_rr_tests::session_write_is_repeatable_read_and_begin_write_is_not -- --exact`
7. lib-default:
   `cargo build --offline --locked -p ontoforge-storage --lib`
8. lib-pg:
   `cargo build --offline --locked -p ontoforge-storage --lib --features embedded-pg`
9. clippy-default:
   `cargo clippy --offline --locked -p ontoforge-storage --all-targets -- -D warnings`
10. clippy-pg:
    `cargo clippy --offline --locked -p ontoforge-storage --all-targets --features embedded-pg -- -D warnings`
11. docs-default, RUSTDOCFLAGS="-D warnings" only for process:
    `cargo doc --offline --locked -p ontoforge-storage --no-deps`
12. docs-pg, same strict RUSTDOCFLAGS:
    `cargo doc --offline --locked -p ontoforge-storage --no-deps --features embedded-pg`
13. fmt: `cargo fmt --check`
14. diffcheck: `git diff --check`

Cases4/5/6 each MUST run exactly1 test, not zero-filter success. Cases1/2 must
run nonzero, zero failures, enumerate ignored/skipped boundaries honestly.
Do not multiply wrapper count into scenario count without explicit loop labels.
Source guard fn sql_text_only_from_sql_exit actual file sql_exit_guard.rs.
No unrelated workspace/OIDC/crypto suite. Repeated broad pass prohibited;
fixes need lead judgment and narrow rerun of changed/failing surface only.

## Affected Conformance Scope

SQLite business write/create and stale-definition guards cover existing path.
PG specific business transaction isolation covered by own-server unit oracle
(session RR while unchanged business begin_write READ COMMITTED).
Do NOT run generic conformance_pg factory: it consults ONTOFORGE_PG_URL or
unpinned default embedded settings that can download. No source change/network/
external URL used just to broaden a scope claim; full PG business conformance
not claimed. All full-session PG wrappers use explicitly pinned/cache guard.

## Evidence / Failure Protocol

.tmp-b3h-revoke/final-h3/, isolated final-h3-native-home intent/start first.
No model/network/token/config/source/Cargo/commit/push changes. Keep full raw,
all exits and failed attempts. Missing cache/offline dep is blocker, not
permission to download. Behavioral/compiler/lint failure: report complete
artifact/diagnostic to lead before any source/expected-value change. Run remaining
independent commands once if safe, never repeat successful broad cases.
Native remains active until lead full raw review; no full H3 closure flag.
No need rerun/derive earlier slice numbers; those accepted artifacts are frozen.

## Lead Lint Repair Decision

First14-command gate finished; worker reports12 passes incl session62 SQLite/
24 PG (successful raw still awaiting lead read). Lead personally read full
09/10 clippy diagnostics: test-doc markdown, run101/100 lines, T4 single-match-
else and explicit iterator borrow. No runtime source failure found.

Authorize ONLY5 test files: actors.rs/actors_clock.rs/actors_run.rs/reopen.rs/
robustness.rs. Add missing backticks exactly per diagnostics; match case.now
becomes if-let Some(n)...else SAME clock/calls; common_cases().iter() becomes
&common_cases(). No source/query/fixture/expected-value changes.

For run's one-line threshold excess, keep coherent release/join ordering visible
instead of adding a one-use adapter. Function-local exception ONLY:
```rust
#[allow(
    clippy::too_many_lines,
    reason = "single test driver keeps cross-adapter release/join ordering auditable"
)]
```
This test driver remains file<200L; do not suppress any other lint or relax
-D warnings, no crate/global allowance. All function body/control flow unchanged.

Before5 files/full lint-fix.diff, all failures kept. Rerun only two failed
all-target clippy commands, two revoke_robustness_{sqlite,pg} wrappers (actual
if-let/borrow body touched), fmt/diffcheck. No full session/business/lib/doc
reruns; successful broad artifacts frozen. Native original active until lead
full repair diff/raw review. Functional gate still NOT complete.
