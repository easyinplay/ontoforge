use std::collections::{BTreeMap, HashSet};

use jsonwebtoken::Algorithm;
use serde::{Deserialize, Deserializer};

use super::{ClientAuthMethod, DiscoveryError, PkceSupport};

#[derive(Deserialize)]
pub(super) struct Document {
    pub issuer: String,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    pub jwks_uri: String,
    #[serde(deserialize_with = "nonempty_list")]
    response_types_supported: Vec<String>,
    #[serde(deserialize_with = "nonempty_list")]
    subject_types_supported: Vec<String>,
    #[serde(deserialize_with = "nonempty_list")]
    id_token_signing_alg_values_supported: Vec<String>,
    #[serde(default, deserialize_with = "present")]
    grant_types_supported: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    response_modes_supported: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    token_endpoint_auth_methods_supported: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    code_challenge_methods_supported: Option<Vec<String>>,
    // Decode through the regular JSON value path to validate extension strings
    // and honor the parser's nesting limit; IgnoredAny skips both checks.
    #[serde(flatten)]
    _extensions: BTreeMap<String, serde_json::Value>,
}

impl Document {
    pub(super) fn parse(body: &[u8]) -> Result<Self, DiscoveryError> {
        serde_json::from_slice(body).map_err(|_| DiscoveryError)
    }

    pub(super) fn supports_code_flow(&self) -> bool {
        includes(&self.response_types_supported, "code")
            && self
                .subject_types_supported
                .iter()
                .any(|kind| matches!(kind.as_str(), "public" | "pairwise"))
            && self
                .grant_types_supported
                .as_ref()
                .is_none_or(|values| includes(values, "authorization_code"))
            && self
                .response_modes_supported
                .as_ref()
                .is_none_or(|values| includes(values, "query"))
    }

    pub(super) fn supports_client_auth(&self, method: ClientAuthMethod) -> bool {
        let required = match method {
            ClientAuthMethod::Basic => "client_secret_basic",
            ClientAuthMethod::Post => "client_secret_post",
        };
        self.token_endpoint_auth_methods_supported
            .as_ref()
            .map_or(method == ClientAuthMethod::Basic, |values| {
                includes(values, required)
            })
    }

    pub(super) fn pkce_support(&self, attest: bool) -> Result<PkceSupport, DiscoveryError> {
        match &self.code_challenge_methods_supported {
            Some(values) if includes(values, "S256") => Ok(PkceSupport::Advertised),
            None if attest => Ok(PkceSupport::OperatorAttested),
            _ => Err(DiscoveryError),
        }
    }

    pub(super) fn effective_algorithms(
        &self,
        local: &[Algorithm],
    ) -> Result<Vec<Algorithm>, DiscoveryError> {
        let advertised: HashSet<Algorithm> = self
            .id_token_signing_alg_values_supported
            .iter()
            .filter_map(|name| name.parse().ok())
            .collect();
        if !advertised.contains(&Algorithm::RS256) {
            return Err(DiscoveryError);
        }
        let effective: Vec<_> = local
            .iter()
            .copied()
            .filter(|alg| advertised.contains(alg))
            .collect();
        if effective.is_empty() {
            Err(DiscoveryError)
        } else {
            Ok(effective)
        }
    }
}

fn includes(values: &[String], required: &str) -> bool {
    values.iter().any(|value| value == required)
}

// Only omission uses the default. A present null must go through Vec's decoder.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<String>>, D::Error> {
    nonempty_list(d).map(Some)
}

fn nonempty_list<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    let values = Vec::<String>::deserialize(d)?;
    if values.is_empty() || values.iter().any(String::is_empty) {
        Err(serde::de::Error::custom(
            "expected nonempty strings in a nonempty list",
        ))
    } else {
        Ok(values)
    }
}
