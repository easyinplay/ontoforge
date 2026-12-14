# B3m01: Console ID-token Validator

Status: scoped delivery complete. User chose explicit extra-audience trust.
Implementation, full parent review, two independent reviews and actual native
completion/readback passed. Canonical evidence:13-B3M-01-VERIFICATION.md.
Canonical comparison:13-B3M-01-DISPOSITION.md in Phase13 directory.
B3l01 pending-login module/native accepted. Latest source baseline413 paths:
.tmp-b3l-login-transaction/source-final.json, verified and copied into
.tmp-b3m-id-token/source-before.json.

Frozen §6.2 requires a NEW console-client ID-token validator, distinct from API
bearer audience, checking nonce/aud/azp plus signature/issuer/time. Crypto/JWKS
reuse must be internal extraction, not verbatim reuse of the API bearer verifier.
Current pending-login consumption supplies expected nonce/verifier/local return,
but does not authenticate a Principal. Session identity evidence capture relies
on prior trusted validation; established-session persistence remains separate.

Research collects official OIDC/RFC and comparable-product implementation facts,
then local bearer/JWKS/evidence capabilities and actual locked-library behavior.
No parent candidate is supplied to research or the later independent SWE-2 call.
During research there were no source edits, listeners, routes, deployment secrets
or gate waiver. Later implementation follows the locked PLAN and scoped SUMMARY.

GSD quick init and isolated native research intent/prompt already returned0.
Native prompt:.tmp-b3m-id-token/research-prompt.stdout, max_iterations3.
It requests sonnet but available run_subagent schema has no model selector;
ordinary research model routing is not guaranteed and must not be claimed.
The subsequent design second opinion must explicitly select swe-2-high via CLI,
verify export model/tool-call records, and receive requirements/state/constraints/
facts only. Main compares separately; user decides substantive disagreement.

Completed B3l01 remains at13-B3L-01-VERIFICATION.md; A5/Windows HTTP/full login
remain incomplete. Research/native receipts for this task do not clear them.

Research agent5fa476da completed with literal promise, wrote84-line note with24
references:.planning/research/b3m01-id-token-validation-research.md.
Main has read all84 lines including23–37 and reverified unchanged413 baseline.
Research admission/readback is research-complete.* / research-readback.json.
Parent initial judgment is separately frozen in parent-initial-judgment.md;
swe2-question.md contains facts/requirements/constraints, not that judgment.
Explicit CLI --model swe-2-high completed in shell608a42 with exit0/empty stderr.
Export model labels SWE-2 High/swe-2-high, zero tool calls and unchanged413 source
were verified in swe2-readback.json. No candidate was supplied in the question.
Parent recommends explicit additional-audience trust; SWE-2 recommends azp-only
acceptance of extras. This is a material accepted-credential policy difference.
Actual locked jsonwebtoken11.1.0 behavior differs materially from strict session
time/ID-token profile requirements; official azp wording also varies by errata.
Use factual note, not training assumptions. Source session_identity module has an
old '(no persistence exists)' comment; research correctly did not treat it as
whole-repo truth. No source edits made while collecting facts.

Implementation handoff: task-deliver intent/prompt registered in same isolated
native-home, max_iterations20. Worker owns only PLAN-allowed auth files and
.tmp-b3m-id-token/worker/; parent owns state/research/opinion/native admission.
Worker report read:44 focused tests(19 new+16 pending+9 identity),3 doctests,
clippy/fmt/strict docs pass on419 paths;411 protected original paths unchanged,
2 authorized old-file hunks,6 new files. Cargo graph458 unchanged. Delta1424 lines,
SHA2567f98196d8691bcd016cac8dfbb558ab580777031e3e30e627b1992649e182d08.
All material under .tmp-b3m-id-token/worker/.

Parent read all427 production/956 test lines and both old hunks, audited all35
receipts, nine stable behavioral pairs and exact authorized byte replacements.
Spec b9c67d5e and Standards3f8c86f2 completed with no blockers. GSD verify-init→
progress retained Phase13 incomplete. Task-deliver returned exit0/evidence:verified;
complete checkpoint, empty workflow/intent store and source419 unchanged read back.
No full A5/HTTP/browser acceptance. Research's none_declared remains distinct.
No active agents or unfinished delivery work for B3m01.

Worker evidence caveats:01 compiler RED overlapped initial scaffold edits, excluded
from genuine RED. Nine stable behavioral pairs02/03,04/05,06/07,08/09,10/11,
12/13,14/15,16/17,19/20. Final gates27 clippy,28 focused,30 docs,31 fmt,32 proof
doctests,33 fixtures,35 integrity. All failures retained. Worker fixed helper
CRLF assertion only, preserved session_identity functional bytes including CRLF.
