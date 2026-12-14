//! The only module through which SQL text reaches a database driver (ADR-0024, T-03-07).
//!
//! All SQL text of this crate is either a `sea-query` product (DDL and DML) or a fixed
//! statement defined in this file. `sqlx` 0.9 refuses dynamic strings unless they are wrapped in
//! `AssertSqlSafe`; this is the only file that does so, and `tests/sql_exit_guard.rs` fails the
//! build when another source file writes SQL text or `AssertSqlSafe`.

use std::collections::BTreeSet;

use sea_query::{
    Alias, Expr, ExprTrait, Func, IntoTableRef, PostgresQueryBuilder, Query, SqliteQueryBuilder,
    TableRef,
};
use sea_query_sqlx::{SqlxBinder, SqlxValues};
use sqlx::postgres::PgRow;
use sqlx::sqlite::SqliteRow;
use sqlx::{AssertSqlSafe, PgPool, Row};

use crate::error::StoreError;
use crate::store::{ActiveDefinition, Backend, Db, WriteTx};

/// A statement built by `sea-query` together with its bound values.
pub(crate) type Built = (String, SqlxValues);

const BEGIN_IMMEDIATE: &str = "BEGIN IMMEDIATE";

pub(crate) const READ_AUDIT_DELETE_SQLITE: &str = "DELETE FROM of_read_audit WHERE at < ?";
pub(crate) const READ_AUDIT_DELETE_POSTGRES: &str = "DELETE FROM of_read_audit WHERE at < $1";
pub(crate) const READ_AUDIT_INSERT_SQLITE: &str = "INSERT INTO of_read_audit (at, request_id, principal, tool, object_type, \
     condition_api_names, effective_roles, sql_sha256, row_count, elapsed_ms, \
     def_version, status) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)";
pub(crate) const READ_AUDIT_INSERT_POSTGRES: &str = "INSERT INTO of_read_audit (at, request_id, principal, tool, object_type, \
     condition_api_names, effective_roles, sql_sha256, row_count, elapsed_ms, \
     def_version, status) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)";

/// The one-row table `of_def_state` that says which definition version is active. A commit reads
/// it `FOR SHARE` (the fence), a switch updates it.
pub(crate) const STATE_TABLE: &str = "of_def_state";
const VERSION_TABLE: &str = "of_def_version";

/// Builds `stmt` for the dialect of the transaction.
pub(crate) fn build<S: SqlxBinder>(stmt: &S, tx: &WriteTx<'_>) -> Built {
    match tx {
        WriteTx::Sqlite(_) => stmt.build_sqlx(SqliteQueryBuilder),
        WriteTx::Postgres { .. } => stmt.build_sqlx(PostgresQueryBuilder),
    }
}

/// Creates the PostgreSQL schema `name` unless it exists. The name is quoted.
pub(crate) async fn create_schema(pool: &PgPool, name: &str) -> Result<(), StoreError> {
    let sql = format!(
        "CREATE SCHEMA IF NOT EXISTS \"{}\"",
        name.replace('"', "\"\"")
    );
    sqlx::query(AssertSqlSafe(sql))
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|e| StoreError::from_sqlx(&e))
}

/// Starts a write transaction. SQLite takes the write lock immediately.
pub(crate) async fn begin_write(db: &Db) -> Result<WriteTx<'_>, StoreError> {
    match db {
        Db::Sqlite(pool) => pool
            .begin_with(BEGIN_IMMEDIATE)
            .await
            .map(WriteTx::Sqlite)
            .map_err(|e| StoreError::from_sqlx(&e)),
        Db::Postgres { pool, schema_edit } => pool
            .begin()
            .await
            .map(|tx| WriteTx::Postgres {
                tx,
                schema_edit: schema_edit.clone(),
            })
            .map_err(|e| StoreError::from_sqlx(&e)),
    }
}

/// Builds `stmt` for `backend`.
pub(crate) fn build_for<S: SqlxBinder>(stmt: &S, backend: Backend) -> Built {
    match backend {
        Backend::Sqlite => stmt.build_sqlx(SqliteQueryBuilder),
        Backend::Postgres => stmt.build_sqlx(PostgresQueryBuilder),
    }
}

/// An edit table (or any table of the edit schema): qualified on PostgreSQL, bare on SQLite.
pub(crate) fn edit_table(schema: Option<&str>, table: &str) -> TableRef {
    match schema {
        Some(schema) => (Alias::new(schema), Alias::new(table)).into_table_ref(),
        None => Alias::new(table).into_table_ref(),
    }
}

/// `value` as a typed literal: on PostgreSQL `CAST(value AS pg_type)`, on SQLite the text itself.
/// PostgreSQL types these columns `jsonb`, `timestamptz`, `numeric(p, s)` and so on; the values
/// travel as text and are cast there.
pub(crate) fn typed_text(backend: Backend, value: &str, pg_type: &str) -> Expr {
    let expr = Expr::val(value.to_owned());
    match backend {
        Backend::Postgres => expr.cast_as(Alias::new(pg_type)),
        Backend::Sqlite => expr,
    }
}

/// UTC with milliseconds, the one timestamp text of the edit log and the typed edit tables.
const PG_TIMESTAMP_TEXT: &str = r#"'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'"#;

/// A `timestamptz` column as `YYYY-MM-DDTHH:MM:SS.fffZ` text. SQLite holds the text already.
pub(crate) fn timestamp_text(backend: Backend, column: &str) -> Expr {
    match backend {
        Backend::Postgres => Expr::cust_with_expr(
            format!("to_char($1 AT TIME ZONE 'UTC', {PG_TIMESTAMP_TEXT})"),
            Expr::col(Alias::new(column)),
        ),
        Backend::Sqlite => Expr::col(Alias::new(column)),
    }
}

/// A column read as text: `jsonb`, `numeric` and `date` are cast on PostgreSQL, SQLite text is
/// read as it is.
pub(crate) fn column_text(backend: Backend, column: &str) -> Expr {
    let expr = Expr::col(Alias::new(column));
    match backend {
        Backend::Postgres => expr.cast_as(Alias::new("text")),
        Backend::Sqlite => expr,
    }
}

/// A PostgreSQL array column read as `text[]`. Timestamps are rendered in UTC with
/// milliseconds, so the text does not depend on the session time zone.
pub(crate) fn array_text(column: &str, timestamps: bool) -> Expr {
    if timestamps {
        Expr::cust_with_expr(
            format!(
                "ARRAY(SELECT to_char(x AT TIME ZONE 'UTC', {PG_TIMESTAMP_TEXT}) FROM unnest($1) AS x)"
            ),
            Expr::col(Alias::new(column)),
        )
    } else {
        Expr::col(Alias::new(column)).cast_as(Alias::new("text[]"))
    }
}

/// How to read one column of a row of a typed edit table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CellKind {
    Bool,
    Int16,
    Int32,
    Int64,
    Float32,
    Float64,
    Text,
    TextArray,
}

/// A column value without a driver type. SQLite holds arrays as JSON text, so there they come
/// back as `Text`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Cell {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    TextArray(Vec<String>),
}

/// The first row of a built query as cells, `None` when there is no row.
pub(crate) async fn fetch_cells(
    tx: &mut WriteTx<'_>,
    (sql, values): Built,
    kinds: &[CellKind],
) -> Result<Option<Vec<Cell>>, StoreError> {
    match tx {
        WriteTx::Sqlite(t) => {
            let row = sqlx::query_with(AssertSqlSafe(sql), values)
                .fetch_optional(&mut **t)
                .await
                .map_err(|e| StoreError::from_sqlx(&e))?;
            row.map(|row| sqlite_cells(&row, kinds)).transpose()
        }
        WriteTx::Postgres { tx, .. } => {
            let row = sqlx::query_with(AssertSqlSafe(sql), values)
                .fetch_optional(&mut **tx)
                .await
                .map_err(|e| StoreError::from_sqlx(&e))?;
            row.map(|row| pg_cells(&row, kinds)).transpose()
        }
    }
}

/// Every row of a bounded read-only query through the pool.
pub(crate) async fn fetch_all_cells_read(
    db: &Db,
    (sql, values): Built,
    kinds: &[CellKind],
) -> Result<Vec<Vec<Cell>>, StoreError> {
    match db {
        Db::Sqlite(pool) => sqlx::query_with(AssertSqlSafe(sql), values)
            .fetch_all(pool)
            .await
            .map_err(|e| StoreError::from_sqlx(&e))?
            .iter()
            .map(|row| sqlite_cells(row, kinds))
            .collect(),
        Db::Postgres { pool, .. } => sqlx::query_with(AssertSqlSafe(sql), values)
            .fetch_all(pool)
            .await
            .map_err(|e| StoreError::from_sqlx(&e))?
            .iter()
            .map(|row| pg_cells(row, kinds))
            .collect(),
    }
}

