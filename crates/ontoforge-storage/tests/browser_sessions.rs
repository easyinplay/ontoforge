//! Public seam tests of `browser_sessions`: policy/clock types and the durable
//! session lifecycle — creation, restore/touch and digest revocation — on
//! SQLite and embedded PostgreSQL. No login, cookie route or authorization
//! claim is made here.
//!
//! Stateful creation-contract scenarios are shared: each takes an `EditStore`
//! plus a test-only `Inspect` adapter and runs identically on both backends.
//! SQLite wrappers build a fresh store each; the PostgreSQL suite starts one
//! cached embedded server and gives every scenario a fresh schema/store.

#[path = "browser_sessions/decision.rs"]
mod decision;
#[path = "browser_sessions/decision_race/mod.rs"]
mod decision_race;
#[path = "browser_sessions/purge.rs"]
mod purge;
#[path = "browser_sessions/restore.rs"]
mod restore;
#[path = "browser_sessions/revoke.rs"]
mod revoke;
mod support;

use ontoforge_auth::session::SessionTimeline;
use ontoforge_auth::session_identity::SessionIdentityEvidence;
use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
use ontoforge_auth::session_snapshot::{SessionRestoreState, restore_identity_snapshot};
use ontoforge_auth::{Principal, PrincipalId};
use ontoforge_expr::rowpred::{AttrValue, Attrs, Scalar};
use ontoforge_storage::browser_sessions::{
    BrowserSessionEvidenceStore, BrowserSessionPolicy, SessionClock, SessionClockError,
    SessionStoreError, SystemSessionClock,
};
use ontoforge_storage::store::EditStore;
use secrecy::{ExposeSecret, ExposeSecretMut, SecretBox};
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::collections::BTreeSet;
use std::collections::VecDeque;
use std::sync::Mutex;

const EPOCH: &str = "test_epoch";
const FP: [u8; 32] = [3; 32];
const KEY_BYTE: u8 = 0x55;
const DOMAIN: &[u8] = b"ontoforge.browser-session-id.v1\0";
const MAX_ENVELOPE: usize = 262_254;

fn ring() -> SnapshotKeyRing {
    let id = SnapshotKeyId::parse("b3h-test-key").unwrap();
    SnapshotKeyRing::new(
        Some(id.clone()),
        vec![SnapshotKey::new(
            id,
            SecretBox::new(Box::new([KEY_BYTE; 32])),
        )],
    )
    .unwrap()
}

fn ring_without_active() -> SnapshotKeyRing {
    let id = SnapshotKeyId::parse("b3h-test-key").unwrap();
    SnapshotKeyRing::new(
        None,
        vec![SnapshotKey::new(
            id,
            SecretBox::new(Box::new([KEY_BYTE; 32])),
        )],
    )
    .unwrap()
}

fn policy() -> BrowserSessionPolicy {
    BrowserSessionPolicy::new(EPOCH, FP, 300, 86_400).unwrap()
}

struct Fixed(i64);
impl SessionClock for Fixed {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        Ok(self.0)
    }
}

struct Failing;
impl SessionClock for Failing {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        Err(SessionClockError)
    }
}

/// Answers queued results in order; panics when exhausted.
struct Seq(Mutex<VecDeque<Result<i64, ()>>>);
impl Seq {
    fn of(values: &[Result<i64, ()>]) -> Self {
        Self(Mutex::new(values.iter().copied().collect()))
    }
}
impl SessionClock for Seq {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        self.0
            .lock()
            .unwrap()
            .pop_front()
            .expect("clock queue exhausted")
            .map_err(|()| SessionClockError)
    }
}

fn principal(issuer: &str, subject: &str) -> Principal {
    let mut groups = BTreeSet::new();
    groups.insert("grp_ALPHA_canary_9f1".to_owned());
    groups.insert("grp_BETA_canary_2e7".to_owned());
    let mut attrs = Attrs::new();
    attrs
        .insert(
            "dept",
            AttrValue::Scalar(Scalar::String("attr_CANARY_77z".to_owned())),
        )
        .unwrap();
    attrs
        .insert("level", AttrValue::Scalar(Scalar::Int(7)))
        .unwrap();
    Principal {
        id: PrincipalId::new(issuer, subject),
        issuer: issuer.to_owned(),
        subject: subject.to_owned(),
        groups,
        attrs,
    }
}

