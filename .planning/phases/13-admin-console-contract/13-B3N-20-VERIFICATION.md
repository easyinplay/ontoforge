# B3n20 Trusted Console Callback

The pure helper derives the single callback URI from the configured
canonical HTTPS browser request-proof origin plus `/api/auth/callback`.
No request headers or return path influence it. Missing configuration
returns no callback; invalid origins fail with a static error.

Four new tests and 72 scoped regressions passed. Format, strict Clippy,
auth rustdoc and 451 live source hashes passed. Evidence is under
`.tmp-b3n20-login-config/worker/`. No runtime caller, native delivery
checkpoint, or IdP registration acceptance.
