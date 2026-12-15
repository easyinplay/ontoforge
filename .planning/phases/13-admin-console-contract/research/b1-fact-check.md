# B1 fact-check: management control plane preconditions

Read-only verification. Every verdict cites file:line with the exact line. Nothing in the repo was modified by this check.

## 1. Does `scope plan`/`scope apply` need a bearer token or an admin identity in the DB?

**Verdict: No. Only host access + DB credentials. The actor is `<USERNAME|USER>@<COMPUTERNAME|HOSTNAME>` read from process environment, never authenticated, never looked up in the store.**

- `crates/ontoforge/src/scope.rs:241` — `let actor = actor();`
- `crates/ontoforge/src/scope.rs:308-320` — `/// `<user>@<host>` of the operator, from the environment (`unknown` when it has neither).` / `first(&["USERNAME", "USER"]), first(&["COMPUTERNAME", "HOSTNAME"])`
- The CLI opens the store directly from `[store]` in the server config: `crates/ontoforge/src/scope.rs:224` — `let store = EditStore::open(settings)`; config flag at `crates/ontoforge/src/cli.rs:319-321` — `/// Server configuration with the `[store]` section and `[auth.principal_attrs]`.` `[auth.principal_attrs]` is only used to type-check row predicates offline (`scope.rs:201` — `attrs: &attr_types(auth)`), not as an authorization check.
- No token is read anywhere in `scope.rs`/`cli.rs`/`dev.rs` for this path. Whoever can read the server config file (DB credentials) and reach the database can apply a scope.

## 2. Advisory lock in `scope_apply`, SQLite vs PostgreSQL

**Verdict: PostgreSQL — `pg_advisory_xact_lock` keyed by edit schema; SQLite — no-op because `BEGIN IMMEDIATE` already serializes all writers. This is NOT the same serialization point serve write transactions use: action commits never take the advisory lock; they use the `of_def_state` row `FOR SHARE` fence instead.**

- `crates/ontoforge-storage/src/sql_exit.rs:504-513` — `pub(crate) async fn advisory_xact_lock(tx: &mut WriteTx<'_>) -> Result<(), StoreError> {` / `WriteTx::Sqlite(_) => Ok(())` / `sqlx::query("SELECT pg_advisory_xact_lock($1)")`
- `crates/ontoforge-storage/src/sql_exit.rs:503` — `/// Takes the transaction-scoped advisory lock of the definition changes of this store (released at commit or rollback). PostgreSQL only; SQLite's `BEGIN IMMEDIATE` already serializes writers.`
- Key derivation: `crates/ontoforge-storage/src/store.rs:51` — `/// The PostgreSQL advisory lock key that `reload`, `migrate` and `scope apply` of the edit store` — i.e. the lock serializes reload/migrate/scope-apply **against each other**.
- Serve write (action commit) path does not take it: `crates/ontoforge-storage/src/commit.rs:743-746` — `/// The `def_version` fence (ADR-0016 / D20): the first statement of the write transaction reads the active definition version from the database, `FOR SHARE` on PostgreSQL` — `.lock(LockType::Share)` on `of_def_state`. So scope apply and action commits coordinate only indirectly (both under `begin_write` + the state row), not via the advisory lock.

## 3. Isolation level of PG write transactions

**Verdict: `begin_write` = PG default READ COMMITTED (plain `pool.begin()`, no SET TRANSACTION). Only the session gateway (`begin_session_write`) uses REPEATABLE READ. SERIALIZABLE appears nowhere.**

