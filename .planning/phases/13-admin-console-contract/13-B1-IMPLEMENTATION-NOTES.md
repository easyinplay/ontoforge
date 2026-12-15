# B1 实施笔记（草稿 — 方案待第二意见确认后定稿）

日期：2026-12-14。状态：调研完成、第二意见征询中，未开始实现。
本文件只记录实施前的分析与切分草案，不是已批准的方案。

## 关键现状事实（已核实，影响迁移面）

- `of_role` 把 Role 文档存为规范化 `ir_json`（不是分列）。`Role.management`
  新字段是 schema IR 层变更，嵌在 ir_json 里，**不需要数据库迁移来承载角色授权**。
  迁移只覆盖 `of_admin_command`（新表）和 `of_admin_audit`（additive 加列）。
- `of_admin_audit` 已存在（append-only trigger，scope apply 在用）：列为
  `seq/at/actor/action/plan_json/before_hash/after_hash`。CONTRACT §2.6 要求 additive
  加 `command_id`、`resource_kind`、`resource_key`、`request_id` 四列，一律 nullable。
- `of_action_command` 幂等模式可参照：PK `(principal_id, command_id)` +
  `request_hash` + `receipt` + `expires_at`。CONTRACT §2.4 要求 `of_admin_command`
  键为 `(principal + action + command_id)`、按 canonical request hash 判定重放/冲突。
- 下一迁移号 0009（当前到 0008_user_disabled）。
- `Role` 用 `deny_unknown_fields` + `rename_all="camelCase"`，各授权字段均有
  `#[serde(default)]` —— 加 `management` 字段向后兼容。
- `names.rs` 的 `well_formed` 仅允许 ASCII 字母数字，dotted 权限名无法混入
  `Role.actions`（S-01 依据）。

## 调研结论摘要（详见 research/b1-mgmt-plane-patterns.md）

- 委托校验：K8s create/bind 时校验「委托 ⊆ 操作者当前权限」是最贴切先例，tx 内强制；
  单体控制面可砍 escalate/bind 逃逸 verb（推断）。
- 幂等：Stripe 语义确认；`(actor, action, key)` scope 适合多管理员；唯一约束兜底并发。
- CAS：resourceVersion 整数列 + `WHERE version = ?` 优于 ETag。
- 注册表：「capabilities in code, roles in rows」确认。
- 防失管：无「最后直接 admin 硬阻断」先例；Vault/Consul 实践是 break-glass 配置锚点。**分歧点**。
- 迁移：expand-only、ALTER 一律 nullable、volatile default 回填独立。

## 垂直切片草案（每片独立红绿 TDD）

1. **B1-1 `Role.management` schema + 管理编译**：Role IR 加 typed `management` 字段
   （复用 B1a `ManagementPermission`），management compiler 计算有效授权。场景 S-01/S-02/S-03。
   无 DB 迁移。最快出红绿，是其余一切的地基。
2. **B1-2 编译时动作注册表**：`ontoforge-action` 静态表（动作名 → typed 权限 + 资源类别 + 参数），
   启动时校验/同步。无独立场景，是执行管线的根。
3. **B1-3 `of_admin_command` + `of_admin_audit` additive 列（迁移 0009）**：幂等表 + 审计列。
   场景 S-06 的存储基础。
4. **B1-4 执行管线 `POST /api/admin/actions/{name}`**：admission → grant 检查 → 幂等 →
   CAS → 单 tx 提交 + 审计。场景 S-07（CAS）。
5. **B1-5 `access.scope.apply` 委托上限**：tx 内重评 actor 当前 ceiling ∩ ops ceiling，
   diff 前后，越界 `DELEGATION_DENIED`；authority revision 变化 `AUTHORITY_CHANGED`。场景 S-04。
6. **B1-6 锁定防护**：场景 S-05。形态待第二意见对齐后定（contract §5.3 硬阻断 vs
   调研建议软防护 + break-glass）。

依赖序：B1-1 → (B1-2, B1-3) → B1-4 → B1-5 → B1-6。S-16 管理半边需 B1-4 才有管理写路由。

## 待定

