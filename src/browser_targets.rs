//! Operator-reviewed candidates for a read-only Vela decision.
use crate::{
    Result, browser,
    browser_session::{Browser, ReviewedNode},
    local_decision,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

const MAX_POLICY: u64 = 48 * 1024;
const MAX_TASKS: usize = 8;

pub(super) struct Policy {
    port: u16,
    tasks: BTreeMap<String, Task>,
}

pub(super) struct Recommendation {
    pub(super) payload: Value,
    pub(super) node: Option<ReviewedNode>,
}

impl Recommendation {
    fn abstain(task: &str, reason: &str) -> Self {
        Self {
            payload: json!({"task":task,"target":null,"reason":reason}),
            node: None,
        }
    }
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

impl Target {
    pub(super) fn candidate(role: &str, name: &str) -> Self {
        Self {
            id: String::new(),
            role: role.into(),
            name: name.into(),
            button_id: None,
            description: String::new(),
        }
    }
}

pub(super) fn reviewed_role(role: &str) -> bool {
    matches!(
        role,
        "button" | "link" | "tab" | "menuitem" | "checkbox" | "radio"
    )
}

pub(super) fn safe_label(name: &str) -> bool {
    valid_text(name, 200)
}

pub(super) fn safe_button_id(id: &str) -> bool {
    valid_text(id, 128)
}

impl Policy {
    pub(super) fn load(path: &str) -> Result<Self> {
        Self::parse(&crate::settings::read_private(path, MAX_POLICY)?)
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
                if !reviewed_role(role) {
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

    pub(super) fn target_name(&self, task: &str, target_id: &str) -> Option<&str> {
        self.tasks
            .get(task)?
            .targets
            .iter()
            .find(|target| target.id == target_id)
            .map(|target| target.name.as_str())
    }

    pub(super) fn grants_activation(&self, task: &str, target: &str) -> bool {
        self.tasks.get(task).is_some_and(|task| {
            task.targets
                .iter()
                .any(|entry| entry.id == target && entry.button_id.is_some())
        })
    }

    pub(super) fn owner_tasks(&self, page: &str) -> Vec<&str> {
        self.tasks
            .iter()
            .filter(|(_, task)| task.url == page)
            .map(|(id, _)| id.as_str())
            .collect()
    }

    pub(super) fn owner_targets(&self, page: &str) -> Vec<Value> {
        self.tasks
            .iter()
            .filter(|(_, task)| task.url == page)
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

    pub(super) async fn recommend(
        &self,
        browser: &mut Browser,
        task_id: &str,
        timeout: Duration,
    ) -> Result<Value> {
        Ok(self.review(browser, task_id, timeout).await?.payload)
    }

    pub(super) async fn review(
        &self,
        browser: &mut Browser,
        task_id: &str,
        timeout: Duration,
    ) -> Result<Recommendation> {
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
            return Ok(Recommendation::abstain(
                task_id,
                "insufficient_reviewed_targets",
            ));
        }
        // The fixed owner intent and descriptions are the only text sent to Vela.
        let decision =
            match local_decision::choose(self.port, &task.intent, &choices, timeout).await {
                Ok(decision) => decision,
                Err(local_decision::Error::Unavailable | local_decision::Error::Incompatible) => {
                    return Ok(Recommendation::abstain(task_id, "vela_unavailable"));
                }
                Err(local_decision::Error::Deadline) => {
                    return Ok(Recommendation::abstain(task_id, "vela_timeout"));
                }
                Err(error) => return Err(error.to_string()),
            };
        let Some(id) = decision.choice else {
            return Ok(Recommendation::abstain(task_id, "uncertain"));
        };
        let node = snapshot
            .nodes
            .get(&id)
            .ok_or("Vela chose an unavailable target")?;
        let current = browser.review_targets(task, Some(&id)).await?;
        if current.document != snapshot.document || current.nodes.get(&id) != Some(node) {
            return Ok(Recommendation::abstain(task_id, "target_changed"));
        }
        Ok(Recommendation {
            node: current.node(&id),
            payload: json!({"task":task_id,"target":id,"confidence":decision.confidence}),
        })
    }

    pub(super) async fn activate(
        &self,
        browser: &mut Browser,
        task_id: &str,
        target_id: &str,
        recommended: Option<&ReviewedNode>,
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
        browser.activate_reviewed(task, target, recommended).await?;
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
        .filter(|value| valid_text(value, max))
        .ok_or_else(|| format!("browser target policy expects up to {max} bytes of nonempty text"))
}

fn valid_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty()
        && value.len() <= max
        && !value.chars().any(|c| {
            c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

fn id(value: &Value) -> Result<&str> {
    let id = bounded(value, 48)?;
    if id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        Ok(id)
    } else {
        Err("browser task and target IDs use ASCII letters, digits, or underscores".into())
    }
}

#[cfg(unix)]
pub(super) fn setup(
    workspace: &crate::Workspace,
    profile: &str,
    file: &str,
    output: &str,
) -> Result<()> {
    use std::{
        io::{self, BufRead as _, Read as _, Write as _},
        path::Path,
    };

    let output = Path::new(output);
    match std::fs::symlink_metadata(output) {
        Ok(_) => return Err("choose a new private policy filename".into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => (),
        Err(error) => return Err(format!("could not check the policy filename: {error}")),
    }
    let url = browser::local_file(file)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    let candidates = runtime.block_on(async {
        let mut browser = Browser::open(
            &browser::Target::Container(workspace.clone()),
            profile,
            file,
        )
        .await?;
        let candidates = browser.target_candidates(&url).await;
        let closed = browser.close().await;
        candidates.and_then(|candidates| closed.map(|()| candidates))
    })?;
    if candidates.len() < 2 {
        return Err(
            "fewer than two unique, enabled controls are visible on this workspace page".into(),
        );
    }

    let stdin = io::stdin();
    let mut stdin = stdin.lock();
    let mut prompt = |label: &str, max| {
        print!("{label} ");
        io::stdout()
            .flush()
            .map_err(|_| "could not print the setup prompt")?;
        let mut input = String::new();
        let read = (&mut stdin)
            .take(max as u64 + 2)
            .read_line(&mut input)
            .map_err(|_| "could not read the setup choice")?;
        if read == 0 || (!input.ends_with('\n') && read > max) {
            return Err("setup ended before a complete answer".into());
        }
        Ok::<_, String>(input.trim().to_owned())
    };
    println!("Visible controls on {file}");
    for (index, target) in candidates.iter().enumerate() {
        println!("  {}. {} ({})", index + 1, target.name, target.role);
    }
    let selected = prompt(
        "Select 2 to 12 controls by number, separated by spaces.",
        128,
    )?;
    let selected: Vec<_> = selected
        .split_ascii_whitespace()
        .map(|number| {
            number
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .filter(|&n| n < candidates.len())
        })
        .collect::<Option<_>>()
        .ok_or("choose only the listed control numbers")?;
    if !(2..=12).contains(&selected.len())
        || selected.iter().collect::<BTreeSet<_>>().len() != selected.len()
    {
        return Err("choose 2 to 12 different control numbers".into());
    }
    let task_id = json!(prompt("Task ID (letters, digits and underscores)", 48)?);
    id(&task_id)?;
    println!(
        "Vela receives the intent and the descriptions that you write. Keep private page information out of them."
    );
    let intent = json!(prompt("What should this task accomplish?", 512)?);
    bounded(&intent, 512)?;
    let mut targets = Vec::new();
    for (index, selected) in selected.into_iter().enumerate() {
        let target = &candidates[selected];
        let label = format!("What does \"{}\" do?", target.name);
        let description = json!(prompt(&label, 512)?);
        bounded(&description, 512)?;
        let mut entry = json!({
            "id":format!("target_{}", index + 1), "role":target.role, "name":target.name,
            "description": description,
        });
        if let Some(button_id) = &target.button_id {
            let answer = prompt(
                "Allow owner click for this low-risk button? Type yes or press Enter.",
                16,
            )?;
            if answer == "yes" {
                entry["button_id"] = json!(button_id);
            } else if !answer.is_empty() && answer != "no" {
                return Err("answer yes, no, or press Enter".into());
            }
        }
        targets.push(entry);
    }
    let policy = json!({"tasks":[{"id":task_id,"page":file,"intent":intent,"targets":targets}]});
    let mut bytes =
        serde_json::to_vec_pretty(&policy).map_err(|_| "could not encode the browser policy")?;
    bytes.push(b'\n');
    Policy::parse(&bytes)?;
    crate::settings::write_private(output, &bytes)?;
    println!(
        "Saved the reviewed task. Start MCP with --vela-browser-targets and this private policy file."
    );
    Ok(())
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
        let report = "file:///workspace/report.html";
        assert_eq!(policy.owner_targets(report).len(), 1);
        assert_eq!(policy.owner_targets(report)[0]["target"], "summary");
        assert!(
            policy
                .owner_targets("file:///workspace/other.html")
                .is_empty()
        );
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
