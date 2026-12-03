# Architecture

`api-hallucination-check` is structured as a deterministic, offline-only static verification pipeline in Rust with zero external runtime dependencies:

1. **`src/model.rs`**: Defines domain types (`Language`, `RuleId`, `Severity`, `SymbolDef`, `SymbolIndex`, `DeclaredDeps`, `Finding`, `CheckReport`, and `Error`) and enforces input bounds (`MAX_FILE_BYTES`, `MAX_DIR_DEPTH`, `MAX_INDEX_ENTRIES`).
2. **`src/indexer.rs`**: Traverses project and `--deps` directories in lexicographical order, parses manifests (`go.mod`, `Cargo.toml`, `pom.xml`), and indexes Go, Rust, and Java symbol signatures along with visibility and deprecation markers.
3. **`src/analyzer.rs`**: Extracts imports and qualified function/method calls, infers local receiver types, checks `SK016-R01` through `SK016-R07`, and computes Levenshtein edit distance suggestions.
4. **`src/cli.rs`**: Implements the `check` and `index` subcommands and renders byte-identical JSON and Markdown reports.
