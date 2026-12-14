# B3n09 Bounded Discovery Resolver

`DiscoveryPolicy::resolve_configured_pin` uses the configured domain and
effective port with a two-second system resolver wait budget. It returns
only the existing checked pin. Literal IPs, empty approvals and invalid
ports skip lookup. Errors are redacted; no fallback or HTTP request occurs.
Timing out the await does not cancel an OS lookup already running.

50 scoped tests passed, including four hermetic resolver tests; no actual
DNS, listeners or manual TLS runs. Format, strict auth/engine Clippy and
strict auth rustdoc passed. Parent verified 435 source hashes and only
two changed paths; Tokio's `net` feature is explicit and Cargo.lock did
not change. Test-first evidence and the final manifest are under
`.tmp-b3n09-resolver/worker/`. No native delivery checkpoint was run.

No startup, cache or login wiring; lazy provider ownership is next.
B3i02's recorded Windows HTTP result is unaffected.
