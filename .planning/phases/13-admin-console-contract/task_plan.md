# task_plan.md — Phase 13 Admin Console Control-Plane Contract

Thin authoritative index. Task detail lives in `13-01-PLAN.md`; design content lives in
`13-01-CONTRACT.md`; review decisions and corrected facts live in `findings.md`;
day-to-day state in `progress.md`.

Current delivery (2026-12-12): browser login/session surface delivered behind
explicit opt-in via the quick track P-00..P-13; S-14, S-15, S-21..S-25 and the
business half of S-16 evidenced on real listeners; both P-13 findings fixed.
Evidence: 13-P00-EVIDENCE-CROSSWALK.md; P13-REMEDIATION.md.
Next: B1 management foundation (registry + execution pipeline), which also
unblocks S-01..S-07 and the open management half of S-16.
Still open: A5 sign-off, P-12 production operator sign-off, P-14 acceptance,
D-03 owner ratification, CI evidence for the ignored end-to-end cases.
Phase 13 is NOT complete. B3i02 historical reset remains unattributed
(13-B3I-02-VERIFICATION.md).

## Part A — design contract (docs)

| # | Task | Ref | Status |
|---|---|---|---|
| A1–A4 | Contract v2 corrected per lead review (8 decisions) | 13-01-PLAN.md Part A | done |
| A5 | Design review + remaining §6.6 integration gates (ADR0033 accepted; scoped foundations exist; full login/platform acceptance pending) | 13-01-CONTRACT.md §6.6, §9.1 | pending |
| A6 | Docs-only verification (diff/links/contradiction) | VERIFICATION-13-01.txt | done |

## Part B — vertical implementation slices (pending, TDD mandatory)

| # | Slice | Ref | Status |
|---|---|---|---|
| B1 | Management auth foundation (ManagementPermission, Role.management, registry, idempotency, audit cols, delegation ceilings + lockout). Architecture locked 2026-12-14 in 13-B1-IMPLEMENTATION-NOTES.md (research + agy + fact-check + owner decisions: runtime-table separation for bindings, management compile folded into compile_scope, authz_epoch write-skew serialization, soft-guard + CLI break-glass lockout) | 13-01-PLAN.md B1; 13-B1-IMPLEMENTATION-NOTES.md | in_progress — B1a done; B1-1 (Role.management + management compile, S-01..S-03) starting TDD |
| B1a | Standalone closed `ManagementPermission` enum + serde/JSON-schema vocabulary only (no Role integration, no endpoints — deliberate security isolation) | crates/ontoforge-schema/src/ir/management.rs; tests/management_permissions.rs; B1a-TEST-EVIDENCE.txt | done — lead-reviewed |
| B1b | Local groups design + implementation: local group/membership/role-binding model distinct from ExternalGroup (product-accepted 2026-11-11); prerequisite before full management RBAC accepted. Needs design review for Subject/type compatibility + delegated membership first — no code yet | findings.md local-groups note; CONTRACT §5.4, S-27..S-32 | pending |
| B1c | MCP authorization protocol + identity design: official spec + independent opinion reviewed; external self-hosted AS + local revocable authorization preferred. Candidate AS/client capabilities and exact integration still gated; no runtime implementation | 13-MCP-AUTH-DISPOSITION.md; 13-MCP-COMPATIBILITY.md (+lead disposition); 13-MCP-KEYCLOAK-VERIFICATION.md; 13-MCP-CLIENT-VERIFICATION.md; CONTRACT §6.8, S-33..S-39 | in_progress — Authenticator+Codex client proofs done; local grant/revocation pending |
| B2 | Managed revision/ownership foundation (spec history, applyState/health, epoch, fencing, import) | 13-01-PLAN.md B2 | pending |
| B3a | Shared temporal eligibility policy (pure `check_session_time`, ADR 0033) — r2 lead-reviewed, 44 tests green (B3a-FINAL.log) | crates/ontoforge-auth/src/session.rs; tests/session_time{,_invariants}.rs | done — lead-reviewed |
| B3b | Snapshot keyring (immutable SecretBox registry, ADR 0033) | 13-B3B-KEYRING.md; crates/ontoforge-auth/src/session_keys.rs; tests/session_keys.rs; B3b-{TDD,FINAL}.log; B3b-REVIEW-r2.log; B3b-REVIEW-r3.log; B3b-VERIFICATION.md | done — lead-accepted 2026-11-13 |
| B3c | Bounded identity-evidence capture (in-memory, ADR 0033) | 13-B3C-IDENTITY-EVIDENCE.md; crates/ontoforge-auth/src/session_identity.rs; tests/session_identity.rs; B3c-VERIFICATION.md | done - lead-accepted 2026-11-13 |
| B3d | AEAD dependency acquisition (chacha20poly1305 =0.11.0, authorized scope) | B3d-DEPS.md; B3d-DEPS.log | done — lead-accepted 2026-11-13 |
| B3d-AEAD | Byte-level snapshot AEAD seam (XChaCha20-Poly1305) | 13-B3D-AEAD.md; B3d-AEAD-VERIFICATION.md; B3d-AEAD-REVIEW-r3.log | done - lead-accepted 2026-11-13 |
| B3e | 专用身份 DTO 有界编码（不解码/落库） | 13-B3E-ENCODER.md; B3e-ENCODER-VERIFICATION.md | done - lead-accepted 2026-11-13 |
| B3f | typed snapshot 封装/严格恢复 | 13-B3F-SNAPSHOT.md; B3f-SNAPSHOT-VERIFICATION.md; 13-B3F-REVIEW.md | done - lead-accepted |
| B3g | 部署密钥 raw32 只读文件入口 | 13-B3G-KEY-FILE.md; B3g-KEY-FILE-VERIFICATION.md; B3g-UNIX-VERIFICATION.md | functional accepted Windows/Unix; not bootstrap integration |
| B3h | Persistent evidence store lifecycle | 13-B3H-SESSION-STORE-SPEC.md; 13-B3H-04-VERIFICATION.md | functional/native accepted through purge; strict/integration gaps open |
| B3 | Browser login/session (delivered behind explicit opt-in through the quick track P-00..P-13; row-level evidence limits in 13-P00-EVIDENCE-CROSSWALK.md) | 13-01-PLAN.md B3; scoped verification artifacts | delivered — A5 sign-off and P-14 acceptance open |
| B4 | Credentials/egress (alias, DTO rejection, shared egress module) | 13-01-PLAN.md B4 | pending |
| B5 | Scenario suite S-01..S-39 executable | 13-01-CONTRACT.md §8 | pending |

