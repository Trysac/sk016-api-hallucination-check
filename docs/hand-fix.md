# Hand fix

The factory exhausted its fix budget with the gates still failing; the code was repaired by hand on 2026-12-03.

- Cause: clippy errors (collapsible if, a 154-line function, format! appended to a String, a non-snake-case name, undocumented enum fields, assert!(x.is_empty()) in tests) and one real bug: the Java import check used a substring match, so org.undeclared.Helper counted as declared by the artifact declared
- Fix: split verify_call_site, used let-chains, write! into the report string, documented fields, rewrote empty checks, and matched Java imports on whole name segments
- Effort: about 30 minutes.
