# 独立审查：严格解码与身份恢复的 seam

仅根据以下核实事实、既定要求和约束给出意见。不得调用工具、读取文件、
运行代码、修改仓库、索取秘密。输出是独立设计意见，不是运行时验收。

## 已接受要求与实现

自托管 Rust ontology 后端，SQLite/PG 浏览器会话必须在正常重启后保持仍
有效登录；当前仍未实现 session row、key loader、cookie/OIDC browser
登录或当前 RBAC 集成。模块完成不等于允许启用认证。

ADR 0033 已接受加密、短期、白名单身份材料的持久化例外。不能持久化通用
Principal、任意 JWT claims、token、有效角色或本地组成员快照。每次最终
授权仍须读取当前一致权威视图。知道 MCP URL 或拥有协议 session ID 不是
访问凭据。当前子任务不涉及 MCP/OAuth/存储实现。

已实现且主会话审查通过：

1. 纯 `check_session_time(&SessionTimeline, now)`：全部时间为必填 i64 UTC
   Unix 秒；检查非负、iat<=verified<=created<=last_activity<=now；
   created<token_exp/absolute，last_activity<idle<=absolute；
   issued+900 和 verified+900 分别 checked_add，任何溢出拒绝；
   identity deadline=min(token_exp,issued+900,verified+900,absolute)；
   创建时必须尚未超过 deadline，now 到期（等号也拒绝）、撤销均失败。
   Revoked marker 优先；不包含 I/O、身份真实性或当前授权。
2. immutable keyring：显式 key IDs，精确选钥，无 fallback；active 用于
   写，retained keys 可读；部署持久化密钥在 DB/repo 外。
3. checked immutable SessionIdentityEvidence：输入 Principal 与完整
   SessionTimeline/now/fingerprint；先时间检查，再身份形状与资源限制。
   PrincipalId 为 issuer|subject，issuer 不能含 |，subject 可含 |。
   groups 是 BTreeSet<String>；Attrs 是内部 BTreeMap，公开只读 iter 和
   checked insert；值可 Null、String/i64/Bool 标量、同质 String/Int list、
   无类型空 list。Double、Scalar::Null、mixed/bool list 不接受。
   issuer/subject/group/string <=4096 UTF-8 bytes；group<=1024；
   attr<=128、name 1..256、list<=1024。逻辑预算<=65536：
   所有 issuer/subject/group/attr name/string 字节 + int8 + bool1。
   原始 issued/verified/token_exp 与 fingerprint 被保留；没有权限快照。
   只读 getters，无 serde、Clone 或公开 unchecked constructor；Debug
   固定脱敏。它内部拥有普通 Principal 的 Strings/Vec，不实现 Zeroize。
4. `SnapshotContext` 借用并私有持有 epoch、32-byte session digest、
   PrincipalId、u64 generation、created_at/absolute_expiry、32-byte
   policy fingerprint。构造只检查形状，不证明来源；调用方必须从可信配置
   和权威 session row 独立构造。暂无字段 getters。
   `seal_snapshot(keys, expected, &SecretBox<Vec<u8>>)` 和
   `open_snapshot(keys, expected, &[u8])` 是公开字节 AEAD seam；
   XChaCha20-Poly1305，24-byte OS nonce。AAD 严格绑定上述 context、purpose/
   AAD version/envelope version/key ID。解密成功只证明字节真实性，不检查
   DTO、时效、撤销或权限。明文临时及返回 Vec 受 SecretBox 管理。
5. 专用 encoder：`encode_identity_evidence(&SessionIdentityEvidence)` 返回
   `SecretBox<Vec<u8>>` 或静态封闭错误。共享两遍字段遍历：checked 计数时
   即拦截总字节超限；fallible reserve，resize 为精确长度零缓冲，进入
   SecretBox 后固定 slice 写入；不增长、不创建中间 owned DTO。

冻结的 SIED v1 格式（不能为本次解码随意改写）：

```text
"SIED"[4] + u16BE(1)
issuer[text] + subject[text]
u32BE(group_count) + each group[text], strictly UTF-8 byte ascending
u32BE(attr_count) + each attr:
  name[text] strictly ascending, tag[u8], payload
issued_at[i64BE] + verified_at[i64BE] + token_expires_at[i64BE]
policy_fingerprint[32] + EOF
```

