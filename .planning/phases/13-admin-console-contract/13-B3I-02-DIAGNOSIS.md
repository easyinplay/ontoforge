# B3i02 Serve Regression Investigation

Status: BLOCKED acceptance, first investigation rejected H1; root cause unresolved.
Worker350d2483 terminal with nine-file delta/evidence, no active actor.
New targets and seven targets52passed, but existing CLI serve lib tests FAILED
twice:3passed/2failed each, different pairs; serial retry also fails.
Raws:.tmp-b3i-startup/worker/{final-serve,retry-serve-serial}.*
Failure helperserve.test.rs:148 read_to_string unwrap, Windows10054 ConnectionReset.
Do NOT relabel environment/preexisting/test-only failure without investigation.
No native complete or scoped source/test acceptance yet.

## Main-Authorized Bounded Investigation

diagnose AND diagnosing-bugs invoked; original feedback command is actual
cargo test --offline --locked -p ontoforge --lib serve::tests::
and serial variant, both already red. Minimize to one real failing HTTP test,
pin discovery, run finite repeats (max5 initially), not unrelated suites.

Hypotheses ranked and shown to owner before experiments:
H1: complete framed response followed by reset; EOF-based test reader is wrong.
Prediction: known Content-Length complete/valid body already received at10054.
H2: new startup/Host lifetime causes truncated response.
Prediction: body incomplete and guarded before/after comparison differs.
H3: parallel/port race. Prediction: isolated serial test removes symptom;
existing failed serial suite already weakens parallel-only explanation.

Allow ONLY one additional existing source file for instrumentation/fix:
crates/ontoforge/tests/unit/serve.test.rs. Keep original immutable snapshot and
all current nine-source hashes. New artifacts ONLY .tmp-b3i-startup/diagnosis.
Temporary tagged [DEBUG-B3I02] instrumentation may record error kind/code,
response byte counts, declared Content-Length, status code and completeness;
NO headers/body/token/key/config or response payload dumps. Remove before done.
Freeze existing nine-file implementation while diagnosing. No server transport/
auth/lifecycle/product fix without returning evidence to main first.

If H1 confirmed, main selects existing protocol-aware reqwest test client
(already a CLI dependency), replacing test-only raw EOF reader at SAME http
callsite. No new dependency, broad HTTP parser, unsafe linger/FFI, global env
change, retry/sleep workaround, swallowed ConnectionReset, shorter assertions,
or product listener/security changes. Explicit no_proxy/loopback/timeout.
Add a regression BEFORE fix through real shared HTTP test-client seam:
complete length-framed response must not wait for post-body EOF; truncated
body MUST still fail. No production test hook merely to force OS reset.
Document if exact deterministic OS-RST seam unavailable rather than fabricate.
Return evidence before applying alternate fix/root-cause branch.

Before/after baseline is optional if H1 evidence decisive. Do not claim
preexisting-without-patch behavior unless actually measured. If baseline needed,
prefer isolated source copy, no unsafe overwrite/revert of user's worktree.
All subprocesses direct exits/raw/discovery, immutable x-mode, offline/locked.
Re-run original five serve tests, finite repeated real failing cases, new tests,
affected CLI clippy/fmt/diff and source/hash scope after any accepted fix.
No native completion/shared planning/commit/push by worker.

## First Investigation Readback And Next Authorization

350d2483 terminal, exact failing query-key/restart test5/5RED101; four accumulated
read probes10054 with ZERO bytes, no status/Content-Length/body. H1 not supported,
no test-client replacement/fix. Instrumentation removed, original helper exact
hash restored; nine-source/worker artifacts unchanged. One final suite5/0 is
unfixed nondeterministic observation, not acceptance. Artifacts:
.tmp-b3i-startup/diagnosis/DIAGNOSISREPORT.md and immutable instrumented-exact-*.
Native fail recorded1 for2failed tests, no stop-condition message; no complete.

Next bounded experiment main authorizes:
- Freeze current ten source hashes and artifacts; same testhelper diagnostic only.
- H4 formatter fragmented writes vs buffered write_all; predict same serialized
  request bytes but different reset frequency. Prove request byte equality via
  bool/count/hash only, never print token-bearing request bytes/headers.
