"""`fikra migrate`: import project instructions from a rival agent.

Cursor uses .cursor/rules and .cursorrules, Claude Code uses CLAUDE.md, Gemini
CLI uses GEMINI.md, Cline uses .clinerules, Roo uses .roorules/.roomodes. This
reads whatever exists in the current directory and writes one AGENTS.md that
Fikra Code reads, so switching tools keeps the project's instructions. It never
overwrites an existing AGENTS.md; it writes AGENTS.md.fikra and prints the
command to merge.
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path

SOURCES = [
    (".cursorrules", "Cursor"),
    (".cursor/rules", "Cursor"),
    ("CLAUDE.md", "Claude Code"),
    ("GEMINI.md", "Gemini CLI"),
    (".clinerules", "Cline"),
    (".roorules", "Roo Code"),
    ("AGENTS.md", "Fikra Code"),
]


def _read(path: Path) -> str:
    if path.is_dir():
        parts = []
        for child in sorted(path.rglob("*.mdc")) + sorted(path.rglob("*.md")):
            try:
                parts.append(f"<!-- from {child.as_posix()} -->\n" + child.read_text(encoding="utf-8", errors="replace"))
            except OSError:
                continue
        return "\n\n".join(parts)
    try:
        return path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return ""


def build(root: Path) -> tuple[str, list[str]]:
    found = []
    chunks = []
    for rel, label in SOURCES:
        p = root / rel
        if not p.exists():
            continue
        text = _read(p).strip()
        if not text:
            continue
        found.append(f"{rel} ({label})")
        chunks.append(f"## Imported from {rel} ({label})\n\n{text}")
    header = (
        "# AGENTS.md\n\n"
        "Project instructions for coding agents. Imported from other tool configs "
        "by `fikra migrate`.\n"
    )
    return header + "\n\n" + "\n\n".join(chunks) + "\n" if chunks else "", found


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="fikra migrate", add_help=True)
    ap.add_argument("dir_pos", nargs="?", default=None,
                    help="project directory (default: current)")
    ap.add_argument("--dir", default=None, help="project directory (default: current)")
    ap.add_argument("--force", action="store_true", help="overwrite AGENTS.md if it exists")
    args = ap.parse_args(argv)

    root = Path(args.dir or args.dir_pos or ".").resolve()
    body, found = build(root)
    if not found:
        print("fikra migrate: no .cursorrules, CLAUDE.md, GEMINI.md, .clinerules or .roorules found here.")
        return 1
    print("Found:", ", ".join(found))
    target = root / "AGENTS.md"
    if target.exists() and not args.force:
        out = root / "AGENTS.md.fikra"
        out.write_text(body, encoding="utf-8")
        print(f"AGENTS.md exists; wrote {out.name}. Merge it, or rerun with --force.")
        return 0
    target.write_text(body, encoding="utf-8")
    print(f"Wrote {target.name} ({len(body)} bytes).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
