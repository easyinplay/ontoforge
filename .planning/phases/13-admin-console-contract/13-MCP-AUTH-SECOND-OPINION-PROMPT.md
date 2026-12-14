# MCP 授权职责的独立第二意见

请依据以下需求、现状、约束和已核实事实独立提出方案。不要修改代码、读取凭据、安装依赖、联网或执行生产操作。中文回答。没有提供既定架构偏好。

## 需求与约束

- ontoforge 是 Rust 自托管 ontology 服务，REST 与远程 HTTP MCP 是同等出口。管理台是同仓静态 SPA，API-only。
- 必须支持：(a) 用户在支持的 MCP 客户端添加服务 URL，自动发现认证入口、浏览器登录与同意，无需手工复制 token；(b) 无人值守 agent 以独立服务主体连接。
- 本地用户组、成员关系、角色和绑定由管理台管理并持久化；外部 IdP 组保留不同来源，不按显示名合并。用户可多组多角色，默认拒绝。
- 用户委托不能超过当前用户 RBAC、同意的委托范围和 token 资源范围。组成员或角色被本地移除后，旧 token 的下一次请求不能继续拥有被移除的授权。独立服务主体不能默认继承人类管理员身份。
- 会话／授权可撤销、可过期。管理台会话在 SQLite/PG 持久化，正常重启保持未过期未撤销的登录；不能把 cookie 或 MCP session id 直接当作 MCP access token。
- 不把原始密码、长期 token、私钥送入管理台表单、回读、日志或 URL。机器公钥或部署管理的凭据引用可以注册。写入仍经 Action 校验、授权和审计。
- 不要求 SaaS；可以对接自托管身份服务。没有承诺具体身份服务产品、HA 或所有 MCP 客户端兼容。

## 已核实代码事实

- rmcp 固定为 3.8.0，已安装 SDK 有 2026-07-28 与 2025-11-25 的协议类型；前者无 initialize，后者有。未做此次两版本互操作测试。
- `/mcp` 经认证中间件读取 `Authorization: Bearer`。
- 当前 Authenticator 验证非对称 JWT 签名、issuer、audience、exp/nbf/sub，然后映射 Principal 的外部 groups/attrs。
- 它没有 OAuth scope、客户端委托绑定和授权撤销检查，没有 access-token 用途专用判定契约。
- 每次请求从数据库 scope snapshot 读取角色并编译权限。现有组来源是 token；本地组和服务主体管理尚未实现。
- 没有授权服务器、授权码/token 端点、客户端注册、资源元数据或 WWW-Authenticate challenge。
- 已有 SQLite/PG EditStore，不需要为了持久化新引入数据库。生产 JWT 验证已有，浏览器会话还没有实现。

## 已核实规范事实

参考官方 MCP 2026-07-28 authorization、authorization-server-discovery、client-registration 和官方 ext-auth 稳定快照：

- MCP HTTP 服务承担 OAuth 资源服务器职责；Protected Resource Metadata 指明 authorization_servers，401 resource_metadata 和 well-known 提供发现。
- 交互式流使用授权码＋PKCE；access token audience 必须为本资源，不接受或透传其他资源 token。
- 预注册、CIMD、DCR 是不同注册途径；2026 规范推荐 CIMD，DCR 为兼容保留并弃用。
- 机器 client credentials 是独立可选扩展，需要预注册客户端，不能假设所有客户端支持。
- 资源服务器和授权服务器可以是不同部署职责。

## 请独立回答

1. 为满足上述两种体验，授权服务器应采用内置、外部自托管，还是明确限定的混合职责？比较安全面、互操作、实现成本、与本地 RBAC 的一致性，给出推荐。
2. 用户同意／scope／客户端身份／resource／服务主体如何与本地 RBAC 和可撤销授权记录结合？如果 AS 发自包含 JWT，怎样实现本地即时撤销而不虚称离线 JWT 自动可撤销？
3. 若使用外部 AS，具体哪些能力必须验证，哪些无法仅靠现有 OIDC verifier 满足？不要假定某个产品天然支持资源指标、CIMD、每客户端授权与本地组。
4. 给出最小实现顺序和回归场景；明确哪些是协议强制要求、工程默认及需要用户决策的真实取舍。不把 SDK 类型存在视为兼容测试。

只提供独立方案，不执行实现。未知产品能力明确写待验证，不虚构已通过的流程。
