# lint-clippy-nursery-selected

> Enable high-value `clippy::nursery` lints selectively, not the whole group

## Why It Matters

The `clippy::nursery` group contains lints that are correct and useful but still being refined — their suggestions may be noisy or have edge cases that haven't been polished yet. Enabling the entire group (`#![warn(clippy::nursery)]`) floods you with false positives and creates churn as nursery lints graduate or change. Cherry-picking individual lints gives you the signal without the noise. Several nursery lints are especially valuable: `significant_drop_tightening` catches lock guards held across `.await` or longer than necessary, `redundant_clone` flags clones that could be moves, and `use_self` keeps type names DRY inside impl blocks.

## Bad

```toml
# Cargo.toml — enables every nursery lint, including noisy ones
[lints.clippy]
nursery = "warn"
```

## Select rules by diagnostic

```toml
[lints.clippy]
significant_drop_tightening = "warn"
redundant_clone = "warn"
use_self = "warn"
or_fun_call = "warn"
```

Check the pinned Clippy with `clippy-driver -W help` before assigning a group. In Clippy 0.1.100, `redundant_else` belongs to `pedantic`. The nursery lint `or_fun_call` catches eager fallback calls where a closure could defer work.

When only a copied value is needed, end the lock scope before expensive work. An explicit `drop(guard)` before that work also releases the lock.

```rust
use std::sync::Mutex;

fn process(state: &Mutex<Vec<u32>>, expensive_work: impl FnOnce()) -> usize {
    let len = state.lock().expect("state lock poisoned").len();
    expensive_work();
    len
}
```

## See Also

- [lint-pedantic-selective](lint-pedantic-selective.md) - same strategy for clippy::pedantic
- [lint-warn-perf](lint-warn-perf.md) - enable the performance lint group
- [anti-lock-across-await](anti-lock-across-await.md) - don't hold locks across `.await`
