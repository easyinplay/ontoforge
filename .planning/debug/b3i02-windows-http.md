---
status: paused
trigger: User explicitly reopened B3i02 Windows HTTP gate diagnosis
created: 2026-11-17
updated: 2026-11-19
---

# Current Focus

hypothesis: Distinguish reproducer defects, IPv4-loopback specificity, and process-local versus machine-wide transport failure.
test: Original serial serve gate, then one-variable synthetic endpoint/process controls.
expecting: Reproduce on current401-source baseline; separate flow/lifetime correctness from address/process effects.
next_action: Current Windows HTTP gate passed six runs without changes. Historical cause unresolved; resume causal controls if 10054 returns.

2026-11-19: user authorized ongoing scoped repros. Five serial and one
default-thread runs of the original Windows suite passed 5/5 each. The
synthetic TCP matrix passed all 60 IPv4 cases; 20 IPv6 cases still hit
10013 at connect. An up Meta Tunnel adapter and process were present; no
toggle or system changes were made. This does not establish whether TUN
caused the historical failure. Evidence: `.tmp-b3i-current/`.

# Scope

GSD debug init returned0; main-session inline investigation, no typed agent/
model claim or config changes. Existing dirty worktree is preserved.
Diagnosis-era source baseline was B3j01's399-path source-after.json, not older397
manifest. After the explicit pause, B3j02 independently added its CSRF module,
tests and the documented auth export/dependency references. See
13-B3J-02-VERIFICATION.md and .tmp-b3j-csrf/final-integrity.json;396 protected
paths stayed unchanged. Establish a fresh full baseline if diagnosis resumes.
No product/test/transport/dependency change before root cause. Original HTTP
assertions remain exact. No cookie/login/cleanup activation, commit or push.
Prior official research permission remains read-only/public-source only.
User reopening diagnosis does NOT authorize elevation, packet capture,
provider/security inspection, firewall/network-setting change or installation.
If necessary, request specific permission first. No speculative close workaround.

# Evidence

Latest reopen: user demands root cause rather than more observability tooling.
GSD init.debug returned0 after correcting an unsupported positional argument.
Inline execution; no subagent or system-setting change. Evidence now lives in
.tmp-b3i-root/, with current401 hashes matching accepted B3j02 source-after.json.
OS metadata reports Windows11 build26300; Python3.14.9. These are version facts,
not attribution to an OS bug.
Audit of prior Python/C# synthetic helpers confirms full340-byte request reads
before response/close. Do not revive "unread request" as fact without new evidence.
Recheck the original gate, then address-family/address and process boundaries;
same protocol340/309, no linger/Nagle/production timeout changes.
Current401-source original serial gate reproduced:3passed/2failed10054,
direct exit101,109.33s including rebuild; actual tests11.12s. Same failing
restart and real-listener tests. Raw:.tmp-b3i-root/original-gate.*.
Exact OS metadata:26300.9974,DisplayVersion26H2. No blame assigned from version.
New controls (20 interleaved cases per mode, bounded):127.0.0.1 same process,
::1 same process,127.0.0.2 same process,127.0.0.1 separate owned server process.
All read340/write309,default socket options,send shutdown/close unchanged.
Predictions:IPv6 failures disprove IPv4-only necessity; cross-process failures
disprove same-process necessity; address-only differences point to a narrower
path but do not identify a component. Both endpoints must match by actual tuples.
Asked operator about proxy/TUN/VPN only; no software/security enumeration.

## New Address Discriminator (current root investigation)

Endpoint matrix finished62.948s,80 cases, direct exit1:
- 127.0.0.1 same process:9/20 clean;11 resets,5 zero-byte resets.
- 127.0.0.1 separate owned server process:10/20 clean;10 resets,7 zero-byte.
- 127.0.0.2 same process:20/20 exact309-byte clean EOF.
- ::1:20/20 client connect PermissionError10013, server accept timeout.
  This is an unusable IPv6 control, NOT a reproduced reset or proof of a culprit.
  Do not bypass the denial or repeat IPv6 probes.
Every IPv4 connection has matching actual endpoint tuples, full exact340-byte
request consumption, successful309-byte send/shutdown/close. No socket options,
timeouts or protocol bytes differ between address/process controls.
Raw:.tmp-b3i-root/endpoint-matrix.{json,stdout,stderr};
helper:.tmp-b3i-root/endpoint_control.py (owned loopback only, children exited).
This disproves same-process necessity and strongly implicates a 127.0.0.1-specific
path, but does NOT yet identify interception, OS component or prove HTTP same cause.
Operator proxy/TUN/VPN question is outstanding (no reply yet). Prior permission
boundary for security/provider inspection, captures and settings still applies.
Next: isolated original HTTP address A/B, preserving main401-source baseline.
Do not replace real test address to make the gate pass.

