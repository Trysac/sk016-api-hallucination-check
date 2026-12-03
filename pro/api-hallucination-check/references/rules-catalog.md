# Complete Rules Catalog (SK016-R01 to SK016-R07)

| Rule | Severity | Exit Code Impact | Description |
| --- | --- | --- | --- |
| `SK016-R01` | `error` | Exit `1` | Symbol does not exist in indexed project or dependency sources |
| `SK016-R02` | `error` | Exit `1` | Call argument count differs from indexed function/method arity |
| `SK016-R03` | `error` | Exit `1` | Method exists on another indexed type rather than the receiver type |
| `SK016-R04` | `error` | Exit `1` | Symbol is private or `pub(crate)` and called from outside its scope |
| `SK016-R05` | `warning` | Exit `0` | Symbol is marked deprecated (`#[deprecated]`, `@Deprecated`, `Deprecated:`) |
| `SK016-R06` | `error` | Exit `1` | Imported package or crate is missing from `go.mod`, `Cargo.toml`, or `pom.xml` |
| `SK016-R07` | `info` | Exit `0` | Informative: dependency sources were not provided for this namespace |
