# 261130-kfj: Phase 13 P-02 — Production Handler Skeleton Inside the Host (Unwired)

Status: executor-ready implementation plan — no edits made during planning; the
executor performs RED → GREEN in the order specified below. Existing worktree
required. Branch context `gsd/phase-13-admin-console-contract` carries
uncommitted Phase-13 groundwork; this task stays strictly additive inside that
scope and produces no commit of its own (final commit/PR remains the milestone
owner's decision, as with every preceding quick task in this chain).

Scope is exactly the P-02 boundary the scoping map locks (`261130-gxf` PLAN,
Tier 1, lines 119–136): "a new production handler inside `ServerHost` reusing
the typed composer (`console_login_response.rs`) and the Host-owned
`ConsoleLoginRuntime`, evolving independently from the test-only adapter …
typed request extraction (bounded `return` parsing, cookie extraction, query
bounds), error mapping onto the redacted static envelopes, wiring to the Host's
store/keyring/clock — assembled but not yet route-registered." Acceptance it
must satisfy, verbatim: "the skeleton composes responses through the existing
typed composer only (no independent cookie/header construction); test evidence
at handler level mirroring the composer's decision-A invariants; no route
registration anywhere."

## Inputs read before authoring this plan (with verification notes)

- `.planning/quick/261130-gxf-phase-13-scope-production-activation-gat/PLAN.md`
  — P-02 statement (lines 119–136), dependency ("Depends on: P-00"), parallelism
  ("yes with P-01; both feed P-03"), evidence status "missing", grouping note
  that P-02+P-03 share handler/router neighborhoods.
- `.planning/quick/261130-hmp-phase-13-p00-target-state-matrix-lock/PLAN.md` —
  read in full. Rows operationalized here: **M-12/M-13** (active login/callback
  behavior), **E-01..E-14** (error mapping, esp. **E-03** `LOGIN_DENIED`,
  **E-06** `INVALID_RETURN_URL` vs **E-11** malformed-login distinction,
  **E-12** callback-extraction cluster membership), **X-01/X-02/X-03/X-06**
  (response shapes), **§3.0 constraint 5** (per-code static bodies;
  HTML/JSON negotiation and request IDs deferred verbatim), **§3.3** (exactly
  three statuses), **F-01** (the `LOGIN_DENIED` producing-path flag), **F-02**
  (the three §1.4 codes exist as of P-04).
- `.planning/quick/261130-il7-phase-13-p04-response-contract-lock/PLAN.md` +
  `SUMMARY.md` — the deliberate decision that E-06/E-11 are **not** retrofitted
  in the fixture and "belong to the handler-design slice"; the wildcard-arm
  comment carrying "when P-02/P-03 build the post-validation IdP-error branch
  this arm must be revisited"; the reviewer-approved deviation record.
- `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` — §1.4 lines
  184–187 (post-P-04 taxonomy: `INVALID_RETURN_URL` + the three new codes),
  §6.2 lines 537–558 (the flow: binding cookie written at login start, strict
  local return allowlist, `INVALID_RETURN_URL` rejection).
- `crates/ontoforge-server/src/console_login.rs` — read in full (449 lines).
  Verified load-bearing facts: `complete()` signature (lines 349–356) takes
  `state`, `browser_binding`, `code`, `sessions`, `resolve_secret` — **no
  error-awareness of any kind**; consumption is the first flow step inside
  `complete()` (lines 360–366); `resolve_secret` fires at line 367, strictly
  post-consumption; the metadata fetch is line 368–372; `begin()` (lines
  293–300) fetches metadata **before** `begin_with_metadata` runs the
  token-bind/return-validation logic; `begin_with_metadata` (lines 302–334)
  collapses three distinguishable causes into one
  `ConsoleLoginError::AuthorizationRejected` (token-bind failure line 309,
  `BeginLoginError::InvalidReturn` line 315, authorization-request build failure
  line 327); the test-only seams `begin_with_metadata_for_test` /
  `pending_for_test` are `#[cfg(test)] pub(crate)` (lines 431–448).
- `crates/ontoforge-auth/src/pending_login.rs` — read in full. `consume_at`
  (lines 150–179): parse failure → `Rejected` (lines 156–157 — malformed is
  rejection, confirming matrix E-12's verification note); wrong binding cannot
  cancel the attempt (no removal on the mismatch path, line 172–174);
  successful consumption removes the record. `begin_at` validates the return
  against the allowlist before entropy (lines 91–95).
- `crates/ontoforge-server/src/console_login_response.rs` — read in full (110
  lines). `BINDING_COOKIE_NAME` is already `"__Host-of_login"` (line 30, P-04
  landed); `rejection_response(status)` composes body `"rejected"` for every
  status (line 104) — **no per-code body shape exists**; `no_store_redirect`
  and both success composers are the only response constructors.
- `crates/ontoforge-server/src/lib.rs` — read in full. `ServerHost` fields
  (lines 37–54): `store`, `browser_session_keys: Option<SnapshotKeyRing>`,
  `browser_session_policy: Option<BrowserSessionPolicy>`,
  `console_login_assembly: ConsoleLoginAssembly` — everything the handler
  needs already exists on the host; **no `ServerConfig` is retained anywhere**.
  Router inventory lines 240–261: no `/api/auth/*` routes. Handler idiom per
  `rest.rs`/`health.rs`: `State(host): State<Arc<ServerHost<E>>>` plus terminal
  `request: Request`.
- `crates/ontoforge-server/src/error.rs` — read in full. `wire()`/`response()`
  (lines 15–29) emit the `ErrorEnvelope` JSON shape with `x-request-id`; no
  `Cache-Control` is set anywhere in the file; consumers are the business REST
  surface, MCP admission and the fallbacks.
- `crates/ontoforge-server/src/context.rs` — read in full. `build()` extracts
  bearer only (lines 407–427); `has_forged_context` list is exactly
  `x-principal`/`x-roles`/`x-scope`/`x-limits` (lines 461–465); no cookie
  awareness anywhere.
- `crates/ontoforge-server/tests/console_login_http_composition.rs` — read in
  full (991 lines). Fixture extraction: `query_param` (lines 211–221) —
  first-match-wins duplicates, no count/byte bounds; `percent_decode` (lines
  225–244) — percent-only, `+` preserved literally with the deliberate comment
  at lines 222–224; `extract_cookie_value` (lines 255–266) — first `Cookie`
  header only, first-match-wins, no duplicate strictness. Fixture callback
  error mapping (lines 327–347) with the per-arm E-row anchors and the
  P-02/P-03 revisit comment at lines 339–345. `complete()` call at line 309.
- `crates/ontoforge-server/tests/console_login_loopback.rs` — `complete()` call
  at line 327; manual Python-driven loopback TLS fixture, `#[ignore]`-gated.
- `crates/ontoforge-server/src/console_login/tests.rs` — read in full.
  `complete()` calls at lines 291, 313 and the Send-probe at 413; the
  `NoClock` pattern (lines 225–230) proving rejection paths never touch session
  storage; the `now_or_never` idiom (lines 289–296) proving wrong-binding
  denial completes synchronously without async work.
- `crates/ontoforge-server/src/console_login_response/tests.rs` — read in
  full: the offline idiom (admit static metadata, `begin_with_metadata_for_test`,
  drive the pending boundary directly), decision-A overlap test lines 230+.
- `crates/ontoforge/src/serve.rs` — read in full (396 lines). Host construction
  lines 288–303: assembly/keys/policy/proof installed on the host; C3 dev
  fail-closed lines 153–157; keys-provisioned fail-closed lines 158–164. **No
  serve.rs change is needed for P-02** — the host already carries everything.
- `crates/ontoforge-auth/src/console_discovery/provider.rs` — metadata cached
  for the provider's lifetime without refresh (line 11); `cache_metadata_for_test`
  is `#[cfg(test)] pub(super)` (lines 65–68) — **inaccessible from
  ontoforge-server in any build**, which constrains offline handler testing
  (see the coverage-budget decision below).
- `crates/ontoforge-auth/src/request_credentials.rs` — the project's bounded
  credential-carrier parsing idiom: aggregate caps before syntax (32 fields /
  16384 bytes), whitespace/control-byte class rejection, duplicate carriers
  never fall back, exact-byte name matching with interior-OWS rejection
  (lines 60–90).
- `crates/ontoforge-auth/src/console_callback.rs` — callback URL is
  `{origin}/api/auth/callback` (line 37).
- `crates/ontoforge-engine/src/config.rs` lines 93–94, 146–169 — secret
  reference shape (`client_secret_env`/`client_secret_file`, exactly one).
- `crates/ontoforge-server/tests/session_key_bootstrap.rs` lines 18–40 — the
  minimal `ServerHost` construction pattern for tests (SQLite store, in-memory
  SqliteEngine, empty AuthConfig).
- `.planning/phases/13-admin-console-contract/progress.md` — current pointer:
  "Next per dependency graph: P-01 production deferred secret resolution and
  P-02 handler skeleton (both need only the matrix); they can parallelize."

---

## 1. The F-01 design resolution (the key design question, answered first)

**Resolution: P-02 builds the IdP-`error=` surfacing branch now, as a small
runtime extension inside `complete()` — not as a handler pre-consumption
decision, and not deferred to P-03.**

### 1.1 Why pre-consumption handler decision is forbidden

Matrix E-03 locks the semantics: `LOGIN_DENIED` is "reachable only after
state+binding validation passes, so it cannot be probed." The binding/state
validation lives inside `PendingLoginFlow::consume_at`, which the runtime
invokes as the first step of `complete()` (`console_login.rs:360-366`). A
handler that branched on `error=` **before** the runtime consumes would either
(a) reject with `LOGIN_DENIED` without validating — making the 403 producible
by anyone with a garbage state, destroying exactly the unprobable property the
matrix relies on, and leaving the pending attempt unconsumed in violation of
the single-use flow hygiene contract §6.2 names ("record consumed
(single-use)"); or (b) re-implement consumption in the handler — impossible,
since `consume_at` is deliberately not part of the runtime's production
surface (`pending_for_test` is `#[cfg(test)]` only, `console_login.rs:446`).
The handler therefore **cannot** decide post-validation without runtime
support. The runtime must be extended. Verified fact, not preference:
`complete()` today receives only `state`, `browser_binding`, `code` plus the
store and resolver — the `error` parameter never enters it.

### 1.2 Why P-02 and not P-03

- F-01 is verbatim: "P-02/P-03 implementers must treat E-03 as a requirement
  **on the handler design** (surface IdP `error=` callbacks through the
  post-validation path)". The handler design is P-02's deliverable. The
  extraction layer — the other half of the `error=` question, since `error` is
  a callback query parameter the extraction layer must capture — is explicitly
  P-02 scope ("typed request extraction … query bounds"). Splitting extraction
  (P-02) from the branch it exists to feed (P-03) would ship a knowingly
  incomplete extraction contract in P-02 and force its redesign in P-03 —
  the matrix's own citation index (`§8`) assigns E-01..E-14 to P-03's
  *acceptance*, which means the mapping must be fully implementable and
  handler-tested before P-03 starts.
- P-03's scope is route registration plus negative-space preservation per
  config class. Folding runtime surgery into it mixes two file neighborhoods
  the scoping map deliberately kept apart.
- The extension is small, internal, and — decisively — **fully testable
  offline at handler level** (see §7): pre-stage an attempt through the
  in-crate `pending_for_test` seam, drive the callback handler with
  `error=access_denied`, observe 403. No network, no IdP, no fixture. There is
  no verification reason to defer.

### 1.3 The extension shape

`complete()` gains exactly one parameter and exactly one branch:

```
pub async fn complete(
    &self,
    state: &str,
    browser_binding: &str,
    code: &str,
    idp_error: Option<&str>,          // NEW — present iff the IdP redirect carried error=
    sessions: &BrowserSessionEvidenceStore<'_>,
    resolve_secret: impl FnOnce() -> Option<ConsoleClientSecret> + Send,
) -> Result<ConsoleLoginCompletion, ConsoleLoginError>
```

The new branch sits **immediately after consumption and before
`resolve_secret`** — between current lines 366 and 367:

```
let login = self.pending.consume_at(...)...?;   // unchanged
if idp_error.is_some() {
    return Err(ConsoleLoginError::AuthorizationRejected);
}
let secret = resolve_secret()...;               // unchanged
```

Consequences, each deliberate:

1. **Consumption-first is structural.** On the denial path the attempt is
   consumed exactly as on the success path — single-use hygiene holds, replay
   of the same state afterwards rejects with the cluster, and a wrong binding
   still cannot cancel the attempt (the branch is never reached).
2. **Zero secret reads on the denial path** — the branch precedes
   `resolve_secret`, extending the existing consumption-before-credential
   ordering the runtime documents (lines 336–345). Handler tests prove this
   with a panicking resolver.
3. **`AuthorizationRejected` in callback position becomes unambiguous.** No
   other `complete()` path produces it today, and the extension produces it
   only for the IdP denial — so the handler's callback-position mapping
   `AuthorizationRejected → 403 LOGIN_DENIED` (E-03) is exact, not heuristic.
   Position-awareness is free because the handler knows which runtime method
   it invoked; begin-position `AuthorizationRejected` maps per E-06/E-14 in
   the login handler (see §4 for the second extension that split requires).
4. **`code` is passed but unread on the denial path.** When `error=` is
   present the extraction layer hands the runtime whatever code it extracted
   (possibly an empty string); the branch fires before any use of it. The
   extraction contract (§3) never invokes the runtime without one of
   code/error present — defensive depth, not ambiguity.
5. **The `error` value never enters the runtime as data.** Presence is the
   only signal consumed. The value is attacker-influenceable; nothing reflects,
   logs, or stores it anywhere in this slice (no logging is added at all —
   see §8 non-goals).

Ripple inventory for the signature change (complete and verified — these are
the only call sites in the tree): `console_login/tests.rs` lines 291, 313, 413
(Send-probe); `tests/console_login_http_composition.rs` line 309;
`tests/console_login_loopback.rs` line 327. Each is a mechanical `None`
insertion preserving existing behavior; none asserts anything about the new
branch. The fixture adapter's error mapping is **not** modified in this slice
beyond that mechanical call-site update — its wildcard arm comment already
carries the P-02/P-03 revisit note, and the revisit for the fixture itself is:
nothing, because the fixture never sends `error=` and its adapter is frozen
test support.

### 1.4 What this resolution is not

- Not the disabled-principal `LOGIN_DENIED` path. Contract §1.4's row cites
  both "IdP `error=` after state+binding pass" **and** "disabled principal at
  login issuance" — the latter is D-01-point-2 enforcement requiring the
  `of_user.disabled_at` storage flag, which the matrix assigns to P-05-era
  work (citation index: P-05 cites D-01..D-04). P-02 builds only the `error=`
  producing path; the wire code both paths share is already contracted.
- Not a redesign of `consume_at`, not a second public consumption method, not
  a callback-input struct refactor. The diff is one parameter plus one branch.

---

## 2. The second required runtime extension: splitting `InvalidReturn` out of `AuthorizationRejected`

The matrix's login-start mapping is position-split **within** one enum variant,
and verified code fact makes it unimplementable as written without surgery:
`begin_with_metadata` maps three causes to the identical
`ConsoleLoginError::AuthorizationRejected` — token-transport bind failure
(`console_login.rs:309`, matrix E-14 → 503), `BeginLoginError::InvalidReturn`
(line 315, matrix E-06 → 400 `INVALID_RETURN_URL`), and authorization-request
build failure (line 327, E-14-shaped → 503). The handler cannot distinguish
E-06 from E-14 through the closed enum. The matrix anticipates exactly this:
P-04's plan records that the E-06/E-11 distinction "is itself part of the
producing handler design (extraction layer lives in the adapter,
`AuthorizationRejected` in the runtime)" and assigns it to this slice.

**Resolution: add one variant `ConsoleLoginError::InvalidReturn`, produced
exactly and only by the `BeginLoginError::InvalidReturn` arm at line 315.**
Nothing else changes; the other two arms keep `AuthorizationRejected`, which
in begin position is then unambiguously the E-14 infrastructure/trust bucket.

Why a variant and not a pre-validation predicate on the runtime
(`allows_return` checked by the handler before calling `begin`):

- Single source of truth. The allowlist's exact-match semantics live in
  `PendingLoginFlow` (`pending_login.rs:91-95`); a handler-side predicate would
  either duplicate them or require new cross-crate surface on the auth crate.
  The variant approach touches **only** `ontoforge-server` — the crate P-02
  owns. The predicate approach requires modifying `ontoforge-auth` for zero
  security gain.
- The matrix's own framing is variant-centric: E-06 is literally labeled
  "`AuthorizationRejected` — login-start position, `InvalidReturn` sub-case".
- No oracle either way: the allowlist is static configuration and
  `INVALID_RETURN_URL` is the contract's deliberate redaction exception (E-06
  rationale), so neither design leaks anything — the choice is purely
  structural, and the smaller-diff, single-crate one wins.
- Cost accepted knowingly: an out-of-allowlist `return` still triggers the
  (cached-after-first-success) discovery fetch inside `begin()` before the
  rejection, because `begin()` validates after metadata. That is pre-existing
  runtime ordering, deliberately not restructured here — reordering validation
  ahead of the fetch is a behavioral change to a verified component and is out
  of scope (§8).

Ripple check for the new variant (verified): **no exhaustive match** on
`ConsoleLoginError` exists anywhere in the tree — the only consumers are the
fixture adapter (wildcard arm covers new variants unchanged), the runtime
unit tests (assert specific variants, unaffected), and the handler this slice
creates. `ConsoleLoginError` is `#[derive(Clone, Copy, PartialEq, Eq)]` with
thiserror messages; the new variant's message follows the existing static
"console …" phrasing idiom: `#[error("console login return rejected")]`. The
variant is a static closed category like every other; it carries no data.

---

## 3. Extraction layer design (E-06/E-11/E-12 implemented here)

### 3.0 Placement and shape

The extraction layer lives inside the new module
`crates/ontoforge-server/src/console_login_handler.rs` as pure synchronous
functions over byte slices — no axum extractor framework types, because the
framework's `Query<T>` uses serde_urlencoded semantics (first-or-last-wins
duplicates, form-plus decoding, no per-field bounds) that contradict the
matrix's strictness requirements, exactly as the fixture's hand-rolled parser
already recognized. The fixture's parser is the reference for *necessity* but
is explicitly not copied: it is first-match-wins on duplicates, unbounded, and
preserves raw `+` — all three corrected here (see divergence note §9.1).

Three pure functions, all unit-testable without any host:

```
fn parse_query_pairs(query: &str) -> Result<Vec<(String, String)>, ExtractionMalformed>
fn extract_login(query: Option<&str>) -> Result<String, ExtractionMalformed>            // the return path
fn extract_callback(query: Option<&str>, cookie_values: &[&[u8]]) -> Result<CallbackInput, ExtractionMalformed>
```

`ExtractionMalformed` is a closed payload-free unit type internally — every
extraction failure in a position maps to exactly one envelope, so the type
carries no classification (mirroring `CredentialSelectionError`'s static
idiom). `CallbackInput` is:

```
struct CallbackInput {
    state: String,
    binding: String,        // raw cookie value bytes as ASCII; hex validation is the runtime's
    outcome: CallbackOutcome,
}
enum CallbackOutcome { Code(String), Denied }
```

### 3.1 Query parsing rules (shared, then position-specific)

Common rules applied by `parse_query_pairs`:

1. **Byte cap**: the raw query string longer than **4096 bytes** → malformed.
   This single cap bounds all downstream per-parameter memory; no per-parameter
   length caps exist (they would add rejection cases real IdPs could hit while
   buying nothing the total cap does not already buy).
2. **Pair count cap**: more than **64 `&`-separated segments** → malformed.
3. **Segment shape**: empty segments (`&&`, trailing `&`) → malformed; segments
   without `=` → malformed. Real IdP redirects never produce either for this
   surface; strictness costs nothing and matches the codebase idiom.
4. **Keys are raw bytes, never percent-decoded.** A percent-encoded key
   (`ret%75rn`) is an *unknown* parameter, not a match — decoding keys would
   create a double-evaluation surface against the exact-match semantics the
   pending flow uses downstream.
5. **Value decoding**: percent-decode `%XX` exactly once; a `%` not followed by
   two hex digits → malformed; decoded bytes must be valid UTF-8 → malformed
   otherwise. **A raw `+` byte in the encoded value → malformed** — divergence
   from the fixture, decided in §9.1: it removes the form-vs-literal decoding
   ambiguity rather than picking a silent interpretation, and costs nothing
   for compliant IdPs (which percent-encode `+` as `%2B` when it is data).
6. **Unknown keys are ignored** — including duplicates of unknown keys.
   Required because real providers append their own parameters (Keycloak
   adds `session_state` and `iss` to callback redirects). Ignoring is safe
   because every *consumed* parameter is strict.
7. **Duplicate known keys → malformed** — even byte-identical duplicates,
   mirroring the credential-carrier selector's never-fall-back rule
   (`request_credentials.rs`) and the CSRF duplicate-proof semantics. The
   known keys per position: login → `return`; callback → `code`, `state`,
   `error`.

Position-specific rules:

**Login (`extract_login`)** — implements E-11:
- Absent query string (`None`) or exactly one failure-to-find `return` →
  malformed. Zero or duplicate `return` keys are malformed by rules above.
- The extracted value is passed to the runtime verbatim. **The extraction
  layer does not validate the return against the allowlist** — allowlist
  exact-match is the runtime's (`begin_at` rejects before entropy), and the
  E-06 `INVALID_RETURN_URL` classification arrives through the new
  `InvalidReturn` variant (§2). This separation is exactly the matrix's E-11
  note: "a missing/undecodable parameter is not an out-of-allowlist path, so
  it must not carry `INVALID_RETURN_URL`" — extraction owns the malformed
  class, the runtime owns the allowlist class, and the two never share an
  envelope.

**Callback (`extract_callback`)** — implements E-12:
- `state` is required in all cases — absent/duplicate → malformed.
- `error` present (any value, including empty) → `CallbackOutcome::Denied`;
  `code` is optional in this shape and ignored by the runtime when present
  alongside (§1.3 point 4 — error precedence; denial-of-service equivalence
  argument: anyone who can rewrite the callback URL can already break the
  login trivially, so precedence expands nothing).
- `error` absent → `code` is required; absent/duplicate `code` → malformed;
  outcome is `CallbackOutcome::Code(value)`.
- The binding cookie is required in all cases (see §3.2) — absent/duplicate →
  malformed. This is load-bearing for the unprobable-denial design: extraction
  failure never reaches the runtime, so a request without the binding can
  never produce 403 regardless of what else it carries.

### 3.2 Cookie extraction rules

Mirrors `select_request_credentials`'s idiom exactly, specialized to one name:

1. Collect **all** `Cookie` header values as bytes (multiple header lines are
   tolerated — intermediaries may merge or split). More than **4 header
   values** → malformed; aggregate across all values more than **16384 bytes**
   → malformed (the same aggregate the credential selector uses).
2. Byte class: every byte must be `\t` or `0x20..=0x7e` (mirroring
   `request_credentials.rs` line ~52); anything else → malformed.
3. Split each value on `;`, trim optional whitespace around segments, skip
   segments without `=` — **except** a bare segment byte-equal to
   `__Host-of_login` → malformed (mirroring the session-cookie rule in the
   credential selector).
4. Name match is exact bytes, case-sensitive (`__Host-` cookies are
   host-only by contract, so no Domain/host-only collision can produce
   legitimate duplicates). Trimming is exactly leading/trailing optional
   whitespace of the segment, mirroring the credential selector — the compared
   name is the bytes before the first `=` after that single trim, with no
   further normalization; a name carrying any additional interior or padding
   whitespace simply does not match and its segment is ignored as an unknown
   cookie.
5. **More than one occurrence of the binding name** across all segments of
   all header values → malformed, never first-match-wins. (The fixture's
   first-match-wins at lines 255–266 is fixture-adequate and explicitly not
   carried over.)
6. All other cookies are ignored — including `__Host-of_session`. A browser
   re-authenticating while holding a live session is legitimate; the login
   surface does not authenticate by session cookie at all.
7. The extracted value is opaque ASCII passed to the runtime verbatim. The
   64-char lowercase-hex validation is the runtime's (`tokens::parse` →
   rejection, `pending_login.rs:156-157`) — extraction does not duplicate
   semantic validation, keeping malformed-structure (extraction) and
   malformed-semantics (runtime) in their own layers, both landing in the
   same wire cluster by design (E-12's verification note).

### 3.3 Why extraction errors are pre-consumption-safe

Every extraction failure maps to either the E-11 malformed-login envelope or
the E-12 `LOGIN_FAILED` cluster — and crucially, the cluster members are
byte-identical whether input is malformed, wrong, or replayed (matrix §3.3).
Rejecting malformed input *before* consumption therefore reveals nothing: the
attacker already knows their input is malformed, and the response is
indistinguishable from a well-formed-but-wrong attempt. The legitimate
browser's pending attempt is never cancelled by malformed traffic — same
protection the wrong-binding path already enjoys.

---

## 4. Module placement, host access, and handler shape (question 1)

### 4.1 Placement

New module **`crates/ontoforge-server/src/console_login_handler.rs`**, declared
with `pub mod console_login_handler;` in `lib.rs` (one line — the *only* lib.rs
edit; the router section lines 240–261 is untouched), with unit tests in
`crates/ontoforge-server/src/console_login_handler/tests.rs` following the
`console_login/tests.rs` + `console_login_response/tests.rs` in-crate idiom
(the idiom matters: only in-crate `#[cfg(test)]` code can use the runtime's
`pub(crate)` test seams). Name follows the existing `console_login` /
`console_login_response` family. Everything extraction + mapping + handlers
lives in this one module — they are one concern (the HTTP boundary of the
login flow) and splitting them would multiply cross-references for no
ownership benefit.

### 4.2 Host access — no new fields, no serve.rs changes

Verified during planning: everything the handlers need is already on
`ServerHost` (`lib.rs:37-54`). Per request, the callback handler:

1. Reads `host.console_login_assembly.runtime()` → `None` → defensive 503
   `LOGIN_UNAVAILABLE` (unreachable in production — P-03 gates registration on
   `Complete` — but defense-in-depth is free and unit-testable by direct
   invocation against a host constructed with `Assembly::Absent`).
2. Reads `host.browser_session_keys` and `host.browser_session_policy` —
   either `None` while the runtime is `Complete` → defensive 503 (also
   unreachable in production: serve.rs:158-164 fails closed at startup).
3. Constructs `BrowserSessionEvidenceStore::new(&host.store, keys, policy,
   &SystemSessionClock)` per request — construction is reference-binding only,
   no I/O (`browser_sessions/mod.rs:227-242`). The clock is
   `SystemSessionClock` — the scoping statement's "the Host's clock" is the
   production wall clock; no host clock field exists or is added.
4. The runtime's internal `uses_policy` guard (`console_login.rs:357-358`)
   verifies the host policy matches the runtime's assembly-time policy; a
   mismatch (miswired host construction in tests) surfaces as
   `InvalidConfiguration` → 503, the designed defensive behavior.

The generic parameter is the codebase-standard one: `E: Engine + Send + Sync +
'static`, matching every existing handler. The engine is never touched by
these handlers — the bound exists because `ServerHost<E>` carries it.

### 4.3 Handler signatures — axum-shaped, direct-invocation-testable, resolver explicit

```rust
pub async fn login<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    request: Request,
) -> Response

pub async fn callback<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    request: Request,
    resolve_secret: impl FnOnce() -> Option<ConsoleClientSecret> + Send,
) -> Response
```

Decisions embedded here, each deliberate:

- **The secret resolver is an explicit parameter — the only seam P-02
  defines for P-01.** Justification: (a) the scoping map assigns production
  secret resolution to P-01 as an independent parallel unit; P-02's statement
  wires "store/keyring/clock" and pointedly does not name secret resolution;
  (b) the host retains no `ServerConfig` (verified `lib.rs:37-54`), so the
  reference data (`client_secret_env`/`client_secret_file`) is not available
  inside the handler without startup-wiring changes that belong to P-03's
  integration; (c) `complete()`'s own contract — `impl FnOnce() ->
  Option<ConsoleClientSecret> + Send` — is already the exact seam shape, so
  aligning the handler parameter to it costs zero adaptation: P-03's
  registration closure constructs the production resolver per request and
  passes it through, and P-01's deliverable needs only be convertible into
  this shape; (d) handler tests inject counting/panicking/yielding test
  resolvers, which is exactly how the ordering evidence (zero reads before
  consumption failure, exactly one read after) is produced. The parameter is
  not axum-extractable, so `callback` is not directly `get(...)`-registrable —
  P-03 wraps it in a closure; that one-line wrap is the entirety of the P-01
  × P-02 integration surface, deliberately tiny.
- **Terminal `request: Request`** matches the existing fixture adapter and
  axum's handler contract (all extractors before the terminal body type), so
  the `login` handler is directly registrable by P-03 with zero changes and
  `callback` needs only the resolver wrap.
- Handlers never inspect method — registration (P-03) pins `get(...)`.

### 4.4 Handler decision logic (complete spec)

The error mappings are implemented as **pure synchronous functions** —
`fn map_login_error(error: ConsoleLoginError) -> Response` and
`fn map_callback_error(error: ConsoleLoginError) -> Response` (deliberately
distinct names from the composer's `login_error_response(code)` constructor
they delegate to) — separate from the async handler glue, with matches that
are **exhaustive over the current enum with no wildcard arm**. Exhaustiveness is deliberate drift
machinery: any future variant added to `ConsoleLoginError` breaks compilation
here and forces a deliberate per-matrix mapping decision, exactly the forcing
function the composer's literal assertions use. Reachability annotations
("unreachable", "defensive") live in per-arm comments, never in collapsed
wildcards. Because the mapping functions are pure, the **entire E-table is
unit-testable offline variant-by-variant** — including arms (E-06, the
token-chain variants) whose live triggering paths require discovery/token
endpoints and therefore only get end-to-end evidence in P-03 (§7.2).

**`login`**:

```
1. extract_login(request.uri().query()) — Err → E-11 envelope (400 INVALID_REQUEST-shaped).
2. host.console_login_assembly.runtime() — None → LOGIN_UNAVAILABLE envelope (defensive).
3. runtime.begin(&return_path).await:
   Ok(start)                        → console_login_response::login_start_response(&start)   (X-01, composer-only)
   Err(InvalidReturn)               → INVALID_RETURN_URL envelope (400)                       (E-06)
   Err(AuthorizationRejected)       → LOGIN_UNAVAILABLE envelope (503)                       (E-14)
   Err(DiscoveryUnavailable)        → LOGIN_UNAVAILABLE envelope (503)                       (E-02)
   Err(PendingUnavailable)          → LOGIN_UNAVAILABLE envelope (503)                       (E-04 login half)
   Err(InvalidConfiguration)        → LOGIN_UNAVAILABLE envelope (503)                       (E-01 defensive)
   Err(every remaining variant)     → LOGIN_UNAVAILABLE envelope (503)                       (exhaustive, no wildcard —
                                                                                             unreachable-at-login-start variants
                                                                                             listed explicitly with per-arm comments)
```

**`callback`**:

```
1. extract_callback(query, cookie values) — Err → LOGIN_FAILED envelope (400)   (E-12 cluster).
2. runtime resolution — None → LOGIN_UNAVAILABLE envelope (defensive, as login).
3. host keys/policy — None → LOGIN_UNAVAILABLE envelope (defensive).
4. construct the evidence store (§4.2).
5. match input.outcome:
   Denied       → runtime.complete(&state, &binding, "", Some(""), &sessions, resolve_secret).await
   Code(code)   → runtime.complete(&state, &binding, &code, None, &sessions, resolve_secret).await
   — note the handler passes the same extracted state/binding either way; the error
     value itself is never passed (presence only — §1.3 point 5).
6. result mapping:
   Ok(completion)                   → console_login_response::callback_success_response(completion)  (X-02, composer-only)
   Err(CallbackRejected)            → LOGIN_FAILED envelope (400)     (E-07)
   Err(PendingUnavailable)          → LOGIN_FAILED envelope (400)     (E-04 callback half)
   Err(VerificationFailed)          → LOGIN_FAILED envelope (400)     (E-10)
   Err(AuthorizationRejected)       → LOGIN_DENIED envelope (403)     (E-03 — the F-01 path)
   Err(DiscoveryUnavailable)        → LOGIN_UNAVAILABLE envelope (503) (E-02)
   Err(CredentialUnavailable)       → LOGIN_UNAVAILABLE envelope (503) (E-08)
   Err(TokenExchangeFailed)         → LOGIN_UNAVAILABLE envelope (503) (E-09)
   Err(SessionIssuanceFailed)       → LOGIN_UNAVAILABLE envelope (503) (E-13)
   Err(InvalidConfiguration)        → LOGIN_UNAVAILABLE envelope (503) (E-01 defensive)
   Err(InvalidReturn)               → LOGIN_UNAVAILABLE envelope (503) (unreachable in callback
                                                                        position — begin-only variant;
                                                                        explicit arm with comment, no wildcard)
```

Mapping cross-check against matrix §3.3: exactly three statuses ever emitted —
400/403/503 — plus the two 302 successes; byte-indistinguishability within
each code is guaranteed structurally because the body construction is a pure
function of the code alone (§5).

---

## 5. Error-envelope mechanics (question 4)

### 5.0 The decision

**The composer gains the per-code envelope construction; `error.rs` is not
touched.** Concretely: `console_login_response.rs` gains a closed enum and one
function —

```rust
pub enum LoginErrorCode {
    InvalidRequest,      // E-11 — malformed login extraction; deliberately NOT INVALID_RETURN_URL
    InvalidReturnUrl,    // E-06 — the contracted classification the SPA consumes
    LoginFailed,         // the rejection cluster (E-04-callback/E-07/E-10/E-12)
    LoginDenied,         // E-03 — post-validation refusal only
    LoginUnavailable,    // the infrastructure bucket (E-01/E-02/E-08/E-09/E-13/E-14)
}

pub fn login_error_response(code: LoginErrorCode) -> Response
```

— which composes, per code: the matrix-locked status (400/400/400/403/503), a
**static per-code body** that is byte-identical for every variant within the
code (matrix §3.0 constraint 5), `Cache-Control: no-store`, zero `Set-Cookie`
— reusing the exact construction idiom already in the composer. Bodies are
minimal static JSON carrying only the code string: `{"code":"LOGIN_FAILED"}`
and respectively `{"code":"INVALID_REQUEST"}`, `{"code":"INVALID_RETURN_URL"}`,
`{"code":"LOGIN_DENIED"}`, `{"code":"LOGIN_UNAVAILABLE"}`, with static
`Content-Type: application/json`.

### 5.1 Justifications for each sub-decision

- **Why not `error.rs`**: the matrix's own envelope note (§3.0 constraint 6)
  says error.rs responses do not carry `no-store` and wiring the cookie-surface
  envelopes is "P-02/P-08 implementation concern". Adding `no-store` to
  `error::wire`/`error::response` itself would mutate the shape of **every**
  business REST/MCP response in the tree — a blast radius P-02 must not have
  (P-08 owns the sweep decision, including whether shared machinery should
  gain a cache-directive parameter). Extending error.rs with a parallel
  no-store variant was also considered and rejected: the cookie surface's
  envelopes are not `ErrorEnvelope`s at all (no `apiName`, no `request_id` —
  request IDs are verbatim-deferred by CONTEXT), so they share nothing with
  the shared machinery beyond being JSON.
- **Why the composer**: the acceptance criterion requires composition "through
  the existing typed composer only (no independent cookie/header
  construction)". Fixed per-code bodies are production contract exactly like
  the cookie names — the composer's reason for existence is fixing response
  contract in one audited place, with literal assertions that force drift to
  be deliberate. The existing `rejection_response(status)` stays untouched
  for the fixture (it is frozen test support; the fixture keeps passing) — the
  handler uses only the new function. The composer module doc header (lines
  1–7, "Unrouted test-support composition") is updated precisely once to
  reflect its new dual reality: still unrouted, no longer test-only — this is
  a comment edit with semantic weight, flagged for the reviewer.
- **Why `{"code":...}` JSON**: matrix constraint 5 leaves serialization to
  implementation; JSON matches the API's family shape, is trivially consumable
  by the SPA (E-06's only consumer requirement), and converges toward whatever
  the later content-negotiation slice decides without inventing
  `ErrorEnvelope` fields that are explicitly deferred (no `request_id`, no
  `apiName`).
- **Why E-11 carries `INVALID_REQUEST`**: the matrix leaves "a generic code or
  none" to this slice ("wire-envelope detail for the P-02/P-04 lock", E-11
  rationale; P-04 explicitly inherited it here). Locked now: the generic
  `INVALID_REQUEST` — consistent with the API's existing malformed-input code,
  satisfying "carries no login-specific code" exactly, and static so nothing
  about the input is reflected.

### 5.2 Invariants enforced by construction

Because the body is a pure function of the code enum: within a code the wire
is byte-identical **by construction** — there is no implementation path that
could leak variant detail into a body. Tests assert literal body bytes per
code plus zero `Set-Cookie` plus `no-store` (X-03), and assert across the
rejection cluster that the three different triggering inputs produce
byte-identical response bodies.

---

## 6. What "assembled but not route-registered" means concretely (question 5)

1. The handler functions exist, are `pub`, compile into the crate, and are
   **never referenced** by the router construction in `lib.rs` — the only
   lib.rs edit is the module declaration line.
2. **No file in `crates/ontoforge/` changes at all** — `serve.rs` needs
   nothing because the host already carries assembly/keys/policy (verified
   §4.2). This is the structural proof that the skeleton is host-native: it
   consumes exactly what production startup already assembles.
3. Tests exercise the handlers by **direct invocation**: construct
   `State(host_arc)` and a `Request` via `Request::builder().uri(...).header(...)
   .body(Body::empty())`, call `login(state, request).await` /
   `callback(state, request, resolver).await`, assert on the returned
   `Response` — the same shape the fixture adapter uses internally, minus any
   router. Where response bodies matter, read them with
   `axum::body::to_bytes`.
4. A **negative tripwire test** in the handler test module asserts the
   unwired state in the strongest available form:
   `const LIB_RS: &str = include_str!("../../lib.rs");` (the test file is
   `src/console_login_handler/tests.rs`, two levels below `lib.rs`). Assert
   `!LIB_RS.contains("/api/auth/login")`,
   `!LIB_RS.contains("/api/auth/callback")`,
   `!LIB_RS.contains("console_login_handler::login")` and
   `!LIB_RS.contains("console_login_handler::callback")`. This test is
   deliberately brittle-by-design: P-03's registration **must** break it, and
   P-03's first edit is to remove it — the same deliberate-change forcing
   function the composer's literal-name assertions use.
5. Assembly-gating tests construct hosts whose `console_login_assembly` is
   `Absent` / `DiscoveryOnly` (the latter constructible because
   `ConsoleLoginAssembly` variants are constructible within the crate) and
   assert the defensive 503 — proving the handler never assumes `Complete`
   even though production registration would guarantee it.

---

## 7. Test strategy and the offline coverage budget

### 7.0 The coverage constraint, stated honestly

`begin()` fetches discovery metadata before validating anything, and the
`#[cfg(test)] pub(super)` discovery-cache seam (`provider.rs:65-68`) is
inaccessible across crates — so **offline**, no test can drive a login
handler invocation past the metadata fetch. Equally, the callback chain past
`resolve_secret` (token exchange → verification → issuance) requires the
token/JWKS endpoints. These paths are not P-02's evidence burden: P-03's
acceptance (scoping map lines 151–158) is verbatim "real-listener evidence on
the production host: login start emits 302 + exactly one binding cookie …;
callback success emits 302 + exactly one session cookie" — the success-path
wire evidence is owned downstream, and the composer shapes themselves are
already unit-locked in `console_login_response/tests.rs`. What P-02 must and
can prove offline is everything else — which is the entire extraction layer,
the entire error taxonomy except the three token-chain variants, the denial
semantics, the ordering guarantees, and the decision-A error-path invariants.

### 7.1 What is covered offline at handler level (all in the in-crate test module)

Extraction unit tests (pure functions, no host):
- every §3.1/§3.2 rule: caps, empty/no-`=` segments, duplicate known keys
  (including identical duplicates), unknown keys ignored (incl. Keycloak's
  `session_state`), percent-decoding validity, invalid UTF-8, raw `+`
  rejection, bare-name cookie segment, multi-header merge behavior, duplicate
  binding across headers, OWS handling, exact-byte name matching.

Login handler tests (host built per `session_key_bootstrap.rs` idiom;
runtime assembled from synthetic config whose discovery points at a
**closed loopback port** — connection-refused is fast and deterministic
offline, so `DiscoveryUnavailable` is reachable):
- absent query / missing `return` / duplicate `return` / oversized query /
  malformed percent-encoding → 400, body bytes exactly `{"code":"INVALID_REQUEST"}`,
  `no-store`, zero `Set-Cookie` (E-11) — and crucially **not**
  `INVALID_RETURN_URL`.
- discovery-unavailable → 503 `{"code":"LOGIN_UNAVAILABLE"}` (E-02), zero
  `Set-Cookie`, `no-store`.
- assembly `Absent`/`DiscoveryOnly` → 503 defensive.
- **pure mapping-table tests**: `map_login_error` and `map_callback_error`
  driven over every `ConsoleLoginError` variant — status + exact body bytes
  per arm, so the complete E-table is pinned offline variant-by-variant even
  where the live trigger needs P-03's listeners (E-06's end-to-end path, the
  token-chain variants).