Public lookup found CompareAndSwap/SocketCloseTest README describing historical
Windows graceful-close10054 versus Linux, but explicitly says cause unknown.
Saved .tmp-b3i-root/public-socketclosetest-readme.md. Its suggested ignore-recv
workaround is NOT adopted (zero-byte losses here remain unacceptable).
Public Windows26300.9818 Q&A about listener inventory is only a related report,
not cause evidence. Current exact OS26300.9974; no OS blame from version alone.

## HTTP Address A-B-A And Next Candidate

Isolated workspace contains238 byte-identical current source/fixture files.
A1 original127.0.0.1:3pass/2fail10054,exit101.
B1/B2/B3:only unused_address's bind literal changed to127.0.0.2;5/5 each,exit0.
A2:restore original literal;3pass/2fail10054,exit101.
Main401 source paths untouched; copy restored. Address switch is diagnostic,
not an accepted gate workaround. This links raw TCP and HTTP address sensitivity.
Raw http-A1,http-B1..B3,http-A2 in.tmp-b3i-root/.

Own synthetic Python loaded-module observation reads current process only,
outputs basenames, not installed-provider inventory or other-process state.
Inner raw TCP11/20clean,9zero resets; module observation process exit0 is NOT a
passing TCP result. Names alone identify no culprit/publisher/hook absence.
Raw own-runtime-modules.* and runtime_modules.py.

Read only whitelisted WSL mode keys and version/running count:
configured networkingMode=mirrored,WSL2.7.14.0,kernel6.18.33.2;running count0.
No distro names, auth configs, security policies or provider state were emitted.
Mirrored WSL is a specific candidate because127.0.0.1 has special routing;
upstream microsoft/WSL#11766 documents that distinction. Related issue40343
describes a different direction/handshake failure; NOT proof of our root cause.
No running distros does not establish whether stale runtime network state exists.

Prepared wsl_control.py (not executed with --execute): refuse existing workloads,
shutdown idle WSL, repeat original-address HTTP/raw TCP; only if both improve,
temporarily start default distro with owned sleep120, verify actual mirrored mode,
repeat tests, restore idle WSL and repeat. No config/socket option changes or UAC.
WSL lifecycle intervention requires explicit operator confirmation before running.
It can start the distro's normal startup services; this is not a read-only query.

## Approved WSL Result / Development Resumed (2026-11-18)

User approved the prepared WSL experiment and confirmed TUN/VPN is enabled.
Approved hash f67d743d7254096aeb583c5a8e2229fb941e1ef34b5afd7d6eac36aa9e4e37cc
was verified before execution. Initial running count0; shutdown returned0;
before/after off measurement running count0. Off HTTP remained101 (2pass/3fail,
10054); off synthetic TCP14/20 clean,6 full-response resets, no zero-byte resets
in this run. Script stopped at its off gate and never started a distro.
No configuration change; initial/final idle state preserved. This does not
support a running-WSL cause; it does not exonerate every installed network layer.
Evidence:.tmp-b3i-root/wsl-runtime-experiment.* and wsl-runtime-control/.

Relevant process-name/version-only observation found clash-mihomo-core and warp.
Do not infer Cloudflare WARP from the warp name or a publisher from file names.
No command lines, proxy configs, credentials, traffic or policies were read.
Mihomo TUN involvement is still a candidate: user has NOT toggled it for a causal
control. Public docs describe Windows strict-route DNS rules/route exclusions;
no configuration change is justified or applied from those docs alone.

Main original tests were compiled --no-run successfully (prepare-original-tests.*).
That is compilation, NOT a passed HTTP gate. All401 product paths remained equal.
User then said to continue other development if not globally blocked. Pause
active diagnosis; proceed independent B3j03 Origin policy. Do not request TUN
changes or resume the completed one-shot WSL experiment automatically.

B3j03 subsequently added only its pure module/test and auth export. Current403-
path baseline:.tmp-b3j-origin/source-after.json. Original HTTP sources/assertions
remain unchanged; old401-path WSL control must not be reused as current evidence.

B3j04 subsequently added only pure proof-composition source/test and auth export.
Latest405-path baseline:.tmp-b3j-request-proof/source-after.json. Diagnosis stays
paused; original HTTP sources/assertions still unchanged.

