# B3k02: Request-Proof Startup And Host Ownership

Status: scoped Windows component PASS; native leaf checkpoint PASS after readback.
Approved under standing autonomous research/independent-opinion policy.
Comparison accepted in phase13-B3K-02-DISPOSITION.md; public seams below selected
before tests. No further user prompt: no substantive disagreement.
Baseline409 paths:.tmp-b3k-proof-runtime/source-before.json.

## Contract

ServerHost gains public browser_request_proof:Option<RequestProofPolicy>,
defaultNone in the unchanged five-argument constructor. Document that the field
holds startup material, does not activate authentication, and is not hot reloaded.
Follow existing snapshot-keyring ownership; no new builder or accessor framework.

serve loads optional references with load_request_proof_policy immediately after
the existing snapshot-keyring preflight, before query/auth/dev-key/store/listener.
Omitted section remains None. Configured metadata/file errors return1 with
the existing adapter's static Display:
"request proof policy configuration is invalid" / "request proof policy unavailable".
No raw diagnostics, fallback or generation. Attach owned policy to Host before
Arc sharing/serve. Existing snapshot failure precedence remains.

No handler/middleware consumes the field. No credential/Origin/proof primitive,
definition reload, default dev config or OpenAPI behavior is changed.
OpenAPI export remains independent of configuration. Definition reload never
loads or replaces runtime proof policy. Future policy rotation requires explicit
reconstruction/restart, not a silent file watcher.
Default dev preparation may have earlier effects; explicit-config proof failure
must precede dev key creation. No whole-startup side-effect-free claim.

## Public Tests

Reuse existing browser_session_startup.rs helpers and append request_proof_ tests:
- CLI metadata/file failures have static messages and exit1, before query-key
  failure, dev key generation or edit-store creation. Synthetic missing query
  key provides an early stop even before implementation; do not bind any socket.
- Absence and valid raw32 references progress to the existing missing-query-key
  error, rather than adding a browser-policy requirement or changing files.
- Malformed lengths/missing/directory references reject without rewrite/create.
- Export and definition reload preserve their existing independence, using
  synthetic fixtures and the public CLI/function only.

Reuse session_key_bootstrap.rs helpers for defaultNone and Arc<ServerHost> holding
the loaded policy after file/config changes/deletion. Use the independent
B3j02 proof literal through derive/verify, not key getters/private fields.
All new tests use real files/SQLite, no mocks/private hooks or globals/cwd changes.
No full runtime handoff or live HTTP claim from component checks.
Vertical TDD, actual behavioral RED through existing startup seam before code;
compiler RED/inherited GREEN separate, no manufactured failures.

## Files

Implementation:crates/ontoforge/src/serve.rs; crates/ontoforge-server/src/lib.rs.
Tests:append to crates/ontoforge/tests/browser_session_startup.rs and
crates/ontoforge-server/tests/session_key_bootstrap.rs, preserving prior assertions.
Mechanical additions only (None, or forwarding original field where applicable):
server/tests/action_source_budget.rs; health_trino_it.rs; source_drift.rs;
trino_http_it.rs; unit/tracer.test.rs. No other source/test edits or new Rust files.
Existing test files already exceed200 lines; reuse helpers instead of duplicating
them into new files or unrelated restructuring.
Original CLI unit/serve.test.rs, HTTP assertions/addresses/socket settings stay
byte-identical. No deps/lock, query/auth/store code, production secrets or commits.

## Gates And Evidence

Windows offline/locked:
- CLI browser_session_startup filtered request_proof_ cases only; no old listener
  startup controls or original failed HTTP suite. Show filtered counts honestly.
- Server session_key_bootstrap target (all existing/new non-network cases).
- Auth session_request_proof_file regression only; no repeat broad passed suites.
- CLI/server all-target clippy -Dwarnings, fmt check, strict docs for both.
- Main full bounded diff/receipt review and409-path protected integrity.
Do not execute Trino/PG/HTTP fixtures touched only for field initialization.
No network exchange, WSL lifecycle or platform workaround; B3i02 not passed.

One implementation agent owns nine listed files and new raw receipts only.
Parent owns planning, admission and readback. Return NEEDS_CLARIFICATION on new
semantic ambiguity; parent researches and obtains an unanchored SWE-2 opinion
before choosing. No nested agents or alternate model calls by the worker.
Native task-deliver intent/prompt will precede source edits in isolated native-home.
No full workflow/Phase13/browser/Unix/release acceptance claim.
