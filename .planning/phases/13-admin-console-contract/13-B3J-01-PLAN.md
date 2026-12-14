# B3j01: Pure Request Credential Carrier Selection

Status: scoped source/tests/native functional accepted;13-B3J-01-VERIFICATION.md.
User explicitly chose split-track progress: B3i02/Windows remain BLOCKED.
Independent non-HTTP work only; no route activation or waived gate.
Requirement:13-01-CONTRACT.md6.4 mixed credentials rejected, ADR0033.

## Scope And Governance

Existing Phase13, no strategy/new-phase discussion restart. Main-session
subtask design review completed; native superpowers:brainstorming unavailable
after plugin discovery/invocation. Do not claim native brainstorming.
GSD execute-phase invoked and init.execute-phase13 returned0; not whole-phase
execution/acceptance. Generic-agent workaround only, no actual model-ID claim.
PWF initial PWF_PLAN_DIR selector returned empty; corrected explicit
PLAN_ID=13-admin-console-contract + resolver positional .planning/phases
returned exact selected directory. No fallback root plan or script changes.
Main owns task_plan/progress/findings/STATE; worker owns only bounded source/raws.

## Public Interface / Test Seam

NEW ontoforge_auth::request_credentials module:

select_request_credentials<'a>(
    authorization_values: &[&'a [u8]],
    cookie_values: &[&'a [u8]],
) -> Result<RequestCredential<'a>, CredentialSelectionError>

RequestCredential: Absent, Authorization(&'a [u8]), SessionCookie(&'a [u8]).
Borrow exact credential bytes, no copy/owned secret or string serialization.
Authorization is an OPAQUE complete field, NOT a verified Bearer token.
SessionCookie is an HTTP carrier value, NOT a canonical/valid stored session.
Success does NOT authenticate/grant permissions or authorize cookie mutations.
Debug always static/redacted, never include credential bytes.

Errors: Ambiguous, Malformed, TooLarge, static Display and payload-free Debug.
Tests cross this public function/enum/errors only; no socket, DB, mock internals,
JWT verifier, system time, entropy or actual user credential.
Owner delegated independent non-HTTP work; main selects this public seam from
the already accepted mixed-credential rejection requirement.

## Locked Parsing Rules

1. At most32 total field values and16384 aggregate bytes across the two lists.
   Reject count/byte excess (including checked-size overflow) with TooLarge
   before parsing. Empty field values count toward count cap.
2. Header bytes must be ASCII visible0x20..0x7e or HTAB. Reject other bytes
   (NUL, CR/LF, DEL, non-ASCII) anywhere, even unrelated cookies: Malformed.
3. At most one Authorization field, even identical duplicates: Malformed.
   Empty or entirely SP/HTAB Authorization: Malformed. Preserve exact full
   nonempty field, including its scheme/spacing; do NOT parse/normalize Bearer,
   accept it as authenticated, or silently fall back to cookie.
4. Cookie fields form semicolon-delimited segments. Trim only SP/HTAB around
   each segment. Exact case-sensitive target name "__Host-of_session".
   All other cookies/empty segments are ignored; unrelated malformed segments
   without '=' are ignored (but rule2 still applies).
5. Split pair at FIRST '=' only. If name trimmed of SP/HTAB matches target
   but differs from actual name, reject Malformed; target without '=' also
   Malformed. Never silently ignore a malformed target.
6. Target value must be nonempty RFC-style cookie-octets:
   0x21,0x23..0x2b,0x2d..0x3a,0x3c..0x5b,0x5d..0x7e.
   No quote, comma, backslash, whitespace/control; '=' inside value is allowed.
   No unquoting, URL decoding, percent decoding or case folding.
   This module does NOT enforce stored-session64lowerhex format; that stays
   in BrowserSessionEvidenceStore. Arbitrary valid cookie-octets are candidates,
   not usable sessions. Input raw bytes are never exposed in diagnostics.
7. Duplicate target cookies (same/different values; same/different Cookie
   fields) => Malformed. Header splitting cannot select first/last wins.
8. After resource/syntax/duplicate checks: Authorization+target => Ambiguous;
   otherwise return sole candidate, or Absent if none. Invalid syntax may
   produce Malformed rather than Ambiguous, but NEVER a successful fallback.
9. Do not integrate with context::build or HTTP/MCP yet. No authentication,
   CSRF, origin, OIDC, persistence, Host/config or key behavior changed.

## Allowed Source / Vertical Execution

Only crates/ontoforge-auth/src/lib.rs (one module export/documentation),
NEW src/request_credentials.rs, NEW tests/request_credentials.rs.
Keep implementation<200lines and tests readable; if needing extra source/test
file, return to main before expanding scope. No dependencies/lock changes.
Do not touch B3i02 nine files or existing auth/session/SQL/test helpers.

One behavior/test then minimum code, record actual RED and GREEN separately:
- Absent (initial missing-module compilerRED explicitly labelled).
- Opaque Authorization preservation.
- Sole session cookie from unrelated pairs.
- Mixed credentials denied.
- Duplicate Authorization, duplicate cookies within/across fields.
- Missing/empty/malformed target forms, quoted/invalid cookie octets.
- Header controls/non-ASCII denied; never fallback on malformed alternatives.
- Exact/max+1 bytes, exact/max+1 field counts, including empty values.
- Case-sensitive exact target, first '=' semantics and ignored other cookies.
- Redacted Debug/Display controls for all candidate/error variants.
If behavior inherited GREEN, record that honestly, do not fake RED via mutation.
No bulk upfront tests/anticipated implementation; tests boolean/static failures
must not print raw candidate values, including synthetic canaries.

## Verification And Truth

Cargo offline/locked, remove ONTOFORGE_PG_URL/PROFILE. Actual public target
discovery + exact RED/GREEN jobs and final whole new target, direct subprocess
exits/argv/raws immutable under .tmp-b3j-credentials/worker.
Existing non-network auth regressions: session_time/session_time_invariants/
session_keys/session_identity (separate target counts). Auth all-target Clippy
-Dwarnings compiles but does NOT run OIDC/wiremock/network tests. Offline fmt,
bounded diff/new-file whitespace and source manifests. Do not rerun broken HTTP
or claim those tests passed. Preserve B3i02 native fail and historical gaps.
Parent reads full diff and raw RED/GREEN before scoped acceptance. No commit,
push, production keys, external model/network/install or global settings.
No COMPLETE until actual scoped criteria pass; no phase/login/UAT acceptance.

Native wrapper observation: explicit compiled CLI with isolated CODEX_HOME
returned0 for intent/prompt/start and created native-home/harnessed/
current-workflow.json (task-deliver, active). Printed per-repo checkpoint file
is absent at readback. This proves an isolated active marker, NOT durable
checkpoint/completion acceptance. Parent owns one bounded later gate attempt
after source/raw review; no force, global-state repair or older-slice acceptance.
Final scoped completion returned0/evidenceverified; both canonical checkpoint
and current-workflow complete read back. Scope/metadata limits in verification.