B3k01/B3k02 subsequently added explicit proof configuration and startup ownership.
Current409-path baseline:.tmp-b3k-proof-runtime/source-after.json. Original CLI
unit/serve.test.rs remains byte-identical; some server fixtures gained only inert
Host-field initializers. No original HTTP gate rerun or causal diagnosis occurred.

Prior authority:phase13/13-B3I-02-{VERIFICATION,DIAGNOSIS,RUNTIME-CONTROL}.md.
Prior HTTP reset reproduced without B3i02 change and in raw std/Tokio/Python;
same-cause assumption across those reproductions is not established.
No re-probing startup/auth/body/linger or reinterpreting retained timeouts as pass.
New immutable direct-child evidence only in .tmp-b3i-resume/.

# Resolution

root_cause: unknown
fix: none
verification: pending original Windows gate

# Reopened Baseline

.tmp-b3i-resume/baseline.py uses original source/assertions, offline/locked,
owned children bounded600s; no timed-out jobs. Actual jobs:
- Discovery0,169.24s including rebuild after accepted B3j auth change;5tests.
- Original suite serial:101,10.979s,3passed/2failed with10054.
- Original exact restart test:101,1.271s,0passed/1failed with10054.
Repeated test is not an additional distinct scenario or evidence of a fix.
All399 current source hashes still match B3j accepted manifest.
Native scoped wrapper started0, then fail recorded against2 suite failures;
fail command1 is expected failure-record status, not a passing test or COMPLETE.

# Ranked Falsifiable Hypotheses

1. Data/FIN is lost in local transport path: sender/receiver observations diverge.
2. Close path emits RST: first-RST direction/order identifies which boundary
   needs further investigation; does not by itself prove a culprit component.
3. Receive API fails despite normal delivered transport events: receiver events
   must show complete data/normal close before original API reports reset.
These are alternatives to distinguish, not established facts or exhaustive causes.
Packets/events may be invisible to the selected capture point; absence alone
must not be interpreted as an actual drop. Need matching exact endpoints and
explicit trace coverage; raw-Python and original HTTP same-cause remains unproven.

Proposed new permission: read Microsoft PktMon official docs; ordinary-privilege
tool preflight; only an idle monitor, a uniquely named exact loopback TCP/owned
server-port filter and bounded <=15s capture of synthetic bytes. Preserve all
other diagnostic sessions/filters. No unrelated capture/security policy or
provider inspection, install, network changes, elevated retry or trace upload.
Permission/privilege/loopback-visibility failure is a blocker, not green evidence.

# Capture Preflight Disposition

User explicitly approved the ordinary-privilege <=15s synthetic exact-port
capture and official Microsoft documentation lookup, with STOP on insufficient
privilege and no automatic elevation. This overrides awaiting ordinary-capture
permission only, not the elevation/security/settings boundary.

Actual local preflight:
- pktmon.exe help:0; local help text only.
- pktmon.exe status:5,12ms, access-denied marker detected.
- STOPPED immediately: no filter list/add/remove, start/stop, packet capture,
  privilege retry, provider/security enumeration or trace upload.
Raw stdout/stderr/direct receipt:.tmp-b3i-resume/pktmon-{help,status}.*.
No new trace exists. Packet transport hypotheses remain untested.

Official Microsoft search results verified status/filter/start syntax. Important:
filters OR together (all conditions within a filter AND). Therefore any future
elevated runner must require an idle monitor AND no pre-existing filters, or
stop without changing either. Never clear existing filters or stop another
session to meet our capture scope. Loopback observability remains unverified.

Next action requires explicit new permission for a narrowly scoped administrator
runner, or operator-run administrator capture. No unsafe fallback, reset
suppression, dependency upgrade or production change is justified by this denial.

# Single UAC Attempt

User explicitly approved ONE UAC request for the reviewed dedicated script,
preserving idle/no-existing-filter guards, synthetic exact-port scope, <=15s
watchdog, no execution-policy override and STOP on failure.
Script:.tmp-b3i-resume/capture.ps1, SHA256
98310b38c3c70ddd6fe3851dfc11393c1743d2ea33d157bd61f82a575a726186.
Local unprivileged validation:PowerShell parser0errors, C#helper compiled,
3 synthetic exchanges complete309/cleanEOF. Zero capture commands in validation.
These3cases are helper validation, NOT original HTTP acceptance or TDD.
Native local help confirms this pktmon remove supports remove-all only; script
requires exactly one own filter and identical later listing before removing it.
It never removes filters while owned-stop failed or another filter is detected.