/// Evidence valid at `capture_now`: iat=900, verified=1000, exp=5000 (lead frozen fixture).
fn evidence(now_created: i64, capture_now: i64) -> SessionIdentityEvidence {
    let timeline = SessionTimeline {
        issued_at: 900,
        verified_at: 1000,
        created_at: now_created,
        last_activity_at: now_created,
        token_expires_at: 5000,
        absolute_expires_at: now_created + 86_400,
        idle_expires_at: now_created + 300,
        revoked_at: None,
    };
    SessionIdentityEvidence::capture(
        principal("iss_test", "sub_test"),
        &timeline,
        FP,
        capture_now,
    )
    .unwrap()
}

/// The raw 32 secret bytes decoded from a 64-char lowercase-hex cookie, held
/// in a secret container rather than a plain buffer.
fn raw_secret(cookie_hex: &str) -> SecretBox<[u8; 32]> {
    let mut raw = SecretBox::new(Box::new([0u8; 32]));
    for (i, b) in raw.expose_secret_mut().iter_mut().enumerate() {
        *b = u8::from_str_radix(&cookie_hex[2 * i..2 * i + 2], 16).unwrap();
    }
    raw
}

fn digest_of(raw: &SecretBox<[u8; 32]>) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(DOMAIN);
    h.update(raw.expose_secret());
    h.finalize().into()
}

// ---------------------------------------------------------------------------
// Test-only persisted-row inspection: one adapter per backend, one row shape.
// ---------------------------------------------------------------------------

/// The persisted representation of one `of_browser_session` row, identical
/// across backends.
#[derive(PartialEq, Eq)]
struct StoredSession {
    session_id_hash: Vec<u8>,
    principal_id: Vec<u8>,
    generation: Vec<u8>,
    revision: Vec<u8>,
    created_at: i64,
    absolute_expires_at: i64,
    last_activity_at: i64,
    idle_expires_at: i64,
    identity_expires_at: i64,
    revoked_at: Option<i64>,
    snapshot: Vec<u8>,
}

/// An externally prepared `of_browser_session` row (independent fixture, not
/// production create output).
struct FixtureRow {
    session_id_hash: Vec<u8>,
    principal_id: Vec<u8>,
    generation: [u8; 8],
    revision: [u8; 8],
    created_at: i64,
    absolute_expires_at: i64,
    last_activity_at: i64,
    idle_expires_at: i64,
    identity_expires_at: i64,
    revoked_at: Option<i64>,
    snapshot: Vec<u8>,
}

/// Test-only row/DDL access behind the same pool each fixture already owns.
enum Inspect {
    Sqlite(sqlx::SqlitePool),
    #[cfg(feature = "embedded-pg")]
    Pg(sqlx::PgPool),
}

impl Inspect {
    async fn stored(&self) -> Vec<StoredSession> {
        const SQL: &str = "SELECT session_id_hash, principal_id, generation, revision, \
             created_at, absolute_expires_at, last_activity_at, idle_expires_at, \
             identity_expires_at, revoked_at, snapshot FROM of_browser_session";
        match self {
            Inspect::Sqlite(p) => sqlx::query(SQL)
                .fetch_all(p)
                .await
                .unwrap()
                .iter()
                .map(|r| StoredSession {
                    session_id_hash: r.get("session_id_hash"),
                    principal_id: r.get("principal_id"),
                    generation: r.get("generation"),
                    revision: r.get("revision"),
                    created_at: r.get("created_at"),
                    absolute_expires_at: r.get("absolute_expires_at"),
                    last_activity_at: r.get("last_activity_at"),
                    idle_expires_at: r.get("idle_expires_at"),
                    identity_expires_at: r.get("identity_expires_at"),
                    revoked_at: r.get("revoked_at"),
                    snapshot: r.get("snapshot"),
                })
                .collect(),
            #[cfg(feature = "embedded-pg")]
            Inspect::Pg(p) => sqlx::query(SQL)
                .fetch_all(p)
                .await
                .unwrap()
                .iter()
                .map(|r| StoredSession {
                    session_id_hash: r.get("session_id_hash"),
                    principal_id: r.get("principal_id"),
                    generation: r.get("generation"),
                    revision: r.get("revision"),
                    created_at: r.get("created_at"),
                    absolute_expires_at: r.get("absolute_expires_at"),
                    last_activity_at: r.get("last_activity_at"),
                    idle_expires_at: r.get("idle_expires_at"),
                    identity_expires_at: r.get("identity_expires_at"),
                    revoked_at: r.get("revoked_at"),
                    snapshot: r.get("snapshot"),
                })
                .collect(),
        }
    }

