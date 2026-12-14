# B3k02: Startup Loading And Host Ownership

Status: scoped Windows component PASS; native leaf checkpoint PASS after readback.
Research then independent SWE-2 design opinion preceded implementation.
Comparison:13-B3K-02-DISPOSITION.md. Contract:quick261118-lss PLAN.

## Delivery

serve explicitly loads optional proof references immediately after snapshot
keyring loading, before query/auth/dev-key/store/listener operations. Omission
remains None. Invalid metadata/file yields the closed adapter's static message
and exit1, preserving snapshot error precedence.
The owned value is attached to ServerHost before Arc sharing. The existing
five-argument constructor defaults the new field to None. No handler consumes it.
Loaded policy retains its key/Origin after files change; no implicit hot reload.
Definition reload and OpenAPI export preserve their prior independent behavior.
Default --dev preparation can still have earlier effects.

## Tests And Source Review

Artifacts:.tmp-b3k-proof-runtime/. All resolving Cargo commands offline/locked.
Final-r2 receipts record direct exits and identical409-path before/after hashes:

| Receipt | Result |
| --- | --- |
| final-cli-r2 | 7 new request_proof_ cases passed;9 old startup cases filtered, not run |
| final-host-r2 | 5 passed:3 existing +2 new, no filtering |
| final-auth-r2 | 7 existing policy-file regression cases passed |
| final-clippy-r2 | CLI/server all-targets, -D warnings, exit0 |
| final-fmt-r2 | workspace check, exit0 |
| final-doc-r2 | CLI/server no-deps, RUSTDOCFLAGS=-D warnings, exit0 |

19 passed,9 new. New CLI cases stop before listening or use export/definition
reload. They cover closed error precedence, absence/valid-reference progression,
no generation/rewrite, snapshot precedence and independent commands.
Host checks use synthetic files/SQLite and public derive/verify, including
retention after key/config replacement and deletion.
Actual serve-to-Host assignment was source-reviewed; component checks are not
live HTTP handoff/acceptance evidence.

One genuine behavioral RED→GREEN pair has identical CLI-test hash. Old production
reported the missing query key, demonstrating missing proof preflight. Compiler
RED was distinct. Later cases inherited GREEN. Initial7 numeric-assertion clippy
lints were corrected; all failures retained and final gates rerun on final files.

Main reviewed the full429-line bounded delta and original RED/final receipts,
without blocking findings. Nine authorized files changed,400 protected paths
byte-identical. No added/deleted source paths. Original bytes of both extended
tests remain intact prefixes; five other test files have only7 mechanical field
initializers. Original unit/serve.test.rs and HTTP assertions are unchanged.
Evidence:bounded-diff.stdout, integrity.*, parent-review.json, source-after.json.

## Acceptance Limits

No listeners, original HTTP suite, Trino/PG fixture execution or Unix rerun.
Mechanical fixture changes were compiled, not executed. B3i02 remains failed/
deferred. No cookie login, authentication/permission change, complete CSRF,
Phase13/release acceptance or commit/push.
SWE-2 supplied independent design advice, not a source-code review. Native
brainstorming/simplifier/full-Verify limitations remain. No Warp/typed-role claim.
GSD verify-init→progress queries returned0 and explicitly retain Phase13
incomplete; no conversational UAT acceptance was invented.

## Native Disposition

Actual task-deliver guard returned0/evidence:verified, without force.
Checkpoint complete at2026-11-18T08:09:01.176Z and cleared isolated workflow/intent
stores were read back. All409 source hashes matched before admission.
Receipts:native-complete.*, native-readback.json.
This leaf cannot clear the omitted integration/platform gates.
