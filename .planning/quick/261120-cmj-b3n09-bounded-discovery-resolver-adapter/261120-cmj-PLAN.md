# B3n09: Bounded discovery resolver adapter

Execute the B3n08 resolve/intersect/pin decision. Add an async
`DiscoveryPolicy::resolve_configured_pin()` adapter around Tokio system name
resolution. Resolve only the configured discovery domain and effective port.
Use a fixed two-second DNS waiting budget; it does not cancel OS work already
running. IP literals do not invoke the resolver. Fail without lookup for no
configured approvals or unusable ports. Reuse `select_configured_pin` for
admission; return one opaque checked pin, without client construction or
fallback. Leave request timeout, transport, and TLS trust unchanged.

Use an internal resolver seam for hermetic tests of host/port, empty or
unapproved answers, mixed answers, literal/empty-approval short circuits,
errors and timeout. Assert external behavior without live DNS. The timer
may be driven with a short injected budget; do not change production policy
for tests. Use existing locked Tokio, explicitly declare its `net` feature
for auth if necessary; no dependency versions or lockfile modifications.

No Host/startup/login wiring or cache. The future lazy owner must constrain
concurrent initialization; this adapter bounds waiting, not OS task lifetime.
Run locked/offline tests, format, Clippy, rustdoc and source delta verification.
