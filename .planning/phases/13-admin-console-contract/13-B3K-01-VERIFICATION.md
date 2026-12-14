# B3k01: Trusted Request-Proof Configuration Assembly

Status: scoped Windows functional PASS; native leaf checkpoint PASS after readback.
User approved the parsing/load/derive/verify/diagnostic seams and one TDD agent
before implementation. Exact contract:quick261118-l9r PLAN.

## Delivered Behavior

Optional [browser_request_proof] references contain required origin/csrf_key_file
strings. Engine parsing is passive, strict on unknown fields and redacts the new
DTO's Debug. It neither reads keys nor makes future [console] routes available.
Existing generic TOML syntax diagnostics are outside the new redaction guarantee.

Auth explicitly validates the canonical Origin and nonempty path before file
access, resolves trusted relative/absolute references and loads exactly32 raw
bytes. An owned RequestProofPolicy delegates derive and verify to accepted
primitives. File edits affect only a new explicit load, not an existing policy.
Metadata failure is InvalidConfiguration; every file failure is Unavailable.
New policy/error diagnostics are static, without underlying errors or inputs.

The shared private raw reader preserves regular-file preflight/descriptor checks,
SecretBox buffers and the at-most33-byte read. Original snapshot public errors,
messages and key ID ownership remain. No raw material copies through ordinary
buffers, default/generated/reused key, file writes or hot reload were added.
Operators remain responsible for distinct provisioned CSRF material; path names
do not prove distinct files/bytes. The filesystem is trusted, not sandboxed.

## Evidence And Review

Artifacts:.tmp-b3k-proof-config/. Runner uses direct subprocess exits, immutable
stdout/stderr/JSON receipts, all409 source hashes and child PG-env removal.
Final tests/clippy/docs used --offline --locked; no dependency changes.

| Final receipt | Result |
| --- | --- |
| final-engine-tests-r2 | 45 passed:5 new config +5 snapshot config +35 server config |
| final-auth-tests-r2 | 51 passed:7 new adapter +7 snapshot file +11 keyring +7 composition +7 Origin +12 CSRF |
| final-clippy-r2 | both packages/all-targets/-D warnings, exit0 |
| final-fmt-r2 | workspace check, exit0 |
| final-docs-r2 | both packages/no-deps, RUSTDOCFLAGS=-D warnings, exit0 |

Total96 passed, none failed/ignored/filtered;12 are new.
Five same-test-hash behavioral RED→GREEN pairs:config-parse, config-debug,
policy-load, metadata, verify. API/compiler RED and inherited GREEN are distinct.
Initial diagnostic fixture33-byte typo was corrected before GREEN and its
compiler receipt preserved. Initial clippy3 assertion lints were corrected using
static messages; the original failure and final-r2 receipts remain.
No failure history was rewritten.

Main read the complete seven-file delta, original RED and final gate records.
No blocking finding. Current hashes match all final receipts.
405 baseline paths→409 current;402 protected originals unchanged, only3 approved
existing files changed and4 Rust files added. The moved reader's1235-byte
algorithm body is byte-identical; changed wrappers are not claimed identical.
Evidence:bounded-delta.stdout, source-integrity.stdout, receipt-audit.stdout,
parent-review.json, source-after.json.

## Scope And Process Limits

Unix-only symlink regression remains intact but was not rerun on Windows.
No new Linux, HTTP listener, cookie-login, S-16 or full CSRF acceptance.
B3i02 remains failed/deferred; no network, WSL lifecycle or diagnostic workaround.
No real deployment-key reads, commits or pushes.
One implementation worker and main review; no independent model review of this
finished implementation. The later research/SWE-2 rule applies to new decisions;
the already-approved interface was not represented as having received it.
Historical native brainstorming/simplifier and full-Verify gaps remain explicit.

GSD verify-init followed by progress/state queries returned0; Phase13 remains
incomplete with no phase verification pass. Public component checks above do not
constitute conversational user UAT or consent to close a phase.
The quick-registry uncommitted-HEAD attribution limitation recorded in B3j03
remains; this slice's SUMMARY and STATE pointer record its scoped delivery.

## Native Disposition

Actual task-deliver guard returned0/evidence:verified, without force. Isolated
checkpoint complete at2026-11-18T07:40:06.599Z; empty workflow/intent stores read
back. All409 source hashes matched. Receipts:native-complete.*, native-readback.json.
This cannot clear other gates or claim full workflow compliance.
