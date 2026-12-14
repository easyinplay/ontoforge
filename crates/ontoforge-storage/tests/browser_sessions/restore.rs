//! `restore_and_touch` contract tests: shared scenarios run on SQLite and
//! PostgreSQL through the same `Inspect` adapter (H2, per 13-B3H-02-PLAN).
//! Fixture rows are built externally with the ACCEPTED auth seal helper and
//! literal expected values, never through the production create/parser path.

use super::*;

#[path = "restore_initial_clock.rs"]
mod initial_clock;

/// The externally fixed cookie of every literal fixture (raw 00..=1f hex).
pub(super) const COOKIE_LITERAL: &str =
    "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

/// Independent Python/hashlib fixture digest of `COOKIE_LITERAL`
/// (SHA-256 of `b"ontoforge.browser-session-id.v1\0"` || raw 00..=1f).
pub(super) const DIGEST_LITERAL: &str =
    "914d183126ca3511538c71952735fd36e4abef409f1fcc272907d1e2dfbc450a";

pub(super) fn hex32(s: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap();
    }
    out
}

/// The literal gen7/rev9 fixture row: sealed envelope under an independently
/// specified `SnapshotContext`, times/metadata as the frozen H1 values.
pub(super) fn sealed_fixture() -> FixtureRow {
    let keys = ring();
    let ev = evidence(1000, 1000);
    let pid = PrincipalId::new("iss_test", "sub_test");
    let digest = hex32(DIGEST_LITERAL);
    let ctx = ontoforge_auth::session_crypto::SnapshotContext::new(
        EPOCH, &digest, &pid, 7, 1000, 87_400, &FP,
    )
    .unwrap();
    let envelope =
        ontoforge_auth::session_snapshot::seal_identity_snapshot(&keys, &ctx, &ev).unwrap();
    FixtureRow {
        session_id_hash: hex32(DIGEST_LITERAL).to_vec(),
        principal_id: b"iss_test|sub_test".to_vec(),
        generation: [0, 0, 0, 0, 0, 0, 0, 7],
        revision: [0, 0, 0, 0, 0, 0, 0, 9],
        created_at: 1000,
        absolute_expires_at: 87_400,
        last_activity_at: 1000,
        idle_expires_at: 1300,
        identity_expires_at: 1800,
        revoked_at: None,
        snapshot: envelope.as_bytes().to_vec(),
    }
}

/// Restoring the known literal cookie returns the sealed evidence verbatim
/// and changes nothing: a no-op at the same instant advances no counter.
pub(super) async fn sc_restore_literal_noop(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let ev = view.restore_and_touch(COOKIE_LITERAL).await.unwrap();

    let p = ev.principal();
    assert_eq!(p.issuer, "iss_test");
    assert_eq!(p.subject, "sub_test");
    assert!(p.groups.contains("grp_ALPHA_canary_9f1"));
    assert_eq!(ev.times().issued_at, 900);
    assert_eq!(ev.times().verified_at, 1000);
    assert_eq!(ev.times().token_expires_at, 5000);
    assert_eq!(ev.policy_fingerprint(), &FP);

    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.session_id_hash, hex32(DIGEST_LITERAL).to_vec());
    assert_eq!(row.generation, vec![0, 0, 0, 0, 0, 0, 0, 7]);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
    assert_eq!(row.last_activity_at, 1000);
    assert_eq!(row.idle_expires_at, 1300);
}

// ---------------------------------------------------------------------------
// SQLite wrappers.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn restore_literal_cookie_noop_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_restore_literal_noop(&t.store, &i).await;
}

/// No-op commit followed by a final clock at the idle boundary must still
/// deny: the post-commit validation happens before evidence is delivered.
async fn sc_noop_final_clock_boundary(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1000), Ok(1000), Ok(1300)]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidSession);
    let rows = inspect.stored().await;
    assert_eq!(rows[0].last_activity_at, 1000);
    assert_eq!(rows[0].idle_expires_at, 1300);
    assert_eq!(rows[0].revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
}

/// A final-clock failure after a no-op commit is Unavailable with no evidence;
/// the already-committed row is unchanged anyway.
async fn sc_noop_final_clock_error(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1000), Ok(1000), Err(())]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::Unavailable);
    assert_eq!(inspect.stored().await[0].last_activity_at, 1000);
}

/// A post-commit clock reading BEFORE the mutation clock is a regressing
/// sample: deny even though the no-op commit already happened.
async fn sc_noop_final_clock_backwards(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1000), Ok(1000), Ok(900)]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidSession);
}

/// A backwards mutation-phase sample (now2 < now1, both otherwise eligible)
/// denies before any work on the old timeline.
async fn sc_backwards_second_sample(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1001), Ok(1000), Ok(1000)]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidSession);
    assert_eq!(
        inspect.stored().await[0].revision,
        vec![0, 0, 0, 0, 0, 0, 0, 9]
    );
}

#[tokio::test]
async fn restore_noop_final_clock_boundary_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_noop_final_clock_boundary(&t.store, &i).await;
}

#[tokio::test]
async fn restore_noop_final_clock_error_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_noop_final_clock_error(&t.store, &i).await;
}

#[tokio::test]
async fn restore_noop_final_clock_backwards_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_noop_final_clock_backwards(&t.store, &i).await;
}

/// A MUTATING restore commits its touch, then the post-commit clock lands on
/// the resulting idle boundary: `InvalidSession`, and the row keeps the
/// committed touch — an error result never implies rollback.
async fn sc_mutation_commit_then_final_boundary(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1001), Ok(1001), Ok(1301)]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidSession);
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1001, "committed touch stays");
    assert_eq!(row.idle_expires_at, 1301);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 10]);
}

/// A mutating restore commits, then the post-commit clock fails: Unavailable,
/// and the committed touch remains committed.
async fn sc_mutation_commit_then_clock_error(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1001), Ok(1001), Err(())]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::Unavailable);
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1001);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 10]);
}

/// now2 at the OLD idle boundary expires before renewal arithmetic: the row
/// is left exactly as stored.
async fn sc_old_expiry_before_renewal(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1000), Ok(1300)]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidSession);
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1000);
    assert_eq!(row.idle_expires_at, 1300);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
}

