# B3n01：trusted provider metadata 事实调研

日期：2026-11-18。性质：generic researcher 的文档/source 阅读，不是设计、实现、独立 SWE-2 意见或 Phase admission。
范围依据：`../quick/261118-wsr-b3n01-trusted-oidc-provider-metadata-res/261118-wsr-CONTEXT.md` 全文及注册 `research-prompt.stdout`（`max_iterations:3`）；仅本文件可写，主会话另加 quick-task 指针。
标记：**VERIFIED** = 已读取一手文本/固定 release 源码或本地源码，不表示运行验证；**OPEN** = 尚未规定/实证。下文实现行为不是应采用的策略。
TDD 跳过：仅文档事实研究；未来安全逻辑不豁免 TDD。没有 Cargo、测试、listener、provider `.well-known` 调用、登录、token、DB、环境修改、嵌套 agent/model 或 git mutation。

## 1. 规范：issuer、URL 与来源绑定（VERIFIED）

- [Discovery §2、§3][D3]：已由配置知道 issuer 时，WebFinger issuer discovery 可跳过；metadata 的 `issuer` REQUIRED，HTTPS，无 query/fragment；同一主机允许多个 path issuer。
- [§4.1][D41]：GET issuer 后附 `/.well-known/openid-configuration`；issuer 含 path 时先移除末尾 `/`。例如 `https://example.com/issuer1` → `/issuer1/.well-known/openid-configuration`，不是 `/authorize` 推导。
- [§4.3、§5][D43]：metadata issuer MUST 与用于 discovery 的 issuer 一致，ID token `iss` 也 MUST 相同；JSON unescape 后按 Unicode code point 相等，MUST NOT Unicode normalization。构造 URL 的尾斜线处理不授权将 issuer 当作 URL 等价类比较。
- [RFC 8414 §3、§3.1、§3.3、§5][R8414]：OAuth metadata 的默认构造把 `/.well-known/oauth-authorization-server` 插在 host 与 issuer path 之间；对 `/issuer1` 得 `/.well-known/oauth-authorization-server/issuer1`。不能把此算法无说明地套到 OIDC Discovery path；两者均要求返回 issuer 相等。
- Discovery §3：`authorization_endpoint` REQUIRED；code flow 的 `token_endpoint` REQUIRED（仅 implicit 可省）；`userinfo_endpoint` RECOMMENDED。三者 MUST HTTPS，MAY port/path/query；绝对 HTTPS endpoint 不等于 issuer 同源 endpoint。
- [RFC 6749 §3.1、§3.2][R6749]：authorization/token endpoint MUST NOT fragment，既有 query MUST 保留。Discovery §3 的 `jwks_uri` REQUIRED 且 MUST HTTPS；该字段没有另列同源、query/fragment 禁令；`userinfo_endpoint` 则列 HTTPS、port/path/query，未重复 fragment MUST NOT。不能把 auth/token 条文或更严本地限制无区别地套给所有字段。
- userinfo **URL component** 不等于 `userinfo_endpoint`：Discovery §3 没有逐字段重复 userinfo 禁令；[RFC 9110 §4.2.4][R9110] 禁止 sender 在消息 target URI/field value 生成 userinfo（含 `@`），接收不可信 HTTP(S) URI 时 SHOULD 检出并作为错误。项目现有 console issuer 校验更明确地禁止 credentials。
- [Discovery §7.1、§7.2][D7]：RP MUST 检查配置请求的 TLS certificate 与 issuer URL；攻击者自己的 HTTPS metadata 自称另一个 issuer 不足以建立信任。配置的 issuer、返回 issuer、token `iss` 三者核对与 TLS 来源验证共同防冒充。
- Discovery 没有规定 authorization/token/JWKS 必须同 host；HTTPS + 已验证 metadata 是来源链，不证明每个 endpoint 的运营归属、网络安全或业务可用性。跨源、redirect、网络地址限制属于额外应用策略，不能从“可跨源”推导“任意地址都可抓取”。
- [Core §3.1.3.7][C3137]：`aud` MUST 包含该 issuer 下注册的 `client_id`，额外 audience 不可信则 MUST 拒绝；验签 MUST 使用 issuer 提供的 keys。共享 public key material 本身不能证明 issuer、client 或 metadata provenance。
- [RFC 9700 §4.4.2][R9700]：只有一个 AS 时不要求 mix-up defense；交互 ≥2 AS 的 client MUST 防 mix-up，并对每次 authorization request 保存 issuer、绑定 user agent。issuer 代表 authorization/token endpoint 组合；只记 authorization URL 不够。
- [RFC 9207 §2.4、§3、§4][R9207]：支持此机制的 client 对返回 `iss` 解码并精确比较；不匹配 MUST 中止。advertised support 时缺 `iss` MUST 拒绝；advertisement 默认 false。RFC 9700 §4.4.2.1 的 ID-token alternative 指 authorization response 中的 ID token，不能把 code exchange 后才收到的 ID token 当作提前防止 code 发错 endpoint 的证据。

