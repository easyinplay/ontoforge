# B3h1 lead review

Status: functional CREATE-only slice reviewed; scoped GPT-6.1 Sol code peer
returned no substantive findings and lead read it in full. Not full workflow/
session acceptance, not committed; gaps below remain explicit.

1. Cookie encoding creates a raw `[u8;64]` temporary on stack before SecretBox.
   Fill the zero-initialized secret container directly; don't claim Rust/OS
   guarantees erasure of every compiler copy, but avoid this explicit extra copy.
2. `!snap.windows(32).any(|_| false)` is a tautology, not absence evidence.
   Replace with actual raw32/ASCII64 absence checks on persisted binary fields.
3. Cookie is interpolated into a failure assertion. Remove secret/value-echoing
   assertion messages. Policy debug test's "ab" substring does not actually
   detect decimal-array fingerprint leaks: require exact redacted form using a
   non-value-echoing assertion. Check issued-secret Debug too.
4. PG only runs the basic ASCII create case; the other database behaviors and
   accepted-auth envelope restoration/Unicode/NUL metadata checks are SQLite-only.
   Implement shared creation contract scenarios with two inspection adapters,
   fresh owned stores per scenario and one PG server per suite. No production
   abstraction just for tests; expected counter bytes are literal big-endian 1.
5. INSERT affected-row count is ignored. Check exactly one before committing.
   New real regression: own SQLite BEFORE INSERT trigger RAISE(IGNORE) produces
   zero affected rows; it must return Unavailable/no credential/no row.
   Own PG equivalent BEFORE INSERT function returning NULL tests same contract.
   This is a genuine new RED->GREEN, not retroactively manufactured TDD history.
6. Exact PG version skips version lookup, NOT downloading a missing installation.
   Guard cached binary presence before setup in both test helpers; missing cache
   must fail locally, not silently download. Existing successful run used cache.
7. Strict docs failure is a real pre-existing production feature declaration bug:
   read_audit.rs uses tokio::select!; storage's normal tokio dependency lacks
   macros, only dev-dependency adds it. Minimal upstream fix: storage normal
   `tokio = { workspace = true, features = ["macros"] }`, not workspace-wide
   feature churn. Offline lib check + strict docs must pass; zero doctests are
   not a replacement.
8. TDD.log is a narrative, not raw command output. Preserve it, but stop calling
   every tracer strict RED->GREEN: T3's fixture compile failure is not behavioral
   RED, T4-T8 were green when added, and some shared-helper cases naturally reuse
   earlier behavior. Don't fabricate history/strip valid guards to force RED.
   Capture raw command outputs for the genuine new regressions/final checks and
   retain the original per-behavior TDD coverage limitation honestly.

SQL/DDL for the new local regression only:

```sql
CREATE TRIGGER ignore_session_insert BEFORE INSERT ON of_browser_session
BEGIN SELECT RAISE(IGNORE); END;
```

```sql
CREATE FUNCTION ignore_session_insert() RETURNS TRIGGER LANGUAGE plpgsql AS
$$ BEGIN RETURN NULL; END $$;
CREATE TRIGGER ignore_session_insert BEFORE INSERT ON of_browser_session
FOR EACH ROW EXECUTE FUNCTION ignore_session_insert();
```

Only newly owned isolated fixture DBs. Names resolve through each fixture's
system search_path. No shared/prod queries or new deployment changes.
No Claude invocation, fake Ralph promise or full Phase 13 completion claim.

## r2 Disposition

Read complete updated shared-contract tests, changed production/gateway/manifest
lines and raw red/green/check/doc/clippy/SQL-guard/RR logs in
`.tmp-b3h-create/r2/`. All functional requests addressed, including actual
zero-row INSERT regression failure on both DBs before row-count fix. Production
lib check and strict cargo doc now pass after the local tokio macros declaration.

One diagnostic-only omission fixed mechanically by lead: four redacted-Debug
comparisons used assert_eq!, which still echoes a leaking value if a regression
occurs. Replaced with assert!(same equality, static message); predicates unchanged.
Affected contract targets/fmt are being reconfirmed, not unrelated gates.

Code peer review input is lead-authored and immutable:
`13-B3H-01-PEER-REVIEW-INPUT.md`
SHA256 00fc51139783a299148b29c7855d8be9b1fc55e2cfb743e3763c6aa1b377c54b.
Recipe: explicit `devin -p --model gpt-6-1-sol`, no Claude host or model default.
Child stdout/export will be in `.tmp-b3h-create-peer/`; actual model/result must
be verified on return. No PR/base fetch/remote-comment/telemetry/Review Army pass
is claimed: gstack core checklist applied locally to this selected WIP slice.

Original first-pass strict per-behavior TDD history remains incomplete, not fixed
retroactively. New real regressions have raw RED/GREEN. Native Ralph/typed-GSD
delivery evidence and conditional Unix/ACK-loss/entropy/OOM tests remain gaps.

## Final Peer Disposition

Lead read `.tmp-b3h-create-peer/stdout.txt` and RUN.log, plus r3 raw SQLite/PG
outputs. Actual GPT-6.1 Sol Low Thinking, exit 0, tools 0; no Claude invocation.
No substantive code finding. r3 reconfirmed 14 SQLite tests and the same shared
PG scenarios; no unchanged-gate rerun. Functional CREATE-only base may be used for
the next lifecycle slice, without claiming all process/enablement gates passed.

Peer residuals adjudicated:
- Golden digest vector belongs to next public restore fixture, as already planned.
- Queue expiry, precommit conflicts/retries, backwards clock and shorter
  idle/absolute delivery boundaries need adapter tests in lifecycle work.
- Maximum PID bytes / bounded corrupt persisted rows remain next-slice tests;
  capture itself already rejects oversized evidence before storage.
- PG ordinary test execution skips ignored suite: explicit --ignored execution
  is proven by r2/r3 raw logs; keep that distinction in future claims.
- SQLx drop/cancellation and cache setup internals were not in the peer input.
  Do not claim more than source-reviewed wrappers plus actual owned fixture runs.
- Real ACK-loss/OOM/entropy injection remains unproved, not made up by local SQL
  commit failures. Strict first-pass TDD and native-Ralph/typedGSD gaps remain.

Next lead action: turn 13-B3H-02-SKETCH.md into the final restore/touch task plan,
pin counter-overflow mapping and concrete concurrency oracles; then delegate
implementation. No new architecture consultation or redo of the prior model runs.
