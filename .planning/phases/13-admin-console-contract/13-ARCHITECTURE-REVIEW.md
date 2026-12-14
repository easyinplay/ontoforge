# 13-ARCHITECTURE-REVIEW — Phase 13 contract v2 (gstack plan-eng-review)

## Execution metadata

- **Intended runner**: `harnessed run plan-architecture` (workflow
  `assets/5.0.12/workflows/plan/architecture/workflow.yaml`, capability
  `gstack plan-eng-review`, model opus).
- **Gate**: `judgments.stage-routing.plan-architecture-delegate.fires` **forced ON**
  via the supported user-override mechanism (keyword `plan-eng-review` in task text →
  `gateContext.user_overrides`, confirmed in dry-run output). The earlier
  `is_complex_architecture:false` was a defaulted-gateContext misclassification;
  this phase is complex architecture.
- **Runner fallback (recorded, not hidden)**: `harnessed run` fails in ~0.4s on ANY
  workflow in this environment (`[stage ... failed]`, no diagnostic — in-process SDK
  spawn substrate broken; verified on plan-architecture ×3 and task-clarify ×1).
  The identical wrapped capability was therefore executed directly:
  `claude -p <plan-eng-review prompt>` headless, `--allowedTools "Read Grep Glob"`,
  read-only scope restricted to the two contract docs + cited `crates/**` sources.
- **Actual execution**: claude CLI 2.1.311 → proxy model `MiniMax-M3.1-Flash`
  (`claude-code:unrecognized_model` notice on stderr; NOT Anthropic opus — recorded
  as a fidelity caveat). Session `fbdd68ab-f6a7-477b-8309-eddb9f6e9b15`; first run
  hit the 600s timeout mid-analysis, resumed once, final turn succeeded
  (`subtype: success`, duration 158s, $0.31, 1 turn). Reviewer used
  Read/Grep/Glob/Agent(Explore ×2)/Bash — all observed commands were read-only
  (ls/find/grep) within allowed paths; no writes/edits/git mutations.
- **Inputs read**: 13-01-CONTRACT.md, 13-01-PLAN.md, contract-cited crate sources.
  No configs/secrets/env/token material. No commits, no pushes.
- **Run logs**: `arch-review-stream.jsonl` (full event stream),
  `arch-review-run{,2,3}.log` (failed harnessed attempts),
  `arch-review-stderr{,2}.log`, `arch-review-result.txt` (verbatim result),
  `/tmp/arch-review-prompt{,2}.txt` (prompts).
- **Status**: review EXECUTED; findings NOT yet adjudicated — phase not marked
  accepted/complete pending lead review. No contract edits made from these findings.

---

工具：Read / Grep / Glob / Agent(Explore ×2)（只读，无写入）。

# Phase 13 设计契约架构评审（gstack `/plan-eng-review` 口径，单遍非交互）

评审对象：`.planning/phases/13-admin-console-contract/13-01-CONTRACT.md`（v2）+ `13-01-PLAN.md`。所有结论均已回到 workspace 源码核对。

**总体判断**：契约的骨架（typed management permission、desired/applied 分离、单写权威、opaque credential alias、egress ownership-neutral）方向正确，v2 已修掉 v1 的几处硬伤。但有 4 个 blocker 级问题会在 Phase 14 实现时直接变成不可实现的规格或安全洞，其余为 major/minor。**不建议按当前文本进入实现**。

---

## BLOCKER

### B-1 §5.2 委托上限只覆盖 management 权限，业务授权可绕过（自我提权）
§5.2 规定「apply 的 diff 若授予了超出 actor 当前 delegable authority 的 permission 或 resource selector 即 `DELEGATION_DENIED`」。但 `Role` 同时承载业务授权（`ir/scope.rs:22-42`：`object_types` / `actions` / `sql_levels` / `l2` / `toolsets`）。一个只持有 `access.scope` 的 actor，可以在同一个 `access.scope.apply` 里把 `objectTypes.Flight.properties` 扩到全字段、把 `actions` 加上别的 action type——这些**不是 management permission**，不进入上限比较，直接放行。§5.2 只用一句「不能通过编辑依赖自身授权的 business criteria / ontology 定义间接提权」承认了这个方向，但没有给机制；而 ontology 定义在 Phase 16 由 console 发布（§1.2 ontology-def），持有 `ontology.write` 的 actor 可以改 `submissionCriteria` 扩大自己的可见行。

**建议（opinionated）**：把委托上限扩成**双轨**——(a) management permission + resource selector；(b) 业务授权子集（object type / property allow-list / action / sql level / l2 / toolset），按「结果角色集合不得超出 actor 自身业务 scope 的并集」判定。再加一条硬规则：**任何会改变 actor 自身授权所依赖的语义的动作（ontology criteria、profile 列/collation）只能由 trust-root CLI 发布**，API 侧一律拒绝。两条都写进 §5.2，否则 CON-01「不能自我提权」在 Phase 15/16 不成立。

