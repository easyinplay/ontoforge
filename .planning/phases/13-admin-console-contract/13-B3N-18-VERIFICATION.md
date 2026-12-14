# B3n18 Console Token Response Verification

`ConsoleIdTokenValidator::validate_response` consumes the response,
checks the success envelope before key retrieval, and uses the existing
validator to verify the ID token against the consumed login's nonce.
The caller must supply the attempt used for the exchange. The result
is verified identity and time, not session eligibility or persistence.

Five new tests cover signed success and rejection paths. 170 scoped
offline tests, fmt, strict Clippy/rustdoc and all 448 live source hashes
passed. Evidence: `.tmp-b3n18-token-verification/worker/`.
No live IdP, credentials, route integration, or native checkpoint.
