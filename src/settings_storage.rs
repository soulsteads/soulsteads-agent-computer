//! Operator-approved storage for the two portable Computer preferences.
use crate::{
    Result,
    config_cli::{StorageArgs, review_text, status_text},
    config_store::{Error, Intent, Plan, Status, Store},
    product_settings::{
        Change, Constraint, Field, FieldValue, Product, Snapshot, validate_changes,
    },
    settings::Settings,
};
use clap::Parser;
use rustix::fs::{FlockOperation, OFlags, flock};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{Read as _, Write as _},
    os::unix::fs::{MetadataExt as _, OpenOptionsExt as _},
    path::{Path, PathBuf},
};

const PREF_LIMIT: usize = 16 * 1024;
const FIELDS: [(&str, &str, i64, i64, i64); 2] = [
    (
        "viewer_refresh_ms",
        "Viewer refresh interval (ms)",
        850,
        250,
        5000,
    ),
    (
        "decision_timeout_ms",
        "Vela decision timeout (ms)",
        3000,
        100,
        12000,
    ),
];

pub(super) struct Projection {
    path: PathBuf,
    root: PathBuf,
    original: Vec<u8>,
    raw: Map<String, Value>,
    snapshot: Snapshot,
    store: Store,
    binding: String,
}

pub(super) struct Review {
    pub(super) plan: Plan,
    pub(super) receipt: String,
    candidate: Option<Vec<u8>>,
}

fn private_file(path: &Path, write: bool) -> std::result::Result<File, Error> {
    let mut options = OpenOptions::new();
    options
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY).bits() as i32);
    if write {
        options.write(true).create(true).mode(0o600);
    }
    let file = options.open(path).map_err(|_| Error::Unsafe)?;
    let metadata = file.metadata().map_err(|_| Error::Unsafe)?;
    if !metadata.is_file()
        || metadata.nlink() != 1
        || metadata.uid() != rustix::process::geteuid().as_raw()
        || metadata.mode() & 0o7777 != 0o600
    {
        return Err(Error::Unsafe);
    }
    Ok(file)
}

fn private_read(path: &Path) -> std::result::Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    private_file(path, false)?
        .take((PREF_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Unavailable)?;
    if bytes.len() > PREF_LIMIT {
        return Err(Error::Invalid);
    }
    Ok(bytes)
}

fn snapshot(document: &Map<String, Value>) -> std::result::Result<Snapshot, Error> {
    if document.get("version").and_then(Value::as_u64) != Some(1) {
        return Err(Error::Incompatible);
    }
    let fields = FIELDS
        .iter()
        .map(|&(id, label, default, min, max)| {
            let value = match document.get(id) {
                None => default,
                Some(value) => value
                    .as_i64()
                    .filter(|number| (min..=max).contains(number))
                    .ok_or(Error::Invalid)?,
            };
            Ok(Field {
                id: id.into(),
                label: label.into(),
                value: FieldValue::Integer(value),
                constraint: Constraint::Integer { min, max },
                restart_required: false,
            })
        })
        .collect::<std::result::Result<Vec<_>, Error>>()?;
    Ok(Snapshot { fields })
}

impl Projection {
    pub(super) fn load(path: &Path) -> std::result::Result<Self, Error> {
        let path = std::path::absolute(path).map_err(|_| Error::Invalid)?;
        let root = path.parent().ok_or(Error::Invalid)?.to_owned();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or(Error::Invalid)?;
        let mut hash = Sha256::new();
        hash.update(b"computer-preferences-instance-v1\0");
        hash.update(name.as_bytes());
        let binding = format!("{:x}", hash.finalize());
        let store = Store::new(&root, Product::Computer, &binding)?;
        let original = private_read(&path)?;
        let raw = crate::strict_json::parse_object(&original)
            .map_err(|_| Error::Invalid)?
            .into_map();
        let snapshot = snapshot(&raw)?;
        Settings::parse(&original).map_err(|_| Error::Invalid)?;
        Ok(Self {
            path,
            root,
            original,
            raw,
            snapshot,
            store,
            binding,
        })
    }

    pub(super) async fn status(&self) -> std::result::Result<Status, Error> {
        self.store.status(&self.snapshot).await
    }

    fn confirmation(&self, plan: &Plan) -> String {
        let mut hash = Sha256::new();
        hash.update(b"computer-preferences-review-v1\0");
        hash.update(plan.confirmation.as_bytes());
        hash.update(&self.original);
        format!("{:x}", hash.finalize())
    }

    pub(super) async fn preview(&self, intent: &Intent) -> std::result::Result<Review, Error> {
        let plan = self.store.preview(&self.snapshot, intent).await?;
        let receipt = self.confirmation(&plan);
        let candidate = if plan.changes.is_empty() {
            None
        } else {
            Some(self.candidate(&plan.changes)?)
        };
        Ok(Review {
            plan,
            receipt,
            candidate,
        })
    }

    fn candidate(&self, changes: &[Change]) -> std::result::Result<Vec<u8>, Error> {
        validate_changes(&self.snapshot, changes).map_err(|_| Error::Invalid)?;
        let mut updated = self.raw.clone();
        for change in changes {
            let FieldValue::Integer(value) = change.value else {
                return Err(Error::Invalid);
            };
            updated.insert(change.field.clone(), value.into());
        }
        let mut encoded = serde_json::to_vec_pretty(&updated).map_err(|_| Error::Invalid)?;
        encoded.push(b'\n');
        if encoded.len() > PREF_LIMIT || Settings::parse(&encoded).is_err() {
            return Err(Error::Invalid);
        }
        Ok(encoded)
    }