### B-2 §2.3/§5.3 wildcard 与「精确 selector」不可组合，wildcard 成为无限委托原语
§2.3 规定 `resources` 只允许精确 selector，wildcard 仅作为 ops 显式授予的 `"*"`。但 §5.2 的上限判定是「授予的 selector 必须落在 actor 的 delegable authority 内」。若 actor 持有 `source.write` + `resources:["*"]`，那么：(a) actor 能否把 `"*"` 委托出去？若能，ops 给一个用户的通配权瞬间变成对全员的通配权；(b) actor 能否委托 `source:db-*` 这种前缀 selector？§2.3 说「never derived by prefix magic」，那就是不能——于是持有通配的 actor **无法委托任何东西**（除 `"*"` 本身）。两种解读都不可接受，契约没选。

**建议**：明确写死两条——(1) wildcard grant **不可委托**（delegation 时 actor 的 wildcard 不计入可委托集合）；(2) delegated grant 只允许精确 selector，且必须逐字等于 actor 持有的某个精确 selector。同时给 wildcard 定义「被授予 wildcard 的主体，其委派上限退化为该 wildcard 覆盖的具体资源全集在 actor 名下的实际持有集」。这需要 §5.2 加一段 selector 代数（至少：exact ⊆ exact、exact ⊆ wildcard、wildcard ⊄ wildcard 除非逐字相等）。

### B-3 §3.3 单进程 lease 的「同类锁」依据不成立，且 SQLite/PG 行为未区分
§3.3 写「single active `serve` process fenced by an exclusive lease（same class of advisory lock `scope_apply` already uses）」。核对源码：`scope_apply` 用的是 **事务级** `pg_advisory_xact_lock`（`scope_store.rs:510` → `sql_exit.rs:504-514`），只在事务期间互斥，**不是进程 lease**；SQLite 侧根本没有 advisory lock，靠 `BEGIN IMMEDIATE`（`sql_exit.rs:63-79`）。而 `EditStore::open` 完全不排他（`store.rs:188-233`，pool 5 连接），仓库里唯一的 lease 机制是 webhook outbox 的 `lease_owner`/`lease_until`（`migrations/sqlite/0004_action.sql:26-27`）。所以「exclusive lease」是**全新机制**，不是复用。

这带来三个未定义语义：(a) 崩溃后 lease 残留由谁打破（超时？运维 CLI？）；(b) SQLite 部署用什么等价物（文件锁？DB 行 + `BEGIN IMMEDIATE`？），契约全文没区分 SQLite 与 PG，但项目两条线都在支持；(c) lease 与 §3.3 epoch 的关系——epoch 是「运行实例标识」，lease 是「互斥」，两者谁生成 epoch、lease 抢占后 epoch 如何失效。

**建议**：§3.3 明确 lease 机制为新增表（如 `of_runtime_lease(owner_id, epoch, acquired_at, renewed_at, expires_at)`）+ 续租心跳 + 到期抢占 + 抢占即轮换 epoch，并给出 SQLite/PG 各自的落地方式（PG 用 `pg_try_advisory_lock` + lease 行，SQLite 用 lease 行 + `BEGIN IMMEDIATE`）。否则「重启时按 applied spec 重建」这条主路径在双实例下没有保护。

### B-4 §6.6 组信息快照是本契约最大的安全面，且替代方案更优（但契约没比较）
§6.6 要把 `groups`/`attrs` **落库**（加密、短 TTL），这与 `principal.rs:45-46`「Group membership is never stored」以及 ADR-0018 的 D-02 直接冲突，契约自己也标了 pending ADR。风险不止「违背旧决策」：

1. **陈旧授权窗口同时覆盖业务数据**：§6.4 明确「decrypt snapshot → reconstruct Principal → fresh scope compile」，所以 15 分钟内的组变更会让**业务行可见性**也滞留 15 分钟。管理权限滞留可以接受，业务数据滞留通常不可接受（把人从财务组移除后仍能读 15 分钟）。
2. **快照加密密钥成为高价值资产**：解密密钥一失，所有会话快照全量泄露，且快照等价于「该主体在该时刻的全部组身份」。§6.4 只写「key stays in the ops trust root, never in the request path」，没说它与 `server_key`（版本令牌 HMAC 用，`ADR-0018`）是否同源、是否可轮换。
3. **契约没写「不复用既有键」**：`VersionTokenCodec`/query signing key 已存在（`config.rs:65-70` `QueryConfig.signing_key_file`）。如果快照复用同一把 key，一次泄漏同时打穿会话、版本令牌与查询签名。

**我的推荐（opinionated）**：优先选 **stateless 方案**——登录成功后服务端不存组，只把「已验证的 ID token（含 groups/attrs claim）」用服务器密钥加密后放进 `__Host-of_session` cookie；每个请求解密后用**已存在的 JWKS 缓存**重新验签/验 `iss`/`aud`/`exp`/`nonce`，再 `principal_from_claims`。这样：(a) 服务端**不存组**，ADR 不必破；(b) 新鲜度由 IdP 的 ID token 生命周期决定，而不是服务端自设的 15 分钟；(c) 撤销由 session-id deny-list 保证（logout/revoke 只加 deny-list，不需要存快照）。代价：cookie 变大、每请求一次验签（JWKS 已缓存，成本可忽略）、跨实例撤销需要共享存储。若坚持 §6.6 方案，则必须在契约里补齐：与 `server_key` 分离的独立密钥 + 轮换方案、快照的加密算法与 AAD（绑定 session_id）、组变更对**业务 scope** 的最大滞留窗口上限（建议 ≤ 5 分钟或改为「管理授权走 IdP 实时校验，业务授权走快照」的分层）、以及 ADR 的具体结论。

