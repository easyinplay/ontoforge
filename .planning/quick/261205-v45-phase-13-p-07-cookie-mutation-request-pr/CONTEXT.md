---
quick_id: 261205-v45
phase: 13
status: design-approved
---

# P-07: request proof for Cookie-authenticated writes

The user confirmed this design in chat. Keep forged-context and mixed-carrier handling ahead of cookie authentication. For a live Cookie-authenticated request at an explicitly classified mutation entry point, enforce the existing provisioned proof policy against the trusted identifier of that session. Require exactly one configured Origin and one session-bound `X-Of-Csrf`. Missing policy or rejected proof returns `403 CSRF_MISMATCH`. Keep existing behavior for read-only requests (including query/aggregate POST), bearer-only requests, rejected or expired sessions, and startup with an explicitly invalid policy. Add `x-of-impersonate` to forged-context rejection.

Reject before reading the action body, admitting a command, or writing business state. Existing transport reservation and existing session idle-touch are separate from those business effects. No logout or CSRF delivery route in this quick; eventual logout must use the same guard. No dependency, new configuration, staging, commit, push or deployment. S-25 remains pending independently.

Comparative design: centralized Origin and session-bound proof are consistent with the OWASP CSRF guidance. Django's method-wide gate is not the model for semantic read-only POSTs. The independent anonymized Antigravity recommendation agreed on explicit mutation classification, no bearer proof requirement, and failing closed without policy. Suggestions for Referer fallback, additional strict flags, and key rotation changes are not part of the confirmed design.
