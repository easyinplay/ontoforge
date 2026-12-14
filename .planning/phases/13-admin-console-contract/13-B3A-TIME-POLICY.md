# B3a: Shared temporal eligibility policy

Status: implemented + lead-reviewed (r2). Public test home: `tests/session_time.rs` + `tests/session_time_invariants.rs`; final evidence `B3a-FINAL.log`. Parent A5/B3 remain pending — crypto/storage/login not implemented.

## Scope

Pure, deterministic temporal eligibility in `ontoforge-auth`, per ADR 0033.
It is not authentication, current-revocation lookup, permission compilation,
encryption, persistence, idle extension, cookie acceptance or login integration.

The user explicitly confirmed this seam before tests were authored.

## Interface

New public module `ontoforge_auth::session` with:

```rust
pub const MAX_IDENTITY_AGE_SECONDS: i64 = 900;

pub struct SessionTimeline {
    pub issued_at: i64,
    pub verified_at: i64,
    pub created_at: i64,
    pub last_activity_at: i64,
    pub token_expires_at: i64,
    pub absolute_expires_at: i64,
    pub idle_expires_at: i64,
    pub revoked_at: Option<i64>,
}

pub enum SessionTimeError {
    Revoked,
    InvalidTimeline,
    AbsoluteExpired,
    IdleExpired,
    IdentityExpired,
}

pub fn check_session_time(
    timeline: &SessionTimeline,
    now: i64,
) -> Result<(), SessionTimeError>;
```

All times use integral, nonnegative UTC Unix seconds. No clock reads, I/O, serde,
new dependencies, normalization, saturation, time skew or implicit renewal.
Malformed/fractional/out-of-range source timestamps must be rejected by future
DTO/login adapters; this typed seam receives `i64`.

## Invariants

- Any revocation marker denies first, even if future-dated or malformed.
- Other timestamps and `now` must be nonnegative.
- `issued_at <= verified_at <= created_at <= last_activity_at <= now`.
- `issued_at < token_expires_at`; creation must precede token expiry and
  absolute expiry; `last_activity_at < idle_expires_at <= absolute_expires_at`.
- Both `issued_at + 900` and `verified_at + 900` are independently checked.
  Overflow is `InvalidTimeline`, even if an earlier bound would win.
- Identity deadline is the minimum of those two caps, token expiry and absolute
  expiry. Creation must precede this deadline.
- After structural checks: absolute expiry, then idle expiry, then identity expiry.
  Every deadline rejects at equality. Inconsistent records return `InvalidTimeline`.

Verification-time cap is redundant under valid ordering, but its checked
arithmetic remains explicit. Changing idle expiry, verification time or process
restart must not reset the issued-at cap. Backward time relative to recorded
activity rejects; arbitrary clock rollback is not solved by this pure function.

## Acceptance and evidence

Public integration tests at `tests/session_time.rs` are the behavior source of
truth. Cover valid input, each controlling deadline before/at/after, old issuance
with new verification, every ordering violation, invalid creation, future/negative
values, revocation markers, rollback relative to activity and both overflow paths.
Use literal worked examples, not expected values recomputed from the function.

Mandatory vertical TDD cycles with recorded red/green outputs. Missing-symbol
RED is allowed only on the initial tracer; later RED must be behavioral failures.
Final narrow gate: policy integration tests, existing OIDC regression, fmt and
clippy for the changed test target. Parent A5/B3 and full scenarios remain pending.
