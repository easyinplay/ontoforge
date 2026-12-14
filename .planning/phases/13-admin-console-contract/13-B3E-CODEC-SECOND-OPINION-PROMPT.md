# 独立审查：受限身份证据的专用编码

请仅根据以下已核实事实、已接受要求和约束给出独立意见。不调用工具、
不读取文件、不执行代码、不修改仓库，不索取凭据。输出设计建议，不声称
已通过运行时验收或完整安全审计。

## 已接受要求

自托管 Rust 服务需要 SQLite/PG 持久化浏览器会话，正常重启保持仍有效登录。
浏览器只持有随机 opaque 会话秘密；DB 不存其明文。身份材料必须专门加密，
不能把通用 Principal、JWT、access/ID/refresh token 或有效权限快照持久化。
每次请求的当前授权、撤权与一致权威视图仍由后续模块负责。

专用 DTO 白名单仅有：原始已验证 issuer/subject、外部组、typed mapped
attributes、issued_at/verified_at/token_expires_at，以及 32-byte 身份策略
fingerprint。格式须版本化、无歧义，不能静默丢字段或截断。未来解码必须
匹配独立 expected context 中的 principal/policy，并结合共享时间校验及
当前授权；字节解密或格式解码本身不能授予权限。

## 当前代码事实

- Rust edition 2024，MSRV 1.98，unsafe 禁止。
- Principal 内含 canonical PrincipalId = `{issuer}|{subject}`，issuer、
  subject、BTreeSet<String> groups、Attrs。issuer 不许含 `|`，subject
  可以含它。generic Principal 不能增加 Serialize/Deserialize。
- Attrs 内部是 BTreeMap<String,AttrValue>，公开 iter() 按名称排序。
  支持标量 String/Int(i64)/Bool；同质 String list / Int list；空 list；
  Null。Double、混合列表、bool list、Scalar::Null 不在受限证据白名单。
- 不可变 SessionIdentityEvidence 只能通过 checked capture 获得；公开只读
  principal()/times()/policy_fingerprint()/format_version()，版本目前为 1。
  capture 已检查身份一致性、白名单类型、时间合格及下列边界：
  issuer/subject/group/string <=4096 UTF-8 bytes；group count <=1024；
  attr count <=128；attr name 1..256 bytes；每个 list <=1024 elements。
  另有 65536 逻辑预算（文本字节 + 每个 int 8 + 每个 bool 1）。
  空文本元素不收费，因此逻辑预算不等于编码体积。
- SessionIdentityEvidence 无 Serialize/Deserialize/Clone，Debug 恒定脱敏。
  返回它不证明 IdP 真实来源、未来有效性或当前授权。
- 字节级 AEAD 已实现并审查通过：seal/open 使用借用的 immutable keyring
  和 checked expected context；临时及返回明文为 SecretBox<Vec<u8>>；
  192-bit OS nonce，精确 key ID，无 fallback。envelope 和 AAD 独立版本化。
  payload 硬上限 262144 bytes，完整 ciphertext envelope 上限 262254 bytes。
  这不保证所有逻辑 capture 成功的对象都可编码；超过必须显式失败。
- 当前 72 项 auth/session 相关回归通过。没有 DTO 编码/解码、持久 session
  行、key loader、OIDC browser callback、cookie 登录或 live RBAC 集成。

## 本次候选切片范围

下一实现只做 encode-only seam：输入 checked SessionIdentityEvidence 的
只读引用，输出有界且 Debug 脱敏的 SecretBox<Vec<u8>>，或静态封闭错误。
保留原始所有白名单值，拒绝编码体积超限。暂不实现解码、存储或路由；
返回 SecretBox 不等于批准明文写 DB，之后必须经已实现 AEAD。

不引入新第三方依赖。仓库已有 serde/serde_json、secrecy、typed 属性容器。
需考虑编码中间分配及超限失败路径，避免增长缓冲区释放未擦除的明文。
不能依赖 UI 限制或假设数据库/HTTP 已截断输入。

## 请评估

1. encode-only 小切片是否安全、是否值得单独落地？其 seam 应捕捉与不捕捉什么？
2. 对此私有加密 DTO 选择最小、版本化、规范化的编码方案：比较现有
   serde_json 与 flat typed binary 的实际实现/有界解码复杂度。不要默认
   假设任何编码库自动完成 collection/count/duplicate/size 防护。
3. 推荐具体字段布局、类型标识、整数/UTF-8 表示、canonical 顺序。说明
   哪些规则必须由未来 decoder 强制，防止现在锁入不可安全实现的格式。
4. 推荐编码上限和失败路径的实施方式，特别是大量空列表元素使编码大小
   超过逻辑预算的问题。是否需要独立 byte cap，如何避免未擦除的中间副本？
5. 给出公开 seam 的字面量 fixture、所有支持类型、determinism、UTF-8、
   exact-cap 与 cap+1 测试建议。禁止凭功能通过就声称 TDD 或完整认证完成。

指出真正阻断此小切片的缺陷；不要把尚未启用的登录、存储、撤权等后续门
当作必须在本切片一并实现的理由。若有根本设计分歧，请给明确失败场景。