fn sqlite_cells(row: &SqliteRow, kinds: &[CellKind]) -> Result<Vec<Cell>, StoreError> {
    let fail = |e: &sqlx::Error| StoreError::from_sqlx(e);
    kinds
        .iter()
        .enumerate()
        .map(|(i, kind)| {
            Ok(match kind {
                CellKind::Bool => row
                    .try_get::<Option<bool>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, Cell::Bool),
                CellKind::Int16 | CellKind::Int32 | CellKind::Int64 => row
                    .try_get::<Option<i64>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, Cell::Int),
                CellKind::Float32 | CellKind::Float64 => row
                    .try_get::<Option<f64>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, Cell::Float),
                CellKind::Text | CellKind::TextArray => row
                    .try_get::<Option<String>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, Cell::Text),
            })
        })
        .collect()
}

fn pg_cells(row: &PgRow, kinds: &[CellKind]) -> Result<Vec<Cell>, StoreError> {
    let fail = |e: &sqlx::Error| StoreError::from_sqlx(e);
    kinds
        .iter()
        .enumerate()
        .map(|(i, kind)| {
            Ok(match kind {
                CellKind::Bool => row
                    .try_get::<Option<bool>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, Cell::Bool),
                CellKind::Int16 => row
                    .try_get::<Option<i16>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, |v| Cell::Int(v.into())),
                CellKind::Int32 => row
                    .try_get::<Option<i32>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, |v| Cell::Int(v.into())),
                CellKind::Int64 => row
                    .try_get::<Option<i64>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, Cell::Int),
                CellKind::Float32 => row
                    .try_get::<Option<f32>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, |v| Cell::Float(v.into())),
                CellKind::Float64 => row
                    .try_get::<Option<f64>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, Cell::Float),
                CellKind::Text => row
                    .try_get::<Option<String>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, Cell::Text),
                CellKind::TextArray => row
                    .try_get::<Option<Vec<String>>, _>(i)
                    .map_err(|e| fail(&e))?
                    .map_or(Cell::Null, Cell::TextArray),
            })
        })
        .collect()
}

/// Every row of a built query, decoded into `O` (a tuple of plain types).
pub(crate) async fn fetch_all_as<O>(db: &Db, (sql, values): Built) -> Result<Vec<O>, StoreError>
where
    O: for<'r> sqlx::FromRow<'r, SqliteRow> + for<'r> sqlx::FromRow<'r, PgRow> + Send + Unpin,
{
    match db {
        Db::Sqlite(pool) => {
            sqlx::query_as_with::<_, O, _>(AssertSqlSafe(sql), values)
                .fetch_all(pool)
                .await
        }
        Db::Postgres { pool, .. } => {
            sqlx::query_as_with::<_, O, _>(AssertSqlSafe(sql), values)
                .fetch_all(pool)
                .await
        }
    }
    .map_err(|e| StoreError::from_sqlx(&e))
}

/// Rolls the transaction back. A failed rollback is ignored: the connection is discarded then.
pub(crate) async fn rollback(tx: WriteTx<'_>) {
    match tx {
        WriteTx::Sqlite(t) => drop(t.rollback().await),
        WriteTx::Postgres { tx, .. } => drop(tx.rollback().await),
    }
}

pub(crate) async fn commit(tx: WriteTx<'_>) -> Result<(), StoreError> {
    match tx {
        WriteTx::Sqlite(t) => t.commit().await.map_err(|e| StoreError::from_sqlx(&e)),
        WriteTx::Postgres { tx, .. } => tx.commit().await.map_err(|e| StoreError::from_sqlx(&e)),
    }
}

/// Runs one DDL statement.
pub(crate) async fn execute_ddl(tx: &mut WriteTx<'_>, sql: &str) -> Result<(), StoreError> {
    match tx {
        WriteTx::Sqlite(t) => sqlx::query(AssertSqlSafe(sql.to_owned()))
            .execute(&mut **t)
            .await
            .map(|_| ())
            .map_err(|e| StoreError::from_sqlx(&e)),
        WriteTx::Postgres { tx, .. } => sqlx::query(AssertSqlSafe(sql.to_owned()))
            .execute(&mut **tx)
            .await
            .map(|_| ())
            .map_err(|e| StoreError::from_sqlx(&e)),
    }
}

/// The column names of `table` (of `schema` on PostgreSQL), empty when the table does not exist.
pub(crate) async fn table_columns(
    tx: &mut WriteTx<'_>,
    schema: Option<&str>,
    table: &str,
) -> Result<Vec<String>, StoreError> {
    match tx {
        WriteTx::Sqlite(t) => {
            // `PRAGMA` cannot bind a name, so the name is quoted. Names come from apiNames and
            // never hold a quote; the doubling is for a name that does.
            let sql = format!("PRAGMA table_info(\"{}\")", table.replace('"', "\"\""));
            let rows = sqlx::query(AssertSqlSafe(sql))
                .fetch_all(&mut **t)
                .await
                .map_err(|e| StoreError::from_sqlx(&e))?;
            rows.iter()
                .map(|row| {
                    row.try_get::<String, _>("name")
                        .map_err(|e| StoreError::from_sqlx(&e))
                })
                .collect()
        }
        WriteTx::Postgres { tx, .. } => {
            // The information schema columns are domain typed; casting keeps sqlx's type check
            // and the comparison with the bound text simple.
            let text = |column: &str| Expr::col(Alias::new(column)).cast_as(Alias::new("text"));
            let (sql, values) = Query::select()
                .expr(text("column_name"))
                .from((Alias::new("information_schema"), Alias::new("columns")))
                .and_where(text("table_schema").eq(schema.unwrap_or_default()))
                .and_where(text("table_name").eq(table))
                .build_sqlx(PostgresQueryBuilder);
            sqlx::query_scalar_with::<_, String, _>(AssertSqlSafe(sql), values)
                .fetch_all(&mut **tx)
                .await
                .map_err(|e| StoreError::from_sqlx(&e))
        }
    }
}

/// Runs a built statement and returns the number of affected rows.
pub(crate) async fn execute_built(
    tx: &mut WriteTx<'_>,
    (sql, values): Built,
) -> Result<u64, StoreError> {
    match tx {
        WriteTx::Sqlite(t) => sqlx::query_with(AssertSqlSafe(sql), values)
            .execute(&mut **t)
            .await
            .map(|done| done.rows_affected())
            .map_err(|e| StoreError::from_sqlx(&e)),
        WriteTx::Postgres { tx, .. } => sqlx::query_with(AssertSqlSafe(sql), values)
            .execute(&mut **tx)
            .await
            .map(|done| done.rows_affected())
            .map_err(|e| StoreError::from_sqlx(&e)),
    }
}

/// Runs a built statement that returns one nullable integer.
pub(crate) async fn fetch_scalar_i64(
    tx: &mut WriteTx<'_>,
    (sql, values): Built,
) -> Result<Option<i64>, StoreError> {
    match tx {
        WriteTx::Sqlite(t) => {
            sqlx::query_scalar_with::<_, Option<i64>, _>(AssertSqlSafe(sql), values)
                .fetch_one(&mut **t)
                .await
                .map_err(|e| StoreError::from_sqlx(&e))
        }
        WriteTx::Postgres { tx, .. } => {
            sqlx::query_scalar_with::<_, Option<i64>, _>(AssertSqlSafe(sql), values)
                .fetch_one(&mut **tx)
                .await
                .map_err(|e| StoreError::from_sqlx(&e))
        }
    }
}

/// Every row of a built query as cells, in order.
pub(crate) async fn fetch_all_cells(
    tx: &mut WriteTx<'_>,
    (sql, values): Built,
    kinds: &[CellKind],
) -> Result<Vec<Vec<Cell>>, StoreError> {
    match tx {
        WriteTx::Sqlite(t) => {
            let rows = sqlx::query_with(AssertSqlSafe(sql), values)
                .fetch_all(&mut **t)
                .await
                .map_err(|e| StoreError::from_sqlx(&e))?;
            rows.iter().map(|row| sqlite_cells(row, kinds)).collect()
        }
        WriteTx::Postgres { tx, .. } => {
            let rows = sqlx::query_with(AssertSqlSafe(sql), values)
                .fetch_all(&mut **tx)
                .await
                .map_err(|e| StoreError::from_sqlx(&e))?;
            rows.iter().map(|row| pg_cells(row, kinds)).collect()
        }
    }
}

