# 261130-hmp: Phase 13 P-00 — Target-State Matrix Lock

Status: specification deliverable only — no implementation plan, no code edits,
no test runs, no commits. This document **is** the P-00 matrix the scoping map
(261130-gxf, Tier 0) requires: the post-activation target state, locked in
writing so that P-03/P-05/P-07 acceptance criteria can cite it row by row.

**Revision 2026-11-30**: revised in place against `261130-hmp-CONTEXT.md` —
owner binding decisions made after independent Antigravity review. The CONTEXT
is a locked input; where its literal phrasing diverges from verified code
facts or contract semantics, the matrix implements the decision and flags the
divergence explicitly (§9) rather than silently complying. Owner decisions are
marked **LOCK (owner)**; matrix-derived rows remain **LOCK** or **derived** as
before.

**Deliverable shape choice: embedded** — same pattern as the scoping task. One
file, no sibling cross-references; the matrix has no other consumer that would
justify a split.

## Row identifier scheme

| Prefix | Family | Cited by |
|---|---|---|
| `M-` | Config class × route matrix (question 1) | P-03, P-05, P-07, P-14 |
| `N-` | Binding-cookie production name (question 2) | P-03, P-04 |
| `E-` | Callback/login error-status mapping (question 3) | P-03, P-04 |
| `D-` | `of_user` disabled-state adjudication (question 4) | P-05 |
| `X-` | Cross-cutting response-shape invariants | P-03, P-05, P-07, P-08 |
| `L-` | Lifecycle scope rows: purge scheduling, pending-store bound evidence | P-11/P-12-era activation scope, P-14 |

Test-disposition vocabulary used in the M rows, per the scoping map's own
framing: **survives** = the existing negative test passes unchanged after
activation; **flips** = the test's asserted negative becomes a positive and
must be rewritten as one; **re-expressed** = the test's truth stays but its
assertion shape must be restated per config class because the blanket
statement no longer holds.

---

## 1. Config classes × cookie-surface routes

### 1.0 Class definitions (exactly four, mutually exclusive at runtime)

The scoping map names four classes. Their precise config boundaries, derived
from `serve.rs:129-186` and the startup-test fixtures:

- **C1 — no `[console]`**: the config file has no `[console]` section at all.
  Assembly outcome `Absent`; no discovery provider is even constructed.
- **C2 — partial opt-in**: `[console]` present, but the runtime prerequisites
  are incomplete in any way that yields `ConsoleLoginAssembly::DiscoveryOnly`
  — missing `[console.pending_login]` (the legacy path), or pending policy
  present but token/JWKS transport, `[browser_request_proof]`,
  `[browser_session_policy]`, or nonempty `discovery_allowed_ips` absent.
  Startup succeeds; discovery is constructed; no runtime exists.
- **C3 — dev mode**: `serve --dev` **with an otherwise complete production
  opt-in**. Per `serve.rs:153-157` this combination **fails closed at startup**
  (`console login is not available in dev mode`, exit 1) — there is no running
  host. `--dev` with C1/C2-shaped config is not a fifth class; it is C1/C2
  behavior plus a dev bearer verifier, and the cookie surface is unaffected
  (see M-DEV note below).
- **C4 — complete production opt-in**: pending policy present and valid, all
  runtime prerequisites present, provisioned encrypt-capable snapshot keys,
  non-dev. Assembly outcome `Complete`. This is the only class where the
  cookie surface activates.

The representative protected business route is **`GET
/api/objects/{object_type}/{pk}`** — the route E-03 already uses
(`/api/objects/Airport/BER`). For the CSRF-enforcement rows the representative
mutation is `POST /api/actions/{action}` (contract §6.4 names it explicitly).

### 1.1 The matrix

Legend for the post-activation behavior column: statuses are wire statuses;
"404" means the route is unregistered and the existing `error::not_found`
fallback answers (the surface-is-not-enumerable posture of contract invariant
2 applied to auth routes); positive behaviors cite the E/N/X rows that define
them.