/// Installs the review-supplied owned BEFORE UPDATE suppression trigger for
/// this backend.
pub(super) async fn install_update_suppressor(inspect: &Inspect) {
    match inspect {
        Inspect::Sqlite(_) => {
            inspect
                .exec(
                    "CREATE TRIGGER ignore_session_touch BEFORE UPDATE ON \
                     of_browser_session BEGIN SELECT RAISE(IGNORE); END;",
                )
                .await;
        }
        #[cfg(feature = "embedded-pg")]
        Inspect::Pg(_) => {
            inspect
                .exec(
                    "CREATE FUNCTION ignore_session_touch() RETURNS TRIGGER LANGUAGE \
                     plpgsql AS $$ BEGIN RETURN NULL; END; $$;",
                )
                .await;
            inspect
                .exec(
                    "CREATE TRIGGER ignore_session_touch BEFORE UPDATE ON \
                     of_browser_session FOR EACH ROW EXECUTE FUNCTION \
                     ignore_session_touch();",
                )
                .await;
        }
    }
}

/// A suppressed touch UPDATE affects zero rows: bounded Conflict, no evidence,
/// no mutation — never a stale success.
async fn sc_update_suppressed_is_conflict(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    install_update_suppressor(inspect).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::Conflict);
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1000);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
}

/// A full `u64::MAX` generation sealed under its matching context still
/// restores and no-ops.
async fn sc_max_generation_noop_succeeds(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let ev = evidence(1000, 1000);
    let digest = hex32(DIGEST_LITERAL);
    let pid = PrincipalId::new("iss_test", "sub_test");
    let ctx = ontoforge_auth::session_crypto::SnapshotContext::new(
        EPOCH,
        &digest,
        &pid,
        u64::MAX,
        1000,
        87_400,
        &FP,
    )
    .unwrap();
    let envelope =
        ontoforge_auth::session_snapshot::seal_identity_snapshot(&keys, &ctx, &ev).unwrap();
    let mut fixture = sealed_fixture();
    fixture.generation = [0xFF; 8];
    fixture.snapshot = envelope.as_bytes().to_vec();
    inspect.insert_session(&fixture).await;
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.restore_and_touch(COOKIE_LITERAL).await.unwrap();
    let row = &inspect.stored().await[0];
    assert_eq!(row.generation, vec![0xFF; 8]);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
}

/// now2 + policy idle overflowing i64 is a configuration failure, never a
/// saturating renewal.
async fn sc_idle_addition_overflow_is_invalid_config(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let huge = BrowserSessionPolicy::new(EPOCH, FP, i64::MAX - 7, i64::MAX).unwrap();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &huge, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidConfiguration);
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1000);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
}

// ---------------------------------------------------------------------------
// Typed-rejection error contract: every authenticated-but-invalid stored
// evidence state must surface as `InvalidSession` through the public facade —
// never a distinct `InvalidEvidence`/`InvalidConfiguration` oracle. The
// fixtures seal at the byte level so the AEAD envelope is legitimate while
// the plaintext it carries is context-incompatible or structurally broken.
// ---------------------------------------------------------------------------

/// A legitimately sealed envelope whose plaintext is a well-formed SIED of
/// evidence fingerprinted [9;32] while the row context expects FP [3;32]:
/// typed restore reports context mismatch and the facade must collapse it to
/// `InvalidSession`.
async fn sc_typed_context_mismatch_is_invalid_session(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let ev_normal = evidence(1000, 1000);
    let p = ev_normal.principal().clone();
    let timeline = SessionTimeline {
        issued_at: 900,
        verified_at: 1000,
        created_at: 1000,
        last_activity_at: 1000,
        token_expires_at: 5000,
        absolute_expires_at: 87_400,
        idle_expires_at: 1300,
        revoked_at: None,
    };
    let ev_fp9 = SessionIdentityEvidence::capture(p, &timeline, [9u8; 32], 1000).unwrap();
    let plaintext = ontoforge_auth::session_codec::encode_identity_evidence(&ev_fp9).unwrap();
    let digest = hex32(DIGEST_LITERAL);
    let pid = PrincipalId::new("iss_test", "sub_test");
    let ctx = ontoforge_auth::session_crypto::SnapshotContext::new(
        EPOCH, &digest, &pid, 7, 1000, 87_400, &FP,
    )
    .unwrap();
    let envelope = ontoforge_auth::session_crypto::seal_snapshot(&keys, &ctx, &plaintext).unwrap();
    let mut fixture = sealed_fixture();
    fixture.snapshot = envelope.as_bytes().to_vec();
    inspect.insert_session(&fixture).await;
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidSession);
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1000);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
}

/// A legitimately sealed envelope whose first plaintext byte breaks the SIED
/// magic: typed restore reports invalid evidence and the facade must collapse
/// it to `InvalidSession`.
async fn sc_typed_invalid_evidence_is_invalid_session(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let ev_normal = evidence(1000, 1000);
    let mut plaintext =
        ontoforge_auth::session_codec::encode_identity_evidence(&ev_normal).unwrap();
    plaintext.expose_secret_mut()[0] = 0;
    let digest = hex32(DIGEST_LITERAL);
    let pid = PrincipalId::new("iss_test", "sub_test");
    let ctx = ontoforge_auth::session_crypto::SnapshotContext::new(
        EPOCH, &digest, &pid, 7, 1000, 87_400, &FP,
    )
    .unwrap();
    let envelope = ontoforge_auth::session_crypto::seal_snapshot(&keys, &ctx, &plaintext).unwrap();
    let mut fixture = sealed_fixture();
    fixture.snapshot = envelope.as_bytes().to_vec();
    inspect.insert_session(&fixture).await;
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidSession);
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1000);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
}

#[tokio::test]
async fn restore_typed_context_mismatch_is_invalid_session_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_typed_context_mismatch_is_invalid_session(&t.store, &i).await;
}

#[tokio::test]
async fn restore_typed_invalid_evidence_is_invalid_session_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_typed_invalid_evidence_is_invalid_session(&t.store, &i).await;
}

