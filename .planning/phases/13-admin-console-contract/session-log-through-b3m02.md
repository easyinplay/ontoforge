# Consumed Phase13 Progress Archive through B3m02

Historical intermediate states, not current instructions. Current pointer is
progress.md; completed B3m02 truth is13-B3M-02-VERIFICATION.md.

## 当前指针（2026-11-18）

最新用户工作方式：持续推进；问题/抉择先调研同类产品，再以需求、现状、约束、
已验证事实（不提供主会话候选方案）请求SWE-2子agent独立第二意见。与主判断一致
或同向补强则直接实施，仅实质分歧请用户决策。不得用无model参数的普通agent冒称SWE-2；
先发现实际可用的显式模型路由，不安装/改全局配置/读取凭据来绕过能力限制。

B3k01/B3k02限定功能与原生leaf验收完成：13-B3K-01/02-VERIFICATION.md。
最近交付为启动加载/Host持有；未启用登录，B3i02/HTTP仍失败延期。
最新源码基线.tmp-b3k-proof-runtime/source-after.json（409路径）。
当前B3l01研究与独立意见完成，用户已选“保留记录（推荐）”：quick261118-ml8；
research/b3l01-login-transaction-research.md。已读契约§6.2/6.3/S-14：
服务器短TTL记录＋浏览器pre-login cookie绑定＋一次消费；正常重启保持已登录
会话的要求不自动扩展到待完成登录事务。A5门禁保留；尚未锁定新interface。
新SWE-2调用完成：显式swe-2-high，export标签一致且零tool calls；原文/receipt
在.tmp-b3l-login-transaction/。主判断与其在错误浏览器cookie时的consume语义
存在实质分歧（保留 vs 先取走后拒绝），见13-B3L-01-DISPOSITION.md行为对照。
错误cookie拒绝且保留有效记录，正确校验后原子消费；不延长TTL。
PLAN已锁定PendingLoginFlow new/begin_at/consume_at与输出公开seam：
显式可信Instant、内存mutex、有限TTL/容量、精确规范return名单、nonce/S256产出。
依赖仅auth新增已锁定缓存base64=0.22.1/subtle=2.6.1及lock edges，文档/源码已核对；
不升级/下载。实现agent77251f5c完成；35测试/32独立PKCE检查及质量门禁通过。
原生task-deliver intent/prompt已注册在.tmp-b3l-login-transaction/native-home。
Worker只改PLAN授权3个旧文件+至多4个新Rust文件，并写新raw receipts/report；
parent负责完整delta、源码/lock graph、测试receipt审查及最终native验收/状态读回。
主审读完整source/tests/delta与raw receipts；Standards751c7de8无硬性问题，
Spec71f05977无发现。两项低优先级规范建议保留为非阻断，不扩散重构。
限定功能结论13-B3L-01-VERIFICATION.md；native实际complete/verified且已读回。
最新源码基线.tmp-b3l-login-transaction/source-final.json（413路径）。
下一项先研究§6.2 console-client ID-token校验：仍须与API bearer audience分离，
并满足nonce/aud/azp及签名/issuer/time。新interface/复用方式尚未选择。
B3m01 quick261118-pbc已初始化，基线413路径；research intent/prompt已注册，
原始prompt在.tmp-b3m-id-token/research-prompt.stdout。仅调研，不写实现。
研究agent5fa476da已返回COMPLETE，仅写84行research/b3m01-id-token-validation-research.md。
主会话已补读23–37，研究全文84行及真实session时间规则已读完；
研究SHA256209cf41c4043fad2306de17e5942e0c3cc48c4f66777079906cc8b865317b1e4，
全部413源码哈希仍匹配。真实研究结果已写.tmp-b3m-id-token/research-result.txt。
重要事实：OIDC errata1/2 azp措辞不同，项目冻结要求不随之放宽；额外audience
必须可信。jsonwebtoken11.1.0会读内部wall clock、舍入部分fractional exp/nbf、
允许issuer数组与aud交集，required-claims不覆盖iat/nonce/azp。不能直接复用其
默认行为当作完整ID-token证明。JwksCache公开但只有HTTP key获取，无预载key入口。
现有session时间要求非负整数i64、iat<=verified、900s身份上限、deadline equality拒绝。
research checkpoint已complete/readback；命令明确返回evidence:none_declared，
不是artifact-verified认证。主会话独立读完整报告并核对413源码未变。
parent初始判断单独保存在.tmp-b3m-id-token/parent-initial-judgment.md，
事实问题在swe2-question.md，未包含parent方案或路径。
shell608a42已exit0；导出核对SWE-2 High/swe-2-high、零工具调用、413源码未变。
比较已落13-B3M-01-DISPOSITION.md：新validator/严格时间/真实验签方向一致，
但额外audience信任有实质分歧；用户已选“显式信任（推荐）”。
quick261118-pbc PLAN已锁定公开interface/真实验签测试：可信keys+验签后wall clock，
严格claims、明确额外aud信任、封装Principal+时间输出；不接HTTP或会话签发。
task-deliver intent/prompt已注册，max_iterations20；agentbdda6574已完成逐项TDD。
worker只能写PLAN授权auth文件与.tmp-b3m-id-token/worker/；parent负责planning/
opinion/native。基线413路径；新manifest计数以worker最终证据为准。
worker报告44测试+3doctests及clippy/fmt/docs通过，final419路径/411protected未变，
完整delta1424行；报告与integrity-summary已读。主会话读完5个生产文件+2旧hunks，
已补读全部956行integration test并审计35份receipts；419当前hash与所有final gates
同源，9组真实行为RED/GREEN测试源码一致，2旧文件byte替换独立核对。
Spec b9c67d5e、Standards3f8c86f2已终结，无阻断项；主审完整通过。
GSD verify-init→progress-init已执行，Phase13仍in_progress/verification missing。
13-B3M-01-VERIFICATION.md与quick SUMMARY已写；native已exit0/evidence:verified，
checkpoint complete/空workflow+intent/419源码hash已读回。B3m01限定交付完成。
下一步研究现有JWKS元数据策略限制；先facts，再独立SWE-2，不沿用M1提案。
B3m02 facts-only quick261118-u8f已初始化，419源码基线已冻结，native research
intent/prompt已注册（复用已关闭M1的隔离native-home）；尚未选修复/接口。
范围/事实问题详quick261118-u8f CONTEXT；研究只写b3m02-jwks-metadata-research.md。
agent325fd71b已完成83行研究；parent补读所有截断内容并核对419基线不变。
研究native已complete/readback，evidence:none_declared（不能称artifact-verified）。
parent初始判断独立保存后，shell4f679c启动显式swe-2-high盲问题；
shell4f679c已exit0，SWE-2 High/swe-2-high/零tool/source419核对完成，全文已读。
初比出现key_ops实质分歧：parent偏向仅verify，SWE-2接受verify+encrypt/unknown。
另有多处事实错误必须纠正：现有重复kid全丢非first-wins；unknown成员≠操作值；
allowlist不等于每key单alg；null≠缺席；RSA字节数≠bit强度。详quick CONTEXT。
下一步完成disposition再按用户规则询问key_ops裁决；尚无M2最终接口/计划/实现。
13-B3M-02-DISPOSITION.md已记录用户选择“仅verify”；不再重复询问。
现进入interface/test scope收敛，完整alg绑定范围仍需明确；无M2代码。
quick261118-u8f PLAN已锁：共享纯SigningKeySet、显式可信算法策略、唯一兼容
缺省绑定及材料别名冲突拒绝；cache构造器/4调用点迁移，生命周期保持。
主会话接口澄清完成，TDD已调用；下一步限定worker执行，不重复问已裁决策略。
agent0338de34已执行locked PLAN；native task-deliver intent/prompt已注册，
max_iterations20。parent只持计划/审查/验收；下一步等worker终态或clarification。
worker已终态：65普通tests+3doctests/质量门禁通过，423路径同源；parent已读报告/
integrity并核对live423和1303行限定delta。完整源码/测试/receipts主审仍待做。
Spec9c308a7a、Standardse0a075e9只读评审执行中；native尚未complete。
parent已读全部260行新production/719行tests/所有旧hunks，暂无阻断项。
Standardse0a075e9已终态无hard breaches；Spec9c308a7a待终态。
下一步raw receipt/integrity主审、GSD verify/progress、限定native；详quick CONTEXT。
详细续作点在quick261118-pbc CONTEXT；不要重复已裁决问题或研究。
不要重做已验收B3l01；原生research意图在.tmp-b3m-id-token/native-home中。
已在GSD docs-update限定范围更正CONTRACT/PLAN两处陈旧“基础模块未实现”
状态描述，指向现有verification；未改规范或放宽门禁，未跑全仓文档生成。
SWE-2调用recipe在swe2-invocation.json：Devin CLI --model swe-2-high
--permission-mode auto --prompt-file <facts-only> --export <new-file> -p。
保留正常workspace trust；输入不带主方案，export回读model/tool_calls，不能用
普通run_subagent默认模型冒称SWE-2。无实质分歧不再询问常规seam确认。

