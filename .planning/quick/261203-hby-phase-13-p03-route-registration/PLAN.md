# 261203-hby: Phase 13 P-03 — login/callback route registration with production negative-space preservation

Status: implementation plan, ready to execute against the cited artifacts.
Scope verdict up front: **this slice registers the two routes and captures the
real-listener evidence the scoping map's P-03 acceptance requires — including
the full happy-path login flow against the synthetic provider — because the
loopback window is open NOW and the composition fixture's step sequence ports
onto the production host with only fixture-surgery changes. D-01 point 2
(login-issuance disabled enforcement + `record_login` wiring) is DEFERRED to a
follow-on slice** — honest evaluation in §6, including the rejection of the
"land it here" alternative on dependency-structure grounds, not difficulty.

This document's factual claims were verified by reading the cited code at
authoring time (2026-12-03). Items not verifiable are marked UNVERIFIED in §10.

## Inputs read before authoring

- `.planning/quick/261130-gxf-phase-13-scope-production-activation-gat/PLAN.md` —
  P-03 statement and acceptance (lines 143-161), Slice A grouping, risk §5.
- `.planning/quick/261130-hmp-phase-13-p00-target-state-matrix-lock/PLAN.md` —
  M-01..M-19, N-01/N-02, E-01..E-14, X-01/X-02/X-03/X-06, D-01..D-04, F-01..F-04,
  §8 citation index ("P-03 acceptance cites: M-01..M-13, N-01, E-01..E-14,
  X-01, X-02, X-03, X-06").
- `.planning/quick/261130-kfj-phase-13-p02-production-handler-skeleton/SUMMARY.md` —
  handler skeleton delivered; tripwire designed to break here.
- `.planning/quick/261130-kfj-phase-13-p01-production-secret-resolutio/SUMMARY.md` —
  `resolver(self)` consumes without Clone; registration must retain a
  config/factory input (P-03 design constraint); file-branch synchronous I/O
  forward note.
- `.planning/quick/261202-u6w-phase-13-p05-cookie-auth-core-offline/PLAN.md` —
  §4 record_login placement decision ("belongs to the P-03-window slice"),
  §7 deferral inventory; P-05 slice 1 accepted 2026-12-02 per progress.md —
  **the E-03 valid-cookie flip is already live reality**: the existing test
  `real_serve_valid_session_cookie_alone_is_not_authentication` fails today
  because valid cookies correctly authenticate through `context_from_headers`.
- `.planning/quick/261201-dws-phase-13-p06-coherent-read-adjudication/SUMMARY.md` —
  coherent-read shape; absent-row = not disabled; CR-1..CR-8 store-satisfied.
- `.planning/phases/13-admin-console-contract/progress.md` — B3i02 RESOLVED
  2026-12-03 (AdGuard WFP kernel driver DPI; owner exited AdGuard; listener
  tests green — verified same-day by
  `real_serve_startup_registers_no_login_routes_and_makes_no_provider_connection`
  passing again). The window is open but its durability is unknown — a kernel
  driver can be re-enabled by accident or policy. **This plan therefore
  sequences listener evidence first, not last.**
- `.planning/debug/b3i02-windows-http.md` — flake disposition rules: no silent
  retry, no re-addressing tests to force green.
- Code, read in full or at cited regions:
  `crates/ontoforge-server/src/lib.rs` (router construction in
  `serve_initialized`, `ServerHost` fields),
  `crates/ontoforge-server/src/console_login_handler.rs` (complete),
  `crates/ontoforge-server/src/console_login_handler/tests.rs` (complete —
  including the tripwire at lines 1559-1579),
  `crates/ontoforge-server/src/console_login_secret.rs` (complete),
  `crates/ontoforge-server/src/console_login_response.rs` (complete),
  `crates/ontoforge-server/src/console_login.rs` (complete),
  `crates/ontoforge-server/src/cookie_auth.rs` (complete — P-05 slice 1 landed),
  `crates/ontoforge-server/src/context.rs` (dispatch + MCP cookie gate at
  lines 510-541),
  `crates/ontoforge-server/tests/cookie_auth.rs` (fixture idiom),
  `crates/ontoforge-server/tests/console_login_http_composition.rs` (complete)
  and `crates/ontoforge-server/tests/data/console_login_http_composition.py`
  (complete — exact-counts oracle),
  `crates/ontoforge/src/serve.rs` (complete),
  `crates/ontoforge/tests/console_login_startup.rs` (complete),
  `crates/ontoforge-storage/src/scope_store.rs` (`record_login`, `LoginRecorder`,
  `read_disabled_in`),
  `crates/ontoforge-storage/src/browser_sessions/mod.rs` (complete),
  `crates/ontoforge-auth/src/console_id_token.rs` + `output.rs`
  (`validate_response`, `ValidatedIdToken::into_parts`),
  axum 0.8.9 handler impls (cargo registry source).

---

## 1. Route registration mechanics — exact answer

### 1.1 Where the routes mount

In `ServerHost::serve_initialized` (`crates/ontoforge-server/src/lib.rs`,
router chain currently at lines 243-271), exactly two routes are added to the
same router that carries the REST surface:

```rust
.route("/api/auth/login", axum::routing::get(console_login_handler::login::<E>))
.route("/api/auth/callback", axum::routing::get(console_login_handler::callback_adapter::<E>))
```

placement constraints, all deliberate:

1. **Inside the main router chain, before `.fallback(error::not_found)`** —
   obvious, but stated because the fallback is what currently answers these
   paths with 404, and M-01..M-10 require it to keep doing so for C1/C2.
2. **Unconditionally compiled, conditionally effective.** The structural gate
   is NOT a config-conditional `.route()` call. The handlers already gate:
   `host.console_login_assembly.runtime()` returning `None` composes the
   defensive 503 `LOGIN_UNAVAILABLE` (P-02 evidence: assembly-absent and
   discovery-only hosts both yield 503). But 503 is NOT the matrix-required
   behavior for C1/C2 — those rows lock **404**. Therefore registration MUST
   be conditional on the `Complete` assembly outcome: see 1.2.
3. **GET-pinned.** The matrix rows and the handler module docs both pin GET;
   `axum::routing::get` already rejects other methods through the existing
   `method_not_allowed` fallback — no additional work.
4. **State type.** The router's `.with_state(Arc::clone(&self))` already
   supplies `Arc<ServerHost<E>>`, which is exactly the `State` extraction both
   handlers take. No state extension.

### 1.2 Gating structure — exact shape

The gate is evaluated once at router construction, in `serve_initialized`:

```rust
let console_login_active = self.console_login_assembly.runtime().is_some();
```

and the two `.route()` calls are chained inside one conditional block:

```rust
let router = if console_login_active {
    router.route(...login...).route(...callback...)
} else {
    router
};
```

Why this shape and not alternatives:

- **Not config-keyed in serve.rs.** The assembly outcome IS the config-class
  truth, already computed in `serve.rs` and owned by the host. Keying route
  registration off the mere presence of `[console]` is exactly what M-06
  forbids ("nothing may key route registration off the mere presence of
  `[console]`"). C1 (`Absent`), C2 (`DiscoveryOnly`), C3 (no host exists at
  all) all yield `runtime() == None` → no registration → the pre-existing
  fallback answers 404. C4 yields `Complete` → registration. The gate
  structure is thereby a direct compile-time-visible projection of the matrix.
- **Not middleware-gated.** A registration-always-plus-runtime-503 shape
  violates M-01..M-10 (503 ≠ 404 and would enumerate the surface's existence
  to unauthenticated probes). P-02's defensive 503 arms inside the handlers
  are defense-in-depth for the impossible-in-production state (e.g., a host
  built in tests with keys/policy missing), not the gating mechanism. They
  stay; they simply never fire on a real C4 host.
- **`host.browser_session_keys`/`browser_session_policy` are NOT part of the
  gate.** Startup already fails closed for a complete opt-in without
  encrypt-capable keys (`serve.rs:153-165`), so `Complete` on a running host
  implies keys provisioned. The handler's own defensive check (lines 431-436
  of `console_login_handler.rs`) covers the test-constructed-host case. Adding
  a second key check at registration would duplicate the startup matrix and
  invite drift between two gating truths.

