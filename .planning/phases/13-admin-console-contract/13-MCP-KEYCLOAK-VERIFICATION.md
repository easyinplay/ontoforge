# Keycloak 隔离预检证据

状态：**仅 AS 资源响应预检通过；完整授权门禁未通过。**

## 环境

- 经用户明确许可拉取固定镜像并启动回环地址上的隔离容器。
- Keycloak 26.8.2，镜像 digest：
  `sha256:723b1d6e254c0fc96d5cffec860c7e0744d6a3277822b865bb538cf891575e41`。
- 容器 `ontoforge-p13-keycloak`，`127.0.0.1:18080 -> 8080`，测试后保留运行以供后续验证。
- 启用了 experimental 的 `cimd:v1`、`resource-indicators:v1`；没有因此接受其为稳定生产依赖。
- 合成 bootstrap 凭据在仓库外，不记录秘密；没有配置真实 IdP、真实数据源或修改日常 MCP 客户端配置。

## 主会话审阅的实测结果

执行主会话编写的 `13-keycloak-resource-probe.py`，退出码 0。
测试创建独立 realm `ontoforge-p13-3089fa169535`，两个注册的资源客户端及对应 audience mapper，一个独立的合成服务客户端。

| 请求 | 实际 HTTP | 实际响应字段 | 本次断言 |
|---|---|---|---|
| `resource=http://127.0.0.1:18081/mcp` | 200 | `aud=["http://127.0.0.1:18081/mcp"]` | 通过 |
| `resource=http://127.0.0.1:18082/mcp` | 200 | `aud=["http://127.0.0.1:18082/mcp"]` | 通过 |
| 未注册 `resource=http://127.0.0.1:18083/mcp` | 400 | `error=invalid_target` | 通过 |

三个请求使用同一个客户端／scope，只有资源参数变化。该 fixture 中的结果支持“资源参数被处理并收窄 audience”，不是只证明静态 audience mapper 存在。

证据：

- `13-MCP-KEYCLOAK-SETUP.log`：版本、digest、监听范围和启动警告。
- `13-MCP-KEYCLOAK-DISCOVERY.json`：master realm 的原始 discovery。
- `13-MCP-KEYCLOAK-RESOURCE-PROBE.json`：结构化实测结果。
- `13-MCP-KEYCLOAK-RESOURCE-PROBE.log`：执行日志。
- `13-keycloak-resource-probe.py`：主会话编写的完整 fixture、断言和失败即停逻辑；执行时未修改。

## 明确未验证

- 本次 token payload 为诊断性解码，**没有验证密码学签名**。
- 没有调用 ontoforge 的真实受保护 MCP 端点，未证明资源服务器实际校验这些 token。
- 没有授权码／PKCE、CIMD、DCR 或两个实际客户端的浏览器往返。
- 没有用户同意、本地委托实例关联、撤销、重新同意后旧 token 不复活、刷新或权限交集。
- client credentials 响应不等于完整机器授权通过；独立服务主体的本地 RBAC 尚未实现。
- discovery 没有 `resource_parameter_supported` 字段不是本次行为失败的证据，也不把 `client_id_metadata_document_supported=true` 当作 CIMD 实测通过。
- 这是可行性研究探测，不是 B1–B5 的生产代码实现，不记作 TDD RED/GREEN 证据。

## 下一门禁

保持外部 AS 方向为条件性选择。下一步需证明可信同意到本地可撤销授权的关联，并把实际客户端往返与资源服务器验签纳入独立证据。
没有该关联时，即使 JWT 密码学有效也必须拒绝委托访问；不能在首次接收 token 时自动推定用户已同意。
当前 Phase 13 仍未完成，B3 身份快照 ADR／安全门仍未解除。