### B3k01 执行准备

B3k01已开始：405路径与上轮验收一致，PWF解析本phase成功，quick261118-l9r已初始化。
已核对B3i01配置模式及raw32实现。提案采用独立browser_request_proof引用DTO、
auth显式装配对象，私有共用raw32读取逻辑，保留原snapshot public行为。
用户已确认配置装配方案、公开测试seam及单个TDD实现子agent；契约见quick PLAN。
进入执行；原生task-deliver使用本切片独立native-home，不复用旧验收结果。

### B3j04 收尾

B3j04已开始：现有Origin/CSRF接口已核对；确认契约在quick261118-kdd。
403路径基线匹配上轮验收，PWF显式解析本phase成功。
用户已确认新公开函数/错误诊断seam；单个实现子agent已完成。
7新+37相关非HTTP测试、clippy/fmt/严格文档通过；主会话完整差异与原始证据已核对。
402原路径不变；现有lib仅导出增量可精确重建，当前405路径基线。
原生leaf返回0/evidence:verified，complete及隔离workflow/intent清空均已读回。
验收事实归13-B3J-04-VERIFICATION.md；不扩为HTTP/登录或Phase13验收。
实现方案复用两个现有原语，不新增密钥所有者、请求解析器或HTTP接入。
下一独立候选：可信Origin与专用CSRF密钥的配置装配契约；先定TOML引用、
加载失败及诊断语义，不自动生成密钥、修改信任根或接启动/HTTP路由。

### B3j03 收尾与诊断延期

用户决定不再让Windows门禁阻塞所有开发，主动网络诊断暂停；B3i02仍失败，不启用完整登录。
WSL获准空闲停止后仍失败，未执行启动分支；TUN/VPN开启已获用户确认，但未做开关因果对照。
Origin开发前401路径无变化；原HTTP门禁仅完成--no-run编译，不算通过。
下一切片B3j03：纯Origin策略，GSD quick261118-eqx已初始化。
用户已确认严格策略、公开new/verify/诊断seam及单个子agent TDD实现。
锁定契约与任务：quick/261118-eqx*/261118-eqx-PLAN.md。
单个实现子agent已完成；主会话已读完整差异及原始RED/最终日志。
7新+30相关非HTTP测试、clippy/fmt/严格文档、完整性均通过。
原生leaf门禁返回evidence:verified，complete状态与清空的隔离intent/workflow已读回。
验收真相源：13-B3J-03-VERIFICATION.md；不扩大为HTTP/登录/Phase13验收。
下一独立候选：Origin与CSRF proof校验组合契约（含重复proof字段），尚未锁定seam/实现。
PWF首次显式选择因PWF_PLAN_ROOT覆盖-PlanRoot而返回空；已纠正该次命令环境，
成功解析本phase，未回退到其他计划。资料与新401基线在.tmp-b3j-origin/。
原生工具预检先误用了npm安装路径，并把独立可执行文件当文本读取；
已确认harnessed5.0.12为独立EXE，限定读取内嵌host选择逻辑，使用
HARNESSED_PLATFORM=codex与隔离CODEX_HOME；未读取全局凭据或更改配置。
GSD progress仍判Phase13 incomplete；next字段含历史8/10，不自动跨phase推进。
quick registry appender会固定填入当前HEAD，而本切片未提交；为避免误归因未追加行，
由本切片SUMMARY及STATE当前指针记录完成，未更改GSD工具或造提交。

### 先前诊断进度

最新根因进度：原HTTP隔离副本A-B-A已验证：127.0.0.1两轮均3过2失败10054，
仅换127.0.0.2连续三轮5/5通过；副本已恢复，主401源码无变化。
WSL配置mirrored、当前运行发行版0，是具体候选而非已证实原因。
空闲WSL停止/启动/停止对照脚本已完成语法与只读预演，尚未执行启停。
需要操作人批准生命周期变更；不改配置，不绕过IPv6拒绝，不将换地址当修复。

最新：用户重新要求查明Windows根因，B3i02诊断已恢复。当前401源码原门禁仍3过2失败10054。
新地址对照有区分力：127.0.0.1同进程11/20失败、跨进程10/20失败；127.0.0.2为20/20通过。
IPv6连接10013不可比较，不绕过拒绝。下一步隔离原HTTP用例做地址A/B，不能把换地址当修复。
详情.planning/debug/b3i02-windows-http.md，原始证据.tmp-b3i-root/；B3j02验收保持。

