#![allow(
    clippy::manual_assert_eq,
    reason = "Boolean assertions must not print secret values or regressed Debug/error payloads"
)]

use std::time::{Duration, Instant};

use ontoforge_auth::pending_login::PendingLoginFlow;
use ontoforge_auth::pending_login::{BeginLoginError, ConsumeLoginError};

fn flow(capacity: usize) -> PendingLoginFlow {
    PendingLoginFlow::new(Duration::from_secs(60), capacity, &["/admin/"]).unwrap()
}

fn hex256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[test]
fn exchange_preserves_nonce_return_and_rejects_replay() {
    let flow = flow(2);
    let now = Instant::now();
    let attempt = flow.begin_at("/admin/", now).unwrap();
    assert!(hex256(attempt.expose_state()));
    assert!(hex256(attempt.expose_pre_login_cookie()));
    assert!(hex256(attempt.expose_nonce()));
    assert!(attempt.pkce_challenge().len() == 43);
    assert!(
        attempt
            .pkce_challenge()
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    );
    let consumed = flow
        .consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now,
        )
        .unwrap();
    assert!(consumed.expose_nonce() == attempt.expose_nonce());
    assert!(consumed.return_path() == "/admin/");
    assert!(hex256(consumed.expose_pkce_verifier()));
    let values = [
        attempt.expose_state(),
        attempt.expose_pre_login_cookie(),
        attempt.expose_nonce(),
        consumed.expose_pkce_verifier(),
    ];
    for (i, value) in values.iter().enumerate() {
        assert!(!values[..i].contains(value));
    }
    assert!(
        flow.consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now
        )
        .is_err()
    );
}

#[test]
fn wrong_cookie_and_other_flow_do_not_consume_either_attempt() {
    let flow = flow(2);
    let now = Instant::now();
    let a = flow.begin_at("/admin/", now).unwrap();
    let b = flow.begin_at("/admin/", now).unwrap();
    assert!(matches!(
        flow.consume_at(a.expose_state(), b.expose_pre_login_cookie(), now),
        Err(ConsumeLoginError::Rejected)
    ));
    assert!(matches!(
        flow.consume_at(b.expose_state(), a.expose_pre_login_cookie(), now),
        Err(ConsumeLoginError::Rejected)
    ));
    let other = PendingLoginFlow::new(Duration::from_secs(60), 2, &["/admin/"]).unwrap();
    assert!(matches!(
        other.consume_at(a.expose_state(), a.expose_pre_login_cookie(), now),
        Err(ConsumeLoginError::Rejected)
    ));
    for attempt in [&a, &b] {
        assert!(
            flow.consume_at(
                attempt.expose_state(),
                attempt.expose_pre_login_cookie(),
                now
            )
            .is_ok()
        );
    }
}

#[test]
fn begin_requires_exact_allowlisted_return_without_insertion() {
    let flow = flow(1);
    let now = Instant::now();
    for path in invalid_paths()
        .into_iter()
        .chain(["/", "/admin", "/admin/sub", "/Admin/"].map(str::to_owned))
    {
        assert!(matches!(
            flow.begin_at(&path, now),
            Err(BeginLoginError::InvalidReturn)
        ));
    }
    assert!(flow.begin_at("/admin/", now).is_ok());
}

#[test]
fn before_created_rejects_without_consuming() {
    let flow = flow(1);
    let now = Instant::now();
    let attempt = flow.begin_at("/admin/", now).unwrap();
    assert!(matches!(
        flow.consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now.checked_sub(Duration::from_nanos(1)).unwrap()
        ),
        Err(ConsumeLoginError::Rejected)
    ));
    assert!(
        flow.consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now
        )
        .is_ok()
    );
}

#[test]
fn expiry_is_exclusive_and_wrong_cookie_does_not_refresh_it() {
    let now = Instant::now();
    for offset in [Duration::ZERO, Duration::from_nanos(1)] {
        let flow = flow(1);
        let attempt = flow.begin_at("/admin/", now).unwrap();
        let before = (now + Duration::from_secs(60))
            .checked_sub(Duration::from_nanos(1))
            .unwrap();
        assert!(
            flow.consume_at(attempt.expose_state(), &"0".repeat(64), before)
                .is_err()
        );
        assert!(matches!(
            flow.consume_at(
                attempt.expose_state(),
                attempt.expose_pre_login_cookie(),
                now + Duration::from_secs(60) + offset
            ),
            Err(ConsumeLoginError::Rejected)
        ));
        // Expired consumption removes, so a later supplied earlier time cannot revive it.
        assert!(
            flow.consume_at(
                attempt.expose_state(),
                attempt.expose_pre_login_cookie(),
                before
            )
            .is_err()
        );
    }
    let flow = flow(1);
    let attempt = flow.begin_at("/admin/", now).unwrap();
    assert!(
        flow.consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            (now + Duration::from_secs(60))
                .checked_sub(Duration::from_nanos(1))
                .unwrap()
        )
        .is_ok()
    );
}

