# Fikra Code 0.4.0: agent-driven browser

Written 2026-11-29. Scope: the agent controls a headless Chromium it launched
itself. A visible browser pane for a desktop host is out of scope here and is
tracked as a later milestone; the tool surface is designed so that adding a
pane later does not change it.

Work one milestone per branch/PR; CI (`.github/workflows/fikra-ci.yml`) must
pass before merge. Read CI once with `gh run list`; do not poll.

## What already exists (do not rebuild)

- Feature gates: `Feature::BrowserUse`, `BrowserUseExternal`,
  `BrowserUseFullCdpAccess`, `InAppBrowser`, `ComputerUse`
  (`codex-rs/features/src/lib.rs:2036`). None of them gate a real tool today.
- Config schema: `[browser_use]` with `allow_history_access`,
  `default_origin_policy`, and per-origin `access` / `downloads` / `uploads` /
  `full_cdp_access` (`codex-rs/config/src/browser_use.rs:1`). Parsed, not
  enforced.
- The extension pattern to copy: `codex-rs/ext/web-search` (a
  `ToolContributor` that returns `Vec<Arc<dyn ToolExecutor>>` and builds its
  own `ToolSpec`). `codex-rs/ext/image-generation` shows how a tool returns an
  image content item.

## Ground rules

- The agent never touches the user's real browser profile, cookies or saved
  passwords. A fresh, throwaway profile per session under `FIKRA_HOME`.
- Every browser action goes through the existing approval machinery; no action
  is silently allowed because it is "just a page load".
- Denials name the rule that fired and the config key that changes it.

## M1: launch, navigate, read, screenshot

New crate `codex-rs/ext/browser` (workspace member, mirrors `ext/web-search`).

- One headless Chromium per session, launched with
  `--headless=new --remote-debugging-port=0 --user-data-dir=<session>`.
  Discover the port from the `DevToolsActivePort` file; do not hardcode 9222.
- Talk CDP over the existing `tokio-tungstenite`.
- Tools: `browser.navigate`, `browser.read_page` (accessibility tree or
  markdown), `browser.screenshot` (returns an image content item like
  `view_image`).
- Kill Chromium on thread end and on drop. Never leave an orphan.
- Chromium missing: one clear error naming the install command, no silent
  fallback to a system browser.

Done when: a scripted session opens a URL, prints the page title and text, and
saves one screenshot; the process tree has no Chromium after the session ends.

## M2: interaction

- `browser.click`, `browser.type`, `browser.scroll`, `browser.back`.
- Each action returns the resulting URL and a short state summary so the model
  does not have to screenshot after every click.
- Timeouts surface as an explicit `timeout` result with a screenshot, not a
  hang.

Done when: a scripted flow fills a form on a local fixture page and submits it.

## M3: origin policy enforcement

- Enforce `[browser_use]` from config/client already parsed values:
  `access` denies navigation, `downloads` / `uploads` gate file transfer,
  `full_cdp_access` gates raw `Runtime.evaluate`.
- Session profile is wiped at exit unless `allow_history_access = true`.

Done when: navigating to a denied origin returns a named policy error and the
page is not loaded; a per-origin `upload = "deny"` blocks the upload tool.

## M4: visibility (later, desktop host)

- Render the same actions as a pane in a desktop host; the tool surface does
  not change.
- TUI fallback stays: URL + action + screenshot path.

## Open questions for Ben

1. Ship the first Chromium download ourselves, or require the user to install
   one? Bundling is big but removes a whole class of "it does not work" reports.
2. Is `computer_use` (whole screen + keyboard) ever wanted, or is browser-only
   the hard limit? It is a much larger risk surface and should stay off
   otherwise.
