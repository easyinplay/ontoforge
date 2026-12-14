# B3l01: Bounded Pending Login Transactions

Status: scoped Windows module PASS; native leaf PASS after checkpoint readback.
Research, independent SWE-2 and user retain-on-wrong-cookie decision preceded
implementation. Contract:quick261118-ml8 PLAN; decision:13-B3L-01-DISPOSITION.md.

## Delivery

PendingLoginFlow owns bounded process-local transactions. Creation supplies
independent random state/browser binding/nonce/PKCE material and S256 challenge;
successful consumption yields owned exchange inputs, never authenticated identity.
Under one mutex, time and browser binding are checked before removal. Wrong-cookie
requests retain a valid record without refreshing its deadline; concurrent correct
callbacks have one winner. Expired records reject at the exact deadline.
Return paths match explicit canonical local entries. Policy bounds fail closed,
without defaults/clamping. Trusted monotonic time is caller input.
Only digests are retained for state/cookie; nonce/verifier use SecretBox buffers.
Verifier is available only after successful consume; diagnostics are static.
Pending exchanges do not survive process restart; established-session persistence
is a distinct existing requirement and is not implemented by this module.

## Evidence

Artifacts:.tmp-b3l-login-transaction/. Worker-report records exact commands and
every earlier failure; parent-evidence-audit independently checks final receipts.

| Receipt | Result on identical final413-path source |
| --- | --- |
| 38-final-focused-tests | 16 pending_login +12 session_csrf +7 request_proof_file =35 passed |
| 36-auth-clippy | auth all-targets, -Dwarnings, exit0 |
| 39-workspace-fmt | workspace check, exit0 |
| 40-strict-docs | auth no-deps, RUSTDOCFLAGS=-Dwarnings, exit0 |
| 41-independent-pkce-clean | 32 actual generated pairs checked by Python stdlib, both processes0, stderr empty |
| 33-ownership-negative-compile | expected E0277 for Clone on all3 public owned types |

Nine genuine behavioral RED/GREEN pairs retain identical test-source hashes.
Compiler RED is separate;7 new tests inherited GREEN, including wrong-cookie
retention. No correct code was broken to manufacture failures.
Independent PKCE probe transfers synthetic values directly by pipe; artifacts
contain only counts/booleans/hashes, not verifier values. It is supplemental
evidence, not a committed known-answer test.

Three existing files changed (auth manifest/module declaration and lock edges),
four Rust files added.409→413 paths;406 protected originals unchanged.
All458 parsed lock packages match except auth's two exact direct dependency edges
for already cached base64=0.22.1/subtle=2.6.1. No downloads/upgrades.
Parent reviewed complete965-line bounded delta as all changed source/tests/hunks
and raw evidence. Independent parallel reviews: Standards0 hard findings
(2 optional heuristics), Spec0 findings. No blocking finding.
Review citations/corrections and decisions:review-results.md.

## Limits

No route/Host/config activation, cookie serialization, discovery/token exchange,
ID-token validation, Principal/session creation or permission grants.
No listener/HTTP/PG/Trino/Unix execution or browser UAT; B3i02 stays failed/deferred.
Entropy failure, collision exhaustion and mutex poison were source reviewed only.
No constant-time parsing/map-lookup or exact-time physical-erasure claim.
Ordinary two-axis reviews are not gstack Paranoid/full Verify. Native upstream
brainstorming/simplifier and unavailable tool-surface limits remain recorded;
no Warp/typed-role claim. GSD verify-init→progress both returned0 and still report
Phase13 incomplete. No phase-level UAT pass, commit/push or release acceptance.

## Native Disposition

Pre-code intent/prompt registered in isolated native-home. Actual completion
returned0/evidence:verified; checkpoint complete at2026-11-18T10:09:01.793Z,
empty workflow/intent stores and all413 source hashes were read back.
Receipts:native-complete-r2.* and native-readback.json. Initial invocation used
unsupported --task, failed at argument parsing, and is preserved as native-complete.*;
local CLI help supplied the correct --summary flag. No force/guard override.
This scoped leaf does not clear the deferred integration/platform/phase gates.
