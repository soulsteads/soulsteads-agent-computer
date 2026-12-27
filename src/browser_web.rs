//! Owner-only, loopback view of the same managed Chromium used by MCP.
use crate::{Result, browser_session::ReviewedNode, browser_targets::Policy, mcp::BrowserState};
use crate::{
    config_reviews::Reviews,
    config_store::Intent,
    settings_storage::{Projection, Review},
};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{
    fmt::Write as _,
    fs::{File, OpenOptions},
    io::{Read, Write as _},
    os::unix::fs::OpenOptionsExt,
    sync::Arc,
    time::Instant,
};
use subtle::ConstantTimeEq;
use tokio::{
    net::TcpListener,
    sync::{Mutex, Semaphore},
    task::JoinHandle,
};

#[derive(Clone)]
struct Viewer {
    browser: Arc<Mutex<BrowserState>>,
    slot: Arc<Semaphore>,
    authority: String,
    origin: String,
    key: Arc<[u8]>,
    reviewed_targets: Option<Arc<Policy>>,
    allow_reviewed_activation: bool,
    preferences: crate::settings::Preferences,
    settings_reviews: Arc<Reviews<(), (Intent, Review)>>,
    settings_apply: Arc<Mutex<()>>,
    frame: Arc<std::sync::Mutex<FrameCache>>,
    recommendation: Arc<std::sync::Mutex<Option<PendingRecommendation>>>,
}

// One-use reference to the inspected node. Activation still needs an owner request.
struct PendingRecommendation {
    id: String,
    epoch: u64,
    task: String,
    target: String,
    reviewed: ReviewedNode,
    created: Instant,
}

#[derive(Default)]
struct FrameCache {
    id: u64,
    png: String,
}

pub(super) struct RunningViewer(JoinHandle<()>);
impl Drop for RunningViewer {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(super) async fn start(
    path: &str,
    browser: Arc<Mutex<BrowserState>>,
    slot: Arc<Semaphore>,
    reviewed_targets: Option<Arc<Policy>>,
    allow_reviewed_activation: bool,
    preferences: crate::settings::Preferences,
) -> Result<RunningViewer> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("could not bind local browser viewer: {e}"))?;
    let authority = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .to_string();
    let origin = format!("http://{authority}");
    let key = random_id::<32>().map_err(|e| format!("could not generate viewer key: {e}"))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| format!("could not create new private browser key file: {e}"))?;
    writeln!(file, "{key}")
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("could not save browser key: {e}"))?;
    let state = Viewer {
        browser,
        slot,
        authority,
        origin: origin.clone(),
        key: key.into_bytes().into(),
        reviewed_targets,
        allow_reviewed_activation,
        preferences,
        settings_reviews: Default::default(),
        settings_apply: Default::default(),
        frame: Default::default(),
        recommendation: Default::default(),
    };
    let app = Router::new()
        .route("/", get(index))
        .route("/viewer.css", get(styles))
        .route("/viewer.js", get(script))
        .route("/settings-storage.js", get(storage_script))
        .route("/api", post(api).layer(DefaultBodyLimit::max(8192)))
        .route(
            "/settings",
            post(settings_api).layer(DefaultBodyLimit::max(128 * 1024)),
        )
        .with_state(state);
    eprintln!("Agent Computer Browser: {origin}/ (access key in the private key file)");
    Ok(RunningViewer(tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, app).await {
            eprintln!("agent-computer: browser viewer stopped: {error}");
        }
    })))
}

fn random_id<const N: usize>() -> std::io::Result<String> {
    let mut random = [0; N];
    File::open("/dev/urandom")?.read_exact(&mut random)?;
    let mut id = String::with_capacity(N * 2);
    for byte in random {
        write!(&mut id, "{byte:02x}").expect("writing to String");
    }
    Ok(id)
}

fn consume_recommendation(viewer: &Viewer) -> Result<Option<PendingRecommendation>> {
    viewer
        .recommendation
        .lock()
        .map(|mut pending| pending.take())
        .map_err(|_| "Reviewed recommendation is unavailable".into())
}

fn authorized_host(state: &Viewer, headers: &HeaderMap) -> bool {
    headers.get(header::HOST).and_then(|h| h.to_str().ok()) == Some(state.authority.as_str())
}

