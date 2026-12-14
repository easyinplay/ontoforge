# B3d-AEAD — verification (r2, strict TDD rebuild)

Status: **lead-accepted 2026-11-13**，限隔离字节级 AEAD 切片。

## Process record

The first B3d draft was functionally sound but shipped all resource guards
(plaintext / overall / body caps) before their tests — a TDD process defect,
**not** evidence of a cryptographic flaw. Per lead instruction the draft was
archived verbatim (hashes below, original logs unchanged) and the module was
rebuilt from minimal stubs in vertical cycles logged in `B3d-AEAD-TDD-r2.log`.

- Archived draft: `B3d-AEAD-initial-draft-source.txt` (sha256
  `0a46ec23d970dbb5c372090d6b8db7f96083709e2a42ae1cbd2c80e0030e40da`),
  `B3d-AEAD-initial-draft-tests.txt` (sha256
  `60c32c38c89be424dfce8105938a46dfc2ccd3e343790ff259968bd72c7e5c64`).

## Behavioral red cycles (actual exits in `B3d-AEAD-TDD-r2.log`)

| Cycle | Behavior | Red exit | Green exit |
|---|---|---|---|
| C1 | open stub → literal-AAD open | 101 | 0 |
| C2 | seal roundtrip (stub) | 101 | 0 |
| C3 | context constructor validation | 101 | 0 |
| C4 | plaintext cap 262_144 / +1 reject | 101 | 0 |
| C5 | overall 262_254 + short-key body 262_160 caps | 101 | 0 |

C6 added AAD binding, extremes, rotation and canary coverage that passed on
first run — recorded as **honest coverage** (AEAD already enforces these), not
manufactured reds. Fixture/test-code errors (borrow lifetime, heredoc
truncation) are logged as test-code fixes, not behavioral reds.

## Final gate (`B3d-AEAD-FINAL-r2.log`, all `--offline --locked`)

- `cargo test -p ontoforge-auth --test session_crypto`: 9/9 green, exit 0
- `cargo fmt --all -- --check`: exit 0 (after one rustfmt pass)
- `cargo clippy -p ontoforge-auth --test session_crypto -- -D warnings`: exit 0
- `git diff --check`: exit 0

Post-fmt hashes: source `a2a8bb5566082d7a600ee599950f518dd5fc40e5f918b6881e9f722b9d7c7d8c`,
tests `0aebc1c2fe56d66b91e8e0bfa6f651b5cb611c159397294a46718bac822ff823`.

## Lead-mandated coverage present

179-byte independent literal AAD opens through the public seam; every context
field substitution, key-id alias, cross-field `a`+`bc`/`ab`+`c` collision;
u64::MAX generation + i64::MAX-1/i64::MAX round-trip and off-by-one auth fail;
8193-byte principal + 64-byte epoch/key-id round-trip; plaintext max-1/max exact
bytes and max+1 reject; malformed/truncated/mutated/appended/tag-short
envelopes; short-key oversized-body under overall max; rotation opens NEW packet
on NEW-only ring, decrypt-only OLD ring opens old packet while refusing seals;
no fallback; wrong-material auth fail; empty ring; binary + nonce uniqueness;
32-byte canary redaction with constant failure messages.

## Not claimed

No fuzzing, no entropy-failure path test (`EntropyUnavailable` is a fail-closed
map with no injection seam), no nonce statistical audit, no register/MAC
erasure or cryptographic certification, no security approval. Byte caps are
bounds only; DTO codec/storage/auth remain out of scope.

## Erratum (r3, 2026-11-13)

r2 prematurely claimed full alias/framing/redaction coverage. Lead review
found three test regressions introduced during the rewrite; all fixed in
`tests/session_crypto.rs` only (production code frozen, unchanged):

- Cross-field forged packet dropped the first nonce byte; now
  `forged[8..] == original[7..]` asserted verbatim before the
  `AuthenticationFailed` expectation.
- Key-id alias previously only asserted `KeyUnavailable` for an unknown id;
  a real same-length alias rewrite (k1→k2, identical material) now proves
  AAD key-id binding via `AuthenticationFailed`; issuer-substitution context
  case restored (8 field cases total).
- Redaction test now covers `EncryptedSnapshot`, `SecretBox` plaintext, all
  8 error variants (Display+Debug), fingerprint/epoch/issuer/subject/
  plaintext canaries, and space-separated Rust Debug decimal prefixes.

C5 log note: the first failing assertion in the C5 cycle was the overall cap;
the short-key body cap has no independently recorded RED — its final test
isolates `TooLarge` vs `KeyUnavailable` and passes. Cycle logs capture tails
only; full stdout of historical runs is not preserved and historical REDs are
not re-run or fabricated. r1/r2 raw logs retained unchanged.

## 最终审查与验收

已审查完整生产实现、r2 重建及 r3 测试修正。r3 的 alias 和 cross-field
测试明确保持 nonce/ciphertext/tag 不变，不再被其他认证失败掩盖。
所有脱敏输出及错误变体覆盖已核对，断言失败不打印秘密。

联合 gate 原始完整输出：`B3d-AEAD-REVIEW-r3.log`。六个 target 共 72 项通过：
OIDC 31、AEAD 9、identity 9、keyring 10、time 9、time_invariants 4。
clippy exit 0；fmt 修正一个注释对齐后 exit 0，并单独复测 AEAD 9/9。
没有声称修正空白后重跑全部 target；生产代码未变。diff-check exit 0。
测试证据范围与历史 RED 的保留限制见本文件勘误；未声称完整密码学审计。

验收不放行 DTO 解码、持久化或 cookie 认证。后续先推进专用有界身份 DTO，
再处理密钥加载、SQLite/PG 存储及运行时一致授权。
