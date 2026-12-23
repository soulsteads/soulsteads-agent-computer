//! Opt-in X11 display owned by the Podman guest, never the host display.
use crate::{Result, Workspace, browser::Target, guest_exec_with_limits};
use serde_json::{Value, json};
use std::{process::Stdio, time::Duration};
use tokio::{
    io::AsyncReadExt,
    process::{Child, ChildStdin, Command},
    time::timeout,
};

const WIDTH: u64 = 1024;
const HEIGHT: u64 = 768;
const MAX_FRAME: usize = 4 * 1024 * 1024;

// xvfb-run makes a private Xauthority file, chooses a free display, and kills
// Xvfb on exit. Hold a pipe open for the display lifetime; EOF shuts it down.
// The bare window manager config installs no launcher, terminal, menu, or keys.
// No part of this fixed script takes input supplied by a browser or an agent.
const KEEPALIVE: &str = r#"
set -eu
test -x /usr/bin/openbox && test -x /usr/bin/xdotool && test -x /usr/bin/import
rc="${XAUTHORITY%/*}/agent-computer.xml"
printf '%s\n' '<openbox_config xmlns="http://openbox.org/3.4/rc"><keyboard/><mouse/><menu/></openbox_config>' > "$rc"
/usr/bin/openbox --config-file "$rc" </dev/null >&2 &
manager=$!
trap 'kill "$manager" 2>/dev/null || :' EXIT
printf 'DISPLAY=%s\nXAUTHORITY=%s\n' "$DISPLAY" "$XAUTHORITY"
IFS= read -r ignored || :
"#;

#[derive(Clone)]
pub(super) struct Display {
    display: String,
    authority: String,
}
impl Display {
    pub(super) fn environment(&self) -> [String; 2] {
        [
            format!("DISPLAY={}", self.display),
            format!("XAUTHORITY={}", self.authority),
        ]
    }
}

pub(super) struct Desktop {
    guest: Workspace,
    child: Child,
    keepalive: Option<ChildStdin>,
    display: Display,
}
impl Desktop {
    pub(super) async fn open(target: &Target) -> Result<Self> {
        #[allow(irrefutable_let_patterns)]
        let Target::Container(guest) = target else {
            return Err("desktop requires a Linux Podman workspace".into());
        };
        let target = target.clone();
        let launch = tokio::task::spawn_blocking(move || target.command(true))
            .await
            .map_err(|_| "workspace status check interrupted")??;
        let mut cmd = Command::from(launch);
        let mut child = cmd
            .args([
                "/usr/bin/env",
                "-i",
                "PATH=/usr/bin:/bin",
                "HOME=/workspace",
                "TMPDIR=/tmp",
                "/usr/bin/xvfb-run",
                "-a",
                "-s",
                "-screen 0 1024x768x24 -nolisten tcp -noreset",
                "/bin/sh",
                "-c",
                KEEPALIVE,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| "could not start the guest desktop")?;
        let mut stdout = child
            .stdout
            .take()
            .ok_or("guest desktop has no status pipe")?;
        let mut data = Vec::with_capacity(256);
        let ready = timeout(Duration::from_secs(6), async {
            for _ in 0..256 {
                data.push(stdout.read_u8().await.ok()?);
                if data.iter().filter(|&&byte| byte == b'\n').count() == 2 {
                    return parse_display(std::str::from_utf8(&data).ok()?);
                }
            }
            None
        })
        .await
        .ok()
        .flatten();
        let Some(display) = ready else {
            drop(child.stdin.take());
            let _ = timeout(Duration::from_secs(2), child.wait()).await;
            return Err("guest desktop did not start; install Xvfb, xauth, Openbox, xdotool and ImageMagick in the workspace image".into());
        };
        let keepalive = child.stdin.take();
        Ok(Self {
            guest: guest.clone(),
            child,
            keepalive,
            display,
        })
    }

    pub(super) fn display(&mut self) -> Result<Display> {
        if self
            .child
            .try_wait()
            .map_err(|_| "could not check the guest display")?
            .is_some()
        {
            return Err("guest desktop exited; stop and restart the assigned workspace".into());
        }
        Ok(self.display.clone())
    }

    pub(super) async fn close(mut self) -> Result<()> {
        drop(self.keepalive.take());
        match timeout(Duration::from_secs(4), self.child.wait()).await {
            Ok(Ok(exit)) if exit.success() => Ok(()),
            _ => {
                Err("guest display exit could not be confirmed; stop the assigned workspace".into())
            }
        }
    }

    async fn run(&mut self, argv: Vec<String>, limit: usize) -> Result<Vec<u8>> {
        let display = self.display()?;
        let guest = self.guest.clone();
        tokio::task::spawn_blocking(move || {
            let env = display.environment();
            let mut command = vec![
                "/usr/bin/env",
                "-i",
                "PATH=/usr/bin:/bin",
                "HOME=/workspace",
                "LANG=C.UTF-8",
                &env[0],
                &env[1],
            ];
            command.extend(argv.iter().map(String::as_str));
            let result = guest_exec_with_limits(&guest, &command, None, limit)?;
            if result.code != 0 || result.truncated {
                return Err(
                    "guest display operation failed or exceeded its limit; inspect before retrying"
                        .into(),
                );
            }
            Ok(result.out)
        })
        .await
        .map_err(|_| "guest display worker stopped")?
    }

    pub(super) async fn screenshot(&mut self) -> Result<String> {
        let png = self
            .run(
                ["/usr/bin/import", "-silent", "-window", "root", "png:-"]
                    .map(str::to_owned)
                    .to_vec(),
                MAX_FRAME,
            )
            .await?;
        if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("guest display did not return a PNG".into());
        }
        Ok(encode_png(&png))
    }

