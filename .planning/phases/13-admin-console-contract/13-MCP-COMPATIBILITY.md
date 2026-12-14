# 首批 MCP 客户端与 AS 能力矩阵

状态：文档／源码证据，不是端到端通过报告。未修改用户的 MCP 客户端配置，未登录任何真实身份服务。

## 客户端

| 客户端 | 本机版本 | 官方文档或源码支持 | 待实测 |
|---|---|---|---|
| Claude Code | 2.1.311 | HTTP MCP OAuth；CIMD 自动发现；DCR；预配置 client ID；固定 callback port | 此安装版本的发现、登录、resource、回调、刷新与撤权 |
| Codex CLI | 0.167.0 | 上游源码含 CIMD 优先／DCR 回退及显式 client ID 配置；独立 MCP OAuth login 操作 | 此安装版本的配置与参数、注册、登录、resource、刷新与撤权 |

来源：

- https://code.claude.com/docs/en/mcp
- https://github.com/openai/codex/blob/main/codex-rs/config/src/mcp_types.rs
- https://github.com/openai/codex/blob/main/codex-rs/rmcp-client/src/oauth_client_registration.rs
- https://github.com/openai/codex/blob/main/codex-rs/app-server/README.md

客户端文档和 main 分支源码可能晚于安装版本。必须通过该版本的只读 help 和运行证据确认参数，不能直接把 main 分支能力投射到当前安装。
“添加 URL 即引导授权”的目标允许客户端自身的登录确认操作；不意味着 agent 可以无提示获取用户权限。

## 授权服务器筛选

| 候选 | 已核对能力 | 限制／未知 | 当前裁决 |
|---|---|---|---|
| Keycloak | 官方 MCP 集成页；OAuth、PKCE、DCR；有 Claude Code/CIMD 集成说明；资源指标能力 | CIMD 与 resource indicators 标为 experimental；本地委托记录的可信关联尚未证明；具体版本必须固定 | 可考虑隔离可行性验证，不能宣称生产方案已接受 |
| Ory Hydra 开源示例 v26.2.0 | 独立登录／consent 回调；可在 consent 接受时提供 access token session 数据 | 官方示例明确不支持 resource indicators，专用客户端替代方案不提供完整 MCP resource-audience 校验 | 不以该兼容示例作为本项目默认方案 |
| Ory Hydra OEL 示例 26.4.7 | 官方示例含 resource indicators 与自动注册；自定义 consent 可授予精确资源 | OEL 不是已获同意的开源默认依赖；没有验证许可证、分发及运行条件 | 不自动选用，不借用 OEL 文档证明开源版能力 |
| ZITADEL | 官方文档含 DCR、PKCE 和实例开关 | 尚未核实固定发行版的全部 resource/CIMD/本地授权关联能力；PR 不是发布证明 | 保留候选，不标通过 |

来源：

- https://www.keycloak.org/securing-apps/mcp-authz-server
- https://www.keycloak.org/securing-apps/specifications
- https://www.keycloak.org/docs/latest/server_development/index.html
- https://www.ory.com/docs/guides/mcp/hydra-oauth-oss
- https://www.ory.com/docs/guides/mcp/hydra-oauth-oel
- https://www.ory.com/docs/hydra/guides/audiences
- https://www.ory.com/docs/oauth2-oidc/custom-login-consent/flow
- https://www.ory.com/docs/reference/openapi/accept-o-auth-2-consent-request
- https://zitadel.com/docs/guides/integrate/dynamic-client-registration

Keycloak 的 Event Listener SPI 官方标为 internal SPI，可随版本变化。即使能监听 consent，也不能因此推导出与 ontoforge DB 的原子授权建立或可靠背压；未证明关联前不能依靠异步事件拼接通过安全门禁。

## 本机隔离验证条件

只读工具盘点得到：Docker 29.7.2，daemon 已运行且为 Linux 容器；WSL 有 Ubuntu-26.04 与 docker-desktop。
未拉取镜像、未启动容器、未改客户端配置，也未验证候选镜像是否缓存。实际验证前需要确认镜像来源、固定版本、隔离端口与配置目录；网络拉取须单独获准。

## 不得降低的门禁

1. `resource` 在授权和换码时均须受到约束；错误资源／错误 audience 必须拒绝，不能只检查 client ID。
2. token 的客户端、主体、scope、用途和本地授权记录必须可靠关联；不能看到首个有效 JWT 就自动建立用户同意。
3. 本地撤销后旧 token 不可继续访问；重新同意也不能无意复活旧授权实例。
4. 实验特性仅可用于隔离可行性验证；不得静默成为稳定版生产保证。
5. 动态注册、CIMD 元数据获取不能扩大 ops 信任根；不把开放注册等同于获得业务角色。
6. 机器流必须使用独立服务主体，仍按当前本地 RBAC 与绑定取交集。

## 下一实现切片

候选 AS 未通过门禁前，不创建 token 发放端点，不实现只认 JWT scope 的可写 MCP。
可行性验证优先证明两个问题：精确资源绑定，以及已验证用户／客户端与本地可撤销委托的关联。
若任何一项失败，返回架构裁决；不以短 token TTL、人工拷贝 token 或关闭 audience 校验作为替代。

## Lead disposition 2026-11-11

Independent feasibility opinion executed (`13-MCP-AS-FEASIBILITY-stdout.txt`,
session export verifies **GPT-6.1 Sol Low Thinking**, session `brainy-molecule`).
Settled:

- **No production AS locked.** External-AS + ontoforge-final-authorization
  direction retained, conditional on proof.
- **Keycloak 26.8.2** is the only proposed isolated trial — and only after the
  user approves the image pull and a localhost-only container. Never auto-selected
  as production; internal Event Listener SPI is never a default dependency
  (controlled experiment adapter at most).
- **Ory OSS v26.2.0** fails resource binding → out; **Ory OEL** not approved;
  **ZITADEL** unverified fixed release.
- Proof order: resource binding + trusted consent→local-grant closure first;
  stop on first failure. Experimental mandatory features can never become a
  production promise. Trial must not touch real identity/config; test-client
  config isolated; pre-registered success ≠ URL-only automatic registration.

## Status 2026-11-12 (supersedes pending-approval text above)

User approved the image pull + localhost-only trial. Executed:
`quay.io/keycloak/keycloak:26.8.2` (digest sha256:723b1d6e…) pulled; disposable
loopback container `ontoforge-p13-keycloak` on 127.0.0.1:18080 (setup log
`13-MCP-KEYCLOAK-SETUP.log`); lead-authored resource probe ran 3/3 — frozen in
`13-MCP-KEYCLOAK-VERIFICATION.md` (AS response claims only; no signature, browser,
real MCP client, local grant, or revocation tested). **Full authorization proof
still pending**; experimental-feature production caveat unchanged; container left
running for next handoff.

## Status 2026-11-12 (client evidence)

Client-side proof results adjudicated and frozen in
`13-MCP-CLIENT-VERIFICATION.md` (Authenticator 4/4; Codex OAuth login pass;
Claude PTY-blocked). Still pending: local grant/revocation closure + full CON-07.
