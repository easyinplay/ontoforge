# B3e：专用身份材料有界编码

状态：2026-11-13 已实施并由主会话验收；证据见 B3e-ENCODER-VERIFICATION.md。
仅 encode-only，不解码、不加密、不落库，
不启用登录。ADR 0033 白名单适用；不能给 generic Principal 添加 serde。

## 设计裁决

独立要求输入与完整回复：
`13-B3E-CODEC-SECOND-OPINION-{PROMPT.md,stdout.txt}`；
实际模型 GPT-6.1 Sol Low Thinking、exit 0、零工具调用。
主会话已读完整意见，采纳 flat typed binary、规范排序、单独 byte cap、
预检精确长度后写入不增长的 SecretBox 缓冲区。不存在需用户裁决的实质分歧。

意见中的时间精度/空列表问题已从源码解决：
`SessionTimeline` 明确使用必填 i64 UTC Unix seconds，没有亚秒或可选证据
时间。因此只编码原始八字节秒数，不增加 nanos/presence，不舍入、不续期。
`AttrValue::List(Vec<Scalar>)` 的空 Vec 不带元素类型，唯一编码为 tag 06。
非空 string/int list 各有 tag；未来 decoder 拒绝 tag 04/05 的零 count。

此为既有 Phase 13 子任务；跳过新产品战略立项。高可靠性核心编码使用公开
seam 的逐行为 TDD。框架/ralph 原生执行不可用的限制沿用 B3d 记录，不伪造
COMPLETE 或把模型建议当成已验证运行时事实。

## 公开 Interface

新 module `ontoforge_auth::session_codec`：

```rust
pub fn encode_identity_evidence(
    evidence: &SessionIdentityEvidence,
) -> Result<SecretBox<Vec<u8>>, IdentityEncodeError>;
```

封闭静态错误：UnsupportedVersion、UnsupportedValue、TooLarge、
AllocationFailed、InternalInvariant。Display/Debug 不携带输入/第三方错误。
不提供 generic Principal 输入、unchecked constructor、decoder、任意 serde
入口或明文写 DB helper。不复制源 Principal、不重验“当前时间”。

seam 捕捉：白名单字段的无损规范编码、编码长度与新堆明文生命周期。
不捕捉：身份真实性、未来时效、expected context 真实性、当前 RBAC、
撤销、一致读或登录安全。输出仍是秘密明文，只能交给 AEAD 后再考虑持久化。

## 冻结的 V1 格式

Magic 为四字节 ASCII `SIED`；version 为 u16 BE 的 1（来自 evidence v1）。
所有 length/count 为 u32 BE。text 为 UTF-8 字节数加原始字节，绝不按字符
计数、转义、trim、大小写转换或 Unicode normalization。

字段固定顺序：

1. magic[4]，format_version[u16]。
2. issuer[text]，subject[text]。不存冗余 PrincipalId。
3. group_count[u32]，按 BTreeSet 原始 UTF-8 严格升序的各 group[text]。
4. attr_count[u32]，按名称严格升序的各 attribute：
   name[text]，tag[u8]，payload。
5. issued_at、verified_at、token_expires_at，各 i64 二补码 BE，原始 Unix 秒。
6. policy_fingerprint[32]；之后必须 EOF（由未来 decoder 强制）。

| tag | 值 | payload |
|---|---|---|
| 00 | AttrValue::Null | 无 |
| 01 | String | text，允许空字符串 |
| 02 | Int | i64 BE，保留 MIN/MAX 及负值 |
| 03 | Bool | 单字节 00/01 |
| 04 | 非空 String list | u32 count，各 text，保持顺序/重复/空元素 |
| 05 | 非空 Int list | u32 count，各 i64 BE |
| 06 | 无类型空 list | 无 |

无 Scalar::Null/Double、bool list、mixed list 的降级编码。当前 capture
不能产生这些值；match 必须显式失败以防未来白名单扩展后静默转换。
不为测试绕过 checked evidence 的不可变不变量。

## 有界秘密缓冲区

MAX 编码字节直接复用 session_crypto::MAX_SNAPSHOT_PLAINTEXT_BYTES=262144，
包含整个 DTO。capture 逻辑预算与此分开；capture 成功不保证 encode 成功。

使用一个共享字段遍历，两个私有 Sink adapter：

- 第一遍 checked 累计长度，超过 byte cap 即 TooLarge，检查可表示长度/
  版本/类型。不能分配或复制任何秘密字符串/列表/中间 DTO。
