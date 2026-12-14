# Console 会话密钥与恢复操作手册（草稿 / DRAFT）

> 状态：**已与本地 P-11、S-25 演练证据对账；生产操作员尚未签字**。密钥供应、部署编排和恢复后放流均由操作者执行。未演练的步骤须在真实部署前专项审查。
> 本文不构成 P-12 或更大范围激活验收的结论。
>
> `main` 上的浏览器会话表面是**实验性、默认关闭**的能力：只有显式写入完整的 `[console]`
> 配置才会注册登录路由并启用 Cookie 认证。Phase 13 尚未完成，激活验证（P-14）与这些
> 端到端用例的 CI 证据尚未验收；在 P-12 签字前不作为受支持的特性。
> 升级与回滚：迁移只前进，且对不启用登录的部署同样执行；升级后旧版本二进制拒绝打开该库。
> 回滚步骤见第 9 节。会话表的到期清理调度器无条件运行，见第 10 节。
>
> 权威设计依据：`.planning/adr/0033-persistent-browser-session-identity.md`（下称 ADR 0033）
> 第 11–12 条，及 `crates/ontoforge-engine/src/config.rs`、
> `crates/ontoforge-auth/src/session_keyring_file.rs`、
> `crates/ontoforge-auth/src/session_key_file.rs`、
> `crates/ontoforge-auth/src/raw_key_file.rs`、
> `crates/ontoforge-auth/src/session_request_proof_file.rs`、
> `crates/ontoforge-storage/src/browser_sessions/policy.rs`、
> `crates/ontoforge/src/serve.rs` 的当前实现。

## 0. 适用范围与硬约束

本手册覆盖三类密钥/机密与一类部署参数的日常运维，**仅适用于已自行准备
`ontoforge-server.toml` 的非 dev 部署**：

| 对象 | 配置位置 | 文件格式 | 用途 |
| --- | --- | --- | --- |
| 快照密钥（snapshot key） | `[browser_session_keys]` `files[].file` | **恰好 32 字节原始二进制** | 加密浏览器会话身份快照（XChaCha20-Poly1305） |
| CSRF 密钥 | `[browser_request_proof]` `csrf_key_file` | **恰好 32 字节原始二进制** | HMAC 派生会话请求证明 |
| OIDC client secret | `[console]` `client_secret_env` / `client_secret_file`（恰好二选一） | 文本（UTF-8，可含一个结尾换行） | console 授权码换 token |
| 部署会话 epoch | `[browser_session_policy]` `epoch` | 字符串，ASCII `[A-Za-z0-9_-]`，长度 1–64 | 参与 AEAD 认证上下文；变更即失效全部会话 |

硬约束（违反任一即与服务端实现冲突，不是建议而是事实）：

- **永不复用 key ID**：同一 `files[].id` 字符串永不指向不同的密钥字节。
  复用后旧信封会以错误密钥解密，认证失败表现为会话不可用；这是 ADR 0033 第 11 条
  明文禁止的行为（"Reusing a key ID for different bytes is forbidden"）。
- **不同用途的密钥互不混用**：快照密钥、CSRF 密钥、query 签名密钥、dev 签名密钥是独立
  密钥空间。实现不做格式区分——32 字节原始文件读入后无法区分用途，混用不会被拒绝，
  但会破坏「撤销某一密钥只影响其用途」的隔离假设。路径字符串不同不等于文件不同
  （`session_request_proof_file.rs` 模块注释原文）。
- **快照密钥与 CSRF 策略无热加载**：`serve.rs` 在启动时把 keyring、request-proof policy
  和 session policy 固化进 `ServerHost`。修改这些文件或配置后需要重启；OIDC client secret
  的内容按第 7 节延迟读取，不属于此限制（测试证据
  `crates/ontoforge-server/tests/session_key_bootstrap.rs`：
  `shared_host_owns_exact_snapshot_despite_file_and_config_replacement`、
  `request_proof_shared_host_retains_startup_policy_after_replacement_and_deletion`）。
