//! Public auth → storage composition, using this crate's existing dependencies.
//! No provider, host or HTTP transport is involved.

use std::collections::{BTreeMap, VecDeque};
use std::future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use camino::Utf8Path;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, encode, jwk::Jwk};
use ontoforge_auth::console_id_token::{
    ConsoleIdTokenPolicy, ConsoleIdTokenValidator, IdTokenError, ValidatedIdToken,
    VerificationClock, VerificationKeySource,
};
use ontoforge_auth::pending_login::PendingLoginFlow;
use ontoforge_auth::session_identity::IdentityEvidenceTimes;
use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
use ontoforge_storage::browser_sessions::{
    BrowserSessionEvidenceStore, BrowserSessionPolicy, SessionClock, SessionClockError,
    SessionStoreError,
};
use ontoforge_storage::store::{BackendSettings, EditStore, StoreSettings, sqlite_connect_options};
use secrecy::SecretBox;
use serde_json::json;
use sqlx::sqlite::SqlitePoolOptions;
use sqlx::{Connection as _, Row as _, SqliteConnection, SqlitePool};

const ISSUER: &str = "https://issuer.example";
const FINGERPRINT: [u8; 32] = [3; 32];
const VERIFIED: i64 = 1000;
const EXPIRY: i64 = 1100;

struct Keys(Arc<DecodingKey>);

impl VerificationKeySource for Keys {
    fn key(
        &self,
        kid: &str,
        alg: Algorithm,
    ) -> impl Future<Output = Result<Arc<DecodingKey>, IdTokenError>> + Send {
        future::ready(if kid == "test-key" && alg == Algorithm::ES256 {
            Ok(Arc::clone(&self.0))
        } else {
            Err(IdTokenError::Rejected)
        })
    }
}

struct Fixed(i64);

impl VerificationClock for Fixed {
    fn now(&self) -> Result<i64, IdTokenError> {
        Ok(self.0)
    }
}

impl SessionClock for Fixed {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        Ok(self.0)
    }
}

struct Sequence(Mutex<VecDeque<i64>>);

impl SessionClock for Sequence {
    fn unix_seconds(&self) -> Result<i64, SessionClockError> {
        Ok(self.0.lock().unwrap().pop_front().expect("clock sample"))
    }
}

async fn verified_token(issued_at: i64, group: &str) -> ValidatedIdToken {
    // Reuse auth's synthetic PKCS#8 key without enabling PEM support here.
    let pem = include_str!("../../ontoforge-auth/tests/data/oidc_es256.pem");
    let body: String = pem.lines().filter(|line| !line.starts_with('-')).collect();
    let encoding = EncodingKey::from_ec_der(&STANDARD.decode(body).unwrap());
    let jwk = Jwk::from_encoding_key(&encoding, Algorithm::ES256).unwrap();
    let validator = ConsoleIdTokenValidator::with_clock(
        ConsoleIdTokenPolicy {
            issuer: ISSUER.into(),
            client_id: "console".into(),
            algorithms: vec![Algorithm::ES256],
            trusted_extra_audiences: vec![],
            groups_claim: "groups".into(),
            namespace_groups: false,
            principal_attrs: BTreeMap::new(),
        },
        Keys(Arc::new(DecodingKey::from_jwk(&jwk).unwrap())),
        Fixed(VERIFIED),
    )
    .unwrap();
    let flow = PendingLoginFlow::new(Duration::from_secs(60), 1, &["/admin/"]).unwrap();
    let now = Instant::now();
    let attempt = flow.begin_at("/admin/", now).unwrap();
    let login = flow
        .consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now,
        )
        .unwrap();
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some("test-key".into());
    let token = encode(
        &header,
        &json!({
            "iss": ISSUER, "sub": "person", "aud": "console", "nonce": login.expose_nonce(),
            "iat": issued_at, "exp": EXPIRY, "groups": [group],
        }),
        &encoding,
    )
    .unwrap();
    validator.validate(&token, &login).await.unwrap()
}

