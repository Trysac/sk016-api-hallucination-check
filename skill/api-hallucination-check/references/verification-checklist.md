# Manual API Verification Checklist (Lite)

Use this checklist when reviewing generated Go, Rust, or Java calls offline.

## 1. Confirm Dependency Declaration (`SK016-R06`)

- **Go:** Every external `import "example.com/org/pkg"` must match a `require` entry in `go.mod`.
- **Rust:** Every external `use some_crate::Item;` must have `some_crate` under `[dependencies]` in `Cargo.toml`.
- **Java:** Every external `import org.example.Type;` must match a `<dependency>` in `pom.xml`.

## 2. Confirm Symbol Existence (`SK016-R01`)

- Search the local dependency directory with `scripts/find-sym.sh`.
- If the namespace exists locally (`strings`, `Vec`, `List`) and the function or method is missing, replace the hallucinated name with the closest public symbol.

## 3. Handle Missing Sources (`SK016-R07`)

- If no `--deps` directory is provided for a namespace, report it as `SK016-R07` (unresolved due to missing sources) and never claim the symbol is hallucinated without checking its source.