B3j02纯CSRF功能切片及native leaf checkpoint已验收；证据13-B3J-02-VERIFICATION.md。
最终12项新增+46项非HTTP回归、4项负向文档测试、clippy/fmt/严格docs均通过，
最终源码哈希匹配；native返回0/evidence verified，canonical complete及intent清空已读回。
不声称独立评审或完整Verify通过。B3i02仍失败/延期，Windows诊断暂停，测试未改。
下一独立边界：先确认Origin校验策略的公共测试seam，仍不接HTTP/login。

### B3j02 执行历史

用户明确暂停Windows门禁诊断并确认下一独立切片：CSRF纯派生/验证原语。
GSD quick已初始化、PWF已显式选择本phase；新计划见quick/261117-pia记录。
不将跳过记为通过，不动原测试，不继续WFP/抓包或提权，不接HTTP/login。
现从公开derive/verify seam开始TDD，初始399路径基线已保存在.tmp-b3j-csrf/。
派生已取得编译RED、实际断言RED→GREEN，同一测试哈希；尚未做验证接口。
sha2默认OID特性曾离线带入额外缓存依赖，已禁用无关default features；
接下来复验最小特性并继续单项验证TDD，不把编译失败混作行为失败。
最小特性复验通过且临时OID包已被Cargo移除；有效验证、诊断格式均行为RED→GREEN。
key/token Debug为编译RED→GREEN，核心4项全部通过。开始继承GREEN安全矩阵，
不伪造逐项RED；现有Windows诊断及门禁持续暂停，不用于本切片验收。
最终首轮：CSRF12项+相关非HTTP46项、4项compile-fail文档测试均通过。
主审已读完整148行实现，提取共享MAC绑定helper，未见阻断问题；396保护路径不变，
Cargo.lock移除本次新增依赖引用/zeroize边后可逐字重构原始哈希，无依赖版本漂移。
证据.tmp-b3j-csrf/source-review.json。Clippy首轮因RustCrypto文档缺反引号、
新as_chunks lint两项失败，已按编译器建议最小修正，需复跑质量门禁。
尚未native complete/最终验收；fmt因前置clippy失败尚未执行。后续仍需新源码哈希
匹配的最终回归、clippy/fmt/严格docs/diff，然后限定native门禁与证据文档。
Clippy修正版、58项运行测试、4项文档测试已通过；fmt发现本次pub mod插入顺序
需要crypto先于csrf。只移动本次两行，继续最终复验，不改任何既有其他代码。

### B3i02 暂停前摘要

已完成两次有界抓包及清理；v5逐例关联后发现通用DROP在正常连接出现，
三次零字节10054却无对应包事件。原Windows套件复验仍3通过/2失败，399冻结
文件一致。未修复/验收；下一步需另行批准新抓点的普通权限只读能力预检，
不开始捕获、不提权、不查provider/防火墙状态。详13-B3I-02-CAPTURE-ANALYSIS.md。

### 本轮历史（按时间）

最新补充：用户批准仅静态能力预检；已普通权限读取固定系统模块元数据，
确认NetEventPacketCapture1.0.0.0及WFP的IP/TCP端口/层参数，无本地help XML。
未import/执行WFP命令/查现有provider或防火墙/驱动状态/提权/抓包。
IP+port组合过滤语义仍未证实；下一步仅公共文档核对，不延伸元数据许可。

用户重新启动B3i02/Windows HTTP诊断；主会话通过gsd-debug/init.debug进入，
新会话.planning/debug/b3i02-windows-http.md，新证据.tmp-b3i-resume/。
先原样复跑原门禁，不重复无区分力探针，不改断言/连接语义/系统设置。
实测原套件串行3通过/2失败101，单独重启用例1失败101，仍10054。
399源码哈希不变。下一边界需要限定loopback合成流量抓包许可，当前等待，
不执行提权/安全组件检查或设置修改。Native已记录2项套件失败，未complete。
用户随后许可普通权限限定抓包/官方说明查询；PktMon只读status直接5/拒绝访问，
已停，未加filter/start/stop/提权。现等待新的管理员手工执行或限定提权裁决。
随后用户明确允许一次UAC；专用脚本语法/helper验证后唯一启动请求返回1223，
管理员进程未启动，零filter/抓包/执行策略修改，无待处理后台请求或自动重试。
当前等待操作人选择手工执行/新一次明确许可/暂停；未获得传输层新证据。
用户再次明确允许同脚本一次UAC，admin已启动但我的Unescape正则预检错误导致
filter/抓包前退出1。旧脚本/日志保留，修正版v2独立目录；普通权限13guard夹具
通过，合成helper3例中2例10054，仍非原HTTP验收/同因证明。等待v2新许可，
不自动再次提权；来源和辅助验证失败记录见debug会话。
用户另批准一次v2；admin正常启动，但本机空闲文案“数据包监视器没有运行。”
未命中白名单，按约定停在filter/抓包前。已仅为实测文案补锚定分支，
v3普通权限14夹具RED1/GREEN0，独立新输出目录，等待新授权，不自动UAC。
用户批准v3一次，admin已完成；空闲状态通过，filter list0但无法证明为空，
按约定停在任何filter/抓包变更之前。现在需要操作者只读确认过滤器非空，
或只给空列表提示原文；不再盲改脚本/反复UAC。四次授权请求均结束，无数据包
证据、原Windows门禁未修复；已有filter不动，不贴条目/IP/路径。
操作者随后只提供空表原文“数据包筛选器: 无”；v4精确匹配该结构，
18安全夹具RED1/GREEN0，同一次admin执行内只转换自己已停止的合成trace为文本，
独立输出不覆盖旧证据。等待v4明确许可，无自动UAC/抓包。
用户批准v4一次；取证实际完成0，捕获约2秒、停止/本地转换/自建filter移除均0。
20合成连接17正常、2完整309后10054、1零字节10054。25记录全是DROP，
含endpoint-not-found/arbitration/receivedRST；无SYN/数据流且未记录逐例客户端端口，
不能把丢弃当根因或猜端口对应失败序号。当前离线分析，原门禁仍失败，
不得自动延续v4提权。权威细节.planning/debug/b3i02-windows-http.md。
v4离线25事件/20结果已规范化并留hash；核对0x010确为raw而非drop-only。
v5仅补逐例真实客户端端口/精确UTC读写关闭边界，18guard+3metadata普通验证通过，
不改IO/超时/socket选项/flags，不新增provider。等待一次新的明确执行选择。

