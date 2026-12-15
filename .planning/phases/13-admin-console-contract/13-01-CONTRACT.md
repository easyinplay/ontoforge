# 13-01 — Admin Console Control-Plane Contract

**Status**: proposed (v2 corrected — supersedes the first draft; pending design review +
security review gate on §6.6 identity persistence)
**Phase**: 13 — Admin Console Control-Plane Contract (ROADMAP; Requirements CON-01..CON-06)
**Audience**: Phase 14–17 implementers (console SPA + server-side control plane)
**Scope**: design contract only — no implementation. Every type/file cited exists in the
workspace today; every *proposed* item is marked **[NEW]**. SQL/Rust snippets are
illustrative sketches, **not executable migrations or final code** — the real migration
number and shapes are decided at implementation time.

Grounding sources (read before writing; line-accurate at time of writing):

- Action pipeline: `crates/ontoforge-action/src/lib.rs` (`ActionService`, `ActionRequest`,
  `ActionItem.expected_versions`, `ActionLimits`, `ActionError`), `version.rs`
  (`VersionTokenCodec` expected-version check inside the guarded tx), `criteria.rs`
  (CEL `submissionCriteria` authorization), `outbox.rs` (`WebhookConfig`, `WebhookTransport`,
  `WebhookWorker`, `redirect::Policy::none()`).
- Storage: `crates/ontoforge-storage/src/commit.rs` (`Commit`, `Edit`, `Actor`,
  `ActionTransactionInput`, `ActionReceipt`, `ClaimedOutboxEvent`, `commit_action_guarded`),
  `scope_store.rs` (`of_role`/`of_role_binding`/`of_admin_audit`/`of_user`,
  `scope_plan`/`scope_apply` hash-checked plan→apply), `store.rs` (`ActiveDefinition`,
  `EditStore`, `StoreSettings::from_config`), `migrate.rs` (`plan_migration`/
  `apply_migration` plan-hash review→apply), `request_snapshot.rs`.
- System tables: `crates/ontoforge-storage/migrations/{sqlite,postgres}/0001..0006` —
  `of_def_state`, `of_def_version`, `of_edit_log`, `of_edit_log_entry`, `of_edit_history`,
  `of_user`, `of_role`, `of_role_binding`, `of_admin_audit`, `of_action_command`,
  `of_webhook_outbox`, `of_read_audit`.
- HTTP surface: `crates/ontoforge-server/src/lib.rs` (router, `REST_ROUTE_PATHS`,
  `ServerHost`, `ServerLimits`), `rest.rs`, `context.rs` (`context_from_headers`,
  forged-header rejection, `admit` middleware, `ScopedEngine`), `error.rs`
  (`ErrorEnvelope` production, code mapping), `health.rs`, `drift.rs` (`DriftView`).
- Config & secrets: `crates/ontoforge-engine/src/config.rs` (`ServerConfig`, `StoreConfig`,
  `AuthConfig`, `OidcConfig`, `DevAuthConfig`, `WebhookWorkerConfig`, `IdentityConfig`,
  `resolve_secret`, `parse_server_config` checker).
- AuthN/Z: `crates/ontoforge-auth/src/authn/{mod,principal,dev,oidc,jwks}.rs`
  (`Authenticator`, `Principal{iss}|{sub}`, `DevMode::enable_insecure`, `DEV_ISSUER`),
  `scope/{compile,merge,lower}.rs` (`Role`, `RoleBinding`, `ScopeSet`, `compile_scope`,
  `CompiledScope::for_principal`, `PrincipalScope`).
- Schema IR: `crates/ontoforge-schema/src/ir/{action,scope,binding,names}.rs`
  (`ActionType`, `Rule`, `Role`, `Subject`, `SourceBinding`, `BindingTarget`).
  **Verified facts that shape this design**: `Role.actions` is
  `Vec<ActionTypeName>` (`ir/scope.rs:32`) and `names.rs::well_formed` (`:63-68`) admits
  ASCII alphanumeric only — so dotted permission strings **cannot** live in
  `Role.actions`; a typed field is required (§2, §5). `Principal` carries `groups`/`attrs`
  but `principal.rs:45-46` documents that group membership is never stored — §6.6
  session identity is therefore an explicit policy departure — the exception is accepted by ADR 0033, though implementation remains gated.
  `OidcVerifier` (`authn/oidc.rs`) is `pub(crate)`, verifies sig/iss/aud/exp/nbf/sub but
  **not** `nonce`/`azp` — it is a reusable crypto/JWKS primitive, and the ID-token
  validator for login is a **[NEW]** wrapper (§6.2).
- CLI: `crates/ontoforge/src/cli.rs` (`Command` enum), `serve.rs` (startup wiring,
  `--dev` gating), `dev_token.rs`, `webhook_worker.rs`.
- Wire DTOs: `crates/ontoforge-api/src/dto.rs` (`ErrorEnvelope`, `ActionReceipt`,
  `HistoryEntry`, `Metadata`), plus the existing SDK decimal-string codec convention.

---

## 0. Terminology & global invariants

| Term | Meaning |
|---|---|
| **Business Action** | Existing ontology-defined `ActionType`; edits object/link rows via `Edit`s inside `commit_action_guarded`. Route: `POST /api/actions/{action}`. |
| **Management Action** | **[NEW]** A server-registered, non-ontology write verb (§2). Never expresses `Rule`s; writes control-plane tables. Canonical route: `POST /api/admin/actions/{name}`. |
| **ManagementPermission** | **[NEW]** Typed permission id (dotted, e.g. `source.write`) granted via the proposed `Role.management` field — **not** `Role.actions` (§5.1). |
| **Managed resource** | A control-plane entity with DB-persisted state: data source, source binding, webhook subscription, credential alias. |
| **File-mode / managed-mode** | Ownership of one resource: exactly **one write authority at all times** (§4). |
| **Control-plane DB** | The existing `EditStore` (`[store]` section). New tables land in a **[NEW]** admin migration whose number is checked at implementation. The control plane's *own* store is never manageable through the control plane. |
| **Credential alias** | `CredentialRef { id }` — an opaque ops-registered alias (§7). Env names / file paths never appear in public requests. |
| **Revision model** | `desired_revision` (append-only spec history) / `applied_revision` (durable last-good spec) / `apply_state` / `health` on every managed resource (§3). |