- **无自动密钥生成、无明文回退**：启动找不到密钥文件即失败，不会自行生成
  （ADR 0033 第 3 条；测试证据 `console_session_evidence.rs`：
  `s24_missing_snapshot_key_startup_fails_closed`，且失败启动在被检查目录中
  零新增文件）。
- **dev 模式与 console 登录互斥**：`--dev` 下 complete opt-in 直接拒绝启动
  （`serve.rs`："console login is not available in dev mode"）。

## 1. 文件格式与防误配检查清单

### 1.1 快照密钥文件 / CSRF 密钥文件

加载器实际行为（`raw_key_file.rs`、`session_key_file.rs`）：

- 打开前 preflight：路径必须是 regular file（目录、管道等在 open 前拒绝）。
- 打开后再次用文件描述符 metadata 复核 regular file。
- **文件长度必须恰好 32 字节**：metadata 长度不等于 32 直接拒绝；
  读满 32 字节后再做 1 字节 EOF 探针，超长同样拒绝。最多读取 33 字节。
- **不做任何文本解码**：无 hex/base64/PEM 解析、无 trim、无换行处理。
  一个恰好 32 字节的 ASCII hex 字符串文件**会被当作 32 字节原始密钥原样接受**——
  加载器无法区分也无法拒绝（`session_key_file.rs` 模块注释原文）。部署者必须
  供应原始二进制字节。
- 符号链接会被跟随（与现有 secret-mount 部署一致）；加载器不防御敌意文件系统、
  不检查或修复权限/ACL、不防 swap。

防误配检查清单（每次供应或更换密钥文件后逐项核对）：

1. 文件长度恰好 32 字节。把 32 个原始字节编码成 hex 会得到 64 个 ASCII 字节，
   加载器会拒绝；截断成 32 个字符则可能通过长度检查，但不会被解码。
   正确做法是生成并保存 32 字节原始随机二进制。
   （操作者自行验证——本仓库不提供生成命令，也不在此给出具体命令。）
2. 内容是原始随机字节，不是口令、不是可猜字符串、不是从其他系统复制的文本密钥。
3. 快照密钥文件与 CSRF 密钥文件是**两次独立生成**，字节不同；
   也与 `[query]` 的 `signing_key_file`、`[auth.dev]` 的 `key_file` 所引用的密钥不同。
4. 文件位于配置目录（`ontoforge-server.toml` 所在目录）的相对路径可解析处，
   或使用绝对路径。`config_dir.join(file)` 是唯一解析规则；不使用 cwd。
5. 文件权限按部署平台的 secret 管理惯例收紧。加载器不检查权限，
   权限是操作者责任（`raw_key_file.rs` 模块注释原文"not a hostile-filesystem
   or ACL defense"）。
6. 文件供应完成后**不得再改动其字节**：改动已 provisioned 的文件不会改变
   运行实例持有的密钥（无热加载），但会在下次重启时静默切换密钥——
   如果文件复用了同一 key ID，这正好构成被禁止的 key ID 复用。
   需要换密钥时走第 3 节的轮换流程，永不原地改字节。

### 1.2 epoch 语法

`[browser_session_policy]` 的 `epoch` 字段：

- ASCII 字母数字加 `_`、`-`，长度 1–64（`BrowserSessionPolicy::new` 与
  `SnapshotContext::new` 双重校验，两处规则一致）。
- 无默认值：`[browser_session_policy]` 存在时 `epoch`、`idle_seconds`、
  `absolute_seconds` 三个字段都必须显式给出（TOML 反序列化无 default）。
- `idle_seconds`、`absolute_seconds` 必须为正且 `idle <= absolute`
  （`BrowserSessionPolicy::new` 校验；违反即启动失败）。
- 同时 `idle_seconds`/`absolute_seconds` 是**上限**而非承诺的登录时长：
  token 过期与 `iat`/`verified` 各自 +900 秒的上限可能更早结束会话
  （`browser_sessions/mod.rs` 文档注释）。

### 1.3 配置区块速查

