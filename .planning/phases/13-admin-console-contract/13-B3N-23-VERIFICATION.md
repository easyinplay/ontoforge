# B3n23 Console ID-token Policy Assembly

The offline helper binds admitted issuer, JWKS URL and signing algorithms
to the selected operator registration. It uses the console client ID,
trusts no implicit extra audience, and reuses issuer-namespaced groups and
typed principal mappings. It does not construct or use a key source.

62 scoped tests passed, including eight new policy tests. Workspace check,
format, strict Clippy and rustdoc, and parent verification of all 454 live
source hashes passed. Evidence: `.tmp-b3n23-id-policy/worker/`.
No network, startup or login integration, or native checkpoint.
