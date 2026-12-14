# B3i02: Startup Snapshot-Key Loading And Host Ownership

Status: implemented; acceptance BLOCKED. See13-B3I-02-VERIFICATION.md.
Continuation of existing Phase13. Parent has invoked GSD execute, PWF,
discuss-subtask, codebase-design and TDD; no strategic/new-phase product changes.
Same startup/Host-owned trust-root pattern as query TokenCodec and Authenticator,
no new lifecycle framework; complex-architecture gate skipped for this slice.
No native brainstorming/model-review execution claimed.

## Locked Behavior

HTTP serve config loading computes config_dir as today. Immediately afterwards,
before query signing-key loading, Authenticator/dev-key creation, EditStore::open
and listener bind, explicitly load optional browser_session_keys using accepted
auth::session_keyring_file::load_snapshot_keyring. No section -> None, preserving
existing hosts. Some section -> Some(ring), including decrypt-only/empty rings.
Any metadata/file failure -> static stderr "cannot load browser session snapshot keys"
and exit1. No ID/path/contents/OS diagnostics, generation, fallback or key writes.

Default implicit --dev still runs existing dev::prepare to obtain its config
BEFORE this stage. Do not claim no effects before dev workspace preparation.
Do not change dev scaffolding or introduce snapshot-key generation there.
Explicit --dev+server-config MUST reject bad snapshot keys before dev key creation.
OpenAPI export stays early/independent, no key/config/store requirement added.

Store successful ring by ownership on ServerHost as public
browser_session_keys: Option<SnapshotKeyRing>, consistent with existing public
auth/tokens fields. ServerHost::new keeps its five arguments and defaults field
to None; serve assigns loaded option before Arc::new(host)/serving.
No builder/getter/serialization/copy/trait/global registry/lock/watcher needed.
Serving Arc-host owns immutable SnapshotKeyRing; never read files per request.
Trusted Rust callers can configure fields BEFORE sharing, as existing Host.
This is NOT a type-level ban on trusted programmatic mutation/host replacement.
Field addition DOES require updating existing Rust struct literals, not a
claim of source-compatible struct construction. No published release here.

Restart constructs fresh host/keyring; no implicit config/file reload.
Existing reload CLI only publishes definitions to store, does not change running
Host's bootstrap trust roots or require unused session key files. Keep reload/
dev implementation unchanged. No API/UI setter, Action, cookie/OIDC/CSRF/MCP
credentials, session store binding, epoch/fingerprint, scheduler or auth enablement.

## Public Test Seams

Owner instructed autonomous continuation at existing public seams; main selects:
1. serve::run_with_shutdown: startup ordering, exits, optional compatibility,
   valid relative references, decrypt-only/empty config and export independence;
   does NOT prove browser authentication or restart-restored session identity.
2. Actual CLI child: static diagnostics and reload independence. Bound/kill/join
   ONLY own test child on timeout/error, no unbounded output()/ambient config.
3. ServerHost::new/public owned ring: None default, exact owned material after
   source file/config changes. No private hooks/mocks/watcher/API endpoint.
   File mutation fixture is NOT cross-process persistence or full reload proof.

## Allowed Files And Vertical Sequence

Implementation worker only:
- crates/ontoforge/src/serve.rs
- crates/ontoforge-server/src/lib.rs
- NEW crates/ontoforge/tests/browser_session_startup.rs
- NEW crates/ontoforge-server/tests/session_key_bootstrap.rs
- Mechanical existing literal additions ONLY in server tests:
  unit/tracer.test.rs, trino_http_it.rs, source_drift.rs,
  health_trino_it.rs, action_source_budget.rs.
  Seven literals/five files found. source_drift's wrapper moves original ring
  alongside original auth/tokens; ordinary fixture literals use None.
No other source/dependency/lock/docs/live keys/global-config writes by worker.
Artifact directory NEW .tmp-b3i-startup/worker, parent owns shared planning/gate.

Record immutable exact BEFORE snapshots/absence + all crate Rust/lock hashes.
First optional-startup control fixture must succeed WITHOUT changing production,
so bad-key RED isn't masked by a missing ontology/invalid query fixture.
Then one test -> RED/read -> minimum GREEN; no bulk implementation:
1. Missing configured key causes exit1 before DB/listener. Genuine behavioral RED.
2. Unknown active/duplicate/invalid metadata, wrong lengths/directory, explicit
   dev no key generation; inherited guards may naturally GREEN-on-add, label so.
3. Host None/owned ring field (first missing-field compiler RED allowed), add
   minimal field/default and mechanical literals only, retain successful CLI ring.
4. Host ownership across fixture file replacement, successful optional/active/
   decrypt-only/empty startup; stderr canaries, no snapshot-file creation/writes.
5. Export unaffected; actual reload with unused missing key file still succeeds.
No speculative future behavior, fake RED mutation or all-green TDD claim.
All assertions static/boolean for key material/reference canaries.
No global cwd/env mutation, no detached test actors or unbounded child process.

## Narrow Gates And Evidence

All Cargo offline/locked; child env removes ONTOFORGE_PG_URL. New two targets,
existing CLI lib serve tests (discover exact filter), existing CLI cli_reload,
affected server source_drift/action_source_budget/tracer lib tests (discover),
and affected server health_lifecycle_it as needed for Host lifetime.
All-target clippy-Dwarnings for CLI + server, fmtallcheck, diffcheck INCLUDING
new-file whitespace/integrity, source scope hashes. Ignored Trino/PG targets
compile via clippy, NOT executed. No broad workspace/full crypto/Linux/cache work.
Direct child exits/argv/stdout/stderr/discovery per job in immutable new files.
Bounded complete diff/source manifest and concise truthful cycle ledger for lead.
No native completion, COMPLETE, staging/commit/push or shared planning by worker.
Parent reads raw/source then accepts scoped native functional checkpoint only.
Historical/T3/M2/simplifier/full-phase-UAT gaps remain open.
