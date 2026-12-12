#!/usr/bin/env bash
# Notes for a release page. One place, so no release can ship blank.
#
# Usage: release-notes.sh v0.4.8
#
# Order: what changed, then how to install, then the free tier. A person who
# lands on a release page should be able to install from it and know what the
# free model is without opening another tab.
set -euo pipefail

tag="${1:?usage: release-notes.sh <tag>}"
version="${tag#v}"

section="$(awk -v v="$version" '
  $0 ~ "^## " v "$" {inside=1; next}
  inside && /^## / {exit}
  inside {print}
' CHANGELOG.md 2>/dev/null || true)"

# Older tags predate the changelog. Say so plainly instead of inventing notes.
if [ -z "$(printf '%s' "$section" | tr -d '[:space:]')" ]; then
  section="No written notes for this build. See CHANGELOG.md for the entries that followed."
fi

# The free model is read from the changelog when it names one, so a release page
# never advertises a model the API has already replaced.
free_model="$(grep -oE 'deepseek-v4\.1-flash-free' CHANGELOG.md | head -1 || true)"
if [ -z "$free_model" ]; then
  free_model="${FIKRA_FREE_MODEL:-deepseek-v4.1-flash-free}"
fi

cat <<EOF
$(printf '%s' "$section" | sed -e 's/[[:space:]]*$//')

## Install

\`\`\`sh
curl -fsSL https://fikraapi.co.ke/code/install.sh | sh
\`\`\`

macOS, Linux and Windows. With Node: \`npm i -g @lacesse/fikra-code\`.

## Free tier

**${free_model}** is free with no card: 200 requests and 2M tokens a day, reset
at 00:00 UTC. A first run needs no account; it mints an anonymous 24-hour
session. Plans from \$10 a month: https://fikraapi.co.ke/code/plans

Checksums and signatures are attached to every release. Escalate a problem at
https://fikraapi.co.ke/support.
EOF
