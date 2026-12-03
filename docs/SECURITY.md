# Security & Threat Model

`api-hallucination-check` is a defensive static analysis tool designed to run on untrusted or agent-generated source files:

- **No code execution:** Analyzed Go, Rust, and Java files are read strictly as text; no compiler, build script, plugin, or macro is executed.
- **No network or environment access:** Neither the Rust CLI nor the POSIX `sh` skill scripts perform network requests or read environment variables.
- **Resource bounds:** Every file read is capped at `MAX_FILE_BYTES` (2 MiB), directory traversal is capped at `MAX_DIR_DEPTH` (32), and in-memory index entries are capped at `MAX_INDEX_ENTRIES` (50,000).