## 2. Metadata schema、默认值与实际能力（VERIFIED）

以下为 Discovery §3/§4.2，除非明确标 RFC；`client_id`、secret、redirect URI 是 client registration，不由 OP-wide capability list 自动产生。

| 字段 | 规范状态 / 省略含义 | 与本次 profile 的事实关系 |
| --- | --- | --- |
| `issuer`, `authorization_endpoint`, `token_endpoint`, `jwks_uri` | 前三行所述；code flow 四者均需要 | issuer 身份与 URL 合法性不是同一个检查 |
| `response_types_supported` | REQUIRED string array，无省略默认 | `code` 与 `code id_token` 是不同完整值；只列后者不等于列了 `code` |
| `subject_types_supported` | REQUIRED string array：`public` / `pairwise` | 不是可以因无 UserInfo 请求就忽略的必填 metadata |
| `id_token_signing_alg_values_supported` | REQUIRED string array，MUST 包含 `RS256` | advertised list 不是本地 allowlist；不是允许 token header 自选任意算法 |
| `grant_types_supported` | OPTIONAL；缺失默认 `["authorization_code","implicit"]` | 已提供但不含 `authorization_code` 与缺失不同 |
| `response_modes_supported` | OPTIONAL；Discovery 的 Dynamic OP 默认 `["query","fragment"]`；RFC 8414 §2 也定义此默认 | 默认存在不等于强迫应用支持 implicit/fragment |
| `scopes_supported` | RECOMMENDED；OP MUST 支持 `openid`；可不广告某些支持的 scope | 缺失不证明没有 `openid`；Core scope SHOULD 列出（若支持） |
| `token_endpoint_auth_methods_supported` | OPTIONAL；缺失默认 `client_secret_basic` | `client_secret_post` 不是缺失默认；secret possession 不决定采用哪种 method |
| `token_endpoint_auth_signing_alg_values_supported` | Discovery OPTIONAL，用于 `private_key_jwt` / `client_secret_jwt`；不能使用 `none` | 不是 ID-token alg list；basic/post 不因缺此项而缺少认证方式 |
| `userinfo_endpoint`, `claims_supported` | RECOMMENDED，后者可非穷尽 | 不要求为本次 ID-token-only 验证增加 UserInfo 网络调用 |
| `code_challenge_methods_supported` | RFC 8414 §2 OPTIONAL；原文省略语义是 AS 不支持 PKCE | 不存在“省略自动默认 S256”规则 |

- Discovery §4.2 与 RFC 8414 §3.2：成功 MUST HTTP 200、JSON object、`application/json`；多值 claims 为数组，零元素 claims MUST 省略。required claim 缺失不因 RS256 MTI 或客户端默认而变成合规。
- `null`、错误 scalar/object/element 类型不是所声明的 string/string-array；规范未定义“null = omission”。空 array 与缺字段也不同；未知扩展字段可出现，未知 list 值不自动成为本应用已支持能力。duplicate-member、大小与递归深度处理没有由这些条文给出统一应用限值。
- **区分规范与 decoder**：Go 1.22.7 [`encoding/json` 文档源码 L78–91][GOJSON] 对 slice 的 null 置 nil，对 string 的 null 不变且无 error；typed wrong shape 通常报 `UnmarshalTypeError`。下述 RP 的普通 Go struct decode 因而不等于完整 OIDC schema validation（未运行样例）。
- [RFC 9700 §2.1.1][R9700]：AS MUST 支持 PKCE，MUST 提供支持检测途径；advertise metadata RECOMMENDED，但 MAY 用 deployment-specific 方式保证/判定支持。因此 RFC 8414 的缺失语义不能替代现实部署能力的独立证据，也不能默认为可用。
- [RFC 7636 §4.2、§4.3、§5][R7636]：能使用 S256 的 client MUST 使用 S256；省略**请求参数** `code_challenge_method` 才默认 plain，与省略 metadata 无关。§5 的发送扩展参数建议不证明服务器实际验证 verifier。
- RFC 9700 §2.1.1：public client MUST PKCE，confidential client RECOMMENDED PKCE；challenge/nonce MUST transaction-specific 且绑定 client/user agent。§4.8.2 要求 AS 拒绝未有 challenge 却带 verifier 的 exchange，广告 S256 本身不证明执行了此项。
- [Core §9][C9]：未注册 client authentication method 时默认 basic；basic、post、secret-JWT 是不同方式。asymmetric ID token 与使用 secret 做 client authentication 不矛盾。这里没有选定 basic/post 或任何 fallback 策略。
- [Google 官方 Discovery document 示例][GOOGLE]：issuer `accounts.google.com`，token `oauth2.googleapis.com`，JWKS `www.googleapis.com`，UserInfo `openidconnect.googleapis.com`；示例省略 `grant_types_supported` / `response_modes_supported`，**包含** `["plain","S256"]`。这是官方文档例子，不是 live provider response 或对任意部署的能力认证。

