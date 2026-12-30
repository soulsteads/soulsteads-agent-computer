//! One offline, workspace-bound Chromium session over a private DevTools pipe.
use super::{
    Result,
    browser::{self, Target},
    browser_targets::{Target as ReviewedTarget, Task},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
    time::{Instant, sleep, timeout},
};

const INPUT_CLOSED: &str = "Chromium's input pipe closed";
const OUTPUT_CLOSED: &str = "Chromium's output pipe closed before a complete response";
const MAX_FRAME: u64 = 2 * 1024 * 1024;
const CALL_TIMEOUT: Duration = Duration::from_secs(8);
const WIDTH: u64 = 1024;
const HEIGHT: u64 = 768;
const MAX_TABS: usize = 4;

const START_TARGET_REVIEW: &str = r#"(() => {
    globalThis.agentComputerReview?.observer.disconnect();
    const review = {changed: false, observer: new MutationObserver(() => { review.changed = true; })};
    review.observer.observe(document, {subtree: true, childList: true, attributes: true, characterData: true});
    globalThis.agentComputerReview = review;
})()"#;
const STOP_TARGET_REVIEW: &str = r#"(() => {
    globalThis.agentComputerReview?.observer.disconnect();
    delete globalThis.agentComputerReview;
})()"#;

// Run in Chromium's isolated world against the exact DOM object from the AX
// tree. Only a boolean leaves the page. Checking and activating are synchronous
// so a guest event cannot substitute a different element between the two.
const CHECK_TARGET: &str = r#"function (url, buttonId, name, mode) {
    if (mode === 2) {
        const review = globalThis.agentComputerReview;
        if (!review) return false;
        const changed = review.changed || review.observer.takeRecords().length;
        review.observer.disconnect();
        delete globalThis.agentComputerReview;
        if (changed) return false;
    }
    if (location.href !== url || this.ownerDocument !== document ||
        this.getRootNode() !== document || !this.isConnected ||
        this.matches(':disabled') || this.closest('[inert],[aria-disabled="true"]')) return false;
    for (let element = this; element; element = element.parentElement) {
        const style = getComputedStyle(element);
        if (style.visibility !== 'visible' || Number(style.opacity) === 0) return false;
    }
    const rect = this.getBoundingClientRect();
    const x = rect.left + rect.width / 2;
    const y = rect.top + rect.height / 2;
    if (rect.width <= 0 || rect.height <= 0 || x < 0 || y < 0 ||
        x >= innerWidth || y >= innerHeight || !this.contains(document.elementFromPoint(x, y))) return false;
    if (mode === 0) return true;
    if (!(this instanceof HTMLButtonElement) || this.type !== 'button' ||
        this.id !== buttonId || (this.hasAttribute('role') && this.getAttribute('role') !== 'button') ||
        this.hasAttribute('aria-labelledby') || this.childElementCount !== 0 ||
        document.querySelectorAll('#' + CSS.escape(buttonId)).length !== 1) return false;
    const label = this.getAttribute('aria-label') ?? this.textContent;
    if (label.trim().replace(/\s+/g, ' ') !== name) return false;
    for (const pseudo of ['::before', '::after']) {
        if (!['normal', 'none'].includes(getComputedStyle(this, pseudo).content)) return false;
    }
    if (mode === 2) HTMLButtonElement.prototype.click.call(this);
    return true;
}"#;

#[derive(PartialEq, Eq)]
pub(super) struct Document {
    tab: u64,
    frame: String,
    loader: String,
}

pub(super) struct ReviewSnapshot {
    pub(super) document: Document,
    pub(super) nodes: BTreeMap<String, u64>,
}

pub(super) struct ReviewedNode {
    document: Document,
    node: u64,
}

impl ReviewSnapshot {
    pub(super) fn node(self, id: &str) -> Option<ReviewedNode> {
        Some(ReviewedNode {
            document: self.document,
            node: *self.nodes.get(id)?,
        })
    }
}

#[derive(Clone, Copy)]
enum TargetCheck {
    Visible = 0,
    NativeButton = 1,
    Activate = 2,
}

struct Tab {
    target: String,
    session: String,
}

pub(super) struct Browser {
    target: Target,
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    sequence: u64,
    tabs: BTreeMap<u64, Tab>,
    active: Option<u64>,
    next_tab: u64,
    healthy: bool,
}

