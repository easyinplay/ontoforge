# B3n17 Synthetic Loopback Token POST

Six Windows TLS cases passed over ephemeral IPv4 loopback listeners using
the production interfaces, independent temporary roots and synthetic inputs.

- Basic and POST each sent one request with credentials in the registered
  location only and admitted the success envelope.
- Missing token configuration and an unapproved literal IP caused zero
  token connections. The Discovery root alone caused TLS `unknown_ca`
  with zero HTTP requests.
- A token endpoint's HTTP 307 was rejected with zero connections to the
  redirect destination.

165 scoped offline tests, format, Clippy, rustdoc and CLI check passed.
All 448 live source hashes matched the final fixture-only manifest.
The 14 older manual Discovery cases were not rerun. Temporary keys were
removed. Raw counters and quality gates: `.tmp-b3n17-token-post/worker/`.
No native delivery checkpoint was run.

No external DNS or IdP, real credentials, production changes, or system
changes. This proves response envelope admission, not signature or claim
verification, session creation, callbacks, or login route readiness.
