//! Upgrading a store that already holds data: the migrations `EditStore::open` runs take a
//! store from an older version to the latest one, and the user row written before the upgrade
//! is still there afterwards, active.
//!
//! SQLite covers every older version in which `of_user` exists. PostgreSQL covers only the last
//! two (`latest - 2` and `latest - 1`): every case there needs a schema pair of its own on the
//! server.
//!
//! The migrator is the one the store builds in `store.rs`, embedded by `sqlx::migrate!` from the
//! same directories. The PostgreSQL case needs a server and is `#[ignore]`d; run it with
//! `cargo test -p ontoforge-storage --features embedded-pg --test upgrade_populated -- --ignored`.

mod support;

use std::time::Duration;

use camino::Utf8PathBuf;
use ontoforge_storage::store::{BackendSettings, EditStore, StoreSettings, sqlite_connect_options};
use sqlx::SqlitePool;
use sqlx::migrate::Migrator;

/// `(issuer, subject, created_at, last_login_at)`: the user row as the tests read it back.
type User = (String, String, String, String);

/// The same row once `disabled_at` exists.
type UserRow = (String, String, String, String, Option<String>);

/// What a store holds after its upgrade.
#[derive(Debug, PartialEq)]
struct After {
    applied: Vec<i64>,
    user: Option<UserRow>,
    sessions: i64,
}

const PRINCIPAL: &str = "upgrade|alice";

/// The first version at which `of_user` exists.
fn user_version(migrator: &Migrator) -> i64 {
    migrator
        .iter()
        .find(|migration| migration.sql.as_str().contains("CREATE TABLE of_user ("))
        .map(|migration| migration.version)
        .expect("a migration creates of_user")
}

/// The latest version.
fn latest_version(migrator: &Migrator) -> i64 {
    migrator
        .iter()
        .next_back()
        .map(|migration| migration.version)
        .expect("a migration")
}

/// The settings the other storage tests open stores with.
fn settings(backend: BackendSettings) -> StoreSettings {
    StoreSettings {
        backend,
        lock_timeout: Duration::from_secs(5),
        probe_timeout: Duration::from_secs(5),
        trino_catalog: None,
    }
}

/// A store upgraded from the version that held `before` holds it still, active, and the upgrade
/// added nothing else.
fn assert_upgraded(after: After, before: User, from: i64, latest: i64) {
    let After {
        applied,
        user,
        sessions,
    } = after;
    assert_eq!(
        applied,
        (1..=latest).collect::<Vec<_>>(),
        "from {from}: applied versions"
    );
    assert_eq!(sessions, 0, "from {from}: browser sessions");
    let (issuer, subject, created_at, last_login_at) = before;
    assert_eq!(
        user,
        Some((issuer, subject, created_at, last_login_at, None)),
        "from {from}: the user row"
    );
}