/// The names of the indexes that exist: those of the SQLite database, or those of the edit schema
/// on PostgreSQL.
pub(crate) async fn existing_index_names(
    tx: &mut WriteTx<'_>,
) -> Result<BTreeSet<String>, StoreError> {
    let select = match tx.schema_edit() {
        Some(schema) => {
            let text = |column: &str| Expr::col(Alias::new(column)).cast_as(Alias::new("text"));
            Query::select()
                .expr(text("indexname"))
                .from((Alias::new("pg_catalog"), Alias::new("pg_indexes")))
                .and_where(text("schemaname").eq(schema))
                .to_owned()
        }
        None => Query::select()
            .column(Alias::new("name"))
            .from(Alias::new("sqlite_master"))
            .and_where(Expr::col(Alias::new("type")).eq("index"))
            .to_owned(),
    };
    let built = build(&select, tx);
    let rows = fetch_all_cells(tx, built, &[CellKind::Text]).await?;
    Ok(rows
        .into_iter()
        .filter_map(|row| match row.into_iter().next() {
            Some(Cell::Text(name)) => Some(name),
            _ => None,
        })
        .collect())
}

/// Base of the lock key shared by everything that changes the definition or what hangs off it
/// (`reload`, `migrate` and `scope apply`). The bytes spell `ontoforg`. See
/// [`crate::store::definition_lock_key`].
pub(crate) const DEFINITION_LOCK_BASE: i64 = 0x6f6e_746f_666f_7267;

/// `SET LOCAL lock_timeout`: a statement of this transaction that waits longer than `ms`
/// milliseconds for a lock fails. PostgreSQL only; SQLite waits as long as `busy_timeout` says.
pub(crate) async fn set_local_lock_timeout(
    tx: &mut WriteTx<'_>,
    ms: u64,
) -> Result<(), StoreError> {
    match tx {
        WriteTx::Sqlite(_) => Ok(()),
        WriteTx::Postgres { tx, .. } => {
            // `SET` cannot bind a value; `ms` is an integer, so the text cannot carry anything else.
            sqlx::query(AssertSqlSafe(format!("SET LOCAL lock_timeout = '{ms}ms'")))
                .execute(&mut **tx)
                .await
                .map(|_| ())
                .map_err(|e| StoreError::from_sqlx(&e))
        }
    }
}

/// Takes the transaction-scoped advisory lock of the definition changes of this store (released at
/// commit or rollback). PostgreSQL only; SQLite's `BEGIN IMMEDIATE` already serializes writers.
pub(crate) async fn advisory_xact_lock(tx: &mut WriteTx<'_>) -> Result<(), StoreError> {
    match tx {
        WriteTx::Sqlite(_) => Ok(()),
        WriteTx::Postgres { tx, schema_edit } => sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(crate::store::definition_lock_key(schema_edit))
            .execute(&mut **tx)
            .await
            .map(|_| ())
            .map_err(|e| StoreError::from_sqlx(&e)),
    }
}

/// The definition version to give the next definition.
pub(crate) async fn next_def_version(tx: &mut WriteTx<'_>) -> Result<i64, StoreError> {
    let select = Query::select()
        .expr(Func::max(Expr::col(Alias::new("def_version"))))
        .from(Alias::new(VERSION_TABLE))
        .to_owned();
    let built = build(&select, tx);
    Ok(fetch_scalar_i64(tx, built).await?.unwrap_or(0) + 1)
}

/// Marks the active definition as superseded.
pub(crate) async fn supersede_active(tx: &mut WriteTx<'_>) -> Result<(), StoreError> {
    set_status(tx, "active", "superseded", None)
        .await
        .map(|_| ())
}

/// Moves every definition version in status `from` (but `keep`) to status `to`; returns how many
/// rows moved.
async fn set_status(
    tx: &mut WriteTx<'_>,
    from: &str,
    to: &str,
    keep: Option<i64>,
) -> Result<u64, StoreError> {
    let mut update = Query::update()
        .table(Alias::new(VERSION_TABLE))
        .value(Alias::new("status"), to)
        .and_where(Expr::col(Alias::new("status")).eq(from))
        .to_owned();
    if let Some(keep) = keep {
        update.and_where(Expr::col(Alias::new("def_version")).ne(keep));
    }
    let built = build(&update, tx);
    execute_built(tx, built).await
}

/// Marks every pending definition version but `keep` as superseded: a pending version that a
/// later reload replaces (or that the reload itself reuses, `keep`) must not pile up.
pub(crate) async fn supersede_pending_except(
    tx: &mut WriteTx<'_>,
    keep: Option<i64>,
) -> Result<(), StoreError> {
    set_status(tx, "pending", "superseded", keep)
        .await
        .map(|_| ())
}

/// The definition versions with status `pending`, newest first.
pub(crate) async fn pending_definitions(
    tx: &mut WriteTx<'_>,
) -> Result<Vec<ActiveDefinition>, StoreError> {
    let backend = tx.backend();
    let select = Query::select()
        .column(Alias::new("def_version"))
        .expr(column_text(backend, "ontology_json"))
        .expr(column_text(backend, "physical_json"))
        .from(Alias::new(VERSION_TABLE))
        .and_where(Expr::col(Alias::new("status")).eq("pending"))
        .order_by(Alias::new("def_version"), sea_query::Order::Desc)
        .to_owned();
    let built = build(&select, tx);
    let rows = fetch_all_cells(
        tx,
        built,
        &[CellKind::Int64, CellKind::Text, CellKind::Text],
    )
    .await?;
    rows.iter()
        .map(|row| match row.as_slice() {
            [
                Cell::Int(version),
                Cell::Text(ontology_json),
                Cell::Text(physical_json),
            ] => parse_definition(*version, ontology_json, physical_json),
            _ => Err(StoreError::Corrupt(
                "a definition version row has the wrong shape".to_owned(),
            )),
        })
        .collect()
}

/// The JSON documents and the time of a definition version that `insert_pending_definition`
/// stores.
pub(crate) struct DefinitionRecord<'a> {
    pub(crate) ontology_json: &'a str,
    pub(crate) physical_json: &'a str,
    /// The steps `migrate` ran to get here, `None` for a `reload`.
    pub(crate) migration_json: Option<&'a str>,
    pub(crate) now: &'a str,
}

/// `value` as text for a `jsonb` / `timestamptz` column: cast on PostgreSQL, as it is on SQLite.
fn typed_column(postgres: bool, value: &str, ty: &str) -> Expr {
    let expr = Expr::val(value.to_owned());
    if postgres {
        expr.cast_as(Alias::new(ty))
    } else {
        expr
    }
}

/// Stores `version` with status `pending`. `of_def_state` still points at the previous version:
/// nothing but the bookkeeping changes until [`activate_definition`].
pub(crate) async fn insert_pending_definition(
    tx: &mut WriteTx<'_>,
    version: i64,
    record: &DefinitionRecord<'_>,
) -> Result<(), StoreError> {
    // PostgreSQL types these columns `jsonb` and `timestamptz`; the values travel as text and
    // are cast there. SQLite stores the text as it is.
    let postgres = tx.backend() == Backend::Postgres;
    let typed = |value: &str, ty: &str| typed_column(postgres, value, ty);
    let mut columns = vec![
        Alias::new("def_version"),
        Alias::new("status"),
        Alias::new("ontology_json"),
        Alias::new("physical_json"),
        Alias::new("created_at"),
    ];
    let mut values: Vec<Expr> = vec![
        version.into(),
        "pending".into(),
        typed(record.ontology_json, "jsonb"),
        typed(record.physical_json, "jsonb"),
        typed(record.now, "timestamptz"),
    ];
    if let Some(migration_json) = record.migration_json {
        columns.push(Alias::new("migration_json"));
        values.push(typed(migration_json, "jsonb"));
    }
    let insert = Query::insert()
        .into_table(Alias::new(VERSION_TABLE))
        .columns(columns)
        .values_panic(values)
        .to_owned();
    let built = build(&insert, tx);
    execute_built(tx, built).await.map(|_| ())
}