#[test]
fn capacity_never_evicts_valid_records_and_consumption_frees_a_slot() {
    let flow = flow(2);
    let now = Instant::now();
    let a = flow.begin_at("/admin/", now).unwrap();
    let b = flow.begin_at("/admin/", now).unwrap();
    assert!(matches!(
        flow.begin_at("/admin/", now),
        Err(BeginLoginError::Capacity)
    ));
    assert!(
        flow.consume_at(a.expose_state(), b.expose_pre_login_cookie(), now)
            .is_err()
    );
    assert!(matches!(
        flow.begin_at("/admin/", now),
        Err(BeginLoginError::Capacity)
    ));
    assert!(
        flow.consume_at(a.expose_state(), a.expose_pre_login_cookie(), now)
            .is_ok()
    );
    assert!(flow.begin_at("/admin/", now).is_ok());
    assert!(
        flow.consume_at(b.expose_state(), b.expose_pre_login_cookie(), now)
            .is_ok()
    );
}

#[test]
fn begin_prunes_only_expired_records_at_the_deadline() {
    let flow = flow(2);
    let now = Instant::now();
    let old = flow.begin_at("/admin/", now).unwrap();
    let valid = flow
        .begin_at("/admin/", now + Duration::from_secs(1))
        .unwrap();
    let deadline = now + Duration::from_secs(60);
    assert!(matches!(
        flow.begin_at(
            "/admin/",
            deadline.checked_sub(Duration::from_nanos(1)).unwrap()
        ),
        Err(BeginLoginError::Capacity)
    ));
    assert!(flow.begin_at("/admin/", deadline).is_ok());
    assert!(
        flow.consume_at(old.expose_state(), old.expose_pre_login_cookie(), now)
            .is_err()
    );
    assert!(
        flow.consume_at(
            valid.expose_state(),
            valid.expose_pre_login_cookie(),
            deadline
        )
        .is_ok()
    );
}

#[test]
fn malformed_or_unknown_inputs_leave_valid_records_untouched() {
    let flow = flow(1);
    let now = Instant::now();
    let attempt = flow.begin_at("/admin/", now).unwrap();
    let invalid = [
        String::new(),
        "a".repeat(63),
        "a".repeat(65),
        "a".repeat(1024 * 1024),
        "A".repeat(64),
        "g".repeat(64),
        "é".repeat(32),
        " ".repeat(64),
        format!("{}\n", "a".repeat(63)),
        format!("{}\0", "a".repeat(63)),
        format!("%{}", "a".repeat(63)),
    ];
    for input in &invalid {
        assert!(matches!(
            flow.consume_at(input, attempt.expose_pre_login_cookie(), now),
            Err(ConsumeLoginError::Rejected)
        ));
        assert!(matches!(
            flow.consume_at(attempt.expose_state(), input, now),
            Err(ConsumeLoginError::Rejected)
        ));
    }
    // A different live flow supplies a well-formed but unknown state.
    let other = PendingLoginFlow::new(Duration::from_secs(60), 1, &["/"]).unwrap();
    let unknown = other.begin_at("/", now).unwrap();
    assert!(
        flow.consume_at(
            unknown.expose_state(),
            attempt.expose_pre_login_cookie(),
            now
        )
        .is_err()
    );
    assert!(matches!(
        flow.begin_at("/admin/", now),
        Err(BeginLoginError::Capacity)
    ));
    assert!(
        flow.consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now
        )
        .is_ok()
    );
}

#[test]
fn concurrent_correct_callbacks_have_exactly_one_winner() {
    use std::{sync::Barrier, thread};
    for _ in 0..16 {
        let flow = flow(1);
        let now = Instant::now();
        let attempt = flow.begin_at("/admin/", now).unwrap();
        let barrier = Barrier::new(3);
        thread::scope(|scope| {
            let consume = || {
                barrier.wait();
                flow.consume_at(
                    attempt.expose_state(),
                    attempt.expose_pre_login_cookie(),
                    now,
                )
            };
            let a = scope.spawn(consume);
            let b = scope.spawn(consume);
            barrier.wait();
            let results = [a.join().unwrap(), b.join().unwrap()];
            assert!(results.iter().filter(|result| result.is_ok()).count() == 1);
            assert!(
                results
                    .iter()
                    .filter(|result| matches!(result, Err(ConsumeLoginError::Rejected)))
                    .count()
                    == 1
            );
        });
    }
}