- composer-only structural assertion: the handler module imports response
  construction solely from `console_login_response` — enforced by review
  grep, not a runtime test.

Callback handler tests (runtime assembled with closed-port discovery; a real
SQLite `EditStore` in a tempdir; attempts pre-staged through the in-crate
`pending_for_test` seam — begin_at with an allowlisted return):
- every extraction failure family (missing `state`/`code`, missing binding,
  duplicates) → 400 `{"code":"LOGIN_FAILED"}` — and the runtime is never
  reached, proven by using a state that was never staged plus a panicking
  resolver: no panic means no consumption attempt, no secret read.
- **the byte-indistinguishability test**: malformed-input rejection,
  wrong-state rejection, wrong-binding rejection, and replay rejection all
  produce identical status and identical body bytes — the cluster invariant
  asserted at handler level, not just mapped.
- wrong binding on a staged valid attempt → 400 cluster, zero `Set-Cookie`,
  no session row (count rows in the temp SQLite store), and the attempt
  **survives** — proven by consuming it afterwards through the
  `pending_for_test` seam.
- replay: consume once through the seam, then drive the handler with the same
  state/binding → 400 cluster, no row.
- **`error=` matrix (the F-01 evidence core)**:
  - valid staged state + correct binding + `error=access_denied` (and no
    code) → **403** `{"code":"LOGIN_DENIED"}`, zero `Set-Cookie`, no session
    row, resolver never invoked (panicking resolver), attempt consumed —
    proven by re-driving the same state afterwards → 400 cluster;
  - same but with `error=` present **and** a code present → identical 403
    (error precedence);
  - `error=` with **wrong** binding or **unknown** state → **400 cluster,
    never 403** — the unprobable property asserted as wire evidence;
  - `error=` replayed after consumption → 400 cluster;
  - `error=` with empty value → 403 (presence semantics).