    /// Inserts one externally prepared row (bound values; the digest binds raw).
    async fn insert_session(&self, f: &FixtureRow) {
        match self {
            Inspect::Sqlite(p) => {
                sqlx::query("INSERT INTO of_browser_session VALUES (?,?,?,?,?,?,?,?,?,?,?)")
                    .bind(&f.session_id_hash)
                    .bind(&f.principal_id)
                    .bind(&f.generation[..])
                    .bind(&f.revision[..])
                    .bind(f.created_at)
                    .bind(f.absolute_expires_at)
                    .bind(f.last_activity_at)
                    .bind(f.idle_expires_at)
                    .bind(f.identity_expires_at)
                    .bind(f.revoked_at)
                    .bind(&f.snapshot)
                    .execute(p)
                    .await
                    .unwrap();
            }
            #[cfg(feature = "embedded-pg")]
            Inspect::Pg(p) => {
                sqlx::query(
                    "INSERT INTO of_browser_session VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
                )
                .bind(&f.session_id_hash)
                .bind(&f.principal_id)
                .bind(&f.generation[..])
                .bind(&f.revision[..])
                .bind(f.created_at)
                .bind(f.absolute_expires_at)
                .bind(f.last_activity_at)
                .bind(f.idle_expires_at)
                .bind(f.identity_expires_at)
                .bind(f.revoked_at)
                .bind(&f.snapshot)
                .execute(p)
                .await
                .unwrap();
            }
        }
    }

    /// Runs one owned-fixture DDL/DML statement (fixture setup only).
    async fn exec(&self, sql: &str) {
        match self {
            Inspect::Sqlite(p) => {
                sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
                    .execute(p)
                    .await
                    .unwrap();
            }
            #[cfg(feature = "embedded-pg")]
            Inspect::Pg(p) => {
                sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
                    .execute(p)
                    .await
                    .unwrap();
            }
        }
    }

    /// Reads a single integer column, for marker checks on rows that may not
    /// decode fully.
    async fn scalar_i64(&self, sql: &str) -> i64 {
        match self {
            Inspect::Sqlite(p) => sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
                .fetch_one(p)
                .await
                .unwrap(),
            #[cfg(feature = "embedded-pg")]
            Inspect::Pg(p) => sqlx::query_scalar(sqlx::AssertSqlSafe(sql.to_owned()))
                .fetch_one(p)
                .await
                .unwrap(),
        }
    }

    /// Runs one fixture statement with a single bound value.
    async fn exec_val(&self, sql: &str, value: &BindVal) {
        match self {
            Inspect::Sqlite(p) => {
                match value {
                    BindVal::Blob(v) => sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
                        .bind(v)
                        .execute(p)
                        .await
                        .unwrap(),
                    BindVal::Int(v) => sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
                        .bind(*v)
                        .execute(p)
                        .await
                        .unwrap(),
                    BindVal::Text(v) => sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
                        .bind(v.as_str())
                        .execute(p)
                        .await
                        .unwrap(),
                };
            }
            #[cfg(feature = "embedded-pg")]
            Inspect::Pg(p) => {
                match value {
                    BindVal::Blob(v) => sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
                        .bind(v)
                        .execute(p)
                        .await
                        .unwrap(),
                    BindVal::Int(v) => sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
                        .bind(*v)
                        .execute(p)
                        .await
                        .unwrap(),
                    BindVal::Text(v) => sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
                        .bind(v.as_str())
                        .execute(p)
                        .await
                        .unwrap(),
                };
            }
        }
    }
}

