---
quick_id: 261206-ui8
phase: 13
status: complete
---

# P-11 SQLite overlap evidence only

`crates/ontoforge/tests/console_session_evidence.rs` adds `p11_rotation_overlap_old_key_decrypt_readable_then_retired`, preserving the independent S-24 controls. One file-backed SQLite database and synthetic fixture run across four Host instances in one OS process. The old Cookie serves BER under the old and overlap rings. After removing only the old config reference, it returns 401 with exact `UNAUTHENTICATED`, while the same overlap-issued Cookie continues to serve BER without re-issuance. Restoring the old ring recovers the still-live original Cookie. The inspected fixture listing is unchanged across the measured restarts.

Independent locked/offline run on final test text: session evidence 9/9, console login startup 12/12, fmt check and strict Clippy for both targets passed. Independent Rust review approved; new diagnostics do not interpolate response bodies or credentials. P-10's earlier formatting scope incident is recorded in its progress; the independent P-11 run tested the resulting final text, not an assumed byte-identical baseline. No production edits or dependencies in this slice. HEAD and index fingerprint matched coordinator baseline.

Issuance uses the existing storage fixture, not the activated callback. This does not establish cross-process restart, PG HTTP rotation, full P-11, or S-25. No artificial RED: this is evidence for existing behavior, not a runtime change. No staging, commits, pushes or deployment.
