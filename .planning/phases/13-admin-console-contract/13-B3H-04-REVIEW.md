# H4 Default Claude Review And Lead Adjudication

Two fresh independent Claude Code2.1.325 lanes returned actual exit0, tools0,
MCP0, denials0, policy verified. Both CLI/API labels MiniMax-M3.1-Flash/[1m];
not independently verified backend identity or official Claude proof. No model
argument/routing changes. No raw CLI streams persisted. Global chained egress
receipts/outcomes recorded before/after sends; SDK endpoint/body not observable.
Artifact root:.tmp-b3h-revoke/h4-purge/review/{spec,standards}.run.

Inputs: immutable full1033line task-start delta/13Rustfiles plus normative/context
excerpts; reports do not cover future remediation. Root read both sanitized
reports and receipts. Skills code-review and gstack-claude invoked with task-start
snapshots instead of Git/PR base; no fetch/commit/push. Reports remain separate.

## Spec Axis

Two Medium reports have one root cause: every commit error maps Unavailable, and
no COMMIT-time40001 fixture distinguishes a definite aborted transaction from
unknown acknowledgement. ACCEPT. Frozen SPEC138-140 retains raw SQLSTATE through
commit;191-196 declares known conflicts retryable. H4 plan forbids retrying an
UNCERTAIN commit, not retry after a definite DB error that aborted the transaction.
Purge-specific minimum fix: static classify commit errors, retry known conflicts
as complete new attempts; transport/unknown errors remain Unavailable/no retry.
No permission widening, unknown-success replay, or changes to other lifecycle
operations. First reproduce with owned deferred constraint trigger raising40001.

Reviewer cited shortened nonexistent SPEC filename; actual normative file is
13-B3H-SESSION-STORE-SPEC.md. Parent adjudication uses actual source, not shorthand.

## Standards Axis

- High PK/extra-row claim: REJECT false positive. bounds.rs builds `last` solely
  as independently specified expected survivor; there is NO insert of `last`.
  Actual inserted rows are257 expired+1live, and real batch tests passed on both
  engines. Expected object correctly equals the final literal input row.
- Medium oversized-result proof: source currently DOES bound CASEs in SQL gateway;
  root personally inspected them per SPEC295-299. Error assertions alone do not
  prove allocation behavior. Accept as automated regression-protection gap, not
  current oversized-read defect. Add an adapter SQL-shape golden test, labelled
  query-shape protection, not auth/performance/OOM proof; no production hooks.
- Low max-usize coverage: accept explicit green-on-add coverage gap from H4 plan.
  Add alongside257 using fresh owned stores; current inclusive guard already safe.

## Next

Parent main-session contract resolution complete. Delegate bounded remediation
under existing ACTIVE native H4 wrapper; TDD public commit-time40001 RED then
minimum GREEN, no synthetic history. Add existing-invariant/MAX coverage honestly.
No broad rerun; targeted tests+affected clippy/fmt/SQLguard and updated delta
lead review. Native acceptance remains pending. No second external recheck yet.

Remediation delivered and lead accepted: authoritative test/source readback is
13-B3H-04-VERIFICATION.md, with139line correction delta and immutable receipts.
All accepted issues addressed; original two lanes not rerun or misrepresented
as post-fix independent reviews. No new blocking issue in lead remediation review.
