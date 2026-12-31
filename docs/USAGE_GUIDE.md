**Language:** English | [Bahasa Indonesia](PANDUAN_PENGGUNAAN.md)

# Usage Guide — Kilat Blockchain

Complete guide for building, running the node backend, using the wallet, mining, and integrating the **Kilat Blockchain** API.

---

## 1. Prerequisites & Build

Make sure **Rust (`cargo`)** is installed, then run from the project root:

```bash
# Run all unit and integration tests (39 tests)
cargo test --workspace

# Build release binaries (Linux / macOS / Windows)
cargo build --release --workspace
```

Built binaries are located at:
- Linux/macOS: `target/release/node` and `target/release/wallet-cli`
- Windows: `target\release\node.exe` and `target\release\wallet-cli.exe`

---

## 2. Running the Node (Backend)

### Single Node (Local)
```bash
RUST_LOG=info ./target/release/node --config config/node-1.toml
```

Available endpoints once running:
- **Web Block Explorer**: `http://127.0.0.1:8001/`
- **Prometheus Metrics**: `http://127.0.0.1:8001/metrics`
- **Health Check**: `http://127.0.0.1:8001/health`
- **Status RPC**: `http://127.0.0.1:8001/status`
- **P2P Port**: `127.0.0.1:7001`

### Docker Compose
```bash
docker compose up --build
```

### Multi-Node Testnet (3 Local Nodes)
- Linux/macOS: `./scripts/run-local-net.sh`
- Windows PowerShell: `.\scripts\run-local-net.ps1`

*(Press `Ctrl+C` for graceful shutdown.)*

---

## 3. Using the Wallet CLI

### Plain Interactive Mode (Monero-style — Default)
Simply run with no flags:
```bash
./target/release/wallet-cli
```
- If `wallet.keystore.json` **does not exist**, it prompts for a new hidden password (never written to `.bash_history`) and creates one.
- If `wallet.keystore.json` **already exists**, it prompts for your password and opens `[wallet klt1...]:`.

Commands inside the prompt:

| Command | Description |
| :--- | :--- |
| `help` | Show available commands |
| `address` | Show wallet `klt1...` address |
| `balance` | Show `KLT` balance and nonce |
| `transfer <to> <amount> [fee]` | Send `KLT` (e.g. `transfer klt1... 2.5 0.0001`) |
| `tx <hash>` | Look up transaction status (`pending` / `confirmed`) |
| `history` | Show recent incoming/outgoing transactions |
| `blocks` | Show the 10 latest blocks |
| `supply` | Show circulating supply, max supply (`21M`), & block reward |
| `status` | Show node status, height, & mempool size |
| `mine` | Run PoW mining & request next block |
| `qr` | Print terminal QR code for wallet address |
| `exit` | Quit the wallet |

### One-Shot Commands (Direct CLI)
```bash
# Check balance
./target/release/wallet-cli balance klt1...

# Send 1.5 KLT (password prompted interactively without echo)
./target/release/wallet-cli send --keystore wallet.keystore.json --to klt1... --amount 1.5

# Run PoW mining with custom difficulty
./target/release/wallet-cli mine --difficulty 4

# Print QR code
./target/release/wallet-cli qr klt1...

# Launch simple TUI mode (optional)
./target/release/wallet-cli tui
```

### Advanced: Hybrid PQ, Time-Lock, Multisig, and Light-Client Proofs
```bash
# Hybrid post-quantum keystore and transaction
./target/release/wallet-cli keygen --out pq.keystore.json --pq
./target/release/wallet-cli send --keystore pq.keystore.json --to klt1... --amount 1.5 --pq

# Time-locked transfer (not includable before the unix timestamp)
./target/release/wallet-cli send --keystore wallet.keystore.json --to klt1... \
  --amount 10 --lock-until 1800000000

# 2-of-3 native multisig: sender + 2 co-signers must approve
./target/release/wallet-cli send --keystore owner.keystore.json --to klt1... --amount 5 \
  --multisig-threshold 2 --approvers klt1...,klt1...,klt1... \
  --co-keystore bob.keystore.json --co-keystore carol.keystore.json

# Verify an account's balance against the block's authenticated state root
./target/release/wallet-cli proof klt1...
```

---

## 4. Easy Windows Installation

Cross-compile from Linux (install `mingw-w64` first if missing: `sudo apt install -y mingw-w64`):
```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --workspace --target x86_64-pc-windows-gnu
```

On Windows PowerShell, run the per-user installer once:
```powershell
.\scripts\install-windows.ps1
```
Afterward, simply **double-click the `Kilat Wallet` shortcut on your Desktop** (or run `scripts\Kilat-Wallet.bat`).

---

## 5. Backend & Frontend Integration (API / SDK)

All HTTP RPC endpoints include security headers (`nosniff`, `DENY`, `no-store`) and **CORS** for direct browser integration.

### Python Example
```bash
python3 examples/client.py
```

### Node.js / Browser Example
```bash
node examples/client.mjs
```

### RPC Endpoint Reference
| Method | Endpoint | Description |
| :--- | :--- | :--- |
| `GET` | `/` | Bootstrap 5 web block explorer |
| `GET` | `/explorer` | Legacy alias, permanent redirect to `/` |
| `GET` | `/metrics` | Prometheus metrics |
| `GET` | `/health` | Health check & tip height |
| `GET` | `/status` | Node info, `chain_id`, `tip_height`, `mempool_size` |
| `GET` | `/supply` | Circulating supply, `max_supply`, `next_block_reward` |
| `GET` | `/peers` | Configured P2P peer list |
| `GET` | `/mempool` | Pending mempool transactions |
| `GET` | `/balance/:address` | Balance & nonce for `klt1...` |
| `GET` | `/proof/:address` | Merkle inclusion proof + tip `state_root` |
| `GET` | `/address/:address/txs` | Recent transaction history for `klt1...` |
| `GET` | `/blocks` | Latest blocks |
| `GET` | `/blocks/:height` | Block detail by height |
| `POST` | `/tx` | Submit a signed transaction (JSON) |
| `GET` | `/tx/:hash` | Look up transaction by hash |
| `POST` | `/mine` | Produce next block (requires `X-API-Key` if configured) |

---

## 6. Security & Best Practices

- **Back up your keystore**: Keep a safe copy of `wallet.keystore.json`. Never commit `*.keystore.json` to Git (already ignored in `.gitignore`).
- **Avoid `--password` flags**: Omit it so the wallet prompts securely without leaking your password to `.bash_history` or `ps aux`.
- **Protect `POST /mine`**: For non-local deployments, set `rpc_api_key = "..."` in `config/node-1.toml` and pass `X-API-Key` (`wallet-cli --api-key ...`).
- **Reset node data**: Stop the node (`Ctrl+C`), run `rm -rf data/`, and restart to initialize a fresh genesis block (`#0`).