H4 bounded purge 功能、两路默认 Claude 审查裁决、限定修复及 native 门禁已验收。
事实与证据唯一源：13-B3H-04-VERIFICATION.md；当前聚合指针 verification-evidence.md。
Unix 条件验证亦已接受，详 B3g-UNIX-VERIFICATION.md。B3i01 TOML 引用与
显式 keyring adapter 已功能/native 验收，详13-B3I-01-VERIFICATION.md。
B3i02 启动/Host 集成已实现但验收阻塞，唯一当前验收源：
13-B3I-02-VERIFICATION.md；诊断授权/原始证据指针：
13-B3I-02-DIAGNOSIS.md。官方资料/固定源码已读回，九轮有限诊断仍未定根因；
独立运行时对照已完成，详13-B3I-02-RUNTIME-CONTROL.md；纯Python在Windows
亦复现零字节10054，Linux有限样本未复现。获准的只读Winsock catalog检查已完成，
名称未给出可操作根因。用户选择分轨推进，保留B3i02/Windows阻塞；
独立B3j01纯凭据载体选择已源码/功能主审通过，18新+32非网络回归通过；
事实唯一源13-B3J-01-VERIFICATION.md。限定native功能门禁已0/evidenceverified，
canonical checkpoint及current-workflow complete均读回；不接路由。
B3i启动源码和原HTTP断言保持不变；B3j仅限定auth新模块/导出/测试。
未启用调度/cookie/login，
整体Phase13/UAT仍未完成，B3i02仍无验收；B3j限定native不代表整体通过。
历史/T3/M2 退出码及原生 simplifier 缺口保留，不重复已通过 broad suites。

## 历史执行快照（旧“当前”措辞不是现在状态）

