//! Bounded process-local login exchange inputs, never authentication.
//!
//! Callers supply trusted current server [`Instant`] observations, not client
//! timestamps. Successful consumption only releases token-exchange inputs:
//! provider validation, expected-nonce validation, principals and established
//! session persistence remain outside this module. No HTTP or cookie policy.
//!
//! Expiry controls eligibility, not exact-time erasure. Begin opportunistically
//! prunes expired records; expired consume removes its record. There is no
//! background timer. Capacity bounds idle retention, and drop or process restart
//! loses pending exchanges without affecting established sessions.

use std::{
    collections::HashMap,
    fmt,
    sync::Mutex,
    time::{Duration, Instant},
};

use secrecy::{ExposeSecret, ExposeSecretMut, SecretBox};
use subtle::ConstantTimeEq;

mod policy;
mod tokens;
pub use policy::{BeginLoginError, ConsumeLoginError, PendingLoginConfigError};
pub use tokens::{ConsumedLogin, LoginAttempt};

/// Process-local pending exchanges; does not create principals or sessions.
pub struct PendingLoginFlow {
    ttl: Duration,
    max_pending: usize,
    allowed_returns: Vec<String>,
    records: Mutex<HashMap<[u8; 32], Record>>,
}

struct Record {
    binding: [u8; 32],
    created: Instant,
    expiry: Instant,
    exchange: ConsumedLogin,
}

impl fmt::Debug for PendingLoginFlow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PendingLoginFlow([redacted])")
    }
}

impl PendingLoginFlow {
    /// Validates explicit policy without defaults or normalization.
    ///
    /// TTL must be 60 through 1800 seconds, capacity 1 through 4096, and the
    /// allowlist 1 through 64 unique canonical local paths of at most 1024 bytes.
    /// Paths use ASCII alphanumerics or `/ - _ . ~`, with one leading slash,
    /// no repeated slash and no dot segments. Root and a trailing slash are
    /// allowed only by exact configuration; no prefixes or dynamic subpaths.
    pub fn new(
        ttl: Duration,
        max_pending: usize,
        allowed_returns: &[&str],
    ) -> Result<Self, PendingLoginConfigError> {
        policy::validate(ttl, max_pending, allowed_returns)?;
        Ok(Self {
            ttl,
            max_pending,
            allowed_returns: allowed_returns
                .iter()
                .map(|path| (*path).to_owned())
                .collect(),
            records: Mutex::new(HashMap::new()),
        })
    }

    /// The configured pending-exchange lifetime this flow enforces.
    ///
    /// Read-only access to the same policy value used by `begin_at`/`consume_at`
    /// expiry — callers deriving browser-facing lifetimes (a binding-cookie
    /// `Max-Age`) must read it here rather than carrying an independent copy
    /// that could drift from what the flow actually enforces.
    pub fn ttl(&self) -> Duration {
        self.ttl
    }

    /// Begins an exchange using a trusted server monotonic observation.
    /// Rejects unlisted destinations before entropy or record insertion.
    pub fn begin_at(
        &self,
        return_path: &str,
        now: Instant,
    ) -> Result<LoginAttempt, BeginLoginError> {
        let return_path = self
            .allowed_returns
            .iter()
            .find(|path| path.as_str() == return_path)
            .ok_or(BeginLoginError::InvalidReturn)?;
        let expiry = now
            .checked_add(self.ttl)
            .ok_or(BeginLoginError::Unavailable)?;
        let mut records = self
            .records
            .lock()
            .map_err(|_| BeginLoginError::Unavailable)?;
        records.retain(|_, record| record.expiry > now);
        if records.len() >= self.max_pending {
            return Err(BeginLoginError::Capacity);
        }
        for _ in 0..4 {
            let state = tokens::random()?;
            let key = tokens::digest(tokens::STATE_DOMAIN, &state);
            if records.contains_key(&key) {
                continue;
            }
            let cookie = tokens::random()?;
            let nonce = tokens::hex(&tokens::random()?);
            let verifier = tokens::hex(&tokens::random()?);
            let mut delivery_nonce = SecretBox::new(Box::new([0; 64]));
            delivery_nonce
                .expose_secret_mut()
                .copy_from_slice(nonce.expose_secret());
            let attempt = LoginAttempt {
                state: tokens::hex(&state),
                cookie: tokens::hex(&cookie),
                nonce: delivery_nonce,
                challenge: tokens::challenge(&verifier),
            };
            records.insert(
                key,
                Record {
                    binding: tokens::digest(tokens::BINDING_DOMAIN, &cookie),
                    created: now,
                    expiry,
                    exchange: ConsumedLogin {
                        nonce,
                        verifier,
                        return_path: return_path.clone(),
                    },
                },
            );
            return Ok(attempt);
        }
        Err(BeginLoginError::Unavailable)
    }

    /// Yields exchange inputs only, never a principal or an authentication grant.
    ///
    /// Under one exclusive lock: check time, check browser binding, then remove.
    /// A wrong cookie cannot cancel an unexpired exchange or extend its lifetime.
    /// Only equal-sized binding-digest comparison is constant-time, not parsing
    /// or map lookup. A successful exchange cannot be consumed again.
    pub fn consume_at(
        &self,
        state: &str,
        cookie: &str,
        now: Instant,
    ) -> Result<ConsumedLogin, ConsumeLoginError> {
        let state = tokens::parse(state).ok_or(ConsumeLoginError::Rejected)?;
        let cookie = tokens::parse(cookie).ok_or(ConsumeLoginError::Rejected)?;
        let key = tokens::digest(tokens::STATE_DOMAIN, &state);
        let binding = tokens::digest(tokens::BINDING_DOMAIN, &cookie);
        let mut records = self
            .records
            .lock()
            .map_err(|_| ConsumeLoginError::Unavailable)?;
        let record = records.get(&key).ok_or(ConsumeLoginError::Rejected)?;
        if now < record.created {
            return Err(ConsumeLoginError::Rejected);
        }
        if now >= record.expiry {
            records.remove(&key);
            return Err(ConsumeLoginError::Rejected);
        }
        if !bool::from(record.binding.ct_eq(&binding)) {
            return Err(ConsumeLoginError::Rejected);
        }
        records
            .remove(&key)
            .map(|record| record.exchange)
            .ok_or(ConsumeLoginError::Rejected)
    }
}