### 1.3 The callback resolver closure — exact shape

`console_login_handler::callback` takes `resolve_secret` as an explicit third
parameter, which no axum `Handler` impl can supply (verified: axum 0.8.9's
`impl_handler!` macros implement handlers only for extractors + one final
`Request`-consuming argument; a bare `impl FnOnce() -> ...` is neither). P-02
designed it this way deliberately: "registration wraps this handler in a
closure constructing the production resolver per request."

The wrap is a new function `callback_adapter` in `console_login_handler.rs`:

```rust
pub async fn callback_adapter<E: Engine + Send + Sync + 'static>(
    State(host): State<Arc<ServerHost<E>>>,
    request: Request,
) -> Response {
    let resolver = /* production resolver built per request */;
    callback(State(host), request, resolver).await
}
```

The per-request resolver construction needs three inputs:

1. the `ConsoleConfig` — to `ConsoleSecretReference::capture` it;
2. the `config_dir` — for file-branch resolution;
3. the process env lookup — `|name| std::env::var(name).ok()`.

**Where these come from is the slice's one structural decision.** Verified
facts constraining it:

- P-01 SUMMARY design constraint: "`resolver(self)` consumes the reference
  without `Clone` — registration must retain a config/factory input, exactly
  as the composition fixture already demonstrates." The fixture stores the
  parsed `ConsoleConfig` and captures **per request** inside the handler
  (composition adapter lines 310-313). Capture is pure, zero-I/O; capturing
  per request is the proven shape.
- `ConsoleConfig` is `Clone` (verified: `config.rs:89` area derives; the
  fixture does `config.console.clone().expect(...)` at line 602).
- `ServerHost` currently does NOT carry the console config or the config dir.
  The runtime carries `config_dir` privately (no accessor), and the host
  carries the assembly but not the parsed registration.

**Chosen shape: extend `ServerHost` with one new field.**

```rust
/// Client-secret resolution inputs retained for per-request resolver
/// construction. `Some` exactly when the host was wired for a complete
/// console opt-in by serve startup; never populated in test hosts that
/// do not need it. Not read at startup: capture is per-request and pure.
pub console_secret_reference: Option<(ConsoleSecretReference, camino::Utf8PathBuf)>,
```

No — rejected. `ConsoleSecretReference` itself is consumed by `resolver()`
without Clone, so storing a pre-captured reference forces re-capture anyway,
and storing the reference means the exactly-one-valid revalidation runs once
at startup rather than per request (drift window if the host were ever
mutated). The composition fixture's shape is the correct one: **store the
inputs, capture per request**.

Final shape:

```rust
pub console_login_client_secret: Option<ConsoleSecretInputs>,

pub struct ConsoleSecretInputs {
    console: ontoforge_engine::config::ConsoleConfig,
    config_dir: camino::Utf8PathBuf,
}
```

with the adapter doing, per request:

```rust
let Some(inputs) = host.console_login_client_secret.as_ref() else {
    return login_error_response(LoginErrorCode::LoginUnavailable);
};
let Some(reference) = ConsoleSecretReference::capture(&inputs.console) else {
    return login_error_response(LoginErrorCode::LoginUnavailable);
};
let resolver = reference.resolver(inputs.config_dir.clone(), |name| std::env::var(name).ok());
callback(State(host), request, resolver).await
```

Design notes, each deliberate:

- **Both `None` arms collapse to the defensive 503.** Unreachable in
  production because registration only happens when startup wired the inputs
  (§1.4); the arms exist because the handler never assumes — same discipline
  as the P-02 defensive arms. The alternative (panicking or silently skipping
  resolution) violates fail-closed.
- **`ConsoleSecretInputs` carries no secret bytes, ever.** It is the parsed
  registration plus a path. `capture` is pure; resolution happens only inside
  the one-shot closure, inside `complete()`, after consumption. The deferred
  invariant (never at startup, never on malformed/unbound/replayed callbacks)
  is preserved by construction: the adapter constructs the closure but nothing
  invokes it except `complete()` post-consumption. The P-01 evidence chain
  (canary counting) therefore extends into the production path with zero new
  mechanism.
