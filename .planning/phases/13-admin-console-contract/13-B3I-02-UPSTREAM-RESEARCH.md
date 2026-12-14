# B3i02 upstream research: READY_FOR_PARENT_REVIEW

Retrieval date: 2026-11-16. Read-only continuation of active Phase13 debug.
No root cause found, fix selected, package update authorized, or native acceptance claimed.
Main B3i02 remains BLOCKED. Parent must read this note and primary evidence before authorizing execution.

## Scope and provenance

- Existing phase pinned; no new phase, discuss restart, shared findings/progress/STATE edits.
- Strategy/phase brainstorming skipped: known minimal reproduction and frozen contract.
- TDD skipped: pure public-document research, no implementation or runtime probes.
- Generated native prompt read; model label is template metadata only.
- Three bounded passes: contracts/library lookup; pinned source/issue verification; synthesis/integrity.
- No complete/fail CLI, SDK, model CLI, install, upgrade, capture, elevation or network-setting change.
- Generic prompt conflicts overridden by explicit scope: no maxphase+1, mandatory discussion, CLI install, or COMPLETE claim.
- Evidence root: `.tmp-b3i-startup/upstream/`; `source-evidence.md` maps all15 receipts to exact public arguments, results and excerpts.
- Receipt home isolated there; SDK-owned wire bytes recorded sha256=null/bytes0, not claimed exact hashes.

## Evidence assessment

| Status | Finding | Basis / limitation |
| --- | --- | --- |
| verified (contract) | Default Winsock l_onoff0 closes gracefully in background; immediate return is not an abortive linger0 close. | S1 body, not search snippet. Queued data sent if possible. |
| verified (contract) | SD_SEND forbids later send and schedules TCP FIN after data is sent/acknowledged; shutdown itself does not wait for completion. | S2 body. Success is not proof peer application consumed response. |
| verified (contract) | send success is not successful recipient delivery/receipt. | S4 explicit Remarks. Byte count alone cannot establish wire/peer outcome. |
| verified (guidance) | Explicit SD_SEND, receive until successful zero-byte EOF, then close is documented. | S2; errors mean graceful disconnect unsuccessful. Deadline below is our bound, not a Microsoft timing guarantee. |
| verified (versioned source) | Rust1.98.0 documents drop closes stream; shutdown delegates to platform implementation. | S5 lines28-30,222-246. No API claim that destructor waits for peer receipt. |
| verified (versioned source) | Tokio1.54.1 TCP poll_shutdown calls shutdown_std(Write), returns Ready; flush is no-op. shutdown_std converts NotConnected to success. | S6 lines1138-1149,1523-1530. Tokio shutdown success is not necessarily native shutdown success, nor a peer receipt barrier. |
| verified (limited source) | Mio1.2.4 InternalState Drop marks selector state deleted; mark_delete cancels pending poll. | S7/S8. This is not evidence it sets abortive SO_LINGER or cancels accepted send data. |
| conflicting (apparent only) | “Immediate close is graceful by default” vs “wait for EOF before close.” | S1/S2 address default policy vs observed completion. Neither says immediate default close must reset. |
| unverified | Immediate shutdown-to-Drop causes the observed zero-byte10054. | General contracts do not identify a local cause; standard blocking reproduction does not prove Mio/Tokio fault. |
| unverified | A known upstream fix applies to this exact symptom/version. | Two bounded official-repository searches found no validated match; not an exhaustive absence claim. |
| open | Whether reset can occur while the accepted server socket is demonstrably still owned. | Most discriminating next counterfactual below; not executed. |

## Primary sources (all retrieved 2026-11-16)

**S1: Microsoft Learn, closesocket function (winsock.h).**
https://learn.microsoft.com/en-us/windows/win32/api/winsock/nf-winsock-closesocket
Source: l_onoff0 (default) means graceful, non-waiting close; transport attempts queued data in background.
Abortive l_onoff!=0/l_linger0 is a different setting; recv at peer can then report WSAECONNRESET.
Source also warns close cancels outstanding overlapped operations and completion-resource lifetimes matter.
Inference limit: do not equate selector cancellation with pending data loss, or infer abortive setting from10054.
Evidence: `tavily-05-page-bodies.txt:55-108`.