fn ring() -> SnapshotKeyRing {
    let id = SnapshotKeyId::parse("bridge-test-key").unwrap();
    SnapshotKeyRing::new(
        Some(id.clone()),
        vec![SnapshotKey::new(id, SecretBox::new(Box::new([0x55; 32])))],
    )
    .unwrap()
}

async fn open(path: &Utf8Path) -> EditStore {
    EditStore::open(StoreSettings {
        backend: BackendSettings::Sqlite { path: path.into() },
        lock_timeout: Duration::from_secs(5),
        probe_timeout: Duration::from_secs(5),
        trino_catalog: None,
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn verified_identity_is_restored_after_reopening_sqlite() {
    let temp = tempfile::tempdir().unwrap();
    let path = Utf8Path::from_path(temp.path()).unwrap().join("session.db");
    let policy = BrowserSessionPolicy::new("bridge_test", FINGERPRINT, 300, 3600).unwrap();
    let issued = {
        let store = open(&path).await;
        let keys = ring();
        let view = BrowserSessionEvidenceStore::new(&store, &keys, &policy, &Fixed(1001));
        let issued = view
            .create_from_validated_id_token(verified_token(990, "reader").await)
            .await
            .unwrap();
        store.read_audit().shutdown().await.unwrap();
        issued
    };

    let reopened = open(&path).await;
    let keys = ring();
    let view = BrowserSessionEvidenceStore::new(&reopened, &keys, &policy, &Fixed(1002));
    let restored = view
        .restore_and_touch(issued.expose_cookie_value())
        .await
        .unwrap();
    assert_eq!(
        restored.principal().id.as_str(),
        "https://issuer.example|person"
    );
    assert_eq!(restored.principal().groups.len(), 1);
    assert!(restored.principal().groups.contains("reader"));
    assert_eq!(restored.policy_fingerprint(), &FINGERPRINT);
    assert_eq!(
        restored.times(),
        IdentityEvidenceTimes {
            issued_at: 990,
            verified_at: VERIFIED,
            token_expires_at: EXPIRY,
        }
    );
    reopened.read_audit().shutdown().await.unwrap();
}

#[tokio::test]
async fn bridge_rejects_ineligible_identity_before_cookie_delivery() {
    let temp = tempfile::tempdir().unwrap();
    let path = Utf8Path::from_path(temp.path()).unwrap().join("session.db");
    let store = open(&path).await;
    let keys = ring();
    let policy = BrowserSessionPolicy::new("bridge_test", FINGERPRINT, 300, 3600).unwrap();
    let mut db = SqliteConnection::connect_with(&sqlite_connect_options(&path))
        .await
        .unwrap();
    let oversized = "x".repeat(4097);
    for (name, issued_at, group, times, rows) in [
        ("already expired", 990, "reader", &[EXPIRY][..], 0),
        ("identity age limit", 100, "reader", &[VERIFIED][..], 0),
        ("snapshot shape", 990, oversized.as_str(), &[1001][..], 0),
        ("expired after lock", 990, "reader", &[1001, EXPIRY][..], 0),
        (
            "expired after commit",
            990,
            "reader",
            &[1001, 1002, EXPIRY][..],
            1,
        ),
    ] {
        let clock = Sequence(Mutex::new(times.iter().copied().collect()));
        let view = BrowserSessionEvidenceStore::new(&store, &keys, &policy, &clock);
        let proof = verified_token(issued_at, group).await;
        assert_eq!(
            view.create_from_validated_id_token(proof)
                .await
                .unwrap_err(),
            SessionStoreError::InvalidEvidence,
            "{name}"
        );
        assert!(clock.0.lock().unwrap().is_empty(), "{name}");
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM of_browser_session")
            .fetch_one(&mut db)
            .await
            .unwrap();
        assert_eq!(count, rows, "{name}");
    }
    db.close().await.unwrap();
    store.read_audit().shutdown().await.unwrap();
}

// ---------------------------------------------------------------------------
// 261204-u1i T1 — atomic login-issuance disabled/bookkeeping contract tests,
// PORTED from `crates/ontoforge-storage/tests/browser_sessions/issuance.rs` to
// this signing-capable target (T1 RED ledger preserved). SQLite-only: this crate
// carries no embedded-pg fixture, so the PG parity suite stays in ontoforge-storage
// (honest scope note, mirroring deviation D-c's bounded-coverage discipline).
//
// The token arrives through the REAL validated-token seam: a locally generated
// ES256 key signs the JWT, the genuine `ConsoleIdTokenValidator` verifies signature,
// expiry and nonce, and the resulting `ValidatedIdToken` is handed to
// `create_from_validated_id_token` — the identical production entry point
// `ConsoleLoginRuntime::complete` calls. No production seam is stubbed or mocked.
// The only fixture-owned interference is a trigger in the test's own database,
// mirroring the `sc_insert_suppressed` idiom.
//
// RED expectation against the pre-T2 build: the current implementation never reads
// `of_user.disabled_at` and never performs the `of_user` upsert, so the disabled
// principal is issued a session (`Ok` where denial is expected) and no `of_user`
// row exists where bookkeeping is required. That runtime failure — not a compile
// failure — is the RED. The denial assertions avoid naming the not-yet-existing
// `PrincipalDisabled` variant: they pin `is_err()` plus the durable evidence (zero
// session rows, byte-identical bookkeeping).
// ---------------------------------------------------------------------------

/// Issuer of the synthetic tokens; the validated principal becomes
/// `https://issuer.example|sub_test`, canonical-equal to every `of_user` fixture row
/// this module writes. (Deviation D-b: `ConsoleIdTokenPolicy` requires a valid HTTPS
/// issuer URL, so this differs from the `iss_test|sub_test` literal of the raw-`create()`
/// fixture family.)
const U1I_ISSUER: &str = "https://issuer.example";
/// Token expiry (`iat` 900, `verified_at` 1000, session creation at clock 1000): far
/// beyond the 900-second identity-age deadline and the session clock, so time
/// eligibility never interferes with the disabled assertions.
const U1I_EXPIRY: i64 = 5000;

/// Builds a real `ValidatedIdToken` for `https://issuer.example|sub_test`: the shared
/// synthetic PKCS#8 ES256 key signs a JWT with `iat` 900 / `exp` 5000, and the genuine
/// validator verifies it at wall time 1000 — the same frozen shape the shared evidence
/// fixture uses. The key is decoded from the PEM body with plain base64 so this test
/// never enables the PEM feature (the existing `verified_token` idiom, verbatim).
async fn u1i_validated_token() -> ValidatedIdToken {
    let pem = include_str!("../../ontoforge-auth/tests/data/oidc_es256.pem");
    let body: String = pem.lines().filter(|line| !line.starts_with('-')).collect();
    let encoding = EncodingKey::from_ec_der(&STANDARD.decode(body).unwrap());
    let jwk = Jwk::from_encoding_key(&encoding, Algorithm::ES256).unwrap();
    let validator = ConsoleIdTokenValidator::with_clock(
        ConsoleIdTokenPolicy {
            issuer: U1I_ISSUER.into(),
            client_id: "console".into(),
            algorithms: vec![Algorithm::ES256],
            trusted_extra_audiences: vec![],
            groups_claim: "groups".into(),
            namespace_groups: false,
            principal_attrs: BTreeMap::new(),
        },
        Keys(Arc::new(DecodingKey::from_jwk(&jwk).unwrap())),
        Fixed(VERIFIED),
    )
    .unwrap();
    let flow = PendingLoginFlow::new(Duration::from_secs(60), 1, &["/admin/"]).unwrap();
    let now = Instant::now();
    let attempt = flow.begin_at("/admin/", now).unwrap();
    let login = flow
        .consume_at(
            attempt.expose_state(),
            attempt.expose_pre_login_cookie(),
            now,
        )
        .unwrap();
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some("test-key".into());
    let token = encode(
        &header,
        &json!({
            "iss": U1I_ISSUER, "sub": "sub_test", "aud": "console", "nonce": login.expose_nonce(),
            "iat": 900, "exp": U1I_EXPIRY, "groups": ["grp_ALPHA_canary_9f1"],
        }),
        &encoding,
    )
    .unwrap();
    validator.validate(&token, &login).await.unwrap()
}

// ---------------------------------------------------------------------------
// `of_user` fixture writes and row inspection (SQLite-only port; parameterized on
// the token's principal so the disabled fixture names the validated identity).
// ---------------------------------------------------------------------------

/// A throwaway direct SQLite pool on the store file, for fixture writes and row
/// assertions that must bypass the store (the `side_pool` idiom).
async fn u1i_side_pool(path: &camino::Utf8Path) -> SqlitePool {
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(sqlite_connect_options(path))
        .await
        .expect("u1i side pool")
}

/// Writes an `of_user` row for `https://issuer.example|sub_test` through the test fixture
/// path (the D-02 break-glass shape): `created_at`/`last_login_at` pinned to the frozen
/// 2024-01-01 timestamp, `disabled` the timestamp text or None for NULL.
async fn u1i_write_user_row(pool: &SqlitePool, disabled: Option<&str>) {
    let sql = match disabled {
        Some(_) => {
            "INSERT INTO of_user (principal_id, issuer, subject, created_at, last_login_at, disabled_at) \
             VALUES ('https://issuer.example|sub_test', 'https://issuer.example', 'sub_test', $1, $1, $2)"
        }
        None => {
            "INSERT INTO of_user (principal_id, issuer, subject, created_at, last_login_at, disabled_at) \
             VALUES ('https://issuer.example|sub_test', 'https://issuer.example', 'sub_test', $1, $1, NULL)"
        }
    };
    let frozen = "2024-01-01T00:00:00.000Z";
    let query = sqlx::query(sqlx::AssertSqlSafe(sql.to_owned())).bind(frozen);
    let query = match disabled {
        Some(ts) => query.bind(ts),
        None => query,
    };
    query.execute(pool).await.unwrap();
}

/// The persisted `of_user` row for `https://issuer.example|sub_test` as TEXT cells in table
/// order — `(principal_id, issuer, subject, created_at, last_login_at, disabled_at)` — or
/// None when absent. SQLite stores the columns as TEXT natively.
async fn u1i_user_row_texts(pool: &SqlitePool) -> Option<Vec<Option<String>>> {
    sqlx::query(sqlx::AssertSqlSafe(
        "SELECT principal_id, issuer, subject, created_at, last_login_at, disabled_at \
         FROM of_user WHERE principal_id = 'https://issuer.example|sub_test'"
            .to_owned(),
    ))
    .fetch_optional(pool)
    .await
    .unwrap()
    .map(|r| {
        (0..6)
            .map(|i| r.get::<Option<String>, usize>(i))
            .collect::<Vec<_>>()
    })
}

/// Count of `of_browser_session` rows (the zero-session-row denial oracle).
async fn u1i_session_rows(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM of_browser_session")
        .fetch_one(pool)
        .await
        .unwrap()
}

/// The issuance policy for the u1i contract scenarios (distinct epoch from the bridge
/// tests; same frozen fingerprint/idle/absolute shape).
fn u1i_policy() -> BrowserSessionPolicy {
    BrowserSessionPolicy::new("u1i_issuance", FINGERPRINT, 300, 3600).unwrap()
}

// ---------------------------------------------------------------------------
// IO-1: the disable committed before issuance (Case A). The principal's `of_user`
// row exists with non-null `disabled_at`; the validated-token issuance must DENY —
// no session row, and the bookkeeping columns byte-identical to the fixture (the
// denial rollback discards the upsert). `disabled_at` itself must be preserved
// verbatim: the upsert's conflict update touches only `last_login_at`, never the flag.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn issuance_denies_disabled_preserving_bookkeeping_sqlite() {
    const DISABLED_TS: &str = "2024-06-01T00:00:00.000Z";
    let temp = tempfile::tempdir().unwrap();
    let path = Utf8Path::from_path(temp.path()).unwrap().join("session.db");
    let store = open(&path).await;
    let pool = u1i_side_pool(&path).await;

    u1i_write_user_row(&pool, Some(DISABLED_TS)).await;
    let baseline = u1i_user_row_texts(&pool).await.expect("fixture row exists");

    let keys = ring();
    let session_policy = u1i_policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(&store, &keys, &session_policy, &clock);
    let outcome = view
        .create_from_validated_id_token(u1i_validated_token().await)
        .await;

    assert!(
        outcome.is_err(),
        "a disabled principal must be denied at issuance; the current build \
         wrongly issues a session (this is the runtime RED)"
    );
    assert_eq!(
        u1i_session_rows(&pool).await,
        0,
        "no session row may exist for a denied issuance"
    );
    let after = u1i_user_row_texts(&pool)
        .await
        .expect("of_user row remains");
    assert_eq!(
        after, baseline,
        "denial must leave zero bookkeeping mutation: created_at/last_login_at \
         byte-identical to the fixture (the rolled-back upsert never lands)"
    );
    assert_eq!(
        after[5].as_deref(),
        Some(DISABLED_TS),
        "the upsert's conflict update must never overwrite disabled_at"
    );
    store.read_audit().shutdown().await.unwrap();
}

// ---------------------------------------------------------------------------
// IO-2: the active first-login happy atomic path. No pre-existing row: the issuance
// must succeed, commit exactly one session row, and write exactly one `of_user` row
// whose `created_at` equals `last_login_at` (both stamped in the one transaction)
// with `disabled_at` NULL.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn issuance_active_first_login_atomic_sqlite() {
    let temp = tempfile::tempdir().unwrap();
    let path = Utf8Path::from_path(temp.path()).unwrap().join("session.db");
    let store = open(&path).await;
    let pool = u1i_side_pool(&path).await;

    assert!(
        u1i_user_row_texts(&pool).await.is_none(),
        "no of_user row pre-exists"
    );

    let keys = ring();
    let session_policy = u1i_policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(&store, &keys, &session_policy, &clock);
    let issued = view
        .create_from_validated_id_token(u1i_validated_token().await)
        .await
        .expect("active first-login issuance succeeds");
    assert_eq!(issued.expose_cookie_value().len(), 64);

    assert_eq!(
        u1i_session_rows(&pool).await,
        1,
        "exactly one session row commits"
    );
    let row = u1i_user_row_texts(&pool)
        .await
        .expect("the bookkeeping row commits in the same transaction");
    assert_eq!(
        row[0].as_deref(),
        Some("https://issuer.example|sub_test"),
        "the bookkeeping row names the token principal"
    );
    assert_eq!(
        row[1].as_deref(),
        Some("https://issuer.example"),
        "issuer column names the token issuer"
    );
    assert_eq!(
        row[2].as_deref(),
        Some("sub_test"),
        "subject column names the token subject"
    );
    assert_eq!(
        row[3], row[4],
        "first login: created_at equals last_login_at (both stamped in the \
         single atomic transaction)"
    );
    assert_eq!(
        row[5], None,
        "disabled_at stays NULL for the active principal"
    );
    store.read_audit().shutdown().await.unwrap();
}

// ---------------------------------------------------------------------------
// IO-1 complement — the positive control for the disabled read: an existing ACTIVE
// principal (row present, `disabled_at` NULL) is issued, and the upsert refreshes
// `last_login_at` away from the frozen fixture value while `created_at` is preserved.
// This pins the upsert-branch behavior the denial path must roll back.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn issuance_active_existing_row_refreshes_login_sqlite() {
    let temp = tempfile::tempdir().unwrap();
    let path = Utf8Path::from_path(temp.path()).unwrap().join("session.db");
    let store = open(&path).await;
    let pool = u1i_side_pool(&path).await;

    u1i_write_user_row(&pool, None).await;

    let keys = ring();
    let session_policy = u1i_policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(&store, &keys, &session_policy, &clock);
    let issued = view
        .create_from_validated_id_token(u1i_validated_token().await)
        .await
        .expect("active existing-row issuance succeeds");
    assert_eq!(issued.expose_cookie_value().len(), 64);

    assert_eq!(u1i_session_rows(&pool).await, 1, "one session row commits");
    let row = u1i_user_row_texts(&pool)
        .await
        .expect("the pre-existing row is updated, not duplicated");
    assert_eq!(
        row[3].as_deref(),
        Some("2024-01-01T00:00:00.000Z"),
        "the upsert conflict update preserves created_at"
    );
    assert_ne!(
        row[4].as_deref(),
        Some("2024-01-01T00:00:00.000Z"),
        "the upsert refreshes last_login_at to the login moment"
    );
    assert_eq!(row[5], None, "disabled_at stays NULL");
    store.read_audit().shutdown().await.unwrap();
}