/// Makes the pending `version` the active definition: the previous one is superseded, `version`
/// becomes `active` and `of_def_state` points at it. The state row is updated last, so it is
/// locked for as short a time as the transaction allows.
pub(crate) async fn activate_definition(
    tx: &mut WriteTx<'_>,
    version: i64,
    now: &str,
) -> Result<(), StoreError> {
    let postgres = tx.backend() == Backend::Postgres;
    supersede_active(tx).await?;
    let activate = Query::update()
        .table(Alias::new(VERSION_TABLE))
        .value(Alias::new("status"), "active")
        .value(
            Alias::new("activated_at"),
            typed_column(postgres, now, "timestamptz"),
        )
        .and_where(Expr::col(Alias::new("def_version")).eq(version))
        .and_where(Expr::col(Alias::new("status")).eq("pending"))
        .to_owned();
    let built = build(&activate, tx);
    if execute_built(tx, built).await? != 1 {
        return Err(StoreError::Corrupt(format!(
            "definition version {version} is not pending, so it cannot become active"
        )));
    }

    let state = Query::update()
        .table(Alias::new(STATE_TABLE))
        .value(Alias::new("active_def_version"), version)
        .and_where(Expr::col(Alias::new("id")).eq(1))
        .to_owned();
    let built = build(&state, tx);
    execute_built(tx, built).await.map(|_| ())
}

/// Reads the active version number and keeps the state row locked until the transaction ends
/// (`FOR UPDATE` on PostgreSQL; on SQLite the transaction holds the write lock already). A
/// switch that runs DDL takes this lock before the DDL: a commit holds the state row (the fence)
/// while it waits for table locks, so a DDL that held a table lock and then asked for the state
/// row would deadlock with it. Asking first makes the switch wait for the commits in flight and
/// holds later commits at their first statement instead.
pub(crate) async fn lock_def_state(tx: &mut WriteTx<'_>) -> Result<i64, StoreError> {
    let select = Query::select()
        .column(Alias::new("active_def_version"))
        .from(Alias::new(STATE_TABLE))
        .lock(sea_query::LockType::Update)
        .to_owned();
    let built = build(&select, tx);
    Ok(fetch_scalar_i64(tx, built).await?.unwrap_or(0))
}

/// Reads the active definition, `None` before the first reload.
pub(crate) async fn read_active_definition(
    db: &Db,
) -> Result<Option<ActiveDefinition>, StoreError> {
    let postgres = matches!(db, Db::Postgres { .. });
    let build = |stmt: &sea_query::SelectStatement| {
        if postgres {
            stmt.build_sqlx(PostgresQueryBuilder)
        } else {
            stmt.build_sqlx(SqliteQueryBuilder)
        }
    };
    let (sql, values) = build(
        Query::select()
            .column(Alias::new("active_def_version"))
            .from(Alias::new(STATE_TABLE)),
    );
    let version: i64 = match db {
        Db::Sqlite(pool) => {
            sqlx::query_scalar_with(AssertSqlSafe(sql), values)
                .fetch_one(pool)
                .await
        }
        Db::Postgres { pool, .. } => {
            sqlx::query_scalar_with(AssertSqlSafe(sql), values)
                .fetch_one(pool)
                .await
        }
    }
    .map_err(|e| StoreError::from_sqlx(&e))?;
    if version == 0 {
        return Ok(None);
    }
    // `jsonb` columns are read as text.
    let as_text = |column: &str| {
        let expr = Expr::col(Alias::new(column));
        if postgres {
            expr.cast_as(Alias::new("text"))
        } else {
            expr
        }
    };
    let (sql, values) = build(
        Query::select()
            .expr(as_text("ontology_json"))
            .expr(as_text("physical_json"))
            .from(Alias::new(VERSION_TABLE))
            .and_where(Expr::col(Alias::new("def_version")).eq(version)),
    );
    let row: Option<(String, String)> = match db {
        Db::Sqlite(pool) => {
            sqlx::query_as_with(AssertSqlSafe(sql), values)
                .fetch_optional(pool)
                .await
        }
        Db::Postgres { pool, .. } => {
            sqlx::query_as_with(AssertSqlSafe(sql), values)
                .fetch_optional(pool)
                .await
        }
    }
    .map_err(|e| StoreError::from_sqlx(&e))?;
    let (ontology_json, physical_json) = row.ok_or_else(|| missing_version(version))?;
    parse_definition(version, &ontology_json, &physical_json).map(Some)
}

fn missing_version(version: i64) -> StoreError {
    StoreError::Corrupt(format!(
        "of_def_state points at definition version {version}, which does not exist"
    ))
}

fn parse_definition(
    version: i64,
    ontology_json: &str,
    physical_json: &str,
) -> Result<ActiveDefinition, StoreError> {
    let corrupt = |what: &str, e: serde_json::Error| {
        StoreError::Corrupt(format!(
            "definition version {version}: cannot read {what}: {e}"
        ))
    };
    Ok(ActiveDefinition {
        def_version: version,
        ontology: serde_json::from_str(ontology_json).map_err(|e| corrupt("ontology_json", e))?,
        physical: serde_json::from_str(physical_json).map_err(|e| corrupt("physical_json", e))?,
    })
}

/// Reads the active definition inside the write transaction `tx`, `None` before the first
/// reload. `migrate` plans against what it reads here, so the plan it compares with the reviewed
/// one is the plan of the definition it is about to change.
pub(crate) async fn read_active_definition_in(
    tx: &mut WriteTx<'_>,
) -> Result<Option<ActiveDefinition>, StoreError> {
    let version = read_active_version_in(tx).await?;
    if version == 0 {
        return Ok(None);
    }
    read_definition_in(tx, version).await.map(Some)
}

/// `of_def_state.active_def_version` as the transaction `tx` sees it, 0 before the first reload.
pub(crate) async fn read_active_version_in(tx: &mut WriteTx<'_>) -> Result<i64, StoreError> {
    let select = Query::select()
        .column(Alias::new("active_def_version"))
        .from(Alias::new(STATE_TABLE))
        .to_owned();
    let built = build(&select, tx);
    Ok(fetch_scalar_i64(tx, built).await?.unwrap_or(0))
}

/// The definition `version`, whatever its status, read inside the transaction `tx`.
pub(crate) async fn read_definition_in(
    tx: &mut WriteTx<'_>,
    version: i64,
) -> Result<ActiveDefinition, StoreError> {
    // `jsonb` columns are read as text.
    let backend = tx.backend();
    let select = Query::select()
        .expr(column_text(backend, "ontology_json"))
        .expr(column_text(backend, "physical_json"))
        .from(Alias::new(VERSION_TABLE))
        .and_where(Expr::col(Alias::new("def_version")).eq(version))
        .to_owned();
    let built = build(&select, tx);
    let cells = fetch_cells(tx, built, &[CellKind::Text, CellKind::Text])
        .await?
        .ok_or_else(|| missing_version(version))?;
    let [Cell::Text(ontology_json), Cell::Text(physical_json)] = cells.as_slice() else {
        return Err(missing_version(version));
    };
    parse_definition(version, ontology_json, physical_json)
}

// ---------------------------------------------------------------------------
// Session-only gateway (ADR-0033): REPEATABLE READ on PostgreSQL, IMMEDIATE on
// SQLite, raw `sqlx::Error` retained until static classification by the caller.
// These helpers never lose SQLSTATE through `StoreError` first, and they do not
// change the behavior of `begin_write`/`commit` or their existing callers.
// ---------------------------------------------------------------------------

const BEGIN_REPEATABLE_READ: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ";

/// Starts a session write transaction. PostgreSQL uses
/// `BEGIN ISOLATION LEVEL REPEATABLE READ`; SQLite uses `BEGIN IMMEDIATE`.
///
/// # Errors
/// The raw `sqlx::Error`; SQLSTATE classification stays with the caller.
pub(crate) async fn begin_session_write(db: &Db) -> Result<WriteTx<'_>, sqlx::Error> {
    match db {
        Db::Sqlite(pool) => pool.begin_with(BEGIN_IMMEDIATE).await.map(WriteTx::Sqlite),
        Db::Postgres { pool, schema_edit } => {
            pool.begin_with(BEGIN_REPEATABLE_READ)
                .await
                .map(|tx| WriteTx::Postgres {
                    tx,
                    schema_edit: schema_edit.clone(),
                })
        }
    }
}

/// `SET LOCAL lock_timeout` for a session transaction; no-op on SQLite.
///
/// # Errors
/// The raw `sqlx::Error`.
pub(crate) async fn set_session_lock_timeout(
    tx: &mut WriteTx<'_>,
    ms: u64,
) -> Result<(), sqlx::Error> {
    match tx {
        WriteTx::Sqlite(_) => Ok(()),
        WriteTx::Postgres { tx, .. } => {
            sqlx::query(AssertSqlSafe(format!("SET LOCAL lock_timeout = '{ms}ms'")))
                .execute(&mut **tx)
                .await
                .map(|_| ())
        }
    }
}

