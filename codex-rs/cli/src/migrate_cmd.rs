//! `fikra migrate`: import project instructions from another coding agent.
//!
//! Cursor (.cursorrules / .cursor/rules), Claude Code (CLAUDE.md), Gemini CLI
//! (GEMINI.md), Cline (.clinerules) and Roo (.roorules) each have their own
//! convention. This reads whatever exists and writes one AGENTS.md that Fikra
//! Code reads, so switching tools keeps the project's instructions. It never
//! overwrites an existing AGENTS.md unless --force is passed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, clap::Args)]
pub struct MigrateCommand {
    /// Project directory to read from (default: current directory).
    #[arg(default_value = ".")]
    pub dir: PathBuf,
    /// Overwrite an existing AGENTS.md instead of writing AGENTS.md.fikra.
    #[arg(long, default_value_t = false)]
    pub force: bool,
    /// Also import ~/.codex/config.toml, since Fikra Code is a Codex CLI fork.
    #[arg(long, default_value_t = true)]
    pub codex_config: bool,
}

/// Codex CLI config that maps cleanly onto Fikra Code. Both are the same
/// codebase, so a Codex user's model choice, approval policy and sandbox mode
/// carry over rather than being reset. This is the migration surface neither
/// Cursor nor OpenCode can copy: they are not Codex forks.
fn codex_config_chunk() -> Option<String> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    let path = PathBuf::from(home).join(".codex").join("config.toml");
    if !path.exists() {
        return None;
    }
    let text = fs::read_to_string(&path).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    // Keep only the keys that describe how the agent behaves. Anything else may
    // hold a machine-specific path or a secret, and this file is written into a
    // repository, so it must not carry either.
    let keep = [
        "model",
        "model_reasoning_effort",
        "approval_policy",
        "sandbox_mode",
        "project_doc_max_bytes",
        "hide_agent_reasoning",
    ];
    let mut kept: Vec<String> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        if let Some((key, _)) = trimmed.split_once('=') {
            let key = key.trim();
            if keep.contains(&key) {
                kept.push(trimmed.to_string());
            }
        }
    }
    if kept.is_empty() {
        return None;
    }
    Some(format!(
        "## Imported from Codex CLI (~/.codex/config.toml)\n\n```toml\n{}\n```\n",
        kept.join("\n")
    ))
}

const SOURCES: &[(&str, &str)] = &[
    (".cursorrules", "Cursor"),
    ("CLAUDE.md", "Claude Code"),
    ("GEMINI.md", "Gemini CLI"),
    (".clinerules", "Cline"),
    (".roorules", "Roo Code"),
];

fn read_source(path: &Path) -> String {
    if path.is_dir() {
        let mut out = String::new();
        if let Ok(entries) = fs::read_dir(path) {
            let mut files: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    matches!(
                        p.extension().and_then(|s| s.to_str()),
                        Some("md" | "mdc")
                    )
                })
                .collect();
            files.sort();
            for file in files {
                if let Ok(text) = fs::read_to_string(&file) {
                    if !text.trim().is_empty() {
                        out.push_str(&format!(
                            "<!-- from {} -->\n{}\n\n",
                            file.display(),
                            text.trim_end()
                        ));
                    }
                }
            }
        }
        return out;
    }
    fs::read_to_string(path).unwrap_or_default()
}

pub fn run(cmd: MigrateCommand) -> io::Result<()> {
    let root = cmd.dir;
    let mut found: Vec<String> = Vec::new();
    let mut chunks: Vec<String> = Vec::new();
    if cmd.codex_config {
        if let Some(chunk) = codex_config_chunk() {
            found.push("~/.codex/config.toml (Codex CLI)".to_string());
            chunks.push(chunk);
        }
    }
    for (rel, label) in SOURCES {
        let path = root.join(rel);
        if !path.exists() {
            continue;
        }
        let text = read_source(&path);
        if text.trim().is_empty() {
            continue;
        }
        found.push(format!("{rel} ({label})"));
        chunks.push(format!(
            "## Imported from {rel} ({label})\n\n{}",
            text.trim_end()
        ));
    }

    if chunks.is_empty() {
        println!(
            "fikra migrate: no .cursorrules, CLAUDE.md, GEMINI.md, .clinerules, .roorules or ~/.codex/config.toml found."
        );
        return Ok(());
    }

    println!("Found: {}", found.join(", "));
    let body = format!(
        "# AGENTS.md\n\nProject instructions for coding agents. Imported from other tool configs by `fikra migrate`.\n\n{}\n",
        chunks.join("\n\n")
    );

    let target = root.join("AGENTS.md");
    if target.exists() && !cmd.force {
        let out = root.join("AGENTS.md.fikra");
        fs::write(&out, &body)?;
        println!(
            "AGENTS.md exists; wrote {}. Merge it, or rerun with --force.",
            out.display()
        );
        return Ok(());
    }
    fs::write(&target, &body)?;
    println!("Wrote {} ({} bytes).", target.display(), body.len());
    Ok(())
}
