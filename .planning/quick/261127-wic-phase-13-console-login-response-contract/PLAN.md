# 261127-wic: Phase 13 Console Login Typed Response Composition (Unrouted)

Status: plan only — no code edits, no staging, no commit. Existing worktree required.
Scope: narrow typed response composition around the inert `ConsoleLoginRuntime`,
aligning the existing test-only adapter with contract §6.2 plus Accepted decision A
(2026-11-27) in `13-B3N-STARTUP-HTTP-BOUNDARY.md`. No real IdP, no production route
or auth/credential-extractor activation, no Host/`serve` wiring change, no new request
parsing, no locking of unsupported HTTP choices.

## Inputs read before authoring this plan

- `.planning/phases/13-admin-console-contract/13-B3N-STARTUP-HTTP-BOUNDARY.md`
  (esp. "Production response contract review (design only)" + "Accepted decision A").
- `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` §6.2 (OIDC
  authorization-code flow) and §6.3/§6.4 (cookie + no-store).
- `crates/ontoforge-server/src/console_login.rs` — runtime public surface:
  `begin()` → `ConsoleLoginStart` (`authorization()`, `expose_browser_binding()`),
  `complete()` → `ConsoleLoginCompletion` (`into_parts()` → `(IssuedBrowserSession, return_path)`),
  static `ConsoleLoginError` categories, in-memory `PendingLoginFlow` ownership.
- `crates/ontoforge-auth/src/pending_login.rs` — `ttl` is a private field; no
  public accessor exists today. TTL range is validated to 60..=1800 seconds by
  `pending_login/policy.rs`.
- `crates/ontoforge-engine/src/config.rs:109-127` — `[console.pending_login]`
  is the single source for `ttl_seconds`/`capacity`/`return_paths` at startup.
  This is "the same pending policy" the binding-cookie `Max-Age` must derive from.
- `crates/ontoforge-server/tests/console_login_http_composition.rs` — existing
  test-only manual loopback fixture. Already covers: login 302 + binding cookie,
  wrong-browser 403 with no session cookie/row, correct-browser 302 + session
  cookie + exactly one row, replay 403 with no cookie/row, identity restore.
  Does **not** cover: binding-cookie `Max-Age`, "only start writes binding"
  negative space, deterministic overlap from decision A.

## Decision A reading (drives the test surface)

From `13-B3N-STARTUP-HTTP-BOUNDARY.md`:

> Accepted decision A (2026-11-27): replace the shared binding Cookie on the next
> successful login start, or let it expire within the configured pending TTL.
> Callback responses do not clear or overwrite the binding Cookie, including on
> success or downstream failure. … Acceptance must cover a late callback response
> after a newer login sets its binding, plus rejection of a replay of the
> consumed attempt.

Composition-level consequences (the only ones this slice touches):

1. The binding cookie is written **only** by the login-start response. The
   callback response — success, rejection, or downstream failure — never carries
   a `Set-Cookie` for the binding name (no refresh, no clear, no overwrite).
2. The binding cookie carries an explicit `Max-Age` equal to the configured
   pending-login TTL (server-authoritative lifetime), not any browser-supplied
   or adapter-invented value. The composer reads the TTL through a typed
   accessor on the runtime/flow; the adapter never re-derives it.
3. Callback success writes only the session cookie. Errors write no cookies
   at all and carry `Cache-Control: no-store` (already the existing fixture
   behavior; keep it).
4. Both success redirects remain 302 (`StatusCode::FOUND`) with
   `Cache-Control: no-store`. The redirect target is the trusted authorization
   URL on login start, the exact allowlisted local `return_path` on callback
   success.
5. Cookie attributes stay `Secure; HttpOnly; SameSite=Lax; Path=/` with no
   `Domain` for both cookies. Existing `__Host-of_session` name is kept.
   The binding cookie name remains a fixture/test choice for this slice —
   do not lock it as a production contract.

## Goal of this slice

Extract the response-construction logic out of the test adapter's inline
string formatting into a **narrow typed response composer** module that:

- Lives in `ontoforge-server` (production-visible type surface, but **not**
  wired into the production router). Alternative — keeping it inside the test
  file — fails "typed composition" because the goal is one canonical composer
  shared by future production wiring and the current test adapter.
- Consumes only the runtime's typed outputs (`ConsoleLoginStart`,
  `ConsoleLoginCompletion`, `ConsoleLoginError`) plus the binding TTL.
- Produces typed wire values: status, `Location`, `Cache-Control`, and zero or
  more `Set-Cookie` header values, with helper constructors per response kind.
- Never inspects the HTTP request — no query parsing, no cookie parsing, no
  extractors, no axum handler signatures. The test adapter keeps ownership of
  request decoding; the composer is the response boundary only.
- Does not lock unsupported HTTP choices: status-code mapping for non-success
  outcomes stays in the test adapter (provisional), the binding cookie name is
  a composer input (not a const inside the composer), and the composer exposes
  no route paths.

The test adapter is then rewritten to call the composer, and a new
deterministic overlap test exercises decision A's acceptance conditions.

