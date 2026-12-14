# B3n19 Verified Identity to Durable Session

The typed issuance entry consumes a verified ID token, checks evidence
against the store's clock and fingerprint, then uses the existing durable
session create path. Existing lifetime and post-commit checks are unchanged.
A commit followed by expiry does not return a cookie.

A synthetic signed ES256 token issued a session whose identity restored
after reopening SQLite with the same keys. The negative test covers five
rejection scenarios. 167 scoped tests, format, Clippy and storage rustdoc
passed. Raw test-first, regression and hash evidence:
`.tmp-b3n19-identity-bridge/worker/`. No native delivery checkpoint was run.

This is a storage-path restart proof, not a browser or service restart
acceptance. No HTTP, real identity provider or production credentials.
