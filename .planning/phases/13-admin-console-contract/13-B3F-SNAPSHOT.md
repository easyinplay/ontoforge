# B3f：绑定独立上下文的 typed identity snapshot

状态：设计已采纳，待逐行为 TDD。范围为安全封装/恢复 evidence，不涉及
keyfile、DB、HTTP/OIDC、cookie、当前 RBAC 或 MCP 授权。

## 裁决

主会话已完整阅读 `13-B3F-RESTORE-SECOND-OPINION-stdout.txt`，实际模型
GPT-6.1 Sol Low Thinking，exit 0、零工具调用。采纳 identity-snapshot
深 module、对称 typed seal、私有严格 parser、无集合分配验证扫描后再
materialize。无须用户裁决的实质分歧；不改 SIED v1，不新增三份明文时间列。
原始意见输入、输出、session 与执行日志同 prefix 保留。

这是既有 Phase 13 执行，不重做战略立项。高可靠性逻辑使用已确认的公共
typed seam 做 TDD；原生 brainstorming/ralph/workflow plugin 缺失已再次
通过 plugin search 核实。不伪造工具执行、COMPLETE 或完整安全认证。

## 公开 Interface

新 `ontoforge_auth::session_snapshot`：

```rust
#[derive(Clone, Copy)]
pub struct SessionRestoreState {
    pub last_activity_at: i64,
    pub idle_expires_at: i64,
    pub revoked_at: Option<i64>,
}

pub fn seal_identity_snapshot(
    keys: &SnapshotKeyRing,
    expected: &SnapshotContext<'_>,
    evidence: &SessionIdentityEvidence,
) -> Result<EncryptedSnapshot, IdentitySnapshotError>;

pub fn restore_identity_snapshot(
    keys: &SnapshotKeyRing,
    expected: &SnapshotContext<'_>,
    current: SessionRestoreState,
    now: i64,
    envelope: &[u8],
) -> Result<SessionIdentityEvidence, IdentitySnapshotError>;
```

State 的 Debug 恒定脱敏。封闭无数据错误（Display/Debug 均静态）：
EnvelopeRejected、InvalidEvidence、ContextMismatch、SessionRejected、
ResourceUnavailable。无 parser offset、输入值、field name、动态下层错误。
不新增公共 raw decoder、serde 或 unchecked evidence constructor。

新增 SnapshotContext 的最少 crate-private 能力：
`identity_matches(issuer: &str, subject: &str, fingerprint: &[u8;32]) -> bool`
和 `session_lifetime() -> (i64, i64)`。前者在首个 `|` 分割 expected ID，
分别精确匹配 issuer/subject/fingerprint，不分配临时 PrincipalId；
后者只返回 immutable created/absolute。不暴露公共可改 context 或第二套
immutable metadata，不修改既有 seal/open/new 行为。

## 来源与语义

caller 必须从同一权威一致 row 视图取得 envelope、immutable metadata、
last_activity/idle/revoked，并从可信配置取得 epoch 和当前 policy fingerprint。
SnapshotContext::new 只检查形状，State 也不是来源证明。row revision 与
immutable generation 不同；不能用旧 snapshot/混合 revision 字段拼上下文。

成功返回只表示：指定 keys/context 下真实字节、严格受限 DTO、identity/
policy 匹配以及在给定 now 的时间合格；不等于当前 principal enabled、
RBAC、local membership、委托有效或允许访问。读后并发撤销/guarded touch
与最终授权一致性仍是未来 adapter 的责任。

### Seal

先匹配 evidence 原始 issuer/subject/fingerprint 与 expected，不匹配即
ContextMismatch；然后调用现有 encode_identity_evidence、seal_snapshot。
无时钟，无时间重置。可重新封装旧 evidence，但恢复时仍按原时间拒绝。
encoder TooLarge/UnsupportedValue/UnsupportedVersion -> InvalidEvidence；
可恢复分配/内部不变量错误与 seal 资源失败 -> ResourceUnavailable。

### Restore

