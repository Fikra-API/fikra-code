//! `fikra scan`: what to do first, without being asked.
//!
//! A first run that opens an empty prompt leaves the person to invent a task.
//! This walks the current directory, reads nothing but names, and proposes three
//! concrete things worth doing. It is strictly read-only and strictly local: it
//! never opens a file's contents except to test whether a path exists, never
//! touches the network, and never writes.
//!
//! The rules are boring on purpose. A suggestion is only offered when the
//! evidence for it is a file that exists, because a wrong suggestion teaches the
//! user to ignore suggestions.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, clap::Args)]
pub struct ScanCommand {
    /// Directory to scan (default: current directory).
    #[arg(default_value = ".")]
    pub dir: PathBuf,
    /// Print the machine-readable form instead of the human one.
    #[arg(long, default_value_t = false)]
    pub json: bool,
}

#[derive(Debug, Clone)]
pub struct Suggestion {
    pub title: String,
    pub reason: String,
    pub prompt: String,
}

const SKIP_DIRS: &[&str] = &[
    ".git", "node_modules", "target", "dist", "build", ".venv", "venv",
    "__pycache__", ".next", ".cache", "vendor", ".idea", ".vscode",
];

fn has(root: &Path, rel: &str) -> bool {
    root.join(rel).exists()
}

fn any_with_ext(root: &Path, exts: &[&str], max_depth: usize) -> Option<PathBuf> {
    fn walk(dir: &Path, exts: &[&str], depth: usize, max: usize) -> Option<PathBuf> {
        if depth > max {
            return None;
        }
        let entries = fs::read_dir(dir).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) {
                    continue;
                }
                if let Some(found) = walk(&path, exts, depth + 1, max) {
                    return Some(found);
                }
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if exts.contains(&ext) {
                    return Some(path);
                }
            }
        }
        None
    }
    walk(root, exts, 0, max_depth)
}

fn count_at_depth(root: &Path, exts: &[&str], max_depth: usize) -> usize {
    fn walk(dir: &Path, exts: &[&str], depth: usize, max: usize, n: &mut usize) {
        if depth > max {
            return;
        }
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) {
                    continue;
                }
                walk(&path, exts, depth + 1, max, n);
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if exts.contains(&ext) {
                    *n += 1;
                }
            }
        }
    }
    let mut n = 0;
    walk(root, exts, 0, max_depth, &mut n);
    n
}

/// Work out three things worth doing. Ordered by how cheap the proof is: a
/// missing test runner is cheaper to fix than a refactor, so it comes first.
pub fn suggest(root: &Path) -> Vec<Suggestion> {
    let mut out: Vec<Suggestion> = Vec::new();
    let rs = count_at_depth(root, &["rs"], 3);
    let py = count_at_depth(root, &["py"], 3);
    let ts = count_at_depth(root, &["ts", "tsx"], 3);
    let js = count_at_depth(root, &["js", "jsx"], 3);

    // 1. Can the tests even be run?
    let has_py_tests = any_with_ext(root, &["py"], 2)
        .map(|p| p.to_string_lossy().contains("test"))
        .unwrap_or(false)
        || has(root, "tests")
        || has(root, "test");
    let has_js_tests = has(root, "jest.config.js")
        || has(root, "vitest.config.ts")
        || has(root, "vitest.config.js");
    if py > 0 && !has_py_tests {
        out.push(Suggestion {
            title: "Add a first test".to_string(),
            reason: format!("{py} Python files, no tests/ directory"),
            prompt: "Add a small test suite for the most important function in this \
                     project, run it, and fix anything it breaks."
                .to_string(),
        });
    } else if (ts + js) > 0 && !has_js_tests {
        out.push(Suggestion {
            title: "Add a test runner".to_string(),
            reason: format!("{} TS/JS files, no jest or vitest config", ts + js),
            prompt: "Set up the smallest test runner for this project, write one \
                     test for an exported function, and make it pass."
                .to_string(),
        });
    } else if rs > 0 && !has(root, "Cargo.toml") {
        out.push(Suggestion {
            title: "Check the build".to_string(),
            reason: format!("{rs} Rust files, no Cargo.toml at the root"),
            prompt: "Find why this Rust project has no Cargo.toml at the root and \
                     make it build."
                .to_string(),
        });
    }

    // 2. Is there a readme a newcomer can act on?
    if !has(root, "README.md") && !has(root, "README.rst") {
        out.push(Suggestion {
            title: "Write the first README".to_string(),
            reason: "no README.md at the root".to_string(),
            prompt: "Write a README that explains what this project does, how to \
                     run it, and how to run its tests."
                .to_string(),
        });
    }

    // 3. Instructions for agents: the migration surface.
    if !has(root, "AGENTS.md") && !has(root, "CLAUDE.md") && !has(root, ".cursorrules") {
        out.push(Suggestion {
            title: "Give the agent project instructions".to_string(),
            reason: "no AGENTS.md, CLAUDE.md or .cursorrules".to_string(),
            prompt: "Write an AGENTS.md describing how this project is built, \
                     tested and formatted, so a coding agent follows the same \
                     conventions as the team."
                .to_string(),
        });
    }

    // 4. Dependencies that have not been pinned are a real, common risk.
    if out.len() < 3 && has(root, "package.json") && !has(root, "package-lock.json")
        && !has(root, "pnpm-lock.yaml") && !has(root, "yarn.lock")
    {
        out.push(Suggestion {
            title: "Pin the dependencies".to_string(),
            reason: "package.json with no lockfile".to_string(),
            prompt: "Generate a lockfile for this project and confirm the install \
                     still works."
                .to_string(),
        });
    }

    // 5. Anything is better than nothing: offer a genuine first task.
    if out.len() < 3 {
        let lang = if rs > 0 {
            "Rust"
        } else if py > 0 {
            "Python"
        } else if ts > 0 {
            "TypeScript"
        } else {
            "this project"
        };
        out.push(Suggestion {
            title: format!("Explore the {lang} code"),
            reason: "no other suggestion applied".to_string(),
            prompt: "Read this project and explain how it is structured, where the \
                     entry point is, and what the riskiest code is."
                .to_string(),
        });
    }
    while out.len() < 3 {
        out.push(Suggestion {
            title: "Run the tests and fix what fails".to_string(),
            reason: "always useful".to_string(),
            prompt: "Run the test suite, explain any failure, and fix it."
                .to_string(),
        });
    }
    out.truncate(3);
    out
}

pub fn run(cmd: ScanCommand) -> io::Result<()> {
    let root = if cmd.dir.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        cmd.dir
    };
    let suggestions = suggest(&root);
    if cmd.json {
        let items: Vec<serde_json::Value> = suggestions
            .iter()
            .map(|s| {
                serde_json::json!({
                    "title": s.title, "reason": s.reason, "prompt": s.prompt
                })
            })
            .collect();
        println!("{}", serde_json::json!({"suggestions": items}));
        return Ok(());
    }
    println!("Three things worth doing here:\n");
    for (i, s) in suggestions.iter().enumerate() {
        println!("  {}. {}", i + 1, s.title);
        println!("     {}", s.reason);
        println!("     fikra \"{}\"", s.prompt);
        println!();
    }
    Ok(())
}
