# B3i02 Transport Capture Analysis

Latest operator disposition: resume independent development, pause diagnosis.
HTTP address A-B-A and failed WSL-off evidence:
.planning/debug/b3i02-windows-http.md.
Gate is not fixed or waived; no new capture/WFP/UAC work.

Date: 2026-11-17. Disposition: BLOCKED, root cause not established.
No application fix, gate waiver, login enablement, commit or push.

## Scope And Provenance

Two authorized PktMon captures used a single self-created IPv4 loopback TCP
listener, one exact IP/TCP/port filter, and synthetic request/response bytes only.
No extra ETW providers, real credentials, policy changes or tool installations.
Both sessions stopped, converted their own ETL locally and removed their sole
owned filter successfully. All elevated processes have exited.

Earlier UAC cancellation, my regex-construction bug and localized-status guard
stops remain recorded, not relabeled as successful captures:
`.planning/debug/b3i02-windows-http.md`.

| Run | Capture-command upper bound | Clean EOF | Reset after 309 bytes | Zero-byte reset |
| --- | --- | --- | --- | --- |
| v4 | 2.0090371 s | 17 | 2 | 1 |
| v5 | 2.13215 s | 15 | 2 | 3 |

Each run contains 20 exchanges. All server exchanges reported success.
These are raw synthetic diagnostic connections, not original HTTP acceptance
and not proof that their resets share the HTTP failure's cause.

Raw artifacts remain local and immutable under:

- `.tmp-b3i-resume/elevated-capture-v4/`
- `.tmp-b3i-resume/elevated-capture-v5/`

Each directory's `offline-analysis.json` contains normalized events, exchange
outcomes, raw-artifact hashes and limitations. Converted text is UTF-16/BOM.
The v5 report also defines its CSV case fields and precise UTC FILETIME clock.

## Observations

v4 contains 25 DROP records: 16 endpoint-not-found, 8 arbitration-unhandled,
1 received-RST. It lacks per-case client endpoints, so never infer case identity
from ephemeral-port order.

v5 adds actual client ports and call-boundary timestamps without changing
protocol bytes, socket options, timeouts or capture flags. It contains 8 DROP
records. All 8 map unambiguously to an observed case by actual endpoint.

| v5 cases | API outcome | Captured records |
| --- | --- | --- |
| 8, 20 | Complete 309 bytes and clean EOF | 4 endpoint-not-found + 2 arbitration-unhandled |
| 1, 16 | Complete 309 bytes then 10054 | 1 received-RST each |
| 10, 12, 19 | Zero bytes then 10054 | None |

The generic endpoint-not-found/arbitration labels therefore do not identify a
failed exchange. Their presence alone is not a valid root-cause diagnosis.
This does not establish that every such drop in every context is harmless.

One received-RST record's timestamp precedes the failed read's return; another
follows that case's read completion and client disposal in the correlated clocks.
Neither demonstrates where the first reset originated or why it was generated.
Timestamp comparison includes a conservative 10 us guard band, NOT a measured
cross-clock synchronization error bound. Endpoint/outcome correlation does not
depend on that timing assumption.

Neither run contains a captured SYN or data-bearing segment despite many clean
exchanges. Installed `pktmon start help` and Microsoft's start reference confirm
that 0x010 means raw packets and the default type is ALL, not drop-only.
ETL reports EventsLost=0; that is a collector loss counter, not hook coverage.

Most importantly, v5's three zero-byte failures have no corresponding captured
packet event. Absence of a packet record does not prove packet loss, absence of
RST, or a faulty receive API. The current observation point is insufficient.
Do not generalize this finite result to all PktMon versions/configurations.

## Original Windows Gate Rechecked

After both sessions stopped and cleaned up:

```text
cargo test --offline --locked -p ontoforge --lib serve::tests:: -- --test-threads=1
exit 101; 3 passed, 2 failed; both failures Windows 10054
```

Failing tests remain:

- `serve_query_key_survives_restart_and_is_independent_of_auth`
- `serve_real_listener_auth_and_shutdown`

Evidence: `.tmp-b3i-resume/post-capture-serve-suite.{json,stdout,stderr}`.
399 frozen source/configuration hashes still match the pre-diagnosis baseline.
Original assertions and production transport behavior are unchanged.
Existing native checkpoint remains failed, workflow ledger active, not accepted.

## Next Boundary

No justified source fix follows from these captures. Do not add sleeps, change
linger/headers, suppress resets or substitute Linux acceptance.

A new observation point must cover the relevant loopback stream while retaining
strict self-owned IP/port scope. Microsoft's `Add-NetEventWFPCaptureProvider`
documents loopback capture and IP/TCP-port parameters, but local availability,
safe combined filtering and coexistence constraints are not established.
Only public documentation has been read; no WFP command/state query has run.

Proposed next step is ordinary-permission, read-only capability/help inspection
of that built-in tool, not a capture, elevation, installation or firewall-policy
inspection. It needs an express scope choice. Any later session needs separately
reviewed bounds and approval; existing sessions/providers must not be removed.

## Static Capability Check Subsequently Approved

User expressly approved static metadata/local-help inspection only.
Ordinary file reads confirm NetEventPacketCapture manifest 1.0.0.0 and the
WFPCaptureProvider IPAddresses/TCPPorts/CaptureLayerSet parameters. No local
help XML exists in that module directory.

Evidence: `.tmp-b3i-resume/wfp-capability-preflight.json`, including hashes.
No module was imported and no WFP command, session/provider-state query,
firewall/driver/policy inspection, elevation or capture was executed.
Parameter presence does not prove combined filtering or working capture.
Strict IP+port conjunction and safe prerequisites remain open; review public
documentation first. Any actual execution requires separately explicit consent.

Follow-up official Add/Set documentation confirms within-array OR matching and
single-provider coexistence constraints, but did not establish the required
cross-parameter conjunction. Do not infer it from parameter names or run a broad
capture as a trial. This is a technical safety blocker, not missing elevation.
