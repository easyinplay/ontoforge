# 261130-gxf: Phase 13 Production Activation Gate — Scoping Map

Status: scoping deliverable only — no implementation plan, no route registration,
no handler implementation, no security review execution, no real IdP, no code
edits, no test runs, no staging, no commits. This document is the map, not the
territory.

**Deliverable shape choice: embedded.** The scoping document is embedded in this
PLAN.md rather than split into a sibling file. The plan wrapper adds only this
header and the inputs list, so one file is strictly smaller than two files
carrying cross-references, and this quick task has no other consumer of the
map that would justify a sibling.

## Inputs read before authoring this plan

- `.planning/quick/261130-gxf-phase-13-scope-production-activation-gat/261130-gxf-CONTEXT.md` — locked decisions (output shape, handler form, discretion).
- `.planning/phases/13-admin-console-contract/13-B3N-STARTUP-HTTP-BOUNDARY.md` — recommended order step 3 (activation gate), accepted decision A (binding-cookie lifecycle), inert `serve` verification disposition.
- `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` — §1.1/§1.2/§1.4 (mounting, route sketch, error taxonomy), §6.2 (login flow), §6.3 (session store), §6.4 (request authentication & CSRF), §6.6 (identity snapshot), §8 (scenario list), §9/§10.
- `.planning/adr/0033-persistent-browser-session-identity.md` — esp. decision 9 (coherent fresh authorization) and implementation gates.
- `.planning/adr/0034-session-evidence-expiry-and-retention.md` — expiry/cleanup distinction.
- `.planning/phases/13-admin-console-contract/progress.md`, `task_plan.md` — current pointer, B3i02 blocker truth.
- `.planning/debug/b3i02-windows-http.md` — Windows loopback transport diagnosis, current disposition.
- Code (read-only inspection, claims verified against source):
  - `crates/ontoforge-server/src/console_login.rs` — inert runtime assembly and `begin`/`complete` surface.
  - `crates/ontoforge-server/src/console_login_response.rs` — unrouted typed response composer.
  - `crates/ontoforge-server/src/lib.rs` — `ServerHost` fields, router inventory (no `/api/auth/*` routes).
  - `crates/ontoforge-server/src/context.rs` — bearer-only `build`, `has_forged_context` header list.
  - `crates/ontoforge-storage/src/browser_sessions/{mod,restore,revoke,purge}.rs` — evidence-store primitives.
  - `crates/ontoforge-auth/src/session_keys.rs`, `session_csrf.rs`, `session_origin.rs`, `session_request_proof.rs`, `session_request_proof_file.rs`, `request_credentials.rs`, `console_id_token.rs`, `console_callback.rs`.
  - `crates/ontoforge/src/serve.rs` — startup wiring and fail-closed matrix.
  - Tests: `crates/ontoforge/tests/console_login_startup.rs`, `crates/ontoforge/tests/browser_session_startup.rs`, `crates/ontoforge-server/tests/console_login_http_composition.rs`, `crates/ontoforge-server/tests/console_login_loopback.rs`, `crates/ontoforge-storage/tests/browser_sessions/**`, `crates/ontoforge-auth/tests/session_{crypto,snapshot,keys,time,csrf,origin,request_proof}.rs`, `crates/ontoforge-auth/tests/request_credentials.rs`, `crates/ontoforge-auth/tests/keycloak_real.rs`.
  - `crates/ontoforge-storage/src/scope_store.rs` — `of_user` shape; `crates/ontoforge-storage/src/request_snapshot.rs` — snapshot read boundary.

---

## 1. Already evidenced — do not redo

Each entry states what the evidence covers **and its ceiling**. None of these
items needs re-implementation; several need re-execution as regression floor
inside the final activation validation matrix (P-14), which is reuse, not
rework.

