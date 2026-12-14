# B3j01: Scoped Functional Acceptance

Status: pure-module source/test criteria accepted after main readback.
Native scoped functional checkpoint accepted after explicit bounded readback.
Not authentication, HTTP integration, browser login, UAT or Phase13 completion.
B3i02/Windows TCP gate remains BLOCKED, per user's split-track decision.

## Delivered Interface

ontoforge_auth::request_credentials::select_request_credentials selects one
borrowed opaque Authorization field or __Host-of_session cookie candidate,
or Absent. Mixed credentials return Ambiguous; duplicate/malformed carriers
reject without fallback. Resource guards:32 values/16384 aggregate bytes.
Global forbidden header bytes reject, including in otherwise ignored cookies.
Cookie names are exact/case-sensitive, segments trim SP/HTAB only, values remain
opaque cookie-octets without decoding/unquoting or stored-session validation.
Debug/Display/errors contain static payload-free text.

This does not validate Bearer/JWT or canonical session-secret format, access
the store/keyring, authenticate callers, grant permissions, check CSRF/origin,
or wire HTTP/MCP/context routes. Those remain separate mandatory integrations.

Allowed source delta only:
- crates/ontoforge-auth/src/lib.rs:14-15 module export/documentation.
- NEW src/request_credentials.rs,117lines.
- NEW tests/request_credentials.rs,395lines added via bounded incremental edits.
No dependencies/lock, startup/Host or old HTTP tests changed.

## Actual Evidence

Artifact root:.tmp-b3j-credentials/worker.
REPORT.md has full provenance/matrix; jobs00..45 retain immutable direct argv,
PID/exit/timeout, stdout/stderr and exact source snapshots.
full-bounded.diff compares lib against worker baseline, NOT Git HEAD's older
auth module list; parent reconstructed it byte-for-byte,529lines total.

| Target / gate | Actual result | Direct exit |
| --- | ---: | ---: |
| request_credentials discovery |18 tests|0|
| request_credentials |18passed|0|
| session_time |9passed|0|
| session_time_invariants |4passed|0|
| session_keys |10passed|0|
| session_identity |9passed|0|
| auth all-target Clippy -Dwarnings |compile/lint only|0|
| offline/locked fmt final |passed|0|
| scoped diff/new-file whitespace/integrity |passed|0|

50 passed across5targets, NOT full-auth/workspace/HTTP or Linux Cargo acceptance.
All Cargo offline/locked, PG_URL/PROFILE removed, each child bounded600s.
No timeout; all owned children reaped, worker terminal.

TDD:12 behavioral RED101/GREEN0 pairs with identical test-source hashes across
each pair; every exact RED executed1failed, each GREEN1passed. Initial absent
test has a separately labelled missing-module compilerRED, not behavioralRED.
Five tests inherited GREEN; no manufactured RED. Within table-driven tests,
only first failing case has observed RED; GREEN executes the full case matrix.
Initial fmt1 from two test line-wrap differences retained; finalfmt0.
No source mutator or historical RED log regeneration.

## Main Review

Main read complete117-line implementation,395-line tests, exact two-line export
delta, full worker report and core raw RED/GREEN outputs. Independently verified
all12 pair exits/test hashes, one executed test per side, final counts, and
reconstructed complete bounded diff against the worker's actual baseline.
No blocking source finding. Review covered byte/count overflow guards, ASCII/
cookie-octet ranges, duplicate aggregation, no malformed fallback, exact target
semantics, borrowing/lifetimes, static diagnostics and no active-route consumer.

gstack-review checklist invoked/read and critical/main informational categories
applied to this bounded delta. SQL/concurrency/LLM/shell/time-window changes absent;
enum use limited to new module/tests, no production consumer by design.
This is main-session checklist review, NOT external Claude lanes, Review Army,
typed GSD agents, specified-model review or a native gstack completion claim.
No independent external security certification claimed.
Native code-simplifier unavailable after plugin/local discovery; manual
simplicity review found no justified extra abstraction/refactor. Gap remains.
Native brainstorming likewise unavailable; design was main-session review.

## Integrity And Remaining Gates

Worker start397 paths matched old manifest. End399 paths = old397 plus two new
files; only existing changed path is auth/src/lib.rs. Other396 remain exact,
including all B3i02 nine paths and root manifests/lock/toolchain files.
Artifact manifest pins326 owned artifacts; final readback reports no drift.
Parent independently rechecks source/artifacts after documentation closeout.
Synthetic canaries absent in retained runtime logs; no actual credential access.
No commit/push or global/network/provider/security setting changes.

At start, isolated CODEX_HOME created active current-workflow marker but the
printed per-repo checkpoint path was absent. Main did NOT infer completion
from the active marker. After source/raw review, actual bounded command:
`harnessed checkpoint complete task-deliver --result-file
.tmp-b3j-credentials/native-result.txt --summary <B3j01-only scope>`
returned0 / evidence verified, no force. Evidence:native-complete.stdout/
stderr/.exit and parent-native-readback.json in .tmp-b3j-credentials/.
Subsequent independent read found BOTH canonical checkpoint and current-
workflow complete at2026-11-17T02:11:28Z in the isolated native-home.
Earlier absent-at-start observation is retained, not an unresolved completion
block for THIS slice; older research/workflow proof is not retroactively fixed.

Generic current-workflow fields such as verify_mode=full, ship_ready and
ship_commits are runtime metadata, NOT evidence of full Verify, commits,
authorization to ship, PR/merge or release readiness. Accepted scope remains
only this module's source/tests/functional checkpoint. No result for this slice
clears B3i02 or historical/T3/M2/native-simplifier gaps. Further feature work
stays independent/non-HTTP; no login route enablement or first-admin/
authorization consistency acceptance implied.