Global invariants:

1. **No new plaintext secrets on the wire.** Credential fields are opaque aliases or ops
   (`keep`/`replace`/`clear`); request DTOs structurally reject plaintext password/token
   fields and metadata URLs carrying userinfo or secret query params (§7). This mirrors
   `resolve_secret`'s discipline: errors name the reference, never the value.
2. **Fail closed.** Anonymous → `401`; authenticated without admin surface → `404`
   (surface not enumerable); holds surface but lacks the operation → `403` (§1.4).
3. **One write authority.** Every admin write funnels into a protected Management Action;
   REST convenience routes are thin mapped adapters over the same envelope, and at config
   level every resource key has exactly one authority (file XOR managed, §4).
4. **Error envelope unchanged.** All new endpoints emit the existing
   `ErrorEnvelope { code, apiName, request_id, parameterErrors?, message? }`
   (`dto.rs`) and the `x-request-id` header.
5. **Public wire types use decimal strings** for all i64/u64 revision/id/seq fields —
   preserves JS precision in the SPA/SDK; the existing SDK codec convention is reused.

---

## 1. Admin API surface

### 1.1 Mounting

- **[NEW]** Control-plane routes live under `/api/admin/`, registered in
  `ontoforge-server/src/lib.rs` beside the existing router (extend `REST_ROUTE_PATHS` or a
  sibling const). They reuse `context::admit` (semaphore, deadline, shutdown) and a
  session-aware `context_from_headers` (§6).
- **[NEW]** Session/auth routes live under `/api/auth/` — not admin-permissioned (a
  principal must log in before it can hold grants).
- Console static delivery: same-origin at `/console/*` **[NEW]**, strict CSP
  (`default-src 'self'; frame-ancestors 'none'; base-uri 'none'` — full policy fixed at
  Phase 14). The console is an **independently built static artifact** (`apps/console`
  **[NEW]**) that the host may optionally package; **the Rust build requires neither Node
  nor a prebuilt `dist/`** — when the artifact is absent the routes simply 404.
- **No automatic API→SPA fallback**: unknown paths under `/api/**` return API errors,
  never the SPA shell; the static fallback only ever serves `/console/*` assets.

### 1.2 Route inventory (downstream sketch, not frozen)

The canonical write path is `POST /api/admin/actions/{name}` with the uniform envelope
(§2.4). Convenience routes below are **thin adapters** mapping onto management actions —
this inventory is a Phase-14+ sketch and is deliberately **not** a frozen list.

Domain sketches:

- **ontology-def** — wraps `of_def_version` + `plan_migration`/`apply_migration`:
  list/get versions; stage/inspect/diff/validate/publish/abandon change sets; rollback =
  a new change set seeded from an old version (never a pointer flip, §3.4);
  destructive-delete dependency analysis.
- **source-config** — managed sources/bindings/webhook subscriptions: list/get
  (`ownership`, `desiredRevision`, `appliedRevision`, `applyState`, `health`, `enabled`,
  `credentialRef` **status only**); create/update/set-enabled/delete/test/import actions.
  File-mode resources appear in reads with `ownership:"file"` and reject writes.
- **audit** — read-only over `of_admin_audit`, `of_edit_log`, `of_read_audit`,
  `of_action_command`.
- **ops** — read-only runtime observability (deep health, drift, outbox, sessions,
  non-authoritative config export) plus the retry write `ops.outbox.retry`. Retry CAS uses a
  **separate retry revision** plus lease/delivery guards — never `attempt_count` (ABA);
  only eligible failed/pending events are retryable.
- **access** — role/binding/user reads; `access.scope.plan` / `access.scope.apply`
  (reuses `scope_plan`/`scope_apply` hash-checked semantics, §2.3 delegation model);
  bootstrap status read.
- **auth/session** (`/api/auth/`) — `login`, `callback`, `logout`, `session` (§6).

### 1.3 Request/response shapes (contract level)

Managed-resource envelope (all source/binding/webhook GETs):

```jsonc
{
  "apiName": "pg-warehouse",
  "kind": "postgres",
  "ownership": "managed",                 // "file" | "managed"
  "enabled": true,
  "desiredRevision": "7",                 // decimal string (invariant 5)
  "appliedRevision": "6",
  "applyState": "applied",                // pending|applying|applied|failed
  "health": "healthy",                    // unknown|healthy|degraded|unavailable
  "lastError": "EGRESS_DENIED",           // error CODE only
  "spec": { /* domain spec */ },
  "credentialRef": { "status": "configured" },   // never the alias resolution
  "auditSeq": "1234"
}
```

Management Action response = extended receipt
`{ commandId, eventId, seq, committedAt, revision, outcome: committed|replayed|validated }`
with `seq`/`revision` as decimal strings. List responses reuse the `ListPage` shape.

### 1.4 Error taxonomy

Reuses `ErrorEnvelope`; existing codes stay authoritative for their cases. **[NEW]** /
clarified codes:

| HTTP | code | Meaning |
|---|---|---|
| 401 | `UNAUTHENTICATED` | No/expired/revoked session or bearer — **including anonymous admin calls**. |
| 404 | `NOT_FOUND` | Authenticated but lacks the admin surface grant, or resource absent (fail-closed: surface not enumerable). |
| 403 | `FORBIDDEN` | Holds the admin surface but lacks this specific operation. |
| 403 | `CSRF_MISMATCH` | Missing/mismatched `X-Of-Csrf` on a cookie-authenticated mutation. |
| 403 | `AUTH_AMBIGUOUS` | Request carries both bearer and session credentials (§6.4). |
| 403 | `DELEGATION_DENIED` | Scope apply exceeds the actor's current delegable authority (§5.2). |
| 403 | `ADMIN_LOCKOUT` | Change would remove the last effective enabled bound administrator (§5.3). |
| 403 | `CREDENTIAL_REF_DENIED` | Alias valid but principal lacks USE permission for it on this resource. |
| 403 | `EGRESS_DENIED` | Target outside egress policy at any checkpoint (§7.3). |
| 409 | `REVISION_CONFLICT` | `expectedRevision` ≠ current `desired_revision` (CAS). |
| 409 | `OWNERSHIP_CONFLICT` | Write on a `file`-mode resource, or import target already managed/staged. |
| 409 | `AMBIGUOUS_CONFIG` | Same-key active file+managed definition (startup/config error, §4.1). |
| 409 | `AUTHORITY_CHANGED` | Actor's own authority revision moved between plan and apply (§5.2). |
| 409 | `DEFINITION_STALE` / `COMMAND_ID_REUSED` | (existing meanings). |
| 409 | `DESTRUCTIVE_BLOCKED` | Dependency analysis non-empty on a destructive delete — **hard block, no force/rationale override** (§2.5). |
| 400 | `CHANGE_SET_STATE` | Publish/validate on an abandoned or published change set. |
| 400 | `INVALID_CREDENTIAL_REF` | Unknown alias, or a request field carrying plaintext/URL secrets. |
| 400 | `INVALID_RETURN_URL` | Login `return` path outside the local allowlist (§6.2). |
| 400 | `LOGIN_FAILED` | Console-login rejection cluster — callback/state/binding rejection, consumed or expired pending record, verification failure, malformed callback input; byte-indistinguishable within the cluster so no state/binding oracle exists (§6.2, matrix E-04/E-07/E-10/E-12). |
| 403 | `LOGIN_DENIED` | Post-validation access refusal — identity verified, access refused (IdP `error=` after state+binding pass, disabled principal at login issuance). Reachable only after a legitimate flow, so unprobable (matrix E-03, D-01). |
| 503 | `LOGIN_UNAVAILABLE` | Console-login infrastructure/operator failure — discovery, credential resolution, token exchange, session issuance, capacity, defensive configuration fault; one bucket, never implies a write did or did not happen (matrix E-01/E-02/E-08/E-09/E-13/E-14). |
| 403 | `BOOTSTRAP_ONLY` | Admin write attempted while zero admin principals exist. |
| 429 | `RATE_LIMITED` | Per-principal management-action rate cap. |
| 503 | `STORE_UNAVAILABLE` / `SOURCE_UNAVAILABLE` / `SHUTTING_DOWN` | (existing). |

`parameterErrors[].reason` names fields/references — never secret values.

---

## 2. Protected management Action model

### 2.1 Why not ontology `ActionType`s

`ActionType.rules` (`ir/action.rs`) can only express object-graph edits producing `Edit`s
consumed by `commit_action_guarded`. Management writes mutate control-plane tables — so
management actions are a **server-side registry**, not ontology definitions.

### 2.2 Registry shape **[NEW]**

Proposed location: `crates/ontoforge-action/src/management.rs` (keeps the
`ActionLimits`-documented boundary: cost caps come from the trusted host, never from a
request). Sketch:

```rust
pub struct ManagementActionDef {
    pub name: &'static str,               // "source.update", "access.scope.apply", ...
    pub permission: ManagementPermission, // typed id, e.g. source.write
    pub resource_kind: &'static str,
    pub params: &'static [ParamSpec],
    pub rate_limit: Option<RateLimit>,
}
```

- Registration is **compile-time** (static table, not DB-config) — the root of the
  anti-escalation guarantee: the rules governing admin writes are code, not editable data.
- The registry maps each action name to its required `ManagementPermission` and validates
  configuration against the **explicit union of supported permission ids** — a typo'd
  permission in a role fails closed, and read permissions are domain-level grants
  (`source.read`), not per-action verbs.

### 2.3 ManagementPermission and `Role.management` **[NEW — proposed schema change]**

Because `Role.actions: Vec<ActionTypeName>` only admits ASCII-alphanumeric
`ActionTypeName`s (`ir/names.rs` `well_formed`), management grants get a **separate typed
field**, leaving business `Role.actions`/`ActionTypeName`/`check_actions` semantics
**unchanged**:

```rust
// PROPOSED schema change (not existing code):
pub struct Role {
    // ... existing fields unchanged ...
    pub management: Vec<ManagementGrant>,  // default: empty
}
pub struct ManagementGrant {
    pub permission: ManagementPermission,           // reserved dotted id
    pub resources: Vec<ResourceSelector>,           // exact selectors only
}
```

- `resources` lists **exact resource selectors** (e.g. `source:pg-warehouse`). A wildcard
  exists **only** as an explicit ops-bounded grant (`resources: ["*"]`), written by the
  trust-root/CLI path — never derived by prefix magic. A `create` action is authorized
  against the **exact, not-yet-existing key** it names; credential-grant evaluation is
  a **joint check over (alias, consumer resource)** — never two independently unioned
  selector sets.
- A dedicated **management compiler** computes effective management grants per principal,
  reusing the existing scope compile's role/group binding resolution (it consumes
  `of_role`/`of_role_binding` and `Subject` handling — it does **not** bypass domain
  types). Business scope merge semantics are untouched.

### 2.4 Execution pipeline (reuses, not forks)

`POST /api/admin/actions/{name}` runs the same pipeline shape as `rest::action`:

```jsonc
{ "commandId": "ulid", "validateOnly": false,
  "expectedRevision": "6",                  // decimal string; required on update/delete/setEnabled
  "params": { /* per-action */ } }
```

1. **Admission** → session context (§6) → `PrincipalScope` + management grants compiled
   **per request** (role/binding changes take effect on the next request — no stale
   privilege retention).
2. **Grant check**: the action's `ManagementPermission` must appear in the caller's
   effective grants, and — when the action names a resource — an exact selector must
   match.
3. **Idempotency** (`of_admin_command` **[NEW]**, disjoint from `of_action_command`):
   scoped by `principal + action + commandId` over a **canonical request hash**;
   transactional replay authorization runs **first** — an identical replay is authorized
   against the stored receipt before any re-execution. Same id + same hash → stored
   receipt, no second audit/effect; same id + different hash → `COMMAND_ID_REUSED`;
   concurrent identical submissions collapse to **one** durable command/intent/audit
   row and **one committed internal effect** (unique key + tx). External side effects
   get bounded, classified retries and remain **at-least-once** — exactly-once is never
   asserted.
4. **Optimistic lock**: `expectedRevision` CAS on the resource row's `desired_revision`
   (plain i64, not `VersionTokenCodec` — the row itself is the CAS column).
5. **Guarded commit**: one storage tx writes resource rows + command row +
   `of_admin_audit` entry (§2.6).
