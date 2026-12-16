//! Live mode: the open window through the ArtCraft Launcher's switch, found through the connection
//! file the app publishes, and the closed-app choice otherwise.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rmcp::handler::server::wrapper::Parameters;
use serde_json::{Value, json};

use super::{FilterParams, MaterialCraftMcp, SaveParams};
use crate::BridgeClient;
use crate::agents::SETTINGS_FILE;
use crate::live::LiveConfig;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const OTHER: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

/// A stand-in for the window's agent server (`craft_automation::server`): the challenge handshake
/// with `token`, then every request answered with `{"window": true}`. Every line is recorded.
fn agent_server(token: &'static str) -> (u16, Arc<Mutex<Vec<Value>>>) {
    use craft_automation::security::{AuthStep, ServerHandshake};
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            let log = log.clone();
            std::thread::spawn(move || {
                let mut out = stream.try_clone().unwrap();
                let mut handshake = ServerHandshake::new();
                let mut signed_in = false;
                for line in BufReader::new(stream).lines() {
                    let Ok(line) = line else { return };
                    let request: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
                    log.lock().unwrap().push(request.clone());
                    let reply = if signed_in {
                        json!({"id": request["id"], "ok": true, "result": {"window": true}})
                    } else {
                        let (reply, step) = handshake.reply(&line, token);
                        signed_in = step == AuthStep::Authenticated;
                        if step == AuthStep::Rejected {
                            let _ = writeln!(out, "{reply}");
                            return;
                        }
                        reply
                    };
                    if writeln!(out, "{reply}").is_err() {
                        return;
                    }
                }
            });
        }
    });
    (port, seen)
}

/// Publishes a window on `port` in `dir`, as the app's agent link does: the token file and the
/// connection file naming it.
fn publish(dir: &Path, port: u16) {
    let token_file = dir.join(craft_control::agents::TOKEN_FILE);
    std::fs::write(&token_file, TOKEN).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&token_file, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
    craft_control::agents::write_connection(dir, &craft_control::agents::Connection::new(port, token_file, "MaterialCraft test")).unwrap();
}

/// Edit › Preferences › AI Agents saved in `dir`, as the app saves them.
fn save_agent_settings(dir: &Path, settings: Value) {
    std::fs::write(dir.join(SETTINGS_FILE), settings.to_string()).unwrap();
}

/// The default agent folder of the settings folder `dir` in these tests: beside it, since nothing
/// may be written in the settings folder.
fn agent_folder(dir: &Path) -> PathBuf {
    PathBuf::from(format!("{}-agents", dir.display()))
}

/// A live session over the settings folder `dir`, with the launcher's switch given by `allowed`
/// and no app to start.
fn live(dir: &Path, allowed: fn(&crate::agents::AgentPrefs) -> bool) -> MaterialCraftMcp {
    let mut config = LiveConfig::new(dir.to_path_buf());
    config.allowed = allowed;
    config.default_folder = Some(agent_folder(dir));
    MaterialCraftMcp::live(config)
}

fn text(r: &rmcp::model::CallToolResult) -> String {
    serde_json::to_string(&r.content).unwrap()
}

/// Switch on and the app open: tool calls land in its window, found through the connection file,
/// and the token never crosses the wire.
#[tokio::test(flavor = "multi_thread")]
async fn live_calls_go_to_the_open_window_while_the_switch_allows() {
    let dir = tempfile::tempdir().unwrap();
    let (port, seen) = agent_server(TOKEN);
    publish(dir.path(), port);
    let m = live(dir.path(), |_| true);
    let r = m.ui_inspect().await.unwrap();
    assert_ne!(r.is_error, Some(true), "{r:?}");
    // The window, not the CLI, decides about paths: the file tools reach it.
    let saved = m.package_save(Parameters(SaveParams { path: Some("a.sbs".into()) })).await.unwrap();
    assert_ne!(saved.is_error, Some(true), "{saved:?}");
    let folders = m.agent_folders().await.unwrap();
    assert_ne!(folders.is_error, Some(true), "{folders:?}");
    let seen = seen.lock().unwrap();
    for method in ["ui.inspect", "package.save", crate::agents::FOLDERS_METHOD] {
        assert!(seen.iter().any(|line| line["method"] == method), "{method}: {seen:?}");
    }
    assert!(!serde_json::to_string(&*seen).unwrap().contains(TOKEN), "the token crossed the wire: {seen:?}");
}

