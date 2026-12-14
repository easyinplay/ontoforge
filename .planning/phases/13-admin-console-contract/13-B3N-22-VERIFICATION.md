# B3n22 Startup Session Policy Ownership

The CLI assembles the optional browser session policy before DB open and
listener bind, and transfers a successful policy to the Host. Invalid
policy returns a static startup error. No request consumes it yet.

67 scoped tests passed, including original Windows HTTP 5/5. All 13
recorded gates passed, including fmt, strict Clippy and rustdoc, and
workspace check. Parent verified 453 live source hashes. Evidence is in
`.tmp-b3n22-session-startup/worker/`. No native checkpoint or login.