```toml
[browser_session_keys]
active_key_id = "k-2026-12"          # 可选；缺省 = 纯解密环，无法签发新会话
files = [
  { id = "k-2026-12", file = "keys/snapshot-k-2026-12.raw" },
  { id = "k-2026-11", file = "keys/snapshot-k-2026-11.raw" },  # 轮换期保留的旧 key，仅解密
]

[browser_session_policy]
epoch = "deploy-2026-12-06-a"
idle_seconds = 900
absolute_seconds = 86400

[browser_request_proof]
origin = "https://console.example.com"   # 必须 https 且不得以 :0 结尾
csrf_key_file = "keys/csrf.raw"
```

要点：

- `active_key_id` 必须出现在 `files` 中，否则 keyring 装配失败
  （`SnapshotKeyRing::new` 的 `UnknownActiveKey`）。
- `files` 中 id 重复即装配失败（`DuplicateKeyId`）——哪怕两个字节内容相同也拒绝。
- id 语法同 epoch：ASCII `[A-Za-z0-9_-]` 长度 1–64（`SnapshotKeyId::parse`）。
- 所有元数据校验先于任何文件 I/O（`load_snapshot_keyring` 注释：
  "All metadata is checked before the first file operation"）。
- `[browser_session_policy]` 存在时还要求 `[console]`、`[auth]`、
  `[browser_request_proof]` 同时存在且能选中唯一 issuer，否则
  `BrowserSessionPolicy::from_server_config` 失败 → 启动失败
  （`policy.rs`：三处 `ok_or(InvalidConfiguration)`；serve 端 fail-closed）。
- 策略指纹绑定的是 issuer、client_id、origin、groups claim 与 principal_attrs 映射；
  **不包括** idle/absolute 时长、key ID、epoch（见
  `.planning/phases/13-admin-console-contract/findings.md` 的 B3n21 决策）。
  修改时长不会因指纹失配而使既有会话失效：绝对和身份期限不追溯修改，后续 idle touch 使用当前上限。
  修改指纹输入或 epoch 会使旧快照的认证上下文失配。

## 2. 启动条件（什么情况能起、什么情况拒绝）

启动期 fail-closed 条件（依据 `serve.rs`，下列编号不表示执行顺序）：

1. `[browser_session_keys]` 配置了但文件不可读/长度不对/id 非法 →
   启动失败（"cannot load browser session snapshot keys"，exit 1）。
2. `[browser_request_proof]` 配置了但 origin 非法或 csrf 文件不可用 →
   启动失败（exit 1）。
3. `[browser_session_policy]` 存在但其前置（console/auth/request_proof、
   issuer 唯一选择、https origin、正数时长、合法 epoch）不满足 →
   启动失败（"invalid browser session policy"，exit 1）。
4. `[console.pending_login]` 存在且其余 opt-in 齐备（Complete assembly）时：
   keyring 无 active 加密能力 → 启动失败（"console login requires provisioned
   snapshot keys"）；`--dev` → 启动失败。
5. 已提供的配置均有效、但缺少完整装配所需能力时，可能仅保留 discovery，登录路由不激活；
   不得把缺配一概视为静默降级。例如，保留 `[browser_session_policy]` 却移除
   `[browser_request_proof]` 不满足第 3 条的前置条件，会拒绝启动。完整装配需要有效的 OIDC 注册、
   discovery、callback、client secret 引用、`[console.pending_login]`、
   `[console.token_transport]`、`[console.jwks_transport]`、`[browser_request_proof]`、
   `[browser_session_policy]` 和非空 `discovery_allowed_ips`；启动还要求非 dev 和可用的
   snapshot active key。第 1.3 节只列密钥和会话参数，不是完整启动配置。
6. 完整 Console 登录要求 `[console].client_id` 与同一 issuer 的 `[auth.oidc]` `audience` 不同。字面相等时拒绝启动；此项不改变 Bearer-only 或仅 discovery 的装配行为。
7. 会话配置存在但登录装配不完整时（例如保留 `[browser_session_keys]` 与 `[browser_session_policy]`，却去掉 `[console.token_transport]`）：启动不因此失败，实例按仅 bearer 认证运行。密钥、会话策略和 CSRF 策略只在登录装配完整时才装到宿主上，所以此前签发的会话 Cookie 在所有业务路由上都按未认证处理，`/health` 不受影响。启动时打印一行静态告警：`browser session configuration is present but console login is incomplete; session cookies are ignored (bearer credentials only)`。回归证据见 `crates/ontoforge/tests/console_session_evidence.rs` 的 `incomplete_login_host_rejects_previously_issued_cookie`。