---

## MAJOR

### M-1 §1.4 / §0「404 = 无 admin surface」缺可计算定义，且与既有 403 语义冲突
「authenticated but lacks the admin surface grant → 404」中的 "admin surface grant" 在 §5.1 权限表里**不存在对应 permission id**。按域判定（持有任一 `source.*` 即算进入 source 域）还是按全局判定（持有任一 management permission 即算），契约没写。两种读法的可枚举性差别很大：按域的话，持 `source.read` 的调用者能通过 403/404 差异探测出 admin API 存在（域内枚举）。同时要注意既有行为：业务 action 越权今天返回 **404**（`error.rs` 的 `action_status` 把 `ScopeDenied` 映射到 404），而契约给 admin API 定的是 403——两条规则并存没问题，但要写明「admin 域采用 403，业务域沿用 404」，否则实现者会照抄既有映射。

**建议**：在 §1.4 加一行可计算定义（例如「surface = 至少持有一项 management permission；域内判定按 domain 前缀」），并补一条「同一 domain 内缺操作 → 403，跨 domain → 404」的规则。

### M-2 §1.2 audit 域直接暴露 `of_edit_log`，会绕过业务 scope 泄露业务数据
§1.2 说 audit 域只读覆盖 `of_admin_audit`、`of_edit_log`、`of_read_audit`、`of_action_command`。但 `of_edit_log_entry.payload` 与 `of_edit_history.snapshot` 存的是**业务对象属性值的 JSON**（`migrations/sqlite/0002_edit_log.sql:18-40`），`of_edit_log.params` 存 action 入参。给一个只有 `audit.read` 的安全审计员开放原样读取，等于给他全部业务行的历史值——完全绕过 row filter / column allow-list（ADR-0018 的整个行/列安全模型在这条读路径上失效）。`of_read_audit` 是纯元数据，没这个问题。

**建议**：audit 域读 `of_edit_log*` 时必须做**列/值脱敏**（只出 type_name/pk/op/actor/时间，payload 只出属性名不取值），或要求读者同时持有对应 object type 的业务 scope。同时在 §7.4 redaction contract 里补上这条（现在只覆盖凭据）。

### M-3 §5.2/§4.2 依赖的「authority revision」在系统里不存在，也无定义
`AUTHORITY_CHANGED`（§1.4）、§5.2 的「authority revision changed between plan and apply」、§4.2 import plan token 绑定「caller's authority revision」——三处依赖一个**从未定义**的概念。核对 `of_role` / `of_role_binding` / `of_admin_audit` 三张表（`migrations/sqlite/0003_scope.sql:16-38`）：只有 `content_hash`、`applied_at`，没有单调递增的 revision；`scope_store.rs` 全文没有任何 authority/revision 概念（`actor` 只是个自由字符串，写进审计列，不做任何授权判断）。

**建议**：把 authority revision 定义为一个**全局单调计数器**（`of_authority_revision(id=1, revision)`，任何 role/binding/管理授权变更时 +1），plan 与 apply 都携带它，apply 在事务内比对不一致即 `AUTHORITY_CHANGED`。否则 §5.2 的事务内重算与 §4.2 的 plan token 都只是概念。

### M-4 §5.2 与既有 `scope_apply` 语义冲突：CLI 是全量同步，console 必须能局部改
`scope_apply` 是**全量同步**：desired 里没有的 role/binding 会被删除（`scope_store.rs` 的 `apply_in` 删 removed roles/bindings；`docs/scope.md:196` 明写「全量同步……空目录会删除全部 role 与绑定」）。§1.2 说 console 的 `access.scope.apply`「reuses `scope_plan`/`scope_apply` hash-checked semantics」——若 console 直接调用它而只传被编辑的那个 role，**其余全部 role 会被删光**。契约必须写死：console 侧是 read-modify-write **全量 scope set**（读当前 `load_scope` → 改一处 → 对全量 set 做 plan/apply），靠 plan hash 兜住并发（`scope_apply` 事务内重算 hash 比对，`scope_store.rs:515-521`）。这条是实现级陷阱，不写死极易误删生产角色。

同时：`scope_apply` 的 plan hash（`scope_store.rs:399`）覆盖 `before_hash`/`after_hash`/`indexDdl`，是**全 scope 状态**的哈希——console 的局部编辑要拿这个 hash 做 plan token，就必须先读全量再算，实现成本要写进 B1 的工作量。

