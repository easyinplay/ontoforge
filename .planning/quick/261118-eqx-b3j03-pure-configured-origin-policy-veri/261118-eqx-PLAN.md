# B3j03: Pure Configured Origin Policy

Status: scoped functional PASS; native leaf checkpoint PASS after readback.
User selected strict matching and explicitly
authorized one subagent to implement via the proposed public test seam.
Continuing Phase13 contract section6.4, not a new product/phase. No implementation
or tests at approval. GSD quick initialized; selected PWF plan is the existing Phase13.

## Confirmed Public Interface And Behavior

`ontoforge_auth::session_origin::OriginPolicy`:

- `new(expected: &str) -> Result<Self, OriginPolicyError>` accepts one trusted,
  canonical ASCII HTTP(S) origin, at most2048 bytes. No wildcard, opaque origin,
  credentials, path, query or fragment. No default or request-derived origin.
- `verify(&self, origin_values: &[&[u8]]) -> Result<(), OriginPolicyError>`
  succeeds only for exactly one field byte-equal to the validated expected value.
  Missing, repeated, empty, null, foreign, combined or noncanonical values fail.
- Errors distinguish invalid configuration from request mismatch; all Display/
  Debug diagnostics are static and input-free. Policy Debug hides its value.
- Tests use these public constructors/verification and public formatting only.
  They catch configuration/field rejection and matching, not HTTP header
  extraction, authentication, middleware order, route coverage or CSRF delivery.

Strict policy: `https://console.example` is canonical; uppercase hosts,
explicit default ports, trailing slash and padded values are rejected rather
than normalized. Non-default ports, canonical IPv4/IPv6 and punycode are valid.
Tuple-equivalent matching was offered and not selected; do not accept
case/default-port variants.

Use existing `reqwest::Url` (reqwest0.13.5 reexports locked url2.5.8).
Constructor validates supported scheme and canonical origin serialization,
with an explicit wildcard prohibition. Candidate requests need no URL parsing,
allocation or traversal of additional fields. Origin is not a secret MAC;
ordinary byte equality is appropriate here.

Expected input must come from trusted configuration. Never infer it from request
Host, Forwarded or X-Forwarded-* fields. This module does not load configuration.
An accepted origin does not authenticate a principal or grant permissions.

## Scope And Verification

Allowed existing product edit: auth src/lib.rs export only.
New files: auth src/session_origin.rs and auth tests/session_origin.rs.
No manifest/lock edits, network/listeners, storage, clocks, key handling, TOML
adapter, route wiring, cookie login or change to original Windows assertions.

Use vertical public-seam RED→GREEN for matching, rejecting
cross-origin/configuration errors and redacted diagnostics. Mark automatically
covered cases inherited GREEN; never manufacture earlier failures.
Review the complete scoped delta; run targeted tests, existing non-HTTP
credential/CSRF regressions, auth clippy, formatting, strict docs and protected
source checks. Functional acceptance never means complete HTTP CSRF/Phase13.

401-path baseline and GSD receipt:.tmp-b3j-origin/. Main original HTTP tests were
only compiled --no-run; B3i02 remains failed/deferred.

## Process

Strategy/whole-phase discussion skipped: scope already defined, single module.
Subtask discussion required for the security interface/normalization decision.
User confirmed the new public seam before tests, including public diagnostics.
Active plugin search found no brainstorming/ralph-loop/code-simplifier skills;
do not claim those native capabilities were invoked. Prior scoped native
checkpoint mechanism may be used only with actual new evidence.
No automatic commit/push, worktree cleanup, model/config/auth changes.

## Execution

One implementation subagent owns the three product/test files above and its raw
evidence under .tmp-b3j-origin/. Main owns planning, full-delta review and native
completion. No nested agents or shared concurrent product writes.
Worker returns NEEDS_CLARIFICATION if an unprovided semantic decision emerges.
Capture direct child exit codes and source/test hashes for each cycle.
Do not manufacture RED for automatically covered cases.

Native harnessed5.0.12 task-deliver intent/prompt are registered before code in
an isolated CODEX_HOME under .tmp-b3j-origin/native-home, explicit codex host.
Completion may be declared only after actual focused gates/review pass and the
completion guard accepts the new evidence; never force or waive other gates.

Completed: implementation, public-seam TDD, focused gates, main full-delta review,
integrity and native leaf admission/readback. See SUMMARY and phase verification.
