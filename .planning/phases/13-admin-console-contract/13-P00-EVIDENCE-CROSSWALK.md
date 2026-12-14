# Phase 13 P-00 evidence crosswalk

Preflight only. No new execution, waiver, or P-14 acceptance. Compared the [P-00 matrix](../../quick/261130-hmp-phase-13-p00-target-state-matrix-lock/PLAN.md) and [CONTRACT scenarios](13-01-CONTRACT.md#L756) with existing evidence. **L** = existing native listener run, **C** = existing component/store/startup-process evidence, **Missing** = no matching evidence found, **N/A** = explicitly inapplicable. Mixed entries distinguish partial coverage from a passing row.

## Evidence anchors

Test names below use these sources under `crates/`: **ST** `ontoforge/tests/console_login_startup.rs`; **ACT** `ontoforge/tests/console_login_activation.rs`; **LO** `ontoforge/tests/console_logout.rs`; **SI** `ontoforge/tests/console_session_introspection.rs`; **SE** `ontoforge/tests/console_session_evidence.rs`; **CA** `ontoforge-server/tests/cookie_auth.rs`; **H/R** `ontoforge-server/src/console_login_handler/tests.rs` and `console_login_response/tests.rs`; **PL/ID/TIME** `ontoforge-auth/tests/{pending_login,console_id_token,session_time}.rs`.

Native records: [P-13 regressions](P13-REMEDIATION.md#L21) for ST, CA, LO, SI, SE and default ACT; [P-02](../../quick/261130-kfj-phase-13-p02-production-handler-skeleton/SUMMARY.md) for H/R; [B3L-01](13-B3L-01-VERIFICATION.md) for PL; [B3M-01](13-B3M-01-VERIFICATION.md) for ID; [P-05 listener evidence](../../quick/261204-pvf-phase-13-p05-http-session-evidence/261204-pvf-SUMMARY.md) for TIME/SE; [P-07](../../quick/261205-v45-phase-13-p-07-cookie-mutation-request-pr/SUMMARY.md) for CA mutation controls; [P-11 rotation](../../quick/261207-w3a-phase-13-p-11-callback-rotation-drill/PG-VERIFICATION.md) and [S-25 parity](../../quick/261210-fwa-phase-13-s-25-isolated-http-backend-pari/SUMMARY.md) for opt-in ACT cases. These records describe historical local executions, not CI at a final HEAD.

## Configuration, routes and binding

| Row | Evidence and limit |
|---|---|
| M-01 | L: ST `real_serve_no_console_registers_no_login_routes`, login 404. |
| M-02 | L: same ST case, callback 404. |
| M-03 | L: LO `no_console_host_logout_not_mounted`. |
| M-04 | L: SI `no_console_host_introspection_not_mounted`. |
| M-05 | C: CA `f1_host_without_keys_401_non_enumerating`; Missing: C1 garbage Cookie 401 on the object listener. |
| M-06 | L: ST `real_serve_discovery_only_registers_no_login_routes_and_makes_no_provider_connection`, login 404. |
| M-07 | L: same ST case, callback 404. |
| M-08 | L: LO `incomplete_login_host_logout_not_mounted`. |
| M-09 | L: SI `incomplete_login_host_introspection_not_mounted`. |
| M-10 | L: discovery-only ST case `assert_cookie_unauthenticated`; no same-host Bearer positive control in that case. |
| M-11 | C: ST `complete_optin_under_dev_fails_closed`; HTTP N/A because no listener starts. |
| M-12 | L: ACT `production_activation_flow`, login 302 and covered rejections; see E rows. |
| M-13 | L: ACT `production_activation_flow`, successful callbacks and covered rejections; see E rows for downstream limits. |
| M-14 | L: LO `valid_proof_logout_exact_204_and_terminal_revocation`, `valid_cookie_logout_without_proof_is_csrf_rejected`, `anonymous_logout_exact_unauthenticated`. |
| M-15 | L: SI `valid_session_introspection_exact_shape`, `anonymous_introspection_exact_unauthenticated`, `garbage_and_revoked_cookie_exact_unauthenticated`; ACT `production_backend_parity` for idle-expired session rejection on protected read. Missing: expired Cookie on the introspection route itself; the parity expiry probe uses the object route. |
| M-16 | L: SE `s21_reopen_same_key_cookie_authenticates_exact_row`, `s15_bearer_plus_cookie_is_exact_auth_ambiguous`, and S-22/S-24; ACT activation only excludes 401/403 in its business read. C: CA `d1_garbage_cookie`, `d6_tampered_snapshot`, `f2_bearer_unaffected_on_equipped_host`. |
| M-17 | L: SE `s21_reopen_same_key_cookie_authenticates_exact_row` negative control and `s23_binding_removal_flips_exact_authorization_across_restart`, valid but out-of-scope Cookie gets 404. |
| M-18 | C: CA `h1_bearer_mutation_positive_control`, `h2_cookie_mutation_without_proof_is_csrf_rejected`, `h3_cookie_mutation_with_valid_proof_not_csrf_rejected`, `h4_wrong_proof_rejected`. Business writes only. |
| M-19 | C: CA `h7_repeated_proof_fields_rejected`, `h8c_origin_matrix_rejected_despite_valid_proof`, `h9_impersonate_header_is_forged_context`; L: LO `proof_for_other_session_digest_is_csrf_rejected`; Missing: real-socket business duplicate-proof coverage and management mutation. |
| N-01 | L: ACT activation login-start; C: R `login_start_composes_binding_cookie_with_policy_max_age`. |
| N-02 | C: same R cookie attributes; Missing: actual browser rejection behavior. |

## Errors, disabled state and response invariants

H `map_login_error_pins_every_variant` and `map_callback_error_pins_every_variant` establish component mapping, not production reachability.

| Row | Evidence and limit |
|---|---|
| E-01 | C: H mapping and `callback_policy_mismatch_is_defensive_unavailable`; ST `malformed_pending_login_fails_before_startup_side_effects`. |
| E-02 | C: H `login_discovery_unavailable_is_login_unavailable` and callback mapping; Missing: callback discovery failure on a listener. |
| E-03 | L: ACT activation, post-validation IdP denial and same-shape replay rejection. |
| E-04 | C: H both mappings, PL `capacity_never_evicts_valid_records_and_consumption_frees_a_slot`; no listener attribution for the two variants. |
| E-05 | N/A: reserved empty row. |
| E-06 | L: ACT activation, encoded off-list return rejected. |
| E-07 | L: ACT activation, wrong browser, replay and rejection cluster. |
| E-08 | L: ACT activation, missing file at consumption gives 503 and no new Cookie. |
| E-09 | C: H callback mapping; Missing: listener token-exchange failure. |
| E-10 | L: ACT activation nonce rejection; C: H callback mapping for validator assembly failure. |
| E-11 | L: ACT activation duplicate parameters; C: H `login_extraction_failures_compose_invalid_request_never_invalid_return_url`. |
| E-12 | L: ACT activation callback extraction rejection; C: H `callback_extraction_failures_are_cluster_and_never_touch_the_runtime`. |
| E-13 | C: H callback mapping; Missing: listener issuance failure 503. Disabled issuance 403 is D-01, not this row. |
| E-14 | C: H login mapping; Missing: listener transport/metadata mismatch. |
| D-01 | L: ACT activation disabled issuance denied without persistence (see [D-01.2](../../quick/261204-u1i-phase-13-d-01-2-atomic-login-issuance/261204-u1i-SUMMARY.md)); C: CA `e1_disabled_principal_401_plus_revocation`, `e2_pre_disable_use_then_disabled`. |
| D-02 | Missing: no operator break-glass procedure/evidence located; fixture SQL is not operator sign-off. |
| D-03 | C: CA `f2_bearer_unaffected_on_equipped_host`; [P-05 decision record](../../quick/261202-u6w-phase-13-p05-cookie-auth-core-offline/SUMMARY.md#L38) says the bearer user-mapping condition is false as built but still calls for owner ratification. Not a ratified N/A. |
| D-04 | C: CA `e3_piecemeal_per_session_death`; not atomic cascade. |
| X-01 | L: ACT activation login-start; C: R `binding_max_age_reads_the_same_ttl_the_flow_enforces`. |
| X-02 | L: ACT activation callback success, exact redirect and single session Cookie. |
| X-03 | L: covered ACT/LO/SI rejection paths; C: H mappings and R `login_error_envelopes_are_static_per_code_literals`; not every failure through a listener. |
| X-04 | L: LO `valid_proof_logout_exact_204_and_terminal_revocation`, including empty 204, no-store, no Cookie write and repeat 401. |
| X-05 | L: SI `valid_session_introspection_exact_shape`, `repeat_delivery_repeat_proof_and_durable_deadline`. |
| X-06 | L: ACT late callback/jar model, LO valid logout and SI exact shape; C: R `late_callback_response_never_rewrites_the_newer_binding`; modeled jar is not browser TTL evidence. |
| L-01 | C: real Host lifecycle but not HTTP behavior, `session_retention.rs` integration `host_retention_purges_due_rows_and_keeps_live_rows`, `purge_does_not_depend_on_readiness_or_traffic`; server unit cadence/batch cap; [P-12b native record](../../quick/261206-v1y-phase-13-p-12b-session-retention-schedul/progress.md) includes PG dual-worker storage evidence, not PG Host lifecycle. |
| L-02 | C: PL capacity bounds, non-eviction, pruning and expiry cases; not listener load evidence. |

## CONTRACT scenarios

| Scenario | Evidence and limit |
|---|---|
| S-14 | L: ACT activation wrong browser, replay, nonce and off-list return. C: ID `audience_set_requires_explicit_extra_trust_and_matching_present_azp` and PL `configured_returns_are_unique_bounded_and_canonical`. Missing: azp listener acceptance. |
| S-15 | L: SE `s15_bearer_plus_cookie_is_exact_auth_ambiguous`; bearer carrier syntactically valid, not an independently authenticated positive control. |
| S-16 | C: CA missing/wrong proof on business actions (M-18); L: LO missing/wrong-session proof **for logout only**. Missing: management write route and evidence. No approved deferral found; do not waive. |
| S-17 | L: LO valid logout and SE binding removal across reopen; C: CA immediate binding/role narrowing and TIME `issued_cap_deadline_rejects_at_equality`, `reverify_does_not_renew_issued_cap`. Missing: listener crossing the 15-minute identity-freshness boundary. |
| S-21 | L: SE `s21_reopen_same_key_cookie_authenticates_exact_row`, same Cookie/key/SQLite file; new Host/Store in the same process. |
| S-22 | L: SE `s22a_revoked_session_never_resurrects_across_reopen`, `s22b_terminal_expiry_beyond_absolute_deadline_exact_401`, `s22c_idle_expiry_across_downtime_exact_401`. The absolute case's wire 401 alone does not isolate expiry cause. |
| S-23 | L: SE `s23_binding_removal_flips_exact_authorization_across_restart`, removal **before** reopening; C: CA `c3_binding_removal_effective_next_decision` without reopen. Missing: dedicated listener removal **after** reopening. |
| S-24 | L: SE `s24_unknown_key_id_fails_closed_exact_401` and ACT rotation; C: SE `s24_missing_snapshot_key_startup_fails_closed` and `browser_session_startup::invalid_files_reject_without_overwriting_or_generating_keys`. Non-leakage evidence limited to checked outputs/files. |
| S-25 | L: ACT `production_backend_parity`, SQLite and isolated PG each 1/1, callback issuance, authorized reads, logout, revoked/unrevoked Host-reopen controls and idle expiry. Not database-process restart or PG absolute-expiry evidence. |

## CI boundary

`console_login_production.py` explicitly selects ignored cases: default SQLite activation + rotation, `--parity` SQLite/isolated PG, `--rotation-pg` isolated PG rotation. None is selected by the existing workflows. Keep CI status unverified and S-16 management open; do not infer either from the local evidence above.
