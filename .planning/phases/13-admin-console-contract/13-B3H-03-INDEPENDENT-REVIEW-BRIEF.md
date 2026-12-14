# Independent H3 Codex Review Brief (Lead Authored)

The owner explicitly authorized Codex CLI for this independent review. This
supersedes the previous fixed-gpt-6-1-sol launch prerequisite; do NOT stop merely
because actual backend metadata is unavailable. Do NOT self-certify a model.
The host will separately record CLI/requested model versus trusted actual
backend evidence if any. No Claude CLI, no credentials/config/history probing.
Fresh session, static read-only review, no source edits/tests/commits or nested
agents. Read only relevant repository source and authoritative specs below.
Do not read prior lead REVIEW/findings/progress/verification documents or temp
evidence, personal history, deployment/model configs, credentials, token-incident
raws, clipboard or external data. No MCP tools, web search or network/service
calls; the authorized model API transport is handled by the host only.

## Scope

crates/ontoforge-storage/src/browser_sessions/{mod,cookie,restore,revoke}.rs;
relevant session transaction/bounded projection code in src/sql_exit.rs;
tests/browser_sessions.rs and browser_sessions/{restore,revoke}.rs plus revoke/
cookie,malformed,guarded,handle_regression,robustness,terminal,actors*,reopen tests.
Authoritative13-B3H-SESSION-STORE-SPEC.md,13-B3H-SESSION-DDL.md, H3 PLAN/clarifications,
ADR0033/0034; supporting auth identity/key/snapshot/time interfaces as necessary.
Do not reinterpret storage evidence as completed browser authentication.

## Required Challenges

- Canonical lower-hex cookie64; raw32 stays secret-owned/zeroized even partial
  parse failure, canonical domain-separated digest, no secret Vec/getter/logging.
- Malformed revoke_cookie Ok before DB/clock; valid delegates digest path.
  Unknown digest/valid replay and already revoked coherently idempotent.
- Non-NULL prior revocation marker always wins (even invalid/future/negative)
  before malformed counters/clock/key/time. Otherwise exact binary8 full-u64
  generation/revision required; malformed bounded counters Unavailable.
- Root private All(digest32,genBE8,revBE8) exact AND; unrevoked guard retained,
  touch other timeline predicates unchanged. Update only marker/revision for
  revoke, saturating MAX preserves revocation without wrap or generation change.
- Locks/snapshot/clock fresh post-lock, bounded3 conflicts retries from fresh
  state. Zero UPDATE Conflict, multi Unavailable/no retry. Commit uncertainty
  Unavailable; do NOT claim every Unavailable implies rollback/no mutation.
- Revocation deliberately independent of keyring/policy/expiry/snapshot contents,
  not a missing authentication check: no HTTP/login/MCP/authz frame integration
  exists. Digest handle is not a credential, future callers need protected Action.
- Test discrimination: independent literal counters/digests, no post-output
  expected data, no earlier rejection masking; race/reopen claims bounded:
  SQLitePending only, PG actual owned lock observer, fresh EditStore not process
  restart. Cleanup failure outcomes not mistaken for successfully joined tasks.

You are the Spec/Security lane; a separate fresh Codex session checks Standards.
Report confirmed findings first, severity/repository path/line/call path/repro
scenario; cite the relevant spec. If none, explicitly say so. Skip tool-enforced
style, focus on correctness, regressions, security and test gaps.
Then give assumptions/residual risks. Distinguish hypotheses from proven
mechanisms; never promote test scheduling to production deadlock. Do not infer
PR lifecycle or deployment readiness. Do not repeat prior test suites.

Never quote cookies, digest/nonce/key/cipher/claim values, URLs, credentials or
source fixture canaries; use symbol/field names and line refs. No full source
dumps. Keep report under1500 words. Do not output COMPLETE as a workflow or
release assertion. Your report is advisory until the lead verifies each claim.