| # | Evidence | Where | Ceiling — what it does NOT establish |
|---|---|---|---|
| E-01 | Absent-`[console]`/dev-mode/partial-opt-in startup matrix: no runtime assembled; complete opt-in without provisioned snapshot keys, with empty or decrypt-only keyring, or under `--dev` fails closed before startup side effects; malformed explicit pending policy fails before side effects; legacy no-pending-policy configs keep discovery-only behavior | `crates/ontoforge/tests/console_login_startup.rs` (11 tests), `crates/ontoforge/tests/browser_session_startup.rs` (23 tests); accepted per `13-B3N-STARTUP-HTTP-BOUNDARY.md` "Actual-host negative acceptance" | Does not observe post-activation route behavior; the valid-runtime fixture assembles but serves nothing. No DNS/general-outbound claim (IP-literal canary only) |
| E-02 | Real `serve`/`ServerHost` startup registers **no** `/api/auth/login` or `/api/auth/callback` routes (404 on both) with a complete runtime present; zero TCP connections to the configured loopback-only provider through clean shutdown, with positive canary control proving the harness counts connections | `real_serve_startup_registers_no_login_routes_and_makes_no_provider_connection` in `console_login_startup.rs` | Positive-control harness is loopback IPv4 only. No claim once routes exist — this evidence expires the moment P-03 lands and must be re-expressed as a negative-space assertion |
| E-03 | An arbitrary opaque `__Host-of_session` cookie is not authentication (401 `UNAUTHENTICATED`) on an existing protected route — and neither is a **freshly issued, restore-confirmed** valid session cookie minted through the public evidence-store API into the same SQLite file, keys and policy the host uses | `real_serve_valid_session_cookie_alone_is_not_authentication` in `console_login_startup.rs` | Proves cookie authentication is **absent**, not that a future cookie path is correct. After P-05 the first negative (garbage cookie) must still pass while the second flips — the pair becomes the activation regression floor |
| E-04 | Session evidence-store primitives: cookie hashing/parsing, sealed-row create with post-commit recheck, `restore_and_touch` with revocation/expiry/idle/identity-deadline enforcement and guarded touch, `revoke_digest`/`revoke_cookie` terminal guarded revocation, bounded `purge_expired` — with SQLite/PostgreSQL parity, concurrency actor tests, fresh-store reopen survival of revocation and expiry, corruption/malformed-row rejection | `crates/ontoforge-storage/src/browser_sessions/` + `crates/ontoforge-storage/tests/browser_sessions/{restore,revoke/**,purge/**}`; verification artifacts `13-B3H-03-T*` / `13-B3H-04-VERIFICATION.md` | Storage level only: "grants no authentication or authorization and enables no cookie route" (module docs). No HTTP integration, no fresh-authorization composition, no coherent-read composition with scope/role state |
| E-05 | Snapshot cryptography: XChaCha20-Poly1305 AEAD with every context field and key-id bound into the packet; keyring selection/rotation with no fallback (`rotation_keeps_old_readable_new_writable_retire_rejects`, `keyring_selection_rotation_and_no_fallback`); tamper/oversize/malformed rejection; keyring file loading | `crates/ontoforge-auth/tests/session_crypto.rs`, `session_snapshot.rs`, `session_keys.rs`, `session_keyring_file.rs` | Rotation is proven as a crypto/keyring primitive. The **operational** rotation drill on a running deployment (provision → switch active → decrypt-only → retire) is not evidenced |
| E-06 | Pure temporal policy: identity-evidence deadline `min(token_expiry, iat+900, verified+900, absolute)`, exact-deadline expiry, regressing-clock denial | `crates/ontoforge-auth/tests/session_time.rs`, `session_time_invariants.rs` (B3a accepted) | Pure seam only; integration correctness lives in E-04's store tests, not here |
| E-07 | CSRF/Origin pure primitives: HMAC-SHA256 synchronizer derivation over fixed v1 purpose label with constant-time full-tag verify; canonical configured-origin matching; combined `verify_session_request_proof` composition; file-backed policy loader owning its key | `crates/ontoforge-auth/tests/session_csrf.rs`, `session_origin.rs`, `session_request_proof.rs`, `session_request_proof_file.rs` | Explicitly "not full CSRF defense, HTTP authentication or S-16 acceptance" (task_plan.md). Nothing consumes these in `ontoforge-server` — zero grep hits outside auth crate |
| E-08 | Credential-carrier selector: at most one of bearer/session cookie; duplicate/malformed carriers never fall back; two well-formed carriers → `Ambiguous`; bounded field count/bytes | `crates/ontoforge-auth/src/request_credentials.rs` + `crates/ontoforge-auth/tests/request_credentials.rs` | Pure primitive — **not consumed anywhere in `ontoforge-server`** (verified: no usage). No `AUTH_AMBIGUOUS` wire mapping exists |
| E-09 | OIDC code-flow correctness in the test-only adapter: wrong-browser rejection, replayed-callback rejection, strict local return allowlist, no cookie mutation and no session row on any rejection, single-use consumption, durable session issuance and identity restore — over synthetic loopback TLS with temporary SQLite | `crates/ontoforge-server/tests/console_login_http_composition.rs` (Python fixture), `console_login_loopback.rs` (B3n27) | Explicitly bounded: "demonstrates HTTP composition, not production header behavior or real browser enforcement" (boundary doc). In-process requests do not reproduce browser TLS/cookie semantics; no real IdP |
| E-10 | Decision-A response composition: binding cookie written only by login-start (never cleared/overwritten by callback on success, failure or replay), `Max-Age` sourced from the same pending flow that enforces expiry, host-only attribute set, `Cache-Control: no-store` on all composed responses, contract-fixed `__Host-of_session` name | `crates/ontoforge-server/src/console_login_response.rs` + tests (quick task 261127-wic accepted) | **Unrouted** — "no production router, extractor or authentication path consumes this module" (module docs). Binding cookie name `ofpre` is explicitly provisional |
| E-11 | Bearer OIDC authentication: JWKS verification per issuer, audience/issuer/signature rejection — including opt-in real-Keycloak container evidence | `crates/ontoforge-auth/tests/oidc.rs`, `keycloak_real.rs`; `13-MCP-KEYCLOAK-VERIFICATION.md` | Bearer-only. The authorization-code flow with a real self-hosted IdP (browser redirects, console client registration) is unproven |
| E-12 | Console ID-token validation: nonce bound to consumed login, `aud == console client id`, `azp` when multiple audiences, issuer-namespaced groups, typed attribute mapping, distinct trust root from API bearer | `crates/ontoforge-auth/src/console_id_token.rs` + `crates/ontoforge-auth/tests/console_id_token*.rs`; B3m01/B3m02 verification artifacts | Validator correctness only; proven end-to-end solely through the synthetic fixtures of E-09 |

