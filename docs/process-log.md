# Process log: sk016

Written from the factory ledger; the last gate rounds were repaired by hand.

## Time

- Generation and fix rounds in the factory: 1349 s of model time
- Hand fix: 30 min

## Tokens

- Calls: 8
- input_tokens: 1102689
- output_tokens: 171124
- Cost: USD 4.2644

| Phase | Calls | Input | Output | USD |
|---|---|---|---|---|
| fix-1 | 1 | 667618 | 4180 | 0.5674 |
| fix-2 | 1 | 124111 | 7457 | 0.2004 |
| fix-3 | 1 | 161693 | 8155 | 0.2296 |
| fix-4 | 1 | 121141 | 546 | 0.1387 |
| generation | 4 | 28126 | 150786 | 3.1282 |

## Errors, causes and fixes

- The factory ran out of its fix budget with the gates still failing.
- Hand fix cause: clippy errors (collapsible if, a 154-line function, format! appended to a String, a non-snake-case name, undocumented enum fields, assert!(x.is_empty()) in tests) and one real bug: the Java import check used a substring match, so org.undeclared.Helper counted as declared by the artifact declared
- Hand fix: split verify_call_site, used let-chains, write! into the report string, documented fields, rewrote empty checks, and matched Java imports on whole name segments

## Decisions

- See docs/decisions/.

## Verification

- The factory gate image ran scripts/check.sh to exit 0 after the hand fix.
