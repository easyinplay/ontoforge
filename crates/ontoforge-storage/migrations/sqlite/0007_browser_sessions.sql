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
