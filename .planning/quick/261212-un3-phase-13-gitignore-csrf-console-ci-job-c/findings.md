# 261212-un3 findings

决策与已核实事实的唯一归属是
`.planning/phases/13-admin-console-contract/13-INTEGRATION-DISPOSITION.md`（下称决策记录）。
本文件只记录 quick 任务自身的执行取舍，不重复那里的内容。

## TDD 取舍（逐任务）

| 任务 | 是否 test-first | 说明 |
|---|---|---|
| Task 1 路由清单 CSRF 守卫 | 是 | 纯测试任务，不改生产代码。敏感性证明：临时让证明校验无条件通过，守卫用例必须失败；恢复后逐字节比对源文件再复跑 |
| Task 2 CI job | 否 | YAML 与 shell 步骤没有可先写的单元测试；验证方式是 YAML 可解析、步骤与设计逐条对照，以及 PR 上的真实运行 |
| Task 3 文档对账与分层提交 | 否 | 文档与 git 操作；验证方式是每个中间提交的 `cargo check` 与最终树的逐文件 blob 比对 |
| Task 4 Cookie 认证失效关闭 | 是 | 回归测试先红（去掉登录前置后旧 Cookie 仍返回 200）后绿；门控判定另配 16 行真值表 |
| Task 5.1 `reload_pg` 表集合 | 是 | 先在 PostgreSQL 上观察到失败，再修 |
| Task 5.2 带数据旧库升级 | 不适用 | 验证的是既有迁移，没有新生产逻辑。用一条故意写错的断言确认测试会失败，再改为正确断言 |
| Task 5.3 PostgreSQL 套件本地运行 | 不适用 | 只运行并记录，不改测试 |
| Task 6 调度器空跑静默 | 是 | 「空跑不产生汇总行」的单元测试先红后绿 |
| Task 7 回滚演练 | 不适用 | 演练脚手架不入库，不是产品测试 |

## 执行安排

- 两个执行器并行，文件集互不重叠：server 侧（`crates/ontoforge-server`、`crates/ontoforge` 的 Rust
  源码与测试）与 storage 侧（`crates/ontoforge-storage`、`crates/ontoforge/tests/data/*.py`）。
- CI job 由单独的执行器负责 `.github/workflows/ci.yml`。
- 基线 `cargo test --workspace` 退出之前不改 `crates/` 下的任何文件，避免污染基线。
- 执行器不暂存、不提交；主会话在最终验证之后统一做分层提交。

## 验证用的 Cargo target 目录改到固态盘（2026-12-12 23:35）

现象：基线 `cargo test --workspace` 从 21:53 开始编译，到 23:28 仍在链接测试二进制，96 分钟只完成 194 个目标中的 93 个。

实测（性能计数器与进程表，四次采样）：

| 观测项 | 数值 |
|---|---|
| 仓库所在盘 D: | SATA 机械硬盘（ST1000DM003）；C: 是 NVMe 固态 |
| D: 磁盘忙碌度 | 1083% 到 2348%，队列长度 10 到 23 |
| D: 吞吐 | 读 3.3 到 8.1 MB/s，写 0 到 15.4 MB/s |
| C: 磁盘忙碌度 | 0% |
| 单个 `link.exe` | CPU 9 到 16 秒，实际运行 5 到 22 分钟，工作集 1.2 到 3.4 GB |
| 系统提交内存 | 73.5 / 80.2 GB |

结论：瓶颈是机械盘上的随机 I/O，不是 CPU。全 workspace 共 182 个测试目标、11 个库目标、1 个可执行目标，
其中绝大多数依赖本轮改动的 crate，每次全量验证都要重新链接。

决定：验证用的 target 目录改为系统临时目录下的 `otgt`（`$LOCALAPPDATA/Temp/otgt`，通过 `CARGO_TARGET_DIR` 指定，
仓库不改动），并发数 8。依据：仓库没有 `.cargo/` 配置，也没有写死 target 路径的测试（全部经 `CARGO_BIN_EXE_*`），
换 target 目录不改变被测代码。机械盘上已链接的 93 个二进制留在原处，不删除。
两个执行器的任务书以修订 1 同步了这条变化和新闸门（`BASELINE_DONE` 标记文件）。
路径长度与原 target 路径相当（38 对 37 个字符），不会引入新的长路径问题。

