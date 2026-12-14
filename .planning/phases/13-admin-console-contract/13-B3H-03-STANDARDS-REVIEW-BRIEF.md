# Independent H3 Codex Standards Review

Fresh independent read-only Codex CLI session, owner explicitly authorized.
Actual backend identity is recorded separately by host when trustworthy; do
not self-certify a model. No writes/tests/commits, nested agents, MCP/web/network
tools, credentials/config/history/clipboard access. Read repository source only.
Do not read prior REVIEW/findings/progress/verification or temporary evidence.
The model API transport itself is authorized and handled by host.

## Fixed Scope

Uncommitted H3 implementation, including untracked files (not branch...HEAD):
crates/ontoforge-storage/src/browser_sessions/{mod,cookie,restore,revoke}.rs,
relevant src/sql_exit.rs session adapter sections, tests/browser_sessions.rs,
tests/browser_sessions/{restore,revoke}.rs and revoke/ helper files, especially
cookie/malformed/guarded/handle_regression/robustness/terminal/actors*/reopen.
Supporting auth identity/key/snapshot/time interfaces only when needed.
Do not broaden to the whole Phase13/admin UI or unrelated dirty-worktree files.

Standards sources verified present: CONTRIBUTING.md and .claude/CLAUDE.md.
Read both and relevant enclosing documented repo standards. Cite source/rule
for every hard violation. Existing documented repo conventions override the
heuristics below. Skip anything tooling already enforces.

## Smell Baseline (Heuristics, Never Hard Violations)

- Mysterious Name: name hides purpose; rename honestly or clarify the design.
- Duplicated Code: same logic in several hunks; extract the real shared shape.
- Feature Envy: method uses another object's data more than its own; move it.
- Data Clumps: same fields repeatedly travel together; consider a coherent type.
- Primitive Obsession: primitive obscures a domain concept; consider a small type.
- Repeated Switches: same repeated type dispatch; consider polymorphism or one map.
- Shotgun Surgery: one change scattered across modules; gather related behavior.
- Divergent Change: unrelated reasons to edit one module; separate responsibilities.
- Speculative Generality: abstraction/hooks without an actual need; inline/remove.
- Message Chains: caller depends on a deep navigation path; hide the walk.
- Middle Man: wrapper only delegates without purpose; call the real target direct.
- Refused Bequest: implementation rejects most inherited behavior; use composition.

Always label possible smells as judgment calls; avoid turning a 1-use extraction
into worse indirection just to satisfy a heuristic. Do not demand implementation
outside the frozen storage-only boundary. Known intentional architecture:
evidence store grants no permission, digest handle is not a credential, public
operations are not HTTP/login/MCP authorization, integration is unfinished.

Report ONLY the Standards axis; a separate fresh Codex session checks Spec/
Security. Under400 words: per relevant file/hunk give hard violations with exact
documented rule, then possible smells with a quoted SMALL symbol-only hunk and
trade-off. If none, explicitly say no findings; state residual coverage limits.
No source values, cookies/digests/keys/nonces/ciphers/claims/canaries/URLs in output.
Use repo paths/line numbers/field or function names. No COMPLETE/release claim.
