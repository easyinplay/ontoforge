# B3g-KEY-FILE VERIFICATION

状态：主会话已完整审查并接受 B3g 的 Windows 已验证切片。
最终 7/7、fmt/clippy/严格 rustdoc/diff-check 全通过，证据
`B3g-KEY-FILE-REVIEW-r2.log`。以下保留历史；不表示完整部署密钥配置、
持久会话或 Phase 13 已完成，不放行 cookie 认证。

更新：独立 Linux 条件验证已实际运行并由主会话读回接受，详
`B3g-UNIX-VERIFICATION.md`。下文 Unix 待验及 awaiting-review 措辞为历史快照。

- `cargo test --offline --locked -p ontoforge-auth --test session_key_file` → 7/7 绿（TEST_EXIT=0）。
- fmt / clippy `-D warnings` / rustdoc `-D warnings` / `git diff --check` 全 0（`B3g-KEY-FILE-FINAL.log` 完整输出）。
- TDD 证据 `B3g-KEY-FILE-TDD.log`：C1 missing-module compile RED→最小 read_exact-32 绿；
  C2 33B 文件真实行为 RED（prefix 误收）→ strict fd len32 + SecretBox[1] EOF 探针绿，0/31/64/newline/hex64 共享实现首跑绿 coverage；
  C3 directory 真实 RED（Windows open dir 失败给 Unavailable）→ path metadata preflight 绿；
  C4-C6 binary 保真/二次加载开原 packet/脱敏首跑绿 coverage；C7 unix symlink 为 cfg(unix)，**Windows 宿主未编译或执行该分支**，Unix 验证仍待。
- fixture 错误如实记录：错误长度表格数组类型推断失败、33.min(32) 写成合法文件、canary 字面量 34B 超界——均为测试 bug 修正，非行为 RED。
- 未声明：熵/随机性检测、并发 FS/真实 IO 故障注入、动态零分配/擦除证明、DB/进程重启会话持久化。
- SHA256：src/session_key_file.rs 884b14f9…73af；tests/session_key_file.rs ce8cd8ef…4525；lib.rs 773772c0…f63e。

## r2 卫生轮

- imports 全部移至文件顶部（源码 `use self::SnapshotKeyFileError as E;`，测试 Write/crypto/keyring/PrincipalId/SecretBox）。
- canary 单 immutable 绑定；cfg(unix) 测试 `std::fs::write` 第二参数改数组直接值。
- module doc 补 raw32 编码不可识别残留说明：恰好32字节 ASCII-looking 内容仍按 raw 加载，不识别/拒绝编码或测熵。
- 7/7 绿；fmt/clippy/rustdoc/diff 全 0（`B3g-KEY-FILE-REVIEW-r2.log`）。
- SHA256：src/session_key_file.rs 52479a93…0474；tests/session_key_file.rs edcdbf34…0058；lib.rs 773772c0…f63e。
- 状态仍 awaiting lead review。