已证明的本地证据（合成 IdP、loopback listener）：

- 缺快照密钥文件 → 启动拒绝、进程不进入监听、被检查目录零新增文件
  （`s24_missing_snapshot_key_startup_fails_closed`）。
- 正常重启（同进程内新 host 实例 + 同 SQLite 文件新 store 句柄）后，
  未过期未撤销会话继续可用（`s21_reopen_same_key_cookie_authenticates_exact_row`）。
- 文件型 SQLite 和隔离 PostgreSQL 均已通过 S-25 的同进程 Host 重开验证：原撤销 Cookie 返回 `401`，原未撤销 Cookie 继续返回 `200`。

**未验证**：跨进程或跨机器重启、数据库进程重启或生产数据库切换。同库、同 keyring、同 epoch、同指纹输入是第 4 节的设计前提，不是这些场景的运行证据。

## 3. 快照密钥轮换（all-readers-first）

ADR 0033 第 11 条要求的顺序：**先把新 key 供应到所有 reader，再切换 active 加密 key**。
retired 旧 key 保留期间仅用于解密。

### 3.1 单实例轮换操作序列

前置：当前 `active_key_id = "k-old"`，`files` 含 `k-old`。

1. 生成新密钥文件（32 字节原始随机二进制），命名如 `keys/snapshot-k-new.raw`。
   **新 key ID `k-new` 必须是历史上从未使用过的字符串。**
2. 编辑 `ontoforge-server.toml`：`files` 数组中**追加** `k-new` 条目，
   `active_key_id` 仍指向 `k-old`。重启实例。
   结果：新 key 已在环内可读，但仍以旧 key 签发。（此中间态并非必须，
   单实例可直接进入下一步；多实例见 3.2。）
3. 将 `active_key_id` 改为 `"k-new"`，`files` 保留 `k-old` 与 `k-new` 两条。
   重启实例。
   结果：overlap 窗口——新会话用 `k-new` 密封，旧 `k-old` 密封的会话仍可解密
   （解密按信封内 key ID 精确选 key，永不回退其他 key；
   `SnapshotKeyRing::for_decryption` 注释"never falls back"）。
4. overlap 保留时长由操作者决定。从最后一次使用 `k-old` 签发起算，参考旧会话已持久化的
   绝对期限与身份证据期限，不要用修改后的 `absolute_seconds` 倒推旧会话的有效期。
   身份证据还有 `iat` 和 `verified` 各自加 900 秒的上限。
   **本仓库没有重加密机制**（ADR 0033 第 11 条"Re-encryption, if added"是将来时），
   所以旧 key 会话只能等自然过期或主动失效，不能迁移到新 key。
5. 退休旧 key：从 `files` 中**删除 `k-old` 条目**（不删磁盘上的密钥文件——
   文件保留还是销毁是操作者的 secret 管理决定，与配置解耦；
   测试证据注释原文："retirement removes the key's config reference,
   never its provisioned file"）。重启实例。
   结果：`k-old` 密封的所有会话立即无法恢复——其持有者被迫重新登录。
   这是 ADR 0033 第 11 条明文语义："Removing an old key invalidates
   remaining affected sessions."
6. 仅在配置误配且 `k-old` 仍可信时，才可回切 active key。若要保留已由 `k-new` 签发的会话，所有 reader 必须继续加载 `k-new`；否则须明确接受这些会话失效。重新装入已退役的旧 key 会使仍满足有效条件的旧 Cookie 再次可用，不会恢复已过期、已撤销或已清理的会话。不得用此方法回滚泄露退役或第 5 节的备份恢复隔离。

