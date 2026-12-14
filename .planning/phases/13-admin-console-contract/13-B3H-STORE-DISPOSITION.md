# B3h 存储设计审查裁决

状态：第二意见已阅读并核实；用户已裁决retention，见ADR0034。
存储 Interface 尚未冻结，未下放代码。

## 证据

主会话作者化需求/事实输入：
13-B3H-STORE-SECOND-OPINION-PROMPT.md。
独立意见原文及运行证据分别是同prefix的stdout.txt、RUN.log。
export的agent.model_name为GPT-6.1 Sol Low Thinking，0 tool calls。
未从默认MiniMax的Ralph能力探针推断指定模型身份。

首次宿主拒绝非trusted临时目录（未绕过trust），之后在repo内新隔离
`.tmp-b3h-opinion/`执行。source/copy输入hash相同，模型未读文件或工具，
没有主会话候选设计进入输入。原始export留在那里，不重复运行改写意见。

## 主会话判断与比较

- 同意先做生命周期完整、不能产生授权的session evidence store，再做
  完整coherent authorization decision，最后启用cookie。缺少principal
  enabled/local membership不能用默认enabled/空组掩盖，也不能无限阻止
  isolated storage foundation的测试。
- 同意storage拥有DB+crypto组合seam，保持storage->auth，隐藏可自由
  拼接的context/state/permission碎片；不复用要求active definition的
  request_snapshot来暗中限制管理身份恢复。
- 采用独立意见建议的PG fresh RR / SQLite IMMEDIATE作为下一设计候选，
  而非扩大现有全局metadata lock。所有frame读在新事务中，业务跨表变更
  仍要同事务。PG冲突、touch失败不能复用旧frame重试。该选择还须
  plan-eng-review，不是已经实现或最终验收。
- 同意binary-safe canonical principal bytes、generation/revision分别以
  完整u64表示，checked递增，避免PG TEXT/NUL和signed narrowing。
  existing of_user不是可直接复用的完整identity directory。
- 同意clock由module注入，在pool/lock/I/O之后取时、mutation前重验、
  交付前检查。不承诺“响应到浏览器时永不过期”；不能通过重取时间
  伪装权限frame已刷新。错误不得直接传播StoreError/SQLx payload。
- Cookie编码不是安全分歧：独立意见将canonical base64url作为可选方案；
  主会话倾向固定lowercase hex64，减少trailing-bit/额外解码规则。均需
  raw32 CSPRNG与versioned domain-separated SHA-256。未锁接口前不写实现。
- counter耗尽时仍须能撤销。独立意见给出删除row的例子；最终设计还要
  比较terminal revoke不再递增与删除的语义，不能让wrap或计数耗尽
  成为撤销失败。尚未授权对实际数据库删除任何数据。

## 必须明确的安全承诺

ADR0033第7条的“No stored evidence may outlive”按字面强于已经实现的
“到期拒绝”。主会话确认：逻辑过期、在线DELETE/清空、WAL/旧页/备份、
所有副本物理或密码学不可恢复是不同保证。

原设计目标是稳定ops key + SQLite/PG重启续登。它不能同时保证应用离线
时在exact deadline销毁所有密文副本，也不能用普通DELETE声称密码学销毁。
这是需用户确认的retention解释/变更，不是悄悄放宽原ADR的实现细节。

用户已采纳：到期立即拒绝使用，在线有界清理、启动优先清理，明确运行故障/
离线/WAL/备份的保留限制；不承诺所有副本exact-deadline不可恢复。
若要求后一保证，则须另行设计独立过期销毁机制并验证，不是当前稳定
共享key的能力。已新增ADR0034明确该决策，原ADR0033历史内容不变。
这是需求裁决，不是retention实现验收，也不放行登录。

## 下一步

retention保证已确认；随后由主会话作者化具体Interface/事务/clock/错误/
tests与DDL，执行plan-eng-review，按原生Ralph+逐行为TDD推进。
尚无新session表、cookie端点或授权链，Phase13保持in_progress。
