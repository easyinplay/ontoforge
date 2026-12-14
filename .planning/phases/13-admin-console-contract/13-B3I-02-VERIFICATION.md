# B3i02 Verification: Windows HTTP Rerun Passed

Latest 2026-11-19: the unchanged filtered CLI `serve::tests::` suite passed
five serial runs and one default-thread run (5/5 each, 30/30 total). No
10054 reproduced. The unchanged synthetic TCP control passed 60/60 IPv4
exchanges; its IPv6 arm still failed at connect with 10013 (20/20), outside
the IPv4 gate. The Mihomo process and an up Meta Tunnel adapter were observed,
not changed. Neither observation establishes causation.

Current-host functional result: PASS for the original Windows HTTP suite.
The earlier intermittent reset is not root-caused or proven fixed; no
application workaround, alternate test address, assertion change, native
delivery checkpoint, or Phase 13/browser acceptance is claimed. Reopen
diagnosis on recurrence rather than inferring a cause from this clean run.
Raw logs: `.tmp-b3i-current/serve-*.log` and `endpoint-matrix.log`.
Current root evidence:.planning/debug/b3i02-windows-http.md.
Earlier packet analysis:13-B3I-02-CAPTURE-ANALYSIS.md.

## Historical Resume Log

User reopened diagnosis2026-11-17; .planning/debug/b3i02-windows-http.md.
New untouched original gate:serial3passed/2failed101; exact restart1failed101,
same10054.399accepted B3j source hashes unchanged. New evidence.tmp-b3i-resume/.
Await separately scoped synthetic-loopback capture permission; no product fix.
Ordinary-only capture subsequently approved; pktmon status5/access denied.
Stopped before filters/capture; now requires explicit administrator/manual
disposition. No transport-event evidence or root cause obtained from denial.
User subsequently approved one UAC; runas returned1223 before script start.
No capture/filter/policy change or retry. uac-launch.json is authoritative,
not caught-error launcher's shell0. Await operator disposition; stillBLOCKED.
Explicitly approved second SAME-script UAC started admin child; MY preflight
Regex.Unescape misuse failed1 before filters/capture. No trace generated.
v1/evidence preserved; correctedv2 unprivileged13guard checks passed, full admin
flow untested and needs new permission. Not an HTTP fix or gate acceptance.
Later approvedv2/v3 preflights:latestv3 confirms idle, cannot prove filter list
empty despite command0. Stopped before any capture/filter mutation. Four UAC
requests total, all terminal; no packet evidence. Operator read-only confirmation
of empty/nonempty state needed, no more blind script/UAC cycling.

Startup loading/Host ownership implemented; NOT functionally accepted, no native
complete, no phase/UAT/login/release acceptance. Implementation Interface:
13-B3I-02-PLAN.md. Investigation chronology/authorizations:
13-B3I-02-DIAGNOSIS.md. Prior accepted B3i01 remains unchanged.

## Source Readback

Parent read complete545-line nine-file delta, new tests, actual c02 behavioral
RED101/GREEN0 and c06 missing-field compilerRED101/GREEN0 with direct codes.
No blocking finding in bootstrap delta. Parent independent readback at
.tmp-b3i-startup/parent-readback.json confirms397 manifest paths match frozen
worker hashes, scoped diff0/new-file whitespace clean/no diagnostic tags/
temporary raw-TCP probe absent. No Cargo.lock/dependency changes.

serve loads optional ring after config_dir, before query/dev signing keys,
EditStore::open/listener bind; metadata/file failure static stderr/exit1.
Host owns successful ring before Arc/serve. Constructor keeps5args/defaultNone;
public field addition still requires seven literal updates in five fixtures.
No new getter/serialization/watcher/global registry or key generation.
Implicit dev::prepare remains earlier; not zero-effects-before-dev-scaffolding.
Existing reload publishes definitions, not running Host trust roots.
CLI ring transfer is source-verified; public Host tests verify retained exact
material after file/config replacement, not real browser/session restoration.
No cookie/OIDC/CSRF/MCP credentials/store-session wiring/epoch/scheduler enabled.

## Passing Scoped Gates

Artifact root:.tmp-b3i-startup/worker/.

| Receipt | Actual passed | Exit |
| --- | ---: | ---: |
| final2-startup | 9 | 0 |
| final2-host | 3 | 0 |
| final-reload | 8 | 0 |
| final-drift | 20 | 0 |
| final-action-budget | 5 | 0 |
| final-tracer | 3 (22 filtered) | 0 |
| final-health | 4 | 0 |

52passed across7targets, including12new/40existing. Distinct scenario iterations
are not extra tests. CLI/server all-target clippy-Dwarnings, offline/locked fmt,
scoped diff and new-file/hash integrity exit0. Parent read actual gate outputs.
All Cargo offline/locked, PG_URL removed. No full workspace/crypto/OIDC/PG/
Trino/Linux rerun. Ignored Trino fixtures compiled, not executed.

c01 untouched-production positive control passed; c02 genuine behaviorRED,
c06 compilerRED (not behavioral). Other added tests naturalGREEN inherited
from reused primitives. Original formatting/lint failures retained separately.
Worker ledger/jobs/discovery/raws preserved; no strict all-behaviors-TDD claim.