text=u32BE UTF-8 byte length+raw bytes，无 normalization/转义/trim。
tag00=AttrValueNull；01=String(text)；02=i64BE；03=bool byte 00/01；
04=非空 String list(u32 count+各text)；05=非空 Int list(u32 count+各i64)；
06=唯一无类型空 list，无 payload。04/05 的零 count 非规范，必须拒绝。
没有任意 nesting、optional/unknown field、per-item tag 或备用格式。
DTO总 byte cap=262144，包含所有头部和字段。逻辑预算不是编码体积预算。

已验收证据：此前72项相关回归；encoder新target8项；fmt/clippy与严格
rustdoc通过。这些不是下一 decoder 的覆盖证据，也不证明持久会话闭环。

## 未来 row 的已定职责

数据库保存 session digest、PrincipalId、encrypted DTO、created/absolute、
idle expiry、last validated activity（时间策略需要）、revocation、
immutable generation 与单独 mutable storage revision。DB integrity 仍是
信任前提；备份回滚需运维推进外部 epoch，不由 AEAD 自动解决。
DTO 内原始 issued/verified/token_exp 不应仅为调用 decoder 而重复增加三份
明文 row 列；它们应从已认证且严格解析的 DTO 重建。

## 待裁决的设计问题

下一切片希望固定严格有界恢复流程，不涉及 DB/keyfile/路由。

- 是否应把新的主要公开 seam 放在更深的 identity-snapshot module，
  接受 keys + checked SnapshotContext + 仅含 current row last_activity、
  idle_expires、revoked 的小 context + now，内部先 open AEAD、严格 parse、
  匹配独立 issuer/subject/policy、重建完整时间轴、复用 check_session_time，
  最后产出已有 checked SessionIdentityEvidence？还是保留独立公共 raw
  decoder 更好？请比较调用方误用面与 interface 复杂度，不默认必须新增
  两套同样职责的时间结构或把所有 row 字段暴露为公共 API。
- 若增加与 open 对称的 `seal_identity_snapshot(keys,context,evidence)`，
  检查 evidence issuer/subject/policy 与 expected 一致，再 encode+seal，
  不使用时钟、不改变证据时间，是否有必要？它不应冒充当前授权；expired
  证据经重新加密仍必须在恢复时失效。保留现有 byte seam 不作为明文落库许可。
- SnapshotContext 当前字段私有。建议最小的 crate-private identity matching/
  lifetime accessor，还是新的公共 context？不能让 envelope/DTO 为自己
  定义 expected context，也不能强迫调用方重复不一致的 immutable metadata。
- 解码必须在按声明大小分配前校验 total/field/count/logical budgets、UTF-8、
  strict order/duplicate、所有tag、bool、截断和 EOF。推荐先借用解析并完成
  context/time 验证，随后才建立 owned Principal，不复制临时明文集合。
  这种两遍/借用策略是否足够简单、是否有遗漏或 TOCTOU？
- 已有 capture 接受 owned Principal 并重新检查不变量，失败会 drop 普通
  Strings/Attrs（不是 zeroize）。如何复用这个 checked constructor，
  又避免在所有可失败验证前制造不必要 owned 明文副本？不要为测试或实现
  新增 public unchecked constructor；也不要无理由把 Zeroize 依赖/可变
  trait 扩散到整个通用表达式引擎。说明能合理保证与必须保留的内存擦除限制。
- 推荐最小封闭静态错误类别和公开 seam 行为测试。需要独立坏包和精确
  边界，而不是仅 encoder→decoder roundtrip。设计 parser 时不能依赖
  数据库/HTTP 的截断或认为认证过的 bytes 自然是有效 DTO。

请指出根本阻断、最小可落地 interface、未来 adapter 必须承担的来源/一致
视图责任及本切片不应承诺的能力。若这些问题需要重大产品取舍，给具体失败
场景；不要把后续 OAuth/存储/RBAC 都拉进本切片一起实现。