- `crates/ontoforge-storage/src/sql_exit.rs:70-77` — `Db::Postgres { pool, schema_edit } => pool.begin()` (no `begin_with`, so no isolation clause).
- `crates/ontoforge-storage/src/sql_exit.rs:850` — `const BEGIN_REPEATABLE_READ: &str = "BEGIN ISOLATION LEVEL REPEATABLE READ";` used only in `begin_session_write` (`sql_exit.rs:857-861`).
- Confirmed by test comment `sql_exit.rs:1389-1390` — `//! conformance test"): `begin_session_write` really is REPEATABLE READ on //! PostgreSQL, while the unchanged `begin_write` stays READ COMMITTED.` and `:1468` — `// Control: the unchanged begin_write remains READ COMMITTED.`
- Grep for `SERIALIZABLE` over the crate: no hit. The prior learning is correct.

## 4. Migration 0003 `of_admin_audit` nullability + trigger vs ADD COLUMN

**Verdict: yes, all three are NOT NULL in both dialects. The append-only triggers do not interfere with ALTER TABLE ADD COLUMN — they fire only on UPDATE/DELETE/TRUNCATE, never on DDL. (Evidence in practice: migration 0008 already did `ALTER TABLE of_user ADD COLUMN disabled_at` alongside append-only triggers on sibling tables with no trigger interaction.)**

SQLite `crates/ontoforge-storage/migrations/sqlite/0003_scope.sql:30-38`:
```
CREATE TABLE of_admin_audit (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    at TEXT NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    plan_json TEXT NOT NULL,
    before_hash TEXT NOT NULL,
    after_hash TEXT NOT NULL
);
```
PostgreSQL `crates/ontoforge-storage/migrations/postgres/0003_scope.sql:30-38`:
```
CREATE TABLE of_admin_audit (
    seq bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    at timestamptz NOT NULL,
    actor text NOT NULL,
    action text NOT NULL,
    plan_json jsonb NOT NULL,
    before_hash text NOT NULL,
    after_hash text NOT NULL
);
```
Triggers: sqlite `:42` `CREATE TRIGGER of_admin_audit_no_update BEFORE UPDATE ON of_admin_audit`, `:47` `... BEFORE DELETE ...`; postgres `:42` `BEFORE UPDATE OR DELETE ... FOR EACH ROW`, `:44` `BEFORE TRUNCATE ... FOR EACH STATEMENT`. None of these events fire for `ALTER TABLE ... ADD COLUMN` in either dialect. Adding a nullable (or default-valued) column to `of_admin_audit` later is safe with respect to the triggers.

## 5. Where group membership comes from

**Verdict: external token claims only. Never stored in the local DB.**

- `crates/ontoforge-storage/src/scope_store.rs:11` — `//! Group membership is never stored (D-02).`
- `crates/ontoforge-auth/src/authn/principal.rs:45-50` — `/// Group names from the configured groups claim (D-02). Group membership is never stored on the generic bearer path — the sole planned exception is the dedicated, encrypted, bounded browser-session evidence DTO of ADR 0033 ...` `pub groups: BTreeSet<String>,`
- `principal.rs:84-108` — `groups_from_claims` reads the configured claim from verified JWT claims, optionally namespaced `{iss}|{group}`.
- `of_user` stores `principal_id, issuer, subject, created_at, last_login_at` (+ `disabled_at` since 0008) — `sqlite/0003_scope.sql:8-14`; `scope_store.rs:488-489` — `/// Only the identifier, issuer, subject and the two times are stored, never a group, a claim or a permission (D-04).`

## 6. Can a principal id be reused (deleted then recreated)?

**Verdict: nothing in production code ever deletes `of_user` rows, so a delete/recreate cycle cannot occur through any shipped path. But the id is deterministic — `{iss}|{sub}` — so the same issuer+subject pair always reproduces the same id; reuse is inherent to the scheme, not prevented.**

