use std::collections::HashSet;

use jsonwebtoken::Algorithm;
use ontoforge_engine::config::ServerConfig;
use reqwest::Url;

use super::{ConsoleIdTokenPolicy, IdTokenConfigError};
use crate::console_discovery::{AdmittedMetadata, console_jwks_url};

/// Assembles an offline ID-token policy for the configured console, if present.
///
/// The issuer must match literally and the HTTPS JWKS URL must match under
/// discovery's URL rules. Every admitted algorithm must be registered for that
/// issuer; configured algorithms not in the metadata are not added. Only the
/// console client ID is trusted as an audience, and groups are issuer-namespaced
/// even with a single issuer.
///
/// This checks configuration compatibility, not metadata provenance. It does
/// not construct a verification key source, fetch anything, or read credentials.
pub fn policy_from_server_config(
    config: &ServerConfig,
    metadata: &AdmittedMetadata,
) -> Result<Option<ConsoleIdTokenPolicy>, IdTokenConfigError> {
    ConsoleIdTokenRegistration::assemble(config)?
        .map(|registration| registration.bind(metadata))
        .transpose()
}

/// Offline identity interpretation to bind to authenticated metadata later.
pub struct ConsoleIdTokenRegistration {
    policy: ConsoleIdTokenPolicy,
    jwks_uri: Url,
}

impl ConsoleIdTokenRegistration {
    /// Checks the selected registration and claim policy without discovery.
    /// Does not read any credentials or key material.
    pub fn assemble(config: &ServerConfig) -> Result<Option<Self>, IdTokenConfigError> {
        let Some(console) = &config.console else {
            return Ok(None);
        };
        let auth = config.auth.as_ref().ok_or(IdTokenConfigError)?;
        let mut issuers = auth
            .oidc
            .iter()
            .filter(|oidc| oidc.issuer == console.issuer);
        let issuer = issuers.next().ok_or(IdTokenConfigError)?;
        if issuers.next().is_some() {
            return Err(IdTokenConfigError);
        }

        let mut algorithms = Vec::new();
        for name in &issuer.algorithms {
            let alg = name.parse().map_err(|_| IdTokenConfigError)?;
            if !algorithms.contains(&alg) {
                algorithms.push(alg);
            }
        }
        let policy = ConsoleIdTokenPolicy {
            issuer: issuer.issuer.clone(),
            client_id: console.client_id.clone(),
            algorithms,
            trusted_extra_audiences: Vec::new(),
            groups_claim: issuer.groups_claim.clone(),
            namespace_groups: true,
            principal_attrs: auth.principal_attrs.clone(),
        };
        check(&policy)?;
        Ok(Some(Self {
            policy,
            jwks_uri: console_jwks_url(&issuer.jwks_uri).ok_or(IdTokenConfigError)?,
        }))
    }

    /// Restricts verification to admitted algorithms. The caller must obtain
    /// the metadata from an authenticated source.
    pub fn bind(
        &self,
        metadata: &AdmittedMetadata,
    ) -> Result<ConsoleIdTokenPolicy, IdTokenConfigError> {
        if metadata.issuer() != self.policy.issuer
            || metadata.jwks_uri() != &self.jwks_uri
            || metadata
                .algorithms()
                .iter()
                .any(|alg| !self.policy.algorithms.contains(alg))
        {
            return Err(IdTokenConfigError);
        }
        let mut policy = self.policy.clone();
        policy.algorithms = metadata.algorithms().to_vec();
        Ok(policy)
    }
}

impl std::fmt::Debug for ConsoleIdTokenRegistration {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConsoleIdTokenRegistration([redacted])")
    }
}

pub(super) fn check(policy: &ConsoleIdTokenPolicy) -> Result<(), IdTokenConfigError> {
    let issuer = &policy.issuer;
    if issuer.is_empty()
        || issuer.len() > 4096
        || issuer
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '\\' | '|'))
    {
        return Err(IdTokenConfigError);
    }
    let url = reqwest::Url::parse(issuer).map_err(|_| IdTokenConfigError)?;
    // URL parsing erases empty userinfo; inspect the original authority too.
    let userinfo = issuer
        .split_once(':')
        .and_then(|(_, rest)| rest.trim_start_matches('/').split('/').next())
        .is_some_and(|authority| authority.contains('@'));
    if url.scheme() != "https"
        || !url.has_host()
        || userinfo
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !literal(&policy.client_id, 4096)
        || !literal(&policy.groups_claim, 4096)
    {
        return Err(IdTokenConfigError);
    }
    let mut algorithms = HashSet::new();
    if policy.algorithms.is_empty()
        || policy
            .algorithms
            .iter()
            .any(|alg| !asymmetric(*alg) || !algorithms.insert(*alg))
    {
        return Err(IdTokenConfigError);
    }
    let mut extra = HashSet::new();
    if policy.trusted_extra_audiences.len() > 64
        || policy
            .trusted_extra_audiences
            .iter()
            .any(|aud| !literal(aud, 4096) || aud == &policy.client_id || !extra.insert(aud))
        || policy.principal_attrs.len() > 128
        || policy
            .principal_attrs
            .iter()
            .any(|(name, attr)| !literal(name, 256) || !literal(&attr.claim, 4096))
    {
        return Err(IdTokenConfigError);
    }
    Ok(())
}

fn literal(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value.trim() == value
        && !value.chars().any(char::is_control)
}

fn asymmetric(alg: Algorithm) -> bool {
    matches!(
        alg,
        Algorithm::RS256
            | Algorithm::RS384
            | Algorithm::RS512
            | Algorithm::PS256
            | Algorithm::PS384
            | Algorithm::PS512
            | Algorithm::ES256
            | Algorithm::ES384
            | Algorithm::EdDSA
    )
}