B3d-AEAD 与 B3e encode-only 均已审查通过；证据分别见
`B3d-AEAD-VERIFICATION.md`（72 项）及 `B3e-ENCODER-VERIFICATION.md`（新 target 8 项）。
当前：B3f typed seal/restore 已由主会话验收，17项新 target 与严格文档
门禁通过。证据见 `B3f-SNAPSHOT-VERIFICATION.md`、`13-B3F-REVIEW.md`。
部署 raw32 单文件入口 B3g 亦已由主会话接受：7项新 target、严格文档
门禁通过（Unix cfg 分支未编译/执行）。存储依赖入口已核实，Interface
未冻结。原生 Ralph 隔离宿主探针已获授权并由主会话真实验证通过，
见 NATIVE-RALPH-PROBE-VERIFICATION.md；已完成进程退出，无后台实施任务。
之后已取得并审阅独立gpt-6-1-sol存储咨询，见
13-B3H-STORE-DISPOSITION.md；只依赖已验证事实、0工具使用。当前待
retention已由用户裁决为“立即失效并清理”，ADR0034落盘；plan-eng-review
与具体Interface冻结尚未完成，不再等待用户回答。候选Spec/DDL已由主会话
写入；原生工程review已完成并完整裁决，见13-B3H-ENG-DISPOSITION.md。
精确稿gpt-6-1-sol challenge已exit0/0tools/模型核实；lead全文读完并采纳
非阻塞精度修正，Interface冻结。当前执行13-B3H-01-PLAN.md创建证据TDD；
无cookie/login启用。用户纠正review路由：只用显式gpt-6-1-sol子agent，
不再调用Claude。旧Native/Ralph进程均已exit，旧Keycloak勿动。
当前恢复指针：H1 r2全diff/raw证据已审，生产与双库修正就绪；
lead改4处测试Debug断言避免失败时回显，r3复测已绿。指定模型code peer
已exit0/0tools/实际GPT-6.1 Sol Low Thinking，无substantive finding，lead
全文读完并逐项裁决，见13-B3H-01-REVIEW.md。CREATE-only功能基础可继续使用，
原严格TDD历史与原生Ralph/typedGSD流程gap未抹掉。尚未下放H2，只有sketch；
下一步主会话完成H2计划（counter MAX错误/并发oracle等）再下放，不重跑旧咨询。
H2具体计划已定：13-B3H-02-PLAN.md，MAX必要advance为Conflict，无advance则no-op；
clock重复采样拒绝回退；SQLite held-pool与PG服务端wait-event做可区分的排队/
RR冲突oracle。fresh-process只cookie stdin，不进env/argv/file/log。
H2首版已返回，lead完整source/raw读完，CHANGES REQUESTED见13-B3H-02-REVIEW.md：
未发现已证实fail-open生产路径，但process secret containers、PG corrupt coverage、
mutation终检与guard零行证据、默认feature warnings等须一次性批量修正。33 SQLite、
3 PG suites与内部2 conformance确有raw绿；不等于完整验收。新touch又提前随T1实现，
违反明确TDD顺序，原流程gap保留不制造RED。尚无H2指定模型code peer，不下放H3。
H2 r2已全量复核。发现exhaustion报告称已改但源码仍sleep，主会话做三个trivial
test修正并亲自留r3验证（异常报告/源码不一致需直接证据）：held blocker至有界
PUBLIC返回、corrupt实际可变marker检查、child timeout后reap；restore含PG ignored
过滤目标与fmt通过。r2 SQLite39、PG3函数（restore32含8corrupt）/default+feature
clippy raw已读。下一步只做H2精确代码peer，不重跑H1咨询；仍不宣称严格流程验收。
H2 peer执行中，input hash见.tmp-b3h-restore-peer/INPUT.sha256，exact-byte
原生redaction扫描全0。并行核对parent契约时，lead确认自己H2计划item8误写了
typed InvalidEvidence/ContextMismatch映射，生产照此实现，与冻结Spec不符。
计划已纠正；当前peer frozen输入含正确parent与旧代码，不中途改源码。后续精确
公共双库回归设计已写13-B3H-02-REVIEW.md；先亲读peer再合并修正，不推进H3。
H2 r4与test-only cleanup现已全量主审：两个typed拒绝双库独立RED→GREEN，
最小mapper修正关闭peer P2。public SQLite43/PG ignored5及default/feature
clippy/lib/docs原始记录已读；最后cookie borrow/注释修正2目标/fmt/diffcheck已读。
功能源码review passed，NOT full workflow/UAT。选择13-B3H-03-PLAN.md仅T1：
正常revoke_digest，先RED再最小GREEN，后续idempotence/MAX/cookie/并发不提前写。
H3 T1普通撤销双库真实behavior RED→GREEN (各1)，完整源码/SQL/raw主审完成，
3处doc修正已读，无正常路径source finding；whole revoke仍WIP。当前强制native
task-deliver host/model授权阻塞，未执行模型、未COMPLETE、未下放T2。
详13-B3H-03-REVIEW.md，不以重复测试或指定peer代替原生交付。
用户已选Codex/MiniMax仅native交付，安全peer仍GPT6.1；自身进程链已证Warp。
最新结论：本机v5.0.12已内置completion-gate，无需upstream Ralph插件；
原生checkpoint complete/fail包住现有focused执行单元。T1现已真实gate exit0、
evidence verified、ship_ready false，主会话已读receipt和ledger。SDK SpawnRefused
仍是失败，不计通过。T2a/b已选，后续T3+未下放。细节唯一源13-B3H-03-REVIEW.md。
T2a/b现已功能主审+native evidence verified；接T3 MAX（见PLAN refinement）。
native ship_ready/ship_commits仅框架推导，不是Phase13完成/PR/发布证据。
T3 MAX/u64功能源码与限定native claim通过；严格次序缺口OPEN（见REVIEW）。
接T4既有guard覆盖，无新业务行为；T5+未下放，不能从native COMPLETE推导全流程通过。
T4覆盖主审+native readback通过（SQLite18/PG16夹具）；接T5R parser纯重构。
先固定窄baseline再移动，不在新接口RED/GREEN中夹带重构；T5a+尚未下放。
T5R source+distinct baseline/after2+2+native真实readback均验收；接T5a有效cookie。
T5b malformed no-op另一个独立cycle，禁止提前写其实现/测试。
T5a missing-method事实+Unavailable stub双库真实RED→GREEN+完整diff/native主审通过。
接T5b malformed no-op；unknown/replay仅在其双库独立GREEN后加覆盖，保存每次原件。
T5b完整diff/双RED/独立双GREEN/后加unknown覆盖/native真实readback通过。
主审加强trim敏感样本和正常clock控制，未覆盖历史证据；接T5c既有失败guard覆盖。
T5c完整test-only diff+SQLite3/PG4 raw+native真实readback均主审通过；无SUT变更。
下一步先精化session_handle_guard纯提取review（接口已冻结），保留touch其它guard，
再T6并发/queue/reopen；T6-SKETCH是Root调查备忘，尚非授权implementation spec。
T5d exact helper+caller replacements+pinnedSeaQuery1.0.2 proof已Root落PLAN，现selected。
先同3+3双库baseline再纯移3个谓词再after；不改touch其它guard，不伪造新RED。
T5d完整diff/raw3+3/native主审接收；Root初值0/0计划错误按冻结SPEC118更正1/1，
trait引入歧义用UFCS解决，保留原fixture/compiler失败；无新SUT行为。接T6a三序并发。
T6a三序双库+cleanup smoke全raw/498L reviewdiff与native verified EXIT0均主审；
早panic未join路径已修，取消超时是失败非成功；不泛化所有failure/productiondeadlock。
接T6b新EditStore重开已撤销/idle到期两情景，不称creator-exit/PG服务重启登录验收。
T6b完整153L/SQLite2+PG2/格式与native verified EXIT0主审接收。接final功能联合门禁，
一轮session全目标+窄事务/写路径conformance+SQL guard+双feature构建/lint/docs。
精确GPT6.1独立review仍无可信可选模型/返回metadata入口，未用default/Claude替代。
最终功能门禁全raw与131L测试lint修复已主审，14checks接受；native verified EXIT0
实读。未重跑成功宽套件。独立GPT6.1 reviewer固定选模/实际metadata入口为当前阻塞；
主审不冒充独立审查。GSDverify-work13 init识别phase/UAT均未完成，无SUMMARY/UAT，
不创建虚假用户验收，SDK/typed-GSD与历史严格顺序缺口照留。后置simplify待review后。
Owner新决定“调用codex做独立审查”：固定GPT6.1启动前提被明确替代，非该模型已验证。
已更新Root审查brief，fresh Codex readonly/禁MCP/不跑旧测试，保留CLI与backend来源区分。
Codex两路已实际返回exit0/turn.completed，Root已读两receipt/report，源代码未修改。
Owner随后改为Claude Code两路，因Windows Codex沙箱二次确认；Codex仅辅助不改称Claude。
Root新author+materialize两Claude prompt（不含Codex发现），派发两fresh readonly consult
session，工具仅Read/Glob/Grep、strict空MCP、dontAsk/permission-prompts none（拒而非绕过）、
禁slash/写入/执行/子agent、无session落盘。等待Claude独立结果，不提前关H3。
Claude两lane attempt1+原配置有限retry attempt2均API503 No available accounts；
Root亲读全部receipt/report：工具/MCP策略验证但0 source reads，无审查结论。停止第三次
重试/改model/fallback，不宣称整体gateway故障，可能是当前requested model路由。
gstack默认请求claude-fable-5-1如实记录；需路由恢复或owner明确可用model，不要令牌。
Codex辅助发现已Root裁决于13-B3H-03-REVIEW.md；无源码/CI修改，无native review complete。
Owner明确不指定model后Root去掉--model，Claude attempt3双lane exit0/实际Read/无拒绝，
Root已亲读完整报告与receipt；CLI/API标签MiniMax-M3.1-Flash/[1m]，非Claude/GPT身份验证。
M2源码与SPEC167+顺序差异确认，M1接受冗余遮蔽断言清理但不接受“header字面矛盾”。
已Root锁定M2-PLAN三条分开的public-seam RED/GREEN（absent→revoked→bad UTF8）；
旧功能14门证据归档FINAL-FUNCTIONAL-VERIFICATION，不能当新修复已绿。下一步先收尾
review交付native再新M2单元，整体H3仍未验收；CI覆盖缺口独立保留，不扩CI/共享helper。
Root已亲读review-delivery native verified COMPLETE_EXIT0/complete ledger，只收尾审查
交付不等于修复通过。M2新执行单元按已锁3RGR推进；新test文件8wrapper/3invalid类+
有效行failingclock对照，不改actor预期、不加SQL/生产hook。实现与验证委派，Root并行
核查secrecy drop契约/准备窄follow-up审查输入，不重复Rust执行。
M2全diff/raw经Root审：六个RED断言和2/3/4 GREEN scope真实，但原cmd|tee尾EXIT误采，
不回填历史。Root新direct-subprocess修复门8job实际0，定向ordering4+terminal2每库、
两clippy/fmt/diff通过；broad66/28只保留已通过harness结果，不伪称原exit可信。
M1/M2功能验收接受，Root亲读native verified PROCESS_EXIT0/complete ledger；非strictH3。
tail manual minimality无新增抽象，nativecode-simplifier查无入口，不冒充执行通过。
GSD仅verificationstatus/progress/state元数据，statusmissing/13plans0summaries/phaseinprogress，
不是fullverify-work/init/UAT。现继续核对SPEC220+与ADR0034 bounded purge契约，未下放实现。
H4主会话继续：冻结04-PLAN/既有public purge seam，native intent/start各真实process0，
新h4-purge-native-home active。before快照mod/sql_exit/testroot+新file absent清单已保存。
S0只加fail-closed Unavailable scaffold及limit0一个行为的双库测试；尚未声称purge有效。
执行使用Root fixed-job run.py direct returncode/精确summary验证，无tee误采、无model。
Root亲读T1双库真实RED: child101、Unavailable对InvalidConfiguration，随后只加limit==0
早拒绝，双库各1passed/child0/clock0。不是compiler/fixtureRED。无active test job，
native H4 ACTIVE不complete。下一步T2上限257，禁止未测试提前铺valid body/未来tests。
H4继续T2/T3/T4均真实dual101->0；empty仅selector后，T4才加入one tupleIN批删。
现core有效：limit1..256，metadata-only bounded CASE、同expiry guard、一次DELETE、
non-null exact handles拒损坏、count上界、uncertaincommit不retry。无runtime调度/login。
bounds/corrupt为既有protocol green-on-add；一次bounds测试错误假设Inspect结果排序，
已仅修test按预定row membership比对，原失败保留。另发现真实CASEalias排序bug，
双库相反RED101后限定原table digest排序，GREEN0，Root亲审原始记录。
owned faultcases两库/PG boundedretry coverage实际0。真实PG stale-selection lock-observer
case已写，待执行；native仍active。严格历史/M2/simplifier缺口不回填。
真实stale PG first-run0，Root读全部fault/retry/stale摘要和exit。最终broad74/38 actual0，
defaultclippy0；PGclippy初101四个test-only style lints已保留，最小修复后仅两受影响PGtests
各1passed/0，PGclippy retry0、fmt0、diff0、SQLguard1passed0。没有重跑broad。
源代码现冻结，build_delta.py生成13files完整H4.delta/H4.sources hash待主审；未宣称读过未读diff。
没有model/外网调用、没有commit/push、没有其它actor/runtime进程待回收。native H4仍ACTIVE。
Stage2探测却发生网关令牌误写并进入工具输出/模型上下文的事故，已即时向用户披露。
当前临时证据精确值扫描未命中，但不抹掉历史披露；等待owner轮换/响应，native未启动，
T2未下放。事故唯一事实源13-B3H-CREDENTIAL-INCIDENT.md，无值/前缀/hash/长度。
Ralph探针默认MiniMax不冒充该指定模型意见；不追认旧切片原生流程。
仍不启用 cookie 登录。
持久化、登录与一致授权仍未实现。下文待审查描述均为历史记录。

