---
quick_id: 261204-pvf
phase: 13
slice: P-05-slice-2
status: draft
date: 2026-12-04
---

# 261204-pvf — P-05 slice 2: HTTP session evidence (S-15, S-21..S-25)

## Goal

Defensive verification of the existing production HTTP contract for console
session cookies against a hermetic synthetic loopback host. No route, auth
policy, or production edits; no staging or commits; test-only additions under
`crates/ontoforge/tests/`. Store-issued sessions are valid proof material
(flow-issued evidence is separately owned by P-03).

## Scope (in / out)

**In:** five scenario rows translated into real-listener assertions against
`run_with_shutdown` + the existing `Fixture`/`start_host`/`raw_get`/
`issue_restored_session` helpers in `crates/ontoforge/tests/
console_login_startup.rs` (and, only where natural, small additions in the
same file or a sibling test file under the same directory). Windows-first;
no Docker, no live IdP, no real credentials, no external network.

**Out:** production source edits, CSRF work, MCP gate work, P-06 leftovers,
logout surfaces, bearer `of_user` mapping, harmonization, route auth-policy
changes, IdP denial surface changes, new migrations, `docs/` edits,
`.planning/` edits outside this quick artifact, commits, force-pushes.

## Per-scenario plan

### S-15 — bearer+cookie co-presence yields `AUTH_AMBIGUOUS` (HTTP proof)

The composition core (P-05 slice 1, `context_from_headers`) already returns
403 `AUTH_AMBIGUOUS` for the Ambiguous carrier in unit form. This slice pins
the wire shape on the real listener:

- Fixture: complete console opt-in host with the loopback synthetic provider
  authorities embedded (mirror `real_serve_valid_session_cookie_authenticates
  _protected_route` wiring).
- Seed one visible business row (the aviation `Airport/BER` row already used
  by the suite) and one synthetic session via `issue_restored_session`.
- Single GET `/api/objects/Airport/BER` carrying BOTH a valid
  `Authorization: Bearer <unsigned-dev-shaped-header>` header AND the valid
  `Cookie: __Host-of_session=<value>` header. Assert exact status 403 and
  exact `AUTH_AMBIGUOUS` wire string; assert no `UNAUTHENTICATED` collapse.
- This is a positive test for ambiguity handling, not a new gate.

### S-21 — close/reopen with same key: cookie still authenticates

- Fixture: as above.
- Issue one synthetic session via `issue_restored_session`; capture the cookie
  value.
- Start host, hit `GET /api/objects/Airport/BER` with cookie-only. Assert
  HTTP behavior consistent with an authenticated principal AND the seeded
  row visible: exact status MUST be the success status the route returns
  for an authenticated caller with the row readable (pin against observed
  reality; the test is expected to be `200` given the seeded aviation row,
  but verify, do not assume).
- Stop host cleanly. Drop the `EditStore` handle and re-open a fresh
  `EditStore` on the SAME SQLite file. Do NOT re-issue the session.
- Start host again on a fresh reserved port. Hit the same path with the
  same cookie. Assert the SAME success status (not 401, not 403, no
  `UNAUTHENTICATED` envelope).
- Negative control in the same test: anonymous request (no cookie, no
  bearer) on the restarted host must yield 401; an authorized-but-not-
  granted control (cookie present but binding removed, or garbage cookie)
  must NOT return the success status. The success row is meaningful only
  against these controls.

### S-22 — revoke then reopen: revoked never resurrects; expiry across downtime

Part A (revocation):
- Issue session, capture cookie. Open the store directly (fixture-level
  `EditStore`+`BrowserSessionEvidenceStore`) and revoke the session.
- Close and reopen the same SQLite file; restart host.
- Assert cookie-only request yields exactly 401.

