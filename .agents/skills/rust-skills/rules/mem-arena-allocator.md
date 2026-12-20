# mem-arena-allocator

> Choose an allocator for a collection when you need control over its backing storage. Choose an arena when many allocations share a lifetime.

## Stable allocator support

Rust 1.100 stabilized `std::alloc::Allocator` and allocator-aware constructors for `Vec` and `Box`. You can use an existing allocator entirely from safe code. Implementing the allocator trait yourself requires unsafe code.

```rust
use std::alloc::System;

let mut values = Vec::with_capacity_in(2, System);
values.extend([3, 5]);
let total = Box::new_in(values.iter().sum::<i32>(), System);
assert_eq!(*total, 8);
```

`System` selects the system allocator for these allocations. `Global` delegates to the program's global allocator. Neither batches object lifetimes. Check individual constructors before assuming other collections support the same API.

## Arena lifetimes

Use a scoped arena for groups of objects that can be discarded together, such as a temporary parse tree. Keep the arena alive while references into it exist. Return owned data or allocate in a caller-owned arena when results must escape the scope.

- Check the arena's destructor policy. For instance, resetting a `bumpalo::Bump` reclaims storage without running destructors for values allocated directly in it. A nested `String` may own a separate allocation that needs cleanup.
- End all borrows before resetting a reusable arena. Calling `borrow_mut()` during a live shared `RefCell` borrow panics.
- Check peak memory and runtime against a reused `Vec` before adding an arena dependency. A long-lived arena may retain more memory than the workload needs.

## See Also

- [mem-with-capacity](mem-with-capacity.md) - Pre-allocate when size is known
- [mem-reuse-collections](mem-reuse-collections.md) - Reuse collections with clear()
- [perf-profile-first](perf-profile-first.md) - Profile to verify benefit