**Current pointer**: A5 adjudicated partially by lead — rulings persisted in
`13-REVIEW-DISPOSITION.md` (NOT blanket APPROVE; Phase 13 not complete). Both raw
reviews immutable (`13-ARCHITECTURE-REVIEW.md`, `13-IDENTITY-SECOND-OPINION-*.txt`).
**PRODUCT DECISION RESOLVED 2026-11-11** (user reversed earlier memory-only
preference): persistent sessions in existing EditStore (SQLite + PG); normal
restart keeps unexpired logins; revoked/expired never resurrect. Contract §6.3/§6.6
surgically aligned; scenarios S-21..S-26 added (pending, red-green during impl).
Still gated: §6.6 crypto/storage/login + coherent-read consistency (exception itself ACCEPTED via ADR 0033); disposition's other
engineering corrections pending in contract v3. B1 permission work is
independent of session design and needn't wait.

**MCP authorization captured 2026-11-11** (docs-only): user requires BOTH modes —
delegated URL-discovery+consent and unattended service principals (CON-07, §6.8,
S-33..S-39). Product-accepted, NOT implemented; protocol/spec research + security
review pending — no OAuth-AS or flow invented. MCP official docs + source research
captured (`13-MCP-AUTH-RESEARCH.md`, lead-frozen facts); independent second opinion
executed via devin CLI, verified `GPT-6.1 Sol Low Thinking`
(`13-MCP-AUTH-SECOND-OPINION-stdout.txt` + session.json). Lead adjudication:
`13-MCP-AUTH-DISPOSITION.md` — external self-hosted AS + local revocable
authorization preferred; candidate-AS/client capability tests still pending.
User selected Claude Code + Codex as first interactive client acceptance targets;
unattended service-principal mode remains required, with its test harness pending.
AS compatibility matrix docs/source stage complete (`13-MCP-COMPATIBILITY.md` +
lead disposition 2026-11-11); partial runtime evidence is now available
(isolated Keycloak 26.8.2 trial) — adjudicated evidence frozen in
`13-MCP-CLIENT-VERIFICATION.md`: production Authenticator 4/4 real-token checks
(valid A, wrong-audience reject, tampered sig reject, wrong issuer→UnknownIssuer);
Codex 0.167 pre-registered PKCE S256 + resource binding OAuth login exit 0 (fixture
endpoint only, NOT product MCP); Claude 2.1.311 generated auth URL but blocked by
stdin TTY requirement (no PTY on Windows) — recorded failure, no production AS
locked. Local grant/revocation + full CON-07 pending; oidc regression 31/31 green.

**B1a slice implemented 2026-11-11** (standalone `ManagementPermission` enum +
serde/JSON-schema vocabulary, no `Role` integration by design): RED→GREEN,
6/6 slice tests pass, scope_documents + schema_export green, fmt + clippy clean.
Evidence: `B1a-TEST-EVIDENCE.txt` + raw logs `B1a-GREEN.log`/`B1a-CLIPPY.log`.
B1a lead-reviewed; parent B1 in progress (registry/compiler/Role.management,
delegation envelopes, audit/idempotency columns remain). Phase 13 NOT complete;
nothing committed.
**B3a implemented + lead-reviewed 2026-11-12 (r2)**: shared pure
`check_session_time` seam per `13-B3A-TIME-POLICY.md` (ADR 0033 exception
accepted; crypto/storage/login still gated). First draft rejected for missing
behavioral TDD cycles — archived `B3a-initial-draft-*.txt`; rebuilt with real
cycles in `B3a-TDD-r2.log`. Final actual: 9 session_time + 4 invariants +
31 oidc regression = **44 green**, fmt/clippy clean — `B3a-FINAL.log`,
`B3a-VERIFICATION-r2.md`.
**B3b implemented 2026-11-12**: `session_keys` keyring per `13-B3B-KEYRING.md`
(immutable SecretBox registry; no crypto/persistence/auth). 8+9+4=21 green,
fmt/clippy clean — `B3b-{TDD,FINAL}.log`, `B3b-VERIFICATION.md`. Awaiting lead
review — not accepted.
**B3b review corrections 2026-11-12**: lead found (1) vacuous canary assert in
selection test — replaced with deterministic ASCII-canary + decimal-byte-list
omission checks on both `SnapshotKey` and `SnapshotKeyRing` Debug, plus
attacker-supplied invalid-id leak checks on error Debug/Display; (2) `use`
lines moved to file tops; (3) added case-sensitive `Key`/`key`/`KEY` test and
duplicate-id-with-different-bytes case. 9 tests green, fmt/clippy clean —
`B3b-REVIEW-r2.log`. Still NOT lead-accepted.
**B3b review round 2 corrections 2026-11-12**: (1) `key()` helper had been
silently overwriting the `byte` arg with CANARY, destroying distinct-material
coverage — restored `[byte;32]`; separate `canary_key()` used only by the
dedicated `debug_output_never_contains_secret_material` test; selection /
case-sensitive / rotation now assert literal key bytes (0x0A/0x0B, 0x01/0x02).
(2) Debug leak asserts no longer interpolate `{dbg}` into failure messages.
(3) import order std-then-secrecy. 10 tests green, fmt/clippy clean —
`B3b-REVIEW-r3.log`.
**B3b ACCEPTED by lead 2026-11-13** (r3 evidence reviewed; spec status +
B3b-VERIFICATION.md updated). Registry-only slice; no crypto enabled.

