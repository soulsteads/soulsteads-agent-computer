//! Agent Computer's first browser slice: an offline, sandboxed Chromium run.
use super::{GuestResult, Result, Workspace};
use std::process::Command;

#[derive(Clone)]
pub(super) enum Target {
    Container(Workspace),
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    MicrovmGuest,
}

impl Target {
    pub(super) fn unconfirmed_exit(&self) -> &'static str {
        match self {
            Self::Container(_) => {
                "The last browser exit was not confirmed. Ask the operator to stop and restart the workspace before reconnecting."
            }
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Self::MicrovmGuest => {
                "The last browser exit was not confirmed. Ask the operator to check the guest serial console. Confirm Chromium has stopped before starting a fresh browser service and reconnecting."
            }
        }
    }

    pub(super) fn status(&self) -> Result<serde_json::Value> {
        match self {
            Self::Container(w) => Ok(serde_json::json!({"workspace":w.id,"running":w.running()?})),
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Self::MicrovmGuest => Ok(serde_json::json!({"workspace":"microvm","running":true})),
        }
    }

    pub(super) fn command(&self, _interactive: bool) -> Result<Command> {
        match self {
            Self::Container(w) => {
                if !w.running()? {
                    return Err("start the assigned workspace before opening Chromium".into());
                }
                let mut command = w.runtime.command()?;
                command
                    .arg("exec")
                    .args(_interactive.then_some("-i"))
                    // Docker keeps /tmp read-only. Chromium needs a writable
                    // socket directory that disappears with the container.
                    .args((w.runtime == crate::Runtime::Docker).then_some("--env=TMPDIR=/dev/shm"))
                    .args([
                        "--user=1000:1000",
                        "--env=HOME=/workspace",
                        "--env=XDG_CONFIG_HOME=/workspace/.agent-computer-browser/config",
                        "--env=XDG_CACHE_HOME=/workspace/.agent-computer-browser/cache",
                        "--workdir=/workspace",
                        &w.container,
                    ]);
                if !_interactive {
                    command.args(["/bin/timeout", "-k", "2", "30"]);
                }
                Ok(command)
            }
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Self::MicrovmGuest => Ok(guest_command(_interactive)),
        }
    }

    pub(super) fn page(&self, file: &str) -> Result<String> {
        let url = local_file(file)?;
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        if matches!(self, Self::MicrovmGuest) {
            let meta = std::fs::symlink_metadata(std::path::Path::new("/workspace").join(file))
                .map_err(|_| "choose an existing regular HTML file inside the microVM workspace")?;
            if !meta.is_file() {
                return Err(
                    "choose a regular HTML file, not a symlink, inside the microVM workspace"
                        .into(),
                );
            }
        }
        Ok(url)
    }

    pub(super) fn profile(&self, name: &str) -> Result<String> {
        let flag = profile_path(name)?;
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        if matches!(self, Self::MicrovmGuest) {
            use std::os::unix::fs::MetadataExt;
            let parent = std::path::Path::new("/workspace/.agent-computer-browser");
            let dir = std::fs::symlink_metadata(parent)
                .map_err(|_| "guest browser profile directory is unavailable")?;
            if !dir.is_dir() || dir.mode() & 0o077 != 0 {
                return Err("guest browser profile directory is not private".into());
            }
            match std::fs::symlink_metadata(parent.join(name)) {
                Ok(m) if m.is_dir() && m.uid() == dir.uid() && m.mode() & 0o077 == 0 => {}
                Ok(_) => {
                    return Err(
                        "choose a private guest browser profile directory, not a symlink".into(),
                    );
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err("cannot inspect the guest browser profile".into()),
            }
        }
        Ok(flag)
    }

    fn run(&self, argv: &[&str]) -> Result<GuestResult> {
        let mut cmd = self.command(false)?;
        cmd.args(argv);
        super::capture_workspace_command(cmd, None, super::MAX_OUTPUT)
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn guest_command(interactive: bool) -> Command {
    // The host has no launcher for this target. It is created only by the
    // unprivileged guest entrypoint bound to the VM's dedicated virtio port.
    let mut cmd = Command::new(if interactive {
        "/bin/sh"
    } else {
        "/bin/timeout"
    });
    if !interactive {
        cmd.args(["-k", "2", "30"]);
    }
    cmd.current_dir("/workspace")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", "/workspace")
        .env("LANG", "C.UTF-8");
    cmd
}

pub(super) const CHROMIUM: &str = "/usr/bin/chromium";

pub(super) fn probe(w: &Workspace) -> Result<GuestResult> {
    probe_at(&Target::Container(w.clone()))
}

pub(super) fn probe_at(w: &Target) -> Result<GuestResult> {
    w.run(&[CHROMIUM, "--version"])
}

pub(super) fn doctor(workspace: &Workspace) -> Result<()> {
    let target = Target::Container(workspace.clone());
    let version = probe_at(&target)?;
    if version.code != 0 {
        return Err("Chromium is missing or could not start. Check that the trusted workspace image provides /usr/bin/chromium.".into());
    }
    let result = target.run(&[
        "/bin/sh",
        "-c",
        r#"set -eu
profile=$(/bin/mktemp -d /workspace/.chromium-check.XXXXXXXX)
trap '/bin/rm -rf -- "$profile"' EXIT
/usr/bin/chromium --headless --no-first-run --disable-background-networking --user-data-dir="$profile" --dump-dom about:blank"#,
    ])?;
    let stdout = String::from_utf8_lossy(&result.out);
    let stderr = String::from_utf8_lossy(&result.err);
    if result.code == 0 && stdout.contains("<html") {
        println!("Ready: Chromium rendered a page with the workspace's current sandbox policy.");
        return Ok(());
    }
    let issue = if stderr.contains("sys_chroot(") {
        "Chromium could not create its namespace sandbox. The current container policy denied a required chroot inside it."
    } else if stderr.contains("No usable sandbox")
        || stderr.contains("Failed to move to new namespace")
    {
        "Chromium could not create its namespace sandbox under the current container and host policy."
    } else if stderr.contains("pthread_create")
        || stderr.contains("Resource temporarily unavailable")
    {
        "Chromium could not create the processes or threads it needs under the workspace's resource limits."
    } else if stderr.contains("Zygote process exited prematurely")
        || stderr.contains("Failed to receive hello message from zygote")
    {
        "Chromium's zygote process failed during startup. Check the browser image and its compatibility with the current host and container policies."
    } else if stderr.contains("chrome_crashpad_handler") || stderr.contains("Permission denied") {
        "Chromium could not open writable configuration or profile storage in the workspace."
    } else if matches!(result.code, 124 | 137 | 143) {
        "Chromium did not finish the startup check. Check the workspace's memory, process limits and image."
    } else {
        "Chromium did not render a page in this workspace. Check the trusted image and rootless runtime configuration."
    };
    Err(format!(
        "{issue} See the browser setup guide for sandboxed container and KVM options."
    ))
}

pub(super) fn local_file(file: &str) -> Result<String> {
    if file.len() > 96
        || !(file.ends_with(".html") || file.ends_with(".htm"))
        || !file
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        || !file
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        return Err("choose an HTML file in the workspace root by filename only".into());
    }
    Ok(format!("file:///workspace/{file}"))
}

pub(super) fn profile_path(profile: &str) -> Result<String> {
    if profile.len() > 32
        || !profile
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_lowercase)
        || !profile
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err("profile name must start with a lowercase letter and contain only letters, digits, or hyphens".into());
    }
    Ok(format!(
        "--user-data-dir=/workspace/.agent-computer-browser/{profile}"
    ))
}

pub(super) fn render(w: &Workspace, profile: &str, file: &str) -> Result<GuestResult> {
    render_at(&Target::Container(w.clone()), profile, file)
}

pub(super) fn render_at(w: &Target, profile: &str, file: &str) -> Result<GuestResult> {
    let url = w.page(file)?;
    let profile = w.profile(profile)?;
    // Keep the browser sandbox enabled; no live debugging listener or host browser profile.
    w.run(&[
        CHROMIUM,
        "--headless",
        "--no-first-run",
        "--dump-dom",
        &profile,
        &url,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_not_accept_remote_urls_or_host_paths() {
        assert_eq!(
            local_file("report-v1.html").unwrap(),
            "file:///workspace/report-v1.html"
        );
        for value in [
            "https://example.invalid",
            "file:///etc/test.html",
            "../a.html",
            "dir/a.html",
            "a%2fb.html",
            "a.html#hash",
            "-f.html",
        ] {
            assert!(local_file(value).is_err(), "{value}");
        }
        assert!(profile_path("reports-01").unwrap().ends_with("/reports-01"));
        for value in ["", "../other", "-flag", "a/b", "Chrome", "a b"] {
            assert!(profile_path(value).is_err(), "{value}");
        }
    }
}
