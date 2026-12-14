# B3n12 Startup-owned Discovery Trust

The CLI validates console discovery policy and snapshots configured CA
material before opening the database or binding HTTP. The Host owns one
provider; absence of console leaves it unset. Bad policy or trust fails with
a static error. No startup DNS, discovery fetch, secret lookup or login.

111 ordinary tests and 14 loopback TLS cases passed. The added case replaced
the CA before first use, then removed it before retry: the original snapshot
worked in both cases and success was cached. Original Windows serve tests
passed 5/5; historical 10054 was not reproduced. Scoped fmt, Clippy and
rustdoc passed. Parent verified 436 live source hashes. Evidence:
`.tmp-b3n12-host/worker/`. No native delivery checkpoint was run.
