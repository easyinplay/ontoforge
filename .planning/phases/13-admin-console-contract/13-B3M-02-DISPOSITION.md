# B3m02 Independent Opinion Disposition

Status: accepted — user chose strict key_ops policy.
Facts:../../research/b3m02-jwks-metadata-research.md.
Context/continuation:quick261118-u8f CONTEXT.

## Independence

Parent initial judgment saved before fresh explicit --model swe-2-high invocation,
not supplied in the requirements/state/constraints/facts-only question.
CLI exit0/empty stderr; export SWE-2 High/swe-2-high, zero tool calls, unchanged419
source hashes verified. All artifacts:.tmp-b3m2-jwks-policy/swe2-*.
Research native complete/readback was none_declared, not artifact-verified.

## Shared direction

Raw metadata must be inspected before lossy typed conversion. Unknown/encryption/
non-string declared alg must not silently become absence. Offline public-interface
tests should exercise real crypto and the same admission used by the cache.
Successful empty filtering remains replacement, not stale fallback. No cache
timing/same-kid retry redesign, HTTP activation or dependency changes.
Optional metadata absence is distinct from explicit invalid declarations.

## Corrections, not owner-selectable facts

SWE-2 incorrectly calls current duplicate handling first-wins: current code drops
ALL eligible duplicate kids. That behavior is retained, not replaced under a false
compatibility claim. It also conflates ignoring unknown MEMBERS with operation
VALUES; RFC7517 permits extension operation strings but does not mandate ignoring
them. use:sig plus verify+encrypt is not automatically consistent.

Null is not the specified JSON form for use/alg/key_ops. Family + configured
allowlist/header equality does not satisfy RFC8725's separate one-key/one-alg
requirement. Missing-alg binding remains a real design obligation, not “no gain.”
Decoded RSA byte count alone does not establish modulus bit length; leading zeros/
high-bit magnitude matter. d/k alone is not exhaustive private-material detection.
Any implementation must resolve these correctly, not copy the proposal literally.

The proposed preloaded cache constructor also introduces static/no-refresh modes
not requested by this task. A real pure key-set consumption seam can be considered
without claiming those runtime modes are already authorized/needed.

## Remaining application choice

Parent prefers present key_ops exactly ["verify"] for the public verification
profile. SWE-2 recommends any array containing verify, including other operations.
That broad recommendation cannot override mandatory type/duplicate/use-consistency
checks. Unknown extension semantics are not implemented; explicit known conflicts
with use:sig must reject under either policy.

The broad compatibility policy selects verification whenever verify is present,
without claiming other operation values are supported. It ignores unknown values
for selection and permits unrelated mixed operations only when no explicit use
contradiction exists. That departs from the SHOULD against unrelated combinations;
it is an application compatibility choice, not a standards MUST.
The sign+verify pair is explicitly permitted by RFC, while jose's public WebCrypto
import rejects sign usage. Neither policy below is universally mandated by RFC.

| key_ops | Strict public-verification policy | Contains-verify compatibility |
| --- | --- | --- |
| absent | allowed subject to remaining policy | same |
| ["verify"] | allowed | allowed |
| ["sign","verify"] in either order | reject | allowed |
| ["sign"], [], null, non-string, duplicates | reject | reject |
| verify plus unknown operation | reject | allow for verification only |
| verify plus encryption, use absent | reject | allow, SHOULD-level exception |
| verify plus encryption, use:sig | reject | reject, explicit conflict |

Recommendation: strict public-verification policy. It states exactly the operation
this source serves; documented omission-based provider compatibility remains.
The compatibility alternative changes accepted keys and therefore requires user
adjudication under the standing process. It must not be advertised as proving
unknown extension semantics or universally consistent key intent.

Implementation contract:quick261118-u8f PLAN defines interface and binding scope.
No raw metadata fix may be advertised as complete one-key/one-alg enforcement.
Full A5/browser/Windows gates remain open regardless of this choice.

## User Decision

User selected “仅 verify（推荐）”. Present key_ops must be exactly ["verify"];
absent remains allowed subject to all other checks. Sign+verify, mixed/unknown/
duplicate/empty/non-string/null declarations reject the key. This is the locked
application profile, not a claim RFC universally forbids related operation pairs.
No permission to relax algorithm binding, duplicate-kid handling or other gates.
