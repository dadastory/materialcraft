//! Client for the running app's control channel: one JSON request per line, replies matched by
//! `id`. Keeps one connection, reconnects once on failure.
//!
//! Two ways in: `materialcraft --control <port>` takes the token in an `auth` request
//! ([`BridgeClient::new`]); the server the app runs for agents (the ArtCraft Launcher's switch,
//! `craft_automation::agents::AgentLink`) takes the challenge handshake ([`BridgeClient::signed_in`]):
//! the app first proves it holds the token, and the token itself never crosses the wire.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::Mutex;

use crate::AutomationError;
use crate::budgets::MAX_BRIDGE_REPLY_BYTES;

type Conn = (BufReader<OwnedReadHalf>, OwnedWriteHalf);

/// How a connection proves it may drive the app.
enum Auth {
    /// `{"method":"auth","params":{"token"}}` first (`materialcraft --control`).
    Token,
    /// The challenge handshake (the agent server of the open window).
    Handshake,
}

pub struct BridgeClient {
    port: u16,
    token: String,
    auth: Auth,
    conn: Mutex<Option<Conn>>,
    next_id: AtomicU64,
}

impl BridgeClient {
    /// A client for the app on `127.0.0.1:port` (loopback only, like the server).
    pub fn new(port: u16, token: String) -> BridgeClient {
        BridgeClient { port, token, auth: Auth::Token, conn: Mutex::new(None), next_id: AtomicU64::new(1) }
    }

