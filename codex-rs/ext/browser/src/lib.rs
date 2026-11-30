//! Agent-driven headless browser.
//!
//! Fikra Code launches its own Chromium with a throwaway profile and drives it
//! over the Chrome DevTools Protocol. This is deliberately *not* the user's
//! browser: no cookies, no passwords, no history unless the config opts in.

mod cdp;
mod chromium;
mod error;
mod install;
mod output;
mod policy;
mod registry;
mod schema;
mod tool;

pub use registry::install;

/// URL of the pinned browser build for this platform, for `fikra browser install`.
pub fn managed_download_url() -> Option<String> {
    install::download_url()
}

/// Where a managed browser would be installed.
pub fn managed_browser_path(codex_home: &std::path::Path) -> Option<std::path::PathBuf> {
    install::download_target().map(|_| install::managed_path(codex_home))
}

/// Downloads and unpacks the pinned browser.
pub use error::BrowserError;

pub async fn install_managed_browser(
    codex_home: &std::path::Path,
) -> Result<std::path::PathBuf, crate::error::BrowserError> {
    install::install_managed(codex_home).await
}

/// The browser the agent would use, with where it came from.
pub fn resolved_browser() -> Option<(std::path::PathBuf, &'static str)> {
    if let Ok(explicit) = std::env::var("FIKRA_CHROME") {
        let path = std::path::PathBuf::from(explicit);
        if path.is_file() {
            return Some((path, "FIKRA_CHROME"));
        }
    }
    if let Some(path) = chromium::find_on_path() {
        return Some((path, "PATH"));
    }
    chromium::managed_executable().filter(|path| path.is_file()).map(|path| (path, "managed install"))
}

#[cfg(test)]
mod e2e_tests;
#[cfg(test)]
mod tests;