/// Writes the user row and returns it as it reads back.
async fn sqlite_write_user(pool: &SqlitePool) -> User {
    sqlx::query(
        "INSERT INTO of_user (principal_id, issuer, subject, created_at, last_login_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(PRINCIPAL)
    .bind("https://issuer.example/tenant")
    .bind("alice")
    .bind("2026-01-02T03:04:05.000Z")
    .bind("2026-02-03T04:05:06.000Z")
    .execute(pool)
    .await
    .expect("insert the user");
    sqlx::query_as(
        "SELECT issuer, subject, created_at, last_login_at FROM of_user WHERE principal_id = ?1",
    )
    .bind(PRINCIPAL)
    .fetch_optional(pool)
    .await
    .expect("read the user")
    .expect("the user row")
}

async fn sqlite_after(pool: &SqlitePool) -> After {
    After {
        applied: sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
            .fetch_all(pool)
            .await
            .expect("applied versions"),
        user: sqlx::query_as(
            "SELECT issuer, subject, created_at, last_login_at, disabled_at FROM of_user \
             WHERE principal_id = ?1",
        )
        .bind(PRINCIPAL)
        .fetch_optional(pool)
        .await
        .expect("read the user"),
        sessions: sqlx::query_scalar("SELECT count(*) FROM of_browser_session")
            .fetch_one(pool)
            .await
            .expect("count the sessions"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn sqlite_upgrade_keeps_the_user_row() {
    let migrator = sqlx::migrate!("./migrations/sqlite");
    let latest = latest_version(&migrator);
    for from in user_version(&migrator)..latest {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = Utf8PathBuf::from_path_buf(dir.path().join("edit.db")).expect("utf8 path");
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(sqlite_connect_options(&path))
            .await
            .expect("connect");
        migrator
            .run_to(from, &pool)
            .await
            .expect("migrate to the older version");
        let before = sqlite_write_user(&pool).await;
        migrator
            .run(&pool)
            .await
            .expect("upgrade to the latest version");
        assert_upgraded(sqlite_after(&pool).await, before, from, latest);

        // The service restarts on the upgraded file.
        let store = EditStore::open(settings(BackendSettings::Sqlite { path }))
            .await
            .expect("open the upgraded store");
        store
            .read_audit()
            .shutdown()
            .await
            .expect("drain the audit worker");
        drop(store);
        pool.close().await;
    }
}

#[cfg(feature = "embedded-pg")]
mod pg {
    use super::{After, PRINCIPAL, User, assert_upgraded, latest_version, settings};
    use crate::support::{self, PgTestStore};
    use ontoforge_storage::store::{BackendSettings, EditStore, pg_connect_options};
    use secrecy::SecretString;
    use sqlx::PgPool;
    use sqlx::postgres::PgPoolOptions;

    /// A new schema pair on the server of `server`, not migrated yet, and a pool of one
    /// connection whose `search_path` is the system schema, as the store's own connections have.
    async fn fresh_pair(server: &PgTestStore) -> (PgPool, String, String) {
        let unique = ulid::Ulid::generate().to_string().to_lowercase();
        let schema_edit = format!("of_t_{unique}_edit");
        let schema_sys = format!("of_t_{unique}_sys");
        let options = pg_connect_options(&SecretString::from(server.url().to_owned()), &schema_sys)
            .expect("connect options");
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .expect("connect");
        for schema in [&schema_sys, &schema_edit] {
            sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
                .execute(&pool)
                .await
                .expect("create a schema");
        }
        (pool, schema_edit, schema_sys)
    }

    /// Writes the user row and returns it as it reads back.
    async fn write_user(pool: &PgPool) -> User {
        sqlx::query(
            "INSERT INTO of_user (principal_id, issuer, subject, created_at, last_login_at) \
             VALUES ($1, $2, $3, CAST($4 AS timestamptz), CAST($5 AS timestamptz))",
        )
        .bind(PRINCIPAL)
        .bind("https://issuer.example/tenant")
        .bind("alice")
        .bind("2026-01-02T03:04:05.000Z")
        .bind("2026-02-03T04:05:06.000Z")
        .execute(pool)
        .await
        .expect("insert the user");
        sqlx::query_as(
            "SELECT issuer, subject, CAST(created_at AS text), CAST(last_login_at AS text) \
             FROM of_user WHERE principal_id = $1",
        )
        .bind(PRINCIPAL)
        .fetch_optional(pool)
        .await
        .expect("read the user")
        .expect("the user row")
    }

    async fn after(pool: &PgPool) -> After {
        After {
            applied: sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
                .fetch_all(pool)
                .await
                .expect("applied versions"),
            user: sqlx::query_as(
                "SELECT issuer, subject, CAST(created_at AS text), CAST(last_login_at AS text), \
                 CAST(disabled_at AS text) FROM of_user WHERE principal_id = $1",
            )
            .bind(PRINCIPAL)
            .fetch_optional(pool)
            .await
            .expect("read the user"),
            sessions: sqlx::query_scalar("SELECT count(*) FROM of_browser_session")
                .fetch_one(pool)
                .await
                .expect("count the sessions"),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "needs ONTOFORGE_PG_URL or --features embedded-pg"]
    async fn pg_upgrade_keeps_the_user_row() {
        let migrator = sqlx::migrate!("./migrations/postgres");
        let latest = latest_version(&migrator);
        // Holds the server up; its own schema pair is not used.
        let server = support::pg_store().await;
        for from in latest - 2..latest {
            let (pool, schema_edit, schema_sys) = fresh_pair(&server).await;
            migrator
                .run_to(from, &pool)
                .await
                .expect("migrate to the older version");
            let before = write_user(&pool).await;
            migrator
                .run(&pool)
                .await
                .expect("upgrade to the latest version");
            assert_upgraded(after(&pool).await, before, from, latest);

            // The service restarts on the upgraded schema pair.
            let backend = BackendSettings::Postgres {
                url: SecretString::from(server.url().to_owned()),
                schema_edit,
                schema_sys,
            };
            let store = EditStore::open(settings(backend))
                .await
                .expect("open the upgraded store");
            store
                .read_audit()
                .shutdown()
                .await
                .expect("drain the audit worker");
            drop(store);
            pool.close().await;
        }
    }
}
