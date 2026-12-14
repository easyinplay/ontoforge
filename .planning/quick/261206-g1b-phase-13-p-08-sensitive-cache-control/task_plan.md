---
quick_id: 261206-g1b
phase: 13
status: ready-to-execute
---

# P-08: no-store for existing sensitive application responses

Contract: activation scoping P-08 and P-00 X-03. Add one response finalizer outside admission and application fallback, replacing existing Cache-Control values with exactly one `no-store` only on sensitive responses. Match `/api/auth` and `/api/auth/` segment descendants on the router's actual request path; do not introduce alternate path interpretation. Cover responses emitting existing session or login-binding cookies by exact name and application 4xx/5xx for a request presenting the exact named session cookie, including empty, duplicate or malformed values. Match cookie segments, not substring values; this classification does not authenticate or change credential selection. Bound scans consistently with existing carrier budgets; if Cookie fields exceed a safe scan budget and name presence cannot be ruled out, conservatively mark the error only. Preserve otherwise non-sensitive response headers, status, body, routing, and credential behavior. Existing login composer stays intact. Future proof-only delivery/session and logout must carry the same invariant when mounted, not implemented here. No infrastructure/pre-parser coverage.

1. RED: add a full assembled-stack local synthetic test for existing auth namespace fallback/method error and Cookie error; verify exact header count/value and non-sensitive controls. Independently observe an existing missing-header assertion at runtime before production changes. No externally directed requests or business writes needed.
2. GREEN: add the minimal finalizer and reuse exact names/known routing semantics; do not change admission or general error behavior. No new production routes, dependencies, config, staging, commits, push, or deployment.
3. Verify focused tests and lint/fmt, confirm HEAD/index unchanged, obtain independent code/Rust/security review, then record scope and residual items. S-25 and known workspace OpenAPI failure remain separately tracked; do not assume workspace green.

## Next Step

Write defensive tests only, run and record runtime RED before GREEN.