- **Extraction failure in `callback` still precedes everything.** Order inside
  the adapter: build resolver closure first (pure, no I/O — acceptable), then
  `callback`'s extraction rejects before the runtime is ever called, so the
  closure is dropped uninvoked. Zero secret reads on malformed input is
  preserved. (Building the closure before extraction is fine because
  construction is pure; if it ever became non-pure, order would matter. The
  P-01 module contract guarantees purity.)
- **Why a struct and not a tuple:** the pair would invite positional drift;
  the struct documents itself. It lives in `console_login_handler.rs` or
  `console_login_secret.rs` — decision: `console_login_secret.rs`, because it
  is a resolution-inputs concept, not an HTTP concept.
- **`config_dir` type**: `Utf8PathBuf` (what `resolver()` takes), cloned per
  request — an allocation per callback, negligible against the token exchange
  that follows.
- **Why not extract `config_dir` from the runtime:** it is private with no
  accessor, and adding a runtime accessor for a value the wiring layer already
  has is worse coupling than carrying it on the host. Also the runtime's
  `config_dir` is `PathBuf` (std) while `resolver()` wants `Utf8PathBuf` —
  serve.rs already holds the correct original `dir`.

### 1.4 serve.rs wiring — exact insertion

In `run_with_shutdown`, after the assembly is computed (line 134-186 region)
and where the host fields are populated (lines 300-303), add:

```rust
host.console_login_client_secret = match &server.config.console {
    Some(console) if matches!(console_login_assembly, ConsoleLoginAssembly::Complete(_)) => {
        Some(ConsoleSecretInputs {
            console: console.clone(),
            config_dir: dir.to_owned(),
        })
    }
    _ => None,
};
```

Critical detail: **`matches!` must be evaluated before `console_login_assembly`
is moved into the host.** Order the assignments: compute the boolean first,
or populate `console_login_client_secret` before assigning the assembly. The
simplest correct sequence: evaluate the inputs option first (borrowing the
assembly), then assign both fields.

Gate consistency note: the inputs are populated iff the assembly is
`Complete`, which is the same condition as route registration
(`runtime().is_some()`), which is exactly the consistency the defensive arms
assume. Dev mode never reaches here for a Complete assembly (fail-closed at
startup, M-11), and `--dev` with C1/C2-shaped config never produces `Complete`
— so the inputs never exist on a dev host.

**No other serve.rs change.** No new imports beyond `ConsoleSecretInputs`; no
startup-time secret resolution (the canary tests prove none happens — they
must keep passing byte-identical); no reordering of existing validation.

---

## 2. Per-config-class behavior (matrix rows M-01..M-13 as implemented)

| Class | Mechanism | Result |
|---|---|---|
| C1 no `[console]` | `ConsoleLoginAssembly::Absent` → `runtime()` None → routes never registered → fallback 404 | M-01..M-04 hold unchanged |
| C2 partial | `DiscoveryOnly` → same as above | M-06..M-09 hold; and because nothing keys off `[console]` presence, the gating condition itself is the assembly outcome (M-06 requirement satisfied structurally) |
| C3 dev+complete | startup fails closed before any listener — no host exists | M-11; E-01 startup test survives unchanged |
| C4 complete non-dev | routes registered; handlers live | M-12/M-13 activate — the flip |

The registration diff contains zero config-conditional logic beyond the
assembly-outcome check. `serve.rs` populates inputs under exactly the same
`Complete` condition — one truth, two consumers, no drift surface.

---

## 3. The E-03 flip — exact design

### 3.1 What exists today

`real_serve_valid_session_cookie_alone_is_not_authentication`
(`console_login_startup.rs:830-874`) asserts that a freshly issued,
restore-confirmed valid session cookie yields 401 on
`GET /api/objects/Airport/BER`. Since P-05 slice 1 landed, that cookie now
authenticates — the test fails. The matrix M-16 prescribes the disposition
verbatim: "the valid-cookie negative **flips** into the first positive
cookie-authentication evidence... The flip must be written as a positive, not
deleted" and the garbage-cookie half "survives unchanged (it is the regression
floor)".

### 3.2 The rewrite — two tests replacing one

**Test A — positive (new):** `real_serve_valid_session_cookie_authenticates_protected_route`

Same fixture construction as the existing test (fixed `.invalid` registration,
`full_console_config(PENDING_LOGIN)` + `SESSION_KEYS`, seeded aviation
ontology, `issue_restored_session` with the fixed fingerprint). Assertions:

1. `GET /api/objects/Airport/BER` with `Cookie: __Host-of_session=<valid>`
   returns **200** (or the aviation fixture's success status for a found
   object — verify at implementation whether BER exists in the seeded
   ontology; the seeded `reload` loads the aviation ontology into the edit
   store but object rows come from the engine. **UNVERIFIED — see §10**:
   whether the existing E-03 test's 401-on-`/api/objects/Airport/BER` ever
   depended on object existence. Since authentication precedes object lookup,
   a valid cookie on a nonexistent object yields the business layer's
   not-found shape, not 401. The correct positive assertion is therefore:
   status is NOT 401 and NOT 403 — specifically the response is whatever the
   business route returns for an authenticated principal, which for a missing
   object is the existing fail-closed `NOT_FOUND` shape per M-17. The
   implementer must pin the exact expected status against the seeded fixture
   and record it; what matters for M-16 is the negative space: no 401, no
   `UNAUTHENTICATED` envelope.)
2. The response body does not contain `UNAUTHENTICATED`.
3. The secret canary file does not exist afterward (no resolution at startup
   or on this path).
4. Keep the `assert_complete_login_runtime` strictness guard so the positive
   cannot pass vacuously on a discovery-only host.

