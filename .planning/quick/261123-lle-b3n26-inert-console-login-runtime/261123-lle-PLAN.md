# B3n26 Inert Console Login Runtime

Compose existing Phase 13 policy without exposing HTTP routes. A standalone
runtime owns the pending flow, trusted registration/callback, one discovery
provider, independent token policy and independent JWKS trust. Only explicitly
assembled callers can use it; startup is unchanged. Assembly may snapshot
configured local trust, but must not resolve credentials, DNS or HTTP.

Retain the existing failure/consumption rules. Begin uses authenticated
metadata before issuing authorization redirect material. Completion consumes
one browser-bound attempt before credential delivery; use the same transaction
for PKCE and nonce validation, then call typed session issuance. Use one
success-cached validator and key source for the runtime lifetime. Failures
must not destroy the JWKS configuration or require a runtime restart. Keep
token transport independent and caller-supplied resolved secrets out of
runtime state. Do not activate routes, emit cookies or implement request parsing.

Use hermetic test-first checks of assembly, missing prerequisites, redaction
and rejection before network for invalid callbacks. No live listeners, IdP,
credentials, dependency or system changes. Record locked/offline gates and
bounded source delta against the B3n25 manifest. Whole-path live proof is separate.
