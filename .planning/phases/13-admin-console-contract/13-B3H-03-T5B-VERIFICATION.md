# H3 T5b Malformed No-Op And Unknown Coverage

Root reviewed original/full review unified diffs and all original/raw review logs.
Base D:/DataSpellProjects/ontoforge/.tmp-b3h-revoke/t5b/:
- red-{sqlite,pg}-attempt-1.txt: malformed empty -> InvalidSession before fix.
- green-malformed-{sqlite,pg}-attempt-1.txt: each1/1, ten labels, before unknown
  wrappers were added (filtered52/67).
- green-unknown-{sqlite,pg}-attempt-1.txt: each1/1; existing digest idempotence,
  not new production behavior, full original row unchanged with failing clock.
- green-malformed-{sqlite,pg}-review-attempt-1.txt: each1/1 (filtered53/69),
  stronger valid64+leading-space sample and working-clock valid control.
- fmt-review-attempt-1.txt and diffcheck-review-attempt-1.txt: exit0.

Only new behavior: None parser result acknowledges before DB/clock; Some still
delegates exact digest. Empty ring/failing clock/missing metadata do not gate
malformed. Fixed1001 valid control Unavailable isolates unavailable metadata.
Source review, not an independent transaction-count oracle, proves pre-DB return.
No refactor or speculative cases inside initial R/G; unique originals retained.
Native intent/start preceded edits. T5a archived13-B3H-03-T5A-VERIFICATION.md.
No full H3/Phase13/UAT/login/release/SDK-host or historical-order acceptance.
