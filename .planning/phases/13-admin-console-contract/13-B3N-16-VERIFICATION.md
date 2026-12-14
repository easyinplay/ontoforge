# B3n16 Token Response Admission

The bounded response admits one JSON object with unique decoded top-level
keys, nonempty `access_token` and `id_token`, case-insensitive `Bearer`,
and no OAuth error member. Only the unverified ID token is retained in
a redacted, zeroizing wrapper. This is not signature or claim validation.

Nine new tests exercised 55 synthetic bodies; 165 scoped tests passed.
Format, strict Clippy and rustdoc, CLI check, and all 446 live source
hashes passed. Raw gates: `.tmp-b3n16-response/worker/`.
No live POST, login, or native delivery checkpoint.
