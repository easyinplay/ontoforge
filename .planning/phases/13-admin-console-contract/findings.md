# findings.md — Phase 13 review findings & decisions

## B3n24 Console JWKS Trust (Independent)

The selected operator-configured JWKS URL must still match discovery.
[go-oidc v3.14.1](https://github.com/coreos/go-oidc/blob/v3.14.1/oidc/jwks.go)
reuses a long-lived remote key set; that does not choose our trust boundary.
Both proposals reuse the existing admission/cache implementation in a
separate console cache, without changing bearer behavior.

Parent recommends explicit JWKS IP approvals and an optional independent
exclusive CA. SWE-2 High recommends inheriting bearer merged CA/platform
trust in a separate console client without proxies or redirects; the first
slice uses ordinary DNS and does not pin. The difference is whether an
existing bearer registration can authorize console signing keys without
additional network trust settings. Independent export (zero tool calls):
`.tmp-b3n24-jwks/`. Operator selected option 1: independent transport trust.

## B3n21 Session Policy Fingerprint Scope (Option 1)

The store restores only matching epoch/fingerprint records. Stored absolute
and identity deadlines cannot be extended; current idle policy participates
in the existing bounded touch/renew path. Existing evidence-age cap remains.
[Authelia](https://www.authelia.com/configuration/session/introduction/)
separates idle and absolute durations; [OAuth2 Proxy](https://oauth2-proxy.github.io/oauth2-proxy/configuration/overview/)
configures expiry and refresh separately. Neither dictates fingerprint scope.

Independent SWE-2 High (zero tool calls) recommended including durations,
active snapshot key ID, origin and identity interpretation in the digest.
Parent recommends identity interpretation and trusted login registration
only (including canonical browser origin), not duration bounds or active
snapshot key ID. With the old decrypt key still present, changing the
active key can then preserve valid sessions; dropping the old key still
prevents restoration. Use an explicit operator-controlled stable epoch to
force invalidation. Both designs reject mismatched identity interpretation
and retain current token/absolute limits. Opinion and parent reasoning:
`.tmp-b3n21-session-policy/`. Operator selected identity-policy scope,
including origin and excluding duration bounds and active/read key IDs.

## B3n15 Token POST Trust Scope (Independent)

RFC 6749 §§2.3.1, 3.2 and 4.1.3 require TLS and define credential placement
for this POST, not reuse of discovery transport trust. OpenIddict's
[backchannel integration](https://documentation.openiddict.com/integrations/system-net-http)
supports provider-specific HTTP client configuration. Existing discovery
trust is scoped to metadata retrieval; cross-origin endpoint admission
authorizes an origin, not a connection IP or certificate root.

Parent recommends independent exact token-origin IP approvals and optional
exclusive token CA, even when the endpoint shares the issuer origin. SWE-2
High recommends inheriting same-origin discovery IP approvals and CA and
reusing the CA for an approved cross-origin endpoint with its own pins.
The parent does not recommend cross-origin CA inheritance. A concrete
same-origin difference: under explicit separation, an otherwise working
discovery configuration with no token transport settings cannot send
credentials; inheritance permits that POST without further provisioning.
Both require pinning and name validation and disable redirects, proxy and
automatic retry. Export (zero tool calls): `.tmp-b3n15-token-trust/session.json`.
Operator selected independent authorization (option 1). The standalone
sender and its offline verification are in `13-B3N-15-VERIFICATION.md`.

## B3m01 Explicit Extra-Audience Trust

User chose explicit operator trust for additional audiences after primary-source
research and independent SWE-2 disagreed on azp-only acceptance. Canonical decision:
13-B3M-01-DISPOSITION.md. Interface/tests locked in quick261118-pbc PLAN.
Research-only TDD skipped (no runtime/source changes); new validator core TDD is
mandatory and completed by agentbdda6574. Scoped acceptance and limits now live
in13-B3M-01-VERIFICATION.md; no full browser/Phase13 acceptance.

## B3m02 Research Scope

At research start source419 was frozen; TDD skipped for facts-only documentation,
not subsequent security code. Research completed; current work:quick261118-u8f CONTEXT.

B3m02 research/opinion/user decision complete; interface/test contract locked in
quick261118-u8f PLAN. Core/security implementation MUST use public-seam TDD.
Strategic/whole-phase re-discussion skipped for continuing Phase13; main security
interface clarification completed. No new topology/runtime lifecycle, so no complex
architecture phase. Plugin search found no active brainstorming/planning-with-files/
plan-eng-review capability; no native execution of them claimed.

B3m02 accepted:13-B3M-02-VERIFICATION.md. Consumed progress archived; current
progress.md is a derived digest, not a replay of pending instructions.
B3n03 checked IP pinning decision: 13-B3N-03-DISPOSITION.md.

B3n01 starts as facts-only provider/discovery research under quick261118-wsr:
TDD skipped for documentation facts only; future security implementation requires it.
Strategic/whole-phase re-discussion skipped for bounded continuing Phase13 research;
main interface clarification deferred until facts and independent opinion exist.

B3n01 research/full SWE-2 comparison complete:13-B3N-01-DISPOSITION.md.
Two genuine trust differences await owner; factual/contract errors corrected
separately. Current plugin search again found no brainstorming/planning-with-files/
plan-eng-review entry. Main-session clarification governs; no native execution claimed.

## B3l01 User-Adjudicated Consumption

Research/independent SWE-2 comparison exposed a retain-vs-burn disagreement.
User selected retaining valid records on wrong browser cookie. Canonical decision:
13-B3L-01-DISPOSITION.md; actual delivery and limitations:
13-B3L-01-VERIFICATION.md. Module/native accepted; no browser login activation.
Next missing contract area is console-client ID-token validation (§6.2), distinct
from API bearer audience/signature policy. Research precedes any interface choice.

## B3k02 Lifecycle Convergence

Independent SWE-2 agreed on startup load/Host ownership/inert routes/immutable
lifetime. Research observations and exact opinion comparison are separate:
research/b3k02-request-proof-bootstrap-research.md and13-B3K-02-DISPOSITION.md.
Locked execution scope/public seams:quick261118-lss PLAN. No material disagreement.
B3k02 implementation/main review/native leaf accepted; delivery truth:
13-B3K-02-VERIFICATION.md. Successful live HTTP remains unverified.

## B3k01 Assembly Proposal

The existing raw32 entry returns SnapshotKey. Reusing it directly for CSRF would
mix purposes or force an extra material copy. Proposed private raw-reader
extraction serves two real consumers while preserving existing snapshot API.
Passive engine DTO plus explicit auth factory follows accepted B3i01 direction.
Generic TOML parser diagnostic behavior is outside new redaction guarantees.
No claims of runtime activation, key uniqueness from paths or new Unix execution.
User confirmed public seams and one implementation agent:quick261118-l9r PLAN.
B3k01 scoped Windows functional/native accepted; actual delivery and limits:
13-B3K-01-VERIFICATION.md. Lifecycle/production callers remain separate.

## B3j04 Composition Proposal

Existing public primitives suffice: strict OriginPolicy::verify and session-bound
CsrfKey::verify. Proposed borrowed free function adds proof-field cardinality and
uniform rejection; no new crypto, config owner or trait abstraction is needed.
User confirmed public function/diagnostics and one implementation subagent;
locked scope in quick261118-kdd PLAN.
No third-party API change/research is needed for this composition.
B3j04 scoped functional/native leaf accepted; evidence:
13-B3J-04-VERIFICATION.md. Configuration assembly remains a separate pending seam.

## B3j03 Origin Proposal / Windows Deferral

User resumes independent development; active network diagnosis paused. WSL off
still produced10054, so no startup/reversal branch ran. TUN/VPN enabled and
clash-mihomo-core running are clues, not root-cause proof. See debug record.
New quick261118-eqx proposes pure configured-Origin policy. Section6.4 requires
Origin+HMAC on all cookie mutations but does not settle normalization/header-count
details. User subsequently confirmed the strict canonical strategy and the
constructor/verify/diagnostic seam with one implementation subagent.
Existing reqwest0.13.5 reexports url2.5.8;
origin().ascii_serialization omits default ports and excludes URL paths.
No new dependency, config adapter, Host/Forwarded trust or route activation.
B3j03 scoped functional/native leaf accepted; canonical evidence:
13-B3J-03-VERIFICATION.md. Next guard-composition seam remains unconfirmed.

## B3j02 Scoped Acceptance / B3i02 Deferred

Latest operator decision: pause Windows diagnosis, not waive/fix it. B3j02 pure
CSRF seam expressly approved. Current hmac0.13/sha2 0.11 APIs checked via Context7
and pinned cache; full-tag verify_slice uses ct_eq. Dependencies already cached
and in lockfile. No Origin/HTTP/store integration; no security claim beyond seam.
Detailed contract:quick/261117-pia B3j02 plan; raw evidence .tmp-b3j-csrf/.
B3j02 final tests/source review/native leaf accepted:13-B3J-02-VERIFICATION.md.
No Origin/HTTP or independent-model review acceptance; next seam remains separate.

## B3i02 Diagnosis History

Current disposition:13-B3I-02-CAPTURE-ANALYSIS.md. Two finite captures succeeded
and cleaned up. v5's generic drops map to clean cases; zero-byte failures lack
packet events. Original gate remains3pass/2fail10054, no source fix. Approved
static metadata check confirms WFP parameters, not safe combined filtering.
No WFP command has run and no WFP execution/capture is authorized.
The entries below are chronological history, not current authorization.

User explicitly reopened Windows HTTP gate diagnosis. GSD init.debug0; main
inline investigation, no typed/fixed-model claim. New debug session:
.planning/debug/b3i02-windows-http.md. Source baseline is accepted B3j399paths;
old evidence immutable, no initial product/test edits. First refresh original
gate, not another speculative startup/HTTP-client workaround. Packet capture,
elevation, provider/security inspection or setting changes still need permission.

Reopened original gate:serial5tests=3passed/2failed101; exact restart=1failed101,
both10054. Discovery0/rebuild169.24s, runtime10.979s/1.271s. Source399unchanged.
Ranked transport-loss / RST-origin / receive-API hypotheses in debug session;
next useful boundary is exact-loopback-port synthetic packet observation.
Await separate specific capture/official-PktMon-docs permission; no elevation.
Native fail2 records suite count, not total executions; fail-command1 expected.

User then approved ordinary-only bounded synthetic capture/docs. PktMon help0,
read-only status5/access denied in12ms. Stopped, no filters/capture/elevation.
Current blocker now administrator/manual disposition, not missing ordinary
capture consent. Official filter semantics are OR across filters: future runner
must stop if any existing filters/session, never clear/overwrite others.

User approved ONE dedicated UAC attempt. Reviewed capture.ps1/parser/C#helper
validated normally (3synthetic clean cases, not HTTP acceptance). Sole runas
returned1223/cancelled before admin script startup, no trace/filter change.
Launcher caught-error shell0 not success; authoritative uac-launch.json
started=false/native_error1223. No attribution to user/policy/session possible.
No auto retry/permission bypass; await operator choice. Source399unchanged.

Explicit second SAME-script approval succeeded in launching admin child, but
MY Regex.Unescape(\A/\z) diagnostic bug caused preflight exit1 before filters/
capture. Original script/admin receipt preserved. Fixedv2 has separate output;
13actualguard fixtures pass unprivileged, hash-negative exit91; full elevated
execution still untested. Final helper3cases include2resets (309and0bytes),
not HTTP acceptance/shared-cause proof. See debug session for ALL failed harness
attempts and exact final hash. Needs new explicit v2 approval; no automaticUAC.

User-approved v2 UAC ran; observed idle translation was"数据包监视器没有运行。".
Not recognized by whitelist; no filters/capture. v3 adds ONLY this observed
anchored wording and fresh output; ordinary14fixtureRED1/GREEN0. New operator
choice required before any v3 UAC. Not HTTP root cause/fix/packet evidence.

Approvedv3 ran and confirmed idle; filter-list0 but emptiness guard unknown.
Could be existing filters OR localized empty notice; raw entries not retained.
Stop blind script/UAC loops. Operator must confirm list nonempty boolean or
only exact empty notice; no remove/reset/stop/entry disclosure. No trace/filter
mutation across4authorized UAC requests, original Windows gate remains failed.

Latest actual v4 capture SUCCESS/cleanup0 (~2s),17clean/3reset;25DROP records
normalized+hashed in elevated-capture-v4/offline-analysis.json. No SYN/payload
stream; native0x010raw/ALL checked, not a drop-only request. No cause inferred.
v5 diagnostic adds actual local client ports+precise UTC call-boundary times
only;18guard+3metadata fixtures pass, original IO/options/scope unchanged.
New explicit execution choice needed; current authority is debug session.

## Latest B3h Pointer

H1 functional source/raw/code-peer disposition: 13-B3H-01-REVIEW.md.
H2 selected concrete protocol/tests: 13-B3H-02-PLAN.md. No login enabled.
Current authoritative Spec corrects stale conversation summaries: decision start
is OPERATION ENTRY, validation clock fresh after lock; cached identity deadline
must EQUAL derived deadline; purge is one set-based guarded DELETE (not per-row).
Read current Spec before implementation; old investigations below are historical.

## 当前存储入口调查（B3f/B3g 验收后，设计尚未冻结）

已核实源码：
- 真实存储 crate 为 `crates/ontoforge-storage`，不是 engine；其 Cargo
  dependencies 已包含 auth/engine/schema/expr、sha2 0.10.9 和 sqlx。
  auth 当前依赖 engine，因此未来不能为取用存储而让 auth 反向依赖 storage。
- SQLite/PG migrations 现到0006；0003_scope 两端的 of_user 都只有
  principal_id/issuer/subject/created_at/last_login_at，没有 disabled 标记、
  browser session、local membership 或 encrypted evidence 列。
- SQLite of_user 时间是TEXT ISO UTC，PG 是timestamptz；已有纯 session
  时间策略/DTO 则是 i64 UTC秒。新 row 的表示与转换必须明确，不直接假设
  现有 of_user 时间列可复用。
- `scope_store.rs` 已有 BindingRow/SubjectKind/ScopePlan/AppliedScope、
  LoginRecorder；下一步需追踪 EditStore backend/transaction/scope读取
  与 LoginRecorder，不先写会话 migration 或下放未决 Interface。
- `embedded-pg` 是现有可选测试 feature；未启动新DB或探测共享数据系统。
- `request_snapshot.rs` 当前在 `reload::begin_definition_tx` 内读取 active
  definition 和完整 ScopeSet，commit 后返回，不持有网络/编译期间的事务。
  `sql_exit::begin_write` 在SQLite用BEGIN IMMEDIATE，在PG用pool.begin；
  `advisory_xact_lock` 在PG使用事务级定义锁，SQLite已序列化writer。
  这不是持久进程lease，也不能未经核实就视为新增session/status/membership
  writer自动参与同一权威一致视图。
- 当前锁定 sqlx=0.9.0、sea-query=1.0.2、sea-query-sqlx=0.9.1。
  已调用find-docs/context7；PostgreSQL官方
  https://www.postgresql.org/docs/current/transaction-iso.html
  与sql-set-transaction.html明确：READ COMMITTED每条statement新snapshot，
  两个SELECT同一transaction仍可能不同；REPEATABLE READ在首次非事务
  控制statement建立snapshot，后续查询共享。并发updated-row冲突可导致
  整个RR transaction失败，不能只重试touch而继续用旧授权frame。
  当前已检索SQLx版本ID /transact-rs/sqlx/v0.9.0，返回README/旧changelog
  而非begin_with准确接口，**尚不能当PG自定义BEGIN API证明**，应查本机
  锁定0.9源码或准确API docs。随后已直接核实本机cache
  sqlx-core-0.9.0/src/pool/mod.rs:390-400：Pool<DB>::begin_with接受
  impl SqlSafeStr，acquire后Transaction::begin(...,Some(statement))；
  src/transaction.rs Drop对未完成事务调用start_rollback。
  新会话事务方案未冻结。
- SnapshotContext::new 的generation是完整u64（包括0，未限为SQL
  signed bigint）；新row表示不能默默截断。ADR0033第10条已经明确
  AAD generation与可变行revision必须分离（不是待决是否分离），
  idle touch不得改变ciphertext context。待决的是具体存储表示与CAS实现。
- PostgreSQL官方datatype-character.html明确所有character types拒绝NUL，
  受DBencoding约束，datatype-binary.html为binary类型。已核实
  authn/principal.rs的PrincipalId::new只是format，principal_from_claims对
  subject只查非空，session_identity.rs:153-160未拒绝NUL。不能假定所有
  已接受UTF8身份可落PG TEXT，也不先缩窄/归一化身份或锁定替代表示。
- SQLite官方isolation.html/lang_transaction.html已核实：WAL read snapshot
  不变，DEFERRED首次访问才建read/write；读后升级可能BUSY_SNAPSHOT需结束
  旧transaction再开始，IMMEDIATE预取writer防插队。不据此锁定新方案。
- ADR0033第7-10条已重读：一致视图建立不得早于decision start；
  新request之前已提交的撤销须可见，touch冲突不能忽略，已开始decision
  不保证被追溯取消。第7条“stored evidence may [not] outlive”还应在
  实施前明确与有效性拒绝、物理清理、WAL/备份密文保留的区别，不能从
  共享timepolicy的逻辑过期推断物理销毁保证；不擅改accepted ADR。
- StoreError::from_sqlx保留db.message/code或other.to_string，不能直接
  默认满足session新接口的静态脱敏契约。无新实际泄露或生产查询。
- typed seal不读时钟，只核对id/fingerprint并encode/seal；typed restore
  才用DTO证据时间、context lifetime与current row mutable state做时间检查。
  后续存储创建/touch不能把seal成功误当作当前temporal eligibility。

B3f 与 B3g 验收真相分别见各 VERIFICATION，STATE 已同步。B3g Unix
cfg 分支在 Windows 未编译/执行；bootstrap keyring TOML wiring仍待，
单文件读取成功不能冒充完整部署密钥配置。当前没有后台实施任务。

## 当前原生流程恢复结果

最新指针：Spec/DDL已主会话修订，原生工程审查已运行且全文裁决，
详13-B3H-ENG-DISPOSITION.md。SDK缺win32-x64 optional CLI，不重装；
复用现有native claude.exe+Ralph，初次budget耗尽后resume同session完成。
实际MiniMax，非Opus，结果仅advisory；没有产品代码或应用测试通过声明。
精确修订稿GPT-6.1 Sol challenge已发起，.tmp-b3h-exact-plan留原始输出；
lead作者化INPUT hash 6d12d2fc8c80a7a4c544e996dbe201b49f2cb2046096c15e478c4126593ac266。
该挑战不能被旧盲意见、Native COMPLETE或副本中的task JSONL替代。
下一步必须亲自读challenge全文并裁决，之后才冻结/下放B3h TDD。

当前恢复指针：用户已确认“立即失效并清理”，ADR0034已新增并同步GLOSSARY/
contract/STATE，原ADR0033未改。第二意见全文及主会话裁决见
13-B3H-STORE-DISPOSITION.md，接下来写具体存储Spec、执行plan-eng-review，
再原生Ralph+TDD。没有后台任务、新session表或cookie路由。
可用的指定模型recipe（既有授权）：devin -p --model gpt-6-1-sol
--permission-mode auto --prompt-file <absolute> --export <absolute>。
Native Claude print宿主实际已注册plan-eng-review和superpowers:brainstorming；
其preamble/section文件在用户级 skills 安装目录的 plan-eng-review/ 下。
首次多文件patch在contract hunk失败，之前ADR0034/GLOSSARY/disposition
三文件已经成功写入，随后刷新context单独补齐contract及所有状态，勿重复新增。

已作者化下一设计候选与精确DDL：13-B3H-SESSION-STORE-SPEC.md、
13-B3H-SESSION-DDL.md。包含clock/PG RR+SQLite IMMEDIATE、binary u64/PID、
secret hash/hex64、no-op touch、至多3完整attempt、MAX terminal revoke、
有界清理。原始SHA256夹具由lead运行Python/hashlib得到并冻结在Spec；
不要下放重算。待plan-eng-review后才能TDD；不把新文档算功能通过。
环境证据：/tmp/b3h-env-evidence.txt已有PG18.6 Windows缓存，未启动验证，
后续必须unset ONTOFORGE_PG_URL选择本机embedded fixture，不能误连共享DSN。
Native gstack正式支持env GSTACK_SESSION_KIND=spawned，preamble实际echo
spawned后才可自动选择推荐项；这是orchestrator真正spawn的新host，不伪造
工具结果。用户已opt-out常规提问，主会话brainstorm按该例外完成，不writing-plans。

用户已批准隔离宿主探针，主会话作者化并真实执行一次，观察原生Stop
继续与promise后退出，见NATIVE-RALPH-PROBE-VERIFICATION.md。
实际CLI已注册plan-eng-review/superpowers:brainstorming/Ralph；无需
安装、改全局hook或模拟wrapper。默认模型返回MiniMax元数据，不能
冒充指定gpt-6-1-sol咨询。后续复杂存储设计还须主会话先收敛，再做
架构审查与既定指定模型第二意见，尚未下放存储代码。所有旧测试gate
冻结；原始探针输出留在其新临时目录，不能重跑来改写已交付证据。

## B3e 审查与文档门禁（2026-11-13）

编码实现及 r2 覆盖修正已由主会话完整审查：计数阶段提前拦截超限、固定
slice 写入、独立字面量、非回文列表和确定性测试均符合设计。
严格 rustdoc 另暴露既有三条链接问题；主会话仅修正 session.rs 的类型路径、
scope 文档的 lower()/merge() 歧义，不改业务行为。该三行文档修补跳过
TDD（纯链接修正），由 rustdoc -D warnings 验证；不重跑已冻结 72 项 gate。

## Verified code facts (re-checked against workspace, 2026-11)

- `Role.actions` is `Vec<ActionTypeName>` (`ir/scope.rs:32`); `ir/names.rs:63-68`
  `well_formed` admits ASCII alphanumeric only → dotted `admin.*` strings **cannot** be
  action names; extending `check_actions`' candidate set is insufficient. → typed
  `Role.management` field (proposed schema change).
- `Principal` carries `groups`/`attrs`, but `principal.rs:45-46` documents group
  membership is never stored → session-only `principal_id` cannot reconstruct
  group/attribute auth; §6.6 snapshot is an explicit departure → pending ADR.
- `Authenticator`/`OidcVerifier` already verify production OIDC bearer JWTs;
  `OidcVerifier` is `pub(crate)` and checks sig/iss/aud/exp/nbf/sub — **not** nonce/azp.
  Missing piece is the browser login/session, not production authentication. → new
  IdTokenValidator wrapping the verifier as a crypto/JWKS primitive.

## Lead review decisions applied in contract v2 (8)

1. Typed `ManagementPermission` + `Role.management` (default empty), structured grant
   `{permission, resources:[exact selectors]}` + dedicated management compiler reusing
   role/group binding resolution. Wildcard only as explicit ops-bounded `"*"` grant.
   Registry validates explicit union of permission ids (reads aren't verbs). Business
   `Role.actions` semantics unchanged. PROPOSED schema change, not existing code.
2. All roles/delegations UI-manageable within actor delegable ceiling ∩ ops ceilings via
   `access.scope.apply`; in-tx re-eval of CURRENT authority + before/after diff;
   authority-revision change → `AUTHORITY_CHANGED`; no self-ceiling change; no indirect
   elevation via group binding or editable criteria. Lockout counts effective enabled
   bound admins incl. group bindings (empty role doesn't count) → `ADMIN_LOCKOUT`.
   Bootstrap/recovery + trust-root/ops ceilings CLI-only; all-roles-CLI-only removed;
   no UI force bypass; CLI recovery = separate audited ops path.
3. `desired_revision` → append-only spec history; `applied_revision` → durable last-good
   spec; runtime epoch invalidates stale applied observations; `apply_state`
   (pending/applying/applied/failed) split from `health`
   (unknown/healthy/degraded/unavailable); restart rebuilds from applied spec then
   bounded-reconciles desired; observation recorded only once installed; disable =
   fail-closed (stop new use, drain, pending until stopped, no old enabled config
   retained); runtime observation = internal fenced reconciliation, not user Actions;
   single active `serve` in v2 w/ exclusive lease; webhook-worker own observer.
4. Single write authority always; import preview = staged proposal only; operator
   removes file entry via ops; activation confirm checks fresh file hash/absence +
   source revision + authority revision + signed expiring single-use plan token;
   same-key active file+managed rejects startup always (no `--strict-ownership`, no
   TOML fallback); staged proposal ≠ active managed row; reverse transfer = export +
   manual ops, no destructive auto-delete; worker consumes file XOR managed, never
   falls back.
5. Opaque ops-registered alias `CredentialRef{id}`; per-principal/per-resource USE;
   no env names/file paths in public requests; only authorized aliases enumerable; no
   generic `of_admin_credential` secret table; metadata URL/DSN rejects
   userinfo/secret query params; DTO rejects plaintext password/token fields;
   server-side-only resolution; shared (ownership-neutral) transport egress module;
   resolved-endpoint check + allowed-IP pinning through connect/TLS w/ hostname
   validation; redirects off; reconnect re-checks; kind-specific TLS/protocol rules;
   redaction in errors/audit.
6. OIDC auth-code PKCE; nonce + state bound to browser pre-login HttpOnly cookie;
   trusted configured discovery endpoints (not iss+"/authorize"); strict local return
   allowlist excluding `//` and encoded open redirects; console-client ID-token aud
   distinct from API audience + azp/multi-aud; verifier reused as primitive, validator
   NEW; `__Host-of_session` rotation at login (Secure/HttpOnly/SameSite=Lax/Path=/,
   no Domain); server stores token hash only; bearer+session ambiguity rejected;
   Origin + synchronizer CSRF on all cookie-auth mutations incl. business writes and
   logout; CSRF derived via server HMAC + session id, constant-time verify, no-store
   sensitive responses; session identity = short-lived encrypted minimal principal
   snapshot (≤ ID-token expiry, ≤15 min, reauth after) — DESIGN PROPOSAL pending ADR +
   security gate, NOT accepted; no raw JWT/refresh persisted; group/IdP changes not
   immediate; server role/binding changes next-request; disabled/revoked immediate.
7. Destructive ref-integrity = hard block, no force+rationale (explicit migration
   designed separately); outbox retry CAS via separate retry revision + lease/delivery
   guards (not attempt_count ABA); only eligible failed/pending events; delivered
   replay = future action; no exactly-once claims; `validateOnly` = no writes AND no
   network probe; `source.test` = real authorized audited side-effect; idempotency
   scoped principal+action+command on canonical request hash, replay authorization
   first, concurrent identical → one audit/effect, bounded classified external retries.
8. Errors: anonymous admin 401 / authenticated-no-surface 404 / surface-no-op 403; no
   automatic API→SPA fallback; canonical `/api/admin/actions/{name}`, convenience
   routes = thin adapters, route inventory = downstream sketch; public i64/u64
   revision/id fields as decimal strings (SDK codec); schemas illustrative, migration
   number decided at implementation (no fixed 0007); one `of_admin_audit` additive
   evolution (no audit2); console = independently built static artifact, optional host
   packaging, Rust build needs no Node/prebuilt dist; historical/dated prompt files
   untouched.

## Draft contradictions removed

- `health` mixing apply lifecycle → split into `apply_state` + `health`.
- No immutable previous-revision specs → append-only spec history + durable last-good.
- File import warning/fallback path → strict reject, staged-proposal + plan token.
- CLI-only management role editing (defeated UI lifecycle) → delegated ceilings model.
- Forced destructive publish escape hatch → hard `DESTRUCTIVE_BLOCKED`.
- `of_admin_audit2` alternative → single table, additive columns.

## Governance/skill status

- `planning-with-files`: invoked; task_plan.md/progress.md/findings.md are its outputs.
- `plan-architecture` / gstack `plan-eng-review`: **EXECUTED 2026-11-11, verdict
  `APPROVE_WITH_CHANGES` — NOT yet adjudicated by lead**. Gate forced ON via
  user-override keyword (`is_complex_architecture:false` dry-run default was a
  defaulted-context misclassification). Caveat: `harnessed run`'s in-process SDK
  spawn is broken in this env (~0.4s fail on all workflows), so the identical
  wrapped capability ran via `claude -p` headless (proxy model MiniMax-M3.1-Flash,
  not opus — fidelity caveat). Full metadata + verbatim output:
  `13-ARCHITECTURE-REVIEW.md`; raw stream `arch-review-stream.jsonl`.
  Findings: 4 blockers (delegation ceiling misses business-grant escalation;
  wildcard/exact-selector delegation algebra undefined; "existing advisory lock"
  lease claim false — new `of_runtime_lease` needed; §6.6 group snapshot is largest
  security surface, stateless alternative recommended), 15 majors, 20 minors,
  8 unresolved decisions, suggested scenarios S-21..S-30. No contract edits made
  from findings; phase NOT marked accepted.
- **Requested-model second opinion (identity/authz focus), 2026-11-11**: lead-authored
  prompt `13-IDENTITY-SECOND-OPINION-PROMPT.md` executed verbatim via
  `devin -p --model gpt-6-1-sol --permission-mode auto --prompt-file <prompt>`,
  read-only (auto = read-only tools only), one invocation, exit 0.
  **Actual model proof**: session export `13-IDENTITY-SECOND-OPINION-session.json`
  `agent.model_name = "GPT-6.1 Sol Low Thinking"` (ATIF v1.7) — bare `gpt-6-1-sol`
  resolved to the Low Thinking variant. Output: `13-IDENTITY-SECOND-OPINION-stdout.txt`
  (stderr empty). Key positions: recommends **in-memory** principal snapshot +
  random session cookie (option A) — satisfies no-persistence IF the rule means
  "no durable media"; does NOT recommend DB-encrypted snapshot (B) by default and
  rejects cookie-wrapped identity (C) as default; IdP group freshness cannot be
  promised by JWT re-verification — needs re-auth/refresh/UserInfo verification;
  delegation rule: ops-fixed envelope + provable-subset conservative checks +
  reject-unproven (no general CEL solver: exact templates only); wildcard →
  expand-at-submit, no dynamic `*`; group bindings ops-pre-approved envelopes
  only; scope_apply partial edits must read-merge-full-state in-tx; lists which
  decisions are value trade-offs vs decidable. **This review is independent of and
  partially contradicts the proxy Flash review** (esp. on §6.6 storage); neither
  adjudicated — lead decides.
- **Lead adjudication 2026-11-11**: `13-REVIEW-DISPOSITION.md` — A5 partially
  adjudicated (not blanket APPROVE). Adopted: B-1/B-2 ops-fixed delegable envelope
  covering business+management grants, provable-subset only; B-3 lease = new
  engineering; B-4 memory-only principal agreed as baseline pending one product
  decision (restart persistence A vs B); credentials alias-only; M-12 BigInt codec
  (v1 unchanged, admin numeric = new contract); M-1/2/3/5/6/8/10/13/14 rulings.
  Rejected: proxy stateless-cookie default; GPT plaintext-secret-write; invented
  impersonation header. Raw reviews preserved immutable; no contract edits yet.
- **User product reversal 2026-11-11**: *"改为持久化会话，正常重启后保持登录"* —
  supersedes memory-only recommendation. Persistent sessions in EditStore
  (SQLite+PG) accepted as PRODUCT REQUIREMENT; contract §6.3/§6.6 aligned
  surgically (durable rows, hash cookie, ops-provisioned independent snapshot key
  outside DB/repo with key-id/rotation, fail-closed on key failure, no refresh
  token/raw JWT, per-request scope compile, restart preserves unexpired only, no
  cross-instance promise). Snapshot persistence still pending ADR + security
  gate — requirement ≠ security acceptance. Scenarios S-21..S-26 authored pending.
- `ralph-loop`: not installed in this environment (superseded by `completion-gate`
  in task-deliver); nothing fabricated.
- TDD: skipped for Part A (docs-only correction, no code written — reason recorded per
  TDD-skip protocol); red-green mandatory for B1–B5 (security/storage paths).
- **RBAC requirement capture 2026-11-11**: user explicitly requires users AND groups
  via roles (RBAC considered in advance) — appended to CON-01. Current facts:
  `Subject::Group` binding matches `principal.groups` from the IdP JWT
  (`scope/compile.rs:452-455`); there is NO local group directory or member CRUD.
  OPEN question — group source of truth (local vs IdP vs hybrid) must be settled
  before group administration implementation; recorded here, not decided. Note:
  B1a `ManagementPermission` enum is a permission vocabulary, not RBAC grant
  enforcement — it does not satisfy or replace the RBAC requirement.
- **Local groups product decision 2026-11-11** (supersedes the earlier OPEN
  source-of-truth question): user verbatim *"包含在我们管理台里创建组、维护组成员"*
  — local group administration in the console is mandatory. Product model:
  Principal (user identity `iss|sub`), LocalGroup (stable internal identity,
  display-name changes do not change identity), ExternalGroup (IdP-sourced,
  read-only locally), Membership (local member relation), Role, RoleBinding,
  ManagementPermission. Users may belong to many local groups; groups may bind many
  roles; direct user-role bindings remain. Group management does NOT itself confer
  role-edit/delegation authority. No merging of local/external by display name.
  Exact Subject/type compatibility + delegated membership still needs design
  review — no implementation yet.
- **MCP authorization product decision 2026-11-11**: user verbatim "两种都支持" —
  BOTH modes required: (a) MCP URL add → automatic auth discovery + browser
  login/consent (no manual token copy for supported clients); (b) unattended agents
  via preauthorized distinct service principals. Verified gap: `context.rs` build
  only `Authorization: Bearer`; `authenticate_mcp` shares the same context; no
  OAuth/well-known/WWW-Authenticate in server/CLI today. Distinctions to keep:
  browser persistent cookie ≠ MCP access credential ≠ MCP transport session id;
  service principal is NOT implicit admin and not human-cookie reuse; adding a URL
  must not self-authorize; browser SSO login ≠ automatic scope grant; existing
  persistent console session does not supply an OAuth authorization server. RBAC
  (roles + local membership) resolves current-per-request for REST and MCP alike;
  external identity freshness stays policy-bounded, never "immediate". Tenant/
  registration/provider/refresh mechanisms NOT decided — pending spec research +
  security review. Docs-only TDD skip: no code touched.
- **AS compatibility disposition 2026-11-11**: docs/source-stage matrix
  `13-MCP-COMPATIBILITY.md` + feasibility second opinion (verified GPT-6.1 Sol Low
  Thinking) adjudicated — no production AS locked; Keycloak 26.8.2 isolated trial
  only pending user image-pull approval; Ory OSS v26.2.0 out, OEL unapproved,
  ZITADEL unverified. TDD skipped: docs-only capture, no code.
- **Keycloak preflight status 2026-11-12** (supersedes "pending image-pull
  approval"): user approved; 26.8.2 digest sha256:723b1d6e… pulled, loopback
  container running; lead resource probe 3/3 (resource A→200 aud[A], B→200 aud[B],
  unknown→400 invalid_target) — AS response claims only, no signature/browser/
  MCP-client/local-grant/revocation tested. Full auth proof pending. Evidence:
  `13-MCP-KEYCLOAK-VERIFICATION.md`, `13-MCP-KEYCLOAK-SETUP.log`,
  `13-MCP-KEYCLOAK-RESOURCE-PROBE.{json,log}`.
- **MCP client verification frozen 2026-11-12** (`13-MCP-CLIENT-VERIFICATION.md`):
  production Authenticator passed all 4 real-Keycloak-token checks after the
  wrong-issuer expectation correction (UnknownIssuer is the production mapping, not
  a vulnerability); Codex 0.167 pre-registered PKCE+resource login proven against
  the fixture endpoint; Claude 2.1.311 blocked on stdin TTY (no PTY on Windows) —
  captured failure, request params redacted to `13-MCP-CLAUDE-AUTH-REQUEST.json`.
  TDD skip: docs bookkeeping only. No local grant/revocation or production AS lock
  claimed.
- **B3a first-draft TDD gap + corrective rebuild 2026-11-12**: v1 implementation
  passed its tests but skipped the required behavioral red/green cycles
  (single-shot implementation) — rejected draft, archived immutable at
  `B3a-initial-draft-*.txt` + `B3a-TDD.log` (erratum: CYCLE1_RED_EXIT was pipeline
  status, not cargo). r2 rebuilt stub→baseline→revoked→ordering→caps→expiry
  with real per-command exit capture in `B3a-TDD-r2.log` (real 101 REDs). Also
  recorded: ralph-loop/completion-gate not available in this env — never claimed;
  `harnessed prompt` output was captured only, no gstack execution claimed.
  Awaiting lead acceptance — no COMPLETE claimed for this slice.
- **B3a closed 2026-11-12**: lead accepted r2 source+tests (algorithm +
  behavior assertions, no defects). Final actual run 44 green (9+4+31) in
  `B3a-FINAL.log` — the earlier 43 was the pre-clippy-split count, preserved as
  history. Limitations recorded: v1 rejected draft, ralph-loop/completion-gate
  unavailable (no engine COMPLETE claimed), cycle-3 "green" was a continuing
  RED until cycle 4.

## B3b lead review corrections (2026-11-12)

Lead review of `session_keys` found a vacuous secret-canary assertion in
`selection_is_exact_active_or_reference_never_fallback` (`||` fallback made it
always-true). Corrected to deterministic checks: 32-byte literal canary
`SECRET_CANARY_MUST_NOT_LEAK_1234`, Debug of both `SnapshotKey` and
`SnapshotKeyRing` asserted to omit ASCII canary text AND the decimal byte-list
prefix `[83, 69`; boolean asserts only so failures never print material.
Error Debug/Display asserted to omit an attacker-supplied invalid id.
Imports moved to file tops (source + test). Added case-sensitive lookup test
(`Key`/`key` coexist, `KEY` rejects) and duplicate-id-with-different-bytes
rejection. New coverage passed on first run — recorded honestly, not a
fabricated red. Evidence: `B3b-REVIEW-r2.log`; still awaiting lead acceptance.

## B3b review round 2 — fixture integrity regression (2026-11-12)

Lead found my r2 canary fixture had a real regression: `key(id, byte)`
initialized `[byte;32]` then `copy_from_slice(CANARY)`, so every fixture key
held identical canary material — distinct-key assertions were meaningless.
Two `str.replace` patches also failed silently against rustfmt-reformatted
text, leaving unused `canary_key` (clippy dead_code) and stale `.zip(CANARY)`
asserts; the honest red run (`TEST_EXIT=101`) caught this before any green
claim. Corrected: helper restored to `[byte;32]`; dedicated
`debug_output_never_contains_secret_material` test owns all canary/redaction
checks with constant failure messages (no `{dbg}` interpolation, so a leak
regression can't print the secret); selection/case-sensitive/rotation assert
literal bytes per id. Clippy `single_char_pattern` fixed with char literals.
10 tests green, fmt/clippy/diff-check clean. Evidence `B3b-REVIEW-r3.log`.

## B3b lead verdict (2026-11-13): ACCEPTED

r3 source/tests and raw evidence accepted after two correction rounds
(vacuous canary assert; fixture-material overwrite regression). Verdict
persisted in `B3b-VERIFICATION.md`, `13-B3B-KEYRING.md` status, task_plan.

## B3c lead review corrections (2026-11-13)

Implementation sound; test/doc gaps fixed: masked expiry case (idle1800
masked identity deadline — unmasked with idle2500 + 1899/1900 boundary),
per-attr preservation asserts, multibyte-vs-bytes overflow/names/empty-name,
4096 at-bound identity strings, independent aggregate charging fixtures
(lead-corrected literals: last group 4084 → base 65526; 4090 → 65532),
fingerprint Debug canary, caller-duty doc (no IdP-authenticity/revocation/
future-validity attestation; return grants no permissions), STATE date drift,
non-ASCII em dash in lib.rs. New aggregate test passed first run — honest
coverage. Evidence `B3c-REVIEW-r2.log`; awaiting lead acceptance.

## B3c r3 erratum (2026-11-13)

r2 fingerprint-canary change was claimed but silently missed (replace
targeted pre-fmt text); lead caught it. Fixed in `B3c-REVIEW-r3.log`:
literal fingerprint + ASCII/decimal-prefix forbidden substrings now present
in the canary test only. Lesson kept honest in raw logs — r2 log preserved.

## Crypto dependency fact (docs-only, download NOT approved)

Context7-verified current `chacha20poly1305` docs: `KeyInit::new_from_slice`,
24-byte XNonce, `Aead` Payload/AAD, `zeroize` feature (ZeroizeOnDrop).
Official version listing: stable **0.11.0** (earlier B3b 0.10.1 mention was
tentative, not a pin). Candidate: `chacha20poly1305 = "0.11.0"` with
`default-features = false`, features `alloc` + `zeroize`. API/source/lock
review still required; NO dependency edits made.

B3c final acceptance is recorded in `B3c-VERIFICATION.md`; prior pending-review
notes above describe the historical review rounds, not the current verdict.

## B3d dependency acquisition authorization (2026-11-13)

User replied `继续下一步` to lead's explicit crates.io download permission
request — adopted as permission for EXACTLY `chacha20poly1305 =0.11.0` plus
necessary resolution/build only. No broader network, no key generation,
config or runtime crypto enablement. TDD skipped for manifest acquisition
only (recorded reason: pure dependency resolution, no behavior); runtime
crypto WILL be TDD. Lockfile changes must stay minimal — unrelated package
updates are a STOP condition.

## B3d-AEAD adopted (2026-11-13)

Lead adjudicated `13-B3D-SECOND-OPINION-stdout.txt` (actual model GPT-6.1 Sol
Low Thinking, exit 0, 0 tool calls) and authored `13-B3D-AEAD.md` — byte-level
envelope seam only. Implementing to that spec verbatim; no redesign.
- **B3d first-draft TDD gap + corrective rebuild 2026-11-13**: draft shipped
  plaintext/overall/body caps before their tests (process defect only — crypto
  semantics were sound). Archived verbatim at
  `B3d-AEAD-initial-draft-{source,tests}.txt` with recorded hashes; original
  logs untouched. r2 rebuilt stub→literal-AAD-open→seal→context-caps→envelope
  caps with per-cycle behavioral 101 reds in `B3d-AEAD-TDD-r2.log`; remaining
  AAD/rotation/canary coverage is honest first-run green. Fixes folded in:
  principal-id >8193 rejected before `split_once` scan; body cap checked before
  owned `SnapshotKeyId` parse/alloc; dead `body.is_empty` removed.
- **B3d r2 测试退化勘误 2026-11-13**: r2 曾声称保留完整 alias/framing/脱敏覆盖，实际三处退化：(a) cross-field 伪造包丢 nonce 首字节；(b) alias 仅测 unknown-id 的 KeyUnavailable，未测 AAD 绑定的 key-id；(c) 脱敏漏 EncryptedSnapshot/fp/epoch/issuer/subject/plaintext 且十进制 join 无空格匹配不到 Rust Debug 格式。r3 已按 lead 精确方案修复，生产逻辑未动。另澄清 C5 RED：overall 断言先失败，short-body cap 无独立 RED 记录，其最终测试独立区分 TooLarge 与 KeyUnavailable 且通过。r2 cycle 日志部分仅有 tail 输出，完整 stdout 不存，不重跑伪造历史 RED；r1/r2 原始日志保留。
- **B3e codec pending 2026-11-13**: encode-only codec 未设计未采纳；独立 GPT-6.1 Sol 第二意见已发起（`13-B3E-CODEC-SECOND-OPINION-*`），待 lead 裁决后再定接口。
- **B3e encoder 实施开始 2026-11-13**: encode-only codec 设计已采纳并裁决；不支持类型（Double/Scalar::Null/mixed list）显式 UnsupportedValue；空 list 唯一 tag 06；时间仅 8B i64 BE。UnsupportedVersion/AllocationFailed 公开路径无法构造，只记代码审查覆盖。TDD 日志 `B3e-ENCODER-TDD.log`。
- **B3e r2 位置修正 2026-11-13**: Count::bytes 每次 checked_add 后即比对 MAX（plan 要求超限即退出），encode 末尾重复 guard 已删；公共行为不变、无新 RED。测试退化修复：回文 list 无法证明顺序保留 → 非回文手写 payload；canonical 补正序插入+重复编码对字面量断言；helper 不再把明文 clone 成普通 Vec。`cargo doc` 剩余断链全部位于未改动的既存文件（session.rs/scope），如实上报。
- **B3f restore pending 2026-11-13**: decoder/restore 尚未设计；独立 GPT-6.1 Sol 第二意见已发起（`13-B3F-RESTORE-SECOND-OPINION-*`），待 lead 裁决。
- **B3f snapshot 实施开始 2026-11-13**: typed seal/restore 设计已采纳；restore 顺序 revoked→open→严格parse→identity→time→checked capture；parser 无 owned 集合分配验证、两个真实 sink（validation/builder）复用同一 walker；capture 拒绝映射 ResourceUnavailable 区分验证漂移。TDD 日志 `B3f-SNAPSHOT-TDD.log`。

## B3f findings

- `IdentitySnapshotError` 五变体映射按 spec：open 全部 → EnvelopeRejected；parse → InvalidEvidence；DTO 身份/策略与
  expected context 精确比对失败 → ContextMismatch（issuer/subject 以 expected `|` 首段拆分逐字节比对 + fingerprint）；
  `check_session_time` 含 `revoked_at.is_some()` 先验 → SessionRejected；capture/write 后期拒绝 → ResourceUnavailable，
  无 InvalidEvidence 兜底掩盖 parser 漏检。
- 有界顺序：先 open_snapshot（其内部先 cap 再分配），再对 `SIED` 明文做 magic/version/count/UTF-8/严格升序/
  tag/bool/list 非零/tag/EOF/双 budget 全量验证，materialize 只在全部通过后发生。
- 时间溢出用例按 lead 给定边界实现：issued MAX-899/verified MAX-898 与 issued MAX-900/verified MAX-899 均
  SessionRejected；对照 issued MAX-901/verified MAX-900 在同一 row/now 恢复成功。
- ResourceUnavailable 已可公开触发（无 active key 的 typed seal）；未测为实际 allocation/entropy 失败与 late-capture 漂移，静态路径保留，未伪造低内存测试。

## B3f r2 findings

- "先 bound 后工作"契约现在成立：声明长度/count 检查在使用值之前；StrList 元素仍逐项有界
  扫描（每项 ≤4096、count ≤1024），logical budget 用 span 长度推导（items.len() - 4*count），
  不二次遍历。DTO parser cap+1 无法公开动态触发（envelope byte seam 先行拦截），如实记录。
- shared walk 重构非新行为：公开结果不变，记为位置/结构修正与覆盖补全，无伪造 RED。
- ResourceUnavailable 无 active key 路径已公开覆盖；materialize drift / capture 晚拒绝 / OOM 仍未测，静态路径保留。

## H2/H3 Workflow Readback

- Owner explicitly accepted continuing without gateway-token rotation. This is a
  risk/continuation decision, not remediation. Approved Codex/MiniMax native
  delivery remains separate from GPT6.1 security peer.
- Context7 official /openai/codex config-tests and shell_environment.rs confirm
  custom provider env_key, wire_api=responses, process env auth, explicit shell
  exclude and project_doc_max_bytes=0. Isolated config must reference a variable,
  never embed the provisioned bearer. No MCP/auth/global config is copied.
- Runtime readback correction: installed5.0.12 reports the TOML key
  shell_env_policy ignored (actual public config key is shell_environment_policy);
  the earlier Rust-field-based config assumption was wrong. Those SDK commands
  were rejected before any tool process ran. No claim of env-filter validation
  or successful SDK route. Current bundled checkpoint path reads no credentials.
- Source-location errors logged to avoid repetition: installed runtime source
  is the user-local diagnostics/harnessed-src checkout (package 5.0.12), not AppData/Local.
  Storage DDL is src/ddl.rs; store is src/store.rs, not schema.rs/store directory.
  tests support is a module directory, not support.rs. Use rg --files, not guesses.
- apply_patch cannot move verification-evidence.md AND add that same path in one
  call; initial attempt failed atomically. Separate move and add succeeded.
- Re-invoked current tdd/planning-with-files and read current PWF checklist.
  GLOSSARY confirms SessionIdentityEvidence is NOT a permission grant.
  Absolute-positional PWF resolver returned empty this time; no alternate plan
  selected. Exact assigned phase remains the only owner plan; known relative
  recipe delegated for read-only environment correction (no install change).
- utools discovery exposes OCR/Everything/clipboard only, no review-model tool.
  Only tool metadata listed; no clipboard/history/file-search tools invoked.
  Current generic subagent schema exposes profiles, not explicit model selection;
  do not label a default-profile run gpt-6-1-sol without actual metadata.
- H2 actor source is inline restore.rs/SqlExit unit module, not guessed separate
  concurrency test file. Detailed Root investigation pointer:13-B3H-03-T6-SKETCH.md.
- PWF exact known recipe now personally rerun successfully: unset PWF_PLAN_ROOT,
  PLAN_ID13-admin-console-contract, bash resolver with relative .planning/phases.
  Root prior call explicitly set PWF_PLAN_ROOT empty, so a claim it failed due
  to a nonempty pin is unsupported; absolute-positional/sh vs relative/bash
  differed too. Freeze successful recipe, do not promote a guessed root cause.
- After refreshed always-on rules, read relevant root CLAUDE tail and gstack
  development/routing metadata. No gstack install/build/eval/deploy run is
  relevant to this Rust repo; no model/credential probe or global changes made.
- Shared guard extraction is frozen private interface in parent mod.rs
  (H3 PLAN17..24), not a new feature/phase/architecture choice. Strategic,
  phase and subtask brainstorming skipped for mechanical three-predicate move;
  actor coordination later still needs main-session refinement before dispatch.
- Invoked current codebase-design/find-docs/context7-mcp. Workspace pins
  sea-query1.0.2 (NOT0.33); Context7 indexed DeepWiki SeaQL source describes
  Condition::all().add plus cond_where and subsequent AND filters. Must confirm
  pinned cached implementation/trait scope before exact helper recipe.
  No ctx7 install/update needed because configured MCP used; query generic API
  names only, no project source/data/credentials sent.
- Cached sea-query1.0.2 verified: UpdateStatement has inherent cond_where, and
  and_where trait method delegates cond_where. All conditions flatten with AND;
  old Chain/or_where mixing panic not reached by these callers. Root exact
  helper/verification authored in13-B3H-03-T5D-PLAN.md before dispatch.
- Parent H3 PLAN already contains T6 actor architecture near169+ (Tokio storage
  DEV rt-multi-thread only,2workers, bounded GateClock/RAII, PGwait observer/
  SQLitePending limitations). Treat as settled, not open alternatives from
  earlier sketch; refine exact cases/files before actor implementation.
- Root verified current storage DEV Tokio already enables rt-multi-thread and
  TestStore.store is Arc<EditStore>. No dependency/config change needed for T6.
  Exact controller/cleanup/cases and owned PG observer query now Root-authored
  in13-B3H-03-T6A-PLAN.md, not yet dispatched (waiting T5d).
- T5d Root recipe errors: initial counters incorrectly written0/0; independently
  verified frozen SESSION-STORE-SPEC118 says1/1. Original failed baseline retained,
  correction is fixture/plan repair, not SUT RED. Main guard ExprTrait import
  caused E0034 Ord::min ambiguity; scoped workaround conflicts imports-at-top.
  Root exact UFCS helper now authored in T5D-PLAN; remove unused COOKIE_LITERAL,
  clarify stale parent WIP doc, recheck same3+3 only. No deadline logic changes.

- PWF resolver explicitly selected `.planning/phases/13-admin-console-contract`
  using PLAN_ID=13-admin-console-contract and positional `.planning/phases`,
  PWF_PLAN_ROOT unset for that resolver. No unrelated root-plan fallback.
- Native gsd-tools runtime-identity proved @opengsd/gsd-core1.19.0. Read-only
  query init.verify-work13 and init.progress both say Phase13 incomplete, summary0,
  no passing phase verification/UAT. Library source gates are NOT conversational
  UAT; no UI/login exists to ask the user to validate. No passing UAT fabricated.
- Native resolver warns static agent frontmatter was baked before model overrides
  (resolves older gpt-5.6 roles); no install/update/config/model call was made.
  The actual H2 peer was separately explicit GPT-6.1 Sol, native metadata checked.
- Progress resolver lists archived directories as missing and suggests historical
  phase10 next; don't auto-reopen archives or claim its global percentage accurate.
  Current project STATE and pinned task plan select Phase13.
- H2 functional code review closed after real typed-error RED/GREEN. Workflow/
  historical TDD gaps remain separate. H3 selected only normal revoke_digest tracer.

## B3g findings

- loader 顺序：path metadata preflight（非 regular → NotRegular，先于 open 防已知 pipe/dir 阻塞）→
  readonly open → fd metadata regular + len==32 → read_exact 进 SecretBox<[u8;32]> → SecretBox<[u8;1]>
  EOF 探针（成功=超长 InvalidLength，UnexpectedEof=精确 EOF）。最多读 33B，无 Vec/String/stack 秘密副本。
- 未复用 QueryConfig.read/resolve_secret（普通 Vec/String 副本或文本化），与 spec 一致。
- Windows 宿主：cfg(unix) symlink 分支未编译或执行；directory NotRegular 依赖 preflight（Windows 上 open dir
  会直接失败给 Unavailable，故 preflight 是语义必需而非冗余）。

## H3 Current Review/Continuation Notes

- T6a actor coverage in flight with exact13-B3H-03-T6A-PLAN.md; T6b reopen
  refined in13-B3H-03-T6B-PLAN.md but NOT dispatched. T5d full source/native
  readback accepted, same3+3 gates passed after UFCS/min-ambiguity repair.
- T6a first landing full427L delta + six passing order raw read: runtime untouched,
  oracles correct, but timeout/second panic can abort driver before FIRST joined.
  Cleanup review BLOCKED, no nativecomplete. Root exact Joined<T>/join_task+
  bounded cancellation/controller outcome protocol + deterministic pending-task
  drop regression authored in T6A-PLAN rework section. Same2+1 narrow tests next.
  Preserve all eleven scheduling diagnostics, don't claim production deadlock.
- Built-in read-only subagent provenance-only probe95f05dca returned
  MODEL_METADATA_UNAVAILABLE; tool result exposes no actual model id, agent
  sees only "Subagent Default". It read no source/history/config/credentials
  and performed NO review. Do not count it as independent gpt-6-1-sol review.
  Current tool schema has profile selector only, no explicit model field;
  exact-model independent gate remains pending until provenance can be supplied.
  Continue nonblocked implementation/verification first, no Claude/Codex
  substitute or local gateway/token probing.
- Multi-file apply_patch can partially apply earlier hunks before later context
  failure: T6B-PLAN creation succeeded although subsequent findings hunk failed.
  Check current filesystem before retrying, never assume atomic failure.
- Final gate investigation: actual source guard test file sql_exit_guard.rs,
  one fn sql_text_only_from_sql_exit; nonexistent sql_safety.rs guess failed,
  corrected. PG library session-write RR oracle is cfg embedded-pg/nonignored
  and owns cached18.6.1 server with no fallback download/shared URL. No session-
  specific conformance case found. Final commands still need exact dispatch
  refinement after T6a/b; pointer13-B3H-03-FINAL-GATE-SKETCH.md.
- T6a native final fmt/diffcheck explicit0 and verified EXIT0/complete ledger
  read by lead; T6b now dispatched selected PLAN, source/native gaps not waived.
- PG helpers live inline tests/browser_sessions.rs833+; pg_store_full873+
  returns(EditStore,Inspect,StoreSettings), exact cached18.6.1 guard. Guessed
  browser_sessions/pg.rs path failed and was corrected; no reason to search again.
- Generic conformance support reads ONTOFORGE_PG_URL, else embedded helper uses
  default Settings/unpinned setup with potential download (support/mod.rs272+).
  Do not run it blindly/network or query a caller-configured shared DB.
  Final minimal affected business conformance can use SQLite commit_set_creates_edit_row
  and stale_def_version_rejected; PG READ COMMITTED nonregression is the pinned
  own-server sql_exit library oracle. Do not claim full PG business conformance.
- Configured utools schema discovery exposed OCR/file-search/clipboard only,
  no model routing/provenance capability. Invoked NO data/clipboard/history tool.
  Exact-model review tool limitation remains; no local config/token probe.
- During final functional gate invoked current code-review/review alias,
  gsd-code-review and gstack-review SOPs. Branch-commit driver is not valid
  scope for this uncommitted/untracked H3 work; GSD explicit file override is
  the correct future review scope. Known phase spec, no tracker/setup/commit
  needed to invent a baseline. Do not run two duplicate alias review rounds.
- GSD review workflow global install exists, supports explicit-file scope and
  requested-model resolver but that value is NOT trusted actual host model
  provenance. Default gsd-code-reviewer isn't an exposed fixed-model profile.
  gstack generated preamble names gpt-6-astra, not requested gpt-6-1-sol; don't
  log that as actual model or run unauthorized telemetry/fetch/CLI substitution.
  User no-commit rule overrides review workflow's automatic REVIEW.md commit.
  No independent/default-model review executed; exact-model gate still blocked.
- Final14 commands returned; worker reports SQLite62/PG24 sessions and all
  non-clippy gates pass (lead still needs successful raw read). Lead read both
  clippy raw: tests-only markdown/101line driver/T4 if-let/iterator style,
  no production failure. Exact repair/one function-local length exception
  authored in FINAL-GATE-PLAN; no business logic/queries/fixture changes.
  Next only2 clippy+2 robustness wrappers+fmt/diff; preserve broad successes.
  Original docs-default invocation127 was command env ordering, attempt2 kept.
- Lead now read entire final01..06 raw + all successful build/doc/fmt/diff
  exit tails:62 default/24 ignored-PG wrappers, four narrow target cases1 each,
  production storage libs/strict docs both features0. Canonical candidate facts
  in verification-evidence.md; clippy repair pending review, no acceptance yet.
  Explicit TDD skip for lint repair: only docs/local style attribute/equivalent
  if-let/borrow refactor, no new SUT behavior; existing full results frozen plus
  affected robustness wrappers rerun. New business RED would be fabricated.
- Final131L repair/raw and actual native verified EXIT0/complete ledger accepted.
  GSD verify-progress invoked; sequential verify-work13 init then progress init/
  state-snapshot run with identity-proved local @opengsd/gsd-core1.20.1, no model.
  Phase13 in_progress, phase_complete/uat_passed false, no SUMMARY/UAT files;
  do not create conversational/UI passes for an unintegrated storage primitive.
  Native SDK/typed-GSD claim remains absent, simplify waits for independent review.
- Generic progress also scanned archived8..12 and returned missing root dirs/
  misleading next_phase10/completed_count0. DO NOT infer old releases undone or
  auto-route out of current13 from that aggregate; archive pointers authoritative.
  No config/runtime-model changes; requested sonnet/opus strings not actual model
  provenance. User no-commit overrides commit_docs=true. Updated STATE current
  blocker/timestamp and removed stale "creation TDD starts" pointer only.
- state-snapshot1.20.1 consumes EXACT level2 "Blockers", not "Blockers/Concerns"
  (state.cjs2430). Corrected heading after actual parser read; no runtime/config
  change. Keep machine blocker consistent with stopped_at, avoid false empty list.

## Owner-Authorized Codex Independent Review

Owner explicitly said "调用codex做独立审查". Fixed-gpt-6-1-sol launch prerequisite
superseded, NOT satisfied retroactively. Root updated independent Spec/Security
brief and separate Standards brief; fresh CLI sessions, no prior verdicts/evidence
in input. Standards sources discovered: CONTRIBUTING.md and .claude/CLAUDE.md.
Both axes separate; no duplicate alias rounds, no GPT backend attribution.

Preflight safe help/version: Codex0.167.2 at Local/Programs/OpenAI/Codex/bin/codex.exe,
exec supports read-only/ephemeral/json; no exec -a, official config approval_policy
never. MCP names frozen codex_app/cua_repl/node_repl. Official docs confirm
per-server enabled=false skips initialization, MCP otherwise outside sandbox.
Root-authored safe_codex_review.py captures raw streams ONLY in memory, persists
whitelisted receipt/last redacted message, no tool payload/raw stderr/auth/config.
It checks effective MCP allfalse before any model call; no trust/ignore-rules/
dangerous bypass flags. Uses normal CLI authentication, no copied credentials.

Spec attempt1 failed BEFORE model call: MCP disabled override entries needed
valid transport shape. Root controlled local-config A/B (no models/network):
old BASE exit1 transport/codex_app validation; adding per-server inert command
disabled-review-server to the disabled entries -> exit0/all3false. Original
receipt and runner-v1 preserved, no raw error/credentials exposed.
Root authored runner-v2 outputs attempt2, then dispatched BOTH fresh Codex lanes
in parallel; receipts/reports pending, do not assume completed or actual model.
Native outer task-deliver active in codex-h3-review-native-home, no re-start.
Only model API network authorized; no source/test/global-config/Cargo/commit/push.
All prior Rust gate results frozen. Next: read two receipts/reports, personally
verify each finding against exact source, batch any true fixes, then tail simplify.

## Owner Switches Required Review To Claude Code

Codex spec+standards attempt2 both actually returned exit0/turn.completed;
Root read both full receipts/reports, no source changes. Source commands include
nonzero exploratory reads; process success is not "every command succeeded".
Spec found no confirmed production defect, suggested two test gaps. Standards
claimed PG tests "run nowhere"; Root rejects that wording (manual24+RR passed
already frozen), but independently read CI/CONTRIBUTING/cfg proving new session
PG target is not executed in CI (embedded feature clippy only there). Root also
read handle guard/handle_regression and revoke retry source: exact AND/new tx
exist; mutant-survival claim remains UNRUN hypothesis, not proven suite fact.
Other claims not all adjudicated; no fixes authorized from those reports yet.

Owner then explicitly replaced required review with Claude Code TWO lanes
because Codex Windows sandbox prompts. Preserve Codex reports as auxiliary,
do not relabel them as Claude or as fixed GPT6.1. Claude inputs contain neither
Codex reports nor these verdicts. Local Claude2.1.311 help/official docs checked:
Read/Glob/Grep explicit tool list, dontAsk+permission-prompts none deny prompts,
strict empty MCP, no-session-persistence, disable-slash-commands, stream-json.
No Windows OS sandbox override or dangerous permission bypass/global changes.

Root authored safe_claude_review.py + personally ran prepare to materialize
two fresh prompts from Root-authored original criteria, replacing tool identity
and explicitly banning out-of-repo reads, shell/git/tests/writes/nested agents.
gstack-claude readonly consult mechanism used (not tool-less diff mode); requested
model GSTACK_CLAUDE_MODEL or skill default claude-fable-5-1, with CLI/API reported
model kept separate from actual backend identity. No credentials/config read.
Both actual Claude session recipes dispatched in parallel; reports pending.
Original native outer task-deliver remains active, path codex-h3-review-native-home
is a historical host artifact, NOT current reviewer identity. No new intent/start.

Root personally read all four Claude receipts/reports: both lanes attempt1 and
same-config bounded attempt2 CLI1/API503 No available accounts, init tool/MCP
policy passes, ZERO reads/denials/forbidden tools. Not a completed review or model
identity proof. Requested route claude-fable-5-1 was skill default, not owner-named.
No whole-gateway diagnosis or claim model-route availability ruled out. Stop
third attempt/fallback; need recovery or owner-selected available route/model,
never raw credentials. Root authored attempt arg and host redaction, originals
preserved, no source changes. Native review still active/blocked.

Root finished promised auxiliary Codex adjudication by reading guard/retry/suppress
test sources, CONTRIBUTING and entire workflows search. Exact verdicts only in
13-B3H-03-REVIEW.md (single fact home); no unrun mutant-survival claim promoted,
no "PG never executed" overclaim, no speculative cleanup refactor implemented.

Default-model attempt3 actually succeeded both lanes; Root read full receipts/
reports. Fresh readonly contexts, init tools/MCP policy, actual read counts,
zero denials/forbidden, CLI0; API labels MiniMax-M3.1-Flash/[1m], no actual-backend
proof. Named-model503 failures preserved; no silent model override.
Root confirmed M2 source/order vs spec, owns earlier accepted shorthand mistake;
known single-fix/no brainstorm, TDD three vertical cases not horizontal matrix.
M1 redundant assertion accepted as scope cleanup, header contradiction rejected.
Root checked actor source: NO post-read1 assertion for RevokeFirst, so previous
potential-breakage hypothesis discarded without changing race expectations.
PG principal BYTEA length3..8193 permits same-length bad-UTF8 fixture; ParsedRow
from_utf8 rejects. SQLite migration path typo produced lookup error only, not
test/SUT RED. Native review DELIVERY result authored, fixes separately planned.
Canonical adjudication REVIEW, exact staged instructions M2-PLAN. No new source
implementation yet; new regression results not assumed from historical14 gates.

Review native actual verified COMPLETE_EXIT0/complete ledger personally read,
then NEW M2 execution delegated per exact M2-PLAN (3 vertical cycles,8 wrappers,
M1 before/after, affected suites66/28 expected not yet results). Before snapshots/
full delta/raw requested, no nativecomplete until lead verdict. Runtime cached
PG only/offline/locked, no model calls in implementation, no source handover to
lead. Root parallel work not duplicate tests:
- Read public cached secrecy0.10.3 src/lib.rs directly: SecretBox<S:Zeroize>
  unconditional Drop -> self.zeroize -> inner_secret.as_mut().zeroize (lines61-71).
  Confirms library's explicit drop-time contract/partial-failure drop basis,
  NOT proof compiler/memory-forensic erasure or SHA state zeroization.
- Root authored narrow M2-RECHECK-BRIEF for future default-model Claude readonly
  recheck after full implementation diff/raw review. No recheck launched yet.
Current worker sidekick running; wait terminal report, then full delta/raw
review before any native completion/follow-up. User metadata context alerts
do not change task or require stopping execution.

M2 delivered; Root read full283line delta (new file actually194lines afterfmt,
not worker summary168), no production defect found. Root then read raw tails:
six RED logs clearly show correct failing behavior/assertions, BUT appended
EXIT0 even when harness FAILED; initial fmt diff also erroneously EXIT0.
Original process exit evidence is INVALID, not accepted as captured nonzero.
Do not overwrite/replay/backfill. Actual staged harness counts prove scope grew
64/26 ->65/27 ->66/28, six expected failures and green summaries remain real;
strict native-exit provenance gap stays explicit. Frozen broad final harness
results66/28 accepted as harness results, not reliable original process exits.
Root authored verify_process_exits.py (subprocess direct returncode + exact test
count validation), narrow repair4ordering+2terminal per backend/lint/fmt/diff.
No need broad suite rerun. Worker will fix collector interpretation/clarify test
module doc to EARLY denials only, regenerate delta; no further production change.

Root personally read regenerated283line delta and exit-repair full receipt/raw
tails: direct-process0 all8 jobs, actual counts4/4/2/2, clippy/fmt/diff0.
Worker reports old collector cmd|tee followed by $?; this matches invalid
EXIT0 after FAILED bodies. No old exit numbers reconstructed. New doc restricted
to EARLY denial,194lines confirmed by root wc. Source functional verdict accepted.
Tail manual review minimal/no abstraction. Invoked verify-simplify and tried
code-simplifier; direct skill NOT FOUND and plugin search no match, capability
gap retained, no native-pass claim. Prepared external recheck not executed;
no extra network/model calls after newly injected egress rule.
Functional result authored with STRICT_PROCESS_PASS:false; native closure only
functional correction, not missing native simplifier/strict RED-exit recovery.

Root actual native ack: verified PROCESS_EXIT0, M2 ledger complete06:09:33Z;
generic ship_ready/ship_commits7 NOT interpreted as commits/PR/release. None done.
GSD raw checked: verificationstatus missing, progress13plans0summariesPlanned,
statein_progress. Worker called status metadata, NOT init/fullverify-work; no
native phase13_complete/uat_passed boolean returned, absence is not a UAT pass.
Current primary records those precise boundaries.

Next task6 genuinely started by root reading SPEC220-232 + ADR0034:
purge limit1..256; one tx/fresh clock; at most limit(digest,gen,rev) handles;
revoked/idle/identity/absolute expiry, stable identity-deadline/digest ordering;
one exact tuple+current-expiry guarded DELETE, empty0/no emptyIN, max771binds;
corrupt selected handle Unavailable/no deletion/may stall, no silent skip.
Scheduling/startup drain/keyring/Unix/full login remain separate gates.
No new purge design/implementation handed off. No extra model calls or data
system queries; next continuation must settle plan before delegation.

H4 next-step investigation: frozen SPEC/DDL requires tuple IN, common expiry
builder and bounded projection, not an independent lock service/new interface.
Selected same transaction pattern as restore/revoke, one clock per attempt,
no FOR UPDATE added to candidate SELECT (DDL only requires it for restore/revoke).
Invalid bounds mapped to existing InvalidConfiguration, not new public variant.
DELETE count0..selected_count valid; overcount refuses/rolls back. Only SQL conflicts
retry, uncertain commit stays Unavailable/no retry. All operation counts remain
acknowledged-only. Full selected design/TDD sequence in13-B3H-04-PLAN.md.

Important test discrimination: canonical idle<=identity<=absolute means a normal
expired-identity/absolute row also matches idle branch. Independent OR coverage
must intentionally use owned corrupted-timeline fixtures, never claim one branch
proved by an earlier predicate. Existing schema CTAS test patterns may be reused,
not production schema edits.

Source exploration confirmed sea-query1.0.2/sqlx0.9.1 and gateway current build/
execute_session, session-write RR/IMMEDIATE and static projection conventions.
Wrong src/store directory lookup failed (actual store.rs); no test failure.
PWF active plan reused; no parallel worker/native/model running yet. Need
native intent/start then first limit behavior, not bulk implementation.

H4 now executing INLINE root (no delegated worker). Active native home created
via direct subprocess, both intent/start0; no model subprocess/API/doc network.
T1 only: failclosed public scaffold, shared no-key/renamed-table/counting-error
clock case on existing seam; RED actual101 each then minimalzero check/GREEN0
each. Root personally read all four raw bodies. valid limit still Unavailable,
SQL-exit untouched, no deletion performed. Exact state04-VERIFICATION.
No active shell/test/review job; next add upper257 wrappers only and use existing
t2-red/green jobs in h4-purge/run.py. No named model, no credential/config access.

T2 completed genuine101->0 both DBs; root personally read error and green bodies,
then selected T3. Installed sea-query1.0.2 source checked for actual Expr/order/
limit/in_tuples interfaces, not guessed older SimpleExpr API. Context7 tools
discovered but no remote query sent; library not asked about by user, installed
source is precise current-version authority for this existing-module extension.
Next empty-store trace has fixed-time read counts plus failing/negative/table
missing controls; avoids constant0 and no-clock fake implementation. T3 test
written first, production valid body unchanged pending RED.

T3 actual101->0 each adapter, root read raws. SELECT now uses bounded CASEs in
SQL gateway only, fresh session tx/clock, empty commit0. Nonempty still failclosed
Unavailable. No DELETE or cleanup scheduling active. Bounds/typed safety are
not artificially weakened for later REDs. T4 single eligible-removal behavior
now written with independent four-OR branch fixture+unchanged live control;
opaque literal rows use invalid UTF8/snapshot, high-bit/FF8 counters and no keys,
not production seal/create output. Owned CTAS removes only fixture CHECKs.

T4 complete actual101->0 dualDB/root raw read. Whole-batch tuple guard and
common expiry now real; no release/fullH4 claim. Bounds+corrupt safety coverage
written next for existing selection invariants; report GREEN-on-add honestly.
PRIVATE StoredSession derives Eq/PartialEq only, no Debug/secret output.
Corruption matrix exact-1/exact+1/1MiB per handle, SQLite wrong-TEXT EXACT length
(digest32/genrev8), avoids wrong-length masking type check.

Lead static review found potential ORDER BY output-alias shadowing: selected
CASE AS session_id_hash means bare ORDERBYsession_id_hash may order NULL rather
than original corrupt digest. Need targeted dualDB regression before qualifying
source column. Keep source unchanged until RED; raw low/high bad digest fixture
with same deadline will discriminate PG NULLS LAST vs SQLite NULLS FIRST. This
does not authorize cleanup bypass/skip of selected malformed handle.

Coverage bounds initialSQLite actual101 at digest comparison. Root inspected
Inspect.stored SQL: NO ORDER BY. Test mistakenly assumed row order. Fix TEST ONLY:
find independently named expected survivors and compare11fields; no production
code/expected survivor set change, original failed artifact kept. Corrupt-set
invariance canonicalized before/after (set equality, not business ordering).
Retry new artifact coverage-bounds-retry1-sqlite; downstream PG/corrupt jobs
had not run due &&, remain first attempts. Not counted as business RED/GREEN.

Root read coverage retry1/default+PG/allcorrupt bodies: each1passed/process0.
Then genuine alias-order regression: SQLite failed ErrUnavailable vs Ok1, PG
failed Ok1 vs ErrUnavailable, both101; source-before/test snapshots captured
BEFORE fix. Qualified ONLY stored digest ORDER BY; both GREEN1passed/0.
No selected malformed handle silently skipped, physical digest order restored.
Next green-on-add fault fixtures use known suppression/overcount/real deferred
commit rejection; no general Unavailable rollback implication. PG synthetic
40001 trigger sequence tests3 fresh attempts/3 clocks, success on third or
bounded Conflict, not described as live contention. Real stale-selection race
will use owned PG lock observation separately.

Live PG stale-selection test passed on first run/process0. Actual DELETE wait
observed while owned writer held SHARE+row lock; writer commits rev9->10 and
idle1300, purge retries fresh snapshot/clock2 then0, new row survives. This proves
public stale-row survival + RR retry, not isolated necessity of each tuple term
(RR itself also protects). No production test hook. All assertions after blocker
release/actorjoin; timeout abort+join, cleanup failures never reported success.
Review caught expected row mutation after call in test style; moved independently
specified expected row BEFORE actor/call, not based on observed output.

Core source complete; no longer valid-limit stub. Public docs now bounded cleanup
only, no runtime integration/erasure promise. Final single session broad gates
planned74SQLite/38PG based on named wrappers (new8+10). Nativeactive pending
full diff/raw review and final gates. SQLguard exact discovery must check actual
test names before accepting; final other checks no repeated workspace/business run.

Final broad raw root read:74SQLite/38PG allpassed (PG228s), directprocess0;
default storage all-target clippy0. PGclippy101 four test-only stylistic issues
similar_names/map_unwrap_or/single_match_else/bool_to_int. No production defect.
Minimal test-only fixes, expected_rows precomputed BEFORE SUT as integer;
will reformat and rerun ONLY two changed PG tests +PGclippy/fmt/diff/SQLguard,
not already-passed broad suite. Guard source actual#[test]only1, runner discovery
expectation corrected before execution. All failed artifacts remain unmodified.

All remaining final gates DONE: two changedPGtests each0, embeddedclippyretry0,
fmtallcheck0/gitdiff0/SQLguard1passed0. No active shell/test/model/sidekick jobs.
Next root must BUILD then READ full H4.delta (not yet read), verify source hashes
13 Rust files vs before snapshots. New build_delta.py prepared, not run yet.
H4 interface fully implemented, no remaining stub. No source logic changed after
projected-digest qualification; later only docs/test style/expected-input timing.

Potential independent follow-up: old safe Claude runner is at
.tmp-b3h-revoke/claude-review-preflight/safe_claude_review.py (root read source).
It uses actual CLI default/no --model, ReadGlobGrep only, empty MCP/dontAsk,
raw stream memory-only, sanitized report/receipt, no external config probing.
DO NOT run unchanged: prompts/out paths still H3, versionhardcoded2.1.311 and
new egress rule needs writeReceipt before each provider launch. No H4 reviewer
started. Could use source packet/toolsdisabled to avoid all out-of-scope reads;
must scan exact sent bytes and keep packet immutable. User approved default
Claude two-lane reviews, no named model fallback or Codex substitution.
Gstack writeReceipt helper public source read: options sink/host/payloadClass/
consent strings; optional bytes defaults0, sha256null when SDK owns transport.
Endpoint not inspected (forbidden credential config probing); unknown metadata
must stay explicitly unknown, never infer backend from CLI/reported label.
Existing ~/.gstack parent exists, no receipt/audit writes or provider sends yet.
Do not persist raw streams/tokens/URLs/identity/cookie/cipher data.

H4.delta BUILT successfully:13sourcefiles/1033diff lines; H4.sources.json hashes
current source bytes. Root has personally read ONLY diff lines1-245 so far:
mod docs/registration, full SQL gateway additions, testroot registration/Eq,
almost full productionpurge (expiry_condition tail beyond245). No production
defect found in read portion. MUST resume246-1033 before full-review claim;
do not rebuild/overwrite frozen delta/hashes unless source actually changes.
All jobs terminal/no worker/no model/no network. H4 native ACTIVE and old M2
verification-evidence.md primary unchanged; don't claim H4native/full strict.

Continuation exact next action:
1. Read remaining H4.delta in200line chunks and source-hash receipt; root own
judgment, not worker/investigator delegation. Source-only metadata queries safe.
2. Decide fresh two default-Claude readonly H4 reviews per standing user workflow,
not reuseH3. Existing safe runner source already read; adapt scope/no explicit
model, actual CLI version metadata not hardcoded. New egress/redaction requirements
before ANY provider send. No keys/model config/history/source token incident probe.
If new tool/capability unavailable, record gap not fake native/code-simplifier.
3. Inspect final actual raw summaries/returncodes (allgates passed as above), manual
minimality tail; no broad rerun. If no source defect only targeted tests for fixes.
4. Archive accepted M2 primary under unique13-B3H-03-M2-ACCEPTED-VERIFICATION.md,
then current H4 primary honest functional scope; root author result and invoke
native complete via same isolatedhome/Python directreturncode. No force/guard
change. Read ledger/raw before promise/status complete. GSD phase13 stillmissing
report/0summaries, no UAT/login/authz/runtimescheduler/bootstrap/Unix acceptance.
5. UpdateSTATEdigest<100lines/task_planNext/progress; no commit/push.

Full readback DONE: root personally read remaining246-1033 and actual source
hash receipt;13/13 current bytes match freeze, no new product blocker. All
new runtime assertions are meaningful per independent literals/closed fixtures.
Code-review/gstack-claude skills invoked; adapting fixed point to immutable
task-start snapshots (not HEAD/PR; no commits/network fetch). Frozen spec path is
13-B3H-SESSION-STORE-SPEC.md, not shorter nonexistent SPEC filename.
Only current active worker cbd844ce is preparing TEMP review infrastructure in
h4-purge/review, no product/planning/global modifications and no provider launches.
This follows latest explicit delegate-nontrivial-code rule; no H4 review yet.
Parent owns shared docs/native gate, must inspect harness before two parallel
DEFAULT-Claude/tool-less provider calls; no automatic named model fallback.

IMPORTANT latest: both actual readonly lanes completed0 (f5fad3/86f740 terminal),
actual model labels MiniMax-M3.1-Flash/[1m], tools/MCP/denials0, global egress
and outcomes recorded. Original packet/delta frozen; backend identity unverified.
Root read reports/receipts; lead adjudication13-B3H-04-REVIEW.md authoritative.
Accepted actual purge commit-time known40001 retry bug: static classify retains
definite DB rollback errors vs unknown ACK. Existing synthetic retry only raised
at BEFORE DELETE; must new public deferred40001 RED before2lineSUTfix. Do NOT
alter other session operations. Unknown/transport commit remainsUnavailable.
Standards PK claim FALSE: expectedlast NEVER inserted. Accept MAXusize missing
coverage and SQL-shape automatic protection gap; current CASE source already safe
and personally inspected, do not label existing oversized-read bug.
No active review CLI or helper worker now; remediation will be delegated.
NativeACTIVE/current primary stillM2, no COMPLETE until fix/targetedgates/readback.

Current sole active actor: worker48eedd1d handles bounded remediation; full
self-contained task sent, no shared planning/native/global/model/network access.
MUST await terminal result and root read ALL remediation diff+raws, not just
worker summary. New artifact dir h4-purge/remediation; original frozen reviewed
source preserved. Only purge commit mapping+public commit-timePG regression,
MAXusize existing coverage and private SQLshape golden guard authorized.
Related operations commit semantics NOT in remediation scope. No broad rerun.
H4 final sources changed means original H4.sources hash is historical, new worker
hash receipt required; no rerun old readonly runner (it correctly rejects changes).
No second external review requested/claimed. Current primary stillacceptedM2.
Root should archiveM2/replaceprimary only once corrected behavior/raw/diff read,
then nativecomplete actual CLI --result-file (help already read) with promise
ONLY functional scope, noforce, same h4-purge-native-home via run.py native env.
Do not create finalpromise before criteria met; taskPlan/STATE phase incomplete.

LATEST: worker48eedd1d terminal; root read complete139line remediation delta,
all targeted raws/direct exits and matching4hashes, other10originalH4sources
unchanged. Accepted minimum classifier fix and invariant tests; no new blocker.
Tail verify-simplify invoked; active-plugin search empty + directskill NOTFOUND,
manual simplicity only, no native simplify pass. No external post-fix review.
Prior M2 primary preserved by pure rename; current primary distilled H4 pointer.
Root wrote functional-only result after code/test readback; existing immutable
run.py used via runpy adding ONLY native-complete argv in memory, same isolated
home. Root personally read raw/ledger: actual0/evidenceverified/nooverride,
checkpoint+current-workflow complete2026-11-16T07:41:05Z. This is bounded FUNCTIONAL
delivery, not full strict-workflow/H3/phase/UAT/release. No active actors now.
Current authoritative H4 verification updated; no commit/push or new runtime APIs.
Next source-only scope/bootstrap/Unix: raw32 loader intentionally FOLLOWS trusted
operator symlinks (not a hostile filesystem sandbox or permission repair).
Do not silently replace that approved B3g policy with a no-symlink requirement.
WSL metadata lists Ubuntu-26.04 and docker-desktop; no distro commands/test yet.

Unix preflight follow-up: Ubuntu itself healthy (unameLinux6.18.33.2/exit0).
Initial --cd path error and sh executable error were Git Bash MSYS path rewriting,
not missing distro/mount. Python subprocess argv removes rewriting; /mnt/d repo
and cachedLinux1.98.0 toolchain/source registry are present (unix-*-probe.json).
Old .planning/research/wsl-build.sh NOT EXECUTED: includes curl/install/clone/
checkout and wrong cloned revision; do not use it for current uncommitted source.
Next bounded gate: run ONLY existing auth session_key_file target offline/locked
in current /mnt/d worktree, explicit cached cargo/rustc binaries (no rustup fetch),
new owned Linux target dir, hash source/test before/after. NO install/download/
mount/shutdown/global config edits. Missing cache is ENVIRONMENT BLOCKED, not RED.
TDD skipped explicitly: validation-only of unchanged accepted B3g Unix branch,
no new product implementation/behavior. Native separate isolated delivery unit.
Current engine AuthConfig has only oidc/principal_attrs/dev; no browser keyring
TOML adapter yet. QueryConfig loader returns ordinaryVec/min32 and resolve_secret
decodes text, neither may replace accepted raw32 SecretBox loader.

Actual first offline B3g Unix attempt101: no matching chacha20poly1305 cached in
Linux index, ZERO tests compiled/run. src/test/Cargo.lock hashes unchanged.
Separate b3g-unix-native-home intent/start0 ACTIVE; do not complete from H4
evidence or label environmental failure asRED. Parent owns this gate.
Current worker580c0764 prepares ISOLATED Linux/tmp Cargo cache+target using ONLY
existing local Windows/Linux PUBLIC crates.io locked package archives/metadata;
each archive verified against Cargo.lock checksum, no original cache/config/
credentials/source/history writes/probes, no network/install. At most one cargo
retry after local cache merge, bounded; report ENVIRONMENT_BLOCKED if missing
data/toolchain, no broad tests. MUST await terminal response, personally read
scripts/raw/hash integrity; no Unix acceptance or promise until8tests including
named cfgunixcase actually run. No active review/model CLI, helper notreviewer.
Codebase-design skill invoked for next bootstrap module seam vocabulary.
Read actual graph: auth already depends engine; engine config cannot importauth.
Server depends both; bootstrap assembly location still NOT frozen/implemented.
SnapshotKeyId allows onlyASCIIalnum/_/- length1..64; that's ID byte limit, NOT a
ring entry-count cap. Do not invent a64-key limit or dot support from memory.
SnapshotKeyRing None-active is intentionally decrypt-only; never infer active
from first entry or reuse dev/query key fallbacks. Preserve existing semantics.

LATEST580c terminal: first merge metadata-only stopped3 on5missing archives;
parent noticed all-lock completeness overconstrains Linux target (not all five
are assumedwasm). Retasked same actor ONE actual offline target after verified
available archives+all matchingindex metadata in SAME guest process. Actual8/
8 including namedUnixcase, cargo/guest/wrapper0,52s; no network/source changes.
Root read complete final2scripts/rawcompile+test+receipts, verified no credential/
config writes and direct propagation;871originalcache/hash and source3 unchanged.
Authoritative B3g-UNIX-VERIFICATION.md. No optional Linuxclippy/broad run.
diagnosing-bugs invoked for infra/tmp disappearance; historical final_integrity
FileNotFound provides failure signal, but root cause remainsunestablished and
not needed for same-process validation. No hypothetical cause/fix claimed;
full lifecycle diagnosis deferred, no instrumentation/product edits/cleanup.
Parent native Unix checkpoint still ACTIVE, result written ONLY after readback;
must execute complete with b3g-unix-native-home, read actual raw/ledger then
mark accepted. No active actors/CLI/model now. H4 separate native already complete.

FINAL Unix readback: parent actually invoked completion(no force), direct0/
evidenceverified, personally read raw and BOTH separate-home checkpoint/current
workflow complete2026-11-16T08:00:03Z. B3g-UNIX-VERIFICATION.md current truth.
No compile/code/lock/cacheoriginal changes, no network/dependency acquisition.
No active actors, no commit/push, no scheduler/cookie/login/UAT/phase acceptance.
Next bootstrap Interface refinement notimplementation: main must settle seam/
TOML metadata contract before delegation (codebase-design already invoked);
brainstorm API design trigger then independent architecture gate if complex.
Source graph/primitive invariants above verified, no new config names/maxkeys/
assembly location frozen. Preserve native simplifier+history/T3/M2provenance gaps.

Harness worker completed prep only. Root personally inspected ALL scripts,
packet construction/excerpts, protocol/flags, scanner and ledger boundaries.
Found runtime audit home was local due worker write-scope; corrected2metadata/
path lines to mandated ~/.gstack, preserved original manifests/preflight/scans
as *.local-ledger.json, repinned corrected infra and rescanned (all counts0).
Actual Claude --version2.1.325. Two fresh DEFAULT/tool-less lanes now RUNNING:
spec shellf5fad3; standards shell86f740. Global chained receipt before spawn,
SDK endpoint/body explicitly unknown/null digest; no credential/config probes.
No raw streams persisted. No implementation/planning edits by worker.
H4 verification chronology archived EXECUTION-LOG, current verdict concise and
review/native pending. Product13source frozen unchanged; no new runtime tests.
First combined move+add same-path patch rejected before modification; refreshed
file context and split into preserved rename then new canonical doc.

GSD fresh status: runtime identity @opengsd/gsd-core1.20.1; actual init.verify-work13
ran, then verification.status initially given13 returned usage phaseDir error
(not test failure); corrected absolute phase dir returnsmissing. init.progress
current phase13 in_progress14plans/0summaries/phase_completefalse/UATfalse.
has_verificationtrue is artifact presence, NOT passed phase verification.
Progress also shows archived old phase paths unresolved; don't change historical
milestones or mislabel them reopened failures from this storage slice. No full
UAT/session/phase acceptance, no bypass/default-model planner execution.

## B3i-01 Current Execution

Fresh /gsd-execute-phase + query init.execute-phase13 found realphase,14plans/
0summaries; metadata models not actual execution identities. No branch/commit/
phase-complete action. planning-with-files/discuss-subtask/codebase-design/tdd
invoked. Continued phase, no new strategy; same Authenticator::from_config
dependency pattern so no complex architecture rewrite. Main resolved seam, no
material new product question/need to interrupt owner's autonomous instruction.
Frozen contract13-B3I-01-PLAN.md is sole new Interface/task truth.
Engine passive top-level browser_session_keys avoids touching existing AuthConfig
callers; explicit auth loader consumes DTO, metadata preflight before all I/O.
No key-count cap or invented key scheme. Debugmetadata redacted; generic TOML
syntax diagnostics not promised fully redacted beyond existing parser policy.
No runtime activation; config presence alone not browser authentication.
Core reliable loader TDD mandatory, naturally existing rejection guards may
green-on-add honestly; source/test snapshots and directexit receipts required.
Parent owns shared docs/native gate, worker isolated new artifacts; no new
dependencies/network/global configs or live deployment secrets.

Current actor a4779ffc implements frozen B3i01 only; parent owns planning and
native gate. Raw native intent/prompt/start0 in .tmp-b3i-keyring; separate
.tmp-b3i-keyring-native-home ACTIVE. Prompt modelsonnet is template metadata,
not actual worker identity; unavailable codex spawn/send/close refs not claimed.
PWF absolute-drive resolver attempt emitted empty; no root-plan fallback.
Corrected SAME requested plan with cwd-relative explicit root .planning/phases:
PLAN_ID=13-admin-console-contract resolver -> .planning/phases/13-admin-console-contract.
Selected files already read there, no new/competing root plan. Installed scripts
unchanged; no personal history recovery. Current actual plan count15, summaries0.

B3i01 worker terminalREADY_FOR_PARENT_REVIEW; root read full bounded delta,
six behavioralREDs+modulecompilerRED and greens, correctedledger/discoveries/
quality raws, verified five final hashes. No blocker found. Windows68passed
(16new), affectedclippyboth/fmt/diff/hash0; no broad/Linux rerun.
Truth13-B3I-01-VERIFICATION.md. GenericTOML diagnostics not fully redacted by
this slice; runtime startup enforcement NOT implemented. No externalpeer claim.
Fresh GSDverify/init/progress0; absolutephase verification.status missing, no
UAT/phasecomplete. New active-plugin simplifier searchempty; manual reviewonly.
Native result written ONLY after source/raw readback; .tmp-b3i-keyring-native-home
stillACTIVE pending parent complete/read actualledger. No active worker/model.

B3i01 FINAL: parent invoked complete after all readback, actual0/evidenceverified,
personally read checkpoint+current-workflow complete2026-11-16T09:07:27Z, noforce.
Current truth13-B3I-01-VERIFICATION.md; primary pointer updated. No active actors.
Next scope startup loader/fail-closed behavior/reload immutability before wiring,
not cookie activation. No fixed production callsite or new lifecycle contract
frozen yet. No full phase/UAT/strict-process/release/commit/push claim.

## B3i02 Current

Current verdict/source readback/gates/limits:13-B3I-02-VERIFICATION.md (BLOCKED).
Frozen Interface:13-B3I-02-PLAN.md. Diagnostic decisions and immutable raw
pointers:13-B3I-02-DIAGNOSIS.md and per-round DIAGNOSISREPORT.md, not duplicated.
Parent read full bounded diff and key RED/GREENs, independently verified397
source/manifest hashes/no tags/temp probe absent. No bootstrap source blocker;
Windows reset remains unresolved, no transport fix or native complete.
Upstream primary-source research finished without applicable verified fix.
Nine bounded diagnoses unresolved, retained timeouts NOT green. Next platform/
transport causal evidence or explicit environment disposition; no speculative fix.
No source/log/credential upload, dependency upgrade or network-setting change.
Research native state path/isolation unverified despite command0, not accepted;
toolchain metadata directory-size limitation retained in verification.
All workers terminal, actual source restored to nine-file implementation.
Current plans16/summaries0; phase/login/UAT and historical process gaps remain.

Independent-runtime source/result/limits uniquely13-B3I-02-RUNTIME-CONTROL.md.
PurePython Windows failure confirms symptom outsideRust/HTTP; source397match.
Separately approved read-only Winsock catalog completed0; heuristic names not
publisher verification or causal evidence. No repair/policy inspection. Original
Windows gate blocked; next workstream disposition, not silent acceptance.

User selected split-track: independent non-HTTP contract/tests may continue
with B3i02/Windows stillBLOCKED. Locked13-B3J-01-PLAN.md pure borrowed carrier
selection, no JWT/cookie authentication/route/CSRF/store activation. Main chose
raw-field public seam: leaving Authorization opaque avoids duplicating existing
bearer validation; one output prevents future adapter choosing a second cookie.
No identity-policy hash/config model invented while console config is unbuilt.
Nativebrainstorming unavailable (explicitnotfound), manualmainreviewonly.
GSDexecute/init13 direct0; PWF empty initialselector corrected to exactphase
via PLAN_ID+positionalroot. Do not claim typedagent/fixedmodel or wholephase.

B3j01 source/tests main-reviewed:18new+32nonnetwork regressions,12behaviorpairs,
compiler/inherited cases distinct. Canonical13-B3J-01-VERIFICATION.md.
No source finding; gstack main checklist review only, no external lanes or
native simplifier. Scoped native complete0/evidenceverified and actualcanonical
checkpoint/current-workflow complete read back after initial absent-at-start
observation. Genericfull/shipready flags NOT proof fullVerify/commit/release.
No originalWindows/historicalgap waiver; actualevidenceinverification.
