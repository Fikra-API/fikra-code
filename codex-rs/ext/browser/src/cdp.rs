//! A minimal CDP client: just enough to navigate, read, and screenshot.

use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

use futures::SinkExt;
use futures::StreamExt;
use serde_json::Value;
use serde_json::json;
use tokio_tungstenite::MaybeTlsStream;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use crate::error::BrowserError;

type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

/// One attached page target.
pub(crate) struct Page {
    socket: Socket,
    next_id: AtomicU64,
}

impl Page {
    /// Attaches to the first page target exposed by the DevTools HTTP endpoint.
    pub(crate) async fn attach(http_endpoint: &str) -> Result<Self, BrowserError> {
        let target = fetch_page_target(http_endpoint).await?;
        let (socket, _response) = connect_async(&target)
            .await
            .map_err(|err| BrowserError::protocol(format!("could not attach to page: {err}")))?;
        Ok(Self {
            socket,
            next_id: AtomicU64::new(1),
        })
    }

    /// Runs one CDP command and returns its result object.
    pub(crate) async fn call(&mut self, method: &str, params: Value) -> Result<Value, BrowserError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let message = json!({ "id": id, "method": method, "params": params });
        self.socket
            .send(Message::Text(message.to_string().into()))
            .await
            .map_err(|err| BrowserError::protocol(format!("send failed: {err}")))?;

        loop {
            let frame = self
                .socket
                .next()
                .await
                .ok_or_else(|| BrowserError::protocol("CDP connection closed"))?
                .map_err(|err| BrowserError::protocol(format!("receive failed: {err}")))?;
            let text = match frame {
                Message::Text(text) => text.to_string(),
                Message::Close(_) => {
                    return Err(BrowserError::protocol("CDP connection closed"));
                }
                _ => continue,
            };
            let value: Value = match serde_json::from_str(&text) {
                Ok(value) => value,
                Err(_) => continue,
            };
            if value.get("id").and_then(Value::as_u64) != Some(id) {
                continue;
            }
            if let Some(error) = value.get("error") {
                let message = error
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown protocol error");
                return Err(BrowserError::protocol(message.to_string()));
            }
            return Ok(value.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    /// Navigates and waits for the load event to settle.
    pub(crate) async fn navigate(&mut self, url: &str) -> Result<(), BrowserError> {
        let parsed = url::Url::parse(url)
            .map_err(|err| BrowserError::page(format!("not a valid URL: {err}")))?;
        if !matches!(parsed.scheme(), "http" | "https" | "file" | "about") {
            return Err(BrowserError::page(format!(
                "refusing to navigate to unsupported scheme `{}`",
                parsed.scheme()
            )));
        }
        self.call("Page.enable", json!({})).await?;
        self.call("Page.navigate", json!({ "url": parsed.as_str() }))
            .await?;
        // Poll until the document reports complete; no event loop needed.
        for _ in 0..100 {
            let state = self.call("Runtime.evaluate", json!({
                "expression": "document.readyState",
                "returnByValue": true,
            })).await?;
            let ready = state
                .get("result")
                .and_then(|result| result.get("value"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if ready == "complete" {
                return Ok(());
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        Err(BrowserError::page("page did not finish loading"))
    }

    /// Returns the page title and readable text.
    pub(crate) async fn read_page(&mut self) -> Result<PageContent, BrowserError> {
        let script = r#"
            (() => {
              const text = document.body ? document.body.innerText : '';
              return JSON.stringify({
                title: document.title,
                url: location.href,
                text: text.replace(/\n{3,}/g, '\n\n').trim(),
              });
            })()
        "#;
        let value = self
            .call(
                "Runtime.evaluate",
                json!({ "expression": script, "returnByValue": true }),
            )
            .await?;
        let raw = value
            .get("result")
            .and_then(|result| result.get("value"))
            .and_then(Value::as_str)
            .ok_or_else(|| BrowserError::page("page read returned no value"))?;
        serde_json::from_str(raw)
            .map_err(|err| BrowserError::page(format!("page read was not JSON: {err}")))
    }

    /// Captures the viewport as base64-encoded PNG.
    pub(crate) async fn screenshot(&mut self) -> Result<String, BrowserError> {
        let result = self
            .call("Page.captureScreenshot", json!({ "format": "png" }))
            .await?;
        result
            .get("data")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| BrowserError::protocol("screenshot returned no data"))
    }
}

/// What `read_page` hands back.
#[derive(Debug, serde::Deserialize)]
pub(crate) struct PageContent {
    pub(crate) title: String,
    pub(crate) url: String,
    pub(crate) text: String,
}

async fn fetch_page_target(http_endpoint: &str) -> Result<String, BrowserError> {
    let list_url = format!("{http_endpoint}/json/list");
    let body = reqwest_like_get(&list_url).await?;
    let targets: Vec<Value> = serde_json::from_str(&body)
        .map_err(|err| BrowserError::protocol(format!("bad target list: {err}")))?;
    targets
        .iter()
        .find(|target| target.get("type").and_then(Value::as_str) == Some("page"))
        .and_then(|target| target.get("webSocketDebuggerUrl"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| BrowserError::protocol("Chromium exposed no page target"))
}

async fn reqwest_like_get(url: &str) -> Result<String, BrowserError> {
    let response = reqwest::get(url)
        .await
        .map_err(|err| BrowserError::protocol(format!("{url} unreachable: {err}")))?;
    let status = response.status();
    if !status.is_success() {
        return Err(BrowserError::protocol(format!("{url} returned {status}")));
    }
    response
        .text()
        .await
        .map_err(|err| BrowserError::protocol(format!("{url} body unreadable: {err}")))
}
