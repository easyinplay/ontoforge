---
status: accepted
---

# ADR 0034: Session evidence expiry is distinct from ciphertext retention

The user selected "立即失效并清理" after reviewing the distinction between
expiry and destruction. This clarifies and supersedes the retention meaning
of ADR 0033 decision 7 only; its temporal limits and all other decisions remain.
The historical ADR 0033 text is preserved, not silently rewritten.

At the exact identity-evidence deadline, the session cannot be used for
authentication or authorization. Restart, idle extension, decryption and
re-encryption cannot renew that eligibility.

Expired snapshots are subject to controlled online cleanup and priority
startup cleanup. Cleanup must use bounded work and must not make newer or
otherwise valid sessions disappear through stale lifecycle operations.
The concrete scheduling, batch limits and failure behavior belong in the
storage/runtime implementation contract, not in the temporal predicate.

This does not promise exact-deadline physical or cryptographic destruction.
An offline or failing application/database can delay cleanup. Encrypted
copies in WAL, old pages, replicas and backups may remain until the applicable
ops retention policy removes them; a SQL DELETE is not proof of media erasure.
Stable shared snapshot keys do not provide per-session cryptographic erasure.

Backup handling and expiry never bypass the independent ops epoch procedure
of ADR 0033. Keys remain outside the database/repository, no plaintext identity
or tokens are persisted, and revoked/expired sessions cannot be restored as
valid sessions. All-copy irrecoverability would require a separate approved
design; it is not a capability or acceptance claim of this baseline.

This is a product/security decision, not implementation acceptance. Session
storage, cleanup scheduling, coherent authorization reads and cookie login
still require their own implementation and verification gates.
