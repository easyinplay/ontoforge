# 自托管 MCP AS 可行性独立复核

请中文给出独立判断。仅依据以下已核实资料，不联网、不执行代码、不改文件、不读取凭据。不要把厂商文档存在当成项目已经通过实测。

## 既定需求

ontoforge 是开源、自托管的 Rust ontology 服务，REST 与 HTTP MCP 对等。用户要求管理台维护本地组、成员、角色，且同时支持：

1. Claude Code / Codex 添加 MCP 地址后的浏览器交互授权，不人工复制 token。
2. 无人值守 agent 的独立服务身份。

现已首选外部自托管 AS 处理 OAuth，ontoforge 处理最终资源授权。资源 audience 校验、当前本地 RBAC、可撤销委托、token scope 必须相交。本地撤销后的下一次授权判定不能接受旧授权；不得首次见到有效 JWT 就自动创建“用户同意”。
现有代码只有 JWT 签名／issuer／audience／exp 等验证和按请求重新编译角色。浏览器会话、本地组、服务主体和委托记录尚未实现。
没有用户同意的商业授权依赖，也没有接受实验特性可作为稳定生产承诺。不得降级资源绑定或自研完整 AS 而不明确提出取舍。

## 新核实事实

- Claude Code 官方文档支持 CIMD 自动发现、DCR 及预配置 client ID/固定 callback port。本机 2.1.311，尚未完成 MCP 授权实测。
- Codex upstream 有 CIMD 优先、DCR 回退和预注册配置。本机 0.167.0，main 分支和安装版本差异待验证。
- Keycloak 官方 MCP 集成页有 Claude Code 配置，resource indicators 和 CIMD 均标为 experimental。官方开发指南把 Event Listener SPI 标为 internal，不能默认外部事件能原子创建本地授权。
- Ory 官方开源 MCP 示例固定 v26.2.0，明确不支持资源指标，其专用 client ID 替代方案不提供完整 MCP resource-audience 校验。
- Ory 官方 OEL MCP 示例 26.4.7 支持 resource indicators。OEL 不能自动作为本项目开源默认依赖。
- Ory 的登录／consent admin 接口允许 consent app 提供 access-token session 数据，有利于本地授权关联，但前述开源能力限制仍在。
- ZITADEL 官方文档证明有 DCR 和 PKCE；没有验证固定发行版的全部 resource/CIMD／本地授权关联能力，不能把 PR 当发布证明。
- 本机 Docker daemon 已运行；没有拉镜像、没有部署候选 AS、没有改客户端配置。

## 请回答

1. 这些证据下可否直接锁定生产 AS？如不可，下一最小隔离验证应验证什么、哪些方案可暂时保留？
2. 如何证明用户同意和本地可撤销授权之间的绑定而不是“先接受 JWT 后补授权”？严格区分预先由管理员建立的授权上限和用户对某客户端的同意。
3. 如果选择 Keycloak 做实验，哪些失败应立即阻断？需要 SPI 才能建立本地授权时，是否值得把它当默认产品依赖？
4. 是否存在无需立即换架构或放宽安全条件的可独立推进代码切片？仅提出接口职责与必要场景，不写实现，不假定未存在的数据库表／claims。

目标是阻止“已选架构但缺少实际可用 AS”的隐患，不重复此前泛化 OAuth 建议。
