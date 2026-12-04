---
name: api-hallucination-check
description: "Verify that APIs used in changed Go, Rust or Java code exist with the same signature in the project and its local dependency sources, offline. Use before trusting generated calls to libraries."
---

# API Hallucination Check (Lite)

Use this skill to verify that functions, methods, and imports introduced in Go, Rust, or Java code actually exist in the project and its local dependency sources on disk before trusting generated calls.

## When to Activate

- The user asks to check whether an API, method, or function exists.
- The compiler reports an unresolved method, function, or crate/package import.
- Before calling an unfamiliar library or newly added dependency.
- Immediately after generating Go, Rust, or Java code that calls external packages.

## Agent Verification Flow

1. Identify the changed Go (`.go`), Rust (`.rs`), or Java (`.java`) files.
2. Locate local dependency source folders on disk (for example `vendor/` or unpacked dependency sources) as explicit directory paths.
3. Run `scripts/find-sym.sh <project_path> [deps_path...]` to verify called symbols and manifest declarations without building the Rust CLI, or run `apicheck check <paths...> --lang auto --deps <dir>... --format md` if the CLI is installed.
4. For every reported `SK016-R01` or `SK016-R06` finding, inspect the suggested symbol or manifest file in `references/verification-checklist.md`.
5. Update the call site signature or add the missing dependency to `go.mod`, `Cargo.toml`, or `pom.xml`.
6. Re-run the check until exit code `0` is returned.
7. Explicitly note any `SK016-R07` symbols that remained unresolved because dependency sources were not available on disk.