/// A bound fixture value; the column it lands in is selected by a fixed test
/// enum, never by caller SQL.
enum BindVal {
    Blob(Vec<u8>),
    Int(i64),
    Text(String),
}

/// The raw 32-byte secret and its 64-byte ASCII-hex form must appear in NO
/// persisted binary field.
fn assert_secret_absent(row: &StoredSession, raw: &SecretBox<[u8; 32]>, cookie_hex: &str) {
    for (name, field) in [
        ("session_id_hash", row.session_id_hash.as_slice()),
        ("principal_id", row.principal_id.as_slice()),
        ("generation", row.generation.as_slice()),
        ("revision", row.revision.as_slice()),
        ("snapshot", row.snapshot.as_slice()),
    ] {
        assert!(
            !field.windows(32).any(|w| w == raw.expose_secret()),
            "{name} persists the raw secret"
        );
        assert!(
            !field.windows(64).any(|w| w == cookie_hex.as_bytes()),
            "{name} persists the ascii cookie"
        );
    }
}

// ---------------------------------------------------------------------------
// Shared creation-contract scenarios (run on SQLite and PostgreSQL).
// ---------------------------------------------------------------------------

/// Frozen happy path: clock=1000, iat=900/verified=1000/exp=5000, idle=300,
/// absolute=86400 -> 1000/87400/1000/1300/1800, gen/rev binary big-endian 1.
async fn sc_frozen_row(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let issued = view.create(&evidence(1000, 1000)).await.unwrap();
    assert!(
        format!("{issued:?}") == "IssuedBrowserSession([redacted])",
        "issued debug must be the static redacted form"
    );

    let cookie = issued.expose_cookie_value();
    assert_eq!(cookie.len(), 64, "cookie is exactly 64 chars");
    assert!(
        cookie
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "cookie must be lowercase hex"
    );
    let raw = raw_secret(cookie);
    let digest = digest_of(&raw);
    assert_eq!(
        issued.digest(),
        &digest,
        "digest must hash the raw secret bytes"
    );

    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1, "exactly one row");
    let row = &rows[0];
    assert_eq!(row.session_id_hash, digest.to_vec());
    assert_eq!(
        row.principal_id,
        b"iss_test|sub_test".to_vec(),
        "principal id is canonical clear context metadata"
    );
    assert_eq!(row.generation, vec![0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(row.revision, vec![0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(row.created_at, 1000);
    assert_eq!(row.absolute_expires_at, 87_400);
    assert_eq!(row.last_activity_at, 1000);
    assert_eq!(row.idle_expires_at, 1300);
    assert_eq!(row.identity_expires_at, 1800);
    assert!(row.revoked_at.is_none());
    assert!(!row.snapshot.is_empty() && row.snapshot.len() <= MAX_ENVELOPE);
    for needle in [
        b"grp_ALPHA_canary_9f1".as_slice(),
        b"grp_BETA_canary_2e7".as_slice(),
        b"attr_CANARY_77z".as_slice(),
    ] {
        assert!(
            !row.snapshot.windows(needle.len()).any(|w| w == needle),
            "snapshot leaks plaintext identity bytes"
        );
    }
    assert_secret_absent(row, &raw, cookie);
}

/// Unicode / NUL / subject-pipe bytes survive in the sealed evidence and the
/// clear principal-id context column, on both backends.
async fn sc_unicode_snapshot(edit: &EditStore, inspect: &Inspect) {
    let mut groups = BTreeSet::new();
    groups.insert("grüp\u{0}nix".to_owned());
    groups.insert("pipe|inside".to_owned());
    let mut attrs = Attrs::new();
    attrs
        .insert(
            "tag",
            AttrValue::Scalar(Scalar::String("väl\u{0}ue".to_owned())),
        )
        .unwrap();
    let p = Principal {
        id: PrincipalId::new("iss-ünïc\u{0}ode", "sub|with-pipe\u{0}tail"),
        issuer: "iss-ünïc\u{0}ode".to_owned(),
        subject: "sub|with-pipe\u{0}tail".to_owned(),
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
    let ev = SessionIdentityEvidence::capture(p, &timeline, FP, 1000).unwrap();

    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let issued = view.create(&ev).await.unwrap();

    let rows = inspect.stored().await;
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(
        row.principal_id,
        "iss-ünïc\u{0}ode|sub|with-pipe\u{0}tail"
            .as_bytes()
            .to_vec(),
        "principal id is clear canonical UTF-8 context metadata"
    );

    // Independently specified context (frozen values, not re-derived).
    let pid = PrincipalId::new("iss-ünïc\u{0}ode", "sub|with-pipe\u{0}tail");
    let ctx = ontoforge_auth::session_crypto::SnapshotContext::new(
        EPOCH,
        issued.digest(),
        &pid,
        1,
        1000,
        87_400,
        &FP,
    )
    .unwrap();
    let state = SessionRestoreState {
        last_activity_at: 1000,
        idle_expires_at: 1300,
        revoked_at: None,
    };
    let restored = restore_identity_snapshot(&keys, &ctx, state, 1000, &row.snapshot).unwrap();
    let p = restored.principal();
    assert_eq!(p.issuer, "iss-ünïc\u{0}ode");
    assert_eq!(p.subject, "sub|with-pipe\u{0}tail");
    assert!(p.groups.contains("grüp\u{0}nix"));
    assert!(p.groups.contains("pipe|inside"));
    assert!(matches!(
        p.attrs.get("tag"),
        AttrValue::Scalar(Scalar::String(s)) if s == "väl\u{0}ue"
    ));
    let times = restored.times();
    assert_eq!(
        (times.issued_at, times.verified_at, times.token_expires_at),
        (900, 1000, 5000)
    );
    assert_eq!(restored.policy_fingerprint(), &FP);
    for needle in ["grüp\u{0}nix".as_bytes(), "väl\u{0}ue".as_bytes()] {
        assert!(!row.snapshot.windows(needle.len()).any(|w| w == needle));
    }
}

/// Stale evidence (clock reached issued+900) rejects without cookie or row.
async fn sc_rejects_stale(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1800);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.create(&evidence(1000, 1000)).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidEvidence);
    assert_eq!(inspect.stored().await.len(), 0, "no row may be left");
}

/// Policy fingerprint differing from the one bound into the evidence rejects.
async fn sc_fp_mismatch(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = BrowserSessionPolicy::new(EPOCH, [9u8; 32], 300, 86_400).unwrap();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.create(&evidence(1000, 1000)).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidEvidence);
    assert_eq!(inspect.stored().await.len(), 0);
}

/// No active sealing key fails closed as Unavailable, leaving no row.
async fn sc_no_active_key(edit: &EditStore, inspect: &Inspect) {
    let keys = ring_without_active();
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.create(&evidence(1000, 1000)).await.unwrap_err();
    assert_eq!(err, SessionStoreError::Unavailable);
    assert_eq!(inspect.stored().await.len(), 0);
}

/// A failing first clock read is Unavailable with no row.
async fn sc_clock1_fail(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = policy();
    let clock = Failing;
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.create(&evidence(1000, 1000)).await.unwrap_err();
    assert_eq!(err, SessionStoreError::Unavailable);
    assert_eq!(inspect.stored().await.len(), 0);
}

/// Config-duration addition overflow is `InvalidConfiguration`, never wrapping.
async fn sc_overflow(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = BrowserSessionPolicy::new(EPOCH, FP, 1, i64::MAX).unwrap();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.create(&evidence(1000, 1000)).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidConfiguration);
    assert_eq!(inspect.stored().await.len(), 0);
}

