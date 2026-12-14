# B3n21 Browser Session Runtime Policy

Owner selected option 1; see B3n21 in phase findings. Add an optional
passive `[browser_session_policy]` with explicit `epoch`, `idle_seconds`
and `absolute_seconds`, checked against existing BrowserSessionPolicy
rules. Assemble it offline from trusted TOML; where enabled require a
unique selected console OIDC registration and canonical HTTPS origin.

Fingerprint with versioned, domain-separated, length-framed SHA-256:
selected issuer, console client ID, canonical origin, selected groups
claim, and sorted principal-attribute mappings (name, claim, type).
Do not include duration bounds, active/read keys, secrets, or grants.
Epoch is independently bound by storage. Do not add implicit defaults or
change storage deadlines. A changed idle bound can affect later touches
but must never extend absolute or identity expiry.

Test-first using the public configuration assembly seam and temporary
SQLite where possible: restart stability, rotation with old read key
retained, identity mapping/epoch mismatch, and invalid config. No live
network, Host wiring, routes, dependency or trust-store changes.