遗留建议（不在本任务范围）：把项目的 `build.target-dir` 指到固态盘，或把仓库迁到固态盘。

## 本地基线（2026-12-12，主工作树）

- `cargo fmt --all --check`：通过。
- `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`：通过。
- `cargo clippy -p ontoforge-storage --features embedded-pg --all-targets --locked --offline -- -D warnings`：通过。
- `cargo test --workspace --locked --offline --no-fail-fast`：退出码 101。
  206 个套件：192 个通过，14 个失败。2226 个用例：2150 个通过，76 个失败，150 个忽略。
  失败的 76 个全部落在依赖回环监听器的套件（`console_*`、`serve`、`cli_l2_identity`、`cli_shutdown`、
  `cli_stdio`、`error_diagnostics`、`trino_resilience`、`mcp_*`、`cache_control::tests`）。
  第一次（机械盘 target，21:53 起）在 23:35 中止，没有测试结果，不计入证据。
  第二次（固态盘 target，23:36 起，`-j 8`，构建 14 分 32 秒）得到上面的数字；失败原因见下一节。
  fmt 与两次 Clippy 跑在机械盘 target 上，它们是纯检查，不链接二进制，结果不受影响。

## 本机回环连接被重置（2026-12-12 23:57 发现）

**现象与量化**（与项目代码无关的 Python 探针，脚本在本任务目录之外，只输出计数）：

| 观测 | 结果 |
|---|---|
| `127.0.0.1` 裸 TCP 回显，300 次 | 重置 110 次 |
| `127.0.0.1` HTTP，300 次 | 重置 60 次 |
| `127.0.0.1` 裸 TCP，3 轮各 200 次 | 重置 88、62、70 次 |
| 重置发生的阶段 | 连接与发送都成功，读取响应时收到 `WSAECONNRESET` (10054)；服务端无任何错误 |
| `::1` 连接，100 次 | 全部在连接阶段失败，`WSAEACCES` |
| 连接空闲回环端口，40 次 | 全部正常 `WSAECONNREFUSED`；已建立连接的源端口未被改写 |

基线里 140 条 panic：134 条带重置（直接的 `ConnectionReset`，或经 reqwest 与 hyper 包装的同一错误，文本为
「远程主机强迫关闭了一个现有的连接」）；3 条是没有错误文本的连带结果（连接被对端终止）；3 条是断言失败，
逐条核对过，都是传输错误的后果（`error_diagnostics` 期望 `Decode` 却拿到传输错误；`trino_resilience` 两例的
超时与 DELETE 因连接被重置而没有形成）。没有独立于传输失败的断言失败。

**对照**：把 `main`（`9cbaaf80`，工作树 0 条改动）检出到临时工作树，在同一环境、同一 target 目录跑两个源码与本分支
完全相同的监听器套件。`trino_resilience` 28 通过、3 失败；`error_diagnostics` 1 通过、3 失败；失败的用例名与
数量都和本分支的基线一致。同样的失败模式在 `main` 上成立，不是本分支引入的回归。临时工作树已删除。

**归因**（未在今天重新定罪）：

- 同一症状在 2026-12-03 出现过，当时 A/B 对照确认是 AdGuard 的 WFP 驱动，负责人退出 AdGuard 后监听器测试转绿。
- 机器在 2026-12-11 09:40 重启。AdGuard 服务是自启动，随开机恢复运行；之后本机没有跑过依赖监听器的测试。
- AdGuard 的 WFP 驱动 `adgnetworkwfpdrv.sys` 自 2026-11-12 起未变（8.0.94.0）；主程序是 nightly（8.1.5705），2026-12-05 更新过。
- 未排除的混杂因素：重启当天安装了 Windows 安全更新 KB5143579；Clash 的 TUN（`Meta Tunnel`）处于 Up 状态。
- `::1` 上的 `WSAEACCES` 与 `127.0.0.1` 上读响应时的重置都是过滤层行为，但具体是哪一个过滤驱动只有 A/B 能确定。

