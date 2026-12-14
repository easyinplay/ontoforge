# B3n04 Local TLS Verification

The approved Windows loopback fixture exercises the pinned discovery request
path without changing production TLS trust. Five live cases passed:

- The approved `127.0.0.1` pin received a TLS connection with the configured
  DNS name in SNI, original host and port in HTTP, and expected discovery path.
- Matching SAN and fixture CA admitted metadata; wrong DNS name with the same
  leaf and root failed at TLS, with no HTTP request.
- Matching DNS name with platform roots only likewise failed at TLS.
- A same-origin 302 was rejected without a request to its target. A direct
  request to that target succeeded in the positive control.

The fixture uses temporary credentials generated for the test, a private
`cfg(test)` root seam, and no changes to system trust or DNS. The tests are
ignored by default. The worker recorded compiler and missing-root REDs,
then five live GREENs and 34 offline passing tests. Build, fmt, Clippy and
rustdoc passed. The parent reviewed the fixture and observed event records,
checked all 433 source hashes, independently checked formatting and diff, and
confirmed no temporary key directories remained.

Evidence: `.tmp-b3n04-tls/worker/verification.md` and
`green-runtime-final.log`. Native `task-deliver` returned `evidence: verified`
for this scoped result (`.tmp-b3n04-tls/task-complete.log`). This does not establish deployed IdP behavior,
general egress enforcement, Windows B3i02, A5, login or Phase 13 acceptance.
