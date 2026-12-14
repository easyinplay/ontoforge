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
