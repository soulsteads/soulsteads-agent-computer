//! Operator-reviewed candidates for a read-only Vela decision.
use crate::{Result, browser, browser_session::Browser, local_decision};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Read as _,
    time::Duration,
};

const MAX_POLICY: u64 = 48 * 1024;
const MAX_TASKS: usize = 8;

pub(super) struct Policy {
    port: u16,
    tasks: BTreeMap<String, Task>,
}

pub(super) struct Task {
    pub(super) url: String,
    intent: String,
    pub(super) targets: Vec<Target>,
}

pub(super) struct Target {
    pub(super) id: String,
    pub(super) role: String,
    pub(super) name: String,
    // Owner activation requires an explicitly reviewed native button ID.
    pub(super) button_id: Option<String>,
    description: String,
}

#[cfg(test)]
impl Target {
    pub(super) fn test_button(name: &str) -> Self {
        Self {
            id: "candidate".into(),
            role: "button".into(),
            name: name.into(),
            button_id: None,
            description: "Example".into(),
        }
    }
}

impl Policy {
    pub(super) fn load(path: &str) -> Result<Self> {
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
        let error = "browser target policy must be a private regular file (chmod 600)";
        if !fs::symlink_metadata(path).is_ok_and(|meta| private(&meta)) {
            return Err(error.into());
        }
        let file = File::open(path).map_err(|_| error)?;
        if !file.metadata().is_ok_and(|meta| private(&meta)) {
            return Err(error.into());
        }
        let mut bytes = Vec::new();
        file.take(MAX_POLICY + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "could not read browser target policy")?;
        if bytes.len() as u64 > MAX_POLICY {
            return Err("browser target policy exceeds 48 KiB".into());
        }
        Self::parse(&bytes)
    }

    fn parse(bytes: &[u8]) -> Result<Self> {
        let value = Value::Object(
            crate::strict_json::parse_object(bytes)
                .map_err(|error| error.to_string())?
                .into_map(),
        );
        fields(&value, &["tasks"], &["port"])?;
        let port = match value.get("port") {
            None => local_decision::DEFAULT_PORT,
            Some(port) => port
                .as_u64()
                .and_then(|port| u16::try_from(port).ok())
                .filter(|&port| port != 0)
                .ok_or("invalid Vela loopback port")?,
        };
        let mut tasks = BTreeMap::new();
        for task in entries(&value["tasks"], 1, MAX_TASKS)? {
            fields(task, &["id", "page", "intent", "targets"], &[])?;
            let task_id = id(&task["id"])?;
            let url = browser::local_file(bounded(&task["page"], 96)?)?;
            let intent = bounded(&task["intent"], 512)?.into();
            let mut ids = BTreeSet::new();
            let mut identities = BTreeSet::new();
            let mut targets = Vec::new();
            for target in entries(&task["targets"], 2, 12)? {
                fields(
                    target,
                    &["id", "role", "name", "description"],
                    &["button_id"],
                )?;
                let id = id(&target["id"])?;
                let role = bounded(&target["role"], 16)?;
                if !matches!(
                    role,
                    "button" | "link" | "tab" | "menuitem" | "checkbox" | "radio"
                ) {
                    return Err("unsupported browser target role".into());
                }
                let name = bounded(&target["name"], 200)?;
                let button_id = target
                    .get("button_id")
                    .map(|value| {
                        if role != "button" {
                            return Err("only reviewed native buttons can have a button_id".into());
                        }
                        // IDs are passed as data and compared literally.
                        bounded(value, 128).map(str::to_owned)
                    })
                    .transpose()?;
                if !ids.insert(id) || !identities.insert((role, name)) {
                    return Err(
                        "browser target IDs and role/name pairs must be unique per task".into(),
                    );
                }
                targets.push(Target {
                    id: id.into(),
                    role: role.into(),
                    name: name.into(),
                    button_id,
                    description: bounded(&target["description"], 512)?.into(),
                });
            }
            if tasks
                .insert(
                    task_id.into(),
                    Task {
                        url,
                        intent,
                        targets,
                    },
                )
                .is_some()
            {
                return Err("browser task IDs must be unique".into());
            }
        }
        Ok(Self { port, tasks })
    }

    pub(super) fn task_ids(&self) -> impl Iterator<Item = &str> {
        self.tasks.keys().map(String::as_str)
    }

    pub(super) fn owner_targets(&self) -> Vec<Value> {
        self.tasks
            .iter()
            .flat_map(|(task_id, task)| {
                task.targets.iter().filter_map(move |target| {
                    target.button_id.as_ref()?;
                    Some(json!({
                        "task":task_id, "target":target.id, "name":target.name,
                        "page":task.url,
                    }))
                })
            })
            .collect()
    }

