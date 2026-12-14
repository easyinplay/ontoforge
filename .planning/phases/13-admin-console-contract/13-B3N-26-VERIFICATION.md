# B3n26 Standalone Console Login Runtime

Opt-in runtime assembly holds trusted registration, pending attempts, lazy
Discovery, independent token/JWKS trust, and the expected session policy.
Assembly does not resolve credentials, DNS, or HTTP. Completion checks
the store policy and consumes the browser-bound attempt before credential
resolution; the same attempt supplies PKCE and nonce. Session issuance
uses the typed storage entry. The caller still supplies the authoritative
store, key ring, clock and registered credential resolver.

238 scoped locked/offline tests passed, including four runtime tests.
Format, scoped Clippy and rustdoc passed; all 461 final source hashes
were independently checked. Evidence: `.tmp-b3n26-runtime/worker/`.
No native Claude stop-hook completion, whole-flow live test, startup
wiring, HTTP routes, or cookie delivery.