### M-5 §5.2/§5.3 的委托与锁存判定与既有「scope 文档是唯一真相」冲突（且触发源码守卫测试）
`docs/scope.md:212` 明确：「role 与绑定只能经 `scope apply` 修改：storage 里只有 `scope_store` 模块写这几张表，**源码守卫测试 `scope_tables_written_only_by_scope_store` 强制**」；该测试（`crates/ontoforge-storage/tests/scope_store.rs:500-506`）断言 `of_role`/`of_role_binding`/`of_admin_audit` 三个表名**只出现在 `scope_store.rs` 一个文件里**。

§2.6 计划「`of_admin_audit` 表 additively 演化」并由管理 Action 写入审计行——只要管理写入代码不落在 `scope_store.rs`（几乎必然是 `admin_store.rs` 之类新文件），**这个守卫测试立刻红**。同时 §5.2 说 console 侧可管理全部 role/binding，与 docs/scope.md「Phase 7 REST 管理端对 role 只读」的既有结论相冲突，需要同步改文档 + 可能改守卫测试的白名单。

**建议**：契约显式写死两条落点——(a) role/binding 的**唯一写入口仍是 `scope_store`**（console 只能调 `scope_apply`，不得自建 SQL）；(b) 管理审计写入要么放在 `scope_store.rs` 内（保持守卫测试绿），要么**显式修改守卫测试**并在契约里说明白名单从 `["scope_store.rs"]` 扩到 `["scope_store.rs","admin_store.rs"]`——这是有意为之的架构变更，不该留给实现期临场决定。

### M-6 §2.3 `Role.management` 会改写既有 role 的 content_hash，制造全量「幽灵 diff」
`of_role.content_hash = fnv1a64_hex(ir_json)`（`scope_store.rs:241`），scope 全局 hash 也是对 `(name, content_hash)` 排序后计算（`scope_store.rs:251-259`）。`Role` 带 `#[serde(deny_unknown_fields)]`（`ir/scope.rs:21`），新增 `management: Vec<ManagementGrant>` 后：

- 若不标 `skip_serializing_if = "Vec::is_empty"`，每个既有 role 的 `ir_json` 都多出 `"management":[]` → content_hash 全变 → 升级后第一次 `scope plan` 把**所有** role 报成 changed，运维看到全量漂移。
- 反向也成立：contract §8 S-02 要求「Role without management 编译为空授予」——这条要靠 `#[serde(default)]` + 不参与 hash 表达。

**建议**：契约 §2.3 的 proposed schema 明确写成 `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub management: Vec<ManagementGrant>`，并加一句「既有 role 的 content_hash 在升级后保持不变」。

### M-7 §2.3 `Role` 的 `deny_unknown_fields` 造成二进制回滚断裂
新版本写出的 `ir_json` 含 `management` 键；旧二进制 `load_scope` 反序列化 `Role` 时因 `deny_unknown_fields`（`ir/scope.rs:21`）**整份 scope 加载失败**。回滚 = 服务起不来。同一问题也影响 `schemas/ontoforge-scope.schema.json`（公开 schema 变更）与任何用旧 schema 校验新 role 文件的下游。

**建议**：要么给 scope 文档加格式版本（`scopeFormatVersion`，旧版本遇到未知版本明确报错而不是 serde 崩溃），要么把 management 授权**不放进 role 文档**（独立 `of_role_management` 表），换回可回滚的存储形态。这是需要用户拍板的形态选择（也影响 §5.2 的 diff 语义）。

### M-8 §3.2/§3.5 apply 状态机：并发 apply 与 disable 的状态不自洽
两个具体不自洽：

1. **晚到的 apply 观测**：§3.3.4 规定「同 epoch 内观测还要比对 desired_revision：rev N 的迟到 apply 不能盖过已提交的 rev N+1」。但运行时**确实正在跑 rev N**（apply 成功装上了），而 `applied_revision` 只能停在 N-1——模型无法表达「跑的是 N、期望是 N+1」。契约只禁止了「盖过」，没规定「迟到 apply 完成后必须重新收敛到当前 desired」。修法：**按 resource key 单飞（single-flight）串行 apply**，一个资源同时只有一个 apply 在跑；apply 完成后一律对当前 desired_revision 再收敛一次。
2. **disable 后 `apply_state` 永久 pending**：§3.5 写「apply_state 保持 pending 直到资源完全停止」，§3.1 又说 pending = 期望 spec 未装好。于是「已成功禁用」的资源永远显示 pending，且 `applied_revision == desired_revision`（§3.5：排空完成后 applied spec 被禁用态替换）。这与 §1.3 信封里 `applyState` 的语义直接冲突，UI 上一个成功的禁用会一直显示 pending。

**建议**：把「排空中/已停」从 apply_state 里挪出去——要么加 `stopping`/`stopped` 状态，要么 enable/disable 不进 apply_state，而由 spec 内的 `enabled` 字段 + `health=unavailable` 表达。契约 §3.5 要给出一句可判定的状态映射。

