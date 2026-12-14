# Phase 13 合入裁决：浏览器会话表面

状态：已决策，执行中（quick `261212-un3`）。日期：2026-12-12。
适用范围：把 Phase 13 已交付的浏览器登录/会话表面并入 `main` 这一个决定，以及它带出的未决项。
第一轮定了三项（D1–D3）：合入时序、ignored 端到端用例的 CI 证据路线、S-16 管理侧的定性。
合入前的事实核查又带出五项（第二轮）：登录不完整宿主的 Cookie 认证、合入前的证据缺口、
回滚说明、保留调度器的日志行为、钉死版本的 PostgreSQL 二进制的 CI 路线。

**不改变的事项**：Phase 13 未完成；P-14 未验收；P-12 生产操作员签字、A5 签字、D-03 追认
仍然开放。本记录不是任何一项的验收结论。

## 1. 需要抉择的事项

| # | 问题 | 为什么现在必须定 |
|---|---|---|
| D1 | 已交付的 opt-in 子系统是现在增量并入 `main`，还是等整个 Phase 13 验收后再并 | 负责人要求把现有工作并入 `main`，避免长期分叉；工作树有 12 天未提交的改动，而 B1（除 B1a）、B2、B4、B5 仍未实现 |
| D2 | ignored 的端到端用例由哪条 CI 路线执行 | P-14 要求最终 HEAD 的 CI 证据；现有工作流既不执行 console TLS driver，也不执行浏览器会话的 PostgreSQL 存储用例；现有证据全部来自本地 Windows，而部署目标是 Linux |
| D3 | S-16「管理侧」现在如何定性 | 管理写入路由尚不存在，场景无法执行；既有规则是不发明路由、不静默豁免 |
| D4 | 登录装配不完整、但配置了会话密钥与策略的宿主，是否继续认证 Cookie | 实现与锁定的 P-00 矩阵相矛盾：矩阵说这类宿主仅接受 bearer，实现却仍接受此前签发的 Cookie，且没有登出路由 |
| D5 | 合入前哪些证据缺口必须先补 | 其中一处过期断言会让现有 `integration` job 变红；迁移对所有部署生效，却没有带数据旧库升级的证据 |
| D6 | 升级后如何回滚 | 迁移只前进；旧版本二进制拒绝打开已升级的库；不启用登录的部署同样会被迁移 |
| D7 | 保留调度器空跑时是否打印日志 | 调度器无条件运行，零行时每小时仍向 stderr 打印一行汇总 |
| D8 | 钉死 18.6.1 的 PostgreSQL 用例如何进 CI | 用例拒绝在测试内下载；runner 镜像自带的版本不满足钉死的版本 |

## 2. 决策依据（已核实的现状）

- **引用关系**：`HEAD`、本地 `main`、`origin/main` 同为 `9cbaaf80`，零分歧；已有分支全部在 `main` 中。真正待并入的是未提交的工作树。
- **工作树规模**：45 个已跟踪改动 + 160 个未跟踪工程文件 + 1 份运维手册，共 206 条路径，与
  `13-MERGE-CANDIDATES.txt` 逐条一致（无漏列、无多列）。另有 12,659 个未跟踪文件属于本地 scratch
  目录（61 个 `.tmp-*`）与公开文档镜像（`docs/images`、`docs/foundry`），不属于项目，已由 `.gitignore` 排除。
- **交付状态**：B3（浏览器登录/会话）经 quick 轨道 P-00..P-13 交付，在完整 `[console]` 配置下
  才注册登录/回调/登出/会话内省路由并启用 Cookie 认证；S-14、S-15、S-21..S-25 与 S-16 业务侧有
  真实监听器证据，逐行限制见 `13-P00-EVIDENCE-CROSSWALK.md`。B1 仅交付 B1a（类型化权限词汇）；
  B2、B4 未开始；S-01..S-13、S-18..S-20、S-26..S-39 不可执行。
- **本地证据**：fmt、全 workspace 严格 Clippy、embedded-pg Clippy 通过；P-13 两项发现已按
  test-first 修复并经独立复审（`P13-REMEDIATION.md`）。
- **CI 现状**：`test` job 只跑默认的 `cargo test --workspace --locked`，不会执行 `#[ignore]` 用例；
  全仓 `#[ignore]` 共 179 处分布在 65 个测试文件，console 相关的监听器用例与 PG 存储用例没有任何
  job 选中。
- **仓库性质**：公开仓库；`main` 没有分支保护；`release.yml` 只在 `release: published` 时执行，
  合并到 `main` 不触发发布。

## 3. 公开资料对照

调研报告全文与出处标记见 `.planning/research/261212-un3-merge-ci-comparables.md`。标记含义：
`[page-raw]` 是调研者自己取回并读到原文；`[page-extract]` 是取回了页面，但引文经过模型提取，
可能只覆盖长页的一部分；`[snippet]` 是只在搜索摘要里见到。下面只列对决策有直接影响的条目，
每节末尾说明它改变了哪条护栏。

