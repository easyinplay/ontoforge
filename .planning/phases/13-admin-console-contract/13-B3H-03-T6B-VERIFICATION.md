# H3 T6b Fresh-EditStore Reopen Coverage

Lead read entire153L delta and raw in .tmp-b3h-revoke/t6b/:
- green-sqlite-attempt-4.txt: two wrappers passed,SQLITE_EXIT0.
- green-pg-attempt-2.txt: two wrappers passed,PG_EXIT0,cached18.6.1.
- fmt-attempt-2.txt and diffcheck-attempt-2.txt: explicit zero exits.
- Original import/format attempts kept, no fake SUT RED.

Fixture setup/no-op restore1000, revoke1001 (revoked case only) completed BEFORE
new EditStore opened. Same DB/schema and normal keys/policy. Revoked restore1100
denies without other expiry masking, repeated revoke with failing clock Ok and
full row original except marker1001/rev10. Expired restore1300 denies at exact
old idle boundary (identity1800/absolute87400 otherwise valid), full row9/None
unchanged, no renewal. Original input fixture/cipher preserved, not post-row
expectations or re-sealed RNG fixture. Four wrappers, no runtime/Cargo changes.

Original store remains alive. This is fresh-store reopen evidence, NOT creator-
exit, PG-server/process restart, full browser login or RBAC/MCP authorization.
Pre-edit native intent/start t6b-native-start.txt; actual completion pending.
Prior actor evidence13-B3H-03-T6A-VERIFICATION.md. Final H3 functional gate and
exact-model independent review still outstanding, historical/T3 gaps retained.
No Phase13/UAT/release or complete workflow claim; no commit/push.

Actual t6b-native-complete.txt verified EXIT0 and complete ledger personally
read by lead. T6b accepted in fresh-store scope only.