Part B (absolute expiry across downtime):
- Issue session with a SHORT absolute expiry already in the past at restart
  time (use the storage fixture's clock seam, not a fake clock in the host).
- Restart host. Assert cookie-only request yields exactly 401.

Part C (idle expiry across downtime): same shape, idle window elapsed by
the time the host is restarted. Assert exactly 401.

### S-23 — binding freshness across restart

- Issue session for synthetic subject; create role/group binding that
  grants the synthetic principal read on `Airport` (use storage binding
  APIs already exercised by other fixtures; identify exact API while
  implementing — do NOT invent schema).
- Start host. Positive control: authenticated request returns the success
  status.
- Remove the binding through the same storage API. Close/reopen SQLite.
  Restart host. Hit the same path with the same cookie.
- Assert the next request does NOT carry the old privilege — exact shape
  is either 401/403 or the per-row visibility flip, whichever the existing
  authorization surface returns; pin against observed reality and cite the
  observed behavior in the test comment. Do not assert a specific code
  until observed.

### S-24 — unknown/missing snapshot key fails closed

- Fixture writes `snapshot.key` and `csrf.raw` normally and issues a
  session.
- Stop host. Replace `snapshot.key` with unknown material (different
  bytes). Restart host on a fresh port. Cookie-only request must yield
  exactly 401 — fail closed to reauthentication.
- Variant: delete `snapshot.key` entirely before restart. Assert startup
  either fails closed (matching the existing
  `complete_optin_without_snapshot_keys_fails_closed` posture) or, if
  startup succeeds in some documented degrade mode, every cookie request
  must yield exactly 401. Pin against observed reality. Assert no raw
  snapshot leakage in the response body (no ciphertext echo, no key bytes).
  Assert no new key file is silently generated — check the fixture
  directory after the run.

### S-25 — backend parity honest assessment

This is the row where honest uncertainty must be surfaced rather than
extrapolated. Plan exactly:

1. Inspect whether `crates/ontoforge` (the binary crate) already exposes a
   PG-backed `serve` path that uses `BackendSettings::Postgres` end-to-end
   for the same code path under test — i.e. the HTTP route composition
   consuming `BrowserSessionEvidenceStore` backed by PG.
2. The storage crate already has `embedded-pg` feature + cached-binary
   harness (`crates/ontoforge-storage/tests/browser_sessions.rs` lines
   839-925). It uses `VersionReq::parse("=18.6.1")` and asserts binaries
   are cached before setup, no download.
3. Decide:
   - If `crates/ontoforge` can adopt the same cached embedded PG without
     any new dependency, new platform requirement, new config, or shared
     DB change, AND the same `serve` startup can target the PG-backed
     `EditStore` without altering route composition — implement ONE
     parity smoke: same SQLite-success test (S-21 positive shape) run
     once against the PG backend, assert same success status and same
     row visibility.
   - Otherwise: mark S-25 `pending` with the exact blocking reason
     (naming the concrete dependency/config/platform blocker). DO NOT
     extrapolate SQLite-pass or store-only-PG-pass into HTTP parity.
     Record the precise re-evaluation trigger.

## Test scope vs storage-fixture scope (explicit distinction)

- Storage fixture setup uses public `BrowserSessionEvidenceStore`,
  `BrowserSessionPolicy`, `load_snapshot_keyring`, `EditStore`, `reload`
  and `load_dir` — already exercised in `console_login_startup.rs` and in
  the storage test suite. This is test-only and uses no production hooks.
- HTTP assertions run against the real `serve`/`ServerHost` listener over
  raw TCP, with no test-only Axum adapter, no middleware stub, no in-process
  route table shortcut.
- The boundary is: seeding = storage API; verification = wire response.
  Never assert on storage internals as a substitute for the wire
  assertion; never use the wire as a substitute for correct seeding.

## Support reuse pragmatics

- Reuse `Fixture`, `reserve_loopback_addr`, `start_host`, `stop_host`,
  `raw_get`, `wait_host_ready`, `parse_fixture_config`,
  `assert_complete_login_runtime`, `issue_restored_session`,
  `synthetic_evidence`, `FIXED_POLICY_FINGERPRINT`,
  `write_prerequisites`, `full_console_config`, `loopback_console_config`,
  `host_args` verbatim from `console_login_startup.rs` — either by adding
  the new tests to that file (preferred if total growth stays under ~1500
  lines) or by extracting the helpers into a sibling `tests/support/
  console_host.rs` module without copying the whole 964-line file.
- Do NOT wholesale-copy `console_login_activation.rs` (1088 lines, TLS
  Python driver, different problem domain).
- If a helper needs signature widening (e.g. `raw_get` accepting a method
  or a body), widen it in place; do not fork it.

## Bounded local checks, no silent retries

- All readiness waiting uses the existing `wait_host_ready` 10-second
  bound. No extra retries. If a host fails readiness, the test fails;
  do not re-bind to a different port as a workaround.
- If observed behavior contradicts the contract (e.g. a revoked session
  still authenticates, or a success row is unreachable for the authorized
  control), the test records the contradiction as evidence and FAILS. Do
  not weaken the assertion, do not change production, do not document a
  workaround. Surface the failure in the quick SUMMARY.
- Exact connection-count oracles and startup-canary behavior from the
  existing fixture remain authoritative; do not bypass them.

## What is NOT a deliverable

- No new AUTH_AMBIGUOUS production logic (already shipped).
- No new storage migration, schema, or config key.
- No claim that PG parity holds without running PG end-to-end.
- No claim that a 401-only negative proves the positive contract.

## Open / uncertain items (report honestly, do not invent)

- Exact storage API for creating/removing a role binding for a synthetic
  principal in a seeded fixture (to be confirmed in implementation; if
  missing, S-23 must be rescoped openly rather than silently weakened).
- Whether `crates/ontoforge` PG-backed `serve` is reachable under the
  cached embedded-PG harness without new dependencies (S-25 gate).
- Exact wire shape of the "authorized but not granted" control on
  `/api/objects/Airport/BER` (403 vs per-row visibility); pin against
  observed behavior, cite in the test comment.

## Verification

- New tests in `console_login_startup.rs` (or sibling file) pass on the
  Windows host with `cargo test -p ontoforge --test console_login_startup`
  (or the sibling test target) in the B3i02-free window.
- No regressions in the existing real-serve acceptance tests
  (`real_serve_*` set) in the same target.
- `cargo fmt --check` clean; `cargo clippy -p ontoforge --tests` clean
  at the existing workspace lint level.
- A brief evidence note written to `.tmp-261204-pvf/` capturing observed
  statuses and, for S-25, either the parity result or the precise
  blocking reason.

## Done means

- S-15, S-21, S-22, S-23, S-24 each have a real-listener test in the
  suite, each with a meaningful positive control (exact success row or
  exact fail-closed behavior) — not 401-only assertions.
- S-25 is either implemented end-to-end against PG or explicitly marked
  pending with the exact blocking reason recorded; no extrapolation.
- No production diffs; no commits; no staging; no new migrations; no new
  dependencies for PG parity.
- Uncertainties are reported as uncertainties.