### D1 增量并入，还是等里程碑验收

- Trunk-Based Development：短生命周期分支 "should only last a couple of days"，"Any longer than
  two days, and there is a risk of the branch becoming a long-lived feature branch"
  （`[page-extract]`）。本次待并入的改动在工作树里已经 12 天。
- GitLab 功能开关开发规范（`[page-raw]`）：跨多个合并请求交付的功能，开关在第一个用到它的合并
  请求里以默认关闭引入；`wip` 类开关 "allows merging all the changes to the main branch without
  actually using the feature yet"，合入后最长存活 4 个月；开关存在期间，开与关两种状态都必须
  完全可用；默认关闭的功能不写 changelog，例外是 "If the feature contains any database
  migrations, it should include a changelog entry for the database changes"。
- Martin Fowler《FeatureToggles》（`[page-extract]`）：发布开关允许把未完成的代码路径以潜伏代码的
  形式上线，但不应存活超过一两周，并且必须在开与关两种状态下测试。
- Kubernetes 发布流程（`[page-raw]`）：部分实现或缺测试的增强在 Code Freeze 之后才被裁剪，方式是
  加门控或回退提交，而不是不许进主干；生产就绪要求功能能够 "be disabled or rolled back in the
  event they cause increased failures in production"。
- Google 工程实践（`[page-extract]`）：1000 行以上的改动通常过大，应当拆分。

结论：公开资料一致支持「尽早并入、默认关闭、带护栏」，没有一份建议等到里程碑关闭。据此调整了
三条护栏：迁移必须留下变更记录；CI 必须同时证明开与关两种状态；给实验性状态一个复审日期。
未采纳的一条是把约 200 个文件拆成多个 PR。各层按 crate 依赖顺序互相依赖，本次以单个 PR 加
分层提交落地，每个提交单独过编译检查，提交序列就是审查单元。

### D2 CI 证据路线

- `cargo fetch --locked`（`[page-extract]`）：有锁文件时下载全部依赖，"Subsequent Cargo commands
  will be able to run offline after a cargo fetch unless the lock file changes"；`--locked` 适用于
  CI 这类需要确定性构建的环境。rust-cache 不缓存 `~/.cargo/registry/src`，只是优化，不是依赖的
  来源（`[page-raw]`）。
- GitHub 托管 Runner 镜像（`[page-raw]`）：Ubuntu 24.04 自带 PostgreSQL 16.16，Ubuntu 26.04 自带
  18.7；镜像每周更新，次版本不钉死；`ubuntu-latest` 已指向 26.04。这一条否定了第一轮「用 runner
  自带的 PostgreSQL 二进制」的设想。
- Kubernetes 防抖规范（`[page-raw]`、`[page-extract]`）："The majority of release-blocking and
  merge-blocking suites avoid these jobs unless they're proven to be non-flaky"；"Test jobs must
  not automatically retry on test failures"；GA 端到端测试要求 "Minimum Two Week Window ... to
  prove flake free"。
- GitHub Actions 语义（`[page-extract]`）：被条件跳过的 job 报告为成功；`continue-on-error: true`
  时 job 失败而工作流通过。

结论：据此定下的护栏是先 `cargo fetch --locked`；Runner 标签钉死为 `ubuntu-24.04`；PostgreSQL
不用镜像自带的二进制，改为显式预取并校验钉住的哈希（第 6 节第 18 条）；不自动重试；不设
`continue-on-error`，也不设会跳过 job 的 `if:`，让失败保持可见；防抖窗口取「至少 10 次运行且
跨度至少两周」，比第一轮的「约 10 次或一周」更严。

### D3 被依赖阻塞的场景如何记录

- Django、Rails、Spring Security 的 CSRF 测试都在中间件层（`[page-raw]`、`[page-extract]`）：
  直接实例化中间件或用控制器测试用例，逐个测试显式的退出项。三个框架都没有为「尚不存在的
  路由」编造路由，也没有维护逐路由对照表；Spring Security 在 Javadoc 里写明了剩余责任。
- 带约束力的延期记录（`[page-raw]`、`[snippet]`）：Kubernetes 的增强必须带最新的毕业标准与
  测试计划，否则 "it will be removed from the milestone and will require an Exception"；KEP 模板
  要求 Non-Goals 一节；NIST 与 DHS 要求补偿控制本身被记录。

结论：不为 S-16 的管理侧发明路由，与三个框架的做法一致。把它记为「未通过、依赖未关闭的开放
项」而不是通过；关闭条件写明，并对引入首个管理写入路由的阶段有约束力。路由清单守卫测试是被
记录、被检查的补偿控制；调研者与主会话都没有找到采用这种机制的现成框架，它是本项目的自定
方案，这一点如实记下。

