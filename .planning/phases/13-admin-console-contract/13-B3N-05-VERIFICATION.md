# B3n05 Offline Discovery IP Approvals

The optional `[console].discovery_allowed_ips` list grants exact IP approval
for discovery of the selected issuer only. It defaults to empty and accepts
at most 64 literal IPv4 or IPv6 addresses. The config-to-policy path enforces
the same cap on programmatically constructed DTOs. `pin_configured` uses the
existing pin checks, including IP-literal matching and prohibited addresses.

38 scoped offline tests passed; the five manual TLS cases were not run.
Build, fmt, Clippy and strict auth rustdoc passed. Parent verified 433
live source hashes and the bounded delta (five changed, 428 unchanged);
`git diff --check` passed. Evidence, including pre-fix test failures:
`.tmp-b3n05-ip-approvals/worker/verification.md`. Native delivery checkpoint
was not run for this slice.

No DNS lookup, network request, credential resolution, CA trust change or
runtime wiring. B3n04 remains the local TLS evidence. B3i02, browser login,
A5 and full Phase 13 acceptance remain open.
