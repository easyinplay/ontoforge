# B3n24 Independent Console JWKS

Optional `[console.jwks_transport]` provides exact IP approvals and optional
exclusive CA roots. No table means no Console key source. No inheritance
from Bearer, Discovery, or Token POST. The separate cache enforces the
configured URL, authenticated discovery issuer and admitted algorithms.
It pins an approved IP for its lifetime with TLS hostname validation
and no proxy, redirect or automatic HTTP retry.

139 scoped offline tests, fmt, strict Clippy/rustdoc and workspace check
passed. Parent verified all 457 live source hashes. Evidence:
`.tmp-b3n24-jwks/worker/`. No live fetch, rotation, Host/login activation
or native delivery checkpoint was tested.