调研没有找到或没有核实的：大型未提交工作树风险的一手来源；libtest 在零个用例匹配时的退出码
（所以工作流显式统计发现的用例数，不依赖它）；「真正钉死的二进制」没有评估（第 6 节第 18 条
补上了这一项）。

## 4. 匿名第二意见与主会话判断

向 agy 只提供了需求、现状、约束和已验证事实（不含项目标识、源码、私有路径），要求其独立提出方案；
主会话的判断在其返回前已单独形成。两轮都没有实质分歧。

### 第一轮（D1–D3）

| 决策 | agy 独立意见 | 主会话判断（事前） | 对照结果 |
|---|---|---|---|
| D1 合入时序 | 现在并入惰性的 opt-in 子系统，里程碑保持开放；先本地提交；迁移是唯一不可逆的部分，并入前核实；之后每个阶段用短生命周期分支 | 增量提交并合入 opt-in 表面；Phase 13 不关闭；不因阶段未完而让 12 天改动继续悬在工作树 | 一致。采纳其补充的护栏：手册标注实验性、迁移三项核实 |
| D2 CI 路线 | 独立的 Ubuntu job；先 `cargo fetch --locked` 预填缓存，driver 的离线构建保持不变；用镜像自带的 PostgreSQL 服务端二进制并断言主版本；三种模式各成一步；先不作必需检查 | 独立 Ubuntu job；`cargo fetch` 后走 driver 的离线构建；用 runner 自带的 PG 二进制；初期非阻塞 | 一致。采纳其补充的加固：版本断言、前置条件缺失即失败、断言场景确实执行、不自动重试。其中「用镜像自带的 PostgreSQL」一点在第二轮被 D8 取代 |
| D3 S-16 管理侧 | 记为「业务侧已验、管理侧因依赖未关闭」：不是延期也不是豁免，场景留在本里程碑；现在补一个路由清单守卫测试；管理写入落地时以其为验收门 | 属于被 B1 阻塞的本阶段开放项，不需要豁免记录；用路由器层的清单测试把「变更路由必须过 CSRF」钉成回归 | 一致。采纳其给出的四条关闭条件 |

未采纳的建议及理由：agy 提到启用该子系统时打一条启动告警日志。它需要改生产代码并走完整的
测试与复审，而手册已是 DRAFT 且写明未签字，操作者是显式配置才启用，本轮不做。
第二轮新增了另一条启动告警（会话配置存在但登录不完整，见 D4），那条与本条场景不同。

### 第二轮（合入前事实核查之后）

主会话在第一轮之后做了一次合入前事实核查，发现五处第一轮没有覆盖的问题（详见 §6）。主会话先
逐项形成判断，再把同样的事实匿名发给 agy，要求其独立提出方案。逐项对照如下。

| 议题 | agy 独立意见 | 主会话判断（事前） | 对照结果 |
|---|---|---|---|
| D4 登录不完整宿主的 Cookie 认证 | 合入前修：Cookie 认证只在登录配置完整时开启，失效关闭；路由挂载与 Cookie 认证读取同一个派生的会话模式；会话配置存在但登录不完整时按仅 bearer 运行并打启动告警；配真实监听器集成测试与真值表单元测试 | 合入前在 `serve.rs` 装配层修，配真实监听器测试；波及面待核实 | 一致。采纳其补强（启动告警、真值表单元测试）。未采纳「把单一派生模式下沉到 server crate」：那会改变 `ServerHost` 的判定面并波及全部测试夹具；本次在装配层让两者读同一个 `Complete` 条件，下沉记为后续加固项 |
| D5 过期的 PostgreSQL 表集合断言 | 合入前修 | 合入前修 | 一致 |
| D5 带数据旧库升级的证据 | SQLite 合入前补，PostgreSQL 可后补 | SQLite 合入前补 | 一致，且 PostgreSQL 版本一并在 `embedded-pg` 下补上 |
| D5 未注册的 `issuance_race` 草稿 | 合入前注册，理由是「一行改动」，且注册后若失败是合入前想知道的真发现 | 不注册，不入本次提交 | agy 的前提不成立：草稿引用的 `super::issuance` 兄弟模块不存在，注册需要补写整个夹具模块；库内 `issuance_atomicity_tests` 已覆盖同一组不变量，D-01.2 SUMMARY 已裁定草稿被其取代。这是事实澄清，不是实质分歧 |
| D6 回滚 | 保持前进式迁移；写发布说明并给出经过演练的手工回滚步骤（删表、删列、删两条账本行，或恢复备份）；每个后端演练一次；不启用 ignore-missing | 只补文档 | 沿同一方向补强，采纳：手册按其纠正后的步骤写，并在两个后端上各演练一次 |
| D7 保留调度器 | 保持无条件运行；空跑静默；可选在写事务前预检查；补文档 | 保持无条件运行并补文档，不改代码 | 一致。采纳其一行条件的日志改动；预检查涉及已评审的存储清除事务，记为后续项 |
| D8 18.6.1 的 CI 路线 | 显式预取步骤加钉住的校验和，保持精确版本与「测试内不下载」；可选加 PG 17 的非阻塞兼容性矩阵；不要为了变绿悄悄放宽版本钉 | 待核实是否存在可校验的固定来源 | 一致，已落地：来源、哈希与 Runner 兼容性都已核实（§6 第 18–20 条）。采纳其「同一 job 统一用一个来源」的方向，driver 也改用预取的 18.6.1 |

