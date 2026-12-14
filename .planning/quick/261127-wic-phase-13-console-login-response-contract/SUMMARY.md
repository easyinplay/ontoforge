---
status: complete
completed: 2026-11-30
---

# 261127-wic — Console login typed response composition (unrouted)

## Outcome

Accepted after independent review and lead verification. Narrow typed response
composer for the console login boundary, implementing Accepted decision A
(2026-11-27): only login-start writes the binding cookie; callbacks never clear,
refresh or overwrite it.

## Delivered

- `crates/ontoforge-server/src/console_login_response.rs` — unrouted composer:
  `login_start_response` / `callback_success_response` / `rejection_response`
  returning `axum::response::Response` directly. Fixed cookie-name constants
  (`ofpre` provisional binding, `__Host-of_session` contract); callers cannot
  supply names. Never inspects a request.
- `crates/ontoforge-auth/src/pending_login.rs` — `ttl()` accessor; semantic
  coupling test proves accessor and consume-expiry read one source.
- `crates/ontoforge-server/src/console_login.rs` — `binding_ttl` captured on
  `ConsoleLoginStart`; `pending`/`begin_with_metadata` private; test access only
  through `#[cfg(test)]`-gated `pending_for_test`/`begin_with_metadata_for_test`.
- `crates/ontoforge-server/tests/console_login_http_composition.rs` — adapter
  rewired to composer; `ModeledJar` measures the late-callback decision-A
  overlap: retained first response applied after a newer start installs its
  binding, zero binding writes, jar survives with the new binding; replay with
  the original binding rejected; downstream failure emits no cookie.
- Python fixture driver updated for the three legitimate token exchanges.

## Evidence

- Ledger: `.tmp-261127-wic/LEDGER.md` (artifacts 01-52).
- Independent reviewer: initial block (visibility exposure + gate failures),
  both findings closed; re-review confirmed block resolved.
- Lead independent rerun (final file state): fmt clean, clippy
  `--all-targets -D warnings` clean (both crates), server lib 37/37,
  Host startup regressions 34/34, Python fixture exit 0 with exact connection
  counts `discovery [1,1,1] token [3,3,3] jwks [1,1,1] authorize [0,0,0]`.

## Boundaries held

No production routes, no `serve`/Host wiring change, no request parsing or
extractor work, no real IdP/browser/credentials, no staging or commits.
Workspace-wide test run stops at the unrelated pre-existing
`ontoforge-api` OpenAPI snapshot byte-comparison failure (inputs frozen
2026-11-03, untouched by this slice).
