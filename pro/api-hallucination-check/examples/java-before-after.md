# Java Before / After Examples

## SK016-R03 — Method Exists on Another Type (`list.length()` on `List`)

### Before

```java
public class Demo {
    public int count(List list) {
        return list.length();
    }
}
```

### After

```java
public class Demo {
    public int count(List list) {
        return list.size();
    }
}
```
