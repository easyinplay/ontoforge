# 261202-u6w: Phase 13 P-05 slice 1 — cookie request-authentication composition core (offline)

Status: implementation plan, ready to execute against the cited artifacts. Scope
is **offline only**: the session-aware authentication composition and its
unit/handler-level evidence, implementable and testable without any real network
listener. Everything listener-dependent (the M-16/S-15/S-21..S-25 HTTP evidence
matrix) is explicitly inventoried in §7 for the follow-up slice and is **not**
silently dropped.

This document's factual claims were verified by reading the cited code at
authoring time. Items not verifiable are marked UNVERIFIED in §10.

## Inputs read before authoring

- `.planning/quick/261130-gxf-phase-13-scope-production-activation-gat/PLAN.md` —
  P-05 statement (lines 186–216), Slice B grouping (lines 490–498: "P-05 itself
  is too large for one quick task … 2–3 implementation units with distinct file
  ownership"), risk §5.
- `.planning/quick/261130-hmp-phase-13-p00-target-state-matrix-lock/PLAN.md` —
  M-16/M-17 (post-activation cookie rows), D-01..D-04 (disabled-state owner
  locks), §8 citation index ("P-05 acceptance cites: M-16, M-17, D-01, D-02,
  D-03, D-04"), F-03 flag.
- `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` — §1.4
  (`AUTH_AMBIGUOUS` 403, `UNAUTHENTICATED` 401), §6.3 (session store, per-request
  disabled check), §6.4 (request authentication, fresh compile, no cached
  positive authorization).
- `.planning/quick/261202-l5t-phase-13-p06-t2-coherence-race-harness/SUMMARY.md` —
  CR closure statement: "P-05 may cite CR-1..CR-8 as satisfied at the store
  layer; its remaining work is composition wiring, not storage evidence."
- `.planning/quick/261201-phq-phase-13-p06-t1-decision-seam-storage/SUMMARY.md` —
  `session_decision` seam delivered; migration `0008_user_disabled.sql` exists
  on both backends (verified in `crates/ontoforge-storage/migrations/`).
- `.planning/quick/261201-dws-phase-13-p06-coherent-read-adjudication/PLAN.md` —
  adjudication §5 (option a), §7 (D-01 interaction: absent row = not disabled;
  bearer conditional is P-05's design point; login-issuance enforcement is
  P-03/P-05 scope), §9.1 (server wiring is P-05 scope: "cookie path replaces
  the restore+snapshot pair with one `session_decision` call, then compiles
  post-commit").
- Code, read in full or at the cited regions:
  `crates/ontoforge-server/src/context.rs` (complete),
  `crates/ontoforge-server/src/lib.rs` (complete),
  `crates/ontoforge-server/src/error.rs` (complete),
  `crates/ontoforge-server/src/rest.rs` (handler call sites, `body_context`),
  `crates/ontoforge-auth/src/request_credentials.rs` (complete),
  `crates/ontoforge-auth/src/session_csrf.rs` (existence/docs only — P-07 not designed here),
  `crates/ontoforge-auth/src/session_identity.rs` (complete),
  `crates/ontoforge-auth/src/session.rs` (complete),
  `crates/ontoforge-auth/src/authn/mod.rs` (`authenticate` signature — raw token,
  no scheme prefix),
  `crates/ontoforge-storage/src/browser_sessions/decision.rs` (complete),
  `crates/ontoforge-storage/src/browser_sessions/mod.rs` (complete),
  `crates/ontoforge-storage/src/browser_sessions/restore.rs` (complete),
  `crates/ontoforge-storage/src/browser_sessions/revoke.rs` (complete),
  `crates/ontoforge-storage/src/scope_store.rs` (complete),
  `crates/ontoforge-storage/src/request_snapshot.rs` (complete),
  `crates/ontoforge/tests/console_login_startup.rs` (the E-03 negative pair and
  the `issue_restored_session` fixture pattern, lines 505–602).

---

## 1. Composition shape — exact answer

### 1.1 Where the session-aware path lives

**One new sibling module: `crates/ontoforge-server/src/cookie_auth.rs`.**
`context.rs` is not extended internally; instead `context::build` is split into
a thin public entry and a crate-private bearer-only core, and
`context::context_from_headers` becomes a dispatcher. The split shape:

```
context_from_headers(host, headers, api_name)           <- rest.rs / MCP call sites (unchanged signature)
  |
  +-- has_forged_context check                          <- exact existing list, exact existing position (first)
  |
  +-- cookie_auth::select_carrier(&headers)             <- extraction adapter over select_request_credentials
        |
        +-- Ambiguous        -> 403 AUTH_AMBIGUOUS            (terminates; never falls through)
        +-- Malformed/TooLarge -> 400 INVALID_REQUEST         (terminates)
        +-- Absent           -> 401 UNAUTHENTICATED           (terminates)
        +-- Authorization(_) -> build_bearer(host, headers)   <- today's build() body, byte-identical semantics
        +-- SessionCookie(_) ->
              host.browser_session_keys + browser_session_policy both present?
                |-- no  -> 401 UNAUTHENTICATED                (fail closed, non-enumerating: same envelope as
                |                                               Absent — a host without session infra cannot
                |                                               authenticate cookies, and the response must not
                |                                               reveal which leg failed)
                +-- yes -> cookie_auth::authenticate_cookie(host, cookie, api_name, request_id)
```

`authenticate_mcp` keeps calling `context_from_headers` — the cookie path
activates there too without any MCP-specific work. Matrix §1.2 records that the
matrix deliberately does not specify cookie behavior on `/mcp`; this slice does
not either — it makes no MCP-specific assertion, adds no MCP-specific test, and
the follow-up listener slice must not claim one. Contract §6.8 already says the
cookie is not an MCP credential; harmonizing the matrix with whatever the
dispatcher's existence implies is recorded as a **flag for the follow-up slice's
adjudication input** (§8), not resolved here.

### 1.2 Why a new module rather than growing `context.rs`

- `context.rs` today is 535 lines mixing admission control, MCP session
  ownership, the action task registry, and authentication. The cookie decision
  flow is a self-contained security-critical unit (the project's "highest
  review-burden region" per the adjudication §6); a dedicated module keeps the
  diff to `context.rs` minimal and mechanical — moving `build`'s body unchanged
  into `build_bearer` plus rewiring the two entry functions.
- The bearer path must stay **byte-identical in behavior** (scoping-map P-05
  acceptance). The cleanest enforceable shape for that requirement is: the
  bearer code moves textually unmodified behind a new private name, and a
  regression test pins its observable outcomes (§6 matrix row B-1). Any design
  that threads cookie branches *inside* the bearer function invites accidental
  semantic drift at exactly the lines that must not drift.

### 1.3 Per-credential-shape decision flow (exact)

Input: `HeaderMap`. `cookie_auth::select_carrier` builds
`authorization_values: Vec<&[u8]>` from `headers.get_all(header::AUTHORIZATION)`
and `cookie_values: Vec<&[u8]>` from `headers.get_all(header::COOKIE)`, calls
`select_request_credentials`, and maps:

| Selector outcome | Wire response | Notes |
|---|---|---|
| `Err(Ambiguous)` | **403 `AUTH_AMBIGUOUS`** | Contract §1.4 row; M-16. Bearer+cookie both well-formed. This is the FIRST new wire string this slice introduces |
| `Err(Malformed)` / `Err(TooLarge)` | **400 `INVALID_REQUEST`** | Extraction-layer rejection, same family as the forged-context 400 and the login handler's extraction idiom. Never falls back to the other carrier (selector semantics, E-08) |
| `Ok(Absent)` | **401 `UNAUTHENTICATED`** | Identical envelope to today's no-bearer case |
| `Ok(Authorization(raw))` | bearer path, see below | The selector's raw bytes include the scheme; see 1.4 |
| `Ok(SessionCookie(raw))` | cookie path, see 1.5 | raw bytes are the cookie value octets; UTF-8 conversion is infallible by selector byte-class guarantee (0x21–0x7e subset), enforced at construction |

### 1.4 Bearer path — byte-identical behavior, one verified subtlety

`build_bearer` is today's `build` body verbatim. Verified subtlety the plan
must state because it constrains the adapter: **the selector hands raw
`Authorization` header bytes including the scheme**, while
`Authenticator::authenticate` takes the token *without* the `Bearer ` prefix
(`authn/mod.rs:79`). Today's `build` strips exactly `strip_prefix("Bearer ")`
and treats non-matching as absent → 401. The adapter must reproduce this
exactly:

```
let bearer = std::str::from_utf8(raw).ok()         // selector already guarantees ASCII-visible bytes;
                                                   // conversion cannot fail but is written defensively
    .and_then(|v| v.strip_prefix("Bearer "));
match bearer {
    Some(token) => proceed with authenticate(token)     // today's success path
    None        => 401 UNAUTHENTICATED                  // today's non-Bearer-scheme path
}
```

Consequence worth recording: under today's code a request carrying **only** a
non-`Bearer`-scheme Authorization header yields 401 — and under the new
dispatch it still yields 401 (never 400), because scheme-checking happens inside
`build_bearer` exactly as before. A request carrying a non-Bearer Authorization
header **plus** a well-formed session cookie yields 403 `AUTH_AMBIGUOUS`
(selector-level: two well-formed carriers) — the same as bearer+cookie. This is
the selector's documented semantics ("at most one of bearer/session cookie")
applied uniformly; the plan asserts it in test row D-4.

### 1.5 Cookie decision flow — `authenticate_cookie` exact order

```text
authenticate_cookie(host, cookie_str, api_name, request_id):
  1. sessions = BrowserSessionEvidenceStore::new(
         &host.store, keys, policy, &SystemSessionClock)     <- construction binds references only, no I/O
  2. decision = sessions.session_decision(cookie_str).await
       Err(_)                                -> 401 UNAUTHENTICATED     <- ALL variants collapse (see below)
       Ok(d) if d.principal_disabled()       -> disabled enforcement, step 3
       Ok(d)                                 -> proceed, step 4
  3. DISABLED ENFORCEMENT (D-01 point 3, exact answer to question 2):
       a. Compose the 401 UNAUTHENTICATED response value FIRST (pure, no I/O).
       b. sessions.revoke_cookie(cookie_str).await  — fire-and-log:
          the return value is discarded except that a tracing/debug log line
          records failure without payload; NO error propagation, NO retry.
       c. Return the pre-composed 401.
  4. compile_scope(&ScopeInputs {
       ontology: &decision.active().ontology,
       profile: None,
       attrs: &attr_types(Some(&host.auth_config)),
       scope: decision.scope(),
       sources: None,
     })                                          -> Err(_) => 503 SCOPE_UNAVAILABLE   (verbatim bearer idiom)
  5. RequestContext {
       principal: decision.evidence().principal().clone(),
       active: Arc::clone(decision.active()),
       scope: compiled.for_principal(principal),
       drift: crate::state::for_host(host).drift_view(decision.active()),
     }
```

**Error-collapse rationale.** `SessionStoreError` has five variants
(`InvalidSession`, `InvalidEvidence`, `InvalidConfiguration`, `Conflict`,
`Unavailable`). M-16/M-17 lock the cookie-negative surface on reads to exactly
one status: "The 401 outcomes of M-16 are the **only** cookie-negative statuses
on read routes — no 403 leaks the difference between 'no valid session' and
'valid session, insufficient scope'". The variant collapse is not merely
oracle-hygiene but matrix law: distinguishing `Unavailable` (503) from
`InvalidSession` (401) would (a) create a second cookie-negative status M-17
forbids, and (b) leak store-health through the authentication oracle.
`Conflict` is unreachable as a returned variant in practice (the seam retries
internally up to `MAX_ATTEMPTS`) but collapses identically — fail closed, no
distinction. This is the same discipline the storage facade itself documents
("the decision facade must not distinguish 'definition missing/corrupt' from
'database down'") lifted one layer up.

**No `record_login` on the request path** — see §4.

**Idle-touch note.** `session_decision` already applies the guarded
activity/idle touch inside its transaction (decision.rs module docs, restore.rs
shared helpers) — sliding-session renewal is inherited, not reimplemented.

## 2. Disabled enforcement — exact answer (D-01 point 3, D-04)

The seam REPORTS `principal_disabled`; it never denies (decision.rs design
point, deliberate). Enforcement therefore lives entirely in
`authenticate_cookie` step 3:

- **Primitive**: `revoke_cookie` — not `revoke_digest`. Rationale: the caller
  holds the cookie string already; `revoke_cookie` digests it internally
  through the same private parser; using it avoids a second digest derivation
  path in server code and keeps the server crate free of any digest-handling
  surface. Cost: none — same primitive, one extra parse of input already
  validated.
- **Order**: response composed BEFORE revocation; revocation attempted;
  response returned regardless of revocation outcome. Rationale: the response
  composition is pure and infallible, so composing first costs nothing and
  makes the enforcement structurally incapable of skipping the revocation
  attempt (as opposed to ordering revocation-first, where an early return on
  revocation error could skip it — or worse, propagate). The D-01 order is
  "401 **plus** revocation of the session row presented" — both must happen;
  neither gates the other.
- **If revocation fails**: the 401 is still returned; the failure is logged
  (counts-free, payload-free — never the cookie, never the principal) and
  otherwise swallowed. This is fail-closed-correct, not a gap: the presented
  row is either (a) revoked — terminal, every future use denies at the seam;
  or (b) not revoked — but the principal's `disabled_at` is still set, so
  every future use hits step 3 again and re-attempts revocation. D-04's
  piecemeal semantics is exactly this: "each session dies on its next use".
  A persistent revocation failure therefore degrades to per-request 401s —
  availability cost, never a security hole. The plan requires a test proving
  the 401 is returned even when revocation cannot succeed (test row E-5 uses
  a revoked-then-absent or store-closed shape — see §6).
- **D-04 piecemeal locked**: no cascade across the principal's other sessions
  is implemented or implied; atomic cascade is Phase-14 design space.

## 3. D-03 bearer wiring — evaluation and recommendation

**The question**: do bearer principals map to `of_user` rows (reading a) or not
(reading b)? Verified facts:

- `record_login` has **zero production callers** today (verified: grep finds
  only `scope_store.rs` itself and `tests/scope_store.rs`). Bearer
  authentication verifies the JWT and compiles scope without ever touching
  `of_user` — there is no principal→`of_user` mapping hook anywhere on the
  bearer path.
- The adjudication §7 item 4 records: "if P-05 wires bearer→`of_user` mapping,
  the correct shape is already available — the bearer path's `request_snapshot`
  is itself a single transaction, so adding the `of_user` read inside it is
  coherent at trivial cost."
- But the trivial-cost observation covers only the *read*. Reading (a) requires
  first **creating** rows to read: wiring `record_login` into the bearer path
  (login bookkeeping that has never existed in production), plus rate-limiting
  it (`LoginRecorder` exists precisely because "a busy API would otherwise write
  a row on every request" — scope_store.rs:730), plus a per-request store read
  on a path designed to need none, plus its failure-mode adjudication (what
  happens when the user-row read fails — deny bearer API clients on a control-
  plane-table outage?), plus its evidence matrix. That is a scope expansion
  with its own security-sensitive failure semantics, not a trivial addition.

**Recommendation: reading (b) — bearers do not map to users.** The plan states
explicitly, as the matrix requires ("P-05's acceptance must state the choice
explicitly"):

> **D-03 resolution (this slice): bearers do not map to `of_user`; the
> bearer-side per-request disabled check does not activate.** Enforcement of
> D-01 covers exactly two of its three points in the activation scope: login
> issuance (P-03/P-05 wiring, §4) and per session-authenticated request (this
> slice). The bearer surface — machine/API automation — is unaffected by the
> user-disabled feature in this phase. The conditional in the owner lock ("if
> bearers map to users") evaluates **false** under the as-built architecture:
> no production path creates or reads `of_user` rows for bearer principals,
> and creating that mapping is a feature (login-time bookkeeping, write-rate
> control, failure-mode adjudication, evidence matrix) not a wiring detail.

Justification beyond cost:

1. **The cookie path does not depend on it.** `session_decision` reads
   `disabled_at` by the session row's own `principal_id`; absent rows read as
   not-disabled (deliberate seam semantics). Cookie enforcement works
   regardless of whether bearer ever writes rows.
2. **The break-glass actuation (D-02) is session-shaped.** The documented
   operator emergency path — direct SQL setting `disabled_at` — targets browser
   sessions of a compromised human user, and D-04's piecemeal revocation is the
   session-row cascade. Bearer tokens for machine automation have independent
   revocation leverage: IdP-side key rotation, issuer removal, and (per D-02)
   deployment session-epoch advance does not apply but IdP-side disablement
   does — bearer JWTs are short-lived and re-verified per request against live
   JWKS; a disabled-at-IdP identity stops authenticating at token expiry
   regardless. The gap is real but bounded by token lifetime, and closing it
   is Phase-14 management-surface design space where the writer surface
   exists.
3. **Choosing (a) silently expands the blast radius of the control-plane
   store onto every business API read** — a coupling the bearer path was
   explicitly designed without ("verifies the JWT and compiles scope without
   ever touching `of_user`"). That coupling decision deserves its own
   adjudication with the owner, not a quick-task implementer's default.

This resolution is recorded as a **statement required in the slice SUMMARY**
(the matrix's exact requirement), and flagged as a known divergence candidate
for owner ratification at the follow-up slice's review (§8) — the owner lock's
conditional phrasing delegated the reading to P-05, and this plan exercises
that delegation explicitly rather than silently.

## 4. `record_login` wiring — placement decision

**Decision: login-issuance `record_login` wiring belongs to the P-03-window
slice, not this slice.** Dependency structure:

1. **D-01 point 2's enforcement target is the issuance path**: "a disabled
   principal completing the OIDC flow is refused at session creation: no
   session row issued, wire response 403 `LOGIN_DENIED`". The check needs an
   `of_user` row to consult — which only exists if some earlier issuance (or
   break-glass) wrote one — and the refusal shapes the **callback handler's**
   response mapping (`ConsoleLoginError` gains or reuses a denial path
   producing `LOGIN_DENIED`). The wiring point is `ConsoleLoginRuntime::complete`
   → `create_from_validated_id_token` in `console_login.rs` / the handler in
   `console_login_handler.rs` — the login-surface files owned by the P-03
   track (slice A), not this slice's composition files.
2. **This slice has zero dependency on it.** The per-request disabled check
   reads `disabled_at` through the seam; absent rows (the universal state
   until some `record_login` wiring exists) read as not-disabled — correct,
   tested (row E-4), and exactly the seam's documented semantics. The slice's
   evidence is fully constructible with direct-SQL `of_user` fixture writes
   (the D-02 break-glass path itself), which is precisely what the test matrix
   uses.
3. **Wiring it here would strand it.** `record_login` at issuance is only
   exercisable through the callback completion path, which is unrouted until
   P-03 lands route registration. Wiring it in this slice means writing code
   whose only evidence is artificial unit invocation of an inert handler —
   the exact "assembled but unwired" shape the scoping map criticizes as
   evidence-poor. In the P-03-window slice the same wiring is evidenced
   end-to-end through the synthetic login flow that already exists in fixture
   form (`console_login_http_composition.rs`).

Sequencing note for the follow-up slice: the D-01 point-2 wiring is
**independent of route registration** technically (the runtime method is what
changes), so it MAY land in the P-02/P-03 slice whichever comes first — the
recommendation is with P-03 because that is where its evidence becomes real.
Either way it is **not this slice**.

## 5. Principal reconstruction — exact answer

`session_decision` returns `SessionIdentityEvidence` exactly as
`restore_and_touch` returns it (decision.rs: "The restored identity evidence of
the session, exactly as `restore_and_touch` returns it"). Reconstruction is
therefore **zero reconstruction**: `evidence.principal()` returns `&Principal`
directly — the full `Principal { id, issuer, subject, groups, attrs }` captured
at session creation, carried verbatim through the sealed snapshot round-trip
(session_identity.rs:171–175). The composition:

```
let principal = decision.evidence().principal().clone();
...
scope: compiled.for_principal(&principal),
```

`compile_scope` consumes `decision.active().ontology` and `decision.scope()`
(the `ScopeSet` of the same committed instant) plus
`attr_types(Some(&host.auth_config))` — verbatim the bearer path's inputs shape
(context.rs:436–442) with `decision.active()`/`decision.scope()` substituted
for `snapshot.active`/`snapshot.scope`. `for_principal` then resolves the
principal's verbatim groups/attrs against the freshly compiled roles/bindings
— groups frozen at evidence time by design (ADR 0033), roles/bindings/definition
live at decision instant by design (D9-R3). No re-validation of the principal
shape is needed or wanted: the evidence was validated at capture
(`SessionIdentityEvidence::capture`) and integrity-protected since; the seam's
AEAD restore already rejects tampering before any of this runs.

One structural constraint to state: **`clone()` is required** because
`RequestContext.principal` is owned. The bearer path clones too
(context.rs:452 `principal.clone()`), so this is symmetric cost, not new.

## 6. Test strategy — exact offline matrix

### 6.1 What is testable offline, and how

The seam is exercised **in-process**: construct a real `EditStore` on a
temporary SQLite file (the project's standard fixture idiom), issue sessions
through the public evidence-store API exactly as
`console_login_startup.rs:551–602` does (`synthetic_evidence` shape: empty or
populated groups/attrs, eligible timeline, fixture fingerprint), and drive
`authenticate_cookie` / `context_from_headers` directly as async functions with
hand-built `HeaderMap`s. **No listener, no TCP, no hyper** — the composition
functions are plain async fns taking `&ServerHost<E>` and `HeaderMap`. The
E-03 negative test already proves this pattern works for issuing
restore-confirmed sessions offline. Scope/role state is written through
`scope_apply` (the existing test idiom) and `disabled_at` through direct SQL
(the D-02 break-glass shape). The engine generic `E` is satisfied by the
existing test-engine fixture used in `tests/unit/rest.test.rs`-style harnesses
or the minimal `Engine` stub the server tests already have; `drift` views
construct through `state::for_host`.

`authenticate_mcp`-level effects and the `admit` middleware are out of scope —
the composition layer below them is what is tested.

### 6.2 Test matrix (rows are individually assertable; all offline)

**A. Dispatch and extraction layer** (pure `HeaderMap` in, wire response out — no store needed beyond a valid fixture):

| Row | Input shape | Asserted outcome |
|---|---|---|
| A-1 | No `Authorization`, no `__Host-of_session` cookie | 401 `UNAUTHENTICATED` |
| A-2 | Bearer-only (valid token for fixture authenticator) | success: `RequestContext` principal = bearer principal; scope compiled; **byte-identical behavior proof** |
| A-3 | Bearer + valid session cookie | 403 `AUTH_AMBIGUOUS`, `x-request-id` present, envelope shape per `error::wire` |
| A-4 | Non-Bearer-scheme `Authorization` + valid session cookie | 403 `AUTH_AMBIGUOUS` (selector-level, §1.4) |
| A-5 | Duplicate `Authorization` headers + session cookie | 400 `INVALID_REQUEST` (malformed, never falls back) |
| A-6 | Cookie-only, value non-ASCII/quoted/empty-value malformed shapes (from the selector test corpus) | 400 `INVALID_REQUEST` |
| A-7 | Forged-context header present + otherwise-valid cookie | 400 `INVALID_REQUEST`, forged check fires FIRST (ordering pin) |
| A-8 | `Authorization` empty/whitespace-only + session cookie | 400 `INVALID_REQUEST` (malformed empty bearer never falls back to cookie) |

**B. Bearer regression floor** (byte-identical behavior):

| Row | Assertion |
|---|---|
| B-1 | Valid bearer → success; missing bearer → 401; garbage bearer → 401. Behavior asserted identical to pre-slice outcomes. **This is a behavior regression pin, not a source-diff pin** — the mechanical move of `build`'s body is verified by the compiler plus these outcomes |
| B-2 | Bearer success path compiles scope identically: a role/binding fixture where the bearer principal has a known grant — grant present in `PrincipalScope` |

**C. Cookie positive path** (store-issued sessions, in-process):

| Row | Assertion |
|---|---|
| C-1 | Valid session cookie → success: `RequestContext.principal` equals the evidence principal (id, issuer, subject, groups, attrs verbatim); `active`/`scope` present; drift view constructed |
| C-2 | Frozen-groups × live-bindings interaction (the ADR 0033 consequence, deliberately positive evidence): evidence carries group G; a role bound to G is applied AFTER session creation; next decision → grant PRESENT (frozen group resolved against live binding). Inverse control: role bound to G's complement never appears |
| C-3 | Binding removal effective next decision: binding present at C-2, then `scope_apply` removes it; next `authenticate_cookie` → grant ABSENT, same cookie, no re-issuance. **This is the offline core of S-23** |
| C-4 | Role narrowing effective next decision: role content narrowed via apply; next decision reflects narrowed role with frozen groups (single-generation coherence consumed from the seam — no mixed tuple assertion here, that is CR-3's already-accepted store-level evidence, cited not re-run) |

**D. Cookie negative path** (all → 401 `UNAUTHENTICATED`, byte-identical envelopes modulo request id):

| Row | Fixture shape |
|---|---|
| D-1 | Garbage cookie (not hex-64) — the E-03 regression floor half |
| D-2 | Well-formed but unknown cookie (never issued) |
| D-3 | Revoked session: issue, `revoke_cookie`, then use — 401; and the NEXT use is also 401 (terminal, no resurrection in-process) |
| D-4 | (moved to A-4) — reserved row, intentionally empty |
| D-5 | Expired sessions: (a) absolute expiry passed, (b) idle expiry passed — driven through policy durations + the store's clock seam at the fixture level, or through direct row manipulation if the public clock seam does not suffice; the exact fixture mechanism is decided at implementation and recorded in the SUMMARY |
| D-6 | Tampered snapshot row: corrupt the ciphertext bytes directly in SQL — 401 |
| D-7 | Wrong-key: host keyring lacking the sealing key — 401, fail closed (offline core of S-24, minus the no-leakage assertion which is storage-level already accepted) |
| D-8 | Wrong-epoch/fingerprint policy mismatch — 401 (deployment-shape negative) |

**E. Disabled enforcement** (D-01 point 3, D-04):

| Row | Assertion |
|---|---|
| E-1 | `disabled_at` set (direct SQL, break-glass shape) before request → 401 **and** the session row is revoked: verified by a subsequent raw `restore_and_touch`/`session_decision` call failing with `InvalidSession` |
| E-2 | Same with a valid pre-disable use in between: use succeeds (E-control), then disable, next use 401+revoked |
| E-3 | Piecemeal semantics (D-04): principal holds TWO sessions; disable; use session-1 → 401+revoked; session-2's row is NOT yet revoked (verify seam still returns it) but its next use → 401+revoked. **No cascade, each dies on next use** |
| E-4 | Absent `of_user` row → NOT disabled: session for a principal with no user row succeeds (the seam's absent-row semantics consumed correctly) |
| E-5 | Revocation-failure resilience: disabled principal, but the revocation path is made to fail (fixture: store closed or row already removed between decision and revocation — exact mechanism decided at implementation; the natural shape is direct-SQL deletion of the session row after the decision point, which the implementation must not assume impossible). Assert: **401 still returned**, no panic, no error propagation |
| E-6 | `disabled_at` NULL explicitly (row exists, column null) → not disabled, success |

**F. Host-shape gating:**

| Row | Assertion |
|---|---|
| F-1 | Host with `browser_session_keys: None` (or policy `None`) + valid-looking cookie → 401 `UNAUTHENTICATED`, byte-identical to the Absent case (non-enumerating pin) |
| F-2 | Host fully equipped + cookie path unused by bearer requests: bearer request on equipped host succeeds exactly as B-1 (no interference) |

**G. Structural/static pins:**

| Row | Assertion |
|---|---|
| G-1 | `AUTH_AMBIGUOUS` literal exists exactly at the wire-mapping site; grep-level pin that it maps to 403 per contract §1.4 |
| G-2 | `CSRF_MISMATCH`, `x-of-impersonate` remain absent (P-07 territory — this slice must not accidentally introduce them) |
| G-3 | The forged-context list is unchanged: exactly `x-principal`, `x-roles`, `x-scope`, `x-limits` |

Estimated test count: ~30 cases across one new test binary
`crates/ontoforge-server/tests/cookie_auth.rs` plus possible unit-test placement
for the pure dispatch mapping. Tripwires: existing suites must pass unchanged —
`cargo test -p ontoforge-server --lib`, the storage suite, and the auth suite.

### 6.3 What is explicitly NOT in this matrix

Everything requiring a real listener, a real browser-shaped client, or the
routed surface — inventoried in §7.

## 7. Deferral inventory — what the follow-up slice(s) must still close

Stated row-by-row so nothing is silently dropped. Each row names its blocking
dependency.

| Deferred item | Blocking dependency | Where it closes |
|---|---|---|
| **M-16/M-17 HTTP-form evidence**: valid cookie authenticates `GET /api/objects/...` on a real listener; garbage cookie 401; the E-03 valid-cookie half **flips** to positive; the garbage-cookie half re-runs unchanged as the regression floor | real listener (B3i02-flake environment; in-process axum composition evidence is NOT a substitute per the boundary doc) | P-05 follow-up slice (listener-dependent) |
| **S-15**: mixed bearer+cookie → `AUTH_AMBIGUOUS` in HTTP form on the routed surface (this slice proves the composition-layer mapping only) | real listener + routed surface | follow-up slice |
| **S-21**: restart persistence — close/reopen same SQLite DB + same keys, same cookie authenticates before expiry | listener + server restart cycle (store-level reopen evidence already exists in E-04 and is cited, but the HTTP composition across restart is separate) | follow-up slice |
| **S-22**: revoked sessions never resurrect across reopen, at HTTP level | as S-21 | follow-up slice |
| **S-23/S-24/S-25 in HTTP form**: binding freshness, unknown-key fail-closed, backend parity — this slice delivers their **offline composition core** (C-3, D-7) but the acceptance rows are listener-shaped | real listener; PG parity additionally needs the embedded-PG feature harness in the server crate | follow-up slice |
| **PG parity of this slice's own composition tests** (C/E/D rows on PostgreSQL) | embedded-PG harness pattern in server-crate tests (exists in storage tests; server-side reuse to be decided) | follow-up slice or this slice's execution-time stretch — decision recorded in SUMMARY |
| **D-01 point 2**: login-issuance disabled enforcement (403 `LOGIN_DENIED` at session creation) + issuance-side `record_login` wiring | the callback completion path — P-02/P-03 track files | P-03-window slice (§4) |
| **Bearer D-03 conditional closure**: owner ratification of reading (b), or a reading-(a) design if the owner reverses | owner decision input | follow-up slice review / owner adjudication |
| **MCP-surface harmonization**: matrix §1.2 does not specify cookie behavior on `/mcp`; the dispatcher's existence makes the question concrete | owner/matrix adjudication | follow-up slice review input (§8) |
| **P-07 adjacency**: `x-of-impersonate` forged-context extension; CSRF enforcement | P-07 | not this program slice at all — listed only so the boundary is visible |

## 8. TDD ordering, file inventory, verification gates, review protocol

### 8.1 File inventory (exact)

| File | Change |
|---|---|
| `crates/ontoforge-server/src/cookie_auth.rs` | **NEW** — `select_carrier` adapter, `authenticate_cookie`, disabled enforcement, error-collapse mapping. No CSRF, no impersonate, no route registration |
| `crates/ontoforge-server/src/context.rs` | **MODIFIED** — `build` body moved verbatim into crate-private `build_bearer`; `build` and `context_from_headers` rewired as dispatcher entries; `has_forged_context` untouched; everything else in the file untouched |
| `crates/ontoforge-server/src/lib.rs` | **MODIFIED** — one line: `pub mod cookie_auth;` (or `pub(crate)` — decide at implementation; the test binary needs the composition functions visible, integration tests use them through the crate's public or crate-visible surface exactly as `context` is exposed today) |
| `crates/ontoforge-server/tests/cookie_auth.rs` | **NEW** — the §6.2 matrix, or split unit/integration per existing idioms |
| possibly `crates/ontoforge-server/tests/support/` | **NEW/MODIFIED fixture** — session-issuance helpers adapted from `console_login_startup.rs`'s pattern (SQLite temp store, synthetic evidence, keyring/policy fixtures) |
| `crates/ontoforge-server/src/console_login.rs`, `console_login_handler.rs`, `console_login_response.rs` | **UNTOUCHED** — no login-surface changes |
| all storage/auth crates | **UNTOUCHED** — zero production diff outside ontoforge-server |

**Zero route registration in this slice.** No changes to the router in
`serve_initialized`. The composition is consumed by `context_from_headers`,
which already serves every existing route — no new routes are needed for the
composition to be live on the business surface, and `/api/auth/*` routes remain
P-03 territory.

### 8.2 TDD ordering

This slice is composition-of-verified-primitives, not algorithmic novelty;
the karpathy/TDD calibration is **test-first for behavior pins, implement-then-pin
for mechanical moves**:

1. **RED first — the regression floor and the dispatch pins.** Write A-1..A-8,
   B-1/B-2 against the CURRENT code: A-1/A-2/B rows must PASS immediately
   (they pin existing behavior — if any fails, the fixture is wrong, fix the
   fixture not the code). A-3..A-8 currently FAIL or are unexpressible (no
   dispatcher) — they are the red state.
2. **Mechanical move**: split `build` into `build_bearer` + thin `build` —
   no behavior change; B rows must stay green. Commit-shape checkpoint.
3. **GREEN — implement the dispatcher and `cookie_auth`**: A rows flip green.
4. **Cookie path evidence**: write C/D/E/F rows — most can be written red
   first since `authenticate_cookie` does not exist; implement; flip green.
5. **G rows** land as static pins at the end.
6. Refactor pass only if duplication emerged; tests green throughout.

Per-task behavior expectations are stated in the test rows themselves (each
row is its own specification), satisfying the TDD-without-ceremony shape this
composition work warrants. No dedicated `type: tdd` plan is needed — this is
one cohesive composition unit, not an algorithm with input/output tables.

### 8.3 Verification gates (execution-time, all offline)

```bash
cargo fmt --check
cargo clippy -p ontoforge-server --all-targets -- -D warnings
cargo test -p ontoforge-server --lib
cargo test -p ontoforge-server --test cookie_auth
cargo test -p ontoforge-auth          # tripwire: zero changes, must pass unchanged
cargo test -p ontoforge-storage --features sqlite   # tripwire: zero changes
```

Plus the grep-level structural pins (G rows). PG parity of the composition
tests is the stretch decision recorded in §7 — if attempted,
`cargo test -p ontoforge-server --features embedded-pg --test cookie_auth`
(or whatever feature shape the server crate uses) with the B3H idiom.
Windows loopback TCP is never involved: in-process composition only, so B3i02
does not gate this slice at all — which is precisely why the slice boundary
was drawn here.

### 8.4 B3H-weight review protocol

This slice sits in the region the adjudication §6 item 1 names the project's
highest review-burden code. The review weight matches a B3H slice:

1. **Independent review before acceptance** (the B3H idiom: reviewer reads the
   diff cold against this plan, the matrix rows M-16/M-17/D-01..D-04, contract
   §6.3/§6.4, and the adjudication). Review checklist minimum:
   a. Bearer-path byte-identical behavior — the move is textual, the adapter
      reproduces scheme-stripping exactly (§1.4), no behavioral drift in any
      error precedence (forged-context first, then selector, then auth).
   b. Error-collapse completeness — every `SessionStoreError` variant maps to
      401; no 5xx or variant-distinguishing leak on the cookie path (M-17).
   c. Disabled enforcement order — response composed before revocation;
      revocation failure swallowed to log; D-04 piecemeal exactly, no cascade.
   d. No scope bleed — zero diff in storage/auth crates; zero route
      registration; zero CSRF/impersonate surface; `record_login` absent.
   e. Evidence honesty — every §6.2 row either automated or explicitly
      marked with its substitution; no row silently dropped.
   f. The slice SUMMARY states the D-03 resolution verbatim (§3) and the
      deferral inventory (§7) with per-row status.
2. **Deviation protocol**: any deviation from this plan's locked shapes (the
   dispatch table, the error-collapse, the enforcement order) is either
   escalated before implementation or recorded in the SUMMARY with
   reviewer-verified justification — the same discipline as the P-06 tasks.
3. **No self-acceptance**: the implementer does not mark the slice accepted;
   the independent reviewer does.

## 9. Risks and honest cost notes

- **The selector's `Authorization` byte-shape vs scheme-stripping** (§1.4) is
  the single most likely implementation-error point: the adapter must strip
  exactly `"Bearer "` inside the bearer leg, not in the selector consumption.
  Test rows A-4/A-8 exist specifically to pin this.
- **`ServerHost` construction in tests**: the fixture needs a real
  `Authenticator` (the dev verifier or a test OIDC fixture — the server tests
  already solve this for bearer tests), a real `EditStore` on temp SQLite, and
  host fields `browser_session_keys`/`browser_session_policy` populated per
  row. This is the bulk of implementation cost; it is fixture work, not
  production code. UNVERIFIED: the exact existing test-host construction idiom
  in `ontoforge-server` tests (the composition tests in
  `console_login_http_composition.rs` use a fixture-scoped adapter, not
  `ServerHost` directly) — the implementer must verify how `rest.test.rs` /
  integration tests construct hosts and reuse that, recording the choice in
  the SUMMARY.
- **Clock control for expiry rows (D-5)**: `SystemSessionClock` is wall-clock;
  policy durations have positive minimums. If elapsed-time waiting is
  unacceptable, the options are direct row manipulation (editing deadline
  columns in SQL — legitimate fixture surgery, the same class as tamper-row
  D-6) or a test clock through the public `SessionClock` seam — but note
  `authenticate_cookie` hardwires `SystemSessionClock` in this slice's shape.
  The honest resolution: the composition does not need expiry-path coverage
  BEYOND one end-to-end row, because expiry enforcement is store-level
  evidence (E-04, already accepted). D-5 may be reduced to fixture-SQL row
  manipulation producing an already-expired row, which exercises the
  composition's collapse mapping without re-testing the store's temporal
  logic. Record the final choice in the SUMMARY.
- **D-03 reading (b) is a delegation exercised, not a universal truth**: the
  owner may reverse it. The composition's shape is deliberately agnostic —
  nothing in the bearer leg's structure would block a future reading-(a)
  wiring — so reversal costs design + implementation then, not rework now.

## 10. UNVERIFIED items

- The exact test-host construction idiom in existing `ontoforge-server` tests
  (§9). Everything else in this plan was verified by reading the cited source:
  the seam's signature and reporting semantics (decision.rs read in full), the
  selector's byte-level contract (request_credentials.rs read in full),
  `build`'s exact extraction order and error precedence (context.rs read in
  full), `revoke_cookie`'s no-op-on-malformed and idempotent semantics
  (revoke.rs read in full), `record_login`'s zero-production-caller status
  (grep-verified), migration 0008's existence on both backends (directory
  listing), and `compile_scope`/`for_principal` input shapes (compile.rs
  regions read).

## 11. Non-goals of this slice

- No route registration, no listener, no HTTP client evidence of any kind.
- No CSRF/Origin/impersonate work (P-07), no introspection/logout (P-09/P-10),
  no no-store sweep (P-08).
- No login-issuance wiring of any kind (§4) — including `record_login`.
- No changes to the storage or auth crates; the seam is consumed, not modified.
- No re-adjudication of D-03's owner lock — the conditional's delegated reading
  is exercised and stated, nothing more.
- No MCP-specific behavior specification or tests (§1.1).
- No PG-parity commitment for this slice's composition tests (stretch decision,
  §7).
