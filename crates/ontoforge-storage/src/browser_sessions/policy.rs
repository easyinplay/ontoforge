//! Offline assembly of the durable session policy from trusted server config.

use std::collections::BTreeMap;

use ontoforge_auth::session_origin::OriginPolicy;
use ontoforge_engine::config::{PrincipalAttrConfig, ServerConfig};
use ontoforge_schema::ir::AttrType;
use sha2::{Digest, Sha256};

use super::{BrowserSessionPolicy, SessionStoreError};
use SessionStoreError::InvalidConfiguration;

impl BrowserSessionPolicy {
    /// Assembles the opt-in session policy from parsed, trusted configuration.
    ///
    /// Returns `Ok(None)` if `[browser_session_policy]` is absent. This does not
    /// activate login, load keys or secrets, connect to the store, or perform
    /// discovery. The fingerprint binds only the selected registration and
    /// identity interpretation. Change the epoch deliberately to invalidate
    /// sessions after a trust change not represented in the fingerprint.
    ///
    /// New durations do not replace persisted absolute or identity deadlines.
    /// The current idle bound is used by the existing, capped touch behavior.
    ///
    /// # Errors
    /// Returns [`SessionStoreError::InvalidConfiguration`] when bounds or epoch
    /// fail [`Self::new`], or when the console client ID, unique issuer
    /// selection, or canonical HTTPS browser origin is missing or invalid.
    pub fn from_server_config(config: &ServerConfig) -> Result<Option<Self>, SessionStoreError> {
        let Some(settings) = &config.browser_session_policy else {
            return Ok(None);
        };
        let console = config.console.as_ref().ok_or(InvalidConfiguration)?;
        let auth = config.auth.as_ref().ok_or(InvalidConfiguration)?;
        let proof = config
            .browser_request_proof
            .as_ref()
            .ok_or(InvalidConfiguration)?;

        let client_id = &console.client_id;
        // Match the literal client ID rules of the console ID-token validator.
        if client_id.is_empty()
            || client_id.len() > 4096
            || client_id.trim() != client_id
            || client_id.chars().any(char::is_control)
        {
            return Err(InvalidConfiguration);
        }
        let mut selected = auth
            .oidc
            .iter()
            .filter(|oidc| oidc.issuer == console.issuer);
        let issuer = selected.next().ok_or(InvalidConfiguration)?;
        if selected.next().is_some() {
            return Err(InvalidConfiguration);
        }

        let origin = &proof.origin;
        // Same canonical HTTPS rule as the console callback configuration.
        if !origin.starts_with("https://") || origin.ends_with(":0") {
            return Err(InvalidConfiguration);
        }
        OriginPolicy::new(origin).map_err(|_| InvalidConfiguration)?;

        let fingerprint = fingerprint(
            [&issuer.issuer, client_id, origin, &issuer.groups_claim],
            &auth.principal_attrs,
        );
        Self::new(
            &settings.epoch,
            fingerprint,
            settings.idle_seconds,
            settings.absolute_seconds,
        )
        .map(Some)
    }
}

fn fingerprint(registration: [&str; 4], attrs: &BTreeMap<String, PrincipalAttrConfig>) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"ontoforge.browser-session-policy.v1\0");
    // V1: issuer, client ID, origin, groups claim, then mapping count and
    // (name, claim, type tag) triples in BTreeMap name order. Each string is
    // UTF-8 framed by its byte length; lengths and count are big-endian u64.
    for field in registration {
        frame(&mut hash, field);
    }
    hash.update((attrs.len() as u64).to_be_bytes());
    for (name, attr) in attrs {
        let tag = match attr.ty {
            AttrType::String => "string",
            AttrType::Integer => "integer",
            AttrType::Boolean => "boolean",
            AttrType::StringList => "string_list",
            AttrType::IntegerList => "integer_list",
        };
        for field in [name.as_str(), attr.claim.as_str(), tag] {
            frame(&mut hash, field);
        }
    }
    hash.finalize().into()
}

fn frame(hash: &mut Sha256, value: &str) {
    hash.update((value.len() as u64).to_be_bytes());
    hash.update(value.as_bytes());
}