#[test]
fn concurrent_wrong_cookie_cannot_cancel_correct_callback() {
    use std::{sync::Barrier, thread};
    for _ in 0..16 {
        let flow = flow(2);
        let now = Instant::now();
        let a = flow.begin_at("/admin/", now).unwrap();
        let b = flow.begin_at("/admin/", now).unwrap();
        let barrier = Barrier::new(3);
        thread::scope(|scope| {
            let correct = scope.spawn(|| {
                barrier.wait();
                flow.consume_at(a.expose_state(), a.expose_pre_login_cookie(), now)
            });
            let wrong = scope.spawn(|| {
                barrier.wait();
                flow.consume_at(a.expose_state(), b.expose_pre_login_cookie(), now)
            });
            barrier.wait();
            assert!(correct.join().unwrap().is_ok());
            assert!(matches!(
                wrong.join().unwrap(),
                Err(ConsumeLoginError::Rejected)
            ));
        });
        assert!(
            flow.consume_at(b.expose_state(), b.expose_pre_login_cookie(), now)
                .is_ok()
        );
    }
}

#[test]
fn expired_consume_removes_even_with_wrong_binding_and_frees_capacity() {
    let flow = flow(2);
    let now = Instant::now();
    let a = flow.begin_at("/admin/", now).unwrap();
    let b = flow
        .begin_at("/admin/", now + Duration::from_secs(1))
        .unwrap();
    assert!(matches!(
        flow.consume_at(
            a.expose_state(),
            b.expose_pre_login_cookie(),
            now + Duration::from_secs(60)
        ),
        Err(ConsumeLoginError::Rejected)
    ));
    assert!(
        flow.begin_at("/admin/", now + Duration::from_secs(1))
            .is_ok()
    );
    assert!(
        flow.consume_at(a.expose_state(), a.expose_pre_login_cookie(), now)
            .is_err()
    );
    assert!(
        flow.consume_at(
            b.expose_state(),
            b.expose_pre_login_cookie(),
            now + Duration::from_secs(1)
        )
        .is_ok()
    );
}

#[test]
fn debug_and_errors_are_static_and_source_free() {
    use ontoforge_auth::pending_login::PendingLoginConfigError;
    use std::error::Error;
    let flow = flow(1);
    let now = Instant::now();
    let attempt = flow.begin_at("/admin/", now).unwrap();
    let consumed = flow
        .consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now,
        )
        .unwrap();
    assert!(format!("{flow:?}") == "PendingLoginFlow([redacted])");
    assert!(format!("{attempt:?}") == "LoginAttempt([redacted])");
    assert!(format!("{consumed:?}") == "ConsumedLogin([redacted])");
    let errors: [(&dyn Error, &str, &str); 6] = [
        (
            &PendingLoginConfigError,
            "PendingLoginConfigError",
            "invalid pending login configuration",
        ),
        (
            &BeginLoginError::InvalidReturn,
            "InvalidReturn",
            "invalid pending login return path",
        ),
        (
            &BeginLoginError::Capacity,
            "Capacity",
            "pending login capacity reached",
        ),
        (
            &BeginLoginError::Unavailable,
            "Unavailable",
            "pending login unavailable",
        ),
        (
            &ConsumeLoginError::Rejected,
            "Rejected",
            "pending login rejected",
        ),
        (
            &ConsumeLoginError::Unavailable,
            "Unavailable",
            "pending login unavailable",
        ),
    ];
    for (error, debug, display) in errors {
        assert!(format!("{error:?}") == debug);
        assert!(error.to_string() == display);
        assert!(error.source().is_none());
    }
}

#[test]
fn checked_time_overflow_fails_without_inserting() {
    let flow = flow(1);
    let now = Instant::now();
    let (mut low, mut high) = (0, u64::MAX);
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if now.checked_add(Duration::from_secs(middle)).is_some() {
            low = middle;
        } else {
            high = middle;
        }
    }
    let far_future = now.checked_add(Duration::from_secs(low)).unwrap();
    assert!(matches!(
        flow.begin_at("/admin/", far_future),
        Err(BeginLoginError::Unavailable)
    ));
    assert!(flow.begin_at("/admin/", now).is_ok());
}

