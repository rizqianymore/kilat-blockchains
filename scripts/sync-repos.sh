#!/usr/bin/env bash
# Sync each folder cleanly to its own GitHub repository in one command.
# Usage: ./scripts/sync-repos.sh "your commit message"
# Requires GH_TOKEN in your environment.
set -euo pipefail

: "${GH_TOKEN:?Set GH_TOKEN first: export GH_TOKEN=...}"
MSG="${1:-chore: sync changes}"
OWNER="rizqianymore"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

sync_dir() {
  local dir="$1"
  local repo="$2"
  echo "==> Syncing $dir -> $OWNER/$repo"
  git clone --depth 1 "https://${GH_TOKEN}@github.com/${OWNER}/${repo}.git" "$TMP/$repo"
  # Copy files while preserving remote-only files like .github/workflows/static.yml
  cp -r "$dir"/. "$TMP/$repo"/
  (
    cd "$TMP/$repo"
    git config user.name "Kilat Dev"
    git config user.email "dev@kilat.local"
    if [[ -n "$(git status --porcelain)" ]]; then
      git add -A
      git commit -m "$MSG"
      git push "https://${GH_TOKEN}@github.com/${OWNER}/${repo}.git" main
    else
      echo "    (already up to date)"
    fi
  )
}

sync_dir "crates/chain-core" "kilat-chain-core"
sync_dir "crates/node"       "kilat-node"
sync_dir "crates/wallet-cli" "kilat-wallet-cli"
sync_dir "website"           "kilat-web"

echo "Done! All 4 repositories are synced."