- `CredentialUnavailable`: valid staged attempt, resolver returns `None` →
  503, and the resolver was invoked exactly once (counting resolver) —
  offline-deterministic because resolution precedes the metadata fetch
  (`console_login.rs:367` before 368).
- secret-ordering evidence: counting resolver + valid staged attempt +
  closed-port discovery → resolver invoked exactly once before the 503;
  conversely wrong-binding rejection → resolver invoked zero times. This is
  the handler-level half of P-01's deferred-resolution acceptance, produced
  without P-01.
- policy mismatch: host policy mutated vs the runtime's (the
  `console_login/tests.rs:258-267` pattern) → 503 defensive
  (`InvalidConfiguration`).
- assembly `Absent` → 503 defensive; keys `None` / policy `None` with a
  `Complete` runtime → 503 defensive.
- decision-A error-path invariant sweep: every response produced above
  carries zero `Set-Cookie` of any name and `Cache-Control: no-store` —
  asserted in one shared helper exactly like the composer's `assert_no_store`.

Runtime unit tests (extending `console_login/tests.rs`):
- the new `idp_error` branch: staged attempt + correct binding +
  `Some("access_denied")` → `AuthorizationRejected`, resolver never invoked,
  `now_or_never` completes synchronously (no async work — same idiom as the
  existing wrong-binding test), attempt consumed (second consumption
  rejects);
