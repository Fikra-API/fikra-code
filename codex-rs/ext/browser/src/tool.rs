//! The three M1 tools, backed by a shared browser session.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::OnceLock;

use codex_extension_api::FunctionCallError;
use codex_extension_api::ToolCall;
use codex_extension_api::ToolExecutor;
use codex_extension_api::ToolExposure;
use codex_extension_api::ToolName;
use codex_extension_api::ToolOutput;
use codex_extension_api::ToolPayload;
use codex_extension_api::ToolSpec;
use codex_extension_api::parse_tool_input_schema;
use codex_tools::ResponsesApiNamespace;
use codex_tools::ResponsesApiNamespaceTool;
use codex_tools::ResponsesApiTool;
use codex_tools::default_namespace_description;
use serde_json::Value;

use crate::cdp::Page;
use crate::chromium::Chromium;
use crate::error::BrowserError;
use crate::output::BrowserTextOutput;
use crate::schema::navigate_schema;
use crate::schema::read_page_schema;
use crate::schema::screenshot_schema;

pub(crate) const NAMESPACE: &str = "browser";
const NAVIGATE: &str = "navigate";
const READ_PAGE: &str = "read_page";
const SCREENSHOT: &str = "screenshot";

/// One browser per thread: launched on first use, torn down when the tool
/// value is dropped (thread end).
pub(crate) struct BrowserSession {
    browser: Chromium,
    page: Page,
    screenshot_dir: PathBuf,
}

impl BrowserSession {
    pub(crate) async fn open(profile_dir: PathBuf, screenshot_dir: PathBuf) -> Result<Self, BrowserError> {
        let browser = Chromium::launch(profile_dir).await?;
        let page = Page::attach(&browser.http_endpoint()).await?;
        std::fs::create_dir_all(&screenshot_dir).map_err(|err| {
            BrowserError::launch(format!("could not create screenshot dir: {err}"))
        })?;
        Ok(Self {
            browser,
            page,
            screenshot_dir,
        })
    }
}

/// Held by every tool executor; shared so one Chromium serves all three.
pub(crate) type SharedSession = Arc<Mutex<Option<BrowserSession>>>;

/// Paths the session will use; resolved once from the config.
#[derive(Clone)]
pub(crate) struct SessionPaths {
    pub(crate) profile_dir: PathBuf,
    pub(crate) screenshot_dir: PathBuf,
}

impl SessionPaths {
    pub(crate) fn new(home: PathBuf, thread_id: &str) -> Self {
        let base = home.join("browser").join(thread_id);
        Self {
            profile_dir: base.join("profile"),
            screenshot_dir: base.join("screenshots"),
        }
    }
}

async fn with_session<T, F, Fut>(shared: &SharedSession, paths: &SessionPaths, f: F) -> Result<T, BrowserError>
where
    F: FnOnce(&mut BrowserSession) -> Fut,
    Fut: std::future::Future<Output = Result<T, BrowserError>>,
{
    let session = {
        let mut guard = shared
            .lock()
            .map_err(|_| BrowserError::protocol("browser session lock poisoned"))?;
        if guard.is_none() {
            let opened = crate::tool::BrowserSession::open(
                paths.profile_dir.clone(),
                paths.screenshot_dir.clone(),
            )
            .await?;
            *guard = Some(opened);
        }
        guard.take().expect("session just ensured")
    };
    let mut session = session;
    let result = f(&mut session).await;
    // Put it back even on failure so the browser stays warm for the next call.
    if let Ok(mut guard) = shared.lock() {
        *guard = Some(session);
    }
    result
}

fn spec_for(name: &str, description: &str, schema: Value) -> ToolSpec {
    let parameters = parse_tool_input_schema(&schema)
        .unwrap_or_else(|err| panic!("browser {name} schema should parse: {err}"));
    ToolSpec::Namespace(ResponsesApiNamespace {
        name: NAMESPACE.to_string(),
        description: default_namespace_description(NAMESPACE),
        tools: vec![ResponsesApiNamespaceTool::Function(ResponsesApiTool {
            name: name.to_string(),
            description: description.to_string(),
            strict: false,
            parameters,
            output_schema: None,
            defer_loading: None,
        })],
    })
}

