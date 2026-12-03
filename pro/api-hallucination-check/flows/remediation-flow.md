# Step-by-Step Agent Remediation Flow

## Phase 1: Pre-Index Dependencies

```sh
apicheck index ./vendor --lang auto --out .apicheck-index.json
```

## Phase 2: Check Changed Files

```sh
apicheck check ./src --lang auto --deps .apicheck-index.json --format json
```

## Phase 3: Resolve Each Rule

1. **`SK016-R06` first:** Ensure every imported crate or package is declared in `Cargo.toml`, `go.mod`, or `pom.xml`.
2. **`SK016-R01` & `SK016-R03`:** Replace invented or wrong-receiver method names with the suggested symbol from the index.
3. **`SK016-R02`:** Align call arguments with the indexed parameter count.
4. **`SK016-R04`:** Replace calls to `pub(crate)` or private helpers with public functions.
5. **`SK016-R05`:** Migrate away from `#[deprecated]` / `@Deprecated` symbols.
6. **`SK016-R07`:** Document any external symbols whose sources were not available offline.