**Test B — negative floor (survives, restated):** the garbage-cookie half of
E-03 already lives inside
`real_serve_startup_registers_no_login_routes_and_makes_no_provider_connection`
(lines 807-815: opaque deadbeef cookie → 401 `UNAUTHENTICATED`). That
assertion **stays exactly where it is** — it is the regression floor and it
already shares the network-canary test. Do not duplicate it. The rewrite only:
(1) deletes the valid-cookie negative test wholesale (it asserts the opposite
of correct behavior — no amended version of a "valid cookie is not
authentication" test may survive), (2) inserts Test A in its place with a name
and module docs stating the M-16 flip provenance.

The old test name must not be reused or kept-alive as a redirect: the matrix
says "written as a positive, not deleted" — meaning the EVIDENCE (valid
session cookie presented to a protected route) must exist in positive form,
not that the test identifier survives. Document this reading in the test's
doc comment.

### 3.3 Why not evidence substitutions

No unit-level or in-process evidence substitutes for this flip: the P-05
offline suite (33 tests) already proves the composition in-process, but M-16's
flip is meaningful exactly at the real-listener layer the boundary doc cares
about, and the test infrastructure already exists and is green in the current
window. This is cheap, real evidence — take it.

---

## 4. Real-listener acceptance evidence — exact design

Scoping-map acceptance verbatim:

> real-listener evidence on the production host: login start emits 302 +
> exactly one binding cookie with `Max-Age` equal to the configured pending
> TTL; callback success emits 302 + exactly one session cookie;
> wrong-browser/replayed/downstream-failure callbacks emit zero `Set-Cookie`
> and create zero sessions; decision-A overlap case (late callback response
> after a newer login start installed its binding) does not erase the newer
> binding; no startup connections to the provider; secret resolution deferred
> per P-01. Negative rows per the P-00 matrix.

### 4.1 What the existing composition fixture already covers — and its ceiling

`console_login_http_composition.rs` + its Python driver exercise the complete
step sequence (login start shape, wrong browser, correct browser, decision-A
overlap, replay, downstream failure, session restore) — **through a test-only
Axum adapter wired directly to `ConsoleLoginRuntime`, not through
`ServerHost`/`serve`**. Its ceiling per the boundary doc: "demonstrates HTTP
composition, not production header behavior or real browser enforcement".
What it does NOT establish post-P-03:

1. That the **production router** actually mounts the routes (the fixture
   builds its own router).
2. That the **production handlers** (strict extraction, E-table mapping) — as
   opposed to the fixture's lenient adapter — produce the same wire outcomes.
   The fixture adapter does no strict extraction at all (first-match-wins
   `query_param`, silent `+` preservation, `rejection_response` instead of
   `login_error_response`).
3. That **real serve startup** wires config/keys/policy/store correctly.
4. The matrix error-taxonomy behavior on the production host (the fixture
   uses the superseded provisional mapping — its callback rejection is a bare
   status without the E-table bodies).
5. Exact-counts provider connection evidence against the production host.

### 4.2 The production evidence vehicle — decision

**Port the composition fixture's step sequence onto the real host in a new
test file: `crates/ontoforge/tests/console_login_activation.rs`** (binary
crate — because only the binary crate can drive `run_with_shutdown`, same as
the existing real-serve tests), plus **one new Python driver
`console_login_production.py`** derived from `console_login_http_composition.py`
with these fixture-surgery changes:

- The Python side is nearly unchanged: it already supplies TLS listeners for
  discovery/token/jwks/authorize, counts connections exactly, and reads
  `token_response.json`/`jwks.json` staging files the Rust test writes. The
  one change: the environment handed to the Rust child must additionally
  include the client secret under a fixture env name, and the Rust binary
  under test is `ontoforge`'s own test binary, not the server crate's.
  Alternatively — **preferred — no new Python driver at all**: the Rust test
  spawns the SAME Python script as a subprocess, exactly the way the existing
  manual fixture is invoked by hand, because the Python side only cares about
  ports and directories. **UNVERIFIED — see §10**: whether the Python driver
  can be reused verbatim given it hard-codes `TARGET =
  "console_login_http_composition"` and the case name. It cannot — it builds
  and runs the server crate's test binary. Therefore: copy it to
  `console_login_production.py` with the build/launch half replaced: instead
  of `cargo test --no-run` on the server crate, it locates the already-built
  binary-crate test executable (same json-render-diagnostics mechanism,
  different package/target), and it writes one additional input: the CA
  material layout the server config files reference must land under the
  fixture dir BEFORE the serve process starts (already true — certs are
  written before listeners bind).
- The Rust side is new and is the heart of this slice's evidence.

### 4.3 The Rust activation test — structure

One test binary, one primary flow test plus the negative-matrix rows. Uses
the `console_login_startup.rs` harness idioms (`reserve_loopback_addr`,
`start_host`, `stop_host`, `raw_get` extended as needed) plus the composition
fixture's parsing/assertion helpers (ported, not duplicated — see file
inventory: some helpers must be copied into the binary crate because the
server crate's test helpers are not importable; this is accepted duplication,
same class as the startup tests already carry).

Config: derived from the composition fixture's `fixture_config` — same loopback
authorities, same CA file references — plus `[console.pending_login]` with
`ttl_seconds = 300` (distinct from the fixture's 60 so the Max-Age assertion
proves provenance: exact equality with the configured value, not the policy
floor coincidence), `capacity`, `return_paths = ['/console']`, plus
`[browser_session_keys]` written into the fixture dir. Seeded aviation
ontology for the protected-route rows. `client_secret_env` pointing at the
fixture secret env var — **proving deferred resolution through the production
capture-per-request path for the first time end-to-end** (P-01's R11 adoption
evidence was fixture-side; this is the real host).

Step sequence (mirrors the composition fixture, asserting production shapes):

1. **Login start:** `GET /api/auth/login?return=%2Fconsole` over the real
   listener → assert X-01 exactly: 302, `Location` = discovered authorization
   endpoint, `Cache-Control: no-store`, exactly one `Set-Cookie` for
   `__Host-of_login` with the host-only attribute set and `Max-Age=300`
   (the configured TTL), zero other `Set-Cookie`. Parse state/nonce from the
   location; stage the token response. ModeledJar logic ported verbatim.
2. **E-11/E-06 login negatives:** malformed login query → 400 `INVALID_REQUEST`
   body; out-of-allowlist return → 400 `INVALID_RETURN_URL`; both no-store,
   zero Set-Cookie.
3. **Wrong browser:** correct state + wrong binding → 400 `LOGIN_FAILED`,
   zero Set-Cookie, zero session rows; the attempt survives (proven by step
   4 succeeding).
4. **Correct callback:** → 302 to `/console` exactly, exactly one
   `Set-Cookie` for `__Host-of_session` with host-only attrs and NO
   `Max-Age`/`Expires` (X-02), zero binding-cookie writes (X-06), one session
   row persisted. Retain the response unapplied.
5. **Decision-A overlap:** second login start installs B2 in the jar; apply
   the retained first-callback response; jar must still hold B2; the first
   response carries exactly one Set-Cookie and none for the binding name.
