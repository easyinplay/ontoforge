# 261204-pvf task plan — P-05 slice 2 HTTP session evidence

## Review revision acceptance gate (2026-12-04)

The execution notes below describe the first pass, not final acceptance.
The quick SUMMARY will supersede its results after independent rerun and review.

- Reuse shared test support without weakening the existing startup regressions.
- Pin S-21's ungranted control to HTTP 404. Describe reopen as a fresh Host and
  EditStore within the same test process, not a process restart.
- Require a live positive before stopping the Host for S-22B/C. S-22B
  establishes terminal expiry across downtime at the absolute boundary, not
  which guard rejected. S-22C must still be before the identity and absolute
  deadlines when the response is checked.
- For S-24, control for key availability with a positive HTTP response and
  limit no-leak/side-effect claims to the inspected response and fixture files.
- Record S-25 as pending unless the entire same-contract HTTP matrix actually
  runs against both backends. Store-only parity or a 200-only smoke is not enough.
- Rerun both HTTP targets, formatting and scoped Clippy independently; require
  a read-only review of the revised test diff. No production fixes or new TDD
  implementation cycle: this task revises evidence for existing behavior only.

## Scope reminder

Defensive regression verification only, synthetic localhost, test-only under
`crates/ontoforge/tests/`. No production edits, no deps, no real credentials,
no staging, no commits. Lead corrections applied (see PLAN + lead brief).

## Key design decisions (locked after code reading)

### D1: Airport/BER row does NOT exist by default — must seed

`Airport` in `examples/ontologies/aviation/objects.yaml` is `backing: editOnly`
with NO fixture CSV. `reload` creates no rows for editOnly types. The
activation test (`console_login_activation.rs:957`) explicitly comments "The
seeded aviation ontology is absent here (no object rows)".

