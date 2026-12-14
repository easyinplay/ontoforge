# B3n08: Pure discovery address selection

Research inputs: `../../research/b3n08-discovery-runtime-local-facts.md`,
the earlier OAuth2 Proxy and Argo CD review, curl
[name resolve documentation](https://everything.curl.dev/usingcurl/connections/name.html),
and GitLab [outbound URL blocker](https://gitlab.com/gitlab-org/gitlab/-/blob/master/gems/gitlab-http/lib/gitlab/http_v2/url_blocker.rb).
Do not infer exact algorithm equivalence among comparables.

Independent SWE-2 High export `.tmp-b3n08-runtime/swe2-session.json`
(zero tool calls) agreed on DNS intersection, mixed-answer filtering and
lazy discovery. The first slice does not do network lookup or failover.
Use operator order for deterministic preference rather than DNS result order;
do not log rejected address values. Preserve prior exact pin checks.

Implement one pure public policy method taking already-resolved candidate
IPs and returning one checked pin. DNS-name issuers choose the first
eligible configured IP present in those candidates; missing/empty/no match
reject. IP-literal issuers use their literal, subject to exact approval
and existing port and safety checks, ignoring supplied DNS candidates.
Do not make the selected pin bypassable by the result. No dependencies,
startup, cache, credential, routes, resolver, CA or fetch changes.

Test the public configured-policy seam first, then locked/offline tests,
fmt, Clippy and rustdoc. Next slice: a bounded OS resolver adapter; later a
lazy provider owner. No warmup or shared bearer cell in this slice.
