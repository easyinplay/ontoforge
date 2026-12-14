# 261130-il7: Phase 13 P-04 — Response-Contract Lock

Status: executor-ready implementation plan — no edits made during planning; the
executor performs RED → GREEN → REFACTOR in the order specified below. Existing
worktree required. Branch context `gsd/phase-13-admin-console-contract` already
carries uncommitted Phase-13 groundwork; this task stays strictly additive inside
that scope and produces no commit of its own (final commit/PR remains the
milestone owner's decision, as with every preceding quick task in this chain).

Scope is exactly the P-04 boundary the matrix locks (`261130-hmp` PLAN §8, P-04
acceptance cites N-01, N-02, E-01..E-14 as the contract lock content) — nothing
else moves:

1. **Binding-cookie production rename** — composer constant `ofpre` →
   `__Host-of_login` per **N-01 LOCK (owner)**, exactly once, in the composer's
   fixed constant; the N-02 coupling note replaces the "provisional" doc comment.
2. **Contract §1.4 addition** — three new wire codes `LOGIN_FAILED` /
   `LOGIN_DENIED` / `LOGIN_UNAVAILABLE` enter the §1.4 taxonomy table as a
   deliberate contract edit per **F-02**.
3. **Silent-drift audit** — confirmation (not modification) that the session
   cookie name, redirect statuses and host-only attribute set remain untouched.

## Inputs read before authoring this plan (verbatim line citations)

- `.planning/quick/261130-hmp-phase-13-p00-target-state-matrix-lock/PLAN.md` —
  the locked matrix. Rows cited below exactly as written: **N-01**, **N-02**,
  **E-01..E-14** (§3.1 mapping table), **F-01**, **F-02** (§9 flags), **X-01**,
  **X-02**, **X-03**, **X-06**.
- `.planning/quick/261130-hmp-phase-13-p00-target-state-matrix-lock/261130-hmp-CONTEXT.md`
  — owner binding decisions (§1 binding cookie `__Host-of_login`; §2 3+1
  taxonomy; HTML/JSON content negotiation and request IDs deferred to later
  slices, verbatim).
- `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` §1.4
  (`INVALID_RETURN_URL` row exists; the three new codes do not), §6.2
  (lines 534–554 — verified: names **only** `__Host-of_session`; neither the
  provisional `ofpre` nor any binding-cookie production name appears anywhere in
  the contract, so the rename requires no §6.2 text edit — see divergence
  report at the end).
- `crates/ontoforge-server/src/console_login_response.rs` — composer constants
  (line 29 `pub const BINDING_COOKIE_NAME: &str = "ofpre"`; lines 21–28 the
  "Provisional"/"Not a production contract" doc comment N-02 must replace;
  lines 66–81 `login_start_response` body — the only call site of
  `BINDING_COOKIE_NAME` inside the composer).
- `crates/ontoforge-server/src/console_login_response/tests.rs` — literal-name
  assertions at lines 156–159 (`assert_eq!(BINDING_COOKIE_NAME, "ofpre",
  "provisional binding cookie name is fixed as ofpre")`) and 160–164
  (`cookies[0].starts_with("ofpre=")`), plus the doc-bearing line 153–155.
- `crates/ontoforge-server/tests/console_login_http_composition.rs` — fixture
  doc comment lines 51–55; `PRE_LOGIN_COOKIE`/`SESSION_COOKIE` aliases lines
  56–57; literal-name wire assertion lines 642–647 (`assert_eq!(PRE_LOGIN_COOKIE,
  "ofpre", "provisional binding literal")`); error mapping arm lines 317–328
  (`CallbackRejected → FORBIDDEN, _ → INTERNAL_SERVER_ERROR`) with its
  conflation comment lines 320–323; status assertions on wrong-browser/replay/
  downstream steps.
- `crates/ontoforge-server/tests/data/console_login_http_composition.py` —
  Python driver connection-count expectations (lines 210–212) — unaffected by
  this slice but run as a gate.
- `.planning/quick/261130-gxf-phase-13-scope-production-activation-gat/PLAN.md`
  lines 162–180 — the P-04 scoping statement this plan operationalizes.
- `.planning/quick/261127-wic-phase-13-console-login-response-contract/PLAN.md`
  + `SUMMARY.md` — the composer's provenance, the deliberate-decision forcing
  function of the literal assertions, and the gate pattern this slice reuses.

## Decision the plan must state explicitly: does the fixture map `LOGIN_DENIED` now?

**Decision: NO — the fixture does not gain a `LOGIN_DENIED` arm in this slice.**
Justification, grounded in matrix rows rather than preference:

- **F-01** is verbatim: "`LOGIN_DENIED` has no producing code path today. …
  E-03 locks the wire shape for when it does (P-02/P-03-era), it does not
  invent the runtime path." The matrix itself assigns construction of the
  producing path to P-02/P-03. P-04's boundary (gxf lines 162–180) is the
  contract lock only.
- The fixture adapter is a **test-only consumer of `ConsoleLoginError`'s closed
  enum**. Since no variant today maps to `LOGIN_DENIED` semantics
  (`AuthorizationRejected` in the login-start `InvalidReturn` sub-case is
  `INVALID_RETURN_URL`-shaped per E-06 — itself not yet implemented in the
  fixture either; see below — and the non-`InvalidReturn` login-start causes
  land in 503 per E-14), an arm mapping a variant to 403 `LOGIN_DENIED` would
  be dead code — unreachable, untestable, and therefore a silent-drift surface
  of exactly the kind the literal-name assertions exist to prevent.
- The matrix's byte-indistinguishability invariant (§3.3) binds at the wire
  level, not the enum level. The fixture's job post-lock is to assert the
  locked **status** for each reachable variant today: 400 cluster for
  `CallbackRejected` (E-07) and `PendingUnavailable` at callback (E-04
  callback half); 503 for `TokenExchangeFailed`/`VerificationFailed`/
  `SessionIssuanceFailed`/`CredentialUnavailable`/`DiscoveryUnavailable`/
  `InvalidConfiguration` (E-01/E-02/E-08/E-09/E-10/E-13). When P-02/P-03 add
  the post-validation IdP-error branch (F-01), that slice's own TDD adds the
  `LOGIN_DENIED` arm with a producing path to test against — the natural home
  for it.

One nuance the executor must implement, not reinterpret: **E-06 is not in this
slice's scope either.** The fixture's `begin()` error arm today collapses all
login-start errors to 400 (line 280: `Err(_) =>
rejection_response(StatusCode::BAD_REQUEST)`). E-06/E-11 distinguish
`INVALID_RETURN_URL`-shaped extraction failures from login-start infrastructure
503s (E-02/E-14) — but that distinction is itself part of the producing handler
design (extraction layer lives in the adapter, `AuthorizationRejected` in the
runtime). P-04 locks the contract table; it does not retrofit the extraction
layer's malformed/allowlist separation, which has no producing type-level hook
in the composer today. The fixture keeps its coarse login-start mapping but the
assertions it must satisfy now are only the callback-path statuses the E-table
locks — see Task 2.

## TDD ordering (mandatory — the rename is one line, so RED is the assertion suite)

The composer's literal-name assertions exist precisely to make this edit
deliberate (`261127-wic` SUMMARY). The executor must honor that mechanism in
strict order:

### Step RED-1 — update the fixture/composer literal assertions to the production name first

Before touching the constant, edit:

- `crates/ontoforge-server/src/console_login_response/tests.rs` lines 156–164:
  change the literal inside `assert_eq!(BINDING_COOKIE_NAME, ...)` and
  `cookies[0].starts_with(...)` from `"ofpre"` to `"__Host-of_login"`, and update
  the message strings and the leading doc comment (lines 153–155) from
  "provisional binding cookie name is fixed as ofpre" to reflect the production
  lock (`N-01`). The assertion now **fails** because the constant still says
  `"ofpre"`.
- `crates/ontoforge-server/tests/console_login_http_composition.rs` lines
  642–647: change `assert_eq!(PRE_LOGIN_COOKIE, "ofpre", "provisional binding
  literal")` to assert `"__Host-of_login"`; update the doc comment lines 51–55
  and the inline comment. This assertion now **fails**.
- Same file: update the three status assertions that the locked E-table changes.
  Today's assertions: wrong-browser 403 (lines 675 area), replay 403 (line 801),
  second-attempt rejection 403 (line 831), downstream failure 500 (lines
  920–924). Per the locked E-table:
  - Wrong-browser / wrong-binding / malformed-binding / replayed-attempt are all
    `CallbackRejected` → **400** per **E-07** (the rejection cluster).
  - Downstream nonce-mismatch verification failure is `VerificationFailed` →
    **400** per **E-10** (joins the rejection cluster — the oracle-closing
    correction the independent review argued for and the matrix accepted
    without disagreement).
  Update these assertions to expect `StatusCode::BAD_REQUEST` in all four
  places. They now **fail** because the adapter still maps `CallbackRejected` →
  403 and everything else → 500.
- Run the scoped unit suite and capture the failure output as RED evidence:
  `cargo test -p ontoforge-server console_login_response --offline` must fail
  on the literal-name assertion; `cargo test -p ontoforge-server --test
  console_login_http_composition --no-run` must compile (the fixture test
  itself is `#[ignore]`-gated manual; its failure evidence comes from the
  Python driver run in GREEN).

### Step GREEN-1 — the one-line constant rename + doc comment replacement

Now edit `crates/ontoforge-server/src/console_login_response.rs`:

- Line 29: `pub const BINDING_COOKIE_NAME: &str = "ofpre"` →
  `pub const BINDING_COOKIE_NAME: &str = "__Host-of_login"` — **exactly one
  edit, exactly once** (N-01's "the composer constant is updated exactly once"
  is satisfied by this being the only write the rename ever receives).
- Lines 21–28 doc comment: replace the "Provisional browser-binding cookie
  name… Not a production contract…" text with the **N-02 coupling note**.
  Suggested replacement (executor may adjust wording but must preserve the
  coupling semantics verbatim-in-effect):

  > Browser-binding cookie name, fixed inside the composer.
  >
  > **Production contract — locked per matrix N-01.** The `__Host-` prefix is
  > load-bearing, not decorative: browsers reject a `__Host-`-named cookie
  > silently if the attribute set ever weakens (drops `Secure`, adds `Domain`,
  > narrows `Path` from `/`). If any future change weakens that set, this name
  > **must** change too — otherwise a configuration error becomes a login that
  > never binds. Tests assert the literal name so any rename remains a
  > deliberate contract change, never silent drift.

- Line 66–70 `login_start_response` doc comment: remove the word "provisional"
  from "under the fixed provisional [`BINDING_COOKIE_NAME`]" — the name is no
  longer provisional. (Executor: this is the only other place in the composer
  the "provisional" framing survives; grep confirms.)
- Line 96–101 `rejection_response` doc comment: the phrase "caller-supplied
  provisional status" is now stale in exactly the same way — the status is
  still caller-supplied, but after this slice it is no longer "provisional"
  where the caller is the fixture adapter implementing the locked E-table.
  Reword to "caller-supplied status"; keep the rest of the contract (static
  body, no-store, zero Set-Cookie) unchanged. This is a comment-only edit.

GREEN verification for this step: `cargo test -p ontoforge-server
console_login_response --offline` passes — literal-name assertion green,
binding-cookie shape assertions green (the attribute set is unchanged, so
`Secure`/`HttpOnly`/`SameSite=Lax`/`Path=/`/`Max-Age`/no-`Domain` all still
hold), decision-A overlap test green.

### Step GREEN-2 — fixture adapter error mapping aligned to the locked E-table

Edit `crates/ontoforge-server/tests/console_login_http_composition.rs`:

- Lines 317–328 callback error arm. Replace the provisional two-arm mapping
  with the locked E-table mapping. Today:
  ```rust
  let status = match error {
      ConsoleLoginError::CallbackRejected => StatusCode::FORBIDDEN,
      _ => StatusCode::INTERNAL_SERVER_ERROR,
  };
  ```
  Locked target (each arm citing its E-row in a comment so future drift is
  greppable):
  ```rust
  let status = match error {
      // E-07: core rejection cluster member — wrong browser, replay,
      // mismatched binding, consumed attempt. Byte-indistinguishable
      // within the cluster per matrix §3.3.
      ConsoleLoginError::CallbackRejected => StatusCode::BAD_REQUEST,
      // E-04 callback half: missing/expired/unavailable pending record is
      // wire-identical in threat terms to a wrong or replayed one.
      ConsoleLoginError::PendingUnavailable => StatusCode::BAD_REQUEST,
      // E-10: verification failure joins the cluster — distinct 503 here
      // would be a state/binding oracle from the status bit alone.
      ConsoleLoginError::VerificationFailed => StatusCode::BAD_REQUEST,
      // E-01/E-02/E-08/E-09/E-13: every infrastructure/operator failure —
      // one 503 bucket, indistinguishable within it, never masquerading
      // as a rejection.
      _ => StatusCode::SERVICE_UNAVAILABLE,
  };
  ```
  Note: the wildcard arm intentionally covers `InvalidConfiguration`,
  `DiscoveryUnavailable`, `CredentialUnavailable`, `TokenExchangeFailed`,
  `SessionIssuanceFailed`, and `AuthorizationRejected` in one bucket. Listing
  them explicitly is rejected: `AuthorizationRejected` in the callback position
  has no producing path today (F-01/E-03) and enumerating it here would imply
  the fixture maps it — it does not; if it ever surfaces post-P-03 it lands in
  `LOGIN_DENIED` territory and that slice revisits this arm. The wildcard keeps
  the conservative invariant today (anything unrecognized = infrastructure
  failure, never a rejection leak).
- Update the conflation comment lines 320–323 — it describes the old 403/500
  split. Replace with a comment stating the mapping implements matrix rows
  E-04/E-07/E-10 (rejection cluster) and E-01/E-02/E-08/E-09/E-13
  (infrastructure bucket) as locked in `261130-hmp` §3.1.
- Line 30 `use jsonwebtoken`… no change needed — imports already include
  `StatusCode`; verify `SERVICE_UNAVAILABLE` is reachable through the existing
  `axum::http::StatusCode` import (it is — same type, different variant).

GREEN verification for this step: build the fixture
(`cargo test -p ontoforge-server --test console_login_http_composition --no-run
--offline`) and then run the Python driver end-to-end:

```
python crates/ontoforge-server/tests/data/console_login_http_composition.py
```

must exit 0 with the exact connection counts `discovery [1,1,1] token [3,3,3]
jwks [1,1,1] authorize [0,0,0]` and the test's internal println evidence line.
All status assertions (now expecting 400 where they expected 403/500) pass.

### Step CONTRACT — §1.4 edit (document-level, after code GREEN so the edit lands on verified behavior)

Edit `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` §1.4.
Insert exactly three rows into the error-taxonomy table, in the position that
keeps the table's existing status-grouped ordering readable — immediately
after the existing `400 | INVALID_RETURN_URL` row (line 184) and before the
`403 | BOOTSTRAP_ONLY` row (line 185). Exact rows to insert:

```
| 400 | `LOGIN_FAILED` | Console-login rejection cluster — callback/state/binding rejection, consumed or expired pending record, verification failure, malformed callback input; byte-indistinguishable within the cluster so no state/binding oracle exists (§6.2, matrix E-04/E-07/E-10/E-12). |
| 403 | `LOGIN_DENIED` | Post-validation access refusal — identity verified, access refused (IdP `error=` after state+binding pass, disabled principal at login issuance). Reachable only after a legitimate flow, so unprobable (matrix E-03, D-01). |
| 503 | `LOGIN_UNAVAILABLE` | Console-login infrastructure/operator failure — discovery, credential resolution, token exchange, session issuance, capacity, defensive configuration fault; one bucket, never implies a write did or did not happen (matrix E-01/E-02/E-08/E-09/E-13/E-14). |
```

Formatting constraints the executor must preserve:

- Same column order and pipe alignment style as the existing table rows.
- No other §1.4 rows edited. `INVALID_RETURN_URL` stays exactly as written —
  it is the "+1" of the 3+1 split, unchanged (matrix §3.0 constraint 4).
- No edit to any other contract section. Verified during planning: neither
  `ofpre` nor any binding-cookie production name appears anywhere in
  `13-01-CONTRACT.md` outside these rows — §6.2 names only `__Host-of_session`
  (lines 551–552) and refers to the binding cookie only descriptively ("pre-login
  HttpOnly cookie", line 539; "pre-login cookie", line 544). The production name
  is therefore introduced into the contract for the first time **here**, inside
  the §1.4 rows' parenthetical citations, and needs no §6.2 rename edit.
  Executor re-verifies this with `rg -n "ofpre|of_login" 13-01-CONTRACT.md`
  before editing — expected output pre-edit: zero hits; post-edit: hits only
  inside the three new rows.

### Step AUDIT — silent-drift confirmation (read-only, no edits)

Produce evidence, in the task summary, that the following remain byte-identical
to their pre-task state. Executor runs these greps **before** the first edit
and **after** the last edit and diffs the outputs:

- Session cookie name: `rg -n "__Host-of_session" crates/ontoforge-server/src/
  console_login_response.rs` — line 32 constant unchanged.
- Redirect statuses: `rg -n "StatusCode::FOUND" crates/ontoforge-server/src/
  console_login_response.rs` — `no_store_redirect` (line 52) unchanged; both
  success paths still 302.
- Host-only attribute set: `rg -n "Secure|HttpOnly|SameSite|Path=|Domain"
  crates/ontoforge-server/src/console_login_response.rs` — `push_attributes`
  (lines 38–40) unchanged; no `Domain` ever written.
- `Max-Age` semantics: binding cookie still carries `Max-Age` = pending TTL
  (line 77); session cookie still carries no `Max-Age`/`Expires` (line 88–94 —
  verified absent).
- No other crate touched: `git status` post-task shows modifications only in
  the four files this plan names.

## Files changing — exact inventory

| File | Edit kind |
|---|---|
| `crates/ontoforge-server/src/console_login_response.rs` | constant value (1 line), doc comments (3 blocks) |
| `crates/ontoforge-server/src/console_login_response/tests.rs` | literal assertions + messages (lines 153–164) |
| `crates/ontoforge-server/tests/console_login_http_composition.rs` | literal wire assertion (lines 642–647), doc comment (lines 51–55), error mapping arm + comment (lines 317–328), four status assertions (wrong-browser ~675, replay ~801, second-attempt ~831, downstream ~920) |
| `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` | §1.4 — exactly three rows inserted |

No `Cargo.toml`/`Cargo.lock` change. No new dependencies. No other file in the
workspace is edited. Nothing under `crates/ontoforge-auth`, `ontoforge-storage`,
`ontoforge-engine` is touched — the rename and mapping are composer-level only.

## Verification gates (scoped, offline, in order)

1. `cargo test -p ontoforge-server console_login_response --offline` —
   composer unit suite green (RED evidence captured before GREEN-1).
2. `cargo test -p ontoforge-server --test console_login_http_composition
   --no-run --offline` — fixture compiles.
3. `python crates/ontoforge-server/tests/data/console_login_http_composition.py`
   — exit 0, exact connection counts `discovery [1,1,1] token [3,3,3] jwks
   [1,1,1] authorize [0,0,0]`, internal evidence line printed. (Manual loopback
   TLS fixture on Windows, same invocation pattern as `261127-wic`.)
4. `cargo fmt --check -p ontoforge-server` — clean over the crate.
5. `cargo clippy -p ontoforge-server --all-targets --offline -- -D warnings` —
   clean.
6. **Independent review** — reviewer who did not write the edits reads matrix
   rows N-01/N-02/E-01..E-14/F-01/F-02 directly (not this plan's paraphrase)
   and verifies: constant renamed exactly once; coupling note present and
   semantically faithful to N-02; fixture mapping matches the locked E-table
   for every variant reachable today; §1.4 rows match the matrix wording in
   effect; no other contract section or source file modified; the wildcard
   503 arm does not leak rejection classification.
7. Regression floor: `cargo test -p ontoforge-auth --offline` green (nothing
   should have changed — the auth crate is untouched; this is a tripwire for
   accidental edits), and `cargo test -p ontoforge-server --lib --offline`
   green for the same reason.

No full workspace build required; no PG/Trino/Unix/HTTP-host startup suites.
The pre-existing unrelated `ontoforge-api` OpenAPI snapshot failure (noted in
`261127-wic` SUMMARY) is not a gate here.

## Explicit non-goals

- **No route registration** — `/api/auth/login`, `/api/auth/callback`,
  `/api/auth/logout`, `/api/auth/session` remain unregistered in production
  (M-01..M-12 flips are P-03's activation, not this slice).
- **No handler work** — no extractor design, no production adapter, no Host or
  `serve` wiring change, no request parsing.
- **No `LOGIN_DENIED` implementation** — the producing path is P-02/P-03 scope
  per F-01; this slice adds no arm for it (decision justified above).
- **No contract edits beyond the three §1.4 rows** — no §6.2 rename edit
  needed (verified absent), no taxonomy reordering, no meaning edits to
  existing rows.
- **No E-06/E-11 extraction-layer retrofit** — the login-start
  `INVALID_RETURN_URL` classification and malformed-query distinction belong
  to the handler-design slice that owns extraction.
- **No HTML/JSON content negotiation, no operator-facing request IDs** —
  CONTEXT verbatim defers both to later slices.
- **No CSRF, Origin, cookie-authentication, logout, or session-introspection
  work** — P-05/P-07/P-09/P-10 territory.
- **No commit** — consistent with every preceding quick task in this chain;
  the milestone owner decides commit boundaries.

## Divergence report — where matrix and code disagree beyond what the matrix anticipated

One divergence found during planning that the matrix did **not** anticipate:

**The fixture's step-8 downstream-failure assertion encodes the pre-correction
E-10 mapping.** The matrix (E-10) explicitly *corrects* the original 500
mapping for `VerificationFailed` to 400, accepting the independent review's
oracle argument "without disagreement". But the matrix never states whether
the correction applies retroactively to the existing fixture evidence or only
forward to P-02/P-03 production wiring. Resolution taken in this plan: **the
correction applies now**. Reasons: (a) the fixture is the only executable
consumer of the mapping today, so "when it does" (E-03's phrasing) for
`VerificationFailed` is *already* — the variant has a producing path today,
unlike `LOGIN_DENIED`; (b) leaving the fixture asserting 500 for
`VerificationFailed` while the contract says 400 would create exactly the
contract-vs-behavior drift the literal assertions exist to prevent; (c) the
oracle the correction closes exists in the fixture too — the fixture's
wrong-browser/downstream status split (403 vs 500) is precisely the state/binding
oracle shape, and the fixture is the executable specification downstream slices
copy. If the owner disagrees, the alternative is to gate step GREEN-2's
`VerificationFailed` arm behind P-02 — but that leaves fixture and contract
contradicting each other for the life of P-04, which the contract-lock slice
cannot tolerate by definition. **Flagged for owner awareness; plan proceeds
with the apply-now reading.**

Two smaller observations, noted for completeness, neither blocking:

1. **E-11's wire-envelope detail remains open** — the matrix explicitly leaves
   whether extraction-level malformed-login 400 carries a generic code or none
   "for the P-02/P-04 lock" (E-11 rationale). This plan does not resolve it
   because the extraction layer is out of scope; the open detail is inherited
   by P-02, which is the correct home per the matrix's own assignment.
2. **The `rejection_response` body is the static string `"rejected"`** — this
   already satisfies the redacted-static-body invariant per code, but the
   matrix's byte-indistinguishability requirement is about the *wire within a
   code*, and since the composer emits the identical body for every status,
   the invariant holds trivially today. No edit needed; noted so the reviewer
   does not flag it as a gap.

## Executor handoff notes

- Work in strict order: RED-1 edits → capture RED evidence → GREEN-1 → verify
  unit green → GREEN-2 → build + Python driver → CONTRACT edit → AUDIT greps →
  fmt/clippy → independent review.
- Do not batch RED-1 and GREEN-1 into one edit — the RED evidence (failing
  assertion output against the old constant) is the mechanism that proves the
  rename was deliberate. Skipping it voids the point of the literal assertions.
- The four files named above are the complete edit surface. If the executor
  finds a fifth file referencing `ofpre` at implementation time (grep the
  workspace pre-edit: `rg -n "ofpre" crates/ .planning/phases/
  13-admin-console-contract/13-01-CONTRACT.md` — planning-time result: only
  the three Rust files and historical planning docs, which are immutable
  snapshots and must NOT be edited), stop and surface it rather than editing
  silently.
- Historical planning docs (`261127-wic` PLAN/SUMMARY, the matrix itself)
  mention `ofpre` as historical record — they are immutable snapshots per
  contract §10 ("No modifications to historical/dated evidence files") and are
  not part of the rename.