## 3. 两个已发布 relying party（VERIFIED，非推荐）

版本选择为可核对的历史 release，不声称 latest；两者都实际消费 OP metadata，不把 metadata 发布方 Authelia 当 RP。
- **OAuth2 Proxy v7.8.1**：[release][OPREL] 2025-01-15；tag commit `04cc932976c0336cb0393165b939a9c5eb160030`。`go.mod:13,42` 固定 go-oidc v3.11.0 / x/oauth2 v0.24.0。
- [`pkg/providers/oidc/provider.go:12–74`][OPDISC]：自写 discovery，TrimSuffix + well-known；普通 struct 提取 issuer/endpoints/PKCE/signing algs，默认 exact issuer check；未在此函数校验所有 required metadata、HTTPS、userinfo/fragment 或 endpoint 同源。
- [`providers/providers.go:88–113,146–179`][OPWIRE]：provider 构造期同步 discovery，失败向上返回；启用 discovery 时覆盖配置中的 login/redeem/profile/JWKS URL。PKCE 由配置显式 opt-in，不以 metadata 自动启用，也不在该函数强制选项位于 advertised list。
- [`provider_verifier.go:92–159,201–208`][OPVERIFY]：configured issuer + discovered JWKS 构造 verifier；advertised nonempty signing list 传给 go-oidc。`SkipDiscovery` 可用手工 JWKS/static keys，`SkipIssuerVerification` 同时影响 discovery 与 token issuer check。
- 同文件把 go-oidc `SkipClientIDCheck=true`，但 [`verifier.go:30–97`][OPAUD] 自行检查 configured client/extra audience 的任一匹配，并非没有 audience validation；该语义不同于本项目每个额外 recipient 都需受信。
- [`requests/http.go:20–25`][OPHTTP] 与 [`builder.go:94–115`][OPBODY]：discovery 使用默认 HTTP client，无总 Timeout/自定义 CheckRedirect，body `io.ReadAll` 未加尺寸上限；[`result.go:53–98`][OPRESULT] 要求 200 后 JSON decode，未强制 Content-Type。网络/decode/status/issuer 错误可终止构造。
- [`validation/options.go:33–46`][OPTLS]：支持 CA files/system trust 选择，也有 `SSLInsecureSkipVerify`；[`options/providers.go:223–244,274–285`][OPOPTS] 还有 skip-discovery、skip-issuer、skip-nonce，且此历史 release skip-nonce 默认 true。这些 bypass 不构成本项目需要接受的政策。
- **Argo CD v2.14.11**：[release][ARREL] 2025-04-22；tag commit `82831155c2c1873b3b5d19449bfa3970dab9ce24`。`go.mod:24,89` 同样固定 go-oidc v3.11.0 / x/oauth2 v0.24.0。
- [`util/oidc/provider.go:18–74,190–205`][ARPROV]：lazy discovery，首次 Endpoint/ParseConfig/Verify 触发，成功 memoize；失败不保存 provider。背景 context + configured issuer + injected HTTP client 调 go-oidc.NewProvider；没有 endpoint same-origin check。
- [`util/oidc/oidc.go:104–166,290–305`][ARAPP]：client ID/secret/issuer 来自 settings，oauth2.Config 使用 discovered endpoints；login discovery/config 错误返回 HTTP 500。读取的 server code-flow 路径没有 metadata S256 admission（不要把其他 CLI/UI PKCE 路径推断为这一条路径）。
- [`provider.go:88–187`][ARPROV]：按 allowed audiences 尝试验证；特定 signature-failure error 会重新 discovery 再验一次，成功才替换 provider。[`settings.go:1986–2015`][ARAUD] 默认 audience 为 client ID 加非空 CLI client ID；允许 configured audiences 与缺 aud bypass，后者默认 false。
- [`oidc.go:120–142`][ARAPP]：dial 30s、TLS handshake 10s；没有 HTTP client 总 Timeout/CheckRedirect。[`settings.go:2027–2051`][ARTLS] 支持 custom rootCA 与 `oidc.tls.insecure.skip.verify`，不是 issuer equality bypass；Dex 还有专用 URL rewrite transport，不能代表外部 provider 路径。
- 两 RP 上述 discovery 路径都沿用 Go 默认 redirects；[Go client source][GOHTTP] 默认在 10 consecutive requests 处停止，Timeout=0 无总超时。这不是“redirect 禁止”或“有 metadata body/time bound”；部署代理/外围时限不在本次证据范围。

