# B3n25 Console JWKS Loopback Acceptance

Four scoped Windows IPv4 loopback tests passed with unchanged production
code. The same cache verified the first and successor signed ID tokens
with two GETs to the exact same configured URL, 31.033 seconds apart.
It rejected a bad signature and rejected the successor before the
existing refresh throttle elapsed. This was a new-key refresh, not TTL
expiry. Swapping Discovery and JWKS TLS roots failed before HTTP in both
directions. An unapproved JWKS IP produced zero JWKS TCP connections.

139 locked/offline regressions, fmt, strict Clippy and rustdoc passed.
All 459 live hashes matched; only two fixture files were added from the
457-file baseline. Raw counters and test evidence:
`.tmp-b3n25-jwks-loopback/worker/`. No native delivery checkpoint was run.

No public network, DNS, actual IdP, real credentials, or trust changes.
No Host, login route or persistence activation is implied.