Standing caveat for all of the above: component passes do not clear the §6.6
security gate or the B3i02 Windows HTTP gate (contract §6.6, progress.md).

---

## 2. Ordered prerequisite list

Ordering key: **P-00 is first**; tiers after that are partially ordered —
within a tier items are ordered, across tiers the dependency column governs.
"Parallel" means the item can execute concurrently with same-tier siblings
without file or semantic conflict; "serial" means it must wait for its
dependencies even if a sibling is free.

### Tier 0 — verification and specification pre-work

---

**P-00 — Target-state matrix lock: dev/absent-console + cookie-surface negative space**

- Statement: Before any production surface exists, lock the post-activation
  target matrix: for every config class (no `[console]`, partial opt-in,
  dev mode, complete production opt-in) × every cookie-surface route
  (`login`, `callback`, `logout`, `session`, protected business routes),
  the required status/behavior — including which existing negative tests
  (E-02/E-03) survive unchanged, which flip, and which are re-expressed.
  Includes the exact production binding-cookie name (provisional `ofpre`
  today) and callback error-status mapping, which the boundary review leaves
  open.
- Depends on: nothing. Requires only existing artifacts.
- Parallel: yes — but it is cheap and gates everything; do it first.
- Acceptance: a written matrix, reviewed, that P-03/P-05/P-07 acceptance
  criteria can cite row-by-row; the provisional-name and error-mapping
  questions answered in it.
- Evidence status: **missing**. No post-activation matrix exists; current
  negatives assert the pre-activation state only.

### Tier 1 — production credential path

---

**P-01 — Production deferred client-secret resolution**

- Statement: A production resolver binding `complete()`'s `resolve_secret`
  one-shot closure to the configured `[console]` reference
  (`client_secret_env` / `client_secret_file`, exactly one per config
  validation), reading secret material **only** when the runtime consumes a
  valid pending attempt — never at startup, never on malformed/unbound/replayed
  callbacks. Redaction in all error/log paths.
- Depends on: P-00 (only for where it plugs in; the resolver itself is independent).
- Parallel: yes — independent module; conflicts with nothing.
- Acceptance: unit evidence that a consumed callback triggers exactly one
  resolution; rejected-before-consumption callbacks trigger zero reads
  (canary file/env); malformed reference yields the closed error; no secret
  bytes in any output. Extends the existing `UNREAD_SECRET_CANARY` startup
  evidence into the request path.
- Evidence status: **missing**. Verified in code: the only resolvers in the
  tree are test closures reading an env var
  (`console_login_loopback.rs:327-331`, `console_login_http_composition.rs:309-313`).
  No production code reads `client_secret_file` at all today (startup canary
  tests prove it is never read).

**P-02 — Production handler skeleton inside the Host (unwired)**

- Statement: Per the locked CONTEXT decision — a new production handler inside
  `ServerHost` reusing the typed composer (`console_login_response.rs`) and
  the Host-owned `ConsoleLoginRuntime`, evolving independently from the
  test-only adapter. This item is the structural skeleton: typed request
  extraction (bounded `return` parsing, cookie extraction, query bounds),
  error mapping onto the redacted static envelopes, wiring to the Host's
  store/keyring/clock — assembled but not yet route-registered.
- Depends on: P-00 (matrix fixes names/statuses it must emit).
- Parallel: yes with P-01; both feed P-03.
- Acceptance: the skeleton composes responses through the existing typed
  composer only (no independent cookie/header construction); test evidence
  at handler level mirroring the composer's decision-A invariants; no route
  registration anywhere.
- Evidence status: **missing**. No production handler exists; the test-only
  adapter in `console_login_http_composition.rs` is fixture-scoped and
  explicitly not production.

