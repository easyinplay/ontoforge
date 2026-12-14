# B3c: Bounded in-memory identity evidence

Status: implemented and lead-accepted 2026-11-13; evidence:
`B3c-VERIFICATION.md`. Public seam selected under user instruction to progress autonomously.
ADR 0033 governs; no new architecture decision in this slice.

## Scope

An in-memory capture of the minimal identity evidence that a later encrypted
session DTO will serialize. This slice is a validated, bounded Rust value —
**no serialization, no crypto, no persistence, no login/auth enablement**. The
encoded/ciphertext size bound remains mandatory before crypto enablement and is
NOT defined here; the capture limits below bound the logical in-memory
payload only.

## Interface

New public module `ontoforge_auth::session_identity` (re-exported via
`pub mod session_identity;` in `lib.rs`).

```rust
pub struct IdentityEvidenceTimes {
    pub issued_at: i64,
    pub verified_at: i64,
    pub token_expires_at: i64,
}
// derive Copy, Clone, Debug, PartialEq, Eq

impl SessionIdentityEvidence {
    pub fn capture(
        principal: Principal,
        timeline: &SessionTimeline,
        policy_fingerprint: [u8; 32],
        now: i64,
    ) -> Result<Self, IdentityEvidenceError>;

    pub fn principal(&self) -> &Principal;
    pub fn times(&self) -> IdentityEvidenceTimes;
    pub fn policy_fingerprint(&self) -> &[u8; 32];
    pub fn format_version(&self) -> u8; // fixed literal 1
}
```

- `SessionIdentityEvidence` privately owns: `principal`, `times`,
  `policy_fingerprint`. No raw claims, tokens, effective roles, local
  Membership or DelegatedGrant.
- No `Clone`, no `Serialize`/`Deserialize`, no `Display`. Constant redacted
  `Debug`, e.g. `SessionIdentityEvidence([redacted])` — never contains
  identity, times or fingerprint material.
- `format_version() == 1` is an explicit future-DTO version marker, NOT a
  finalized byte serialization.

## Errors

Closed `thiserror` enum (repo style), static messages, no input values:

`InvalidIdentity`, `InvalidAttributes`, `TooLarge`, `InvalidTimeline`.

## Behavior

1. **Temporal gate first**: `capture` calls the existing
   `check_session_time(timeline, now)`; any `SessionTimeError` maps to
   `InvalidTimeline`. No issuance/verification renewal; the snapshot accessor
   does not prove validity at later use.
2. **Identity preflight**: issuer nonempty; subject nonempty; issuer must not
   contain `|` (subject MAY contain `|` and round-trips verbatim). Recomputed
   `PrincipalId::new(issuer, subject)` must equal `principal.id`. No
   normalization.
3. **External groups** retained verbatim including issuer qualification
   (`"iss|group"`); no LocalGroup resolution, no grants.
4. **Attributes**: exactly the existing mapped types —
   `AttrValue::Null`, `Scalar::{String,Int,Bool}`, homogeneous String list,
   homogeneous Int list, empty list. Reject `Double` (finite or NaN), Bool
   lists, mixed lists, and any non-scalar/mixed combination →
   `InvalidAttributes`. Does not expand generic `Attrs` or claim mappings.

## Capture limits (logical in-memory payload bound)

Public documented constants:

| Limit | Bound |
|---|---|
| issuer / subject / group / string-value UTF-8 bytes | ≤ 4096 each |
| attribute name UTF-8 bytes | 1..=256 |
| external_groups count | ≤ 1024 |
| attrs count | ≤ 128 |
| list element count | ≤ 1024 |
| aggregate payload | ≤ 65536 bytes |

Aggregate = UTF-8 byte counts of issuer + subject + all group strings +
attribute names + scalar/string-list text, plus 8 bytes per integer and 1 per
boolean; Null and empty list contribute zero. The derived `principal.id` and
fixed metadata are NOT counted.

Enforcement order: check collection counts and the streaming
checked-subtraction remaining budget BEFORE cloning or temporary allocation
(`capture` takes the principal by value and preserves it; canonical id
reconstruction only after individual/aggregate bounds pass). Attr count uses
capped iteration (`attrs.iter()` has no `len()`).

## Non-goals

Serialization/ciphertext format, encryption, storage, login/session routes,
refresh, `LocalGroup`/`Membership`/`DelegatedGrant` integration, new auth
rules. Global invariants across sessions are out of scope.
