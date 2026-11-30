//! Unit tests that do not need a running browser.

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

#[test]
fn a_bad_override_names_the_variable_and_never_launches() {
    let error = crate::chromium::resolve_executable(
        Some("/nonexistent/definitely-not-chrome"),
        |_| panic!("the override must win before any PATH lookup"),
    )
    .expect_err("a missing override path must fail");
    let message = error.message().to_string();
    assert!(message.contains("FIKRA_CHROME"), "{message}");
    assert!(message.contains("/nonexistent/definitely-not-chrome"), "{message}");
}

#[test]
fn the_first_candidate_on_the_path_wins() {
    let found = crate::chromium::resolve_executable(None, |name| {
        (name == "google-chrome").then(|| std::path::PathBuf::from("/usr/bin/google-chrome"))
    })
    .expect("a candidate was found");
    assert_eq!(found, std::path::PathBuf::from("/usr/bin/google-chrome"));
}

#[test]
fn no_browser_names_the_fix() {
    let error = crate::chromium::resolve_executable(None, |_| None)
        .expect_err("nothing on the path");
    let message = error.message().to_string();
    assert!(message.contains("FIKRA_CHROME"), "{message}");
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