### M-9 §3.1/§3.2/§3.3 的 apply 执行主体与恢复路径没定
契约说 apply = 「rebuild/swap the engine or pool behind a registry keyed by source name」，但没说**谁执行**：server 进程内的后台 reconciler？还是像 webhook-worker 那样的独立进程（§3.3 承认 webhook-worker 是独立 observer）？跨进程时，「apply 完成」的观测由谁写回同一张表？另外 §3.3 的 boot 恢复只覆盖「重启后重建 + 有界 reconcile」，没有覆盖「apply 途中进程被杀」——`apply_state` 会永久停在 `applying`，boot 流程必须显式把陈旧的 `applying` 行重置为 `pending` 再 reconcile，这条现在没写。

### M-10 §1.2 `ops.outbox.retry` 与既有 `of_action_command` 幂等模型不一致
§2.4 规定管理命令幂等键是 **principal + action + commandId**（新表 `of_admin_command`），而既有业务命令是 **(principal_id, command_id)** 主键、`action` 只是普通列、`request_hash` + `action_def_hash` + `expires_at`（`migrations/sqlite/0004_action.sql:4-16`）。两套幂等键并存的后果：同一个 commandId 在业务路径与管理路径互不冲突，客户端复用 ULID 时不会撞；但 ADR-0018 定的「作用域=主体」语义被悄悄改窄成「主体+动作」，契约没解释为什么，也没有任何迁移/兼容说明。

**建议**：要么 `of_admin_command` 沿用 `(principal_id, command_id)` 主键 + `request_hash` + `expires_at`（与既有完全同构，ADR-0018 无需改动），要么在契约里写明「admin 路径按 action 再分域」的理由与迁移影响。

### M-11 §2.4 幂等记录无保留期/无过期语义，重放保证会静默失效
`of_action_command` 有 `expires_at` + `of_ix_action_command_expiry`（`0004_action.sql:16-18`）。§2.4 新表 `of_admin_command` 没提 `expires_at`、没提保留期、没提回收；§9.3 只把 **audit** 保留期推迟到 Phase 17。命令行过期后，同 commandId 会被当成新命令重放 → 外部副作用（发 webhook、改 source）重复执行，而 §2.4 承诺的「同 id 同 hash → 返回存档 receipt」悄悄消失。

**建议**：§2.4/§9 补 `of_admin_command.expires_at` + 保留期（建议与业务一致 7 天）+ 过期后同 id 同 hash 的行为定义（建议返回 `COMMAND_ID_EXPIRED` 409，而不是静默重放）。

### M-12 §1.3 / §0 invariant 5 的「十进制字符串」与既有 SDK 编解码约定冲突
契约 invariant 5 写「public wire types use decimal strings for all i64/u64 revision/id/seq fields … 复用既有 SDK codec convention」。核对既有约定：**不是字符串**。TS SDK 用 `JSON.parse` reviver 把整数 token 无损转成 `BigInt`（`clients/typescript/src/codec.ts:64-74`），并要求运行时支持 BigInt（`assertLosslessRuntime`）；生成的类型是 `logSeq: bigint` / `versionAfter: bigint`（`clients/typescript/src/generated.ts:156,212`）；Rust `dto::ActionReceipt.log_seq` 是 `i64`（`crates/ontoforge-api/src/dto.rs:372`）。若 admin DTO 改用 `"7"` 字符串，就等于在同一套 wire 上开第二种整数表示，SDK 需要第二条解码路径，且现有 `responseField(x,'bigint')` 校验（`index.ts:96,104`）不适用。

**建议**：删掉 invariant 5 的字符串要求，统一沿用「JSON 整数 + 无损 BigInt」既有约定；若确实要字符串，那是 wire 格式破坏性变更，需要版本号 + 双写双读过渡期，属于独立决策。

### M-13 §1.4 / §0 invariant 4 的错误信封字段拼写与仓库现状不一致
invariant 4 写 `{ code, apiName, request_id, parameterErrors?, message? }`。仓库里存在**两种**错误体：`error::wire` 手搓 JSON，键是 `request_id`（`crates/ontoforge-server/src/error.rs:15-21`）；`dto::ErrorEnvelope` 是 `rename_all="camelCase"`，序列化成 `requestId`（`dto.rs:255-265`）。Rust client 被迫两者都收（`crates/ontoforge-client/src/lib.rs:289-292`），TS 侧类型只声明 `request_id`（`generated.ts:221`）。契约同时点名「existing `ErrorEnvelope`」又写了 snake_case 的 `request_id`，实现者会写出第三种拼法。

**建议**：契约明确：admin 端点一律走 `error::wire` 形态（`request_id`），与 TS 类型与 OpenAPI 一致；或统一改成 `requestId` 并同步改 `dto.rs` + TS 生成类型（会动到所有既有响应，不建议在 Phase 13 做）。另注：`ErrorEnvelope` 的 code 是自由字符串（`dto.rs:257`），无枚举，所以新增 code 不破坏 SDK；但 TS SDK 若有 code 联合类型需同步。

