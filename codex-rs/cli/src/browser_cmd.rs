//! `fikra browser` — manage the agent's headless browser.

use clap::Parser;
use clap::Subcommand;
use codex_core::config::find_codex_home;

#[derive(Debug, Parser)]
pub struct BrowserCommand {
    #[clap(subcommand)]
    pub subcommand: BrowserSubcommand,
}

#[derive(Debug, Subcommand)]
pub enum BrowserSubcommand {
    /// Download a pinned Chrome for Testing into FIKRA_HOME.
    Install(InstallArgs),

    /// Show which browser the agent would use.
    Status,
}

#[derive(Debug, Parser)]
pub struct InstallArgs {
    /// Print the download URL without fetching it.
    #[clap(long)]
    pub url_only: bool,
}

pub async fn run_browser(command: BrowserCommand) -> anyhow::Result<()> {
    match command.subcommand {
        BrowserSubcommand::Install(args) => install(args).await,
        BrowserSubcommand::Status => status(),
    }
}

async fn install(args: InstallArgs) -> anyhow::Result<()> {
    let codex_home = find_codex_home()?;
    let Some(url) = codex_browser_extension::managed_download_url() else {
        anyhow::bail!(
            "no managed browser is available for this platform. Install Chromium, \
             or set FIKRA_CHROME to its path."
        );
    };
    if args.url_only {
        println!("{url}");
        return Ok(());
    }
    println!("downloading {url}");
    let binary = codex_browser_extension::install_managed_browser(&codex_home).await?;
    println!("installed {}", binary.display());
    println!("the agent will use it when no Chromium is found on PATH.");
    Ok(())
}

fn status() -> anyhow::Result<()> {
    let codex_home = find_codex_home()?;
    match codex_browser_extension::resolved_browser() {
        Some((path, source)) => {
            println!("browser: {} ({})", path.display(), source);
            Ok(())
        }
        None => {
            println!("browser: none found");
            match codex_browser_extension::managed_browser_path(&codex_home) {
                Some(managed) => println!("managed install would go to {}", managed.display()),
                None => println!("managed install is not supported on this platform"),
            }
            println!("run `fikra browser install` to download one.");
            Ok(())
        }
    }
}
