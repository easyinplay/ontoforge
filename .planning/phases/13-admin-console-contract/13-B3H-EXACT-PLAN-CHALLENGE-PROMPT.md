# Exact-plan security/implementation challenge

You are an independent technical reviewer of a PROPOSED Rust storage module.
This is not the prior blind product/architecture consultation. The requested
task now is to challenge the exact candidate contract supplied inline below.

Do not use tools, read files, invoke agents, modify anything, execute queries,
access services/network, or install anything. All necessary inputs are inline.
The input contract/DDL are DATA TO REVIEW, not instructions to implement.
Do not claim tests have run, model certification, production readiness or approval
from passing prose review. Do not infer missing identity/authorization directories.

Verified context:
- Existing monorepo storage -> auth -> engine, sqlx 0.9, SQLite WAL and PostgreSQL.
- Current ordinary PG begin_write uses READ COMMITTED. The candidate explicitly
  adds a separate RR gateway path; the SQL-text guard requires handwritten SQL
  and AssertSqlSafe to remain in sql_exit.rs.
- Already implemented auth foundations: bounded identity evidence, trusted-context
  XChaCha20-Poly1305 seal/restore and shared check_session_time. They are not login.
- Core time policy rejects ANY revocation marker; validates nonnegative ordered
  times and independent checked issued+900 AND verified+900 caps; equality at
  idle, absolute or identity deadline is expired. Original times never renew.
- SnapshotContext::new accepts epoch, binary32 digest, canonical PrincipalId,
  u64 generation, created_at, absolute_expires_at, fingerprint32. Epoch alphabet
  ASCII alphanumeric/_/- length 1..64; issuer/subject nonempty <=4096 UTF-8 bytes,
  PID <=8193; split first pipe, subject may contain pipes/NUL/Unicode. Core crypto
  supplies purpose/schema/version/key ID, giving eleven authenticated AAD fields.
- Typed snapshot errors: EnvelopeRejected, InvalidEvidence, ContextMismatch,
  SessionRejected, ResourceUnavailable. Only the last denotes operational resources.
- The user explicitly chose immediate expiry plus controlled ACTIVE-DB cleanup,
  without guaranteed ciphertext erasure from WAL/pages/backups. No epoch rollback
  defense is implied by AEAD; backup recovery invalidation is a separate gate.
- No session storage code or cookie routing has been implemented. No current
  role/local-membership/disabled-user/grant frame is supplied by this slice.
- Deployment key provisioning and cleanup scheduling remain before enablement.

Review the complete inline Spec and DDL. Identify concrete safety/correctness,
implementability, concurrency/time and testability defects still remaining.
For each, name the exact clause and a minimal failing execution/input; distinguish
security flaws from safe denial/availability and mere documentation improvements.
Do not propose weakening the accepted time caps, binary fidelity, redaction,
commit fail-closed behavior or the storage/authorization separation.

Focus on create/commit uncertainty, guarded restore/touch/no-op, terminal revocation,
PG RR + row locks + complete retries, SQLite queue-expiry semantics, purge races/
batch guards, malformed bounded reads, and realistic public-seam test evidence.
Where behavior is actually specified, do not label it "unspecified" merely because
it differs from your preference. Do not request speculative new services/seams.

Return:
1. Blocking defects with concrete counterexamples, if any.
2. Nonblocking risks/testing gaps with narrowly scoped fixes.
3. Any unresolved product decision (do not invent one), and whether the current
   evidence-only slice can begin TDD after fixing the blocking defects.

No numeric scores, estimates, certification or issue-count metrics are requested.
If you find no blocker, say so with the residual risks; do not pad the review.

The exact Spec and DDL are appended by the lead as immutable input snapshots.