## Unresolved Gate

Original CLI serve suite failed twice3passed/2failed with Windows10054 at raw
HTTP read helper; serial retry failed a different pair. One unfixed5/0 later
observation is NOT resolution. No assertion weakening, reset swallowing,
permanent reqwest conversion or close-header deletion.

Nine bounded diagnostic rounds are preserved under
.tmp-b3i-startup/diagnosis{,2,3,4,5,6,7,8,9}/, each with exact source variants,
direct exits/discovery/restoration/hash proofs. Canonical details are in each
DIAGNOSISREPORT.md and main13-B3I-02-DIAGNOSIS.md, not replayed here.

Important limits: measured pre-B3i02 two-production-file isolated baseline also
fails; new bootstrap code not necessary for those failures. Captured HTTP
requests complete normal middleware200/139 body, delegated socket write accepts
309 then shutdown succeeds, yet client can receive0/reset. Accepted writes are
NOT delivery proof. Close-ON has failures AND a full pass; close-OFF3/3passes.
Accepted lingerNone/nodelayfalse observed; no abortive-linger diagnosis.

Minimal no-HTTP/no-auth TCP probe60connections:31complete/cleanEOF,19zero-byte
10054,10complete309then10054. All server exchanges succeeded. Std blocking
transport and both Tokio scalar/vectored reproduce symptoms; std test driver
still Tokio. This is NOT proof same cause as HTTP, environment fault or specific
dependency defect. No permanent transport/lifetime/socket-option fix chosen.
Probe removed after guard; all temporary source instrumentation exactly restored.
Subsequent retained-stream ownership comparison: immediate20 gave11clean,
9reset; retained20 gave13clean,7full-response readtimeouts, noreset. Alltimeouts
remain inconclusive, not green acceptance or proof Drop caused the reset.
Final six retained observations:5full-response timeouts with provider labels
serverLastAck/clientEstablished,1cleanEOF with both rows absent. Own-PID/exact
loopback endpoint filters, ordinary permissions, no packet trace. Serial labels
are not atomic state/packet/ACK observations or blame evidence. Every own thread/
observer child joined; each probe deleted after guard. Canonical outcomes,
source ownership, counts and limits remain in diagnosis8/9 DIAGNOSISREPORT.md.
All workers terminal, no new active test/server process. Prior Keycloak untouched.

## Native And Next Gate

Live harnessed5.0.12 intent/prompt/start direct0, generated model labels are
template metadata only. Native fail recorded for2failed tests (actual1),
no stop-condition message, NO complete attempt/result/promise acceptance.
No SDK/external model invocation, typed-GSD or native brainstorming claim.
Historical/T3/M2 provenance and unavailable native-simplifier gaps remain open.

User granted read-only public upstream research; primary-source result:
13-B3I-02-UPSTREAM-RESEARCH.md, exact std Windows chain/observer semantics:
.tmp-b3i-startup/upstream2/REPORT.md. Parent read full reports, source mappings
and critical pinned Rust/Tokio/MS bodies. No demonstrated applicable upstream
fix. Context7 exact index returned irrelevant prose; Exa401 retained, Tavily
body extraction and public gh GETs supplied evidence. No source/log/token
upload, CLI install, dependency upgrade, issue posting or settings change.

Research prompt/intent/start commands returned0; parent found their printed
checkpoint path was not present at readback, and requested isolated native-home
was also absent. Therefore research native state location/isolation is UNVERIFIED,
not a successful native workflow guarantee. No complete/fail/force or global
state restoration attempted against an unverified target. Prior task-deliver
failure receipt remains separate; no COMPLETE signal or acceptance generated.
This corrects the earlier research note's isolated-native-home assumption.

Integrity limit: upstream2 metadata inventory observed two stable-toolchain
documentation DIRECTORY size changes; no file-entry/pinned1.98 metadata drift.
Cause unknown and reported to user; no restoration attempted. Last diagnosis9
confirmed397 source hashes, core helper/root toolchain, pinned1.98 metadata,
2167 prior artifacts and1454 planning files unchanged; all quality checks0.
Parent rechecks source hashes after documentation closeout separately.

Next gate requires causal platform/transport evidence or explicit independent
environment acceptance disposition. Stop speculative probes; do not implement
sleep/header deletion/linger/nodelay/transport rewrite without a justified seam.
Any elevated packet tracing, security/provider inspection, network-setting or
dependency change needs separate specific permission. Linux/another-host
success, if later obtained, cannot satisfy Windows acceptance by substitution.

Independent runtime control subsequently completed at user's continuation:
13-B3I-02-RUNTIME-CONTROL.md. Same pure Python probe reproduces zero-byte10054
outside Rust/HTTP on Windows; Linux counterpart clean in the finite sample.
No demonstrated shared cause or accepted fix. User separately approved read-only
Winsock catalog inspection; executed0, names alone yielded no actionable cause.
Actual scope/redaction/limits are in runtime-control note; no settings/security
policy/connection enumeration performed. Next needs explicit workstream
disposition: independent non-HTTP work with Windows gate still blocked, or
feature pause for separately approved deeper platform diagnosis.
