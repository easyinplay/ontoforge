# Lead review notes while eng review runs

Consumed: see 13-B3H-ENG-DISPOSITION.md and the revised source Spec.
Historical notes, not an additional live task list. The reviewer received the
original hashed copy and these notes were batched with its complete report.

1. PG restore/touch and revoke should lock their target row (`FOR UPDATE`) in the
   bounded SELECT before taking the validation clock. Plain RR reads can defer
   row-lock waiting until UPDATE, unlike SQLite IMMEDIATE, and make the intended
   queue-expiry test ambiguous. RR concurrent-update serialization errors still
   restart the entire attempt. The policy point is fresh validation after row-lock
   acquisition, not browser arrival; do not claim clock/commit atomicity.
2. Revoke needs only bounded gen/rev/revocation presence, not valid principal,
   timestamps or ciphertext. Unknown/missing envelope keys must not stop revocation.
   Do not accidentally reuse a restore decoder requiring all metadata for revoke.
3. Error taxonomy needs an explicit map: typed restore ResourceUnavailable is
   operational Unavailable, not InvalidSession; typed seal ResourceUnavailable is
   Unavailable, not InvalidEvidence. Never attach the source error. EnvelopeRejected
   remains InvalidSession, consistent with the existing facade's intentionally
   folded errors. Clock failures are Unavailable.
4. Before eventual login enablement an atomic old-cookie revocation/new-ID creation
   operation is required; don't wire login as unrelated create/revoke transactions.
   Current evidence-only slice need not expose that unused future Interface now.
5. Do not claim actual ACK-loss/OS-entropy/OOM fault injection from ordinary DB
   statement failures. Branch/test diagram must distinguish executable fixtures,
   source-review evidence and untested conditional failure paths; no "all errors
   proved" claim. A local deferred-constraint commit failure is not an uncertain
   successful commit whose response was lost.