/// Evidence whose token expiry (1250) is the earliest derived deadline:
/// create writes identity=1250 and clamps idle to 1250, restore at 1001 never
/// extends either past it.
async fn sc_token_deadline_wins(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    let ev = {
        let p = evidence(1000, 1000).principal().clone();
        let timeline = SessionTimeline {
            issued_at: 900,
            verified_at: 1000,
            created_at: 1000,
            last_activity_at: 1000,
            token_expires_at: 1250,
            absolute_expires_at: 87_400,
            idle_expires_at: 1300,
            revoked_at: None,
        };
        SessionIdentityEvidence::capture(p, &timeline, FP, 1000).unwrap()
    };
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let issued = view.create(&ev).await.unwrap();
    let row = &inspect.stored().await[0];
    assert_eq!(row.absolute_expires_at, 87_400);
    assert_eq!(row.identity_expires_at, 1250);
    assert_eq!(row.idle_expires_at, 1250);
    let clock2 = Fixed(1001);
    let view2 = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock2);
    view2
        .restore_and_touch(issued.expose_cookie_value())
        .await
        .unwrap();
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1001);
    assert_eq!(row.idle_expires_at, 1250, "idle never crosses token");
    assert_eq!(row.identity_expires_at, 1250);
}

/// Policy absolute (150s) is the earliest bound: create clamps absolute,
/// derived identity and idle to 1150/1150/1100; restore touches only inside
/// those bounds.
async fn sc_absolute_deadline_wins(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let tight = BrowserSessionPolicy::new(EPOCH, FP, 100, 150).unwrap();
    let clock = Fixed(1000);
    let ev = {
        let p = evidence(1000, 1000).principal().clone();
        let timeline = SessionTimeline {
            issued_at: 900,
            verified_at: 1000,
            created_at: 1000,
            last_activity_at: 1000,
            token_expires_at: 5000,
            absolute_expires_at: 87_400,
            idle_expires_at: 1300,
            revoked_at: None,
        };
        SessionIdentityEvidence::capture(p, &timeline, FP, 1000).unwrap()
    };
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &tight, &clock);
    let issued = view.create(&ev).await.unwrap();
    let row = &inspect.stored().await[0];
    assert_eq!(row.absolute_expires_at, 1150);
    assert_eq!(row.identity_expires_at, 1150);
    assert_eq!(row.idle_expires_at, 1100);
    let clock2 = Fixed(1051);
    let view2 = BrowserSessionEvidenceStore::new(edit, &keys, &tight, &clock2);
    view2
        .restore_and_touch(issued.expose_cookie_value())
        .await
        .unwrap();
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1051);
    assert_eq!(row.idle_expires_at, 1150);
    assert_eq!(row.identity_expires_at, 1150);
    assert_eq!(row.absolute_expires_at, 1150);
}

#[tokio::test]
async fn restore_token_deadline_wins_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_token_deadline_wins(&t.store, &i).await;
}

#[tokio::test]
async fn restore_absolute_deadline_wins_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_absolute_deadline_wins(&t.store, &i).await;
}

#[tokio::test]
async fn restore_backwards_second_sample_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_backwards_second_sample(&t.store, &i).await;
}

#[tokio::test]
async fn restore_mutation_commit_then_final_boundary_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_mutation_commit_then_final_boundary(&t.store, &i).await;
}

#[tokio::test]
async fn restore_mutation_commit_then_clock_error_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_mutation_commit_then_clock_error(&t.store, &i).await;
}

#[tokio::test]
async fn restore_old_expiry_before_renewal_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_old_expiry_before_renewal(&t.store, &i).await;
}

#[tokio::test]
async fn restore_update_suppressed_is_conflict_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_update_suppressed_is_conflict(&t.store, &i).await;
}

#[tokio::test]
async fn restore_max_generation_noop_succeeds_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_max_generation_noop_succeeds(&t.store, &i).await;
}

#[tokio::test]
async fn restore_idle_addition_overflow_is_invalid_config_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_idle_addition_overflow_is_invalid_config(&t.store, &i).await;
}

/// A restore at a later instant touches activity/idle and advances exactly the
/// revision counter; generation, envelope and original times are untouched.
pub(super) async fn sc_touch_advances_activity_idle_revision(edit: &EditStore, inspect: &Inspect) {
    let fixture = sealed_fixture();
    let envelope = fixture.snapshot.clone();
    inspect.insert_session(&fixture).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.restore_and_touch(COOKIE_LITERAL).await.unwrap();

    let rows = inspect.stored().await;
    let row = &rows[0];
    assert_eq!(row.last_activity_at, 1001);
    assert_eq!(row.idle_expires_at, 1301);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 10]);
    assert_eq!(row.generation, vec![0, 0, 0, 0, 0, 0, 0, 7]);
    assert_eq!(row.created_at, 1000);
    assert_eq!(row.absolute_expires_at, 87_400);
    assert_eq!(row.identity_expires_at, 1800);
    assert!(row.snapshot == envelope, "touch never reseals evidence");
}

/// A chain of touches raises idle only up to the immutable identity deadline:
/// min(now+idle, absolute, identity) clamps at 1800, never beyond.
async fn sc_touch_chain_clamps_at_identity(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    for (now, expect_idle) in [(1001, 1301), (1299, 1599), (1598, 1800)] {
        let clock = Fixed(now);
        let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap();
        assert_eq!(
            inspect.stored().await[0].idle_expires_at,
            expect_idle,
            "idle must advance monotonically and clamp at identity"
        );
    }
    // At the identity deadline itself the old timeline is no longer eligible.
    let clock = Fixed(1800);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidSession);
}

#[tokio::test]
async fn restore_touch_advances_activity_idle_revision_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_touch_advances_activity_idle_revision(&t.store, &i).await;
}

#[tokio::test]
async fn restore_touch_chain_clamps_at_identity_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_touch_chain_clamps_at_identity(&t.store, &i).await;
}

/// The OLD idle deadline denies before renewal even though now+idle would be
/// later: restoration never revives an elapsed session.
async fn sc_old_idle_reached_rejects(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1300);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidSession);
    let row = &inspect.stored().await[0];
    assert_eq!(row.last_activity_at, 1000);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
}

