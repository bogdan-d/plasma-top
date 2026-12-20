# doc-cargo-metadata

> Fill `Cargo.toml` metadata for published crates

## Why It Matters

Cargo.toml metadata appears on crates.io, in search results, and helps users evaluate your crate. Missing metadata makes your crate look unprofessional, harder to find, and harder to trust. Complete metadata improves discoverability and adoption.

## Bad

```toml
[package]
name = "my-awesome-crate"
version = "0.1.0"
edition = "2024"

[dependencies]
# ...
```

## Good

```toml
[package]
name = "my-awesome-crate"
version = "0.1.0"
edition = "2024"
rust-version = "1.100.1"

# Publishing metadata
description = "A fast, ergonomic HTTP client for Rust"
license = "MIT OR Apache-2.0"
repository = "https://github.com/username/my-awesome-crate"

# Highly recommended
documentation = "https://docs.rs/my-awesome-crate"
readme = "README.md"
keywords = ["http", "client", "async", "networking"]
categories = ["network-programming", "web-programming::http-client"]
authors = ["Your Name <you@example.com>"]
homepage = "https://my-awesome-crate.dev"

# Optional but helpful
include = ["src/**/*", "Cargo.toml", "LICENSE*", "README.md"]

[badges]
maintenance = { status = "actively-developed" }

[dependencies]
# ...
```

## Required Fields for Publishing

| Field | Purpose |
|-------|---------|
| `name` | Crate name on crates.io |
| `version` | Semver version |
| `license` or `license-file` | SPDX license identifier |
| `description` | One-line summary (≤256 chars) |

## Recommended Fields

| Field | Purpose | Example |
|-------|---------|---------|
| `repository` | Link to source code | `https://github.com/user/repo` |
| `documentation` | Link to docs | `https://docs.rs/crate` |
| `readme` | Path to README | `README.md` |
| `keywords` | Search terms (max 5) | `["http", "async"]` |
| `categories` | crates.io categories | `["network-programming"]` |
| `rust-version` | MSRV | `"1.100.1"` |

## Keywords Best Practices

```toml
# Good: specific, searchable terms
keywords = ["json", "serialization", "serde", "parsing"]

# Too generic to help readers find this crate
# keywords = ["rust", "library", "awesome", "fast", "best"]
```

## Categories

Choose from [crates.io categories](https://crates.io/category_slugs):

```toml
categories = [
    "network-programming",
    "web-programming::http-client",
    "asynchronous",
]
```

## License Patterns

Set `license` to an SPDX expression such as `"MIT"` or `"MIT OR Apache-2.0"`. For a custom license, set `license-file = "LICENSE"` instead.

## Include/Exclude

Choose one packaging strategy under `[package]`. Use `include` to list the files to publish.

```toml
include = [
    "src/**/*",
    "Cargo.toml",
    "LICENSE*",
    "README.md",
    "CHANGELOG.md",
]
```

Alternatively, use `exclude` to omit selected paths.

```toml
exclude = [
    "tests/fixtures/large-file.bin",
    ".github/*",
    "benches/*",
]
```

## Verification

Check your package before publishing:

```bash
# See what will be included
cargo package --list

# Check metadata
cargo publish --dry-run
```

## See Also

- [doc-module-inner](./doc-module-inner.md) - Crate-level documentation
- [lint-cargo-metadata](./lint-cargo-metadata.md) - Linting Cargo.toml
- [proj-workspace-deps](./proj-workspace-deps.md) - Workspace management
