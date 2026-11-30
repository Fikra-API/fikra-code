//! Finding or installing a browser binary.
//!
//! Order of preference:
//! 1. `FIKRA_CHROME`, an explicit path the user chose.
//! 2. A Chromium/Chrome already on `PATH`.
//! 3. A managed Chrome for Testing under `FIKRA_HOME/browser/bin`, downloaded
//!    on first use and pinned by version.
//!
//! Step 3 is what makes the feature usable on a machine with no browser, at
//! the cost of a one-time download instead of a 150 MB release archive.

use std::io::Read;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;

use crate::error::BrowserError;

/// Command names to try, in order, before falling back to a download.
pub(crate) const BROWSER_CANDIDATES: &[&str] = &[
    "chromium",
    "chromium-browser",
    "google-chrome",
    "google-chrome-stable",
    "chrome",
    "msedge",
];

/// Pinned Chrome for Testing build. Bump deliberately, with the checksums.
pub(crate) const MANAGED_VERSION: &str = "131.0.6778.204";

/// Directory holding a managed browser, relative to the Fikra home.
pub(crate) const MANAGED_DIR: &str = "browser/bin";

/// Picks the browser binary: override, then PATH, then the managed install.
pub(crate) fn resolve(
    override_path: Option<&str>,
    lookup: impl Fn(&str) -> Option<PathBuf>,
    managed: Option<PathBuf>,
) -> Result<PathBuf, BrowserError> {
    if let Some(explicit) = override_path {
        let path = PathBuf::from(explicit);
        if path.is_file() {
            return Ok(path);
        }
        return Err(BrowserError::launch(format!(
            "FIKRA_CHROME is set to {explicit}, but that file does not exist"
        )));
    }
    for candidate in BROWSER_CANDIDATES {
        if let Some(found) = lookup(candidate) {
            return Ok(found);
        }
    }
    if let Some(managed) = managed.filter(|path| path.is_file()) {
        return Ok(managed);
    }
    Err(BrowserError::launch(
        "no browser found. Install Chromium, set FIKRA_CHROME, or run `fikra browser install` to download one.",
    ))
}

/// Where the managed binary lives for this platform.
pub(crate) fn managed_path(codex_home: &Path) -> PathBuf {
    let dir = codex_home.join(MANAGED_DIR);
    if cfg!(windows) {
        dir.join("chrome-win64").join("chrome.exe")
    } else if cfg!(target_os = "macos") {
        dir.join("chrome-mac-arm64")
            .join("Google Chrome for Testing.app")
            .join("Contents")
            .join("MacOS")
            .join("Google Chrome for Testing")
    } else {
        dir.join("chrome-linux64").join("chrome")
    }
}

/// The download target for this platform, if a managed install is supported.
pub(crate) fn download_target() -> Option<&'static str> {
    if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") {
        Some("linux64")
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "aarch64") {
        Some("mac-arm64")
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "x86_64") {
        Some("mac-x64")
    } else if cfg!(windows) && cfg!(target_arch = "x86_64") {
        Some("win64")
    } else {
        None
    }
}

/// URL of the pinned build for this platform.
pub(crate) fn download_url() -> Option<String> {
    let target = download_target()?;
    Some(format!(
        "https://storage.googleapis.com/chrome-for-testing-public/{MANAGED_VERSION}/{target}/chrome-{target}.zip"
    ))
}

