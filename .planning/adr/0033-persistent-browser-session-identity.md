# ADR 0033: Encrypted, bounded browser-session identity evidence

Status: accepted for the identity-evidence persistence exception and pure temporal
policy only. Cookie authentication, crypto and storage enablement remain gated.

## Context

The user requires persistent SQLite and PostgreSQL sessions that survive a normal
restart. `Principal.groups` and scope-document commentary prohibit storing group
membership. ADR 0008 defines authentication but does not contain that prohibition.
Sessions nevertheless need verified external groups and typed attributes to
reconstruct identity without putting credentials or identity data in cookies.
An ID-token signature recheck cannot refresh identity claims or revoke a session.

This ADR permits a narrow exception for encrypted, expiring browser identity
evidence. It does not create an authoritative external-group directory, persist
effective permissions, or authorize MCP clients.

## Decision

1. Browser cookies hold a new 256-bit random opaque secret. Only its cryptographic
   digest is stored. Cookie secrets, tokens and decrypted snapshots are absent from
   logs, errors, audit and public DTOs. Login rotates the secret; logout and server
   revocation persist. Cookie, CSRF and OIDC callback safeguards remain as in
   Phase 13 contract section 6.
2. Persist a dedicated, versioned identity DTO: verified issuer/subject, external
   groups, typed mapped attributes, ID-token issued-at/expiry, server verification
   time and identity-configuration fingerprint. Do not serialize arbitrary JWT
   claims, effective roles, local memberships, access tokens, ID tokens or refresh
   tokens. The initial design has no background identity-refresh mechanism.
3. Use authenticated encryption, proposed XChaCha20-Poly1305 with a new OS-random
   192-bit nonce for every encryption. Encryption keys are deployment-provisioned,
   independent of the database and repository. No automatic key generation or
   plaintext fallback. Concrete library/version and key-file parsing require
   current documentation and implementation review before the crypto slice.
4. Envelope version and key ID are explicit and bounded. Exactly that key is
   selected from a read-only deployment keyring. Unknown version/key, unavailable
   key, authentication failure, invalid DTO or invalid policy fingerprint rejects
   authentication without trying a different scheme or reconstructing identity
   from `principal_id` alone.
5. Authenticate immutable context as AEAD associated data using a fixed purpose
   label and versioned, unambiguous length-delimited encoding: envelope version,
   key ID, deployment session epoch, session digest,
   principal ID, generation, creation/absolute-expiry timestamps and identity-policy
   fingerprint. Bind the same context inside the decrypted DTO where relevant.
   A snapshot cannot be transplanted to another session, principal or deployment.
   Expected identity/session context is reconstructed independently from trusted
   configuration and authoritative state, not accepted from the envelope alone.
   Bound ciphertext, collection/string sizes and decoding work before enablement.
6. Identity policy includes the configured issuer and console client, external
   group-claim mapping/namespacing and typed-attribute mapping. A changed policy
   requires reauthentication, not interpretation of old claims under new rules.
   Role/binding changes do not change this fingerprint: they are checked live.
   Issuer-qualified external-group evidence, local group IDs and mapped attributes
   remain distinct typed namespaces. Attributes may inform current policies but
   never create local memberships, delegated grants or standalone permissions.
   Match issuer/subject against current principal identity, not just a copied ID.
7. No stored evidence may outlive the minimum of verified ID-token expiry,
   ID-token issued-at plus 15 minutes, server verification time plus 15 minutes,
   and absolute session expiry. Missing/invalid issued-at is rejected by login
   validation. At the exact deadline identity is expired. Future/inconsistent
   timelines and arithmetic overflow fail closed.
8. Idle expiry advances only for an otherwise valid session, never past absolute
   expiry. Idle extension cannot renew identity evidence, change its issued-at,
   clear revocation or reactivate an expired session. No skew grace extends these
   stored-session deadlines. Evaluation assumes trustworthy wall clocks. A time
   earlier than recorded activity/evidence rejects. This detects some regressions,
   not arbitrary rollback: a clock moved back within an old valid interval can
   otherwise make expired evidence appear valid. That stronger threat needs
   additional durable/external time state.