- `idp_error` with wrong binding → `CallbackRejected` (validation precedes
  the denial branch) and the attempt survives;
- `begin_with_metadata` invalid return now yields `InvalidReturn`, not
  `AuthorizationRejected`; the token-bind failure still yields
  `AuthorizationRejected` — pinning the split.

Composer unit tests (extending `console_login_response/tests.rs`):
- per-code status + literal body bytes + `application/json` + `no-store` +
  zero `Set-Cookie` for all five `LoginErrorCode` shapes;
- `rejection_response` unchanged (regression pin for the frozen fixture).

### 7.2 What is deliberately not covered here (and who owns it)

- Login happy path (302 + binding cookie through the real `begin`), the E-06
  `INVALID_RETURN_URL` handler-path mapping against a *successful* metadata
  fetch, capacity-exhaustion 503, and the token-chain variants
  (`TokenExchangeFailed`/`VerificationFailed`/`SessionIssuanceFailed` mappings,
  the X-02 success shape through the real `complete`): all require loopback
  TLS or better. **Owner: P-03 real-listener evidence** (scoping map
  acceptance verbatim). Note the E-06 *mapping* itself is still proven —
  runtime level (`InvalidReturn` produced) plus mapping-table unit test — what
  only P-03 can prove is the end-to-end wire path through live discovery.
