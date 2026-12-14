//! Authentication and authorization (ADR-0011, ADR-0023).
//!
//! This crate owns:
//!
//! - authentication ([`authn`]): OIDC JWT verification with a cached JWKS, and the
//!   [`Principal`] it produces. Dev tokens join in a later plan.
//! - row predicate scope ([`scope`]): lowering a row predicate to the printer AST and, in
//!   later plans, merging the roles of a principal.
//!
//! Dependency direction is fixed by ADR-0023: this crate depends on `ontoforge-schema`,
//! `ontoforge-expr` and `ontoforge-engine`, never on storage.

pub mod authn;
pub mod console_callback;
pub mod console_discovery;
pub mod console_id_token;
pub mod pending_login;
mod raw_key_file;
/// Pure, borrowed credential-carrier selection; never authentication or routing.
pub mod request_credentials;
pub mod scope;
/// Temporal eligibility only for browser sessions (ADR 0033): not
/// authentication, current-revocation lookup or authorization.
pub mod session;
/// Encode-only bounded identity DTO codec: `SIED` v1 secret plaintext for
/// the AEAD seam (ADR 0033, slice B3e).
pub mod session_codec;
/// Byte-level snapshot AEAD (ADR 0033, B3d): envelope seal/open only; not a
/// DTO codec, persistence or authentication gate.
pub mod session_crypto;
/// Pure, session-bound CSRF proofs; no Origin checks or HTTP enablement.
pub mod session_csrf;
/// Bounded in-memory identity evidence (ADR 0033): validated capture only,
/// no serialization, crypto, storage or auth enablement.
pub mod session_identity;
/// Deployment key file entry (ADR 0033, slice B3g): reads exactly 32 raw
/// bytes from an operator-provided path; no generation, config wiring or
/// persistence.
pub mod session_key_file;
/// Explicit assembly of trusted snapshot key references; no runtime activation.
pub mod session_keyring_file;
/// Deployment-provisioned snapshot keyring (ADR 0033): registry only, no
/// key generation, crypto, persistence or auth enablement.
pub mod session_keys;
/// Pure trusted-config Origin matching; not authentication or complete CSRF.
pub mod session_origin;
/// Pure Origin and session-bound CSRF proof checks; no HTTP or auth activation.
pub mod session_request_proof;
/// Explicit trusted Origin and dedicated CSRF key assembly; no runtime activation.
pub mod session_request_proof_file;
/// Typed identity snapshot seal/restore (ADR 0033, slice B3f): context-bound
/// AEAD plus strict SIED v1 validation; no storage, login or authorization.
pub mod session_snapshot;

pub use authn::{Authenticator, AuthnError, Principal, PrincipalId};

/// Cargo package name of this crate.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::CRATE_NAME;

    #[test]
    fn crate_name_has_ontoforge_prefix() {
        assert!(CRATE_NAME.starts_with("ontoforge-"));
    }
}