    /// The open app's agent server on `127.0.0.1:port` (from its connection file), signing in with
    /// the challenge handshake and `token` (from the token file the connection names).
    pub fn signed_in(port: u16, token: String) -> BridgeClient {
        BridgeClient { port, token, auth: Auth::Handshake, conn: Mutex::new(None), next_id: AtomicU64::new(1) }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    async fn connect(&self) -> Result<Conn, AutomationError> {
        let addr = ("127.0.0.1", self.port);
        let s = tokio::time::timeout(Duration::from_secs(5), TcpStream::connect(addr))
            .await
            .map_err(|_| AutomationError::Bridge(format!("timed out connecting to 127.0.0.1:{}", self.port)))?
            .map_err(|e| AutomationError::Bridge(self.cannot_connect(&e)))?;
        let (r, w) = s.into_split();
        let mut conn = (BufReader::new(r), w);
        if let Auth::Handshake = self.auth {
            self.handshake(&mut conn).await?;
            return Ok(conn);
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        tokio::time::timeout(Duration::from_secs(5), exchange(&mut conn, id, "auth", &json!({"token": self.token})))
            .await
            .map_err(|_| AutomationError::Bridge("authentication timed out".into()))??
            .map_err(|e| AutomationError::Bridge(format!("authentication failed: {e}")))?;
        Ok(conn)
    }

    /// Why a connection failed and what to do: the agent server comes and goes with the app and the
    /// launcher's switch; `--control` is a launch option.
    fn cannot_connect(&self, e: &std::io::Error) -> String {
        match self.auth {
            Auth::Handshake => format!(
                "cannot connect to MaterialCraft on 127.0.0.1:{} ({e}): it may have quit or stopped taking agents; open MaterialCraft again and check that ArtCraft Launcher › Settings › AI agents lets agents use it",
                self.port
            ),
            Auth::Token => format!("cannot connect to 127.0.0.1:{} ({e}); start the app with `materialcraft --control {}`", self.port, self.port),
        }
    }

    /// The challenge handshake (`craft_automation::security::ServerHandshake`): send a nonce, check
    /// the app's proof that it holds the token, then send this side's proof. Nothing derived from the
    /// token is sent before the app has proved itself, so a program that took the port of an app that
    /// quit learns nothing.
    async fn handshake(&self, conn: &mut Conn) -> Result<(), AutomationError> {
        use craft_automation::security::{AUTH_METHOD, CHALLENGE_METHOD, ProofRole, generate_nonce, handshake_proof, proof_matches};
        let refused = |why: &str| AutomationError::Bridge(format!("MaterialCraft on 127.0.0.1:{} refused the agent connection: {why}", self.port));
        let client_nonce = generate_nonce().map_err(|e| AutomationError::Bridge(e.to_string()))?;
        let challenge = self.auth_frame(conn, CHALLENGE_METHOD, json!({"clientNonce": client_nonce})).await?;
        if challenge.get("ok") != Some(&Value::Bool(true)) {
            return Err(refused(challenge.get("error").and_then(Value::as_str).unwrap_or("no challenge")));
        }
        let field = |key: &str| challenge.pointer(&format!("/result/{key}")).and_then(Value::as_str).unwrap_or_default().to_string();
        let (server_nonce, server_proof) = (field("serverNonce"), field("serverProof"));
        if !proof_matches(&self.token, ProofRole::Server, &client_nonce, &server_nonce, &server_proof) {
            return Err(AutomationError::Bridge(format!(
                "the program on 127.0.0.1:{} did not prove it is the MaterialCraft that published the agent connection; start MaterialCraft again",
                self.port
            )));
        }
        let proof = handshake_proof(&self.token, ProofRole::Client, &client_nonce, &server_nonce).map_err(|e| AutomationError::Bridge(e.to_string()))?;
        let signed = self.auth_frame(conn, AUTH_METHOD, json!({"proof": proof})).await?;
        if signed.get("ok") != Some(&Value::Bool(true)) {
            return Err(refused(signed.get("error").and_then(Value::as_str).unwrap_or("authentication failed")));
        }
        Ok(())
    }

    /// One handshake frame (id 0; requests count from 1) and its reply.
    async fn auth_frame(&self, conn: &mut Conn, method: &str, params: Value) -> Result<Value, AutomationError> {
        let io = |e: std::io::Error| AutomationError::Bridge(e.to_string());
        let line = format!("{}\n", json!({"id": 0, "method": method, "params": params}));
        conn.1.write_all(line.as_bytes()).await.map_err(io)?;
        conn.1.flush().await.map_err(io)?;
        let mut buf = Vec::new();
        let n = tokio::time::timeout(Duration::from_secs(10), (&mut conn.0).take(64 * 1024).read_until(b'\n', &mut buf))
            .await
            .map_err(|_| AutomationError::Bridge(format!("127.0.0.1:{} did not answer the sign-in", self.port)))?
            .map_err(io)?;
        if n == 0 {
            return Err(AutomationError::Bridge(format!("127.0.0.1:{} closed the connection during the sign-in", self.port)));
        }
        serde_json::from_slice(&buf)
            .map_err(|_| AutomationError::Bridge(format!("the program on 127.0.0.1:{} is not a MaterialCraft agent connection", self.port)))
    }

    /// Call a control method; returns its `result` or the app's error.
    pub async fn call(&self, method: &str, params: Value) -> Result<Value, AutomationError> {
        // The agent server reads requests of at most 1 MiB; say so before sending a longer one.
        if let Auth::Handshake = self.auth {
            let len = serde_json::to_string(&params).map_or(0, |p| p.len());
            if len > craft_automation::security::MAX_REQUEST_BYTES - 1024 {
                return Err(AutomationError::BadRequest(format!(
                    "`{method}` is {len} bytes, over the {} bytes MaterialCraft's window takes in one request; send less at once",
                    craft_automation::security::MAX_REQUEST_BYTES
                )));
            }
        }
        let mut guard = self.conn.lock().await;
        for attempt in 0..2 {
            let mut conn = match guard.take() {
                Some(c) => c,
                None => self.connect().await?,
            };
            let id = self.next_id.fetch_add(1, Ordering::Relaxed);
            match tokio::time::timeout(Duration::from_secs(150), exchange(&mut conn, id, method, &params)).await {
                Ok(Ok(reply)) => {
                    // An oversized reply (`Bridge`) leaves unread bytes: drop that connection.
                    if !matches!(reply, Err(AutomationError::Bridge(_))) {
                        *guard = Some(conn);
                    }
                    return reply;
                }
                // A dropped connection (the app restarted) is retried once on a fresh one.
                Ok(Err(e)) if attempt == 1 => return Err(e),
                Ok(Err(_)) => {}
                Err(_) => return Err(AutomationError::Bridge(format!("`{method}` timed out"))),
            }
        }
        Err(AutomationError::Bridge(format!("`{method}` failed")))
    }
}

/// Outer `Err`: transport failure (retryable). Inner: the app's answer.
async fn exchange(conn: &mut Conn, id: u64, method: &str, params: &Value) -> Result<Result<Value, AutomationError>, AutomationError> {
    let io = |e: std::io::Error| AutomationError::Bridge(e.to_string());
    let line = format!("{}\n", json!({"id": id, "method": method, "params": params}));
    conn.1.write_all(line.as_bytes()).await.map_err(io)?;
    conn.1.flush().await.map_err(io)?;
    let mut buf = Vec::new();
    loop {
        buf.clear();
        let n = (&mut conn.0).take(MAX_BRIDGE_REPLY_BYTES as u64 + 1).read_until(b'\n', &mut buf).await.map_err(io)?;
        if n == 0 {
            return Err(AutomationError::Bridge("the app closed the connection".into()));
        }
        if n > MAX_BRIDGE_REPLY_BYTES {
            // Not retried: the request may have completed.
            return Ok(Err(AutomationError::Bridge(format!("reply over {MAX_BRIDGE_REPLY_BYTES} bytes; the operation may have completed"))));
        }
        let Ok(v) = serde_json::from_slice::<Value>(&buf) else { continue };
        if v.get("id").and_then(Value::as_u64) != Some(id) {
            continue; // a stale reply to an earlier, timed-out request
        }
        return Ok(if v.get("ok").and_then(Value::as_bool) == Some(true) {
            Ok(v.get("result").cloned().unwrap_or(Value::Null))
        } else {
            Err(AutomationError::App(v.get("error").and_then(Value::as_str).unwrap_or("unknown error").to_string()))
        });
    }
}
