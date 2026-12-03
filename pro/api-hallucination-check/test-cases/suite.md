# Pro Verification Test Cases

| Case | Language | Input Snippet | Expected Rule | Expected Exit Code |
| --- | --- | --- | --- | --- |
| 1 | Go | `strings.Reversee("a")` | `SK016-R01` (suggests `strings.Reverse`) | `1` |
| 2 | Rust | `Vec::push_all(x)` | `SK016-R01` | `1` |
| 3 | Java | `list.length()` on `List` | `SK016-R03` (suggests `List.size`) | `1` |
| 4 | Go | `strings.Join("a", "b", "c")` (3 args to 2-arg fn) | `SK016-R02` | `1` |
| 5 | Rust | `use serde_yaml::X` without `serde_yaml` in manifest | `SK016-R06` | `1` |
| 6 | Rust | `Vec::internal_reserve(4)` (`pub(crate)`) | `SK016-R04` | `1` |
| 7 | Go | `strings.Reversee("a")` without `--deps` | `SK016-R07` | `0` |
