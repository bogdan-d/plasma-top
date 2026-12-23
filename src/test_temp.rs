//! Private temporary directories for unit tests.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// Creates a directory no other test can share: parallel tests do read the same clock value, so a timestamp is not unique.
pub(crate) fn unique_temp_dir(label: &str) -> PathBuf {
    loop {
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "plasma-top-{label}-{}-{sequence}",
            std::process::id()
        ));
        match fs::create_dir(&path) {
            Ok(()) => return path,
            // Left behind by a crashed run whose process id was reused.
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => panic!("failed to create {}: {error}", path.display()),
        }
    }
}
