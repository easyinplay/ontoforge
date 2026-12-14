//! Immutable signing-key admission under an operator's trusted algorithms.
//!
//! Raw metadata and canonical public-parameter shape are checked before typed JWK
//! conversion. This preserves explicit provider restrictions that conversion could
//! otherwise discard. Signature validity and key mathematics remain the crypto
//! backend's responsibility.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use jsonwebtoken::jwk::{Jwk, ThumbprintHash};
use jsonwebtoken::{Algorithm, AlgorithmFamily, DecodingKey};
use serde_json::Value;

mod material;
mod metadata;

/// Nonempty, asymmetric-only trusted configuration, independent of token headers.
#[derive(Clone)]
pub struct SigningAlgorithms {
    algorithms: Vec<Algorithm>,
}

/// Invalid trusted signing-algorithm configuration.
#[derive(Debug, Clone, Copy, thiserror::Error)]
#[error("signing algorithms must be nonempty and asymmetric")]
pub struct SigningAlgorithmsError;

impl SigningAlgorithms {
    /// Validates configuration and collapses repeated algorithms.
    pub fn new(algorithms: &[Algorithm]) -> Result<Self, SigningAlgorithmsError> {
        if algorithms.is_empty()
            || algorithms
                .iter()
                .any(|alg| alg.family() == AlgorithmFamily::Hmac)
        {
            return Err(SigningAlgorithmsError);
        }
        let mut unique = Vec::new();
        for &alg in algorithms {
            if !unique.contains(&alg) {
                unique.push(alg);
            }
        }
        Ok(Self { algorithms: unique })
    }

    pub(crate) fn contains(&self, alg: Algorithm) -> bool {
        self.algorithms.contains(&alg)
    }
}

impl fmt::Debug for SigningAlgorithms {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningAlgorithms").finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub(crate) struct BoundKey {
    key: Arc<DecodingKey>,
    alg: Algorithm,
}

impl BoundKey {
    pub(crate) fn key(&self, alg: Algorithm) -> Option<Arc<DecodingKey>> {
        (self.alg == alg).then(|| Arc::clone(&self.key))
    }
}

/// Admitted public keys, each bound to one trusted algorithm.
///
/// Admission does not replace cryptographic signature verification.
#[derive(Default)]
pub struct SigningKeySet {
    keys: HashMap<String, BoundKey>,
}

/// A malformed or oversized key-set document, without provider data.
#[derive(Debug, Clone, Copy, thiserror::Error)]
#[error("the key set document is malformed or too large")]
pub struct SigningKeySetError;

impl SigningKeySet {
    /// Parses a bounded JWKS, skipping ineligible individual entries.
    ///
    /// Missing `use`/`key_ops` are allowed; present values must be `"sig"` and exactly
    /// `["verify"]`. A declared `alg` must match trusted configuration and material.
    /// Without `alg`, exactly one configured algorithm must fit the key type/curve.
    /// Private parameters, unsupported types/curves and noncanonical shapes are skipped.
    ///
    /// All eligible duplicate kids are dropped, followed by public-material aliases
    /// bound to conflicting algorithms. Same-material/same-algorithm aliases survive.
    /// Kids are opaque strings, including the empty string. Unknown members are ignored;
    /// duplicate JSON members use last-wins semantics.
    ///
    /// Malformed documents, missing/non-array `keys`, or bodies exceeding `max_bytes`
    /// fail. A valid array whose entries are all skipped is a successful empty set,
    /// not an outage. No rejected entries or provider diagnostics are retained.
    pub fn parse(
        body: &[u8],
        algorithms: &SigningAlgorithms,
        max_bytes: usize,
    ) -> Result<Self, SigningKeySetError> {
        if body.len() > max_bytes {
            return Err(SigningKeySetError);
        }
        let document: Value = serde_json::from_slice(body).map_err(|_| SigningKeySetError)?;
        let entries = document
            .get("keys")
            .and_then(Value::as_array)
            .ok_or(SigningKeySetError)?;
        let mut keys = HashMap::new();
        let mut ambiguous = HashSet::new();
        for entry in entries {
            let Some((kid, key, thumbprint)) = admit(entry, algorithms) else {
                continue;
            };
            if keys.insert(kid.clone(), (key, thumbprint)).is_some() {
                ambiguous.insert(kid);
            }
        }
        for kid in ambiguous {
            keys.remove(&kid);
        }
        // Assess aliases only among surviving kids; fingerprints are not retained.
        let mut bindings = HashMap::new();
        let mut conflicts = HashSet::new();
        for (key, thumbprint) in keys.values() {
            if bindings
                .insert(thumbprint.clone(), key.alg)
                .is_some_and(|previous| previous != key.alg)
            {
                conflicts.insert(thumbprint.clone());
            }
        }
        let keys = keys
            .into_iter()
            .filter(|(_, (_, thumbprint))| !conflicts.contains(thumbprint))
            .map(|(kid, (key, _))| (kid, key))
            .collect();
        Ok(Self { keys })
    }

    /// Selects only the algorithm bound at admission, never from first use.
    pub fn key(&self, kid: &str, alg: Algorithm) -> Option<Arc<DecodingKey>> {
        self.bound(kid)?.key(alg)
    }

    pub(crate) fn bound(&self, kid: &str) -> Option<&BoundKey> {
        self.keys.get(kid)
    }
}

impl fmt::Debug for SigningKeySet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningKeySet").finish_non_exhaustive()
    }
}

fn admit(entry: &Value, algorithms: &SigningAlgorithms) -> Option<(String, BoundKey, String)> {
    let kid = entry.get("kid")?.as_str()?;
    let alg = metadata::algorithm(entry, algorithms)?;
    material::check(entry)?;
    let jwk: Jwk = serde_json::from_value(entry.clone()).ok()?;
    let thumbprint = jwk.thumbprint(ThumbprintHash::SHA256).ok()?;
    let key = Arc::new(DecodingKey::try_from(&jwk).ok()?);
    Some((kid.to_owned(), BoundKey { key, alg }, thumbprint))
}
