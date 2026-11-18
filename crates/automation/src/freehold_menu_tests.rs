//! Freehold: a menu item an agent invokes over MCP (`ui_menu_invoke`, bridged to the app's
//! `ui.menu.invoke`) passes the same command policy as `command_run`. Upstream forwarded any id,
//! so an engine command MCP refuses (the `file.*` commands that reach host paths) ran as a "menu
//! item", and Reimport Mesh read whatever file the project names. A stand-in for the app's control
//! channel records what reaches it.
//! Written by brandkit.

use super::*;
use std::io::{BufRead, BufReader, Write};
use std::sync::Mutex as StdMutex;

/// A stand-in app on a loopback port: answers every request, records `method id` for each.
fn fake_app() -> (u16, Arc<StdMutex<Vec<String>>>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(StdMutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { return };
            let log = log.clone();
            std::thread::spawn(move || {
                let mut out = stream.try_clone().unwrap();
                for line in BufReader::new(stream).lines() {
                    let Ok(line) = line else { return };
                    let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                    let method = v["method"].as_str().unwrap_or_default().to_string();
                    let id = v["params"]["id"].as_str().unwrap_or_default().to_string();
                    log.lock().unwrap().push(format!("{method} {id}"));
                    let reply = json!({"id": v["id"], "ok": true, "result": Value::Null});
                    if writeln!(out, "{reply}").is_err() {
                        return;
                    }
                }
            });
        }
    });
    (port, seen)
}

#[test]
fn a_menu_item_an_agent_invokes_passes_the_command_policy() {
    let (port, seen) = fake_app();
    let mcp = TexturecraftMcp::bridge(BridgeClient::new(port, "freehold-texture-test-token".into()));
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let invoke = |id: &str| rt.block_on(mcp.call("ui.menu.invoke", json!({"id": id})));

    // Every engine command the MCP policy refuses with no parameters is refused as a menu item
    // too, before anything reaches the app.
    let refused: Vec<&str> = texturecraft_engine::command_specs().iter().map(|c| c.id).filter(|id| authorize_command(id, &Value::Null).is_err()).collect();
    assert!(refused.contains(&"file.saveAs"), "{refused:?}");
    for id in &refused {
        assert!(invoke(id).is_err(), "{id} passed as a menu item");
    }
    // Reimport Mesh from a menu reads the mesh file the project names, wherever it is.
    assert!(invoke("file.reimportMesh").unwrap_err().to_string().contains("mesh_reimport"));
    assert!(!seen.lock().unwrap().iter().any(|s| s.starts_with("ui.menu.invoke")), "refused items never reach the app: {:?}", seen.lock().unwrap());

    // Interface items and the commands MCP allows still reach the app.
    invoke("ui.about").unwrap();
    invoke("layer.add.fill").unwrap();
    let seen = seen.lock().unwrap().clone();
    assert!(seen.contains(&"ui.menu.invoke ui.about".to_string()), "{seen:?}");
    assert!(seen.contains(&"ui.menu.invoke layer.add.fill".to_string()), "{seen:?}");
}
