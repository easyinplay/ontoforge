//! Edge invariants for `check_session_time` (ADR 0033) — overflow, precedence,
//! deadline ties and non-magic sentinel values. Literal worked examples only.

use ontoforge_auth::session::{SessionTimeError, SessionTimeline, check_session_time};

const BASE: SessionTimeline = SessionTimeline {
    issued_at: 1000,
    verified_at: 1010,
    created_at: 1020,
    last_activity_at: 1030,
    token_expires_at: 5000,
    absolute_expires_at: 6000,
    idle_expires_at: 2500,
    revoked_at: None,
};

#[test]
fn overflow_is_invalid_even_when_unneeded() {
    let m = i64::MAX;
    // issued cap overflows.
    let t = SessionTimeline {
        issued_at: m - 100,
        verified_at: m - 100,
        created_at: m - 100,
        last_activity_at: m - 100,
        token_expires_at: m,
        absolute_expires_at: m,
        idle_expires_at: m,
        revoked_at: None,
    };
    assert_eq!(
        check_session_time(&t, m - 100),
        Err(SessionTimeError::InvalidTimeline)
    );
    // Independent verified cap overflow: issued cap (m - 100) is fine, verified
    // cap overflows — still InvalidTimeline (lead-supplied literal).
    let t = SessionTimeline {
        issued_at: m - 1000,
        verified_at: m - 500,
        created_at: m - 400,
        last_activity_at: m - 300,
        token_expires_at: m,
        absolute_expires_at: m,
        idle_expires_at: m,
        revoked_at: None,
    };
    assert_eq!(
        check_session_time(&t, m - 200),
        Err(SessionTimeError::InvalidTimeline)
    );
}

#[test]
fn revocation_marker_wins_over_other_faults() {
    // Revoked beats both expiry and invalid ordering.
    let t = SessionTimeline {
        verified_at: 1000,
        issued_at: 1010,
        revoked_at: Some(1),
        ..BASE
    };
    assert_eq!(check_session_time(&t, 9000), Err(SessionTimeError::Revoked));
}

#[test]
fn idle_identity_tie_prefers_idle() {
    // idle expiry equals the issued cap at now: IdleExpired, not IdentityExpired.
    let t = SessionTimeline {
        idle_expires_at: 1900,
        ..BASE
    };
    assert_eq!(
        check_session_time(&t, 1900),
        Err(SessionTimeError::IdleExpired)
    );
}

#[test]
fn unix_epoch_origin_is_not_magic() {
    // 0 is a valid timestamp like any other nonnegative value.
    let t = SessionTimeline {
        issued_at: 0,
        verified_at: 0,
        created_at: 0,
        last_activity_at: 0,
        ..BASE
    };
    assert_eq!(check_session_time(&t, 10), Ok(()));
}
