//! Launching and tearing down the browser process.

use std::path::Path;
use std::path::PathBuf;
use std::process::Child;
use std::process::Command;
use std::process::Stdio;
use std::time::Duration;
use std::time::Instant;

use crate::error::BrowserError;

/// How long to wait for the DevTools port file before giving up.
const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
/// How often to poll for the port file while starting.
const STARTUP_POLL: Duration = Duration::from_millis(100);

/// Command names to try, in order. `$FIKRA_CHROME` wins if set.
const BROWSER_CANDIDATES: &[&str] = &[
    "chromium",
    "chromium-browser",
    "google-chrome",
    "google-chrome-stable",
    "chrome",
    "msedge",
];

/// A running Chromium that exposes a CDP endpoint and owns a private profile.
pub(crate) struct Chromium {
    child: Child,
    ws_endpoint: String,
    profile_dir: PathBuf,
    keep_profile: bool,
}

impl Chromium {
    /// Starts Chromium headless with a fresh profile under `profile_dir`.
    pub(crate) async fn launch(profile_dir: PathBuf) -> Result<Self, BrowserError> {
        if profile_dir.exists() {
            let _ = std::fs::remove_dir_all(&profile_dir);
        }
        std::fs::create_dir_all(&profile_dir)
            .map_err(|err| BrowserError::launch(format!("could not create profile dir: {err}")))?;

        let executable = find_executable()?;
        let mut child = Command::new(&executable)
            .arg("--headless=new")
            .arg("--disable-gpu")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-extensions")
            // Containers and CI runners have no usable user namespaces; without
            // this Chromium dies before opening the DevTools port.
            .arg("--no-sandbox")
            .arg("--remote-debugging-port=0")
            .arg(format!("--user-data-dir={}", profile_dir.display()))
            .arg("about:blank")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| {
                BrowserError::launch(format!(
                    "could not start {}: {err}. Install Chromium and set FIKRA_CHROME if it lives elsewhere.",
                    executable.display()
                ))
            })?;

        let port_file = profile_dir.join("DevToolsActivePort");
        let deadline = Instant::now() + STARTUP_TIMEOUT;
        let port = loop {
            if let Some(port) = read_port(&port_file) {
                break port;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let detail = drain_stderr(&mut child);
                return Err(BrowserError::launch(format!(
                    "Chromium did not open a DevTools port within {}s{}. \
                     If this is a container, check that the binary can run at all: \
                     `chromium --headless=new --version`.",
                    STARTUP_TIMEOUT.as_secs(),
                    detail
                )));
            }
            if let Ok(Some(status)) = child.try_wait() {
                let detail = drain_stderr(&mut child);
                return Err(BrowserError::launch(format!(
                    "Chromium exited during startup with {status}{detail}"
                )));
            }
            tokio::time::sleep(STARTUP_POLL).await;
        };

        Ok(Self {
            child,
            ws_endpoint: format!("ws://127.0.0.1:{port}"),
            profile_dir,
            keep_profile: false,
        })
    }

    /// Base HTTP endpoint for the DevTools protocol.
    pub(crate) fn http_endpoint(&self) -> String {
        self.ws_endpoint.replacen("ws://", "http://", 1)
    }

    /// Keeps the profile on disk after the browser stops (history access on).
    pub(crate) fn keep_profile(&mut self) {
        self.keep_profile = true;
    }

    /// Applies the config's history setting before the profile is created.
    pub(crate) fn set_keep_profile(&mut self, keep: bool) {
        self.keep_profile = keep;
    }
}

impl Drop for Chromium {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if !self.keep_profile {
            let _ = std::fs::remove_dir_all(&self.profile_dir);
        }
    }
}

fn find_executable() -> Result<PathBuf, BrowserError> {
    resolve_executable(
        std::env::var("FIKRA_CHROME").ok().as_deref(),
        |name| which(name),
    )
}

/// Picks the browser binary. Split out from `find_executable` so the rules can
/// be tested without touching the process environment or the real PATH.
pub(crate) fn resolve_executable(
    override_path: Option<&str>,
    lookup: impl Fn(&str) -> Option<PathBuf>,
) -> Result<PathBuf, BrowserError> {
    if let Some(explicit) = override_path {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Ok(path);
        }
        return Err(BrowserError::launch(format!(
            "FIKRA_CHROME is set to {explicit}, but that file does not exist"
        )));
    }
    for candidate in BROWSER_CANDIDATES {
        if let Some(found) = lookup(candidate) {
            return Ok(found);
        }
    }
    Err(BrowserError::launch(
        "no browser found. Install Chromium, or set FIKRA_CHROME to its path."
            .to_string(),
    ))
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file())
        .unwrap_or(false)
}

/// Reads whatever the browser wrote to stderr, for a one-line diagnosis.
fn drain_stderr(child: &mut Child) -> String {
    use std::io::Read;
    let Some(mut stderr) = child.stderr.take() else {
        return String::new();
    };
    let mut buf = String::new();
    let _ = stderr.read_to_string(&mut buf);
    let text = buf.trim();
    if text.is_empty() {
        return String::new();
    }
    // First meaningful line only: the rest is usually noise.
    let first = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim();
    format!(": {first}")
}

fn read_port(port_file: &Path) -> Option<u16> {
    let contents = std::fs::read_to_string(port_file).ok()?;
    let first_line = contents.lines().next()?.trim();
    first_line.parse::<u16>().ok().filter(|port| *port > 0)
}