## Done

- Contract v1 drafted, fully reviewed by lead → superseded.
- Contract v2 rewritten per lead's 8 design decisions (see findings.md).
- Plan split into design-review (A) + vertical implementation slices (B1–B5).
- Verified code facts re-checked: `ir/scope.rs:32` `Vec<ActionTypeName>`;
  `ir/names.rs:63-68` ASCII-alphanumeric `well_formed`; `principal.rs:45-46`
  group-membership-never-stored; `oidc.rs` `pub(crate)` verifier w/o nonce/azp.
- Docs-only verification run (git diff --check, file-ref existence, contradiction scan)
  → VERIFICATION-13-01.txt.

## Pending

- A5: v2 design review; §6.6 exception accepted via ADR 0033 — crypto/store/login/coherent-read gates still block B3.
- B1 in progress: B1a lead-reviewed (enum + tests green); remaining B1 integration,
  B2–B5 pending, TDD red-green required.
- Phase 13 NOT complete: ROADMAP behavioral criteria still unmet until B* green.

## Session notes

- `plan-architecture` workflow: **executed via fallback 2026-11-11** — `harnessed run`
  in-process SDK spawn is broken in this env (~0.4s fail on all workflows, no
  diagnostic); the wrapped gstack `/plan-eng-review` capability ran via `claude -p`
  headless with the gate forced by user-override keyword. Model caveat: proxied
  `MiniMax-M3.1-Flash`, not workflow-pinned opus. Verdict `APPROVE_WITH_CHANGES`;
  see `13-ARCHITECTURE-REVIEW.md` for metadata + verbatim output.
- `ralph-loop` skill not present in this environment (superseded by `completion-gate`
  inside task-deliver); no invocation fabricated.
- `planning-with-files` invoked; this file set is its output.
- TDD skipped for Part A only (docs correction, no code); mandatory for B1–B5.
**B3c in progress 2026-11-13**: bounded in-memory `session_identity` capture
per `13-B3C-IDENTITY-EVIDENCE.md` (validated Rust value; no serde/crypto/
storage). Implemented: 8+9+4=21 green, fmt/clippy clean — `B3c-{TDD,FINAL}.log`,
`B3c-VERIFICATION.md`. Awaiting lead review — not accepted.
**B3c review corrections 2026-11-13**: test/doc gaps fixed per lead review
(`B3c-REVIEW-r2.log`; 9 tests green, clippy/fmt/diff clean). Awaiting lead
acceptance.

**Current pointer 2026-11-13**: B3c lead-accepted after full source/test review
and checking the actual r3 fingerprint fixture and targeted test evidence.
Acceptance: `B3c-VERIFICATION.md`. B3b keyring and B3c capture are foundations
only; encryption, durable sessions and cookie authentication remain pending.
Next crypto slice requires explicit dependency-download permission; do not
substitute bare ChaCha20 or generate fallback keys.
**B3d dep acquisition 2026-11-13**: user authorized crates.io fetch of
`chacha20poly1305 =0.11.0` (+resolution) only. Manifest/lock edit in
resolved: 6 crates added, no unrelated updates; features alloc+zeroize
verified; `cargo check --locked` green. Evidence `B3d-DEPS.{log,md}`.
Lead ACCEPTED 2026-11-13 (lead corrected DEPS.md: lock lines include
necessary edges in chacha20/auth blocks; universal-hash is trait dep, not
GHASH; no versions changed). Pending: independent GPT-6.1 Sol opinion
(13-B3D-SECOND-OPINION-PROMPT.md) before crypto design; impl still gated.
**B3d-AEAD in progress 2026-11-13**: byte-level `session_crypto` seam per
lead-adopted `13-B3D-AEAD.md` (independent review `13-B3D-SECOND-OPINION-*`
adjudicated by lead). Deps cached; `--offline --locked` only. No
DTO/storage/auth enablement.
**B3d-AEAD implemented 2026-11-13**: 9 session_crypto tests green,
fmt/clippy/diff clean — `B3d-AEAD-{TDD,FINAL}.log`,
`B3d-AEAD-VERIFICATION.md`. Awaiting lead review — not accepted.
**B3d-AEAD r2 rebuilt 2026-11-13**: strict-TDD rebuild after lead rejected
first draft (all size guards shipped before tests — process defect, not crypto
flaw). Draft archived w/ hashes; C1–C5 real behavioral reds; 9/9 green,
fmt/clippy/diff clean — `B3d-AEAD-TDD-r2.log`, `B3d-AEAD-FINAL-r2.log`,
`B3d-AEAD-VERIFICATION.md`. Awaiting lead review — not accepted.
**B3d-AEAD r3 测试修补 2026-11-13**: lead 冻结生产实现；重写期退化的三处测试修复：cross-field 伪造包完整保留 nonce+ct+tag（forged[8..]==original[7..] 布尔断言）、新增真实 key-id alias（k1→k2 同材料 AuthenticationFailed）与 issuer 替换变体（共 8 个 context 字段 case）、脱敏测试补齐 EncryptedSnapshot/SecretBox/8 错误变体的 Display+Debug 与标准 Rust Debug 十进制前缀（带空格）。证据 `B3d-AEAD-REVIEW-r3.log`。仍 awaiting lead review。
**B3e codec 待评审 2026-11-13**: B3d-AEAD 已 lead 验收冻结。下一步为 encode-only codec 独立第二意见（`13-B3E-CODEC-SECOND-OPINION-PROMPT.md`），codec 尚未设计采纳，结果交 lead 裁决。
**B3e encoder 实施中 2026-11-13**: 按 lead 采纳的 `13-B3E-ENCODER.md` 做 encode-only `session_codec::encode_identity_evidence`；两 pass Sink（count→try_reserve_exact→固定slice写）、SIED+u16BE1、u32BE length/count、tag00-06、BTree 规范序、MAX=262144 复用 session_crypto cap。逐类型 TDD，96byte Bool 字面量 fixture 先行。日志 `B3e-ENCODER-TDD.log`。
**B3e encoder 完成待审 2026-11-13**: `session_codec` 8/8 绿，fmt/clippy/diff 干净 —— `B3e-ENCODER-{TDD,FINAL}.log`、`B3e-ENCODER-VERIFICATION.md`。C1–C4 真实 RED；C5 首跑失败为手写 fixture 算术错（如实记录）。4 个错误变体公开路径不可构造，仅代码审查覆盖。awaiting lead review。
**B3e encoder r2 修正 2026-11-13**: cap 检查上移至 Count::bytes（超限即退、单一控制点，非新 RED）；非回文 list fixtures；canonical 测试补正序+重复编码比较；helper 返回 SecretBox、imports 置顶、lib.rs 模块顺序、rustdoc 断链修复。cargo doc 仅剩既存文件 session.rs/scope 的历史断链（未改无关代码）。证据 `B3e-ENCODER-REVIEW-r2.log`。awaiting lead review。
**B3e docs gate r3 2026-11-13**: lead 修正 3 处既存断链后复验全绿（doc/fmt/diff），证据 `B3e-ENCODER-DOCS-r3.log`。awaiting lead acceptance。
**B3f restore 待评审 2026-11-13**: B3e 已 lead 验收。下一步为 restore/decoder 独立第二意见（`13-B3F-RESTORE-SECOND-OPINION-PROMPT.md`），设计未裁决、未采纳，结果交 lead。
**B3f snapshot 实施中 2026-11-13**: 按 lead 采纳的 `13-B3F-SNAPSHOT.md` 实施 `session_snapshot` 深 module（typed seal/restore + 私有严格 parser + SessionRestoreState + 5 错误变体）；SnapshotContext 仅加两个 pub(crate) helper；逐行为 TDD，独立 96B fixture 经 raw seal_snapshot 包装。日志 `B3f-SNAPSHOT-TDD.log`；已存 session_crypto 只读 before 副本+sha。

