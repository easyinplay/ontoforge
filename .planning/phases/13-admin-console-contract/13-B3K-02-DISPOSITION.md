# B3k02: Independent SWE-2 Lifecycle Opinion

Status: aligned; implementation authorized by the user's standing autonomy rule.
No substantive disagreement requiring a user decision.

## Provenance

Comparable-product research preceded the opinion:
.planning/research/b3k02-request-proof-bootstrap-research.md.
Authelia version distinctions and OAuth2 Proxy's mixed reread/cache paths are
observations, not requirements automatically adopted for ontoforge.

Explicit CLI --model swe-2-high --permission-mode auto, normal workspace trust,
fresh session, no continuation. Input contains requirements/current state/
constraints/verified facts only. No parent candidate supplied; zero tool calls
in exported session. Direct exit0; export labels SWE-2 High / swe-2-high.
This is an independent CLI agent, not a model option on run_subagent (that
tool's current schema has no model selector). No backend-attestation claim.

Raw .tmp-b3k-proof-runtime/:
parent-initial-judgment.md (not supplied), swe2-question.md, swe2.stdout,
swe2-session.json, swe2-invocation.json, swe2-readback.json.

## Comparison And Disposition

Agreement: optional startup-time loading, Host ownership, immutable lifetime,
static startup failure before store/listener, absence preserves current auth,
no route consumption, no new builder/framework, no hot reload or default key.
Adopted same-direction strengthening: preserve distinct static metadata/file
failure messages using the existing closed adapter error Display.

Precise order: immediately after snapshot-keyring loading and before query-key/
auth/dev-key loading, store and listener. This preserves existing snapshot error
precedence and rejects proof failures before explicit --dev key generation.
Default --dev preparation already has earlier effects; no global side-effect-free
startup claim. Its generated config was checked and omits the new section.

Use existing run_with_shutdown/CLI and ServerHost public seams. Early failure/
progression tests stop before listener creation; Host ownership is tested directly.
Do not add a test-only startup abstraction. Actual serve-to-Host assignment is
also source-reviewed; no claim that these tests establish live HTTP acceptance.
Public struct literal additions are mechanical compilation changes only.

Opinion corrections grounded in source:
- The loader performs file I/O and is not pure.
- browser_sessions/mod.rs create uses getrandom and digest_of_raw; token/session
  creation primitives exist. The unimplemented prerequisite is browser login
  integration, not total absence of session-identifier generation.
- Future cookie-authenticated mutations must fail closed when required policy
  is missing. "Some(policy)" must never become a bypass on None. No such route
  logic is implemented by this slice.

Windows HTTP B3i02 remains failed/deferred. Source/component gates only; no new
Unix acceptance. No transport workaround, login activation, commit or push.
