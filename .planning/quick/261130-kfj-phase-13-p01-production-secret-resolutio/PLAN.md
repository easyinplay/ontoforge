# 261130-kfj: Phase 13 P-01 — Production Deferred Client-Secret Resolution

Status: executor-ready implementation plan — no edits made during planning; the
executor performs RED → GREEN in the order specified below. Existing worktree
required. Branch context `gsd/phase-13-admin-console-contract` already carries
uncommitted Phase-13 groundwork; this task stays strictly additive inside that
scope and produces no commit of its own (final commit/PR remains the milestone
owner's decision, as with every preceding quick task in this chain).

Scope is exactly the P-01 boundary the scoping map locks (`261130-gxf` Tier 1,
lines 98–117): **a production resolver binding `complete()`'s `resolve_secret`
one-shot closure to the configured `[console]` reference, reading secret
material only when the runtime consumes a valid pending attempt — never at
startup, never on malformed/unbound/replayed callbacks — built and unit-tested
in isolation.** No wiring, no handler work, no route registration.

## Inputs read before authoring this plan (verbatim line citations)

- `.planning/quick/261130-gxf-phase-13-scope-production-activation-gat/PLAN.md`
  lines 98–117 — the P-01 statement, acceptance shape ("unit evidence that a
  consumed callback triggers exactly one resolution; rejected-before-consumption
  callbacks trigger zero reads (canary file/env); malformed reference yields
  the closed error; no secret bytes in any output"), and the verified fact that
  the only resolvers in the tree are test closures.
- `.planning/quick/261130-hmp-phase-13-p00-target-state-matrix-lock/PLAN.md` —
  **E-08** (`CredentialUnavailable` → 503 `LOGIN_UNAVAILABLE`; "redaction
  extends to the reference itself — … the body cannot even name the env var;
  the shared static body satisfies this by construction"), **E-10** rationale
  (operator misconfiguration "operator-diagnosable through server-side logs,
  which are outside the redaction boundary"), §3.3 (the 503 bucket is
  indistinguishable within itself).
- `.planning/phases/13-admin-console-contract/13-B3N-STARTUP-HTTP-BOUNDARY.md`
  line 17 — "bind secret lookup to the configured reference and delay
  resolution until the runtime consumes a valid pending attempt. Keep internal
  errors and credential references out of responses."
- `crates/ontoforge-server/src/console_login.rs` — `complete()` signature
  (lines 349–356: `resolve_secret: impl FnOnce() -> Option<ConsoleClientSecret>
  + Send`); the strict ordering inside `complete()`: policy gate (357–358) →
  `consume_at` (360–366) → `resolve_secret()` invocation (367) → all downstream
  async work; `drop(secret)` at line 382 immediately after
  `build_token_request`; verified **no early return exists between consumption
  and resolution** (the `return`s at 327/358 are both pre-consumption).
- `crates/ontoforge-auth/src/pending_login.rs` lines 150–179 — `consume_at`
  checks binding then removes the record under one exclusive lock: replay
  rejection is structural, so exactly-once resolution is a theorem, not a
  statistical observation.
- `crates/ontoforge-auth/src/console_discovery.rs` line 32 —
  `pub use secrecy::SecretString as ConsoleClientSecret;` — the type is a bare
  alias, not a wrapper.
- `crates/ontoforge-auth/src/console_discovery/token_request.rs` lines 78–139 —
  `build_token_request` takes `&SecretString`; secret bytes are form-encoded
  into the request body or Basic header in-memory; nothing is logged.
- `crates/ontoforge-engine/src/config.rs` — the existing generic resolver
  `resolve_secret` (lines 1400–1447) with `EnvLookup` inversion (1391–1393:
  "The library never reads the process environment itself; the CLI passes the
  real lookup and tests pass a fixed map"); env branch reads at call time
  (1410–1417); file branch reads at call time through `read_limited` with
  `follow_links = true`, ≤ 64 KiB, one trailing `\n`/`\r\n` stripped, empty and
  invalid UTF-8 rejected (1419–1442); `ConfigError.message` is public
  (678–682) and its class contract is documented (674–675: "Texts name keys,
  variables and paths, never secret values"); the two nondeterministic
  filesystem-error texts (743–749 `read_error` `kind.to_string()`, and the
  not-found/UTF-8/empty texts that embed the operator-owned path).
- `crates/ontoforge-schema/src/loader/mod.rs` lines 211–238 — `read_limited`
  semantics: regular-file enforcement, bounded read, `follow_links = true`
  documented as deliberate for deployer-supplied paths "because Kubernetes
  mounts secrets and config maps as symbolic links" (lines 206–210).
- `crates/ontoforge-server/src/console_login/tests.rs` — the existing
  consumption-ordering evidence (`wrong_binding_precedes_all_external_work_and_cannot_cancel_the_attempt`,
  lines 232–340): `now_or_never` proving rejection completes synchronously, a
  panicking resolver proving zero invocations on rejection, a counting resolver
  proving exactly one invocation on a consumed attempt, the policy-mismatch
  gate, and the `probe_complete_future_is_send` compile-time `Send` probe
  (396–414). Also: `partial_configurations()` is a **5-element** array
  (line 60) consumed by two tests.
- `crates/ontoforge-server/tests/console_login_loopback.rs` lines 326–331 and
  `crates/ontoforge-server/tests/console_login_http_composition.rs` lines
  307–313 — the two test-only resolvers, both `|| Some(SecretString::from(
  env::var(secret_env).expect("fixture must pass the synthetic secret")))`:
  process-env reads at consumption time, no file variant, panic instead of
  `None` on absence.
- `crates/ontoforge/src/serve.rs` — config load path (`load_server`, line 93;
  `dir` = config parent, lines 97–100); the assembly block (134–166) that
  performs **no** secret resolution today; host field assignment (300–303);
  the process-env idiom `&|name| std::env::var(name).ok()` (lines 251/260)
  used only for Trino engine secrets. **None of this is touched by P-01** —
  it is recorded here solely as the wiring context P-02/P-03 will use.
- `crates/ontoforge/tests/console_login_startup.rs` — the `UNREAD_SECRET_CANARY`
  idiom: config references a secret file that must never be created/read;
  assertions at lines 266, 326, 347, 368, 871 (`!f.root.join("UNREAD_SECRET_CANARY").exists()`).
  P-01 extends this technique into the request path with an inverted polarity
  (see "Canary design" below).
- `Cargo.lock` — `secrecy 0.10.3` (line 3177), `zeroize 1.9.1` (line 4745):
  the secrecy wrapper already zeroizes on drop; **no additional zeroizing
  wrapper type is needed or introduced** (verified answer to the construction
  question: `SecretString::from(String)` is the whole of it, and the engine
  resolver already returns exactly this type).
- `crates/ontoforge-server/src/lib.rs` lines 20–35 — module inventory;
  `console_login` and `console_login_response` are the existing console
  modules; `ServerHost.console_login_assembly` (line 53) is the unrouted
  owner of the assembly.
- `crates/ontoforge-server/Cargo.toml` — `secrecy` is currently a
  **dev-dependency only**; the resolver implementation must not require
  promoting it (see "Module placement" below — it does not).
- `.planning/quick/261130-il7-phase-13-p04-response-contract-lock/SUMMARY.md` —
  P-04 is **complete**: the fixture adapter now maps the infrastructure bucket
  (including `CredentialUnavailable`) to 503 via the wildcard arm, with
  per-variant E-row comment anchors. P-01 composes with that state as-is.

## The one decision this plan must make explicit: what may appear in server-side operator logs

**Locked decision: the resolver itself logs nothing, ever — it is a pure
function returning `Option`; the *type* of the resolution failure (env-backed
vs file-backed, never the path, never the bytes, never the material) is
permitted in future server-side operator logs; the file path is not.**

Justification, grounded in the matrix and the boundary document rather than
preference:

1. **The wire boundary is already closed without any help from the resolver.**
   E-08's redaction is satisfied by construction: `complete()` collapses every
   resolution failure into the closed `CredentialUnavailable` variant
   (`console_login.rs:367` — `.ok_or(ConsoleLoginError::CredentialUnavailable)`),
   and the fixture/production envelopes are static bodies that cannot name
   anything. The resolver cannot leak into a response it never touches. The
   `None`-not-`Result` signature is therefore not a redaction mechanism — it is
   the correct semantic match for a closed error taxonomy: the runtime's only
   behavioral need is "credential or no credential".
2. **Diagnosability is preserved at the right layer.** Matrix E-10's rationale
   accepts infrastructure failures surfacing as generic rejections precisely
   because they are "operator-diagnosable through server-side logs, which are
   outside the redaction boundary". A resolver that collapses every failure to
   silent `None` would make the single most likely production incident
   (operator misconfigures the reference) indistinguishable-from-outside *and
   undiagnosable-from-inside* at the exact moment a login flow is consumed and
   lost. The diagnostic surface must exist — but at the layer that owns a
   logging facility, not inside a pure closure.
3. **The server crate has no logging framework today** (verified: zero
   `tracing`/`log` usage in `ontoforge-server/src`; startup diagnostics are
   `eprintln` in `serve.rs`; nothing exists on the request path). The closure
   is invoked per-request in async context; writing to stderr from inside it
   would be an unstructured, rate-uncontrolled side channel in a crate that
   has deliberately no such channel. P-01 therefore locks the *semantic
   permission*, not a mechanism: when P-02's handler (or a later logging
   slice) attributes failures, it may distinguish **"env-backed reference
   unresolved" from "file-backed reference unresolved"** in operator-facing
   server-side output. The env var *name* additionally may appear — it already
   appears in startup/config diagnostics for the Trino identities through the
   same `ConfigError` texts, so this is the established project posture.
   The **file path may not**: unlike the env var name, which is a pure
   config-key reference in every case, the file path is embedded in
   `read_error`-produced texts alongside nondeterministic OS error strings,
   and the file-backed branch is exactly the branch the matrix's
   secret-in-the-wrong-key paranoia model covers (a paste of the secret into
   `client_secret_file` produces attacker-controlled "path" bytes). Uniformly
   withholding the path costs little (the operator knows their own deployment
   shape) and keeps the rule stateless — no case analysis over which
   `ConfigError` text is safe.
4. **Why the resolver still discards the `ConfigError` rather than returning
   it typed:** the only consumer is `complete()`'s `impl FnOnce() ->
   Option<ConsoleClientSecret> + Send`. A typed error could not be propagated
   even if produced; it would exist solely for logging, and the resolver must
   not log. The diagnostic half therefore belongs to the wiring layer: the
   plan exposes the resolution as two publicly inspectable facts — the
   reference *kind* (env or file) is knowable from config, and the success/
   failure outcome is knowable from the return. P-02 can log
   "console client secret resolution failed (env-backed reference)" without
   ever having seen the secret or the internals. This is recorded here so the
   security reviewer (P-13) evaluates a deliberate decision, not an omission.

## Module placement and exact type signature

**Placement: new module `crates/ontoforge-server/src/console_login_secret.rs`,
public, with unit tests in `crates/ontoforge-server/src/console_login_secret/tests.rs`
(mirroring the `console_login.rs` + `console_login/tests.rs` layout exactly).**

Why the server crate, and why a sibling module:

- The consumer (`ConsoleLoginRuntime::complete`) lives in `ontoforge-server`;
  the resolver is the production binding between host-owned configuration and
  that runtime — the same layer that owns the assembly.
- `ontoforge-engine` is rejected: it owns the *generic* secret primitive, but
  the console-specific binding (which config fields, which redaction posture,
  which closure shape) is a server composition concern. Engine stays untouched.
- `ontoforge-auth` is rejected: it owns the OIDC machinery but has no config
  ownership and no knowledge of `[console]` TOML shape beyond what discovery
  assembly already extracts; putting deployment secret resolution there would
  invert the dependency direction.
- A sibling module rather than growing `console_login.rs`: the runtime module
  is explicitly documented "No HTTP integration" and assembles "without
  credentials" (line 175: "Assembles the runtime without credentials, DNS, or
  HTTP"). Secret resolution is the credential half the runtime deliberately
  does not own. Separation keeps the runtime's inert-assembly audit surface
  unchanged — important because P-02/P-03 review diffs against it.

**Exact public surface (the whole of it — two items):**

```rust
/// Production client-secret resolution for the console login runtime,
/// deferred to the moment a valid pending attempt is consumed.
//  crate-visible docs carry the redaction and deferral contract verbatim.

/// How the resolved reference is backed — for operator-facing attribution
/// only; never serialized, never part of any response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleSecretReferenceKind {
    Environment,
    File,
}

impl ConsoleSecretReference {
    /// The backing kind of the configured reference.
    pub fn kind(&self) -> ConsoleSecretReferenceKind;
}

/// The configured client-secret reference, captured without reading anything.
pub struct ConsoleSecretReference { /* private */ }

impl ConsoleSecretReference {
    /// Captures the configured reference from a validated console registration.
    ///
    /// Pure: performs no environment lookup, no filesystem access, no I/O of
    /// any kind. Returns `None` when the registration's reference pair is not
    /// exactly-one-valid (a state startup validation already excludes — this
    /// is the defense-in-depth copy, not a competing validation).
    pub fn capture(console: &ConsoleConfig) -> Option<Self>;

    /// Binds the reference into the one-shot resolver `complete()` consumes.
    ///
    /// The returned closure performs exactly one resolution attempt per
    /// invocation, at invocation time: the environment is consulted or the
    /// file is read only inside the call, never before. Resolution failure of
    /// any kind yields `None`; no error detail, secret bytes, or resolved
    /// material escapes. `config_dir` and `env` are captured by the closure;
    /// `env` is the caller's lookup inversion — production wiring passes the
    /// process lookup, tests pass controlled maps.
    pub fn resolver(
        self,
        config_dir: Utf8PathBuf,
        env: fn(&str) -> Option<String>,
    ) -> impl FnOnce() -> Option<ConsoleClientSecret> + Send;
}
```

Signature notes the executor must not reinterpret:

- **`env: fn(&str) -> Option<String>`** — a plain function pointer, not the
  engine's `EnvLookup<'a> = &'a dyn Fn(&str) -> Option<String>` trait object.
  Reason: the closure must be `Send` and is stored/moved into async request
  context; a borrowed trait object would tie the closure's lifetime to the
  borrow, fighting the `FnOnce + Send` boundary for zero benefit. A function
  pointer is `Copy + Send + 'static`, trivially satisfies both the production
  use (`std::env::var` adapted) and test injection, and internally adapts to
  the engine's `EnvLookup` at the call site (`&|name| env(name)` — a
  zero-cost closure over a copyable pointer). Trade-off accepted consciously:
  closures capturing state cannot be injected. No test needs that — a fixed
  map is injected through a `'static` leak-free alternative: tests use
  `fn` items or non-capturing closures over `&'static` data. Verified
  sufficient for every test this plan specifies.
- **`ConsoleClientSecret` is `secrecy::SecretString`** (alias,
  `console_discovery.rs:32`). Construction is `SecretString::from(String)` —
  but the resolver never even constructs one directly: the engine's
  `resolve_secret` already returns `Result<SecretString, ConfigError>`, and
  `SecretString` *is* `ConsoleClientSecret`. The implementation is
  structurally: validate the reference pair → capture fields → closure calls
  `ontoforge_engine::config::resolve_secret(env_name, file, &config_dir,
  &lookup)` → `.ok()`. **`secrecy` is NOT promoted to a server-crate
  dependency** — the type is named exclusively through the re-export
  `ontoforge_auth::console_discovery::ConsoleClientSecret`, which the crate
  already imports. Cargo.toml/Cargo.lock unchanged.
- **`camino::Utf8PathBuf`** for `config_dir`: matches how config paths are
  carried in the CLI layer (`serve.rs` uses `Utf8Path`); `camino` is already
  a server-crate dependency. The closure converts at the read site.
- **Exactly-once is structural, not enforced by the resolver.** The closure is
  `FnOnce` — the type system itself prevents a second invocation. The deeper
  guarantee lives one layer down: `consume_at` removes the record atomically
  before the resolver is ever called (`pending_login.rs:175–178`), so a
  replayed callback can never reach resolution. The resolver adds no counter,
  no state, no synchronization — its correctness evidence is *observational*
  (canary counting at the env/file boundary, see below), which is stronger
  than any internal bookkeeping because it measures the actual external
  effect.
- **`capture` revalidates the exactly-one rule.** Config validation already
  enforces it (`has_valid_client_secret_ref`, `config.rs:146–148` — and
  assembly re-checks it at `console_login.rs:230`). `capture` returning
  `Option` is the defense-in-depth copy for caller-constructed DTOs, which
  the config module itself acknowledges exist ("Public DTOs can be
  constructed or mutated without going through TOML",
  `console_discovery.rs:88`). Tests must cover both halves.

## Resolution semantics at consumption time (the behavioral contract)

1. **Env-backed reference** (`client_secret_env`): the environment variable is
   looked up **inside the closure invocation** — never at capture, never at
   assembly, never at startup. Empty value → `None` (engine behavior,
   `config.rs:1411–1414`). Unset → `None`. Non-Unicode → `None` (the
   production lookup `std::env::var` yields `Err(NotUnicode)`, flattened by
   `.ok()` — the same flattening the Trino startup path uses).
2. **File-backed reference** (`client_secret_file`): the file is read inside
   the closure invocation through the engine's exact semantics — joined under
   `config_dir` (absolute paths replace the base per `Path::join`; this is
   inherited engine behavior for deployer-supplied paths and is **not**
   re-adjudicated here — the config file is trusted operator input, and
   Kubernetes-style absolute secret mounts are a legitimate deployment shape),
   `read_limited` with `follow_links = true` (K8s symlink mounts,
   `loader/mod.rs:206–210`), ≤ 64 KiB, regular-file enforced, one trailing
   newline stripped, empty/invalid-UTF-8/unreadable/missing/non-regular/
   oversize → `None`. **Every** failure is the same `None` — the
   indistinguishability is total at the resolver boundary.
3. **Freshness is per-consumption.** A rotated secret (env var changed —
   conceptually; in practice process env is static, so this means: file
   contents replaced) is picked up by the *next consumed login* without
   restart. This is a deliberate feature of consumption-time resolution, not
   an accident: the file branch genuinely re-reads per consumption. Evidence
   test R7 covers it.
4. **Malformed reference pair at capture** (both set, neither set, invalid env
   name shape) → `capture` returns `None` → no resolver exists → no closure
   ever runs. This is distinct from resolution failure: a host that cannot
   even capture is misconfigured in a way startup validation already forbids;
   the `None` here is pure defense-in-depth and is not a runtime error path.

## Canary design — extending `UNREAD_SECRET_CANARY` into the request path

The startup canary is an *absence* assertion: a file that must never come
into existence. Absence proves little about reads in the request path, where
the file legitimately *will* exist and *will* be read — exactly once, at
exactly the right moment. P-01 therefore uses the inverted polarity the
scoping map anticipates ("canary file/env"):

- **File canary (positive counting):** the test secret file is written to
  disk, and after each scenario the test compares **file metadata/content
  checksum plus an external count proxy**. Because Rust cannot intercept
  `std::fs` reads portably, the counting proxy is the injected **env lookup**
  for the env branch, and for the file branch the canary is behavioral +
  structural: (a) *behavioral* — file contents are mutated between scenarios
  (canary values `CANARY_V1`/`CANARY_V2`), so which read happened when is
  observable in which secret reaches `build_token_request`… except the tests
  cannot observe the token request without a provider. **Therefore the file
  branch canary is indirect but exact:** the resolver is invoked through
  `complete()` in rejection scenarios where consumption fails — if the file
  were read in those scenarios, the only observable consequence would be
  none, since the read leaves no trace in-process. This is precisely why the
  zero-read evidence for the file branch is **structural, not behavioral**:
  see (b).
- **Structural zero-read proof (both branches):** the ordering inside
  `complete()` is fixed and branchless — policy gate → `consume_at` →
  `resolve_secret()`. The existing unit test
  (`console_login/tests.rs:289–325`) already proves with `now_or_never` +
  panic-resolver that rejection completes synchronously *without the resolver
  being invoked at all*. P-01's evidence extends this: the **production
  resolver** (not a panic mock) is passed in the same rejection scenarios,
  wrapped in a counting decorator (test-only closure that increments a
  counter and delegates to the production closure). Zero increments across
  wrong-browser/malformed-state/replayed/policy-mismatch scenarios proves the
  production resolver — the real one, with its real env/file semantics — is
  never invoked pre-consumption. Because the resolver is a pure function with
  no other entry point, "never invoked" *is* "zero reads": the only way the
  resolver reads anything is by being called.
- **Env canary (positive counting):** the injected `fn` lookup increments a
  counter behind interior mutability (`static AtomicUsize` in the test, or
  thread-local — see executor note) and delegates to a fixed map. One
  consumed-callback scenario → counter increments exactly once per closure
  invocation (the engine resolver calls the lookup exactly once per call —
  verified `config.rs:1410`: single `env(name)` site). Rejection scenarios →
  counter unchanged.
- **Reopened exactly-once at the runtime level:** the consumed-attempt
  scenario invokes `complete()` once (resolver invoked once, counter +1) and
  then replays the same state/binding — replay is `CallbackRejected`
  (structural, record removed) with **zero additional counter increments**.
  This is the request-path mirror of the startup canary's promise, now
  covering the exact property P-01 names: *consumed → exactly one resolution;
  rejected-before-consumption → zero reads*.

Executor note on counting: the injected lookup is a `fn` pointer, so it
cannot capture test-local state. Use a `static` `AtomicUsize` per test binary
plus test serialization (`#[test]` fns in one file run multi-threaded —
either use one counter per test with distinct `static`s, or funnel through
one counter and run the counting-sensitive assertions in a single test).
**The simpler correct shape: one integration-style unit test that runs the
scenarios sequentially within one `#[test]` body, using one `static`
counter.** This avoids parallelism hazards entirely and matches the existing
`wrong_binding_precedes…` test's sequential style.

## TDD ordering (mandatory)

This slice is a **new** module with no existing behavior to fail against, so
RED evidence is behavioral-absence evidence, captured the same way `261127-wic`
handled new-surface TDD: the tests are written first against a module that
does not yet exist (compile failure of the test target is the RED state,
captured as cargo output), then the module is built to green. The executor
must not invert this order.

### Step RED-1 — test file first, compile failure as RED evidence

Create `crates/ontoforge-server/src/console_login_secret/tests.rs` with the
full test battery below, and wire `mod tests;` plus the public module
declaration `pub mod console_login_secret;` into `lib.rs` **with no
implementation file** — or, to keep the tree compiling for unrelated work,
the executor may create `console_login_secret.rs` containing only the doc
comment and no items. Either way the test file does not compile (unresolved
imports). Capture `cargo test -p ontoforge-server console_login_secret
--offline 2>&1` output showing the compile failure as RED evidence. This is
the honest RED shape for additive modules; do not fake it by writing the
implementation first and deleting it.

Test battery (names are locks — the reviewer greps them):

In `console_login_secret/tests.rs`:

- **R1 `capture_binds_exactly_one_valid_reference`:** capture succeeds for a
  valid env-backed config and a valid file-backed config; `kind()` reports
  `Environment`/`File` respectively. Capture returns `None` for: both
  references set; neither set; env name with invalid shape (`"not a name"`
  with a space — invalid per `is_env_name`). Construction performs zero I/O:
  execute capture in an empty tempdir with the file reference pointing at a
  nonexistent file and the env var unset — capture still succeeds (proof the
  binding is deferred).
- **R2 `env_resolution_happens_at_invocation_not_before`:** capture + build
  resolver with the env var absent in the injected map → constructing the
  resolver does not panic or fail (it cannot — it is a value). Then invoke
  with the map empty → `None`. Separately: build the resolver when the map is
  empty, then invoke it when the value is present → `Some` — proving the read
  is inside the call. (For a `fn`-injected static map, mutate the map between
  construction and invocation.)
- **R3 `file_resolution_happens_at_invocation_not_before`:** build the
  resolver in an empty tempdir (file absent). Invoke → `None`. Write the file,
  build a *second* resolver — no wait, build nothing: use the **same**
  resolver shape in a fresh invocation context: write `CANARY_V1\n` after
  constructing the resolver but before invoking it → `Some` exposing
  `CANARY_V1` (comparison via `expose_secret()` in test code only). Proves the
  read is at invocation. Then the freshness row (R7).
- **R4 `every_file_failure_is_the_same_none`:** missing file; directory in
  place of the file; file of exactly 64 KiB + 1 byte (oversize); empty file;
  file containing only `\n`; invalid UTF-8 bytes (`[0xFF, 0xFE, 0x41]`); a
  symlink to a nonexistent target — all yield `None`. Valid file with `\r\n`
  terminator and one with `\n` terminator and one with no terminator all
  yield the same material minus exactly one trailing newline (assert the
  stripping contract matches the engine's: one trailing `\r\n` or `\n`
  stripped, nothing more — a file `secret\n\n` resolves to `secret\n`).
- **R5 `resolution_output_is_the_secretstring_and_nothing_else`:** the
  returned `ConsoleClientSecret` exposes exactly the file/env bytes; the
  resolver produces no output of any other kind — assert tempdir contents are
  unchanged post-invocation (no side files), and the closure is consumed
  (compile-time: `FnOnce` — the type-check is part of the assertion, mirroring
  the `probe_complete_future_is_send` idiom: a compile probe asserting the
  returned closure type satisfies `FnOnce() -> Option<ConsoleClientSecret> +
  Send`).
- **R6 `malformed_reference_pairs_capture_none_performs_no_io`:** for each
  malformed pair, `capture` returns `None` *and* a pre-seeded canary file in
  the tempdir is byte-identical before/after (no read side effects observable
  — captures the defensive posture).
- **R7 `file_rotation_is_picked_up_per_invocation`:** invoke once → canary
  V1 reaches the output; replace file contents with V2; a **freshly built**
  resolver (new closure — `FnOnce` is consumed) invoked → V2. (This documents
  per-consumption freshness within the one-shot constraint: each consumed
  login gets its own closure from the wiring layer.)

In `console_login/tests.rs` (extend the existing module — additive only):

- **R8 `production_resolver_is_never_invoked_before_consumption`:** extend the
  wrong-binding/replay/malformed/policy-mismatch scenarios of
  `wrong_binding_precedes_all_external_work_and_cannot_cancel_the_attempt`
  **in a new sibling test** (do not modify the existing test — it is accepted
  evidence): assemble a runtime, drive `complete()` through (a) wrong
  binding, (b) malformed state hex, (c) replay after successful consumption
  setup, (d) policy-mismatched store — each time passing the **production**
  resolver (env-backed, counting-injected lookup) instead of the panic mock.
  Assert `CallbackRejected`/`InvalidConfiguration` as the existing test does,
  and assert the counter is zero throughout. `now_or_never` synchronous-
  completion assertions preserved.
- **R9 `consumed_attempt_invokes_production_resolver_exactly_once`:** a
  legitimately begun attempt consumed through `complete()` with the counting
  production resolver whose lookup returns `None` → error is exactly
  `CredentialUnavailable` (per E-08's variant), counter is exactly 1;
  immediate replay of the same state/binding → `CallbackRejected`, counter
  still exactly 1. This is the exactly-once theorem at runtime level. (No
  provider needed: the flow stops at credential resolution, before any DNS/
  HTTP — the existing test at lines 311–321 already proves this shape with a
  mock; R9 reproduces it with the production article.)
- **R10 `secret_material_and_reference_never_appear_in_error_or_debug_output`:**
  seed the env lookup with canary secret `CANARY_SECRET_BYTES_9f4e`; capture
  the `Display`/`Debug` output of every error produced across R8/R9 scenarios
  plus `format!("{:?}")` of the `ConsoleSecretReference` itself → none
  contains `CANARY_SECRET_BYTES_9f4e`, the env var name, or the file path
  string. `Debug` for `ConsoleSecretReference` must be the redacted idiom
  (assert exact output `"ConsoleSecretReference([redacted])"` — matching
  `ConsoleConfig`/`ConsoleLoginRuntime` precedent).

**Fixture edit (R11) — production resolver adopted into the loopback
evidence:** `crates/ontoforge-server/tests/console_login_loopback.rs` lines
326–331: replace the ad-hoc closure with the production resolver built from
the fixture's own parsed config (`client_secret_env` branch — the fixture
config at lines 71–78 already uses `client_secret_env`). The behavior is
identical (env read at consumption), so the existing end-to-end assertions
hold unchanged — which is exactly the point: the production article now
carries the flow. `console_login_http_composition.rs` lines 307–313 receive
the **same** replacement. Both are test-only files; no production wiring is
created by this. The manual Python fixtures gate the change.

`partial_configurations()` note: if — and only if — the executor needs an
additional partial-assembly mutation for R8/R9 runtime construction (e.g. the
tests assemble with the standard `SETTINGS` fixture which already uses
`client_secret_file = "missing-private-secret"`, fine for rejection scenarios
since resolution never happens), the existing 5-element array is unaffected.
**No modification to `partial_configurations()` is expected** — flag if the
executor finds otherwise.

### Step GREEN-1 — implement the module to green

Create `crates/ontoforge-server/src/console_login_secret.rs` implementing
exactly the public surface above. Implementation constraints:

- Total size target: under 120 lines of non-test code. If it grows beyond
  that, the design is wrong — the module is a binding, not a subsystem.
- The module doc comment states the contract verbatim-in-effect: deferred
  resolution, exactly-once-by-consumption, total failure indistinguishability,
  redaction posture, the operator-log permission decision (copy the locked
  decision from this plan's section above — it is the documentation future
  reviewers read).
- `Debug` for `ConsoleSecretReference` is the redacted idiom. No `Clone`
  needed for the reference beyond what `capture`+`resolver` consume — decide
  by necessity, not symmetry; if unused, omit (karpathy minimal surface).
- Interior composition: `capture` extracts and revalidates
  (`client_secret_env` valid shape XOR `client_secret_file` valid shape);
  `resolver` moves the reference, `config_dir`, and `env` into the closure;
  closure calls `ontoforge_engine::config::resolve_secret(env_name, file,
  &config_dir, &|name| env(name)).ok()`. Nothing else.
- Do not add `tracing`, `log`, `println`, or any output anywhere in the
  module.
- Do not implement `Default`, do not add convenience constructors, do not
  re-export through `console_login.rs` — consumers use
  `ontoforge_server::console_login_secret` directly.

### Step GREEN-2 — fixture adoption + full scoped verification

- Apply the R11 fixture edits. Build both fixtures
  (`cargo test -p ontoforge-server --test console_login_loopback --test
  console_login_http_composition --no-run --offline`).
- Run both manual Python drivers end-to-end and capture evidence:
  - `python crates/ontoforge-server/tests/data/console_login_loopback.py`
  - `python crates/ontoforge-server/tests/data/console_login_http_composition.py`
  Both must exit 0 with their established evidence lines (the composition
  driver's exact connection counts `discovery [1,1,1] token [3,3,3] jwks
  [1,1,1] authorize [0,0,0]` per the il7-locked state).
  **B3i02 flake disposition:** these are real-listener loopback tests on
  Windows; if the 10054-reset flake appears, disposition per
  `.planning/debug/b3i02-windows-http.md` (do not re-address tests, do not
  retry into silence — record).

## Files changing — exact inventory

| File | Edit kind |
|---|---|
| `crates/ontoforge-server/src/console_login_secret.rs` | **new** — module implementation (~120 lines ceiling) |
| `crates/ontoforge-server/src/console_login_secret/tests.rs` | **new** — R1–R7 battery |
| `crates/ontoforge-server/src/console_login/tests.rs` | additive — R8/R9/R10 sibling tests; existing tests untouched |
| `crates/ontoforge-server/src/lib.rs` | one line — `pub mod console_login_secret;` in the module inventory (alphabetical position after `console_login_response`) |
| `crates/ontoforge-server/tests/console_login_loopback.rs` | R11 — swap ad-hoc resolver for production resolver (lines 326–331 region) |
| `crates/ontoforge-server/tests/console_login_http_composition.rs` | R11 — same swap (lines 307–313 region) |

No `Cargo.toml`/`Cargo.lock` change — verified no new dependency is needed
(`camino`, `ontoforge-engine`, `ontoforge-auth` are already server-crate
dependencies; `secrecy` stays dev-only because the type is used through the
auth re-export in production code and directly only in tests, where it is
already available). Nothing under `ontoforge-auth`, `ontoforge-engine`,
`ontoforge-storage`, `ontoforge` (the CLI crate) is touched — **in particular
`serve.rs` is byte-identical before and after this task**.

## Verification gates (scoped, offline, in order)

1. RED evidence captured: compile failure of the test battery against the
   absent/stub module (`cargo test -p ontoforge-server console_login_secret
   --offline` output in the summary).
2. `cargo test -p ontoforge-server console_login_secret --offline` — R1–R7
   green.
3. `cargo test -p ontoforge-server console_login --offline` — R8/R9/R10 plus
   the pre-existing console_login suite green (regression floor).
4. `cargo test -p ontoforge-server --lib --offline` green; `cargo test -p
   ontoforge-server --test console_login_loopback --test
   console_login_http_composition --no-run --offline` — fixtures compile.
5. Both manual Python drivers exit 0 with established evidence (loopback +
   composition, exact connection counts for the latter).
6. `cargo fmt --check -p ontoforge-server` — clean.
7. `cargo clippy -p ontoforge-server --all-targets --offline -- -D warnings` —
   clean.
8. **Independent review** — reviewer who did not write the edits reads the
   scoping map P-01 statement (`261130-gxf` lines 98–117), matrix E-08/E-10,
   and boundary-doc line 17 directly (not this plan's paraphrase) and
   verifies: (a) no read path exists except inside the closure invocation;
   (b) the exactly-once/zero-read evidence actually exercises the production
   resolver, not a mock; (c) failure indistinguishability is total at the
   resolver boundary; (d) nothing logs or prints; (e) the redaction test
   asserts what it claims; (f) no serve.rs/Host/router diff exists.
9. Regression floor: `cargo test -p ontoforge-auth --offline` and `cargo test
   -p ontoforge-engine --offline` green (both crates untouched — tripwire for
   accidental edits), and the startup canary suite `cargo test -p ontoforge
   --test console_login_startup --offline` green (the startup evidence must
   survive — P-01 adds nothing to startup).

No full workspace build required; no PG/Trino/Unix suites. The pre-existing
unrelated `ontoforge-api` OpenAPI snapshot failure (noted in `261127-wic`
SUMMARY) is not a gate here.

## Explicit non-goals

- **No wiring into `serve.rs`, the Host, or any handler** — the resolver is
  built and unit-tested in isolation. The factory is never called from
  production startup code in this slice; P-02/P-03 own the call site. `git
  diff` on `crates/ontoforge/src/` must be empty at task end.
- **No handler work, no route registration, no extractor design** —
  `/api/auth/*` remains unregistered (M-01..M-12 territory unchanged).
- **No modification of `complete()` or any runtime code** — the consumption
  ordering is already correct; P-01 binds to it, it does not repair it.
- **No logging infrastructure** — the operator-log decision is a semantic
  lock only; no `tracing`/`log`/output of any kind in the module.
- **No changes to the engine's `resolve_secret`** — P-01 consumes it exactly
  as-is, including its error texts and path semantics. Tightening file-path
  validation or error-text shape is a separate config-hardening question.
- **No secret caching, memoization, or refresh logic** — freshness emerges
  from per-consumption resolution; nothing is retained.
- **No retry, no fallback** — a resolution failure is terminal for that
  callback (`CredentialUnavailable`, one-shot consumed).
- **No async in the resolver** — the closure is synchronous by `complete()`'s
  contract; file I/O is blocking by design at this scale (≤ 64 KiB, local
  disk, once per consumed login) exactly as the engine's startup reads are.
- **No commit** — consistent with every preceding quick task in this chain.

## Divergence report — where the scoping definition and the code disagree

Four items found during planning, none blocking; the first is the only one a
reviewer could mistake for a scope violation:

1. **R11 stretches the scoping statement's letter to serve its exact intent.**
   The scoping map says "the resolver itself is independent" and the task
   brief says "the resolver is built and unit-tested in isolation … no wiring
   into serve.rs or the Host (that's P-02/P-03), no handler work". Swapping
   the two test-only fixtures' ad-hoc closures for the production resolver is
   *not* wiring into serve.rs or the Host — both files are explicitly
   test-only adapters — but it *is* adoption beyond pure unit isolation.
   Justification: (a) the alternative leaves the production article exercised
   only by synthetic unit tests while two integration fixtures keep exercising
   a parallel implementation that no longer represents production truth —
   exactly the drift shape this project's literal-assertion idiom exists to
   prevent; (b) the loopback fixture's resolver semantics are behaviorally
   identical (env-at-consumption), so the swap is evidence-preserving, not
   evidence-changing; (c) P-13's security review must evaluate "secret
   canaries in the request path" — a resolver exercised in the end-to-end
   flow is materially stronger evidence than one confined to unit tests. If
   the owner disagrees, R11 can be struck without affecting R1–R10 — the
   module stands alone. **Flagged for owner awareness; plan proceeds with
   adoption included.**
2. **The startup canary cannot be extended verbatim — its polarity inverts.**
   The scoping map says "extends the existing `UNREAD_SECRET_CANARY` startup
   evidence into the request path". Verified: the startup canary is an
   *absence-of-file* assertion, meaningful because startup must perform zero
   reads. The request path performs exactly one *legitimate* read, so the
   absence technique does not transfer; the counting-decorator +
   structural-ordering design documented above is the faithful extension.
   This is a technique substitution within the scoping statement's intent
   ("canary file/env"), recorded here so the reviewer does not expect a
   literal absent-file assertion in the request path.
3. **`resolve_secret`'s file-error texts can embed the operator-supplied path
   — and the resolver discards them anyway.** The matrix E-08 note that "the
   body cannot even name the env var" is satisfied by construction at two
   independent layers (the resolver returns bare `None`; the runtime collapses
   to a closed variant). But the *server-side* posture required a decision the
   scoping documents do not make: boundary line 17 constrains only responses.
   The locked decision above (reference kind + env var name permitted in
   future operator logs; file path not) is this plan's adjudication —
   consistent with E-10's "outside the redaction boundary" carve-out and with
   the existing project posture that config errors already name env vars at
   startup. **If the owner wants the stricter reading (kind-only, no names),
   the cost is zero — the resolver logs nothing either way; the decision
   binds only P-02's future attribution.**
4. **`capture`'s revalidation duplicates a check assembly already performs.**
   `ConsoleLoginRuntime::assemble_with_discovery` rejects invalid reference
   pairs at line 230 before any runtime exists. A purist reading says
   `capture` can assume validity. Rejected: the config module itself
   documents caller-constructed DTOs as a first-class input ("Public DTOs can
   be constructed or mutated without going through TOML"), and the resolver's
   whole purpose is to be the production-grade path — defense-in-depth at the
   binding point costs three lines and removes a silent-misuse class. Not a
   disagreement — a deliberate redundancy, recorded so the reviewer does not
   flag it as waste.

Two additional observations, neither blocking, for the owner's awareness:

- **File-reference path semantics are inherited, not adjudicated.** Nothing in
  config validation restricts `client_secret_file` to relative paths (unlike
  the CA references, which have shape checks); absolute paths replace the
  config-dir base per `Path::join`, and symlinks are followed deliberately
  (K8s). This is consistent with deployer-trusted-input semantics and with
  how the Trino/PostgreSQL secrets already resolve. P-01 does not tighten it;
  if hardening is ever desired it belongs in a config-validation slice, not
  here.
- **The `fn` pointer injection cannot capture state** — a conscious trade-off
  documented in the signature notes. If a future consumer needs capturing
  injection (none is known today), the type generalizes to a boxed closure
  with a lifetime or ownership change; that is an additive evolution, not a
  breaking one, because the public surface is consumed positionally by
  `complete()`'s `impl FnOnce` either way.

## Executor handoff notes

- Strict order: RED-1 (test files + compile-failure evidence) → GREEN-1
  (implementation to unit green) → GREEN-2 (fixture adoption + manual drivers)
  → fmt/clippy → independent review. Do not batch RED and GREEN edits.
- Verify before starting that the worktree state matches this plan's
  assumptions: `rg -n "__Host-of_login" crates/ontoforge-server/src/console_login_response.rs`
  must hit (P-04 landed); `git diff --stat crates/ontoforge/src/serve.rs`
  must be empty at task end.
- The four source files and two fixture files named in the inventory are the
  complete edit surface. If implementation reveals a seventh file needing
  modification, stop and surface it rather than editing silently.
- Historical planning docs are immutable snapshots (contract §10): never edit
  prior PLAN/SUMMARY files even where they describe the pre-P-01 state.
- B3i02: real-listener flake disposition follows
  `.planning/debug/b3i02-windows-http.md` — record, never retry into silence.
