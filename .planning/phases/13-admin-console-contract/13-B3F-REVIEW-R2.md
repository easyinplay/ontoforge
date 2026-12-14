# B3f 完整主会话审查与修正指令

状态：未验收。主会话已阅读全部 facade/cursor/value/parse、全部725行测试、
crypto before diff、TDD关键失败与最终 gate。不得重建整个模块，不改wire/
公开seam，不制造历史RED。下列是本轮完整合并反馈。

## 生产实现

1. 声明长度和 count 限制仍然偏晚：
   Reader.text 先取全部 slice/扫描UTF-8，validate 才比较 field max；
   read_value StringList 先按未校验 count 走完整 span，check_value 才检查1024。
   虽受外层256KiB约束且未先分配集合，仍不满足设计“先限制声明值再比例工作”。
   必须把 text 的 min/max 放在读取 length 后、take/UTF8 前；把两种 list
   count 的 1..1024 检查放在任何遍历/乘法/take 前。移除后面的重复相同
   field/count checks，保留一处权威控制点。
2. 实际 validate/materialize 各有独立 group/attr 遍历，并没有文档所称的
   shared field walker。按已采纳设计最小重构为一个 private walk：
   `walk(data, on_group, on_attr) -> Result<Meta, IdentitySnapshotError>`；
   两个 closure adapter 为 validation no-op 与最终 owned builder。
   可为 private Bad 实现 From<Bad>，在 walk 内用 ? 把格式错误转换
   InvalidEvidence；保留 header/tail/value reader 共享 helper，不设计通用
   框架或多态树。walk 保留所有格式/预算/排序校验。
   validate 用两个 Ok(()) closure；materialize 在先前所有验证/context/time
   已通过后调用同一 walk，closure fallible 地复制 group/attr 到最终容器。
   materialize 的意外格式失败仍 ResourceUnavailable。capture 晚拒绝也
   必须 ResourceUnavailable，不准 InvalidEvidence 兜底。
3. plaintext byte cap 从 facade 移入 private validate/walk 入口，去掉
   facade重复guard；原字节AEAD的加密前/解密前边界保持不变。
4. Reader.span_from 也用 get(mark..at).ok_or(Bad)，返回 PResult；
   调用处 ?，避免“全部checked”文档和直接索引契约不符。
5. 修正 authn/principal.rs 注释仍说 encrypted DTO not yet implemented：
   codec/typed封装恢复已存在，storage/login仍未启用。只改注释。
   source doc链接应单行有效；不要改既有auth/时间/keyring/encoder逻辑。

这些是检查位置/共享布局修正；现有正确公开结果不变，诚实记为重构及覆盖，
不删除guard制造RED。本次只需新snapshot target验证，不重跑冻结72+8项。

## 完成缺失的明确验收案例

测试可拆私有 fixture helper 防单文件继续膨胀，但公共测试仅用既定 typed
seam。raw byte seal 只用于包装独立DTO输入，不使用生产encoder构造坏包。
已有独立96byte与手写tag payload正确，保留它们，不重写全部测试。

- truncation 当前只测7个选定边界，不是设计“每字节边界”。改为
  `for cut in 0..good.len()`，每个合法AEAD包裹的前缀均 InvalidEvidence。
- 明文 header huge length 目前仅7fffffff；追加 ffffffff declared text/
  group/attr/string-list/int-list count，不能有 proportional reserve/work。
  不声称在64bit机器上已触发不可达usize溢出分支。
- 当前只有 max+1 reject（和逻辑exact），缺少各字段/count max 成功：
  issuer4096、subject4096分别配正确新expected PrincipalId；group4096、
  group count1024、attr count128、attr name256、scalar string4096、
  StringList1024、IntList1024均需正确匹配context下恢复成功。
  输入不能超逻辑预算或其他上限；名字/组严格升序且distinct。
  追加 attr name empty、IntList1025完整实际body拒绝；已有257名字/
  StringList1025完整body保留。first pass InvalidEvidence，不接受晚capture
  ResourceUnavailable掩盖遗漏。
