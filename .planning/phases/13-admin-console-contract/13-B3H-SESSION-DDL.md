# B3h lead-authored DDL

Candidate reviewed with 13-B3H-SESSION-STORE-SPEC.md, not yet migrated anywhere.
Copy these exact new-table definitions only after the corresponding behavioral RED.
Never apply to shared/production DBs during this task. No existing table modification.

## SQLite: migrations/sqlite/0007_browser_sessions.sql

```sql
CREATE TABLE of_browser_session (
    session_id_hash BLOB NOT NULL PRIMARY KEY
        CHECK (typeof(session_id_hash) = 'blob' AND length(session_id_hash) = 32),
    principal_id BLOB NOT NULL
        CHECK (typeof(principal_id) = 'blob' AND length(principal_id) BETWEEN 3 AND 8193),
    generation BLOB NOT NULL
        CHECK (typeof(generation) = 'blob' AND length(generation) = 8),
    revision BLOB NOT NULL
        CHECK (typeof(revision) = 'blob' AND length(revision) = 8),
    created_at INTEGER NOT NULL
        CHECK (typeof(created_at) = 'integer' AND created_at >= 0),
    absolute_expires_at INTEGER NOT NULL
        CHECK (typeof(absolute_expires_at) = 'integer'),
    last_activity_at INTEGER NOT NULL
        CHECK (typeof(last_activity_at) = 'integer'),
    idle_expires_at INTEGER NOT NULL
        CHECK (typeof(idle_expires_at) = 'integer'),
    identity_expires_at INTEGER NOT NULL
        CHECK (typeof(identity_expires_at) = 'integer'),
    revoked_at INTEGER
        CHECK (revoked_at IS NULL OR typeof(revoked_at) = 'integer'),
    snapshot BLOB NOT NULL
        CHECK (typeof(snapshot) = 'blob' AND length(snapshot) BETWEEN 1 AND 262254),
    CHECK (created_at < absolute_expires_at),
    CHECK (created_at <= last_activity_at),
    CHECK (last_activity_at < idle_expires_at),
    CHECK (idle_expires_at <= identity_expires_at),
    CHECK (identity_expires_at <= absolute_expires_at)
);
CREATE INDEX of_browser_session_identity_expiry ON of_browser_session(identity_expires_at);
CREATE INDEX of_browser_session_idle_expiry ON of_browser_session(idle_expires_at);
CREATE INDEX of_browser_session_absolute_expiry ON of_browser_session(absolute_expires_at);
CREATE INDEX of_browser_session_revocation ON of_browser_session(revoked_at)
    WHERE revoked_at IS NOT NULL;
```

## PostgreSQL: migrations/postgres/0007_browser_sessions.sql

```sql
CREATE TABLE of_browser_session (
    session_id_hash BYTEA NOT NULL PRIMARY KEY CHECK (octet_length(session_id_hash) = 32),
    principal_id BYTEA NOT NULL CHECK (octet_length(principal_id) BETWEEN 3 AND 8193),
    generation BYTEA NOT NULL CHECK (octet_length(generation) = 8),
    revision BYTEA NOT NULL CHECK (octet_length(revision) = 8),
    created_at BIGINT NOT NULL CHECK (created_at >= 0),
    absolute_expires_at BIGINT NOT NULL,
    last_activity_at BIGINT NOT NULL,
    idle_expires_at BIGINT NOT NULL,
    identity_expires_at BIGINT NOT NULL,
    revoked_at BIGINT,
    snapshot BYTEA NOT NULL CHECK (octet_length(snapshot) BETWEEN 1 AND 262254),
    CHECK (created_at < absolute_expires_at),
    CHECK (created_at <= last_activity_at),
    CHECK (last_activity_at < idle_expires_at),
    CHECK (idle_expires_at <= identity_expires_at),
    CHECK (identity_expires_at <= absolute_expires_at)
);
CREATE INDEX of_browser_session_identity_expiry ON of_browser_session(identity_expires_at);
CREATE INDEX of_browser_session_idle_expiry ON of_browser_session(idle_expires_at);
CREATE INDEX of_browser_session_absolute_expiry ON of_browser_session(absolute_expires_at);
CREATE INDEX of_browser_session_revocation ON of_browser_session(revoked_at)
    WHERE revoked_at IS NOT NULL;
```

## DML recipe (one transaction, bound values, SQL-exit helpers)

Use existing SeaQuery/build_for binding, or backend-specific static SQL for the
bounded projections. No interpolated payload, dynamic timestamp/counter cast or upsert.
All values below are placeholders, never concatenated string values.

- INSERT exactly the columns above. digest/principal/counters/snapshot use binary binds;
  revoked_at is NULL; new gen/rev are 1u64.to_be_bytes(). INSERT only.
- Read WHERE session_id_hash = :digest, at most one row. Project revocation presence
  (revoked_at IS NOT NULL), not its arbitrary stored value. For each binary field use
  `CASE WHEN <actual-byte-bound-and-SQLite-blob-type> THEN column ELSE NULL END`.
  Snapshot condition additionally requires revoked_at IS NULL. For SQLite timestamps
  project only `CASE WHEN typeof(column)='integer' THEN column ELSE NULL END`.
  Do not fetch a huge BLOB/TEXT into Rust to check its size afterwards.
  Restore/revoke reads add FOR UPDATE on PG only; SQLite already uses IMMEDIATE.
  Revoke selects only counters/revocation presence, independent of identity/cipher.
- Touch SET last_activity_at=:now,idle_expires_at=:new_idle,revision=:next_rev
  WHERE session_id_hash=:digest AND generation=:generation AND revision=:revision
  AND revoked_at IS NULL AND last_activity_at<=:now
  AND idle_expires_at>:now AND identity_expires_at>:now AND absolute_expires_at>:now.
- Revoke SET revoked_at=:now,revision=:next_or_max_rev
  WHERE session_id_hash=:digest AND generation=:generation AND revision=:revision
  AND revoked_at IS NULL. No envelope/principal/context replacement.
- Cleanup SELECT session_id_hash,generation,revision WHERE
  revoked_at IS NOT NULL OR idle_expires_at<=:now OR identity_expires_at<=:now OR
  absolute_expires_at<=:now ORDER BY identity_expires_at,session_id_hash LIMIT :limit.
  Project fixed-length binary bounds for all three handles before Rust allocation.
- One batch DELETE WHERE (session_id_hash,generation,revision) IN
  ((:digest0,:generation0,:revision0), ... exactly the selected bounded handles)
  AND (revoked_at IS NOT NULL OR idle_expires_at<=:now OR
  identity_expires_at<=:now OR absolute_expires_at<=:now).
  Use SeaQuery binary tuple binds, max 771 parameters; empty selection returns 0.
  Full batch stays in the same tx; new conflicting state is never blindly removed.

This DML recipe is normative for guards. The implementation has one common
expiry-condition builder used in SELECT and DELETE, and one exact digest/gen/rev
guard builder, rather than separate handwritten PG/SQLite logical predicates.
All dialect-specific CASE/typeof/octet_length fragments live in sql_exit.rs.

All SELECTs/UPDATEs remain internal. No legacy of_user/role/membership query is
added in this slice, and therefore no complete authorization-frame claim is made.
