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

#[cfg(test)]
mod e2e_tests;
#[cfg(test)]
mod tests;