- 锁定防护理的形态（见下「防失管」——已定为软护栏 + CLI break-glass，待核查确认 CLI 可行后定稿）。
- 管理编译器是复用 `compile_scope` 的 role/binding 解析还是独立模块（CONTRACT §2.3 说
  「reusing the existing scope compile's role/group binding resolution … does not bypass domain types」）。
- ops-owned ceiling 的载体（trust-root 配置形态）。

## 第二意见对齐结果（2026-12-14，调研 + 匿名 agy，方向一致）

主体方向与 agy 一致：编译时注册表、`Role.management` typed 字段、幂等 `(actor+action+command_id)`、
整数版本 CAS、委托子集校验、审计 additive、无新依赖。agy 的补强（采纳，属同方向强化非分歧）：

1. **写偏斜防护（最重要）**：PG READ COMMITTED 下两个并发事务可绕过委托/防失管校验。修法——
   所有触及授权数据的事务第一条语句 `UPDATE authz_epoch SET v = v+1 RETURNING v` 作为串行化点。
   SQLite 会掩盖此问题，需加仅 PG 的并发交错测试。
2. **防失管**（负责人已拍板「软护栏 + CLI break-glass」）：根本保证是 CLI roles-as-code（信任根，
   不经 API、无法被管理动作删除）；API 路径保留窄护栏——变更后「直接 principal 绑定 + 覆盖全部
   管理权限 + selector 为 All 的 enabled principal」数为 0 则拒绝并提示用 CLI；组绑定不计入；CLI 不受限。
   **contract §5.3 的硬阻断 invariant 需相应修订**（负责人已同意改）。
3. **委托语义**：改角色要覆盖「修改前 ∪ 修改后」的变动部分（不只新增）；绑定要覆盖角色全部内容；
   委托需专门权限（子集是必要非充分）。
4. **`authz_epoch` 替代 per-principal 权限版本**：plan 记 epoch，apply 不等则计划失效；真正保证是
   「tx 内重做判定 + epoch 行锁」，epoch 比对只是更早报错。
5. **重放也要重新鉴权**：权限撤销后不应再拿到回执。
6. **参数 hash**：params 用 struct（禁止 map），hash = sha256(action ‖ schema_version ‖ serde 按声明序
   序列化的 params)；不依赖 `serde_json::Value` 键序（`preserve_order` 会被 feature 统一打开）。
7. **其它漏洞**：编辑角色放大到所有持有者；roles-as-code 与运行时 bind 的两个真相源需 `managed_by`
   归属标记；审计现有 NOT NULL 列（plan 快照/前后 hash）与管理动作无对应值——additive 加列可，但不能
   放宽既有 NOT NULL（会重建表撞 append-only trigger）；授权结果不得缓存（须每请求重算）。

agy 列了 11 项行动前待核实事实，核查完成，结果在 `research/b1-fact-check.md`。

## 核查结果的关键架构含义（2026-12-14）

**确认有利的事实**：
- 授权零缓存：bearer 与 cookie 路径都每请求重读 scope 重编译（`context.rs:430`、`cookie_auth.rs:168`、
  `decision.rs:190`），撤销近实时生效，agy 担心的「缓存架空事务内判定」不存在。代价是每请求全量
  compile，管理编译器进热路径需注意成本。
- break-glass 可行：CLI `scope apply` 无认证、只需 host + DB 凭据（`scope.rs:308-320` actor 来自环境变量）。
- PG `begin_write` 确认为 READ COMMITTED（`sql_exit.rs:70-77`）——写偏斜真实存在，`authz_epoch`
  串行化点必要。SERIALIZABLE 全仓无。
- `access.scope` 权限 id 已存在（`ir/management.rs:51-52`），可作 recovery anchor 判据。
- append-only trigger 不妨碍 `ALTER TABLE ADD COLUMN`（只在 UPDATE/DELETE/TRUNCATE 触发）；
  但 `plan_json`/`before_hash`/`after_hash` 三列在双方言都是 NOT NULL。
- `preserve_order` 全 workspace 开启——canonical hash 不能依赖 `serde_json::Value` 键序，
  必须用 struct + serde 声明序（agy 判断正确）。
