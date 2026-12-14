# H3 T5R Behavior-Preserving Parser Extraction

Root read full changed interface/implementation/tests and all four raw logs.
Scope private digest_from_cookie only, no new public revoke_cookie yet.
Canonical lowerhex64 -> secret-owned32 -> existing domain hash -> explicit drop;
restore retains InvalidSession on malformed and all prior lifecycle behavior.

```text
baseline SQLite: 2 passed; 0 failed; 49 filtered out
after SQLite:    2 passed; 0 failed; 49 filtered out
baseline PG:     2 passed; 0 failed; 62 filtered out
after PG:        2 passed; 0 failed; 62 filtered out
```

Raw D:/DataSpellProjects/ontoforge/.tmp-b3h-revoke/t5r/
baseline-{sqlite,pg}.txt and after-{sqlite,pg}.txt are distinct preserved files.
Four wrappers call unchanged accepted literal/forms scenarios on fresh schemas.
This is a review refactor, no invented RED/new feature claim.
fmt/diffcheck0, final doc-only ASCII cleanup check required before native complete.
Native pre-code intent/start: t5r-native-start.txt. Prior T4 evidence archived as
13-B3H-03-T4-VERIFICATION.md; historical/T3 order gaps remain OPEN.
No full H3/Phase13/UAT/release/SDK-host acceptance, no cookie route/login.
