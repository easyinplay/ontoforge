use std::time::Duration;

/// Invalid pending-login policy; never contains configuration values.
#[derive(Debug, thiserror::Error)]
#[error("invalid pending login configuration")]
pub struct PendingLoginConfigError;

/// Closed, input-free begin failures.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BeginLoginError {
    /// The exact return path was not configured.
    #[error("invalid pending login return path")]
    InvalidReturn,
    /// All available slots contain unexpired exchanges.
    #[error("pending login capacity reached")]
    Capacity,
    /// Entropy, time arithmetic or synchronization was unavailable.
    #[error("pending login unavailable")]
    Unavailable,
}

/// Closed, input-free consume failures.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ConsumeLoginError {
    /// Malformed, unknown, ineligible or mismatched exchange inputs.
    #[error("pending login rejected")]
    Rejected,
    /// Synchronization was unavailable.
    #[error("pending login unavailable")]
    Unavailable,
}

pub(super) fn validate(
    ttl: Duration,
    capacity: usize,
    paths: &[&str],
) -> Result<(), PendingLoginConfigError> {
    if !(Duration::from_secs(60)..=Duration::from_mins(30)).contains(&ttl)
        || !(1..=4096).contains(&capacity)
        || !(1..=64).contains(&paths.len())
        || paths
            .iter()
            .enumerate()
            .any(|(i, path)| !canonical(path) || paths[..i].contains(path))
    {
        return Err(PendingLoginConfigError);
    }
    Ok(())
}

fn canonical(path: &str) -> bool {
    path.len() <= 1024
        && path.starts_with('/')
        && !path.contains("//")
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/-_.~".contains(&b))
        && !path.split('/').any(|segment| matches!(segment, "." | ".."))
}