/// Executes a built `sea-query` statement inside a session transaction and
/// returns the affected row count.
///
/// # Errors
/// The raw `sqlx::Error`.
pub(crate) async fn execute_session(
    tx: &mut WriteTx<'_>,
    built: Built,
) -> Result<u64, sqlx::Error> {
    let (sql, values) = built;
    match tx {
        WriteTx::Sqlite(t) => sqlx::query_with::<sqlx::Sqlite, _>(AssertSqlSafe(sql), values)
            .execute(&mut **t)
            .await
            .map(|r| r.rows_affected()),
        WriteTx::Postgres { tx, .. } => {
            sqlx::query_with::<sqlx::Postgres, _>(AssertSqlSafe(sql), values)
                .execute(&mut **tx)
                .await
                .map(|r| r.rows_affected())
        }
    }
}

/// A bounded `of_browser_session` projection for restore: binary fields are
/// `Option` because a corrupt/out-of-bounds column projects NULL rather than
/// an unbounded native payload.
pub(crate) struct BoundedSessionRow {
    pub(crate) principal: Option<Vec<u8>>,
    pub(crate) generation: Option<Vec<u8>>,
    pub(crate) revision: Option<Vec<u8>>,
    pub(crate) created_at: Option<i64>,
    pub(crate) absolute_expires_at: Option<i64>,
    pub(crate) last_activity_at: Option<i64>,
    pub(crate) idle_expires_at: Option<i64>,
    pub(crate) identity_expires_at: Option<i64>,
    pub(crate) revoked: bool,
    pub(crate) snapshot: Option<Vec<u8>>,
}

const SESSION_LOAD_SQLITE: &str = "SELECT \
 CASE WHEN typeof(principal_id)='blob' AND length(principal_id) BETWEEN 3 AND 8193 \
      THEN principal_id ELSE NULL END AS principal_id, \
 CASE WHEN typeof(generation)='blob' AND length(generation)=8 \
      THEN generation ELSE NULL END AS generation, \
 CASE WHEN typeof(revision)='blob' AND length(revision)=8 \
      THEN revision ELSE NULL END AS revision, \
 CASE WHEN typeof(created_at)='integer' THEN created_at ELSE NULL END AS created_at, \
 CASE WHEN typeof(absolute_expires_at)='integer' \
      THEN absolute_expires_at ELSE NULL END AS absolute_expires_at, \
 CASE WHEN typeof(last_activity_at)='integer' \
      THEN last_activity_at ELSE NULL END AS last_activity_at, \
 CASE WHEN typeof(idle_expires_at)='integer' \
      THEN idle_expires_at ELSE NULL END AS idle_expires_at, \
 CASE WHEN typeof(identity_expires_at)='integer' \
      THEN identity_expires_at ELSE NULL END AS identity_expires_at, \
 revoked_at IS NOT NULL AS revoked, \
 CASE WHEN revoked_at IS NULL AND typeof(snapshot)='blob' \
           AND length(snapshot) BETWEEN 1 AND 262254 \
      THEN snapshot ELSE NULL END AS snapshot \
 FROM of_browser_session WHERE session_id_hash=?1 LIMIT 1";

const SESSION_LOAD_PG: &str = "SELECT \
 CASE WHEN octet_length(principal_id) BETWEEN 3 AND 8193 \
      THEN principal_id ELSE NULL END AS principal_id, \
 CASE WHEN octet_length(generation)=8 THEN generation ELSE NULL END AS generation, \
 CASE WHEN octet_length(revision)=8 THEN revision ELSE NULL END AS revision, \
 created_at, absolute_expires_at, last_activity_at, idle_expires_at, \
 identity_expires_at, \
 revoked_at IS NOT NULL AS revoked, \
 CASE WHEN revoked_at IS NULL AND octet_length(snapshot) BETWEEN 1 AND 262254 \
      THEN snapshot ELSE NULL END AS snapshot \
 FROM of_browser_session WHERE session_id_hash=$1 LIMIT 1 FOR UPDATE";

/// Loads at most one bounded session row for restore/touch. PostgreSQL takes
/// a `FOR UPDATE` row lock; the SQLite `BEGIN IMMEDIATE` writer reservation
/// already serializes mutations.
///
/// # Errors
/// The raw `sqlx::Error`; SQLSTATE classification stays with the caller.
pub(crate) async fn load_session_for_update(
    tx: &mut WriteTx<'_>,
    digest: &[u8; 32],
) -> Result<Option<BoundedSessionRow>, sqlx::Error> {
    let row = match tx {
        WriteTx::Sqlite(t) => sqlx::query(AssertSqlSafe(SESSION_LOAD_SQLITE))
            .bind(digest.as_slice())
            .fetch_optional(&mut **t)
            .await?
            .map(|r| bounded_session_row(&r))
            .transpose()?,
        WriteTx::Postgres { tx, .. } => sqlx::query(AssertSqlSafe(SESSION_LOAD_PG))
            .bind(digest.as_slice())
            .fetch_optional(&mut **tx)
            .await?
            .map(|r| bounded_session_row(&r))
            .transpose()?,
    };
    Ok(row)
}

/// A bounded `of_browser_session` projection for revocation: only the
/// guarded-write metadata, never principal, lifetime, snapshot or key data.
pub(crate) struct RevocationRow {
    pub(crate) generation: Option<Vec<u8>>,
    pub(crate) revision: Option<Vec<u8>>,
    pub(crate) revoked: bool,
}

const REVOCATION_LOAD_SQLITE: &str = "SELECT \
 CASE WHEN typeof(generation)='blob' AND length(generation)=8 \
      THEN generation ELSE NULL END AS generation, \
 CASE WHEN typeof(revision)='blob' AND length(revision)=8 \
      THEN revision ELSE NULL END AS revision, \
 revoked_at IS NOT NULL AS revoked \
 FROM of_browser_session WHERE session_id_hash=?1 LIMIT 1";

const REVOCATION_LOAD_PG: &str = "SELECT \
 CASE WHEN octet_length(generation)=8 THEN generation ELSE NULL END AS generation, \
 CASE WHEN octet_length(revision)=8 THEN revision ELSE NULL END AS revision, \
 revoked_at IS NOT NULL AS revoked \
 FROM of_browser_session WHERE session_id_hash=$1 LIMIT 1 FOR UPDATE";

/// Loads at most one bounded revocation-metadata row. PostgreSQL takes a
/// `FOR UPDATE` row lock; the SQLite `BEGIN IMMEDIATE` writer reservation
/// already serializes mutations.
///
/// # Errors
/// The raw `sqlx::Error`; SQLSTATE classification stays with the caller.
pub(crate) async fn load_revocation_for_update(
    tx: &mut WriteTx<'_>,
    digest: &[u8; 32],
) -> Result<Option<RevocationRow>, sqlx::Error> {
    let row = match tx {
        WriteTx::Sqlite(t) => sqlx::query(AssertSqlSafe(REVOCATION_LOAD_SQLITE))
            .bind(digest.as_slice())
            .fetch_optional(&mut **t)
            .await?
            .map(|r| revocation_row(&r))
            .transpose()?,
        WriteTx::Postgres { tx, .. } => sqlx::query(AssertSqlSafe(REVOCATION_LOAD_PG))
            .bind(digest.as_slice())
            .fetch_optional(&mut **tx)
            .await?
            .map(|r| revocation_row(&r))
            .transpose()?,
    };
    Ok(row)
}

fn revocation_row<R>(r: &R) -> Result<RevocationRow, sqlx::Error>
where
    R: sqlx::Row,
    for<'a> &'a str: sqlx::ColumnIndex<R>,
    Vec<u8>: sqlx::Type<R::Database> + for<'r> sqlx::Decode<'r, R::Database>,
    bool: sqlx::Type<R::Database> + for<'r> sqlx::Decode<'r, R::Database>,
{
    Ok(RevocationRow {
        generation: r.try_get("generation")?,
        revision: r.try_get("revision")?,
        revoked: r.try_get("revoked")?,
    })
}

/// Only the three bounded binary handles travel from a purge candidate query.
pub(crate) type BoundedPurgeHandle = [Option<Vec<u8>>; 3];