6. **Audit linkage**: every committed action appends `of_admin_audit` — credential ops
   render as `{op:"replace", ref:"alias:<id>"}`, never values.

`validateOnly: true` runs admission + grant check + full validation and returns
`outcome:"validated"` with diagnostics — **no writes AND no network probe**. It is
distinct from `source.test`, which is a real, authorized, audited side-effect action.

### 2.5 Destructive operations

Referential-integrity analysis is a **hard block**: when dependency analysis is
non-empty, the delete is rejected with `DESTRUCTIVE_BLOCKED`. There is **no**
force+rationale override in the API — forced destructive publish was a draft escape hatch
that evades CON-05; an explicit data migration is a separately designed feature.

### 2.6 Audit storage

**One** `of_admin_audit` table evolved **additively** (new columns for `command_id`,
`resource_kind`, `resource_key`, `request_id` — `ALTER TABLE ADD COLUMN` is the project's
existing repair idiom). No parallel `of_admin_audit2` alternative.

---

## 3. Revision/state model

### 3.1 Fields on every managed resource row

- `desired_revision` — references an **append-only revision-spec history** (every desired
  spec ever committed is retained; rollback writes a new revision, §3.4).
- `applied_revision` — references the **durable last-good applied spec** (the spec the
  runtime was last observed running; survives restart because it points at stored spec
  history, not memory).
- `apply_state`: `pending | applying | applied | failed` — **the lifecycle of installing
  the desired spec**.
- `health`: `unknown | healthy | degraded | unavailable` — **runtime observation**,
  output-only, never a gate on reads. Deliberately separate from `apply_state` (the draft
  conflated them).
- `runtime_epoch` **[NEW]** — identifies the serving runtime instance; applied
  observations written by a stale epoch are discarded (§3.3).

### 3.2 Apply lifecycle

```
validate ──► persist desired (rev N+1, append-only) ──► apply ──► observe
                                    │                    │           ├─ installed: applied_revision=N+1 (durable last-good)
                                    │                    │           └─ fail: applied_revision unchanged, apply_state=failed
                                    │                    └─ crash: nothing "remembered"; restart path decides (§3.3)
                                    └─ same tx as command + audit rows
```

- Sources: apply = rebuild/swap the engine or pool behind a **[NEW]** registry keyed by
  source name with atomic swap; last-good retained until swap succeeds.
- Ontology defs: `switch_definition` — `of_def_version` pending→active→superseded.
- Scope: `scope_apply` hash-checked apply.
- **Runtime observation writes are internal fenced reconciliation**, not user Actions;
  each observation is linked in audit to the apply outcome **without** incrementing
  `desired_revision`.
- **Never assert in-memory state survives a process crash** — all recovery reads the
  durable spec history.

### 3.3 Restart & epochs

v2 runs a **single active `serve` process** fenced by an exclusive lease (same class of
advisory lock `scope_apply` already uses); horizontal serving is out of scope. The
standalone `webhook-worker` remains its own runtime observer for its targets — no
horizontal promise there either.

On boot, before admitting traffic (consistent with `ServerHost::initialize`'s
drift-first ordering):

