# H3 T5a/T5b: Cookie Revocation

Status: T5a/T5b source/native reviewed and accepted; full H3 still incomplete.

Prerequisite: T5R source/regression/native reviewed. Existing frozen interface:
`pub async fn revoke_cookie(&self, cookie: &str) -> Result<(), SessionStoreError>`.
Not a login/logout route or authorization grant. Raw digest parsing stays private.
Two separate tracers/native checkpoints; NEVER write T5b cases during T5a.

## T5a Valid Cookie

New test-only revoke/cookie.rs, public shared scenario on SQLite/PG:
fresh sealed_fixture -> normal restore@1000 no-op -> revoke_cookie literal@1001.
Assert exactly1 row, marker1001/rev[0,0,0,0,0,0,0,10]; all other fields match
original fixture, static boolean messages for digest/PID/cipher. Restore@1100
InvalidSession. No real generated-cookie copying or value output.
Wrappers revoke_cookie_literal_{sqlite,pg}, PG cfg+ignored/fresh schema.

FIRST missing-method compile RED (one backend sufficient for that interface
fact), then minimal Unavailable stub and genuine BEHAVIOR RED on BOTH adapters.
Only then minimum normal implementation: existing private digest_from_cookie
maps None to InvalidSession (closed temporary unsupported behavior), Some digest
delegates revoke_digest. Do NOT preimplement malformed Ok path. Both1/1 GREEN,
full lead delta/raw review before native complete. This accepts valid-cookie
scope only; full cookie contract intentionally incomplete until T5b.

Test-only assert_fixture(row,original,expected_revision,marker) may compare
input-fixture fields plus independent literal marker/revision; no re-derivation
from the actual post-call row. Useful for the immediate second public scenario.
No generic async dispatch traits or new production getter.

## T5b Malformed No-Op

New test-only revoke/malformed.rs. Public same scenario both adapters with a
fresh owned store and NO public storage operation before:
```sql
ALTER TABLE of_browser_session RENAME TO of_browser_session_unavailable;
```
No DROP/DELETE; no cached metadata statement can still reference renamed table.
Use normal policy, empty keyring, Failing clock. Malformed samples: empty,
length2/63/65, uppercase64, leading whitespace, exact64 with zz/nonhex/0x,
UTF8 e-acute repeated32 (64 bytes, not ASCII). Static sample labels only.
Every malformed call must Ok despite missing metadata+failing clock.
Valid literal control afterward MUST Unavailable (real metadata path fails).
This proves no metadata/clock dependency; source review proves early return
before any DB call, not an independent count of transaction attempts.

Actual T5a None->InvalidSession must yield true dual RED on malformed first;
only then change None branch to immediate Ok. Both GREEN, no parser refactor.
Only AFTER that cycle add coverage of existing digest idempotence (no new impl):
available fresh valid fixture, Failing clock; valid unknown lower f*64 and
DIGEST_LITERAL-as-cookie both Ok and exact original row unchanged. Keep semantic
distinction malformed-before-I/O versus unknown-after-coherent-committed-read.

Do not write all future wrappers upfront; one failing behavior at a time.
Unknown coverage honestly GREEN-on-add. Distinct before/after/each attempt logs;
never overwrite. T3 timeline and T4 failed scratch logs stay open/missing.

## Scope And Verification

New test files each<200L; parent revoke.rs declarations only. Canonical parser
already moved/reviewed in T5R, so no refactoring during R/G. No shared SQL guard
extraction, actor, purge, HTTP, MCP credential or authorization-frame integration.
Each tracer narrow SQLite/PG wrapper(s)+fmt/diffcheck, save all raw even failures,
native start before edits, no complete until lead review/authored evidence.
One final H3 full session gate remains reserved. No commit/push.