/// A full `u64::MAX` revision still restores and no-ops; only a required
/// advance is exhausted.
async fn sc_max_revision_noop_succeeds(edit: &EditStore, inspect: &Inspect) {
    let mut fixture = sealed_fixture();
    fixture.revision = [0xFF; 8];
    // Re-seal is unnecessary: revision is not part of the envelope context.
    inspect.insert_session(&fixture).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.restore_and_touch(COOKIE_LITERAL).await.unwrap();
    assert_eq!(inspect.stored().await[0].revision, vec![0xFF; 8]);
}

/// At `u64::MAX` a required advance is a bounded Conflict, never a wrap.
async fn sc_max_revision_advance_is_conflict(edit: &EditStore, inspect: &Inspect) {
    let mut fixture = sealed_fixture();
    fixture.revision = [0xFF; 8];
    inspect.insert_session(&fixture).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1001);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(err, SessionStoreError::Conflict);
    let row = &inspect.stored().await[0];
    assert_eq!(row.revision, vec![0xFF; 8]);
    assert_eq!(row.last_activity_at, 1000);
}

/// Boundary counter widths survive verbatim: generation 0 and the signed
/// boundary 2^63 restore without reinterpretation.
async fn sc_counter_width_boundaries(edit: &EditStore, inspect: &Inspect) {
    let mut fixture = sealed_fixture();
    fixture.generation = [0; 8];
    fixture.revision = [0x80, 0, 0, 0, 0, 0, 0, 0];
    // generation is AAD-bound: reseal under generation 0.
    let keys = ring();
    let ev = evidence(1000, 1000);
    let digest = hex32(DIGEST_LITERAL);
    let pid = PrincipalId::new("iss_test", "sub_test");
    let ctx = ontoforge_auth::session_crypto::SnapshotContext::new(
        EPOCH, &digest, &pid, 0, 1000, 87_400, &FP,
    )
    .unwrap();
    fixture.snapshot = ontoforge_auth::session_snapshot::seal_identity_snapshot(&keys, &ctx, &ev)
        .unwrap()
        .as_bytes()
        .to_vec();
    inspect.insert_session(&fixture).await;
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    view.restore_and_touch(COOKIE_LITERAL).await.unwrap();
    let row = &inspect.stored().await[0];
    assert_eq!(row.generation, vec![0; 8]);
    assert_eq!(row.revision, vec![0x80, 0, 0, 0, 0, 0, 0, 0]);
}

#[tokio::test]
async fn restore_old_idle_reached_rejects_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_old_idle_reached_rejects(&t.store, &i).await;
}

#[tokio::test]
async fn restore_max_revision_noop_succeeds_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_max_revision_noop_succeeds(&t.store, &i).await;
}

#[tokio::test]
async fn restore_max_revision_advance_is_conflict_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_max_revision_advance_is_conflict(&t.store, &i).await;
}

#[tokio::test]
async fn restore_counter_width_boundaries_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_counter_width_boundaries(&t.store, &i).await;
}

// ---------------------------------------------------------------------------
// Rejection matrix: strict cookie form, unknown/replay digests, context and
// keyring failures — all fail closed as static variants.
// ---------------------------------------------------------------------------

/// Malformed cookies fail before any row lookup; a well-formed digest hex
/// replayed as a cookie is simply an unknown session.
pub(super) async fn sc_cookie_form_and_replay(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    for bad in [
        "",
        "00",
        &"0".repeat(63),
        &"0".repeat(65),
        &COOKIE_LITERAL.to_uppercase(),
        "  000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        "zz0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
        "0x0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
    ] {
        assert_eq!(
            view.restore_and_touch(bad).await.unwrap_err(),
            SessionStoreError::InvalidSession,
            "malformed cookie must reject"
        );
    }
    // The stored digest itself is a valid hex64 string but names no session.
    assert_eq!(
        view.restore_and_touch(DIGEST_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession,
        "digest-as-cookie replay must reject"
    );
    // A well-formed but unknown cookie likewise names no session.
    let unknown = "ff".repeat(32);
    assert_eq!(
        view.restore_and_touch(&unknown).await.unwrap_err(),
        SessionStoreError::InvalidSession
    );
    assert_eq!(inspect.stored().await.len(), 1);
}

/// Rotated policy epoch or fingerprint makes old sessions indistinguishable
/// from invalid ones; no context-mismatch oracle leaks.
async fn sc_epoch_and_fingerprint_rotation(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let keys = ring();
    let clock = Fixed(1000);
    let epoch_new = BrowserSessionPolicy::new("epoch_two", FP, 300, 86_400).unwrap();
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &epoch_new, &clock);
    assert_eq!(
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession,
        "epoch rotation must reject"
    );
    let fp_new = BrowserSessionPolicy::new(EPOCH, [9u8; 32], 300, 86_400).unwrap();
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &fp_new, &clock);
    assert_eq!(
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession,
        "fingerprint rotation must fail closed"
    );
}

/// A wrong or absent sealing key id cannot open the envelope; a retained
/// decrypt key WITHOUT an active key still restores.
async fn sc_keyring_cases(edit: &EditStore, inspect: &Inspect) {
    inspect.insert_session(&sealed_fixture()).await;
    let pol = policy();
    let clock = Fixed(1000);
    // Same key id, wrong bytes: AEAD open rejects.
    let wrong = SnapshotKeyRing::new(
        Some(SnapshotKeyId::parse("b3h-test-key").unwrap()),
        vec![SnapshotKey::new(
            SnapshotKeyId::parse("b3h-test-key").unwrap(),
            SecretBox::new(Box::new([0x77; 32])),
        )],
    )
    .unwrap();
    let view = BrowserSessionEvidenceStore::new(edit, &wrong, &pol, &clock);
    assert_eq!(
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession
    );
    // A different key id entirely: the envelope's embedded id finds no key.
    let alien = SnapshotKeyRing::new(
        Some(SnapshotKeyId::parse("alien-key").unwrap()),
        vec![SnapshotKey::new(
            SnapshotKeyId::parse("alien-key").unwrap(),
            SecretBox::new(Box::new([KEY_BYTE; 32])),
        )],
    )
    .unwrap();
    let view = BrowserSessionEvidenceStore::new(edit, &alien, &pol, &clock);
    assert_eq!(
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession
    );
    // The retained key decrypts even when no key is marked active.
    let retained = ring_without_active();
    let view = BrowserSessionEvidenceStore::new(edit, &retained, &pol, &clock);
    let ev = view.restore_and_touch(COOKIE_LITERAL).await.unwrap();
    assert_eq!(ev.principal().issuer, "iss_test");
}