已验证的本地证据：`s24_unknown_key_id_fails_closed_exact_401` 使用 file-backed SQLite、
loopback listener、存储夹具签发与同进程内 Host 重启。环中缺少信封的 key ID 时返回 `401`；
恢复原环后，同一仍有效的 Cookie 再次返回 `200`。独立复跑的
`p11_rotation_overlap_old_key_decrypt_readable_then_retired` 进一步确认：重叠期间旧 Cookie 仍返回 `200`；
退役旧 key 后，原旧 Cookie 返回 `401 UNAUTHENTICATED`，重叠期间签发的新 Cookie 不重签仍返回 `200`。
这也使用存储夹具签发和同进程内 Host 重启，不是生产 callback 或跨进程部署证据。

另有文件型 SQLite 的合成 loopback TLS 轮换演练：正常 Host 的 callback 分别在旧 key 和重叠期的新 active key 下签发会话。退役旧 key 后，原旧 Cookie 返回 `401 UNAUTHENTICATED`，原新 Cookie 仍返回 `200`；恢复原环后，仍有效的原旧 Cookie 恢复可用。回滚只复验了原旧 Cookie，不证明原新 Cookie 在回滚后仍可用。重开的是同一进程内的 Host，未验证跨进程重启或生产 IdP。

隔离 PostgreSQL 使用同一轮换场景，得到相同的签发、重叠、退役和回滚结果。两套本地轮换证据见 [P-11 验证记录](../.planning/quick/261207-w3a-phase-13-p-11-callback-rotation-drill/PG-VERIFICATION.md)。S-25 的双后端会话生命周期是独立验收，不替代轮换演练。多实例轮换、跨进程重启和真实环境演练仍未验证。

### 3.2 多实例轮换（共享同一数据库）

**未验证——无多实例测试证据。以下为按 ADR 0033 第 11 条"readers first"
顺序推导的操作序列，执行前需操作者自行评审。**

关键约束：所有实例读取同一份密钥文件集（或各自本地副本内容一致）。
配置只在启动时加载。前两轮滚动重启分别预置和切换 active key；退役另需一轮配置重启：

1. 全部实例：配置中追加 `k-new`（active 仍为 `k-old`），逐台滚动重启。
   **所有可接流量的 reader 均确认已加载相同的 `k-new` 后，才允许任何实例使用它签发。**
   未确认的实例保持隔离；后来启动或恢复的实例也须通过当前阶段的 keyring 门槛后才能接流量。
2. 全部实例：`active_key_id` 切到 `k-new`，逐台滚动重启，保留两个 key。确认最后一台旧
   writer 已停止用旧 key 签发后，才开始计算旧会话的保留窗口。
3. 保留窗口结束，或已明确接受剩余旧会话失效后，从全部实例移除 `k-old` 并重启。若要求统一的退役截止点，先隔离流量，确认全部实例已退休旧 key 后再恢复；滚动重启本身不提供原子切换。

每个阶段应核对共享库、`epoch`、指纹输入字段（issuer/client_id/origin/groups claim/
principal_attrs）及相同 key ID 对应的字节一致。不要在工单或日志中粘贴密钥用于核对。
这套操作顺序未做多实例演练，不承诺无中断。

### 3.3 不得做的事

- 不得原地修改已 provisioned 密钥文件的字节（见 1.1-6）。
- 不得把同一个 key ID 分配给新字节（见第 0 节硬约束）。
- 不得删除仍在 `files` 中引用的密钥文件——启动会 fail-closed。
- 不得假设 CSRF key 可以同步轮换：CSRF 密钥是**单文件、无 keyring、无 key ID**，
  更换即换。换 CSRF key 后，旧 key 派生的所有未过期 CSRF token 立即失效——
  **没有 overlap 机制**。本文不给出「无损 CSRF 轮换」操作序列，因为机制上不存在；
  实际影响面（浏览器端 token 失效 → 用户下一次 mutation 请求被拒）需要按
  部署实况评估，未验证。

## 4. 正常重启

设计语义（ADR 0033 第 12 条）：epoch「survives normal restarts」——
**前提是 epoch、keyring、指纹输入、数据库全部不变**。满足时：

1. 停止进程（或按部署平台的优雅停机方式）。
2. 不改动 `ontoforge-server.toml`、密钥文件、数据库文件。
3. 启动进程。

结果：当前有效、未撤销的会话继续可用（见第 2 节已证明证据）。
对比：改 epoch、改指纹输入字段、缺 key 文件都会在重启后改变会话可用性，
那不是「正常重启」而是配置变更。

