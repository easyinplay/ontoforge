# B3n15 Independent Token Transport

`[console.token_transport]` independently specifies one HTTPS origin,
1 to 64 exact approved IPs, and an optional exclusive CA file. Discovery
and bearer trust are not inherited. An absent table grants no transport.
The standalone sender requires provider-cached authenticated metadata,
matches the token origin, pins one approved IP, and consumes one request
whose full URL matches the bound endpoint. Proxy, redirect and retry are
disabled. Only HTTP 200 JSON up to 64 KiB is accepted as opaque bytes.
No token parsing or identity admission occurs.

Final offline verification: 156 scoped tests passed, including 17 new
tests across config, policy, and transport. Format, strict Clippy and
rustdoc, CLI all-target checks, and 444 live source hashes passed.
Test-first evidence and gate logs: `.tmp-b3n15-token-trust/worker/` and
`.tmp-b3n15-token-trust/sender/`. No native delivery checkpoint was run.

No live POST or TLS acceptance, credential resolution, Host integration,
or login route. Current CA loading is scoped to transport preparation;
no service startup CA ownership is claimed.
