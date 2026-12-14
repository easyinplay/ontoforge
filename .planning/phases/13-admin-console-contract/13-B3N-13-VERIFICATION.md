# B3n13 Pure Authorization Request

The builder composes admitted metadata, a pending login attempt, and
trusted client registration. It preserves unrelated endpoint query bytes,
rejects decoded duplicate and protocol-owned keys, and appends exactly
eight code-flow parameters including state, nonce, openid and S256.
The browser binding cookie, verifier and local return path are not read.
The result's debug representation is redacted. No network or route wiring.

Four test-first cases and 67 total scoped auth integration tests passed.
Format, strict auth Clippy/rustdoc and parent verification of 438 live
source hashes passed. Logs: `.tmp-b3n13-auth-request/worker/`. No native
delivery checkpoint was run. Research and independent SWE-2 output
(zero tool calls) are indexed by quick261120-nfu PLAN.