## 5. 备份恢复（restore-before-traffic）

ADR 0033 第 12 条原文：恢复较旧的数据库备份后，操作者必须在接受请求前
**推进外部 epoch 或退休此前的会话密钥**。原因：数据库回滚会复活已被撤销的
会话行（撤销记录丢失），加密不能使恢复出的撤销行变新，
也解决不了任意数据库/时钟回滚。

**未验证——无备份恢复演练证据。以下为按 ADR 0033 推导的序列，且明确不提供
生产演练承诺。**

操作序列（**先隔离流量**是第 0 步，不是可选项）：

0. **在恢复任何备份之前，封锁所有能访问目标库的实例的请求入口**，包括负载均衡和直连；排空或终止在途请求，并禁止旧配置实例自动拉起后重新接流量。若旧备份不含撤销记录，仍满足其他有效性条件且能解密的旧 Cookie 可能重新通过认证。
1. 停止所有连接目标库的实例。
2. 恢复数据库备份。在无业务流量的隔离环境中，只允许操作者用测试账号核对恢复基线：确认准备复验的原 Cookie 在旧配置下仍有效。保存结果后停止基线验证实例，保持流量隔离。
3. 二选一（或同时做）：
   a. 把 `epoch` 改成一个**新的、从未使用过的**合法字符串。效果：所有既有会话
      的 AEAD 上下文失配，全部失效，全体用户重新登录。这是更彻底、更难出错的选项。
   b. 退休所有此前的会话密钥：keyring 换全新 key ID 集合
      （旧 key ID 一个都不保留）。效果同上——所有旧信封 key ID unknown，fail-closed。
   两者都使**全部**会话失效，没有「只失效备份点之前撤销的那些」的精细选项——
   机制上不存在。
4. 将新 epoch 或替换 keyring 保存在数据库备份之外，再以该配置启动目标实例。逐实例确认隔离配置已加载、基线使用的原 Cookie 被拒绝、新签发的受控 Cookie 可用。只记录结果，不记录凭证。原 Cookie 若在检查期间自然到期，或基线或任一实例未确认，均不能作为放流依据；仅通过健康检查也不够。
5. 仅在全部核对通过后恢复流量。任一检查失败就保持隔离，不恢复旧 epoch 或旧 keyring 来继续对外服务。

当前合同不提供在恢复旧备份时保留原会话的流程。数据库在授权状态完整性上仍是受信方
（ADR 0033 第 12 条）；此流程不防御任意数据库篡改。

## 6. 撤销与退役的区分

- **单会话撤销**：撤销是持久化的行级操作，`GET /api/auth/session` 不是撤销入口。S-25 在两个后端验证 `POST /api/auth/logout` 返回 `204`，原 Cookie 即时及同进程 Host 重开后均返回 `401`；同一批次未撤销的原 Cookie 在重开后仍可用。
- **key 退休**：使该 key 密封的**全部**会话失效（见 3.1-5）。
- **epoch 变更**：使**全部**会话失效，且与密钥无关。适用场景：备份恢复（第 5 节）、
  指纹未覆盖的信任域变更需要强制全员重登录（`policy.rs` 注释：
  "Change the epoch deliberately to invalidate sessions after a trust change
  not represented in the fingerprint"）。
- **指纹输入变更**（issuer/client_id/origin/groups claim/principal_attrs）：
  旧会话的 AEAD 上下文失配，等效全量失效。注意 `origin` 在指纹内——
  改 console 的对外 origin 会失效全部会话，改前需知晓。
- **停用登录不是撤销**：去掉或拆散登录配置只是让 Cookie 不再被接受，会话行仍留在库里。
  只要行未到期也未撤销，把配置原样改回（同一 keyring、同一 epoch、同一指纹输入）后，这些 Cookie
  会重新有效。要让它们不可恢复，按上面两条改 `epoch` 或退休密钥。这一条按机制推导：会话行只在
  到期或撤销后才被清理（第 10 节），「停用后恢复配置」的来回没有单独演练过。

## 7. 机密处理纪律