- **Optional** executor-hardening evidence (not a gate): extend
  `console_login_http_composition.rs`'s Python-driven fixture with a second
  adapter mounting the production handlers on the test router. This is
  explicitly optional because B3i02 Windows loopback transport is an
  unattributed flake risk and P-03 will build the real evidence regardless;
  if attempted and the environment flakes, the disposition follows the B3i02
  record rather than retries.

---

## 8. Explicit non-goals

- **No route registration** — no edit to the router section of `lib.rs`
  (lines 240–261); the tripwire test must pass at task end and P-03 must be
  the change that breaks it. No edit to `crates/ontoforge/src/serve.rs` or
  anything else in the binary crate.
- **No session-cookie authentication of business routes** (P-05) — no change
  to `context.rs`, `select_request_credentials` consumption, or
  `AUTH_AMBIGUOUS`.
- **No CSRF/Origin enforcement** (P-07), no logout/session-introspection
  routes or shapes (P-09/P-10), no `x-of-impersonate` forged-context
  extension.
- **No production secret resolution** (P-01) — the resolver seam is the
  explicit parameter and nothing more; no env/file reading anywhere in this
  slice; no new type for the secret reference.
- **No disabled-principal enforcement** (D-01 — P-05 era), including the
  login-issuance `LOGIN_DENIED` path that shares the wire code.
