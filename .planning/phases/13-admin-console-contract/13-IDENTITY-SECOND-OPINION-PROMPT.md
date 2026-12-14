# Phase 13 定向独立架构意见

请独立判断。以下仅为需求、现状、约束、已核实事实，不包含预设结论。禁止修改代码、安装依赖、读取凭据、联网检索或执行生产操作。中文回答。

## 需求

Rust 自托管 ontology 服务需要同仓、独立构建、公开 HTTP 契约通信的管理台。管理台管理 ontology、PG/Trino 数据源、角色绑定和运维配置。生产需要 OIDC 浏览器登录、退出、会话撤销、CSRF 防护。每次请求必须按最新服务器角色绑定授权。所有管理写操作经过受保护管理 Action，不能通过编辑角色、组绑定、业务 Action 条件或 ontology 定义自我提权。原始密码和 token 不能返回前端脚本、日志或审计。

## 事实与约束

- `crates/ontoforge-auth/src/authn/principal.rs` 的 Principal 有 issuer、subject、groups、attrs。该文件和现有设计约定：组身份来自已验证 token，不在服务器持久化。
- 现有 `Authenticator` 支持生产 OIDC bearer token，通过 JWKS 验证 iss/aud/exp/nbf/sub。没有浏览器授权码登录和服务器会话。现有 token 验证不包含登录事务 nonce/azp 校验。
- `compile_scope` 使用 Principal 的 groups/attrs 及当前数据库角色绑定。仅保存 principal_id 不能重建这些信息。
- IdP 组变更不会改变已签发 JWT 的声明。JWT 重新验签不等于重新向 IdP 获取组身份。
- 用户要求可撤销服务器会话；不得通过“无状态”名义放弃撤销、退出和禁用账号的约束。没有强制要求无限横向扩容。
- `Role` 同时包含 objectTypes 的属性白名单/CEL rowFilter、actions、sqlLevels、l2、toolsets。业务授予是可合并的。任意 CEL 表达式的权限包含关系没有现成判定器。
- 当前 Role.actions 是 Vec<ActionTypeName>；名称仅限 ASCII 字母数字，不能容纳 dotted 管理权限。管理权限需要独立类型/字段，不得放宽业务 Action 名称校验。
- `scope_apply` 是事务内全量同步，缺失角色会被删除；局部 UI 修改不能直接被当作全量 desired scope。
- 管理台需要能实际管理业务角色和管理角色，不能把所有授权修改都永久留给 CLI。部署安全信任根、恢复管理员及委派上限属于 ops。
- 服务支持 SQLite 和 PostgreSQL。现有 PG advisory lock 是事务锁，SQLite 使用写事务；尚无可直接复用的全服务进程租约。

## 请回答

1. 浏览器登录后，怎样为请求提供 groups/attrs，同时满足可撤销会话和身份新鲜度？比较至少两种可实施方案，指出是否改变“不持久化组身份”的规则、密钥/存储/浏览器 cookie 大小与泄露风险、IdP 撤权延迟，以及必须显式记录的 ADR。给出推荐方案，不把重新验签说成获取最新组身份。说明是否有无需改变该规则的最小纵向实现。
2. 怎样让 UI 管理业务和管理角色，但阻断直接或间接自我提权？尤其怎样保守处理 CEL rowFilter 无法证明包含的情形、委派 wildcard、角色组绑定、可编辑的业务 Action 条件？给出一个可实现的许可判定规则，不要求通用 CEL 等价/蕴含求解器。
3. 哪些能力应先作为最小安全切片实施，哪些必须先得到额外用户决策？区分已能据约束判定的问题和真正价值取舍。

限制：只输出独立建议与风险，不修改仓库，不将设计稿或测试清单称为运行时证据。不采信其它模型的推荐结论。
