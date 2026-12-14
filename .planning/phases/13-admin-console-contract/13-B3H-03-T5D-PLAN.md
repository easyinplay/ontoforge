# H3 T5d Private Handle-Guard Extraction (Review Refactor Accepted)

Prerequisite T5c source/raw/native accepted. Frozen parent PLAN17..24 puts
private session_handle_guard in parent mod.rs, shared by touch/revoke (later
purge). No public interface/behavior change; no fabricated RED. Strategic/
phase/brainstorming skipped: exact existing three-predicate mechanical move,
not new design. Main session settled verification below before delegation.

## Root-Authored Guard

Place directly after digest_of_raw in mod.rs, not a new trait/module/getter.
Use qualified trait calls below: importing ExprTrait in parent makes unrelated
i64.min ambiguous with Ord::min. No body-scoped imports or deadline rewrites.

```rust
fn session_handle_guard(
    digest: &[u8; 32],
    generation: u64,
    revision: u64,
) -> sea_query::Condition {
    sea_query::Condition::all()
        .add(sea_query::ExprTrait::eq(
            sea_query::Expr::col(sea_query::Alias::new("session_id_hash")),
            digest.to_vec(),
        ))
        .add(sea_query::ExprTrait::eq(
            sea_query::Expr::col(sea_query::Alias::new("generation")),
            generation.to_be_bytes().to_vec(),
        ))
        .add(sea_query::ExprTrait::eq(
            sea_query::Expr::col(sea_query::Alias::new("revision")),
            revision.to_be_bytes().to_vec(),
        ))
}
```

In restore::update_touch replace ONLY the three original handle and_where calls
with `.cond_where(session_handle_guard(digest, parsed.generation, parsed.revision))`.
In revoke_locked similarly `.cond_where(session_handle_guard(digest,generation,revision))`.
Import helper privately into each child. All revoked NULL/activity/idle/identity/
absolute guards remain byte-for-byte expression-equivalent; keep setters, exact
affected-row mapping, counters, loops, locking, clock and commit logic unchanged.
Parent module doc now truthfully lists create/restore/touch/digest-cookie revoke
storage primitives, purge/login/OIDC/MCP/authz integration still not provided.

## Pinned API Evidence

Context7 /websites/deepwiki_seaql_sea-query: AND cond_where grouping. Exact
workspace and cached crate1.0.2 verified in Cargo.lock and local registry:
query/update.rs605..636 exposes inherent cond_where (no extra trait import);
query/condition.rs432..434 and_where delegates cond_where;682..700 flattens
non-negated All conditions under AND. Chain/or_where mixing panic is irrelevant:
neither changed caller uses Chain/or_where. Earlier guessed conditional.rs path
does not exist; correct file is condition.rs. Do not repeat search guesses.

## Baseline Before Runtime Source Edits

New test-only revoke/handle_regression.rs (<200L), parent declaration only.
1. Make existing sc_touch_advances_activity_idle_revision pub(super), keep body
   except snapshot assertion becomes bool/static message (no cipher echo).
   wrappers handle_guard_touch_{sqlite,pg} call same scenario, fresh stores.
2. shared scenario handle_guard_isolation_{sqlite,pg}: fresh store, public create
   twice with evidence(1000,1000)/ring/policy/Fixed1000. Keep both issued cookies
   in their original secret containers, borrow only, no copied values/logging.
   Both initial generation/revision1 per frozen SPEC118; Inspect may assert
   rows2/literalBE1 before operations. Boolean distinct digest assertion.
   At Fixed1001 revoke FIRST cookie successfully; subsequent restore FIRST
   InvalidSession, SECOND restore succeeds with subject sub_test. Shared zero
   counters deliberately discriminate AND versus weakened OR over non-targets.
   No private helper tests, production hooks/getters or new query literals.
3. Also select existing revoke_cookie_literal_{sqlite,pg} to cover revoke with
   independent nonzero generation7/revision9 (swapped argument detection).

Run these SAME3 SQLite/3 PG wrappers BEFORE runtime source extraction, retain
baseline-{sqlite,pg}-attempt1 logs. No helper/placeholder source edits until both
baselines GREEN. This is existing behavior coverage, not new-feature RED.
Then mechanical source extraction and SAME3+3 after logs, separate files.
No full H2/T3/T4 reruns; final H3 broad gate remains reserved once.

## Evidence And Limits

Native pre-edit intent/start with isolated t5d-native-home, before/ source/tests
snapshots, complete unified.diff, all attempts unique/no overwrites, fmt/diffcheck
at end. Source/tests ASCII/imports top, narrow changes only. Lead reviews full
delta/raw before native completion. Genuine behavior failure returns to lead,
not rewritten expected values. No T6/rt-multi-thread/purge/auth/HTTP/MCP/deps,
network/model/globalconfig/token/commit/push. T3/history gaps remain explicit.

## Lead Review Corrections (Original Attempts Retained)

Root original recipe mistakenly said initial0/0; independently read frozen
SESSION-STORE-SPEC118 and confirmed1/1, not deriving expected from production.
baseline-sqlite-attempt1 fixture failure is NOT a SUT regression/RED.
Both baseline3+3 preserved, then after compile E0034 exposed top-level trait
collision. Function-scoped workaround violates imports-at-top; use exact UFCS
above, no import. Drop unused COOKIE_LITERAL from new regression imports.
Parent doc should say implemented storage primitives, not incomplete revocation:
"Creation, restore/touch and revocation by digest or canonical cookie are storage
primitives; full session integration is not enabled." Keep purge/OIDC/CSRF/MCP/
login exclusions and trusted evidence requirement. Preserve original artifacts,
new review-after3+3 only, no need rerun frozen successful baselines.
