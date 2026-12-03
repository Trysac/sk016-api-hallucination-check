---
name: api-hallucination-check
description: "Verify that APIs used in changed Go, Rust or Java code exist with the same signature in the project and its local dependency sources, offline. Use before trusting generated calls to libraries."
---

# API Hallucination Check (Pro)

Comprehensive offline workflow for detecting hallucinated APIs, signature mismatches, receiver-type confusion, visibility violations, deprecated calls, and undeclared dependencies across Go, Rust, and Java codebases.

## Complete 7-Step Agent Workflow

1. **Identify Changed Files and Language:** Collect modified `.go`, `.rs`, and `.java` files in the workspace.
2. **Locate Local Dependency Sources (Offline, No Environment Reads):** Pass explicit directories such as `vendor/`, workspace sibling crates, or local source trees via `--deps` (see `references/locating-sources-offline.md`).
3. **Build or Reuse Local Index:** Run `apicheck index <deps_dir> --lang auto --out index.json` for large dependency trees, then execute `apicheck check <paths...> --lang auto --deps index.json --format json` (or run `scripts/verify-all.sh`).
4. **Inspect Rule-Specific Suggestions:**
   - `SK016-R01`: Replace non-existent symbol with the Levenshtein-suggested symbol.
   - `SK016-R02`: Fix argument count to match the indexed function or method arity.
   - `SK016-R03`: Replace methods belonging to another type (`List.length()` -> `List.size()`).
   - `SK016-R04`: Replace private or `pub(crate)` calls with public entry points.
   - `SK016-R05`: Replace deprecated symbols (`#[deprecated]`, `@Deprecated`, `Deprecated:`).
   - `SK016-R06`: Declare missing packages/crates in `go.mod`, `Cargo.toml`, or `pom.xml`.
5. **Apply Remediation:** Edit the call sites or manifests using the patterns in `examples/`.
6. **Re-Verify Deterministically:** Re-run `apicheck check` until exit code `0` is achieved.
7. **Format Final Audit Report:** Populate `templates/report.md`, listing any `SK016-R07` symbols that could not be resolved because offline sources were absent.
