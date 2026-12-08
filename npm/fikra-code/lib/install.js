// Resolve the GitHub release asset for this OS/arch and download it, then run
// the bundled binary. The release workflow produces exactly these names.
"use strict";
const { execFileSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const REPO = process.env.FIKRA_REPO || "Fikra-API/fikra-code";
const VERSION = process.env.FIKRA_VERSION || "latest";

function target() {
  const arch = { x64: "x86_64", arm64: "aarch64" }[process.arch];
  if (!arch) throw new Error(`unsupported architecture: ${process.arch}`);
  if (process.platform === "darwin") return `${arch}-apple-darwin`;
  if (process.platform === "linux") return `${arch}-unknown-linux-musl`;
  if (process.platform === "win32") return `${arch}-pc-windows-msvc`;
  throw new Error(`unsupported platform: ${process.platform}`);
}

function asset(t) {
  return process.platform === "win32"
    ? `fikra-package-${t}.zip`
    : `fikra-package-${t}.tar.gz`;
}

function binPath() {
  const home = process.env.FIKRA_HOME || path.join(os.homedir(), ".fikra");
  return path.join(home, "packages", "current", "bin",
    process.platform === "win32" ? "fikra.exe" : "fikra");
}

function ensure() {
  const bin = binPath();
  if (fs.existsSync(bin)) return bin;
  const t = target();
  const url = `https://github.com/${REPO}/releases/download/${VERSION}/${asset(t)}`;
  const home = process.env.FIKRA_HOME || path.join(os.homedir(), ".fikra");
  fs.mkdirSync(path.join(home, "downloads"), { recursive: true });
  const tmp = path.join(home, "downloads", asset(t));
  // The installer script is the single source of truth for extraction,
  // checksum verification and linking, so reuse it rather than duplicate it.
  const script = process.platform === "win32"
    ? "https://fikraapi.co.ke/code/install.ps1"
    : "https://fikraapi.co.ke/code/install.sh";
  if (process.platform === "win32") {
    execFileSync("powershell", ["-NoProfile", "-Command",
      `irm ${script} | iex`], { stdio: "inherit" });
  } else {
    execFileSync("sh", ["-c", `curl -fsSL ${script} | sh`], { stdio: "inherit" });
  }
  if (!fs.existsSync(bin)) throw new Error(`install finished but ${bin} is missing (${url})`);
  return bin;
}

module.exports = { ensure, binPath, target, asset };