| Row | Class | Route | Post-activation expected status/behavior | E-02/E-03 disposition |
|---|---|---|---|---|
| **M-01** | C1 no `[console]` | `GET /api/auth/login` | **404** — route never registered; no runtime exists to gate it behind | E-02's route-absence half **survives unchanged** for this class; the regression floor re-runs it post-activation (P-14) |
| **M-02** | C1 | `GET /api/auth/callback` | **404** — as M-01 | survives, as M-01 |
| **M-03** | C1 | `POST /api/auth/logout` | **404** — never registered in any class other than C4 | re-expressed: E-02 never probed logout (it did not exist as a concept pre-activation); the absence assertion is new negative space, same shape |
| **M-04** | C1 | `GET /api/auth/session` | **404** — as M-03 | re-expressed, as M-03 |
| **M-05** | C1 | `GET /api/objects/...` | Unchanged from today: bearer-only authentication; any cookie ignored as a credential carrier because no cookie path exists — garbage `__Host-of_session` → **401 `UNAUTHENTICATED`** | E-03 garbage-cookie half **survives unchanged**; valid-cookie half is vacuous in C1 (no login flow can ever issue one here) and is only meaningful in C4 |
| **M-06** | C2 partial | `GET /api/auth/login` | **404** — registration is gated on the `Complete` assembly outcome, and C2 is definitionally `DiscoveryOnly`; nothing may key route registration off the mere presence of `[console]` | E-02 **re-expressed**: the single current test covers only a complete-runtime fixture; post-activation the absence assertion must additionally run against a discovery-only host so the gating condition itself is tested, not just its absence |
| **M-07** | C2 | `GET /api/auth/callback` | **404** — as M-06 | re-expressed, as M-06 |
| **M-08** | C2 | `POST /api/auth/logout` | **404** — as M-03 | re-expressed, as M-03 |
| **M-09** | C2 | `GET /api/auth/session` | **404** — as M-03 | re-expressed, as M-03 |
| **M-10** | C2 | `GET /api/objects/...` | As M-05: bearer-only; garbage cookie → **401 `UNAUTHENTICATED`** | E-03 garbage half survives; the valid-cookie half is again vacuous (C2 never issues sessions) |
| **M-11** | C3 dev + complete opt-in | all five | **No host exists.** Startup fails closed before any listener or store side effect (`serve.rs:154-157`; E-01 evidence `complete_optin_under_dev_fails_closed`); therefore no HTTP behavior exists to specify and no route row applies | Neither E-02 nor E-03 applies — both presuppose a running host. The E-01 startup test is the entire evidence for this class and **survives unchanged**; P-11 re-runs it against the activated build |
| **M-12** | C4 complete | `GET /api/auth/login` | **Active.** Happy path: 302 to the discovered authorization endpoint + exactly one binding `Set-Cookie` (`N-01`, `X-01`). Out-of-allowlist `return` → 400 `INVALID_RETURN_URL` (`E-06`). Malformed/absent query → `E-11`. Runtime errors → the `E-` table mapping (`E-02`/`E-04`/`E-14` — infrastructure failures are 503 `LOGIN_UNAVAILABLE`) | E-02's "404 even with a complete runtime" assertion **flips** — this is the activation itself. The flip must be written as a positive, not deleted: real-listener 302 evidence becomes the replacement assertion |
| **M-13** | C4 | `GET /api/auth/callback` | **Active.** Happy path: 302 to the exact allowlisted return path + exactly one session `Set-Cookie` (`X-02`). All rejections per the `E-` mapping; zero `Set-Cookie` on every rejection (`X-03`) | flips, as M-12 |
| **M-14** | C4 | `POST /api/auth/logout` | **Active.** Cookie-authenticated mutation; CSRF + Origin enforced per M-19/P-07 before any revocation work. Success → matrix response shape per `X-04`; the revoked cookie's next use → 401. CSRF-less logout → 403 `CSRF_MISMATCH`. Unauthenticated (no valid session cookie) → **401 `UNAUTHENTICATED`** | new positive space; no prior test exists to flip. Storage-level revocation restart-survival evidence (E-04 store tests) is **reused, never re-implemented** — the HTTP layer only proves the wiring |
| **M-15** | C4 | `GET /api/auth/session` | **Active.** Valid session cookie → 200 + derived CSRF token + minimal session shape (`X-05`); absent/garbage/revoked/expired cookie → **401 `UNAUTHENTICATED`** | new positive space, as M-14 |
| **M-16** | C4 | `GET /api/objects/...` | **Cookie authentication live.** Valid session cookie → authenticated per P-05 (fresh compile, no cached positive authorization). Garbage/tampered/revoked/expired/unknown-key cookie → **401 `UNAUTHENTICATED`**. Bearer behavior unchanged. Bearer+cookie together → **403 `AUTH_AMBIGUOUS`** | E-03's two halves split: the garbage-cookie negative **survives unchanged** (it is the regression floor); the valid-cookie negative **flips** into the first positive cookie-authentication evidence. The pair together becomes the activation regression floor exactly as the scoping map's E-03 ceiling note prescribes |
| **M-17** | C4 | `GET /api/objects/...` (continued: enforcement detail) | The 401 outcomes of M-16 are the **only** cookie-negative statuses on read routes — no 403 leaks the difference between "no valid session" and "valid session, insufficient scope"; scope denial on reads stays the existing `NOT_FOUND`/fail-closed shape of the business API, unchanged by cookie auth | supports M-16; no independent test disposition |
| **M-18** | C4 | `POST /api/actions/{action}` | Cookie-authenticated mutation: full CSRF + Origin enforcement per M-19 in addition to M-16/M-17 authentication. A cookie-authenticated write missing valid proof → **403 `CSRF_MISMATCH`** even when the session itself is valid; the same request over bearer is unaffected (bearer carries no CSRF requirement) | new enforcement surface; no prior test exists |
| **M-19** | C4 | all cookie-authenticated mutations (logout, business actions) | Contract §6.4 invariant, restated as a matrix row so P-07 acceptance can cite one target: Origin must match the configured canonical origin AND exactly one valid `X-Of-Csrf` for the current session digest must be present — missing/wrong/reordered/duplicate proof fields → **403 `CSRF_MISMATCH`**; `x-of-impersonate` present on any cookie path → **400** rejection (forged-context extension) | new enforcement surface; P-07 acceptance cites this row |

**M-DEV note** (`--dev` with C1/C2-shaped config): startup succeeds with a dev
bearer verifier; the cookie surface is byte-identical to C1/C2 — 404 on all
four `/api/auth/*` routes, bearer-only business routes. No separate matrix
rows are needed because nothing distinguishes it at the HTTP layer from the
C1/C2 rows. This note exists so P-14 does not invent a fifth config class.

### 1.2 What the matrix deliberately does not say