## 4. SDK 行为与规范的边界（VERIFIED）

- **go-oidc v3.11.0** tag commit `0fe98873951208147e6d412602432038c91cda54`；[`oidc.go:208–258,543–553`][GODISC] 与两个 RP dependency 对齐：200 后 ReadAll/JSON；issuer exact comparison（context override 可跳过）；只复制 endpoints，不校验其 origin/HTTPS；JSON 有效时不强制 Content-Type。
- discovery signing list 会过滤库不支持的算法；[`verify.go:137–145,313–320`][GOVERIFY] 中，config/discovery 都没有留下算法时 fallback RS256。**此库行为不是 REQUIRED metadata 缺失的规范默认**，全 unsupported list 也可能过滤为空。
- [`verify.go:259–280`][GOVERIFY] 的 token issuer check 有 Google 无 scheme 特例，aud check 只保证包含 client ID且明确不保证 authorized party；还有 SkipIssuer/ClientID/Expiry/Signature knobs。不可用这些 permissive 选项回退本项目已冻结 policy。
- [`jwks.go:51–77,158–190,242–268`][GOJWKS]：固定 JWKS URL、lazy remote fetch、缓存 key 验不过才远端查询；constructor context cancellation 被忽略，HTTP client 可注入；ReadAll 无 body bound，status/decode errors 返回。这里没有自行证明 URL 属于 issuer。
- 两 RP 所读 code exchange 构造没有指定 AuthStyle；共同依赖 [`x/oauth2 v0.24.0 internal/token.go:212–245`][OAUTH] 的 zero-style probe：先 header，error 后 body，成功按 token URL 缓存 style。不是从 `token_endpoint_auth_methods_supported` 做严格协商，也不是本任务认可的 secret 投递策略。

## 5. 当前仓库接缝与缺口（VERIFIED；路径均相对仓库根）

