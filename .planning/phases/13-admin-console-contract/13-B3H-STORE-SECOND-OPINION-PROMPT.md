# 独立第二意见：持久浏览器会话的下一存储切片

你是独立的安全/存储架构顾问。本次只给已验证需求、约束和源码事实，
不提供主设计者倾向。请基于它们独立判断，中文输出，不写代码或修改文件。
这是已有 Phase 13 的咨询子步骤，不启动新产品/里程碑或执行开发工作流。
不要使用工具、读取其他文件、查询数据库、启动服务、联网或获取凭据；
本输入足以形成建议。不要重新运行已完成测试，也不要假定待实现内容已存在。

## 产品与安全要求（已决定，不重新表决）

- ontoforge 是 Rust 自托管 ontology/object-graph 项目。REST 与 MCP 使用
  同一授权语义，业务写入经 Action，管理写入经受保护管理 Action。
- 管理台同仓、API-only、前后端独立构建，Rust 不依赖 Node/console产物。
  当前仍是后台基础阶段，不实施前端或开放新 cookie 路由。
- 浏览器会话持久化于现有 SQLite 或 PostgreSQL；同 DB 和同部署密钥下
  正常重启保留未过期且未撤销的有效会话，过期/撤销状态不得复活。
- 浏览器仅持有 256-bit CSPRNG opaque session ID，DB只存hash，不存原始
  cookie secret、JWT、refresh token或明文身份快照。ID传输编码未锁定。
- snapshot仅持久化最小外部身份材料：issuer/subject、外部groups、
  typed attrs、原始issued/verified/token-expiry时间、身份policy fingerprint。
  不保存角色权限或本地组成员快照。成功解密不等于授权。
- 每次授权重新读取当前session、principal enabled状态、本地成员关系、
  roles/bindings以及适用delegation约束。下一次decision须看到此前已提交
  的本地变更；权威一致视图不得早于decision start，不拼接不同视图、
  不读落后replica或复用旧transaction。已开始decision不承诺被追溯取消。
- mutable storage revision与AAD-bound session generation必须不同。
  撤销/idle更新要guarded，过期、撤销、旧generation不能被touch复活；
  touch失效不能忽略。idle extension不改变原始证据时间。
- 共享时间规则：UTC整秒i64、可信墙钟、now>=recorded activity；
  deadline=min(token_expiry, issued_at+900, verified_at+900, absolute_expiry)；
  exact deadline拒绝。两次+900分别checked；overflow/future/misordering拒绝，
  没有skew grace。缺/无效iat在login validation拒绝（尚未实现login）。
- epoch与加密keyring属TOML-only ops trust root，在DB/仓库之外稳定保存；
  不生成默认部署key、不fallback。原始keys不进UI/API。key IDs精确显式，
  new key写入、retained old keys只读；缺key失败关闭。不能重用key ID换bytes。
  轮换/重封装不刷新身份；如实施re-encryption须guard generation/revision。
- 旧DB备份恢复须有独立ops epoch失效步骤；不承诺AEAD能自动防DB rollback。
- bearer+cookie同时出现必须拒绝。CSRF为独立server key下的HMAC，不能与
  snapshot key或version/query signing key混用。当前不实施CSRF/登录端点。
- MCP用户委托与服务身份仍必需，但浏览器cookie不是MCP凭证。
- 公共接口/错误/Debug不回显路径、IDs、时间、输入bytes、keys或envelopes。
  不给通用Principal添加serde，不做独立公开的通用身份DTO decoder。
- 测试跨公开seam，SQLite/PG语义一致，逐行为RED->GREEN，非私有helper测试。
  不对共享/生产数据库执行任何试验查询；本次只讨论设计。

## 已实现、已验收的纯auth基础（不是完整浏览器认证）

auth crate不依赖storage，现有依赖方向storage -> auth -> engine。

