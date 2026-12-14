---
status: complete
completed: 2026-12-02
---

# 261202-u6w — P-05 slice 1: cookie request-authentication composition core (offline)

## Outcome

Accepted after independent review (APPROVE with one HIGH resolved by owner
decision) and lead verification. The session-aware authentication composition
is live through the existing `context_from_headers` consumption points — no
route registration was needed or made. Cookie authentication now exists on the
business REST surface for hosts with session infrastructure.

## Delivered

- `cookie_auth.rs` (new): `select_carrier` extraction adapter over
  `select_request_credentials`, `authenticate_cookie` decision flow consuming
  `session_decision` (one coherent read per the adjudication), disabled
  enforcement (compose-401-first, fire-and-log revocation, return regardless —
  D-04 piecemeal semantics), variant-blind error collapse to 401 per M-17.
- `context.rs`: `build` body moved verbatim into crate-private `build_bearer`;
  `context_from_headers` is now a dispatcher — forged-context first, then
  carrier selection: Absent→401, Malformed/TooLarge→400, Ambiguous→403
  `AUTH_AMBIGUOUS` (first new wire string), Authorization→bearer path,
  SessionCookie→cookie path.
- **MCP gate (owner-locked 2026-12-02)**: the cookie leg on the `mcp` api_name
  fails closed as 401 — contract §6.8 honored in the interim; harmonization
  adjudication deferred as planned. TDD evidence: RED captured on ungated code
  (exit 101, 1 failed), GREEN after implementation.
- 33-test evidence matrix covering dispatch/extraction (A), bearer regression
  floor (B), cookie positives including frozen-groups-live-bindings and
  binding-removal freshness (C), negatives (D), disabled enforcement including
  piecemeal no-cascade and revocation-failure resilience (E), host-shape
  non-enumeration (F), structural pins (G), MCP gate (M-1).

## D-03 resolution (owner ratification required at follow-up review)

> **D-03 resolution (this slice): bearers do not map to `of_user`; the
> bearer-side per-request disabled check does not activate.** Enforcement of
> D-01 covers exactly two of its three points in the activation scope: login
> issuance (P-03/P-05 wiring) and per session-authenticated request (this
> slice). The bearer surface — machine/API automation — is unaffected by the
> user-disabled feature in this phase. The conditional in the owner lock ("if
> bearers map to users") evaluates **false** under the as-built architecture:
> no production path creates or reads `of_user` rows for bearer principals,
> and creating that mapping is a feature (login-time bookkeeping, write-rate
> control, failure-mode adjudication, evidence matrix) not a wiring detail.

## Reviewer findings disposition

- HIGH: MCP silent activation — RESOLVED by owner decision, gate implemented
  and tested (M-1).
- MEDIUMs carried forward as honest notes: bearer edge-case drift through the
  selector (non-visible-ASCII/empty Authorization now 400 vs previously 401 —
  deliberate extraction hardening pinned by A-5/A-8); E-5/D-5/D-8 test rows
  weaker than their names but compensated by the variant-blind collapse
  architecture (15-line auditable); dead public `build()` surface noted for
  future cleanup; idle-window extension on disabled use is harmless (every
  use 401s anyway); `eprintln` unrate-limited but payload-free and bounded by
  revocation-on-first-use.

## Deferral inventory (unchanged from plan, nothing dropped)

M-16/M-17 HTTP-form evidence and the E-03 valid-cookie flip, S-15/S-21/S-22/
S-23/S-24/S-25 in HTTP form, PG parity of composition tests, D-01 point 2
login-issuance enforcement + record_login wiring (P-03-window slice), D-03
owner ratification, MCP harmonization adjudication — all require real
listeners or later tracks. B3i02 root-cause investigation is in flight
independently.

## Boundaries held

Zero route registration, zero login-surface edits, zero storage/auth diffs,
no record_login wiring, no bearer-side of_user wiring, no CSRF/impersonate
introductions. Evidence: `.tmp-261202-p05/evidence-report.md`; lead rerun
33/33 + lib 96/96 + fmt/clippy clean. No commits.
