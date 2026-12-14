# B3k02：浏览器安全网关启动与 secret 文件调研

调研日期：2026-11-18 UTC。范围：Authelia、OAuth2 Proxy；仅比较公开事实，不构成 ontoforge 需求、实现建议或方案确认。
工作流：父会话 Phase13 GSD/PWF 研究子任务；仅写本文件。跳过战略/Phase/子任务 brainstorming 与 TDD，因为本任务只采集证据，不作设计或代码修改；未运行产品或测试。
方法：已读 `~/.claude/rules/web-search.md`，先发现 MCP 工具再调用；Exa 返回 401（缺少 API key），未查找凭据，改用 Tavily 检索/提取及 `gh api` 读取官方源码、PR、维护者回复。无用户浏览器会话、安装、model call 或项目内容上传。
版本：Authelia 官方 latest release API 返回 **v4.39.28，2026-09-17** [A0]；在线配置文档标记 **2026-09-25**。另单独记录 **2026-11-07 合并、文档标为 v4.40.0 行为**的 reload PR，不将其当作已发布稳定版能力 [A6]。OAuth2 Proxy 源码固定 **v7.14.0，2026-01-17** [O0]，文档固定 `7.14.x`（页面未显示更新日期）。

## 已建立事实与未建立事项

| 产品 / 主题 | 已建立事实（证据范围） | 未建立 / 限制 |
| --- | --- | --- |
| Authelia：文件引用与挂载 | `AUTHELIA_SESSION_SECRET_FILE` 指向进程可读文件，末尾换行自动移除 [A1]。官方 Kubernetes 示例设为 `/app/secrets/SESSION_SECRET`，Secret volume 挂载 `/app/secrets`，`readOnly: true` [A3]。 | 示例含其他历史键名，不应整段视为当前版本规范；未测试具体平台挂载更新传播。 |
| Authelia：默认与生成 | 文档将 `session.secret` 描述为 Redis session 数据加密密钥，推荐随机字母数字串至少 64 字符 [A2]；v4.39.28 的 `validateRedisCommon` 明确拒绝空 secret [A4]。Helm 文档说明 chart 自动生成并注入 secrets [A3]。 | chart 自动生成不等于进程启动自动生成；本次未建立内存 session 模式的密钥生成行为，也未建立独立 operator CSRF secret-file 接口。 |
| Authelia：启动错误 | 不可读 secret 文件导致加载失败；同一 secret 同时以文件 secret 与其他配置方式定义会阻止启动 [A1]。启动配置校验覆盖键名、值、重复 secret 来源；`config validate` 不验证外部 integrations [A5]。 | 没有由这些文档建立“全部 metadata 校验先于任意文件读取”；未建立路径权限位、文件类型、符号链接等逐项校验顺序。 |
| Authelia：浏览器 URL / domain | `session.cookies` 配置 cookie domains；未正确配置的 domain 自动拒绝。`authelia_url` 必须 HTTPS 且可读写对应 domain 的 cookie；domain 必须是该 URL hostname 本身或有效后缀 [A2]。v4.39.28 源码对非绝对、不安全、超出 cookie scope 的 `authelia_url` 记录配置错误 [A4]。 | 这是 cookie scope / portal URL 约束，不等于精确 `Origin` 三元组 allowlist 或通用 CORS 策略；未建立各约束失败与 secret 文件读取的相对顺序。 |
| Authelia：稳定版更改生效 | 维护者明确列出修改配置后 `docker restart authelia` / `systemctl restart authelia` 的既有方式 [A7]；2026-02-23 回复区分不支持的热替换与计划中的 soft-restart [A8]。 | 不能仅凭旧回复断言当前开发分支仍无 reload；也不能把下行新功能归于 v4.39.28。 |
| Authelia：新合并 reload | PR #9620 文档：`X_AUTHELIA_CONFIG_RELOAD` 启用监视配置路径；`X_AUTHELIA_CONFIG_RELOAD_PATHS` 可加 secret 文件/目录；Create/Remove/Rename/Write 触发，Chmod 不触发；`SIGHUP` 可手动触发，无须启用 watcher。reload 校验或 provider 初始化失败会有意 crash [A6]。 | 合并文档以 v4.40.0 为信号语义分界，未验证已发布版本；不证明无停顿 hot swap、保留旧配置或跨文件原子轮换。 |
| Authelia：配置存在 / login routes | `session.secret` 文档用途为 Redis 加密；`authelia_url` 用于需要认证时生成重定向地址 [A2]。 | 未建立可预置完整 secret/origin 配置但单独关闭所有 login routes 的开关；不将用途说明推导为路由启用契约。 |
| OAuth2 Proxy：文件与默认 | `--cookie-secret-file` / `cookie_secret_file` 提供文件路径；7.14.x 文档要求 raw binary 16/24/32 bytes，并给出 `dd if=/dev/urandom bs=32 count=1 > cookie.secret` 生成命令 [O1]。源码 `Secret`、`SecretFile` 默认为空，二者均空是错误 [O2,O3]。 | 本次未验证 deployment-specific mount manifest。文档的 raw-only 说法比 v7.14.0 源码严格：校验调用 `SecretBytes`，可接受解码后长度合规的 URL-base64 [O3,O8]；不抹平文档/源码差异。 |
| OAuth2 Proxy：来源优先级与失败 | v7.14.0 非空 inline `Secret` 优先，只有 inline 为空时才读 `SecretFile`；因此同时设置不报冲突，文件甚至可不被读取。文件模式不可读或有效密钥长度不符会返回 validation 错误；`main` 在此调用 `logger.Fatalf`，不继续构建/启动代理 [O2,O3,O4]。 | 这不是读取失败后的随机密钥 fallback；未证明所有 provider 错误都具有相同策略。 |
| OAuth2 Proxy：可证实的读取顺序 | `Validate` 首先执行 `validateCookie`；其第一步 `validateCookieSecret` 在文件模式调用 `os.ReadFile`，随后才校验 cookie refresh、SameSite、name；redirect URL 解析在更后面 [O3,O5]。 | 是固定版本源码顺序，不是从“启动时校验”推断；不代表配置解析之前读取文件，也未建立所有文件间的完整顺序。 |
| OAuth2 Proxy：文件变更与 CSRF | v7.14.0 `GetSecret()` 每次调用都会在 file-only 模式重新 `os.ReadFile`；CSRF encode/decode、构建 CSRF cipher 都调用它；session-cookie 签名/校验也调用它 [O2,O6,O7]。因此这些后续调用可读取更新的文件，而非只在启动时读取。 | 不能称为完整一致的 hot rotation：cookie session 的 `CookieCipher` 在构造时建立并保存 [O7]，与运行期重读签名 secret 不同；未做轮换一致性/旧会话存活实测。 |
| OAuth2 Proxy：reload 文档边界 | 官方 integrations 明确说明 `client-secret-file` 可在 OAuth provider client secret 更新时重新加载 [O9]。 | 该句针对 **OAuth client secret**，不是 cookie/CSRF key；未找到所查官方文档对整份配置、domain allowlist 的热重载承诺。进程重新启动会再次走配置加载与校验 [O4]。 |
| OAuth2 Proxy：浏览器 domain | `whitelist_domains` 是认证后重定向 domain/port allowlist，支持子域与端口规则；`cookie_domains` 独立控制 cookie domain [O1]。运行期 redirect validator 接受安全相对路径；绝对 HTTP(S) URL 检查 allowlist，不符合时拒绝 [O10]。 | 不是精确 browser `Origin` allowlist；不得从 redirect allowlist 推断 CORS 或 CSRF Origin 校验。未建立启动时拒绝所有 malformed allowlist 条目的保证。 |
| OAuth2 Proxy：login routes | v7.14.0 成功构造后 router 无条件注册 `/sign_in`、`/start`、`/callback`（带 proxy prefix）；启动前已经强制 cookie secret 校验 [O4,O11]。`skip-provider-button` 文档只跳过选择页面直接进入 oauth/start [O1]。 | 所查路径没有“secret 已配置但 login routes 单独不开启”的 gate；这不排除外部 reverse proxy 屏蔽路由。 |