记为后续项、本次不做的建议：单一派生会话模式下沉到 server crate；清除事务前的预检查；
用上一个发布版本的真实二进制演练回滚（归入 P-12 操作员演练）；PG 17 兼容性矩阵 job。

### 第三轮（本机回环连接被重置之后，2026-12-12）

全量基线在本机失败（§6 第 25 条），主会话先用独立探针确认故障在环境层，再形成判断，然后把同样的事实
匿名发给 agy。逐项对照如下，没有实质分歧。

| 议题 | agy 独立意见 | 主会话判断（事前） | 对照结果 |
|---|---|---|---|
| 故障期间网络类测试的结论 | 红与绿都不算证据；被重置打断的红是错误原因的红 | 基线失败全部归因于环境，不计入代码证据 | 一致 |
| 等待负责人期间推进什么 | 纯函数与 SQLite 测试连同其红绿证据；网络类测试代码可写、证据标为待补；文档；提交整理 | 先做不依赖网络的任务 | 一致 |
| 必须停下什么 | 合入；把网络类结果记为证据；对过滤软件的任何操作；改测试或测试配置 | 推送、合入、`/review` 与网络类证据全部暂停 | 一致 |
| 负责人的动作 | 短时 A/B（退出、验证、恢复并留记录）；长期做排除规则、关闭自启、测试前做环境预检 | 请负责人关闭回环过滤或加排除（长期），或暂时退出；处理后用探针确认 | 沿同一方向：采纳其「处理后探针确认 0 次重置再重跑」的闭环，并补入公开资料里的长期配置（§6 第 27 条） |
| 负责人长时间不响应 | 不合入；破例须由负责人明确批准并备齐证据清单；改动触及监听器生命周期、连接关闭、超时或 Windows 专有代码时不提议破例 | 不合入，止步于网络无关的工作 | 一致 |
| 补充核实 | 用主干代码在本机跑同类套件做对照；探针换地址族与采样 | 未计划 | 采纳：主干对照已启动；地址族与分阶段统计已做（§6 第 25 条） |
| 提交组织 | 测试提交先于实现提交，便于事后复现红 | 每个提交保持测试为绿，红绿证据记入 SUMMARY | 不采纳：中间提交可测试为绿是本系列的既定原则 |
| 先推送取 CI 参考 | 建议推送分支取得 Linux CI 的参考结果 | 中间状态不推送 | 不采纳：超出当前授权（授权的是为合入而推送） |
| WSL2 冷构建 | 可作旁证，前提是探针干净且团队认可 | 不做 | 不采纳：需要在负责人的 WSL 里安装工具链，属于全局安装 |

## 5. 结论与护栏

### D1 合入时序

已交付的浏览器会话表面作为**增量、实验性、默认关闭**的能力并入 `main`；Phase 13 保持开放。

护栏：
1. 提交按 crate 依赖顺序分层，每个中间提交都通过 `cargo check --workspace --all-targets --locked --offline`。
2. 最终工作树必须通过 fmt、严格 Clippy、全 workspace 测试后才移动分支。
3. 运维手册保持 DRAFT 并补注 `main` 上的实验性状态。功能本身不写成受支持的特性；但迁移对
   所有部署生效，必须有变更记录：写进引入迁移的那条提交正文，并列入下次发布的发布说明
   （本仓库没有变更日志文件，发布说明从提交生成）。
4. 并入 `main` 不等于 P-14 验收，也不等于 Phase 13 完成；`13-01-PLAN.md`、`task_plan.md`、`progress.md`
   已对账到真实交付状态。
5. 之后的阶段工作用短生命周期分支，每个阶段或可验证的切片走独立 PR。
6. 推送与合并之前，按 CLAUDE.md 的治理关卡对整个 PR 跑 gstack `/review`。
7. 实验性状态有复审日期：Phase 13 关闭时，或并入满四个月（2027-04-12），以先到者为准。届时
   要么转为受支持的特性，要么移除。