- `crates/ontoforge-auth/src/authn/principal.rs:16` — `/// Canonical principal identifier, `"{iss}|{sub}"` (D-04).` / `:23-25` — `Self(format!("{issuer}|{subject}"))`
- Writes are upsert-only: `crates/ontoforge-storage/src/scope_store.rs:731-734` — `.on_conflict(OnConflict::column(Alias::new("principal_id")).update_column(Alias::new("last_login_at"))`
- Grep for `DELETE FROM of_user` / delete paths over `ontoforge-storage/src` and `ontoforge-server/src`: no production hit (only test-fixture suppressor triggers in `scope_store.rs` test gateway).
- Consequence for disable semantics: a disabled principal stays disabled because the row is never deleted and the upsert never touches `disabled_at` (`scope_store.rs:705-711` — `/// The conflict update touches ONLY `last_login_at` — `disabled_at` is never named ... so an upsert over a disabled row preserves the committed disable.`). But if an IdP reassigns the same `sub` to a different person, the id (and any disable flag or bindings) carries over — not determinable from code whether that is acceptable; it is a design property of `{iss}|{sub}`.

## 7. Do runtime paths write `of_role`/`of_role_binding`? Would `scope apply` remove rows not in the directory?

**Verdict: no runtime writer exists — `scope apply` is the sole writer by construction (a test enforces the concentration). And yes, apply is a full sync: stored roles/bindings absent from the directory are planned as removals ("drift" is deleted, not preserved).**

- `crates/ontoforge-storage/src/scope_store.rs:4-6` — `//! `scope apply` is the only way roles and bindings get into the store (D-03): this is the only module that names `of_role`, `of_role_binding` and `of_admin_audit`, and `tests/scope_store.rs` fails when another source file does.`
- `:8` — `//! equal to the scope directory, so a role or binding that left the directory leaves the store (D-02).`
- `plan_in` at `scope_store.rs:382-387` — `roles_removed: stored.roles.keys().filter(|name| !desired.roles.contains_key(*name)).cloned().collect(),` and `:393-397` — `bindings_removed: stored.bindings.difference(&desired.bindings).cloned().collect(),`
- Deletion executed in `apply_in`: `scope_store.rs:530-535` — `for row in &plan.bindings_removed { delete_binding(tx, row).await?; } for name in &plan.roles_removed { delete_role(tx, name).await?; }`
- Implication for the control plane: any binding created by a runtime "bind roles" management action in these tables would be silently removed by the next CLI `scope apply`. Either runtime bindings must live elsewhere, or the drift semantics must change.

## 8. SHA-256 in the dependency tree; serde_json `preserve_order`

**Verdict: yes, `sha2` is already a direct dependency of four crates (two versions in the tree: 0.10.9 and 0.11.1). Yes, `preserve_order` is enabled workspace-wide.**

- `Cargo.toml:14` — `serde_json = { version = "1.0.154", features = ["preserve_order", "raw_value"] }`
- `crates/ontoforge-storage/Cargo.toml:38` — `sha2 = "0.10.9"`; same in `ontoforge-action/Cargo.toml:30`, `ontoforge-query/Cargo.toml:34`
- `crates/ontoforge-auth/Cargo.toml:28` — `sha2 = { version = "0.11.1", default-features = false, features = ["zeroize"] }`
- `Cargo.lock:3332-3344` — two entries: `name = "sha2" version = "0.10.9"` and `version = "0.11.1"`. Note the dual-version split if canonical hashing must agree across crates.

## 9. Does serve cache authorization results?

**Verdict: no caching of compiled authorization, in memory or in tokens. Both bearer and cookie paths re-read the scope and recompile it with `compile_scope` on every request. The session snapshot carries principal evidence (identity/groups/attrs, encrypted), not compiled scope — the scope itself comes fresh from the DB inside the same session decision transaction.**

- Bearer: `crates/ontoforge-server/src/context.rs:430` — `let Ok(snapshot) = host.store.request_snapshot().await` then `:438-443` — `compile_scope(&ScopeInputs { ontology: &snapshot.active.ontology, ... scope: &snapshot.scope, ... })` per request.
- Cookie: `crates/ontoforge-server/src/cookie_auth.rs:168-173` — `compile_scope(&ScopeInputs { ontology: &decision.active().ontology, ... scope: decision.scope(), ... })` per request, where `decision.scope()` is read inside the decision transaction: `crates/ontoforge-storage/src/browser_sessions/decision.rs:190` — `let scope = scope_store::load_scope_in(&mut tx)`.
- Explicitly documented: `decision.rs:40` — `//! and no compile happens here — `compile_scope`/`for_principal` are the` (server-side per-request step).
- Consequence: a `scope apply` takes effect on the next request of every live session — no cache invalidation problem; revocation of a role is near-immediate. Cost: full scope compile per request.

