# B3m01 Console ID-token Validator

Status: scoped delivery complete; see SUMMARY and13-B3M-01-VERIFICATION.md.
Locked under standing autonomy after user explicitly chose extra-audience trust.
Decision:13-B3M-01-DISPOSITION.md; facts in research note + profile addendum.
No new strategic/whole-phase discussion: existing Phase13 contract, one auth
module. Security interface brainstorming happened in main after primary research
and blinded SWE-2; unavailable upstream plugin/tool guarantees are not claimed.
Public seams/tests below are selected before code; standing instruction says
implement converged direction directly and ask only material disagreements.

## Delivery and trust

New console-specific module validates real asymmetric signatures and strict
ID-token claims, then returns projected identity plus exact iat/exp/verified time.
It is not Authenticator/OidcVerifier verbatim reuse, a permission grant, a session
eligibility result, a token exchange, or browser integration. No runtime activation.
Only operator-trusted construction supplies issuer/client/extra trust/keys/mapping.
Request data never chooses issuer configuration, key URI or trust overrides.

Use existing libraries; no dependency/Cargo.lock changes. Key lookup and wall time
are genuine external seams. Tests replace those dependencies, never crypto,
claim policy, projection or pending-login state. Caller/test use same interface.

## Public interface (names fixed; internal helpers flexible)

Module `ontoforge_auth::console_id_token`:
- `ConsoleIdTokenPolicy` owns explicit fields: issuer:String, client_id:String,
  algorithms:Vec<jsonwebtoken::Algorithm>, trusted_extra_audiences:Vec<String>,
  groups_claim:String, namespace_groups:bool,
  principal_attrs:BTreeMap<String, PrincipalAttrConfig>. No implicit extra trust.
  Empty extra list means console-only. Validator consumes policy; no mutation API.
- `VerificationKeySource: Send+Sync`: key(&self,kid:&str,alg:Algorithm) returns
  a Send future of Result<Arc<DecodingKey>,IdTokenError>. Use RPITIT if needed,
  not a new async-trait dependency. Implement for existing owned JwksCache.
  Key source is fixed at construction and trusted for policy.issuer. This is a
  caller trust contract, not a claim a DecodingKey proves discovery provenance.
- `VerificationClock: Send+Sync`: now(&self)->Result<i64,IdTokenError>.
  `SystemVerificationClock` uses checked SystemTime→nonnegative i64 Unix seconds.
- `ConsoleIdTokenValidator<K,C=SystemVerificationClock>`:
  new(policy,keys) and with_clock(policy,keys,clock) -> Result<Self,IdTokenConfigError>.
  async validate(&self,token:&str,consumed:&ConsumedLogin)
  ->Result<ValidatedIdToken,IdTokenError>.
- `ValidatedIdToken` private owned Principal and IdentityEvidenceTimes; borrowed
  principal(), copied times(), consuming into_parts(). No Clone/Serialize; static
  redacted Debug. No raw JWT/claims/nonce output. It is authentic under configured
  key trust, not a current permission/session eligibility receipt.
- Errors: closed input-free IdTokenConfigError and IdTokenError::{Rejected,
  Unavailable}; no nested sources. Policy/validator Debug also redacted.

## Immutable policy and bounds

All bounds reject, never clamp/normalize. Constructor performs no key lookup/clock.
Issuer: nonempty <=4096 bytes, literal retained, parseable HTTPS host URL,
no query/fragment/credentials, whitespace/control/backslash or raw `|`.
Do not demand Url reserialization equality (ordinary issuer without trailing `/`
is valid). Client/extra values: nonempty <=4096 bytes, no leading/trailing
whitespace/control; literal case-sensitive comparison. <=64 distinct extra
values, no duplicate or redundant client entry in the operator list.
Algorithms: nonempty distinct asymmetric set from existing9 accepted variants;
reject HMAC. No custom signature algorithm, none or disable flag.
Group claim: nonempty <=4096 bytes, literal top-level claim (existing mapper
does not implement nested paths). Attr mappings <=128; names1..256 bytes,
claim names1..4096; no control or surrounding whitespace. Existing5 AttrType
forms remain; do not invent a second attribute conversion implementation.
Token <=16384 UTF-8 bytes; kid1..256 bytes; aud array1..128 raw entries.
These are documented application resource bounds, not universal OIDC maxima.

## Validation order and exact behavior

1. Bound raw token, decode header, require nonempty bounded kid and configured
   asymmetric alg. Reject explicit at+jwt/application/at+jwt typ (case-insensitive).
   Missing/ordinary/other typ is not itself an identity proof. Never use header
   key URLs/JWK/cert material. Unsupported/malformed input fails before key I/O.
2. Resolve key with BOTH kid and checked alg. Existing cache key-family/recognized
   declared-alg constraints remain. Map JwksUnavailable to Unavailable; other
   cache failures to Rejected. Do not expose AuthnError text.
