use super::*;
use rmcp::{ClientLifecycleMode, ClientServiceExt, model::ProtocolVersion};
use serde_json::Map;

#[test]
fn interrupted_commands_keep_the_inspection_signal() {
    for code in [0, 1, 124, 125, 137, 143] {
        let body = guest_json(GuestResult {
            code,
            out: Vec::new(),
            err: Vec::new(),
            truncated: false,
        });
        assert_eq!(body["exit_code"], code);
        assert_eq!(
            body["inspect_before_retry"],
            matches!(code, 124 | 125 | 137 | 143)
        );
    }
}

#[test]
fn only_operator_opt_in_exposes_execution() {
    assert_eq!(tools(false, false, false, false).len(), 1);
    assert_eq!(tools(true, false, false, false)[1].name, "guest_run");
    assert_eq!(tools(false, true, false, false)[1].name, "browser_status");
    assert_eq!(tools(false, true, false, false)[2].name, "browser_render");
    assert_eq!(tools(false, false, false, true)[1].name, "job_status");
    let ws =
        browser::Target::Container(Workspace::new("alpha", super::super::Runtime::Podman).unwrap());
    assert!(
        dispatch(
            &ws,
            false,
            false,
            None,
            "guest_run",
            &json!({"argv":["ls"]})
        )
        .is_err()
    );
    assert!(
        dispatch(
            &ws,
            true,
            false,
            None,
            "guest_run",
            &json!({"argv":["ls"],"workspace":"beta"})
        )
        .is_err()
    );
    assert!(
        dispatch(
            &ws,
            false,
            false,
            None,
            "computer_status",
            &json!({"workspace":"beta"})
        )
        .is_err()
    );
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[tokio::test]
async fn guest_browser_uses_the_container_browser_tools_without_execution_grants() {
    let (server_pipe, client_pipe) = tokio::io::duplex(32768);
    let guest = AgentComputer::guest_browser();
    let state = guest.browser.clone();
    let server = tokio::spawn(async move {
        guest
            .serve(server_pipe)
            .await
            .unwrap()
            .waiting()
            .await
            .unwrap();
    });
    let client = ()
        .serve_with_lifecycle(
            client_pipe,
            ClientLifecycleMode::Discover {
                preferred_versions: vec![ProtocolVersion::V_2026_07_28],
            },
        )
        .await
        .unwrap();
    let entries = client.list_all_tools().await.unwrap();
    let actual: Vec<_> = entries.iter().map(|entry| entry.name.as_ref()).collect();
    let wanted = tools(false, true, false, false);
    assert_eq!(
        actual,
        wanted.iter().map(|t| t.name.as_ref()).collect::<Vec<_>>()
    );
    for name in ["guest_run", "artifact_read", "job_status"] {
        let result = client
            .call_tool(CallToolRequestParams::new(name))
            .await
            .unwrap();
        assert_eq!(result.is_error, Some(true));
    }
    // Failed startup or close can leave no handle to close on this connection.
    state.lock().await.exit_unconfirmed = true;
    for name in ["browser_open", "browser_render", "browser_close"] {
        let mut args = Map::new();
        if name != "browser_close" {
            args.insert("profile".into(), json!("test"));
            args.insert("file".into(), json!("report.html"));
        }
        let result = client
            .call_tool(CallToolRequestParams::new(name).with_arguments(args))
            .await
            .unwrap();
        assert_eq!(result.is_error, Some(true));
        let message = &result.content[0].as_text().unwrap().text;
        assert!(message.contains("guest serial console"), "{message}");
    }
    assert!(state.lock().await.exit_unconfirmed);
    client.cancel().await.unwrap();
    server.await.unwrap();
}

#[tokio::test]
async fn official_rust_client_discovers_current_protocol_and_cannot_select_another_workspace() {
    let (server_pipe, client_pipe) = tokio::io::duplex(32768);
    let ws = Workspace::new("alpha", super::super::Runtime::Podman).unwrap();
    let server = tokio::spawn(async move {
        AgentComputer::new(ws, true, false, None, None)
            .serve(server_pipe)
            .await
            .unwrap()
            .waiting()
            .await
            .unwrap();
    });
    let client = ()
        .serve_with_lifecycle(
            client_pipe,
            ClientLifecycleMode::Discover {
                preferred_versions: vec![ProtocolVersion::V_2026_07_28],
            },
        )
        .await
        .unwrap();
    let tool_list = client.list_all_tools().await.unwrap();
    assert_eq!(
        tool_list
            .iter()
            .map(|t| t.name.as_ref())
            .collect::<Vec<_>>(),
        ["computer_status", "guest_run"]
    );
    let mut args = Map::new();
    args.insert("workspace".to_owned(), json!("beta"));
    let rejected = client
        .call_tool(CallToolRequestParams::new("computer_status").with_arguments(args))
        .await
        .unwrap();
    assert_eq!(rejected.is_error, Some(true));
    client.cancel().await.unwrap();
    server.await.unwrap();
}
