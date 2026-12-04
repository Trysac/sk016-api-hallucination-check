# Zero-Dependency Deterministic Lexer and Symbol Index for Go, Rust, and Java API Verification

Status: accepted (generated, pending human review)

## Context

Agents frequently hallucinate function names, pass the wrong number of arguments, confuse methods across types (such as `List.length()` in Java), or import undeclared packages. The verifier must operate completely offline without network calls, environment variable reads, or external runtime dependencies.

## Decision

Implement a deterministic line-oriented indexer and call-site analyzer in pure Rust (`std` only) supporting Go, Rust, and Java sources plus `go.mod`, `Cargo.toml`, and `pom.xml` manifests, paired with Levenshtein edit distance suggestions and a pre-computed JSON index format (`apicheck index`).

## Consequences

The CLI and library compile quickly with zero third-party runtime crates, produce byte-identical JSON and Markdown output across runs, enforce strict file size and recursion limits, and never falsely report `SK016-R01` when dependency sources are absent (`SK016-R07`).
