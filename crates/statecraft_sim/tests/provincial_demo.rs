use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn interactive_demo_shows_delivery_production_and_restores_checkpoint() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_provincial-demo"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
        b"produce\ndispatch 2\nsave\nday\nproduce\nday\nproduce\nstatus\nload\nstatus\nday\nproduce\nday\nproduce\nstatus\nquit\n",
        )
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("Production batches: steelworks 1, toolworks 0"));
    assert!(text.contains("In transit: 2 t Steel from 0 to 1, arrives day 2"));
    assert!(text.contains("Production batches: steelworks 1, toolworks 1"));
    assert!(text.contains("Accounts: enterprise 36 credits, households 114 credits"));
    let restored = text.split("Restored in-memory checkpoint").nth(1).unwrap();
    assert!(restored.contains("Day 0 | link used 2/2"));
    assert!(restored.contains("In transit: 2 t Steel"));
    assert!(restored.contains("Accounts: enterprise 120 credits, households 30 credits"));
    assert_eq!(
        text.matches("Accounts: enterprise 36 credits, households 114 credits")
            .count(),
        2
    );
}
