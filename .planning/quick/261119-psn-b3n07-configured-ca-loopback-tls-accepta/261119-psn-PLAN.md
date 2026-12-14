# B3n07 Configured-root TLS Acceptance

Exercise the public TOML -> policy -> configured pin -> assemble -> fetch
interface on an ephemeral `127.0.0.1` listener with generated synthetic CAs.
Reuse the manual B3n04 fixture. A matching issuer/SAN with the configured
root admits metadata; a different configured CA and a wrong hostname reject
before HTTP. Cover redirect refusal if supported by the existing fixture.
The production configured trust branch must not use a test root seam.
No live IdP, system trust changes, dependencies, or production wiring.

Run the unchanged B3i02 Windows HTTP gate separately. Any remaining reset
does not invalidate a successful TLS case or certify the Windows HTTP gate.
Owner authorized continued scoped local tests without repeated approval.
