//! Temporal eligibility policy for browser sessions (ADR 0033).
//!
//! This is a pure, deterministic shared seam: given a [`crate::session::SessionTimeline`] and
//! `now`, it answers whether the timeline is *temporally eligible*. It is not
//! authentication, current-revocation lookup, permission compilation,
//! encryption, persistence, idle extension or login integration. Adapters must
//! fetch current records and reject malformed/fractional/out-of-range source
//! values before calling; this seam receives integral `i64` UTC Unix seconds.

/// Maximum age of the embedded identity evidence, in seconds (15 minutes).
pub const MAX_IDENTITY_AGE_SECONDS: i64 = 900;

/// Timestamps describing one session's temporal evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionTimeline {
    /// `iat` of the verified identity evidence.
    pub issued_at: i64,
    /// When the evidence was verified by us.
    pub verified_at: i64,
    /// When the session row was created.
    pub created_at: i64,
    /// Most recent validated activity on the session.
    pub last_activity_at: i64,
    /// Expiry of the identity evidence token.
    pub token_expires_at: i64,
    /// Absolute session expiry.
    pub absolute_expires_at: i64,
    /// Idle session expiry.
    pub idle_expires_at: i64,
    /// Revocation marker; any value denies.
    pub revoked_at: Option<i64>,
}

/// Why a timeline is not temporally eligible.
#[derive(Debug, Copy, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SessionTimeError {
    /// A revocation marker is present.
    #[error("session is revoked")]
    Revoked,
    /// Timestamps are negative, misordered or otherwise inconsistent.
    #[error("session timeline is invalid")]
    InvalidTimeline,
    /// The absolute expiry has passed.
    #[error("session absolute expiry reached")]
    AbsoluteExpired,
    /// The idle expiry has passed.
    #[error("session idle expiry reached")]
    IdleExpired,
    /// The identity evidence is too old or expired.
    #[error("session identity evidence expired")]
    IdentityExpired,
}

/// Returns `Ok(())` when `timeline` is temporally eligible at `now`.
///
/// Temporal eligibility only: a passing result says nothing about evidence
/// authenticity, current revocation state or authorization. Every deadline
/// rejects at equality; there is no grace, wrapping, saturating arithmetic or
/// implicit renewal.
pub fn check_session_time(timeline: &SessionTimeline, now: i64) -> Result<(), SessionTimeError> {
    // A revocation marker denies first — even future-dated or malformed.
    if timeline.revoked_at.is_some() {
        return Err(SessionTimeError::Revoked);
    }
    // Nonnegativity and ordering.
    let ordered = timeline.issued_at >= 0
        && timeline.verified_at >= 0
        && timeline.created_at >= 0
        && timeline.last_activity_at >= 0
        && now >= 0
        && timeline.issued_at <= timeline.verified_at
        && timeline.verified_at <= timeline.created_at
        && timeline.created_at <= timeline.last_activity_at
        && timeline.last_activity_at <= now;
    // Structural deadlines.
    let deadlines_consistent = timeline.issued_at < timeline.token_expires_at
        && timeline.created_at < timeline.token_expires_at
        && timeline.created_at < timeline.absolute_expires_at
        && timeline.last_activity_at < timeline.idle_expires_at
        && timeline.idle_expires_at <= timeline.absolute_expires_at;
    if !(ordered && deadlines_consistent) {
        return Err(SessionTimeError::InvalidTimeline);
    }
    // Identity caps: both additions checked independently; overflow invalidates
    // even when an earlier bound would have won.
    let issued_cap = timeline
        .issued_at
        .checked_add(MAX_IDENTITY_AGE_SECONDS)
        .ok_or(SessionTimeError::InvalidTimeline)?;
    let verified_cap = timeline
        .verified_at
        .checked_add(MAX_IDENTITY_AGE_SECONDS)
        .ok_or(SessionTimeError::InvalidTimeline)?;
    let identity_deadline = timeline
        .token_expires_at
        .min(issued_cap)
        .min(verified_cap)
        .min(timeline.absolute_expires_at);
    if timeline.created_at >= identity_deadline {
        return Err(SessionTimeError::InvalidTimeline);
    }

    if now >= timeline.absolute_expires_at {
        return Err(SessionTimeError::AbsoluteExpired);
    }
    if now >= timeline.idle_expires_at {
        return Err(SessionTimeError::IdleExpired);
    }
    if now >= identity_deadline {
        return Err(SessionTimeError::IdentityExpired);
    }
    Ok(())
}
