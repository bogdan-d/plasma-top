# test-cfg-test-module

> Use a child module for unit tests that need access to private items.

## File layout

In PlasmaTop, declare the test module in the production file and put its implementation in a separate file. The child retains access to private items through `super`. A root `tests/` target is a separate crate for testing public interfaces.

```rust
// src/reading.rs
fn parse_percent(input: &str) -> Option<u8> {
    input.strip_suffix('%')?.parse().ok().filter(|&n| n <= 100)
}

#[cfg(test)]
mod tests;
```

```rust
// src/reading/tests.rs
use super::parse_percent;

#[test]
fn rejects_missing_units_and_out_of_range_values() {
    assert_eq!(parse_percent("100%"), Some(100));
    assert_eq!(parse_percent("101%"), None);
    assert_eq!(parse_percent("5"), None);
}
```

For a larger suite, keep shared test helpers in `reading/tests.rs` and declare focused child modules such as `mod parsing;` there. Place their implementations under `reading/tests/`.

## See Also

- [test-use-super](./test-use-super.md) - Importing from parent module
- [test-integration-dir](./test-integration-dir.md) - Integration tests
- [test-descriptive-names](./test-descriptive-names.md) - Test naming
