# B3n13 Pure Authorization Request

RFC 6749 section 3.1 requires retention of the endpoint query and no
repeated parameters; RFC 7636 sections 4.2-4.3 describe S256. Go oauth2
AuthCodeURL appends encoded parameters; Argo CD uses a configured provider
and S256. Parent and independent SWE-2 High (zero tool calls) agreed on
preserving unrelated query and failing closed on emitted-key collisions.
No extra caller parameters or arbitrary scopes in this first slice.

Compose admitted metadata, a pending `LoginAttempt`, and trusted registered
client ID/callback into a redacted authorization request result. Validate
the client ID and literal HTTPS callback (no credentials or fragment,
preserve supplied spelling). Do not derive callback from headers or return
path. Append code flow, openid, state, nonce and S256 challenge parameters
exactly once. Reject decoded duplicate keys and protocol-owned query keys
instead of overwriting. Leave unrelated query bytes intact. Never include
the browser binding cookie, verifier, or return path. No route, network,
callback consumption or token exchange. Test public builder offline first.