- **No `error.rs` modification**, no `no-store` sweep beyond the cookie
  surface (P-08), no `ErrorEnvelope` fields on the static bodies, no HTML/JSON
  content negotiation, no operator-facing request IDs (CONTEXT verbatim
  deferral), **no logging of any kind in the handlers** (the `error` value
  and every other request input stay out of all output; server-side
  diagnostic logging is a separate later-slice decision, not smuggled in).
- **No runtime restructuring beyond the two specified extensions** — no
  reordering of validation ahead of the metadata fetch in `begin()`, no new
  public consumption method, no signature change to `begin`.
- **No fixture retrofit** — `console_login_http_composition.rs`'s adapter
  keeps its extraction and mapping exactly as P-04 left them; the only
  permitted edit to either integration fixture is the mechanical `None`
  insertion at the two `complete()` call sites.
- **No migration of the loopback fixtures** onto the production handlers as a
  gate (optional-only per §7.2), no real IdP contact of any kind.
- **No commit** — consistent with every preceding quick task in this chain.

---

## 9. Divergence report

### 9.1 Raw `+` in query values: rejected, diverging from the fixture's silent preservation

The fixture's `percent_decode` (composition fixture lines 225–244) preserves
raw `+` literally with a deliberate comment. This plan **diverges**: raw `+`
in an encoded value is extraction-malformed. Reasoning: RFC 6749 Appendix B
encodes callback parameters as application/x-www-form-urlencoded, under which
raw `+` means space — the fixture's literal-reading is one interpretation,
form-decoding is the opposite one, and **either silent choice corrupts the
other interpretation's data**. For the parameters this surface consumes the
conflict is real only for `code`/`error` (`state`/binding are hex, `return`
is allowlist ASCII): a raw `+` in a correctly form-encoded callback means a
space, which real authorization codes essentially never contain — but a
noncompliant sender might mean a literal plus. Since the two readings are
undecidable and the input is attacker-influenceable, rejecting is the only
reading-neutral behavior; it cannot break a compliant IdP (which encodes data
`+` as `%2B` and never emits spaces in codes), and it converts a silent
corruption class into a visible rejection inside the byte-identical cluster —
zero information cost, per E-12's design. The token-exchange round-trip
consequence is nil either way (a misdecoded code simply fails verification,
which is availability noise, not security). **Flagged for the reviewer** as
the one place this slice consciously deviates from fixture semantics rather
than evolving them.