/// Dialect-only CASE projections; malformed/oversized handles become NULL
/// in the database, before any bytes can be allocated by the driver.
pub(crate) fn purge_handle_projection(backend: Backend) -> [Expr; 3] {
    let columns = match backend {
        Backend::Sqlite => [
            "CASE WHEN typeof(session_id_hash)='blob' AND length(session_id_hash)=32 THEN session_id_hash ELSE NULL END",
            "CASE WHEN typeof(generation)='blob' AND length(generation)=8 THEN generation ELSE NULL END",
            "CASE WHEN typeof(revision)='blob' AND length(revision)=8 THEN revision ELSE NULL END",
        ],
        Backend::Postgres => [
            "CASE WHEN octet_length(session_id_hash)=32 THEN session_id_hash ELSE NULL END",
            "CASE WHEN octet_length(generation)=8 THEN generation ELSE NULL END",
            "CASE WHEN octet_length(revision)=8 THEN revision ELSE NULL END",
        ],
    };
    columns.map(Expr::cust)
}

/// Executes the bounded SELECT built by purge, preserving raw SQLSTATE for
/// its whole-attempt conflict classification.
pub(crate) async fn fetch_purge_handles(
    tx: &mut WriteTx<'_>,
    built: Built,
) -> Result<Vec<BoundedPurgeHandle>, sqlx::Error> {
    let (sql, values) = built;
    match tx {
        WriteTx::Sqlite(t) => sqlx::query_with::<sqlx::Sqlite, _>(AssertSqlSafe(sql), values)
            .fetch_all(&mut **t)
            .await?
            .iter()
            .map(purge_handle_row)
            .collect(),
        WriteTx::Postgres { tx, .. } => {
            sqlx::query_with::<sqlx::Postgres, _>(AssertSqlSafe(sql), values)
                .fetch_all(&mut **tx)
                .await?
                .iter()
                .map(purge_handle_row)
                .collect()
        }
    }
}

fn purge_handle_row<R>(row: &R) -> Result<BoundedPurgeHandle, sqlx::Error>
where
    R: sqlx::Row,
    for<'a> &'a str: sqlx::ColumnIndex<R>,
    Vec<u8>: sqlx::Type<R::Database> + for<'r> sqlx::Decode<'r, R::Database>,
{
    Ok([
        row.try_get("session_id_hash")?,
        row.try_get("generation")?,
        row.try_get("revision")?,
    ])
}

fn bounded_session_row<R>(r: &R) -> Result<BoundedSessionRow, sqlx::Error>
where
    R: sqlx::Row,
    for<'a> &'a str: sqlx::ColumnIndex<R>,
    Vec<u8>: sqlx::Type<R::Database> + for<'r> sqlx::Decode<'r, R::Database>,
    i64: sqlx::Type<R::Database> + for<'r> sqlx::Decode<'r, R::Database>,
    bool: sqlx::Type<R::Database> + for<'r> sqlx::Decode<'r, R::Database>,
{
    Ok(BoundedSessionRow {
        principal: r.try_get("principal_id")?,
        generation: r.try_get("generation")?,
        revision: r.try_get("revision")?,
        created_at: r.try_get("created_at")?,
        absolute_expires_at: r.try_get("absolute_expires_at")?,
        last_activity_at: r.try_get("last_activity_at")?,
        idle_expires_at: r.try_get("idle_expires_at")?,
        identity_expires_at: r.try_get("identity_expires_at")?,
        revoked: r.try_get("revoked")?,
        snapshot: r.try_get("snapshot")?,
    })
}

/// Commits a session transaction. An error here leaves the outcome uncertain:
/// callers must not treat it as a proven rollback.
///
/// # Errors
/// The raw `sqlx::Error`.
pub(crate) async fn commit_session(tx: WriteTx<'_>) -> Result<(), sqlx::Error> {
    match tx {
        WriteTx::Sqlite(t) => t.commit().await,
        WriteTx::Postgres { tx, .. } => tx.commit().await,
    }
}

// ---------------------------------------------------------------------------
// Test-only issuance-fixture gateway (261204-u1i). These statements serve the
// crate-internal RED tests of `browser_sessions`: fixture writes, row
// assertions, the concurrent-disable actuation and the scoped lock observer.
// They exist here because T-03-07 routes every SQL text through this module;
// none of them is reachable from production code (`cfg(test)`), they take no
// caller input beyond the fixed test principal shape, and each is a constant.
// The literal principal `https://issuer.example|sub_test` and the frozen
// timestamps are fixture constants of the test family, never user data.
// ---------------------------------------------------------------------------

#[cfg(test)]
pub(crate) mod issuance_test_gateway {
    //! SQL TEXT of every issuance-fixture statement (261204-u1i), held here
    //! because T-03-07 routes all SQL through this module. Statements that
    //! touch the principal-account table carry the `{user}` placeholder: the
    //! literal name never leaves `scope_store` (SCOPE-07/D-03), whose thin
    //! executors inject it through [`render`]. Every statement is a fixed
    //! constant of the test family — the literal principal
    //! `https://issuer.example|sub_test` and the frozen timestamps are fixture
    //! data, never caller input.

    /// Renders a template by substituting the caller-supplied table token.
    /// The token is `scope_store::USER_TABLE` at every call site — a fixed
    /// constant — so the rendered text is constant in practice.
    pub(crate) fn render(template: &str, user_table: &str) -> String {
        template.replace("{user}", user_table)
    }

    // -- SQLite templates ----------------------------------------------------

    pub(crate) const USER_INSERT_SQLITE_ACTIVE: &str = "INSERT INTO {user} \
         (principal_id, issuer, subject, created_at, last_login_at, disabled_at) \
         VALUES ('https://issuer.example|sub_test', 'https://issuer.example', 'sub_test', \
         '2024-01-01T00:00:00.000Z', '2024-01-01T00:00:00.000Z', NULL)";

    pub(crate) const USER_INSERT_SQLITE_DISABLED: &str = "INSERT INTO {user} \
         (principal_id, issuer, subject, created_at, last_login_at, disabled_at) \
         VALUES ('https://issuer.example|sub_test', 'https://issuer.example', 'sub_test', \
         '2024-01-01T00:00:00.000Z', '2024-01-01T00:00:00.000Z', '2024-06-01T00:00:00.000Z')";

    pub(crate) const USER_ROW_SQLITE: &str = "SELECT created_at, last_login_at, disabled_at \
         FROM {user} WHERE principal_id = 'https://issuer.example|sub_test'";

    pub(crate) const USER_DISABLE_SQLITE: &str = "UPDATE {user} \
         SET disabled_at = '2024-06-01T00:00:00.000Z' \
         WHERE principal_id = 'https://issuer.example|sub_test'";

    pub(crate) const SESSION_COUNT_SQLITE: &str = "SELECT COUNT(*) FROM of_browser_session";

    pub(crate) const USER_SUPPRESSOR_DROP: &str = "DROP TRIGGER IF EXISTS ignore_user_insert";

    pub(crate) const USER_SUPPRESSOR_CREATE: &str = "CREATE TRIGGER IF NOT EXISTS \
         ignore_user_insert BEFORE INSERT ON {user} BEGIN SELECT RAISE(IGNORE); END;";

    pub(crate) const SESSION_SUPPRESSOR_DROP: &str =
        "DROP TRIGGER IF EXISTS ignore_session_insert_u1i";

    pub(crate) const SESSION_SUPPRESSOR_CREATE: &str = "CREATE TRIGGER IF NOT EXISTS \
         ignore_session_insert_u1i BEFORE INSERT ON of_browser_session BEGIN SELECT RAISE(IGNORE); END;";

    // -- PostgreSQL templates ------------------------------------------------

    #[cfg(feature = "embedded-pg")]
    pub(crate) const USER_INSERT_PG_ACTIVE: &str = "INSERT INTO {user} \
         (principal_id, issuer, subject, created_at, last_login_at, disabled_at) \
         VALUES ('https://issuer.example|sub_test', 'https://issuer.example', 'sub_test', \
         CAST('2024-01-01T00:00:00.000Z' AS timestamptz), \
         CAST('2024-01-01T00:00:00.000Z' AS timestamptz), NULL)";

    #[cfg(feature = "embedded-pg")]
    pub(crate) const USER_INSERT_PG_DISABLED: &str = "INSERT INTO {user} \
         (principal_id, issuer, subject, created_at, last_login_at, disabled_at) \
         VALUES ('https://issuer.example|sub_test', 'https://issuer.example', 'sub_test', \
         CAST('2024-01-01T00:00:00.000Z' AS timestamptz), \
         CAST('2024-01-01T00:00:00.000Z' AS timestamptz), \
         CAST('2024-06-01T00:00:00.000Z' AS timestamptz))";

    #[cfg(feature = "embedded-pg")]
    pub(crate) const USER_ROW_PG: &str = "SELECT \
         to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'), \
         to_char(last_login_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'), \
         to_char(disabled_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
         FROM {user} WHERE principal_id = 'https://issuer.example|sub_test'";

