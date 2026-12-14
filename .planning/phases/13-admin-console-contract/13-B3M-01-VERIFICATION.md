# B3m01 Console ID-token Validator — Scoped Verification

Status: scoped implementation/tests/review and native admission passed.
Scope: quick261118-pbc PLAN, not Phase13/full browser verification.
Decision:13-B3M-01-DISPOSITION.md (user selected explicit extra-audience trust).

## Delivered behavior

`ontoforge_auth::console_id_token` owns immutable operator policy and trusted key/
clock dependencies. It verifies real asymmetric signatures with the selected
configured algorithm, checks literal issuer/ASCII subject/consumed-login nonce,
explicit audience trust and azp, and exact nonnegative integral i64 times.
Clock sampling follows awaited key acquisition and signature verification.
Exp equality rejects; nbf equality accepts; no grace or skip option.
Header key URLs/material do not select trust. Bounds reject before key I/O where
applicable. Projection reuses the existing group/attribute mapper.

Private/redacted ValidatedIdToken retains Principal plus authentic source iat/exp
and observed verification time; no raw JWT/nonce or permission/session grant.
Existing capture still enforces complete timeline/shape and900s identity age.
No HTTP routes, discovery/exchange, TOML activation, session issuance or bearer
behavior changes. Existing edits are lib declaration and stale persistence comment.

## Functional evidence

Evidence directory:.tmp-b3m-id-token/worker/.
All Cargo commands offline/locked; PG URL removed in subprocesses without printing.

| Receipt | Result |
| --- | --- |
| 28-focused-final |19 console tests +16 pending-login +9 identity =44 passed |
| 27-clippy-final | auth all-target clippy -Dwarnings, exit0 |
| 30-rustdoc-final | auth no-deps doc, RUSTDOCFLAGS=-Dwarnings, exit0 |
| 31-fmt-final | workspace fmt --check, exit0 |
| 32-proof-doctests-final |1 public access +2 non-Clone/non-Serialize compile-fail passed |
| 33-fixtures-final | named test PEMs match committed fixtures |
| 35-integrity-final | exact authorized hunks/full manifests/receipts verified |

Real crypto fixtures exercise RS256 and ES256; no claim all9 algorithms executed.
JwksCache adapter compiles; no network fault-injection or wiremock suite executed.
Nine stable behavioral RED→GREEN pairs:02/03,04/05,06/07,08/09,10/11,12/13,
14/15,16/17,19/20. Parent verified actual assertion RED, successful GREEN and
identical test source across each pair. Compiler RED01 overlapped scaffold writes
and is excluded; inherited GREEN and compiler RED21 are not behavioral RED.

## Parent and independent review

Parent read all427 production lines,956 test lines, both old-file hunks, worker
report and integrity data; no blocking issue found.
Parent independently verified all35 receipt artifact hashes, current419-path
manifest, final gate source identity and exact old-file byte replacements.
Artifacts:parent-audit.json and parent-byte-check.json in .tmp-b3m-id-token/.

Spec reviewer b9c67d5e: no high-confidence actionable spec/security issue in
complete1424-line delta. Standards reviewer3f8c86f2: no hard documented-rule
breach; minor test-helper naming/comment and Debug dedup suggestions only.
No extra abstraction/cleanup added. Reviewer line references were not treated as
authoritative; parent used current source. These are ordinary independent reviews,
not additional SWE-2 opinions, typed GSD roles or gstack Paranoid execution.

Delta SHA256:7f98196d8691bcd016cac8dfbb558ab580777031e3e30e627b1992649e182d08.
Original413 paths:411 byte-identical,2 exact authorized edits;6 new files =>419.
All12 Cargo.toml files and full Cargo.lock unchanged;458-package graph unchanged.
SessionIdentityEvidence functional bytes, including original line endings, unchanged.

## Workflow evidence and limits

GSD verify-init ran before progress-init; progress reports Phase13 in_progress,
implementation_complete:false, phase verification missing, phase_complete:false.
Verify-init's broad has_verification flag sees scoped artifacts; it does not
override missing13-VERIFICATION.md or imply UAT passed. No Phase13 UAT generated.

Worker failures preserved: initial overlapping compile RED, lint failures,
fmt flag placement, CRLF assumption in integrity script. Parent audit first
assumed spaced rustdoc flags and CRLF in lib.rs; corrected audit assumptions only,
then completed checks. No functional test/gate was relaxed or rewritten to pass.

Native task-deliver returned exit0 / evidence:verified. Parent read checkpoint
status complete, empty workflow/intent store and unchanged419 current source hashes.
Records:.tmp-b3m-id-token/task-complete.* and task-readback.json.
Research checkpoint was none_declared, not artifact-verified.
Missing upstream plugins/Warp/typed-role/full Verify guarantees
remain explicit; default implementation/review agents are not claimed Sonnet/SWE-2.

Known existing JWKS metadata limits (key_ops and unrecognized declared alg) remain
visible before full authentication integration. Trusted key/clock construction
is a caller contract, not evidence inferred from public key bytes.
B3i02 Windows HTTP remains failed/deferred; A5/full login/Phase13/release open.
No commit/push/deployment.