**公开资料**（AdGuard for Windows 官方仓库的 issue，经 `gh api` 取回原文）：

- #6242（2026-09-29 起 open）：`Settings → App settings → Advanced settings → Filter localhost` 开启时，
  IPv4 回环上的 TCP 载荷被截断；只关掉这一个选项（保护与 `Adguard Service` 照常运行）即恢复。
- #6260（2026-10-08 起 open）：回环 TCP 被终结后重新转发；把 `127.0.0.0/8` 与 `::1/128` 加入过滤排除列表即可消失。
- #5747：请求把默认开启的 `Filter localhost` 改为默认关闭，原因是已知的兼容性问题。
- 知识库「Advanced settings」：`Filter localhost` 的描述是允许过滤回环流量。

**处理**（与匿名 agy 第三轮意见对照，方向一致，无实质分歧）：

| 议题 | 结论 |
|---|---|
| 回环故障期间网络类测试的结果 | 一律不计为证据。被重置打断的「红」是错误原因导致的红，与「绿」同样无效 |
| 负责人动作之前推进什么 | 纯函数单元测试、SQLite 测试、编译检查、文档、提交整理；网络类测试代码可以先写，证据标为待补 |
| 必须停下什么 | 推送、合入、`/review`；Task A、B 的证据；S1、S3、S4；最终全量验证 |
| 测试本身 | 不加重试、不跳过、不标记 flaky、不改断言；不靠反复重跑直到碰巧全绿 |
| 过滤软件 | 未经负责人同意不停止、不修改、不加排除规则 |
| 长期建议 | 关闭 `Filter localhost` 或把回环网段加入排除列表；测试前先跑回环健康探针 |

未采纳的 agy 建议：推送分支让 Linux CI 先跑（中间状态不推送，超出当前授权）；WSL2 冷构建（需要在负责人的
WSL 里安装工具链）；把测试与实现拆成先红后绿的两个提交（保持每个提交测试为绿，红绿证据记录在 SUMMARY）。
采纳的补充：用 `main` 的代码在本机跑同一类监听器套件做对照。

**需要负责人做的动作**（三选一）：关闭 AdGuard 的 `Filter localhost`，或把回环网段加入它的过滤排除列表（长期，
保留防护）；或像 12-03 那样暂时退出 AdGuard；或暂不处理，本轮止步于网络无关的工作与本地提交，不推送不合入。
负责人处理之后先用探针确认回环恢复（重置 0 次），再重跑基线。

## 回环故障期间的进展（2026-12-13 00:00 至 00:30）

00:20 复测探针，故障仍在：`127.0.0.1` 上 100 次里 25 次读响应被重置，`::1` 上 100 次全部在连接阶段被拒。
另有一个诊断点（server 执行器测得）：`127.0.0.2` 上 24 次全部干净。它只用于诊断，没有拿来改测试。