## B3f typed snapshot seal/restore — 实现完成，待 lead review

- 新深模块 `session_snapshot`（facade + 私有 `cursor`/`parse`/`value` helper）：公开
  `seal_identity_snapshot` / `restore_identity_snapshot` / `SessionRestoreState`（三可变行字段、恒定脱敏 Debug）/
  `IdentitySnapshotError` 五静态变体。raw parser 全私有；borrowed 验证先行、materialize 在后。
- `SnapshotContext` 仅加 `pub(crate) identity_matches` + `session_lifetime`；冻结 AEAD 逻辑 diff 确认零改动
  （对比存档 `B3f-before-session_crypto.rs.txt`）。
- 严格 TDD：C1 唯一 missing-module compile RED → 96B 独立 literal fixture；C2 typed seal 真 RED；C3 值类型真 RED
  （fixture 转义/长度错误如实记录）；C4 malformed DTO 真 RED（fixture offset 修正如实记录）；C5 排序/重复真 RED；
  C6 field/count/logical caps 真 RED；C7 context/identity/keyring/temporal/redaction 为首跑绿 coverage（诚实记录）。
- 最终 gate（`B3f-SNAPSHOT-FINAL.log`，完整输出）：9/9 绿；fmt/clippy(-D warnings)/rustdoc(-D warnings)/diff-check 全 0。
  首轮 gate 的 fmt diff、unused import、`ok_or_else`/`as u32` clippy 错误与 doc 断链修复过程全部保留在日志中。
- 证据：`B3f-SNAPSHOT-TDD.log`、`B3f-SNAPSHOT-FINAL.log`；状态 awaiting lead review，未验收、未声称 COMPLETE。

## B3f r2 修正（lead 审查后）—— 仍 awaiting lead review

- 检查顺序修正：`Reader::bounded_text(min,max)` 在读取声明长度后、take/UTF-8 前检查；`read_value`
  的 StrList/IntList count 1..=1024 在任何遍历/乘法/take 前检查；下游重复检查移除，单一权威控制点。
  plaintext byte cap 从 facade 移入 `walk` 入口。`span_from` 改 checked `get` 返回 `PResult`。
- validate/materialize 合并为单私有 `walk(data, on_group, on_attr)` + 两个 closure adapter
  （validation no-op / owned builder）；`From<Bad>` → InvalidEvidence 仅在 walk 内，materialize
  阶段意外格式失败与 capture 晚拒绝均映射 ResourceUnavailable，不用 InvalidEvidence 兜底。
- `authn/principal.rs` 过时注释修正（codec/typed seam 已存在，storage/login 未接线），仅注释。
- 新增验收测试 8 个（17/17 绿）：逐字节截断、u32::MAX 声明长度、各 field/count exact maxima、
  attr name empty + IntList1025 完整 body、冻结 DTO 262143/262144 + 64B keyID envelope 262254、
  typed seal 三种 mismatch、7 个 AAD 字段逐一 EnvelopeRejected、typed stale 证据不续期
  （issued1000/verified1010/token5000，row last1020/idle2500/abs3000，now1899 成功/now1900 拒）、
  三个可变行字段约束、revoked 在空 ring+垃圾 envelope 下优先 SessionRejected、literal 向量
  补 id/group/attr/fingerprint 断言、State Debug revoked canary。
- 勘误：C4 首失败实为 fixture offset 改坏时间字段，非产品行为 RED；C6 首失败为空 issuer 引发
  ContextMismatch，并非每个 cap 各自 RED；`B3f-before-session_crypto.rs.txt` 尾部 sha 行为存档
  格式，diff 中该删除非生产逻辑更改。原始日志保留不改。
- Gate：`B3f-SNAPSHOT-REVIEW-r2.log` 完整输出，TEST/FMT/CLIPPY/DOC/DIFF 全 0（含首轮失败与修复记录）。

## B3f r3 卫生修正 —— 仍 awaiting lead review

- `logical_bytes` 改 `PResult<usize>`：u32→usize 用 `try_from`，4/8 乘法 `checked_mul`，
  StrList prefix 扣减 `checked_sub`（1024 界内 overflow 不可达，纯算术规范，无 RED）。
- VERIFICATION 更正：ResourceUnavailable 已有公开覆盖（无 active key 的 typed seal）；未测为实际
  allocation/entropy 失败与 late-capture 漂移；max-declared 非动态性能证明，早 bound 来自代码审查。
- 旧 temporal 测试注释更正（idle 先到期为补充案例，独立 typed age 见新 test）；stale 测试补 verified==1010 断言。
- Gate：`B3f-SNAPSHOT-REVIEW-r3.log`。

## B3g 部署密钥 raw32 只读文件入口 —— TDD 开始

- spec `13-B3G-KEY-FILE.md`：`session_key_file::load_snapshot_key_file(id, &Path) -> Result<SnapshotKey, SnapshotKeyFileError>`；
  静态 Unavailable/NotRegular/InvalidLength；跟随运维 symlink regular；SecretBox 全程、最多读33B；无生成/trim/serde。
- TDD 日志 `B3g-KEY-FILE-TDD.log`；最终 `B3g-KEY-FILE-FINAL.log`；VERIFICATION awaiting lead review。

## B3g r2 卫生修正 —— 仍 awaiting lead review

- imports 顶置（源码别名 `use self::SnapshotKeyFileError as E;`、测试全部 use 移顶）；canary 单绑定；
  cfg(unix) `std::fs::write` 第二参数改数组（Linux clippy needless_borrows 预防，该分支 Windows 仍未执行）。
- module doc 补残留说明：loader 不识别恰好32字节 ASCII-looking 内容是 hex/base64 文本还是 raw，
  不做编码识别或熵检测；hex64 仅因长度不符拒绝。
- Gate：`B3g-KEY-FILE-REVIEW-r2.log`，7/7 绿，全门禁 0。
