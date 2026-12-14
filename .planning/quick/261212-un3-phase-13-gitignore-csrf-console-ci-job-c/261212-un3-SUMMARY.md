---
quick_id: 261212-un3
slug: phase-13-gitignore-csrf-console-ci-job-c
status: complete
completed: 2026-12-14
merge_commit: f7a18085603b793c3838ba153ac7e0780dcb3b2f
pr: 17
branch: gsd/phase-13-admin-console-contract
---

# 261212-un3 SUMMARY — Phase 13 浏览器会话表面合入落地

## 结果

浏览器登录/会话表面以 14 个分层提交落到 `gsd/phase-13-admin-console-contract`，经 PR #17
以 merge commit `f7a18085` 合入 `main`。**Phase 13 保持开放，P-14 不记为验收。** 本表面为
增量、实验性、惰性 opt-in：不配置 `[console]` 的部署行为不变（仅 bearer）。

## 提交序列（`7f5e95f6..72486473`，按 crate 依赖顺序）

gitignore → deps → openapi snapshot → schema(B1a 权限词汇) → engine(console/session 配置) →
auth(会话原语) → storage(会话表迁移 0007/0008) → query → server(cookie 认证 + console 会话路由) →
ontoforge(opt-in 装配) → guard(路由清单 CSRF 守卫) → ci(phase13-console-session job) →
docs(实验性标注 + 升级/回滚/保留手册) → planning(集成裁决 + 交付记录)。

每层 `cargo check --workspace --all-targets` 通过；9 个改代码的层触发 workspace crate 重编译
（`cp` 不带 `-p` + `touch` 修复了 mtime 复用陷阱）。最终树与工作树 **509/509 路径逐 blob 一致**。

## 证据

**非网络证据（本机，有效）**：
- 全部单元测试红绿（路由守卫真值表 16 组合、retention 空跑静默、登录失效关闭门控）。
- 迁移升级测试 SQLite 逐版本（`upgrade_populated`），用户行保留、`disabled_at` 为 NULL、断言非空。
- SQLite 文件库回滚演练：旧迁移器（截到 version ≤6）对已升级库报 `VersionMissing(7)`；
  手册三条 SQL 后旧迁移器通过、再升级通过、用户行保留；只删账本行的反例确实失败。
  证据：`evidence/rollback/task7-sqlite-file-rollback-drill.md`。
- fmt + 严格 Clippy（含 embedded-pg）绿。

**网络类证据（Linux CI，因本机回环故障改走 CI 路线）**：
- `integration` job pass（9m51s，30/33 步 success，3 个 skipped 是仅失败才运行的日志收集）。
- `phase13-console-session` 首秀 22/22 步全绿（7m10s）：PG 18.6.1 预取（SHA-256 校验）、
  console driver 三模式（default / parity / rotation-pg）、browser_sessions PG 存储用例、库内单元、
  upgrade_populated、5 个 loopback TLS driver。
- `test (ubuntu-latest)` / `test (windows-latest)` / `native`（三平台）/ `phase7/8/9` 全部 pass。

**不采用的证据**：本机逐用例观察（各用例均有通过但无一次完整运行）与 `127.0.0.2` 上的补充实验，
按取证规则均不计为落地依据；落地依据是上述 CI 结果。

## 关键决策与纠偏

- 回环故障（`127.0.0.1` 读响应被重置、`::1` 全拒，12-12 23:57 起）使本机网络类测试无证据价值；
  负责人决定「提交推送后继续下一步」，走 CI 路线：**合并以 CI 绿为准，本地分层落地不视为验收**。
- 迁移文件 0007/0008 补入按方言写好的手工回滚 SQL 注释副本（SQLite 与 PostgreSQL 各一份），
  与手册第 9 节对齐；`upgrade_populated` 复跑确认注释不影响迁移执行。
- S4 PostgreSQL 半边演练脚手架写到仓库外（`tmp_rollback_drill_pg.rs`，不入库），本轮未运行。
- 推送前审查零 issue：CSRF 用 HMAC-SHA256 + 常数时间比较，cookie `Secure; HttpOnly; SameSite=Lax; Path=/`
  无 `Domain`，登出服务端终态撤销，purge 参数化 + 事务 + 按 (digest, generation, revision) guarded delete
  （并发 revive 安全），retention `CancellationToken` 非 detached，CI actions 钉 SHA + 执行前校验。

## 未决项（保持开放，不在本任务关闭）

- Phase 13 整体：B1（仅 B1a）/B2/B4/B5 未实现；S-16 管理侧为依赖阻塞的开放项（非豁免）。
- P-12 生产操作者签字、A5 签字、D-03 负责人批准、P-14 验收。
- `phase13-console-session` job 需至少 10 次连续运行、跨两周、无未解释失败后，才计入 P-14 CI 证据路线。
- S4 PostgreSQL 半边演练未运行（脚手架在仓库外备用）。

## 清理

- scratch worktree `/tmp/of-land-wt` 已删（其内容的最终形态 `72486473` 已确认在 main）。
- 仓库外临时目录待收尾：`of-ci-baseline`（55M，含工作树备份）、`of-land-target`（3.4G cargo target）、
  `of-server-exec`（316M）、`of-storage-work`（1.6M）。备份在工作树全量验证通过前保留。
- 仓库内未跟踪的 110 项为刻意保留的原始日志/转录（`.planning` raw `.log/.json/.txt`），
  按边界不入库，留待里程碑归档时做隐私审查。
