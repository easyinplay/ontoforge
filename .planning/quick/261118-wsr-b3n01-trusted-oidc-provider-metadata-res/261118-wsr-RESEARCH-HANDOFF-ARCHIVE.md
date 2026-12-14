# B3n01 Consumed Research/Opinion Handoff Archive

Historical receipt chronology, not current instructions. Parent has now read ALL110
opinion lines; current decisions/status are13-B3N-01-DISPOSITION.md and CONTEXT.md.

Status: research/native and explicit SWE-2 complete; opinion NOT read/compared yet.
Entry: gsd-quick --research; native research intent/prompt registered.
Canonical research destination:../../research/b3n01-provider-metadata-research.md.
Source423 frozen:.tmp-b3n-provider-metadata/source-before.json.
Prior scoped delivery:13-B3M-02-VERIFICATION.md (complete, do not reopen).

## Requirements and current facts

Phase13 contract§6.2 requires authorization endpoint from trusted configured
discovery metadata fetched from configured issuer, not issuer+"/authorize".
Token exchange uses configured token endpoint and referenced client secret;
console client registration belongs to a NEW [console] TOML section, separate
from API audience. Bootstrap/security roots stay TOML-only; no credentials UI/API.
Full Windows HTTP/browser/A5 remain deferred, no listener or login activation.

OidcConfig currently contains issuer/API audience/JWKS URI/groups/algorithms/
leeway/cache durations/optional CA file, not console registration.
Default algorithms are RS256+ES256+EdDSA (not RS256 alone).
PendingLoginFlow owns TTL/capacity/allowed-return records, not provider/client URLs.
LoginAttempt exposes state/browser cookie/nonce/S256 challenge; ConsumedLogin
exposes expected nonce/verifier/return path. Neither constructs authorization URLs.
ConsoleIdTokenValidator takes immutable client/issuer/mapping/algorithm policy and
trusted key source; its docs expressly say material does not prove provenance.
SigningAlgorithms/SigningKeySet now back explicit-policy JwksCache.

## Research questions (facts, not a preferred solution)

1. Exact OIDC Discovery URL/issuer matching and endpoint URL constraints, including
   cross-origin endpoints and where standards leave application trust decisions.
2. Required/optional/default metadata for authorization code, S256, asymmetric
   ID tokens, client authentication; absent vs malformed/null vs unsupported.
3. Issuer/provider/client ownership across discovery, pending transaction, code
   exchange and token validation; current project interfaces/missing wiring.
4. Two actual released relying-party implementations (e.g. OAuth2 Proxy/Argo CD),
   plus relevant SDK behavior, for validation/capabilities/redirect/TLS/bounds/
   fetch timing/failure. Do not treat an authorization-server implementation as
   a relying party. Precise versions/anchors, no broad survey or recommendation.
5. Provider interoperability examples, and differences between metadata assertions
   and verified capabilities. No live issuer probe, tokens or credentials.

One concise primary-source note; no source changes/Cargo/listener/provider calls.
Research-only TDD skipped (documentation facts); future core logic requires TDD.
Parent reads all findings, records independent initial judgment separately, then
asks a NEW explicit swe-2-high session using only requirements/state/constraints/
verified facts. No forwarding parent candidate or researcher recommendation.

Strategic/whole-phase discussion skipped: continuing defined Phase13, bounded
facts-only task. Main interface brainstorming occurs only after research/opinion;
no new design outsourced. Generic researcher is not typed GSD or routed Sonnet.
Native plugin/typed-role/Warp limits remain disclosed. Parent owns state/native
admission; worker owns only canonical research note. No commit/push/global changes.

## Current continuation

Researcher10bed2ee terminal COMPLETE, wrote only canonical138-line note; parent
read ALL138 lines (initial truncation34-60 explicitly reread), independently checked
note SHA256f06ff5b3e73c94d10f3a72cfc91752808f765b62aec003e14adc5862cda4dd48
and423 source hashes. Comparison releases are deliberately HISTORICAL, not latest:
OAuth2 Proxy7.8.1/Argo CD2.14.11/go-oidc3.11.0. Exa401; primary/Context7 fallbacks.
Quick RESEARCH is pointer only, facts canonical in research note.

Parent initial judgment independently saved in .tmp-b3n-provider-metadata/
parent-initial-judgment.md; NOT supplied to SWE-2. Facts-only question:
swe2-question.md. No implementation/interface/policy decision yet.
Shell3d8e74 first completes native research and writes research-readback, then
invokes explicit Devin CLI --model swe-2-high --permission-mode auto --prompt-file
<question> --export <new session> -p. Normal workspace trust unchanged.
It writes immutable research-complete.*, research-readback.json,
swe2-invocation.json, swe2.{stdout,stderr,exit}, swe2-session.json.
Wait finite shell via get_output; inspect actual native exit/evidence, do not infer
from this intent note. Parent owns all comparison/planning/admission.

TERMINAL READBACK supersedes wait instructions above: shell3d8e74 exited0.
Native research complete returned evidence:none_declared, NOT artifact-verified.
research-readback confirms complete/empty active workflow+intent/source423 stable.
SWE stdout12799 bytes/110 lines, exit0, stderr empty. Export schema:
agent.model_name="SWE-2 High"; agent step model_name/generation_model includes
"swe-2-high"; all steps' tool_calls count0. Actual proof:swe2-readback.json.
Question hash matches invocation; no parent proposal supplied,423 source hashes
still match. There is NO live shell/agent and NO owner decision pending yet.

IMMEDIATE NEXT: read ALL110 lines .tmp-b3n-provider-metadata/swe2.stdout (split
into1-55 and56-110 if tool truncates), then saved parent-initial-judgment.md and
compare. Parent has NOT read opinion content at all; do not infer convergence/
disagreement from model metadata. Research138 lines and parent initial judgment
have already been fully read/written. Do not redo research or call SWE again.
After comparison write13-B3N-01-DISPOSITION.md; correct factual claims, adjudicate
only material policy differences with user. If aligned, lock main interface/TDD
scope then delegate code per standing rule. No B3n01 implementation authorized
by the research note alone; no code exists yet.

Next after shell terminal:
1. Verify direct SWE exit, model labels in export, tool-call count (expected0),
   prompt hash, current423 source hashes, no parent proposal supplied. Record readback.
2. Read FULL opinion and compare with saved independent parent judgment. Correct
   factual/normative errors, don't ask owner to choose an incorrect claim.
3. If material acceptance/trust differences remain, write concrete disposition and
   ask user; if aligned/same-direction, main locks bounded interface/TDD seams and
   delegates implementation. Don't echo a model response as accepted policy.

Potential comparison axes are in parent judgment, not the facts-only question:
bounded pure admission/URL derivation vs whole OAuth transport; configured JWKS
authority vs discovery override; explicit trusted endpoint origins vs implicit
delegation; S256 advertisement/deployment evidence; no auto secret-auth probing;
one-provider ownership/namespace. Pure matching JSON cannot prove TLS provenance.
No need reopen already accepted M2; its task-deliver complete/readback is canonical.