- check_session_time(SessionTimeline, now)纯时间判定；不是认证/授权/存储。
  Timeline含issued_at/verified_at/created_at/last_activity_at/token_expires_at/
  absolute_expires_at/idle_expires_at/revoked_at。any Some revoked优先拒绝。
  issued<=verified<=created<=last_activity<=now、严格deadline顺序被检查。
- SnapshotKeyId为1..64 ASCII alnum/_/-，immutable keyring精确选key。
  raw32文件loader已完成，只读、拒绝非regular/非恰好32bytes、允许指向
  regular file的ops symlink。不解码、不自动生成、不接bootstrap配置。
  Windows 7测试通过，Unix cfg未编译/运行，缺口已记录。
- XChaCha20-Poly1305字节envelope，schema/epoch/session_digest/principal_id/
  generation/created_at/absolute_expires_at/policy fingerprint被上下文绑定。
  key ID在envelope中，选择exact configured key。envelope cap262254bytes，
  plaintext cap262144bytes，临时明文SecretBox。
- SnapshotContext::new(epoch,&[u8;32]digest,&PrincipalId,generation:u64,
  created_at:i64,absolute_expires_at:i64,&[u8;32]fingerprint)。
  generation完整u64，包含0和MAX，没有限制为SQL signed bigint。
  canonical principal id="{issuer}|{subject}"，first pipe分隔；
  issuer/subject各非空且<=4096 UTF8bytes，总<=8193，issuer不能含pipe。
  Rust PrincipalId/capture未拒绝NUL；subject可含pipe、UTF8或NUL。
- 有界白名单SIED v1 encoder与strict parser，canonical ordering、typed tags、
  完整validation pass先于owned collections materialization，exact EOF。
- seal_identity_snapshot检查issuer/subject/fingerprint对独立context，
  encode并seal；不读取时钟，重封装保留原始证据时间。
- restore_identity_snapshot(keys,expected,current,now,envelope)：
  current.revoked优先 -> AEAD -> strict DTO -> 独立id/fingerprint比较 ->
  以context.created/absolute、DTO原始证据时间及current.last_activity/idle
  构造timeline -> shared时间校验 -> materialize/capture evidence。
  current=SessionRestoreState{last_activity_at,idle_expires_at,revoked_at}。
  返回SessionIdentityEvidence，不返回有效授权。
- DTO和typed restore验收不放行存储/完整登录，17项typed snapshot测试已通过，
  不需要你重跑或重新审查已验收实现。

## 当前storage事实（没有会话表/实现）

- crates/ontoforge-storage有EditStore，SQLite/Pg两adapter，锁定sqlx0.9.0、
  sea-query1.0.2、sea-query-sqlx0.9.1、sha2 0.10.9。
- 两DB已有0001..0006 migrations。of_user仅principal_id/issuer/subject/
  created_at/last_login_at；是login记录，不是claims/权限目录。
  无disabled标记、browser sessions、本地groups/membership或delegation表。
  of_role/of_role_binding/of_admin_audit已存在；业务RBAC已有user/group
  bindings，当前组来自IdP。独立management permission词表已加，
  本地group/status/management授权完整链尚待。
- of_user identity列为TEXT；SQLite timestamps是ISO UTC TEXT，
  PG是timestamptz。现有LoginRecorder节流record_login，不是会话模块。
- EditStore::request_snapshot返回{active:Arc<ActiveDefinition>,scope:ScopeSet}。
  内部read_active_definition_in要求Some，否则"no active definition"；
  然后load_scope_in，同一transaction中读，commit后才返回和编译/网络工作。
  因此不能未经讨论就把该接口当作管理登录完整authz frame。
- 内部WriteTx枚举SQLite/Pg。begin_write在SQLite用BEGIN IMMEDIATE，
  Pg用pool.begin。reload::begin_definition_tx先设置lock_timeout再取
  definition lock：Pg是pg_advisory_xact_lock，SQLite由写事务序列化。
  现有reload/migrate/scope apply共用此短事务锁，不是进程lease。
  尚不存在的新session/status/membership writer不会自动被这个协议覆盖。
