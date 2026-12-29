<p align="center">
  <img src="assets/kilat-banner.svg" alt="Kilat Blockchain Banner" width="100%" />
</p>

# Kilat Blockchain

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)

**Docs:** [English Usage Guide](docs/USAGE_GUIDE.md) | [Panduan Bahasa Indonesia](docs/PANDUAN_PENGGUNAAN.md) | [Logic Flowcharts](docs/FLOWCHARTS.md)

Lightweight, modular blockchain written in Rust with Proof-of-Authority (PoA) consensus, hybrid post-quantum signatures, persistent `redb` storage, a built-in web block explorer, and a cross-platform CLI/TUI wallet (Linux & Windows).

---

## Features

- **Core Protocol (`chain-core`)**
  - Prefixed `klt0<hex>` account addresses (Ed25519)
  - Hybrid Post-Quantum signatures (`Ed25519 + Dilithium3 / ML-DSA-65`, backwards compatible)
  - **RFC 6962** domain-separated binary Merkle tree (`0x00` leaf / `0x01` internal, no odd-leaf duplication — mitigates **CVE-2012-2459**)
  - BTC-style monetary policy: `50 KLT` initial block reward, halving every `210,000` blocks, `21,000,000 KLT` max supply, `8` decimals
  - SHA-256 Proof-of-Work helper (`pow.rs`) used by `wallet-cli mine`
- **Node Daemon (`node`)**
  - Persistent `redb` storage with per-account table (`accounts`), `tx_index`, chain-identity lock, and automatic schema migration (`v3`)
  - Bounded mempool (`5,000` txs, fee/nonce ordering, dedup, lowest-fee eviction)
  - Hardened P2P gossip & sync (`Hello` chain handshake, `Ping`/`Pong`, `GetBlocks`/`Blocks`, `2 MiB` capped line reader, `Semaphore(128)` global cap, per-IP limit `8`, connect/I/O timeouts)
  - `axum` HTTP RPC with `256 KiB` body limit, rate limiting, security headers (`nosniff`, `DENY`, `no-store`), CORS, optional `X-API-Key` on `POST /mine`, and graceful shutdown
  - Built-in **Web Block Explorer** (`GET /explorer`) & **Prometheus Metrics** (`GET /metrics`)
- **Wallet (`wallet-cli`)**
  - Zero-flag auto-open / auto-create encrypted keystore (`wallet.keystore.json`)
  - **Argon2id** (**RFC 9106**: `64 MiB, t=3, p=4`) + **AES-256-GCM** with address AAD binding
  - `zeroize::Zeroizing` memory wiping & hidden interactive password prompt (`rpassword`)
  - Plain **Monero-style interactive prompt** (`shell`, default mode) + clean responsive `ratatui` mode (`tui`)
  - Terminal QR code (`qr`), `history`, `tx`, `supply`, `balance`, `send`, and `mine`
  - Windows installer script (`scripts/install-windows.ps1`) & double-click launcher (`scripts/Kilat-Wallet.bat`)

---

## Project Structure

<p align="center">
  <img src="assets/kilat-architecture.svg" alt="Kilat Workspace Architecture" width="100%" />
</p>

```text
kilat/
├── Cargo.toml                  # Workspace config & shared dependencies
├── docker-compose.yml          # Single-command Docker node
├── config/
│   ├── genesis.json            # chain_id, validators, block time, initial alloc
│   └── node-1.toml             # Solo node RPC/P2P/DB/validator configuration
├── crates/
│   ├── chain-core/             # Shared crypto, PQ, tx, block (RFC 6962), PoA, PoW, state
│   ├── node/                   # Daemon: storage (redb), mempool, producer, P2P, RPC, explorer
│   └── wallet-cli/             # CLI wallet: shell, tui, keystore, QR, miner
├── examples/
│   ├── client.py               # Minimal Python RPC client
│   └── client.mjs              # Minimal Node.js / Browser fetch client
└── scripts/
    ├── install-windows.ps1     # Windows per-user installer + Desktop shortcut
    ├── Kilat-Wallet.bat        # Double-click launcher for Windows
    ├── run-local-net.sh        # 3-node local testnet (Linux/macOS)
    └── run-local-net.ps1       # 3-node local testnet (Windows PowerShell)
```

---

## Quick Start

### 1. Build & Test

```bash
cargo test --workspace
cargo build --release --workspace
```

### 2. Run a Node

```bash
RUST_LOG=info ./target/release/node --config config/node-1.toml
```

- Web Block Explorer: `http://127.0.0.1:8001/explorer`
- Prometheus Metrics: `http://127.0.0.1:8001/metrics`
- Health Check: `http://127.0.0.1:8001/health`

Or with Docker:

```bash
docker compose up --build
```

### 3. Use the Wallet (Monero-style Interactive Prompt)

Just run the binary — it automatically opens or creates `wallet.keystore.json` with a hidden password prompt:

```bash
./target/release/wallet-cli
```

Example commands inside the prompt:

```text
[wallet klt0...]: help
[wallet klt0...]: address
[wallet klt0...]: balance
[wallet klt0...]: transfer <klt0_address> 2.5 0.0001
[wallet klt0...]: history
[wallet klt0...]: tx <tx_hash>
[wallet klt0...]: blocks
[wallet klt0...]: supply
[wallet klt0...]: mine
[wallet klt0...]: qr
[wallet klt0...]: exit
```

### 4. Windows Build & Installer

Cross-compile from Linux (`sudo apt install -y mingw-w64`):

```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --workspace --target x86_64-pc-windows-gnu
```

Install on Windows (creates a Desktop shortcut **`Kilat Wallet`**):

```powershell
.\scripts\install-windows.ps1
```

---

## RPC Endpoints

| Method | Path | Description |
| :--- | :--- | :--- |
| `GET` | `/explorer` | Built-in web block explorer |
| `GET` | `/metrics` | Prometheus metrics |
| `GET` | `/health` | Liveness probe & tip height |
| `GET` | `/status` | Node ID, chain ID, height, mempool, validator |
| `GET` | `/supply` | Circulating supply, max supply, next block reward |
| `GET` | `/peers` | Configured P2P peer list |
| `GET` | `/mempool` | Pending mempool transactions |
| `GET` | `/balance/:address` | Balance & nonce for `klt0...` |
| `GET` | `/address/:address/txs` | Recent transaction history for `klt0...` |
| `GET` | `/blocks` | Latest blocks |
| `GET` | `/blocks/:height` | Block by height |
| `POST` | `/tx` | Submit a signed transaction |
| `GET` | `/tx/:hash` | Look up transaction (`pending` or `confirmed`) |
| `POST` | `/mine` | Produce next block (optional `X-API-Key` if configured) |

---

## Client Examples

```bash
python3 examples/client.py
node examples/client.mjs
```

---

## License

Licensed under the **Apache License, Version 2.0**. See [LICENSE](LICENSE) for details.