- sha2 双版本并存（0.10.9 × 3 crate、0.11.1 × auth）——跨 crate 哈希一致性需统一。

**两个真相源冲突已裁决（负责人 2026-12-14）**：**运行时表分离**。运行时的角色/组绑定（UI 管理动作产生）
写独立的运行时表（或加 `managed_by` 标记）；CLI `scope apply` 的 drift 检测只管代码目录定义的那份，
不再把运行时行当 drift 删。**D-03 语义缩小为「scope apply 是 code-defined roles 的唯一写入者」**，
不再是全部授权数据的唯一写入者。break-glass 恢复（CLI 重写 All 管理员）因此不会连带冲掉运行时绑定。

**管理编译器形态已裁决（负责人 2026-12-14）**：**拼进 `compile_scope` 热路径**。管理授权求值复用现有
每请求 `compile_scope`（在其中加 management 编译），不另起独立编译器、不多一次库读。语义一致、
实现简单；代价是每请求都付 management 编译成本（即使请求不走管理面），可接受（编译本身是纯函数，
scope 规模在 v2 单体内有限）。

## 锁定的 B1 架构（2026-12-14，调研 + agy + 核查 + 负责人决策四方对齐）

1. **编译时注册表**：`ontoforge-action` 静态表，动作名 → typed 权限 + 资源类别 + params struct
   （禁止 map）。穷举 match + 一个「每个动作映射到权限、未用权限显式白名单」的测试防漂移。
2. **`Role.management`**：Role IR 加 typed 字段（复用 B1a `ManagementPermission`），嵌 ir_json 无 DB 迁移。
   selector：`Exact(key)` 或 `All`，平坦格 `All ⊒ Exact(k) ⊒ Exact(k)`；`All` 仅 CLI 可写，API 路径拒绝。
3. **管理编译**：拼进 `compile_scope`，复用 role/binding 解析，每请求随业务编译一起算有效管理授权。
   运行时绑定来自独立运行时表，与 code-defined 合并求值。
4. **执行管线**（单一咽喉点 `execute_admin_action`，CLI 与 API 同路径）：BEGIN IMMEDIATE/READ COMMITTED →
   触及授权数据先 `UPDATE authz_epoch` 串行化 → tx 内重算 actor 有效权限 → grant + selector 校验 →
   幂等 claim → 资源 CAS（version 整数列）→ 效果 → 审计 → 写回执 → COMMIT。只缓存成功；重放重新鉴权。
5. **幂等 `of_admin_command`**：PK `(actor, action, command_id)` + canonical request hash + receipt +
   expires_at。canonical hash = sha256(action ‖ schema_version ‖ serde 声明序 params)，不依赖 Value 键序。
6. **审计 `of_admin_audit`**：additive 加 `command_id`/`resource_kind`/`resource_key`/`request_id`（+ agy 建议的
   `permission_used`/`authz_epoch`/`request_hash`），一律 nullable。既有 NOT NULL 三列（plan_json/before/after_hash）
   的填充语义需在迁移设计时解决——管理动作无 scope-plan hash。
7. **委托**：改角色覆盖「修改前 ∪ 修改后」变动部分；绑定覆盖角色全部内容；需专门委托权限；`authz_epoch`
   做 plan/apply 一致性（plan 记 epoch，不等则失效）。
8. **防失管**：break-glass = CLI roles-as-code（信任根）；API 窄护栏——「直接 principal + 全管理权限 + selector All
   的 enabled principal」将降为 0 则拒绝并提示用 CLI；组绑定不计入；CLI 不受限。**contract §5.3 硬阻断需修订**。
9. **无新第三方依赖**；sha2 双版本并存需统一哈希口径。
10. **迁移 0009**：`of_admin_command` CREATE TABLE + `of_admin_audit` ADD COLUMN（nullable）+ `authz_epoch` 单行表
    + 运行时绑定表。expand-only，PG/SQLite 双方言。

**TDD**：每切片场景 RED 先行。agy 建议的首批场景见第五节；映射到 contract S-01..S-07。
**PG 写偏斜**：加仅 PG 的并发交错测试（两连接互相撤销 / 删两管理员，恰好一个失败）。