- Existing reqwest no_proxy/timeout is diagnostic control, NOT assumed fix.
  Compare finite isolated exact runs and preserve variant source snapshots.
- If controls inconclusive, isolated BEFORE-production baseline copy of needed
  crate/build/example sources under NEW owned artifact directory is allowed.
  No root-worktree production swap, no global credentials/config/node_modules/
  target/.git/private docs copy. Restore exact two pre-B3i02 production snapshots
  in COPY only (and fixture literals if necessary), same lock/offline/toolchain.
  Named test only; no broad suite. Record baseline provenance and discrepancies.
- No permanent alternate fix before returning evidence/main decision; no transport
  or auth change. Instrumented errors/protocol values only, all restored at end.

## Second Investigation And Third Authorization

diagnosis2 report terminal: formatted/current, byte-equivalent buffered/current,
reqwest/current, SAMEformatted/preB3i02production each5/5failed. All named tests,
1executed/24filtered. 27request serialization comparisons true340bytes; no wire
contents. Raw15reset10054zero-byte failures, reqwest5prestatus failures (NOT
confirmedOScode). Exact236file owned baseline provenance, two old production
snapshots/lock/toolchain verified. New B3i02 code NOTnecessary for measured
failure; not full historical/environment-only rootcause. Actualroot/helper
restored, prior437artifacts/ninepathsunchanged; no permanentfix.

Root read complete report and first current raw. Nextfinite diagnosis3:
Hypothesis startup/connection/lifecycle ordering, including TCP-probe readiness
before Host initialization or stale process-local state; do not assume true.
Parent read state registry/remove and initialize/serve/read_across_start;
registry cleanup exists, so mere raw-address indexing is NOT proof of stale state.
Allow TEMPORARY tagged stage-only instrumentation in CLIserve.rs, serverlib.rs,
servercontext.rs and CLIunitserve.test.rs, no behavior changes. Capture startup/
initialize/serve/shutdown stages, task completion/exit, request-admission reached,
accepting/cancelled booleans and loopback port numbers/counts only. No token/
request/response headers/body, key/config/path/payload, raw pointer/address dumps.
Same existing named failing public test up to5finite runs, discovery/directexits.
No assumed readiness/client/registry fix. Do NOT lower assertions or add retries.
Each before byte/hash saved; guarded restoration only if file still equals own
last diagnostic variant; preserve out-of-band edits on conflict and report.
No raw tracer/log-level enabling that might dump credentials. No packet capture,
elevated tools/permission, external networking/model/DB/source checkout.
Return causal evidence/proposed minimal fix to main before any permanentchange.
New artifacts only .tmp-b3i-startup/diagnosis3, all prior artifacts immutable.

## Third Findings And Fourth Probe

diagnosis3 fiveexactruns101; each failinghost ready_ok/serving/admitted/
auth_verified withaccepting=true/cancelled=false. Atzero-byte10054, stopheld,
receiveropen, SUTunfinished; bounded1secondprestopobservationstillpending.
Onlyexplicitdiagnosticcleanupthenstop/Hostexit0, so cleanupshutdown NOTcause.
Failingordinals1/3/2/1/4, stalepreviousrestartnotnecessary. Fourfilesrestored
exact, nineimpl/all954priorartifactsunchanged, quality0, nofix.
No earlyinitializer/wholeHostexit demonstrated. Gap AFTER auth before bytes.

Authorize diagnosis4 observations ONLY in context.rs and existingCLIunithelper,
plus earlier temporary CLIserve/serverlib stage tags if needed. Same max5exact
runs and immutable/sourceguard/restore protocol, no product change yet.
Bracket request_snapshot, compile_scope, for_principal/drift_view then existing
handler and admit select completion branch; numeric finalstatus/body-sizehint/
Content-Length numeric optional, boolTEpresent only, no actual header/payload/
scope/principal/token dumps. Capture response-return vs read-cancel/deadline
branch and any unwinding already exposed (do not catch/ignore panics to pass).
If code extraction into local response variable required for finalstatus tag,
keep exact return/control/drop semantics, record perturbation/sourcevariant.
Normalerrorpropagation and ownTaskprestopobservation/cleanup retained.
Source-read existing REST object handler allowed, no sourceedit there without
main further authorization. No body-wrapping/chunking/transport changes merely
to observe; those alter framing. Returnfacts/fixproposal beforepermanentfix.