**S2: Microsoft Learn, shutdown function (winsock.h).**
https://learn.microsoft.com/en-us/windows/win32/api/winsock/nf-winsock-shutdown
Source: SD_SEND FIN follows sent/acknowledged data; shutdown is nonblocking irrespective of linger.
Documented receive-loop sequence: SD_SEND, recv/WSARecv to successful zero, closesocket.
SD_RECEIVE has separate unread-data/reset caveats; do not silently substitute Both for Write.
Evidence: `tavily-05-page-bodies.txt:259-286`.

**S3: Microsoft Learn, Graceful Shutdown, Linger Options, and Socket Closure.**
https://learn.microsoft.com/en-us/windows/win32/winsock/graceful-shutdown-linger-options-and-socket-closure-2
Source: default graceful background close gives application no completion observation.
Its example also shows one side closes after its send shutdown; not a universal prohibition on immediate close.
Inference: explicit bilateral protocol completion improves observability, not guaranteed application acknowledgement.
Evidence: `tavily-05-page-bodies.txt:385-420`.

**S4: Microsoft Learn, send function (winsock2.h).**
https://learn.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-send
Source: successful send does not establish recipient delivery/receipt. Partial sends are permitted.
Evidence: `tavily-13-send-body.txt`, Remarks paragraph beginning “The successful completion”.

**S5: Rust standard library, TcpStream (1.98.0 source; live API page was1.99.1).**
https://github.com/rust-lang/rust/blob/1.98.0/library/std/src/net/tcp.rs#L22-L30
https://github.com/rust-lang/rust/blob/1.98.0/library/std/src/net/tcp.rs#L222-L246
https://doc.rust-lang.org/std/net/struct.TcpStream.html
Source: drop closes; read/write halves can be shut down individually; repeat-shutdown behavior is platform-sensitive.
Exact tag fetched successfully via gh. Live API page is supporting evidence, NOT claimed pinned1.98.

**S6: Tokio1.54.1, TCP stream implementation.**
https://github.com/tokio-rs/tokio/blob/tokio-1.54.1/tokio/src/net/tcp/stream.rs#L1523-L1530
https://github.com/tokio-rs/tokio/blob/tokio-1.54.1/tokio/src/net/tcp/stream.rs#L1138-L1149
Source: shutdown_std delegates but maps ErrorKind::NotConnected to Ok; no-op flush adds no delivery barrier.
Comment explicitly mentions OS-close/reset races. This is API normalization, not proof such an error occurred locally.
Owned write-half drop documented at1436-1437, not to be confused with whole-stream drop.

**S7/S8: Mio1.2.4, Windows I/O state and selector.**
https://github.com/tokio-rs/mio/blob/v1.2.4/src/sys/windows/mod.rs#L64-L68
https://github.com/tokio-rs/mio/blob/v1.2.4/src/sys/windows/selector.rs#L245-L252
Source: InternalState Drop marks deletion; pending selector poll cancellation is explicit.
No complete socket-destructor/send call-chain audit performed; no Mio defect conclusion.

## Official public-issue results and routing limits

- https://github.com/rust-lang/rust/issues/163997 : “TcpStream::try_clone after connect_timeout can return a handle whose shutdown fails with WSAENOTCONN on Windows.”
  Actual issue body fetched, open at retrieval. Reporter says Rust1.98.1,10057 on cloned shutdown, not successful shutdown plus10054. Not a match or confirmed fix.
- https://github.com/tokio-rs/mio/issues/415 : “Mio TcpStreams are not closed.”
  Actual body fetched, closed at retrieval; historical Mio0.5 socket exhaustion/10057. Comments/fix not inspected; no1.2.4 applicability claim.