/// Post-commit clock 1800 (identity reached) denies the secret but leaves
/// exactly one already-committed orphan row.
async fn sc_post_commit_time(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1000), Ok(1800)]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.create(&evidence(1000, 1000)).await.unwrap_err();
    assert_eq!(err, SessionStoreError::InvalidEvidence);
    assert_eq!(inspect.stored().await.len(), 1, "one committed orphan row");
}

/// A post-commit clock failure is Unavailable with the committed orphan; it
/// is never claimed as a rollback.
async fn sc_post_commit_clockerr(edit: &EditStore, inspect: &Inspect) {
    let keys = ring();
    let pol = policy();
    let clock = Seq::of(&[Ok(1000), Err(())]);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.create(&evidence(1000, 1000)).await.unwrap_err();
    assert_eq!(err, SessionStoreError::Unavailable);
    assert_eq!(inspect.stored().await.len(), 1, "commit already happened");
}

/// An owned BEFORE INSERT trigger that silently drops the row must surface
/// as Unavailable with no credential and no row — the insert reporting zero
/// affected rows is never accepted as a created session.
async fn sc_insert_suppressed(
    edit: &EditStore,
    inspect: &Inspect,
    setup: &[&'static str],
    teardown: &[&'static str],
) {
    for sql in setup {
        inspect.exec(sql).await;
    }
    let keys = ring();
    let pol = policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(edit, &keys, &pol, &clock);
    let err = view.create(&evidence(1000, 1000)).await.unwrap_err();
    assert_eq!(err, SessionStoreError::Unavailable);
    assert_eq!(
        inspect.stored().await.len(),
        0,
        "suppressed insert left no row"
    );
    for sql in teardown {
        inspect.exec(sql).await;
    }
}

const SQLITE_SUPPRESS_SETUP: &[&str] = &[
    "CREATE TRIGGER ignore_session_insert BEFORE INSERT ON of_browser_session \
     BEGIN SELECT RAISE(IGNORE); END;",
];
const SQLITE_SUPPRESS_TEARDOWN: &[&str] = &["DROP TRIGGER ignore_session_insert"];

#[cfg(feature = "embedded-pg")]
const PG_SUPPRESS_SETUP: &[&str] = &[
    "CREATE FUNCTION ignore_session_insert() RETURNS TRIGGER LANGUAGE plpgsql \
     AS $$ BEGIN RETURN NULL; END $$;",
    "CREATE TRIGGER ignore_session_insert BEFORE INSERT ON of_browser_session \
     FOR EACH ROW EXECUTE FUNCTION ignore_session_insert();",
];
#[cfg(feature = "embedded-pg")]
const PG_SUPPRESS_TEARDOWN: &[&str] = &[
    "DROP TRIGGER ignore_session_insert ON of_browser_session",
    "DROP FUNCTION ignore_session_insert()",
];

// ---------------------------------------------------------------------------
// Tracer 1: checked policy + clock + static redacted errors.
// ---------------------------------------------------------------------------

#[test]
fn policy_accepts_valid_config_including_large_absolute() {
    let p = BrowserSessionPolicy::new("epoch_1-x", [9u8; 32], 1, 86_400).unwrap();
    assert!(
        format!("{p:?}") == "BrowserSessionPolicy([redacted])",
        "policy debug must be the static redacted form"
    );
}

#[test]
fn policy_rejects_bad_epoch_durations_and_ordering() {
    for epoch in ["", &"e".repeat(65), "bad epoch!", "epoch|x"] {
        assert!(
            matches!(
                BrowserSessionPolicy::new(epoch, FP, 1, 1),
                Err(SessionStoreError::InvalidConfiguration)
            ),
            "invalid epoch must be rejected"
        );
    }
    for (idle, abs) in [(0, 100), (-5, 100), (100, 0), (100, -1), (101, 100)] {
        assert!(
            matches!(
                BrowserSessionPolicy::new("ok_epoch", FP, idle, abs),
                Err(SessionStoreError::InvalidConfiguration)
            ),
            "invalid duration pair must be rejected"
        );
    }
}

#[test]
fn debug_and_error_types_never_carry_canaries() {
    let policy = BrowserSessionPolicy::new("CANARY_epoch_4z", [0xAB; 32], 60, 120).unwrap();
    assert!(
        format!("{policy:?}") == "BrowserSessionPolicy([redacted])",
        "policy debug must be the static redacted form"
    );
    for err in [
        SessionStoreError::InvalidSession,
        SessionStoreError::InvalidEvidence,
        SessionStoreError::InvalidConfiguration,
        SessionStoreError::Conflict,
        SessionStoreError::Unavailable,
        SessionStoreError::PrincipalDisabled,
    ] {
        assert!(std::error::Error::source(&err).is_none());
    }
    assert!(std::error::Error::source(&SessionClockError).is_none());
    assert!(
        format!("{SessionClockError:?}") == "SessionClockError([redacted])",
        "clock error debug must be the static redacted form"
    );
}

#[test]
fn system_clock_reports_real_seconds() {
    let now = SystemSessionClock.unix_seconds().unwrap();
    assert!(now > 1_700_000_000, "implausible now");
}

// ---------------------------------------------------------------------------
// SQLite wrappers: each scenario gets a fresh owned store.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn create_persists_frozen_row_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_frozen_row(&t.store, &i).await;
}

#[tokio::test]
async fn stored_snapshot_restores_through_accepted_auth_helper() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_unicode_snapshot(&t.store, &i).await;
}

