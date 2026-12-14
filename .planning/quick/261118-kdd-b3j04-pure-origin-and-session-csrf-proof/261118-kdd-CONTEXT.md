# B3j04 Composition Context

Date:2026-11-18. Status:ready for implementation.
User selected "确认组合接口": borrowed public verify_session_request_proof and
public diagnostics; one implementation subagent, vertical TDD, real primitives.
Both checks must succeed, duplicate proof fields fail even if identical, and
all failures return one payload-free error. No HTTP or authentication wiring.
Existing strict Origin/HMAC semantics remain unchanged.
Canonical details and acceptance criteria:261118-kdd-PLAN.md.