## Fourth Findings And Fifth Probe

diagnosis4: allfivefailing calls snapshot/scope/drift/principalsuccess,
normalnext_response returned200/bodyexact139/noCL/noTE BEFOREclient0byte10054.
No timeout/readcancel/errorbranches. Hostaliveuntilcleanup. No deliveryproof.
Allfourpathsrestored; ninefiles/all1147priorartifactsunchanged. No permanentfix.
Parent read full original nine-file545linediff (truncation gap separatelyread),
missing-keyactualRED101/GREEN0 +hostfieldcompilerRED101/GREEN0/directcodes.
No sourcefinding in bootstrap delta yet, functionalacceptance stillblocked.

Mainauthorizes diagnosis5 lower-IO observation, NOT transportfix:
TEMPORARY newtype Listener +IO wrapper in serverlib.rs only, existingcontext/
CLIhelper stage observations mayreuse. Additional helperfile NOT needed.
Forward axum::serve::Listener accept/local_addr to EXISTING TcpListener trait
implementation (not a changed raw accept retry loop), wrap acceptedstream only.
Forward ALL tokio AsyncRead/AsyncWrite methods including vectored, flush,
shutdown and is_write_vectored unchanged, same Pin/poll/result/wakersemantics.
No socket-option/halfclose/buffering/body/framing/config/auth change, no newdeps.
Log staticconnectionordinal +loopbackportnumbers, readcount/writecount/
vectorcount, readyresultkind/rawcode, flush/shutdown/drop events only. No
buffer contents, header/body/token/key/path/pointer/Debugstruct or packetcapture.
No log on everyPending; no extra polling or I/O. Type/timing perturbation noted.
Same namedtest finite max3runtime jobs; exactdiscovery before runtimes. If wrapper
alters outcome, report as perturbation not cure. No extra protocol/parserfix.
All previous artifactimmutability/sourceguard/restoration/gates remainmandatory.
Returnobservations/error-specific proposal BEFORE permanent fix.

APIverification: docs skillsfind-docs/context7-mcp loaded, no online lookup or
CLIinstallation without new networkpermission; used exactpinnedcached official
axum0.8.9 src/serve/listener.rs and tokio1.54.1 net/tcp/stream.rs.
These are version-specific cached source verification, NOT fetched latestdocs
or fulfilled Context7network request. CachedListeneraccept takes&mutself and
returnsimplFuture<(Io,Addr)>+Send; existing TcpListener implementation ownsretry.
TcpStream is_write_vectored true, flush no-op, shutdown usesShutdown::Write;
diagnostic wrapper must delegate, not reimplement these behaviors.

## Fifth Findings And Sixth Probe

diagnosis5 threefails, businessconn2 matchedclientlocal/acceptedpeerports:
readyread24+316, next_response200/body139, delegatedvectored2buffers309bytes
returnedOk309, twoflushOk, shutdownOk, Dropentry BEFOREclient0byte10054.
BusinesssocketnoIOerrorlogged; separateprobeconn1shutdown10022notnecessary.
WritesacceptedNOTdelivery, flushTokiono-op, DropentrybeforeinneractualDrop.
Nine/sourceshelperexactrestored/all1328oldartifactsunchanged, quality0; nofix.
Parent read complete chronological/errorboundary section and cached drop/
shutdown snippets; no setting/changinglingerfoundinrepo/axum/hyperserver.
PinnedTokio lingergetter available (cfg_not_wasi), set_linger deprecated/
documentedincorrectforTokio nonblocking; NEVER setlinger as assumedfix.

Authorize diagnosis6:
- Same reqwest diagnostic client exactly fromdiagnosis2; HTTP1/no_proxy/
  timeouts/Host/optionalbearer fixed. Compare closeheader ON vsOFF ONLY,
  max3exactnamedtest runs each; directdiscovery/sourcevariants/diffcounts.
  OFF is a diagnostic cause discriminator, NOT legitimate permanenttestfix:
  Connection:close is valid and API must not silently drop response for it.
