//! Console-specific ID-token verification, distinct from API bearer authentication.
//!
//! Operator construction binds issuer, client, extra-audience trust, mapping and
//! key source. Request data never chooses a source or relaxes trust. A consumed
//! login supplies the expected nonce; nonce knowledge does not replace the
//! single-use state and browser-binding checks performed by `pending_login`.
//! This module does not exchange tokens, grant permissions, or activate login.
//! `SessionIdentityEvidence::capture` still owns session shape/timeline bounds
//! and the 900-second identity-age limit.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;

use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use ontoforge_engine::config::PrincipalAttrConfig;
use serde_json::{Map, Value};

use crate::Principal;
use crate::console_discovery::TokenResponse;
use crate::pending_login::ConsumedLogin;
use crate::session_identity::IdentityEvidenceTimes;

mod adapters;
mod output;
mod policy;
mod profile;

pub use output::ValidatedIdToken;
pub use policy::{ConsoleIdTokenRegistration, policy_from_server_config};

/// Operator-owned policy; additional audiences have no implicit trust.
///
/// Application bounds (bytes, not universal OIDC limits): issuer/client/extra/
/// claim names 1..=4096, attribute names 1..=256, at most 64 distinct extras and
/// 128 attributes. Algorithms must be a nonempty distinct asymmetric set.
#[derive(Clone)]
pub struct ConsoleIdTokenPolicy {
    /// Literal HTTPS issuer URL, without credentials/query/fragment.
    pub issuer: String,
    /// Literal, case-sensitive console client ID.
    pub client_id: String,
    /// Explicit algorithm allowlist; HMAC is never accepted.
    pub algorithms: Vec<Algorithm>,
    /// Every additional distinct recipient must be explicitly trusted here.
    pub trusted_extra_audiences: Vec<String>,
    /// Literal top-level group claim name, not a nested path.
    pub groups_claim: String,
    /// Prefix external group names with the issuer using the existing mapper.
    pub namespace_groups: bool,
    /// Existing typed attribute projections, with literal top-level claims.
    pub principal_attrs: BTreeMap<String, PrincipalAttrConfig>,
}

/// Invalid operator configuration, without input-bearing diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("invalid console ID-token policy")]
pub struct IdTokenConfigError;

/// Closed rejection categories; no token, claim or provider details.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum IdTokenError {
    #[error("console ID-token rejected")]
    Rejected,
    #[error("console ID-token verification unavailable")]
    Unavailable,
}

/// Fixed trusted key source for the configured issuer.
///
/// Construction must bind this source to the issuer; key material alone does
/// not prove discovery provenance. Token headers cannot select a source.
pub trait VerificationKeySource: Send + Sync {
    fn key(
        &self,
        kid: &str,
        alg: Algorithm,
    ) -> impl Future<Output = Result<Arc<DecodingKey>, IdTokenError>> + Send;
}

/// Trusted wall time, sampled at verification completion.
pub trait VerificationClock: Send + Sync {
    fn now(&self) -> Result<i64, IdTokenError>;
}

/// System wall-clock adapter.
pub struct SystemVerificationClock;

/// Immutable console policy and its trusted external dependencies.
pub struct ConsoleIdTokenValidator<K, C = SystemVerificationClock> {
    policy: ConsoleIdTokenPolicy,
    keys: K,
    clock: C,
}

impl<K: VerificationKeySource> ConsoleIdTokenValidator<K> {
    /// Uses the system wall clock without any grace period or skip option.
    pub fn new(policy: ConsoleIdTokenPolicy, keys: K) -> Result<Self, IdTokenConfigError> {
        Self::with_clock(policy, keys, SystemVerificationClock)
    }
}

impl<K: VerificationKeySource, C: VerificationClock> ConsoleIdTokenValidator<K, C> {
    /// Validates and takes ownership of configuration without key/clock I/O.
    pub fn with_clock(
        policy: ConsoleIdTokenPolicy,
        keys: K,
        clock: C,
    ) -> Result<Self, IdTokenConfigError> {
        policy::check(&policy)?;
        Ok(Self {
            policy,
            keys,
            clock,
        })
    }

    /// Consumes a token response, admits its envelope, and verifies only its ID token.
    ///
    /// Pass the same consumed login used to build the exchange with
    /// [`build_token_request`](crate::console_discovery::build_token_request).
    /// The nonce binds the ID token to that login; it does not independently
    /// prove which attempt the caller used to build the exchange.
    ///
    /// An invalid envelope returns [`IdTokenError::Rejected`] before any key
    /// lookup. Success contains only verified identity and times, not browser
    /// session eligibility or a stored session.
    pub async fn validate_response(
        &self,
        response: TokenResponse,
        consumed: &ConsumedLogin,
    ) -> Result<ValidatedIdToken, IdTokenError> {
        let token = response.admit().map_err(|_| IdTokenError::Rejected)?;
        self.validate(token.expose_for_verification(), consumed)
            .await
    }

    /// Validates identity only, not downstream session shape or eligibility.
    ///
    /// Rejects tokens over 16384 bytes, kids outside 1..=256 bytes, and raw
    /// audience arrays outside 1..=128 entries. No leeway or skip option exists.
    pub async fn validate(
        &self,
        token: &str,
        consumed: &ConsumedLogin,
    ) -> Result<ValidatedIdToken, IdTokenError> {
        if token.len() > 16384 {
            return Err(IdTokenError::Rejected);
        }
        let header = decode_header(token).map_err(|_| IdTokenError::Rejected)?;
        let kid = header.kid.as_deref().ok_or(IdTokenError::Rejected)?;
        if kid.is_empty()
            || kid.len() > 256
            || !self.policy.algorithms.contains(&header.alg)
            || header.typ.as_deref().is_some_and(|typ| {
                typ.eq_ignore_ascii_case("at+jwt") || typ.eq_ignore_ascii_case("application/at+jwt")
            })
        {
            return Err(IdTokenError::Rejected);
        }
        let key = self.keys.key(kid, header.alg).await?;
        let mut validation = Validation::new(header.alg);
        // Keep real signature verification; strict profile/time policy below
        // must not inherit the library's date rounding, wall clock or grace.
        validation.required_spec_claims.clear();
        validation.validate_exp = false;
        validation.validate_nbf = false;
        validation.validate_aud = false;
        let claims = decode::<Map<String, Value>>(token, &key, &validation)
            .map_err(|_| IdTokenError::Rejected)?
            .claims;
        let now = self.clock.now().map_err(|_| IdTokenError::Unavailable)?;
        if now < 0 {
            return Err(IdTokenError::Unavailable);
        }
        profile::identity(&claims, &self.policy, consumed)?;
        profile::audience(&claims, &self.policy)?;
        let times = profile::times(&claims, now)?;
        let principal = crate::authn::principal::principal_from_claims(
            &self.policy.issuer,
            &claims,
            &self.policy.groups_claim,
            self.policy.namespace_groups,
            &self.policy.principal_attrs,
        )
        .map_err(|_| IdTokenError::Rejected)?;
        Ok(ValidatedIdToken { principal, times })
    }
}