## Primary sources（精确 URL、短引文）

- [A0] https://github.com/authelia/authelia/releases/tag/v4.39.28 ；API https://api.github.com/repos/authelia/authelia/releases/latest ：`"tag_name": "v4.39.28"`，`published_at: 2026-09-17T12:13:30Z`（查询时结果）。
- [A1] https://www.authelia.com/configuration/methods/secrets/ （2026-09-25）： “Authelia will fail to load.”；“Authelia will automatically remove the newlines from the end of the files contents.”；“Authelia will not start if you define a secret as well as any other configuration method.”
- [A2] https://www.authelia.com/configuration/session/introduction/ （2026-09-25）： “The secret key used to encrypt session data in Redis.”；“Domains not properly configured will automatically be denied by Authelia.”；“Use the `https://` scheme.”
- [A3] https://www.authelia.com/integration/kubernetes/secrets/ （2026-09-25）： “The Helm Chart automatically generates and injects secrets into an Authelia deployment.”；示例 `AUTHELIA_SESSION_SECRET_FILE`、`/app/secrets/SESSION_SECRET`、`readOnly: true`。
- [A4] https://github.com/authelia/authelia/blob/v4.39.28/internal/configuration/validator/session.go#L177-L225 （URL 校验）；https://github.com/authelia/authelia/blob/v4.39.28/internal/configuration/validator/session.go#L257-L260 ：`if config.Secret == ""` → `validator.Push(fmt.Errorf(errFmtSessionSecretRequired, "redis"))`。
- [A5] https://www.authelia.com/configuration/prologue/introduction/ （2026-09-25）： “Authelia validates the configuration when it starts.”；“This process does not validate integrations, it only checks that your configuration syntax is valid.”
- [A6] https://github.com/authelia/authelia/pull/9620 （merged 2026-11-07）；固定合并源码文档 https://github.com/authelia/authelia/blob/9cb10f964cfbd8398d64530fd15fc2c44c85609b/docs/content/configuration/methods/files.md#L52-L84 ：“If the configuration reload fails to validate the configuration or a provider fails to initialize this will cause an intentional crash of Authelia.”；“Prior to v4.40.0 the `SIGHUP` signal caused the log file to be reopened.”
- [A7] https://github.com/authelia/authelia/issues/1275#issuecomment-3430688883 （维护者 james-d-elliott，2025-10-22）： “the admin manually initiating this process, which is already possible (`docker restart authelia`, `systemctl restart authelia`, etc)”.
- [A8] https://github.com/authelia/authelia/discussions/11304#discussioncomment-15894493 （维护者 james-d-elliott，2026-02-23）： “We are however planning to add machinery to trigger a soft-restart.”；本条是历史语境，后续以 [A6] 为准。
- [O0] https://github.com/oauth2-proxy/oauth2-proxy/releases/tag/v7.14.0 ；API https://api.github.com/repos/oauth2-proxy/oauth2-proxy/releases/tags/v7.14.0 ：`published_at: 2026-01-17T10:22:42Z`。
- [O1] https://oauth2-proxy.github.io/oauth2-proxy/7.14.x/configuration/overview/ ：“File containing the cookie secret (must be raw binary, exactly 16, 24, or 32 bytes).”；“allowed domains for redirection after authentication.”；“will skip sign-in-page to directly reach the next step: oauth/start”.
- [O2] https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/pkg/apis/options/cookie.go#L48-L80 ：`if c.Secret != "" || c.SecretFile == ""`；`fileSecret, err := os.ReadFile(c.SecretFile)`。
- [O3] https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/pkg/validation/cookie.go#L14-L87 ：“missing setting: cookie-secret or cookie-secret-file”；“could not read cookie secret file: ”；`fileData, err := os.ReadFile(secretFile)`。
- [O4] https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/main.go#L40-L64 ：`if err = validation.Validate(opts); err != nil` → `logger.Fatalf("%s", err)`，随后才 `NewOAuthProxy` / `Start`。
- [O5] https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/pkg/validation/options.go#L23-L103 ：`msgs := validateCookie(o.Cookie)`；后续 `parseURL(o.RawRedirectURL, "redirect", msgs)`。
- [O6] https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/pkg/cookies/csrf.go#L209-L247 及 https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/pkg/cookies/csrf.go#L304-L309 ：`secret, err := opts.GetSecret()`；“CSRF cookie failed validation”。
- [O7] https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/pkg/sessions/cookie/session_store.go#L51-L68 、https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/pkg/sessions/cookie/session_store.go#L120-L168 ：`secret, err := s.Cookie.GetSecret()`；构造时保存 `CookieCipher: cipher`。
- [O8] https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/pkg/encryption/utils.go#L23-L39 ：“SecretBytes attempts to base64 decode the secret, if that fails it treats the secret as binary”。
- [O9] https://oauth2-proxy.github.io/oauth2-proxy/7.14.x/configuration/integrations/ ：“If you set up your OAuth2 provider to rotate your client secret, you can use the `client-secret-file` option to reload the secret when it is updated.”
- [O10] https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/pkg/app/redirect/validator.go#L40-L65 ：“Rejecting invalid redirect %q: domain / port not in whitelist”。
- [O11] https://github.com/oauth2-proxy/oauth2-proxy/blob/v7.14.0/oauthproxy.go#L338-L350 ：`s.Path(signInPath).HandlerFunc(p.SignIn)`；相邻两行注册 start / callback。

## 证据边界与交接

- 未把一般 validation 文档当成文件读取顺序证明；唯一明确顺序来自固定版本 OAuth2 Proxy 源码。Authelia 的相对顺序仍是未知。
- 未建立两个产品具备与待讨论系统完全相同的 trusted-browser-origin / request-proof contract；cookie domain、redirect allowlist、CSRF key 与 OAuth client secret 已分别标注。
- 未执行兼容产品、并发更新或 rotation 测试；引用为文档/源码/官方维护者事实，不是本地运行验证。
- 本文件不含独立 SWE-2 意见，也没有实现选择；父会话可把核验事实及上述未知项作为独立意见的事实输入，不能将比较行为自动转为需求。
