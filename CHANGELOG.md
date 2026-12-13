# Fikra Code changelog

Downloads and checksums: https://github.com/Fikra-API/fikra-code/releases

## 0.4.11

New
- **The footer shows where the money is going.** Two status-line items, on by
  default: `billing-source` prints `billed: plan` or `billed: wallet`, and
  `wallet` prints the prepaid balance the plan spills into. `f2` shows the
  meter; the same numbers are what the API uses to decide the next request.
- **`spillover` and `payg` are aliases** for those items in
  `status_line_items`.

Fixed
- **The 5-hour and weekly meter was always blank.** The TUI reads it from
  `x-codex-*` response headers and the API sent none. The API now sends
  `x-codex-primary-*`, `x-codex-secondary-primary-*` and `x-codex-credits-*`,
  and `x-fikra-billing-source` names the payer for each request, so a
  plan-to-wallet hand-off is stated instead of silent.

## 0.4.10

Fixed
- **The free model follows the API, not the build.** The default is read from
  the product catalog the CLI already caches, so changing the free route on the
  server reaches existing installs on their next run instead of waiting for a
  new release. The compiled constant is now only the last resort, for a machine
  that has never reached the API.
- **The catalog records its default when it is fetched.** Previously only the
  explicit models command persisted it, so a normal session kept starting on a
  model the API had already replaced.

## 0.4.9

Fixed
- **Windows builds ship again.** The SBOM step unpacked syft with `unzip`, which
  Windows runners do not have, so the Windows job died before uploading. It now
  falls back to PowerShell's `Expand-Archive`, and syft is installed where PATH
  actually looks. Windows had no release since 0.4.3.
- **A release cannot go live half-built.** Releases are created as drafts and
  published only after every platform uploads its archive, checksum and
  signature. 0.4.8 published before its macOS and Windows builds finished, so
  `latest` pointed at a tag with nothing to download.
- **npm no longer publishes itself on a tag.** It is a manual step after the
  release has every platform, so an npm version cannot point at a release with
  nothing to download.

Changed
- **Release pages carry the notes.** Each page gets its changelog section, the
  install command, and the current free model, instead of the tag name alone.

## 0.4.8

Fixed
- **`@fikra` in an issue or PR now runs.** The action minted a free session and
  then had it refused, because the runner identified itself as a non-agent HTTP
  client. It sends `originator: fikra_code`, the same header a released CLI
  sends, so the mention replies on the free model with no key configured.
- **A mention replies with a link, not a log dump.** The comment carries a short
  summary and a `/r/<id>` link; the full transcript, model and token count stay
  behind that page instead of filling the thread.
- **The smoke check stopped asserting an old free model.** A green build was
  reported as a failure because the check still looked for the retired free
  model. It reads `FIKRA_FREE_MODEL`, defaulting to the current free id.

Changed
- **`fikra scan` and `fikra migrate` are on the first-run page.** The CLI
  onboarding page names both, and the npm one-liner, instead of only the install
  line.

## 0.4.7

New
- **A first run needs no account.** With no saved key, `fikra` asks the API for
  an anonymous session, gets a 24-hour key bound to this machine, and is working
  on the free model immediately: no email, no card, no sign-in form. When the
  200-request or 2M-token daily cap is reached it prints one line: continue free
  tomorrow at 00:00 UTC, or sign in to keep going.
- **`fikra scan` never leaves you at an empty prompt.** It reads the current
  directory (names only), and proposes three concrete tasks with the reason each
  one was chosen: missing tests first, then a README, then agent instructions,
  then an unpinned lockfile, then a genuine exploration task as the floor. It is
  read-only and local: no network, no writes. `--json` for scripts.
- **`fikra migrate` reads `~/.codex/config.toml`.** Fikra Code is a Codex CLI
  fork, so a Codex user's model, reasoning effort, approval policy and sandbox
  mode carry over instead of being reset. Only those keys are copied; paths and
  anything that could hold a secret are dropped, because the output is written
  into a repository.

Changed
- **The free model is `deepseek-v4.1-flash-free`.** The Qwen 3.8 27B route is
  being retired, so the free tier now runs on DeepSeek V4.1 Flash. Same daily
  cap: 200 requests and 2M tokens. `qwen3.8-27b-free` stays accepted, so an
  older client or a saved profile keeps its allowance instead of getting a 402.