3. Fresh jsonwebtoken Validation for exactly selected alg; signature stays ON.
   Clear required_spec_claims and disable library exp/nbf/aud policy, issuer/sub
   defaults unset. Generic library policy must not round dates or admit issuer
   arrays on our behalf. Decode signed claims; no insecure decode.
4. Sample injected wall clock AFTER awaited key resolution and signature check.
   Exactly that nonnegative observation is verified_at and temporal-check `now`;
   invalid/unavailable server clock fails Unavailable. Never fabricate iat=now.
5. Require literal string iss==policy issuer; sub nonempty ASCII <=255 bytes.
   aud string or string-array of nonempty strings; deduplicate as recipient set.
   Require client membership AND every extra in explicit trusted set.
   Distinct recipient count>1 requires string azp==client; any present azp must
   be matching string, including singleton. Do not treat null as absent.
   Require string nonce exactly matching consumed.expose_nonce(); fixed-size
   comparison with subtle after length check. No bypass or fallback.
6. iat/exp must be integral nonnegative i64, iat<=now<exp and iat<exp.
   Optional nbf must be integral nonnegative i64 and <=now. Null/floats/overflow/
   strings reject; expiry equality rejects, nbf equality accepts. No grace/addition.
7. Reuse principal_from_claims only after identity/profile checks; map its errors
   to static Rejected. Return Principal and exact IdentityEvidenceTimes.

SessionIdentityEvidence still enforces complete session timeline, shape/aggregate
bounds and900s identity age. ValidatedIdToken does not promise those downstream
conditions. Do not duplicate or relax existing session policy. Cache parser's
key_ops/unrecognized-declared-alg limitations remain documented and gated before
full browser acceptance; do not silently harden/change the API bearer in this leaf.
Borrowed token is not stored by module; do not claim caller memory is erased.

## TDD sequence and public acceptance

Vertical slices: one behavior test→real RED→minimal GREEN; no mass test-first.
Compiler RED/inherited GREEN distinct; never break correct code to invent RED.
Use existing test-only RSA/EC PEM fixtures; real signing/verification. Fixed-key
adapter and atomic fake clock; no listeners, global env mutation, sleeps or
private-function tests. Expected outcomes from policy, not mirrored implementation.

Cover incrementally:
- invalid config/bounds before source calls; immutable owned configuration.
- valid RSA and EC profiles preserve nonce binding, Principal mapping and exact
  times; result can feed existing capture with a real eligible timeline.
- invalid signature/tamper/wrong key/algorithm, HMAC/none, malformed header,
  unknown kid and key-source Unavailable; no success fallback.
- client-only string/singleton accepted; explicitly trusted extra+correct azp
  accepted; unknown extra+correct azp rejected; missing/wrong/mistyped azp cases;
  duplicate audience values behave as one recipient, raw bound still enforced.
- issuer array/mismatch, missing/wrong nonce, cross-attempt nonce, sub malformed/
  >255/non-ASCII; missing/nonintegral/negative/overflow time claims and strict
  expiry/nbf/iat boundaries; failed/malformed clock; clock advanced by key adapter
  rejects a token which expired during lookup (no pre-await timestamp).
- literal group/attr mapping and failures, namespace flag; old-but-unexpired
  identity may validate as token but existing capture rejects900s-stale evidence.
- bounds/purpose marker/header URL non-use; errors and Debug contain no inputs.
  No Clone/Serialize on proof output (source plus meaningful compile check).

No required new known-answer crypto implementation: library owns signatures.
Do not claim all configured algorithms exercised if only RSA/EC fixtures execute.

## Authorized files / workflow / completion

Existing edits only auth/src/lib.rs declaration and session_identity.rs stale
header phrase '(no persistence exists)' corrected to storage-owned persistence;
keep all functional bytes of session_identity unchanged.
New auth/src/console_id_token.rs + focused private helpers below console_id_token/,
one cohesive auth/tests/console_id_token.rs (can exceed200 lines, avoid excessive
test files); production files <=200 lines. Reuse fixture files without changing them.
All other413 baseline paths protected; Cargo graph and existing tests untouched.

Worker owns implementation plus .tmp-b3m-id-token/worker/ evidence only. Parent owns
plans/research/opinions/native admission. Unexpected material gray area must return
STATUS: NEEDS_CLARIFICATION; no silent product-policy change.
Before code capture exact original allowed files and source manifest. Record
direct exits, commands, before/after hashes, raw RED/GREEN; strip ONTOFORGE_PG_URL
from test subprocess environment without printing values. Cargo offline/locked.
Focused gates: new test + pending_login/session_identity regressions; auth all-target
clippy -Dwarnings, workspace fmt, strict auth no-deps rustdoc. No broad network suite.
Re-run only changed-source affected gates; preserve failures. Final worker report
and complete bounded delta include all new files; parent review/native readback
follow. No full Verify/Warp/typed-role/Unix/HTTP/A5/Phase13 acceptance or commit/push.