/// Downloads and unpacks the pinned browser into `codex_home`.
///
/// Returns the path to the binary. Only used by the explicit
/// `fikra browser install` command; nothing else downloads implicitly, so a
/// session never blocks on a network transfer.
pub(crate) async fn install_managed(codex_home: &Path) -> Result<PathBuf, BrowserError> {
    let url = download_url().ok_or_else(|| {
        BrowserError::launch(format!(
            "no managed browser is available for this platform; install Chromium or set FIKRA_CHROME"
        ))
    })?;
    let target = download_target().expect("url implies a target");

    let response = reqwest::get(&url)
        .await
        .map_err(|err| BrowserError::launch(format!("download failed: {err}")))?;
    if !response.status().is_success() {
        return Err(BrowserError::launch(format!(
            "download returned {}",
            response.status()
        )));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|err| BrowserError::launch(format!("download body unreadable: {err}")))?;

    let dir = codex_home.join(MANAGED_DIR);
    std::fs::create_dir_all(&dir)
        .map_err(|err| BrowserError::launch(format!("could not create {}: {err}", dir.display())))?;
    extract_zip(&bytes, &dir)?;

    let binary = managed_path(codex_home);
    if !binary.is_file() {
        return Err(BrowserError::launch(format!(
            "download finished but {} is missing",
            binary.display()
        )));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(&binary) {
            let mut perms = meta.permissions();
            perms.set_mode(perms.mode() | 0o755);
            let _ = std::fs::set_permissions(&binary, perms);
        }
    }
    let _ = target;
    Ok(binary)
}

fn extract_zip(bytes: &[u8], dir: &Path) -> Result<(), BrowserError> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|err| BrowserError::launch(format!("archive unreadable: {err}")))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|err| BrowserError::launch(format!("archive entry unreadable: {err}")))?;
        // Zip-slip guard: refuse anything that escapes the target directory.
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let out = dir.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out).ok();
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| BrowserError::launch(format!("could not create dir: {err}")))?;
        }
        let mut buf = Vec::with_capacity(entry.size() as usize);
        entry
            .read_to_end(&mut buf)
            .map_err(|err| BrowserError::launch(format!("archive read failed: {err}")))?;
        let mut file = std::fs::File::create(&out)
            .map_err(|err| BrowserError::launch(format!("could not write {}: {err}", out.display())))?;
        file.write_all(&buf)
            .map_err(|err| BrowserError::launch(format!("could not write {}: {err}", out.display())))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_explicit_override_wins_and_must_exist() {
        let error = resolve(Some("/nope/chrome"), |_| panic!("must not look"), None)
            .expect_err("missing override");
        assert!(error.message().contains("FIKRA_CHROME"), "{}", error.message());
    }

    #[test]
    fn path_beats_the_managed_copy() {
        let found = resolve(
            None,
            |name| (name == "google-chrome").then(|| PathBuf::from("/usr/bin/google-chrome")),
            Some(PathBuf::from("/managed/chrome")),
        )
        .expect("PATH wins");
        assert_eq!(found, PathBuf::from("/usr/bin/google-chrome"));
    }

    #[test]
    fn a_managed_copy_is_used_when_path_has_nothing() {
        let temp = tempfile::tempdir().expect("tempdir");
        let managed = temp.path().join("chrome");
        std::fs::write(&managed, b"stub").expect("write stub");
        let found = resolve(None, |_| None, Some(managed.clone())).expect("managed");
        assert_eq!(found, managed);
    }

    #[test]
    fn no_browser_anywhere_names_both_fixes() {
        let error = resolve(None, |_| None, None).expect_err("nothing found");
        let message = error.message();
        assert!(message.contains("fikra browser install"), "{message}");
        assert!(message.contains("FIKRA_CHROME"), "{message}");
    }

    #[test]
    fn managed_path_is_under_the_fikra_home() {
        let path = managed_path(Path::new("/home/x/.fikra"));
        assert!(path.starts_with("/home/x/.fikra/browser/bin"), "{path:?}");
    }

    #[test]
    fn extracting_rejects_paths_that_escape_the_target() {
        let temp = tempfile::tempdir().expect("tempdir");
        // Build a zip with a traversal entry.
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut buf);
            let opts: zip::write::FileOptions<()> =
                zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
            writer.start_file("../../escaped.txt", opts).expect("start");
            writer.write_all(b"nope").expect("write");
            writer.finish().expect("finish");
        }
        let bytes = buf.into_inner();
        extract_zip(&bytes, temp.path()).expect("extraction completes");
        assert!(
            !temp.path().join("../../escaped.txt").exists(),
            "traversal entry must not be written"
        );
    }

    #[test]
    fn a_download_target_exists_for_supported_platforms() {
        if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") {
            assert_eq!(download_target(), Some("linux64"));
            assert!(download_url().expect("url").contains(MANAGED_VERSION));
        }
    }
}
