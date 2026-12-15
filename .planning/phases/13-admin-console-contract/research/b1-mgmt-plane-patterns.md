# 管理控制面授权层：成熟系统实现模式调研

调研日期：2026-12-14。范围：只读调研，无代码改动。目标上下文：Rust workspace（axum 0.8 + sqlx 0.9 + sea-query）自托管 ontology server，需新增受保护 admin action 的管理控制面（typed management permission、delegated-administration ceiling、idempotency key、optimistic-lock CAS、audit linkage、单事务）。

## 1. Admin/management action 授权结构：哪个模型最适合「只能委托自身权限的子集，且事务内强制」

**已验证的模式：**

- **Kubernetes RBAC 在 API 层内建「防提权」规则**（即使 RBAC authorizer 未启用也生效）：创建/更新 Role 或 ClusterRole 时，操作者必须已拥有该 role 全部权限（同 scope），否则必须显式持有 `rbac.authorization.k8s.io` 上 roles/clusterroles 的 `escalate` verb；创建 RoleBinding 时同理，必须已拥有被引用 role 的全部权限，或对该 role 持有 `bind` verb。三个危险 verb（`escalate` / `bind` / `impersonate`）可用 `resourceNames` 限定到指定 role。来源：https://kubernetes.io/docs/reference/access-authn-authz/rbac/ （Privilege escalation prevention and bootstrapping）；https://kubernetes.io/docs/concepts/security/rbac-good-practices/
- **AWS IAM permission boundary** 是「最大权限天花板」而非授权本身：实体的有效权限 = identity policy ∩ permission boundary（再 ∩ SCP / session policy）。常用于委派 IAM 用户/角色创建权给开发者：他们可以建 role，但必须挂上指定 boundary，无法提权。注意：修改 boundary 本身是高权限操作，应保留给完全管理员。来源：https://docs.aws.amazon.com/IAM/latest/UserGuide/access_policies_boundaries.html ；AWS Security Blog "Delegate permission management to developers using IAM permissions boundaries"
- **Zanzibar 系（OpenFGA / SpiceDB）**：适合表达对象图上的关系授权，但 SpiceDB 明确「tuple 只能写入 relation，不能写入 permission」，delegation 需建模为可写 relation + computed permission，开销和心智成本高。来源：https://authzed.com/docs/spicedb/concepts/zanzibar ；https://openfga.dev/docs/configuration-language
- **HashiCorp Vault/Consul ACL**：policy 文档授权模型，与「子集委托」问题无直接对应机制，主要价值在 recovery 模式（见 Q5）。来源：https://developer.hashicorp.com/consul/docs/secure/acl/best-practice

**结论与推荐：** Kubernetes 的 create/bind 时校验「委托范围 ⊆ 操作者当前权限」是最贴合需求的成熟先例，且 enforcement 点就在写入路径上——正好满足「事务内强制」。对本系统推荐：management permission 为 typed enum（编译期固定集合）；admin 执行 bind/publish 类 action 时，在**同一事务内**重新加载操作者当前有效权限集合并检查 `delegated_set ⊆ actor_effective_set`；不设独立的 `escalate`/`bind` 逃逸 verb（K8s 设它们是因为多用户集群管理场景，单体控制面可以砍掉——这是有意偏离，属推断而非来源结论）。permission boundary 的「天花板」概念可吸收为：绑定时记录 ceiling snapshot，actor 后续权限收缩不自动回收已授出绑定，但新绑定一律按当前权限校验（简化语义；AWS 是持续求交，更复杂，不推荐照搬）。

## 2. Admin API 的 idempotency-key 模式

**已验证的模式（Stripe）：** 幂等层保存首次请求进入执行后的 status code + body；同 key 重放直接返回已存响应（连 500 也重放）；**同 key 但参数不同 → 报错拒绝**（原文："Keys for idempotent requests can only be used with the same parameters they were first used with"）；结果只在 endpoint 开始执行后保存，校验失败/并发冲突不落库，可安全重试；key 有 TTL（v1 24h，v2 30天）。来源：https://docs.stripe.com/api/idempotent_requests