Fixed
- **macOS builds exist again.** The previous release had both Darwin jobs
  cancelled, so macOS users were told to install a tarball that was never
  published. Both targets now ship with checksums and sigstore signatures, and
  the Homebrew formula verifies the checksum instead of using `:no_check`.

## 0.4.0

- **`/balance` and `fikra usage` show your plan.** A plan buys an allowance, not
  credit, so a subscriber's wallet reads zero while the account is fully
  entitled. `fikra usage` printed "your balance is $0, top up" to paying
  customers. It now shows the plan, then what is left in the 5-hour and weekly
  windows, in KES for KES accounts, and only suggests a top-up when there is
  neither credit nor a plan.
- **The browser is on by default.** Enable nothing; if a browser is available
  the agent gets `navigate`, `read_page`, `screenshot`, `click`, `type`, `scroll`
  and `back`. If none is installed, the extension stays silent instead of
  offering tools that can only fail.
- **`fikra browser install` / `fikra browser status`.** Install fetches a pinned
  Chrome for Testing into `FIKRA_HOME`; `--url-only` prints the URL for a machine
  that cannot download. Status reports which browser the agent would use and
  where it came from (`FIKRA_CHROME`, `PATH`, or the managed copy). Nothing is
  downloaded implicitly during a session.
- **Downloads can be denied per origin.** `downloads = "deny"` is now enforced:
  a click on that origin is refused before it is dispatched.
- **Chrome starts in containers.** The launch clears a malformed
  `DBUS_SESSION_BUS_ADDRESS` (set to `disabled:` by snapd), gives the child a
  private `XDG_RUNTIME_DIR`, and passes `--disable-dev-shm-usage`.
- **CI runs the browser end-to-end tests** against real Chrome, not just a
  compile.

## 0.3.9

Fixed
- A model added to the Fikra catalog waited up to six hours to appear, because the six-hour cache was a hard gate: the cached list was returned and no fetch was attempted. The cached catalog is now served immediately and refreshed off the critical path once it is past the TTL, so a new model shows on the next launch. A 24-hour ceiling stops an unrefreshable catalog from being served indefinitely.

New
- `fikra browser` tools (navigate, read_page, screenshot, click, type, scroll, back) are now available behind `browser_use`. The agent drives its own headless Chromium with a throwaway profile; origin rules come from `[browser_use]`. Off by default in this release: the tools add prompt weight to every turn and need a browser binary.

Build
- CI builds the browser crate's test profile and runs its end-to-end tests against Google Chrome, so "compiles" is no longer mistaken for "works". It found four real bugs before release.
- CI installs Chrome from its signed apt repository; Ubuntu's `chromium-browser` is a snap wrapper and does not run in the job.

## 0.3.8

New
- `/balance` leads with the KES amount for KES accounts, with the USD total in brackets.
- The first turn on a free model shows a one-time notice that free-model prompts are stored and used for training, with the paid-model-plus-ZDR path.
- `fikra --zdr` sends `X-Fikra-ZDR: true` on the built-in Fikra provider, so zero data retention no longer needs an exported variable. The flag works for both `fikra` and `fikra exec`.

Build
- `model_fallback` chooses the next model after a rate or quota limit, preferring a free model and never the one that just failed.
- `low_memory = true` in `config.toml` trims retained history and buffers for low-RAM machines.
- CI skips the end-to-end smoke test when `FIKRA_API_KEY` is unavailable (dependabot and fork pull requests), which previously failed those runs outright.

## 0.3.7

Fixed
- A reopened thread came back with the config default approval policy, so the first "continue" prompted even after full access had been granted. Resume now re-applies the thread's saved approval policy, reviewer and permission profile. (PR #10)
- Models the server added inherited text-plus-image modalities, so `view_image` was offered to text-only models and could only return an error. The catalog's `capabilities` now decide input modalities and original-detail support. (PR #11)

