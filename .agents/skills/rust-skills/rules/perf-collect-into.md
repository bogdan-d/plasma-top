# perf-collect-into

> Use `extend()` to reuse collections on stable Rust

## Reusing a scratch buffer

When a consumer only needs a slice for the duration of a call, clear the same `Vec` between batches and extend it from the next iterator. The buffer keeps its capacity and can grow if a later batch is larger.

```rust
fn filter_batches(data: &[Vec<i32>], mut process: impl FnMut(&[i32])) {
    let mut buffer = Vec::new();
    for batch in data {
        buffer.clear();
        buffer.extend(batch.iter().copied().filter(|&x| x > 0));
        process(&buffer);
    }
}

let mut sums = Vec::new();
filter_batches(&[vec![1, -2, 3], vec![-1]], |batch| {
    sums.push(batch.iter().sum::<i32>());
});
assert_eq!(sums, [4, 0]);
```

Use `collect()` when each result needs independent ownership. Some iterators consuming a `Vec` can reuse its allocation. Measuring that case separately avoids assuming a fresh allocation for every `collect()`.

## Nightly boundary

Rust 1.100.1 still gates `Iterator::collect_into` behind `iter_collect_into` ([tracking issue #94780](https://github.com/rust-lang/rust/issues/94780)). On stable Rust, call `buffer.extend(iter)` for collections implementing `Extend`.

## See Also

- [perf-drain-reuse](./perf-drain-reuse.md) - Drain for reuse
- [mem-reuse-collections](./mem-reuse-collections.md) - Collection reuse
- [perf-extend-batch](./perf-extend-batch.md) - Batch extensions