8. 第 2 条的全 workspace 测试与新增测试的先红后绿，必须在本机回环健康时取得。回环被重置期间
   （§6 第 25 条）取得的网络类测试结果，无论红绿，一律不计为证据；探针显示 0 次重置之后重跑。

### D2 CI 证据路线

新增独立的 Ubuntu job（`phase13-console-session`），承载 console TLS driver 三种模式（SQLite、
`--parity`、`--rotation-pg`）、auth 与 server 层的回环 TLS driver 用例、浏览器会话的 PostgreSQL
存储 ignored 用例（`--features embedded-pg -- --ignored`，含 3 个库内单元用例）。设计约束：
先 `cargo fetch --locked` 预填依赖；逐 target 发现 ignored 用例，数量为零即失败；driver 每种
模式单独一步，在退出码之外断言固定的成功输出行；前置条件缺失即失败而不是跳过；不自动重试；
不设 `continue-on-error`，也不设会跳过 job 的 `if:`；Runner 标签钉死为 `ubuntu-24.04`；
PostgreSQL 只用预取的 18.6.1（D8）；第三方 action 沿用已钉住的 commit SHA。

开与关两种状态都由 CI 证明：默认的 `cargo test --workspace` 覆盖未配置 `[console]` 的宿主，
这个 job 覆盖显式启用后的端到端路径。

该 job 目前不是分支保护要求的检查（`main` 没有任何保护规则）。它首次在 Linux 上运行的结果
以 PR 上的实际运行为准。防抖窗口取至少 10 次运行、且跨度至少两周、无未解释失败；在此之前
不把它当作 P-14 的已满足条件。

### D3 S-16 管理侧

S-16 记为**部分满足**：业务侧已凭真实监听器证据接受；管理侧是**因依赖未关闭的开放项**，
仍属 Phase 13 范围，不是延期，也不是豁免。不为此发明路由。

现在补一个路由清单守卫测试，作为辅助（非验收）证据：对生产路由表上每个声明为变更意图的非 GET
操作，携带有效会话 Cookie 但缺少或带错 `x-of-csrf` 的请求必须是 `403 CSRF_MISMATCH`；
OpenAPI 文档中出现的非 GET 操作必须在显式清单内，新增变更路由（包括将来的 `/api/admin/**`）
未登记即失败。`/api/query` 与 `/api/aggregate` 以 POST 承载读请求，按读意图登记。

落点：守卫放在 `ontoforge` crate 的新测试目标 `console_route_inventory.rs`，而不是最初计划的
`crates/ontoforge-server/tests/cookie_auth.rs`。原因：`POST /api/auth/logout` 只有在登录装配完整且
CSRF 策略存在时才挂载，而完整宿主只能由生产装配路径 `run_with_shutdown` 构造，server crate 的夹具
构造不出来；守卫必须驱动真实的生产路由器才能覆盖全部变更路由。已知局限：OpenAPI 文档之外的路由
（`/api/auth/*` 与 `/mcp`）只靠清单里的显式行钉住。

管理侧的关闭条件（对引入首个管理写入路由的阶段具有约束力，计入该阶段 definition of done）：
1. 首个生产管理写入路由存在；
2. 对它的真实监听器测试覆盖：缺证明、错误证明、其他会话的证明均被拒绝，有效证明被接受；
3. 这些测试在 D2 的 CI job 中执行且为绿；
4. 路由清单守卫为绿且包含该路由。

### D4 登录不完整宿主的 Cookie 认证

浏览器会话（快照密钥、会话策略、CSRF 策略）只在登录装配为 `Complete` 时装到宿主上，
与登录、登出、会话内省路由的注册条件相同。会话配置存在但登录不完整的宿主按仅 bearer 运行，
启动时打印一行静态告警；此前签发的 Cookie 得到正常的未认证响应，不是 500。
P-00 矩阵 M-06..M-10 的目标状态（仅 bearer）不变；本决定让实现与矩阵一致。

证据：门控判定的真值表单元测试（`Complete` × 密钥 × 策略 × CSRF 共 16 种组合），以及一条经
生产装配路径的真实监听器回归（完整配置下签发的 Cookie 可用，作为阳性对照；同库同密钥、去掉
登录前置后重启；同一 Cookie 未认证，`/health` 仍为 200）。

### D5 合入前证据缺口

1. `reload_pg.rs` 的系统表精确集合补上 `of_browser_session`；先在 PostgreSQL 上观察到失败再修。
2. 新增带数据旧库升级测试：SQLite 覆盖每一个旧版本并默认执行；PostgreSQL 版本在 `embedded-pg`
   下 ignored 执行。
3. 浏览器会话的 PostgreSQL 用例（含 3 个库内单元用例）合入前在本机缓存的 18.6.1 二进制上完整
   跑一遍并记录结果。
4. `issuance_race/` 的 4 个草稿不入库（理由见 §4、§6）。