New
- `/undo` reverts the files changed by the most recent edit. Every patch records the previous bytes of the paths it touches in a bounded journal under `FIKRA_HOME`, and `/undo` restores them, removing files the patch created. (PR #13)
- `/budget` sets a session spend cap in `FIKRA_HOME/budget.toml`. `/budget 0.50` warns at 80% and reports the cap state and fallback model; `/budget off` clears it. Enforcement inside the turn loop lands next. (PR #14)
- Releases are signed with keyless cosign and ship a CycloneDX SBOM per archive. A `verify-signatures` job checks the published bundles against this repository's workflow identity. (PR #12)

Build
- CI now compiles the CLI and library test binaries on macOS (`aarch64-apple-darwin`) and Windows (`x86_64-pc-windows-msvc`), so a cross-platform break fails on the pull request instead of on the tag. (PR #17)
- CI no longer cancels an in-progress run on `main`; a cancelled run meant that commit was never verified. Pull requests still supersede their own older runs.

## 0.3.6

Fixed
- A new session could start on a paid model. The catalog marks several models as the product default; the client took the first one and recorded `qwen3.8-max`, which bills per token. A default is now accepted only when exactly one model claims it, and a recorded default from an ambiguous catalog is cleared, so the shipped free model stands.
- Diagnostics and help text still named `CODEX_HOME`, and the queue command's own errors said `codex queue`. Both now say `FIKRA_HOME` and `fikra queue`, matching the environment variable that is actually read.

## 0.3.5

Changed
- Models now come from the server. The catalog served at `fikraapi.co.ke/code/models.json` decides which models are offered, their names, descriptions, context windows and order. A model added on the server can be selected in a build that predates it, and one removed from the catalog leaves the picker. Tool and prompt settings still come from the binary. The catalog is cached for six hours, so a launch does not re-fetch, and an unreachable server falls back to the last good copy and then to the built-in list.
- The default model is now whatever the catalog marks as the product default, not a constant compiled into the release, so changing it does not need a new version. A recorded default the build cannot run is ignored.

Fixed
- Far fewer approval prompts. A write inside a path the sandbox already allows is approved without asking; previously an untrusted project prompted for such writes before checking whether the write was permitted at all. `never` policy still rejects writes outside the allowed paths.
- The login message still offered "free: DeepSeek V4.1 Flash". The free model is `qwen3.8-27b-free`.

New
- `/compare <model-a> <model-b> <prompt>` runs one prompt on two models at once and prints both answers with token counts, so picking a model is an experiment rather than a guess.
- `/catalog` compares the catalog the server serves today with the one built into this binary: models added, models no longer offered, and whether the two agree. It never calls a model, so it works offline and costs nothing.

## 0.3.4

Changed
- The model list is merged with the live catalog at `fikraapi.co.ke/code/models.json`, so names, descriptions, context windows and ordering follow the server instead of only the copy built into the binary. A model the catalog does not list, or marks unavailable, is dropped. Tool and prompt settings always stay in the binary, and if the catalog cannot be fetched the built-in list is used exactly as before.
- Long tasks finish instead of stopping mid-thought. When a model ends a turn on a sentence that only announces the next step, Fikra Code continues the turn. It now takes that decision from the message phase the model reports (commentary vs final answer) and only falls back to reading the wording when the model reports nothing.

Fixed
- `/upgrade` opened the API plans page instead of the Fikra Code plans page, so anyone who hit a limit was sent somewhere that does not sell Fikra Code.
- The README listed `qwen3.8-27b` as the free default. The free default is `qwen3.8-27b-free`; `qwen3.8-27b` is the same model on pay-per-token with no daily cap.

## 0.3.3

Changed
- The free model is now `qwen3.8-27b-free` (200 requests and 2M tokens a day, no card). `qwen3.8-27b` is the same model, paid per token with no daily cap. New sessions start on `qwen3.8-27b-free`; the model list is refreshed from the live catalog.

## 0.3.2

Fixed
- Still stopped after "All 32 pass. Now an end-to-end check through the MCP handler...": a last sentence starting with "Now" or "Next" now continues unless it reports a result ("Now all tests pass" ends normally).
- Long tasks ran out of continues. The limit is now 6 in a row without progress (resets whenever the agent runs a tool), with a ceiling of 40 per turn.

## 0.3.1

Fixed
- Fikra Code still stopped mid-task on narrations the 0.2.1 list did not know ("Rendering both emails...", "Lowering it.", "Probing the real contract.", "Now doing a real synthesis..."). Two general rules replace the word list: any sentence that opens with a verb in -ing (also after now/next/then/also), and, once a turn has run tools, any short final reply that is neither a question nor a reported result. Checked on 83 real turns: all 30 mid-task stops continue, and questions and summaries end normally.

## 0.3.0

New look
- Fikra orange is the accent colour across the app (it was the inherited ChatGPT blue): highlights, selections and prompts all change.
- The session header is a card: the Fikra Code mark and version, the model with a free/paid tag, the folder, and live GitHub, Kaggle and Colab status.
- Every session starts with a quick-actions grid: /pr, /issue, /review, /connect, /kaggle, /colab, /model, /balance.
- The footer shows the model, git branch, open PR number, context left and folder.

Changed
- Model list prices match the live catalogue: DeepSeek V4.1 Flash is $0.075 in / $0.30 out per 1M tokens, and Qwen 3.8 Max is a paid model.

## 0.2.1

Fixed
- Fikra Code stopped mid-task when the model ended a turn on an announcement instead of an action. 0.2.0 caught "Let me...", but not "Fixing my CN row to match.", "Posting the correction.", "Now confirming...", "..., let me check..." or a trailing "...". All of these now continue the turn. Checked against 61 real session endings: the 21 mid-task stops are all caught, and none of the 40 real answers are affected.
- A long run can now recover from up to 6 such stalls per turn (was 2).

## 0.2.0

New
- GitHub, Kaggle and Colab from the composer:
  - `/pr [title]` commits, pushes and opens a pull request with a real description.
  - `/issue <number>` reads a GitHub issue, fixes it on a branch, adds tests and opens a PR that closes it (no number: lists your open issues).
  - `/kaggle <owner/dataset | competition>` downloads the data with the Kaggle CLI and builds a starter notebook with EDA and a baseline.
  - `/colab [notebook]` makes a notebook Colab-ready (install cell, relative paths, badge) and gives you the Open in Colab link.
  - `/connect` shows whether GitHub (gh), Kaggle (API token) and Colab (GitHub remote) are ready, and how to fix what isn't.
- `/balance` shows your Fikra balance, free allowance and the last 7 days of usage without leaving the session.
- `/upgrade` opens the Fikra plans (KES 200 a week with M-Pesa, or from $10 a month); `/docs` opens the docs.
- New tips for all of the above.

Changed
- Default model is `qwen3.8-27b`, free on the Fikra API (200 requests and 2M tokens a day, no card). Other models are marked Paid in the picker.

Fixed
- A long run could end on a reply that only announced the next step ("Let me run the whole suite...") with no tool call, so you got no summary. Fikra Code now continues the turn (at most twice) and asks for a final summary.
- `fikra update` keeps only the newly installed version and removes older versions and downloads.

## 0.1.8

New
- `fikra usage [--days N]`: your balance, account tier and a per-day table of requests, tokens and cost, straight from the terminal.
- Zero data retention switch: `export FIKRA_ZDR=true` and every request is sent with `X-Fikra-ZDR` (no caching or storage on Fikra's side). No custom provider config needed.
- The model picker shows each model's context window and price per 1M tokens.

Changed
- Default model is now `deepseek-v4.1-flash`. The free DeepSeek offer ends on 25 November 2026 (23:59 EAT); paying users who still ask for the free model id are served by `deepseek-v4.1-flash` automatically.
- Fikra Code rides out short outages: up to 12 stream and 10 request retries with waits capped at 15 s (about 100 s in total), instead of giving up after about 6 s.

Fixed
- `fikra doctor` and the update notice checked OpenAI's Codex releases and reported "0.172.0 available". They now check Fikra Code releases.
- Text-only models are no longer offered the image viewer tool, which could only fail on them.
- Background helpers (guardian and housekeeping) asked for `gpt-5.6-luna`, which the Fikra API does not serve; they now use `fikra-auto`.

## 0.1.7

- Requests to any provider on fikraapi.co.ke are compressed, so custom providers (for example a ZDR provider) are not blocked by the edge firewall.
- A firewall block shows a short message instead of an HTML page.
- No ChatGPT plugin sync on startup when signed in with a Fikra API key.
- First release with macOS (Apple Silicon and Intel) and Linux ARM builds.

## Upstream (OpenAI Codex CLI)

Fikra Code is a fork of the OpenAI Codex CLI (Apache 2.0). Upstream history: https://github.com/openai/codex/releases

## Upstream Codex notes (not part of the Fikra Code release line)

Not shipped as Fikra Code changes; kept for attribution of the inherited base.

- Fix missing command lifecycle events when unified exec cannot create a process, preserving approval rejection and sandbox retry behavior. Thanks @Marvinthebored ([#44557](https://github.com/openai/codex/issues/44557)).