- It does not assign 404-vs-410 or any redirect for `/api/auth/*` under C1/C2
  beyond "unregistered": the existing `error::not_found` fallback is the whole
  answer, and inventing a distinct auth-absence envelope would violate the
  fail-closed non-enumeration posture.
- It does not specify any behavior for cookie authentication on the MCP
  surface (`/mcp`). Contract §6.8 explicitly says the browser session cookie
  is not an MCP credential; the cookie path's scope is the REST surface, and
  any MCP interaction is a downstream phase's design problem, not this
  matrix's.

---

## 2. Binding-cookie production name

| Row | Decision | Rationale |
|---|---|---|
| **N-01** | **LOCK (owner): the production binding cookie name is `__Host-of_login`.** The composer constant `BINDING_COOKIE_NAME` is updated exactly once from the provisional `ofpre` to `__Host-of_login` in the deliberate P-04 contract edit; the composer's existing literal-name assertions exist precisely to force that edit to be deliberate. | Owner decision adopted from the independent Antigravity review. The matrix's original derivation — adopt the `__Host-` prefix, one naming convention for the credential-cookie pair — was correct in direction and survives as supporting analysis; the specific name comes from the owner. Supporting facts: (1) the composer **already enforces** the full `__Host-` attribute set — `Secure; HttpOnly; SameSite=Lax; Path=/`, no `Domain` (`push_attributes`, `console_login_response.rs:38-40`) — so the prefix is zero-cost browser-enforced integrity against cookie tossing and future misconfiguration; (2) the name shares the `of_` namespace with `__Host-of_session`, so a reviewer grepping `__Host-of` finds the complete credential-cookie surface in one pass; (3) the independent review's additional argument, which the matrix endorses: a purpose-revealing opaque name aids operators and cookie-stripping rules — security-through-obscurity names (the provisional `ofpre` was exactly that shape) were explicitly rejected by the owner; (4) the `__Host-` prefix requirements documented in the MDN Set-Cookie reference (cited in the boundary review) are exactly the attribute set already locked, so the prefix formalizes a guarantee the composer already pays for. |
| **N-02** | The prefix is load-bearing, not decorative: if any future change weakens the attribute set (drops `Secure`, adds `Domain`, narrows `Path`), the name **must** change too — browsers would otherwise reject the cookie silently, turning a config error into a login that never binds. The P-04 contract edit must carry this coupling note into the composer's doc comment, replacing the current "provisional" comment. | Derived from the `__Host-` prefix contract itself (MDN, cited in boundary review). |

Alternatives considered and rejected at matrix level, now superseded by the
owner lock: keep bare `ofpre` (loses the browser-enforced host-only guarantee
and is precisely the obscurity-shaped name the owner rejected); `ofpre` with a
different prefix scheme (`__Secure-` — weaker, permits `Domain` attributes the
contract forbids); the matrix's own derived candidate `__Host-ofpre` (correct
direction, but the owner chose the purpose-revealing `of_login` stem over the
opaque `ofpre` stem — recorded here so the P-04 edit does not treat the matrix
draft as a competing lock).

---

## 3. Error-status mapping: `ConsoleLoginError` → wire (3+1 split, owner-locked)

### 3.0 Governing constraints (the derivation inputs)

1. Owner decision (CONTEXT §2): the taxonomy is a **3+1 split** — `LOGIN_FAILED`
   (400), `LOGIN_DENIED` (403), `LOGIN_UNAVAILABLE` (503), plus the already
   contracted `INVALID_RETURN_URL` (400). These three codes are **new wire
   codes**: they do not exist in the contract §1.4 table, which lists only
   `INVALID_RETURN_URL` for this surface. The P-04 contract lock must add them
   to §1.4 in the same deliberate edit (flagged in §9 — this is a contract
   addition, and the matrix treats it as such rather than as a reinterpretation
   of existing codes).
2. Boundary doc: **redacted static envelopes** with `Cache-Control: no-store`;
   zero `Set-Cookie` on every error path; downstream failure never emits a
   session cookie.
3. Boundary doc: **never reveal error classification beyond what the status
   taxonomy itself carries**; do not invent a definite-vs-uncertain write
   distinction in public responses. Under the owner split the taxonomy itself
   carries three coarse classifications — everything finer is redacted into
   whichever coarse bucket owns the variant.
4. Contract §1.4: `INVALID_RETURN_URL` (400) stays as already contracted — the
   "+1" of the split.
5. The composer's static-body redaction idiom carries over per-code: each of
   the three codes has its own single static body shape, identical for every
   variant within the code — within a code, the wire is byte-indistinguishable.
   HTML/JSON content negotiation and operator-facing request IDs are
   implementation details for later slices (CONTEXT, verbatim) — not
   matrix-level locks, noted here once and no further.
6. Envelope-mechanics note (unchanged from the draft): `error.rs` responses do
   not carry `no-store` today; wiring the new codes into envelopes with the
   locked cache directive is P-02/P-08 implementation concern, not this
   matrix's.

### 3.1 The mapping table

"Reachable" annotates whether the variant can occur at runtime in each
position. Startup-fail-closed rows: variants that are unreachable at runtime
because startup eliminates their precondition — they appear here for
completeness because P-02's handler must still map them if defense-in-depth
ever produces one.

