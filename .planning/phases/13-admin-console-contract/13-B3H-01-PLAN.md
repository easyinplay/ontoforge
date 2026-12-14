# B3h1: Durable evidence creation, not login

Status: delegated implementation in progress. Owner: lead; shared plan edits stay here.
Parent frozen Interface: 13-B3H-SESSION-STORE-SPEC.md.
DDL/guard authority: 13-B3H-SESSION-DDL.md.
Architecture acceptance: 13-B3H-ENG-DISPOSITION.md (native eng + exact GPT-6.1 challenge).

## Scope And Seams

Implement ONLY policy/clock/error/issued-secret types, evidence-store constructor
and create. Add exact new table migrations and session-only SQL gateway helpers.
Do not preimplement restore/touch/revoke/purge, cookie parser, unused public stubs,
login/authz/RBAC/TOML/MCP, new services/crates, or generic Principal serde.
The full store is NOT accepted until later lifecycle slices pass.

Test seams: public create/policy constructors, the specified durable DB representation
using independent adapter inspection, and the internal SQL-exit transaction adapter.
No mock SQLx or storage internals. SQL inspection is intentional for ciphertext/
binary fidelity, not a substitute for later public restore/restart acceptance.

Targets:
- `crates/ontoforge-storage/src/browser_sessions/` private implementation files,
  re-exporting the exact public names at `browser_sessions`.
- storage lib.rs, Cargo.toml (only cached getrandom.workspace=true), lock edge only.
- sql_exit.rs: add session-only begin/commit/execute/timeout paths retaining private
  SQLx errors, no behavior change to ordinary begin_write/commit callers.
- migrations/{sqlite,postgres}/0007_browser_sessions.sql: copy lead DDL after RED.
- tests/browser_sessions.rs: shared SQLite/PG create contract.
- internal SQL-exit RR conformance test, using local owned fixture only.

## Ordered Behavioral Tracers

One tracer -> observed RED -> minimum GREEN -> next. New API compile-red may occur
at bootstrapping but does not replace behavioral RED evidence. Do not build the whole
module first or write all tests at once. No source refactoring of accepted auth.

1. Checked policy accepts valid config including absolute=86400; rejects empty/
   65-byte/invalid alphabet epoch, nonpositive durations, idle>absolute. Config and
   errors/clock Debug contain no supplied canary values; all errors have no source.
2. Create without active ontology on a fresh real SQLite store, then the same
   contract on owned PG. Fixed clock=1000, evidence iat=900/verified=1000/exp=5000,
   policy idle=300/absolute=86400/epoch=test_epoch/FP=[3;32]:
   row created/last=1000, absolute=87400, idle=1300, identity=1800, gen/rev=binary1.
   Cookie exactly lower hex64; digest binary32, raw secret not persisted.
3. Validate encrypted stored snapshot using the ACCEPTED auth restore helper and
   independently specified context (adapter persistence test, NOT public session
   restore or login). Group/attribute canaries absent as plaintext; clear PID
   context metadata is expected/allowed. Preserve Unicode/NUL/subject pipe bytes.
4. Fixed evidence captured valid at 1000, create clock=1800 -> InvalidEvidence,
   no cookie, no row. Same for policy fingerprint mismatch. Absolute/idle caps do
   not resurrect old evidence or recompute issued/verified.
5. No usable active sealing key -> Unavailable, no row; first clock error ->
   Unavailable, no row. No fallback/random key generation or raw error chain.
6. Creation arithmetic overflow from now+configured duration ->
   InvalidConfiguration, not wrapping/saturating or a row/credential.
7. Clock sequence [1000,1800] across successful commit -> InvalidEvidence, no
   returned secret, ONE already-committed orphan row. Second-clock failure ->
   Unavailable, also not falsely treated as rollback. No artificial ACK-loss claim.
8. PG gateway conformance via the exact owned probe queries in parent Spec: actual
   RR and repeatable view across another connection's commit. Existing begin_write
   remains READ COMMITTED. SQLite writer waits use IMMEDIATE.

Fresh issuer/subject/attrs fixtures use existing auth capture constructors, never
arbitrary JSON. Keep expected timestamps/binary literals independent of production
conversion. The fixed hash literal fixture is exercised later through public
restore of an externally prepared known-cookie row; do not expose a new codec just
to test a private method here.

## Verification And Delivery

- All work uses owned temp DBs; unset inherited ONTOFORGE_PG_URL. Use cached Windows
  PG 18.6.1 with embedded-pg, no library-triggered network downloads or shared DSN.
  If the default fixture would download, stop and report the exact setup seam.
- Behavioral TDD logs retained with test name, command, exit/result before/after.
  Compile-red and assertion-red are distinguished. Never log real session/key data.
- User routing correction: engineering review uses an explicitly selected
  GPT-6.1 Sol child, NOT Claude CLI. Do not launch Claude again for this task.
  Run the narrow final verification once in the current executor after TDD.
  Do not invent/emulate a native Ralph hook on Devin; if no supported native path
  is available, retain that delivery-workflow gap rather than claim COMPLETE.
  The earlier Claude Ralph probe/review is historical evidence only.
- Narrow commands: cargo test --offline -p ontoforge-storage --test browser_sessions
  (SQLite); same with --features embedded-pg and explicit pg filter/ignored handling;
  cargo test --offline -p ontoforge-storage --test sql_exit_guard;
  new internal RR conformance filter under --lib --features embedded-pg;
  cargo fmt --all --check; cargo clippy --offline -p ontoforge-storage --all-targets
  -- -D warnings; strict storage docs; git diff --check.
- No full workspace/OIDC/crypto rerun. Do not claim Warp/Unix execution when the host
  is Windows/Git Bash. Existing Unix symlink coverage gap remains, not fixed here.
- Lead reviews every product source diff/test artifact before acceptance.
  No commit/push/global settings edit/SDK reinstall/cleanup of old assets.

Native GSD full-phase execution is NOT claimed: other Phase 13 gates remain open,
and the SDK launcher is missing its Windows binary. This selected existing task is
delegated in the shared worktree with persistent GSD phase records, not passed off
as typed gsd-executor or full-phase completion. No new phase/wave flag is invented.
