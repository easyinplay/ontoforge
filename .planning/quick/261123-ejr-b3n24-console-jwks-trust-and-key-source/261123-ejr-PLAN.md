# B3n24 Console JWKS Trust

Owner chose independent authorization. Add optional passive
`[console.jwks_transport]` with `allowed_ips` (1..=64 exact literals) and
optional `ca_file` (exclusive if set, platform roots if omitted). The
existing configured JWKS URL identifies the target, so do not add a
second URL or origin. No table means no Console key source.

Implement a dedicated console JWKS source reusing existing cache and key
admission. Bind to the selected registration and require the admitted
metadata URL and issuer match, with the admitted signing algorithm subset.
Snapshot CA at explicit offline assembly. On preparation/use resolve and
pin only an approved IP, with HTTPS name verification, no proxy, redirect
or automatic retry. One reusable cache per assembled source; no bearer,
discovery or token trust inheritance. Do not activate startup or routes.

Test existing public assembly/config and pin behavior hermetically with
synthetic inputs, not live networking. Scoped locked/offline Cargo gates
and manifest proof. Any future loopback verification is separate.