## Public interface sketch (to be finalized in implementation)

New module `crates/ontoforge-server/src/console_login_response.rs` (name
provisional — pick the smallest name consistent with neighboring modules).
Exported surface:

- `pub struct LoginStartResponse` — typed 302 + authorization `Location` +
  `Cache-Control: no-store` + exactly one `Set-Cookie` for the binding.
  Constructed by `LoginStartResponse::compose(start: &ConsoleLoginStart,
  binding_max_age: Duration, binding_cookie_name: &str)` or equivalent.
- `pub struct CallbackSuccessResponse` — typed 302 + return-path `Location` +
  `Cache-Control: no-store` + exactly one `Set-Cookie` for the session.
  Constructed from `ConsoleLoginCompletion` parts. **No binding-cookie write.**
- `pub struct RejectionResponse` — typed status (caller-supplied) + static
  `Cache-Control: no-store` + zero `Set-Cookie`. Used for every callback error
  path, including downstream failure — no cookie mutation of any kind.
- Each type exposes the pieces the test adapter needs (status, location
  optional, ordered `Set-Cookie` values, cache-control) without depending on
  axum types. Conversion into `axum::response::Response` stays in the test
  adapter for now.

Supporting change in `ontoforge-auth`:

- Add a public accessor on `PendingLoginFlow` exposing the configured TTL as
  `Duration` (read-only, no interior mutability). This is the smallest change
  that lets the composer derive `Max-Age` from the same pending policy rather
  than from any caller-supplied value. Alternative — re-passing the TTL
  alongside the runtime — is rejected because it duplicates authority and the
  adapter could pass a different value than the one the flow actually enforces.
  `ConsoleLoginRuntime` gains a thin forwarding accessor (or exposes it via
  `ConsoleLoginStart`) so the composer does not need direct access to the
  flow. Pick whichever shape is smallest; do not add both.
- No other change to `pending_login`, no behavioral change to consume/begin.

The binding-cookie `Max-Age` value is the only new cookie attribute introduced
by this slice. Session cookie shape is unchanged.

## Test changes (`console_login_http_composition.rs` + possible sibling)

The existing fixture test (`test_only_http_composition_flow`) is updated to:

- Assert the binding cookie carries `Max-Age` exactly equal to the configured
  pending TTL (fixture uses 60 s — the smallest valid TTL — and asserts
  `Max-Age=60` as a parsed attribute).
- Assert the callback success response carries exactly one `Set-Cookie` (the
  session cookie) and **no** `Set-Cookie` for the binding name — neither a
  refresh, a clear (`Max-Age=0` / empty value / `Expires` in the past), nor an
  overwrite.
- Assert wrong-browser and replay rejections carry zero `Set-Cookie` headers
  of any name and `Cache-Control: no-store` (already partially asserted;
  strengthen to scan all `Set-Cookie` values).

New deterministic overlap test (same file or sibling
`console_login_response_overlap.rs`, whichever is smaller):

Sequence, all in-process and deterministic — no sleeps, no real concurrency:

1. `start` → response A1 carries binding cookie `B1` with `Max-Age=60`; capture
   `state=S1` from the authorization redirect.
2. Drive callback `(S1, B1)` **to completion of attempt consumption** with a
   successful session issuance. The composer yields a 302 + session cookie.
   (Because composition is synchronous in-process, "downstream pending" is
   modeled by ordering, not by timing: the consumed attempt is consumed before
   step 3 begins. That is the strongest deterministic ordering available
   without injecting fake downstream latency, which this slice forbids.)
3. `start` again → response A2 carries a **new** binding cookie `B2 ≠ B1`,
   same `Max-Age` policy. In a real browser this overwrite is what would erase
   `B1`; the test models the browser's cookie jar by replacing the stored
   binding value.
4. The "late" callback response from step 2 is now examined against the
   invariant: it does not carry any `Set-Cookie` for the binding name, so the
   browser's `B2` survives. Assert this structurally — the response's
   `Set-Cookie` set touches only the session name.
5. Replay rejection: callback `(S1, B2)` (and `(S1, B1)`) both reject with
   zero `Set-Cookie`, no new session row in SQLite, and `Cache-Control:
   no-store`. Proves the consumed attempt stays consumed regardless of which
   binding the browser now holds.
6. `start`-then-correct-callback for `(S2, B2)` still succeeds end-to-end —
   proves the retained binding cookie never blocks the newer legitimate flow.

Where the existing test drives a full synthetic provider over loopback TLS,
the overlap test may either reuse the same Python fixture (preferred — it is
already paid for) or, if the fixture makes step ordering awkward, drop to a
smaller in-process composition test that stubs the runtime's downstream by
choosing ordering-appropriate inputs. Do not introduce a fake transport layer
solely for this test. State the choice in the implementation summary.

Additional narrow unit coverage (default `cargo test`, no listener):

