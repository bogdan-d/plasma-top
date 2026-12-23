#![allow(clippy::expect_used)]

use super::super::PageCommandAttempt;
use super::*;

#[test]
fn unchanged_listening_sockets_vouch_for_recent_connections_output() {
    let proc_root = std::env::temp_dir().join(format!("plasma-top-sockets-{}", std::process::id()));
    fs::create_dir_all(proc_root.join("net")).expect("net dir");
    let write = |rows: &str| {
        fs::write(
            proc_root.join("net/tcp"),
            format!("  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n{rows}"),
        )
        .expect("tcp table");
        listening_sockets(&proc_root).expect("sockets")
    };
    let listener = |inode: u32| {
        format!(
            "   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 {inode} 1 0 100 0 0 10 0\n"
        )
    };
    let established = "   1: 0100007F:1F90 0100007F:C350 01 00000000:00000000 00:00000000 00000000  1000        0 77 1 0 100 0 0 10 0\n";
    let sockets = write(&listener(41));
    assert_eq!(write(&(listener(41) + established)), sockets);
    let restarted = write(&listener(42));
    assert_ne!(restarted, sockets);

    let captured_at = Duration::from_secs(10);
    let mut cache = PageCommandCache::new();
    assert!(!cache.connections_current(&sockets, captured_at));
    cache.entries.entry("connections").or_default().record(
        &PageCommandAttempt::Completed(String::from("output")),
        captured_at,
    );
    cache.record_connections_sockets(Some(sockets.clone()));

    assert!(cache.connections_current(&sockets, captured_at + Duration::from_secs(14)));
    assert!(!cache.connections_current(&sockets, captured_at + CONNECTIONS_REUSE));
    assert!(!cache.connections_current(&restarted, captured_at));

    cache.entries.entry("connections").or_default().record(
        &PageCommandAttempt::Unavailable(String::from("failed")),
        captured_at,
    );
    assert!(!cache.connections_current(&sockets, captured_at));
    let _ = fs::remove_dir_all(proc_root);
}