### M-14 §6.4 新增 `x-of-impersonate` 到伪造头黑名单，但这个能力全文无定义
`has_forged_context` 现在只拒 `x-principal`/`x-roles`/`x-scope`/`x-limits`（`crates/ontoforge-server/src/context.rs:461-465`）。§6.4 说「the list gains `x-of-impersonate`」——但契约没有任何地方定义 impersonation 语义：谁能用（§5.1 权限表里没有对应 permission）、审计怎么记（§2.6 的 `of_admin_audit` 渲染规则没提）、越权时返回什么码。仓库里现存的 impersonation 是 Trino 侧的 `X-Trino-User` 透传（`docs/designs/trino-engine-sql-tiers.md:140`），且明确是 opt-in/后续评估，与此无关。

**建议**：要么从 §6.4 删掉这一句（Phase 13 不引入 impersonation），要么单列一节定义：专属 permission、审计必填字段、被 impersonate 者的授权如何计算、禁止链式。凭一句「加入黑名单」把一个越权原语加进信任边界，是评审里最容易被漏掉的洞。

### M-15 §2.6 `of_admin_audit` 的行粒度与既有语义冲突
既有 `of_admin_audit` 每次 **scope apply 写一行**，`plan_json` 存整个 `ScopePlan`、`before_hash`/`after_hash` 是 scope 内容哈希、`action` 只有一个取值 `"scope.apply"`（`scope_store.rs:40,637-668`）。§2.4/§2.6 要求「每个已提交的管理 action 追加一条 `of_admin_audit`」——即行粒度变成「每命令一行」，而 `plan_json`/`before_hash`/`after_hash` 对一个 source 更新动作没有定义（before/after hash 是什么 spec 的 hash？plan_json 放什么？）。契约没写这三个既有 NOT NULL 列在管理动作行里填什么。

**建议**：§2.6 给出管理审计行的字段映射（例如 `plan_json` = 该命令的规范化请求摘要、`before_hash`/`after_hash` = 目标资源的 spec hash），或明确新表 `of_admin_command`/`of_admin_resource_audit` 分工并在 §2.6 选一个（当前 §2.6 已排除 audit2，方向对，但缺字段映射）。

---

## MINOR

