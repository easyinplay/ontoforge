# B3n18 Verified Console Token Response

Existing Phase 13 composition, no new strategy or trust decision. Add a
typed composition operation on the existing console ID-token validator:
consume the opaque TokenResponse, admit its envelope, then verify the
sole retained ID token using the supplied ConsumedLogin. Reuse all
existing validation, clock and key-source behavior. Return only validated
identity/time, not browser session eligibility or a stored session.
Document that the caller must use the same consumed attempt used to build
the exchange; nonce validation enforces ID-token binding, not arbitrary
caller provenance. Do not move envelope logic into the raw JWT validator.

Test-first on the composition seam with synthetic envelopes and real
fixture signatures, including correct and mismatched nonce and malformed
envelope before key retrieval. No networking, routes, real credentials,
new policy, dependencies or Host changes. Record scoped locked tests,
fmt, Clippy/rustdoc and bounded delta.
