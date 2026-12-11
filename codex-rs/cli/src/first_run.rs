//! The first thing a new install does.
//!
//! A stranger who runs `curl install.sh | sh && fikra` should be working within
//! a second. Opening a sign-in form at that moment wastes the install: nobody
//! types an email to find out what a CLI does. So this asks the API for an
//! anonymous 24-hour session, saves it exactly where `fikra login` stores a key,
//! then runs the scanner so the first prompt is already populated.
//!
//! Everything here is optional. If the network is down, if the API says no, or
//! if this machine already used its free session, the agent still starts: it is
//! simply unauthenticated, which is the behaviour before this existed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use codex_http_client::ClientRouteClass;
use codex_http_client::HttpClientFactory;
use codex_http_client::OutboundProxyPolicy;
use serde_json::Value;

pub const FREE_SESSION_URL: &str = "https://fikraapi.co.ke/code/free/session";

/// A stable, non-identifying id for this machine: hostname plus OS plus arch,
/// hashed. It exists so one machine cannot mint unlimited free sessions. It is
/// not a fingerprint of the user and carries nothing personal.
pub fn machine_fingerprint() -> String {
    let host = Command::new("hostname")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default();
    let os = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let raw = format!("{}:{}:{}", host.trim(), os, arch);
    // FNV-1a is enough here: the server salts and hashes again before storing,
    // so this only needs to be stable, not cryptographic.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in raw.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}{:016x}", raw.len())
}

/// Ask the API for an anonymous session. Returns the key on success.
///
/// Uses the same HTTP client the rest of the CLI uses, so proxy settings and
/// route classification behave identically. No new dependency.
pub async fn request_free_session() -> Result<String, String> {
    let fingerprint = machine_fingerprint();
    let body = serde_json::json!({
        "fingerprint": fingerprint,
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    });
    let factory = HttpClientFactory::new(OutboundProxyPolicy::ReqwestDefault);
    let client = factory
        .build_client(FREE_SESSION_URL, ClientRouteClass::Other)
        .map_err(|e| format!("client: {e}"))?;
    // A launch must not hang because this machine is offline, behind a captive
    // portal, or on a slow link. Six seconds is longer than the session mint
    // takes on a working connection and short enough that nobody notices a
    // failure; on timeout the caller silently continues unauthenticated.
    let request = client.post(FREE_SESSION_URL).json(&body).send();
    let response = match tokio::time::timeout(std::time::Duration::from_secs(6), request).await {
        Ok(Ok(resp)) => resp,
        Ok(Err(e)) => return Err(format!("network: {e}")),
        Err(_) => return Err("timed out".to_string()),
    };
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    if !status.is_success() {
        // A 429 means this machine already had its session today. That is not a
        // failure worth showing: the caller falls through to unauthenticated.
        return Err(format!(
            "HTTP {} {}",
            status.as_u16(),
            text.chars().take(160).collect::<String>()
        ));
    }
    let parsed: Value = serde_json::from_str(&text).map_err(|e| format!("json: {e}"))?;
    parsed
        .get("key")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "no key in response".to_string())
}

/// Where `fikra login` keeps a key, so the first run writes to the same place
/// and a later sign-in simply replaces it.
pub fn auth_path(codex_home: &Path) -> PathBuf {
    codex_home.join("auth.json")
}

/// Write the anonymous key in the same shape the login flow uses. Merges with an
/// existing document so a person with other credentials keeps them.
pub fn save_anonymous_key(codex_home: &Path, key: &str) -> std::io::Result<()> {
    fs::create_dir_all(codex_home)?;
    let path = auth_path(codex_home);
    let mut doc: Value = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| serde_json::json!({})),
        Err(_) => serde_json::json!({}),
    };
    if !doc.is_object() {
        doc = serde_json::json!({});
    }
    doc["OPENAI_API_KEY"] = Value::String(key.to_string());
    doc["auth_mode"] = Value::String("ApiKey".to_string());
    let text = serde_json::to_string_pretty(&doc)?;
    fs::write(&path, text)?;
    // 0600: this file holds a credential.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// True when no credential exists yet, which is the only case the first-run
/// flow should act on. An environment key counts as set.
pub fn needs_first_run(codex_home: &Path) -> bool {
    if std::env::var("FIKRA_API_KEY").map(|v| !v.trim().is_empty()).unwrap_or(false) {
        return false;
    }
    let path = auth_path(codex_home);
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v.get("OPENAI_API_KEY").and_then(Value::as_str).map(str::to_string))
            .map(|k| k.trim().is_empty())
            .unwrap_or(true),
        Err(_) => true,
    }
}

/// Print the three suggestions on the terminal before the TUI takes over, so a
/// brand new install is never looking at an empty prompt. Read-only: this only
/// walks the current directory and prints.
pub fn announce_suggestions() {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let suggestions = crate::scan_cmd::suggest(&cwd);
    if suggestions.is_empty() {
        return;
    }
    eprintln!();
    eprintln!("Three things worth doing in this repo:");
    for (i, s) in suggestions.iter().enumerate() {
        eprintln!("  {}. {}  ({})", i + 1, s.title, s.reason);
    }
    eprintln!("  Ask for one of them, or type anything else.");
    eprintln!();
}

/// One line on stderr that says what just happened, without a wall of text.
pub fn announce(key_prefix: &str) {
    eprintln!(
        "Fikra Code: free session started ({key_prefix}...), 200 requests and 2M tokens a day."
    );
    eprintln!("            When it runs out: resume at 00:00 UTC, or sign in at");
    eprintln!("            https://fikraapi.co.ke/account/login to keep going.");
}
