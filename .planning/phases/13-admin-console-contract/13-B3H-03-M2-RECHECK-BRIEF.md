# Narrow Independent Recheck After M2 Fix

Owner authorizes Claude Code CLI DEFAULT model: no --model/profile override.
Fresh readonly consult session, ONLY Read/Glob/Grep, no shell/writes/tests/MCP/
web/nested agents/slash commands/config/history/credentials/out-of-repo reads.
No cookie/digest/key/cipher/claim/canary/URL values in output.

Scope ONLY current src/browser_sessions/restore.rs locked_inner ordering;
tests/browser_sessions/restore.rs new module registration, new
tests/browser_sessions/restore_initial_clock.rs, and revoke/terminal.rs M1 delta.
All under crates/ontoforge-storage/. Norm SPEC167+: bounded row, presence/
revocation rejection, parsed trusted context, fresh clock, typed restore.

Original issue: clock failure masked definitive InvalidSession for absent,
revoked or malformed-principal rows. Intended fix only reorders now1; no changes
to locks/now2/now3/time/crypto/commit uncertainty/public interfaces. Confirm actual
code, no assumption the patch is correct. Check tests use existing public seam,
zero reads for three invalid classes, one failing-clock read for valid control,
fixed pre-call fixture/all-field persistence assertions without secret dumps.
Check bad UTF8 fixture preserves DB binary-length requirements. Test snapshots
must not be regenerated as expected data. No production-only test hooks.

M1: arbitrary-generation counter rows prove marker/revision bytes, not restore
denial. MAX gen7 wrapper must retain discriminating InvalidSession assertion.
Do not conflate "no restore precondition" header with no postcondition.
No broader CI/helper refactors or missing future login/purge requirements.

Report confirmed remaining defects first with exact path/line/call path; otherwise
say no findings in THIS delta, list static-review limits. Do not read old REVIEW/
findings/progress/verification/temp evidence or other reviewer reports. Do not
claim runtime tests ran, workflow COMPLETE, official model identity or release.
