//! Pure callback derivation from trusted console configuration.

use ontoforge_engine::config::ServerConfig;

use crate::session_origin::OriginPolicy;

/// The configured browser origin cannot be used for the console callback.
#[derive(Debug, thiserror::Error)]
#[error("invalid console callback configuration")]
pub struct ConsoleCallbackConfigError;

/// Derives the literal callback to reuse in both OIDC request builders.
///
/// Returns `None` if either console registration or browser request-proof
/// configuration is absent. This does not load keys, activate login, or verify
/// that the callback is registered at the identity provider. Do not log the URL.
///
/// # Errors
/// Returns [`ConsoleCallbackConfigError`] if both sections are present but the
/// browser origin is not canonical HTTPS with a nonzero port.
pub fn callback_from_server_config(
    config: &ServerConfig,
) -> Result<Option<String>, ConsoleCallbackConfigError> {
    let (Some(_), Some(proof)) = (&config.console, &config.browser_request_proof) else {
        return Ok(None);
    };
    let origin = &proof.origin;
    OriginPolicy::new(origin).map_err(|_| ConsoleCallbackConfigError)?;
    // In a canonical origin, a trailing `:0` can only be the explicit port.
    if !origin.starts_with("https://") || origin.ends_with(":0") {
        return Err(ConsoleCallbackConfigError);
    }
    Ok(Some(format!("{origin}/api/auth/callback")))
}
