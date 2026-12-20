# mem-write-over-format

> Write composite output into an existing buffer. Use `NumBuffer` when only temporary decimal digits are needed.

## Composite output

`format!` creates an owned `String`. For repeated appends, use `std::fmt::Write` with a `String` or `std::io::Write` with a byte sink. Reserve capacity when you have a useful estimate. Clear the output between independent batches to reuse storage.

```rust
use std::fmt::Write;

fn append_readings(out: &mut String, readings: &[(&str, u32)]) -> std::fmt::Result {
    for (name, value) in readings {
        writeln!(out, "{name}: {value:03}")?;
    }
    Ok(())
}

let mut output = String::new();
append_readings(&mut output, &[("cpu", 7)])?;
assert_eq!(output, "cpu: 007\n");
# Ok::<(), std::fmt::Error>(())
```

## Decimal integers

Rust 1.98 introduced `core::fmt::NumBuffer` and integer `format_into`. Rust 1.99 re-exported the buffer through `std::fmt`. The method returns a string slice borrowing the buffer. Consume or copy the digits before reusing the buffer.

```rust
use std::fmt::NumBuffer;

let mut digits = NumBuffer::new();
let mut output = String::new();
for value in [7_u64, 42, u64::MAX] {
    output.push_str(value.format_into(&mut digits));
    output.push(' ');
}
assert_eq!(output, "7 42 18446744073709551615 ");
```

Keep `write!` for padding, alternate bases, precision, and mixed fields. Compare equivalent output in a representative release build before replacing existing formatting. The destination can still grow even when digit conversion uses a fixed buffer.

## See Also

- [mem-avoid-format](./mem-avoid-format.md) - General format! avoidance patterns
- [mem-reuse-collections](./mem-reuse-collections.md) - Reusing buffers in loops
- [mem-with-capacity](./mem-with-capacity.md) - Pre-allocating string capacity
