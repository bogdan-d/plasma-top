# opt-likely-hint

> Use stable branch hints only when a representative profile identifies a rare path.

## Stable hints

Use `std::hint::cold_path()` inside an uncommon branch (stable since Rust 1.95), or `#[cold]` on a helper whose calls are rare. An early return can improve readability, but source order alone gives no branch probability guarantee.

```rust
fn read_tag(frame: &[u8]) -> Result<u8, &'static str> {
    let Some(&tag) = frame.first() else {
        std::hint::cold_path();
        return Err("missing tag");
    };
    Ok(tag)
}

assert_eq!(read_tag(&[3]), Ok(3));
assert_eq!(read_tag(&[]), Err("missing tag"));
```

A hint may change code layout. It cannot establish an invariant or make a path unreachable. Compare optimized builds on representative inputs before keeping a hint.

## Nightly boundary

`std::hint::likely` and `std::hint::unlikely` still require `likely_unlikely` on Rust 1.100.1. Keep the stable toolchain and use the standard hints above when warranted.

## See Also

- [opt-cold-unlikely](./opt-cold-unlikely.md) - #[cold] for unlikely functions
- [opt-inline-never-cold](./opt-inline-never-cold.md) - Keeping cold code separate
- [perf-profile-first](./perf-profile-first.md) - Profile to know what's likely