- **m-1 §1.1 `REST_ROUTE_PATHS` 已被证明是「文档性常量」而非路由真相源**：它连 `/api/actions/{action}` 都没收录（`crates/ontoforge-server/src/lib.rs:81-86`；`.planning/milestones/v1.0-audit/INTEGRATION.md:79` 明确「实际 router 是真相源」）。契约 §1.1 说「extend REST_ROUTE_PATHS or a sibling const」——建议直接写「不依赖该常量」，避免把它误当 allowlist（若有人把它当 allowlist 反而是好事，但语义要写清）。
- **m-2 §2.1/§2.4 「reuses, not forks」被高估**：既有 `ActionRequest` 是 `{action, command_id, items[{params, expected_versions}]}`（`crates/ontoforge-action/src/lib.rs:43-57`），契约的管理信封是 `{commandId, validateOnly, expectedRevision, params}`——形状不同。真正可复用的是 admission/limits/错误映射/审计模式，执行路径是新写的。契约应把这句改成「复用 admission/限额/错误映射模式，执行路径新写」，否则实现者会去找一个不存在的共享管线。
- **m-3 §2.4 未复用既有命令必填校验**：业务路径对非 dry-run 强制 `command_id` 非空（`ActionError::MissingCommandId`，`ontoforge-action/src/lib.rs:105-106`；映射 400 `MISSING_COMMAND_ID`）。管理路径的 `commandId` 是否同样必填、是否同样有 `MISSING_COMMAND_ID` 码，契约没写。
- **m-4 §2.4 CAS 用 `desired_revision` 裸 i64**：可以，但既有版本令牌是 HMAC 不可枚举的（ADR-0018）。`expectedRevision` 变成可枚举整数后，攻击者可以靠 409 差分探测别的客户端改到了第几版——影响很小，但值得在 §2.4 记一句「revision 序号不承载保密语义，不得据此推断资源存在性」。
- **m-5 §3.3 「Latest authority/safety policy overrides the applied fallback」缺机制**：回落到旧 applied spec 时，如何保证「最新 egress 策略 / credential policy」仍然生效？§7.3 的 egress 检查在 apply/test/连接三处都有，但**回落到旧 applied spec 的那一次启动**是否也会跑 egress 检查，契约没写。
- **m-6 §4.1「one write authority always」与实现机制不符**：运维在 API 之外改 TOML 是常态，§4.2 自己也承认「不是对着任意外部文件编辑的原子保证」，只靠维护窗口。措辞应改成「at most one authority is *observed* at boot / at activation checkpoints」。
- **m-7 §4.1 缺少 file/managed 键冲突的运行时兜底**：只说 serve 启动 fail fast。运行期运维手改了 TOML 造成双权威时，没有定义行为（§4.2 只覆盖 import 激活那一刻）。建议补：运行时以 boot 时快照为准 + drift 检测告警（仓库已有 `drift.rs` / `DriftView` 可复用）。
- **m-8 §4.3 反向迁移（managed → file）没有可执行的工具路径**：契约说「operator removes the managed row via ops tooling」，但 §6.7 只定义了 `admin bootstrap` 一个新 CLI，且 §2.5 禁止任何强制破坏性删除（`DESTRUCTIVE_BLOCKED` 无 override）。那么「谁、用什么命令删掉受管行」是空的。要么补一个 ops CLI（`ontoforge admin disown --resource ...`），要么明确反向迁移只能通过 API 的 delete（且受 §2.5 硬阻断约束）。
- **m-9 §4.2 import 的「signed plan token」缺密钥与算法定义**：用哪把 key（新增专用签名 key？还是复用 server_key？）没写。若复用 server_key，等于把「导入授权」和「版本令牌/查询签名」绑在一起（见 B-4.3）。
- **m-10 §5.1 权限表与 §5.3 的关系没写死**：`access.scope` 被标为 delegable，但 `ownership.manage`（§5.1）写着「import confirm only」，两者在 §5.2 的上限比较里是否同属「可委托」没说。另外 `session.revoke` 是否可委托也未定义（默认应不可）。
- **m-11 §5.3「enabled DIRECT-principal」在今天不可计算**：`of_user` 只有 `principal_id/issuer/subject/created_at/last_login_at`（`0003_scope.sql:8-14`），没有 disabled/status 列；所以「enabled」当前只能隐含为「有直接 binding 且角色非空」。契约要把这个谓词写死（例如：直接 `Subject::User` binding + 角色含 `access.scope` 类管理授权 + 用户未禁用），否则 `ADMIN_LOCKOUT` 的判定无法实现或会误判。
- **m-12 §6.2 discovery 语义自相矛盾**：写「authorization endpoint from TRUSTED CONFIGURED discovery metadata」又写「discovery document fetched from the configured issuer only」。仓库里今天**没有任何 discovery 抓取**（`authn/oidc.rs` 只有配置化的 `jwks_uri`），所以这是新代码 + 新失败模式（IdP discovery 不可达时服务起不来还是降级？）+ 新 SSRF 面（issuer 由 ops 配置，可控但要过 egress 策略）。建议二选一并写死：要么 discovery 端点**写死在 TOML**（不抓取，最简单、可离线启动），要么抓取并规定缓存与失败策略。
- **m-13 §6.2 token endpoint 交换需要新增 HTTP 客户端与 client_secret**：`authn/oidc.rs` 现在唯一的 HTTP 客户端是 JWKS 抓取（`oidc.rs:64-77`），代码交换、refresh、revocation 全无。契约 §6.2/§6.3 提到「client_secret via resolve_secret」与「15 分钟后需重新认证」，但**没有 refresh token 流程**——每 15 分钟强制走一次完整 auth-code 重新登录（浏览器跳转），UX 上是硬伤。建议要么在契约里写明「无 refresh、15 分钟重新走 auth-code（带 IdP session cookie 时静默）」，要么把 refresh token 也纳入 §6.6 的存储与撤销设计。
- **m-14 §6.3/§6.5 的 dev 交互没闭环**：§6.5 说「Console browser login is unavailable for dev flows」，那开发期 console 怎么登录？若 console 在 dev 下完全不可用，Phase 14 的开发迭代就缺一条主路径。建议补：dev 下允许 `DevMode` 签发的 dev token 以 cookie 方式登录（并明确 dev 模式下 CSRF/Origin 规则不变），或明确 console 只在非 dev 启用并接受该限制。
- **m-15 §6.4 的 Origin 检查与 bearer 客户端的关系没写**：CSRF/Origin 只对 cookie 认证生效（对，否则 CLI/SDK 全挂）。契约写的是「all cookie-authenticated mutations」，方向对，但建议同时写明「bearer 请求不要求 Origin，也不要求 X-Of-Csrf」，否则实现者容易全量要求。
- **m-16 §6.4 CSRF token 由 `HMAC(server_key, session_id)` 派生**：一个 CSRF token 覆盖所有 mutation 是可以的，但常量时间比较 + 派生自同一把 server_key，会与版本令牌/查询签名共用密钥（见 B-4.3）。建议用独立的 hmac key。
- **m-17 §7.3 egress 模块与既有 `WebhookConfig::new` 校验是两层**：契约说后者是 floor，但没说重复校验谁负责、错误码怎么统一（`EGRESS_DENIED` vs 现有 `WebhookError::Config`）。另外 egress 检查在「DNS 解析后 pin IP」对 PG（TCP + TLS）需要自定义 connector 级别实现，reqwest 只覆盖 HTTP 一侧；契约应说明 PG 侧的 pin 机制（`sqlx` 的 `connect` hook / `Host` 解析）。
- **m-18 §9.2「one additive migration」与仓库双方言要求不符**：`sqlx::migrate!` 分别加载 `migrations/sqlite` 与 `migrations/postgres`（`store.rs:213,327`），每个逻辑迁移必须写两份文件且编号对齐。另外 SQLite 没有 `ALTER TABLE ... ADD COLUMN IF NOT EXISTS` 的幂等写法差异，PG 有；契约说「the concrete number is checked at implementation」可以，但应写明「一次逻辑迁移 = sqlite + postgres 两份文件」。
- **m-19 §8 S-06/S-19 依赖未定义的「并发相同提交折叠为一条」**：SQLite 的 `BEGIN IMMEDIATE` 天然串行，PG 需要 `of_admin_command` 上的唯一键 + `ON CONFLICT` 处理；契约写「unique key + tx」是对的，但要补「PG 上并发插入冲突方必须重读已存在行并返回其 receipt，而不是报错」。
- **m-20 §7.1 credential alias 落哪张表**：契约说「aliases are metadata rows at most」，暗示新建表；而 §7.1 又说 alias 注册在 `[admin.credentials]` TOML（ops 拥有）。那到底需不需要 DB 表？（如果 alias 只存在于 TOML，就不需要新表，但 `GET /api/admin/credentials` 的枚举与「unauthorized alias 不可枚举」要求 alias id 与授权有映射关系 → 需要一张表或需要「alias → resource 授权」来自 role grant）。这一条与 §2.3 的 `credential.use` joint check 设计直接相关，契约需要说清 alias 的真值来源与授权映射的存储位置。