## Next Step

2026-12-12: land the session surface through the layered commit series in
`.planning/quick/261212-un3-phase-13-gitignore-csrf-console-ci-job-c/261212-un3-PLAN.md`
(decisions and guardrails: `13-INTEGRATION-DISPOSITION.md`). After landing: B1
management auth foundation (management action registry and execution pipeline,
TDD, S-01..S-07), which is the dependency of the open management half of S-16.
P-14 stays unaccepted until the CI evidence job is green on the integration
branch and the S-16 management half closes. See `progress.md` for the pointer.

Historical slice notes (superseded pointers; retained until milestone archive):

User resumed independent development after the approved idle-WSL control failed
to clear resets. Diagnosis paused; TUN is a candidate, not a proved culprit.
B3j03 accepted:13-B3J-03-VERIFICATION.md; quick261118-eqx SUMMARY.
B3j04 accepted:13-B3J-04-VERIFICATION.md; quick261118-kdd SUMMARY.
B3k01 accepted:13-B3K-01-VERIFICATION.md; quick261118-l9r SUMMARY.
Next: inspect contract§6.2 provider/discovery/code-exchange integration, then obtain an
independent SWE-2 proposal using requirements/current state/constraints/facts only.
Compare separately; implement agreement/same-direction improvements autonomously,
ask user only for substantive disagreement. See phase progress standing policy.
B3k02 accepted:13-B3K-02-VERIFICATION.md.
B3l01 accepted:13-B3L-01-VERIFICATION.md; user retention choice:
13-B3L-01-DISPOSITION.md. Latest413-path baseline:
.tmp-b3l-login-transaction/source-final.json.
B3m01 scoped complete:13-B3M-01-VERIFICATION.md; user chose explicit extra trust.
B3m02 scoped complete:13-B3M-02-VERIFICATION.md; quick261118-u8f SUMMARY.
Current423-path baseline:.tmp-b3m2-jwks-policy/worker/final-source-manifest.json.
B3n01 scoped complete:13-B3N-01-VERIFICATION.md; quick261118-wsr SUMMARY.