6. **Replay:** both B2 and B1 presentations of the consumed state → 400
   `LOGIN_FAILED` byte-identical bodies, zero Set-Cookie, row count unchanged.
7. **Deferred resolution proven in the request path:** secret env var is
   REMOVED (the Python harness controls env per spawn — better: a second
   server run, or simpler: the negative uses a distinct login whose resolution
   then fails). **Simpler honest shape:** resolution counting cannot be
   observed on the production host the way P-01's in-crate canary did. What
   CAN be proven on the wire: (a) startup performed zero resolution — the
   canary file/env untouched before the first callback (already the startup
   evidence shape); (b) a callback whose extraction fails (malformed) with a
   valid staged attempt performs zero resolution — assert by deleting the env
   var and confirming the malformed callback still returns the extraction
   response (not `LOGIN_UNAVAILABLE`) — weak. **Stronger, chosen:** the
   file-backed canary: use `client_secret_file` in this fixture pointing at a
   file that does not exist at startup and is only written later. Startup
   succeeds with the file absent (zero resolution at startup — hard proof of
   deferral). Extraction-failure and wrong-binding callbacks still produce
   their cluster shapes with the file absent (zero resolution on rejection —
   hard proof). Then write the file before the correct callback: login
   succeeds (resolution happened exactly in the consumption window). Then
   delete the file and drive a fresh valid callback: 503 `LOGIN_UNAVAILABLE`
   (E-08) — resolution deferred to per-consumption, freshness proven. This is
   strictly stronger evidence than env-var counting and exercises the P-01
   file branch in production shape. Note the forward risk P-01 flagged —
   synchronous file I/O in async context — is exactly what this exercises;
   acceptable for evidence purposes.
8. **Downstream failure:** nonce-mismatched token response → 400 `LOGIN_FAILED`
   cluster (E-10), zero Set-Cookie, zero new rows.
9. **IdP denial (F-01/E-03 on the real host):** valid staged attempt +
   `error=access_denied` in the callback query → 403 `LOGIN_DENIED`, consumed
   (replay → 400), zero secret reads provable via file-deleted variant
   (optional; the offline evidence already covers counting).
10. **The E-03 flip rows on this host** (positive + garbage-negative) — can
    live here OR in `console_login_startup.rs` per §3. Decision: the flip
    rewrite lives in `console_login_startup.rs` (it needs no provider), and
    this activation test additionally asserts the matrix row M-16 in passing
    using the flow-issued session cookie from step 4 — the first time a
    **flow-issued** (not store-issued) session authenticates a protected
    route end to end. This is the single most valuable row of the entire
    slice.
11. **MCP gate (owner-locked):** the flow-issued session cookie on `/mcp`
    yields 401 — one assertion, cheap, locks the gate in HTTP form.
12. **Negative matrix rows:** byte-indistinguishability of the rejection
    cluster across the four distinct inputs at production level (already
    offline-proven; one wire-level pass here suffices).
13. **Exact-counts provider oracle:** the Python driver asserts connection
    counts: discovery [1,1,1]-ish (cache behavior per the runtime), token
    count = number of consumed non-denied attempts, jwks once, authorize zero,
    **and zero connections before the first login start** — the production
    half of "no startup connections to the provider". Additionally the
    pre-existing startup-canary test (E-02 re-expressed below) keeps its own
    zero-count assertion through startup+readiness.

### 4.4 E-02 re-expression (M-06 requirement)

`real_serve_startup_registers_no_login_routes_and_makes_no_provider_connection`
currently asserts 404 for both routes on a **complete-runtime** host — its
premise expires with this slice. Per M-06 the absence assertion must now run
against a **discovery-only** host. Rewrite:

- The existing test's config becomes a partial opt-in (drop one runtime
  prerequisite — e.g. remove `[console.token_transport]` exactly as
  `partial_optin_with_pending_login_remains_discovery_only` does) while
  KEEPING the loopback provider authorities for the zero-connection canary.
  Assertions unchanged: 404 on both routes, zero provider connections, garbage
  cookie 401. Rename the test to reflect the class:
  `real_serve_discovery_only_registers_no_login_routes_and_makes_no_provider_connection`.
- Add the C1 row: no `[console]` at all → same 404 assertions. This is cheap
  (reuse the same harness; no provider needed; no canary — M-01/M-02 need no
  network half). One additional small test.
- The strictness guard `assert_complete_login_runtime` in the discovery-only
  test must INVERT: assert `assembly.runtime().is_none()` AND
  `assembly.discovery().is_some()` — proving the fixture is genuinely C2, so
  the 404 cannot pass vacuously as C1.

### 4.5 Evidence sequencing — the B3i02 window discipline

The flake's root cause is convicted but the remediation (AdGuard exited) is an
operator state, not a repo invariant. Sequence all listener-dependent work to
capture evidence as early as possible:

1. **First execution action after the trivial edits: run the existing
   real-serve suite once to confirm the window is open** (baseline green).
2. Implement registration + wiring (small diff), then immediately run the
   re-expressed startup tests — they are the fastest real-listener feedback.
3. Build the activation test + Python driver next; capture its evidence in
   the same session, before any polish work.
4. Only then do the E-03 flip rewrite and offline gates.
5. If the window closes mid-slice: the offline gates still stand; the
   listener evidence is either already captured (record counts + logs in the
   tmp ledger) or honestly recorded as environment-blocked per the b3i02
   disposition protocol — never retried into silence, never re-addressed.

---

## 5. Interaction with existing negative tests — full disposition table

