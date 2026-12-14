# P-13 审查范围清单（只读盘点快照，2026-12-07）

来源：独立只读盘点 agent 报告原文归档。用途：P-13 执行时分发给各 facet reviewer 的统一输入。本文件不是审查结果，不裁决 P-11/P-12 完成状态。

## ADR 0033 gates 关闭状态

| Gate | 状态 | 证据 |
|---|---|---|
| pure time-policy boundary tests | 已关闭 | session_time.rs / session_time_invariants.rs (E-06, B3a) |
| crypto/key rotation/context-substitution | 原语级已关闭；运维 drill 部分悬空 | 原语 E-05；SQLite overlap HTTP 261206-ui8；未关闭：real-callback drill(261207-w3a 执行中)、PG rotation、跨进程重启 |
| SQLite/PG reopen/revoke/expiry + concurrent touch | 存储级已关闭 | E-04; SQLite 90/90, PG parity; HTTP 级 PG parity (S-25) 未关闭 |
| live RBAC checks | 已关闭 | P-06 三连 + P-05 fresh-compile + S-23 |
| OIDC/CSRF integration | 实质已关闭有天花板 | synthetic IdP 天花板；部分 CSRF 证据 in-process 非 real-socket |
| secret canaries | 已关闭（启动+请求路径） | E-01; R8/R9/R10 + P-03 listener 级 |
| 独立 ID-token validator | 已关闭 | console_id_token.rs (E-12) |
| credential exclusion | 部分 | redaction 单测存在；无跨 surface 系统性反证 |
| missing active encryption blocks issuance / unavailable keys reject reads | 已关闭 | E-01 + S-24 |

## 真空区（审查重点，编号沿用盘点报告）

1. S-25 PG HTTP parity——最大真空，所有 HTTP 证据均 SQLite。
2. real-socket 重复头部/传输层行为无证据（hyper/axum 合并或拒绝行为）。
3. pre-router/基础设施响应不在 no-store 与 redaction 覆盖内。
4. real-callback rotation drill + PG rotation + 跨进程重启无证据（261207-w3a 执行中）。
5. MCP cookie gate 仅负面证据，harmonization adjudication deferred；需确认 `context.rs` mcp 入口唯一。
6. D-03 bearer-side disabled check 不激活的架构事实未经系统验证；`of_user.disabled_at` 生产无写入路径。
7. bearer edge-case drift：非 visible-ASCII/空 Authorization 400 vs 旧 401。
8. 并发同 cookie + uncertain-revocation 503 arm 未 runtime 演练。
9. CSRF token 不入日志/存储无 grep/runtime 反证。
10. retention scheduler 生产 literals 未 fault-inject。
11. decision-A 真实浏览器 cookie/TLS 语义天花板（E-09）。
12. 无完整 workspace green run 作审查基线（w5b 修复后未全流程重跑）。

## 执行形态建议

分面并行 + 独立缝合审查 + 汇总裁决。先派 integration reviewer 只看五个枢纽文件（cookie_auth.rs、context.rs L405-601、lib.rs L265-400、cache_control.rs、rest.rs L763-810）专职跨面排序与 fail-closed；真空区 1/2/3/4 列为汇总阶段独立输入，其中 S-25 与 real-socket duplicate-header 很可能需要新证据而非纯审查。每个 facet reviewer 必须区分「代码缺陷」与「证据天花板」两类 finding。

## 六覆盖面 → 生产代码锚点

1. §6.6 identity-snapshot：console_login.rs(begin L297/complete L364) → console_id_token.rs → session_crypto.rs(seal L193/open L234) → browser_sessions/* → cookie_auth.rs L134-172；装配 serve.rs L102-169/L301-310。
2. ADR gates 余项：decision.rs(session_decision L149)、cookie_auth.rs L150-160。
3. decision-A cookie lifecycle：console_login_response.rs(BINDING/SESSION name L31/L34) + handler L80-265 + lib.rs 挂载。
4. P-06 coherent-read：decision.rs 单事务 seam + migration 0008 + cookie_auth.rs L150-160。
5. credential ambiguity/CSRF：request_credentials.rs → cookie_auth.rs select_carrier → context.rs L489-601 → cookie_auth.rs proof gate L196-221 → rest.rs L781-810 → session_logout.rs/session_introspection.rs。
6. error-envelope redaction：error.rs wire + console_login_response.rs 五码 taxonomy + cookie_auth.rs variant-blind 折叠 + cache_control.rs L228-246。
