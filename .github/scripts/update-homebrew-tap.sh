#!/usr/bin/env bash
# Point the Homebrew tap at a release.
#
# Usage: update-homebrew-tap.sh v0.4.10 [--dry-run]
#
# Reads the published sha256 sidecars for all four targets, rewrites the formula
# in Fikra-API/homebrew-tap and pushes. Every checksum is verified to exist
# before anything is written, so a partial release cannot produce a formula that
# fails to install. Linux entries carried `:no_check`; they now carry the real
# checksum, because an unverified download is not something to ship.
set -euo pipefail

tag="${1:?usage: update-homebrew-tap.sh <tag> [--dry-run]}"
dry_run="${2:-}"
version="${tag#v}"
repo="Fikra-API/fikra-code"
tap="Fikra-API/homebrew-tap"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

sha_for() {
  local target="$1" file
  file="$workdir/fikra-package-$target.tar.gz.sha256"
  gh release download "$tag" --repo "$repo" \
    --pattern "fikra-package-$target.tar.gz.sha256" \
    --dir "$workdir" --clobber
  cut -d ' ' -f 1 < "$file"
}

mac_arm="$(sha_for aarch64-apple-darwin)"
mac_intel="$(sha_for x86_64-apple-darwin)"
linux_arm="$(sha_for aarch64-unknown-linux-musl)"
linux_intel="$(sha_for x86_64-unknown-linux-musl)"
for h in "$mac_arm" "$mac_intel" "$linux_arm" "$linux_intel"; do
  [[ ${#h} -eq 64 ]] || { echo "bad checksum: $h" >&2; exit 1; }
done

# Authenticate the clone and the push with the job token. Without it the
# clone works (public repo) but the push fails with "could not read Username",
# which is what happened on v0.4.11.
_clone_url="https://github.com/$tap.git"
if [[ -n "${GH_TOKEN:-}" ]]; then
  _clone_url="https://x-access-token:${GH_TOKEN}@github.com/$tap.git"
fi
git clone --quiet --depth 1 "$_clone_url" "$workdir/tap"
formula="$workdir/tap/fikra.rb"
[[ -f "$formula" ]] || { echo "tap has no fikra.rb" >&2; exit 1; }

python3 - "$formula" "$version" "$mac_arm" "$mac_intel" "$linux_arm" "$linux_intel" <<'PY'
import re, sys
path, version, *hashes = sys.argv[1:7]
src = open(path).read()
src = re.sub(r'version "[^"]*"', f'version "{version}"', src, count=1)
# Formula order: macOS arm, macOS Intel, Linux arm, Linux Intel.
pairs = iter(hashes)
src = re.sub(r'sha256 (?:"[^"]*"|:no_check)',
             lambda m: f'sha256 "{next(pairs)}"', src)
open(path, "w").write(src)
PY

# Only real gaps fail: a comment mentioning :no_check is fine, a sha256 field
# that still says :no_check is not.
if grep -qE '^\s*sha256 :no_check' "$formula"; then
  echo "formula still has an unverified download" >&2
  exit 1
fi
echo "--- rewritten formula"
grep -nE 'version|sha256|url' "$formula"

if [[ "$dry_run" == "--dry-run" ]]; then
  echo "dry run: not pushing"
  exit 0
fi

cd "$workdir/tap"
git add -A
if git diff --cached --quiet; then
  echo "tap already at $version"
  exit 0
fi
git -c user.name="Fikra Release" -c user.email="james@fikraapi.co.ke" \
  commit -q -m "fikra $version"
git push --quiet "$_clone_url" HEAD:main
echo "tap updated: fikra $version"
