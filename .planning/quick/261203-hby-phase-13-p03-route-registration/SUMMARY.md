---
status: complete
completed: 2026-12-03
---

# 261203-hby — P-03 login/callback route registration (THE ACTIVATION PIVOT)

## Outcome

Accepted after independent review (APPROVE) and lead verification. **Browser
login is now live on production-shaped hosts with complete opt-in
configuration** — the first behavior flip in the activation program. The full
real-listener evidence matrix passed in a clean B3i02-free window.

## What is now true that was not true before

- `GET /api/auth/login` and `GET /api/auth/callback` are registered on the real
  router when (and only when) the Console login assembly is `Complete` —
  conditionally compiled into the router at construction; absent/partial/dev
  configurations keep structural 404 through the existing fallback, exactly per
  matrix rows M-01..M-11.
- The complete login flow works end-to-end against the synthetic loopback IdP
  on the production surface: login start 302 + binding cookie with
  `Max-Age` = configured pending TTL; callback success 302 + exactly one
  session cookie; wrong-browser/replay/malformed/downstream all correct per
  the locked E-table with byte-identical rejection cluster.
- Decision-A verified on the production line: late first-callback response
  after a newer login start does not erase the newer binding (zero binding
  writes measured through the jar model).
- File-backed deferred secret resolution proven end-to-end: startup succeeds
  with the secret file absent (zero startup resolution); rejection paths read
  nothing; resolution happens exactly in the consumption window; deletion
  post-consumption → 503 `LOGIN_UNAVAILABLE` (no caching); restoration →
  login completes again.
- Flow-issued (not store-planted) session cookies authenticate protected
  business routes — M-16's first true end-to-end evidence. MCP gate holds on
  the production line: flow-issued cookie on `/mcp` → 401.
- IdP denial path live: `error=access_denied` after state+binding validation →
  403 `LOGIN_DENIED`; replay → 400 cluster; zero secret reads on the denial
  path by construction.
- Exact connection counts confirmed against the pre-pinned oracle:
  discovery [1,1,1], token [3,3,3], jwks [1,1,1], authorize [0,0,0].

## E-03 flip executed per matrix

`real_serve_valid_session_cookie_alone_is_not_authentication` deleted and
replaced with `real_serve_valid_session_cookie_authenticates_protected_route`
(positive form, strictness guard intact). Garbage-cookie regression floor
unchanged in its original location. Reviewer noted (MEDIUM, non-blocking):
the positive test doesn't pin an exact status constant (200 vs fail-closed
404 indistinguishable in that fixture) — mitigated by complementary
activation-fixture evidence; recorded as evidence-strength note for P-14.

## Key structural decisions (reviewer-verified)

- Registration gated ONLY on `runtime().is_some()` — never config-keyed, never
  middleware-gated; M-06's "gating condition itself is tested" satisfied by
  re-expressed discovery-only and no-console host tests.
- `callback_adapter` constructs a fresh production resolver per request
  (pure capture → one-shot resolver); zero secret reads on any rejection path
  by construction (three gates precede resolution in `complete()`).
- `ConsoleSecretInputs` stored on the host (not pre-captured references —
  `resolver(self)` consumes without Clone); populated only under `Complete`,
  same truth as registration.

## Deferrals (unchanged, explicitly inventoried)

D-01 point 2 login-issuance disabled enforcement + `record_login` wiring
(needs a storage-crate seam decision and its own failure-semantics
adjudication); P-05 slice 2 HTTP matrix (S-15/S-21..S-25) — this slice carried
only the two cheap production-line assertions the plan named. P-05 slice 2
must not start before this slice lands — now unblocked.

## Boundaries held

No logout/session/CSRF surfaces; storage/auth/engine zero diff in this slice;
no composer constant changes; exact-counts oracle pinned before observation;
window discipline fully observed (no silent retries, no re-addressing);
no commits.

Evidence: `.tmp-261203-hby/` — baseline window check, startup suite,
activation evidence, offline gates, window state at completion.