Actual sole runas request:2026-11-17T05:00:36Z approximately;
returned2026-11-17T05:02:38.6156061Z with Win32Error1223 (operation cancelled).
uac-launch.json.started=false, no child PID, no elevated result or trace.
Cannot distinguish user cancellation from desktop/session causes.
Launcher caught/reported error, so its shell exit0 is NOT UAC/capture success.
All owned tool processes terminal; no hidden pending request or automatic retry.
No administrator script execution, filter change, capture, policy override,
network/security change, install, original test/source edit or COMPLETE.
Further retry/manual administrator execution needs a new explicit operator choice.

# Explicitly Approved Second Attempt And Diagnostic Script Correction

User expressly authorized one more attempt of SAME98310b... script.
uac-launch-2.json:started=true, PID18856, child_exit1, no timeout.
elevated-capture/result.json:idle-preflight, status_exit0, capture_started=false,
filter_added=false. My script misused Regex.Unescape on a full regex containing
\A/\z; that API rejects these regex anchors. This is MY diagnostic tooling bug,
not Windows HTTP root cause. No elevated process/request remains pending.
Actual successful status query alone does NOT establish idle state.
No filter/capture/stop/policy or network changes occurred in either attempt.

Preserved original capture.ps1 at98310b..., both launch receipts and failed admin
receipt immutable. New capture-v2.ps1 has isolated elevated-capture-v2/ output.
Changes:remove unnecessary Unescape (regex parser handles Unicode escapes);
use .NET SHA256 instead of environment-dependent Get-FileHash; allow only a
short single-line path/digit-free status message in diagnostics if unrecognized.
Scope/idle/sole-filter/stop/equality cleanup/time guards otherwise unchanged.
Final v2 SHA256:
3b6b36cff18aa2b5fd1d7477ca6d5c31a37937ba425f3afaf4c46cecb64e365b.

Ordinary validation executes SAME actual regex-construction expressions:
- capture-guard-red:exit1, actual Unescape/anchor error, zero capture commands.
- first attempted green:exit1, test harness Get-FileHash unavailable in that
  child environment; retained, NOT passed.
- green2:0 at intermediate hash;13guard fixtures/compile passed.
- green3:1, auxiliary harness evaluated PSScriptRoot in an in-memory scriptblock;
  retained, not an admin/script/capture failure.
- removed unnecessary context-dependent harness output-expression evaluation;
  output freshness instead checked by outer runner.
- final green4:0, final v2 hash,13real guard fixtures, parser0, helper compiled.
- public script hash-negative entry:91 as expected, no output/capture changes.
Zero capture commands in all ordinary validations. These are diagnostic safety
checks, NOT strict product TDD, original gate GREEN or full elevated execution.

Final helper validation's3cases:complete309then10054, clean309EOF, zero-byte10054;
server succeeded in each. Retain failed exchanges as failures, not helper-runner
exit0 acceptance. Same-cause relation to original HTTP remains unproved.
No actual trace exists yet. Fixed v2 needs NEW explicit permission; no automatic
third UAC and no change to B3i02 blocked/native-failed original test disposition.

# Approved V2 Attempt And Observed Locale

User explicitly approved one v2 UAC. uac-launch-v2.json total_attempt3:
admin child36252, exit1, no timeout; v2receipt capture_started=false/filter_added=false.
status_exit0 and safely retained short message:"数据包监视器没有运行。".
Guard did not recognize this alternative Chinese idle wording and stopped.
No filters/capture changed; no pending process. This is a conservative guard
localization gap, NOT evidence of active monitoring or the HTTP root cause.
All v1/v2 bytes/receipts remain unchanged.

v3 only changes output directory and accepts observed full idle wording via
anchored (未|没有)运行 branch; no substring/broad matching. Added actual observed
positive fixture:normal locale-guard-red1, same14-fixture test GREEN0 after fix.
No privileged/capture commands in those checks; 3helper cases clean this time.
Not reliability/HTTP acceptance. Fresh elevated-capture-v3/ still empty.
v3 SHA25649e313229f9caa41ba79dbaf14d2dd3d14c966edfa639719da795394a8f02de6.
No v3 UAC attempted; one-per-version authorizations do not carry forward.

# Approved V3 Attempt: Filter Boundary

