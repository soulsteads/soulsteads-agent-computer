//! Owner-only loopback views of the workspace browser and optional guest desktop.
use crate::{Result, mcp::BrowserState};
use axum::{
    Json, Router,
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
    allow_desktop: bool,
    key: Arc<[u8]>,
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
    allow_desktop: bool,
) -> Result<RunningViewer> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("could not bind local browser viewer: {e}"))?;
    let authority = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .to_string();
    let origin = format!("http://{authority}");
    let mut random = [0; 32];
    File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut random))
        .map_err(|e| format!("could not generate viewer key: {e}"))?;
    let mut key = String::with_capacity(64);
    for byte in random {
        write!(&mut key, "{byte:02x}").expect("writing to String");
    }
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
        allow_desktop,
        key: key.into_bytes().into(),
    };
    let app = Router::new()
        .route("/", get(index))
        .route("/viewer.css", get(styles))
        .route("/viewer.js", get(script))
        .route("/api", post(api))
        .layer(DefaultBodyLimit::max(8192))
        .with_state(state);
    eprintln!("Agent Computer Browser: {origin}/ (access key in the private key file)");
    Ok(RunningViewer(tokio::spawn(async move {
        if let Err(error) = axum::serve(listener, app).await {
            eprintln!("agent-computer: browser viewer stopped: {error}");
        }
    })))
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
            include_str!("web/browser.css"),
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
fn reply(status: StatusCode, body: Value) -> Response {
    protected((status, Json(body)).into_response())
}

async fn api(State(s): State<Viewer>, h: HeaderMap, Json(action): Json<Value>) -> Response {
    if !authorized_host(&s, &h)
        || h.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some(s.origin.as_str())
        || !h
            .get(header::AUTHORIZATION)
            .and_then(|h| h.as_bytes().strip_prefix(b"Bearer "))
            .is_some_and(|key| key.len() == s.key.len() && bool::from(key.ct_eq(&s.key)))
    {
        return reply(
            StatusCode::FORBIDDEN,
            json!({"error":"Viewer access denied"}),
        );
    }
    let Ok(permit) = s.slot.clone().try_acquire_owned() else {
        return reply(StatusCode::CONFLICT, json!({"error":"Browser busy"}));
    };
    let Ok(mut state) = s.browser.clone().try_lock_owned() else {
        return reply(StatusCode::CONFLICT, json!({"error":"Browser busy"}));
    };
    // A dropped HTTP request cannot release the operation lock before guest
    // input finishes. Only a server-confirmed explicit handback lets MCP resume.
    match tokio::spawn(async move {
        let _permit = permit;
        operate(&mut state, &action, s.allow_desktop).await
    })
    .await
    {
        Ok(Ok(result)) => reply(StatusCode::OK, result),
        Ok(Err(error)) => reply(StatusCode::CONFLICT, json!({"error":error})),
        Err(_) => reply(
            StatusCode::INTERNAL_SERVER_ERROR,
            json!({"error":"Guest display worker stopped; inspect before retrying"}),
        ),
    }
}

async fn operate(state: &mut BrowserState, action: &Value, allow_desktop: bool) -> Result<Value> {
    let desktop = match action.get("surface") {
        None => false,
        Some(v) if v.as_str() == Some("browser") => false,
        Some(v) if v.as_str() == Some("desktop") && allow_desktop => true,
        _ => return Err("Unknown or disabled viewer surface".into()),
    };
    match action["op"].as_str() {
        Some("frame") => {
            let controlled = state.manual_epoch.is_some();
            if desktop {
                let png = if let Some(guest) = state.desktop.as_mut() {
                    Some(guest.screenshot().await?)
                } else {
                    None
                };
                return Ok(
                    json!({"png":png, "manual":controlled, "epoch":state.epoch, "desktop":true}),
                );
            }
            if let Some(browser) = state.live.as_mut() {
                let tab = browser.list_tabs()?["active_tab"].clone();
                let png = browser.screenshot().await?;
                Ok(
                    json!({"png":png,"tab":tab,"manual":controlled,"epoch":state.epoch,"desktop":allow_desktop}),
                )
            } else {
                Ok(
                    json!({"png":null,"manual":controlled,"epoch":state.epoch,"desktop":allow_desktop}),
                )
            }
        }
        Some("take") => {
            if desktop {
                state
                    .desktop
                    .as_mut()
                    .ok_or("No guest desktop open")?
                    .display()?;
            } else {
                state.live.as_ref().ok_or("No browser open")?.list_tabs()?;
            }
            // Rotate even after reconnect, so input from older controls cannot apply.
            let epoch = bump_epoch(state)?;
            state.manual_epoch = Some(epoch);
            state.manual_desktop = desktop;
            Ok(json!({"epoch":epoch}))
        }
        Some("return") => {
            require_control(state, action, desktop)?;
            bump_epoch(state)?;
            state.manual_epoch = None;
            Ok(json!({"manual":false}))
        }
        Some(op @ ("click" | "type" | "key" | "scroll")) => {
            require_control(state, action, desktop)?;
            if desktop {
                return state
                    .desktop
                    .as_mut()
                    .ok_or("Guest desktop closed")?
                    .input(op, action)
                    .await;
            }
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
fn require_control(state: &BrowserState, action: &Value, desktop: bool) -> Result<()> {
    match state.manual_epoch {
        Some(epoch)
            if action["epoch"].as_u64() == Some(epoch) && state.manual_desktop == desktop =>
        {
            Ok(())
        }
        _ => Err("Take control of this view before sending input or returning it".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn desktop_is_opt_in_and_takeover_is_bound_to_surface_and_epoch() {
        let mut state = BrowserState::default();
        let desktop = json!({"op":"frame","surface":"desktop"});
        assert!(operate(&mut state, &desktop, false).await.is_err());
        assert!(operate(&mut state, &desktop, true).await.unwrap()["png"].is_null());
        assert!(
            operate(&mut state, &json!({"op":"take","surface":"desktop"}), true)
                .await
                .is_err()
        );
        state.manual_epoch = Some(13);
        state.manual_desktop = true;
        state.epoch = 13;
        for wrong in [
            json!({"op":"return","epoch":13,"surface":"browser"}),
            json!({"op":"return","epoch":12,"surface":"desktop"}),
            json!({"op":"click","epoch":13,"surface":"browser","tab":1,"x":20,"y":20}),
        ] {
            assert!(operate(&mut state, &wrong, true).await.is_err());
            assert_eq!(state.manual_epoch, Some(13));
        }
        assert_eq!(
            operate(
                &mut state,
                &json!({"op":"return","epoch":13,"surface":"desktop"}),
                true
            )
            .await
            .unwrap()["manual"],
            false
        );
        assert!(state.manual_epoch.is_none());
        assert_eq!(state.epoch, 14);
    }
}
