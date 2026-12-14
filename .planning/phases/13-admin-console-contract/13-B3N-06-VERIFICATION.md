# B3n06 Discovery CA Offline Verification

The independent SWE-2 High run (export verified, zero tool calls) and parent
agreed on separate discovery trust, system roots by default, and exclusive
configured roots. Public source comparison is in
`../../research/b3n06-discovery-ca-comparables.md`. The TOML parser stays
passive: file failure is hard at explicit assembly rather than during parsing.

`[console].discovery_ca_file` is an optional file reference. Assembly of a
checked pin resolves relative references against the configuration directory,
reads a bounded regular file (1 MiB), and constructs the client with only
the specified roots. There is no fallback to system trust on file or client
construction failure. The existing direct fetch cannot bypass that assembly
when a CA is configured. Bearer JWKS and login behavior are unchanged.

43 scoped offline tests passed. Build, formatting, auth/engine all-targets
Clippy and strict auth rustdoc passed. Parent verified all 434 live source
hashes, a bounded delta of five changed Rust files and one synthetic public
certificate, and `git diff --check`. Logs, test-first evidence, and manifests:
`.tmp-b3n06-discovery-ca/worker/`. Native delivery checkpoint not run.

Five manual TLS tests were skipped; no real IdP, listener, credential
resolution, or system-trust change occurred. The configured-root TLS path
requires separate loopback acceptance. B3i02 and full Phase 13 remain open.