### D6 回滚

迁移保持前进式，不启用迁移器的 ignore-missing。运维手册写明：迁移对不启用登录的部署同样执行；
升级前先备份；升级后旧版本二进制拒绝打开该库；手工回滚必须依次删会话表、删 `of_user.disabled_at`
列、删两条迁移账本行，只删账本行会使再次升级失败；另一条路是恢复升级前的备份。
回滚步骤在两个后端上各演练一次，演练方式与局限如实写入手册。

### D7 保留调度器

调度器保持无条件运行：停用登录后仍要清理已有的会话行。一次运行没有检查到任何候选行时不再
打印汇总行；有确认删除时照常打印。写事务前的预检查不做。

### D8 18.6.1 的 CI 路线

浏览器会话的 PostgreSQL 用例把版本钉在 18.6.1 且拒绝在测试内下载。CI 采用显式预取：独立步骤把
该版本的二进制放入测试期望的缓存路径，校验钉住的 SHA-256，并确认它能在这台 Runner 上执行。
已核实存在可校验的固定来源（第 6 节第 18 条）。整个 job 只用这一个 PostgreSQL 来源：driver 的
`--parity`、`--rotation-pg` 与 `embedded-pg` 存储用例都用预取的 18.6.1，与本地的证据同一版本；
不依赖 Runner 镜像自带的 PostgreSQL。第一轮设想的「用镜像自带的二进制并断言主版本」作废，
理由见第 3 节。

## 6. 行动前核实的事实

以下每一条都由主会话读源码、读锁文件或运行命令核实；括号内是依据。标注「盘点报告」的来自
只读盘点 agent 的逐文件清点。

**引用与范围**

1. `HEAD`、本地 `main`、`origin/main` 同为 `9cbaaf80`（`git fetch origin` 之后 `git rev-parse`）。
2. `.gitignore` 落实后工作区条目由 12,704 降为 613；`.tmp-*`、`docs/foundry/`、`docs/images/`、
   `docs/README.md`、`__pycache__/` 均被忽略（`git check-ignore`）。`crates/` 与 `.planning/` 之外
   只剩 `GLOSSARY.md` 与运维手册两个未跟踪文件。

**CI 与测试**

3. `crates/ontoforge-storage/tests/reload_pg.rs:71-107` 断言系统 schema 的表精确集合，其中没有
   迁移 0007 新增的 `of_browser_session`；该用例被现有 `integration` job 选中，不修则 PR 的
   `integration` job 必红。全仓只有这一处精确表集合断言（SQLite 的孪生用例 `reload.rs` 只断言
   编辑表的列集合）。
4. ignored 用例（盘点报告）：本次合入范围内 82 处（auth 24、server 2、ontoforge 3、storage 53），
   现有 CI 只选中 3 个；28 个只需 SQLite 或回环，54 个需要 PostgreSQL。浏览器会话的 PostgreSQL
   用例在 `#[cfg(feature = "embedded-pg")]` 内，版本钉为 `=18.6.1`，要求二进制已缓存在
   `<home>/.theseus/postgresql/18.6.1/bin/`，缺失即拒绝而不是下载。
5. `Cargo.toml` 以 `default-features = false` 引入 `postgresql_embedded = "0.21.0"`
   （features：`tokio`、`theseus`、`tls-rustls-aws-lc-rs`），由 `ontoforge-storage` 的
   `embedded-pg` feature 启用（`Cargo.toml:51`、`crates/ontoforge-storage/Cargo.toml:15`）。

**迁移与回滚**

6. 迁移 0007（两个方言）是不带 `IF NOT EXISTS` 的 `CREATE TABLE of_browser_session` 加 4 个
   `CREATE INDEX`；0008 是 `ALTER TABLE of_user ADD COLUMN disabled_at`（PostgreSQL `timestamptz`，
   SQLite `TEXT`）。因此只删迁移账本行不能回滚：对象仍在，再次升级会失败。
7. sqlx-core 0.9.0 的 `validate_applied_migrations` 在 `ignore_missing == false`（默认）时，对账本中
   源码清单没有的版本返回 `MigrateError::VersionMissing`
   （`sqlx-core-0.9.0/src/migrate/migrator.rs:363-380`）。只含迁移 0001–0006 的旧版本二进制打开
   已升级的库会在版本 7 处被拒绝。
8. 锁定的 `libsqlite3-sys` 0.37.0 启用了 `bundled`（`Cargo.lock` 中它依赖 `cc`），捆绑 SQLite
   3.51.3；`ALTER TABLE ... DROP COLUMN` 需要 3.35.0 及以上，满足。
