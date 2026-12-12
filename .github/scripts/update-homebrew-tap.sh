#!/usr/bin/env bash
# Point the Homebrew tap at a release.
#
# Usage: update-homebrew-tap.sh v0.4.10
#
# Reads the published sha256 sidecars from the release, rewrites the formula in
# Fikra-API/homebrew-tap and pushes. Verifies every checksum exists before it
# writes anything, so a partial release cannot produce a broken formula.
set -euo pipefail

tag="${1:?usage: update-homebrew-tap.sh <tag>}"
version="${tag#v}"
repo="Fikra-API/fikra-code"
tap="Fikra-API/homebrew-tap"
workdir="$(mktemp -d)"
trap 'rm -rf "$workdir"' EXIT

fetch_sha() {
  local target="$1"
  gh release download "$tag" --repo "$repo" \
    --pattern "fikra-package-$target.tar.gz.sha256" \
    --dir "$workdir" --clobber
  cut -d ' ' -f 1 < "$workdir/fikra-package-$target.tar.gz.sha256"
}

arm="$(fetch_sha aarch64-apple-darwin)"
intel="$(fetch_sha x86_64-apple-darwin)"
[[ ${#arm} -eq 64 && ${#intel} -eq 64 ]] || { echo "bad checksums" >&2; exit 1; }

git clone --quiet --depth 1 "https://github.com/$tap.git" "$workdir/tap"
formula="$workdir/tap/Formula/fikra.rb"
[[ -f "$formula" ]] || formula="$workdir/tap/fikra.rb"

python3 - "$formula" "$version" "$arm" "$intel" <<'PY'
import re, sys
path, version, arm, intel = sys.argv[1:5]
src = open(path).read()
src = re.sub(r'version "[^"]*"', f'version "{version}"', src, count=1)
# First sha256 is the arm block, second is Intel, in formula order.
hashes = iter([arm, intel])
src = re.sub(r'sha256 "[^"]*"', lambda m: f'sha256 "{next(hashes)}"', src)
open(path, "w").write(src)
PY

cd "$workdir/tap"
git add -A
git -c user.name="Fikra Release" -c user.email="james@fikraapi.co.ke" \
  commit -q -m "fikra $version"
git push --quiet origin HEAD
echo "tap updated: fikra $version"