1. current.revoked_at 为 Some 时直接 SessionRejected（包括异常/未来值），
   优先于 envelope 诊断，不构造虚假时间轴。否则走下一步。
2. 原样 expected 调 open_snapshot。该 seam 已在任何比例分配前检查完整
   envelope 和 ciphertext cap，不能拿 DTO cap 当 envelope cap；所有 open
   错误折叠 EnvelopeRejected，不 fallback。
3. 借用返回 SecretBox 内的同一 immutable bytes 做完整验证扫描，无 owned
   身份集合分配；私有 parser 也保留 plaintext byte cap。
4. 精确匹配 parsed issuer/subject/fingerprint 与独立 expected；不匹配
   ContextMismatch。不把 parsed 值反向填入 expected。
5. 用 DTO 原始 issued/verified/token_exp、expected created/absolute 与
   current 三字段构建唯一完整 SessionTimeline，调用 check_session_time；
   拒绝映射 SessionRejected。只用一次传入 now，不读取系统时钟。
6. 验证后只为最终返回值 materialize owned Principal，交给现有 capture
   checked constructor，不 clone 中间 Principal。该 constructor 若仍拒绝，
   视为内部验证漂移，映射 ResourceUnavailable，不能用 InvalidEvidence
   掩盖 parser 漏检。借用视图不逃逸。

最后一个映射让公开坏包测试区分“验证扫描正确拒绝”和“先复制再由 capture
拦截”，但不能据此声称动态证明零分配；阶段顺序还须主会话代码审查。

## 私有 Implementation

按 locality 拆 `session_snapshot.rs` facade、私有 cursor/parser/value
helper。每个新增文件/patch 控制大小，不构建通用序列化框架。

推荐一个字段 walker、两个真实 adapter：无分配 validation sink 与 owned
Principal builder sink。walker 返回固定大小借用 metadata（issuer/
subject/time/fingerprint）；value view 仅有借用 text/encoded list span 与
固定标量，不创建 Vec<&str> 或临时 map/set。第二遍复用 reader/value
解释逻辑且仍 checked，不 unwrap，不信任恶意 count 直接 reserve。

两遍之间同一 immutable SecretBox/context/state/now，无 I/O/回调或 mutable
alias。列表 materialization 可再次遍历已验证的借用 span；所有工作受总
byte/字段/count 约束，不递归，不追求无依据的单遍优化。

### 验证规则

- 完整 SIED v1 header/version/tag/EOF；每次 cursor 加法、length 转换、
  count×固定宽度、预算累计均 checked，取 slice 先验证剩余量。
- text 先声明长度与各字段上限，再取 bytes、检查 UTF-8；无 normalization。
- 复用 B3c 常量：issuer/subject 必须非空，issuer 不含 `|`，各<=4096；
  group/string <=4096（可空）；group<=1024；attr<=128；
  attr name 1..256；list<=1024。groups/attrs 严格原始 UTF-8 byte 升序，
  重复/逆序拒绝，不能靠树容器静默去重。
- bool 只 00/01，04/05 count 必须>=1，06 唯一无类型空列表，无 payload。
  list 保持顺序、重复和空字符串，无任意 nesting/未知字段。
- plaintext cap 262144 与逻辑预算65536分开。后者仅文本字节（包括名称、
  issuer/subject/group）+每个 int8/bool1；时间/fp/前缀不计逻辑预算。
- 任何格式/预算/资源形状非法 -> InvalidEvidence；时间语义交共享 time
  policy，不复制另一套 +900/order/expiry 算法。
- 能使用 fallible String/Vec reservation 时映射 ResourceUnavailable。
  既有 PrincipalId/树容器可能有进程级 OOM，不声称所有分配失败可恢复。

### 内存限制

可保证格式/context/time/认证拒绝前不创建 owned 身份集合，AEAD 明文始终
由 SecretBox 持有。成功只建立最终 evidence 所需身份数据。
返回 Principal、构建失败的普通 String/Attrs、checked constructor 的拒绝
路径不会递归 zeroize；也不保证 stack/register/swap/core dump 擦除。
不为此扩散 Zeroize/可变 unchecked trait 到表达式引擎。无模糊的全内存
擦除承诺；代码审查与残留声明是验收的一部分。