| Row | Variant / extraction case | Login-start reachable? | Callback reachable? | Wire status + code | Rationale |
|---|---|---|---|---|---|
| **E-01** | `InvalidConfiguration` | No — startup fails closed (§3.2) | No — same | **503 `LOGIN_UNAVAILABLE`**, if ever emitted defensively | Owner split: infrastructure/operator failure. Unreachable at runtime per the startup matrix; if defense-in-depth ever surfaces it (policy mismatch per-request in `complete()`, `console_login.rs:357-358`) it is a server-side fault, never client-actionable — 503 within the infrastructure bucket, indistinguishable from the other five |
| **E-02** | `DiscoveryUnavailable` | **Yes** (metadata fetch at `begin`) | **Yes** (re-fetch at `complete` post-consumption) | **503 `LOGIN_UNAVAILABLE`** | Owner split: infrastructure failure, same bucket both positions — distinguishing positions would leak which internal step failed, and the taxonomy carries no such distinction |
| **E-03** | `AuthorizationRejected` — callback position (IdP `error=` after state+binding pass) | n/a — see E-06/E-14 for the login-start positions | Reachable in the post-validation shape CONTEXT names; **no current `complete()` code path produces it** — see §9/F-01 | **403 `LOGIN_DENIED`** | Owner split: post-validation access refusal, user-actionable ("your IdP refused, ask your admin"). Reachable only after state+binding validation passes, so it cannot be probed — the oracle concern does not apply, which is exactly why it may carry meaning the rejection cluster cannot. Matrix verification note: the current runtime consumes the attempt and then fails downstream with `TokenExchangeFailed`/`VerificationFailed` for all IdP-side trouble — a distinct `error=`-passing path does not exist yet; E-03 locks the wire shape for when it does (P-02/P-03-era), it does not invent the runtime path |
| **E-04** | `PendingUnavailable` | **Yes** (capacity exhausted — `begin_at` non-`InvalidReturn` failure) | **Yes** (store/eviction race at consume) | Login start: **503 `LOGIN_UNAVAILABLE`** — owner split, infrastructure/internal-store state. Callback: **400 `LOGIN_FAILED`** — joins the indistinguishable rejection cluster | The variant is position-split by the owner taxonomy, and the position split is sound: at login start the pending store is server-internal state (capacity exhaustion is not caller-caused); at callback a missing/expired/unavailable record is wire-identical in threat terms to a wrong or replayed one — the caller cannot tell which, and the server must not tell them either |
| **E-05** | (reserved row — intentionally no content; keeps the draft's row numbering stable for any external reference) | — | — | — | — |
| **E-06** | `AuthorizationRejected` — login-start position, `InvalidReturn` sub-case | **Yes** — the dominant login-start error | n/a | **400 `INVALID_RETURN_URL`** — the contracted "+1", unchanged. Body carries the `INVALID_RETURN_URL` code (the SPA consumes it), `Cache-Control: no-store`, zero `Set-Cookie` | Contract-fixed. The only place redaction bends, because the contract itself carries the classification — the boundary doc's own exception wording |
| **E-07** | `CallbackRejected` | n/a | **Yes** — wrong browser, replayed state, mismatched binding, consumed attempt | **400 `LOGIN_FAILED`**, static redacted body | Owner split: the core of the rejection cluster. **The fixture's provisional `CallbackRejected → 403` mapping is superseded** — the owner moved the cluster to 400. The cluster's defining invariant: every member is byte-identical in status and body, so a probing attacker cannot distinguish wrong-binding, replayed-state, expired-attempt, or bad-token outcomes — no state/binding oracle |
| **E-08** | `CredentialUnavailable` | n/a | **Yes** (resolver returns `None` at consumption time) | **503 `LOGIN_UNAVAILABLE`** | Owner split: operator/deployment fault surfacing at request time. Redaction extends to the reference itself — the boundary doc's "keep credential references out of responses" means the body cannot even name the env var; the shared static body satisfies this by construction |
| **E-09** | `TokenExchangeFailed` | n/a | **Yes** | **503 `LOGIN_UNAVAILABLE`** | Owner split: infrastructure failure post-consumption. Never masquerades as a rejection — the fixture's anti-conflation reasoning survives the re-bucketing intact |
| **E-10** | `VerificationFailed` | n/a | **Yes** — includes validator-assembly failures (`console_login.rs:411-424`) | **400 `LOGIN_FAILED`** | Owner split, and the matrix's original 500 mapping is **corrected** — the independent review's oracle argument is right: if a forged/bad token yields 503 while a wrong binding yields 400, an attacker holding a captured or guessed state learns whether their binding guess passed the consumption gate — a state/binding oracle built from the status bit alone. Making VerificationFailed wire-identical to CallbackRejected and PendingUnavailable-at-callback closes it. The cost — a genuine IdP misconfiguration surfacing as "login failed" rather than "login unavailable" — is operator-diagnosable through server-side logs, which are outside the redaction boundary. **Accepted without disagreement** |
| **E-11** | Login-start malformed/absent query or missing `return` param | **Yes** — extraction layer, before the runtime is called | n/a | **400 `INVALID_REQUEST`-shaped — matrix note: carries no login-specific code**; static body, `no-store`, zero `Set-Cookie` | Unchanged from the draft and compatible with the owner split: a missing/undecodable parameter is not an out-of-allowlist path, so it must not carry `INVALID_RETURN_URL` (that code would lie to the SPA about which correction applies). Whether the extraction-level 400 carries a generic code or none is a wire-envelope detail for the P-02/P-04 lock; the matrix locks only status 400 + redacted body + the explicit non-use of `INVALID_RETURN_URL` |
| **E-12** | Callback malformed/missing `code`/`state` query params or missing binding cookie | n/a | **Yes** — extraction layer, before the runtime is called | **400 `LOGIN_FAILED`** — joins the rejection cluster, wire-identical to E-04-callback/E-07/E-10 | Owner split applied to the extraction layer; the matrix **agrees with this mapping and adds independent verification**: inside the runtime, `consume_at` already maps structurally malformed `state`/`cookie` hex to `ConsumeLoginError::Rejected` (`pending_login.rs:156-157` — `tokens::parse` failure is rejection, not unavailability) — i.e. the runtime itself treats malformed-as-rejected, so the extraction layer mapping malformed to `LOGIN_FAILED` is not a policy stretch but the same semantics one layer up. Malformed and wrong must cost the attacker identical information; here they do, at both layers |
| **E-13** | `SessionIssuanceFailed` | n/a | **Yes** — terminal downstream step | **503 `LOGIN_UNAVAILABLE`** | Owner split, and the boundary doc's explicit constraint case preserved: one infrastructure code means the response never implies a write did or did not happen — the definite-vs-uncertain write distinction stays un-invented exactly as the boundary doc requires. Never a session cookie; never any implication about row state |
| **E-14** | `AuthorizationRejected` — login-start position, non-`InvalidReturn` causes (token-transport bind failure against discovered metadata) | **Yes** — rare; server-side trust mismatch | n/a | **503 `LOGIN_UNAVAILABLE`** | Owner split applied where the draft had generic-500: a trust/transport mismatch with the provider's metadata is an infrastructure/operator condition, not client input — the only client-caused input at login start is the `return` path (E-06), everything else is server state |

### 3.2 Why `InvalidConfiguration` is unreachable at runtime (supporting note)

The startup chain eliminates every runtime path to it: malformed supplied
settings fail before side effects (E-01 startup evidence); a complete opt-in
without encrypt-capable keys fails closed; the per-request policy-equality
check in `complete()` (`console_login.rs:357-358`) can only fire if the
host's store were miswired — a build-time/integration defect, not an operator
config state. E-01 exists as a defensive row so P-02 never has to invent a
mapping under pressure.

### 3.3 Summary invariant

Exactly three statuses ever appear on the login/callback error surface:
**400** (`LOGIN_FAILED` — the indistinguishable rejection cluster:
PendingUnavailable-at-callback, CallbackRejected, VerificationFailed, and
extraction-level malformed callback input, all byte-identical; plus the
extraction-level malformed login start; plus the contracted `INVALID_RETURN_URL`
classification), **403** (`LOGIN_DENIED` — post-validation refusal only,
reachable solely after state+binding pass, so unprobable), **503**
(`LOGIN_UNAVAILABLE` — every infrastructure/operator failure,
indistinguishable within the bucket). The taxonomy's total information
bandwidth to an unauthenticated network observer is: "the flow rejected you"
(no finer detail), "your IdP refused you" (only after you proved possession of
a valid flow), "the server cannot log you in right now" — and nothing else.
P-04's contract lock cites E-01..E-14 as the complete mapping; any fourth
status appearing in implementation is a contract violation by construction.

---

## 4. The `of_user` disabled-state question

### 4.0 The gap, restated precisely

Contract §6.3: "Local user-disabled state is a persisted per-request check —
**[NEW]** if no disabled flag exists on `of_user`." Verified in code: `of_user`
stores only identifier, issuer, subject and login times
(`scope_store.rs:483-485` — "never a group, a claim or a permission"); no
disabled flag exists; `record_login` is the only writer; no management
surface sets any such flag (the access-management UI is Phase 14+). ADR 0033
decision 9 requires every authorization decision to load "the current session
and **principal enabled state**" from authoritative state — a requirement
written against a flag that does not yet exist.

### 4.1 Options

| Row | Option | Assessment |
|---|---|---|
| **D-OPT-A** | Ship P-05 without the check; document the gap | Rejected as stated: it silently reinterprets ADR 0033 decision 9 (which lists enabled state among the per-request authoritative loads) rather than adjudicating the reinterpretation. "Document the gap" is necessary but not sufficient — see D-01's interim semantics for what the documentation must say. |
| **D-OPT-B** | Add the storage flag + per-request check **now**, with no management surface to set it | Cost: one additive column on `of_user` (the project's existing `ALTER TABLE ADD COLUMN` repair idiom), one read in the P-05 authorization composition, one writer path that initially has exactly one producer (the future Phase-14 surface) and one test producer (direct storage writes). Benefit: the per-request check — the security-critical half — exists and is real from day one; ADR 0033 decision 9 is satisfied without reinterpretation; when Phase 14 lands the management surface, the check is already wired and only the writer changes. The flag being unsettable-through-UI in the interim is not a defect: nothing can set it, nothing needs to unset it, and the default (enabled) is correct for every existing row. Risk: schema surface for a feature whose only writer is a phase away — mitigated by the column being additive, defaulted, and read-only- exercised until Phase 14. |
| **D-OPT-C** | Defer to a later phase with an explicit interim-semantics statement | The honest version of OPT-A: defer the storage change entirely, and have the matrix/contract state what the interim semantics **are** (not merely that a gap exists). Cheaper now; but it means P-05 ships an authorization composition that structurally cannot satisfy decision 9's enabled-state load, and retro-fitting the check later touches the same P-05 composition code a second time — the composition is the expensive part, the column is trivial. |

### 4.2 The owner lock

| Row | Decision | Rationale |
|---|---|---|
| **D-01** | **LOCK (owner): Option B — implement now, as an activation-scope item, not a deferral.** Per CONTEXT §3: (1) an additive nullable `disabled_at` timestamp column on `of_user` (NULL = active; the timestamp shape matches the project's `revoked_at`/`created_at` idiom); (2) enforcement at **login issuance** — a disabled principal completing the OIDC flow is refused at session creation: no session row issued, wire response **403 `LOGIN_DENIED`** (it is precisely the owner-defined post-validation access refusal — identity verified, access refused — and it cannot be probed because reaching it requires completing a legitimate flow); (3) enforcement **per session-authenticated request** — non-null `disabled_at` → **401 `UNAUTHENTICATED`** plus revocation of the session row presented (fail closed to reauthentication per contract §6.3 "rejected immediately"; the row-revocation detail is owner-locked, with a storage consequence flagged in D-04); (4) enforcement **per bearer-authenticated request if bearers map to users** → **401 `UNAUTHENTICATED`** (see D-03 — the conditional matters); (5) no API/CLI/UI writes the flag in this phase — writers are future Phase-14 management actions and test fixtures, plus the documented break-glass path in D-02. | Owner decision; the matrix's original recommendation of the same option noted the cost asymmetry (composition wiring is expensive and built once; the column is trivial and additive) which the owner's "implement now" ratifies. |
| **D-02** | **Interim-semantics statement** (required, written so the contract can cite it verbatim): "Until the Phase-14 access-management surface lands, the disabled check is live across all three enforcement points but actuated only through the operator break-glass path: direct SQL writes setting `disabled_at`, documented as an ops procedure with no product commitment. Operators needing emergency access termination can alternatively use deployment session-epoch advance or key retirement per ADR 0033 §12 — neither path is a management surface, and the interim semantics are exactly this: the enforcement is real, the actuation is ops-manual." | Owner-locked break-glass documentation requirement incorporated; the statement exists so no implementer infers a UI or API that does not exist. |
| **D-03** | Bearer-side enforcement is owner-locked **conditionally** — "if bearers map to users". Matrix verification of that condition, so P-05 does not treat the conditional as resolved: today **no production path maps a bearer principal to an `of_user` row** — `record_login` has zero production callers (its only callers are storage-level tests, `scope_store.rs:736` and `tests/scope_store.rs`); bearer authentication verifies the JWT and compiles scope without ever touching `of_user`. Two derivable readings: (a) if login issuance (D-01 point 2) calls `record_login` — which the cookie path needs anyway for login-time bookkeeping — then bearer principals *structurally* map to users whenever they share `principal_id`, and the per-bearer-request check activates as a new store read on a path that today has none; (b) if bearer identity never enters `of_user` at all, the conditional is false and no check exists. **The owner lock does not resolve this wiring question** — it states the enforcement target, and which reading holds is a P-05 implementation design point the matrix records rather than invents. What the matrix does lock: whichever reading is chosen, the bearer check — if present — is a **new per-request store read**, not an extension of an existing one; P-05's acceptance must state the choice explicitly. | Matrix verification flagged against the CONTEXT's implicit assumption; implementing the decision requires surfacing the assumption, not papering over it. |
| **D-04** | Storage consequence of the D-01 session-row revocation detail: a revocation is terminal for exactly the row presented, and the store's guarded-revocation primitive operates per session digest/cookie — **it does not cascade across a principal's other sessions**. If product intent is "disable terminates all of the principal's sessions", that is a cascade the per-request check simulates piecemeal (each session dies on its next use) rather than atomically. The matrix locks the piecemeal semantics as the activation-scope floor — every session of a disabled principal is dead-on-next-use, which satisfies contract §6.3's "effective immediately" at the granularity of requests — and records atomic cascade as an explicit non-goal for activation, available to Phase 14's management surface as a design option. Feasibility note: `of_browser_session.principal_id` exists in both backends' DDL (migrations `0007_browser_sessions.sql`), so a future principal-scoped delete/revoke is technically unblocked. | Derived from the store's documented primitives; flags the semantic gap in the owner phrasing without letting it grow into an undocumented cascade feature. |

The options table (§4.1) is retained above unchanged as the record of what was
adjudicated; the owner foreclosed the choice itself, not the analysis.

---

## 5. Cross-cutting response-shape rows

| Row | Statement | Cited by |
|---|---|---|
| **X-01** | Login-start success shape: 302, `Location` = the discovered authorization endpoint URL, `Cache-Control: no-store`, exactly one `Set-Cookie` for `__Host-of_login` with the host-only attribute set and `Max-Age` exactly equal to the configured pending TTL read from the enforcing flow — never an independently supplied value. Zero other `Set-Cookie` headers. | P-03 |
| **X-02** | Callback-success shape: 302, `Location` = the exact allowlisted return path as stored in the consumed attempt, `Cache-Control: no-store`, exactly one `Set-Cookie` for `__Host-of_session` with the host-only attribute set and **no** `Max-Age`/`Expires` (session cookie — browser-session-scoped, server-side expiry is authoritative). Zero binding-cookie writes of any kind (decision A). | P-03 |
| **X-03** | Every error response on the cookie surface — extraction rejection, runtime rejection, downstream failure — carries zero `Set-Cookie` headers of any name, `Cache-Control: no-store`, and the redacted static body. No error path mutates browser cookies, ever (decision A applies to failure exactly as to success). | P-03, P-04 |
| **X-04** | Logout response shape: the boundary doc and contract do not fix a logout success status. Derivation: logout is a CSRF-protected POST mutation consumed by the SPA's own client code, not a browser navigation — a JSON-ish 200/204 family response is the natural shape, and since the composer's redacted-static idiom already exists, **204 No Content** with `Cache-Control: no-store` and zero `Set-Cookie` is the locked shape. The session cookie is deliberately **not** cleared: decision A's logic generalizes — a cookie write of any kind is a mutation surface, and the revocation is server-side terminal regardless of what the browser retains; a retained-but-revoked cookie's next use is 401, which M-14 already covers. Repeated logout (already-revoked or unknown cookie) → **401 `UNAUTHENTICATED`**, because a logout request without a currently valid session is simply an unauthenticated request — no special benign-success carve-out, which would leak valid-vs-invalid session state to anyone who can submit requests with a stolen-or-found cookie value. | P-07, P-10 |
| **X-05** | `GET /api/auth/session` success shape: 200, `Cache-Control: no-store`, body carrying the derived CSRF token for the current session digest plus the minimal session shape — locked minimally as `{ csrfToken, expiresAt, idleExpiresAt }` with timestamps as decimal-string unix seconds (contract invariant 5). **Marked DECISION-NEEDED-adjacent but derived**: the contract fixes the token delivery but not the surrounding fields; the two expiry timestamps are the minimum the SPA needs to implement reauthentication prompts, and anything richer (principal display name, groups) is Phase-14 product surface, not this matrix's to invent. If the console SPA design later needs more fields, that is an additive contract extension decided there — this row locks only the floor. | P-09 |
| **X-06** | The `__Host-of_login` binding cookie is never written by any response other than login-start — not refreshed, not cleared, not overwritten, including callback success, callback failure, logout, and session introspection (decision A restated as a citable invariant). Its removal from the browser is exclusively TTL expiry (`Max-Age` = pending TTL) or a newer login start's replacement write. | P-03, P-04 |

---

## 6. Lifecycle activation scope (owner-added)

| Row | Decision | Rationale |
|---|---|---|
| **L-01** | **LOCK (owner): expired-session purge scheduling is in activation scope.** Shape per CONTEXT §4: an in-process periodic task — interval ~1h with jitter, plus one post-boot run — issuing bounded batched deletes against expired `of_browser_session` rows through the existing `purge_expired` primitive; logging is counts-only (rows examined/deleted per run — never cookie material, principal identifiers beyond what audit already permits, or snapshot content). **Correctness never depends on it**: read-time eligibility enforcement (revocation/expiry/idle/identity-deadline at restore) is already evidenced (scoping map E-04); purge is retention hygiene only, and no row's authentication outcome may ever depend on whether a purge run has happened. | Owner rationale, endorsed: encrypted identity snapshots must not be retained past their purpose, and activation is when rows start accumulating — ADR 0034 already separates expiry from encrypted-copy retention, and this is the retention half being given its mechanism. Scope note: this **expands the activation scope beyond the scoping map's assessment** — 261130-gxf §5 treats purge scheduling as outside the activation gate proper ("retention-hygiene rather than authentication correctness") and recommends conscious placement. The owner has now placed it: inside activation. The scoping map's analysis is not contradicted — correctness still never depends on purge — but its placement recommendation is superseded. P-item assignment is not this matrix's to make; the scoping map's owner (or a follow-up scoping revision) must give purge a P-home, since P-14's validation matrix will otherwise execute against an expanded scope it does not know. |
| **L-02** | **Evidence note (matrix verification, owner-relayed independent-review flag resolved): the in-memory pending-login store already bounds unauthenticated memory exhaustion.** Verified against `pending_login.rs`: capacity is enforced at construction to **1–4096** records (`policy::validate` via `PendingLoginFlow::new`, lines 51-62), each record is a fixed-shape entry keyed by a 32-byte digest carrying fixed-size secrets and two `Instant`s — so worst-case retention is a small constant multiple of 4096 entries regardless of unauthenticated login-start volume; and records retain per-record **expiry** with opportunistic pruning on every `begin_at` (`records.retain`, line 103) plus removal of expired records at consume. There is no allocation vector in the login-start path beyond the bounded record map itself. | The independent review raised unauthenticated memory-exhaustion as a concern; the owner asked the matrix to state the existing cover. Verified rather than relayed: both mechanisms the store needs (hard capacity cap, TTL-driven pruning) are present in code today. Residual note for completeness, not a gap: expiry controls eligibility, not exact-time erasure (module docs) — a full-capacity store of unexpired records rejects new begins with `BeginLoginError::Capacity`, which E-04 already maps to 503 `LOGIN_UNAVAILABLE`; that is the designed degradation shape, not a vulnerability. |

---

## 7. DECISION-NEEDED rows

**None.** Every question the scoping map flagged as open was either derivable
from existing constraints or has since been owner-locked in CONTEXT:

- The binding-cookie name: owner-locked `__Host-of_login` (N-01), with the
  matrix's prefix derivation surviving as supporting analysis.
- The error mapping: owner-locked 3+1 split (E-01..E-14); the matrix's one
  verification contribution was confirming — against `pending_login.rs` — that
  malformed-input semantics already align with the rejection cluster (E-12).
- The disabled-state question: owner-locked implement-now (D-01); the matrix's
  remaining contribution is verification of the bearer-mapping conditional
  (D-03) and the cascade semantics (D-04).
- Purge scheduling: owner-placed into activation scope (L-01), superseding the
  scoping map's placement recommendation.

The items that are genuinely someone else's decision — but **not** open
questions for this matrix — are recorded as scope notes: the bearer↔`of_user`
wiring reading (D-03, a P-05 implementation design point within the owner
lock), richer session-introspection fields beyond the X-05 floor (the console
SPA design's additive call), and the P-item home for L-01 (scoping-map
revision territory).

---

## 8. Citation index for downstream consumers

- **P-03 acceptance** cites: M-01..M-13 (route registration matrix), N-01,
  E-01..E-14, X-01, X-02, X-03, X-06.
- **P-04 acceptance** cites: N-01, N-02, E-01..E-14 (the contract lock content).
- **P-05 acceptance** cites: M-16, M-17, D-01, D-02, D-03, D-04.
- **P-07 acceptance** cites: M-18, M-19, X-04.
- **P-09/P-10 acceptance** cite: M-14, M-15, X-04, X-05.
- **P-14 acceptance** cites: the complete M matrix as the validation matrix's
  row skeleton, plus the regression-floor dispositions in each row's last
  column.
- **Activation-scope additions pending P-item assignment** cite: L-01 (purge
  scheduling), L-02 (pending-store bound evidence).

## 9. Flags — divergences between CONTEXT phrasing and verified constraints

Per the coordinator's instruction, points where owner-decision phrasing
conflicts with or extends beyond existing contract/boundary constraints are
flagged here rather than silently complied with. None of these is a refusal —
the matrix implements the owner decisions in all four cases — but each needs
either a deliberate contract edit or an implementation-time adjudication, and
burying any of them in the row tables would hide a contract mutation inside a
specification document.

| Flag | Divergence | Disposition |
|---|---|---|
| **F-01** | `LOGIN_DENIED` has no producing code path today. CONTEXT describes it as covering "IdP `error=` after state+binding pass" — but the current runtime has no branch that surfaces an IdP error parameter as a distinct outcome: `complete()` consumes the attempt and then fails all IdP-side trouble as `TokenExchangeFailed`/`VerificationFailed`. E-03 locks the wire shape for a path P-02/P-03 must still build. This is an expansion of runtime behavior, not a pure mapping of existing behavior — fine as a contract-level lock, but P-03's acceptance must know it is building toward E-03, not merely exposing it. | Implement + flag. P-02/P-03 implementers must treat E-03 as a requirement on the handler design (surface IdP `error=` callbacks through the post-validation path), not as a description of current runtime behavior. |
| **F-02** | `LOGIN_FAILED`/`LOGIN_DENIED`/`LOGIN_UNAVAILABLE` are new wire codes absent from contract §1.4, which enumerates only `INVALID_RETURN_URL` for this surface. Contract invariant 4 keeps the `ErrorEnvelope` shape unchanged, and nothing in the contract contradicts the new codes — but §1.4 is a taxonomy table the phase treats as authoritative, and adding three codes to it is a deliberate contract edit, not a silent extension. | Implement + flag. The P-04 contract lock must add the three codes to §1.4 in the same deliberate edit that renames the binding cookie — exactly the kind of one-time deliberate change the composer's literal assertions exist to force. |
| **F-03** | Bearer-side disabled enforcement (CONTEXT: "per bearer-authenticated request if bearers map to users → 401") implicitly assumes bearer principals map to `of_user` rows. Verified: they do not today — no production caller of `record_login` exists anywhere; bearer auth never touches the user table. Activating the check means a new per-request store read on the bearer path, which trades exactly what D-03's original scope note warned about (revocation latency vs a store read on a path designed to need none). The owner's conditional phrasing covers this, but only if the conditional is honestly evaluated rather than assumed true. | Implement + flag. D-03 records the two readings and locks the requirement that P-05 state its choice explicitly. Not a conflict requiring owner re-decision — the conditional phrasing already delegates it — but it must not be silently resolved by whoever implements P-05 first. |
| **F-04** | Purge scheduling expands activation scope beyond the scoping map's explicit assessment ("outside the activation gate proper … recommends the owner consciously place it"). The owner has now placed it inside — which is the scoping map working as intended — but P-14's dependency graph and the activation validation matrix predate the expansion, and no P-item currently owns purge. | Implement + flag. L-01 records the supersession; the scoping map needs a revision assigning purge a P-home before P-13/P-14 execute, or the validation matrix will be green against a scope smaller than the owner's. |

## 10. Non-goals of this specification task

- No implementation plan for any P-item; no route registration, handler, or
  extractor design beyond what the matrix rows state.
- No code edits, no test runs, no commits — read-only inspection throughout.
- No re-adjudication of decision A, the session-cookie name, redirect
  statuses, or the host-only attribute set — all already locked and merely
  restated here as citable rows.
- No resolution of the flagged non-matrix decisions (P-12 runbook inclusion,
  cleanup-scheduling placement) — the scoping map owns those.
- No implementation-detail locks beneath matrix level: HTML/JSON content
  negotiation and operator-facing request IDs are later-slice concerns per
  CONTEXT, referenced in §3.0 constraint 5 and nowhere else.
- No assignment of purge scheduling to a P-item — L-01 locks scope and shape;
  the scoping-map revision owns placement.