- Pool<DB>::begin_with在锁定sqlx-core0.9源码可用，接受impl SqlSafeStr，
  acquire新连接后Transaction::begin(...,Some(statement))。
  Transaction Drop对未完成事务触发start_rollback。
- StoreError::from_sqlx保留db.message与code（或other.to_string），仅特别
  redacts configuration error；不能默认其满足新session错误的严格脱敏要求。

## 核实的官方DB语义

- PG READ COMMITTED每条SELECT独立snapshot，同transaction多个SELECT仍可
  不同；REPEATABLE READ在首次非transaction-control statement建snapshot，
  后续共享，并发row update冲突可能让整个transaction失败。
  https://www.postgresql.org/docs/current/transaction-iso.html
  https://www.postgresql.org/docs/current/sql-set-transaction.html
- PG所有character types不能存NUL，且受DBencoding约束，binary type不同。
  https://www.postgresql.org/docs/current/datatype-character.html
  https://www.postgresql.org/docs/current/datatype-binary.html
- SQLite WAL reader从read transaction起持有同一snapshot；
  BEGIN DEFERRED首次访问才实际开始，SELECT先则read；upgrade到write可能
  SQLITE_BUSY_SNAPSHOT，必须结束旧snapshot再开始。BEGIN IMMEDIATE
  先取write，成功后阻止其他writer抢入。现有store使用IMMEDIATE。
  https://www.sqlite.org/isolation.html
  https://www.sqlite.org/lang_transaction.html

## 待独立回答

1. 下一最小但安全的存储垂直切片是什么？哪些可以先落地，哪些必须等待
   principal状态/本地RBAC才可启用？不要把“部分准备未齐”偷换为可登录，
   也不要要求一次实现所有OAuth/MCP/UI才能验证一个正确的存储module。
2. 给出两DB一致的coherent read与guarded mutation协议。讨论statement
   snapshots、现有metadata lock、新writer参与、decision start、CAS失败、
   concurrent touch/revoke/restart；不把锁当lease。明确需要哪种fresh读取，
   哪些已开始decision可继续，不在time/authorization间混淆。
3. 建议row的数据形状与generation/revision/身份表示、bounded读取，
   envelope/key-ID metadata、TTL/overflow/rotation处理。保留已接受的
   全u64/UTF8身份，或明确说明收窄契约及代价；不静默cast/trim/normalize。
   只给设计，不输出可执行SQL/migration。
4. 建议module owner及小而深的Interface形状、错误模型、clock seam。
   说明如何避免caller组合从未共存的context/state/permissions、误把
   解密成功当授权、忽略touch invalidation；考虑I/O/pool/lock排队后的now。
   不写具体实现代码，避免auth反向依赖storage的cycle。
5. 明确opaque cookie ID生成/strict解析/hash与存储的责任，如何不引入
   通用Principal serde或plaintext路径；CSRF/完整login仍不在本slice。
6. ADR0033第7条原文是“No stored evidence may outlive the minimum of
   verified ID-token expiry, ID-token issued-at plus 15 minutes, server
   verification time plus 15 minutes, and absolute session expiry.”
   请区分逻辑有效性、存储retention、WAL/备份及应用离线时物理销毁能否保证。
   不暗改accepted要求；若需要澄清/补充，明确列出，而非声称过期即物理擦除。
7. 给出优先的公开seam测试与跨DB race验收，包含真正restart persistence、
   expired/revoked不复活、coherent view、stale touch、counter极值、大小/错误
   脱敏。标记哪些只证明foundation、不构成完整身份/授权验收。

请先给总体建议，然后列高风险遗漏、最小切片/接口、测试与未决事项。
不得声称当前已经具备未列出的enabled/local membership/cookie功能。