- `crates/ontoforge-engine/src/config.rs:32–58,338–392`：ServerConfig deny_unknown_fields，**没有 `[console]` registration**；`auth.oidc` 实际为 `Vec<OidcConfig>` / `[[auth.oidc]]`。issuer、API audience、静态 jwks_uri、groups、algorithms、leeway/cache、CA file 已有；默认 algs 精确为 **RS256 + ES256 + EdDSA**。
- 同文件 `894–955,1053–1075`：issuer 去重、`|` 禁止、非空 audience/groups、非空 asymmetric algs；issuer/JWKS 共用 URL checker，允许 HTTPS 或 loopback HTTP，拒绝解析后非空 userinfo，但**未检查 query/fragment，也未比较 issuer/JWKS origin**。不等于 console validator 的更严 issuer policy。
- `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md:534–561`：authorization endpoint 必须来自 configured issuer 获取的 trusted discovery；exchange configured token endpoint + resolve_secret；console client 新 TOML root 与 API audience 分离；bootstrap/security roots 不转 UI/API。这些是冻结约束，不是本研究新设计。
- `crates/ontoforge-auth/src/pending_login.rs:28–71,76–169`：TTL/capacity/allowed returns 与 process-local state-cookie records；`tokens.rs:68–119` 的 LoginAttempt 暴露 state/cookie/nonce/S256 challenge，ConsumedLogin 暴露 expected nonce/verifier/return path；**没有 issuer/client/endpoint 字段，也不构造 authorization URL**。
- 同 `pending_login.rs:134–168`：wrong cookie 不删除有效 record，成功才消费。该接受行为不因 metadata 调研重开。
- `crates/ontoforge-auth/src/console_id_token.rs:30–49,66–112,119–164`：immutable issuer/client/algorithm/extra-audience/mapping policy + trusted key source；construction 无 key I/O；validate 消费 ConsumedLogin nonce。source trait 文档明确要求 construction 绑定 issuer，material 不能证明 provenance，token header 不选择来源。
- `console_id_token/policy.rs:7–58`：literal HTTPS issuer、禁止 userinfo（含原 authority 的空 `@`）、query/fragment 等，explicit nonempty distinct asymmetric allowlist；`adapters.rs:22–30` 只是 JwksCache error 映射，不新增 discovery ownership。
- `authn/signing_keys.rs:19–46,85–105`：SigningAlgorithms explicit nonempty asymmetric，去重；SigningKeySet bounded parse；缺 `alg` 只在唯一兼容配置算法时接纳，existing key_ops 只允许缺失或恰好 `["verify"]`（`signing_keys/metadata.rs:19–46`）。不修改这套 key policy。
- `authn/jwks.rs:32–58,110–147,236–278`：cache constructor 显式 URI/client/policy/SigningAlgorithms，无 issuer 参数；default 1MiB body、10s total fetch，检查 200、Content-Length 与流式累计尺寸。**这些是 JWKS 界限，不是已存在的 discovery fetcher**。
- `authn/oidc.rs:37–88`：API verifier 将 configured issuer/audience/JWKS/algorithms 组装；client 禁 redirect、connect 5s、总时限取 JWKS policy，可 merge CA。JwksCache 接受外部 client，所以不能推断任意直接构造者都继承此 transport policy。
- `config.rs:30,1113–1159`：既有 `resolve_secret` 要求 env-name/file-ref 恰一，file 相对 config_dir，64KiB 上限、UTF-8、去单个末尾 newline、拒空，返回 SecretString；仅阅读，未调用 resolver 或读取 secret。
- namespace：`authn/mod.rs:59–68,93–112` 的 API mapper 用 trusted issuer 数量 `>1` 控制 groups prefix；`authn/principal.rs:57–107` 在该 bool=true 时生成 `{issuer}|{group}`。console 的 `namespace_groups` 是外部显式 bool（`console_id_token.rs:46–47,156–161`），当前没有 console config wiring 来决定它。
- read-only `rg` 检查 production Rust：PendingLoginFlow/ConsoleIdTokenValidator 目前只在本身及相互调用处出现，未找到 discovery document consumer/authorization URL builder/token exchange wiring；不是完整 OAuth 登录已实现。`Cargo.toml:35,49` 使用 reqwest/jsonwebtoken，不以 go-oidc 行为代表本仓库。

## 6. OPEN：不在事实研究中裁决

- 哪个 `[[auth.oidc]]` 由 console registration 引用、是否有多个 console provider/client、pending transaction 的 provider/client binding 由何对象拥有，以及 namespace bool 如何与 API issuer 集保持一致，§6.2 和现有类型未给出完整规则。
- configured API `jwks_uri` 与 discovery `jwks_uri` 的一致性/覆盖关系；“configured token endpoint”与 discovered token endpoint 的冲突处理；metadata alg list、API alg config、console explicit alg policy 三者关系尚未接线。没有据此发明配置键或接口。
- discovery 的 redirect/TLS/network-address policy、body/time/depth limits、fetch timing/cache/stale/failure、optional 字段 malformed/unsupported 的 admission，以及缺 PKCE advertisement 时允许何种部署证据，均待主会话定义；比较产品的宽松行为不产生项目默认。
- 未探测真实 self-hosted/external provider、secret auth、PKCE enforcement 或跨 host endpoints 的实际运行；没有 Windows HTTP/full browser/A5 验收，也不改变 audience trust、wrong-cookie preservation 或 key_ops only-verify。
- 主会话下一步负责独立判断，再将 requirements/state/constraints/verified facts 交给**全新独立 SWE-2**；本笔记没有候选方案、选定 interface、优先实现 slice 或模型路由声明。

## 7. 检索与完整性证据

