# B3n02 Offline Console Configuration

Status: scoped functional verification and independent review passed.
Scope: quick261119-1u5 PLAN. No native delivery checkpoint was run for this slice.

`[console]` is optional. It accepts a client registration and exactly one
secret reference, not a plaintext secret. Parsing never resolves the reference.
`policy_from_server_config` selects exactly one existing `[[auth.oidc]]` by literal
issuer, inherits its configured JWKS URL and algorithms, and builds only the
offline discovery policy. It returns `None` when the section is absent.

Console assembly inherits the B3n01 HTTPS requirement for both issuer and JWKS
URLs. API bearer configurations permitting loopback HTTP are unchanged.
Discovery deduplicates configured algorithms in local order, as in B3n01. It
does not construct an ID-token validator; later assembly must use the distinct
admitted algorithm list, not the unprocessed TOML list.

## Evidence

- 9 new seam tests and 113 selected engine/auth regressions passed, offline and
  locked. Workspace fmt, targeted all-target Clippy with warnings denied, and
  strict engine/auth rustdoc passed. Parent reran fmt and checked the diff.
- Retained evidence includes two compiler REDs, a malformed-field behavioral
  failure before correction, and final GREENs. One fixture delimiter was changed
  after the paired run for Clippy and was retested.
- Parent reconciled all 429 live source hashes; 425 of 427 baseline paths are
  unchanged, with two changed source files and two new tests. Evidence:
  `.tmp-b3n02-console-config/worker/`.
- Standards review `ae6e9090`: no hard findings. Spec review `b2c73da6`: two
  observations on inherited HTTPS and duplicate-algorithm handling; neither
  requires changing the locked offline interface or existing policies.

No startup consumer, network request, TLS provenance test, credential lookup,
code exchange, login or session issuance. Windows HTTP/B3i02 remains deferred
and failed. Phase 13, A5 and browser login are not accepted.
