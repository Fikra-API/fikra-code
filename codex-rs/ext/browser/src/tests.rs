//! Unit tests that do not need a running browser.

use crate::chromium::Chromium;
use crate::tool::SessionPaths;

#[test]
fn session_paths_live_under_codex_home() {
    let paths = SessionPaths::new(
        "/home/example/.fikra",
        "thread-123",
        crate::policy::BrowserUsePolicy::default(),
    );
    assert_eq!(
        paths.profile_dir,
        std::path::PathBuf::from("/home/example/.fikra/browser/thread-123/profile")
    );
    assert_eq!(
        paths.screenshot_dir,
        std::path::PathBuf::from("/home/example/.fikra/browser/thread-123/screenshots")
    );
    assert!(!paths.keep_history, "history is opt-in");
}

#[tokio::test]
async fn missing_browser_names_the_fix() {
    // Point FIKRA_CHROME at a file that does not exist.
    unsafe {
        std::env::set_var("FIKRA_CHROME", "/nonexistent/definitely-not-chrome");
    }
    let temp = tempfile::tempdir().expect("tempdir");
    let result = Chromium::launch(temp.path().to_path_buf()).await;
    unsafe {
        std::env::remove_var("FIKRA_CHROME");
    }
    let error = result.expect_err("launch must fail");
    let message = error.message().to_string();
    assert!(
        message.contains("FIKRA_CHROME"),
        "error should name the override to check: {message}"
    );
}

/// The config gate must not panic or launch anything.
#[test]
fn tool_list_is_stable() {
    let names = crate::registry::tool_names();
    let pairs: Vec<(String, String)> = names
        .iter()
        .map(|name| {
            (
                name.namespace.clone().unwrap_or_default(),
                name.name.clone(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        vec![
            ("browser".to_string(), "navigate".to_string()),
            ("browser".to_string(), "read_page".to_string()),
            ("browser".to_string(), "screenshot".to_string()),
            ("browser".to_string(), "click".to_string()),
            ("browser".to_string(), "type".to_string()),
            ("browser".to_string(), "scroll".to_string()),
            ("browser".to_string(), "back".to_string()),
        ]
    );
}