**推荐（契合单事务语义）：** key scope = `(actor_id, action_type, key)` 三元组唯一，比 Stripe 的全局 key 更适合多管理员环境，且避免跨 action 串扰。表结构：`idempotency(actor_id, action_type, key, payload_hash, response_snapshot, action_run_id, created_at)`。语义：同 key+同 hash → 返回 receipt（含原 action_run_id，链接 audit），**不重新执行**；同 key+不同 hash → 409/422 拒绝。payload_hash 用规范化 JSON 的 SHA-256（注意参数顺序/默认值填充要先规范化，Stripe 连 metadata 差异都算不同 payload）。并发同 key 请求用唯一约束兜底：second writer 插入失败即视为重放/冲突。Kubernetes 没有等价机制（靠 resourceVersion CAS 而非幂等键），不列为先例。

## 3. 控制面资源的乐观并发：resourceVersion vs ETag

**已验证的模式：** Kubernetes `resourceVersion` 是对象 metadata 里的不透明 server 生成 token，客户端 GET 后在写请求中带回，过期写被拒返回 **HTTP 409 Conflict**；恢复路径是重新 GET、合并、重试。其值由 etcd revision 支撑，但客户端不得依赖格式或可比性。HTTP ETag/`If-Match` 语义等价，但走 header，过期返回 **412**。K8s 自己主要靠 resourceVersion 而非 HTTP 条件请求。来源：https://kubernetes.io/docs/reference/using-api/api-concepts/ ；https://github.com/kubernetes/community/blob/main/contributors/devel/sig-architecture/api-conventions.md

**推荐：** SQL 单写者控制面用 resourceVersion 形态更直白：每行加 `version INTEGER NOT NULL`，UPDATE 的 WHERE 子句带 `AND version = ?`，SET `version = version + 1`，受影响行数 = 0 即冲突。这比 ETag（需 hash 整行或维护 hash 列）更简单、与 sqlx 查询模型天然契合，且单调整数对 SQLite/PostgreSQL 行为一致。对外 API 可选择在 body 里携带 expected_version（K8s 风格）而非 If-Match header——body 携带便于把 CAS 校验塞进同一个 SQL 事务（header 形态需要前置读取）。在响应里同时暴露 resourceVersion 供客户端下次带回。

## 4. 编译期 action registry vs 数据库注册表

**已验证的模式（社区共识，非大厂官方文档）：** 「capabilities in code, roles in rows」混合模式——capability 是代码的属性（只在 enforcement point 存在），必须写成编译期常量，可 grep、编译器检查、防 typo；DB 里存 capability 字符串无法 grep，typo 会静默造出永不生效的权限。推荐做法：启动时把代码定义的 capability 清单同步进 reference 表，用 FK 约束拒绝未知 capability；删除 capability 时若仍有 role 引用则响亮失败。反例教训：全动态（管理员可发明权限字符串）会「ship 一个没有任何意义的权限，或 typo 的调用点意外命中」；防提权核心是「数据不能自我提升」——系统级能力永远不可由数据行授予。来源：https://mohdshayan.com （capabilities in code, roles in rows）；https://envpilot.dev （I Rebuilt My Permission System Three Times）

**注意**：这两个来源是工程博客而非 Kubernetes/AWS 级官方文档，置信度低于前几节；但模式与 K8s（API 组内 verb 集合硬编码于 apiserver）方向一致。**推荐：** admin action 集合用 Rust enum + `strum`/match 穷尽性编译期固定；DB 里只存 binding/assignment 数据行。启动时（或 migration 后）将 enum 变体同步进 `management_action` reference 表供 FK 引用，代码删除某个 action 时若仍有 binding 引用则在启动校验时报错退出——fail closed。这套「同步 + FK + 启动校验」是本系统已用 scope compiler 的自然延伸。

## 5. 防锁死：移除最后一个 admin

