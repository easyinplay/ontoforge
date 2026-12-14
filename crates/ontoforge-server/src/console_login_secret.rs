//! Production client-secret resolution for the console login runtime, deferred
//! to the moment a valid pending attempt is consumed.
//!
//! The configured `[console]` reference is captured without reading anything
//! and bound into the one-shot closure `ConsoleLoginRuntime::complete`
//! consumes. The environment is consulted or the file is read only inside the
//! closure invocation — never at capture, never at assembly, never at startup.
//! Exactly-once is structural, not enforced here: `complete()` invokes the
//! closure only after `consume_at` has removed the pending record atomically,
//! so a replayed callback can never reach resolution, and the `FnOnce` type
//! itself forbids a second invocation. The resolver adds no counter, no state
//! and no synchronization.
//!
//! Every resolution failure — unset, empty or non-Unicode environment values;
//! missing, empty, oversize, non-regular or invalid-UTF-8 files — is the same
//! `None`. The indistinguishability is total at this boundary: no error
//! detail, secret bytes or resolved material escapes. This module logs
//! nothing, ever — it is a pure function returning `Option`. Locked posture
//! for the wiring layer: the *type* of a resolution failure (env-backed vs
//! file-backed) is permitted in future server-side operator logs, and the env
//! var *name* additionally — it already appears in startup config diagnostics,
//! the established project posture; the file path is not, because the
//! file-backed branch is exactly the branch the secret-in-the-wrong-key
//! paranoia model covers. Freshness is per-consumption: a rotated secret file
//! is picked up by the next consumed login without restart, because each
//! consumption resolves through its own freshly built closure.

use std::fmt;

use camino::Utf8PathBuf;
use ontoforge_auth::console_discovery::ConsoleClientSecret;
use ontoforge_engine::config::{ConsoleConfig, resolve_secret};

#[cfg(test)]
mod tests;

/// How the resolved reference is backed — for operator-facing attribution
/// only; never serialized, never part of any response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleSecretReferenceKind {
    Environment,
    File,
}

/// The configured client-secret reference, captured without reading anything.
pub struct ConsoleSecretReference {
    env_name: Option<String>,
    file: Option<String>,
}

impl fmt::Debug for ConsoleSecretReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsoleSecretReference([redacted])")
    }
}

impl ConsoleSecretReference {
    /// Captures the configured reference from a validated console registration.
    ///
    /// Pure: performs no environment lookup, no filesystem access, no I/O of
    /// any kind. Returns `None` when the registration's reference pair is not
    /// exactly-one-valid (a state startup validation already excludes — this
    /// is the defense-in-depth copy, not a competing validation).
    pub fn capture(console: &ConsoleConfig) -> Option<Self> {
        if !console.has_valid_client_secret_ref() {
            return None;
        }
        Some(Self {
            env_name: console.client_secret_env.clone(),
            file: console.client_secret_file.clone(),
        })
    }

    /// The backing kind of the configured reference.
    pub fn kind(&self) -> ConsoleSecretReferenceKind {
        if self.env_name.is_some() {
            ConsoleSecretReferenceKind::Environment
        } else {
            ConsoleSecretReferenceKind::File
        }
    }

    /// Binds the reference into the one-shot resolver `complete()` consumes.
    ///
    /// The returned closure performs exactly one resolution attempt per
    /// invocation, at invocation time: the environment is consulted or the
    /// file is read only inside the call, never before. Resolution failure of
    /// any kind yields `None`; no error detail, secret bytes, or resolved
    /// material escapes. `config_dir` and `env` are captured by the closure;
    /// `env` is the caller's lookup inversion — production wiring passes the
    /// process lookup, tests pass controlled maps.
    pub fn resolver(
        self,
        config_dir: Utf8PathBuf,
        env: fn(&str) -> Option<String>,
    ) -> impl FnOnce() -> Option<ConsoleClientSecret> + Send {
        move || {
            resolve_secret(
                self.env_name.as_deref(),
                self.file.as_deref(),
                &config_dir,
                &|name| env(name),
            )
            .ok()
        }
    }
}

/// The wiring inputs for per-request client-secret resolver construction:
/// the parsed `[console]` registration plus the configuration directory the
/// file branch resolves against. Carries no secret bytes, ever — capture is
/// pure and resolution happens only inside the one-shot closure, after the
/// runtime has consumed the pending attempt. Stored on the host exactly when
/// startup wired a complete opt-in; never consulted at startup.
pub struct ConsoleSecretInputs {
    console: ConsoleConfig,
    config_dir: Utf8PathBuf,
}

impl fmt::Debug for ConsoleSecretInputs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ConsoleSecretInputs([redacted])")
    }
}

impl ConsoleSecretInputs {
    pub fn new(console: ConsoleConfig, config_dir: Utf8PathBuf) -> Self {
        Self {
            console,
            config_dir,
        }
    }

    /// Captures the configured reference. Pure: no I/O of any kind, mirroring
    /// [`ConsoleSecretReference::capture`]; returns `None` when the reference
    /// pair is not exactly-one-valid — the same defensive copy.
    pub fn capture(&self) -> Option<ConsoleSecretReference> {
        ConsoleSecretReference::capture(&self.console)
    }

    /// The configuration directory the file branch resolves against.
    pub fn config_dir(&self) -> &Utf8PathBuf {
        &self.config_dir
    }
}