| 项 | 状态 | 证据 |
|---|---|---|
| Task 5.1 `reload_pg` 表集合 | 完成，红绿各一次，均有效 | 未改动的夹具、嵌入式 18.6.1。红灯（00:40:43）：断言失败 `system tables only`，左边的集合多出 `of_browser_session`；改动一行之后绿灯（00:44:17）：1 个通过。两份输出里连接重置的标记都是 0，运行前后没有遗留的数据库进程或数据目录 |
| Task 5.2 带数据旧库升级，SQLite | 完成，已审 | `crates/ontoforge-storage/tests/upgrade_populated.rs`；故意写错的断言在 `left: Some(行)`、`right: None` 处失败，改对后 1 个通过；逐版本追踪 3 到 7 各自升到 8 |
| Task 5.2，PostgreSQL | 只编译通过 | `--no-run` 退出码 0；ignored 清单里只有 `pg::pg_upgrade_keeps_the_user_row`；运行等回环恢复 |
| Task 5.4 fixture 文档字符串 | 完成 | 两处过时表述改为现状；另一条写「清理在 `finally` 里」与代码不符（实际在 `__exit__`，`__enter__` 失败时也会调用），已改准；`test_console_pg_fixture.py` 25 个通过 |
| Task 6 调度器空跑静默 | 完成，红绿有效 | 红灯一：编译错误（`run_summary` 不存在）。提取函数并保留旧行为后，红灯二：断言失败（`left: Some("…examined 0 candidate rows…")`、`right: None`）。绿灯：2 个通过。全为纯单元测试，不依赖网络 |
| Task 2 CI job | 完成，18 步 | `validate_ci.py` 退出码 0，+216 行，0 个 CR，15 段脚本在 Git Bash 里 `bash -n` 全部通过；新增 `upgrade_populated` 的发现守卫与串行运行一步。头注释里「存储用例拒绝下载」只对钉了 `=18.6.1` 的两个浏览器会话套件成立：升级测试走 `support::pg_store()`，用的是 `Settings::default()`，二进制缺失时这个 crate 默认会下载，CI 上不下载只是因为预取步骤先装好了。注释已按此改准 |
| Task 1 路由清单守卫 | 代码完成并审阅；通过率与敏感性证明只有补充证据 | 见下文「补充证据」 |
| Task 4 失效关闭 | 红灯有效，生产改动已在红灯之后落地；回归测试的绿灯只有补充证据 | 红灯在未改动的 `127.0.0.1` 夹具上观察到：断言失败，`left: 200`、`right: 401`（00:22:59）。生产改动在其后（00:24:34）。真值表的红灯是编译错误，绿灯 1 个通过。回归测试在原样夹具上另有 1 次完整运行通过，但那是执行器 40 次尝试里的 1 次，其余 39 次死在夹具读响应时的连接重置，没有一次是断言失败；这种反复尝试不作为取证方法，该次通过也只与补充证据同等看待 |

三处取舍：

- **升级测试的 PostgreSQL 半边要进 CI job。** 它是 `#[ignore]` 且被 `embedded-pg` 门控，原先不在 job 的目标清单里，
  在 CI 上永远不会运行。已安排 CI 执行器补一个发现守卫加串行运行的步骤。
- **CI 注释里「本地证据产生于这台服务器」一句改掉。** 本机 theseus 缓存只有 `18.6.1` 一个版本（`initdb (PostgreSQL) 18.6`），
  但 S-25 与 P-11 的最终证据记录只写了「cached binaries」，没有版本号，驱动接受任意一个已缓存的 bin 目录。这句话没有可复核的出处。
  改成能站住的说法：预取的 18.6.1 与存储套件钉住的 `=18.6.1` 是同一个发行版，整个 job 只用一台服务器。
- **不把测试夹具改绑到 `127.0.0.2`。** 那是为了绕开一台出故障的机器去改产品测试，而且会波及所有 console 套件。

**补充证据（不计为落地依据）**。server 执行器在请示之前做过一次实验：把共享夹具的监听地址临时改成 `127.0.0.2`
（本机的过滤层不拦这个地址），在主工作树里跑 `ontoforge` 这个 crate 的 console 套件，随后把夹具恢复。
恢复后与实验前的备份逐字节相同（`cmp` 退出码 0；`reserve_loopback_addr` 仍绑 `127.0.0.1`），断言没有改动。结果：

| 套件 | 结果 |
|---|---|
| `console_cache_control` | 12 通过 |
| `console_login_startup` | 13 通过 |
| `console_logout` | 14 通过 |
| `console_route_inventory` | 5 通过（含 Task 1 的守卫） |
| `console_session_evidence` | 10 通过（含 Task 4 的回归测试） |
| `console_session_introspection` | 8 通过 |
| 敏感性证明：临时让 CSRF 证明校验无条件通过 | 两条变更路由的用例按断言失败（登出得到 `204`、动作得到 `400`，期望都是 `403`），其余 3 条通过；`cookie_auth.rs` 恢复后与备份逐字节相同 |

同一份守卫测试在恢复后的 `127.0.0.1` 上再跑一次作对照：4 条死于连接重置。