    #[cfg(feature = "embedded-pg")]
    pub(crate) const SESSION_COUNT_PG: &str = "SELECT COUNT(*) FROM of_browser_session";

    #[cfg(feature = "embedded-pg")]
    pub(crate) const USER_SNAPSHOT_PG: &str = "SELECT principal_id FROM {user} \
         WHERE principal_id = 'https://issuer.example|sub_test'";

    #[cfg(feature = "embedded-pg")]
    pub(crate) const USER_DISABLE_PG: &str = "UPDATE {user} \
         SET disabled_at = CAST('2024-06-01T00:00:00.000Z' AS timestamptz) \
         WHERE principal_id = 'https://issuer.example|sub_test'";

    /// The scoped lock-observer poll: is another backend actively Lock-waiting
    /// on a statement whose text carries either watched table token? The
    /// account-table token is the bound parameter `$1`, never interpolated.
    #[cfg(feature = "embedded-pg")]
    pub(crate) const OBSERVER_PG: &str = "SELECT EXISTS ( \
         SELECT 1 FROM pg_stat_activity \
         WHERE datname=current_database() AND pid<>pg_backend_pid() \
         AND state='active' AND wait_event_type='Lock' \
         AND (position($1 in query)>0 OR position('of_browser_session' in query)>0) \
    )";

    // -- Executors: the only place `AssertSqlSafe` wraps these statements ----

    use sqlx::AssertSqlSafe;
    #[cfg(feature = "embedded-pg")]
    use sqlx::PgPool;
    use sqlx::{Row, SqlitePool};

    /// Executes one fixture statement on SQLite after rendering its table
    /// token. `affected` is ignored — fixture writes are unconditional.
    pub(crate) async fn sqlite_exec(pool: &SqlitePool, template: &str, user_table: &str) {
        sqlx::query(AssertSqlSafe(render(template, user_table)))
            .execute(pool)
            .await
            .unwrap();
    }

    /// Executes one fixture statement inside an open SQLite transaction.
    pub(crate) async fn sqlite_exec_in_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        template: &str,
        user_table: &str,
    ) {
        sqlx::query(AssertSqlSafe(render(template, user_table)))
            .execute(&mut **tx)
            .await
            .unwrap();
    }

    /// `(created_at, last_login_at, disabled_at)` of the fixture principal.
    pub(crate) async fn sqlite_user_row(
        pool: &SqlitePool,
        user_table: &str,
    ) -> Option<(String, String, Option<String>)> {
        sqlx::query(AssertSqlSafe(render(USER_ROW_SQLITE, user_table)))
            .fetch_optional(pool)
            .await
            .unwrap()
            .map(|r| {
                (
                    r.get::<String, _>(0),
                    r.get::<String, _>(1),
                    r.get::<Option<String>, _>(2),
                )
            })
    }

    /// Count of session rows on SQLite.
    pub(crate) async fn sqlite_session_count(pool: &SqlitePool) -> i64 {
        sqlx::query_scalar(AssertSqlSafe(SESSION_COUNT_SQLITE.to_owned()))
            .fetch_one(pool)
            .await
            .unwrap()
    }

    /// Writes the PostgreSQL fixture row.
    #[cfg(feature = "embedded-pg")]
    pub(crate) async fn pg_write_user_row(pool: &PgPool, disabled: bool, user_table: &str) {
        let template = if disabled {
            USER_INSERT_PG_DISABLED
        } else {
            USER_INSERT_PG_ACTIVE
        };
        sqlx::query(AssertSqlSafe(render(template, user_table)))
            .execute(pool)
            .await
            .unwrap();
    }

    /// `(created_at, last_login_at, disabled_at)` as UTC millisecond text.
    #[cfg(feature = "embedded-pg")]
    pub(crate) async fn pg_user_row(
        pool: &PgPool,
        user_table: &str,
    ) -> Option<(String, String, Option<String>)> {
        sqlx::query(AssertSqlSafe(render(USER_ROW_PG, user_table)))
            .fetch_optional(pool)
            .await
            .unwrap()
            .map(|r| {
                (
                    r.get::<String, _>(0),
                    r.get::<String, _>(1),
                    r.get::<Option<String>, _>(2),
                )
            })
    }

    /// Count of session rows on PostgreSQL.
    #[cfg(feature = "embedded-pg")]
    pub(crate) async fn pg_session_count(pool: &PgPool) -> i64 {
        sqlx::query_scalar(AssertSqlSafe(SESSION_COUNT_PG.to_owned()))
            .fetch_one(pool)
            .await
            .unwrap()
    }

    /// Runs the snapshot-establishing lock-free read inside the operator tx.
    #[cfg(feature = "embedded-pg")]
    pub(crate) async fn pg_user_snapshot(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        user_table: &str,
    ) {
        sqlx::query(AssertSqlSafe(render(USER_SNAPSHOT_PG, user_table)))
            .fetch_all(&mut **tx)
            .await
            .unwrap();
    }

    /// Runs the row-locking disable write inside the operator tx.
    #[cfg(feature = "embedded-pg")]
    pub(crate) async fn pg_user_disable(
        tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        user_table: &str,
    ) {
        sqlx::query(AssertSqlSafe(render(USER_DISABLE_PG, user_table)))
            .execute(&mut **tx)
            .await
            .unwrap();
    }

    /// One scoped lock-observer poll against the owned ephemeral server.
    #[cfg(feature = "embedded-pg")]
    pub(crate) async fn pg_observe_once(pool: &PgPool, user_table: &str) -> bool {
        sqlx::query_scalar::<_, bool>(AssertSqlSafe(OBSERVER_PG.to_owned()))
            .bind(user_table)
            .fetch_one(pool)
            .await
            .unwrap_or(false)
    }
}

#[cfg(all(test, feature = "embedded-pg"))]
mod session_rr_tests {
    //! Internal adapter conformance (Spec "one INTERNAL SQL-exit adapter
    //! conformance test"): `begin_session_write` really is REPEATABLE READ on
    //! PostgreSQL, while the unchanged `begin_write` stays READ COMMITTED.
    //! Not an authentication test; uses a local embedded fixture only.

    use postgresql_embedded::{PostgreSQL, Settings, VersionReq};

    use super::*;

    async fn embedded_pg() -> (PostgreSQL, PgPool) {
        let settings = Settings {
            version: VersionReq::parse("=18.6.1").unwrap(),
            timeout: Some(std::time::Duration::from_secs(180)),
            ..Settings::default()
        };
        let mut pg = PostgreSQL::new(settings);
        // An exact version makes the install path deterministic; refuse to let
        // setup fall through to a download when the cache is absent.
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
        pg.setup().await.expect("embedded pg setup");
        pg.start().await.expect("embedded pg start");
        let pool = PgPool::connect(&pg.settings().url("postgres"))
            .await
            .expect("pool");
        (pg, pool)
    }

    #[tokio::test]
    async fn session_write_is_repeatable_read_and_begin_write_is_not() {
        let (_pg, pool) = embedded_pg().await;
        sqlx::query(
            "CREATE TABLE of_session_rr_probe (id BIGINT PRIMARY KEY, value BIGINT NOT NULL)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO of_session_rr_probe VALUES (1, 0)")
            .execute(&pool)
            .await
            .unwrap();

        let db = Db::Postgres {
            pool: pool.clone(),
            schema_edit: "public".to_owned(),
        };
        let mut tx = begin_session_write(&db).await.unwrap();
        let WriteTx::Postgres { tx: ptx, .. } = &mut tx else {
            panic!("postgres tx")
        };
        let iso: String = sqlx::query_scalar("SHOW transaction_isolation")
            .fetch_one(&mut **ptx)
            .await
            .unwrap();
        assert_eq!(iso, "repeatable read");
        let first: i64 = sqlx::query_scalar("SELECT value FROM of_session_rr_probe WHERE id=1")
            .fetch_one(&mut **ptx)
            .await
            .unwrap();
        assert_eq!(first, 0);
        // Another connection commits a change under the first tx's snapshot.
        sqlx::query("UPDATE of_session_rr_probe SET value=1 WHERE id=1")
            .execute(&pool)
            .await
            .unwrap();
        let again: i64 = sqlx::query_scalar("SELECT value FROM of_session_rr_probe WHERE id=1")
            .fetch_one(&mut **ptx)
            .await
            .unwrap();
        assert_eq!(again, 0, "repeatable read keeps the tx snapshot");
        commit_session(tx).await.unwrap();

        // Control: the unchanged begin_write remains READ COMMITTED.
        let mut control = begin_write(&db).await.unwrap();
        let WriteTx::Postgres { tx: ctx2, .. } = &mut control else {
            panic!("postgres tx")
        };
        let iso2: String = sqlx::query_scalar("SHOW transaction_isolation")
            .fetch_one(&mut **ctx2)
            .await
            .unwrap();
        assert_eq!(iso2, "read committed");
        let seen: i64 = sqlx::query_scalar("SELECT value FROM of_session_rr_probe WHERE id=1")
            .fetch_one(&mut **ctx2)
            .await
            .unwrap();
        assert_eq!(seen, 1, "read committed sees the committed change");
        rollback(control).await;
    }
}