/// Envelope tampering and a cached identity deadline that disagrees with the
/// re-derived one both fail closed as `InvalidSession`.
async fn sc_envelope_tamper_and_deadline_mismatch(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    // Corrupt one byte deep inside the envelope: the context must reject it.
    let mut bad = sealed_fixture();
    let n = bad.snapshot.len();
    bad.snapshot[n - 5] ^= 0x01;
    inspect.insert_session(&bad).await;
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession,
        "tampered envelope must reject"
    );
    // Cached deadline shorter than derived (1799 != 1800).
    let mut short = sealed_fixture();
    short.identity_expires_at = 1799;
    inspect.exec("DELETE FROM of_browser_session").await;
    inspect.insert_session(&short).await;
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(
        err,
        SessionStoreError::InvalidSession,
        "short cached deadline"
    );
    // Cached deadline longer than derived (1801 != 1800).
    let mut long = sealed_fixture();
    long.identity_expires_at = 1801;
    inspect.exec("DELETE FROM of_browser_session").await;
    inspect.insert_session(&long).await;
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(
        err,
        SessionStoreError::InvalidSession,
        "long cached deadline"
    );
}

/// A revocation marker denies before any envelope work.
async fn sc_revoked_row_rejects(edit: &EditStore, inspect: &Inspect) {
    let mut fixture = sealed_fixture();
    fixture.revoked_at = Some(1200);
    // revoked snapshot projection is suppressed; the stored bytes stay.
    inspect.insert_session(&fixture).await;
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    assert_eq!(
        view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err(),
        SessionStoreError::InvalidSession
    );
}

/// Maximum-bound identities (issuer 4096 + `|` + subject 4096 = 8193 bytes
/// with NUL/pipe/Unicode) restore byte-faithfully on both adapters.
async fn sc_max_bound_identity(edit: &EditStore, inspect: &Inspect) {
    let issuer = "ü".repeat(2048); // 4096 bytes
    let subject = format!("sub\u{0}|{}", "x".repeat(4091)); // 4096 bytes
    let keys = ring();
    let ev = {
        let mut groups = BTreeSet::new();
        groups.insert("grüp\u{0}nix".to_owned());
        let mut attrs = Attrs::new();
        attrs
            .insert(
                "tag",
                AttrValue::Scalar(Scalar::String("väl\u{0}ue".to_owned())),
            )
            .unwrap();
        let p = Principal {
            id: PrincipalId::new(&issuer, &subject),
            issuer: issuer.clone(),
            subject: subject.clone(),
            groups,
            attrs,
        };
        let timeline = SessionTimeline {
            issued_at: 900,
            verified_at: 1000,
            created_at: 1000,
            last_activity_at: 1000,
            token_expires_at: 5000,
            absolute_expires_at: 87_400,
            idle_expires_at: 1300,
            revoked_at: None,
        };
        SessionIdentityEvidence::capture(p, &timeline, FP, 1000).unwrap()
    };
    let digest = hex32(DIGEST_LITERAL);
    let pid = PrincipalId::new(&issuer, &subject);
    let ctx = ontoforge_auth::session_crypto::SnapshotContext::new(
        EPOCH, &digest, &pid, 7, 1000, 87_400, &FP,
    )
    .unwrap();
    let envelope =
        ontoforge_auth::session_snapshot::seal_identity_snapshot(&keys, &ctx, &ev).unwrap();
    let fixture = FixtureRow {
        session_id_hash: digest.to_vec(),
        principal_id: format!("{issuer}|{subject}").into_bytes(),
        generation: [0, 0, 0, 0, 0, 0, 0, 7],
        revision: [0, 0, 0, 0, 0, 0, 0, 9],
        created_at: 1000,
        absolute_expires_at: 87_400,
        last_activity_at: 1000,
        idle_expires_at: 1300,
        identity_expires_at: 1800,
        revoked_at: None,
        snapshot: envelope.as_bytes().to_vec(),
    };
    assert_eq!(fixture.principal_id.len(), 8193);
    inspect.insert_session(&fixture).await;
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let restored = view.restore_and_touch(COOKIE_LITERAL).await.unwrap();
    let p = restored.principal();
    assert_eq!(p.issuer, issuer);
    assert_eq!(p.subject, subject);
    assert!(p.groups.contains("grüp\u{0}nix"));
    let row = &inspect.stored().await[0];
    assert_eq!(row.principal_id, fixture.principal_id);
}

#[tokio::test]
async fn restore_cookie_form_and_replay_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_cookie_form_and_replay(&t.store, &i).await;
}

#[tokio::test]
async fn restore_epoch_and_fingerprint_rotation_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_epoch_and_fingerprint_rotation(&t.store, &i).await;
}

#[tokio::test]
async fn restore_keyring_cases_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_keyring_cases(&t.store, &i).await;
}

#[tokio::test]
async fn restore_envelope_tamper_and_deadline_mismatch_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_envelope_tamper_and_deadline_mismatch(&t.store, &i).await;
}

#[tokio::test]
async fn restore_revoked_row_rejects_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_revoked_row_rejects(&t.store, &i).await;
}

#[tokio::test]
async fn restore_max_bound_identity_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_max_bound_identity(&t.store, &i).await;
}

// ---------------------------------------------------------------------------
// Corrupt-row fixtures: a FRESH owned store/schema per case. The original
// table is renamed and KEPT, a CTAS copy is created BEFORE the first restore,
// a valid no-op proves the copy loads, then ONE field is corrupted through a
// bound update. Field names are a fixed enum; values are bound parameters.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum CorruptField {
    PrincipalId,
    Generation,
    Revision,
    Snapshot,
    CreatedAt,
    Idle,
    LastActivity,
}

impl CorruptField {
    fn column(self) -> &'static str {
        match self {
            Self::PrincipalId => "principal_id",
            Self::Generation => "generation",
            Self::Revision => "revision",
            Self::Snapshot => "snapshot",
            Self::CreatedAt => "created_at",
            Self::Idle => "idle_expires_at",
            Self::LastActivity => "last_activity_at",
        }
    }
}

