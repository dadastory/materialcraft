//! Loopback JSON-lines control server (`--control <port>`): one request per line,
//! `{"id", "method", "params"}`, one reply per line. A client authenticates with the token from
//! `MATERIALCRAFT_CONTROL_TOKEN` or, when that is unset, the token kept (owner-only) in
//! `<temp>/materialcraft-control-<port>.token`. The transport, its authentication, framing,
//! connection limits and idle timeout are the framework's (`craft_automation::server`); the
//! requests reach the UI thread through `craft_automation::control::ControlChannel`.

use std::net::TcpListener;
use std::sync::mpsc::Receiver;

use craft_automation::control::ControlRequest;
use craft_automation::security::server_token;
use craft_automation::server::{self, Listening};
use craft_ui::runtime::windows::WindowHost;

/// Listen on `127.0.0.1:port` and return the requests for the UI thread with the server's handle, which stops the
/// server when dropped, so the caller keeps it for the app's life. Bind and token failures are printed and start no
/// server.
pub fn start(port: u16, ctx: egui::Context) -> Option<(Receiver<ControlRequest>, Listening)> {
    // Bind first: the token file is named after the port actually bound (`--control 0` lets the system pick one), and
    // a port that is taken leaves no file behind.
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(listener) => listener,
        Err(e) => {
            eprintln!("materialcraft: could not start the control server: {e}");
            return None;
        }
    };
    let bound = listener.local_addr().map_or(port, |addr| addr.port());
    // Exactly one source: the framework refuses a token given both ways.
    let supplied = std::env::var("MATERIALCRAFT_CONTROL_TOKEN").ok().map(|token| token.trim().to_string());
    let path = std::env::temp_dir().join(format!("materialcraft-control-{bound}.token"));
    let (provided, token_file) = if let Some(token) = supplied.as_deref() { (Some(token), None) } else { (None, Some(path.as_path())) };
    let token = match server_token(provided, token_file) {
        Ok(token) => token,
        Err(e) => {
            eprintln!("materialcraft: control server disabled: {}", token_refusal(&e, supplied.is_some()));
            return None;
        }
    };
    if token_file.is_some() {
        eprintln!("materialcraft: control token in {}", path.display());
    }
    match server::serve(listener, token, WindowHost::of(&ctx)) {
        Ok((requests, listening)) => {
            eprintln!("materialcraft: control server listening on {}", listening.addr);
            Some((requests, listening))
        }
        Err(e) => {
            eprintln!("materialcraft: could not start the control server: {e}");
            None
        }
    }
}

/// Why no server starts, with the way out. The framework takes only a 64-hex-digit token (its challenge handshake is
/// keyed on it), so a shorter `MATERIALCRAFT_CONTROL_TOKEN` that older versions took is refused rather than padded.
fn token_refusal(e: &dyn std::fmt::Display, supplied: bool) -> String {
    if supplied {
        format!("{e}; set MATERIALCRAFT_CONTROL_TOKEN to 64 hexadecimal characters (for example `openssl rand -hex 32`), or unset it to use the token file")
    } else {
        e.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A legacy 16-character token is refused, and the refusal says how to make one the server takes.
    #[test]
    fn a_legacy_token_is_refused_with_the_migration() {
        let e = server_token(Some("0123456789abcdef"), None).unwrap_err();
        let message = token_refusal(&e, true);
        assert!(message.contains("64 hexadecimal characters") && message.contains("openssl rand -hex 32"), "{message}");
        assert!(server_token(Some(&"0123456789abcdef".repeat(4)), None).is_ok(), "a 64-hex token starts the server");
    }

    fn token_path(port: u16) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("materialcraft-control-{port}.token"))
    }

    /// With port 0 the token file is named after the port the system picked, where a client looks for it.
    #[test]
    fn an_ephemeral_port_names_the_token_file_after_the_bound_port() {
        if std::env::var_os("MATERIALCRAFT_CONTROL_TOKEN").is_some() {
            return;
        }
        let (_requests, listening) = start(0, egui::Context::default()).expect("the server starts");
        let path = token_path(listening.addr.port());
        assert!(path.exists(), "{}", path.display());
        let _ = std::fs::remove_file(path);
    }

    /// A port that is taken starts no server and leaves no token file for it.
    #[test]
    fn a_port_in_use_leaves_no_token_file() {
        if std::env::var_os("MATERIALCRAFT_CONTROL_TOKEN").is_some() {
            return;
        }
        let taken = TcpListener::bind(("127.0.0.1", 0)).expect("a port");
        let port = taken.local_addr().expect("its address").port();
        let _ = std::fs::remove_file(token_path(port));
        assert!(start(port, egui::Context::default()).is_none());
        assert!(!token_path(port).exists());
    }
}
