# B3g：部署密钥的只读 raw32 文件入口

状态：主会话已收敛 Interface，待 TDD。B3f 已验收，不重做其设计或门禁。
本切片只读取一把已部署密钥，不配置/启用控制面，不定义整个 keyring
TOML schema，不加载数据库，不生成/轮换/写入任何部署密钥。

## 已核实基础与取舍

- `QueryConfig::load_signing_key` 已采用 raw bytes、config_dir-relative
  reference、无 trim/生成；但接受至少32字节并返回普通 Vec，不能用于
  本切片的固定32字节且全程 SecretBox 的材料入口。
- 通用 `resolve_secret` 会 UTF-8 解码、去行尾并构造普通 String；
  `read_limited` 返回普通 Vec。不得借用它们读取本次 key bytes。
- 现有部署文件允许跟随可信运维配置提供的 symlink，以兼容 Kubernetes
  secret mounts；不是 ontology repository 的 read_beneath/sandbox。
- SnapshotKey 构造需要 SecretBox<[u8;32]>，没有默认 key；
  tempfile 已是 auth dev-dependency。本次不新增依赖。

这是既有模式的窄适配，不新增密码方案或产品取舍；跳过战略/新 Phase
讨论与重复外部架构咨询。主会话完成高可靠性 seam 设计后才下放。

## Interface

新 `ontoforge_auth::session_key_file`：

```rust
pub fn load_snapshot_key_file(
    id: SnapshotKeyId,
    path: &std::path::Path,
) -> Result<SnapshotKey, SnapshotKeyFileError>;
```

静态无数据 thiserror enum：Unavailable、NotRegular、InvalidLength。
不回显 path、ID、OS error、key bytes，不提供 serde/自动替换/生成。
调用方必须传可信 bootstrap 解析的路径；配置相对路径的 base 应是配置文件
目录，未来 adapter 负责解析，而不是把不可信 UI 输入传来。
该函数不查找 repo，不自动证明密钥在 repo/DB 外。

## 固定实现语义

- 原样读取 **恰好32个原始二进制字节**。不接受hex/base64、PEM、文本 trim、
  newline、截断或padding；不检测随机性，不声称32 bytes必然高熵。
- 只读 std fs。先跟随路径 metadata 并拒绝非 regular，避免已知 pipe/dir
  在 open 时阻塞；open 后再检查 descriptor metadata 的 regular/len32。
- 直接 read_exact 到 SecretBox<[u8;32]> heap，不能先普通 Vec/String/secret
  stack array 再复制。额外 EOF 探针也用 SecretBox<[u8;1]>。
  最多读取33字节；即使 metadata 后文件增长，也不读取无界内容。
- 第一次 read_exact 的 UnexpectedEof -> InvalidLength，其余 I/O ->
  Unavailable；1-byte probe read_exact 成功表示超长 -> InvalidLength，
  UnexpectedEof 表示准确 EOF -> 成功，其余 -> Unavailable。
  std read_exact 负责 Interrupted 重试。失败时 SecretBox 擦除局部材料。
- 仅成功时移动材料到 SnapshotKey::new(id, material)；绝不写文件、
  mkdir、create key、fallback 或选择 active key。
- 路径/目录/文件是运维信任前提；允许 symlink regular target。
  metadata 与 open 之间不是 hostile-filesystem race/sandbox 防护。
  不承诺对恶意本地替换、root、权限/ACL错误或 swap/core dump 防御。
  部署需不可被不受信主体改写的 secret 目录、适当ACL、稳定且不复用的ID。
  loader 本身不修复权限，不替 keyring/部署恢复策略证明 provenance。

## TDD 与验收

公共 seam 仅 load_snapshot_key_file。逐行为 test->最小实现，完整日志；
不一次写满所有测试/实现。新目标 tests/session_key_file.rs。

1. exact32 tempfile 读出同ID和所有32字节，布尔断言；
2. 0/31/33/64 bytes（含32+newline、hex64）拒 InvalidLength，
   至少33 bytes case 在补严格长度前有真实 RED；
3. missing拒Unavailable且不创建；directory拒NotRegular；
4. 原二进制含NUL/非UTF8/换行的32 bytes原样成功，不能当文本；
5. 两次独立文件加载：第一把 keyring seal 后drop，再次同文件加载的
   keyring可open原packet；只是 key reload，不称DB/进程重启会话已验收；
6. 错误和成功Key Debug无材料/长canary/标准decimal prefix；静态错误
   不回显错误路径（包括可能误粘贴秘密的 filename）；
7. Unix symlink-to-regular 与 symlink-to-dir 条件测试；Windows不能
   运行该条件分支就如实记录未验证，不请求提权或改环境。

真实 read/metadata 并发变化、permissions/真实IO故障未强制注入；
早regular检查、固定 SecretBox缓冲和33 byte界通过代码审查，
不从错误返回推断动态零分配/擦除证明。保留真实 RED/GREEN 和自然已有
GREEN覆盖；标准库 read_exact 已强制的短读无需制造历史失败。

文件只新 module/test、lib export、T2 progress/findings/task_plan更新；
不改旧 keyring/crypto/codec/store/config逻辑，不改Cargo。
先更新phase progress再编码。每patch<300行，imports顶部，apply_patch。

最终仅新test target、同targetclippy -D warnings、fmt、严格rustdoc、
diff-check。B3g-KEY-FILE-{TDD,FINAL}.log完整stdout/stderr/command/exit/hash，
B3g-KEY-FILE-VERIFICATION.md仍awaitingleadreview。72/8/17此前独立gate
冻结，不合并数字或重跑。不启用认证、不声称Phase13完成。