    pub(super) async fn recommend(&self, browser: &mut Browser, task_id: &str) -> Result<Value> {
        let task = self
            .tasks
            .get(task_id)
            .ok_or("unknown reviewed browser task")?;
        let snapshot = browser.review_targets(task, None).await?;
        let choices: Vec<_> = task
            .targets
            .iter()
            .filter(|target| snapshot.nodes.contains_key(&target.id))
            .map(|target| (target.id.as_str(), target.description.as_str()))
            .collect();
        if choices.len() < 2 {
            return Ok(
                json!({"task":task_id,"target":null,"reason":"insufficient_reviewed_targets"}),
            );
        }
        // The fixed owner intent and descriptions are the only text sent to Vela.
        let decision = local_decision::choose(
            self.port,
            &task.intent,
            &choices,
            Duration::from_millis(3000),
        )
        .await
        .map_err(|error| error.to_string())?;
        let Some(id) = decision.choice else {
            return Ok(json!({"task":task_id,"target":null,"reason":"uncertain"}));
        };
        let node = snapshot
            .nodes
            .get(&id)
            .ok_or("Vela chose an unavailable target")?;
        let current = browser.review_targets(task, Some(&id)).await?;
        if current.document != snapshot.document || current.nodes.get(&id) != Some(node) {
            return Ok(json!({"task":task_id,"target":null,"reason":"target_changed"}));
        }
        Ok(json!({"task":task_id,"target":id,"confidence":decision.confidence}))
    }

    pub(super) async fn activate(
        &self,
        browser: &mut Browser,
        task_id: &str,
        target_id: &str,
    ) -> Result<Value> {
        let task = self
            .tasks
            .get(task_id)
            .ok_or("unknown reviewed browser task")?;
        let target = task
            .targets
            .iter()
            .find(|target| target.id == target_id && target.button_id.is_some())
            .ok_or("target has no owner activation grant")?;
        browser.activate_reviewed(task, target).await?;
        Ok(json!({"activated":true,"task":task_id,"target":target_id}))
    }
}

#[cfg(unix)]
pub(super) fn write_demo(directory: &str) -> Result<()> {
    use std::{
        fs::{DirBuilder, OpenOptions},
        io::Write as _,
        os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _},
        path::Path,
    };
    let directory = Path::new(directory);
    DirBuilder::new()
        .mode(0o700)
        .create(directory)
        .map_err(|error| format!("could not create new private demo directory: {error}"))?;
    for (name, contents) in [
        (
            "targets.json",
            include_bytes!("../examples/browser-targets/targets.json").as_slice(),
        ),
        (
            "report.html",
            include_bytes!("../examples/browser-targets/report.html").as_slice(),
        ),
    ] {
        OpenOptions::new()
            .mode(0o600)
            .create_new(true)
            .write(true)
            .open(directory.join(name))
            .and_then(|mut file| file.write_all(contents))
            .map_err(|error| format!("could not write {name} in the demo directory: {error}"))?;
    }
    println!(
        "Created report.html and targets.json. Import report.html into a disposable workspace and pass targets.json to --vela-browser-targets."
    );
    Ok(())
}

fn fields(value: &Value, required: &[&str], optional: &[&str]) -> Result<()> {
    let object = value
        .as_object()
        .ok_or("browser target policy entries must be objects")?;
    if required.iter().all(|key| object.contains_key(*key))
        && object
            .keys()
            .all(|key| required.contains(&key.as_str()) || optional.contains(&key.as_str()))
    {
        Ok(())
    } else {
        Err("browser target policy has missing or unknown fields".into())
    }
}

fn entries(value: &Value, min: usize, max: usize) -> Result<&[Value]> {
    value
        .as_array()
        .filter(|items| (min..=max).contains(&items.len()))
        .map(Vec::as_slice)
        .ok_or_else(|| format!("browser target policy requires {min} through {max} entries"))
}

fn bounded(value: &Value, max: usize) -> Result<&str> {
    value
        .as_str()
        .filter(|value| {
            !value.trim().is_empty() && value.len() <= max && !value.chars().any(char::is_control)
        })
        .ok_or_else(|| format!("browser target policy expects up to {max} bytes of nonempty text"))
}

fn id(value: &Value) -> Result<&str> {
    let id = bounded(value, 48)?;
    if id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        Ok(id)
    } else {
        Err("browser task and target IDs use ASCII letters, digits, or underscores".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &[u8] = include_bytes!("../examples/browser-targets/targets.json");

    #[test]
    fn policy_uses_only_explicit_task_ids_and_button_grants() {
        let mut fixture: Value = serde_json::from_slice(EXAMPLE).unwrap();
        fixture["tasks"][0]["targets"][1]
            .as_object_mut()
            .unwrap()
            .remove("button_id");
        let policy = Policy::parse(&serde_json::to_vec(&fixture).unwrap()).unwrap();
        assert_eq!(policy.task_ids().collect::<Vec<_>>(), ["report_summary"]);
        assert_eq!(policy.owner_targets().len(), 1);
        assert_eq!(policy.owner_targets()[0]["target"], "summary");
        fixture["tasks"][0]["targets"][0]["role"] = json!("link");
        assert!(Policy::parse(&serde_json::to_vec(&fixture).unwrap()).is_err());
    }

    #[test]
    fn policy_rejects_duplicate_fields_and_duplicate_accessible_identity() {
        assert!(Policy::parse(br#"{"port":8080,"port":8081,"tasks":[]}"#).is_err());
        let mut fixture: Value = serde_json::from_slice(EXAMPLE).unwrap();
        fixture["tasks"][0]["targets"][1]["name"] = json!("Show summary");
        assert!(Policy::parse(&serde_json::to_vec(&fixture).unwrap()).is_err());
    }
}