定性：这组结果说明代码与测试逻辑在干净的回环路径上是正确的，失败只来自本机的过滤层。但它不是「入库的测试原样通过」，
所以只作补充；落地仍以原样测试在健康回环上的结果（或 Linux CI）为准。夹具改动没有入库。

**故障期间的取证规则**：一条用例跑到自己的断言、输出里没有任何连接重置，这次观察才有效；死于重置的观察无效。
不为拿到通过而反复重跑。S1 的红灯允许恰好一次尝试，被打断就等回环恢复。

**全 workspace 闸门抓到的一处编译失败（2026-12-13 00:39）**：`cargo clippy --workspace --all-targets` 退出码 101，
`ontoforge` 的测试目标 `cli_shutdown` 与 `cli_l2_identity` 无法编译。根因是 `crates/ontoforge/tests/unit/serve.test.rs`
被编译三次：作为 `src/serve.rs` 的 `mod tests`（`serve.rs:452-454`），以及被 `tests/cli_shutdown.rs:9` 和
`tests/cli_l2_identity.rs:9` 用 `include!` 放进各自的模块。后两处里 `super` 是测试 crate 的根，只能看到
`run_with_shutdown`。Task 4 的真值表测试引用了 `serve` 模块的两个私有项，于是只在库自己的单元测试里成立；
执行器的单元绿灯只跑了 `--lib`，没有碰到。单包、单目标的 Clippy 与测试都发现不了它，只有全 workspace 的
`--all-targets` 能发现。

修法（执行器在收到主会话指令之前已自行完成，主会话审后接受）：真值表测试原样放进 `src/serve.rs` 末尾的内联
`#[cfg(test)] mod browser_session_installation_tests`，并注明内联的原因；`serve.test.rs` 恢复到改动前的内容，
与 HEAD 逐字节相同，没有净改动。不把私有函数或常量改成 `pub`，不给共享文件加条件编译，不新增文件。
这与 server crate 里 `session_retention.rs` 内联 `loop_tests` 的做法一致。

**S3 的范围（回环恢复后照此执行）**：`.github/workflows/ci.yml` 的 `integration` job 对 PostgreSQL 跑的是
`cargo test -p ontoforge-storage --locked --test conformance_pg --test reload_pg --test scope_store --test migrate_pg
--test history_masking --test import -- --ignored`，服务器是 17.11 的服务容器，经 `ONTOFORGE_PG_URL` 指定。
本地复跑时不设 `ONTOFORGE_PG_URL`（不碰共享库），改用 `--features embedded-pg`，由 `support::pg_store()` 起嵌入式 18.6.1
的一次性集群；再加浏览器会话的三组：`--test browser_sessions`、`--lib`（3 个库内用例）、`--test upgrade_populated`，
都带 `-- --ignored --test-threads=1`。

**落地脚本的缺陷（2026-12-13 00:53，预演发现）**：`land.sh` 原先用 `cp -p` 把主工作树的文件拷进临时工作树，`-p` 保留原始
修改时间。第 1 层检查时 cargo 已经用旧内容编译过 `ontoforge-schema`；第 2 层拷入新的 `ir/mod.rs` 后，它的修改时间比上一次
编译更早，cargo 据此判定文件没变，复用了旧的编译产物，没有重新编译。新出现的测试文件是全新的 target，对着旧的库编译，
于是报 `no ManagementPermission in ir`。危险之处不在于这一次失败，而在于换一层就可能反过来：改动没被重新检查，「能编译」
的结论来自旧产物。

修法：拷贝不保留修改时间并 `touch`；另加一道防线，改了代码的层（第 1 到第 9 层）若检查日志里没有任何 workspace crate
被重新检查，就报错退出（退出码 7）。同一类风险在别处也存在：从备份恢复源文件时若保留旧的修改时间，cargo 同样可能不
重新编译，之后跑的仍是改动过的二进制。敏感性证明里「恢复后再跑」的那一步，必须确认确实重新编译了。
Task A 的那次证明没有踩到：恢复后的运行里两条变更路由的用例是通过的，若仍是旁路版本它们会失败。

