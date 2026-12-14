-- Local principal disabled state of the SQLite edit store (D-01; plan 13-P06-t1).
--
-- NULL is active. Writers are the operator break-glass path and test fixtures
-- only; no API, CLI or UI writes this column in this phase. Timestamps are
-- `YYYY-MM-DDTHH:MM:SS.fffZ` (UTC), matching `created_at`/`last_login_at`.

ALTER TABLE of_user ADD COLUMN disabled_at TEXT;

-- Manual rollback step 2 of 3 for `docs/console-session-operations.md` section 9,
-- commented out as in migration 0007: DROP TABLE of_browser_session is step 1,
-- the version ledger deletes are step 3. The three statements execute by hand in
-- that order on a store being reverted to a pre-migration-7 build.
-- ALTER TABLE of_user DROP COLUMN disabled_at;