9. Every authorization decision loads the current session and principal enabled
   state, local memberships, roles, bindings and applicable delegation constraints
   from authoritative state. No cached positive authorization from login,
   decrypted identity, or an earlier request. Local changes are effective at the
   next authorization decision starting after the change commits.
   The authoritative, coherent view must be established at or after decision start:
   no older transaction snapshots, lagging replicas or independent reads combined
   into a never-existent state. Do not ignore invalidation from a guarded touch.
10. Revocation and idle updates use guarded storage transactions. Stale readers,
    concurrent touches and reconnects cannot overwrite revocation or revive old
    generations. Mutable storage revision is distinct from context-bound session
    generation; idle touches do not silently change ciphertext context. SQLite
    and PostgreSQL must satisfy the same public contract.
    Already-started decisions are not claimed to be retroactively cancelled.
11. Key rotation first provisions a new key on readers, then switches the active
    encryption key. Retained old keys are decrypt-only. Re-encryption, if added,
    preserves identity times and uses a generation/revision guard; it cannot
    refresh claims or undo revocation. Removing an old key invalidates remaining
    affected sessions. Reusing a key ID for different bytes is forbidden.
12. A stable deployment session epoch participates in authentication context and
    survives normal restarts. Restoring an older database backup requires the
    operator to advance this external epoch or retire prior session keys before
    accepting requests. The database remains trusted for authorization-state
    integrity; encryption does not make restored revocation rows current or solve
    arbitrary database rollback/clock rollback.

## Alternatives

- Memory-only evidence: simpler, but violates the settled restart requirement.
- Revalidated JWT in an encrypted browser cookie: still stale identity and does
  not replace durable server revocation; increases browser credential surface.
- Plaintext groups/attributes in the session database: rejected.
- A local mirror of external-group membership: changes the identity authority and
  synchronization model; not part of this exception.

## Consequences and limits

- Normal restart preserves only currently valid, unrevoked sessions using the same
  database, provisioned keys, epoch and identity policy.
- Identity freshness can force another OIDC authorization flow after 15 minutes,
  including during an otherwise longer session. No silent-refresh or permanent
  login promise is introduced. An existing IdP login may make that flow brief.
- Evidence acceptance ends no later than 15 minutes after token issuance. This
  does not bound IdP change propagation: fresh tokens can contain stale upstream
  claims. Directory/cache delays and user-authentication age are not proven by
  `iat`. Local group removal, role changes, principal disable and local revocation
  are live checks.
- Encrypted snapshot contents and authenticated context are protected; session/
  principal metadata are not necessarily encrypted. Full
  database integrity/rollback resistance is not claimed.
- This exception changes only browser identity-evidence persistence. Existing
  bearer authentication and external-group claim handling remain unchanged.
- No hierarchy, tenant semantics, local password directory or human-session
  reuse by a ServicePrincipal is introduced.

## Implementation gates

This ADR authorizes the exception, not completion of A5/B3 or runtime
acceptance. Required implementation evidence: pure time-policy boundary tests;
crypto/key rotation/context-substitution tests; SQLite/PG reopen/revoke/expiry and
concurrent touch tests; live RBAC checks; OIDC/CSRF integration; secret canaries.
Do not enable cookie authentication until those relevant gates pass.

Browser login requires an independent ID-token validator, not an access-token
validator or a successful bearer-authentication test. Credential exclusion also
applies to tracing, model prompts and callback/proxy logs. A missing active
encryption capability blocks issuance; unavailable referenced keys reject reads.

## Review disposition

Independent `GPT-6.1 Sol Low Thinking` review and exact input are immutable at
`../phases/13-admin-console-contract/13-A5-SECURITY-REVIEW-*`. The lead adopted its
freshness, clock-assumption, coherent-read, namespace, context and enablement
corrections. Source correction: the prompt overstated ADR 0008; the actual
no-persistence rule is in source commentary. ADR 0008 receives only a pointer.
This is design adjudication, not gstack workflow completion or runtime proof.
