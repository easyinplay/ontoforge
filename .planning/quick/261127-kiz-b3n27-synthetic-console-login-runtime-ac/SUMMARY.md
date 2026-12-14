---
status: complete
phase: 13
slice: B3n27
---

# Synthetic Console login runtime acceptance

The test-only Windows run exercised the existing Console login runtime against synthetic loopback TLS discovery, token and JWKS endpoints. It persisted exactly one session in temporary SQLite and restored the expected issuer, subject, groups and typed attributes. Authorization material was constructed without contacting the authorization endpoint. Production source and startup wiring were not changed by this slice.

## Verification

- `python -B crates/ontoforge-server/tests/data/console_login_loopback.py`: 1 passed, 0 failed; discovery, token and JWKS each recorded one HTTP request over TLS, authorization recorded none.
- `cargo test --locked --offline -p ontoforge-server --lib console_login`: 4 passed, 0 failed.
- `cargo fmt -p ontoforge-server -- --check` and `cargo clippy --locked --offline -p ontoforge-server --lib --tests -- -D warnings`: exit 0.
- Executor also ran the server crate suite: 152 passed, 0 failed, 11 ignored. The manual acceptance is among the ignored cases and runs via the Python fixture (Python 3 and OpenSSL required).
- Independent Rust and fixture reviews approved. The explicit server dev-only PEM feature is retained because the fixture directly calls `EncodingKey::from_rsa_pem`.

No real IdP or browser, PostgreSQL, service startup or HTTP route wiring, Cookie authentication, or whole-phase verification. No stage, commit, or push. Existing workspace evidence was retained.