## 公开测试与 TDD

逐行为 tracer：先写测试并保存真实 RED，再最小实现，不预先铺满所有
resource guard。公共 seam 为上述两个函数；私有 parser 不新增后门测试。
共享原语自然满足的新增覆盖如实记首跑 GREEN，不能重建模块制造 RED。

- 独立 96-byte Bool fixture 沿用 B3e 字面量，**用 byte seal_snapshot**
  包装，不用 typed seal/encoder 产生主合法输入。所有恢复结果只布尔断言，
  不把 Principal/secret bytes 放到失败打印。
- 独立手写 tag payload 覆盖七种值、MIN/MAX、UTF-8、NUL、`|` subject、
  非回文带重复列表；typed roundtrip 只作补充。保留原时间与 fingerprint。
- 每个字节边界截断、append、magic/version/tag/bool、无效 UTF-8、
  04/05 zero count、duplicate/reverse groups/attrs 都用正确 AEAD 包住，
  预期 InvalidEvidence，证明真实性不是格式合格。
- 字段和 count 各 max 与 max+1，坏包有足够实际 body，不能让截断/其他
  上限先失败。第一遍拒绝 InvalidEvidence，不靠后面的 capture 失败兜底。
- 逻辑 exact cap：无 group，iss/sub=6 bytes；attrs a(String list)、
  b(Bool true)、i(Int7)，名称共3 bytes；numeric共9 bytes；
  a 的16个字符串为前15个4096字节、末项4078字节：
  `6+3+9+15*4096+4078=65536`。末项4079 -> 65537，其他上限均合格。
  wire按 a,b,i 排序；输入 builder 可按规范造 bytes，不调用生产 encoder。
- 精确 DTO cap 复用 B3e 已独立算好的 64-attribute 空字符串案例；
  当前 byte seam 已阻止超大 plaintext 进入 parser，不能虚构 parser
  cap+1/usize溢出分支的公共运行覆盖；外层 envelope max+1 必须先拒绝。
- DTO 内 identity/policy 各替换，但在原 expected 下用 raw byte seal
  认证，恢复必须 ContextMismatch；typed seal 同样拒绝错配。
- 每个 AAD context 字段单独替换、unknown key、tamper、decrypt-only
  retained key、空 keyring，确保不能从 envelope 重建 expected/fallback。
- 时间 baseline 先成功，再 NOW/idle/absolute 等号、逆序、revoked 拒绝；
  老证据重新 typed seal 后恢复仍失效；seal 不刷新任何时间。
- 两个溢出 case 用合法排序触达目标：created/last/now=MAX-2、
  token/absolute/idle=MAX；case1 issued=MAX-899/verified=MAX-898；
  case2 issued=MAX-900/verified=MAX-899；二者 SessionRejected。
  对照 issued=MAX-901/verified=MAX-900 同样 row 在 MAX-2 可恢复。
- State/所有错误 Debug/Display 脱敏，长 canary 与标准带空格 decimal
  prefix；无 secrets/input 拼入错误。无生产 logging/tracing。

初次仅 missing-module compile RED 可用一次；版本/UTF-8等因安全解释器
自然强制的覆盖不造假 RED。resource caps、identity/policy matching 与
typed seal 至少各有触达自己行为的 RED。完整 stdout/stderr/command/exit
进 B3f-SNAPSHOT-TDD.log，不能 tail 丢失失败原因。

最终仅新 `tests/session_snapshot.rs` test/clippy、fmt、严格 rustdoc、
diff-check。既有72与encoder8项冻结，不重新制造联合数字。必要的源改动
只限新 module、lib export、SnapshotContext crate-private helpers、明确
旧文档的“已实现 snapshot codec / 未启用 storage/login”状态；不改 keyring/
时间策略/Principal权限逻辑，不引入依赖或配置。证据进
B3f-SNAPSHOT-{FINAL.log,VERIFICATION.md}，先待主会话审查，不提前接受。