/// A program on the port that doesn't hold the token (it took the port of an app that quit) can't
/// answer the challenge: the client stops before it sends anything derived from the token.
#[tokio::test(flavor = "multi_thread")]
async fn a_server_without_the_token_gets_no_proof() {
    let (port, seen) = agent_server(OTHER);
    let err = BridgeClient::signed_in(port, TOKEN.to_string()).call("ui.inspect", json!({})).await.unwrap_err().to_string();
    assert!(err.contains("did not prove"), "{err}");
    let seen = seen.lock().unwrap();
    assert!(seen.iter().all(|line| line["method"] == "auth.challenge"), "nothing after the challenge: {seen:?}");
}

/// Switch off: the app doesn't listen (`materialcraft_ui_egui::agents` tests that side), so the
/// session works without a window and says why the window tools can't run.
#[tokio::test(flavor = "multi_thread")]
async fn live_without_the_switch_works_without_a_window() {
    let dir = tempfile::tempdir().unwrap();
    save_agent_settings(dir.path(), json!({"whenAppClosed": "error"}));
    let m = live(dir.path(), |_| false);
    let list = m.command_list(Parameters(FilterParams::default())).await.unwrap();
    assert_ne!(list.is_error, Some(true), "{list:?}");
    let r = m.ui_inspect().await.unwrap();
    assert_eq!(r.is_error, Some(true));
    assert!(text(&r).contains("open MaterialCraft window"), "{r:?}");
}

/// Switch on but the app closed (a connection file a crashed launch left, nothing listening): the
/// closed-app choice saved in Edit › Preferences › AI Agents decides.
#[tokio::test(flavor = "multi_thread")]
async fn live_with_the_app_closed_follows_the_saved_choice() {
    let dir = tempfile::tempdir().unwrap();
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    publish(dir.path(), gone);

    save_agent_settings(dir.path(), json!({"whenAppClosed": "error"}));
    let r = live(dir.path(), |_| true).command_list(Parameters(FilterParams::default())).await.unwrap();
    assert_eq!(r.is_error, Some(true), "{r:?}");
    assert!(text(&r).contains("MaterialCraft isn't running"), "{r:?}");

    save_agent_settings(dir.path(), json!({"whenAppClosed": "headless"}));
    let r = live(dir.path(), |_| true).command_list(Parameters(FilterParams::default())).await.unwrap();
    assert_ne!(r.is_error, Some(true), "{r:?}");
}

/// Without a window and with agents let in, the session works in the app's agent folders (the
/// default one for an empty setting): `agent_folders` names them, and files are saved there only.
#[tokio::test(flavor = "multi_thread")]
async fn a_headless_session_saves_only_in_the_agent_folder() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    save_agent_settings(dir, json!({"whenAppClosed": "headless"}));
    let m = live(dir, |_| true);
    let r = m.agent_folders().await.unwrap();
    let v: Value = serde_json::from_str(&r.content[0].as_text().unwrap().text).unwrap();
    let agents = agent_folder(dir);
    assert_eq!(v["write_folder"], json!(agents.to_string_lossy()), "{v}");
    assert_eq!(v["confined"], true, "{v}");

    let saved = m.package_save(Parameters(SaveParams { path: Some("made.sbs".into()) })).await.unwrap();
    assert_ne!(saved.is_error, Some(true), "{saved:?}");
    assert!(agents.join("made.sbs").is_file());
    let outside = dir.join("outside.sbs").to_string_lossy().into_owned();
    let refused = m.package_save(Parameters(SaveParams { path: Some(outside) })).await.unwrap();
    assert_eq!(refused.is_error, Some(true), "saved outside the agent folder: {refused:?}");
    assert!(!dir.join("outside.sbs").exists());
    let _ = std::fs::remove_dir_all(agents);
}
