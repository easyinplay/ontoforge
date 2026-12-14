# B3i-01: TOML Snapshot-Key References And Explicit Assembly

Status: Interface locked by lead under owner's standing autonomous instruction;
implementation/source/test and native FUNCTIONAL delivery accepted.
Existing Phase13, not a new product/milestone.

## Decisions And Scope

Use established engine-config -> auth-consumer pattern exemplified by
Authenticator::from_config. Engine never imports auth. No new crate/dependency,
trait framework, runtime lifecycle or authentication scheme. Strategic/phase/
complex-architecture gates skipped: existing scope and same dependency pattern.
Subtask discussion performed in main session, not delegated to worker.

Alternative of putting the TOML type in auth and importing into engine creates
a dependency cycle; putting all loading into engine has the same problem.
Select passive engine DTO plus explicit auth file adapter. No external/native
brainstorming execution claimed. Source-based module design uses codebase-design.

TOML (references only, no real keys or file reads during parsing):

```toml
[browser_session_keys]
active_key_id = "current"
[[browser_session_keys.files]]
id = "current"
file = "keys/current.key"
[[browser_session_keys.files]]
id = "previous"
file = "keys/previous.key"
```

Optional ServerConfig.browser_session_keys: Option<BrowserSessionKeysConfig>.
BrowserSessionKeysConfig: active_key_id: Option<String> defaultNone;
files: Vec<SnapshotKeyFileConfig> defaultempty. Each entry id/file required String.
All new DTOs deny_unknown_fields; no Serialize/JSON-schema/UI/API exposure.
Debug for BOTH new DTOs hides all ID/path values (counts/flags okay).
No inline secret/bytes/env/base64 variants. Existing generic TOML syntax
diagnostic policy is NOT broadened into a full raw-input redaction guarantee.
Metadata semantics validated by auth assembly, not duplicated in engine checker.

Public auth module session_keyring_file:
load_snapshot_keyring(&BrowserSessionKeysConfig, &camino::Utf8Path)
 -> Result<SnapshotKeyRing, SnapshotKeyRingFileError>.
Closed static error enum InvalidConfiguration / Unavailable, no wrapped raw
errors, paths, IDs, material or provider output. Only export this small seam.

Before ANY file read: parse every ID via existing SnapshotKeyId::parse, detect
duplicates, parse/check optional active belongs to entries, reject empty file
references. No trim/normalization; no invented key-count cap. Empty/decrypt-only
ring remains legal; never select first key implicitly. Then resolve each file
against config_dir (absolute trusted operator paths permitted) and reuse
load_snapshot_key_file exactly. Any file failure -> Unavailable; no generation,
fallback, ordinary key Vec/String, key writes, env-secret reader or query/dev key.
Keep trusted regular-symlink policy; not a hostile-filesystem sandbox/ACL repair.
Use SnapshotKeyRing::new for final registry. No material read/logging outside
SecretBox; collection holds SnapshotKey ownership, not plaintext copies.

## Execution And Test Seams

Scope only engine/src/config.rs, auth/src/lib.rs,
new auth/src/session_keyring_file.rs, new engine/tests/browser_session_key_config.rs,
new auth/tests/session_keyring_file.rs. No serve/dev/reload, store, routes,
OpenAPI, SQL, CLI activation, runtime purge, epoch/fingerprint or policy wiring.
No dependencies/lock changes, real deployment files, model/network/global settings.

Owner approved public-seam testing/autonomous implementation; main selects
parse_server_config plus load_snapshot_keyring/resulting registry methods.
No test hooks, private-access tests, filesystem mocks or global cwd changes.
Worker owns NEW .tmp-b3i-keyring/ artifacts only; parent owns shared planning/gate.
Snapshot all touched files/absence before edits; immutable named raw logs,
direct child returncodes/discovery; no tee/$? inference, no overwritten evidence.

Vertical sequence (one test -> minimum implementation -> next):
1. Valid reference TOML through parse_server_config: behavioral unknown-field
   RED before DTO/field, then minimum GREEN; omission optional.
2. DTO Debug canaries before redacted Debug; strict unknown/inline rejection
   and default-empty coverage may naturally GREEN-on-add, label honestly.
3. Public relative-path load/active selection: first module compile RED allowed,
   then minimum GREEN with distinct literal32-byte synthetic material.
4. Multi-key/decrypt-only/empty and absolute path selection, fail-closed file
   failures (missing, directory,31/33bytes), no file creation/overwrites.
5. Invalid ID/duplicate/unknown active/empty file; precedence fixture with
   nonexistent first file + later bad metadata proves full preflight. Add test
   BEFORE preflight implementation; no speculative batch of future tests/code.
6. Errors/Debug static canaries, no material/path dumps on assertion failures.
   Retain exact natural-green labels; don't manufacture RED by breaking code.

Final narrow gates: both NEW integration targets, existing engine server_config
target, existing auth session_keys and session_key_file targets, affected
engine/auth all-target clippy -Dwarnings, fmt --all --check, git diff --check.
All cargo offline/locked, remove ONTOFORGE_PG_URL in childenv. No broad workspace/
OIDC/PG/full crypto reruns or Linux cache rebuild required for this slice.
Full bounded diff/source hashes/job receipt table for lead readback.
Parent completes native FUNCTIONAL unit only after actual raw/source inspection.
No code-simplifier/native brainstorming/model-review/strict process claim.

## Acceptance Limits

Configuration can be parsed and explicitly assembled in tests/callers; no
production caller is wired here. Presence DOES NOT enable cookie login or new
authentication. Bootstrap startup enforcement/integration is a later task.
H4/Unix accepted evidence unchanged; historical/T3/M2/simplifier gaps OPEN.
No commit/push, full Phase13/UAT, release, deployment or complete login claim.
