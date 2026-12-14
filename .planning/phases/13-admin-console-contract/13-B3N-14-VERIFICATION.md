# B3n14 Pure Token Request

The offline builder produces one redacted authorization-code POST from
admitted metadata and a consumed pending login. It preserves callback
spelling and the nonconflicting endpoint query, and uses only the
registered Basic or POST authentication style. The nonce remains usable
by the caller; assembly does not itself enforce replay protection.

Three test-first cases and 70 scoped auth tests passed. Formatting, strict
Clippy/rustdoc and 440 live source hashes were verified. Logs and bounded
delta: `.tmp-b3n14-token-request/worker/`. No network, real credential
resolution, token transport, callback routes or native delivery checkpoint.
