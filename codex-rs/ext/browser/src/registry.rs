//! Extension entry point: gated on the browser feature, one session per thread.

use std::sync::Arc;
use std::sync::Mutex;

use codex_core::config::Config;
use codex_extension_api::ExtensionData;
use codex_extension_api::ExtensionRegistryBuilder;
use codex_extension_api::ToolContributor;
use codex_extension_api::ToolExecutor;
use codex_extension_api::ToolName;
use codex_features::Feature;

use crate::tool::BrowserTool;
use crate::tool::SessionPaths;
use crate::tool::SharedSession;

/// Installs the browser extension.
pub fn install(registry: &mut ExtensionRegistryBuilder<Config>) {
    registry.tool_contributor(Arc::new(BrowserExtension));
}

struct BrowserExtension;

impl ToolContributor for BrowserExtension {
    fn tools(
        &self,
        _session_store: &ExtensionData,
        thread_store: &ExtensionData,
    ) -> Vec<Arc<dyn for<'call> ToolExecutor<codex_extension_api::ToolCall<'call>>>> {
        let Some(config) = thread_store.get::<Config>() else {
            return Vec::new();
        };
        if !config.features.enabled(Feature::BrowserUse) {
            return Vec::new();
        }
        let Some(fikra_home) = fikra_home() else {
            return Vec::new();
        };
        let thread_id = thread_store.level_id().to_string();
        let paths = SessionPaths::new(fikra_home, &thread_id);
        let shared: SharedSession = Arc::new(Mutex::new(None));

        let mut tools: Vec<Arc<dyn for<'call> ToolExecutor<codex_extension_api::ToolCall<'call>>>> =
            Vec::new();
        for op in ["navigate", "read_page", "screenshot"] {
            tools.push(Arc::new(BrowserTool {
                op,
                shared: Arc::clone(&shared),
                paths: paths.clone(),
            }));
        }
        tools
    }
}

fn fikra_home() -> Option<std::path::PathBuf> {
    if let Some(explicit) = std::env::var_os("FIKRA_HOME") {
        return Some(std::path::PathBuf::from(explicit));
    }
    std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".fikra"))
}

/// Which tools the extension exposes; kept for tests and future gating.
pub(crate) fn tool_names() -> Vec<ToolName> {
    ["navigate", "read_page", "screenshot"]
        .into_iter()
        .map(|op| ToolName::namespaced(crate::tool::NAMESPACE, op))
        .collect()
}