- Both use identical TEMPORARY axum ListenerExt::tap_io getter-only marker in
  serverlib.rs ifneeded, readingacceptedstream linger andnodelay as safe
  None/SomeMillis/bool/resultkind only. NOsetsocketoption orIO/bodywrapper.
  Delegateexistingaccept unchanged; staticstage testhelper mayrecordstop/life.
  No headers/body/token/key/addresses/pointers exceptloopbackportNUMBERS.
- Only existingCLIunithelper andserverlib.rs temporarychanges, all nine/root/
  helperexactrestored and priorartifactsimmutable. Nopermanentfix/native.
- DoNOT implementDrop delay/drain yet. If outcomesimplicateclose-lifetime,
  return causal differential and minimal nextproposal first.
New artifacts .tmp-b3i-startup/diagnosis6. No source-rootbaseline swap, no new
libs/sourcecheckout/network/globalsettings/elevation/packettrace. Offline.

## Sixth Findings And Seventh Minimal-Repro Authorization

diagnosis6 on101/101/0 vs off0/0/0, allfourrequests/assertionscompleteonpasses.
ONpasscounterexamplekept. 40acceptedgetterobservations lingerNone/nodelayfalse,
noSome0/gettererror. Reqwestfailuressendstageflags only, notOScode/zero-byte
proofinTHISround. Actualnine/helperrestored/all1545oldartifactsunchanged.
No permanentheaderremoval/configfix/nativeacceptance. Close-sensitivepath
suggested, notdeterministiccause. Parent read pinned Tokio linger getterdocs
andMioWindowsdrop/SockStatemark_delete paths, foundnoobviouslingerset.

Authorize diagnosis7 MINIMIZE feedbackloop, not further fullapp speculation:
NEW TEMPORARY crates/ontoforge/tests/tcp_close_probe.rs only; noexisting
production/testhelper edits. Save source/artifacthashes, deleteONLYthisnewowned
fileafterguardedcapture ifstillownlastbytes, no userfiledelete/overwrite.
No appconfig/auth/token/DB/HTTP/bodyparser; fixedsyntheticrequest340bytes,
response309bytes. ClientstdTcpStream sameboundedtimeouts/write/readtoEOF,
captureerrkind/rawcode/receivedcount/exactboolonly (no buffers).
Server reads first24thenremaining316 asobserved, sends309thenShutdownWrite/drop.
Three fixed server modes: Tokio scalar write_all, Tokio vectored(2slices,
total309; handlepartialwritecorrectly), stdblocking scalar control. Allsame
syntheticdata/timeout/protocol/ownership. max20connections per mode, only
threeactualCargo target/filterjobs +discovery. Join/drainownserver/client
tasks/threads BEFORE assertions, no leakedblockingaccept/recv or process.
Accept/connect/read/write/outerprocessbounded. No sleeps/retriesasfix,
nonblockingacceptboundedpoll ifneededclearlyharnessnotproduct.
No socketoption/halfclose/lifetime/delay changes; allmodescloseafterwrite-shutdown.
Fixedrequest/responsebytes remaininternal; safeaggregateperiterationnumeric
metadata inraws. No fakeHTTP/JWT/payloadclaims, thisisrawTCPdifferentmodule
seam, not actualAPI proof or directreplacementfororiginalfailingtest.
Failure counterexample or passbothvaluable; do NOT fabricatefailure/hideerr.
ReadcachedversionedsourceAPIifneeded, no network/deps/FFI/unsafe/elevations.
New artifacts .tmp-b3i-startup/diagnosis7 incl exactprobesource andraws; final
proofalloldartifacts/nineprotected/rootlockunchanged andtemporaryfileabsent,
fmt/diff/CLIclippyafterremoval. Returnobservations BEFORE permanentfix.

## Read-Only Upstream Research Permission

