# Merge, CI and deferral comparables (D1, D2, D3)

Researched 2026-12-12 from public sources only. No repository code was read
for this report. Nothing here is staged or committed.

Provenance marks:

- `[page-raw]`: I fetched the text myself (GitHub API raw file, or full-text
  extraction) and read the quoted lines.
- `[page-extract]`: I fetched the page, but the quotes reached me through
  model-mediated extraction that may have covered only part of a long page.
  Wording is as returned.
- `[snippet]`: seen only in a search-result snippet; the page was not opened.

Decisions covered:

- D1: merge an inert opt-in, security-sensitive subsystem incrementally, or
  hold until milestone acceptance.
- D2: CI evidence route for ignored end-to-end tests (PostgreSQL binaries,
  burn-in before the job becomes required).
- D3: record a scenario whose management half is blocked on routes that do
  not exist yet, without inventing routes or silently waiving.

## D1. Merge an inert opt-in subsystem incrementally, or hold until milestone acceptance

- [page-raw] Trunk-Based Development, introduction
  (https://trunkbaseddevelopment.com/): Continuous Integration requires that
  "all team members commit to trunk at least once every 24 hours. This
  ensures the codebase is always releasable on demand".
- [page-extract] Trunk-Based Development, short-lived branches
  (https://trunkbaseddevelopment.com/short-lived-feature-branches/): "Simply
  put, the branch should only last a couple of days." "Any longer than two
  days, and there is a risk of the branch becoming a long-lived feature
  branch".
- [page-raw] Trunk-Based Development, feature flags
  (https://trunkbaseddevelopment.com/feature-flags/): "It is important to
  have CI guard your reasonable expected permutations of flags." On flag
  debt: "Maybe add them to the project's readme with a "review for delete"
  date."
- [page-extract] Google eng practices, small CLs
  (https://google.github.io/eng-practices/review/developer/small-cls.html):
  "100 lines is usually a reasonable size for a CL, and 1000 lines is usually
  too large"; small CLs are "Reviewed more quickly", cause "Less wasted work
  if they are rejected" and are "Simpler to roll back".
- [page-raw] GitLab development docs, feature flags
  (https://docs.gitlab.com/development/feature_flags/):
  - "When the feature implementation is delivered over multiple merge
    requests": create the flag "disabled by default, in the first merge
    request which uses the flag", then "Submit incremental changes via one or
    more merge requests, ensuring that any new code added can only be reached
    if the feature flag is enabled."
  - The `wip` flag type "allows merging all the changes to the main branch
    without actually using the feature yet"; "`default_enabled`: Must not be
    set to true"; "Maximum Lifespan: 4 months after it's merged into the
    default branch".
  - "As long as the feature flag exists in the codebase, both states should
    be fully functional (when the feature is on and off)."
  - Changelog: "Any change behind a feature flag disabled by default should
    not have a changelog entry", except "If the feature contains any database
    migrations, it should include a changelog entry for the database
    changes."
  - Tests: "When using the testing environment, all feature flags are enabled
    by default." (unit specs run flag-on code); "feature flags are not
    enabled by default in end-to-end tests."
  - Status: "The issue description should be updated with the feature flag
    name and whether it is defaulted on or off".
- [page-extract] GitLab documentation guide
  (https://docs.gitlab.com/development/documentation/feature_flags/): a
  feature must be documented "Before a feature flag is enabled for all
  customers"; version-history note "Introduced in GitLab X.X with a feature
  flag named `flag_name`. Disabled by default."; body note "This feature is
  available for testing, but not ready for production use."
- [snippet] GitLab admin docs, v17.5
  (https://docs.gitlab.com/17.5/administration/feature_flags): rollout is
  "1. The feature starts disabled by default. 2. The feature becomes enabled
  by default. 3. The feature flag is removed."; "Data corruption, stability
  degradation, performance degradation, and security issues may occur if you
  enable a feature that's disabled by default."; such features "are not
  recommended for use in a production environment".
- [page-extract] Martin Fowler, FeatureToggles
  (https://martinfowler.com/articles/feature-toggles.html): "Release Toggles
  allow incomplete and un-tested codepaths to be shipped to production as
  latent code"; "They should generally not stick around much longer than a
  week or two"; "we must perform test our artifact in both states: with the
  toggle flipped On and flipped Off".
- [page-raw] Kubernetes release phases
  (https://github.com/kubernetes/sig-release/blob/master/releases/release_phases.md):
  "Enhancements that are partially implemented and/or lack sufficient tests
  may be considered for pruning beginning after Code Freeze", by "Moving a
  new API or field behind an Alpha Enhancements gate" or "Reverting commits
  or deleting code". Incomplete work is gated after landing, not withheld
  from trunk.
- [page-raw] Kubernetes production readiness
  (https://github.com/kubernetes/community/blob/master/sig-architecture/production-readiness.md):
  features must be able to "be disabled or rolled back in the event they
  cause increased failures in production".
- [snippet] KEP-3136
  (https://github.com/kubernetes/enhancements/blob/master/keps/sig-architecture/3136-beta-apis-off-by-default/README.md):
  "It is currently alpha=off-by-default, beta=on-by-default,
  stable=locked-to-on."
- [snippet] Grafana feature toggles
  (https://grafana.com/docs/grafana/next/setup-grafana/configure-grafana/feature-toggles/):
  development toggles "require explicitly setting Grafana's app mode to
  'development'".

Synthesis (mine, not a source claim): the sources converge on merging
incomplete work early behind a default-off switch, with guardrails, and none
recommends holding a merge until a milestone closes. The guardrails are:

1. Each PR leaves trunk green, and new code is reachable only when the switch
   is on.
2. CI proves both states, on and off.
3. The migrations get a changelog entry even though the feature is off.
4. Operator docs mark the feature disabled by default and not for
   production, and record its status.
5. An expiry date is recorded (GitLab: 4 months for `wip`; Fowler: a week or
   two) and the remaining scope stays open.

For a change of roughly 200 files, Google's size guidance argues for
splitting it into several PRs.

## D2. CI evidence route for ignored end-to-end tests

Cargo and cache:

- [page-extract] `cargo fetch`
  (https://doc.rust-lang.org/cargo/commands/cargo-fetch.html): "If a
  Cargo.lock file is available, this command will ensure that all of the git
  dependencies and/or registry dependencies are downloaded and locally
  available. Subsequent Cargo commands will be able to run offline after a
  cargo fetch unless the lock file changes." "If --target is not specified,
  then all target dependencies are fetched." `--locked` errors when the lock
  file is missing or "Cargo attempted to change the lock file"; "It may be
  used in environments where deterministic builds are desired, such as in CI
  pipelines." `--offline`: "Beware that this may result in different
  dependency resolution than online mode."
- [page-raw] rust-cache README (https://github.com/Swatinem/rust-cache): it
  removes "Dependencies that are no longer used", "Incremental build
  artifacts" and "Any build artifacts with an mtime older than one week"
  before saving; "The ~/.cargo/registry/src directory is not cached"; the key
  covers the job id, the rustc hash, some compiler environment variables,
  `Cargo.lock`, `Cargo.toml`, rust-toolchain files and `.cargo/config.toml`;
  "The action will try to restore from a previous Cargo.lock version as well,
  so lockfile updates should only re-build changed dependencies."; caches are
  "limited to 10 GB in total and exceeding that limit will cause eviction of
  older caches"; it sets `CARGO_INCREMENTAL=0`. [page-extract] It caches
  `~/.cargo` and `./target`; `cache-on-failure` defaults to false.
  Correction to my earlier message: a dependency change does not force a full
  cache miss; the action falls back to the previous lockfile's cache.

Runner images (READMEs on `main`, fetched 2026-12-12), all [page-raw]:

- https://github.com/actions/runner-images/blob/main/images/ubuntu/Ubuntu2404-Readme.md:
  "PostgreSQL 16.16", "PostgreSQL service is disabled by default.", "OpenSSL
  3.0.13-0ubuntu3.16".
- https://github.com/actions/runner-images/blob/main/images/ubuntu/Ubuntu2604-Readme.md:
  "PostgreSQL 18.7", "OpenSSL 3.5.5-1ubuntu3.7".
- https://github.com/actions/runner-images/blob/main/images/windows/Windows2025-Readme.md:
  ServiceName `postgresql-x64-17`, Version 17.12, ServiceStartType Disabled,
  `PGBIN=C:\Program Files\PostgreSQL\17\bin`, `PGROOT=C:\Program
  Files\PostgreSQL\17`, "OpenSSL 3.6.5", "Python 3.12.10".
- https://github.com/actions/runner-images (README): `ubuntu-latest` is
  listed for Ubuntu 26.04, not 24.04; "To avoid unwanted migration, users can
  specify a specific OS version in the yaml file"; "Images are updated on a
  weekly cadence."
- https://github.com/actions/runner-images/blob/main/images/ubuntu/scripts/build/install-postgresql.sh:
  installs from the PGDG apt repository with `apt-get install
  postgresql-$toolset_version`, then `systemctl disable postgresql.service`
  (a no-service install path).
- https://github.com/actions/runner-images/blob/main/images/windows/scripts/build/Install-PostgreSQL.ps1:
  installs the EDB package
  `https://get.enterprisedb.com/postgresql/postgresql-$majorVersion.$minorVersion-$patchVersion-windows-x64.exe`
  (first 40 lines read).
- [snippet] Tagged README copies show Ubuntu 24.04 PostgreSQL moving from
  16.14 to 16.15 to 16.16 across image versions, so preinstalled binaries are
  not version-pinned.

GitHub Actions semantics:

- [page-extract] Workflow syntax
  (https://docs.github.com/en/actions/writing-workflows/workflow-syntax-for-github-actions):
  job-level `timeout-minutes` "Default: 360"; job-level `continue-on-error`:
  "Set to `true` to allow a workflow run to pass when this job fails.";
  `strategy.fail-fast`: "This property defaults to `true`."
- [page-extract] Troubleshooting required status checks
  (https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/defining-the-mergeability-of-pull-requests/troubleshooting-required-status-checks):
  a workflow skipped by path, branch or commit-message filtering leaves
  checks "in a "Pending" state and block merging" ("Avoid requiring workflows
  that can be skipped."); "A job is skipped by a conditional" gives "The job
  reports "Success""; for dependent jobs "Use `always()` with `needs` for
  required checks that depend on other jobs."; checks from a
  `workflow_dispatch` run "do not satisfy a required status check in a branch
  ruleset" (qualifying events: push, pull_request, pull_request_review,
  pull_request_target, deployment, deployment_status). [snippet] The
  enterprise pages add: "You should not use path or branch filtering to skip
  workflow runs if the workflow is required to pass before merging."
- [page-extract] Events reference
  (https://docs.github.com/en/actions/writing-workflows/choosing-when-your-workflow-runs/events-that-trigger-workflows):
  `workflow_dispatch` "will only trigger a workflow run if the workflow file
  exists on the default branch"; "Once a workflow has run at least once, you
  can dispatch it against any branch or tag".

Burn-in precedents:

- [page-raw] KEP template
  (https://github.com/kubernetes/enhancements/blob/master/keps/NNNN-kep-template/README.md),
  stable checklist: "(R) Minimum Two Week Window for GA e2e tests to prove
  flake free".
- [page-extract] Kubernetes flaky tests
  (https://github.com/kubernetes/community/blob/master/contributors/devel/sig-testing/flaky-tests.md):
  "The majority of release-blocking and merge-blocking suites avoid these
  jobs unless they're proven to be non-flaky."; "Test jobs must not
  automatically retry on test failures."; "Tests need to be tolerant of other
  tests running concurrently, resource contention, and things taking longer
  than expected."; "Do not expect actions to happen instantaneously or after
  a fixed delay".
- [snippet] SIG Testing announcement
  (https://groups.google.com/a/kubernetes.io/g/dev/c/wyyXD1aKUKE): a
  beta-features end-to-end job was moved from release-informing to
  release-blocking; the jobs are described as "reliable option variations on
  the same core".

False-green and loopback:

- [page-raw] libtest pretty formatter
  (https://github.com/rust-lang/rust/blob/master/library/test/src/formatters/pretty.rs):
  prints `running {test_count} tests` for any count. The exit status when
  zero tests match was not verified.
- [page-extract] `pg_config`
  (https://www.postgresql.org/docs/current/app-pgconfig.html): `--bindir`
  "Print the location of user executables."
- [snippet] actions/runner-images#9401
  (https://github.com/actions/runner-images/issues/9401): a maintainer writes
  "we do not support ipv6 for both inbound or outbound ways" (Windows Server
  2022; loopback scope not stated). grafana/k6#1109
  (https://github.com/grafana/k6/issues/1109): a client resolved localhost to
  IPv6 while the server listened on IPv4 only.
- [snippet, third-party] On Debian and Ubuntu the server binaries live only
  in `/usr/lib/postgresql/<major>/bin` and are not on `PATH`
  (https://serverfault.com/questions/773215/postgresql-installation-under-debian).
- [snippet] PostgreSQL on Windows
  (https://www.postgresql.org/message-id/ma7q2h$2vt$1@ger.gmane.org, 2015):
  "Execution of PostgreSQL by a user with administrative permissions is not
  permitted." when the restricted-token re-exec fails.

Synthesis (mine, not a source claim):

1. `--locked --offline` becomes reliable when a network step runs first:
   `cargo fetch --locked`, which fetches every target. rust-cache is an
   optimization, not a source of dependencies.
2. Both images already ship PostgreSQL server binaries and OpenSSL, so no
   service, container or download is needed. They are not pinned: the label
   fixes the major version, the minor version moves with weekly image
   updates, and `ubuntu-latest` has moved to 26.04. Pin the labels
   (`ubuntu-24.04`, `windows-2025`), resolve binaries at run time
   (`pg_config --bindir`, `PGBIN`), and assert the expected version in a
   preflight step so drift fails loudly. Truly pinned binaries (a tagged
   container or a downloaded distribution) were not evaluated.
3. Burn-in: run on `pull_request`, not only on `workflow_dispatch`. Set
   `timeout-minutes` and avoid an `if:` that can skip the job, because a
   skipped job reports success. Start non-required with `continue-on-error`,
   keep a fixed observation window (Kubernetes precedent: two weeks for GA
   end-to-end tests), then remove `continue-on-error` and require the check
   without path filters.
4. The driver should fail when zero tests matched, dial `127.0.0.1`
   explicitly, and use wait loops rather than fixed sleeps.

## D3. Record a scenario whose management half is blocked on routes that do not exist yet

How mature frameworks test route-agnostic CSRF enforcement:

- [page-raw] Django CSRF tests
  (https://github.com/django/django/blob/main/tests/csrf_tests/tests.py): the
  tests are middleware-level. `CsrfViewMiddlewareTestMixin` (line 231) is
  shared by `CsrfViewMiddlewareTests` (1067) and
  `CsrfViewMiddlewareUseSessionsTests` (1353). [page-extract] Requests are
  hand-built (`TestingHttpRequest`) and the middleware is instantiated
  directly (`mw = CsrfViewMiddleware(post_form_view)`); `csrf_exempt` is the
  explicit, tested opt-out. [page-raw] The only class using the test client
  is `CsrfInErrorHandlingViewsTests` (1489); the file contains no `reverse()`
  or URL routing.
- [page-raw] Django project template
  (https://github.com/django/django/blob/main/django/conf/project_template/project_name/settings.py-tpl):
  `MIDDLEWARE` includes `'django.middleware.csrf.CsrfViewMiddleware'`.
- [page-extract] Django CSRF reference
  (https://docs.djangoproject.com/en/stable/ref/csrf/): "For all incoming
  requests that are not using HTTP GET, HEAD, OPTIONS or TRACE, a CSRF cookie
  must be present".
- [page-raw] and [page-extract] Rails request forgery tests
  (https://github.com/rails/rails/blob/main/actionpack/test/controller/request_forgery_protection_test.rb):
  functional `ActionController::TestCase` tests; a shared module
  `RequestForgeryProtectionTests` (line 267); each opt-out controller has its
  own test class (`SkipProtectionControllerTest` 1479,
  `SkipProtectionWhenUnprotectedControllerTest` 1500,
  `SkipsInheritedProtectionControllerTest` 1527,
  `DeprecatedSkipVerifyAuthenticityTokenControllerTest` 1545).
- [page-extract] Rails configuring guide
  (https://guides.rubyonrails.org/configuring.html):
  "config.action_controller.default_protect_from_forgery: true" is listed
  under "Default Values for Target Version 5.2".
- [page-raw] Spring Security `CsrfFilter`
  (https://github.com/spring-projects/spring-security/blob/main/web/src/main/java/org/springframework/security/web/csrf/CsrfFilter.java):
  "Developers are required to ensure that CsrfFilter is invoked for any
  request that allows state to change."; "The default is to ignore GET, HEAD,
  TRACE, OPTIONS and process all other requests." `CsrfFilterTests` uses
  `MockHttpServletRequest` and `MockFilterChain`
  (https://github.com/spring-projects/spring-security/blob/main/web/src/test/java/org/springframework/security/web/csrf/CsrfFilterTests.java).
- [page-extract] Spring Security CSRF docs
  (https://docs.spring.io/spring-security/reference/servlet/exploits/csrf.html):
  "Spring Security protects against CSRF attacks by default for unsafe HTTP
  methods, such as a POST request, so no additional code is necessary."
- Finding: in the files I read, none of the three keeps per-route parity
  tests. A new route is covered because enforcement is global and on by
  default, and the opt-outs are tested one by one. Spring Security states the
  residual responsibility explicitly in its Javadoc.

Deferral records that carry a binding gate:

- [page-raw] Kubernetes release phases (URL under D1): an enhancement needs
  `kep.yaml` with "`stage` set to the current stage" and "`latest-milestone`
  set to the current release", a README "That has up-to-date `Graduation
  Criteria`" and "an updated detailed `Test Plan` section filled out", and a
  completed Production Readiness Review; otherwise "it will be removed from
  the milestone and will require an Exception."
- [page-raw] KEP template (URL under D2): a required "Non-Goals" section:
  "What is out of scope for this KEP?"
- [page-raw] Rust RFC template
  (https://github.com/rust-lang/rfcs/blob/master/0000-template.md): notes
  under "Future possibilities" are "not a reason to accept the current or a
  future RFC; such notes should be in the section on motivation or rationale
  in this or subsequent RFCs".
- [page-extract] RFC 7322 (https://www.rfc-editor.org/rfc/rfc7322.html): no
  "Future Work" section is prescribed; the mandatory parts include Abstract,
  Introduction and "Security Considerations".
- [snippet] NIST glossary
  (https://csrc.nist.gov/glossary/term/compensating_controls): compensating
  controls are "implemented in lieu of the controls in the baselines described
  in NIST Special Publication 800-53 that provide equivalent or comparable
  protection". DHS 4300A Attachment M
  (https://www.dhs.gov/sites/default/files/publications/4300A-Handbook-Attachment-M-Tailoring-NIST-800-53-Security-Controls.pdf):
  "The use of compensating controls shall be accounted for in the Security
  Plan."
- [page-raw] GitLab feature flags (URL under D1): "if a step needs to be
  skipped, a comment should be added to the issue detailing why."

Synthesis (mine, not a source claim): the frameworks do not invent routes to
test middleware. They test the enforcement layer and each opt-out, and rely
on default-on global enforcement for routes that do not exist yet. The
deferral should therefore be recorded as deferred, not as passed:

1. A Non-Goal for the current phase, with graduation criteria and a test plan
   tied to the phase that adds management write routes (the Kubernetes model:
   without that record the item is dropped from the milestone).
2. A named compensating control that is itself checked and recorded.

The compensating control I propose is a route-inventory test that fails when
an unsafe-method route has no CSRF scenario and no reviewed allowlist entry.
That mechanism is my own proposal; I found no framework that does it.

## Not sourced or not verified

- Vault practice: nothing found. Grafana: search snippet only.
- A primary source on the risk of large uncommitted working trees: not found.
  The Google SWE book chapter I opened
  (https://abseil.io/resources/swe-book/html/ch02.html) did not contain the
  passage I was looking for.
- A single GitHub "reliability" page: not identified.
- Docker services, embedded PostgreSQL distributions, and whether hosted
  Windows runners run elevated: not evaluated.
- Sandbox effects on loopback TLS tests: not sourced.
- libtest exit status when zero tests match: not verified.
