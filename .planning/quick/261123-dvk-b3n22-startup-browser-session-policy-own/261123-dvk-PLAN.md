# B3n22 Startup Session Policy Ownership

Carry the independently checked B3n21 policy into the existing startup
trust phase and let ServerHost own the optional value. When configured,
reject invalid policy before DB open or listener bind with a static error.
No configured policy preserves existing behavior. No request path consumes
the policy yet; do not require full login prerequisites in this passive
step. Do not alter session lifetime, networking, credential resolution,
or existing Host constructor parameters.

Test-first using the existing public CLI startup and Host fixtures. Run
scoped locked/offline startup/Host checks and original Windows HTTP suite.
Record resulting source delta separately from B3n21.
