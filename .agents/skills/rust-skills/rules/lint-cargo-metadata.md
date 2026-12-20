# lint-cargo-metadata

> Enable clippy::cargo for published crates

## Why It Matters

The `clippy::cargo` lint group checks Cargo.toml for issues that affect publishing and dependency management. For crates intended for crates.io, these checks help ensure a professional, well-configured package.

## Cargo manifest lints

Cargo 1.100 can check unused dependencies directly. The `cargo` table below controls Cargo itself. The separate `clippy::cargo` group checks package metadata, features and version declarations.

```toml
[lints.cargo]
unused_dependencies = "warn"
```

Run `cargo check --all-targets --all-features` when the features can be combined. Verify target-specific, optional, build, and test uses before removing a dependency. Cargo's lint levels are independent of flags passed to Clippy after `--`.

## Clippy configuration

```toml
# Cargo.toml
[lints.clippy]
cargo = "warn"
```

Or in code:

```rust
#![warn(clippy::cargo)]
```

## What It Catches

### Missing Metadata

```toml
# WARN: missing package.description
# WARN: missing package.license or package.license-file
# WARN: missing package.repository
[package]
name = "my-crate"
version = "0.1.0"
```

### Dependency Issues

```toml
[dependencies]
serde = "*"  # Bad: any version
```

### Feature Issues

```toml
[features]
default = ["use-logging"]
no-std = []       # negative_feature_names suggests a positive feature such as std
use-logging = []  # redundant_feature_names suggests logging
```

## Notable Lints

| Lint | Issue |
|------|-------|
| `cargo_common_metadata` | Missing description/license/repository |
| `multiple_crate_versions` | Same crate at different versions |
| `negative_feature_names` | Features like `no-std` instead of `std` |
| `redundant_feature_names` | Redundant prefixes or suffixes such as `use-` |
| `wildcard_dependencies` | Using `*` for version |

## Complete Cargo.toml

```toml
[package]
name = "my-crate"
version = "0.1.0"
edition = "2024"
rust-version = "1.100.1"

# Required for cargo lint satisfaction
description = "A short description of what this crate does"
license = "MIT OR Apache-2.0"
repository = "https://github.com/user/my-crate"

# Recommended
documentation = "https://docs.rs/my-crate"
readme = "README.md"
keywords = ["keyword1", "keyword2"]
categories = ["category-slug"]

[dependencies]
# Specific versions, not wildcards
serde = "1.0"
tokio = { version = "1.0", features = ["full"] }

[features]
default = ["std"]
std = []  # Opt-out, not no-std opt-in

[lints.clippy]
cargo = "warn"
```

## Multiple Crate Versions

```
# WARN: multiple versions of `syn` in dependency tree
# syn v1.0.109
# syn v2.0.48
```

Inspect `cargo tree -d` and `cargo tree -i name@version` to identify which parent requires each version. Update compatible parents first. Distinct incompatible version requirements may legitimately coexist. A `[patch]` still has to satisfy the original version requirements.

## When to Disable

For internal/unpublished crates:

```toml
[lints.clippy]
cargo = "allow"  # Not publishing, metadata not needed
```

Or selectively:

```toml
[lints.clippy]
cargo = { level = "warn", priority = -1 }
multiple_crate_versions = "allow"  # Acceptable in this project
```

## See Also

- [doc-cargo-metadata](./doc-cargo-metadata.md) - Cargo.toml metadata
- [proj-workspace-deps](./proj-workspace-deps.md) - Workspace dependencies
- [lint-deny-correctness](./lint-deny-correctness.md) - Correctness lints
