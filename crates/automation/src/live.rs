//! Plain `materialcraft-cli mcp`: tools go to the open MaterialCraft window while agents may use it
//! ([`agents::allowed_now`]: with the suite's `AI-MCP` flag the ArtCraft Launcher's switch, without
//! it Edit › Preferences › AI Agents › Let AI agents use this window), found through the connection file
//! the app publishes in its settings folder, and otherwise to a session without a window, as `mcp`
//! always did (`--headless` forces that). The file is read again on every tool call, so the app may
//! start, quit or move to another port while the MCP client stays connected; the client's
//! configuration holds no port and no token.
//!
//! While agents may use the app but it is closed, Edit › Preferences › AI Agents › When MaterialCraft
//! Is Closed (or `--when-closed`) decides: start the app and wait for it, work without a window, or
//! an error that says what to do. A session that went headless stays headless for the rest of the
//! MCP session, so the package doesn't move under the agent.
//!
//! The lookup is the framework's, shared by every Craft app (`craft_control::agents::Live`); this
//! module supplies MaterialCraft's parts: where its settings are, its window client
//! ([`BridgeClient::signed_in`]) and its headless session.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use craft_control::agents::{self as shared, AgentFolders, Consent, HeadlessFolders, Route, Window};
pub use craft_control::agents::{LAUNCH_TIMEOUT, LaunchFn, WhenAppClosed};
use serde_json::{Value, json};

use crate::agents::{self, APP_NAME};
use crate::{BridgeClient, Filesystem, Headless};

/// What plain `mcp` needs to find the window.
pub struct LiveConfig {
    /// The app's settings folder: its connection file, token file and agent settings.
    pub config_dir: PathBuf,
    /// Overrides the app's closed-app choice (`--when-closed`).
    pub when_closed: Option<WhenAppClosed>,
    /// The command's folders (`--automation-read-root`, `--automation-write-root`): a session without a
    /// window uses them, and while agents are allowed they replace the app's agent folders.
    pub read_root: Option<PathBuf>,
    pub write_root: Option<PathBuf>,
    /// Starts the app; `None` when this install can't (no app beside the CLI).
    pub launch: Option<LaunchFn>,
    pub launch_timeout: Duration,
    /// Whether the person lets agents use the open app, given its saved agent settings
    /// ([`agents::allowed_now`]); tests replace it.
    pub allowed: fn(&agents::AgentPrefs) -> bool,
    /// The default agent folder for an empty folder setting (`Documents/ArtCraft/Agents/MaterialCraft`);
    /// tests replace it.
    pub default_folder: Option<PathBuf>,
}

impl LiveConfig {
    /// The settings in `config_dir`, the launcher's switch, the default agent folder.
    pub fn new(config_dir: PathBuf) -> Self {
        LiveConfig {
            config_dir,
            when_closed: None,
            read_root: None,
            write_root: None,
            launch: None,
            launch_timeout: LAUNCH_TIMEOUT,
            allowed: agents::allowed_now,
            default_folder: shared::default_folder(APP_NAME),
        }
    }
}

/// A session without a window, and its `agent_folders` answer.
pub struct HeadlessRoute {
    pub session: Arc<Mutex<Headless>>,
    pub folders: Value,
}

/// Where a tool call goes once [`Live::resolve`] has run.
#[derive(Clone)]
pub enum Target {
    Window(Arc<BridgeClient>),
    Headless(Arc<HeadlessRoute>),
}

impl From<Route<Arc<BridgeClient>, Arc<HeadlessRoute>>> for Target {
    fn from(route: Route<Arc<BridgeClient>, Arc<HeadlessRoute>>) -> Self {
        match route {
            Route::Window(b) => Target::Window(b),
            Route::Headless(h) => Target::Headless(h),
        }
    }
}

type Shared = shared::Live<Arc<BridgeClient>, Arc<HeadlessRoute>>;

/// Resolves each tool call of one MCP session; see the module docs.
pub struct Live {
    shared: Arc<Shared>,
}

impl Live {
    pub fn new(cfg: LiveConfig) -> Self {
        let LiveConfig { config_dir, when_closed, read_root, write_root, launch, launch_timeout, allowed, default_folder } = cfg;
        let consent = move |dir: &Path| {
            let prefs = agents::read_settings(dir);
            Consent::new(allowed(&prefs), prefs.agents)
        };
        let connect = |w: &Window| Ok(Arc::new(BridgeClient::signed_in(w.port, w.token.clone())));
        let settings_dir = config_dir.clone();
        let headless = move |folders: &HeadlessFolders| -> Result<Arc<HeadlessRoute>, String> {
            let mut own = AgentFolders::default();
            own.read = folders.read.first().cloned();
            own.write = folders.write.clone();
            let (fs, answer) = if own.read.is_none() && own.write.is_none() {
                // No folder: nothing may be opened or saved, as `mcp` without roots never could.
                (Filesystem::Denied, json!({"read_folder": null, "write_folder": null, "confined": true}))
            } else {
                let workspace = agents::workspace(&own, Some(&settings_dir)).map_err(|e| e.to_string())?;
                (Filesystem::Workspace(workspace), agents::folders_answer(&own))
            };
            Ok(Arc::new(HeadlessRoute { session: Arc::new(Mutex::new(Headless::new(Headless::default_session(), fs))), folders: answer }))
        };
        let mut cfg = shared::LiveConfig::new(APP_NAME, config_dir, consent, connect, headless);
        cfg.when_closed = when_closed;
        cfg.read_roots = read_root.into_iter().collect();
        cfg.write_root = write_root;
        cfg.launch = launch;
        cfg.launch_timeout = launch_timeout;
        cfg.default_folder = default_folder;
        Live { shared: Arc::new(shared::Live::new(cfg)) }
    }

    /// Find the app (or apply the closed-app choice) before a tool call. The error is the tool's
    /// result: it tells the agent, and through it the person, what to do. The lookup blocks (file
    /// reads, a loopback probe, polling while the app starts), so it runs off the async runtime.
    pub async fn resolve(&self) -> Result<Target, String> {
        let shared = self.shared.clone();
        tokio::task::spawn_blocking(move || shared.resolve().map(Target::from)).await.map_err(|e| format!("task failed: {e}"))?
    }
}