**已验证的模式：** Kubernetes 和 AWS 都没有内建「最后一个管理员不可删」规则。Vault/Consul 的做法不是阻止操作，而是 **break-glass 恢复路径**：(a) 初始 bootstrap root token 用后吊销；(b) Vault `generate-root` 流程允许多个 recovery key 持有者达成 quorum 后重新生成 root token；(c) Consul 建议 bootstrap 后另建一个独立的 emergency `global-management` token，妥善离线保存/轮换；(d) 用短 TTL 的管理 token 降低日常暴露。来源：https://developer.hashicorp.com/vault/docs/secrets/consul ；https://developer.hashicorp.com/consul/docs/secure/acl/vault/vm ；https://www.hashicorp.com/en/resources/adopting-hashicorp-vault

**评估「至少一个直接 principal 恢复锚点，group binding 不算」规则：** 未找到任何成熟系统使用这条具体规则的先例（未验证/无来源）。它逻辑上自洽但复杂：需要区分 direct vs group 来源、处理 group 成员动态变化，且「删除最后一个 direct anchor」的检查必须在事务内对所有相关写入路径生效。更简单的已验证替代：**不阻止删除，提供带外 break-glass 恢复**——例如保留一个只在配置文件/环境变量里定义的 recovery principal（类似 Vault 的 offline emergency token / K8s 的 `system:masters` 反例警示之外的安全版本），其存在本身不经过数据库，因此无法被任何 admin action 删除。推荐组合：(1) 事务内软防护：删除/降级操作若会使「拥有该权限的 direct principal 数」降为 0 则拒绝（成本低于完整 anchor 规则，只挡明显事故）；(2) break-glass：单个配置驱动 recovery principal 兜底。若必须二选一，(2) 更接近 Vault/Consul 已验证实践。

## 6. sqlx forward-only 迁移中加表/加列的坑

**已验证的事实：** sqlx migration forward-only 且不可变，改已执行的 migration 会 checksum mismatch；默认每个 migration 包在事务里（数据库支持时）。PostgreSQL：`ADD COLUMN`  nullable 列是快操作；PG 11+ 加常量默认值列不重写表，但 volatile default 会全表重写+长独占锁；DDL 即使是 metadata-only，若没设 `lock_timeout` 也会排在长查询后面阻塞后续所有流量。SQLite：`ADD COLUMN NOT NULL` 无非 null default 会被拒；不能加 PRIMARY KEY/UNIQUE 列；非常量默认值（如 `CURRENT_TIMESTAMP`）被拒。部分 PG DDL 不能事务内执行（`CREATE INDEX CONCURRENTLY` 需 `-- no-transaction`）。大回填应拆成独立批处理 job 而非塞进 schema migration。来源：https://github.com/launchbadge/sqlx/discussions/3862 ；RustHacks zero-downtime migration 指南；pgroll 文档（expand-migrate-contract 模式）

**推荐：** (1) 新增 idempotency 表是 `CREATE TABLE`，低风险，可单 migration 事务内完成；(2) `ALTER audit ADD COLUMN` 一律加 **nullable** 列（PG/SQLite 双兼容），默认值的回填放后续独立 migration 或应用层 lazy backfill，不在 DDL 里写 volatile default；(3) 部署顺序 expand-only：先加列上线，旧代码不读不写新列不受影响，再发布使用新列的代码——本系统单 binary 单体部署，这条比滚动部署场景宽松，但保持 expand-only 习惯无副作用；(4) 如需索引且表可能大，评估 `-- no-transaction` + `CREATE INDEX CONCURRENTLY`（仅 PG；SQLite 无此能力但 SQLite 只用于测试/小规模，直接事务内建索引即可——注意同一 migration 不能两 dialect 混写时需拆或接受 SQLite 路径不用 CONCURRENTLY）。

## 未能验证 / 置信度声明

- Q4 的两个主要来源是工程博客，非官方文档。
- Q5 的「direct-principal recovery anchor」规则未找到任何现成先例，属推断设计。
- Ory Keto/Kratos 未检索到与「子集委托」直接相关的机制描述，未纳入对比。
- Q1 中「不设 escalate/bind 逃逸 verb」的建议是基于单体控制面场景的推断，非来源结论。