- 成功后 Vec::try_reserve_exact(size)，失败映射 AllocationFailed；resize
  到准确 size 并填零后，包入 SecretBox<Vec<u8>>，然后才写秘密。
- 第二遍只接受固定 &mut [u8] 和 checked cursor，通过 get_mut 范围拷贝。
  不调用 push/extend/reserve；完成时 cursor 必须恰好等于预检长度。
- 出错不返回部分输出，SecretBox 擦除逻辑长度内已写字节。大小两个 pass
  使用同一遍历，避免重复维护布局；evidence 不可变，因此无 TOCTOU 变更。

小型固定整数栈临时值允许；不声称源 Principal、CPU register、abort/OOM
或第三方状态全部可擦除。普通计数器/长度不属于身份秘密。

## 独立字面量 Fixture

通过公开 capture 构造：issuer `iss`、subject `sub`、唯一 group `g`、
唯一 attr `a`=Bool(true)，时间 1000/1010/1900，fingerprint 为 32 个 `P`。
capture 的 created/last=1020、idle=1800、absolute=3000、now=1030，未撤销。

手写 prefix（截至 attr name，38 bytes）：

```rust
b"SIED\x00\x01\x00\x00\x00\x03iss\x00\x00\x00\x03sub\
\x00\x00\x00\x01\x00\x00\x00\x01g\
\x00\x00\x00\x01\x00\x00\x00\x01a"
```

Bool payload 为 `03 01`；三个时间字面量分别为
`00 00 00 00 00 00 03 e8`、`00 00 00 00 00 00 03 f2`、
`00 00 00 00 00 00 07 6c`；最后 32 个 `P`。总计 96 bytes。
期望字节不调用生产编码 helper，不从 AttrValue 做另一份编码实现。

每种类型继续使用同一手写 prefix/time/fingerprint 常量与手写 payload：
Null `00`，空 list `06`，空 string `01 00 00 00 00`，
Int(-1) 为 `02` 加八个 ff；其余整数极值也给字面量八字节。
Bool false `03 00`。String list 的 count、每项长度、空元素和顺序需手写。
Int list 保留正负与重复，不能按集合排序。

## 精确大小边界的独立演算

无 group，issuer/subject 均 3 bytes，固定非 attribute 部分为 84 bytes。
64 个属性名称 `a000`..`a063` 均 4 bytes，均 String list。
前 63 个各有 1024 个空字符串，最后一个有 794 个空字符串。
每个属性固定开销为 name prefix4+name4+tag1+count4=13。

编码总数为 `84 + 63*(13+1024*4) + (13+794*4) = 262140`。
把第一个属性的首个空元素换成长度 3/4/5 的 ASCII 文本，得到
262143/262144/262145；前两者精确成功，最后 TooLarge。
逻辑捕获预算仅 `issuer3+subject3+64*name4+padding = 262+padding`，
所有列表 count 合格，不能让 capture 先失败掩盖编码上限。

## 验收与 TDD

先一个测试，再最小实现；首个 missing-module RED 允许一次；新增 byte cap
不能在测试之前加入。已由共享实现自然满足的覆盖如实记首跑 GREEN。
计数与 fixed writer 本身是预分配设计，不故意先做不安全可增长秘密缓冲。

公开测试：独立 96-byte fixture；七类值和整数极值；非空 list 顺序/重复；
UTF-8/NUL/换行/引号/反斜杠无转义；组合字符不归一化；多组和多属性的规范
排序及插入顺序无关；三个精确大小边界；输出 SecretBox 与错误脱敏；
encode→现有 seal/open 字节桥接，不把它称为 DTO 解码或身份验证。

测试/证据：`tests/session_codec.rs`、`B3e-ENCODER-TDD.log`、
`B3e-ENCODER-FINAL.log`、`B3e-ENCODER-VERIFICATION.md`。
仅新 target test/clippy、fmt、diff-check；不重跑 B3d 已冻结 72 项 gate。

未来 decoder 必须先校验 byte cap/长度/count/剩余量再分配，拒绝重复或乱序
group/attr、无效 UTF-8、未知 magic/version/tag、非规范 bool/空 list、
截断及尾随字节；校验逻辑预算，并以 checked 路径重建，匹配独立上下文后
才能进入时效及当前授权流程。本切片不实现这些未来能力，也不开放存储。
