# H3 T5a Valid-Cookie Revocation Only

Root reviewed complete unified.diff against saved before/ files and all raw:
D:/DataSpellProjects/ontoforge/.tmp-b3h-revoke/t5a/
- compile-red-sqlite-attempt-1.txt: E0599 missing method (interface only).
- red-{sqlite,pg}-attempt-1.txt: actual public revoke_cookie Err(Unavailable)
  after successful restore baseline on each backend.
- green-{sqlite,pg}-attempt-1.txt: each1 passed,0 failed, exact same wrappers.

Only one canonical valid-cookie behavior introduced, delegates accepted
digest revocation via private zeroizing parser. Full row/cipher preserved except
marker1001/rev10; later public restore denies. Malformed input intentionally
still InvalidSession; no claim full cookie contract until T5b.
All attempts distinct, no overwritten originals. fmt/diffcheck0, final doc-only
ASCII cleanup check before completion. Pre-edit native intent/start recorded.
T5R archived13-B3H-03-T5R-VERIFICATION.md. No full H3/Phase13/UAT/release,
historical strict-order or SDK-host acceptance.
