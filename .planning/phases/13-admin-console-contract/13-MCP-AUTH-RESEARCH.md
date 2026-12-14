# MCP 授权调研

状态：官方规范与代码对照已完成初步调研；架构选择及兼容性验证尚未完成。本文不是运行时验收证据。

## 已核对的官方资料

通过 Context7 与官方站点检索核对以下公开资料：

- 授权基线：https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization
- 授权服务器发现：https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization/authorization-server-discovery
- 客户端注册：https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization/client-registration
- 安全要求：https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization/security-considerations
- 扩展总览：https://modelcontextprotocol.io/extensions/auth/overview
- 机器授权扩展：https://modelcontextprotocol.io/extensions/auth/oauth-client-credentials
- 机器授权稳定快照：https://raw.githubusercontent.com/modelcontextprotocol/ext-auth/main/specification/stable/oauth-client-credentials/2026-07-28/oauth-client-credentials.mdx

仅据当前规范得出的事实：

1. HTTP MCP 服务器在 OAuth 中承担资源服务器职责。认证入口不是任意业务登录链接。
2. 资源服务器需要 RFC 9728 Protected Resource Metadata，包含非空 `authorization_servers`。规范允许通过 401 的 `WWW-Authenticate` 中 `resource_metadata` 或 well-known URI 提供发现入口；客户端需支持两种发现机制。
3. 授权服务器与资源服务器是不同职责，不要求在同一进程中实现。
4. 交互式授权使用授权码流程和 PKCE；客户端需要验证 PKCE 支持，使用适用的 S256 方法。授权服务元数据需要正确反映其支持能力。
5. 接受的 access token 必须针对当前资源的 audience；不能接受其他资源的 token，也不能向下游透传用户的 MCP token。
6. 客户端注册有预注册、Client ID Metadata Documents（CIMD）、Dynamic Client Registration（DCR）等途径。2026-07-28 规范推荐 CIMD，DCR 被弃用但为兼容保留。不能把 DCR 误当所有部署的强制要求。
7. 机器授权是独立的可选扩展。采用该扩展时也需遵守基线授权要求；机器凭据预注册，不通过机器流做动态注册。
8. 机器扩展规定客户端认证途径包括 RFC 7523 JWT 客户端认证及 client secret。JWT 客户端断言、JWT authorization grant 和资源 access token 是不同用途，不能混为一种凭据。
9. 官方扩展页的示例与稳定快照对部分客户端认证细节的表述需要在实现前逐条对照；本文不指定未经互操作测试的请求参数。
10. 客户端是否支持上述流程必须分别测试，不能从规范存在推导出所有 agent 客户端都支持。

## 当前源码事实

- `Cargo.toml` 固定 `rmcp = 3.8.0`；本机已安装源码的 `ProtocolVersion` 包含 `2026-07-28` 和 `2025-11-25`。
- rmcp 的 2026-07-28 版本使用无 initialize 的请求生命周期；旧版仍有 initialize。SDK 有这些类型不等于 ontoforge 已通过两版本互操作测试，不应顺带宣布协议升级完成。
- `crates/ontoforge-server/src/lib.rs` 挂载 `/mcp`，通过 `context::authenticate_mcp` 做认证。
- `context.rs::build` 仅读取一个 `Authorization: Bearer`，认证后从 `request_snapshot` 加载当前角色并编译权限。
- `crates/ontoforge-auth/src/authn/mod.rs::Authenticator` 支持生产非对称 OIDC JWT 验证和显式开发模式的开发 token。
- `authn/oidc.rs::verify` 检查签名、算法、issuer、audience、exp、nbf、sub，并映射 Principal。
- 当前验证路径没有 OAuth scope、client_id/azp 客户端授权记录、撤销记录检查，也没有识别 access token 与 ID token 用途的专用契约。
- 服务器／CLI 源码检索未发现 OAuth 发现端点、受保护资源元数据或 `WWW-Authenticate` challenge 实现。
- MCP transport session 的身份绑定已存在，但 transport session id 不是认证凭据。
- 本地组与服务主体管理尚未实现；不能把未来本地组当作现在 JWT claims 已支持的能力。

## 已确认产品约束

- 用户要求同时支持 URL 添加后的用户交互授权，以及无人值守 agent 的独立服务身份。
- 本地组创建、成员管理、组角色绑定是必需功能；本地与外部组不能因同名混合。
- 当前本地角色与成员关系必须按请求重新解析，委托与 token 不能永久冻结这些权限。
- 有效用户委托不超过当前用户 RBAC、已批准委托及资源范围的交集；服务主体使用自己独立的授权。
- 浏览器持久化会话使用现有 SQLite/PG，正常重启保持有效登录。它不自动构成 OAuth 授权服务器。
- 凭据材料不进入管理台表单或回读；长期机器凭据通过部署控制的引用或公钥注册，不在 MCP URL 中放置秘密。
- 所有业务写入仍经业务 Action，管理写入经受保护管理 Action。
- 自托管、不要求 SaaS；已有自托管 IdP 方向，但没有选定或验证具体 OAuth 授权服务器产品。

## 待定架构与验证

1. 授权服务器职责：外部自托管 AS、内置 AS、或严格限定的适配方案，各自对客户端注册、委托记录及撤销有什么影响？
2. 如何将外部 AS 的 scope/client/resource 绑定与本地细粒度 RBAC、用户同意和即时本地撤销可靠相交？
3. 机器服务身份使用什么显式可校验的映射，如何与人类身份隔离，不能任意猜测 `sub == client_id`。
4. 首批客户端及 2025-11-25 / 2026-07-28 的兼容矩阵待实测；不得仅凭 SDK 常量声明兼容。
5. 如果采用 CIMD，要明确元数据抓取 SSRF、DNS/redirect、缓存与 issuer 绑定；信任根和允许的 AS 仍由 ops 管理。
6. 先实现可独立测试的发现与资源 token 验证，再连通用户／机器授权。未确定 AS 职责前不创建 token 发放端点。
