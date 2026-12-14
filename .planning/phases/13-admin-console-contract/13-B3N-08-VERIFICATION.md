# B3n08 Offline Candidate Selection

`DiscoveryPolicy::select_configured_pin` chooses one checked pin in operator
approval order from exact eligible DNS candidate matches. Unapproved answers
do not become connection candidates; an empty intersection fails closed.
IP literals ignore DNS answers and still require exact approval. The chosen
pin retains the issuer host and effective port.

46 scoped tests passed, including public policy selection and socket/name
checks. Compiler RED, targeted GREEN, locked/offline regression and quality
logs are under `.tmp-b3n08-runtime/worker/`. Format, Clippy and rustdoc passed.
Parent checked 435 live source hashes; only two Rust paths changed.
No native delivery checkpoint or local TLS rerun in this slice.

Independent SWE-2 High (zero tool calls) agreed on intersection, mixed
answer filtering and lazy discovery. See quick261119-twh PLAN for product
references and selected first-slice ordering. No new network I/O, routes,
startup behavior, cache, credentials or trust changes. Resolver adapter and
runtime ownership remain open. B3i02 is unaffected.
