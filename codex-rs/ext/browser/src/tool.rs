//! The three M1 tools, backed by a shared browser session.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;

use codex_extension_api::FunctionCallError;
use codex_extension_api::ToolCall;
use codex_extension_api::ToolExecutor;
use codex_extension_api::ToolName;
use codex_extension_api::ToolOutput;
use codex_extension_api::ToolSpec;
use codex_extension_api::parse_tool_input_schema;
use codex_tools::ResponsesApiNamespace;
use codex_tools::ResponsesApiNamespaceTool;
use codex_tools::ResponsesApiTool;
use codex_tools::ToolExposure;
use codex_tools::default_namespace_description;
use serde_json::Value;

use crate::cdp::Page;
use crate::chromium::Chromium;
use crate::error::BrowserError;
use crate::output::BrowserTextOutput;
use crate::schema::back_schema;
use crate::schema::click_schema;
use crate::schema::navigate_schema;
use crate::schema::read_page_schema;
use crate::schema::screenshot_schema;
use crate::schema::scroll_schema;
use crate::schema::type_schema;

pub(crate) const NAMESPACE: &str = "browser";
pub(crate) const NAVIGATE: &str = "navigate";
pub(crate) const READ_PAGE: &str = "read_page";
pub(crate) const SCREENSHOT: &str = "screenshot";
pub(crate) const CLICK: &str = "click";
pub(crate) const TYPE: &str = "type";
pub(crate) const SCROLL: &str = "scroll";
pub(crate) const BACK: &str = "back";

/// How long any single interaction may take before we report a timeout.
const ACTION_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// One browser per thread: launched on first use, torn down when this drops.
pub(crate) struct BrowserSession {
    pub(crate) browser: Chromium,
    pub(crate) page: Page,
    pub(crate) screenshot_dir: PathBuf,
}

