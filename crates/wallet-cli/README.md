# kilat-wallet-cli

[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](https://github.com/rizqianymore/kilat-blockchains/blob/main/LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)

Cross-platform CLI & TUI wallet for **Kilat Blockchain** (Linux & Windows).

## Features

- **Zero-flag auto mode**: run `wallet-cli` directly to open or create `wallet.keystore.json`
- **Plain Monero-style `shell`** (default) + clean responsive **`tui`** (`ratatui`)
- **Argon2id (RFC 9106: `64 MiB, t=3, p=4`)** + **AES-256-GCM** keystore with address AAD binding
- **`zeroize::Zeroizing`** memory wiping & hidden password prompts (`rpassword`)
- Confirmation prompt before `transfer`, `passwd` command, `klt0` & `klt1` (Bech32m) address display
- Hybrid Post-Quantum key generation (`keygen --pq`)
- Terminal QR codes (`qr`), `history`, `tx`, `supply`, `balance`, `send`, and SHA-256 PoW `mine`

## Usage

```bash
# Default interactive prompt (Monero-style)
cargo run --release

# Change keystore password
cargo run --release -- passwd --keystore wallet.keystore.json

# Generate hybrid post-quantum keystore
cargo run --release -- keygen --out pq.keystore.json --pq

# Run SHA-256 PoW miner
cargo run --release -- mine --difficulty 4
```

## Related Repositories

- [kilat-blockchains](https://github.com/rizqianymore/kilat-blockchains) — Monorepo
- [kilat-chain-core](https://github.com/rizqianymore/kilat-chain-core) — Core library
- [kilat-node](https://github.com/rizqianymore/kilat-node) — Node daemon & block explorer
- [kilat-web](https://github.com/rizqianymore/kilat-web) — Landing page

Licensed under **Apache-2.0**. Made in Indonesia.