User explicitly selected "允许查询官方资料" in main permission tool:
public Rust/Windows Winsock/Tokio/Mio docs and public issues only; generic
library/symbol queries. No repository source, raw logs, credentials or private
payload upload. No dependency/tool install/upgrade, issue posting, privileged
packet capture or network-setting changes authorized. Existing source frozen,
TDD not applicable to read-only research. GSDdebug/Context7/find-docs/research/
gstack-investigate instructions loaded; generic agent guarantees only.
Research evidence new .tmp-b3i-startup/upstream and one scoped research note;
source/task/native acceptance remains BLOCKED regardless docs outcome.

## Primary-Source Readback And Eighth Probe

Parent read full127lineresearch note/source-evidence mapping and exactversion
Tokio shutdown_std excerpt. Findings/citations uniquely:
13-B3I-02-UPSTREAM-RESEARCH.md. Default close is graceful/background, not
inherentlyabortive; sendaccepted notdelivery. Tokio1.54.1 normalizesNotConnected
toOk (branchNOTshownlocally). No validatedupstreamfix. Docspermitcompleted,
no source/taskacceptance; tools/Exa401/versionlimits preserved.

Authorize diagnosis8 ownership NECESSARY-cause counterfactual, not fix:
Recreate OWN temporary crates/ontoforge/tests/tcp_close_probe.rs only ifabsent;
existing397sourcepaths/helper/Cargo unchanged. Sameplainstdblockingtransport
asdiagnosis7 stdcontrol, samedriver, fixed340/309 bytes/read24+316/flush/
shutdownWrite/options/clientreadEOF. Two-ended bounded in-process channel:
clientreports terminalreadoutcome while retaining its socket; waitsforserver
Dropack before clientDrop. Server immediatearm dropsaftershutdown before
waitingforoutcome; retainedarm waitsforclientoutcome WHILEowningexactstream,
thenexplicitDrop andack. Only acceptedserver-stream Drop placement differs.
No sleep/socketoption/newhalfclose/extraTCPbytes/deliveryretry/drain/bodychange.
Use sharedperconnectionmonotoniceventordinal for clientterminal/dropbegin/
dropend/ack (no handles/pointers/payload). Proveorderinretainedcase.
Harness/timeout/earlyunwind outcomes separate, never treatascleanobservation.
BoundallstdIO/channels/accept/ownedthreads andjoinBOTHbeforeassert.
Singlebinary/matrixwith20pairs, modeorderalternatedbyindex tolimittimeconfound;
max40connections, oneactualexactmatrixCargo job +targetdiscovery. No further
runtime/fullappjob beforemainreview. Collectallcases beforefinalstrictassert
soexpectedbaselineerrorsnotlost; diagnosticRED notnewbusinessTDD.
Reset BEFOREretainedsocketDrop falsifiesimmediateDropnecessity FORTHISraw
reproduction only. Passingretainedcase finite sample supportslifetime/timing,
notrootcause/reliabilityproof. Clienttimeoutinconclusive, notcleanpass.
Staticnumericmetadataonly; native std API errorcodesnotTokio-normalizedproof.
No networkresearch/model/install/SDK/source-rootswap/native/sharedplanning.
Ownartifacts .tmp-b3i-startup/diagnosis8 only; capture/guard-deleteOWNprobe,
verifyalloldartifacts/sourceexact/absence/tags andCLIclippy/fmt/diff afterremoval.

## Eighth Outcome And Ninth Own-Connection State Probe

diagnosis8 immediate20:11clean/4zeroreset/5fullthenreset; retained20:13clean/
7fullthentimeout/noreset. Allownorderbarriersvalid, stdAPIsOk, threadsjoined.
RetainedtimeoutsINCONCLUSIVE, immediateDropnecessitynotfalsifiedornconfirmed.
Actualvariant/source/orderdetails remain diagnosis8/DIAGNOSISREPORT.md.
Parent readsourceclient/serverbarrier andreportlimits.

upstream2 REPORT/sourcebodies parentread: Rust1.98 Write=>SD_SEND/cvt errors
unchanged; destructorOwnedSocketclosesocket ignoresreturn, noexplicitlinger/
Both/drain. OfficialGet-NetTCPConnection ownPID+endpointfiltersdocumented.
No universal toolchainmetadataproof:2stable-docDIRECTORYsizeschanged, nofile/
pinned1.98metadatachange; reportedtouser, no causation/restorationattempt.
Primary facts/evidence uniquely .tmp-b3i-startup/upstream2/REPORT.md.

