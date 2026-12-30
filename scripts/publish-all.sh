#!/usr/bin/env bash
# Push all split repos + monorepo, set GitHub descriptions/topics, and create v0.1.0 releases.
# Requires GH_TOKEN in your environment (classic PAT with `repo` scope).
set -euo pipefail

: "${GH_TOKEN:?Set GH_TOKEN first: export GH_TOKEN=...}"

OWNER="rizqianymore"
TAG="v0.1.0"

update_meta_and_release() {
  local repo="$1"
  local desc="$2"
  local topics_json="$3"
  local notes="$4"

  echo "==> Updating metadata for $OWNER/$repo"
  curl -sf -X PATCH \
    -H "Authorization: Bearer $GH_TOKEN" \
    -H "Accept: application/vnd.github+json" \
    "https://api.github.com/repos/${OWNER}/${repo}" \
    -d "{\"description\":\"${desc}\"}" > /dev/null

  curl -sf -X PUT \
    -H "Authorization: Bearer $GH_TOKEN" \
    -H "Accept: application/vnd.github+json" \
    "https://api.github.com/repos/${OWNER}/${repo}/topics" \
    -d "{\"names\":${topics_json}}" > /dev/null

  echo "==> Creating release $TAG for $OWNER/$repo"
  curl -s -X POST \
    -H "Authorization: Bearer $GH_TOKEN" \
    -H "Accept: application/vnd.github+json" \
    "https://api.github.com/repos/${OWNER}/${repo}/releases" \
    -d "{\"tag_name\":\"${TAG}\",\"name\":\"${repo} ${TAG}\",\"body\":\"${notes}\"}" > /dev/null || true
}

echo "==> Pushing monorepo and 4 split repos"
git push "https://${GH_TOKEN}@github.com/${OWNER}/kilat-blockchains.git" main
git subtree push --prefix=website           "https://${GH_TOKEN}@github.com/${OWNER}/kilat-web.git" main
git subtree push --prefix=crates/wallet-cli "https://${GH_TOKEN}@github.com/${OWNER}/kilat-wallet-cli.git" main
git subtree push --prefix=crates/node       "https://${GH_TOKEN}@github.com/${OWNER}/kilat-node.git" main
git subtree push --prefix=crates/chain-core "https://${GH_TOKEN}@github.com/${OWNER}/kilat-chain-core.git" main

update_meta_and_release "kilat-blockchains" \
  "Modular Rust blockchain with hybrid post-quantum signatures (Ed25519 + Dilithium3), RFC 6962 Merkle trees, redb v3 storage, block explorer, and CLI wallet." \
  '["rust","blockchain","cryptocurrency","post-quantum","dilithium","merkle-tree","rfc-6962","redb","axum","apache-2-0"]' \
  "Initial release v0.1.0 (Apache-2.0): chain-core, node, wallet-cli, website, and bilingual docs."

update_meta_and_release "kilat-chain-core" \
  "Core protocol library for Kilat Blockchain: klt0/klt1 Bech32m, Ed25519 + Dilithium3 hybrid PQ, RFC 6962 Merkle tree, PoA, halving, and SHA-256 PoW." \
  '["rust","blockchain","post-quantum","dilithium","bech32m","rfc-6962","cryptography","apache-2-0"]' \
  "Initial release v0.1.0 of kilat-chain-core (Apache-2.0)."

update_meta_and_release "kilat-node" \
  "Full node daemon for Kilat Blockchain: redb v3 per-account storage, hardened P2P, axum HTTP RPC, Prometheus metrics, and Bootstrap 5 block explorer." \
  '["rust","blockchain","axum","redb","p2p","block-explorer","prometheus","apache-2-0"]' \
  "Initial release v0.1.0 of kilat-node (Apache-2.0)."

update_meta_and_release "kilat-wallet-cli" \
  "Cross-platform CLI & TUI wallet for Kilat Blockchain: Monero-style shell, Argon2id RFC 9106 + AES-256-GCM AAD keystore, zeroize, QR, and PoW miner." \
  '["rust","blockchain","wallet","cli","argon2id","zeroize","post-quantum","apache-2-0"]' \
  "Initial release v0.1.0 of kilat-wallet-cli (Apache-2.0)."

update_meta_and_release "kilat-web" \
  "Official landing page and documentation site for Kilat Blockchain built with clean Bootstrap 5 and Font Awesome 6." \
  '["html","bootstrap5","blockchain","landing-page","github-pages","apache-2-0"]' \
  "Initial release v0.1.0 of kilat-web (Apache-2.0)."

echo "All repos pushed, descriptions/topics updated, and v0.1.0 releases created!"