- cookie secret、token、解密后的快照不出现在日志、错误、审计或公开 DTO 中
  （ADR 0033 第 1 条；实现侧 `Debug` 全部 redacted）。
- 操作者侧的对应义务：不要把密钥文件内容、cookie 值贴进工单、聊天、日志。
  错误信息永远不 echo 密钥文件路径的内容（`session_key_file.rs`：
  错误为静态闭集，不带路径、id 或 OS 错误细节）——但这也意味着启动失败时
  需要操作者按第 1 节清单自行核对文件，而非从日志读出原因细节。
- `[console]` 的 client secret 走 `client_secret_env`（环境变量名）或
  `client_secret_file`（文件路径）恰好二选一；明文写进 TOML 会被解析器拒绝
  （`config.rs`：plaintext secrets are not accepted）。
  引用在启动时配置。回调通过 pending state 和浏览器绑定校验、消费 pending state，且未携带 IdP 错误后，才在换 token 前解析其内容；
  启动成功不等于 secret 可用。文件按 UTF-8 读取，最多去掉末尾一组 `CRLF` 或一个 `LF`，
  不做逐行 trim；移除换行后不得为空。与快照/CSRF 的 raw32 二进制格式不要混用。

## 8. 明确的非承诺清单

为避免误读，以下事项本文**不**提供、机制上也**不**存在或**未**验证：

1. 快照 keyring、CSRF 策略与 epoch 无热加载；OIDC client secret 内容按第 7 节延迟读取。
2. 无 CSRF key overlap 轮换机制；不声称存在无损 CSRF 轮换。
3. 无快照重加密机制；旧 key 会话不能迁移，只能自然过期或随 key 退休失效。
4. 第 3.2 节的多实例轮换顺序是操作推导，不是多实例演练结果。
5. 无跨进程/跨机器重启的独立 HTTP 证据；同进程内证据见第 2 节。
6. 本地双后端 HTTP 证据覆盖 P-11 callback 密钥轮换，以及 S-25 的签发、授权、登出、同进程 Host 重开与 idle 过期。不覆盖 PostgreSQL 进程重启、生产库切换或实际部署。
7. 无生产演练：本文所有序列都未在任何含真实 IdP、真实流量、真实备份的环境执行。
8. 无「精细失效」能力：key 退休/epoch 变更都是全量或按 key 分组的失效，
   不能按用户、按时间段选择性失效（单会话撤销除外）。
9. 本地证据用于核对手册措辞，不作为生产操作签字，也不关闭 P-12 或更大范围激活结论。源站对成功的受保护 Cookie 读取返回 `Cache-Control: no-store`；部署者仍须核对反向代理或 CDN 不覆盖该指令。生产边缘缓存行为未验证。
10. 时钟假设：所有时间策略假设可信 wall clock（ADR 0033 第 8 条）。
    时钟回拨在旧的有效区间内可能使过期证据重新显得有效；该更强威胁
    需要额外的持久/外部时间状态，当前机制不防御。

## 9. 升级与回滚

本节适用于从不含浏览器会话表的版本，升级到含迁移 0007（会话表）与 0008（`of_user.disabled_at` 列）的版本。

- **不启用登录的部署同样会被迁移。** 迁移在打开编辑库时自动执行，与 `[console]` 是否配置无关。升级前先做一次可恢复的数据库备份。
- **迁移只前进。** 升级后的库在 `_sqlx_migrations` 里多出版本 7、8 两条账本行；不含这两条迁移的旧版本二进制会拒绝打开该库（sqlx 迁移器对账本中多出的版本报 `VersionMissing`）。换回旧版本不能只靠换回二进制。
- 不启用迁移器的「忽略缺失迁移」选项：它只对更新的二进制有意义，并且会改变所有部署的行为。

两条迁移新增的对象只有 `of_browser_session` 表（含 4 个索引）和 `of_user` 的可空列 `disabled_at`，不改动任何既有行。

**手工回滚到升级前的二进制**。先停掉所有连接该库的实例，再按下面的顺序执行，中间不插入其他操作：