**预演结果（2026-12-13 00:56 到 00:59）**：修复后的脚本把 13 层全部走完，每层的 `cargo check --workspace --all-targets` 通过，
9 个改代码的层各自重新检查了 1 到 11 个 workspace crate；合计 200 个文件，新增 54,495 行，删除 116 行。各层的文件数等于
清单条目数减去已在依赖层提交的 `Cargo.toml`。最后的树比对报了两处不一致，原因是 server 执行器在两个文件被拷走之后
又各改了一行注释（去掉注释里的「today」），不是分层问题。预演用的临时工作树已删除，分支没有移动，索引没有变化。
正式落地在文档定稿之后重建，不沿用预演的提交。

**server 执行器改动的审阅（2026-12-13 01:05，以它开工时留在仓库外的副本为基线逐文件比对）**：

- `tests/console_host_support/mod.rs`：`expected_proof` 从内省测试原样搬来并改为 `pub`；`raw_get` 拆出内部的 `raw_exchange`，
  发出的请求字节与原来相同；新增支持任意方法与请求体的 `raw_request`；`reserve_loopback_addr` 仍绑 `127.0.0.1`。行为等价。
- `tests/console_session_introspection.rs`：只移出 `expected_proof` 并删掉两个因此不再使用的导入。
- `tests/console_session_evidence.rs`：只新增回归测试 `incomplete_login_host_rejects_previously_issued_cookie`，
  含阳性对照、非空过的装配断言（重写后的配置确实装配不出完整登录）、`/health` 200、登录路由 404、同一枚 Cookie
  得到 `401 UNAUTHENTICATED`。
- `src/serve.rs`：门控函数、警告常量、装配处的三行替换；真值表测试在文件末尾的内联模块里。
- `src/cookie_auth.rs`：与执行器实验前的备份逐字节相同，没有净改动。
- `src/cache_control.rs`：Task D 只改了文件头注释里关于登出与会话内省路由的一句，改为「自 P-09 和 P-10 起已挂载」。

01:01 到 01:02 在这棵树上复跑：`cargo fmt --all --check`、全 workspace 严格 Clippy、`embedded-pg` 那一遍 Clippy，退出码都是 0。
此后 `crates/` 下只有 `cookie_auth.rs` 被重写过一次（01:04:02，执行器做敏感性证明后的恢复步骤），内容与备份逐字节相同。

**提交清单对账**：13 个清单里的路径都在磁盘上，没有路径落在两个层里造成冲突（4 个 `Cargo.toml` 同时出现在依赖层和
各自的层，是有意的：依赖层先带最终内容提交，后一层再列一次是空操作）。对账时发现 5 个阶段文档
（`13-01-CONTRACT.md`、`13-01-PLAN.md`、`findings.md`、`progress.md`、`task_plan.md`）在分配表里归第 12 层，
却没进第 12 层的清单，已补入（304 到 309 项）。`crates/ontoforge/tests/unit/serve.test.rs` 一度被 Task 4 改动，
后来恢复到与 HEAD 相同的内容，没有净改动，不需要进清单。

文档对账：运维手册第 10 节原句「没有候选行的运行不打印任何内容」会被读成「第一批失败的运行什么都不打印」，
已改为「没有汇总行，但失败的那一批自己有一行」。阶段 `progress.md` 里一句现在时态的「已提交并合入 `main`」
改为以本 quick 任务的 SUMMARY 为准，避免在本地提交之后、合入之前与事实不符。

## 等待负责人处理回环期间（2026-12-13 01:05 起）

01:05 复测探针，故障原样：`127.0.0.1` 上 200 次里 102 次（纯 TCP）和 70 次（HTTP）读响应被重置，`::1` 上 100 次全部在
连接阶段被拒。

**server 执行器在原样夹具上的逐用例观察**（它的收尾报告，已对照它留下的逐次运行样本核对；夹具监听 `127.0.0.1`，测试未改）：

- Task A 敏感性：01:03:26 把 `cookie_auth.rs` 第 209 行改成 `if false {`，01:04:01 编译完成，可执行文件拷到 `otgt` 之外，
  01:04:02 源文件恢复（`cmp` 退出码 0）。随后 24 次串行运行那个变异体副本：两条变更路由的守卫用例 0 次通过；
  其中 8 次到达守卫自己的断言（变更动作路由 5 次，`must be exactly 403, got 400`；登出路由 3 次，`got 204`），
  其余次数在到达断言之前被复位。
