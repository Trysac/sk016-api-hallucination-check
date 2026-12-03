# Go Before / After Examples

## SK016-R01 — Non-Existent Symbol (`strings.Reversee`)

### Before

```go
package main

func main() {
	_ = strings.Reversee("a")
}
```

### After

```go
package main

func main() {
	_ = strings.Reverse("a")
}
```

## SK016-R02 — Argument Count Mismatch (`strings.Join`)

### Before

```go
package main

func main() {
	_ = strings.Join("a", "b", "c")
}
```

### After

```go
package main

func main() {
	_ = strings.Join(items, ",")
}
```