工具：先 MCP server/tool schema discovery；Context7 resolve `/coreos/go-oidc` → query 共 2 calls（返回 rolling `v3`，仅导航，版本事实以 v3.11.0 release 源码覆盖）；Tavily search/extract；`gh api` release/commit/contents；Python `-B` 内存读取 RFC/OpenID/Google 文档与 SHA-256；`rg` 本地只读检索。
Exa 暴露 `crawling_exa` 而非注册 prompt 的 `web_fetch_exa`，调用返回 401 missing API key；未安装、登录或改 key/env，以 Tavily + 官方公开文档读取补足。未运行 ctx7 CLI/native GSD/ralph checkpoint；注册 prompt 的模型字段不构成实际 Sonnet/SWE-2 路由证据；global rule 引用的 `~/.claude/RTK.md` 不存在。
frozen423 manifest `.tmp-b3n-provider-metadata/source-before.json` SHA-256：`5a3ac13f5f409fda0ed53f1e6c5833a8de1af4f8119c4da9a57dc0215be9418c`；写前、写后均逐文件 SHA-256：423 entries，matched 423，mismatches `[]`，manifest hash 相同。本文不是 full-phase verification。

[D3]: https://openid.net/specs/openid-connect-discovery-1_0.html#ProviderMetadata
[D41]: https://openid.net/specs/openid-connect-discovery-1_0.html#ProviderConfigurationRequest
[D43]: https://openid.net/specs/openid-connect-discovery-1_0.html#ProviderConfigurationValidation
[D7]: https://openid.net/specs/openid-connect-discovery-1_0.html#Impersonation
[C3137]: https://openid.net/specs/openid-connect-core-1_0.html#IDTokenValidation
[C9]: https://openid.net/specs/openid-connect-core-1_0.html#ClientAuthentication
[R8414]: https://www.rfc-editor.org/rfc/rfc8414.html#section-2
[R9700]: https://www.rfc-editor.org/rfc/rfc9700.html#section-2.1.1
[R9207]: https://www.rfc-editor.org/rfc/rfc9207.html#section-2.4
[R7636]: https://www.rfc-editor.org/rfc/rfc7636.html#section-4.2
[R6749]: https://www.rfc-editor.org/rfc/rfc6749.html#section-3.1
[R9110]: https://www.rfc-editor.org/rfc/rfc9110.html#section-4.2.4
[GOOGLE]: https://developers.google.com/identity/openid-connect/openid-connect#discovery
[OPREL]: https://github.com/oauth2-proxy/oauth2-proxy/releases/tag/v7.8.1
[OPDISC]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/providers/oidc/provider.go#L12-L74
[OPWIRE]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/providers/providers.go#L88-L179
[OPVERIFY]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/providers/oidc/provider_verifier.go#L92-L208
[OPAUD]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/providers/oidc/verifier.go#L30-L97
[OPHTTP]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/requests/http.go#L20-L25
[OPBODY]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/requests/builder.go#L94-L115
[OPRESULT]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/requests/result.go#L53-L98
[OPTLS]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/validation/options.go#L33-L46
[OPOPTS]: https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.8.1/pkg/apis/options/providers.go#L223-L285
[ARREL]: https://github.com/argoproj/argo-cd/releases/tag/v2.14.11
[ARPROV]: https://github.com/argoproj/argo-cd/blob/v2.14.11/util/oidc/provider.go#L18-L205
[ARAPP]: https://github.com/argoproj/argo-cd/blob/v2.14.11/util/oidc/oidc.go#L104-L166
[ARAUD]: https://github.com/argoproj/argo-cd/blob/v2.14.11/util/settings/settings.go#L1986-L2015
[ARTLS]: https://github.com/argoproj/argo-cd/blob/v2.14.11/util/settings/settings.go#L2027-L2051
[GODISC]: https://github.com/coreos/go-oidc/blob/v3.11.0/oidc/oidc.go#L208-L258
[GOVERIFY]: https://github.com/coreos/go-oidc/blob/v3.11.0/oidc/verify.go#L137-L320
[GOJWKS]: https://github.com/coreos/go-oidc/blob/v3.11.0/oidc/jwks.go#L51-L268
[OAUTH]: https://github.com/golang/oauth2/blob/v0.24.0/internal/token.go#L212-L245
[GOHTTP]: https://github.com/golang/go/blob/go1.22.7/src/net/http/client.go#L57-L109
[GOJSON]: https://github.com/golang/go/blob/go1.22.7/src/encoding/json/decode.go#L78-L91