- `LoginStartResponse::compose` emits exactly one `Set-Cookie` whose parsed
  attributes are `Secure`, `HttpOnly`, `SameSite=Lax`, `Path=/`, `Max-Age`
  equal to the supplied TTL, no `Domain`, value equals the runtime-issued
  binding.
- `CallbackSuccessResponse` emits exactly one `Set-Cookie` for the session
  name and zero for any other name; `Location` equals the exact return path.
- `RejectionResponse` carries zero `Set-Cookie` and `Cache-Control: no-store`.
- The pending-flow TTL accessor returns exactly the configured duration across
  the valid range boundaries (60 s and 1800 s) — pair with a micro-test that
  the value used by the composer and the value enforced by `consume_at` expiry
  come from the same source (a single shared field).

## TDD discipline

Per `superpowers:test-driven-development` expectations for core logic:

1. RED first: write the failing composition tests (binding Max-Age assertion,
   "only start writes binding" negative assertions, overlap replay rejection)
   against the current code. The current inline adapter has no `Max-Age` on
   the binding cookie and no typed composer — these tests must fail. Capture
   the failing output as evidence before any production change.
2. GREEN: add the `PendingLoginFlow` TTL accessor, add the composer module,
   rewire the test adapter to use it. Tests pass.
3. REFACTOR only if duplication inside the composer warrants it; do not
   restructure the runtime, the flow, or the adapter's request decoding.

## Gates (scoped, offline, locked)

- `cargo test -p ontoforge-server --test console_login_http_composition`
  (manual loopback fixture — run via the existing Python driver on Windows;
  document the exact invocation in the implementation summary).
- `cargo test -p ontoforge-server console_login_response` (unit coverage,
  no listener).
- `cargo test -p ontoforge-auth pending_login` (regression — the accessor
  must not change begin/consume semantics).
- Scoped `cargo fmt --check` over touched crates.
- Scoped `cargo clippy --all-targets -- -D warnings` for `ontoforge-server`
  and `ontoforge-auth`.
- Independent review of the composer module, the TTL accessor, and the
  overlap test by a reviewer who did not write them. Reviewer reads decision A
  and contract §6.2 directly, not this plan's paraphrase.

No full workspace build is required; no PG/Trino/Unix/HTTP-host startup
suites. No real IdP, no production router change, no `serve` wiring change,
no Host field changes, no auth/credential extractor work, no CSRF work.

## Explicitly out of scope

- Production route activation (`/api/auth/login`, `/api/auth/callback`) —
  gated separately per the boundary document.
- Binding-cookie production name. `ofpre` or any successor stays provisional.
- Status-code mapping policy for callback errors beyond what the existing
  test adapter already does. The composer takes the status as a caller input.
- Cookie cleanup on logout, session-cookie `Max-Age`/`Expires` policy,
  CSRF token derivation, Origin checks, mixed-credential rejection.
- Any locking of "production header behavior" — the composer is typed, but
  per the boundary document this slice "demonstrates HTTP composition, not
  production header behavior or real browser enforcement."
- Request parsing/extractors, duplicate-query policy, percent-decoding
  policy beyond what the existing adapter already owns.

## Material conflicts and notes for the user

1. **Binding-cookie name is not locked.** Contract §6.2 fixes
   `__Host-of_session` but is silent on the binding cookie's name. This plan
   keeps the name a composer input and does not promote any test choice to a
   production contract. If you want the binding cookie to also carry a
   `__Host-` prefix now (defensible — same host-only intent), say so and the
   plan can be amended; doing so is a small constant change, but it does start
   to fix a production-visible name earlier than the boundary document does.
2. **"Late callback response" is modeled by ordering, not timing.** True
   downstream-pending behavior (token exchange in flight while a newer start
   completes) cannot be deterministic without injecting fake latency or a
   controllable transport stub, both of which this slice forbids. The overlap
   test uses sequential ordering — consume-then-newer-start-then-replay —
   which covers decision A's acceptance conditions at the composition layer
   but does not prove anything about genuine concurrent overlap. A separate
   concurrency test at the runtime layer would be a different slice.
3. **One new public accessor is required.** `PendingLoginFlow` currently keeps
   its TTL private; the composer cannot otherwise derive `Max-Age` from the
   same policy. This is the only production-code API addition in the slice.
   If you would rather not widen that surface at all, the fallback is to
   re-pass the TTL alongside the runtime — rejected above because it splits
   authority — but flagging it here as the one judgment call you may want to
   override.
4. **Composer placement in `ontoforge-server` production code, unrouted.**
   The alternative — putting the composer inside the test file — was rejected
   because future production wiring would then need to re-extract it. The
   boundary document's "initially test-only" instruction is satisfied by the
   composer being unrouted and unreferenced by the production router, not by
   physical location in a test file. If you read the boundary document more
   strictly, say so and the composer moves under `tests/`.
5. No new dependencies; no Cargo.toml/Cargo.lock changes expected.

## Next step after this plan

Awaiting your go-ahead. On approval, implementation proceeds as a single
scoped slice with the TDD red-green sequence above; the implementation
summary records evidence locations and the overlap-test fixture choice.