B3j02 scoped functional/native leaf accepted:13-B3J-02-VERIFICATION.md.
Origin-policy seam subsequently confirmed and delivered as B3j03 above.
CSRF primitive is not full CSRF defense, HTTP authentication or S-16 acceptance.
User deferred Windows gate again: B3i02 failed, diagnosis paused, original tests
unchanged. No transport/WFP/UAC work or route activation.
Current blocker truth:13-B3I-02-CAPTURE-ANALYSIS.md; chronological history:
.planning/debug/b3i02-windows-http.md. Do not follow old capture preflight steps.
H4/B3g Unix/B3i01/B3j01 acceptance remains in their verification records.
Do not repeat broad passed tests or reuse old reviews against changed sources.
Roots remain TOML-only; no key generation, cleanup scheduling or cookie login.
Historical/T3/exit/native-simplifier/independent-Verify gaps stay open.
No authorization/UAT/phase/release completion or commit/push.

## Prior Slice Context (historical, superseded pointers)

AEAD、专用 DTO 编码及 typed seal/restore 均已验收。
raw32 单文件入口亦已验收（Windows），Unix 条件分支仍待。
原生 Ralph 临时宿主探针已获授权并通过；证据
NATIVE-RALPH-PROBE-VERIFICATION.md（不追认此前未原生执行的流程）。
用户已选择“立即失效并清理”，已落ADR0034；指定gpt-6-1-sol意见已审阅，
见13-B3H-STORE-DISPOSITION.md。当前Interface/事务/clock/错误/测试已冻结，
指定模型精确稿challenge全文已审阅（无blocker），进入13-B3H-01-PLAN.md。
候选见13-B3H-SESSION-STORE-SPEC.md与13-B3H-SESSION-DDL.md。原生Ralph+
plan-eng-review已返回并由主会话完整裁决，见13-B3H-ENG-DISPOSITION.md；
实际模型MiniMax，未冒称Opus或指定模型。SDK缺binary不做全局修复。
已合并主会话review notes、修订Spec/DDL，指定gpt-6-1-sol对精确
修订稿的额外challenge已完成（非重跑旧盲意见），输入与recipe见
13-B3H-EXACT-PLAN-CHALLENGE-{PROMPT,INPUT}.md，原始输出.tmp-b3h-exact-plan。
继续核实 generation/revision 与一致读；
bootstrap keyring 引用仍待；先TDD创建，再恢复/touch/撤销/清理，勿声称登录完成。
用户已纠正模型路由：后续工程review直交显式gpt-6-1-sol子agent，不调用Claude；
Devin原生Ralph未有本切片执行证明，不能伪称交付流程全通过。
不得把通用 Principal 序列化或明文持久化作为捷径。
密钥加载、存储/重启/撤销/一致读及登录仍待；Phase 13 未完成。

## Files And Prior Slice Notes

### A5 Session-Persistence Exception History

- Lead authors proposed ADR 0033 and independently reviews the existing contract.
- Security review must distinguish durable identity evidence from current authorization.
- No browser-session storage or login integration before the exception is adjudicated.
- Candidate first implementation after review: shared, pure session-time validation;
  no persistence, encryption, routes, or authentication enablement in that slice.
- Existing MCP/client evidence remains frozen; Claude terminal and local-grant gates
  remain pending and are not replaced by this session work.
- ADR 0033 exception adjudicated; user confirmed the pure time-policy test seam.
  B3a now targets `ontoforge_auth::session::check_session_time` only.
  Interface/acceptance: `13-B3A-TIME-POLICY.md`; behavioral test home:
  `crates/ontoforge-auth/tests/session_time.rs`. Storage/crypto/login stay pending.

- `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` — design contract (v2)
- `.planning/phases/13-admin-console-contract/13-01-PLAN.md` — phase plan + scenario map
- `.planning/phases/13-admin-console-contract/findings.md` — review decisions + facts
- `.planning/phases/13-admin-console-contract/progress.md` — current pointer
- `.planning/phases/13-admin-console-contract/VERIFICATION-13-01.txt` — docs check logs