// ---------------------------------------------------------------------------
// Fail-closed rollback shape: a fixture-owned trigger silently suppresses the
// `of_user` upsert (SQLite `RAISE(IGNORE)` — the `sc_insert_suppressed` idiom applied
// to the account write). The bookkeeping write acknowledging zero rows must fail
// issuance closed — `Err`, zero session rows — because a session without its
// bookkeeping is a torn state the owner forbade. Against the pre-T2 build there is no
// upsert at all, so the current implementation issues happily: that runtime success
// is the RED.
// ---------------------------------------------------------------------------

#[tokio::test]
async fn issuance_fails_closed_when_account_write_suppressed_sqlite() {
    let temp = tempfile::tempdir().unwrap();
    let path = Utf8Path::from_path(temp.path()).unwrap().join("session.db");
    let store = open(&path).await;
    let pool = u1i_side_pool(&path).await;

    // CREATE TRIGGER IF NOT EXISTS plus the drop-first teardown keeps the fixture
    // idempotent even when a RED panic skips the in-test teardown.
    for sql in [
        "DROP TRIGGER IF EXISTS ignore_user_insert",
        "CREATE TRIGGER IF NOT EXISTS ignore_user_insert BEFORE INSERT ON of_user \
         BEGIN SELECT RAISE(IGNORE); END;",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(sql.to_owned()))
            .execute(&pool)
            .await
            .unwrap();
    }

    let keys = ring();
    let session_policy = u1i_policy();
    let clock = Fixed(1000);
    let view = BrowserSessionEvidenceStore::new(&store, &keys, &session_policy, &clock);
    let outcome = view
        .create_from_validated_id_token(u1i_validated_token().await)
        .await;

    sqlx::query(sqlx::AssertSqlSafe(
        "DROP TRIGGER IF EXISTS ignore_user_insert".to_owned(),
    ))
    .execute(&pool)
    .await
    .unwrap();

    assert!(
        outcome.is_err(),
        "a silently suppressed of_user upsert must fail issuance closed; the \
         current build performs no upsert and wrongly issues (runtime RED)"
    );
    assert_eq!(
        u1i_session_rows(&pool).await,
        0,
        "no session row may exist when its bookkeeping could not commit"
    );
    store.read_audit().shutdown().await.unwrap();
}
