# B3n01 Independent Opinion Disposition

Status: accepted — owner selected explicit endpoint-origin trust and configured JWKS authority.
No implementation/interface locked. Research:../../research/b3n01-provider-metadata-research.md.
Continuation:quick261118-wsr CONTEXT. Prior B3m02 remains accepted.

## Independence and readback

Parent initial judgment saved after complete primary research, before fresh CLI
--model swe-2-high. Only requirements/state/constraints/verified facts supplied.
Exit0, empty stderr, exported SWE-2 High/swe-2-high, zero tool calls, prompt hash and
423 unchanged source hashes verified. Parent read ALL110 opinion lines in two reads.
Raw records:.tmp-b3n-provider-metadata/swe2-* and parent-initial-judgment.md.
Research native complete/readback was evidence:none_declared, not artifact-verified.

## Agreement and engineering refinement

Next useful direction is bounded, pure discovery admission; transport/source proof,
cache lifecycle, exchange and routes remain separate. Exact issuer comparison,
strict metadata types/defaults, no algorithm fallback, bounded payload, static
diagnostics and public-interface tests align.

S256: require advertised support by default; explicit operator deployment knowledge
may cover omitted advertisement, not contradictory/invalid metadata or plain fallback.
Both support that direction; no new owner question for it.
Pure metadata and TOML DTOs need not land together. Follow existing engine-reference/
auth-assembly dependency direction; no engine dependency on auth-owned SigningAlgorithms.
Keep one console registration for the present slice; no multi-provider product expansion.

## Corrections / scope constraints, not owner choices

- Private construction plus matching issuer strings cannot authenticate document
  provenance. The opinion's early claim to satisfy the key-source contract by type
  exceeds what its own later testing limitation permits. Future trusted transport
  must establish source/TLS before any endpoint or key source is used.
- Frozen contract6.2 places IdP trust in auth.oidc and separate console CLIENT
  registration in console. An independently trusted console issuer outside that
  registry would expand scope; it is not silently adopted here. Namespace assembly
  must remain consistent with the shared trusted issuer set, not an arbitrary bool.
- Client audience is client_id; no separate override that changes its meaning.
- Compare issuer AFTER JSON unescaping. Escaped and literal spellings of the same
  decoded string must match; the proposed test rejecting that pair is incorrect.
- Trailing-slash issuer is valid. Preserve configured literal identity and use the
  separate Discovery URL rule; do not reject it merely to invent one canonical form.
- Required signing-alg metadata includes RS256 per Discovery. Nonempty intersection
  alone is not complete validation of that requirement.
- Server-supported auth methods do not select a client's registered method.
  Use the registered selection (basic default where applicable), verify compatibility;
  do not silently change to post because only post is advertised. No auto probing.
- Local no-fragment rules for all endpoint fields can be an application restriction,
  but do not call every field's restriction an explicit Discovery MUST.
- Unknown extension handling does not justify unlimited JSON recursion/resource use.
- A future fetcher is not inherently untestable without listeners; pure tests simply
  cannot supply actual transport/Windows acceptance. No startup-failure choice yet.

## Owner choice 1: cross-origin authorization/token endpoints

Parent: issuer origin permitted by default; other authorization/token endpoint
origins require explicit operator trust. Validated discovery still supplies paths.
SWE-2: accept cross-origin HTTPS endpoints from validated discovery; destination
restrictions belong to future egress policy, without a separate origin trust gate.

Concrete case: issuer=https://idp.example, metadata token endpoint=
https://tokens.example/exchange, no explicit trust for tokens.example.
Parent rejects admission until configured; SWE-2 admits metadata, with actual
network use still subject to future egress checks. Both require authenticated
discovery, HTTPS and transport protections; same-origin checks do not prove DNS safety.
Recommendation: explicit trust. Cost: legitimate cross-host deployments need extra
configuration. This is an application trust choice, not an OIDC same-host MUST.

## Owner choice 2: configured versus discovered JWKS address

Parent: existing operator-configured JWKS address remains authoritative; discovered
address must match the effective configured request target, otherwise reject.
SWE-2: construct console cache from discovered jwks_uri, even when it differs from
the existing API issuer's configured URI.

Concrete case: TOML=https://idp.example/keys-a, discovery=https://idp.example/keys-b.
Parent rejects provider admission until configuration is reconciled; SWE-2 uses
keys-b for console verification (API may keep keys-a).
Recommendation: retain configured authority. This pins the address, NOT key values;
normal rotation within the existing JWKS endpoint remains supported. Cost: endpoint
migration or intentional mirrors need explicit operator reconciliation.

## Owner decisions

User selected "显式信任（推荐）" for authorization/token endpoint origins and
"固定配置地址（推荐）" for JWKS address authority. Both parent recommendations
above are accepted. Do not ask these choices again or infer permission for discovery
to add trusted origins/change the key-source address.

Next: refine the bounded pure interface/public-seam TDD plan in the main session.
No N1 source edits, dependency changes, HTTP/browser/A5 acceptance or route activation.
