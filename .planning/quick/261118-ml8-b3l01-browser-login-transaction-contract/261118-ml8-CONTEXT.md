# B3l01: Browser Login Transaction Research

Status: user chose retain-on-wrong-cookie; implementation contract in PLAN.
Phase13 continues under user's research→independent SWE-2→compare policy.
Existing frozen requirements are sufficient for research; no routine question.

## Existing Contract

§6.2 requires server-side short-TTL {state, nonce, pkce_verifier, return_url} plus
browser pre-login HttpOnly cookie binding. Callback must match BOTH record and
cookie; consume once before token exchange; reject wrong-browser/replay.
Configured discovery/token endpoints only. Console-client IdTokenValidator must
check nonce/aud/azp separately from the existing bearer verifier.
Return paths use a strict local allowlist rejecting off-site/encoded variants.
S-14 covers wrong-browser/state replay/nonce/azp/return rejection.

§6.3 durable established sessions survive normal restart subject to expiry/
revocation and provisioned keys. This does not specify pending-transaction
durability; cross-instance session sharing is not automatically promised.
Complete browser integration/A5/Windows HTTP acceptance remains gated.

## Verified Current State

B3k01 explicit policy and B3k02 inert startup/Host ownership accepted within
component scope. No login route consumes these foundations. Existing bearer
OidcVerifier has its own API audience and crypto/JWKS path; it is not a console
ID-token validator. Session store has random256-bit cookie issuance primitives.
Default dev generated TOML omits console/request-proof registration.
Latest source baseline409 paths:.tmp-b3k-proof-runtime/source-after.json, copied
to .tmp-b3l-login-transaction/source-before.json before further source changes.

## Research Questions

Collect primary-source implementation facts for server record/browser binding,
consume ordering, expiry, replay/concurrency, PKCE/nonce storage, multi-tab and
restart behavior. Mark differences/unknowns; do not copy another product as spec.
Research agent5bb0b400 owns only research/b3l01-login-transaction-research.md.
Research is complete. Independent SWE-2 export confirms swe-2-high with no tools.
Comparison:phases/13-admin-console-contract/13-B3L-01-DISPOSITION.md.
Parent recommends rejecting wrong-browser callback without consuming its record;
SWE-2 recommends consuming before cookie validation, even when it fails.
User selected “保留记录（推荐）”; PLAN locks atomic conditional consumption and
public test seams before implementation, under standing autonomous authorization.

After evidence: independent SWE-2 proposal using requirements/state/constraints/
facts only; compare to separately recorded parent judgment. Choose a bounded,
non-listener foundation and public tests only after comparison. Substantive
disagreement goes to user; agreement/same-direction improvements implement directly.
No source edits, native completion, new dependencies or activation authorized by
this research context alone.