/// One corruption case on the store/adapter it is given: rename the original
/// (kept, never dropped into a prepared-statement ambiguity), CTAS exact copy,
/// valid no-op restore, bound one-field corruption, then closed rejection and
/// an untouched revision counter.
async fn sc_corrupt_row_rejects(
    edit: &EditStore,
    inspect: &Inspect,
    field: CorruptField,
    value: BindVal,
) {
    inspect.insert_session(&sealed_fixture()).await;
    inspect
        .exec("ALTER TABLE of_browser_session RENAME TO of_browser_session_src")
        .await;
    inspect
        .exec("CREATE TABLE of_browser_session AS SELECT * FROM of_browser_session_src")
        .await;
    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1000), Ok(1000), Ok(1000), Ok(1001), Ok(1001), Ok(1001)]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    // No DDL after this point: the copied table must restore cleanly first.
    view.restore_and_touch(COOKIE_LITERAL)
        .await
        .expect("valid CTAS copy restores");
    let sql = format!("UPDATE of_browser_session SET {} = $1", field.column());
    inspect.exec_val(&sql, &value).await;
    let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
    assert_eq!(
        err,
        SessionStoreError::InvalidSession,
        "corrupt {:?} row must reject",
        field.column()
    );
    assert_eq!(
        inspect
            .scalar_i64(if matches!(field, CorruptField::Idle) {
                "SELECT last_activity_at FROM of_browser_session"
            } else {
                "SELECT idle_expires_at FROM of_browser_session"
            })
            .await,
        if matches!(field, CorruptField::Idle) {
            1000
        } else {
            1300
        },
        "rejected restore never touches the row"
    );
}

/// Cases shared by both adapters.
fn corrupt_common() -> [(CorruptField, BindVal); 8] {
    [
        (CorruptField::PrincipalId, BindVal::Blob(vec![0u8; 8194])),
        (
            CorruptField::PrincipalId,
            BindVal::Blob(vec![0xFF, 0x80, 0x80]),
        ),
        (CorruptField::Generation, BindVal::Blob(vec![0u8; 7])),
        (CorruptField::Revision, BindVal::Blob(vec![0u8; 9])),
        (CorruptField::Snapshot, BindVal::Blob(vec![0u8; 262_255])),
        (CorruptField::Snapshot, BindVal::Blob(Vec::new())),
        (CorruptField::CreatedAt, BindVal::Int(-1)),
        (CorruptField::Idle, BindVal::Int(500)),
    ]
}

#[tokio::test]
async fn restore_corrupt_rows_reject_sqlite() {
    for (field, value) in corrupt_common() {
        let t = support::sqlite_store().await;
        let inspect = Inspect::Sqlite(t.side_pool().await);
        sc_corrupt_row_rejects(&t.store, &inspect, field, value).await;
    }
    // SQLite additionally accepts wrong affinities a strict engine cannot
    // even express.
    for (field, value) in [
        (
            CorruptField::PrincipalId,
            BindVal::Text("iss|sub".to_owned()),
        ),
        (
            CorruptField::Generation,
            BindVal::Text("notablob".to_owned()),
        ),
        (CorruptField::Snapshot, BindVal::Text("notablob".to_owned())),
        (
            CorruptField::LastActivity,
            BindVal::Text("nonnumeric-large".to_owned()),
        ),
    ] {
        let t = support::sqlite_store().await;
        let inspect = Inspect::Sqlite(t.side_pool().await);
        sc_corrupt_row_rejects(&t.store, &inspect, field, value).await;
    }
}

// ---------------------------------------------------------------------------
// Durability across store/process boundaries.
// ---------------------------------------------------------------------------

/// A brand-new process opens the same SQLite file and restores the session
/// created by the PUBLIC `create` path. The parent holds `IssuedBrowserSession`
/// and pipes its exposed ASCII-64 cookie to the child's stdin; the child reads
/// exactly 64 bytes into a secret container, borrows it as UTF-8 and restores.
/// No raw32, plain `String`, argv/env/file credential, or output forwarding.
#[tokio::test]
async fn restore_fresh_process_sqlite() {
    use std::io::{Read, Write};
    if let Ok(db) = std::env::var("B3H_CHILD_DB") {
        // Child entry: exactly 64 cookie bytes on stdin, secret container only.
        let mut cookie = SecretBox::new(Box::new([0u8; 64]));
        std::io::stdin()
            .read_exact(cookie.expose_secret_mut())
            .expect("cookie stdin");
        let cookie_str = std::str::from_utf8(cookie.expose_secret()).expect("ascii64");
        let store = EditStore::open(ontoforge_storage::store::StoreSettings {
            backend: ontoforge_storage::store::BackendSettings::Sqlite {
                path: camino::Utf8PathBuf::from(db),
            },
            lock_timeout: std::time::Duration::from_secs(5),
            probe_timeout: std::time::Duration::from_secs(5),
            trino_catalog: None,
        })
        .await
        .expect("child store");
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1000);
        let view = BrowserSessionEvidenceStore::new(&store, &keys, &pol, &clock);
        let ev = view
            .restore_and_touch(cookie_str)
            .await
            .expect("child restore");
        assert_eq!(ev.principal().subject, "sub_test");
        println!("CHILD-RESTORED");
        return;
    }
    let t = support::sqlite_store().await;
    // Real public create issues a random cookie; the ASCII-64 form is the only
    // material that crosses to the child.
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(&t.store, &keys, &pol, &clock);
    let issued = view.create(&evidence(1000, 1000)).await.unwrap();
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "restore::restore_fresh_process_sqlite",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("B3H_CHILD_DB", t.path.as_str())
        .env_remove("ONTOFORGE_PG_URL")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn child");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(issued.expose_cookie_value().as_bytes())
        .expect("pipe cookie");
    drop(issued);
    // Bounded wait on our OWN child; a blocking wait is never wrapped in an
    // async timeout that could not preempt it.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().expect("poll child") {
            break Some(status);
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        tokio::task::yield_now().await;
    };
    let status = status.expect("child did not finish in time");
    assert!(status.success(), "child failed");
    // Captured output is inspected locally, never forwarded.
    let mut out = String::new();
    child.stdout.take().unwrap().read_to_string(&mut out).ok();
    assert!(out.contains("CHILD-RESTORED"), "child marker missing");
}

