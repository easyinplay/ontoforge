# B3h2 sketch: restore and guarded touch

NOT an implementation dispatch. H1 code-peer verdict must be read first.
Parent Interface/DDL remain authoritative; refine this into a selected task plan
only immediately before implementation. Do not launch login or a permission frame.

## Planned New Behavior

- Strict lower-hex64 parsing to SecretBox raw32, hash using the shared existing
  domain function, drop decoded material before DB I/O. No public codec getter.
- Each whole attempt opens the new session writer transaction. PG bounded SELECT
  FOR UPDATE before validation clock; SQLite already has IMMEDIATE reservation.
- SQL-exit owns CASE projections: actual BLOB/bytea byte bounds, exact binary
  counter lengths, SQLite integer-only timestamps, revoked marker presence and
  revoked snapshot suppression. Only bounded projected values reach driver rows.
- Private row parsing enforces original DDL time relationships and lossless
  UTF-8/canonical PID split-first-pipe; context comes from cookie digest/current
  epoch+FP/original row PID+generation+creation+absolute.
- Typed auth restore with old activity/idle state. Exact derived identity deadline
  equality, one shared computation with create. No evidence-time reset.
- Fresh second clock validates OLD eligibility before computing new idle/activity.
  True same-second no-op commits unchanged; mutation uses exact digest/gen/rev,
  NULL revoke, old activity<=now and all three deadlines>now; exactly one row.
- Both branches commit then fresh-check the resulting timeline before returning.
  No evidence on conflicts or commit/clock uncertainty.
- MAX revision no-op may succeed; a required increment fails closed without wrap.
  Lead must pin its exact existing public error mapping in the final H2 plan.
- New attempts restart all row/crypto/time checks; never reuse decoded evidence.

## Tracer Order To Refine

1. Known-cookie external fixture with the existing independently authored digest
   literal; same-second restore returns exact identity, no mutation.
2. No-op final-clock failure: new genuine RED before adding the final recheck.
3. Actual touch at a later valid second changes only activity/idle/revision; new
   genuine RED before mutation implementation. Immutable envelope/gen/times remain.
4. Expired old idle cannot be revived. Touch chains cap idle at identity deadline;
   do not claim an equality-denial test independently isolates identity vs idle.
5. Missing/wrong key, epoch/FP/context swaps, mismatched derived deadlines, corrupt
   byte fields, UTF-8/NUL/pipe identities and exact payload bounds on both adapters.
6. MAX revision no-op versus required advance; external full-u64 fixtures use the
   accepted auth seal API plus independent context/expected literal byte values.
7. Queue-expiry fixture and complete retry/exhaustion. Distinguish actual server
   contention from externally forced stale generation (no normal generation
   replacement exists). Public outcomes plus actual SQL/source review, not fake
   hooks or claims that one clock barrier proves every SQL failure mode.

Seams stay the public facade, durable format inspection and actual SQL gateway.
No artificial removal of correct guards for retroactive RED; existing-helper
green-on-add cases are labelled honestly. Every new behavior must be test-first.
Resource/ACK-loss and full authorization-frame claims remain conditional/deferred.
