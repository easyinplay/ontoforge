# Independent Runtime Control

Status: diagnostic result only. B3i02/Windows HTTP acceptance remains BLOCKED.
The original Rust/HTTP assertions and production code are unchanged.

## Actual Result

Same source bytes,20 sequential connections per installed Python runtime:

| Platform | Python | Complete309 + clean EOF | Zero-byte10054 | Direct exit |
| --- | --- | ---: | ---: | ---: |
| Windows | 3.14.9 | 17 | 3 | 1 |
| WSL Ubuntu26.04/Linux | 3.14.4 | 20 | 0 | 0 |

All40 server exchanges completed without reported error. Windows failures were
cases8,9,20, all client ConnectionResetError10054 before receiving any bytes.
Neither process timed out; measured process durations0.35s/5.13s include startup.
These are40 diagnostic connections, not40 Cargo tests or a failure-rate estimate.

## Seam And Reproduction

Source and raw evidence:.tmp-b3i-startup/runtime-control/.
Program:tcp_control.py; direct receipts:windows.json/linux.json with stdout/
stderr siblings. Source SHA256:
4f7851bab09114b315f6d4a8981b58b1de1da5bf4bd3f407ab35b1ca6de56d17.

Only Python standard-library socket/thread facilities, synthetic bytes,
IPv4 loopback and ephemeral ports. Server reads24+316, sends309, performs
shutdown(SHUT_WR), then closes. Client sends340 and reads to EOF with deadlines.
All server threads joined before final results/assertion. No HTTP/auth/ontology,
Rust/Tokio/SQL, socket-option change, sleep or response-error suppression.

Windows exact invocation was installed Python3.14.9 with `-B -`, program supplied
on stdin. WSL exact invocation:
`wsl.exe -d Ubuntu-26.04 --exec python3 -B -`, identical stdin bytes.
Each owned child had180s outer bound; no timeout/kill was needed.
No install, external network, settings/security/provider inspection, elevation,
packet capture or Cargo job. No production/helper/test/lockfile edit.

The retained probe is explicitly diagnostic under .tmp, outside Cargo discovery.
TDD not applicable to this runtime control; original regression tests unchanged.
Existing GSD debug resumed; init.debug returned0, no typed-agent/model claim.
No native COMPLETE/acceptance, commit or push.

## Interpretation

Verified: observed zero-byte10054 also occurs outside the Rust/HTTP application.
The new bootstrap implementation is unnecessary for this independent symptom.
This strengthens the reason NOT to patch ontology/auth/keyring code speculatively.

Not established: same cause as original HTTP failures; a Windows/Rust/provider
defect; reliability of either platform; a specific component requiring changes.
Python versions differ; scheduling, OS and environment differ between runs.
Linux success cannot substitute for required Windows acceptance.

## Approved Read-Only Catalog Check

User explicitly approved the catalog-only boundary. Executed
`netsh.exe winsock show catalog` without elevation; exit0 in0.12s.
Evidence:.tmp-b3i-startup/winsock-catalog/catalog-summary.json.
Captured stdout in memory only; no raw catalog, provider DLL path/GUID fields,
stderr or private connection data retained. Saved38 description rows representing
19 distinct displayed descriptions, not38 independently verified providers.

Names include MSAFD/RSVP/Hyper-V and namespace entries. No causally actionable
non-system component was identified from names alone. The name-prefix categories
are heuristic and NOT signature/publisher verification; unclassified does not
mean third-party. Catalog scope cannot exclude network-layer interference.

Two description values themselves were system DLL resource references. Initial
tool output inadvertently included these system references; saved summary now
uses placeholders and records the correction. No personal path or credential
was involved; original tool output cannot be withdrawn.

No reset/repair, uninstall, firewall/security policy access, installed-software
enumeration, private connection lookup, capture or configuration change.
Read-only catalog permission does NOT authorize broader system diagnostics.

Next material decision: keep B3i02/Windows acceptance blocked while proceeding
only with independent non-HTTP session work, OR keep feature work paused pending
a separately approved deeper platform diagnosis. Neither option marks the failed
gate green, disables tests, accepts release/UAT, or activates cookie login.

## Integrity

Before/after SHA256 comparison:all397 frozen source/manifest paths match worker
manifest; receipt runtime-control/source-integrity.json. Old evidence untouched.
The earlier stable-doc directory-size metadata caveat remains unchanged.
Final document/source diff and probe syntax/output checks recorded separately
in runtime-control/final-check.json. Functional delivery stays BLOCKED.