    pub(super) async fn confirm(
        &self,
        intent: &Intent,
        review: Review,
        expected: &str,
    ) -> std::result::Result<(Status, Settings), Error> {
        if review.receipt != expected || self.confirmation(&review.plan) != expected {
            return Err(Error::Conflict);
        }
        let lock = private_file(
            &self
                .root
                .join(format!(".computer-prefs-{}.lock", self.binding)),
            true,
        )?;
        flock(&lock, FlockOperation::NonBlockingLockExclusive).map_err(|_| Error::Conflict)?;
        if private_read(&self.path)? != self.original {
            return Err(Error::Conflict);
        }
        let stage = if let Some(bytes) = &review.candidate {
            let mut file =
                tempfile::NamedTempFile::new_in(&self.root).map_err(|_| Error::Unavailable)?;
            file.write_all(bytes)
                .and_then(|()| file.as_file().sync_all())
                .map_err(|_| Error::Unavailable)?;
            Some(file)
        } else {
            None
        };
        self.store
            .commit(&self.snapshot, intent, &review.plan.confirmation)
            .await?;
        if private_read(&self.path).ok().as_deref() != Some(&self.original) {
            return Err(Error::Unconfirmed);
        }
        if let Some(file) = stage {
            file.persist(&self.path).map_err(|_| Error::Unconfirmed)?;
            File::open(&self.root)
                .and_then(|directory| directory.sync_all())
                .map_err(|_| Error::Unconfirmed)?;
        }
        let current = Self::load(&self.path).map_err(|_| Error::Unconfirmed)?;
        let expected = review.candidate.as_deref().unwrap_or(&self.original);
        if current.original != expected {
            return Err(Error::Unconfirmed);
        }
        let status = current.status().await.map_err(|_| Error::Unconfirmed)?;
        if status.local_changed
            || status.backend != review.plan.backend
            || status.scope != review.plan.scope
            || Some(status.revision) != review.plan.revision.checked_add(1)
        {
            return Err(Error::Unconfirmed);
        }
        let settings = Settings::parse(&current.original).map_err(|_| Error::Unconfirmed)?;
        Ok((status, settings))
    }
}

#[derive(Parser)]
#[command(name = "agent-computer settings storage")]
struct Command {
    preferences: PathBuf,
    #[command(flatten)]
    storage: StorageArgs,
}

pub(super) fn cli(arguments: &[&str]) -> Result<()> {
    let command =
        match Command::try_parse_from(
            ["agent-computer settings storage"]
                .into_iter()
                .chain(arguments.iter().copied()),
        ) {
            Ok(command) => command,
            Err(error) if error.kind() == clap::error::ErrorKind::DisplayHelp => {
                print!("{error}");
                return Ok(());
            }
            Err(_) => return Err(
                "Invalid settings storage arguments. Run agent-computer settings storage --help."
                    .into(),
            ),
        };
    let source = Projection::load(&command.preferences).map_err(|error| error.to_string())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Could not start settings storage.")?;
    runtime.block_on(async {
        let intent = command
            .storage
            .request()
            .map_err(|error| error.to_string())?;
        let (status, review) = match intent {
            None => (
                Some(source.status().await.map_err(|error| error.to_string())?),
                None,
            ),
            Some(intent) => {
                let mut review = source
                    .preview(&intent)
                    .await
                    .map_err(|error| error.to_string())?;
                if let Some(receipt) = &command.storage.confirmation {
                    let (status, _) = source
                        .confirm(&intent, review, receipt)
                        .await
                        .map_err(|error| error.to_string())?;
                    (Some(status), None)
                } else {
                    review.plan.confirmation = review.receipt;
                    (None, Some(review.plan))
                }
            }
        };
        let result = if let Some(status) = status {
            if command.storage.json {
                serde_json::to_string(&status).expect("status serializes")
            } else {
                status_text(&status)
            }
        } else {
            let review = review.expect("status or review");
            if command.storage.json {
                serde_json::to_string(&review).expect("review serializes")
            } else {
                review_text(&review)
            }
        };
        println!("{result}");
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    #[tokio::test]
    async fn sqlite_review_binds_the_file_and_updates_only_portable_preferences() {
        let root = tempfile::tempdir().unwrap();
        std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        let path = root.path().canonicalize().unwrap().join("preferences.json");
        let mut file = private_file(&path, true).unwrap();
        let before = br#"{"version":1,"viewer_refresh_ms":500,"future":"original"}"#;
        file.write_all(before).unwrap();
        drop(file);

        let source = Projection::load(&path).unwrap();
        let intent = Intent::Local {};
        let review = source.preview(&intent).await.unwrap();
        let receipt = review.receipt.clone();
        assert_eq!(source.status().await.unwrap().revision, 0);
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let (status, _) = source.confirm(&intent, review, &receipt).await.unwrap();
        assert_eq!(status.revision, 1);

        let edited = br#"{"version":1,"viewer_refresh_ms":950,"future":"local"}"#;
        std::fs::write(&path, edited).unwrap();
        let source = Projection::load(&path).unwrap();
        let pull = Intent::Pull {};
        let stale = source.preview(&pull).await.unwrap();
        let receipt = stale.receipt.clone();
        std::fs::write(&path, [edited.as_slice(), b"\n"].concat()).unwrap();
        assert!(matches!(
            source.confirm(&pull, stale, &receipt).await,
            Err(Error::Conflict)
        ));
        assert_eq!(source.status().await.unwrap().revision, 1);

        let source = Projection::load(&path).unwrap();
        let review = source.preview(&pull).await.unwrap();
        let receipt = review.receipt.clone();
        let (status, settings) = source.confirm(&pull, review, &receipt).await.unwrap();
        assert_eq!(status.revision, 2);
        assert_eq!(settings.viewer_refresh_ms, 500);
        let saved = Projection::load(&path).unwrap();
        assert_eq!(saved.raw["future"], "local");
    }
}
