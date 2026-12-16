//! Agents in the open window: MaterialCraft's side of the ArtCraft Launcher's switch.
//!
//! While agents may use MaterialCraft ([`allowed_now`]: with the suite's `AI-MCP` flag the
//! launcher's *Settings › AI agents* switch, without it Edit › Preferences › AI Agents › Let AI agents use this window),
//! the desktop app serves agents on loopback and publishes where in its settings folder
//! (`craft_automation::agents::AgentLink`, in `materialcraft-ui-egui`). Plain
//! `materialcraft-cli mcp` reads that file before every tool call ([`crate::live`], over the shared
//! `craft_control::agents::Live`), so an MCP client's configuration holds no port and no token, and
//! the app may start, quit or move to another port while the client stays connected. Adding
//! MaterialCraft to MCP clients is the launcher's job (one entry for every Craft app); MaterialCraft
//! writes no client configuration.
//!
//! What is MaterialCraft's here: its launcher id, its settings folder as the CLI finds it
//! ([`settings_dir`]), its agent settings file ([`SETTINGS_FILE`], which Edit › Preferences › AI
//! Agents writes and the CLI reads), the folders an agent session is held to ([`workspace`]) and the
//! `agent_folders` answer ([`folders_answer`]).

use std::io::Read;
use std::path::{Path, PathBuf};

use craft_control::agents::{self as shared, AgentFolders, AgentSettings};
pub use craft_control::agents::{WhenAppClosed, mcp_flag};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{AuthorizedWorkspace, AutomationError};

/// The id the ArtCraft Launcher's app list names MaterialCraft by (its catalog id).
pub const LAUNCHER_APP_ID: &str = "materialcraft";
/// The app's name in messages and its default agent folder (`Documents/ArtCraft/Agents/MaterialCraft`).
pub const APP_NAME: &str = "MaterialCraft";
/// The desktop app's file name beside the CLI (without `.exe`).
pub const APP_EXE: &str = "materialcraft";
/// The agent settings in the settings folder: `{"controlPort", "readRoot", "writeRoot",
/// "whenAppClosed", "allowAgentControl", "connectAgents"}` ([`AgentPrefs`]). The app writes it
/// when they change, so `materialcraft-cli mcp` reads the current choice before every tool call.
pub const SETTINGS_FILE: &str = "agents.json";
/// The control method the `agent_folders` tool calls in the window.
pub const FOLDERS_METHOD: &str = "agent.folders";
/// The settings folder a package wrapper or a test sets (the desktop app reads the same variable).
pub const DATA_DIR_ENV: &str = "MATERIALCRAFT_DATA_DIR";
/// Scripted runs: the app keeps no settings, so it takes no agents and the CLI finds no window.
pub const NO_PREFS_ENV: &str = "MATERIALCRAFT_NO_PREFS";

/// The largest settings file read; the settings are a few short strings.
const MAX_SETTINGS_FILE: u64 = 64 * 1024;

/// The desktop app's settings folder, where it publishes its agent connection: `None` for a
/// scripted run ([`NO_PREFS_ENV`]), else a non-empty [`DATA_DIR_ENV`], else the folder eframe keeps
/// MaterialCraft's settings in ([`stable_settings_dir`]). A Nightly profile takes no agents, so its
/// folder is never looked for.
pub fn settings_dir() -> Option<PathBuf> {
    if std::env::var_os(NO_PREFS_ENV).is_some() {
        return None;
    }
    std::env::var_os(DATA_DIR_ENV).filter(|v| !v.is_empty()).map(PathBuf::from).or_else(stable_settings_dir)
}

/// The folder eframe's `storage_dir("MaterialCraft")` names, found without eframe: the roaming
/// application data folder's `MaterialCraft\data` on Windows, `Library/Application Support/MaterialCraft`
/// on macOS and the XDG data folder's `materialcraft` elsewhere.
pub fn stable_settings_dir() -> Option<PathBuf> {
    let data = dirs::data_dir()?;
    Some(if cfg!(windows) {
        data.join(APP_NAME).join("data")
    } else if cfg!(target_os = "macos") {
        data.join(APP_NAME)
    } else {
        data.join(APP_NAME.to_lowercase())
    })
}

/// MaterialCraft's agent settings: the framework's ([`AgentSettings`], saved flat) and its own
/// consent for when the suite's `AI-MCP` flag is off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AgentPrefs {
    #[serde(flatten)]
    pub agents: AgentSettings,
    /// Without the suite's `AI-MCP` flag, agents may use the open window: it serves the agent link
    /// for plain `materialcraft-cli mcp`, and starts or stops it at once when this changes. Off by
    /// default; Edit › Preferences › AI Agents shows it as Let AI agents use this window. With the flag the
    /// ArtCraft Launcher's switch decides instead.
    pub connect_agents: bool,
}

/// The agent settings saved in `dir`; the defaults when nothing is saved or the file can't be
/// read, so neither the app nor the CLI fails over them. One bad value resets only itself.
pub fn read_settings(dir: &Path) -> AgentPrefs {
    let text = (|| {
        let file = std::fs::File::open(dir.join(SETTINGS_FILE)).ok()?;
        let mut text = String::new();
        file.take(MAX_SETTINGS_FILE + 1).read_to_string(&mut text).ok()?;
        (text.len() as u64 <= MAX_SETTINGS_FILE).then_some(text)
    })();
    let Some(Value::Object(saved)) = text.and_then(|text| serde_json::from_str::<Value>(&text).ok()) else { return AgentPrefs::default() };
    let mut settings = AgentPrefs::default();
    for (key, value) in saved {
        let mut one = serde_json::to_value(&settings).unwrap_or_default();
        if let Some(o) = one.as_object_mut()
            && o.contains_key(&key)
        {
            o.insert(key, value);
            if let Ok(next) = serde_json::from_value(one) {
                settings = next;
            }
        }
    }
    settings
}