#[tokio::test]
async fn create_rejects_stale_evidence_without_row() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_rejects_stale(&t.store, &i).await;
}

#[tokio::test]
async fn create_rejects_policy_fingerprint_mismatch_without_row() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_fp_mismatch(&t.store, &i).await;
}

#[tokio::test]
async fn create_without_active_key_is_unavailable() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_no_active_key(&t.store, &i).await;
}

#[tokio::test]
async fn create_with_failing_first_clock_is_unavailable() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_clock1_fail(&t.store, &i).await;
}

#[tokio::test]
async fn create_rejects_duration_overflow() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_overflow(&t.store, &i).await;
}

#[tokio::test]
async fn create_post_commit_time_failure_leaves_one_orphan() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_post_commit_time(&t.store, &i).await;
}

#[tokio::test]
async fn create_post_commit_clock_error_is_unavailable_orphan() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_post_commit_clockerr(&t.store, &i).await;
}

#[tokio::test]
async fn create_suppressed_insert_is_unavailable_sqlite() {
    let t = support::sqlite_store().await;
    let i = Inspect::Sqlite(t.side_pool().await);
    sc_insert_suppressed(
        &t.store,
        &i,
        SQLITE_SUPPRESS_SETUP,
        SQLITE_SUPPRESS_TEARDOWN,
    )
    .await;
}

