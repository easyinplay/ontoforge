# Phase13 Progress

## Current pointer (2026-12-14)

Browser session surface **landed and merged** into `main` via PR #17 (merge commit
`f7a18085`, 14 layered commits `7f5e95f6..72486473`), quick `261212-un3` closed
(status: complete). Linux CI green as the network-class evidence: `integration`,
`phase13-console-session` first-run 22/22 steps, `test`/`native` all platforms,
`phase7/8/9`. Phase 13 stays open; P-14 not accepted.

**Now in progress: B1 management auth foundation** (registry + execution pipeline,
`Role.management` integration, `of_admin_command` idempotency, `of_admin_audit`
additive columns, delegation ceilings + lockout), TDD with scenarios S-01..S-07
authored RED first. This unblocks the open management half of S-16. B1a (typed
`ManagementPermission` vocabulary) already done. Design research + independent
second opinion precede implementation. Open alongside: A5 sign-off, P-12
production operator sign-off, D-03 owner ratification, CI evidence burn-in for
`phase13-console-session` (needs 10 consecutive green runs over 2 weeks for P-14).

## Superseded pointer (2026-12-12)

Browser login/session surface is delivered behind explicit opt-in through the
quick track P-00..P-13. Both P-13 review findings are fixed (P13-REMEDIATION.md).
S-25 is closed on SQLite and an isolated PostgreSQL
(../../quick/261210-fwa-phase-13-s-25-isolated-http-backend-pari/SUMMARY.md);
P-11 has native isolated-PostgreSQL rotation evidence
(../../quick/261207-w3a-phase-13-p-11-callback-rotation-drill/PG-VERIFICATION.md).
Landing: quick `261212-un3` lands the surface as a layered series on
`gsd/phase-13-admin-console-contract`, destined for `main` as an incremental,
experimental, opt-in surface. The commit hashes and the merge state are in that
quick task's SUMMARY; decisions, guardrails and verified facts are in
`13-INTEGRATION-DISPOSITION.md`. **Phase 13 stays open; P-14 is NOT accepted.**
Open: S-16 management half (blocked on B1), CI evidence for the ignored
end-to-end cases (job added by quick `261212-un3`; the Linux result is the PR
run, not a local one), P-12 production operator sign-off, A5 sign-off, D-03
owner ratification. Next engineering step: B1 management auth foundation.

Earlier pointer (superseded on 2026-12-12; retained as history):