9. 迁移器在 `crates/ontoforge-storage/src/store.rs:213`（SQLite）与 `:327`（PostgreSQL）用
   `sqlx::migrate!` 内联构造；sqlx 0.9.0 提供公开的 `Migrator::run_to`，测试可以自行构造同一个
   迁移器把库迁到旧版本。PostgreSQL 的系统 schema 由 `[store]` 的 `schema_sys` 指定，默认
   `ontoforge_sys`（`crates/ontoforge-engine/src/config.rs:577`）。

**登录不完整宿主的 Cookie 认证**

10. `crates/ontoforge/src/serve.rs:301-303` 无条件把快照密钥、会话策略、CSRF 策略装到宿主；
    `crates/ontoforge-server/src/cookie_auth.rs:142-150` 只要密钥与策略同时存在就认证 Cookie；
    而登录、登出、会话内省路由以登录装配 `Complete` 为条件挂载
    （`crates/ontoforge-server/src/lib.rs:277`、`:290`）。结果是：配置了会话但登录不完整的宿主仍
    接受 Cookie，并且没有登出路由。这与 P-00 矩阵 M-06..M-10 的目标状态（仅 bearer）相矛盾。
11. `Complete` 蕴含回调（即 `[browser_request_proof]`）与会话策略均已就绪
    （`crates/ontoforge-server/src/console_login.rs:239-277`），所以在装配层按 `Complete` 门控后，
    Cookie 认证开启时 CSRF 策略必然存在。
12. Cookie 认证只在 `cookie_auth.rs:143` 一处求值（登录签发、登出、内省读取同一组宿主字段）。
    变更意图的 CSRF 校验在同文件 `:193-220`，证明策略缺失时同样返回 `403 CSRF_MISMATCH`。
13. 波及面：经 `run_with_shutdown` 的会话证据用例（`console_session_evidence.rs`、
    `console_session_introspection.rs` 的阳性用例）都使用 `full_console_config(PENDING_LOGIN)` 并以
    `assert_complete_login_runtime` 断言，不受门控影响；`browser_session_startup.rs` 只断言启动
    结果与校验顺序。

**保留调度器与测试草稿**

14. 保留调度器（`crates/ontoforge-server/src/session_retention.rs`）在 `serve` 生命周期内无条件
    运行：启动后立即一次（`:105`），之后每 3600 秒加最多 600 秒抖动（`:31`、`:36`）。
    `emit_run_summary`（`:298-306`）的抑制条件是 `batches == 0 && examined == 0`，而空跑也会累计
    1 个 batch，所以零行时仍打印一行汇总。`crates/ontoforge-server/tests/session_retention.rs`
    没有断言该 stderr 行。
15. `crates/ontoforge-storage/tests/browser_sessions/issuance_race/` 的 4 个文件未在
    `browser_sessions.rs` 注册，并引用不存在的 `super::issuance` 模块（`validated_token`、
    `write_disabled_user_row`、`user_row_texts`）；D-01.2 SUMMARY 已裁定它们被库内测试取代。
    库内 `issuance_atomicity_tests`（`src/browser_sessions/mod.rs:684`）含 3 个 PostgreSQL 单元用例
    （`:1313`、`:1440`、`:1468`）。

**隐私与依赖**

16. 合入候选逐路径扫描：规划类 Markdown 对凭据、私钥、令牌、邮箱、内网地址零命中；工程文件
    48 处命中全部是合成夹具（如 `user:pass@console.example`、运行时拼接的 DSN）；未跟踪的规划
    Markdown 对公司名、内网名、真实 IdP 标识零命中。
17. `Cargo.lock` 相对 `9cbaaf80` 只新增 6 个包（`aead`、`chacha20poly1305`、`cipher`、`inout`、
    `poly1305`、`universal-hash`），没有任何既有包的版本变化；已跟踪测试文件的改动是机械性的
    （`ServerHost` 新字段、`SigningAlgorithms`、`of_user.disabled_at`）。

**钉死的 PostgreSQL 二进制**

18. 存在可校验的固定来源：公开仓库 `theseus-rs/postgresql-binaries` 的 tag `18.6.1`，资产
    `postgresql-18.6.1-x86_64-unknown-linux-gnu.tar.gz`（40,484,450 字节），SHA-256 为
    `e84b02dd8d0ce5879fb697330a789231c8b8f8d958dae3ad4d90fecc710b1315`。三个来源互相印证：
    发布页 API 的 `digest` 字段、发布的 `.sha256` 附件，以及主会话自行下载后计算的结果。
    这正是 `postgresql_archive` 0.21.0 的 `theseus` 配置默认使用的来源
    （`configuration/theseus.rs:4`），资产名规则是 `postgresql-{version}-{target}.tar.gz`。
19. 归档只有一个顶层目录，解包后的布局是 `<home>/.theseus/postgresql/18.6.1/{bin,lib,share,include,...}`，
    与本机缓存的布局一致；精确版本要求下，安装目录已存在时 `postgresql_embedded` 不发起网络
    请求（`postgresql_embedded-0.21.0/src/postgresql.rs:112-127`、`:175-221`）。