// ---------------------------------------------------------------------------
// PostgreSQL suite: one cached embedded server, fresh schema/store per
// scenario, the identical shared contract functions.
// ---------------------------------------------------------------------------

#[cfg(feature = "embedded-pg")]
pub(crate) mod pg {
    use super::*;
    use ontoforge_storage::store::{BackendSettings, StoreSettings};
    use postgresql_embedded::{PostgreSQL, Settings, VersionReq};

    /// An embedded PostgreSQL pinned to the binaries already cached on this
    /// machine. An exact version request makes the install directory
    /// deterministic; the binary presence check then fails locally instead of
    /// letting setup fall through to a download.
    pub(crate) async fn start_pg() -> (PostgreSQL, String) {
        let settings = Settings {
            version: VersionReq::parse("=18.6.1").unwrap(),
            timeout: Some(std::time::Duration::from_secs(180)),
            ..Settings::default()
        };
        let pg = PostgreSQL::new(settings);
        let install_dir = pg.settings().installation_dir.clone();
        let bin = install_dir.join("bin");
        assert!(
            ["postgres", "postgres.exe"]
                .iter()
                .any(|n| bin.join(n).is_file()),
            "cached PostgreSQL binaries are missing under {}; setup is not \
             allowed to download",
            install_dir.display()
        );
        let mut pg = pg;
        pg.setup().await.expect("embedded pg setup");
        pg.start().await.expect("embedded pg start");
        let url = pg.settings().url("postgres");
        (pg, url)
    }

