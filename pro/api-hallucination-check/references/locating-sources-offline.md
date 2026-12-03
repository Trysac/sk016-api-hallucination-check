# Locating Dependency Sources Without Environment Variables

Neither `apicheck` nor the Pro scripts read environment variables. Always pass explicit paths via `--deps`:

## Go

- Project vendor directory: `--deps ./vendor`
- Local module cache path on disk: `--deps /path/to/go/pkg/mod`

## Rust

- Vendored crates directory: `--deps ./vendor`
- Unpacked crate sources in the workspace: `--deps ./crates`

## Java

- Unpacked source jars or multi-module sibling directories: `--deps ./lib-sources`
- Pre-indexed JSON file generated once per workspace: `apicheck index ./lib-sources --lang java --out index.json`