## 10. SQLite version bundled; RETURNING reliance; rows_affected coverage

**Verdict: `libsqlite3-sys 0.37.0` is in the lock tree (`Cargo.lock:1796-1797`) and sqlx is configured with the `sqlite` feature and without `sqlite-unbundled` (`Cargo.toml:37`), so the bundled build is in effect; the exact SQLite version constant is not determinable from the repo's own code. The project does rely on `RETURNING` in both dialects. rows_affected semantics do have shared-harness conformance coverage that runs on both dialects, but the PG leg is `#[ignore]`d by default locally.**

- `Cargo.lock:1796` — `name = "libsqlite3-sys"` / `:1797` — `version = "0.37.0"`
- `Cargo.toml:37` — `sqlx = { version = "0.9.0", default-features = false, features = ["sqlite", "runtime-tokio", "postgres", "migrate", "macros", "json", "chrono", "tls-rustls-aws-lc-rs"] }` (no `sqlite-unbundled`).
- RETURNING used in production write paths of both dialects: `crates/ontoforge-storage/src/scope_store.rs:666` — `.returning_col(Alias::new("seq"))` (audit insert, dialect-agnostic `sql_exit::build`); same pattern `crates/ontoforge-storage/src/commit.rs:1605`. SQLite supports RETURNING since 3.35 — any sqlx-0.9-era bundled SQLite is far newer, but the exact version number is **not determinable from code**.
- rows_affected coverage: shared conformance harness `crates/ontoforge-storage/tests/conformance/mod.rs:6` — `// `conformance_sqlite.rs` runs the cases, and // `conformance_pg.rs` runs the same cases `#[ignore]`d behind a PostgreSQL server.` with rows_affected assertions at `:164`/`:170`; also `tests/browser_sessions/purge/batch_entry.rs:304` and `purge/concurrency_pg.rs:89`.

## 11. ManagementPermission ids vs the 4 management action kinds

**Verdict: the enum defines exactly 20 ids with no documented mapping to action kinds — any mapping is inference, not code. Closest fits: publish ontology → `ontology.write`; enable/disable source → `source.write`; bind roles → `access.scope`; retry outbox → `ops.retry`. Yes, `access.scope` exists and is the natural recovery-anchor candidate. `binding.write` almost certainly refers to source bindings, not role bindings — but this is not determinable from code (the file explicitly says the grant shape is not frozen).**

`crates/ontoforge-schema/src/ir/management.rs` — all 20 ids with renames:
- `:17-18` `ontology.read` / `:19-20` `ontology.write`
- `:21-22` `source.read` / `:23-24` `source.write` / `:25-26` `source.test` / `:27-28` `source.import`
- `:29-30` `binding.read` / `:31-32` `binding.write`
- `:33-34` `webhook.read` / `:35-36` `webhook.write` / `:37-38` `webhook.test`
- `:39-40` `credential.read` / `:41-42` `credential.use`
- `:43-44` `audit.read`
- `:45-46` `ops.read` / `:47-48` `ops.retry`
- `:49-50` `access.read` / `:51-52` `access.scope`
- `:53-54` `session.revoke`
- `:55-56` `ownership.manage`

Caveat from the file itself, `:3-6` — `//! Staged vocabulary only: this is a closed set of dotted permission ids for the admin console control plane. It defines no grants, no `Role` integration and no authorization behavior — the resource-selector/grant shape is not frozen.` So the enum is inert today; nothing consumes it.
