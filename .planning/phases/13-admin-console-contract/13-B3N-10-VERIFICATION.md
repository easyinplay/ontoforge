# B3n10 Lazy Discovery Provider

`DiscoveryProvider` owns one immutable policy and configuration directory.
Construction is inert. First use resolves a checked pin, assembles the
pinned client, and fetches admitted metadata. At most one initialization
future runs at a time. Callers share cached success; error or cancellation
allows another caller to try. There is no same-call retry or refresh.

Configured CA reading and parsing are offloaded during assembly. Already
started blocking file or system resolver work may outlive cancellation.
No startup validation or service ownership is implied by this slice.

54 distinct scoped tests passed (15 auth unit, 33 auth integration, 6 engine
config); four provider tests also passed their targeted run. Format, strict
Clippy and rustdoc passed. Parent verified 436 live source hashes. Two paths
changed, one added, 433 unchanged. Raw RED/GREEN and final gates are under
`.tmp-b3n10-provider/worker/`.

No live DNS, listener, CA/TLS success on the provider path, Host/login
wiring, native delivery checkpoint, or full Phase 13 acceptance.
