# B3n16 Token Response Admission

OIDC Core 3.1.3.3 and RFC 6749 section 5.1 specify the success envelope.
Consume the opaque, bounded response from B3n15, require one JSON object
with unique top-level keys, nonempty access_token and id_token strings,
and case-insensitive Bearer token_type (the only supported type).
Ignore optional fields and extensions, without exposing or retaining
access/refresh tokens. A response containing OAuth error is not success.
Retain only the ID token in a redacted, zeroizing wrapper; shape admission
is not signature or claim verification. No JWT syntax policy in the parser.

Test first at the consuming response seam with synthetic bodies, no listeners,
credentials, Host or login changes. Run locked/offline fmt, scoped regressions,
strict Clippy/rustdoc and bounded-delta checks. Separate live POST verification
still requires authorization; no production routing or token reuse.
