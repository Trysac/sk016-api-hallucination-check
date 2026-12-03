# Rules Reference

Every rule emitted by `api-hallucination-check` includes the file path, 1-based line number, rule ID, severity, symbol name, reason, and remediation suggestion.

## SK016-R01 — Non-Existent Symbol

- **What:** A function or method call targets a namespace or receiver type whose sources are available, but no symbol with that name exists.
- **Why:** Language models frequently invent plausible function names (such as `strings.Reversee` in Go or `Vec::push_all` in Rust).
- **Fix:** Replace the call with the suggested existing API (computed via Levenshtein edit distance) or implement the helper locally.
- **Heuristic caveat:** Emitted only when at least one source file or index entry for the target namespace/type is loaded; otherwise `SK016-R07` is emitted instead.

## SK016-R02 — Argument Count Mismatch

- **What:** The symbol exists in the indexed sources, but the call passes a different number of arguments than any known signature.
- **Why:** Generated code often assumes extra optional parameters or omits required arguments.
- **Fix:** Adjust the call site argument list to match the indexed function or method arity.
- **Heuristic caveat:** Variadic functions or macro-generated overloads may accept a variable number of arguments in real compilers.

## SK016-R03 — Method Exists on Another Type

- **What:** A method invoked on a known receiver type does not exist on that type, but exists on a different indexed type (for example `list.length()` on Java `List` instead of `list.size()`).
- **Why:** Cross-type and cross-language confusion (`length()` vs `size()` vs `len()`) is one of the most common API hallucinations.
- **Fix:** Use the method defined on the receiver's actual type.
- **Heuristic caveat:** Receiver type inference uses local variable declarations and parameter annotations.

## SK016-R04 — Private or Unexported Symbol

- **What:** A call references an unexported Go function, private Java method, or `pub(crate)` Rust item from outside its defining scope.
- **Why:** Agents reading dependency source files may call internal helpers that the compiler rejects due to visibility rules.
- **Fix:** Call a publicly exported function or method instead.
- **Heuristic caveat:** Intra-module access across sibling files in the same package may be valid when part of the same compilation unit.

## SK016-R05 — Deprecated Symbol

- **What:** The referenced symbol is annotated with `#[deprecated]`, `@Deprecated`, or a `Deprecated:` doc comment.
- **Why:** Models trained on older corpora often emit deprecated APIs that trigger compiler warnings or future breakage.
- **Fix:** Migrate to the recommended non-deprecated replacement.
- **Heuristic caveat:** Severity is `warning` (does not cause exit code `1`).

## SK016-R06 — Undeclared Dependency in Manifest

- **What:** An `import` or `use` statement references an external package or crate that is not listed in `go.mod`, `Cargo.toml`, or `pom.xml`.
- **Why:** Generated code often introduces imports for libraries that have not been added to the project manifest.
- **Fix:** Declare the dependency in the manifest (`Cargo.toml`, `go.mod`, or `pom.xml`) or remove the unused import.
- **Heuristic caveat:** Standard library namespaces (`std`, `core`, `alloc`, `java.*`, `javax.*`, and Go standard packages without a domain dot) are exempted.

## SK016-R07 — Unresolved Due to Missing Sources

- **What:** Informative notice when a call targets a package or type whose sources were not supplied via `--deps`.
- **Why:** Prevents false accusations of hallucination when offline dependency sources are absent.
- **Fix:** Pass the local dependency source directory (`vendor/`, local cache) via `--deps`.
- **Heuristic caveat:** Severity is `info` and exits with code `0`.