Quick task `261127-wic` accepted 2026-11-30: unrouted typed response composer implements decision A. Scoping task `261130-gxf` accepted 2026-11-30: activation gate decomposed into prerequisites across 5 slices. P-00 matrix `261130-hmp` locked 2026-11-30: target state written with stable row IDs (M/N/E/D/X/L), incorporating owner decisions on binding cookie name (`__Host-of_login`), error taxonomy (3+1 split), disabled enforcement (implement now), and purge scheduling (activation scope, P-12b assigned). P-04 contract lock `261130-il7` accepted 2026-11-30: binding cookie locked as `__Host-of_login`, contract §1.4 gained three login codes, fixture mapping aligned, reviewer approved. P-02 handler skeleton `261130-kfj` accepted 2026-11-30: production login/callback handlers exist inside the Host unwired — strict extraction, exhaustive E-table mapping, error= denial path post-consumption, InvalidReturn split; reviewer APPROVE protocol 8/8; B3i02 flake hit two loopback gates with compensating twin evidence assessed sufficient. P-01 secret resolution accepted 2026-11-30 (reviewer APPROVE): ConsoleSecretReference module with deferred invocation-time resolution, canary counting evidence (zero reads pre-consumption, exactly once on consumption), both fixtures adopted production resolver. Tracked forward: engine file-branch unzeroized plaintext intermediate (pre-existing, P-13/hardening slice); file-branch sync I/O in async context (P-03 capacity note); resolver consumes reference without Clone (P-03 must retain config/factory input). P-06 adjudication `261201-dws` owner-approved 2026-12-01. P-06 task1 `261201-phq` accepted 2026-12-02 (migration 0008 + session_decision seam). P-06 task2 `261202-l5t` accepted 2026-12-02 (B3H reviewer APPROVE): deterministic coherence race harness CR-2/CR-3/CR-6 both backends, SQLite 291/291, PG 44/44 in-suite; mixed tuple never observed; CR-6/SQLite asymmetry honestly noted (PG-only by mechanism). **P-06 CLOSED — coherent-read evidence chain complete; P-05 may cite CR-1..CR-8 as store-satisfied.** Critical path now: P-05 cookie-authentication core — slice 1 `261202-u6w` accepted 2026-12-02 (composition live through context_from_headers, 33-test matrix green, owner-locked MCP cookie gate per §6.8). Remaining P-05: HTTP evidence matrix (listener-dependent), D-01 point 2 login-issuance enforcement (P-03-window). **B3i02 RESOLVED 2026-12-03**: AdGuard WFP driver convicted; owner exited AdGuard; listeners green. **P-03 ACTIVATION PIVOT accepted 2026-12-03** (`261203-hby`, reviewer APPROVE): login/callback routes live under complete opt-in; full real-listener matrix green — decision-A overlap, file-backed deferred secret resolution end-to-end, byte-identical rejection cluster, flow-issued cookie authenticates business routes (M-16 first true end-to-end), MCP gate holds, IdP denial → LOGIN_DENIED. E-03 flip executed per matrix. Remaining critical path: P-05 slice 2 HTTP evidence matrix (S-15/S-21..S-25, now unblocked), D-01 point 2 login-issuance enforcement, P-07 CSRF/Origin enforcement, P-09/P-10 session introspection/logout, P-11/P-12/P-12b readiness track, P-13 security review, P-14 activation validation matrix. **Browser login is now functionally live on complete-opt-in production-shaped hosts.** Production login routes and Cookie authentication remain disabled. Workspace test still stops at the unrelated pre-existing `ontoforge-api` OpenAPI snapshot byte comparison.

Current: inert `serve` wiring accepted after scoped Windows verification and two independent reviews. Corrected test-only HTTP composition (valid different binding, separate downstream error mapping) and B3n27 passed the independent Windows rerun. The command stopped on formatting only; after applying rustfmt's wrapping, scoped fmt and Clippy passed. Narrow re-review approved the corrected binding, rejection mapping and normal fixture cleanup. The executor reproduced the `Send` compile failure in the actual `begin` and `complete` futures, then replaced the borrowed `AsyncFnOnce` DNS lookup bounds with `FnOnce` and explicit `Future + Send`. The compile assertions and scoped regressions passed in the executor run. Independent locked/offline Windows rerun passed 96 tests, scoped fmt and Clippy; five manual auth tests were ignored. Both resolver reviews found no blocking defect; before/after Git comparison was unavailable because these files are untracked. The scoped `Send` fix is accepted on the actual compile RED/GREEN and regression evidence. The test-only Axum adapter directly awaits the existing runtime, without a worker or channel; both synthetic fixtures, scoped fmt and Clippy passed the independent Windows rerun. Both focused reviews approved. Actual-host negative tests now cover login/callback route absence, rejection of a synthetic dummy Cookie on a protected route, and zero provider TCP connections through clean shutdown with a positive canary control. Independent Windows rerun passed all 10 Console startup tests and 23 browser-session startup regressions, plus scoped fmt and Clippy. The first review found no startup correctness blocker. Its principal evidence gap is that a dummy Cookie cannot distinguish disabled authentication from an enabled path rejecting an invalid session. The executor demonstrated a real issued/restored synthetic session is rejected by the actual Host, but used a test-local SHA-256 and duplicated production fingerprint framing for the dynamic provider port. That implementation is not accepted. Keep the dynamic provider canary separate and use a fixed fixture fingerprint checked against the production-derived policy for the valid-session control. The fixture split removed the duplicated hashing and framing. The fixed fingerprint is checked against the config-derived policy; readiness and shutdown test budgets are 10s and 15s. Independent Windows verification passed 11 Console startup tests, 23 browser-session startup tests, fmt and scoped Clippy. The first final narrow review approved the fixed-policy control; source inspection confirmed `restore_and_touch` only updates activity/idle/revision, not the presented Cookie or digest. Both scope reviews approved and the final Windows rerun passed 34 tests after removing one unrelated canary assertion. Actual-host acceptance is recorded in `13-B3N-STARTUP-HTTP-BOUNDARY.md`. Owner accepted binding-Cookie decision A (replace on successful login start or expire; callbacks never clear it). Next: specify and test the response contract against that decision without registering production routes or enabling session Cookie authentication. The IP-literal canary observes only connections to that provider, not DNS or all outbound traffic. Do not activate production routes or policies. Decisions, evidence and pre-activation checks: `13-B3N-STARTUP-HTTP-BOUNDARY.md`. No production login routes or Cookie authentication. Phase 13 remains open.
Facts: ../../research/b3n08-discovery-runtime-local-facts.md.
B3n07 configured discovery CA passed real loopback TLS.
Decision and research pointers: quick261119-nf8 PLAN.
Offline source facts: ../../research/b3n03-discovery-transport-local-facts.md.
Public-source lookup and independent SWE-2 comparison complete. Owner chose
checked, pinned IP: 13-B3N-03-DISPOSITION.md. Standalone scope: quick261119-321 PLAN.
Standalone runtime baseline: `13-B3N-26-VERIFICATION.md`; quick261123-lle SUMMARY.
B3n27 direct flow evidence: `.planning/quick/261127-kiz-b3n27-synthetic-console-login-runtime-ac/SUMMARY.md`.
Live source baseline461:.tmp-b3n26-runtime/worker/final-source-manifest.json.
Prior B3n01 native readback:.tmp-b3n-provider-metadata/task-readback.json.
Research/native and explicit SWE-2 complete; owner accepted explicit origin trust
and configured JWKS authority:13-B3N-01-DISPOSITION.md. Both are implemented.
Continuation:quick261118-wsr SUMMARY; no repeat research/model call for this slice.