impl BrowserSession {
    async fn open(
        profile_dir: PathBuf,
        screenshot_dir: PathBuf,
        keep_history: bool,
    ) -> Result<Self, BrowserError> {
        let mut browser = Chromium::launch(profile_dir).await?;
        browser.set_keep_profile(keep_history);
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

/// Shared lazily-opened session; one Chromium serves all three tools.
pub(crate) type SharedSession = Arc<Mutex<Option<BrowserSession>>>;

/// Where a thread's browser state lives, plus the rules that govern it.
#[derive(Clone)]
pub(crate) struct SessionPaths {
    pub(crate) profile_dir: PathBuf,
    pub(crate) screenshot_dir: PathBuf,
    pub(crate) keep_history: bool,
    pub(crate) policy: crate::policy::BrowserUsePolicy,
}

impl SessionPaths {
    pub(crate) fn new(
        home: impl Into<PathBuf>,
        thread_id: &str,
        policy: crate::policy::BrowserUsePolicy,
    ) -> Self {
        let base = home.into().join("browser").join(thread_id);
        Self {
            profile_dir: base.join("profile"),
            screenshot_dir: base.join("screenshots"),
            keep_history: policy.keep_history(),
            policy,
        }
    }
}

/// Runs `f` against the session, opening it on first use.
///
/// The session is taken out of the slot while borrowed so a long CDP call does
/// not hold the mutex; it is put back afterwards, even on failure, so the
/// browser stays warm.
async fn with_session<T>(
    shared: &SharedSession,
    paths: &SessionPaths,
    f: impl AsyncFnOnce(&mut BrowserSession) -> Result<T, BrowserError>,
) -> Result<T, BrowserError> {
    let existing = {
        let mut guard = shared
            .lock()
            .map_err(|_| BrowserError::protocol("browser session lock poisoned"))?;
        guard.take()
    };
    let mut session = match existing {
        Some(session) => session,
        None => {
            BrowserSession::open(
                paths.profile_dir.clone(),
                paths.screenshot_dir.clone(),
                paths.keep_history,
            )
            .await?
        }
    };
    let result = f(&mut session).await;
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
                "Capture the current viewport. The image is returned to you; it is also saved to disk.",
                screenshot_schema(),
            ),
            CLICK => spec_for(
                CLICK,
                "Click the first element matching a CSS selector.",
                click_schema(),
            ),
            TYPE => spec_for(
                TYPE,
                "Enter text into an input or textarea, optionally submitting its form.",
                type_schema(),
            ),
            SCROLL => spec_for(
                SCROLL,
                "Scroll the page by a pixel delta.",
                scroll_schema(),
            ),
            BACK => spec_for(
                BACK,
                "Go back one entry in the page history.",
                back_schema(),
            ),
            other => panic!("unknown browser tool {other}"),
        }
    }

    fn exposure(&self) -> ToolExposure {
        ToolExposure::Direct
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
                self.paths
                    .policy
                    .check_navigation(&url)
                    .map_err(BrowserError::page)?;
                with_session(&self.shared, &self.paths, async |session| {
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
                with_session(&self.shared, &self.paths, async |session| {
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
                // Screenshots go back as an image content item, so a vision
                // model sees the page; the path is kept for humans and /undo.
                let shot = with_session(&self.shared, &self.paths, async |session| {
                    let data = session.page.screenshot().await?;
                    let path = write_screenshot(session, "shot", &data)?;
                    Ok((path, data))
                })
                .await;
                return match shot {
                    Ok((path, data)) => Ok(Box::new(BrowserTextOutput::screenshot(
                        format!("screenshot saved to {}", path.display()),
                        &data,
                    )) as Box<dyn ToolOutput>),
                    Err(error) => Ok(
                        Box::new(BrowserTextOutput::error(error.to_string())) as Box<dyn ToolOutput>
                    ),
                };
            }
            CLICK => {
                let args: ClickArgs = parse_args(call.function_arguments()?)?;
                let page_url = self.current_page_url().await?;
                // A click is how a page starts a download, so enforce the
                // download policy for the page's origin before dispatching.
                self.paths
                    .policy
                    .check_download(&page_url)
                    .map_err(BrowserError::page)?;
                self.action(Action::Click {
                    selector: args.selector,
                    page_url,
                })
                .await
            }
            TYPE => {
                let args: TypeArgs = parse_args(call.function_arguments()?)?;
                self.action(Action::Type {
                    selector: args.selector,
                    text: args.text,
                    submit: args.submit,
                })
                .await
            }
            SCROLL => {
                let args: ScrollArgs = parse_args(call.function_arguments()?)?;
                self.action(Action::Scroll {
                    dx: args.dx.unwrap_or(0),
                    dy: args.dy.unwrap_or(600),
                })
                .await
            }
            BACK => self.action(Action::Back).await,
            other => Err(BrowserError::protocol(format!("unknown tool {other}"))),
        };

        Ok(match result {
            Ok(text) => Box::new(BrowserTextOutput::ok(text)) as Box<dyn ToolOutput>,
            Err(error) => Box::new(BrowserTextOutput::error(error.to_string())) as Box<dyn ToolOutput>,
        })
    }
}

/// One interaction to run against the session.
enum Action {
    Click {
        selector: String,
        /// Origin the click happens on, checked against the download policy.
        page_url: String,
    },
    Type { selector: String, text: String, submit: bool },
    Scroll { dx: i64, dy: i64 },
    Back,
}

impl BrowserTool {
    /// The URL currently loaded, for policy checks that depend on the site.
    async fn current_page_url(&self) -> Result<String, BrowserError> {
        with_session(&self.shared, &self.paths, async |session| {
            Ok(session.page.current_url().to_string())
        })
        .await
    }

    /// Runs one interaction under a timeout, then reports where the page ended
    /// up. A timeout returns a screenshot instead of hanging the turn.
    async fn action(&self, action: Action) -> Result<String, BrowserError> {
        let outcome = tokio::time::timeout(
            ACTION_TIMEOUT,
            with_session(&self.shared, &self.paths, async |session| {
                perform(action, session).await?;
                session.page.read_page().await
            }),
        )
        .await;

        match outcome {
            Ok(Ok(content)) => Ok(format!(
                "url: {}\ntitle: {}\n\n{}",
                content.url,
                content.title,
                truncate(&content.text, 2000)
            )),
            Ok(Err(error)) => Err(error),
            Err(_) => {
                let shot = with_session(&self.shared, &self.paths, async |session| {
                    let data = session.page.screenshot().await?;
                    write_screenshot(session, "timeout", &data)
                })
                .await;
                match shot {
                    Ok(path) => Err(BrowserError::page(format!(
                        "timeout: the action did not finish within {}s. Screenshot saved to {}",
                        ACTION_TIMEOUT.as_secs(),
                        path.display()
                    ))),
                    Err(_) => Err(BrowserError::page(format!(
                        "timeout: the action did not finish within {}s",
                        ACTION_TIMEOUT.as_secs()
                    ))),
                }
            }
        }
    }
}

async fn perform(action: Action, session: &mut BrowserSession) -> Result<(), BrowserError> {
    match action {
        Action::Click { selector, .. } => session.page.click(&selector).await,
        Action::Type {
            selector,
            text,
            submit,
        } => session.page.type_text(&selector, &text, submit).await,
        Action::Scroll { dx, dy } => session.page.scroll(dx, dy).await,
        Action::Back => session.page.back().await,
    }
}

fn parse_args<T: serde::de::DeserializeOwned>(raw: &str) -> Result<T, BrowserError> {
    serde_json::from_str(raw).map_err(|err| BrowserError::page(format!("bad arguments: {err}")))
}

#[derive(serde::Deserialize)]
struct ClickArgs {
    selector: String,
}

#[derive(serde::Deserialize)]
struct TypeArgs {
    selector: String,
    text: String,
    #[serde(default)]
    submit: bool,
}

#[derive(serde::Deserialize)]
struct ScrollArgs {
    #[serde(default)]
    dx: Option<i64>,
    #[serde(default)]
    dy: Option<i64>,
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

/// Writes a screenshot into the session dir and returns its path.
fn write_screenshot(
    session: &BrowserSession,
    prefix: &str,
    png_base64: &str,
) -> Result<PathBuf, BrowserError> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let path = session
        .screenshot_dir
        .join(format!("{prefix}-{stamp}.png"));
    let bytes = base64_decode(png_base64)
        .map_err(|err| BrowserError::page(format!("bad screenshot data: {err}")))?;
    std::fs::write(&path, bytes)
        .map_err(|err| BrowserError::page(format!("could not write screenshot: {err}")))?;
    Ok(path)
}

fn base64_decode(data: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|err| err.to_string())
}