- Task A 通过：恢复后的构建分三批共 120 次串行运行。反向约束 120 次全部通过；`/mcp` 行 9 次、变更动作路由 4 次、
  登出路由 5 次、读路由 11 次通过；120 次里没有一次守卫断言失败，也没有一次是 5 个用例同时通过。
- Task B 回归：40 次串行运行里通过 2 次，其余 38 次在夹具读响应时被复位。
- 照原样执行的 `cargo test -p ontoforge --test console_route_inventory`（01:05:18 到 01:05:48）退出码 101：1 个通过、4 个失败，
  4 个都是夹具读响应时的 `ConnectionReset (10054)`。
- 01:07:02 核对：`cookie_auth.rs` 与实验前的备份逐字节相同；共享夹具与备份逐字节相同，监听地址仍是 `127.0.0.1`。

归类：这些是逐用例的有效观察（用例跑到自己的结果，自身输出里没有复位），比 `127.0.0.2` 上的补充证据更接近落地依据，
但不是一次完整运行。落地条件不变：仍要原样测试在健康回环上的一次完整运行，或 Linux CI 的结果。

连带现象（记为后续建议，不在本次范围）：同进程里一次失败会让后面的宿主起不来。`crates/ontoforge-server/src/state.rs`
第 156 到 181 行的登记表是进程级的，以 `EditStore` 的地址为键，只有正常关机才清除；测试里被复位打断的宿主留下条目，
地址恰好复用的后一个宿主就报 `source drift monitor initialization failed`。执行器 144 次运行里见到 117 次，每次都出现在
同进程更早的失败之后。它只把一次失败放大成多次，不会把失败变成通过；生产上每个进程只有一个宿主。

**延后夹具去重**：共享模块新增 `raw_request` 和 `expected_proof` 后，`console_logout.rs` 与 `console_cache_control.rs`
有重复辅助函数和过时注释。执行器因 API 限额中断，本轮不继续扩大改动或反复运行监听器用例。复测回环仍失败：
`127.0.0.1` 100 次中 37 次读响应重置（10054），`::1` 100 次在连接阶段被拒；分支和索引未变动。

**这期间做的三件事**：

- **回环恢复的自动探测**。后台只读探针每 5 分钟测一轮，相隔一分钟的两轮都全部干净才退出并通知；`::1` 的结果只报告、
  不作为条件。恢复之后按「故障期间的取证规则」补原样测试上的证据，在那之前不移动分支。
- **工作树备份**。两天的成果全部未提交，只存在工作区里。已把 `git status` 列出的 632 个路径全部打包到仓库外的
  `$LOCALAPPDATA/Temp/of-ci-baseline/backup/`（2.7 MB，对账 632 对 632，无遗漏；另补了 4 个 0 字节的文件）。
  只读打包，不碰 git 状态；收尾时随临时目录一起删除。
- **Task 7 回滚演练的 SQLite 半边**。原执行器因 API 限额（HTTP 429）退出，未交付可核验结果。SQLite 子任务已换执行器接手，
  仅使用隔离文件库。补跑结果已落盘：[SQLite 回滚演练](evidence/rollback/task7-sqlite-file-rollback-drill.md)。
  本轮是对既有迁移和手册的实测验收，未修改实现，因此不做 TDD 红绿循环。后台回环探针已停止，未运行监听器测试或 PostgreSQL 演练。

**排除的一条路**：本机 WSL 的 `Ubuntu-26.04` 里没有 `cargo`、`rustc`、`rustup`，在 WSL 里取 Linux 侧证据需要先安装工具链，
与此前不采纳 agy「WSL2 冷构建」建议的理由相同。