pub(crate) struct BrowserTool {
    pub(crate) op: &'static str,
    pub(crate) shared: SharedSession,
    pub(crate) paths: SessionPaths,
}

impl<'call> ToolExecutor<ToolCall<'call>> for BrowserTool {
    fn tool_name(&self) -> ToolName {
        ToolName::namespaced(NAMESPACE, self.op)
    }

    fn spec(&self) -> ToolSpec {
        match self.op {
            NAVIGATE => spec_for(
                NAVIGATE,
                "Open a URL in the agent's own headless browser. Returns the page title and a short summary.",
                navigate_schema(),
            ),
            READ_PAGE => spec_for(
                READ_PAGE,
                "Return the current page's title, URL and readable text.",
                read_page_schema(),
            ),
            SCREENSHOT => spec_for(
                SCREENSHOT,
                "Capture the current viewport as a PNG and return its path.",
                screenshot_schema(),
            ),
            other => panic!("unknown browser tool {other}"),
        }
    }

    fn exposure(&self) -> ToolExposure {
        ToolExposure::Direct
    }

    fn supports_parallel_tool_calls(&self) -> bool {
        false
    }

    fn handle<'a>(&'a self, call: ToolCall<'call>) -> codex_extension_api::ToolExecutorFuture<'a>
    where
        'call: 'a,
    {
        Box::pin(async move { self.handle_call(call).await })
    }
}

impl BrowserTool {
    async fn handle_call(&self, call: ToolCall<'_>) -> Result<Box<dyn ToolOutput>, FunctionCallError> {
        let result: Result<String, BrowserError> = match self.op {
            NAVIGATE => {
                let args: NavigateArgs = serde_json::from_str(call.function_arguments()?)
                    .map_err(|err| BrowserError::page(format!("bad arguments: {err}")))?;
                let url = args.url;
                with_session(&self.shared, &self.paths, move |session| async move {
                    session.page.navigate(&url).await?;
                    let content = session.page.read_page().await?;
                    Ok(format!(
                        "navigated to {}\ntitle: {}\n\n{}",
                        content.url,
                        content.title,
                        truncate(&content.text, 4000)
                    ))
                })
                .await
            }
            READ_PAGE => {
                with_session(&self.shared, &self.paths, |session| async move {
                    let content = session.page.read_page().await?;
                    Ok(format!(
                        "url: {}\ntitle: {}\n\n{}",
                        content.url,
                        content.title,
                        truncate(&content.text, 8000)
                    ))
                })
                .await
            }
            SCREENSHOT => {
                let dir = self.paths.screenshot_dir.clone();
                with_session(&self.shared, &self.paths, move |session| async move {
                    let data = session.page.screenshot().await?;
                    let stamp = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(0);
                    let path = dir.join(format!("shot-{stamp}.png"));
                    let bytes = base64_decode(&data)
                        .map_err(|err| BrowserError::page(format!("bad screenshot data: {err}")))?;
                    std::fs::write(&path, bytes).map_err(|err| {
                        BrowserError::page(format!("could not write screenshot: {err}"))
                    })?;
                    Ok(format!("screenshot saved to {}", path.display()))
                })
                .await
            }
            other => Err(BrowserError::protocol(format!("unknown tool {other}"))),
        };

        Ok(match result {
            Ok(text) => Box::new(BrowserTextOutput::ok(text)) as Box<dyn ToolOutput>,
            Err(error) => Box::new(BrowserTextOutput::error(error.to_string())) as Box<dyn ToolOutput>,
        })
    }
}

#[derive(serde::Deserialize)]
struct NavigateArgs {
    url: String,
}

fn truncate(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_string();
    }
    let mut cut = limit;
    while cut > 0 && !text.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}\n… (truncated)", &text[..cut])
}

fn base64_decode(data: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|err| err.to_string())
}