    pub(super) async fn input(&mut self, op: &str, args: &Value) -> Result<Value> {
        let argv: Vec<String> = match op {
            "click" => {
                let x = args["x"]
                    .as_u64()
                    .filter(|x| *x < WIDTH)
                    .ok_or("invalid desktop x coordinate")?;
                let y = args["y"]
                    .as_u64()
                    .filter(|y| *y < HEIGHT)
                    .ok_or("invalid desktop y coordinate")?;
                vec![
                    "mousemove".into(),
                    x.to_string(),
                    y.to_string(),
                    "click".into(),
                    "1".into(),
                ]
            }
            "type" => {
                let text = args["text"]
                    .as_str()
                    .filter(|s| {
                        !s.is_empty() && s.len() <= 1024 && !s.chars().any(char::is_control)
                    })
                    .ok_or("desktop text must be at most 1024 bytes without control characters")?;
                vec![
                    "type".into(),
                    "--clearmodifiers".into(),
                    "--".into(),
                    text.into(),
                ]
            }
            "key" => {
                let key = key_symbol(args["key"].as_str().ok_or("invalid desktop key")?)
                    .ok_or("unsupported desktop key")?;
                vec!["key".into(), "--clearmodifiers".into(), key.into()]
            }
            "scroll" => {
                let dy = args["delta_y"]
                    .as_i64()
                    .ok_or("invalid desktop scroll delta")?;
                if dy == 0 {
                    return Ok(json!({"sent":true}));
                }
                let count = dy.unsigned_abs().div_ceil(120).clamp(1, 8).to_string();
                vec![
                    "click".into(),
                    "--repeat".into(),
                    count,
                    if dy < 0 { "4" } else { "5" }.into(),
                ]
            }
            _ => return Err("unknown desktop input".into()),
        };
        let mut command = vec!["/usr/bin/xdotool".to_owned()];
        command.extend(argv);
        self.run(command, 4096).await?;
        Ok(json!({"sent":true}))
    }
}

// The browser transport already expects base64 PNG. Keep the desktop capture
// binary until it is checked, then encode it without another guest process.
fn encode_png(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let (a, b, c) = (
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        );
        let symbol = |index: u8| char::from(ABC[usize::from(index)]);
        output.push(symbol(a >> 2));
        output.push(symbol(((a & 3) << 4) | (b >> 4)));
        output.push(if chunk.len() > 1 {
            symbol(((b & 15) << 2) | (c >> 6))
        } else {
            '='
        });
        output.push(if chunk.len() > 2 { symbol(c & 63) } else { '=' });
    }
    output
}

fn parse_display(input: &str) -> Option<Display> {
    let (display, tail) = input.strip_prefix("DISPLAY=:")?.split_once('\n')?;
    if display.is_empty() || display.len() > 5 || !display.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let authority = tail.strip_prefix("XAUTHORITY=")?.strip_suffix('\n')?;
    let suffix = authority
        .strip_prefix("/tmp/xvfb-run.")?
        .strip_suffix("/Xauthority")?;
    if suffix.len() != 6 || !suffix.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    Some(Display {
        display: format!(":{display}"),
        authority: authority.into(),
    })
}

fn key_symbol(key: &str) -> Option<&'static str> {
    Some(match key {
        "Tab" => "Tab",
        "Shift+Tab" => "shift+Tab",
        "Enter" => "Return",
        "Escape" => "Escape",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "Home" => "Home",
        "End" => "End",
        "Backspace" => "BackSpace",
        "Delete" => "Delete",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_png_encoding_preserves_padding_and_standard_png_prefix() {
        for (bytes, want) in [
            (b"f".as_slice(), "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"\x89PNG\r\n\x1a\n", "iVBORw0KGgo="),
        ] {
            assert_eq!(encode_png(bytes), want);
        }
    }

    #[test]
    fn guest_status_can_name_only_a_local_display_and_private_xvfb_path() {
        assert!(
            parse_display("DISPLAY=:99\nXAUTHORITY=/tmp/xvfb-run.Abc123/Xauthority\n").is_some()
        );
        for invalid in [
            "DISPLAY=host:0\nXAUTHORITY=/tmp/xvfb-run.Abc123/Xauthority\n",
            "DISPLAY=:0\nXAUTHORITY=/root/.Xauthority\n",
            "DISPLAY=:1\nXAUTHORITY=/tmp/xvfb-run.../../Xauthority\n",
            "DISPLAY=:9\nXAUTHORITY=/tmp/xvfb-run.Abc123/Xauthority\nother\n",
        ] {
            assert!(parse_display(invalid).is_none());
        }
        assert!(key_symbol("ctrl+alt+t").is_none());
    }
}