### 9.2 The fixture's login handler collapses all errors to 400 — inherited limitation, not replicated

The fixture adapter maps every `begin()` error to 400 (line 280) and treats
extraction failure and runtime failure identically. P-04's plan already
recorded this coarse mapping as fixture-adequate with the fine distinction
assigned here. The production mapping implements the full E-table (§4.4) —
including 503 for `DiscoveryUnavailable` at login start, which the fixture
never distinguishes. No fixture edit; divergence documented so the reviewer
does not read the fixture as the specification.

### 9.3 Two matrix-verified facts that shape this design, restated for the reviewer

- E-12's note that `tokens::parse` failure is already rejection-shaped inside
  the runtime (`pending_login.rs:156-157`) — the extraction layer's
  malformed→cluster mapping is "the same semantics one layer up", not a policy
  stretch.
- L-02's capacity bound means a full pending store rejects `begin` with
  `BeginLoginError::Capacity` → `PendingUnavailable` → 503 — extraction bounds
  are complementary hygiene, not the primary defense, and this slice does not
  pretend otherwise.

No other divergences. Matrix rows are implemented as locked in every other
respect; where the matrix left implementation details open (envelope
serialization, E-11's generic code), this plan locks them in §5 and cites the
lock there.

---

## 10. TDD ordering and file inventory

Strict order; do not batch RED edits with their GREEN fixes. Each step's RED
evidence is captured before the corresponding implementation lands.

### Step 1 — extraction layer (RED → GREEN)

RED: create `src/console_login_handler/tests.rs` (or the extraction section of
it) with the §7.1 extraction unit tests, importing
`crate::console_login_handler::{extract_login, extract_callback}` — fails to
compile (module does not exist); capture as RED evidence, then implement the
minimum for compilation and watch the assertions fail.
GREEN: implement `parse_query_pairs` / `extract_login` / `extract_callback` /
`CallbackInput` / extraction error type in `src/console_login_handler.rs` per
§3 exactly; add `pub mod console_login_handler;` to `lib.rs` (the single
lib.rs line). Tests green.

### Step 2 — composer per-code envelopes (RED → GREEN)

RED: extend `console_login_response/tests.rs` with the §7.1 composer tests for
`login_error_response` over all five codes (literal status, literal body
bytes, content-type, `no-store`, zero `Set-Cookie`) — fails to compile /
fails.
GREEN: implement `LoginErrorCode` + `login_error_response` in
`console_login_response.rs` per §5; update the module doc header (the
test-support framing) exactly once; `rejection_response` untouched. Tests
green; existing composer tests still green.

### Step 3 — runtime extensions (RED → GREEN)

RED: extend `console_login/tests.rs` with the §7.1 runtime tests —
`InvalidReturn` produced for invalid return (driven through
`begin_with_metadata_for_test` with an unlisted path), `AuthorizationRejected`
retained for token-bind failure, the `idp_error` branch semantics
(post-consumption position, resolver untouched, synchronous completion,
consumption final). Fails to compile (no parameter/variant) then fails.
GREEN: implement §1.3 + §2 in `console_login.rs` — the variant, the arm
change, the parameter, the branch, doc updates on `complete()` describing the
denial semantics precisely. Update the five ripple call sites mechanically:
`console_login/tests.rs:291,313,413`, `tests/console_login_http_composition.rs:309`,
`tests/console_login_loopback.rs:327` — insert `None`. Tests green; existing
runtime tests green.

### Step 4 — handlers + mapping + tripwire (RED → GREEN)

RED: write the §7.1 handler tests in `console_login_handler/tests.rs` —
extraction-envelope paths, cluster byte-indistinguishability, wrong-binding
survival, replay, the full `error=` matrix, credential-ordering evidence,
defensive 503s, the decision-A sweep, and the §6.4 `include_str!` tripwire.
Fails to compile (no handlers) then fails.
GREEN: implement `login`/`callback` per §4.3/§4.4. Tests green; tripwire
green (no registration exists).

### File inventory — the complete edit surface

| File | Edit kind |
|---|---|
| `crates/ontoforge-server/src/console_login_handler.rs` | **new** — extraction, mapping, handlers (~450 lines target) |
| `crates/ontoforge-server/src/console_login_handler/tests.rs` | **new** — extraction + handler + tripwire tests |
| `crates/ontoforge-server/src/lib.rs` | one line: `pub mod console_login_handler;` — router untouched |
| `crates/ontoforge-server/src/console_login.rs` | one enum variant, one arm change, one parameter, one branch, doc updates |
| `crates/ontoforge-server/src/console_login/tests.rs` | new extension tests + 3 mechanical `None` insertions |
| `crates/ontoforge-server/src/console_login_response.rs` | `LoginErrorCode` + `login_error_response` + module doc header |
| `crates/ontoforge-server/src/console_login_response/tests.rs` | per-code envelope tests |
| `crates/ontoforge-server/tests/console_login_http_composition.rs` | one mechanical `None` insertion at line 309 only |
| `crates/ontoforge-server/tests/console_login_loopback.rs` | one mechanical `None` insertion at line 327 only |

No `Cargo.toml`/`Cargo.lock` change, no new dependencies (axum/secrecy already
present). Nothing in `ontoforge-auth`, `ontoforge-storage`, `ontoforge-engine`,
or `crates/ontoforge/` is touched. If the executor finds the edit surface
growing beyond these nine files, stop and surface it.

---

## 11. Verification gates (scoped, offline, in order)

1. `cargo test -p ontoforge-server console_login_handler --offline` — new
   handler/extraction suite green.
2. `cargo test -p ontoforge-server console_login_response --offline` —
   composer suite green (old + new).
3. `cargo test -p ontoforge-server console_login --offline` — runtime suite
   green including the extension tests.
4. `cargo test -p ontoforge-server --lib --offline` — full lib target green
   (tripwires for collateral damage in `rest`/`tracer`/`mcp` test modules).
5. `cargo test -p ontoforge-server --test console_login_http_composition
   --no-run --offline` and `--test console_login_loopback --no-run --offline`
   — both integration fixtures compile with the mechanical call-site updates.
6. `python crates/ontoforge-server/tests/data/console_login_http_composition.py`
   — exit 0 with the fixture's expected connection counts and evidence line
   (proves the frozen fixture's behavior is unchanged by the runtime
   extension; manual loopback TLS, same invocation as prior slices). If the
   B3i02 Windows transport flake interferes, disposition per the b3i02 record
   — never silent retry.
7. `cargo fmt --check -p ontoforge-server` clean;
   `cargo clippy -p ontoforge-server --all-targets --offline -- -D warnings`
   clean.
8. Regression floor: `cargo test -p ontoforge-auth --offline` green (auth
   crate untouched — tripwire for accidental edits), plus
   `cargo test -p ontoforge --test console_login_startup --offline` green
   (pre-activation negative space unchanged — 404s and zero-provider-connect
   must still hold because nothing is registered).
9. **Independent review** per §12.

No full workspace build required; the pre-existing unrelated `ontoforge-api`
OpenAPI snapshot failure is not a gate (same disposition as prior slices).

## 12. Independent review protocol

Reviewer who did not write the edits reads — directly, not this plan's
paraphrase — matrix rows M-12/M-13, E-01..E-14, X-01/X-02/X-03/X-06, F-01,
§3.0/§3.3, plus the P-02 scoping statement, and verifies:

1. The `error=` branch sits after consumption and before secret resolution in
   `complete()`, and no other callback-position path produces
   `AuthorizationRejected`.
2. Extraction implements §3 exactly — especially: strict duplicates on known
   keys, unknown keys ignored, raw `+` rejection, keys never decoded, the
   bare-name cookie rule, aggregate/count bounds, exact-byte cookie name
   matching, and no validation of `return` against the allowlist in the
   extraction layer.
3. The handler mapping tables match §4.4 arm-for-arm against the matrix
   E-rows, including the position split of `AuthorizationRejected` and
   `PendingUnavailable` and the `InvalidReturn`/malformed separation.
4. All response construction in the handler module goes through
   `console_login_response` — grep the handler module for `Set-Cookie`,
   `SET_COOKIE`, `Cache-Control`, `CACHE_CONTROL`, `StatusCode::FOUND`,
   `into_response` and confirm response assembly is composer-only.
5. Byte-indistinguishability evidence exists and is meaningful (not three
   assertions of the same input).
6. The unwired state: lib.rs diff is exactly the module declaration;
   `git status`-equivalent inspection shows no edit in `crates/ontoforge/`,
   no edit in `error.rs`/`context.rs`/`rest.rs`, no fixture edits beyond the
   two mechanical insertions.
7. The §9 divergences are implemented as stated (raw-`+` rejection) and no
   further undocumented divergences exist.
8. No secret material, error values, state, binding or cookie bytes appear in
   any test output, log, or assertion message beyond redacted/static forms —
   test assertions on bodies use the static literals only.

## 13. Executor handoff notes

- Work the four steps in order; capture RED evidence per step before GREEN.
  The runtime step's RED includes compile failure — that is acceptable RED for
  a signature-level change, but the behavioral assertions must still be shown
  failing post-compile before the branch implementation where feasible
  (write them against the new signature in one compile-fixing pass, then
  implement).
- The static body literals (`{"code":"LOGIN_FAILED"}` etc.) are contract once
  written — tests assert them literally on purpose; do not "improve" wording
  mid-flight.
- Do not be tempted to validate `return` in extraction, to decode query keys,
  or to first-match-wins on duplicates — all three were considered and
  rejected with reasons in §3; if a test seems to want one of them, the test
  is wrong.
- Do not log anything. Do not reflect any input bytes into any response.
- The `Denied` callback arm passes `""` for code and `Some("")` for the error
  presence signal — presence is the entire semantics; if the implementation
  drifts toward inspecting the value, it is wrong.
- If anything in this plan contradicts a fact in the code as it exists at
  execution time (line numbers are planning-time citations), stop and surface
  the contradiction rather than improvising — the same discipline the chain
  has applied throughout.
- Suggested evidence capture layout: `.tmp-261130-kfj/` with per-step RED/GREEN
  outputs, mirroring `.tmp-261130-il7/`.