fn startup_error(target: &Target, error: String) -> String {
    if error != INPUT_CLOSED && error != OUTPUT_CLOSED {
        return error;
    }
    let w = match target {
        Target::Container(w) => w,
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        Target::MicrovmGuest => {
            return format!(
                "{error}. Ask the operator to check Chromium startup on the guest serial console."
            );
        }
    };
    let engine = match w.runtime {
        crate::Runtime::Podman => "",
        crate::Runtime::Docker => " --runtime docker",
    };
    format!(
        "{error}. Run agent-computer{engine} browser doctor {} to check Chromium startup.",
        w.id
    )
}

impl Browser {
    pub(super) async fn open(workspace: &Target, profile: &str, file: &str) -> Result<Self> {
        let profile = workspace.profile(profile)?;
        workspace.page(file)?;
        let w = workspace.clone();
        let launch = tokio::task::spawn_blocking(move || w.command(true))
            .await
            .map_err(|_| "workspace status check interrupted")??;

        // Keep regular output separate from Chromium's private DevTools pipe.
        let mut command = Command::from(launch);
        if matches!(workspace, Target::Container(_)) {
            command.arg("/bin/sh");
        }
        let mut child = command
            .args([
                "-c",
                r#"exec "$@" 3<&0 4>&1 1>&2"#,
                "agent-computer-browser",
                browser::CHROMIUM,
                "--headless",
                "--no-first-run",
                "--remote-debugging-pipe",
                &profile,
                "about:blank",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("could not launch Chromium in the workspace: {e}"))?;
        let input = child
            .stdin
            .take()
            .ok_or("browser input pipe is unavailable")?;
        let output = BufReader::new(
            child
                .stdout
                .take()
                .ok_or("browser output pipe is unavailable")?,
        );
        let mut session = Self {
            target: workspace.clone(),
            child,
            input,
            output,
            sequence: 0,
            tabs: BTreeMap::new(),
            active: None,
            next_tab: 1,
            healthy: true,
        };
        session
            .open_tab(file)
            .await
            .map_err(|error| startup_error(workspace, error))?;
        Ok(session)
    }

    pub(super) fn list_tabs(&self) -> Result<Value> {
        if !self.healthy {
            return Err(
                "browser tab state is uncertain; close this browser before continuing".into(),
            );
        }
        Ok(json!({"active_tab":self.active, "tabs":self.tabs.keys().collect::<Vec<_>>() }))
    }

    pub(super) async fn open_tab(&mut self, file: &str) -> Result<Value> {
        self.target.page(file)?;
        if self.tabs.len() >= MAX_TABS {
            return Err("browser has the maximum of four managed tabs".into());
        }
        let id = self.next_tab;
        self.next_tab = id.checked_add(1).ok_or("no browser tab IDs remain")?;
        let previous = self.active;
        let target = self
            .call("Target.createTarget", json!({"url":"about:blank"}), false)
            .await?;
        let Some(target) = target["targetId"].as_str().map(str::to_owned) else {
            self.healthy = false;
            return Err("Chromium did not return a target".into());
        };
        let opened = self.attach_tab(id, &target, file).await;
        if opened.is_err() {
            self.tabs.remove(&id);
            self.active = previous;
            if !self.close_target(&target).await.unwrap_or(false) {
                self.healthy = false;
            } else if let Some(previous) = previous {
                // Opening a new tab can change Chromium's focus even when it fails.
                if self.select_tab(previous).await.is_err() {
                    self.healthy = false;
                }
            }
        }
        opened
    }

    async fn attach_tab(&mut self, id: u64, target: &str, file: &str) -> Result<Value> {
        let attached = self
            .call(
                "Target.attachToTarget",
                json!({"targetId":target,"flatten":true}),
                false,
            )
            .await?;
        let session = attached["sessionId"]
            .as_str()
            .ok_or("Chromium did not attach to the page")?
            .to_owned();
        self.tabs.insert(
            id,
            Tab {
                target: target.to_owned(),
                session,
            },
        );
        self.select_tab(id).await?;
        self.call(
            "Emulation.setDeviceMetricsOverride",
            json!({"width":WIDTH,"height":HEIGHT,"deviceScaleFactor":1,"mobile":false}),
            true,
        )
        .await?;
        let result = self.navigate(file).await?;
        Ok(json!({"active_tab":id,"url":result["url"],"ready":true}))
    }

    pub(super) async fn select_tab(&mut self, id: u64) -> Result<Value> {
        let target = &self
            .tabs
            .get(&id)
            .ok_or("unknown managed browser tab")?
            .target;
        self.call("Target.activateTarget", json!({"targetId":target}), false)
            .await?;
        self.active = Some(id);
        Ok(json!({"active_tab":id}))
    }

    async fn close_target(&mut self, target: &str) -> Result<bool> {
        let response = self
            .call("Target.closeTarget", json!({"targetId":target}), false)
            .await?;
        if response["success"].as_bool() != Some(true) {
            return Ok(false);
        }
        // Chromium acknowledges the request before the target necessarily disappears.
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let response = self.call("Target.getTargets", json!({}), false).await?;
            let targets = response["targetInfos"]
                .as_array()
                .ok_or("Chromium did not return a target list")?;
            if !targets.iter().any(|entry| entry["targetId"] == target) {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            sleep(Duration::from_millis(50)).await;
        }
    }

    pub(super) async fn close_tab(&mut self, id: u64) -> Result<Value> {
        let target = self
            .tabs
            .get(&id)
            .ok_or("unknown managed browser tab")?
            .target
            .clone();
        if self.tabs.len() == 1 {
            return Err("use browser_close to close the last managed tab".into());
        }
        if !self.close_target(&target).await.unwrap_or(false) {
            self.healthy = false;
            return Err("Chromium did not confirm the tab closed".into());
        }
        self.tabs.remove(&id);
        if self.active == Some(id) {
            self.active = None;
            let next = *self.tabs.keys().next().expect("remaining tab");
            if self.select_tab(next).await.is_err() {
                self.healthy = false;
                return Err("closed the tab but could not confirm the next active tab".into());
            }
        }
        Ok(json!({"closed_tab":id,"active_tab":self.active}))
    }

    async fn call(&mut self, method: &str, params: Value, page: bool) -> Result<Value> {
        if !self.healthy {
            return Err(
                "browser session lost its DevTools connection; close it before opening a new one"
                    .into(),
            );
        }
        self.sequence += 1;
        let id = self.sequence;
        let mut request = json!({"id":id,"method":method,"params":params});
        if page {
            let page = self
                .active
                .and_then(|id| self.tabs.get(&id))
                .ok_or("no active managed browser tab")?;
            request["sessionId"] = json!(page.session);
        }
        let mut data = serde_json::to_vec(&request).map_err(|e| e.to_string())?;
        data.push(0);
        let exchange = timeout(CALL_TIMEOUT, async {
            self.input
                .write_all(&data)
                .await
                .map_err(|_| INPUT_CLOSED)?;
            self.input.flush().await.map_err(|_| INPUT_CLOSED)?;
            loop {
                let mut frame = Vec::new();
                let count = (&mut self.output)
                    .take(MAX_FRAME + 1)
                    .read_until(0, &mut frame)
                    .await
                    .map_err(|_| "could not read Chromium output")?;
                if count as u64 > MAX_FRAME {
                    return Err("Chromium returned an oversized frame");
                }
                if frame.pop() != Some(0) {
                    return Err(OUTPUT_CLOSED);
                }
                let msg: Value =
                    serde_json::from_slice(&frame).map_err(|_| "invalid Chromium response")?;
                if msg.get("id").and_then(Value::as_u64) == Some(id) {
                    return Ok(msg);
                }
            }
        })
        .await;
        match exchange {
            Ok(Ok(msg)) if msg.get("error").is_some() => Err(format!("Chromium rejected {method}")),
            Ok(Ok(msg)) => msg
                .get("result")
                .cloned()
                .ok_or_else(|| "Chromium returned an incomplete response".into()),
            Ok(Err(msg)) => {
                self.healthy = false;
                Err(msg.into())
            }
            Err(_) => {
                self.healthy = false;
                Err(format!(
                    "Chromium did not confirm {method}; inspect before retrying"
                ))
            }
        }
    }

    pub(super) async fn navigate(&mut self, file: &str) -> Result<Value> {
        let url = self.target.page(file)?;
        let r = self.call("Page.navigate", json!({"url":url}), true).await?;
        if r.get("errorText").is_some() {
            return Err("Chromium could not open the workspace HTML file".into());
        }
        // This expression is fixed; no client-provided JavaScript is evaluated.
        let deadline = Instant::now() + Duration::from_secs(4);
        loop {
            let state = self
                .call(
                    "Runtime.evaluate",
                    json!({
                        "expression":"({url:location.href,state:document.readyState})",
                        "returnByValue":true
                    }),
                    true,
                )
                .await?;
            let value = &state["result"]["value"];
            if value["url"] == url
                && matches!(value["state"].as_str(), Some("interactive" | "complete"))
            {
                return Ok(json!({"url":url,"ready":true}));
            }
            if Instant::now() >= deadline {
                return Err(
                    "workspace HTML did not become ready; inspect the page before retrying".into(),
                );
            }
            sleep(Duration::from_millis(80)).await;
        }
    }

    pub(super) async fn inspect(&mut self) -> Result<Value> {
        let status = self.call("Runtime.evaluate", json!({
            "expression":"({title:document.title.slice(0,200),url:location.href.slice(0,2048),readyState:document.readyState,activeElement:document.activeElement?.tagName??null})",
            "returnByValue":true
        }), true).await?;
        let tree = self
            .call("Accessibility.getFullAXTree", json!({"depth":4}), true)
            .await?;
        Ok(
            json!({"active_tab":self.active,"page":status["result"]["value"],"viewport":{"width":WIDTH,"height":HEIGHT},"nodes":summarize(&tree)}),
        )
    }

    async fn main_frame(&mut self) -> Result<Value> {
        let mut frame = self.call("Page.getFrameTree", json!({}), true).await?;
        Ok(frame["frameTree"]["frame"].take())
    }

    pub(super) async fn viewer_page(&mut self) -> Result<Option<String>> {
        let frame = self.main_frame().await?;
        if frame["urlFragment"]
            .as_str()
            .is_some_and(|hash| !hash.is_empty())
            || frame["unreachableUrl"]
                .as_str()
                .is_some_and(|url| !url.is_empty())
        {
            return Ok(None);
        }
        Ok(frame["url"].as_str().map(str::to_owned))
    }

    async fn reviewed_document(&mut self, url: &str) -> Result<Document> {
        let frame = self.main_frame().await?;
        if frame["url"].as_str() != Some(url)
            || frame["urlFragment"]
                .as_str()
                .is_some_and(|hash| !hash.is_empty())
            || frame["unreachableUrl"]
                .as_str()
                .is_some_and(|url| !url.is_empty())
        {
            return Err("the active page is not the task's reviewed workspace file".into());
        }
        Ok(Document {
            tab: self.active.ok_or("no active managed browser tab")?,
            frame: frame["id"]
                .as_str()
                .ok_or("Chromium did not return a frame ID")?
                .into(),
            loader: frame["loaderId"]
                .as_str()
                .filter(|id| !id.is_empty())
                .ok_or("Chromium did not return a document loader ID")?
                .into(),
        })
    }

    async fn review_context(&mut self, document: &Document) -> Result<u64> {
        let world = self
            .call(
                "Page.createIsolatedWorld",
                json!({"frameId":document.frame,"worldName":"agent-computer-reviewed-targets"}),
                true,
            )
            .await?;
        world["executionContextId"]
            .as_u64()
            .ok_or_else(|| "Chromium did not create a target review context".into())
    }

    async fn review_tree(&mut self, document: &Document) -> Result<Vec<Value>> {
        // Do not truncate the AX tree: a second exact match is ambiguity.
        let mut tree = self
            .call(
                "Accessibility.getFullAXTree",
                json!({"frameId":document.frame}),
                true,
            )
            .await?;
        let Value::Array(nodes) = tree["nodes"].take() else {
            return Err("Chromium did not return the accessibility tree".into());
        };
        Ok(nodes)
    }

    pub(super) async fn review_targets(
        &mut self,
        task: &Task,
        selected: Option<&str>,
    ) -> Result<ReviewSnapshot> {
        let document = self.reviewed_document(&task.url).await?;
        let context = self.review_context(&document).await?;
        let tree = self.review_tree(&document).await?;
        let mut nodes = BTreeMap::new();
        for target in task
            .targets
            .iter()
            .filter(|target| selected.is_none_or(|id| id == target.id))
        {
            if let Some(node) = unique_reviewed_node(&tree, target)
                && self
                    .check_target(&task.url, target, context, node, TargetCheck::Visible)
                    .await?
            {
                nodes.insert(target.id.clone(), node);
            }
        }
        if self.reviewed_document(&task.url).await? != document {
            return Err("the reviewed browser document changed".into());
        }
        Ok(ReviewSnapshot { document, nodes })
    }

    pub(super) async fn target_candidates(&mut self, url: &str) -> Result<Vec<ReviewedTarget>> {
        let document = self.reviewed_document(url).await?;
        let context = self.review_context(&document).await?;
        let tree = self.review_tree(&document).await?;
        let mut candidates = Vec::new();
        for ax in &tree {
            if ax["ignored"].as_bool() != Some(false) {
                continue;
            }
            let (Some(role), Some(name)) =
                (ax["role"]["value"].as_str(), ax["name"]["value"].as_str())
            else {
                continue;
            };
            if !crate::browser_targets::reviewed_role(role)
                || !crate::browser_targets::safe_label(name)
            {
                continue;
            }
            let mut candidate = ReviewedTarget::candidate(role, name);
            let Some(node) = unique_reviewed_node(&tree, &candidate) else {
                continue;
            };
            if !self
                .check_target(url, &candidate, context, node, TargetCheck::Visible)
                .await?
            {
                continue;
            }
            if role == "button" {
                let node_desc = self
                    .call("DOM.describeNode", json!({"backendNodeId":node}), true)
                    .await?;
                if node_desc["node"]["nodeName"].as_str() == Some("BUTTON")
                    && let Some(button_id) = node_desc["node"]["attributes"]
                        .as_array()
                        .and_then(|attrs| {
                            attrs
                                .as_chunks::<2>()
                                .0
                                .iter()
                                .find(|[name, _]| name == "id")
                        })
                        .and_then(|[_, value]| value.as_str())
                        .filter(|id| crate::browser_targets::safe_button_id(id))
                {
                    candidate.button_id = Some(button_id.to_owned());
                    if !self
                        .check_target(url, &candidate, context, node, TargetCheck::NativeButton)
                        .await?
                    {
                        candidate.button_id = None;
                    }
                }
            }
            candidates.push(candidate);
            if candidates.len() == 24 {
                break;
            }
        }
        if self.reviewed_document(url).await? != document {
            return Err("the reviewed browser document changed".into());
        }
        Ok(candidates)
    }

    async fn check_target(
        &mut self,
        url: &str,
        target: &ReviewedTarget,
        context: u64,
        node: u64,
        check: TargetCheck,
    ) -> Result<bool> {
        let resolved = self.call(
            "DOM.resolveNode",
            json!({"backendNodeId":node,"executionContextId":context,"objectGroup":"reviewed-target"}),
            true,
        ).await;
        let resolved = match resolved {
            Ok(value) => value,
            Err(_) if self.healthy => return Ok(false),
            Err(error) => return Err(error),
        };
        let object = resolved["object"]["objectId"]
            .as_str()
            .ok_or("Chromium did not resolve the reviewed node")?;
        let args = [
            json!(url),
            json!(target.button_id),
            json!(target.name),
            json!(check as u8),
        ];
        let result = self
            .call(
                "Runtime.callFunctionOn",
                json!({
                    "functionDeclaration":CHECK_TARGET, "objectId":object,
                    "arguments":args.map(|value| json!({"value":value})), "returnByValue":true,
                }),
                true,
            )
            .await;
        if self.healthy {
            let _ = self
                .call("Runtime.releaseObject", json!({"objectId":object}), true)
                .await;
        }
        let result = result?;
        if result.get("exceptionDetails").is_some() && matches!(check, TargetCheck::Activate) {
            return Err(
                "Chromium did not confirm activation; inspect the page before retrying".into(),
            );
        }
        Ok(result["result"]["value"].as_bool() == Some(true))
    }

    pub(super) async fn activate_reviewed(
        &mut self,
        task: &Task,
        target: &ReviewedTarget,
        recommended: Option<&ReviewedNode>,
    ) -> Result<()> {
        // Owner requests always resolve afresh and never use a model decision.
        let document = self.reviewed_document(&task.url).await?;
        if recommended.is_some_and(|review| review.document != document) {
            return Err(
                "The recommended button changed. Ask Vela again or pick it manually.".into(),
            );
        }
        let context = self.review_context(&document).await?;
        let evaluate = |expression| json!({"expression":expression,"contextId":context});
        let started = self
            .call("Runtime.evaluate", evaluate(START_TARGET_REVIEW), true)
            .await?;
        if started.get("exceptionDetails").is_some() {
            return Err("Chromium could not monitor the reviewed document".into());
        }
        let result = async {
            let tree = self.review_tree(&document).await?;
            let node = unique_reviewed_node(&tree, target);
            if recommended.is_some_and(|review| node != Some(review.node)) {
                return Err(
                    "The recommended button changed. Ask Vela again or pick it manually.".into(),
                );
            }
            let node = node.ok_or("reviewed target is unavailable or ambiguous")?;
            self.check_target(&task.url, target, context, node, TargetCheck::Activate)
                .await
        }
        .await;
        if self.healthy && !matches!(result, Ok(true)) {
            let _ = self
                .call("Runtime.evaluate", evaluate(STOP_TARGET_REVIEW), true)
                .await;
        }
        if !result? {
            return Err("reviewed button no longer matches or is unavailable".into());
        }
        Ok(())
    }

    pub(super) async fn screenshot(&mut self) -> Result<String> {
        let r = self
            .call(
                "Page.captureScreenshot",
                json!({"format":"png","captureBeyondViewport":false}),
                true,
            )
            .await?;
        let data = r["data"]
            .as_str()
            .ok_or("Chromium did not return image data")?;
        if !data.starts_with("iVBORw0KGgo") || data.len() > 2_000_000 {
            return Err("Chromium screenshot was not a supported bounded PNG".into());
        }
        Ok(data.to_owned())
    }

    pub(super) async fn click(&mut self, x: u64, y: u64) -> Result<Value> {
        if x >= WIDTH || y >= HEIGHT {
            return Err("click must be inside the reported viewport".into());
        }
        for action in ["mousePressed", "mouseReleased"] {
            self.call(
                "Input.dispatchMouseEvent",
                json!({
                    "type":action,"x":x,"y":y,"button":"left","clickCount":1
                }),
                true,
            )
            .await?;
        }
        Ok(json!({"clicked":true}))
    }

    pub(super) async fn type_text(&mut self, text: &str) -> Result<Value> {
        if text.is_empty() || text.len() > 4096 || text.contains('\0') {
            return Err("type requests require up to 4096 bytes of nonempty text".into());
        }
        self.call("Input.insertText", json!({"text":text}), true)
            .await?;
        Ok(json!({"inserted":true}))
    }

    pub(super) async fn press_key(&mut self, requested: &str) -> Result<Value> {
        let (key, code, virtual_key, modifiers, text) = match requested {
            "Tab" => ("Tab", "Tab", 9, 0, None),
            "Shift+Tab" => ("Tab", "Tab", 9, 8, None),
            "Enter" => ("Enter", "Enter", 13, 0, Some("\r")),
            "Space" => (" ", "Space", 32, 0, Some(" ")),
            "Escape" => ("Escape", "Escape", 27, 0, None),
            "ArrowLeft" => ("ArrowLeft", "ArrowLeft", 37, 0, None),
            "ArrowUp" => ("ArrowUp", "ArrowUp", 38, 0, None),
            "ArrowRight" => ("ArrowRight", "ArrowRight", 39, 0, None),
            "ArrowDown" => ("ArrowDown", "ArrowDown", 40, 0, None),
            "Home" => ("Home", "Home", 36, 0, None),
            "End" => ("End", "End", 35, 0, None),
            "Backspace" => ("Backspace", "Backspace", 8, 0, None),
            "Delete" => ("Delete", "Delete", 46, 0, None),
            _ => return Err("unsupported browser key; use a key listed in the tool schema".into()),
        };
        let mut event = json!({
            "type":if text.is_some() {"keyDown"} else {"rawKeyDown"},
            "key":key,"code":code,"windowsVirtualKeyCode":virtual_key,"modifiers":modifiers,
        });
        if let Some(text) = text {
            event["text"] = json!(text);
            event["unmodifiedText"] = json!(text);
        }
        self.call("Input.dispatchKeyEvent", event, true).await?;
        self.call(
            "Input.dispatchKeyEvent",
            json!({
                "type":"keyUp","key":key,"code":code,
                "windowsVirtualKeyCode":virtual_key,"modifiers":modifiers,
            }),
            true,
        )
        .await
        .map_err(
            |_| "key down was sent but release is unconfirmed; inspect the page before retrying",
        )?;
        Ok(json!({"pressed":true,"active_tab":self.active}))
    }

    pub(super) async fn scroll(&mut self, delta_y: i64) -> Result<Value> {
        if delta_y == 0 || delta_y.unsigned_abs() > 2400 {
            return Err("scroll delta must be between -2400 and 2400 pixels and not zero".into());
        }
        self.call(
            "Input.dispatchMouseEvent",
            json!({
                "type":"mouseWheel","x":WIDTH/2,"y":HEIGHT/2,"deltaX":0,"deltaY":delta_y
            }),
            true,
        )
        .await?;
        Ok(json!({"scrolled":true}))
    }

    pub(super) async fn close(mut self) -> Result<()> {
        if self.healthy {
            // Browser.close may terminate the pipe before delivering a response.
            let _ = self.call("Browser.close", json!({}), false).await;
        }
        drop(self.input);
        match timeout(Duration::from_secs(3), self.child.wait()).await {
            Ok(Ok(status)) if status.success() => Ok(()),
            _ => Err(self.target.unconfirmed_exit().into()),
        }
    }
}

fn unique_reviewed_node(tree: &[Value], target: &ReviewedTarget) -> Option<u64> {
    let mut matches = tree.iter().filter(|node| {
        node["ignored"].as_bool() == Some(false)
            && node["role"]["value"].as_str() == Some(&target.role)
            && node["name"]["value"].as_str() == Some(&target.name)
    });
    let node = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    let unavailable = node["properties"].as_array()?.iter().any(|property| {
        matches!(
            property["name"].as_str(),
            Some("disabled" | "hidden" | "inert")
        ) && property["value"]["value"].as_bool() == Some(true)
    });
    if unavailable {
        return None;
    }
    node["backendDOMNodeId"].as_u64()
}

fn summarize(tree: &Value) -> Vec<Value> {
    tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| n["ignored"].as_bool() != Some(true))
        // Chromium also reports typed values as the accessible names of
        // editable text runs. Keep the control label and ordinary page text.
        .filter(|n| {
            !matches!(
                n["role"]["value"].as_str(),
                Some("StaticText" | "InlineTextBox")
            ) || !n["properties"]
                .as_array()
                .is_some_and(|properties| properties.iter().any(|p| p["name"] == "editable"))
        })
        .take(90)
        .map(|n| {
            let bounded = |field: &str| {
                n[field]["value"]
                    .as_str()
                    .unwrap_or_default()
                    .chars()
                    .take(200)
                    .collect::<String>()
            };
            json!({"role":bounded("role"),"name":bounded("name")})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_diagnostics_follow_the_selected_runtime() {
        let docker =
            Target::Container(crate::Workspace::new("review", crate::Runtime::Docker).unwrap());
        for message in [INPUT_CLOSED, OUTPUT_CLOSED] {
            assert!(
                startup_error(&docker, message.into())
                    .contains("agent-computer --runtime docker browser doctor review")
            );
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            {
                let diagnostic = startup_error(&Target::MicrovmGuest, message.into());
                assert!(diagnostic.starts_with(message));
                assert!(diagnostic.contains("guest serial console"));
                assert!(!diagnostic.contains("browser doctor"));
            }
        }
    }

    #[test]
    fn exact_ax_identity_requires_a_unique_enabled_node() {
        let target = ReviewedTarget::test_button("Show summary");
        let matching = json!({
            "role":{"value":"button"},"name":{"value":"Show summary"},"ignored":false,
            "backendDOMNodeId":7,"properties":[]
        });
        let mut disabled = matching.clone();
        disabled["properties"] = json!([{"name":"disabled","value":{"value":true}}]);
        let mut ignored = matching.clone();
        ignored["ignored"] = json!(true);
        let mut other_role = matching.clone();
        other_role["role"]["value"] = json!("link");
        assert_eq!(
            unique_reviewed_node(&[matching.clone(), ignored, other_role], &target),
            Some(7)
        );
        assert_eq!(
            unique_reviewed_node(std::slice::from_ref(&disabled), &target),
            None
        );
        assert_eq!(unique_reviewed_node(&[matching, disabled], &target), None);
    }
}
