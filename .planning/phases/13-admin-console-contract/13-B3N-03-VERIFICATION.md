# B3n03 Pinned Discovery: Offline Verification

Standalone adapter delivered per quick261119-321 PLAN and the owner decision in
13-B3N-03-DISPOSITION.md. The caller must provide an explicit, issuer-scoped
operator approval list. The adapter binds one admitted IP to the configured
issuer URL and keeps that URL's TLS name and effective port. It does not
perform independent DNS resolution or create an alternate unpinned path.
The dedicated client disables proxies, redirects, application retries and
response decompression. Admission checks status, media type and the streamed
64 KiB limit before passing bytes to the existing policy.

- Parent reran 5 public pin tests, 3 synthetic response tests and 19 auth
  regressions. Worker also ran 4 engine config regressions, locked/offline
  build, format, Clippy and rustdoc checks. All scoped checks passed.
- Parent reconciled the public test-source hashes for compiler RED and GREEN
  and verified all 431 live source paths, with 428 baseline paths unchanged.
  Logs and manifests: `.tmp-b3n03-discovery/worker/`.
- The parent reviewed the bounded code; GSD verify/progress initialized, with
  broad Phase 13 verification still missing. Native ralph-loop and full UAT
  were not run. These results are not a full delivery or transport gate.

No request or listener was run. Actual peer pinning, TLS trust/name checks,
and redirect refusal still require a local TLS fixture before runtime use.
No TOML approval provisioning, custom CA, shared egress, startup or login
wiring was added. Windows B3i02 remains failed/deferred.