```sql
DROP TABLE of_browser_session;
ALTER TABLE of_user DROP COLUMN disabled_at;
DELETE FROM _sqlx_migrations WHERE version IN (7, 8);
```

- PostgreSQL：在 `search_path` 指向系统 schema 的连接上执行（`[store] schema_sys`，默认 `ontoforge_sys`），或给表名加上该 schema 前缀。
- SQLite：`DROP COLUMN` 需要 SQLite 3.35.0 或更高版本。本项目捆绑的是 3.51.3（`libsqlite3-sys` 的 `bundled` feature），满足要求。
- 只删两条账本行不够：表和列还在，之后再次升级会因对象已存在而失败。两条迁移都没有 `IF NOT EXISTS`。
- 上述三条语句里的前两条，在迁移文件 `0007_browser_sessions.sql` 与 `0008_user_disabled.sql` 的注释里各有一份按方言写好的副本（SQLite 与 PostgreSQL 两套目录各自一份），可对照复制；第三条按上面给出的原文执行。

回滚的代价：全部浏览器会话行被丢弃；`disabled_at` 列随之消失，升级后靠它停用的本地账号在旧版本下恢复为启用状态，回滚前须逐个核对这些账号。

另一条路是恢复升级前的备份。恢复后按第 5 节处理会话（推进 epoch 或退休密钥）。

本地演练只覆盖 SQLite 3.51.3 临时文件库从版本 6 升到 8、回滚、再升级。演练用仅含迁移 0001–0006 的 sqlx 迁移器代替旧二进制：它拒绝打开已升级的库；按上述三条 SQL 回滚后，它能打开该库，再次升级成功，测试用户行保留。只删账本行的对照在再次升级时因会话表仍存在而失败。未运行真实旧发行版，也未演练 PostgreSQL 或生产环境。

## 10. 保留清理调度器

浏览器会话表的到期清理由宿主内的一个调度器执行（`crates/ontoforge-server/src/session_retention.rs`）。以下都是代码里的固定行为，不是建议：

- **无条件运行。** 每个 serve 生命周期一个实例，不读取 `[console]`、密钥或会话策略；不启用登录的部署同样在跑。
- **节奏。** 启动后先运行一次，就绪不等待它；之后每次运行结束后等待 3600 秒，再加 0 到 600 秒之间的随机抖动，然后再次运行。节奏是代码常量，没有配置项。
- **清理对象。** 已撤销、idle 过期、身份证据过期、绝对期限过期这四个条件任一成立的会话行。已撤销的行（例如登出产生的）也在下一次运行时被删除。
- **上限。** 每批最多 256 行，一次运行最多 16 批，即 4096 行；整个运行有 600 秒预算，单批 45 秒。到期行超过上限时，余下的行留到下一次运行，也就是至少一小时之后。
- **失败。** 某一批失败或超时只结束这一次运行，调度器和实例照常运行，下一次运行重试。失败批次的删除数未知，日志不为它声称任何数字。
- **停机。** 收到停止信号后不再开始新的批次；进行中的批次最多等到它的 45 秒预算用完。

日志走 stderr，行首是 `browser session retention:`。一次运行检查到候选行时，结束时打印一行汇总，形如
`run examined 4096 candidate rows, acknowledged 4096 deletions across 16 batches (batch cap reached)`，
括号里是结束原因（候选行清空、最后一批不满、没有进展、批次失败、超时等）。一次运行没有检查到任何候选行时不打印汇总行，
每小时一次的空跑不产生日志。在第一批得到确认之前就结束的运行（例如第一批就失败或超时）同样没有汇总行。
批次失败或超时另有一行说明该批的结果未知。

验证证据：同文件里的 `loop_tests`（不接数据库，验证节奏、上限、预算与取消），以及
`crates/ontoforge-server/tests/session_retention.rs`（接数据库，验证行确实被删除）。

## 11. 审校状态

- [x] 独立审读者已对照源码、P-11 和 S-25，区分本地证据、人工操作和未验证场景。
- [ ] 生产操作者在首个真实非 dev 部署执行前，审查密钥供应、第 3.2 节多实例轮换和第 5 节恢复后放流条件，并记录签字。

生产操作者签字前，本文档仍为草稿。
