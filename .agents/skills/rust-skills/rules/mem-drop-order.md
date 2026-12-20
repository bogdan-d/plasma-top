# mem-drop-order

> Know and control drop order: struct fields drop top-to-bottom, locals in reverse

## Why It Matters

Drop order is observable. RAII guards (mutex locks, file handles, database transactions, span guards) do meaningful work in their `Drop` implementations, and dropping them in the wrong order silently causes bugs: releasing a lock while a transaction that depends on it is still alive, closing a connection before its transaction has committed, or dropping a tracing span before the work it covers has finished. The rules are fixed and deterministic, but easy to overlook when fields and locals accumulate over time.

## The Rules

| Construct | Drop order |
|---|---|
| Struct fields | Declaration order: first field declared, first dropped |
| Tuple / array elements | In order: index 0, 1, 2, … |
| Local variables | Reverse declaration order: last declared, first dropped |
| Temporaries in a statement | End of the statement (with some exceptions) |
| Function arguments | Reverse order of the parameter list |

## Bad

```rust
use std::sync::{Mutex, MutexGuard};

struct DatabaseSession {
    // BUG: `guard` is declared first, so it drops FIRST.
    // But `guard` protects the connection — dropping the lock
    // before the transaction is committed lets another thread
    // see the connection in a partial state.
    guard: MutexGuard<'static, ()>,
    transaction: Transaction,
}

struct Transaction; // pretend this commits on drop

impl Drop for Transaction {
    fn drop(&mut self) {
        println!("transaction committed");
    }
}
```

In this struct, `guard` drops before `transaction`, releasing the mutex while the transaction is still in-flight.

## Good

```rust
use std::sync::{Mutex, MutexGuard};

struct Transaction; // commits on drop

impl Drop for Transaction {
    fn drop(&mut self) {
        println!("transaction committed");
    }
}

struct DatabaseSession {
    // CORRECT: `transaction` is declared first, so it drops first
    // (commit happens), THEN `guard` drops (lock released).
    transaction: Transaction,
    guard: MutexGuard<'static, ()>,
}
```

Fields drop in declaration order, so the field at the top of the struct drops first.

## Local cleanup

Locals drop in reverse declaration order. Acquire a lock before creating a transaction that needs it, then finish the transaction before releasing the guard. Use a nested scope to make the order visible on early returns as well.

## Scoped cleanup with DropGuard

Rust 1.100 added `std::mem::DropGuard`. Use it for a local cleanup action on scope exit. `DropGuard::dismiss` returns the wrapped value and skips the closure. A named type with a `Drop` implementation is often clearer for a reusable resource.

```rust
use std::mem::DropGuard;

let mut pending = true;
{
    let _reset = DropGuard::new(&mut pending, |flag| *flag = false);
    // Early returns from this scope also run the cleanup.
}
assert!(!pending);

let guarded = DropGuard::new(42, |_| panic!("unexpected cleanup"));
assert_eq!(DropGuard::dismiss(guarded), 42);
```

A binding named `_reset` keeps the guard alive. Writing `let _ = DropGuard::new(...);` would immediately drop it. Cleanup runs during unwinding, but process exit and abort can skip destructors. Never rely on a destructor running for memory safety.

## Key Points

- Reorder struct fields to encode the correct drop sequence — the declaration is the contract.
- Add a comment explaining the ordering when it is non-obvious: `// NOTE: drop order matters — transaction before connection`.
- Prefer explicit `drop(x)` calls in functions over relying on scope-exit order when the correct sequence is not immediately clear from the code.
- `std::mem::forget` drops nothing at all (leaks); only use it for FFI hand-off or when transferring ownership to unmanaged code.

## See Also

- [test-fixture-raii](test-fixture-raii.md) - use RAII pattern (Drop) for test cleanup
- [own-mutex-interior](own-mutex-interior.md) - use `Mutex<T>` for interior mutability (multi-thread)
- [mem-take-replace](mem-take-replace.md) - use `mem::take` / `mem::replace` to move out of `&mut`