User approved one v3 UAC. uac-launch-v3.json total_attempt4:
admin child44388, exit1, no timeout. status0 recognized exact observed idle.
filter list0 but guard could not prove empty. Receipt:
elevated-capture-v3/result.json, stageidle-preflight,
capture_started=false/filter_added=false. No trace, add/remove/start/stop.

Cannot tell whether real pre-existing filters exist or empty-output formatting
differs; raw filter entries were intentionally not persisted. Do NOT assume
empty, blame filters for10054, clear them or broaden matching to force capture.
No more blind script revision/UAC cycling. Need operator's read-only
`pktmon filter list` confirmation:nonempty boolean only, or exact empty-list
notice (never IP/port/filter entries/path screenshot). If existing, preserve it.
All authorized elevated attempts are terminal and exhausted; no pending request.
Four UAC requests yielded no packet evidence and did not resolve original gate.
This is an instrument-precondition blocker, not a source fix or OS diagnosis.

# Operator Empty-Filter Confirmation

Operator explicitly returned empty notice:"数据包筛选器:\r    无".
v4 accepts ONLY this full header/none structure with intervening SP/HTAB/CR/LF;
anchors and all other state guards retained. Actual-input fixture plus CRLF/
CRCRLF variations and appended-row rejection give18fixtures:RED1/GREEN0.
No existing filter data/entries were disclosed or cleared.
v4 has fresh elevated-capture-v4/ output; after owned capture stops it exports
ONLY its own ETL to fresh local text (installed etl2txt syntax previously checked).
No extra provider, capture scope, network/settings or policy changes.
v4 hash63865258d62f9aa7d19995c86db9de1420f4ddf588d14610726cd098b380dc56.
Ordinary safety validator compile/fixtures0,3helper exchanges2zero-byte10054/
1clean309EOF; protocol failures retained, not original HTTP acceptance.
No v4 admin request yet; requires new express choice.

# Authorized V4 Capture: Actual Transport Evidence

User explicitly approved v4 one UAC including owned offline conversion.
uac-launch-v4.json total_attempt5/version4:PID40492,child_exit0,no timeout.
elevated-capture-v4/result.json:status0/filterlist0/add succeeded/start0,
capture_command_seconds2.0090371 (includes start/stop), exchange_seconds0.0786262,
stop0,convert0,filter_removed=true. Only own filter after sole-ownership/equality
checks; original empty filter state restored by remove command0. No policy,
network/security config change, extra providers, real credentials or uploads.
No pending elevated process/capture or implicit further UAC authorization.

20synthetic exchanges:17complete309/cleanEOF,2complete309then10054(cases6,12),
1zero-byte10054(case18). All server exchanges succeeded. These are diagnostic
connections, NOT Cargo/HTTP tests or a shared-cause proof. Original gate unchanged.
Artifacts:result.json,synthetic.etl(~26KiB),synthetic.txt(~20KiB).
Text is UTF-16 with BOM; decode correctly, do NOT cat as UTF-8.

Main decoded/read all25PktGroupId records:
- All are DROP events, Rx/IP, component133, OriginalSize40/LoggedSize40.
- Reasons:16 "INET: transport endpoint was not found",8 "Arbitration unhandled",
  1 "INET: received RST".
- No captured SYN or data-bearing segment, despite17clean exchanges.
- Metadata EventsLost0 (collector loss counter only; NOT proof hook coverage).
- Listener127.0.0.1:3515; observed peer ports3516,3517,3518,3528,3531,3534.
- Last record shows3515->3534 Flags[R.],receivedRST; other RST records are drops
  to already-absent endpoints. Missing normal stream prevents first-RST/FIN proof.
- Helper did NOT record per-case client endpoint/timestamps. Never assume port
  allocation is sequential or map recorded packets to failed ordinals by guess.
  v4 therefore cannot conclusively correlate individual failed/success cases.

Interpretation:real transport DROP/RST observations obtained, not a root cause.
Late ACK/FIN/RST to closed endpoints may be benign cleanup, including clean cases.
Cannot blame component133, Windows, WFP/provider, std/Tokio or bootstrap from
these reasons alone. Cannot infer missing data actually dropped from absent events.
Next offline task:normalize events/counts/integrity and review official coverage/
drop semantics. Any new privileged capture/session needs fresh express scope;
do not silently extend exhausted v4 UAC. No product/test edits or COMPLETE.

# Offline V4 Normalization And Minimal Correlation Probe