| Test | Disposition |
|---|---|
| `malformed_pending_login_fails_before_startup_side_effects` | **Survives unchanged** — startup validation unaffected by registration |
| `complete_optin_without_snapshot_keys_fails_closed` / `..._empty_snapshot_keys_...` / `..._decrypt_only_keys_...` | **Survive unchanged** — startup matrix |
| `complete_optin_under_dev_fails_closed` | **Survives unchanged** (M-11) |
| `complete_optin_with_keys_and_non_dev_starts` | **Survives unchanged** — but note it now starts a host WITH the routes registered; the test asserts only startup success and canary absence, both still true |
| `partial_optin_with_pending_login_remains_discovery_only` | **Survives unchanged** — startup-level; the route-level C2 evidence is the re-expressed test in §4.4 |
| `legacy_complete_console_without_pending_login_starts_inert` | **Survives unchanged** — C2 legacy class never registers routes |
| `real_serve_startup_registers_no_login_routes_and_makes_no_provider_connection` | **Re-expressed** per §4.4: config becomes discovery-only, name reflects the class, strictness guard inverted. The zero-provider-connection canary survives intact within it |
| `real_serve_valid_session_cookie_alone_is_not_authentication` | **Flips** per §3 — deleted as a negative, replaced by the positive Test A; garbage half already lives inside the canary test and stays |
| Tripwire `no_route_registration_exists_anywhere_in_lib_rs` in `console_login_handler/tests.rs` | **REMOVED** — it was designed to break here (P-02 SUMMARY: "P-03 removes it anyway"; its own comment: "P-03's registration must break this test, and P-03's first edit is to remove it"). Removal is the slice's first edit, and the removal commit message must note the tripwire did its job |
| All other `console_login_handler` offline tests (44) | **Survive unchanged** — they drive the handlers directly, registration is orthogonal. The adapter gets its own new offline tests (extraction-failure → zero resolution-path effects; missing inputs → defensive 503) |
| `cookie_auth` offline suite (33) | **Survive unchanged** — orthogonal layer |
| Composition fixture (`console_login_http_composition`) | **Survives unchanged** — regression floor for the runtime composition. It is NOT re-run as acceptance for this slice's production claims (its ceiling is documented in §4.1) but must keep passing as a suite gate |

---

## 6. D-01 point 2 (login-issuance disabled enforcement + record_login) — the honest deferral decision

**Decision: NOT in this slice. Follow-on slice.**

The P-05 plan assigned this to "the P-03-window slice" — a window, not a
point. Evaluating whether THIS slice is that window, on dependency and
evidence structure:

1. **What D-01 point 2 actually requires:**
   - Enforcement: a disabled principal completing the OIDC flow is refused at
     session creation — no session row, wire 403 `LOGIN_DENIED`.
   - The wiring point is inside `ConsoleLoginRuntime::complete` between token
     validation and `create_from_validated_id_token` — or equivalently inside
     the store facade. The principal is available post-validation
     (`ValidatedIdToken::principal()`). The check itself is one store read of
     `of_user.disabled_at` by principal id — `read_disabled_in` exists but is
     `pub(crate)` inside the storage crate and tied to the decision
     transaction; a production issuance-side read needs either a new public
     storage seam or reuse of an existing one (UNVERIFIED whether any public
     read exists — `record_login` is write-only; likely a new seam is needed,
     which means a **storage-crate diff**, which this slice otherwise
     completely avoids).
   - `record_login` wiring: the matrix's D-03 analysis ties the semantics to
     whether login issuance writes `of_user` rows (otherwise no row ever
     exists to be disabled, making the check vacuous for first-time users —
     actually NOT vacuous for the break-glass path, since operators write rows
     directly; but vacuous in the designed flow). Wiring `record_login` means:
     deciding where it sits (per successful issuance — `LoginRecorder`
     rate-limiting is designed for hot request paths, not issuance, so
     possibly raw `record_login` per login — a write per completed login is
     correct and cheap), ordering it relative to session creation (before?
     same transaction? **the session insert and the user-row upsert are two
     independent store transactions today** — coherence question the
     adjudication did NOT cover because issuance was out of its scope), and
     the failure semantics (record_login fails — does the login fail? That is
     a new failure coupling on the login path requiring owner-visible
     adjudication: fail-closed would make `of_user` store health a login
     dependency; fail-open makes bookkeeping lossy).
