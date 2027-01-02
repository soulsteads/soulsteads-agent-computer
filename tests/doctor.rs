#![cfg(target_os = "linux")]

use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn missing_engine_keeps_the_diagnosis_and_prints_a_rootless_retry() {
    let bin = tempfile::tempdir().unwrap();
    // Keep the UID lookup deterministic without invoking an installed runtime.
    let id = bin.path().join("id");
    fs::write(&id, "#!/bin/sh\necho 1000\n").unwrap();
    fs::set_permissions(id, fs::Permissions::from_mode(0o700)).unwrap();

    for (engine, args) in [
        ("Podman", &["doctor"][..]),
        ("Docker", &["--runtime", "docker", "doctor"][..]),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_agent-computer"))
            .env("PATH", bin.path())
            .args(args)
            .output()
            .unwrap();
        let message = String::from_utf8(output.stderr).unwrap();
        assert!(!output.status.success());
        assert!(message.contains(&format!("could not run local {engine}")));
        assert!(message.contains("rootless"));
        assert!(message.contains(&format!("retry agent-computer {}", args.join(" "))));
    }
}