offline-analysis.json contains all25normalized events,20case outcomes and hashes:
ETL6fcf8005152f8080c28d6b4751f8e35de5dc474153c044a2ea7f6f549aebeeab,
text3225c315f9d18ac628b6e43e41ade2a6dd4a9b02259ef0e669d48ac8f011e846.
Native start-help rechecked:0x010 is raw packets, --type defaultsALL; drop-only
observation is not because drop-only was requested. EventsLost0 not hook coverage.
Official Microsoft start reference agrees (public documentation query only).

Ranked next distinctions shown to user BEFORE probe:
1.RST before failed read may be relevant;
2.post-read/closed-client drops may be benign cleanup;
3.no visible RST for failed read leaves observation gap.
No hypothesis proven yet.

Prepared v5 diagnostic only:actual client local port and precise UTC FILETIME
timestamps for connected/write return/shutdown bounds/dispose bounds/read bounds/
client-dispose completion. All request/response bytes, loop, socket options,
timeouts, capture flags, filters and15s/watchdog bounds unchanged.
Uses Windows GetSystemTimePreciseAsFileTime (Microsoft Win32 official docs via
Context7:UTC/<1us; FILETIME100ns since1601; supportedWindows8+); clock READ only.
No extra ETW/WFP provider or system state inspection. WFP was researched as a
possible alternative only; no WFP commands/settings or additional capture run.

flow-metadata-red1 actual public probe return lacked endpoint/timeline;
GREEN0 final v5 passes18guard fixtures plus3public-probe metadata fixtures.
3ordinary synthetic outcomes1clean309/2zero-byte10054, never HTTP acceptance.
v5 hash7a9bf3673305d535c7bd6fffd1a3eebdeec2eba37042560229b9230be22066d0.
Fresh elevated-capture-v5/ empty. New capture requires explicit permission;
v4 authorization exhausted. No further UAC attempted yet.

# Authorized V5 Correlation And Current Disposition

User expressly approved one v5 UAC. uac-launch-v5.json:total_attempt6,
PID39328,child0,stopped/converted/sole-owned-filter-removed0,2.13215s upper bound.
20exchanges15clean/5reset (2full309,3zero). All8DROP events uniquely map by actual
ports. Six endpoint-not-found/arbitration records belong to CLEAN cases8,20;
two receivedRST belong to failed-full309 cases1,16. Zero-byte cases10,12,19
have NO packet events. No SYN/data-bearing event. EventsLost0 not coverage.
Thus generic DROP labels cannot diagnose failed exchanges; source of firstRST
and critical zero-byte failure path remain invisible. Do not blame components.

Original serial five-test suite rerun AFTER cleanup:exit101,3pass/2fail10054.
399frozen source/config hashes unchanged. Native checkpoint remains failed with
historical reason; current workflow ledgeractive, NOT native acceptance.
No product fix, original assertion change, cookie login, commit/push or COMPLETE.
All6authorized UAC requests terminal; no further privilege/capture permission.

Interpretation/current references:
.planning/phases/13-admin-console-contract/13-B3I-02-CAPTURE-ANALYSIS.md
.tmp-b3i-resume/elevated-capture-v5/offline-analysis.json
.tmp-b3i-resume/post-capture-serve-suite.{json,stdout,stderr}

Stop repeating this same PktMon configuration for an unobserved path. Proposed
next is ordinary, read-only metadata/help availability inspection of built-in
WFP loopback-capable capture cmdlets, NOT execution/capture/provider state or
firewall-policy inspection. It is a new tool scope and needs express choice.
No WFP commands executed, no new UAC requested. Public docs only so far.

# Expressly Approved Static WFP Capability Check

User approved ordinary, read-only module-metadata/local-help inspection ONLY.
Executed Python file reads of the fixed System32 NetEventPacketCapture module
manifest and WFPCaptureProvider/NetEventSession CDXML, NOT module import/cmdlets.
.tmp-b3i-resume/wfp-capability-preflight.json records metadata hashes.
Installed manifest version1.0.0.0; WFP CDXML contains IPAddresses/TCPPorts/
UDPPorts/CaptureLayerSet, Add/Set/Remove; session CDXML includes lifecycle verbs.
No local help XML found under that module directory.
This establishes syntax metadata, NOT working driver/provider/capture/filter
semantics. Cross-parameter IP+port AND semantics explicitly NOT established.
No WFP command/session/provider-state query, firewall/driver/policy read,
elevation, installation or capture. No permission for any of those is implied.
Next public-documentation review must establish strict scope and safe capability
preflight. Do not prepare/launch an unreviewed WFP capture under metadata consent.