fn protected(mut response: Response) -> Response {
    let h = response.headers_mut();
    for (name, value) in [
        ("cache-control", "no-store"),
        (
            "content-security-policy",
            "default-src 'none'; script-src 'self'; style-src 'self'; img-src data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
        ("referrer-policy", "no-referrer"),
        ("x-content-type-options", "nosniff"),
        ("cross-origin-resource-policy", "same-origin"),
    ] {
        h.insert(name, HeaderValue::from_static(value));
    }
    response
}

async fn index(State(s): State<Viewer>, h: HeaderMap) -> Response {
    if !authorized_host(&s, &h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    protected(Html(include_str!("web/browser.html")).into_response())
}
async fn styles(State(s): State<Viewer>, h: HeaderMap) -> Response {
    if !authorized_host(&s, &h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    protected(
        (
            [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
            concat!(
                include_str!("../vendor/soulsteads-platform/theme.css"),
                "\n",
                include_str!("../vendor/soulsteads-platform/config-storage.css"),
                "\n",
                include_str!("web/browser.css")
            ),
        )
            .into_response(),
    )
}
async fn script(State(s): State<Viewer>, h: HeaderMap) -> Response {
    if !authorized_host(&s, &h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    protected(
        (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!("web/browser.js"),
        )
            .into_response(),
    )
}
async fn storage_script(State(s): State<Viewer>, h: HeaderMap) -> Response {
    if !authorized_host(&s, &h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    protected(
        (
            [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
            include_str!("../vendor/soulsteads-platform/config-storage.js"),
        )
            .into_response(),
    )
}
fn reply(status: StatusCode, body: Value) -> Response {
    protected((status, Json(body)).into_response())
}

fn authorized_owner(s: &Viewer, h: &HeaderMap) -> bool {
    authorized_host(s, h)
        && h.get(header::ORIGIN).and_then(|h| h.to_str().ok()) == Some(s.origin.as_str())
        && h.get(header::AUTHORIZATION)
            .and_then(|h| h.as_bytes().strip_prefix(b"Bearer "))
            .is_some_and(|key| key.len() == s.key.len() && bool::from(key.ct_eq(&s.key)))
}

async fn settings_api(State(s): State<Viewer>, h: HeaderMap, body: Bytes) -> Response {
    if !authorized_owner(&s, &h) {
        return reply(
            StatusCode::FORBIDDEN,
            json!({"error":"Viewer access denied"}),
        );
    }
    let result: std::result::Result<Value, String> = async {
        let path = s
            .preferences
            .source
            .as_deref()
            .ok_or("Start the viewer with a private preferences file.")?;
        let request =
            crate::strict_json::parse_object(&body).map_err(|_| "Invalid settings request")?;
        let mut request = request.into_map();
        let operation = request
            .remove("op")
            .and_then(|value| value.as_str().map(str::to_owned))
            .ok_or("Invalid settings request")?;
        let projection = || Projection::load(path).map_err(|error| error.to_string());
        match operation.as_str() {
            "status" if request.is_empty() => Ok(json!(
                projection()?
                    .status()
                    .await
                    .map_err(|error| error.to_string())?
            )),
            "preview" if request.len() == 1 => {
                let intent: Intent = serde_json::from_value(
                    request.remove("intent").ok_or("Invalid settings review")?,
                )
                .map_err(|_| "Invalid settings review")?;
                let review = projection()?
                    .preview(&intent)
                    .await
                    .map_err(|error| error.to_string())?;
                let mut plan = json!(&review.plan);
                if let Some(plan) = plan.as_object_mut() {
                    plan.remove("confirmation");
                }
                let ticket = s
                    .settings_reviews
                    .issue((), (intent, review))
                    .map_err(|error| error.to_string())?;
                Ok(json!({"plan":plan,"ticket":ticket}))
            }
            "apply" | "cancel" if request.len() == 1 => {
                let ticket = request
                    .get("ticket")
                    .and_then(Value::as_str)
                    .and_then(|ticket| uuid::Uuid::parse_str(ticket).ok())
                    .ok_or("Invalid settings review ticket")?;
                let (intent, review) = s
                    .settings_reviews
                    .take(&(), ticket)
                    .map_err(|error| error.to_string())?;
                if operation == "cancel" {
                    return Ok(json!({"cancelled":true}));
                }
                let _apply = s.settings_apply.lock().await;
                let receipt = review.receipt.clone();
                let (status, preferences) = projection()?
                    .confirm(&intent, review, &receipt)
                    .await
                    .map_err(|error| error.to_string())?;
                s.preferences.replace(preferences);
                Ok(json!(status))
            }
            _ => Err("Invalid settings request".into()),
        }
    }
    .await;
    match result {
        Ok(data) => reply(StatusCode::OK, data),
        Err(error) => reply(StatusCode::CONFLICT, json!({"error":error})),
    }
}

async fn api(State(s): State<Viewer>, h: HeaderMap, Json(action): Json<Value>) -> Response {
    if !authorized_owner(&s, &h) {
        return reply(
            StatusCode::FORBIDDEN,
            json!({"error":"Viewer access denied"}),
        );
    }
    let Ok(_permit) = s.slot.try_acquire() else {
        return reply(StatusCode::CONFLICT, json!({"error":"Browser busy"}));
    };
    let Ok(mut state) = s.browser.try_lock() else {
        return reply(StatusCode::CONFLICT, json!({"error":"Browser busy"}));
    };
    match operate(&mut state, &action, &s).await {
        Ok(result) => reply(StatusCode::OK, result),
        Err(error) => reply(StatusCode::CONFLICT, json!({"error":error})),
    }
}

async fn operate(state: &mut BrowserState, action: &Value, viewer: &Viewer) -> Result<Value> {
    match action["op"].as_str() {
        Some("frame") => {
            let controlled = state.manual_epoch.is_some();
            if let Some(browser) = state.live.as_mut() {
                let tab = browser.list_tabs()?["active_tab"].clone();
                let png = browser.screenshot().await?;
                let reviewed = if controlled && let Some(policy) = &viewer.reviewed_targets {
                    browser.viewer_page().await?.map(|page| {
                        let tasks = policy.owner_tasks(&page);
                        let targets = viewer
                            .allow_reviewed_activation
                            .then(|| policy.owner_targets(&page));
                        (json!(tasks), targets)
                    })
                } else {
                    None
                };
                let mut previous = viewer
                    .frame
                    .lock()
                    .map_err(|_| "Browser image cache is unavailable")?;
                if previous.png != png {
                    previous.id = previous
                        .id
                        .checked_add(1)
                        .ok_or("Browser image counter exhausted")?;
                    previous.png = png;
                }
                let mut frame = json!({
                    "frame_id":previous.id,"tab":tab,"manual":controlled,"epoch":state.epoch,
                    "refresh_ms":viewer.preferences.current().viewer_refresh_ms,
                    "settings_storage":viewer.preferences.source.is_some(),
                });
                if action["known_frame"].as_u64() == Some(previous.id) {
                    frame["same_frame"] = json!(true);
                } else {
                    frame["png"] = json!(previous.png);
                }
                drop(previous);
                if let Some((tasks, targets)) = reviewed {
                    frame["reviewed_tasks"] = tasks;
                    if let Some(targets) = targets {
                        frame["reviewed_targets"] = json!(targets);
                    }
                }
                Ok(frame)
            } else {
                Ok(json!({"png":null,"manual":controlled,"epoch":state.epoch,
                    "refresh_ms":viewer.preferences.current().viewer_refresh_ms,
                    "settings_storage":viewer.preferences.source.is_some()}))
            }
        }
        Some("take") => {
            let browser = state.live.as_ref().ok_or("No browser open")?;
            browser.list_tabs()?;
            // Rotate even after reconnect, so input from older controls cannot apply.
            let epoch = bump_epoch(state)?;
            state.manual_epoch = Some(epoch);
            consume_recommendation(viewer)?;
            Ok(json!({"epoch":epoch}))
        }
        Some("return") => {
            require_control(state, action)?;
            bump_epoch(state)?;
            state.manual_epoch = None;
            consume_recommendation(viewer)?;
            Ok(json!({"manual":false}))
        }
        Some(
            op @ ("click" | "type" | "key" | "scroll" | "activate_reviewed" | "recommend_reviewed"),
        ) => {
            require_control(state, action)?;
            let browser = state.live.as_mut().ok_or("Browser closed")?;
            let tab = browser.list_tabs()?["active_tab"]
                .as_u64()
                .ok_or("No active tab")?;
            if action["tab"].as_u64() != Some(tab) {
                return Err("The active tab changed; wait for the next view".into());
            }
            match op {
                "click" => {
                    browser
                        .click(
                            action["x"].as_u64().ok_or("Invalid click")?,
                            action["y"].as_u64().ok_or("Invalid click")?,
                        )
                        .await
                }
                "type" => {
                    browser
                        .type_text(action["text"].as_str().ok_or("Invalid text")?)
                        .await
                }
                "key" => {
                    browser
                        .press_key(action["key"].as_str().ok_or("Invalid key")?)
                        .await
                }
                "scroll" => {
                    browser
                        .scroll(action["delta_y"].as_i64().ok_or("Invalid scroll")?)
                        .await
                }
                "activate_reviewed" => {
                    let policy = viewer
                        .reviewed_targets
                        .as_deref()
                        .filter(|_| viewer.allow_reviewed_activation)
                        .ok_or("Reviewed browser activation is disabled")?;
                    let task = action["task"].as_str().ok_or("Select a reviewed task")?;
                    let target = action["target"]
                        .as_str()
                        .ok_or("Select a reviewed target")?;
                    let mut keys = 5;
                    let recommendation = if let Some(value) = action.get("recommendation") {
                        keys += 1;
                        let id = value.as_str().ok_or("Invalid reviewed recommendation")?;
                        let pending = consume_recommendation(viewer)?
                            .filter(|pending| pending.id == id && pending.epoch == state.epoch
                                && pending.task == task && pending.target == target
                                && pending.created.elapsed().as_secs() < 300)
                            .ok_or("The recommended button changed or expired. Ask Vela again or pick it manually.")?;
                        Some(pending.reviewed)
                    } else {
                        consume_recommendation(viewer)?;
                        None
                    };
                    if action.as_object().is_none_or(|args| args.len() != keys) {
                        return Err("Invalid reviewed browser activation".into());
                    }
                    policy
                        .activate(browser, task, target, recommendation.as_ref())
                        .await
                }
                "recommend_reviewed" => {
                    let policy = viewer
                        .reviewed_targets
                        .as_deref()
                        .ok_or("Reviewed browser tasks are disabled")?;
                    let task = action["task"].as_str().ok_or("Select a reviewed task")?;
                    if action.as_object().is_none_or(|args| args.len() != 4) {
                        return Err("Invalid reviewed browser task request".into());
                    }
                    consume_recommendation(viewer)?;
                    let decision = policy
                        .review(browser, task, viewer.preferences.current().decision_timeout)
                        .await?;
                    let mut payload = decision.payload;
                    if let Some((target, name)) = payload["target"].as_str().and_then(|id| {
                        policy
                            .target_name(task, id)
                            .map(|name| (id.to_owned(), name))
                    }) {
                        payload["target_name"] = json!(name);
                        if let (true, Some(reviewed)) = (
                            viewer.allow_reviewed_activation
                                && policy.grants_activation(task, &target),
                            decision.node,
                        ) {
                            let id = random_id::<16>()
                                .map_err(|_| "Could not prepare reviewed activation")?;
                            payload["recommendation"] = json!(id);
                            *viewer
                                .recommendation
                                .lock()
                                .map_err(|_| "Reviewed recommendation is unavailable")? =
                                Some(PendingRecommendation {
                                    id,
                                    epoch: state.epoch,
                                    task: task.to_owned(),
                                    target,
                                    reviewed,
                                    created: Instant::now(),
                                });
                        }
                    }
                    Ok(payload)
                }
                _ => unreachable!(),
            }
        }
        _ => Err("Unknown browser action".into()),
    }
}

fn bump_epoch(state: &mut BrowserState) -> Result<u64> {
    // Accept only epoch values browsers can represent exactly as JS numbers.
    if state.epoch >= (1 << 53) - 1 {
        return Err("Control counter exhausted; restart the viewer".into());
    }
    state.epoch += 1;
    Ok(state.epoch)
}
fn require_control(state: &BrowserState, action: &Value) -> Result<()> {
    match state.manual_epoch {
        Some(epoch) if action["epoch"].as_u64() == Some(epoch) => Ok(()),
        _ => Err("Take control before sending input or returning the browser".into()),
    }
}