**CI 路线定案（2026-12-13 15:44，负责人决定）**：负责人指示「提交推送后继续下一步」。15:44 复测探针，故障仍在
（`127.0.0.1` 100 次里 43 次复位、`::1` 100 次全拒），本机拿不到可信的网络类证据。按负责人此前的合并请求与本次指示，
走 CI 路线：本地分层提交全部内容并推送，网络类证据由 PR 上的 Linux CI（含 `phase13-console-session` job）承担，
**合并以 CI 绿为准，本地分层落地不视为验收**。在此之前，迁移文件 `0007`/`0008` 补入按方言写好的手工回滚 SQL 注释副本
（SQLite 与 PostgreSQL 两套各一份），`upgrade_populated` SQLite 用例复跑通过确认注释不影响迁移执行；
手册第 9 节已写明这三条语句的出处与 PostgreSQL 的 search_path 前提。S4 的 PostgreSQL 半边脚手架已按 SQLite 已验证
逻辑写到仓库外 `$LOCALAPPDATA/Temp/of-storage-work/tmp_rollback_drill_pg.rs`（带 drop-in 步骤头注释），不入库。
用户名路径泄漏扫描：509 个待提交路径中仅 phase `findings.md` 有两处 `C:/Users/easyi/...`（工具安装路径叙述，
非凭据），已改为中性表述；私钥扫描 0 命中。

**落地时要注意的一处**：索引里有 4 个早于本任务的 intent-to-add 条目，指向 `.planning/milestones/v1.0-phases/07-rest-mcp-shell/`
下 4 个 0 字节的 `.log`。它们不在任何提交清单里，现在因为「空文件等于空 blob」不显示在 `git status` 中。落地后把主工作树的
索引同步到新 HEAD 时，这 4 个条目会丢失，变成 4 个可见的未跟踪文件。同步之后要对这 4 个路径重新执行 `git add -N`，
让 `git status` 与落地前一致。

## 分层落地执行（2026-12-13 16:00 前后）

正式 `land.sh` 在临时工作树 `/tmp/of-land-wt` 上把 13 层全部走完（14 个提交：`7f5e95f6` gitignore 到
`9e1427a6` planning）。每层 `cargo check --workspace --all-targets` 通过，9 个改代码的层触发了 workspace crate
重编译（mtime 防护有效）。最终树比对初次报 1 处 mismatch：quick `findings.md` 在 12-planning 层拷贝之后被主工作树
又改过（CI 路线定段落）。处理：把主工作树当前版本拷回临时工作树、amend 最后一个 planning 提交（`9e1427a6`），
重新全量比对 **509/509 路径 blob 一致、0 mismatch**。

**分支移动与索引同步**：`git update-ref` 把分支移到 `9e1427a6`（工作树不动），`git read-tree HEAD` 让索引等于新 HEAD
（`read-tree -m` 因索引里已有改动拒绝，改用直接重置——前提是工作树与 HEAD 树逐 blob 一致，已先验证）。
重新 `git add -N` 标记 4 个 v1.0 intent-to-add 空日志。结果：索引与 HEAD 一致、工作树无已跟踪文件残留、
110 个未跟踪项全部是刻意保留的原始日志/转录（不在任何清单）。迁移 0007/0008 文件在落地前补入按方言写好的
手工回滚 SQL 注释副本，`upgrade_populated` SQLite 用例复跑通过。

**行尾与隐私**：本系列新增/改动文件 CRLF 0 命中；509 个待提交路径私钥扫描 0 命中、`easyi` 用户名路径 1 文件命中
（phase findings 两处工具安装路径叙述，已改中性表述）。

**推送前审查**：按治理关卡跑 `/review`。因 diff 86k 行/509 文件，主会话做关键路径抽查（CSRF 校验=HMAC-SHA256
派生+`verify_slice` 常数时间比较、cookie 属性 `Secure; HttpOnly; SameSite=Lax; Path=/` 无 `Domain`、登出不写
Set-Cookie 且服务端终态撤销、retention 用 `CancellationToken`+`select!` 非 detached、CI job actions 全钉 SHA+
`curl -fsSL`+`sha256sum --check --strict` 在执行前）+ 并行 3 个审查 subagent（security/migration/concurrency+CI）
分域精读。结论与处置见本节末尾的补记。