#[test]
fn ttl_is_bounded_without_rounding_or_clamping() {
    for ttl in [
        Duration::ZERO,
        Duration::from_secs(60) - Duration::from_nanos(1),
        Duration::from_mins(30) + Duration::from_nanos(1),
        Duration::MAX,
    ] {
        assert!(PendingLoginFlow::new(ttl, 1, &["/"]).is_err());
    }
    for ttl in [Duration::from_secs(60), Duration::from_mins(30)] {
        assert!(PendingLoginFlow::new(ttl, 1, &["/"]).is_ok());
    }
}

fn invalid_paths() -> Vec<String> {
    [
        "",
        "admin",
        "//evil",
        "/a//b",
        "/a//",
        "/.",
        "/..",
        "/a/./b",
        "/a/../b",
        "/a/.",
        "/a/..",
        "/a?x",
        "/a#x",
        "/%2f",
        "/%2e%2e",
        "/%252f",
        "/a\\b",
        "/a:b",
        "/a@b",
        "/a b",
        "/a\n",
        "/a\0",
        "/é",
        " /a",
        "/a*",
        "https://evil",
    ]
    .into_iter()
    .map(str::to_owned)
    .chain([format!("/{}", "a".repeat(1024))])
    .collect()
}

#[test]
fn configured_returns_are_unique_bounded_and_canonical() {
    let new = |paths: &[&str]| PendingLoginFlow::new(Duration::from_secs(60), 1, paths);
    assert!(new(&[]).is_err());
    assert!(new(&["/", "/"]).is_err());
    for path in invalid_paths() {
        assert!(new(&[&path]).is_err());
    }
    let paths: Vec<_> = (0..65).map(|i| format!("/p{i}")).collect();
    let refs: Vec<_> = paths.iter().map(String::as_str).collect();
    assert!(new(&refs).is_err());
    assert!(new(&refs[..64]).is_ok());
    let longest = format!("/{}", "a".repeat(1023));
    assert!(
        new(&[
            "/",
            "/admin",
            "/admin/",
            "/a-z_0.~",
            "/.well-known",
            &longest
        ])
        .is_ok()
    );
}

#[test]
fn capacity_configuration_is_bounded() {
    for capacity in [0, 4097, usize::MAX] {
        assert!(PendingLoginFlow::new(Duration::from_secs(60), capacity, &["/"]).is_err());
    }
    for capacity in [1, 4096] {
        assert!(PendingLoginFlow::new(Duration::from_secs(60), capacity, &["/"]).is_ok());
    }
}

#[test]
fn ttl_accessor_exposes_exactly_the_configured_policy_value() {
    for ttl in [
        Duration::from_secs(60),
        Duration::from_mins(20),
        Duration::from_mins(30),
    ] {
        let flow = PendingLoginFlow::new(ttl, 1, &["/"]).unwrap();
        assert_eq!(flow.ttl(), ttl, "accessor must return the configured TTL");
    }
}

#[test]
fn ttl_accessor_is_the_same_value_expiry_enforces() {
    // Semantic coupling proof: the accessor's value is the expiry boundary
    // itself. If the accessor ever drifted to a different source than the
    // field `consume_at` enforces, one of these two assertions breaks.
    let flow = PendingLoginFlow::new(Duration::from_mins(20), 1, &["/"]).unwrap();
    let now = Instant::now();
    let attempt = flow.begin_at("/", now).unwrap();
    let ttl = flow.ttl();
    // One nanosecond before accessor-reported expiry: still consumable.
    let just_valid = (now + ttl).checked_sub(Duration::from_nanos(1)).unwrap();
    // At exactly accessor-reported expiry: rejected (expiry is exclusive).
    let expired = now + ttl;
    let state = attempt.expose_state();
    let binding = attempt.expose_pre_login_cookie();
    assert!(
        flow.consume_at(state, binding, just_valid).is_ok(),
        "attempt must be consumable one nanosecond before ttl() expiry"
    );
    // A second attempt proves the exclusive boundary at exactly ttl().
    let attempt2 = flow.begin_at("/", now).unwrap();
    assert!(
        matches!(
            flow.consume_at(
                attempt2.expose_state(),
                attempt2.expose_pre_login_cookie(),
                expired
            ),
            Err(ConsumeLoginError::Rejected)
        ),
        "attempt must expire at exactly ttl()"
    );
}