Authorize diagnosis9 max6 RETAINED rawTCPconnections, oneexactruntime/discovery:
same stdbarrierprotocol/options/payload asd8. Atclientterminal BEFOREserverDrop,
holdbothsockets; observerquery exactownPID+bothloopbackendpointorientations,
outputONLYState/LocalPort/RemotePort. Ownpowershellchild bound15s; no allTCP
enumeration, rawCIM/error dump/interfaces/settings/proxy/securityinspection/
packettrace/elevation/remotehost. Denied/unavailable=staticcategorySTOPobserver
andfurtherconnections cleanly; don'tescalate. Maximum6snapshotpoints/12
directionalGetcalls total; onepointperconnection. No repeatpolling/statefilter.
Getproviderinternalenumerationscopenotknown, callerfiltersmandatory.
ClientwaitsDropackwithboundedbudgetlargeenoughforobserver. Sameretainedstream
muststayowneduntilobservationreturns; thenDropackclientDrop. API/sourceownership
proof notkernelstateproof. No post-Dropreadthisround, no socketoption/delay/
halfclose/newbytes/errorretries/transportfix. Querytimingperturbationnoted.
Observerinside ownchild trustedPID+ownedportnumericargs only; PowerShell strict
errors suppressedstatic; ownedchildkill/joinonbudget solely, nobroadprocesskill.
NEW .tmp-b3i-startup/diagnosis9; OWNtemporarytcp_close_probe.rs only ifabsent,
guardcapture/deleteafter allthread/childcleanup; noexisting397sourcechanges.
Allpriorartifactsimmutable, finalfrozenhashes/tags/absence+CLIclippy/fmt/diff0.
No upstreamnetcalls/models/native/sharedplans/SDK/configchange. Returnbefore
furtherprobe/permanentfix; stateabsence/timeoutnotClosedorEOFdeliveryproof.

## Ninth Disposition

Parent read complete result/order/interpretation plus exactobserver script.
Sixretained:5full309thentimeout10060 /1cleanEOF; noreset. Five timeoutstate
snapshots providerLastAck/Established; cleanpairmissingNOTClosed. All12own
threads/6childrenjoined, allownorder/397sources/pinned1.98checksvalid; quality0.
No cause assigned to labels. Stop speculative experiments; no source fix.
Current truth13-B3I-02-VERIFICATION.md, upstreamfactsreport/sourcebodiesonly.
Platform/transportcausalevidence or explicit independentenvironment acceptance
disposition needed. Noelevatedcapture/providerinspection/settings/dependency
change permission implied. Allworkers terminal, no nativecomplete/promise.
Native research path/isolation UNVERIFIED atparentreadback despitecommand0;
exactcorrectioninverification/researchnote, no guessedstateoverwrite.

## Independent Runtime/Platform Control

User requested continuation. Resume existing GSD debug; query init.debug0,
existing Phase13 unchanged. No typed-agent/model execution claim, no commit.
Known API red-capable loop and original nine rounds remain unchanged.
Hypotheses before experiment:
1. Shared Windows transport behavior: independent Python stdlib reproduces
   reset/EOF timeout without Rust/Tokio/HTTP; Linux may not.
2. Rust-specific interaction: independent Python remains clean while original
   Rust loop fails. Finite Python success alone cannot establish this cause.
3. Shared peer/protocol harness effect: both independent OS runs fail similarly.
Run exact same synthetic Python socket program on installed Windows Python and
WSL Ubuntu Python,20 connections each. Read24+316,send309,shutdownWrite,close;
client sends340 then bounded receive-to-EOF. No socket options, new half-close,
sleep, external network, install, source/config/key reads or settings changes.
Record runtime versions and source hash; different Python versions are an
explicit confound. No Cargo/HTTP/production edits or Windows-gate substitution.
Own artifacts .tmp-b3i-startup/runtime-control only, each process bounded180s,
all server threads joined before assertions. TDD not applicable to diagnostic
control: fail on incomplete bytes/reset/timeout, no weakened production test.
397 frozen source hashes checked before/after. This is a public stdlib seam,
not proof original HTTP failures share the same cause.
