# Rust Before / After Examples

## SK016-R01 — Non-Existent Symbol (`Vec::push_all`)

### Before

```rust
pub fn demo(x: i32) {
    Vec::push_all(x);
}
```

### After

```rust
pub fn demo(x: i32) {
    Vec::push(x);
}
```

## SK016-R04 — `pub(crate)` Function Used From Outside

### Before

```rust
pub fn reserve_items() {
    Vec::internal_reserve(10);
}
```

### After

```rust
pub fn reserve_items() {
    Vec::push(10);
}
```

## SK016-R05 — Deprecated Symbol (`#[deprecated]`)

### Before

```rust
pub fn append_item() {
    Vec::old_append(1);
}
```

### After

```rust
pub fn append_item() {
    Vec::push(1);
}
```

## SK016-R06 — Undeclared Crate (`use serde_yaml::X`)

### Before

```rust
use serde_yaml::X;
```

### After

Declare `serde_yaml` under `[dependencies]` in `Cargo.toml` before importing `serde_yaml::X`.