## Standing working procedure

Problems/choices: first primary-source/comparable-product research, then a fresh
independent opinion from agy (owner instruction 2026-12-10). Give it only
requirements, current state, constraints and verified facts: no project
identifiers, source code, private paths, personal data, logs or credentials.
Keep parent judgment separate and compare afterwards. Implement
aligned/same-direction improvements directly; ask only for substantive
disagreement. Preserve normal
workspace trust; no global installs/config/credential inspection for model routing.
The earlier devin/SWE-2 channel is superseded for this phase.
Do not call ordinary generic agents SWE-2. Prior invocation recipe is in
.tmp-b3m2-jwks-policy/swe2-invocation.json.

## Delivered pointers

B3k configuration/startup:13-B3K-01/02-VERIFICATION.md.
B3l pending-login transaction:13-B3L-01-VERIFICATION.md; wrong-cookie preservation
decision:13-B3L-01-DISPOSITION.md.
B3m01 console validator:13-B3M-01-VERIFICATION.md; explicit audience trust decision:
13-B3M-01-DISPOSITION.md.
B3m02 signing-key admission:13-B3M-02-VERIFICATION.md; exact-verify decision:
13-B3M-02-DISPOSITION.md. Do not ask these decisions again.
Earlier delivery/state history:session-log-through-b3m02.md and individual
verification/SUMMARY artifacts; consumed quick handoff archived in its directory.

## Remaining and next

Contract§6.2 requires authenticated discovery and code exchange using a referenced
client secret. Offline configuration and admission do not establish provenance.
The Host owns the lazy provider and its CA snapshot; the pure authorization
request builder is available. Do not infer token exchange policy from discovery.

Windows B3i02 original suite passed six current-host runs; historical reset
remains unattributed. Truth:13-B3I-02-VERIFICATION.md; chronology:
../../debug/b3i02-windows-http.md.
No capture/UAC/network-setting work, weakened test or cookie-login activation.
A5/full browser login/coherent-read and B1–B5 remain incomplete; task_plan.md indexes
remaining work. GSD full-phase verification is missing; archived next_phase metadata
must not reopen already archived milestones.

Native plugin/typed-role/gstack/simplifier/Warp/historical provenance gaps remain
as recorded; scoped functional/native admission does not claim full Verify.
No commit/push/deployment or unverified PR-status assertion.
