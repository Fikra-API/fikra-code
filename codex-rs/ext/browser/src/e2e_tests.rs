//! End-to-end tests that launch a real browser.
//!
//! These are skipped unless `FIKRA_BROWSER_E2E=1` is set and a browser is
//! installed, so ordinary CI runs (no Chromium on the runner) stay green.
//! Run them in a container: `FIKRA_BROWSER_E2E=1 cargo test -p codex-browser-extension`.

use crate::cdp::Page;
use crate::chromium::Chromium;

fn e2e_enabled() -> bool {
    std::env::var("FIKRA_BROWSER_E2E").as_deref() == Ok("1")
}

/// A tiny page with a link, a text field and a submit handler, served from disk.
fn fixture(dir: &std::path::Path) -> std::path::PathBuf {
    let path = dir.join("fixture.html");
    std::fs::write(
        &path,
        r#"<!doctype html>
<html>
  <head><title>Fikra Fixture</title></head>
  <body>
    <h1 id="heading">Hello browser</h1>
    <input id="name" type="text" />
    <button id="go" onclick="document.getElementById('out').textContent =
      'clicked ' + document.getElementById('name').value;">Go</button>
    <p id="out">idle</p>
  </body>
</html>"#,
    )
    .expect("write fixture");
    path
}

#[tokio::test]
async fn navigates_reads_types_clicks_and_screenshots() {
    if !e2e_enabled() {
        eprintln!("skipping: set FIKRA_BROWSER_E2E=1 to run");
        return;
    }
    let temp = tempfile::tempdir().expect("tempdir");
    let fixture_path = fixture(temp.path());
    let profile = temp.path().join("profile");
    let shots = temp.path().join("shots");
    std::fs::create_dir_all(&shots).expect("shots dir");

    let browser = Chromium::launch(profile).await.expect("launch");
    let mut page = Page::attach(&browser.http_endpoint()).await.expect("attach");

    let url = format!("file://{}", fixture_path.display());
    page.navigate(&url).await.expect("navigate");
    let content = page.read_page().await.expect("read");
    assert!(content.title.contains("Fikra Fixture"), "{:?}", content.title);
    assert!(content.text.contains("Hello browser"));

    page.type_text("#name", "fikra", false).await.expect("type");
    page.click("#go").await.expect("click");
    let after = page.read_page().await.expect("read after click");
    assert!(after.text.contains("clicked fikra"), "{:?}", after.text);

    let png = page.screenshot().await.expect("screenshot");
    assert!(!png.is_empty(), "screenshot returned empty data");
}

#[tokio::test]
async fn a_missing_selector_is_a_page_error() {
    if !e2e_enabled() {
        eprintln!("skipping: set FIKRA_BROWSER_E2E=1 to run");
        return;
    }
    let temp = tempfile::tempdir().expect("tempdir");
    let profile = temp.path().join("profile");

    let browser = Chromium::launch(profile).await.expect("launch");
    let mut page = Page::attach(&browser.http_endpoint()).await.expect("attach");
    page.navigate("about:blank").await.expect("navigate");

    let error = page.click("#does-not-exist").await.expect_err("should fail");
    assert!(
        error.message().contains("no element matches"),
        "{:?}",
        error.message()
    );
}
