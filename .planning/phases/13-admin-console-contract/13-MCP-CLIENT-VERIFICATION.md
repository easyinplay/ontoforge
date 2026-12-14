# MCP 实际客户端与真实 JWT 验证

状态：分项证据。**CON-07 完整授权闭环未通过，Phase 13 未完成。**

## 真实资源服务器认证模块

主会话编写并审阅 `crates/ontoforge-auth/tests/keycloak_real.rs`。
测试通过公开的生产 `Authenticator` 接口获取真实 Keycloak JWKS，执行密码学验证，不是只解码 claims。

实测命令：

```text
cargo test -p ontoforge-auth --test keycloak_real --locked --offline -- --ignored --nocapture
```

结果：1 个集成测试通过，覆盖 4 个检查：

1. 真实签发、目标为资源 A 的 token 可以认证。
2. 真实签发、目标为资源 B 的 token 不可认证为 A。
3. 篡改签名被拒绝为 `InvalidSignature`。
4. 相同可信 JWKS 不允许错误 issuer，通过 `UnknownIssuer` 拒绝。

首次运行的第四项错误地期待 `InvalidClaims`；源码明确把 issuer 错误映射为 `UnknownIssuer`。
修正的是测试预期，没有修改生产验证逻辑，不能把首次断言失败报告为“接受了错误 issuer”。
原始失败与修正后的成功均保留在 `B1c-KEYCLOAK-AUTHENTICATOR.log`。
fmt 与该集成测试目标的 clippy（`-D warnings`）通过。

该测试默认 `ignore`，需外部隔离实例和仓库外的短期私有 token fixture。
这是认证接口的真实服务验证，不证明本地组、OAuth scope、委托记录或撤权已经实现。

## Codex CLI 0.167.0

证据：`13-MCP-CODEX-OAUTH-r3.json`，主会话审阅完整结果；ego-browser 观察了登录、`p13-tools` 同意页及回调完成页。

- 使用独立 `CODEX_HOME`、文件凭据存储，不修改日常配置。
- 注册方式为**预注册 public client**，不是 CIMD／DCR 自动注册证明。
- 请求含 `response_type=code`、`resource=http://127.0.0.1:18081/mcp`、PKCE `S256` 和 `scope=p13-tools`。
- 当前版本回调为 `http://127.0.0.1:18084/callback/<随机后缀>`；测试注册限定为固定 loopback host／port 和 `/callback/*`，没有放宽外部域名或 PKCE。
- 浏览器完成用户同意后，Codex 内建回调处理成功，CLI 退出 0 并报告成功登录；没有人工复制 token。
- `--no-browser` 下仍使用内建 loopback listener。初版探测器重复绑定同一端口造成冲突；已移除该探测器 listener，保留失败证据。
- 首次认证发现失败源于临时发现进程退出，不能归因于 OAuth 不兼容。

这证明固定安装版本在该隔离 AS／预注册配置下的登录往返，不证明实际 ontoforge MCP 调用成功或 URL-only 自动注册成功。

## Claude Code 2.1.311

证据：`13-MCP-CLAUDE-OAUTH.json`、`13-MCP-CLAUDE-AUTH-REQUEST.json`、`13-MCP-CLIENT-HELP.log`。

- `CLAUDE_CONFIG_DIR` 下的独立用户配置注册成功，写入位置为隔离目录中的 `.claude.json`。
- 生成了目标 AS 的授权请求，清理终端 OSC hyperlink framing 后，公开参数显示 PKCE `S256`、目标 resource、`scope=p13-tools offline_access` 及固定 loopback 回调。
- **登录没有通过**。管道式 `--no-browser` 启动被 CLI 明确以 stdin 非终端拒绝。
- 当前工具在 Windows 不支持交互 PTY；本机 winpty 的非 TTY 探测也失败，未继续改变系统或安装其他终端。
- 不能把生成请求当成完成换码／保存凭据。`offline_access` 被请求也不等于 refresh token 已获得或策略已接受。
- CLI 还出现 `SEP-2352` 的 stored credential 缺少 issuer stamp 警告；原因尚未判定，不能据此宣称客户端 issuer 隔离通过。后续真实终端验证必须同时检查 AS issuer 绑定。
- 失败记录中由 OSC framing 错误提取的嵌套 URL 字段已明确脱敏；失败结论未修改，独立清理后的公开参数另存。

下一步需要可用的真实交互终端再验证此客户端，不宣称不兼容，也不宣称登录通过。

## 安全范围与未通过门禁

- `13-mcp-oauth-discovery-probe.py` 是 localhost 发现 fixture，**不是 ontoforge 产品实现**。
- 该 fixture 对缺少凭证返回认证发现，对任何带 `Authorization` 的资源调用返回 403 `LOCAL_GRANT_NOT_IMPLEMENTED`，不允许通过 fixture 使用业务数据。
- 本轮没有本地可撤销委托实例、可信同意关联、旧 token 撤销、重新同意不复活旧授权、真实 MCP Action 授权或完整机器主体 RBAC 证明。
- Keycloak 必需能力仍标记 experimental。分项通过不能升级为稳定生产选型。
- Keycloak `127.0.0.1:18080` 与发现 fixture `127.0.0.1:18081` 保留用于后续试验；临时身份、客户端配置与凭据均隔离于日常目录。浏览器测试空间已关闭。
- 本轮是测试／可行性探测，没有新增生产授权实现；不冒充 B1–B5 的 red-green 交付。
