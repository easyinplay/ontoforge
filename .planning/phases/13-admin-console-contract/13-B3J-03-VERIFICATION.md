# B3j03: Strict Configured Origin Policy

Status: scoped functional PASS; native leaf checkpoint PASS after readback.
Scope: Phase13 section6.4 pure Origin policy, not HTTP CSRF or scenario S-16.
User approved strict matching and the public constructor/verify/diagnostic seam,
and explicitly requested one implementation subagent. B3i02 remains deferred/
failed; no original test, assertion or transport behavior was changed.

## Delivered Behavior

`ontoforge_auth::session_origin::OriginPolicy::new` validates a single trusted
canonical ASCII HTTP(S) origin of at most2048 bytes. Pinned url2.5.8 through the
existing reqwest0.13.5 reexport supplies origin serialization. Wildcard hosts,
opaque origins, userinfo, paths including trailing slash, query/fragment and
noncanonical spellings are rejected. Default ports must be omitted; canonical
non-default ports, IPv4/IPv6 and punycode are supported.

`verify` accepts exactly one field byte-equal to the validated configured value.
Missing, duplicate, combined, null, foreign, malformed, oversized and padded
fields fail closed. No candidate URL parsing, normalization, allocation or
additional-field traversal occurs. Configuration length bounds comparison work.
Ordinary equality is appropriate for this public Origin value, unlike MAC tags.

Policy Debug is redacted. InvalidConfiguration/Mismatch diagnostics are static
and carry no input or nested parser error. The constructor's expected origin is
trusted input; it must not be inferred from Host/Forwarded request headers.
This module does not load TOML, enforce method/route coverage, authenticate
sessions, verify CSRF proofs, grant authorization or activate cookie login.

## Runtime Evidence

All commands used Windows local Cargo with --offline --locked. Receipts under
`.tmp-b3j-origin/` contain direct subprocess exit codes, stdout/stderr and exact
source hashes. Final source was unchanged throughout all four gates:

| Receipt | Result |
| --- | --- |
| 21-final-tests | 37 passed:7 new Origin +18 credential +12 CSRF tests; zero failed/ignored |
| 22-final-clippy | auth all-targets, warnings denied, exit0 |
| 23-final-fmt | workspace format check, exit0; no unrelated rewrite |
| 24-final-doc | auth no-deps docs, RUSTDOCFLAGS=-D warnings, exit0 |

Seven tests include56 invalid configuration fixtures,12 canonical origins with
144 cross-comparisons,21 invalid candidate fields and8 field collections.
These iterations are not additional test counts. Tests cover2048/2049-byte
configuration limits,1MiB inputs,4096 duplicate fields and static diagnostics.
No listener, WSL, network software toggle or original Windows HTTP test ran.

## TDD Provenance

Public API compiler RED is retained separately as01-api-compiler-red.
Six actual assertion RED→GREEN pairs have identical test-file hashes:

| Behavior | RED / GREEN labels |
| --- | --- |
| Canonical match | 02-match-behavior-red / 03-match-green |
| Invalid configuration | 05-invalid-config-red / 06-invalid-config-green |
| Reject normalization | 07-canonical-config-red / 08-canonical-config-green |
| Wildcard host | 09-wildcard-red / 10-wildcard-green |
| Configuration limit | 11-config-bound-red / 12-config-bound-green |
| Policy Debug redaction | 13-policy-debug-red / 14-policy-debug-green |

Labels04,15,16,17 inherited GREEN; no historical failure was fabricated.
After the loops, covered tracer tests were consolidated into the seven matrices.
The matrix refactor passed20-refactor-green and the final gates above.

## Review And Integrity

One implementation subagent completed; main read the entire74-line source,
200-line tests,2-line export delta, assertion RED logs and final gate evidence.
No blocking source finding. No independent reviewer/model or full Verify claim.

400 original source/config paths remain byte-identical. Removing the two added
auth lib export/doc lines exactly reconstructs the401-path baseline. New source
paths are only session_origin.rs source and test. Manifests, lockfile and original
HTTP tests are unchanged. Current403-path baseline is source-after.json.
Worker integrity-final.json and independent parent-review.json agree.

GSD quick261118-eqx and selected Phase13 PWF records were established before code.
Native task-deliver intent/prompt were registered before implementation using
harnessed5.0.12 and isolated CODEX_HOME, without SDK/model/auth configuration.
Native brainstorming, verification-before-completion and simplifier were not
available through active plugin discovery; no native invocation is invented.
No Warp-specific execution-host claim, commit, push or phase/release acceptance.

## Native Disposition

`checkpoint complete task-deliver --result-file .tmp-b3j-origin/native-result.txt`
returned0 with `evidence: verified`, without force. Readback confirms the isolated
checkpoint status complete at2026-11-18T04:42:26.097Z and empty workflow/intent
stores. All403 current source hashes still matched before admission.
Receipts:native-complete.{stdout,stderr,exit}, native-readback.json.
This cannot clear B3i02, S-16, full login or Phase13.

GSD progress queries still report Phase13 incomplete. Their next-phase fields
include archived8/10; no automatic cross-phase advance was performed.
The quick registry appender hardcodes current HEAD as the task commit and offers
no no-commit value. Since this task is deliberately uncommitted, no misleading
row was appended; the scoped quick SUMMARY and STATE current pointer record it.
