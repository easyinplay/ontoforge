# B3m01 Independent Opinion Disposition

Status: user selected explicit trust for extra audiences; implementation contract
in quick261118-pbc PLAN. No browser/A5 acceptance.
Research:../../research/b3m01-id-token-validation-research.md.
Current context:quick261118-pbc CONTEXT.

## Independence and evidence

Parent initial judgment was saved before invocation and was not supplied.
Question contains only requirements/current capabilities/constraints/source facts.
Explicit Devin CLI --model swe-2-high exited0 with empty stderr; fresh ATIF export
contains SWE-2 High/swe-2-high and zero observed tool calls.413 source hashes match.
Artifacts:.tmp-b3m-id-token/{swe2-question.md,swe2-invocation.json,swe2-session.json,
swe2.stdout,swe2-readback.json,parent-initial-judgment.md}.
Research checkpoint complete/readback returned evidence:none_declared; it does
not certify artifacts. Parent separately read all84 research lines and checked hashes.

## Agreement

New console-specific module validates actual signatures plus ID-token profile,
preserves exact source iat/exp and verification time in a private/redacted result,
and reuses principal projection without reusing the API bearer verifier verbatim.
Key acquisition and time require deterministic seams; crypto is real in tests.
Generic JWT claim defaults cannot implement strict issuer/date/profile checks.
No network/listener tests, HTTP/auth activation, discovery/exchange or session
creation in this leaf. Identity output grants no permissions.

## Material disagreement resolved by user

User answer: **显式信任（推荐）**. Extra audiences require operator trust;
azp alone is insufficient. Default trust is console client only. The matrix's
recommended column is adopted; SWE-2's unrestricted-extra acceptance is rejected.

Parent: require console client membership AND explicitly trusted additional
audiences; default additional-trust set is empty. Multi-audience azp must match
console client; any present singleton azp must also match.

SWE-2: deduplicate aud and accept arbitrary extra recipients whenever azp equals
console client. Its stated reason is benign IdP extras and binding the presenter.
It explicitly labels this an owner-decision item.

Parent does not accept azp as evidence that other recipients are trusted.
OIDC Core errata2 §3.1.3.7 step3 requires rejecting untrusted extra audiences.
Azp and the application's additional-audience trust set answer different checks.
Recommended concrete policy has a trusted-extra-audience set supplied only from
operator trust-root configuration, not browser input or management API. Empty
default still accepts ordinary console-only tokens. Known extras can be configured.
This chooses compatibility explicitly rather than treating every recipient trusted.

Assume issuer/signature/nonce/time pass and client_id is `console`:

| aud / azp | Recommended policy | SWE-2 proposal |
| --- | --- | --- |
| `"console"` / absent | accept | accept |
| `["console","ontology-api"]` / `"console"` | accept only when ontology-api explicitly trusted | accept |
| `["console","unconfigured-service"]` / `"console"` | reject | accept |
| multi audience / missing or wrong azp | reject | reject |
| console-only / present wrong azp | reject | reject |

Choice affects accepted credentials and operator trust and was explicitly
adjudicated before code. The selected public seams/tests are in the quick PLAN.

## Technical corrections and later plan work

- Resolver must carry checked alg as well as kid; actual cache key(kid,alg) needs
  both. Return/ownership must match Arc<DecodingKey>; borrowed-cache plus 'static
  pseudocode is not a compile-ready contract. Keep cache metadata gaps visible.
- Caller-supplied now before an async fetch cannot silently become actual
  verification-completion time. Sample a trusted clock at the correct stage,
  or use a synchronous core after resolution; settle a deterministic interface.
- Fixed zero grace matches existing session policy. Do not add speculative
  positive-leeway configuration or unchecked exp+leeway arithmetic.
- Full900s session eligibility stays in the existing temporal seam; output must
  not claim session eligibility merely because a token's exp has not passed.
- Parent can accept duplicate audience values as set semantics (no new recipient);
  no standard fact requires rejection solely for duplicate array entries.
- No custom typ requirement. Explicit incompatible-purpose handling and trusted
  token-response provenance must be resolved, not claim generic crypto proves type.
- Borrowed raw input cannot be claimed erased by the validator. Minimal output
  omits nonce/raw claims for data minimization, not a claim that nonce knowledge
  alone bypasses single-use state/browser binding.
- Strict integral dates, nonnegative optional nbf, input limits, safe diagnostics
  and tests are to be specified before implementation.

These are implementation/provenance corrections within the shared direction.
Additional primary-source checks for subject length and explicit access-token
typing are in research/b3m01-profile-addendum.md. B3i02/A5/full login remain open.
