# type-never-diverge

> Use `!` to express divergence or an impossible outcome.

## Control flow

A function returning `!` cannot return normally. A diverging expression such as `return`, `break`, or `panic!()` can coerce to the type required at a coercion site. Reserve panics for broken invariants. Return a typed error for recoverable failures.

```rust
fn fail(message: &str) -> ! {
    panic!("{message}")
}

fn require_first(bytes: &[u8]) -> u8 {
    match bytes.first() {
        Some(&byte) => byte,
        None => fail("validated frame lost its header"),
    }
}

assert_eq!(require_first(&[7]), 7);
```

## Impossible variants

Rust 1.100 stabilized `!` in type arguments. For a generic interface that requires a `Result`, `Result<T, !>` rules out failure and `Result<!, E>` rules out success. Prefer returning `T` directly when the interface is yours and the operation always succeeds.

```rust
fn unwrap_infallible<T>(result: Result<T, !>) -> T {
    let Ok(value) = result;
    value
}

let value: Result<u32, std::convert::Infallible> = Ok(42);
assert_eq!(unwrap_infallible(value), 42);
```

On Rust 1.100 and later, `std::convert::Infallible` is an alias for `!`. Separate trait implementations for `fn() -> !` and `fn() -> Infallible` now overlap. Use `Infallible` when supporting a compiler older than 1.100 in a generic type.

## Inference during upgrades

Never-type fallback now uses `!` on every edition. If a generic call followed by `?` relied on an implicit unit result, make the success type explicit with `let () = operation()?;` or `operation::<()>()?;`. Check the intended return type before changing an ambiguous call.

## See Also

- [err-result-over-panic](./err-result-over-panic.md) - When to panic vs return Result
- [type-result-fallible](./type-result-fallible.md) - Result for errors
- [opt-cold-unlikely](./opt-cold-unlikely.md) - Marking unlikely paths
