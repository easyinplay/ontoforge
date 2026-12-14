use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use jsonwebtoken::{Algorithm, DecodingKey};

use crate::authn::AuthnError;
use crate::authn::jwks::JwksCache;

use super::{IdTokenError, SystemVerificationClock, VerificationClock, VerificationKeySource};

impl VerificationClock for SystemVerificationClock {
    fn now(&self) -> Result<i64, IdTokenError> {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| IdTokenError::Unavailable)?;
        i64::try_from(elapsed.as_secs()).map_err(|_| IdTokenError::Unavailable)
    }
}

// Retains the existing cache's key-family and recognized declared-alg checks.
// This adapter does not add key_ops or unrecognized-declared-alg enforcement.
impl VerificationKeySource for JwksCache {
    async fn key(&self, kid: &str, alg: Algorithm) -> Result<Arc<DecodingKey>, IdTokenError> {
        JwksCache::key(self, kid, alg)
            .await
            .map_err(|error| match error {
                AuthnError::JwksUnavailable(_) => IdTokenError::Unavailable,
                _ => IdTokenError::Rejected,
            })
    }
}