#[cfg(test)]
mod session_queue_tests {
    //! SQLite queue conformance (Spec "bounded decision queue"): with every
    //! pool permit held, the PUBLIC `restore_and_touch` future is definitively
    //! Pending before any validation clock read; releasing the permits lets it
    //! proceed and reject an elapsed old-idle timeline. This tests public
    //! queueing behaviour only — no production getter or pool hook is added.

    use crate::browser_sessions::{
        BrowserSessionEvidenceStore, BrowserSessionPolicy, SessionClock, SessionClockError,
        SessionStoreError,
    };
    use crate::store::{BackendSettings, EditStore, StoreSettings};
    use ontoforge_auth::session::SessionTimeline;
    use ontoforge_auth::session_identity::SessionIdentityEvidence;
    use ontoforge_auth::session_keys::{SnapshotKey, SnapshotKeyId, SnapshotKeyRing};
    use ontoforge_auth::session_snapshot::seal_identity_snapshot;
    use ontoforge_auth::{Principal, PrincipalId};
    use secrecy::SecretBox;
    use sqlx::SqlitePool;
    use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

    const COOKIE: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    // Frozen digest of the domain-tagged cookie above (see the H2 plan).
    const DIGEST_HEX: &str = "914d183126ca3511538c71952735fd36e4abef409f1fcc272907d1e2dfbc450a";
    const EPOCH: &str = "test_epoch";
    const FP: [u8; 32] = [3; 32];

    struct GateClock {
        now: AtomicI64,
        reads: AtomicUsize,
    }

    impl SessionClock for GateClock {
        fn unix_seconds(&self) -> Result<i64, SessionClockError> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            Ok(self.now.load(Ordering::SeqCst))
        }
    }

    fn digest_of_cookie() -> [u8; 32] {
        let mut out = [0u8; 32];
        for i in 0..32 {
            out[i] = u8::from_str_radix(&DIGEST_HEX[2 * i..2 * i + 2], 16).unwrap();
        }
        out
    }

    /// Inserts the externally sealed gen=7/rev=9 fixture (times 1000/87400/
    /// 1000/1300/1800) via the borrowed internal pool — setup only.
    async fn insert_fixture(pool: &SqlitePool) {
        let keys = SnapshotKeyRing::new(
            Some(SnapshotKeyId::parse("b3h-test-key").unwrap()),
            vec![SnapshotKey::new(
                SnapshotKeyId::parse("b3h-test-key").unwrap(),
                SecretBox::new(Box::new([0x55; 32])),
            )],
        )
        .unwrap();
        let pid = PrincipalId::new("iss_test", "sub_test");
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
        let principal = Principal {
            id: pid.clone(),
            issuer: "iss_test".to_owned(),
            subject: "sub_test".to_owned(),
            groups: std::collections::BTreeSet::default(),
            attrs: ontoforge_expr::rowpred::Attrs::new(),
        };
        let evidence = SessionIdentityEvidence::capture(principal, &timeline, FP, 1000).unwrap();
        let digest = digest_of_cookie();
        let ctx = ontoforge_auth::session_crypto::SnapshotContext::new(
            EPOCH, &digest, &pid, 7, 1000, 87_400, &FP,
        )
        .unwrap();
        let envelope = seal_identity_snapshot(&keys, &ctx, &evidence).unwrap();
        sqlx::query(
            "INSERT INTO of_browser_session (session_id_hash, principal_id, generation, \
             revision, created_at, absolute_expires_at, last_activity_at, idle_expires_at, \
             identity_expires_at, revoked_at, snapshot) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
        )
        .bind(digest.to_vec())
        .bind(b"iss_test|sub_test".to_vec())
        .bind([0u8, 0, 0, 0, 0, 0, 0, 7].to_vec())
        .bind([0u8, 0, 0, 0, 0, 0, 0, 9].to_vec())
        .bind(1000i64)
        .bind(87_400i64)
        .bind(1000i64)
        .bind(1300i64)
        .bind(1800i64)
        .bind(Option::<i64>::None)
        .bind(envelope.as_bytes().to_vec())
        .execute(pool)
        .await
        .expect("fixture insert");
    }

    #[tokio::test]
    async fn sqlite_held_pool_defers_restore_until_permits_release() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = camino::Utf8PathBuf::from_path_buf(dir.path().join("edit.db")).unwrap();
        let store = EditStore::open(StoreSettings {
            backend: BackendSettings::Sqlite { path },
            lock_timeout: std::time::Duration::from_secs(5),
            probe_timeout: std::time::Duration::from_secs(5),
            trino_catalog: None,
        })
        .await
        .expect("store");
        let crate::store::Db::Sqlite(sqlpool) = &store.db else {
            panic!("sqlite fixture")
        };
        insert_fixture(sqlpool).await;
        // Every permit of the owned pool is leased: any new acquisition waits.
        let mut held = Vec::new();
        for _ in 0..sqlpool.options().get_max_connections() {
            held.push(sqlpool.acquire().await.expect("lease"));
        }
        let clock = GateClock {
            now: AtomicI64::new(1000),
            reads: AtomicUsize::new(0),
        };
        let keys = SnapshotKeyRing::new(
            Some(SnapshotKeyId::parse("b3h-test-key").unwrap()),
            vec![SnapshotKey::new(
                SnapshotKeyId::parse("b3h-test-key").unwrap(),
                SecretBox::new(Box::new([0x55; 32])),
            )],
        )
        .unwrap();
        let pol = BrowserSessionPolicy::new(EPOCH, FP, 300, 86_400).unwrap();
        let view = BrowserSessionEvidenceStore::new(&store, &keys, &pol, &clock);
        let mut fut = std::pin::pin!(view.restore_and_touch(COOKIE));
        let waker = futures_util::task::noop_waker();
        let mut cx = std::task::Context::from_waker(&waker);
        assert!(
            fut.as_mut().poll(&mut cx).is_pending(),
            "restore must be Pending on the exhausted pool"
        );
        assert_eq!(
            clock.reads.load(Ordering::SeqCst),
            0,
            "no validation clock read may precede acquisition"
        );
        clock.now.store(1300, Ordering::SeqCst);
        drop(held);
        let out = fut.await;
        assert_eq!(
            out.unwrap_err(),
            SessionStoreError::InvalidSession,
            "old idle reached at 1300 denies after the wait"
        );
        let last: i64 = sqlx::query_scalar("SELECT last_activity_at FROM of_browser_session")
            .fetch_one(sqlpool)
            .await
            .unwrap();
        assert_eq!(last, 1000, "rejected restore leaves the row unchanged");
    }
}

/// Adapter SQL-shape protection only; not authentication or allocation proof.
#[cfg(test)]
mod purge_projection_tests {
    use super::*;

    #[test]
    fn purge_projection_sql_shape() {
        let sqlite = Query::select()
            .exprs(purge_handle_projection(Backend::Sqlite))
            .to_string(SqliteQueryBuilder);
        assert_eq!(
            sqlite,
            "SELECT CASE WHEN typeof(session_id_hash)='blob' AND length(session_id_hash)=32 THEN session_id_hash ELSE NULL END, \
             CASE WHEN typeof(generation)='blob' AND length(generation)=8 THEN generation ELSE NULL END, \
             CASE WHEN typeof(revision)='blob' AND length(revision)=8 THEN revision ELSE NULL END"
        );
        let postgres = Query::select()
            .exprs(purge_handle_projection(Backend::Postgres))
            .to_string(PostgresQueryBuilder);
        assert_eq!(
            postgres,
            "SELECT CASE WHEN octet_length(session_id_hash)=32 THEN session_id_hash ELSE NULL END, \
             CASE WHEN octet_length(generation)=8 THEN generation ELSE NULL END, \
             CASE WHEN octet_length(revision)=8 THEN revision ELSE NULL END"
        );
    }
}
