# Model Gateway Credential Incident

Status: OWNER ACCEPTED CONTINUATION WITHOUT ROTATION. Not remediated/erased.
Recorded: 2026-11-15T15:28:54Z (UTC observation, not an established first-spill time).
No credential value, prefix, hash or length belongs in this record.

## Confirmed Scope

During the stage2 runtime check, a provider-block sed read was piped through tee,
contrary to the explicit non-sensitive-field whitelist. It wrote the configured
model gateway bearer token into
`.tmp-b3h-revoke/delivery-runtime/stage2/codex-home-schema.txt` and emitted it in the
tool response received by the execution model. This was a credential disclosure,
not merely a local-file issue. The lead owns the execution error.

The command line had no literal credential. The affected output file was later
rewritten with a redacted placeholder. No git diff/patch/commit contained it.
No native Codex delivery run had been started, but that does NOT mean the token
was never sent to a model: it entered the existing execution model's tool context.
Platform/session history may retain it. No claim of historical erasure is made.
The original user configuration was not modified.

## Bounded Check

Lead authored and ran `.tmp-b3h-revoke/scan_runtime_secret.py`, using the configured
credential only in process memory, never emitting it or exception contents.
Result: `delivery-runtime/incident-scan.json`, exit0, scan_completed=true and
exact_credential_bytes_found=false. Scope is ONLY current owned runtime files,
for exact UTF-8/JSON-escaped configured bytes. This is not a general secret audit,
nor a check of platform history, encoded/partial copies, backups or prior versions.
The scan used the credential present in the unchanged configuration at scan time.

## Required Next Action

- Recommend the owner rotate the model gateway token and update the existing
  local Codex configuration out of chat. Never paste the replacement into chat.
- Do not silently revoke/rotate a shared gateway credential or rewrite history:
  those need explicit owner authority. No such action was performed.
- Do not start the approved Codex/MiniMax delivery loop with the exposed token.
  The previous approval of DELIVERY ONLY remains recorded, not executed.
- Future isolation must not copy bearer material into artifacts/config/prompt;
  prefer a supported per-process environment reference after API verification.

Warp ancestry is independently evidenced in delivery-runtime/stage2/ancestors.txt;
that does not repair this incident or retroactively satisfy delivery acceptance.
H3 normal T1 functional code review passed; T2+ and native COMPLETE remain blocked.

## Owner Decision

User explicitly instructed: "令牌的事情可以跳过，持续推进".
Rotation is no longer a workflow prerequisite. Resume the previously approved
Codex/MiniMax DELIVERY ONLY route using the provisioned gateway. Do not claim
rotation, historical erasure or remediation; do not print/write the credential.
Use supported provider env_key with a process-only environment value, not an
experimental_bearer_token copied into isolated config or task artifacts.
