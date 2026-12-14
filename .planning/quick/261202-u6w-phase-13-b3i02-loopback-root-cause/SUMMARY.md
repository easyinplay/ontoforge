---
status: complete
completed: 2026-12-03
---

# 261202-u6w (B3i02) — Windows loopback 10054 root-cause investigation

## Outcome

Root cause CONVICTED with smoking-gun evidence. Blocker cleared by owner action
(AdGuard exited); listener tests verified green again 2026-12-03.

## Root cause

**AdGuard for Windows v8.1.0 Nightly 16 (5701)** — `AdguardSvc.exe` plus the
`adgnetworkwfpdrv` WFP kernel driver — performed DPI-based MITM interception of
loopback HTTP traffic. When a client sent HTTP-shaped bytes (`GET / HTTP/1.1`,
including lowercase) to 127.0.0.1 on any port, AdGuard injected its own blocking
page or RST the connection.

Smoking gun: passive capture of bytes the server never wrote — the client
received 96,773 bytes starting `HTTP/1.1 502 Bad Gateway` with AdGuard
blocking-pages branding (`blocking-pages - Blocking pages for AdGuard projects
@version v2.1.0.184557088`) after the server sent only a 100-byte response.

## Discriminating evidence matrix

- Payload content dependence: `GET / HTTP/1.1` → 0/30 clean; null bytes → 28/30;
  random bytes → 25/30 — content-based filter, not rate/port/connection level.
- Address specificity: 127.0.0.1 → 90.5% clean; 127.0.0.2 → 100%; 127.0.0.3 →
  100% — AdGuard filters only localhost proper. Explains the debug record's
  long-standing ".2 passes where .1 fails" observation.
- Rate independence: failures persisted at 1 conn/sec (20%) — not ephemeral port
  exhaustion, not rate limiting.
- Passive connections (no client bytes sent) stayed healthy 3+s — triggered only
  by outbound HTTP-shaped bytes.
- Ruled out: ephemeral port exhaustion, TCP chimney/autotuning, WSL, mihomo as
  primary (mihomo may explain secondary ::1/10013 effects; not pursued — not on
  critical path).

## Critical fork answer

Bare Python-stdlib loopback repro (zero project code) FAILED with the same
signature — OS/network-stack level, never the ontoforge/axum/tokio stack. Every
"flake" disposition recorded in prior slices (compensating twin evidence,
window-dependent storms) was this middlebox's interference pattern.

## Resolution

Owner exited AdGuard 2026-12-03. Verification: `real_serve_startup_registers_
no_login_routes_and_makes_no_provider_connection` green — the first clean pass
in 2+ days. Note: `adgnetworkwfpdrv` still shows RUNNING after service stop
(kernel driver lifecycle); filtering behavior is confirmed stopped by evidence,
but if symptoms return, the driver unload state is the first thing to check.

## Remediation record (for P-14 and future reference)

- Lowest-invasive permanent fix if AdGuard is reinstalled: loopback/localhost
  exclusion in AdGuard network filtering settings (or disable "filter localhost"
  if offered).
- The `127.0.0.2` workaround remains forbidden — it masks rather than fixes, and
  other dev tools would still be hit.
- P-14 validation matrix must still disposition this class of environmental
  risk per the boundary document: detect middlebox interference rather than
  retry into silence. The investigation artifacts in `.tmp-b3i02-investigation/`
  (repro harness, monitor-001.jsonl with 2,827 connection outcomes) are the
  reusable detection harness.
