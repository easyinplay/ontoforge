# B3j03 Origin Policy Context

Gathered:2026-11-18. Status:ready for implementation.

User explicitly selected "确认严格方案" for the public constructor/verify/
diagnostic seam and one-subagent TDD implementation. Scheme/host/port equivalent
but noncanonical field values are rejected, including case variants and :443.
No HTTP route wiring. Details and acceptance criteria:261118-eqx-PLAN.md.

Phase13 section6.4 supplies the Origin+CSRF requirement. Existing reqwest::Url and
locked url2.5.8 support canonical origin validation; no dependency changes.
The library's canonical serialization has been checked against Context7 and
pinned cache source. Request matching itself uses the validated expected bytes.

Independent development continues while B3i02 is failed/deferred. No network
component toggle or further diagnostic observation is authorized by this choice.