/// Saves `settings` in `dir` (created when missing), replacing the file in one step so a
/// `materialcraft-cli mcp` reading it at the same time sees the old or the new settings, never half.
pub fn write_settings(dir: &Path, settings: &AgentPrefs) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    materialcraft_engine::formats::write_atomic(&dir.join(SETTINGS_FILE), &text).map_err(|e| format!("{}: {e}", dir.join(SETTINGS_FILE).display()))
}

/// Whether the person lets agents use MaterialCraft now, given its saved `prefs`: with the suite's
/// `AI-MCP` flag the launcher's switch, without it Let AI agents use this window ([`AgentPrefs::connect_agents`]).
pub fn allowed_now(prefs: &AgentPrefs) -> bool {
    shared::agents_allowed(shared::mcp_flag(), shared::launcher_allows(LAUNCHER_APP_ID), prefs.connect_agents)
}

/// The folders an agent session works in: the read folder (the write folder when there is none,
/// so an agent reopens what it saved) and the write folder.
fn effective(folders: &AgentFolders) -> (Option<&Path>, Option<&Path>) {
    (folders.read.as_deref().or(folders.write.as_deref()), folders.write.as_deref())
}

/// The file access of an agent session with these folders: paths relative to the read folder and
/// to the write folder ([`effective`]). No folder grants nothing. Nothing may be written in the
/// settings folder `settings` (the agent settings there choose these folders), even when the write
/// folder holds it.
pub fn workspace(folders: &AgentFolders, settings: Option<&Path>) -> Result<AuthorizedWorkspace, AutomationError> {
    let (read, write) = effective(folders);
    let workspace = AuthorizedWorkspace::new(read, write)?;
    Ok(match settings {
        Some(dir) => workspace.denying_writes_in(dir),
        None => workspace,
    })
}

/// The `agent_folders` answer for a session held to `folders`: `read_folder` and `write_folder`
/// (each a path or `null`), and that MaterialCraft holds agents to them.
pub fn folders_answer(folders: &AgentFolders) -> Value {
    let (read, write) = effective(folders);
    let mut shown = AgentFolders::default();
    shown.read = read.map(Path::to_path_buf);
    shown.write = write.map(Path::to_path_buf);
    let mut answer = shared::folders_answer(&shown);
    answer["confined"] = json!(true);
    answer["paths"] = json!("File tools take forward-slash paths relative to these folders, such as `bricks/wall.sbs`.");
    answer
}

/// Starts the desktop app beside the CLI at `cli` (`materialcraft-cli` and `materialcraft` ship
/// together); `None` when this install has none.
pub fn launcher(cli: &Path) -> Option<shared::LaunchFn> {
    shared::launcher(cli, APP_EXE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the app saves the CLI reads back; a damaged value resets only itself, a damaged file
    /// gives the defaults instead of an error.
    #[test]
    fn settings_round_trip_and_damage_resets_only_itself() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let mut mine = AgentPrefs::default();
        mine.agents.read_root = "/in".into();
        mine.agents.when_app_closed = WhenAppClosed::Error;
        mine.connect_agents = true;
        write_settings(dir, &mine).unwrap();
        assert_eq!(read_settings(dir), mine);

        std::fs::write(dir.join(SETTINGS_FILE), r#"{"readRoot": "/in", "whenAppClosed": "sometimes", "controlPort": 7}"#).unwrap();
        let read = read_settings(dir).agents;
        assert_eq!((read.read_root.as_str(), read.control_port), ("/in", 7));
        assert_ne!(read.when_app_closed, WhenAppClosed::Error, "an unknown choice falls back to the default");

        std::fs::write(dir.join(SETTINGS_FILE), "not json").unwrap();
        assert_eq!(read_settings(dir), AgentPrefs::default());
    }

    /// An agent writes only in its write folder, never in the settings folder that names its
    /// folders, even when the person chose a write folder that holds the settings folder, and also
    /// when the settings folder doesn't exist yet or is named in another letter case.
    #[test]
    fn the_settings_folder_stays_out_of_reach() {
        let base = tempfile::tempdir().unwrap();
        let base = base.path();
        let settings = base.join("settings");
        let mut folders = AgentFolders::default();
        folders.write = Some(base.to_path_buf());
        // Not created yet: an agent must not create it either.
        let ws = workspace(&folders, Some(&settings)).unwrap();
        assert!(ws.create_dir_all("settings/sub").is_err());
        std::fs::create_dir_all(&settings).unwrap();
        let ws = workspace(&folders, Some(&settings)).unwrap();
        ws.write("made.txt", b"x").unwrap();
        assert!(ws.write(&format!("settings/{SETTINGS_FILE}"), b"{}").is_err(), "an agent rewrote its own folders");
        assert!(ws.check_write(&format!("settings/{SETTINGS_FILE}")).is_err());
        if cfg!(windows) {
            assert!(ws.write(&format!("SETTINGS/{SETTINGS_FILE}"), b"{}").is_err(), "another letter case got past the guard");
        }
        assert!(!settings.join(SETTINGS_FILE).exists());
        // With no read folder, the write folder is read: an agent reopens what it saved.
        assert_eq!(ws.read("made.txt").unwrap(), b"x");
        let answer = folders_answer(&folders);
        assert_eq!(answer["read_folder"], answer["write_folder"]);
        assert_eq!(answer["confined"], true);
    }
}
