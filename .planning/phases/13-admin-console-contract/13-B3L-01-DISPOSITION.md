# B3l01: Pending Login Opinion Comparison

Status: user selected retain-on-wrong-cookie; interface/test plan now locked.
At decision time409 source paths still matched B3k02. Implementation follows
quick261118-ml8 PLAN; no browser or A5 acceptance.
This follows the user's rule: research, independent SWE-2, compare, ask only when
substantively different.

## Provenance

Research completed first:
.planning/research/b3l01-login-transaction-research.md
(Keycloak26.8.2 / Kratos v26.2.0, primary version-pinned sources).
Raw evidence:.tmp-b3l-login-transaction/:
parent-initial-judgment.md (not supplied), swe2-question.md, swe2.stdout,
swe2-session.json, swe2-invocation.json, swe2-readback.json.
Fresh Devin CLI --model swe-2-high, normal workspace trust, exit0. Export labels
SWE-2 High/swe-2-high, zero tool calls. Input only requirements/state/constraints/
facts. Parent candidate was not provided. No code review/backend-attestation claim.

## Agreed Direction

A small non-listener pending-login module is useful before discovery/ID-token
integration. Process-local first implementation, explicit restart loss of pending
flows, bounded expiry/capacity, browser binding, one-time success, redacted owned
secrets and public tests. Established-session durability remains separate.
No routes, authentication grants, new deployment trust roots or A5 waiver.

## Substantive Disagreement — Invalid Browser Binding

Given an existing unexpired state S bound to browser cookie C:

| Input sequence | Parent: validate then conditional consume | SWE-2: take then validate |
| --- | --- | --- |
| Callback S + wrong cookie | Reject, retain pending record | Reject, permanently remove record |
| Then callback S + correct C | Succeeds once | Reject; user must start login again |
| Two concurrent correct callbacks | One success, one rejection under atomic conditional consume | One success, one rejection under atomic take |
| Unknown state | Reject without affecting valid record | Same |

Parent recommends retention: incorrect browser proof must not cancel a valid
browser's pending login. State travels through browser/IdP URLs;256-bit entropy
does not establish that an attacker can never learn an existing state.
The proposal still requires atomic check-and-remove for a correct callback.

SWE-2 recommends burning on any found state, then checking cookie, to make
state+cookie guessing single-attempt. Its argument emphasizes state's256-bit
unpredictability. Tradeoff: a caller who knows S can cancel a legitimate pending
login without possessing C. Both reject the bad callback; the disagreement is
its destructive effect on the legitimate callback.

This changes the public consume contract, regression expectations and storage
operation (conditional consume vs unconditional take), not merely naming.
User answered the explicit question with “保留记录（推荐）”. Therefore validation
and conditional removal must be atomic; wrong-browser attempts retain a valid
record and do not extend its deadline. Expired records may be removed.

## Other Proposal Corrections Before Implementation

These are correctness/scope refinements, not additional user questions yet:
- begin output must make nonce available for the authorization request; the
  suggested LoginAttempt omitted it. Prefer exposing S256 challenge to early
  callers instead of exposing the verifier merely so they can hash it.
- Return-path pseudocode is insufficient: decoding once then prefix matching
  does not itself reject encoded separators/dot segments or prefix lookalikes.
  Preserve the frozen strict local/encoded-bypass rejection requirement.
- At the expiry deadline, reject; do not accept equality via a strict `now >`.
- No default TTL/cap, silent clamp, clock/store trait, entropy injection or new
  dependency is accepted solely because it appeared in the opinion. Keep the
  interface small and record necessary choices/public seams before tests.
- Hash comparison is not constant-time simply because hashing was performed;
  do not advertise it as such. Any comparison primitive/dependency needs current
  docs and explicit purpose; no custom cryptographic comparison.
- Fixed-cookie multi-tab behavior is a later browser integration choice.

Remaining full login, ID-token validation, coherent-read authorization and
Windows HTTP gates are unchanged.

## Locked Refinements

No generic store/clock framework or cookie-name/tab policy yet. Public begin_at/
consume_at take a trusted monotonic Instant, matching deterministic data-input
seams; the future caller must supply a current server observation. No wall-clock,
timer, cross-instance or restart persistence promise for these pending records.
TTL/capacity are explicit and validated, not clamped/defaulted. Exact canonical
local paths are allowlisted; prefix/wildcard syntax has no present caller need.
PKCE S256 challenge is produced inside the module; nonce is available on begin,
while verifier is exposed only on successful consumption.

Direct dependencies justified and cached: base64=0.22.1 (same pin as query crate,
S256 URL-safe no-padding encoding) and subtle=2.6.1 (fixed-size digest comparison).
Context7 resolved /websites/rs_base64_base64 and /websites/rs_subtle_subtle, queried
the relevant methods. Exact cached source confirms URL_SAFE_NO_PAD/Engine::encode,
ConstantTimeEq and From<Choice> for bool. No install/download needed.
Docs: https://docs.rs/base64/0.22.1/base64/engine/general_purpose/constant.URL_SAFE_NO_PAD.html
and https://docs.rs/subtle/2.6.1/subtle/trait.ConstantTimeEq.html.
Only auth's direct dependency edges may be added; no package/version/checksum
drift. Constant-time claim applies to digest comparison, not parsing/map lookup.
