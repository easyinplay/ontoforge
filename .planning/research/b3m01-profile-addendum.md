# B3m01 Profile Facts Supplement

Read directly from public official URLs after the independent opinion; no
repository content was sent. This supplements, not rewrites, the hashed research.

- OIDC Core current §2 defines issuer as HTTPS URL with scheme/host, optional
  port/path, and no query/fragment. Subject MUST NOT exceed255 ASCII characters;
  it is case-sensitive. Source:https://openid.net/specs/openid-connect-core-1_0.html
- RFC9068 §2.1 registers application/at+jwt for access tokens and requires that
  profile's JWT typ. The recommended abbreviated spelling is at+jwt.
  Source:https://www.rfc-editor.org/rfc/rfc9068.txt

Application choice: reject these explicit access-token typ markers in the
console ID-token profile, while not requiring a custom ID-token typ. Missing,
ordinary JWT, or other opaque typ does not itself prove ID-token purpose.
Nonce/client audience/authorized-party checks and trusted token-response
provenance remain required. This is a targeted purpose check, not a claim that
RFC9068 prescribes an ID-token validation algorithm.

Native research completion returned evidence:none_declared. The parent checked
actual source text; no automatic evidence verification or runtime check is implied.
