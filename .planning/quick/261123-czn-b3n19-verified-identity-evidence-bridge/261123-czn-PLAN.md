# B3n19 Verified Identity to Durable Session

Use the existing storage and lifetime policy. Expose a typed issuance entry
on BrowserSessionStore accepting a consumed ValidatedIdToken, not arbitrary
claims. Capture SessionIdentityEvidence with the store's trusted policy
fingerprint, authoritative clock, and shared timeline derivation. Delegate
to the existing create path, including fresh clock checks after lock and
commit. Do not widen identity age, expiry or snapshot shape. The low-level
evidence create interface remains for existing callers.

Test-first through the public storage seam using a real signed synthetic
ID token and local temporary SQLite. Verify successful restored identity
after reopening with the same keys and rejection of an expired or
unrepresentable identity before cookie delivery. No HTTP, external
network, dependencies, Host/route or policy changes.
