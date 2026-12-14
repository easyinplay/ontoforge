use super::{ConsoleIdTokenPolicy, ConsoleIdTokenValidator, IdentityEvidenceTimes, Principal};

/// Authentic identity under configured key trust, not a permission/session receipt.
/// Raw tokens, claims and nonce are not retained; caller memory is not erased.
///
/// The owned result is deliberately neither clonable nor serializable:
/// ```compile_fail,E0277
/// use ontoforge_auth::console_id_token::ValidatedIdToken;
/// fn requires_clone<T: Clone>() {}
/// requires_clone::<ValidatedIdToken>();
/// ```
/// ```compile_fail,E0277
/// use ontoforge_auth::console_id_token::ValidatedIdToken;
/// fn requires_serialize<T: serde::Serialize>() {}
/// requires_serialize::<ValidatedIdToken>();
/// ```
/// Its public inspection and consuming seams remain available:
/// ```
/// use ontoforge_auth::console_id_token::ValidatedIdToken;
/// fn inspect(proof: ValidatedIdToken) {
///     let _ = proof.principal();
///     let _ = proof.times();
///     let _ = proof.into_parts();
/// }
/// ```
pub struct ValidatedIdToken {
    pub(super) principal: Principal,
    pub(super) times: IdentityEvidenceTimes,
}

impl ValidatedIdToken {
    pub fn principal(&self) -> &Principal {
        &self.principal
    }

    pub fn times(&self) -> IdentityEvidenceTimes {
        self.times
    }

    pub fn into_parts(self) -> (Principal, IdentityEvidenceTimes) {
        (self.principal, self.times)
    }
}

impl std::fmt::Debug for ValidatedIdToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ValidatedIdToken([redacted])")
    }
}

impl std::fmt::Debug for ConsoleIdTokenPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConsoleIdTokenPolicy([redacted])")
    }
}

impl<K, C> std::fmt::Debug for ConsoleIdTokenValidator<K, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConsoleIdTokenValidator([redacted])")
    }
}