1. Rebuild runtime state from the **applied spec** (`applied_revision`'s durable row).
2. Attempt the desired spec via **bounded reconciliation** (finite attempts, then stop —
   no infinite retry loop on the apply path).
3. Record an apply observation **only once the new config is actually installed**
   (epoch-fenced write).
4. `health` observations from a previous epoch cannot mark anything `applied` — the
   epoch column invalidates them. Within an epoch, observations are ALSO guarded by
   `desired_revision` comparison: a late-finishing apply of rev N cannot supersede a
   committed rev N+1 in the same epoch.
5. **Accepted disable dominates restart.** If the durable desired spec says
   `enabled=false`, boot must NOT recreate the old enabled pool or start delivery —
   the disabled state is reconciled first, before any applied-spec rebuild serves
   traffic.
6. **Latest authority/safety policy overrides the applied fallback.** Newer
   grants/credential/egress policy changes apply to the last-good fallback too —
   falling back to an old applied spec never bypasses the newest authority or safety
   policy in force.
7. `health` is orthogonal observation: `apply_state=failed` may describe a desired-revision
   apply failure while `health=healthy` describes the older applied config still serving
   traffic — the two signals must never be merged into one field.

### 3.4 Rollback

Rollback = a **new** `desired_revision` whose spec hash equals a historical revision;
audit records `rollbackOf: N`. Version pointers never move backward — this is why the
spec history must be append-only.

### 3.5 Disable semantics (fail-closed)

Once an `enabled=false` change is accepted: stop new use immediately, drain in-flight
leases/handles, `apply_state` stays `pending` until the resource is fully stopped. An
intentional disable **does not retain** the old enabled configuration as a fallback —
the applied spec is replaced by the disabled state once draining completes.

---

## 4. Config ownership state machine

### 4.1 Single write authority — always

Every resource key has exactly one authority at all times:

- `file`: declared in `ontoforge-server.toml`, no managed row → API writes get
  `OWNERSHIP_CONFLICT`; read badge `ownership:"file"`.
- `managed`: row exists in `of_admin_*`, no same-key **active** file entry.
- **Ambiguous dual** (same key actively defined in both file and managed state):
  `serve` startup **fails fast, always** — no `--strict-ownership` override flag, no
  TOML-fallback precedence. The operator resolves it by removing one side.

### 4.2 Adoption (file → managed)

Two-phase, never a silent flip:

1. `POST .../sources/{name}:import` (preview) **stages a proposal only** — a staged
   proposal row (not an active managed row) + diff + a **signed, expiring, single-use
   plan token** binding file hash, proposed spec, source revision and the caller's
   authority revision.
2. The **operator removes the corresponding file entry using ops tooling** (outside the
   API — same trust boundary as `scope apply` on trust-root roles).
3. Activation confirmation re-checks, at confirm time: (a) the target stanza is
   **ABSENT** from the freshly parsed current file, (b) the staged source hash,
   (c) the staged proposal/source revision, (d) the caller's authority revision are all
   unchanged since staging, (e) the plan token is valid, unexpired and unconsumed →
   then the staged proposal becomes an active managed row + audit (`source.import`).

The adoption workflow parses the **full current file fresh** at both staging and
activation and compares a content version/hash through the flow — but this is **not**
atomic against arbitrary external file edits: the contract expects a **quiesced
operator maintenance window**, and any reappearance of the same key in the file
(however it got there) is treated fail-closed — startup rejects the ambiguous pair
(§4.1) and runtime reconciliation refuses to activate while the file side exists.
No file+DB atomic transaction is promised.

A same-key **active** file+managed pair is rejected at startup always (§4.1); a staged
proposal is not "active managed" and does not itself trigger the reject — but its
activation is blocked until the file side is gone.

### 4.3 Reverse transfer (managed → file)

Manual ops path only: `GET /ops/config/export` (non-authoritative snapshot) → operator
edits TOML → operator removes the managed row via ops tooling. **No destructive
automated deletion** by the API.

### 4.4 Consumers never dual-source

The webhook worker (and any future runtime consumer) consumes **file XOR managed** per
resource ownership — it **never falls back** from a failed managed target to a same-key
file entry, and never merges both.

---

## 5. Permission & delegation model

### 5.1 ManagementPermission registry

Reserved typed ids (domain-level grants; reads are not verbs):

| Domain | read | write/test/etc |
|---|---|---|
| `ontology` | `ontology.read` | `ontology.write` (changeset create/validate/publish/abandon/rollback) |
| `source` | `source.read` | `source.write`, `source.test`, `source.import` |
| `binding` | `binding.read` | `binding.write` |
| `webhook` | `webhook.read` | `webhook.write`, `webhook.test` |
| `credential` | `credential.read` (enumerate authorized aliases) | `credential.use` — joint (alias, consumer resource) grant |
| `audit` | `audit.read` | – |
| `ops` | `ops.read` | `ops.retry` |
| `access` | `access.read` | `access.scope` (delegable, §5.2), `session.revoke` |
| `ownership` | – | `ownership.manage` (import confirm only — disown is ops-CLI, not a public action) |

Exact permission set is validated by the registry (§2.2) — the table above is the design
set; ids are checked against the explicit union at compile time.

### 5.2 Delegated administration — all roles manageable in the UI

Contrary to the first draft (which kept all management roles CLI-only — defeating the UI
lifecycle), **all roles and delegations are manageable through `access.scope.apply`**,
bounded by ceilings:

- Every principal's grants carry a **delegable ceiling** — the permission/resource set it
  may pass on. A scope apply is rejected (`DELEGATION_DENIED`) if the resulting
  role/binding diff grants any permission or resource selector **outside the actor's
  *current* delegable authority**, intersected with ops-owned ceilings configured at the
  trust root.
- The actor **cannot change its own delegable ceiling**, and cannot elevate indirectly —
  e.g. by binding itself to a group that grants more, or by editing business
  criteria/ontology definitions that its own authorization depends on.
- Enforcement is transactional: `access.scope.apply` re-evaluates the actor's **current**
  authority inside the apply tx and diffs before/after roles+bindings; if the actor's
  authority revision changed between plan and apply → `AUTHORITY_CHANGED`, plan
  invalidated.
- **Bootstrap/recovery and trust-root/ops ceilings remain CLI-only** (`admin bootstrap`,
  `scope apply` on trust-root scope files) — a separate, audited ops path. There is **no
  force/bypass of policy in the UI**; CLI recovery is likewise an audited action, not a
  policy bypass.

### 5.3 Lockout prevention — CLI break-glass as the guarantee, API narrow guard

Revised 2026-12-14 (owner decision; supersedes the earlier "hard-block settled
invariant"). Basis: independent research found no precedent in Kubernetes/AWS for a
hard last-admin block, and the Vault/Consul proven practice is out-of-band break-glass
recovery; independent second-opinion analysis concurred and showed a hard block only
defends one of several loss-of-administration modes, suffers write-skew under READ
COMMITTED unless serialized, and has complex boundary cases. See
`13-B1-IMPLEMENTATION-NOTES.md` and `research/b1-mgmt-plane-patterns.md`.

**The fundamental guarantee is the CLI trust-root, not any database row.** The
roles-as-code CLI path requires only host access and database credentials — no bearer
token and no admin identity stored in the database (verified: `crates/ontoforge/src/scope.rs`).
An operator who can reach the host and the database can always rewrite an `All`-scoped
recovery administrator through the CLI. That path never goes through the API and cannot
be removed by any management action.

**A narrow guard on the API path only** — a usability rail against accidents, not a
security boundary. An API-driven role/binding change is rejected with `ADMIN_LOCKOUT`
when it would reduce to zero the count of **enabled DIRECT-principal** recovery
administrators: principals bound directly (not via a group) to a role whose management
grants cover access administration under the current ops ceilings with selector `All`:

- Administrators reached **only** through group bindings do **not** count as the anchor —
  group membership is external and cannot be counted reliably inside the transaction.
- An **empty role** (grants nothing relevant) never counts.
- The rejection message must point at the CLI recovery path.
- The CLI path is **not** subject to this guard — otherwise recovery would deadlock itself.

Because the guard is not a security boundary, no claim is made that direct-DB edits,
token loss, off-boarding, or IdP-side disabling are prevented; recovery from all of
these is the same CLI trust-root path (§5.2). Enforcement of the guard re-evaluates the
actor's authority inside the same transaction as the change (§5.2); the write-skew
serialization point (`authz_epoch`) is specified in the execution-pipeline notes.

### 5.4 本地组与外部组 **[NEW capability — product-accepted, not implemented]**

Console must manage **local groups**: create, rename, member add/remove, and bind
groups to roles; group metadata, membership and group-role bindings persist on
SQLite/PG. Model: `LocalGroup` has a stable internal identity (display-name rename
changes nothing semantically); `ExternalGroup` is IdP-sourced and **read-only**
locally — the two never merge by display name.

- Local membership resolves from the **current authority store per request**, not
  from login-time claims. A persistent session may cache external identity per §6.6
  but MUST NOT bake local membership or permissions into it. External membership
  freshness follows the IdP contract/snapshot bound (§6.6).
- All membership and group-role edits are protected Management Actions — resource
  authorization + `expectedRevision` + idempotency + audit in one tx. Adding
  oneself to a privileged group reuses the §5.2 delegation/auth-path guards.
- Group delete requires dependency analysis and an explicit protected change —
  never silent privilege drift.
- No nested-group or role-hierarchy semantics promised; no tenant model assumed.
- Interface details (exact Subject/type shape, `Role.management` integration)
  remain pending reviewed design — nothing here asserts they exist today.

---

## 6. Session & auth design

### 6.1 Existing pieces

`Authenticator` already verifies production OIDC bearer JWTs against per-issuer JWKS
(`authn/oidc.rs`, `authn/jwks.rs`) and produces `Principal{id, groups, attrs}`; the gap
is a **browser login flow + server session** — not production authentication itself.

### 6.2 OIDC authorization-code flow (PKCE) **[NEW]**

```
GET /api/auth/login?return=/console/sources
  → server creates {state, nonce, pkce_verifier, return_url} (server-side, short TTL)
    AND binds state to a pre-login HttpOnly cookie on this browser
  → 302 to the authorization endpoint from TRUSTED CONFIGURED discovery metadata
    (never iss + "/authorize" string-munging; discovery document fetched from the
    configured issuer only)
GET /api/auth/callback?code&state
  → state must match BOTH the server record and this browser's pre-login cookie
    (cross-browser / replayed callback rejected); record consumed (single-use)
  → code exchange at the configured token endpoint (client_secret via resolve_secret)
  → ID token validated by a NEW IdTokenValidator configured with the CONSOLE-CLIENT
    audience (never the API audience of the existing OidcVerifier — no verbatim reuse;
    its crypto/JWKS verification is shared only via internal extraction), checking:
    nonce, aud == console client id, azp when multiple audiences present
  → rotate session: new __Host-of_session cookie issued at login
    (Secure; HttpOnly; SameSite=Lax; Path=/; no Domain — the __Host- rules)
  → 302 to return — strict local allowlist of paths; rejects "//", encoded variants,
    and any absolute/off-site URL (INVALID_RETURN_URL)
```

- IdP = self-hosted, `[auth.oidc]` trust root (TOML-only). Console client registration
  lives in a **[NEW]** `[console]` TOML section — separate trust root from token
  verification.
- `groups` claim handling / `{iss}|{group}` namespacing reused from
  `principal_from_claims`.

### 6.3 Session store **[NEW — persistent, product-decided 2026-11-11]**

Sessions are **durable rows in the existing `EditStore` backend — both SQLite and
PostgreSQL** (product requirement, accepted: *改为持久化会话，正常重启后保持登录*).
A normal restart with the same DB and the same provisioned key preserves **unexpired,
unrevoked** sessions; revoked/expired sessions never resurrect. Cross-instance
session sharing is **not** promised automatically.

- Cookie value = 256-bit random opaque; the server stores **only a hash** of it (DB
  leak ≠ session theft).
- Row fields: `session_id_hash`, `principal_id`, encrypted identity snapshot (§6.6),
  `created_at`, `expires_at` (absolute), `idle_expires_at` (sliding, extended on use,
  capped by `expires_at`), `revoked_at`, a security-relevant `generation`, and a
  truncated `handle` for admin display/revocation. Local user-disabled state is a
  persisted per-request check — **[NEW]** if no disabled flag exists on `of_user`.
- Permissions are never cached on the session — scope + management grants compile
  per request from current bindings, so role/binding changes take effect on the next
  request and a revoked/disabled session is rejected immediately.
- Identity evidence age is bounded per ADR 0033: deadline =
  `min(token_expiry, issued_at+900s, verified_at+900s, absolute_expiry)` — expiry
  forces **reauthentication**, never silent renewal (see `check_session_time`).
- Expiry and encrypted-copy retention are distinct per ADR 0034. Cleanup does not
  claim exact-deadline erasure of WAL, old pages or backups.

### 6.4 Request authentication & CSRF

- Cookie present → hash lookup + revocation/expiry checks → **decrypt and validate the
  proposed §6.6 minimal identity snapshot** (groups+attrs) using the ops-held server
  encryption key → reconstruct `Principal` → fresh scope compile. `principal_id` alone
  is **insufficient** — group/attribute authorization needs the snapshot (exception accepted in ADR 0033; encrypted DTO/login/authorization integration still unimplemented and gated;
  nothing is implemented or accepted until the security review clears §6.6). The
  cookie-value hash and the snapshot are separate stored fields; the snapshot
  encryption key stays in the ops trust root, never in the request path.
- **A request carrying both bearer and session credentials is rejected**
  (`AUTH_AMBIGUOUS`) — no mixed-credential ambiguity.
- **Origin check + synchronizer CSRF** on *all* cookie-authenticated mutations —
  including business `POST /api/actions/*` and `logout`, not just admin routes. GET
  endpoints stay read-only; the only non-read GETs are the bounded login/callback flow.
- The CSRF token is not a stored raw value (a hash alone can't be returned repeatedly):
  it is **derived server-side as HMAC(server_key, session_id)**, verified in constant
  time; `GET /api/auth/session` returns it. Sensitive responses carry
  `Cache-Control: no-store`.
- Forged-context headers stay rejected; the list gains `x-of-impersonate`.

### 6.5 Dev-token gating

Unchanged: `DevVerifier` attaches only under `serve --dev`
(`DevMode::enable_insecure`). Console browser login is unavailable for dev flows; auth
routes 404 when `[console]` is absent.

### 6.6 Session identity snapshot — product decision taken; ADR 0033 adjudicated, implementation gated

**Product requirement (settled 2026-11-11, supersedes the earlier memory-only
preference): persistent sessions across normal restarts.** Within that requirement the
identity design's exception to the no-group-persistence rule is **adjudicated by
ADR 0033** (`principal.rs` — `of_user` is not a group directory):

- Store a **short-lived, encrypted, minimal principal snapshot** (groups + attrs needed
  for scope compile) on the session row — the departure from no-group-persistence is
  **adjudicated by ADR 0033** (independent review: acceptable in principle after
  corrections). Pure auth foundations are accepted in the phase verification artifacts.
  Bootstrap/file/store foundations and inert startup components now have scoped
  implementation evidence in `task_plan.md` and the B3*-VERIFICATION artifacts.
  Full browser login/callback, request authorization/coherent-read integration
  and remaining security/platform acceptance are still gated. In particular,
  B3i02's Windows HTTP gate remains failed/deferred; component passes do not
  clear it or the overall §6.6 security gate.
- **Independent snapshot encryption key**: provisioned/persisted by ops **outside the
  DB and the repo**, stable across restarts, with key-id + rotation policy. It is
  **separate** from the version/query signing key and from the CSRF derivation key.
  Missing/unknown key or decrypt failure → **fail closed: reauthenticate** — never
  silently generate a key or decode insecurely; the raw snapshot never leaks.
- **No raw JWT and no refresh token** is persisted (baseline — refresh flows are a
  later decision).
- Identity max-age is bounded; expiry forces reauthentication. Re-verifying an old
  JWT is **not** presented as refreshing IdP state; IdP-side group changes are not
  claimed immediate. Server role/binding changes take effect next request via fresh
  compile; disabled user / revoked session is effective immediately.

### 6.7 First-admin bootstrap **[NEW CLI]**

`ontoforge admin bootstrap --server-config FILE --principal-id "iss|sub"` — creates the
admin role + binding via the `scope_store` write path with audited `Actor`-style
attribution; refuses when an effective administrator already exists. This and
trust-root ceiling edits are the only CLI-only access operations (§5.2).

### 6.8 MCP authorization — product target only **[NEW — integration pending]**

Both modes are product-accepted requirements (CON-07). The official authorization
spec and independent second opinion have been reviewed; see
`13-MCP-AUTH-RESEARCH.md` and `13-MCP-AUTH-DISPOSITION.md`.
Preferred direction: external self-hosted AS plus ontoforge's local, revocable
resource authorization. Exact endpoints, token profile, consent integration and
client compatibility remain gated on candidate-AS capability tests.

- **Delegated user mode**: adding an MCP URL starts authorization discovery →
  browser login + consent. The URL alone grants nothing; the delegated grant is
  bounded by the user's current effective role/resource scope.
- **Unattended mode**: preauthorized **service principals** — distinct identities
  with independently assigned roles; never implicit admin, never a replayed human
  cookie.
- **Shared conditions**: same RBAC backend evaluation as REST (current bindings per
  request); revocable/expiring grants; no raw secret or long-lived token in URLs,
  logs or audit; MCP transport session id alone confers no access; writes still go
  through protected actions.
- Today the server accepts `Authorization: Bearer` only (`context.rs`) — everything
  above is **[NEW]**. Do not assume the browser session cookie is an MCP credential,
  and do not assume any OAuth authorization server exists yet.

---

## 7. Credential reference model & egress

### 7.1 Opaque alias `CredentialRef { id }`

Specs reference credentials by an **opaque ops-registered alias** — never by env var
name or file path in a public request:

```jsonc
"credentialRef": { "id": "wh-pg-url" }
// wire read-back (status object only):
"credentialRef": { "status": "configured" }    // | "unconfigured" | "unresolvable"
```

- Ops registers aliases in `[admin.credentials]` (trust-root TOML) mapping each alias to
  an existing `resolve_secret` env/file resolution — the mapping is ops-owned and never
  editable through the API.
- `GET /api/admin/credentials` enumerates **only aliases the caller is authorized to
  see** (unauthorized aliases are not enumerable — absent, not denied-listed).
- `credential.use` is a **joint (alias, consumer resource) check** — holding use on an
  alias for one resource does not let you bind it to another; it is never evaluated as
  two independently unioned selector sets.
- **No new generic secret table** (`of_admin_credential` storing material is rejected);
  aliases are metadata rows at most.

### 7.2 Structural secret rejection

- Request DTOs for metadata URL/DSN fields **reject** userinfo (`user:pass@host`) and
  secret-bearing query params; plaintext `password`/`token`/`secret` fields are rejected
  by the serde/DTO layer, not merely validated.
- Secrets resolve **server-side only** via `resolve_secret`, at apply/test/send time.

### 7.3 Egress policy **[NEW, ownership-neutral]**

`[admin.egress]` (ops-owned TOML): `allowed_schemes`, `allowed_hosts`/`allowed_cidrs`,
`deny_private_ranges` (default true), `ca_file`. The check lives in a **shared transport
egress module** — ownership-neutral, not engine-private — invoked at all checkpoints:

1. persist-time validation on create/update (`EGRESS_DENIED`);
2. `source.test` / `webhook.test` actions (re-check — policy may have changed);
3. inside the delivery/connect path **after DNS resolution on the concrete endpoint**:
   the resolved-and-allowed IP is **pinned through connect and TLS** (hostname
   validation still uses the configured name — no TLS-bypass), defeating DNS-rebind /
   connect-mismatch attacks; **redirects stay off** (`redirect::Policy::none()` — a 3xx
   is a classified retryable failure, never followed); every new connection re-runs the
   check (no "checked once at create" trust);
4. connection pool creation at apply time.

Protocol rules are **kind-specific** — a Postgres DSN's TLS/port rules are not HTTPS's.
`WebhookConfig::new`'s existing checks (scheme allowlist, no userinfo, no fragment) are
the floor.

### 7.4 Redaction contract

Errors/logs/audit carry: alias id, error code, request/command/audit ids. They never
carry: resolved value, URLs with userinfo, file contents, and the alias→env/path
mapping (never emitted to any caller).

---

## 8. Contract scenario list (regression targets for Phase 13 tests)

These are **design-authored scenarios**, not a scoring harness; each maps to the ROADMAP
success criteria in 13-01-PLAN.md. All are marked **pending implementation**.

| # | Criterion | Scenario |
|---|---|---|
| S-01 | CON-01 permission typing | A dotted management permission is accepted **only** in the new typed `Role.management` field; the same dotted name in business `Role.actions` remains rejected by `names.rs` well-formedness. |
| S-02 | CON-01 defaults | Role without `management` compiles with empty management grants — no implicit admin. |
| S-03 | CON-01 least privilege | `viewer`-equivalent own-data business grants never confer any management grant. |
| S-04 | CON-01 delegation | Delegated permission escalation via self role / group binding rejected in-tx (`DELEGATION_DENIED`) and under an authority-revision race (`AUTHORITY_CHANGED`). |
| S-05 | CON-01 lockout | An API change invalidating the last enabled DIRECT-principal recovery administrator → `ADMIN_LOCKOUT`; group-bound admins and empty roles never count as the anchor; the same change through the CLI recovery path is NOT blocked, and the CLI can recover from zero administrators. |
| S-06 | SC-5 idempotency | Same command identical replay → one durable command/audit + one committed internal effect (`replayed`); changed params → `COMMAND_ID_REUSED`; concurrent identical submissions collapse to one. External effects stay at-least-once. |
| S-07 | SC-5 CAS | Two `expectedRevision` writers on one resource: one success, one `REVISION_CONFLICT`. |
| S-08 | CON-02 secrecy | Canary secret absent from all response/error/log/audit output; unauthorized alias not enumerable. |
| S-09 | CON-02 egress | Allowed hostname resolving to a forbidden IP (rebind), redirect response, and connect-endpoint mismatch all blocked — for both PG and HTTP kinds. |
| S-10 | CON-03 ownership | Import racing a concurrent file edit, and a duplicate-authority config → reject (staged proposal blocked / `AMBIGUOUS_CONFIG` at startup). |
| S-11 | CON-03 restart | Restart with a broken desired spec: runtime rebuilds from persisted applied spec, then reports the failure — `health` stays a separate signal. |
| S-12 | CON-03 disable | After accepted disable, old enabled pool/config is not retained. |
| S-13 | CON-03 epoch | A stale runtime epoch's observation cannot mark anything `applied`. |
| S-14 | CON-04 login | Wrong-browser state, replayed callback, nonce/`azp` mismatch, and off-list/encoded return redirect all rejected. |
| S-15 | CON-04 credential | Request carrying both bearer and session cookie → `AUTH_AMBIGUOUS`. |
| S-16 | CON-04 CSRF | Missing/wrong `X-Of-Csrf` blocks management **and** business cookie-auth writes. |
| S-17 | CON-04 revocation | Logout/revoke/role-removal affect the next request; session group freshness bounded at 15 min → reauthentication. |
| S-18 | SC-1 surface | Unknown `/api/**` path is never captured by the static SPA fallback. |
| S-19 | SC-1 outbox retry | `ops.outbox.retry` racing lease/delivery state → rejected; only eligible failed/pending events are retryable (delivered replay is a separate future action). |
| S-20 | SC-1 dry-run | `validateOnly` emits no writes and no network probe. |
| S-21 | CON-04 session persistence | Create valid session → close/reopen same SQLite DB + same provisioned key → same browser cookie authenticates before expiry. |
| S-22 | CON-04 persistence/revocation | Revoke session → close/reopen → `401` (revoked sessions never resurrect); absolute and idle expiry across downtime → `401`. |
| S-23 | CON-04 binding freshness | Current role binding removed before or after restart → next request has no old privilege. |
| S-24 | CON-04 key failure | Unknown/missing snapshot encryption key → fail closed to reauthentication; no raw snapshot leakage, no silently generated key. |
| S-25 | CON-04 backend parity | File-backed SQLite and PostgreSQL expose the same public session contract (same create/auth/revoke/expiry semantics). |
| S-26 | CON-04 store distinction | Session rows are a NEW session store, not `of_user`: metadata-only `of_user` is never treated as a session or group directory. |
| S-27 | CON-01 local group lifecycle | Create local group → add user → bind existing role → the user's next request has that role's effective grants. |
| S-28 | CON-01 membership removal | Remove local membership while the same persistent session remains → next request loses that group's grants; direct and other-group grants retained. |
| S-29 | CON-01 identity stability | Local and external groups sharing a display name must not alias; renaming a local group does not change its role bindings. |
| S-30 | CON-01 self-escalation | Ordinary manager adds self to a privileged group → denied before commit; no success audit row. |
| S-31 | CON-01 group persistence | Persist/reopen SQLite preserves group/membership/bindings; PostgreSQL honors the same public contract. |
| S-32 | CON-01 external read-only | Editing external-group membership through the local management path → rejected. |
| S-33 | CON-07 delegated flow | Supported MCP client adding URL initiates auth discovery + user consent; URL alone confers no access. |
| S-34 | CON-07 grant ceiling | Delegated grant cannot exceed the user's current effective role/resource scope. |
| S-35 | CON-07 service principal | Unattended service principal grants are isolated from human admin sessions; denied when the required role is absent. |
| S-36 | CON-07 current bindings | Local role/group removal → the same existing token loses relevant access on the next protected request (unrelated grants retained). |
| S-37 | CON-07 revocation | Revoked/expired agent grant → rejected (mechanism pending design). |
| S-38 | CON-07 secrecy | Tokens/secrets absent from URL/log/audit responses; MCP transport session id alone is insufficient. |
| S-39 | CON-07 credential separation | Browser session cookie cannot be replayed as an MCP credential. |

---

## 9. Open decisions & pending gates

1. **Identity persistence ADR (blocking)** — session persistence itself is a settled
   product requirement (§6.6), but the encrypted principal snapshot remains a
   **accepted by ADR 0033**; remaining blockers before auth enablement are
   crypto/key lifecycle, store, ID-token validation, CSRF and coherent-read
   consistency tests (see ADR 0033: coherent read boundary, trusted-clock
   assumptions, upstream IdP propagation delay). Not a blanket A5 approval.
2. **Migration numbering** — admin schema is designed as one additive migration; the
   concrete number is checked against the migrations dir at implementation (no fixed
   `0007` claim here).
3. **Audit retention** — `of_admin_audit` is append-only; retention/purge deferred to
   Phase 17.
4. **Multi-node** — single active `serve` process in v2 (lease-fenced); horizontal
   serving deferred.
5. **Delivered-event replay** — outbox retry covers eligible failed/pending events only;
   replay of delivered events is a separate future action (no exactly-once promise).

---

## 10. Non-goals (explicit)

- No generic CRUD on control-plane tables outside Management Actions.
- No credential material — or env names/file paths — in the UI, API, audit, or logs.
- No public registration; no anonymous admin surface.
- No management of the control-plane's own `[store]`.
- No bidirectional file↔managed sync; export is a snapshot, not authority.
- No force/rationale override for destructive deletes — explicit migrations are
  separately designed.
- No modifications to historical/dated evidence files (second-opinion prompts, archived
  summaries) — they stay immutable snapshots.
