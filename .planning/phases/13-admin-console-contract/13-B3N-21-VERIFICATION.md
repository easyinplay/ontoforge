# B3n21 Browser Session Policy

The optional `[browser_session_policy]` requires a stable deployment
epoch and explicit idle/absolute upper bounds. Offline assembly
fingerprints the selected issuer, console client ID, canonical HTTPS
origin, groups claim and typed principal attribute mappings. Epoch is a
separate binding. Duration bounds, active and read keys, secrets and live
grants are not fingerprinted.

Five focused tests and 148 scoped regressions passed. SQLite reopen
preserves eligible sessions under the same policy and after rotation
with the old read key retained. Missing old key, identity mapping
changes or an epoch change reject old sessions. Idle changes affect
future touches only within persisted absolute and identity bounds.
Format, workspace check, strict Clippy/rustdoc and parent readback of all
453 hashes passed. Raw TDD and gates: `.tmp-b3n21-session-policy/worker/`.
No native checkpoint or route integration.
