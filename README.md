# api-hallucination-check

Offline CLI and agent skill to verify that APIs called in Go, Rust, or Java exist with matching signatures in local project and dependency sources.

## Install

```sh
cargo install --path .
```

## Usage

Run from the CLI:

```text
$ apicheck check src/ --lang go --deps vendor/ --format md
# API Hallucination Check Report

- Verified OK references: 0
- Total findings: 1

| File | Line | Rule | Severity | Status | Symbol | Message | Suggestion |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `src/main.go` | 4 | `SK016-R01` | error | error | `strings.Reversee` | symbol `Reversee` does not exist in `strings` | did you mean `strings.Reverse`? |
```

Or call the library from Rust:

```rust
use api_hallucination_check::levenshtein;

let distance = levenshtein("Reversee", "Reverse");
assert_eq!(distance, 1);
```

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | No error findings (`ok`, `SK016-R05` warning, or `SK016-R07` unresolved info) |
| `1` | One or more error findings (`SK016-R01`, `SK016-R02`, `SK016-R03`, `SK016-R04`, `SK016-R06`) |
| `2` | CLI usage error or unreadable input |