Therefore: the plan's premise "the aviation Airport/BER row already used by
the suite" is inaccurate — there is no seeded BER row. To satisfy the lead
correction ("seed an actual visible row and assert exact 200 plus expected
identity"), we seed one Airport row via the PUBLIC `import` API
(`ontoforge_storage::import::import` with `ImportTarget::Object`). This is
test-only fixture setup through a public API, not a production hook.

Airport properties: `code` (pk, required), `name` (required), `city`,
`country`, `location`. BER row: code=BER, name="Berlin Brandenburg",
city=Berlin, country=Germany. Location optional — omit (CSV empty).

### D2: scope/authorization model — dispatcher grants Airport with NO rowFilter

Scope is document-based, applied via `scope_apply` (public storage API).
`examples/scopes/aviation/roles.yaml`:
- `dispatcher`: objectTypes.Airport properties=[code,name,city,country],
  NO rowFilter → all rows visible. Flight has rowFilter.
- `crewScheduler`: Pilot + Flight(homeAirports rowFilter). NO Airport.
- `maintenanceLead`: Aircraft + MaintenanceRecord. NO Airport.

`for_principal`: `Subject::User(id)` matches `principal.id.as_str()` =
`<iss>|<sub>`; `Subject::Group` matches token groups.

To grant the synthetic principal Airport read, we bind dispatcher to
`Subject::User("<iss>|synthetic-user")`. We do NOT reuse the aviation scope
verbatim (it binds dispatcher to `group: dispatchers`); instead we author a
minimal test scope directory with one role shaped like dispatcher's Airport
grant and a user binding to the synthetic principal. This keeps the test
self-contained and lets S-23 remove exactly that binding.

The synthetic evidence helper already uses subject `synthetic-user` and issuer
`https://unused-idp.invalid/tenant`, so principal id =
`https://unused-idp.invalid/tenant|synthetic-user`.

### D3: controls required by lead

- Anonymous 401: no cookie, no bearer.
- Valid-but-not-granted exact denial: a principal that authenticates but has
  no Airport grant. Garbage cookie does NOT substitute. Implementation: a
  second synthetic session whose subject is NOT bound to the role (e.g.
  subject `other-user`, no binding). Observe exact status (404 vs 403) and
  pin. Per plan: pin against observed reality, cite in comment.
- S-23: same still-valid cookie, binding removed → exact authorization denial
  (NOT 401 — lead forbids accepting 401 as freshness evidence), plus an
  independent still-granted control (a second user whose binding remains).

### D4: time control for S-22 (absolute/idle expiry across downtime)

The host uses `SystemSessionClock` — no clock seam into the serve path. The
ONLY way to make a session expired-at-restart is to construct its persisted
timeline so the deadline is already in the past relative to real wall clock,
while still passing `create`'s validation at creation time.

Constraint: `create` validates `check_session_time(timeline, now)` with real
`now`. `idle_expires_at = min(now+idle, absolute, identity_deadline)`,
`absolute = now + absolute_seconds`. So at creation the deadlines are always
in the future. We CANNOT create an already-expired session through `create`.

Re-read lead correction: "absolute/idle test shapes must pass valid timeline
construction and prove the intended deadline rather than malformed evidence,
otherwise report gap."

Valid-timeline options:
(a) Manipulate the persisted row AFTER create via the test-only Inspect-style
    direct SQL UPDATE (rewind absolute_expires_at / idle_expires_at into the
    past, keeping DDL ordering invariant `created < absolute`,
    `last_activity < idle <= identity <= absolute`). This is fixture seeding
    through the same shape the storage suite uses, NOT a production path. But
    it mutates a row post-create — is that "valid timeline construction"? The
    ordering invariants can be preserved; the deadlines are internally
    consistent. The evidence plaintext is NOT touched (deadlines live in clear
    columns, not the sealed snapshot — verify: snapshot holds
    issued/verified/token_expiry; created/absolute/idle are row columns).
(b) Wait in real time: configure a tiny idle/absolute (e.g. 2s), create, then
    actually sleep past the deadline before restart. This is real valid
    construction with zero row manipulation, at the cost of a few seconds.

Decision: prefer (b) real-time where the window is small. `idle_seconds` and
`absolute_seconds` are config-driven; the policy requires `idle <= absolute`
and positive. Minimum 1s. But `identity_deadline = min(token_expiry,
issued+900, verified+900, absolute)`. token_expiry in synthetic evidence is
`now+900`. So absolute can be as small as 1s. We can author a dedicated config
with absolute_seconds=2/idle_seconds=1 for the expiry tests, create the
session, sleep ~3s, restart, assert 401. This is honest valid construction.

BUT: the same fixture config is used across scenarios. For S-22 we need a
separate fixture whose `[browser_session_policy]` has tiny durations. The
fingerprint is independent of durations? Verify: fingerprint covers issuer,
client, origin, groups claim, principal attrs — NOT durations (per the FIXED
fingerprint doc). So the same FIXED_POLICY_FINGERPRINT works. Confirm at
implementation.

If real-time proves flaky or the timeline cannot be made valid, fall back to
(a) with ordering preserved, and document which was used. If neither is
honestly constructible, report gap per lead.

### D5: S-24 distinct-key-id is the unknown-key case

Lead: "distinct key ID is the unknown-key case; swapping material under
existing key ID is decryption mismatch and must not be conflated."

The sealed envelope carries a key id. Unknown-key = the active keyring at
restart does not contain the key id the envelope was sealed under. To produce
this honestly: seal under key id `current`, then restart with a keyring whose
files list uses a DIFFERENT id (e.g. `other`) — distinct key id, so the
envelope's key id is unknown to the ring. This is the genuine fail-closed
unknown-key path.

The existing `SESSION_KEYS` uses id `current` + file `snapshot.key`. For the
variant we rewrite server.toml's `[browser_session_keys]` to id `other` and
file `other.key` (distinct key id AND distinct file). This exercises
unknown-key, not decryption-mismatch. Separately, the delete-key variant
removes the file → startup fail-closed per existing posture (pin observed).

Note: serve reads server.toml fresh at each start; editing the fixture's
server.toml between restarts is fixture reconfiguration, not production
change. The sealed snapshot bytes/key material are never echoed — assert no
ciphertext/key leakage in the 401 body.

### D6: S-15 bearer shape

Lead: "use a fixture-issued genuine synthetic bearer where available for S-15,
not an unsigned JWT; otherwise note carrier-only proof and limits."

S-15's assertion target is the selector-level AUTH_AMBIGUOUS: the mere
co-presence of two well-formed carriers triggers 403 before either leg is
authenticated. The bearer need NOT validate — but it must be a well-formed
`Bearer <token>` carrier. Check whether a genuine signed dev OIDC token can be
minted in-fixture. The `[auth.oidc]` in the loopback config points at an
unused `.invalid` issuer with no reachable JWKS, so a genuinely-signed token
cannot be validated by the host. If no fixture-signed bearer is available,
document carrier-only proof: the ambiguity is selector-level, so an
unsigned-but-well-formed bearer header is sufficient to prove the wire shape,
and that is the honest limit. Investigate `ontoforge-auth` test fixtures for a
signing helper before deciding.

## Implementation shape

Single new test file `crates/ontoforge/tests/console_session_evidence.rs`
(sibling, per plan's "sibling test file under the same directory" allowance).
console_login_startup.rs is 964 lines; adding ~6 scenario tests + seeding
helpers would push it well past 1500. Extract-free: duplicate the minimal
helper set into the new file (the file header of activation already notes the
server crate's test helpers are not importable; the same applies across
integration test binaries — each integration test file is its own crate).
Copying the small helper set (Fixture, raw_get, start_host, etc.) is the
established pattern (activation duplicated them too).

Wait — re-read plan: "either by adding the new tests to that file (preferred
if total growth stays under ~1500 lines) or by extracting the helpers into a
sibling tests/support/console_host.rs module without copying the whole
964-line file." Extraction into tests/support/console_host.rs shared by both
binaries is the plan-preferred route. Verify integration-test support module
mechanics: `#[path]` inclusion. Choose extraction to avoid duplication, but
only if it does not disturb the existing 12 tests' behavior. Actually moving
helpers out of console_login_startup.rs means editing that file — allowed
(same directory, test-only) but increases blast radius. Decide at
implementation: lowest-risk honest route is a sibling support module included
by both files via `#[path]`; console_login_startup keeps its own copies
untouched (no edit to the passing file), new file uses the support module.
Hmm — that duplicates. Reconsider: simplest honest route that the plan
explicitly permits is extracting helpers into support module and having BOTH
files include it; editing console_login_startup.rs to delete the moved helpers
is mechanical and low-risk, and the existing tests must still pass (regression
check covers it). Choose that.

## Per-scenario status target

- S-15: real-listener test, exact 403 + AUTH_AMBIGUOUS, no UNAUTHENTICATED
  collapse. Bearer shape per D6.
- S-21: exact 200 + row identity (code=BER) positive; anonymous 401; valid-but-
  not-granted exact denial (pin observed); restart same key → same 200.
- S-22: revoke → restart → exactly 401; absolute expiry (valid construction
  per D4) → exactly 401; idle expiry → exactly 401.
- S-23: binding freshness — positive control 200 with grant; remove binding,
  restart, same cookie → exact authorization denial (NOT 401); independent
  still-granted control remains 200/visible.
- S-24: distinct-key-id unknown-key → exactly 401; delete-key variant pin
  startup posture; no ciphertext/key leakage in body; no new key file
  generated.
- S-25: investigate PG-backed serve reachability. If not reachable without
  scope expansion → mark pending with exact blocker (lead forbids treating
  positive-only smoke as parity).

## Resolved during implementation (evidence)

- **fingerprint independence from durations: CONFIRMED.** `policy.rs` binds
  only issuer/client_id/origin/groups_claim + principal_attrs. Same
  FIXED_POLICY_FINGERPRINT valid across idle/absolute configs.
- **valid-but-not-granted wire shape on /api/objects/Airport/BER: OBSERVED =
  404.** A genuine authenticated session for a subject with no Airport binding
  returns exact 404 (the type is absent from the principal's scope → no rows →
  NOT_FOUND), NOT 401, NOT 403, no UNAUTHENTICATED envelope. This is the
  per-row visibility flip shape the plan anticipated. S-23's "exact
  authorization denial" on this route is therefore 404, pinned against the
  still-granted control that returns 200 on the same row.
- **scope_apply mechanics: CONFIRMED.** Needs active definition present;
  row_filter_properties from compile_scope().row_filter_properties(); plan
  then apply with plan.hash.
- **S-21 PASSING**: exact 200 + `"BER"` row identity positive, anonymous exact
  401, valid-but-not-granted exact 404, close/reopen same-cookie exact 200.
- **dev-token genuine bearer for S-15**: dev tokens require --dev mode, which
  is mutually exclusive with console login (fail-closed). No non-dev genuine
  signed bearer can be validated by this host (issuer is unused .invalid, no
  reachable JWKS). DECISION: carrier-only proof. AUTH_AMBIGUOUS is a
  selector-level rejection that fires before either leg authenticates; a
  well-formed Bearer header is sufficient and is the honest limit. Documented
  in the test comment + evidence note.

## Open questions to resolve during implementation

- (resolved above)

## First-pass execution report (2026-12-04; superseded by review gate above)

The first pass added `crates/ontoforge/tests/console_session_evidence.rs`
without editing `console_login_startup.rs`. The independent review rejected
that pass as final evidence, including its duplicated fixture and overbroad
S-22B and S-24 claims. The results below are historical, not acceptance.

- S-15 PASS — exact 403 + AUTH_AMBIGUOUS, no UNAUTHENTICATED collapse; carrier-
  only bearer proof with documented limit.
- S-21 PASS — exact 200 + `"BER"` identity positive, anonymous exact 401,
  valid-but-not-granted exact 404, close/reopen exact 200.
- S-22 PASS (3 tests) — revoke/restart exact 401; absolute expiry exact 401;
  idle expiry exact 401, all valid wall-clock construction.
- S-23 PASS — binding removal flips to exact 404 (NOT 401) on same still-valid
  cookie; independent still-granted control stays exact 200.
- S-24 PASS (2 tests) — distinct-key-id unknown-key exact 401 fail-closed;
  missing-key startup fail-closed; no leakage, no silent key generation.
- S-25 PENDING — exact blocker recorded in `.tmp-261204-pvf/evidence.md`
  (test-harness dependency injection is scope expansion; serve path itself is
  not the blocker). Not extrapolated.

Verification: 8/8 new tests pass; 12/12 `console_login_startup` regression
pass; `cargo fmt --check` clean; `cargo clippy -p ontoforge --tests` 0 warnings.
No production diffs, no dependencies added, no commits, no staging.
