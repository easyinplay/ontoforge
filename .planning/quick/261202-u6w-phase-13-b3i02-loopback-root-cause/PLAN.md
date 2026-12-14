# PLAN: B3i02 Windows Loopback 10054 Root-Cause Investigation

GSD Quick `261202-u6w` (B3i02 slice) — systematic root-cause investigation.
Sister parallel task: `261202-l5t` (coherence-race harness) shares the batch — irrelevant here.

Created: 2026-12-02
Status: ACTIVE — live evidence collection in progress

---

## Problem statement

**Failure signature:** `Os { code: 10054, kind: ConnectionReset }` on raw TCP reads
against 127.0.0.1 loopback listeners, occurring mid-stream before assertions evaluate.

**Blocking:** P-14 mandatory — all real-listener tests on Windows loopback block.

**Key discriminators already established (from prior debug record):**

| Observation | Interpretation |
|-------------|----------------|
| 127.0.0.2 same process: 20/20 clean | Not a general loopback problem — 127.0.0.1 specific |
| 127.0.0.1 same process: 9-11/20 resets | IPv4 loopback path problem, not process-local |
| 127.0.0.1 separate process: 10/20 resets | Not same-process necessity |
| ::1: PermissionError 10013 at connect | IPv6 loopback unusable — separate, unrelated issue |
| WSL off: still 10054 | WSL not the cause (but doesn't exonerate installed network layers) |
| PktMon v5: 2 full-309 RSTs at failed cases, 3 zero-byte cases invisible | RST before failed read confirmed for full-309 cases; zero-byte path unobserved |
| Storms last hours/days, then clean windows | Time/environment-dependent, not deterministic |

**Prior capture evidence (v4/v5 PktMon):**
- Component 133 (Rx/IP layer) DROP events
- Reasons: "INET: transport endpoint was not found" (16), "Arbitration unhandled" (8), "INET: received RST" (1)
- Zero-byte reset cases have NO packet events — path invisible at that capture point
- No SYN or data-bearing segments captured despite 17 clean exchanges
- EventsLost0 (collector counter only, not hook coverage proof)

**Named but unproven candidates:**
1. mihomo TUN core (clash-mihomo-core process observed running)
2. Windows Filtering Platform third-party callout
3. TCP chimney offload / autotuning interaction with loopback
4. Windows 11 build 26300 transport regression (version fact, not blame)

---

## Investigation design

### Critical fork question

Does a bare TCP repro (no ontoforge code) fail? This determines whether:
- **YES** → OS/network-stack level — investigate WFP/TUN/offload
- **NO** → ontoforge/axum/tokio specific — investigate our stack

### Section 1: Minimal repro harness

Design: standalone Rust TCP echo server + client, loopback only, no ontoforge dependencies.

**Harness A — Continuous monitor:**
- Binds 127.0.0.1:PORT (ephemeral or fixed low port)
- Client connects, sends 340 bytes, reads 309 bytes
- Logs every outcome with UTC timestamp, local/remote port, bytes read, error kind
- Runs continuously in background — catches storm windows passively
- Compares 127.0.0.1 vs 127.0.0.2 in parallel (two servers, two client threads)

**Harness B — Burst probe:**
- Same protocol but 20 rapid-fire connections
- Reports per-connection outcome distribution
- Used for active evidence capture during storm windows

**Key protocol invariants (match prior evidence):**
- Request: exactly 340 bytes
- Response: exactly 309 bytes
- No socket options changed (no linger, no Nagle toggle)
- Client sends full request then shutdown(Write), reads response to EOF
- Server reads full request, writes full response, closes cleanly

### Section 2: Systematic variable isolation

Ordered by discriminative power:

1. **127.0.0.1 vs 127.0.0.2** (already confirmed 0.2 passes — repro confirms
   whether this still holds in a bare harness, ruling out project code)
2. **System load correlation** — run harness during cargo build storms and idle periods
3. **WSL state** — already tested off; confirm wsl running/stopped correlation
4. **TUN/mihomo** — read-only: check if clash-mihomo-core is running during storms
5. **Windows TCP global settings** — read-only `netsh interface tcp show global`
   (chimney offload, autotuning, RSS, netdma — all read-only queries)
6. **WFP filter inventory** — `netsh wfp show filters` (read-only, large output — parse for loopback rules)
7. **Windows Defender / AV status** — `Get-MpComputerStatus` (Defender only, read-only)
8. **Third-party filter drivers** — `sc query` for known filter driver names (read-only service query)

### Section 3: Active storm evidence capture

When harness reports failures, capture:

1. **netstat -ano** — TCP connection states around failure timestamps
2. **Get-NetTCPConnection** — PowerShell structured view
3. **netsh interface tcp show global** — confirm settings haven't changed
4. **Event Viewer System log** — entries within ±60s of failure timestamps
   (source filter: Tcpip, Netbt, netbt, WFP)
5. **TCP retransmit stats** — `netstat -s` TCP section
6. **Process list correlation** — is clash-mihomo-core/warp running during failures?

### Section 4: Ranked hypothesis matrix

| Rank | Hypothesis | Test | Falsifier |
|------|-----------|------|-----------|
| H1 | mihomo TUN intercepts 127.0.0.1/8 traffic via Windows route rules | Compare harness outcome with mihomo running vs. not running (read-only: observe correlation first, then if needed ask user to toggle) | Harness passes even when mihomo is running during a storm |
| H2 | WFP third-party callout drops loopback SYN-ACK or data segments | `netsh wfp show filters` — look for non-Microsoft providers with loopback rules | No third-party loopback WFP rules found AND harness still fails |
| H3 | TCP chimney/autotuning misinteraction on loopback path | `netsh interface tcp show global` + correlate settings with failure windows | Settings unchanged across storm/clean windows |
| H4 | Windows 11 26300 loopback transport regression | Harness fails on clean boot with no third-party network software | Harness passes on clean boot state |
| H5 | Port exhaustion / ephemeral port reuse collision | Correlate failure ports with TIME_WAIT density in netstat | Failures occur on ports with no recent TIME_WAIT entries |

### Constraints (hard)

- NO registry/system configuration changes without explicit user approval
- NO address replacement in tests (127.0.0.1 → 127.0.0.2) as a fix
- NO disabling security software
- NO driver updates
- NO elevation/UAC unless explicitly approved for a specific script
- Read-only diagnostics only; repro harness is user-space code (permitted)

### Deliverable

Root cause identified with evidence, or bounded surviving-hypothesis set with
discriminating experiments. Remediation options ranked by invasiveness.

---

## Live evidence log

(Evidence entries appended as investigation proceeds — see FINDINGS.md)
