//! Operator preferences kept separate from MCP permission grants.
use crate::Result;
use serde_json::Value;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::{fs, io::Read as _, time::Duration};

const MAX_SETTINGS_BYTES: u64 = 16 * 1024;

#[derive(Clone, Copy)]
pub(super) struct Settings {
    pub(super) viewer_refresh_ms: u64,
    pub(super) decision_timeout: Duration,
}

#[derive(Clone, Default)]
pub(super) struct Preferences {
    #[cfg(target_os = "linux")]
    pub(super) source: Option<PathBuf>,
    current: Arc<RwLock<Settings>>,
}

impl Preferences {
    pub(super) fn open(path: Option<&str>) -> Result<Self> {
        let current = path.map(Settings::load).transpose()?.unwrap_or_default();
        Ok(Self {
            #[cfg(target_os = "linux")]
            source: path.map(PathBuf::from),
            current: Arc::new(RwLock::new(current)),
        })
    }

    pub(super) fn current(&self) -> Settings {
        *self
            .current
            .read()
            .expect("preference reads are infallible")
    }

    #[cfg(target_os = "linux")]
    pub(super) fn replace(&self, updated: Settings) {
        *self
            .current
            .write()
            .expect("preference writes are infallible") = updated;
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            viewer_refresh_ms: 850,
            decision_timeout: Duration::from_millis(3000),
        }
    }
}

impl Settings {
    pub(super) fn load(path: &str) -> Result<Self> {
        Self::parse(&read_private(path, MAX_SETTINGS_BYTES)?)
    }

    pub(super) fn parse(bytes: &[u8]) -> Result<Self> {
        let document =
            crate::strict_json::parse_object(bytes).map_err(|error| error.to_string())?;
        let document = document.as_map();
        if document.get("version").and_then(Value::as_u64) != Some(1) {
            return Err("expected Computer settings version 1".into());
        }
        let integer = |key, default, lower, upper| match document.get(key) {
            None => Ok(default),
            Some(value) => value
                .as_u64()
                .filter(|value| (lower..=upper).contains(value))
                .ok_or_else(|| {
                    format!("Computer setting {key} must be an integer from {lower} to {upper}")
                }),
        };
        let defaults = Self::default();
        Ok(Self {
            viewer_refresh_ms: integer("viewer_refresh_ms", defaults.viewer_refresh_ms, 250, 5000)?,
            decision_timeout: Duration::from_millis(integer(
                "decision_timeout_ms",
                defaults.decision_timeout.as_millis() as u64,
                100,
                12000,
            )?),
        })
    }
}

pub(super) fn read_private(path: &str, max_bytes: u64) -> Result<Vec<u8>> {
    let private = |meta: &fs::Metadata| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            meta.is_file() && meta.mode() & 0o077 == 0
        }
        #[cfg(not(unix))]
        {
            let _ = meta;
            false
        }
    };
    let error = "expected a private regular host file (chmod 600)";
    if !fs::symlink_metadata(path).is_ok_and(|meta| private(&meta)) {
        return Err(error.into());
    }
    let file = fs::File::open(path).map_err(|_| error)?;
    if !file.metadata().is_ok_and(|meta| private(&meta)) {
        return Err(error.into());
    }
    let mut bytes = Vec::new();
    file.take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "could not read the private host file")?;
    if bytes.len() as u64 > max_bytes {
        return Err(format!(
            "private host file exceeds the {max_bytes} byte limit"
        ));
    }
    Ok(bytes)
}

#[cfg(unix)]
pub(super) fn write_private(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    use std::{io::Write as _, os::unix::fs::OpenOptionsExt as _};
    let mut output = fs::OpenOptions::new()
        .mode(0o600)
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| format!("could not create a new private host file: {error}"))?;
    output
        .write_all(bytes)
        .and_then(|()| output.sync_all())
        .map_err(|error| format!("could not save the private host file: {error}"))
}

#[cfg(unix)]
pub(super) fn init(path: &str) -> Result<()> {
    let defaults = Settings::default();
    let json = serde_json::json!({
        "version": 1, "viewer_refresh_ms": defaults.viewer_refresh_ms,
        "decision_timeout_ms": defaults.decision_timeout.as_millis() as u64,
    });
    let mut bytes = serde_json::to_vec_pretty(&json).expect("static preferences serialize");
    bytes.push(b'\n');
    write_private(std::path::Path::new(path), &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_require_the_document_version_and_keep_bounded_defaults() {
        let settings =
            Settings::parse(br#"{"version":1,"viewer_refresh_ms":250,"future":"extension"}"#)
                .unwrap();
        assert_eq!(settings.viewer_refresh_ms, 250);
        assert_eq!(settings.decision_timeout, Duration::from_millis(3000));
        assert!(Settings::parse(br#"{"version":2}"#).is_err());
        assert!(Settings::parse(br#"{"version":1,"decision_timeout_ms":12001}"#).is_err());
    }
}
