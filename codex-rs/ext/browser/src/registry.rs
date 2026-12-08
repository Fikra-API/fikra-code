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
        // Default-on must not advertise tools that cannot work. A machine with
        // no Chromium gets no browser tools and one log line explaining why,
        // rather than seven tools that only ever fail.
        if !crate::chromium::is_available() {
            tracing::warn!(
                "browser_use is enabled but no Chromium/Chrome binary was found; \
                 install one or set FIKRA_CHROME. Browser tools are hidden this session."
            );
            return Vec::new();
        }
        let fikra_home = config.codex_home.clone();
        let thread_id = thread_store.level_id().to_string();
        let policy = crate::policy::BrowserUsePolicy::from_merged_config(
            &config.config_layer_stack.effective_config(),
        )
        .unwrap_or_default();
        let paths = SessionPaths::new(fikra_home.to_path_buf(), &thread_id, policy);
        let shared: SharedSession = Arc::new(Mutex::new(None));

        let mut tools: Vec<Arc<dyn for<'call> ToolExecutor<codex_extension_api::ToolCall<'call>>>> =
            Vec::new();
        for op in [
            crate::tool::NAVIGATE,
            crate::tool::READ_PAGE,
            crate::tool::SCREENSHOT,
            crate::tool::CLICK,
            crate::tool::TYPE,
            crate::tool::SCROLL,
            crate::tool::BACK,
        ] {
            tools.push(Arc::new(BrowserTool {
                op,
                shared: Arc::clone(&shared),
                paths: paths.clone(),
            }));
        }
        tools
    }
}

/// Which tools the extension exposes; kept for tests and future gating.
pub(crate) fn tool_names() -> Vec<ToolName> {
    [
        crate::tool::NAVIGATE,
        crate::tool::READ_PAGE,
        crate::tool::SCREENSHOT,
        crate::tool::CLICK,
        crate::tool::TYPE,
        crate::tool::SCROLL,
        crate::tool::BACK,
    ]
    .into_iter()
        .map(|op| ToolName::namespaced(crate::tool::NAMESPACE, op))
        .collect()
}
