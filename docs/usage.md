# Usage Guide

`api-hallucination-check` (`apicheck`) verifies API calls in changed Go, Rust, and Java files against the project's own source files and local dependency sources without network access or environment variable reads.

## Commands

### `apicheck check`

```sh
apicheck check <paths...> [--lang go|rust|java|auto] [--deps <dir>...] [--format json|md]
```

#### Flags

- `<paths...>`: One or more project files or directories to analyze.
- `--lang go|rust|java|auto`: Language filter (`auto` by default, inferring language from `.go`, `.rs`, and `.java` extensions).
- `--deps <dir>...`: Local dependency source directories (`vendor/`, cargo cache directories, unpacked sources) or pre-built `.json` index files created with `apicheck index`.
- `--format json|md`: Output format (`md` by default, or `json` for machine-readable output).

### `apicheck index`

Pre-indexes a local dependency directory into a deterministic JSON file:

```sh
apicheck index <dir> [--lang go|rust|java|auto] --out index.json
```

## Exit Codes

- `0`: Verification succeeded with no error-level findings (includes clean runs, `SK016-R05` deprecation warnings, and `SK016-R07` missing-source notices).
- `1`: One or more error-level findings (`SK016-R01`, `SK016-R02`, `SK016-R03`, `SK016-R04`, or `SK016-R06`).
- `2`: Usage error (unknown flag, missing arguments, invalid `--lang` or `--format`, file exceeding size limit, or non-existent path).