- Exact DTO size：复用主会话冻结输入（不用重算/生产encoder）：
  无group、issuer/sub=iss/sub，64attrs a000..a063，各StringList；
  前63列表1024空串、末列表794空串，第一个首元素改为3/4字节ASCII，
  DTO=262140+padding=262143/262144，均成功、保留实际元素。
  选64byte keyID时后者envelope恰好262254可恢复；原有outer max+1拒绝保留。
  parser cap+1被byte seam挡住，记录不可公共动态触发，不造假测试。
- typed seal 的 issuer、subject、fingerprint mismatch 分别覆盖。
  当前仅subject，不能借restore端三项替代writer三项。
- AAD各独立expected字段换值：epoch、digest、PID、generation、created、
  absolute、policy fingerprint。固定原packet不能重seal；预期
  EnvelopeRejected，防typedmodule将parsed信息重建expected。现有B3d
  独立证据不能冒充本新module已测；此处正常首跑GREEN如实coverage。
- stale证据当前测试只raw seal，且now1900被idle1800先拒，不能证明
  typed reseal不续期。明确构造checked Evidence：times1000/1010/5000、
  created/last1020、idle2500、abs3000、capture now1030；typed seal两次
  仍保留这些原时间（raw open核对或restore成功结果），恢复now1899成功，
  now1900拒绝。这里没有token/idle/abs先到期，确实触达issued+900。
- mutable row约束：last_activity1019<ctx.created1020、idle3001>ctx.abs3000、
  now1019<last1020分别SessionRejected。不要只增加“所有deadline都已过”
  的案例；那些不能证明正确的字段重建。
- revoked Some(-5)/future值在空keyring+垃圾envelope时仍SessionRejected，
  明确验证priority，不只合法packet下拒绝。
- 独立合法向量：Booltrue明确检查属性a值true、group g、canonical ID、
  fingerprint32P，而不仅检查issuer/subject和group数量。现有Null条目
  iter存在断言、非回文list、signed MIN/MAX手写payload正确，保留。
- State Debug 让 revoked_at 也带独特Some时间canary并断言不泄露；
  当前None不会抓住“只泄露撤销字段”的回归。所有error仍静态，无动态值。
- imports 必须全在文件顶部，当前3处fn内 use 违反全局开发规则，移出。

## 证据诚实性

原始 TDD：
- C4 的失败是错误offset把时间改坏，修正fixture后成功，不是产品行为RED。
  report曾把它写成“malformed DTO 真 RED”，必须勘误；保留raw日志不改。
- C6 首个失败是empty issuer引发ContextMismatch，未独立证明每个upper
  cap曾RED；这些测试先加入后实现，记录测试组的实际失败点，不能说所有
  resource guards各自RED。C7 context/time大部分首跑green，明确coverage，
  不为满足流程重建生产模块或伪造过去失败。
- before-session_crypto.rs.txt 尾部附加了sha行，diff中那个删除不是生产
  逻辑更改，清楚说明这是存档格式；保留原文件及raw diff，不偷偷改档案。
- 新增内容有真新拒绝behavior才按TDD测试在先；自然已有GREEN如实记录。
  位置修正/共享walker重构/覆盖补全不是新RED流程。

## 最终 Gate

`cargo test --offline --locked -p ontoforge-auth --test session_snapshot`
同target clippy -D warnings；fmt；RUSTDOCFLAGS=-D warnings cargo doc
--offline --locked -p ontoforge-auth --no-deps；git diff --check。
完整commands/stdout/stderr/exits及最终hash进B3f-SNAPSHOT-REVIEW-r2.log；
文档仍awaitingleadreview，不能自行接受、COMPLETE或进入存储。
Runtime：不需要server，旧服务不碰，无网络/依赖/commit/push。
