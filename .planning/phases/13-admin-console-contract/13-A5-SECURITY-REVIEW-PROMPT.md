# Independent security review: durable browser identity evidence

You are an independent security/architecture reviewer. Review only the requirements,
verified facts and proposed ADR included below. Do not read other files, invoke
tools, change files, access credentials, run code or make network requests.
Return advice, not a claim of runtime verification.

Requirements:

- A self-hosted Rust ontology service has equal REST and HTTP MCP interfaces.
- Its administration console requires durable browser sessions with SQLite and
  PostgreSQL. Normal restart keeps valid login; expiry and revocation survive.
- Browser sessions, OAuth access tokens and MCP transport session IDs are distinct.
- Local groups, memberships and multi-role/default-deny RBAC are required.
- Current local permissions must be rechecked on each authorization decision.
- External IdP identity freshness is bounded; do not promise instant IdP revocation.
- Credentials must not enter public APIs, logs, audit, URLs or model prompts.
- Encryption keys must be deployment-managed outside the DB/repository, with
  explicit IDs and rotation behavior. Missing/unusable keys fail closed.

Verified current facts:

- Authenticator validates production OIDC bearer JWT signature/issuer/audience/JWKS.
- Principal contains issuer/subject, external groups and typed attributes.
- Current ADR 0008 and Principal documentation say group membership is not stored.
- RoleBinding supports users and external groups; effective roles merge per request.
- Local group administration, durable sessions, cookie login, management compiler,
  local delegated-grant store and browser ID-token validator are not implemented.
- The product has a persistent EditStore with SQLite and PostgreSQL backends.
- No production OAuth AS is selected; do not make session design depend on a
  particular AS or an experimental feature.

Please assess:

1. Is the proposed exception sufficient and appropriately bounded? Name blockers
   with the exact failing scenario; distinguish implementation gates from a
   fundamental design objection.
2. Check freshness origins and deadline boundaries, normal restart, clock/backup
   rollback assumptions, AEAD context binding and key rotation.
3. Check local-versus-external authority, concurrency/revocation semantics and
   whether any data can accidentally become a cached permission grant.
4. Is it safe to implement only a pure shared time-validation function first,
   with no routes, cookie acceptance, DB writes or encryption yet? Required
   checks: ordered identity/session timestamps, fixed 15-minute cap from ID-token
   issued-at, verification-time cap, token expiry, idle/absolute expiry, revocation,
   exact-deadline rejection and overflow failure.
5. Recommend the minimal corrections. Do not introduce an authorization server,
   refresh-token subsystem or management UI to solve this bounded task.

Proposed ADR follows verbatim in this request.