20. 归档内的 `target-validation.json` 记录目标校验环境为 `ubuntu-24.04-arm`，二进制引用的最高
    glibc 符号版本是 `GLIBC_2.34`，`libssl`、`libcrypto`、`libxml2` 等共享库随归档的 `lib/` 自带
    （`runtime-dependencies.json` 的 `bundled` 列表，Debian 12 软件包）。`ubuntu-24.04` 的 glibc
    是 2.39，可以运行。
21. `cargo fetch --locked` 会把只在 `embedded-pg` 下启用的依赖一并取回：Cargo（tag `rust-1.98.0`）
    的 `ops::fetch` 经 `resolve_with_registry` 以 `CliFeatures::new_all(true)`、`HasDevUnits::Yes` 和
    全部 target 解析（`src/cargo/ops/resolve.rs:352-367`）。CI job 里「先预取、之后全部离线」成立。
22. theseus 构建的 configure 参数（归档内 `build-manifest.json`）没有覆盖 socket 目录，服务端保持
    源码默认值 `/tmp`；构建环境是 Debian 12（glibc 2.36）。driver 的 `pg_ctl start` 不带 `-k`，
    在 `ubuntu-24.04` 上不会撞上 PGDG 打包的 `/var/run/postgresql`。job 里已不使用 runner 镜像
    自带的 PostgreSQL。
23. `postgresql_embedded` 的默认 `Settings` 是 `port: 0`，数据目录与口令文件各是一个新建的临时目录
    （`settings.rs:72-120`）。CI 的存储用例并行运行不会撞端口或数据目录；job 仍按本地证据的条件
    串行运行它们，因为其中有用例依赖锁等待的时序。

**验证环境**

24. 仓库位于机械硬盘，默认 `target/` 上的测试二进制链接是 I/O 受限：96 分钟只链接了 194 个目标中的
    93 个（磁盘队列 10 到 23，吞吐 3 到 15 MB/s）。本轮验证改用固态盘系统临时目录下的 target
    （经 `CARGO_TARGET_DIR`，仓库不改动），冷建 12 分钟链接 161 个目标。实测与依据见
    `.planning/quick/261212-un3-phase-13-gitignore-csrf-console-ci-job-c/findings.md`。

**本机回环**

25. 2026-12-12 23:57 全量基线（执行器动手之前的树）在本机退出码 101：206 个套件中 14 个失败，
    2150 个用例通过、76 个失败、150 个忽略。76 个失败全部落在依赖回环监听器的套件。与项目代码无关的
    Python 探针：`127.0.0.1` 裸 TCP 300 次重置 110 次（另三轮各 200 次，重置 88、62、70 次），HTTP
    300 次重置 60 次；重置全部发生在读取响应时，错误码 `WSAECONNRESET` (10054)，服务端无任何错误；
    `::1` 的连接 100 次全部在连接阶段失败，错误码 `WSAEACCES`。140 条 panic 中 134 条带该重置（直接
    或经 reqwest 与 hyper 包装），其余 6 条是传输错误的连带结果。
26. 归因线索（未在今天重新定罪）：同一症状在 2026-12-03 出现过，当时 A/B 对照确认是 AdGuard 的
    WFP 驱动，负责人退出后转绿。机器在 2026-12-11 09:40 重启，AdGuard 服务自启动并恢复运行，之后
    本机没有跑过监听器测试；它的 WFP 驱动 `adgnetworkwfpdrv.sys` 自 2026-11-12 起未变（8.0.94.0）。
    未排除的混杂因素：重启当天安装了 Windows 安全更新 KB5143579；Clash 的 TUN 处于 Up 状态。
27. 公开资料（AdGuard for Windows 官方仓库）：issue #6242 记录 `Filter localhost` 开启时 IPv4 回环上
    的 TCP 载荷被截断，只关掉这一个选项即恢复，保护与服务照常运行；issue #6260 记录回环 TCP 被终结后
    重新转发，把 `127.0.0.0/8` 与 `::1/128` 加入过滤排除列表即消失；issue #5747 请求把默认开启的
    `Filter localhost` 改为默认关闭。三条都仍是 open。它们说明回环过滤有已知的兼容性问题，不是本机
    故障原因的证明。
28. 对照：`main`（`9cbaaf80`，工作树 0 条改动）在同一环境下跑 `trino_resilience` 与 `error_diagnostics`
    两个监听器套件（源码与本分支完全相同），分别为 28 通过 3 失败、1 通过 3 失败，失败的用例名与数量
    与本分支基线一致。同一失败模式在 `main` 上成立，不是本分支引入的回归。

## 7. 提交序列

（分层提交完成后补入提交哈希。）
