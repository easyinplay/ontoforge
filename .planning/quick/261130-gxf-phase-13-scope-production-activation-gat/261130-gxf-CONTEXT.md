# Quick Task 261130-gxf: Phase 13 scope the production activation gate - Context

**Gathered:** 2026-11-30
**Status:** Ready for planning

<domain>
## Task Boundary

Decompose the production activation gate from `13-B3N-STARTUP-HTTP-BOUNDARY.md`
step 3 into an ordered prerequisite list with dependency annotations and
acceptance criteria. This is a scoping deliverable — no implementation plan, no
route changes, no code edits beyond the scoping document itself, no commits.

</domain>

<decisions>
## Implementation Decisions

### Output shape
- Ordered prerequisite list + dependency graph. Each item carries: what it
  requires, what it depends on, whether it can parallelize with siblings, and
  its acceptance standard. No implementation plan for any single item.

### Handler form
- New production handler inside the Host, reusing the typed composer and
  runtime. The test adapter stays test-only; the two paths evolve independently
  so fixture semantics never leak into production.

### Claude's Discretion
- How fine-grained the decomposition is (per-condition vs grouped).
- Which items are already partially satisfied by existing evidence (e.g. dev
  404 behavior is covered by current Host startup tests; session revocation
  primitives exist in `browser_sessions`).
- Ordering rationale presentation.

</decisions>

<specifics>
## Specific Ideas

Boundary document step 3 enumerates: absent-Console/dev 404 behavior validation,
production trust and key readiness, security review, mixed-credential rejection,
Origin/CSRF enforcement on every cookie-authenticated mutation, fresh
authorization with session revocation/expiry checks. Contract §6.4 adds:
cookie hash lookup + snapshot decrypt + fresh scope compile per request,
AUTH_AMBIGUOUS for mixed credentials, HMAC-derived CSRF synchronizer token,
no-store on sensitive responses, forged-context header rejection.

</specifics>

<canonical_refs>
## Canonical References

- `.planning/phases/13-admin-console-contract/13-B3N-STARTUP-HTTP-BOUNDARY.md` — recommended order step 3, activation gate
- `.planning/phases/13-admin-console-contract/13-01-CONTRACT.md` — §6.2 login flow, §6.3 session store, §6.4 request authentication & CSRF, §6.6 identity snapshot
- `.planning/adr/0033-persistent-browser-session-identity.md` — evidence age bounds
- `.planning/adr/0034-session-evidence-expiry-and-retention.md` — retention distinction

</canonical_refs>