    pub(crate) async fn pg_store(url: &str) -> (EditStore, Inspect) {
        let (store, inspect, _settings) = pg_store_full(url).await;
        (store, inspect)
    }

    /// Like [`pg_store`], also returning the settings so a second `EditStore`
    /// can be opened on the same schema pair.
    pub(crate) async fn pg_store_full(url: &str) -> (EditStore, Inspect, StoreSettings) {
        let unique = ulid::Ulid::generate().to_string().to_lowercase();
        let schema_sys = format!("of_b3h_{unique}_sys");
        let schema_edit = format!("of_b3h_{unique}_edit");
        let make = || StoreSettings {
            backend: BackendSettings::Postgres {
                url: secrecy::SecretString::from(url.to_owned()),
                schema_edit: schema_edit.clone(),
                schema_sys: schema_sys.clone(),
            },
            lock_timeout: std::time::Duration::from_secs(5),
            probe_timeout: std::time::Duration::from_secs(5),
            trino_catalog: None,
        };
        let store = EditStore::open(make()).await.expect("open pg store");
        let opts: sqlx::postgres::PgConnectOptions = url.parse().unwrap();
        let side = sqlx::PgPool::connect_with(opts.options([("search_path", schema_sys.as_str())]))
            .await
            .expect("side pool");
        (store, Inspect::Pg(side), make())
    }

    /// Opens a second independent `EditStore` for the same schema pair a
    /// first store was opened with — the same database another process would
    /// share. `StoreSettings` is not `Clone` (it carries the connection
    /// secret), so the settings are reconstructed field-by-field from the
    /// values the first store was built with. Used by multi-worker purge
    /// tests so each worker holds its own store rather than a clone of one
    /// `Arc`.
    pub(crate) async fn open_store_with(settings: &StoreSettings) -> std::sync::Arc<EditStore> {
        let BackendSettings::Postgres {
            url,
            schema_edit,
            schema_sys,
        } = &settings.backend
        else {
            panic!("open_store_with is PostgreSQL-only")
        };
        let rebuilt = StoreSettings {
            backend: BackendSettings::Postgres {
                url: secrecy::SecretString::from(url.expose_secret().to_owned()),
                schema_edit: schema_edit.clone(),
                schema_sys: schema_sys.clone(),
            },
            lock_timeout: settings.lock_timeout,
            probe_timeout: settings.probe_timeout,
            trino_catalog: settings.trino_catalog.clone(),
        };
        std::sync::Arc::new(
            EditStore::open(rebuilt)
                .await
                .expect("open a second PostgreSQL store on the same schemas"),
        )
    }

    #[tokio::test]
    #[ignore = "needs --features embedded-pg; uses only cached local binaries"]
    async fn contract_scenarios_pg() {
        let (_pg, url) = start_pg().await;
        for scenario in 0..10 {
            let (store, inspect) = pg_store(&url).await;
            match scenario {
                0 => sc_frozen_row(&store, &inspect).await,
                1 => sc_unicode_snapshot(&store, &inspect).await,
                2 => sc_rejects_stale(&store, &inspect).await,
                3 => sc_fp_mismatch(&store, &inspect).await,
                4 => sc_no_active_key(&store, &inspect).await,
                5 => sc_clock1_fail(&store, &inspect).await,
                6 => sc_overflow(&store, &inspect).await,
                7 => sc_post_commit_time(&store, &inspect).await,
                8 => sc_post_commit_clockerr(&store, &inspect).await,
                _ => {
                    sc_insert_suppressed(&store, &inspect, PG_SUPPRESS_SETUP, PG_SUPPRESS_TEARDOWN)
                        .await;
                }
            }
        }
    }
}
