//! Cheap change detection for the connections page.

use std::fs;
use std::path::Path;
use std::time::Duration;

use super::{CONNECTIONS_PAGE, PageCommandCache, PageCommandStatus};

/// Longest reuse of `ss` output while its sockets are unchanged, bounding how long a socket handed to another process shows its old owner.
const CONNECTIONS_REUSE: Duration = Duration::from_secs(15);
const TCP_LISTEN: &str = "0A";

/// Lists the address and socket inode of every listening IPv4 TCP socket, or `None` when procfs cannot be read.
///
/// `ss -p` walks every process's file descriptors to name the owners, which costs far more than this table. A restarted service gets a new inode even on the same port, so equal lists mean the same sockets.
pub(crate) fn listening_sockets(proc_root: &Path) -> Option<String> {
    let table = fs::read_to_string(proc_root.join("net/tcp")).ok()?;
    let mut sockets = String::new();
    for line in table.lines().skip(1) {
        let mut fields = line.split_ascii_whitespace();
        let (Some(address), Some(TCP_LISTEN), Some(inode)) =
            (fields.nth(1), fields.nth(1), fields.nth(5))
        else {
            continue;
        };
        sockets.push_str(address);
        sockets.push(' ');
        sockets.push_str(inode);
        sockets.push('\n');
    }
    Some(sockets)
}

impl PageCommandCache {
    /// Whether the retained connections output still describes `sockets`.
    pub(crate) fn connections_current(&self, sockets: &str, now: Duration) -> bool {
        self.entries.get(CONNECTIONS_PAGE.id).is_some_and(|state| {
            state.status == PageCommandStatus::Captured
                && state.sockets.as_deref() == Some(sockets)
                && state.latest.as_ref().is_some_and(|sample| {
                    now.saturating_sub(sample.captured_at) < CONNECTIONS_REUSE
                })
        })
    }

    /// Records the sockets listed just before the latest connections attempt.
    pub(crate) fn record_connections_sockets(&mut self, sockets: Option<String>) {
        if let Some(state) = self.entries.get_mut(CONNECTIONS_PAGE.id) {
            state.sockets = sockets;
        }
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests;
