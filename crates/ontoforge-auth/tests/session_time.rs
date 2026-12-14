//! Temporal eligibility policy for ADR 0033 browser sessions.
//!
//! `check_session_time` answers only "is this timeline temporally eligible" — it
//! is not authentication, not a current-record fetch, not RBAC. Behavior source
//! of truth: literal worked examples below.

use ontoforge_auth::session::{
    MAX_IDENTITY_AGE_SECONDS, SessionTimeError, SessionTimeline, check_session_time,
};

/// Lead-supplied baseline: issued 1000, verified 1010, created 1020,
/// activity 1030, token expiry 5000, absolute 6000, idle 2500.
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
fn baseline_valid_timeline_is_eligible() {
    assert_eq!(MAX_IDENTITY_AGE_SECONDS, 900);
    assert_eq!(check_session_time(&BASE, 1040), Ok(()));
}

#[test]
fn any_revocation_marker_denies() {
    // Any `Some` marker denies, including future-dated or negative — never a
    // "scheduled" revocation.
    for marker in [1040, 3000, -1] {
        let t = SessionTimeline {
            revoked_at: Some(marker),
            ..BASE
        };
        assert_eq!(
            check_session_time(&t, 1040),
            Err(SessionTimeError::Revoked),
            "revoked_at {marker} must deny"
        );
    }
}

#[test]
fn ordering_violations_are_invalid() {
    // Each case carries its own `now` so a later deadline can't mask the guard.
    let cases: &[(&str, SessionTimeline, i64)] = &[
        (
            "verified before issued",
            SessionTimeline {
                verified_at: 1000,
                issued_at: 1010,
                ..BASE
            },
            1040,
        ),
        (
            "created before verified",
            SessionTimeline {
                verified_at: 1020,
                created_at: 1010,
                ..BASE
            },
            1040,
        ),
        (
            "activity before created",
            SessionTimeline {
                created_at: 1030,
                last_activity_at: 1020,
                ..BASE
            },
            1040,
        ),
        (
            "activity in future",
            SessionTimeline {
                last_activity_at: 2000,
                ..BASE
            },
            1040,
        ),
        ("now before activity", BASE, 1000),
        (
            "negative issued",
            SessionTimeline {
                issued_at: -1,
                ..BASE
            },
            1040,
        ),
        (
            "negative activity",
            SessionTimeline {
                last_activity_at: -5,
                ..BASE
            },
            1040,
        ),
    ];
    for (name, t, now) in cases {
        assert_eq!(
            check_session_time(t, *now),
            Err(SessionTimeError::InvalidTimeline),
            "{name}"
        );
    }
    assert_eq!(
        check_session_time(&BASE, -1),
        Err(SessionTimeError::InvalidTimeline),
        "negative now"
    );
}

#[test]
fn structural_boundary_violations_are_invalid() {
    let cases: &[(&str, SessionTimeline, i64)] = &[
        (
            "issued at token expiry",
            SessionTimeline {
                issued_at: 1000,
                verified_at: 1000,
                created_at: 1000,
                last_activity_at: 1000,
                token_expires_at: 1000,
                ..BASE
            },
            1000,
        ),
        (
            "created at token expiry",
            SessionTimeline {
                created_at: 1500,
                last_activity_at: 1510,
                token_expires_at: 1500,
                ..BASE
            },
            1520,
        ),
        (
            "created at identity cap",
            SessionTimeline {
                created_at: 1900,
                last_activity_at: 1910,
                ..BASE
            },
            1920,
        ),
        (
            "idle beyond absolute",
            SessionTimeline {
                absolute_expires_at: 2000,
                ..BASE
            },
            1040,
        ),
        (
            "activity at idle expiry",
            SessionTimeline {
                idle_expires_at: 1400,
                last_activity_at: 1400,
                ..BASE
            },
            1450,
        ),
    ];
    for (name, t, now) in cases {
        assert_eq!(
            check_session_time(t, *now),
            Err(SessionTimeError::InvalidTimeline),
            "{name}"
        );
    }
}

#[test]
fn issued_cap_deadline_rejects_at_equality() {
    // issued_at 1000 + 900 = 1900 is the controlling deadline.
    assert_eq!(check_session_time(&BASE, 1899), Ok(()));
    assert_eq!(
        check_session_time(&BASE, 1900),
        Err(SessionTimeError::IdentityExpired)
    );
    assert_eq!(
        check_session_time(&BASE, 1901),
        Err(SessionTimeError::IdentityExpired)
    );
}

#[test]
fn token_expiry_deadline() {
    let t = SessionTimeline {
        token_expires_at: 1500,
        ..BASE
    };
    assert_eq!(check_session_time(&t, 1499), Ok(()));
    assert_eq!(
        check_session_time(&t, 1500),
        Err(SessionTimeError::IdentityExpired)
    );
    assert_eq!(
        check_session_time(&t, 1501),
        Err(SessionTimeError::IdentityExpired)
    );
}

#[test]
fn reverify_does_not_renew_issued_cap() {
    // Fresher verified/created/activity does not move the issued cap.
    let t = SessionTimeline {
        verified_at: 1200,
        created_at: 1210,
        last_activity_at: 1220,
        ..BASE
    };
    assert_eq!(
        check_session_time(&t, 1900),
        Err(SessionTimeError::IdentityExpired)
    );
    // Creation after the issued cap is inconsistent, not expired.
    let t = SessionTimeline {
        verified_at: 1950,
        created_at: 1960,
        last_activity_at: 1970,
        ..BASE
    };
    assert_eq!(
        check_session_time(&t, 1980),
        Err(SessionTimeError::InvalidTimeline)
    );
}

#[test]
fn absolute_expiry_deadline() {
    let t = SessionTimeline {
        absolute_expires_at: 1600,
        idle_expires_at: 1600,
        ..BASE
    };
    assert_eq!(check_session_time(&t, 1599), Ok(()));
    assert_eq!(
        check_session_time(&t, 1600),
        Err(SessionTimeError::AbsoluteExpired)
    );
    assert_eq!(
        check_session_time(&t, 1601),
        Err(SessionTimeError::AbsoluteExpired)
    );
}

#[test]
fn idle_expiry_deadline() {
    let t = SessionTimeline {
        idle_expires_at: 1400,
        ..BASE
    };
    assert_eq!(check_session_time(&t, 1399), Ok(()));
    assert_eq!(
        check_session_time(&t, 1400),
        Err(SessionTimeError::IdleExpired)
    );
    assert_eq!(
        check_session_time(&t, 1401),
        Err(SessionTimeError::IdleExpired)
    );
    // Absolute before idle when both would reject.
    let t = SessionTimeline {
        absolute_expires_at: 1300,
        idle_expires_at: 1300,
        ..BASE
    };
    assert_eq!(
        check_session_time(&t, 1300),
        Err(SessionTimeError::AbsoluteExpired)
    );
}