### Tier 2 — production login surface

---

**P-03 — Login/callback route registration with production negative-space preservation**

- Statement: Register `GET /api/auth/login` and `GET /api/auth/callback`
  under `/api/auth/` on the real router, gated on complete non-dev opt-in;
  absent-console/dev/partial configurations keep 404 on both. Real-host
  evidence replacing (not deleting) the E-02 negative space, now expressed
  per config class.
- Depends on: P-01, P-02, P-00.
- Parallel: no — serial after its Tier-1 inputs.
- Acceptance: real-listener evidence on the production host: login start
  emits 302 + exactly one binding cookie with `Max-Age` equal to the
  configured pending TTL; callback success emits 302 + exactly one session
  cookie; wrong-browser/replayed/downstream-failure callbacks emit zero
  `Set-Cookie` and create zero sessions; decision-A overlap case (late
  callback response after a newer login start installed its binding) does
  not erase the newer binding; no startup connections to the provider;
  secret resolution deferred per P-01. Negative rows per the P-00 matrix.
- Evidence status: **missing** — E-09/E-10 cover composition only, on a
  test-only adapter, with fixture-provisional choices.

**P-04 — Production response-contract lock**

- Statement: Freeze the remaining provisional response choices into the
  production contract: the binding-cookie production name, the exact error
  status taxonomy for callback rejections (mapping `ConsoleLoginError`'s
  closed categories onto redacted envelopes without revealing classification
  — boundary doc: "do not invent definite-versus-uncertain write distinction
  in public responses"), and confirmation that redirect statuses and the
  session-cookie shape remain the contract-fixed ones.
- Depends on: P-00 (it is the mechanical half of the matrix; split out
  because P-03's acceptance cites it).
- Parallel: yes with P-01/P-02 — it is a document-level lock, no code conflict.
- Acceptance: written, reviewed lock; composer constants updated exactly once
  in a deliberate contract edit (the composer's literal-name assertions exist
  to force this); no silent drift.
- Evidence status: **partially covered** — decision-A lifecycle, no-store,
  host-only attributes, session-cookie name and redirect statuses are already
  locked and implemented in the composer (E-10). Missing: production binding
  name + error-status mapping.

### Tier 3 — cookie authentication core

---

**P-05 — Cookie request-authentication path: extraction → restore → fresh authorization**

- Statement: The heart of the gate. Wire `select_request_credentials` into a
  session-aware successor of `context::build`/`context_from_headers`:
  cookie present → `restore_and_touch` against the Host's authoritative
  store/keyring/policy/clock → reconstruct `Principal` from decrypted
  snapshot evidence → **fresh** scope compile per request from current
  bindings (no cached positive authorization, per ADR 0033 decision 9) →
  `record_login`/disabled-state handling per contract §6.3. Bearer behavior
  unchanged. Mixed credentials → `403 AUTH_AMBIGUOUS` (wire code per §1.4).
  Revoked/expired/tampered/unknown-key sessions → `401 UNAUTHENTICATED`,
  fail closed to reauthentication.
- Depends on: P-00. Benefits from P-03 for end-to-end evidence (real
  flow-issued sessions) but unit/integration evidence can use store-issued
  sessions as the existing negative test does — see grouping notes.
- Parallel: yes with Tier-2 at unit level; end-to-end activation evidence
  wants P-03.
- Acceptance: first **positive** cookie-authentication evidence on a real
  host: valid session cookie authenticates a protected route; garbage cookie
  still 401 (E-03 floor); revoked → 401 next request; idle/absolute/identity
  expiry → 401; restart with same DB+keys preserves unexpired unrevoked
  sessions (S-21); revoked sessions never resurrect across reopen (S-22);
  role/binding removal effective next request (S-23); unknown/missing
  snapshot key fails closed (S-24); SQLite/PostgreSQL same public contract
  (S-25); mixed bearer+cookie → `AUTH_AMBIGUOUS` (S-15).
- Evidence status: **partially covered** — every storage/crypto primitive it
  composes is evidenced (E-04/E-05/E-06/E-08), and the bearer-side fresh
  compile exists (`context::build`). Missing: the entire cookie-side
  integration — verified in code: `context.rs:407-427` extracts bearer only,
  `select_request_credentials` has zero consumers in `ontoforge-server`, no
  `AUTH_AMBIGUOUS` wire string exists anywhere.

**P-06 — Coherent-read composition for authorization decisions (ADR 0033 decision 9)**

- Statement: Establish that session state + principal enabled state +
  memberships/roles/bindings are read as one coherent authoritative view at
  or after decision start — never assembled from independent snapshots into
  a never-existent state. Currently `request_snapshot()` commits its
  transaction before the caller compiles, and `restore_and_touch` runs its
  own independent transaction: two reads, no coherence guarantee. This item
  is first a **design adjudication** (what composition satisfies decision 9 —
  single-transaction read, guarded-touch invalidation, or another approved
  shape), then its implementation.
- Depends on: nothing upstream; gates P-05's acceptance (P-05 cannot be
  accepted with an incoherent composition).
- Parallel: the design adjudication is parallel with everything; implementation
  is serial with P-05.
- Acceptance: adjudicated design recorded; test evidence demonstrating the
  chosen boundary — e.g., revocation committing inside the decision window is
  never silently ignored by a completed decision that started after it; no
  combination of stale reads yields a state that never existed.
- Evidence status: **missing**. Verified in code: `request_snapshot.rs`
  documents "no live transaction" handoff; the two-read composition is the
  current architecture. ADR 0033 lists coherent-read consistency tests among
  the implementation gates.

**P-07 — Origin/CSRF enforcement on every cookie-authenticated mutation + forged-context extension**

- Statement: Enforce `verify_session_request_proof` (configured Origin +
  exactly one valid `X-Of-Csrf` for the current session digest) on **all**
  cookie-authenticated mutations — business `POST /api/actions/*` and
  `logout`, per contract §6.4 — rejecting with `403 CSRF_MISMATCH`; GET
  endpoints stay read-only. Extend `has_forged_context` with
  `x-of-impersonate`. Bearer-authenticated requests are not CSRF-carriers;
  the enforcement matrix must not break bearer automation.
- Depends on: P-05 (cookie-authenticated mutations must exist to be enforced);
  P-09 supplies the token-delivery endpoint clients need (but enforcement
  implementation itself does not depend on it).
- Parallel: partially — design and pure wiring can build alongside P-05's
  tail; acceptance is serial after P-05.
- Acceptance: S-16 matrix — missing/wrong/reordered/duplicate `X-Of-Csrf`
  blocks management **and** business cookie-auth writes with `CSRF_MISMATCH`;
  missing/wrong/repeated Origin rejected; same request over bearer unaffected;
  `x-of-impersonate` → `400` rejection on cookie paths; identical duplicate
  proof fields rejected (primitive semantic preserved end-to-end).
- Evidence status: **partially covered** — primitives evidenced (E-07) and
  forged-context rejection exists for four headers (`context.rs:461-465`).
  Missing: all enforcement wiring; `x-of-impersonate` absent from the forged
  list (verified: literal list is `x-principal`, `x-roles`, `x-scope`,
  `x-limits`); no `CSRF_MISMATCH` wire string exists anywhere.

**P-08 — `no-store` sweep on sensitive responses**

- Statement: Define the sensitive-response set (at minimum: all `/api/auth/*`
  responses, any response carrying session/CSRF material, error envelopes on
  the cookie surface) and enforce/assert `Cache-Control: no-store` on it —
  including error paths, which are composed outside the login composer.
- Depends on: P-00 (defines the set); assertion evidence serial after the
  surfaces exist (P-03/P-05/P-09/P-10).
- Parallel: yes as a definition; assertion serial.
- Acceptance: response-inspection evidence that every defined-sensitive
  response — success and error — carries exactly the locked cache directive;
  no regression on non-sensitive responses.
- Evidence status: **partially covered** — composer responses carry no-store
  (E-10), but that composer is unrouted; verified: `no-store` appears nowhere
  else in `ontoforge-server/src` outside the composer and its tests — current
  REST/error/MCP responses do not set it.

### Tier 4 — session introspection and lifecycle surface

---

**P-09 — `GET /api/auth/session` introspection + CSRF token delivery**

- Statement: The endpoint returning the synchronizer CSRF token for the
  current valid cookie session — derived server-side as HMAC(server key,
  session id) per contract §6.4, never a stored raw value — plus whatever
  minimal session shape the matrix locks. Response is sensitive (P-08).
- Depends on: P-05 (cookie authentication must exist; the token is derived
  for an authenticated session's digest).
- Parallel: no — serial after P-05; small surface.
- Acceptance: valid session → token matches independent derivation from the
  same key+digest; invalid/absent/revoked session → 401; token never logged
  or stored; response carries no-store.
- Evidence status: **missing** — no `/api/auth/*` route exists
  (verified: router inventory in `lib.rs:240-261`).

**P-10 — `logout` route: revocation through the guarded primitive**

- Statement: POST `/api/auth/logout` — cookie-authenticated mutation (CSRF
  enforced per P-07) that revokes the current session through the existing
  `revoke_cookie` guarded storage transaction; response shape per the P-00
  matrix; no raw secret handling beyond the presented cookie.
- Depends on: P-05, P-07.
- Parallel: no — serial.
- Acceptance: logout → next request with the same cookie is 401; revocation
  survives restart (S-22 row of the matrix, reused store evidence plus
  HTTP-level proof); CSRF-less logout rejected; repeated logout is the
  matrix-specified benign outcome.
- Evidence status: **missing** at HTTP level — the storage primitive and its
  restart-survival semantics are already evidenced (E-04) and must not be
  re-implemented.

### Tier 5 — production trust and key readiness

---

**P-11 — Production-shaped trust/key readiness validation**

- Statement: Validate, on the real host with production-shaped configuration:
  the full startup trust matrix re-verified in its post-activation form
  (fail-closed without keys, under dev, malformed supplied trust — the E-01
  rows re-run against the activated build); deferred credential resolution
  proven in the request path; and an **operational key-rotation drill**:
  provision a second snapshot key, switch active, prove new writes use the
  new key while old sessions remain decrypt-only-readable, retire the old key,
  prove remaining affected sessions fail closed — the runtime drill that
  crypto-level rotation tests (E-05) do not cover.
- Depends on: P-03, P-05 (the activated surface must exist to be validated).
  Config/startup-level portions can prepare in parallel earlier.
- Parallel: partially — preparation parallel; validation serial.
- Acceptance: matrix rows green; rotation drill evidence on both backends or
  an adjudicated single-backend-plus-parity-argument; zero plaintext/key
  material in any output.
- Evidence status: **partially covered** — startup matrix evidenced in
  pre-activation form (E-01/E-02) and keyring file loading is tested;
  rotation exists only as a crypto primitive test. Missing: post-activation
  re-validation and the operational drill.

**P-12 — Operator provisioning/runbook readiness**

- Statement: The ops-facing procedure for production key readiness:
  provisioning snapshot keys/CSRF key outside the DB and repo, choosing and
  rotating the deployment session epoch, the ADR 0033 §12 backup-restore
  procedure (advance epoch or retire keys before accepting requests after a
  restore), and key rotation steps. Interpretation flag: the boundary
  document names "production trust and key readiness" without enumerating
  this item — including it is this map's judgment call, flagged here for the
  owner to strike or confirm.
- Depends on: nothing upstream; content must match P-11's validated drill.
- Parallel: yes — can start now; final consistency pass after P-11.
- Acceptance: written procedure, reviewed; every step demonstrated or
  explicitly marked manual-operator-only; no secrets in the document.
- Evidence status: **missing** — verified: no mention of snapshot/session/CSRF
  key provisioning in `docs/installation.md`, `docs/edit-store.md` or
  `docs/scope.md` (grep: zero hits).

### Tier 6 — security review and activation validation

---

**P-13 — Independent security review of the assembled cookie surface**

- Statement: The security review step 3 names, covering as one object: the
  §6.6 identity-snapshot integration end to end, ADR 0033 implementation
  gates not otherwise closed (live RBAC checks, OIDC/CSRF integration, secret
  canaries in the request path), the decision-A cookie lifecycle as deployed,
  the P-06 coherent-read composition, credential ambiguity and CSRF
  enforcement, and the error-envelope redaction surface.
- Depends on: P-03 through P-12 implementation-complete. It reviews assembled
  reality, not pieces.
- Parallel: no — serial, late.
- Acceptance: independent review with disposition recorded; findings either
  closed or explicitly carried as accepted risk by the owner.
- Evidence status: **missing**. Prior reviews (A5 security review, B3*
  slice reviews) were design/component adjudications — none covers the
  assembled HTTP surface, which does not yet exist.

**P-12b — Expired-session purge scheduling (owner-added 2026-11-30)**

- Statement: In-process periodic purge task — interval ~1h with jitter plus
  one post-boot run — issuing bounded batched deletes against expired
  `of_browser_session` rows through the existing `purge_expired` primitive;
  counts-only logging. Correctness never depends on it (read-time enforcement
  already evidenced in E-04). Owner-placed into activation scope per the P-00
  matrix row L-01, superseding §5's original outside-gate assessment. The
  privacy rationale: encrypted identity snapshots must not be retained past
  their purpose, and activation is when rows start accumulating.
- Depends on: nothing upstream for implementation; validation serial with the
  surfaces that produce rows (P-03/P-05).
- Parallel: yes — small independent unit, no file conflicts with the login
  surface or auth core.
- Acceptance: task runs on server start and on schedule; bounded batches;
  expired rows removed while unexpired rows untouched; shutdown clean;
  counts-only logs; multi-instance safety (concurrent deletes of expired rows
  do not conflict). SQLite and PostgreSQL parity.
- Evidence status: **missing** — the `purge_expired` primitive exists and is
  tested (E-04), but nothing schedules it anywhere (verified: zero purge
  references in `ontoforge/src` or `ontoforge-server/src`).

**P-14 — Activation validation matrix execution**

- Statement: Execute the full matrix on real listeners: every P-00 row —
  config classes × routes × credential shapes — including the regression
  floor (E-01 dev/absent rows re-run; E-03 garbage-cookie negative;
  post-activation route-absence negative space for non-complete configs),
  the positive login flow against the synthetic provider, and the
  scenario-list rows S-14/S-15/S-16/S-17/S-21/S-22/S-23/S-24/S-25 in their
  HTTP form. Includes disposition of the B3i02 Windows loopback transport
  risk for the matrix's own real-listener tests.
- Depends on: P-13 disposition (or an owner-accepted reordering of review vs
  validation); everything else.
- Parallel: no — terminal.
- Acceptance: matrix green in locked/offline Windows runs plus CI; any
  environmental flake dispositioned per the B3i02 record rather than retried
  into silence.
- Evidence status: **missing** — no activated surface exists to validate.

---

## 3. Dependency graph

```
P-00 matrix lock ─────────────────────────────────────────────────┐
     │                                                            │
     ├──────────────► P-04 response-contract lock ──┐              │
     │                                              │              │
     ├► P-01 secret resolution ──┐                  │              │
     │                           ├──► P-02 handler skeleton ──┐    │
     └► (P-02 needs P-00) ───────┘                          │    │
                                                           ▼    ▼
                              P-01 + P-02 + P-04 ──► P-03 login/callback routes
                                                           │
     ┌─────────────────────────────────────────────────────┤
     │                                                     │
     ▼ design (parallel)                                   ▼ end-to-end input
P-06 coherent-read ──gates──► P-05 cookie auth core ◄──────┘
adjudication                  (P-00 also required)
                                   │
            ┌──────────────────────┼──────────────────────────┐
            ▼                      ▼                          ▼
        P-07 CSRF/Origin/      P-09 session               P-08 no-store
        impersonate            introspection              sweep (assert)
            │                      │
            └──────────► P-10 logout ◄──────────────────────┘
                                   │
P-11 trust/key readiness ◄── P-03 + P-05 (validation target)
P-12 ops runbook ────────── parallel track, consistency pass after P-11
                                   │
            P-03..P-12b complete ──► P-13 security review
                                   │
                                   ▼
                          P-14 activation validation matrix  ⇒  GATE
```

Hard serial chain (the critical path):
`P-00 → {P-01, P-02, P-04} → P-03 → P-05 → P-07 → P-10 → P-13 → P-14`,
with P-06 gating P-05's acceptance and P-09 branching off P-05 in parallel
with P-07.

Parallelizable tracks:
- Track α (login surface): P-01 → P-02 → P-03, with P-04 alongside.
- Track β (auth core design): P-06 adjudication — can start day one.
- Track γ (readiness): P-11 preparation + P-12 runbook drafting — no
  dependency on any implementation; only their validation/consistency tails
  are serial.
- Tracks α and β merge at P-05; everything merges at P-13.

---

## 4. Grouping recommendation

The gate is **not** one quick task. It is a multi-slice program whose natural
unit boundaries follow the tracks above. Recommended grouping:

**Slice A — production login surface (P-00, P-04, P-01, P-02, P-03).**
One coherent concern: the browser-facing login/callback surface and its
contract lock. Internal order fixed; P-00+P-04 are one quick-task-sized
specification unit, P-01 one small implementation unit, P-02+P-03 one
implementation unit (splitting them further fragments the handler/router
file ownership). Estimate: 3 quick tasks. These items share
`console_login_response.rs`, router and `serve.rs` neighborhoods — keeping
them in one slice avoids wave conflicts.

**Slice B — cookie authentication core (P-06, P-05).**
The security-critical heart. P-06's adjudication is a standalone
design/decision unit (quick-task sized, document + tests). P-05 itself is
**too large for one quick task**: credential extraction + ambiguity mapping,
session restore integration, fresh-compile composition, principal
disabled-state handling, and the S-15/S-21..S-25 evidence matrix are 2–3
implementation units with distinct file ownership (context/extractor layer vs
authorization composition vs integration evidence). Estimate: 3–4 quick tasks
including the adjudication.

**Slice C — browser session lifecycle surface (P-07, P-08, P-09, P-10).**
Enforcement and lifecycle routes built on the proven core. P-07 is the bulk
(enforcement matrix across business + auth mutations); P-09 and P-10 are
small single-route units that share the proof-enforcement wiring and should
follow it; P-08 is a definition-plus-assertion unit best executed as a sweep
once C's routes exist. Estimate: 3 quick tasks (P-07; P-09+P-10 together;
P-08). Serial after Slice B's core lands — but P-07's wiring design can be
prepared during Slice B's tail.

**Slice D — trust/key readiness, ops, and lifecycle hygiene (P-11 preparation, P-12, P-12b).**
Independent track, startable immediately in parallel with A–C; only the
validation drill (P-11's tail) waits for Slice A+B. One quick task for the
runbook + preparation, one for the post-activation drill, one small task for
the purge scheduler (P-12b — added per owner decision 2026-11-30, see matrix
L-01).

**Slice E — gate closure (P-13, P-14).**
Review then validation, strictly terminal, each its own unit. Never fold
review into the validation task — the review must be able to send the
program back.

Why not fewer, larger slices: the boundary document's own history shows this
program's failure mode is scope bleed — each prior slice (ownership,
composition) stayed small precisely because the security surface punishes
batching. Slice B alone exceeds what one context window can implement and
simultaneously verify; merging A+B would recreate the "big bang activation"
the three-step recommended order was written to prevent.

Why not more, smaller slices: P-09/P-10 are individually small but share the
proof-enforcement substrate with P-07; splitting them into separate quick
tasks would re-pay the wiring cost three times. P-00/P-04 are one cognitive
unit (the matrix *is* the contract lock) split only because P-03's acceptance
needs a stable citation target.

---

## 5. Risks and standing blockers

- **B3i02 Windows loopback transport** (`.planning/debug/b3i02-windows-http.md`):
  historical 10054 resets on 127.0.0.1 real-listener tests; root cause
  unattributed; six consecutive current passes observed but unexplained.
  P-03/P-05/P-14 all add real-listener HTTP tests — flake risk is inherent to
  the validation environment, and P-14's acceptance explicitly requires
  disposition rather than silent retry. Address sensitivity is documented:
  127.0.0.2 controls pass where 127.0.0.1 fails — but the record forbids
  re-addressing tests to force green ("Do not replace real test address to
  make the gate pass").
- **Coherent-read architecture** (P-06): the current two-transaction shape
  (snapshot-then-restore) is the existing architecture's natural composition.
  If the adjudication requires single-transaction reads, P-05's integration
  cost grows and the store's transaction seams may need extension — this is
  the item most likely to expand scope, and it is deliberately front-loaded
  as a design unit.
- **Principal disabled-state**: contract §6.3 requires a per-request
  user-disabled check; verified: `of_user` stores only identifier, issuer,
  subject and login times (`scope_store.rs:11-12`, "never a group, a claim or
  a permission") — no disabled flag exists today, and no management surface
  to set it exists either. P-05 must either include the storage+check shape
  or the matrix must explicitly adjudicate the interim semantics before
  Phase 14's access-management surface lands. Flagged as a decision the P-00
  matrix must answer, not silently resolved here.
- **Cleanup scheduling** (ADR 0034): `purge_expired` exists but nothing
  schedules it — no startup or online cleanup runs anywhere (verified: zero
  purge references in `ontoforge/src` or `ontoforge-server/src`). Expired
  rows never authenticate regardless (eligibility is enforced at read), so
  this is retention-hygiene rather than authentication correctness. Step 3
  does not list it; this map treats it as outside the activation gate proper
  but recommends the owner consciously place it (Phase 13 remainder vs admin
  phases) rather than lose it.

---

## 6. Explicit non-goals of this scoping task

- No route registration, no handler implementation, no extractor wiring.
- No security review execution — P-13 is scoped, not performed.
- No real IdP interaction of any kind.
- No implementation plan for any single prerequisite — each item carries
  statement/dependencies/parallelism/acceptance/evidence-status only, per the
  locked CONTEXT decision.
- No code edits, no test runs, no commits, no staging; read-only inspection.
- No re-scoping of the admin management API, local groups, MCP authorization
  or console static delivery — they are downstream phases' concerns except
  where the P-00 matrix must acknowledge them.
- No resolution of the flagged decision points (binding-cookie production
  name, callback error statuses, disabled-state interim semantics, P-12
  inclusion, cleanup-scheduling placement) — they are enumerated, not decided.

---

## 7. UNVERIFIED items

All factual claims in this map were verified by reading the cited source.
One judgment-level item is marked interpretive rather than factual:

- **P-12 inclusion** — "production trust and key readiness" (step 3) does not
  enumerate operator documentation. Including the runbook as a gate item is
  this map's interpretation; the owner may strike it without affecting the
  dependency graph (nothing depends on P-12 except P-13's completeness input).

No code-level claim was left unverified. Items explicitly re-confirmed by
direct inspection rather than inferred: absence of `/api/auth/*` routes
(`lib.rs` router inventory), absence of `AUTH_AMBIGUOUS`/`CSRF_MISMATCH`/
`x-of-impersonate` wire strings (grep over `ontoforge-server/src` and
`ontoforge-auth/src`), absence of any production client-secret resolution
path, absence of purge scheduling, `of_user` having no disabled flag, and
`select_request_credentials` having no consumer in the server crate.