2. **Dependency direction argues inclusion is wrong HERE:** this slice's
   evidence core is route registration + the listener matrix. D-01 point 2's
   evidence core is a storage-coherence + failure-semantics design pair plus
   HTTP evidence that rides ON this slice's routes. It depends on this slice
   (the callback path must be live for end-to-end evidence); this slice does
   not depend on it. Including it would (a) add a storage-crate diff to a
   server/binary-only slice, (b) add an unadjudicated failure-semantics
   decision (record_login failure coupling) that the matrix explicitly leaves
   as implementation design but that deserves the same careful treatment D-03
   got, (c) expand the review surface of the highest-scrutiny slice so far by
   a second independent security concern — exactly the scope-bleed failure
   mode the scoping map §4 warns about ("the security surface punishes
   batching").
3. **Cost of deferral is low and bounded:** the follow-on slice is small and
   well-shaped: storage seam + enforcement wiring + record_login placement
   adjudication + HTTP evidence riding the now-live routes. The matrix does
   not gate anything else on D-01 point 2 (P-05's per-request enforcement is
   already live; the break-glass actuation path does not need issuance-side
   wiring; P-13/P-14 are far). The one true cost: the activation validation
   matrix cannot close until it lands — but it cannot close for a dozen other
   reasons anyway.
4. **What this slice DOES deliver toward it:** the live callback path and the
   production evidence vehicle — exactly the "evidence becomes real" substrate
   the P-05 plan named as the reason for the P-03-window placement.

Required honesty note in the follow-on's favor, recorded here so it is not
re-litigated: the alternative reading of the P-05 plan ("whichever comes
first" — P-02/P-03 slice) does not compel THIS slice; it permits it. The
per-request enforcement being live means the disabled feature is not absent
from the system — only its issuance-side third is pending.

---

## 7. TDD ordering, file inventory, verification gates, review protocol

### 7.1 File inventory (exact)

| File | Change |
|---|---|
| `crates/ontoforge-server/src/lib.rs` | **MODIFIED** — `console_login_client_secret` field on `ServerHost` (type `Option<ConsoleSecretInputs>`), initialized `None` in `new()`; conditional route registration in `serve_initialized` gated on `console_login_assembly.runtime().is_some()`; zero other router changes |
| `crates/ontoforge-server/src/console_login_secret.rs` | **MODIFIED** — add `ConsoleSecretInputs { console, config_dir }` struct (no secret bytes; redacted Debug) |
| `crates/ontoforge-server/src/console_login_handler.rs` | **MODIFIED** — add `callback_adapter` (per-request capture + resolver + delegate); module docs lose the "not route-registered" framing; extraction/mapping/handlers otherwise untouched |
| `crates/ontoforge-server/src/console_login_handler/tests.rs` | **MODIFIED** — tripwire test REMOVED (first edit); new offline tests for `callback_adapter` defensive arms (missing inputs → 503; extraction failure with inputs present → zero resolution effects provable by a counting env lookup indirection — the adapter uses process env in production, so the offline test must instead prove behavioral equivalence: extraction failure response identical whether inputs are present or absent) |
| `crates/ontoforge/src/serve.rs` | **MODIFIED** — populate `host.console_login_client_secret` iff assembly is Complete (evaluated before the move); imports; zero validation reordering |
| `crates/ontoforge/tests/console_login_startup.rs` | **MODIFIED** — E-02 re-expression (§4.4), E-03 flip (§3), new C1 404 test |
| `crates/ontoforge/tests/console_login_activation.rs` | **NEW** — the production activation evidence matrix (§4.3), `#[ignore]`d manual fixture style exactly like the composition tests |
| `crates/ontoforge/tests/data/console_login_production.py` | **NEW** — Python driver forked from `console_login_http_composition.py` (build/launch half targets the binary crate; TLS/counting/scaffolding halves carried verbatim) |
| Storage/auth/engine crates | **ZERO DIFF** — no new seams needed for this slice |
| `crates/ontoforge-server/tests/console_login_http_composition.rs` + its Python driver | **UNTOUCHED** — regression floor |
| `cookie_auth.rs` / `context.rs` | **UNTOUCHED** — orthogonal |

### 7.2 Ordering (TDD-calibrated for this slice's nature)

This slice is wiring + evidence, not algorithmic novelty. Order:

1. **Remove the tripwire** (its designed death). Commit shape: this is the
   first edit — small, deliberate, recorded.
2. **RED: re-expressed negative tests first.** Rewrite the discovery-only
   E-02 test and write the C1 test against the CURRENT build: both should
   PASS IMMEDIATELY (404 is today's behavior) — they are floor pins, and if
   they fail the fixture is wrong. The C4 activation assertions (routes live)
   do not exist yet.
3. **Implement registration + host field + serve wiring** (small mechanical
   diff). The re-expressed tests must STAY green (discovery-only still 404s —
   this is the gating proof, the single most important regression of the
   slice: registration did not leak into C2).
4. **RED→GREEN: adapter offline tests** — write against the unimplemented
   adapter, implement, flip.
5. **Build the activation test + Python driver; capture listener evidence in
   the open window** (§4.5 sequencing). Iterate RED/GREEN against the real
   listener.
6. **E-03 flip rewrite** in `console_login_startup.rs` — written after the
   activation evidence exists so the positive assertions are pinned against
   observed reality rather than assumed shapes (e.g. the exact success status
   of the protected route, §3.2).
7. Full offline gates; fmt/clippy; independent review.

### 7.3 Verification gates

Offline / always-runnable:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings   # or scoped per project idiom
cargo test -p ontoforge-server --lib                     # handler suite incl. new adapter tests
cargo test -p ontoforge-server --test cookie_auth        # untouched, must pass
cargo test -p ontoforge-auth                             # zero-diff tripwire
cargo test -p ontoforge-storage --features sqlite        # zero-diff tripwire
```

Listener-dependent (window discipline of §4.5):

```bash
cargo test -p ontoforge --test console_login_startup     # re-expressed + flip + C1 rows
python crates/ontoforge/tests/data/console_login_production.py   # activation matrix + exact counts
python crates/ontoforge-server/tests/data/console_login_http_composition.py  # regression floor
```

Plus grep-level structural pins:

- zero hits for `client_secret` resolution at startup: the existing canary
  assertions inside startup tests cover behaviorally; no new grep pin needed.
- `rg "/api/auth/login" crates/ontoforge-server/src/lib.rs` — exactly one hit
  (the registration). Inverse pin: `rg "api/auth" crates/ontoforge-server/src/lib.rs`
  count exactly 2 lines (both registrations) — guards against accidental
  duplication or logout/session preemptive registration (P-09/P-10 territory
  must NOT leak in).

### 7.4 Review protocol

B3H-weight, same as P-05 slice 1 — this is the activation of the security
surface. Independent review before acceptance, cold-read against: the scoping
map P-03 acceptance verbatim, matrix rows M-01..M-13/N-01/X-01/X-02/X-03/X-06,
this plan's §1 gating rationale and §4 evidence design. Reviewer checklist
minimum:

1. **Gating structural proof** — registration keyed on assembly outcome only;
   nothing keys on `[console]` presence; no middleware-gated alternative
   crept in.
2. **Resolver seam fidelity** — capture per request; zero resolution on
   extraction failure/rejection by construction; inputs populated iff
   Complete; file-branch deferred-resolution evidence honestly interpreted.
3. **No negative-space regression** — every §5 disposition row honored;
   tripwire removed and ONLY removed; E-02 re-expression genuinely inverts
   the strictness guard; the discovery-only 404 evidence is non-vacuous.
4. **Evidence honesty** — every acceptance element of the scoping-map
   verbatim quote either has real-listener evidence in the ledger or an
   explicit, reviewed substitution/blocked record. Exact counts interpreted
   per-run, never assumed.
5. **Deferral honesty** — §6's D-01 deferral carried verbatim into the
   SUMMARY's deferral inventory; no half-landed record_login wiring.
6. **No scope bleed** — zero diff in storage/auth/engine; no logout/session
   routes; no CSRF surface; no no-store sweep beyond what the composer
   already does (P-08 territory untouched); composer constants untouched
   (P-04 already locked them — this slice must not re-edit).
7. B3i02 disposition — every listener flake either dispositioned per the
   debug record or the evidence captured; no silent retries.

---

## 8. Collision check — shared-file risk with in-flight work

Verified against the working tree (2026-12-03, branch
`gsd/phase-13-admin-console-contract`, zero commits ahead of main — the entire
phase is uncommitted working-tree state):

- `crates/ontoforge-server/src/lib.rs`, `crates/ontoforge/src/serve.rs`,
  `crates/ontoforge-server/src/context.rs` already carry uncommitted
  modifications — but those modifications ARE the phase-13 slices themselves
  (P-01/P-02/P-05 landed as working-tree edits). There is no parallel branch
  or competing slice touching these files: progress.md shows the critical
  path is linear here — P-06 closed, P-05 slice 1 accepted, and **this slice
  is the only active implementation work**. No other quick task directory for
  261203 exists.
- **Hot-spot awareness nonetheless:** this slice edits the same regions P-05
  slice 2 (the listener-dependent HTTP evidence matrix) will care about.
  P-05 slice 2 is NOT in flight (its blocking dependency was this slice's
  routes for flow-issued sessions). Sequencing note for the coordinator: do
  not start P-05 slice 2 until this slice lands; conversely this slice must
  not attempt to close P-05's matrix rows beyond the two cheap opportunistic
  assertions in §4.3 rows 10-11 (flow-issued cookie on protected route + MCP
  gate) — the full S-15/S-21..S-25 matrix is P-05 slice 2's, and this slice's
  SUMMARY must say so.
- File-ownership conflicts inside the slice: none — the server-crate edits
  and binary-crate tests are one implementation unit by the same executor,
  per the Slice A grouping rationale.

---

## 9. Risks and honest cost notes

- **The window may close.** All listener evidence is sequenced first; if the
  flake returns mid-slice, the b3i02 protocol governs — disposition recorded,
  never silent retry, never re-addressing. The offline core (registration
  correctness, adapter, re-expressed negative pins) is window-independent and
  constitutes the mergeable minimum; but the scoping-map acceptance is
  explicitly real-listener-shaped, so a fully-blocked window means the slice
  CANNOT be accepted — only the offline portion lands as partial progress.
  Owner should know this before execution starts.
- **Happy-path scope is real but bounded.** The port cost is mostly mechanical
  (fixture surgery + helper copies). The alternative — deferring all positive
  flow evidence — would leave this slice claiming "route registration" with
  only negative evidence, which is exactly the evidence-poor shape the program
  exists to avoid. The decision-A overlap and downstream-failure rows come
  nearly free once the vehicle exists.
- **`Max-Age` provenance assertion needs a non-default TTL** — use 300s in
  the activation fixture config (the composition fixture's 60s coincided with
  the policy floor, weakening its provenance proof; here the configured TTL
  must differ from any floor so equality is meaningful). Verify pending
  policy bounds admit 300 (floor 60, ceiling 1800 per the malformed-config
  test corpus — yes).
- **reqwest availability in the binary crate's dev-dependencies** — the
  startup tests use raw TCP; the activation test wants a real HTTP client for
  redirect/cookie handling fidelity. UNVERIFIED whether `ontoforge`'s
  Cargo.toml dev-deps include reqwest (§10); if absent, adding it as a
  dev-dependency is acceptable (test-only, already in the workspace tree) or
  fall back to extended `raw_get` parsing — decide at implementation, record
  in SUMMARY.
- **The file-branch secret fixture** (§4.3 step 7) performs synchronous file
  I/O inside async resolution — the P-01 forward risk. For the evidence slice
  this is fine (it is exactly what production would do); the capacity/tail
  note stays tracked for P-11/P-13, not re-litigated here.
- **Exact-counts interpretation** must be written per the actual flow shape:
  the token count depends on how many consumed non-denied attempts the test
  drives (steps 4 + 5's second login completion + the downstream-failure
  attempt, minus the denied attempt which performs no token exchange). The
  implementer must derive the expected counts FROM THE TEST SCRIPT before
  running and pin them in the Python driver's final assertion — never adjust
  expectations to observed counts post hoc.

## 10. UNVERIFIED items

1. Whether the seeded aviation fixture serves `GET /api/objects/Airport/BER`
   with a body/200 or the fail-closed not-found shape for an authenticated
   principal — affects only the exact positive assertion constant in §3.2,
   not its structure (pin against observed reality per §7.2 step 6).
2. Whether `crates/ontoforge/Cargo.toml` dev-dependencies include reqwest
   (§9). The composition fixture's helper logic can be ported regardless.
3. Exact divergence surface between the composition Python driver and the
   needed production driver beyond the build/launch half — the TLS, counting
   and staging halves were read and port cleanly; minor scaffolding
   differences (env passed to child, cwd) will be resolved at implementation
   and recorded.
4. `has_valid_client_secret_ref` revalidation timing inside
   `ConsoleSecretReference::capture` is per-request in this design — same as
   the fixture; no semantic change, but the reviewer should confirm the
   capture-per-request cost (pure struct copies) is truly negligible. It is
   two `Option<String>` clones per callback.
5. Whether `ConsoleConfig` derives `Clone` — inferred from fixture usage
   (`config.console.clone().expect(...)` at composition line 602) but not
   read at the derive site. If it does not, the fallback is storing the
   parsed `ServerConfig`'s console section reconstruction or adding the
   derive (engine-crate diff — the only contemplated engine touch; prefer
   the derive if needed, it is a data-bearing config struct).
6. Whether `BrowserSessionPolicy` TTL `ttl_seconds = 300` in the pending
   config interacts with `idle_seconds`/`absolute_seconds` bounds in the
   session policy in any constraining way — they are independent policies
   (pending flow vs session lifecycle), so no interaction is expected; noted
   so the implementer does not "fix" a non-problem.

## 11. Non-goals of this slice

- No D-01 point 2 / record_login wiring (§6 — follow-on slice).
- No logout/session introspection routes (P-09/P-10), no CSRF/Origin
  enforcement (P-07), no `x-of-impersonate` (P-07), no no-store sweep beyond
  the composer (P-08), no purge scheduling (P-12b), no operational rotation
  drill (P-11).
- No changes to the composer constants or error taxonomy — P-04 locked them;
  this slice consumes.
- No re-adjudication of any matrix row; divergences escalate.
- No storage/auth/engine crate diffs (modulo the contingency in §10.5, which
  if triggered must be recorded as a reviewed deviation).
- No closure of P-05's HTTP evidence matrix beyond the two opportunistic
  rows of §4.3 items 10-11 — the S-15/S-21..S-25 matrix is the follow-up
  P-05 slice's.
- No commits — execution-stage versioning follows the project's quick-task
  protocol, not this plan.
- No real IdP, no browser, no TLS termination on the serve listener — the
  fixture's plain-HTTP-to-real-listener shape matches the composition
  fixture's established, accepted boundary posture.