---

## 未决问题（需要拍板，不是实现细节）

1. **§6.6 身份持久化**：接受 pending ADR + 服务端快照，还是改走 stateless（cookie 内加密 ID token、每请求重验）？这决定 B-4 全部子项，也决定 §6.3 的 session 表结构与 §9 的门禁范围。**建议 stateless**。
2. **§5.2 委托上限的域**：只管 management 权限，还是同时管业务授权子集？后者是 B-1 的修复方向，但会让 scope diff 检查复杂一个量级。
3. **§2.3 `Role.management` 的存储形态**：放 role 文档（`ir_json`）还是独立表？前者简单、但带 hash 幽灵 diff（M-6）与回滚断裂（M-7）；后者要多一套 diff 语义。**建议放 role 文档 + `skip_serializing_if` + scope 文档加格式版本**，回滚断裂用「scope 格式版本不认识就明确报错」兜。
4. **§2.6 审计落点**：管理审计写进 `scope_store.rs`（守卫测试保持绿，模块变胖）还是扩守卫测试白名单到新 `admin_store.rs`？这是有意的架构变更，应在契约里定，别留到 Phase 15。
5. **§3.3 lease 机制**：新建 `of_runtime_lease` 表 + 心跳 + 抢占，还是复用 webhook outbox 的 lease 形态？SQLite 侧的等价物是什么？
6. **§1.3 wire 整数约定**：沿用 JSON 整数 + BigInt（M-12 推荐），还是真的切十进制字符串（破坏性变更）？
7. **§6.4 `x-of-impersonate`**：Phase 13 引入还是删掉（M-14）？
8. **§4.3 反向迁移的 ops 工具**：新增 CLI 子命令，还是允许 API delete？

---

## 需要补的测试（对 §8 场景表的增量）

现表 S-01..S-20 覆盖不到本次发现的洞，建议追加：

- S-21 业务授权绕过：actor 只有 `access.scope`，尝试给自己扩 `objectTypes` / `actions` → 必须 `DELEGATION_DENIED`（覆盖 B-1）。
- S-22 wildcard 不可委托：持 `resources:["*"]` 的 actor 委托 `"*"` 或 `source:db-*` → 拒绝（B-2）。
- S-23 审计读脱敏：`audit.read` 读 `of_edit_log_entry.payload` 不含任何业务属性值（M-2）。
- S-24 role hash 稳定：升级前后同一 role 的 `content_hash` 相同，`scope plan` 不报漂移（M-6）。
- S-25 scope 回滚：旧二进制读含 `management` 的 `ir_json` → 明确报错而非 serde panic（M-7）。
- S-26 apply 单飞：同一资源 rev N 与 rev N+1 并发 apply → 收敛后 `applied_revision` == desired 且运行时版本一致（M-8）。
- S-27 disable 终态：禁用完成后 `apply_state` 不是 `pending`（M-8）。
- S-28 幂等过期：命令行过期后同 commandId 重放 → `COMMAND_ID_EXPIRED`，不重复副作用（M-11）。
- S-29 双权威运行期：启动后运维手改 TOML 造成双权威 → 有明确告警/行为（M-7 minor 项）。
- S-30 lease 抢占：进程被 kill 后 lease 到期 → 新实例接管并轮换 epoch，旧 epoch 观测被拒（M-9/B-3）。

---

## 复核结论

§3（desired/applied/epoch）概念设计质量最高；§7（credential alias + ownership-neutral egress）方向正确；§1 的错误分类与「无明文密钥」纪律站得住。问题集中在**安全语义没有落到可实现的判定式**（委托上限、通配符、authority revision、lease）、**与既有系统约定冲突**（scope_apply 全量同步、守卫测试、SDK 整数约定、role hash）、以及**两个凭空引入的概念**（x-of-impersonate、服务端组快照）没有比较替代方案。

按 gstack 口径，这属于「结构对了、但几个决定还没定就锁不住实现」的状态：B-1/B-2/B-3 属安全语义缺口，B-4 属需要重新做一次取舍的架构选择，不能带着「pending」进入 Phase 14 实现——否则 Phase 14/15 会在这些点上各自发挥，返工面覆盖整个管理面。

VERDICT: APPROVE_WITH_CHANGES