- https://github.com/tokio-rs/tokio/issues/4665 : “TcpStream::shutdown on macOS on localhost yields error.”
  Body fetched from source-linked issue, closed; Tokio1.18.1/macOS NotConnected report. Explains normalization context, NOT a Windows reset fix.
- Second focused search surfaced Mio PR2003 and issue2011 about NamedPipe; not TCP evidence. Issue1612 readiness search hit not body-verified or adopted.
- Context7 resolve returned an exact tokio-1.54.1 index, but query returned reactor-refactor design prose, not shutdown API answer. Two calls total; exact source then fetched via gh.
- Exa installed schema exposes crawling_exa, not template web_fetch_exa; actual batch call failed401 missing server key. No credential/config access; Tavily extract fetched actual bodies.
- Tavily ran2 restricted keyword searches and2 body extractions. gh made8 public read requests, all exit0.
- No Context7 CLI installation, new GSD discussion, exhaustive search, or external model consultation performed.

## Suggested next counterfactual (NOT executed or pre-authorized by this report)

**First test necessary-cause hypothesis with an ownership barrier, not a sleep.**
At existing plain-TCP seam preserve request/response bytes, read fragmentation, socket options, Write shutdown and client read-to-EOF.
Compare immediate server Drop with one arm retaining the exact accepted stream until a bounded in-process channel receives the client's terminal read outcome.
Client reports byte count/exactness/EOF-or-error, then stays owned until server acknowledges final Drop; server lifetime/event order logged numerically.
No additional network bytes, altered half-close, header deletion, reset swallowing or no-delay/linger tweak.
Use pre-agreed finite connection count, deadlines for each blocking operation/channel, and join all tasks/threads before asserting.
If reset occurs before server Drop in retained arm, immediate server Drop is NOT necessary in that reproduction.
If it disappears, lifetime/scheduling dependence is supported, not causation proved; a finite pass cannot prove reliability.
Timeout is an inconclusive outcome, not a clean pass or reason to leak the retained socket.

**Separately, documented graceful-close guidance is a protocol experiment, not the same one-factor test.**
Use explicit send shutdown, bounded receive-to-EOF, then release. Peer must cooperate; cap bytes/time and treat reset/timeout distinctly.
Waiting for server receive EOF when client refuses to half-close until server closes creates a protocol deadlock.
Do not combine new peer half-close behavior with the ownership-only arm and attribute results solely to Drop.
EOF/FIN is transport completion, not proof of application processing; application acknowledgement would change the protocol.

**Public Host seam limitation:** keeping Host/server task alive does not prove a connection socket remains owned.
Only a documented public per-connection graceful-close/ownership seam would test the same condition there.
No such seam is asserted from these docs. Raw-TCP result cannot authorize a Host/HTTP transport rewrite.

## Write boundary / verification

Only this NEW note and own NEW upstream artifacts were created. Existing native prompt/start/intent files were read, not rewritten.
Integrity evidence: `upstream/integrity-before.json` and `upstream/integrity-after.json`.
Frozen397 paths, prior planning/raw artifacts and temporary-probe absence are checked independently of test execution.
Final check:397/397 match,3397 prior planning/raw artifacts unchanged, no unexpected old-tree additions; probe absent.
Isolated receipt hash chain verified:30 records (15 attempts plus15 outcomes), no broken link.
No Cargo/test/runtime command was run in this research. Parent owns all further authorization and native disposition.

## Parent readback and provenance correction

Parent read full report/source-evidence and pinned primary snippets. Later
Windows std source audit/observer references are in
.tmp-b3i-startup/upstream2/REPORT.md; these do not establish a reset cause.
Parent found start.stdout's printed checkpoint path and requested isolated
native-home absent at readback. Command exit0 alone is not native state proof.
Native research state location/isolation is UNVERIFIED; no complete/fail/force
or unverified global-state restoration attempted. This supersedes any earlier
isolated-native-home assumption; actual egress receipt homes were independently
verified and are not equivalent to a native workflow home. Delivery stays blocked.