#[cfg(feature = "embedded-pg")]
pub(crate) mod pg {
    use super::*;

    /// A second `EditStore` on the same schema pair restores the session —
    /// persistence belongs to the database, not the store instance.
    async fn sc_pg_fresh_store_same_schema(url: &str) {
        let (_store, inspect, settings) = crate::pg::pg_store_full(url).await;
        inspect.insert_session(&sealed_fixture()).await;
        let store2 = EditStore::open(settings).await.expect("second pg store");
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1000);
        let view = BrowserSessionEvidenceStore::new(&store2, &keys, &pol, &clock);
        let ev = view.restore_and_touch(COOKIE_LITERAL).await.unwrap();
        assert_eq!(ev.principal().subject, "sub_test");
    }

    /// Every shared restore contract scenario runs against PostgreSQL in a
    /// fresh schema on a single cached embedded server.
    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn restore_typed_context_mismatch_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_typed_context_mismatch_is_invalid_session(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn restore_typed_invalid_evidence_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        let (store, inspect) = crate::pg::pg_store(&url).await;
        sc_typed_invalid_evidence_is_invalid_session(&store, &inspect).await;
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn restore_scenarios_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        for scenario in 0..34 {
            let (store, inspect) = crate::pg::pg_store(&url).await;
            match scenario {
                0 => sc_restore_literal_noop(&store, &inspect).await,
                1 => sc_noop_final_clock_boundary(&store, &inspect).await,
                2 => sc_noop_final_clock_error(&store, &inspect).await,
                3 => sc_noop_final_clock_backwards(&store, &inspect).await,
                4 => sc_backwards_second_sample(&store, &inspect).await,
                5 => sc_touch_advances_activity_idle_revision(&store, &inspect).await,
                6 => sc_touch_chain_clamps_at_identity(&store, &inspect).await,
                7 => sc_old_idle_reached_rejects(&store, &inspect).await,
                8 => sc_max_revision_noop_succeeds(&store, &inspect).await,
                9 => sc_max_revision_advance_is_conflict(&store, &inspect).await,
                10 => sc_counter_width_boundaries(&store, &inspect).await,
                11 => sc_cookie_form_and_replay(&store, &inspect).await,
                12 => sc_epoch_and_fingerprint_rotation(&store, &inspect).await,
                13 => sc_keyring_cases(&store, &inspect).await,
                14 => sc_envelope_tamper_and_deadline_mismatch(&store, &inspect).await,
                15 => sc_revoked_row_rejects(&store, &inspect).await,
                16 => sc_max_bound_identity(&store, &inspect).await,
                17 => sc_pg_fresh_store_same_schema(&url).await,
                18 => sc_mutation_commit_then_final_boundary(&store, &inspect).await,
                19 => sc_mutation_commit_then_clock_error(&store, &inspect).await,
                20 => sc_old_expiry_before_renewal(&store, &inspect).await,
                21 => sc_update_suppressed_is_conflict(&store, &inspect).await,
                22 => sc_max_generation_noop_succeeds(&store, &inspect).await,
                23 => sc_idle_addition_overflow_is_invalid_config(&store, &inspect).await,
                32 => sc_token_deadline_wins(&store, &inspect).await,
                33 => sc_absolute_deadline_wins(&store, &inspect).await,
                _ => {
                    let (field, value) = corrupt_common()
                        .into_iter()
                        .nth(scenario - 24)
                        .expect("corrupt case bound");
                    sc_corrupt_row_rejects(&store, &inspect, field, value).await;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// A controllable clock for the queue/concurrency oracles: reads are counted so
// a blocked future provably performs no validation read.
// ---------------------------------------------------------------------------

#[cfg(feature = "embedded-pg")]
struct GateClock {
    now: std::sync::atomic::AtomicI64,
    reads: std::sync::atomic::AtomicUsize,
}

#[cfg(feature = "embedded-pg")]
impl GateClock {
    fn new(now: i64) -> Self {
        Self {
            now: std::sync::atomic::AtomicI64::new(now),
            reads: std::sync::atomic::AtomicUsize::new(0),
        }
    }
    fn set(&self, now: i64) {
        self.now.store(now, std::sync::atomic::Ordering::SeqCst);
    }
    fn reads(&self) -> usize {
        self.reads.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[cfg(feature = "embedded-pg")]
impl SessionClock for GateClock {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        self.reads.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(self.now.load(std::sync::atomic::Ordering::SeqCst))
    }
}

/// The `pg_stat_activity` probe from the plan: exactly one waiting SELECT on
/// this owned database proves the public restore is blocked on the row lock.
#[cfg(feature = "embedded-pg")]
const WAITING_SELECT_SQL: &str = "SELECT EXISTS (SELECT 1 FROM pg_stat_activity \
     WHERE datname=current_database() AND pid<>pg_backend_pid() \
     AND state='active' AND wait_event_type='Lock' AND query ILIKE 'SELECT%')";

#[cfg(feature = "embedded-pg")]
mod pg_queue {
    use super::*;

    /// Waits until the server reports one lock-blocked SELECT, bounded.
    async fn await_blocked(side: &sqlx::PgPool) {
        let mut conn = side.acquire().await.expect("probe conn");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let blocked: bool = sqlx::query_scalar(WAITING_SELECT_SQL)
                .fetch_one(&mut *conn)
                .await
                .expect("activity probe");
            if blocked {
                return;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "restore never became lock-blocked"
            );
            tokio::task::yield_now().await;
        }
    }

    /// The side transaction locks the fixture row FOR UPDATE. While blocked
    /// the public future performs zero clock reads; after the blocker commits,
    /// the advanced clock makes the old-idle boundary deny the restore.
    async fn sc_pg_held_row_then_idle_reject(url: &str) {
        let (store, inspect) = crate::pg::pg_store(url).await;
        inspect.insert_session(&sealed_fixture()).await;
        let Inspect::Pg(side) = &inspect else {
            panic!("pg adapter")
        };
        let digest = hex32(DIGEST_LITERAL);
        let mut blocker = side.begin().await.expect("blocker tx");
        sqlx::query("SELECT 1 FROM of_browser_session WHERE session_id_hash=$1 FOR UPDATE")
            .bind(digest.to_vec())
            .fetch_one(&mut *blocker)
            .await
            .expect("blocker lock");
        let clock = GateClock::new(1000);
        let keys = ring();
        let pol = policy();
        let view = BrowserSessionEvidenceStore::new(&store, &keys, &pol, &clock);
        let fut = view.restore_and_touch(COOKIE_LITERAL);
        let (result, ()) = tokio::join!(fut, async {
            await_blocked(side).await;
            assert_eq!(
                clock.reads(),
                0,
                "no validation clock read while blocked on the row lock"
            );
            clock.set(1300);
            blocker.commit().await.expect("release blocker");
        });
        assert_eq!(result.unwrap_err(), SessionStoreError::InvalidSession);
        let row = &inspect.stored().await[0];
        assert_eq!(row.last_activity_at, 1000);
        assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
    }

    /// Real RR contention: the blocker commits a touch-like update (rev 10)
    /// while the waiter is blocked; the serialization conflict restarts the
    /// whole attempt, which then touches to last=1002/idle=1302/rev=11.
    async fn sc_pg_blocked_retry_advances_to_rev11(url: &str) {
        let (store, inspect) = crate::pg::pg_store(url).await;
        inspect.insert_session(&sealed_fixture()).await;
        let Inspect::Pg(side) = &inspect else {
            panic!("pg adapter")
        };
        let digest = hex32(DIGEST_LITERAL);
        let mut blocker = side.begin().await.expect("blocker tx");
        sqlx::query("SELECT 1 FROM of_browser_session WHERE session_id_hash=$1 FOR UPDATE")
            .bind(digest.to_vec())
            .fetch_one(&mut *blocker)
            .await
            .expect("blocker lock");
        sqlx::query(
            "UPDATE of_browser_session SET last_activity_at=1001, idle_expires_at=1301, \
             revision=$2 WHERE session_id_hash=$1",
        )
        .bind(digest.to_vec())
        .bind(vec![0u8, 0, 0, 0, 0, 0, 0, 10])
        .execute(&mut *blocker)
        .await
        .expect("blocker update");
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1002);
        let view = BrowserSessionEvidenceStore::new(&store, &keys, &pol, &clock);
        let fut = view.restore_and_touch(COOKIE_LITERAL);
        let (result, ()) = tokio::join!(fut, async {
            await_blocked(side).await;
            blocker.commit().await.expect("release blocker");
        });
        result.expect("retry must deliver evidence");
        let row = &inspect.stored().await[0];
        assert_eq!(row.last_activity_at, 1002);
        assert_eq!(row.idle_expires_at, 1302);
        assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 11]);
        assert_eq!(row.generation, vec![0, 0, 0, 0, 0, 0, 0, 7]);
    }

    /// A row lock held beyond the configured `lock_timeout` on all three
    /// attempts yields the bounded Conflict; the row is untouched.
    async fn sc_pg_lock_timeout_exhaustion(url: &str) {
        let (store, inspect, mut settings) = crate::pg::pg_store_full(url).await;
        inspect.insert_session(&sealed_fixture()).await;
        settings.lock_timeout = std::time::Duration::from_millis(60);
        let store2 = EditStore::open(settings)
            .await
            .expect("short-timeout store");
        let Inspect::Pg(side) = &inspect else {
            panic!("pg adapter")
        };
        let digest = hex32(DIGEST_LITERAL);
        let mut blocker = side.begin().await.expect("blocker tx");
        sqlx::query("SELECT 1 FROM of_browser_session WHERE session_id_hash=$1 FOR UPDATE")
            .bind(digest.to_vec())
            .fetch_one(&mut *blocker)
            .await
            .expect("blocker lock");
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1000);
        let view = BrowserSessionEvidenceStore::new(&store2, &keys, &pol, &clock);
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            view.restore_and_touch(COOKIE_LITERAL),
        )
        .await
        .expect("bounded conflict while blocker remains held");
        blocker.commit().await.expect("release blocker");
        assert_eq!(result.unwrap_err(), SessionStoreError::Conflict);
        let row = &inspect.stored().await[0];
        assert_eq!(row.last_activity_at, 1000);
        assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
        drop(store);
    }

    /// A deferred constraint trigger rejecting at COMMIT is a real deferred
    /// server rejection: Unavailable, no evidence, and the aborted tx leaves
    /// the row unchanged. (Green-on-add: the commit error mapping is
    /// inherited, not a new behaviour.)
    async fn sc_pg_deferred_commit_rejection(url: &str) {
        let (store, inspect) = crate::pg::pg_store(url).await;
        inspect.insert_session(&sealed_fixture()).await;
        inspect
            .exec(
                "CREATE FUNCTION reject_touch_commit() RETURNS TRIGGER LANGUAGE plpgsql AS \
                 $$ BEGIN RAISE EXCEPTION 'fixture commit rejected'; END $$",
            )
            .await;
        inspect
            .exec(
                "CREATE CONSTRAINT TRIGGER reject_touch_commit AFTER UPDATE ON \
                 of_browser_session DEFERRABLE INITIALLY DEFERRED FOR EACH ROW \
                 EXECUTE FUNCTION reject_touch_commit()",
            )
            .await;
        let keys = ring();
        let pol = policy();
        let clock = Fixed(1001);
        let view = BrowserSessionEvidenceStore::new(&store, &keys, &pol, &clock);
        let err = view.restore_and_touch(COOKIE_LITERAL).await.unwrap_err();
        assert_eq!(err, SessionStoreError::Unavailable);
        let row = &inspect.stored().await[0];
        assert_eq!(row.last_activity_at, 1000);
        assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 9]);
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn restore_queue_oracles_pg() {
        let (_pg, url) = crate::pg::start_pg().await;
        sc_pg_held_row_then_idle_reject(&url).await;
        sc_pg_blocked_retry_advances_to_rev11(&url).await;
        sc_pg_lock_timeout_exhaustion(&url).await;
        sc_pg_deferred_commit_rejection(&url).await;
    }
}
