# Kilat Blockchain

Blockchain minimal berbasis Rust dengan konsensus **Proof of Authority (PoA)
round-robin**, penyimpanan **redb**, gossip P2P TCP JSON-line, HTTP RPC
(**axum**), dan **wallet-cli** dengan keystore terenkripsi (**AES-256-GCM +
Argon2id**) serta dukungan transaksi hybrid **Ed25519 + Dilithium3**.

## Struktur Proyek

| Path | Isi |
| --- | --- |
| `crates/chain-core` | Library bersama: address/keypair Ed25519, transaksi kanonik, PQ hybrid, blok + Merkle root, konsensus PoA, state akun (`apply_tx`, subsidy, cap supply). |
| `crates/node` | Daemon node: storage redb, mempool, producer, P2P gossip + sync, HTTP RPC, rate limit. |
| `crates/wallet-cli` | CLI wallet: `keygen`, `addr`, `balance`, `send`, `tx`, `qr`, `history`, `supply`, `mine`, `tui`, `chain`. |
| `config/` | `genesis.json` (solo, 1 validator), `genesis-multi.json` (3 validator), `node-1.toml`. |
| `scripts/` | `run-local-net.sh` / `.ps1` — menjalankan jaringan 3 validator lokal. |
| `crates/node/tests/e2e.rs` | Test end-to-end: spawn binary, uji RPC, auth, consensus, siklus transaksi. |

## Build & Test

```bash
cargo build --workspace
cargo test --workspace        # unit + e2e
cargo clippy --workspace --all-targets -- -D warnings
```

## Quickstart: node solo

`config/node-1.toml` memakai `config/genesis.json` (satu validator) dan
`data/solo/chain.redb`, jadi satu node langsung menghasilkan blok tiap
`block_time_secs` (5 detik) tanpa menunggu node lain.

```bash
RUST_LOG=info cargo run --bin node -- --config config/node-1.toml
```

Cek status dan saldo:

```bash
cargo run --bin wallet-cli -- chain
cargo run --bin wallet-cli -- balance klt0d7c4a2a947b511c2dbe68a1edd039e495f21578606c4247246ea08a07866dec6
```

Genesis mengalokasikan 10.000 KLT ke `alice.keystore.json` (password `rahasia`)
dan 10.000 KLT ke validator. Buat wallet sendiri:

```bash
cargo run --bin wallet-cli -- keygen --out bob.keystore.json --password rahasia
```

`keygen` menolak menimpa file yang sudah ada; gunakan `--force` bila memang
ingin mengganti.

## Quickstart: jaringan 3 validator

```bash
./scripts/run-local-net.sh        # Linux/macOS
./scripts/run-local-net.ps1       # Windows PowerShell
```

Skrip membuat `config/net-node-{1,2,3}.toml` (genesis `genesis-multi.json`,
database `data/net-{1,2,3}/chain.redb`) lalu menjalankan ketiganya. Proposer
bergiliran (`validators[height % n]`), jadi **ketiga node harus hidup** agar
chain maju lebih dari satu blok di jaringan multi-validator.

## Wallet CLI

```bash
# global options
wallet-cli --rpc http://127.0.0.1:8001 [--api-key KEY] <command>

# alamat dari secret hex (untuk menyusun genesis)
wallet-cli addr --secret-hex 0101...01

# kirim transaksi (amount & fee dalam KLT, nonce diambil otomatis + retry 1x)
wallet-cli send --keystore alice.keystore.json --password rahasia \
  --to <ALAMAT> --amount 1.5 --fee 0.0001

# lacak transaksi
wallet-cli tx <TX_HASH>

# riwayat & QR
wallet-cli history <ALAMAT>
wallet-cli qr <ALAMAT>

# supply & blok terbaru
wallet-cli supply
wallet-cli chain

# minta node menghasilkan blok berikutnya (hanya bila node adalah proposer giliran)
wallet-cli mine

# UI terminal interaktif (ratatui): History / Send / Blocks / Mining
wallet-cli tui --keystore alice.keystore.json --password rahasia
```

API key juga bisa lewat environment: `KILAT_API_KEY`.

## RPC HTTP

Semua response JSON. Body maksimum 256 KB, rate limit global 200 req/detik
(burst 400), header keamanan (`nosniff`, `X-Frame-Options: DENY`, `no-store`).

| Method | Path | Keterangan |
| --- | --- | --- |
| GET | `/health` | `{ ok, tip_height }` |
| GET | `/status` | node, chain, genesis hash, tip, mempool, validator, proposer berikutnya, apakah `/mine` butuh API key |
| GET | `/peers` | daftar peer terkonfigurasi |
| GET | `/mempool` | transaksi pending |
| GET | `/supply` | supply beredar, max supply, reward blok berikutnya |
| POST | `/mine` | produksi blok berikutnya. `X-API-Key` wajib bila `rpc_api_key` di-set. Hanya validator giliran yang bisa, reward selalu ke proposer. 409 bila bukan giliran, 429 bila terlalu cepat, 403 bila node tak punya key. |
| GET | `/balance/:address` | `{ address, balance, nonce }` |
| GET | `/address/:address/txs?limit=N` | riwayat dalam `N` blok terakhir (default 100, max 500) |
| POST | `/tx` | submit transaksi bertanda tangan |
| GET | `/tx/:hash` | `pending` / `confirmed` / 404 |
| GET | `/blocks?limit=N` | blok terbaru (default 20, max 200) |
| GET | `/blocks/:height` | satu blok |

Transaksi:

```json
{
  "chain_id": "kilat-local-1",
  "from": "klt0...",
  "to": "klt0...",
  "amount": 150000000,
  "fee": 1,
  "nonce": 0,
  "timestamp": 1767000000,
  "signature": "hex-ed25519",
  "sig_scheme": "ed25519",
  "pq_pubkey": null,
  "pq_signature": null
}
```

`amount` dan `fee` adalah base unit (8 desimal). `sig_scheme` hanya
`ed25519` atau `hybrid-ed25519-dilithium3`; pada mode hybrid, `pq_pubkey` dan
`pq_signature` wajib ada. Timestamp harus dalam ±1 jam (TTL 3600 s, skew maju
300 s).

## Aturan Konsensus & Keamanan

- **PoA round-robin.** Proposer blok `height` adalah `validators[height % n]`;
  blok harus ditandatangani Ed25519 oleh proposer dan lolos `verify_proposer`.
- **Tidak ada blok tanpa tanda tangan.** Node tanpa `validator_secret_hex`
  hanya me-relay; `produce_next_block` menolak (403/`NoValidatorKey`).
- **Reward selalu ke proposer** — sama dengan yang diterapkan peer, sehingga
  state lokal dan remote tidak bisa berbeda karena pengalihan reward.
- **Jarak blok minimum** `min_block_interval_secs` (default 1) dan timestamp
  blok tidak boleh mundur.
- **`chain_id` divalidasi di state**, bukan hanya di RPC: transaksi dari chain
  lain ditolak baik lewat gossip maupun dalam blok.
- **Genesis mengikat database.** Hash genesis dan `chain_id` disimpan di
  metadata redb; mengganti `genesis_path` pada database yang sudah ada akan
  menolak start.
- **P2P handshake.** Setiap koneksi diawali `Hello { chain_id, genesis_hash }`;
  peer beda chain/genesis langsung diputus sebelum transaksi/blok diterima.
- **Batas ukuran P2P.** Baris pesan dibaca dengan batas 2 MB tanpa buffering
  tak terbatas; satu koneksi ditutup setelah 5 pesan gagal.
- **PQ hybrid anti-downgrade.** `sig_scheme` dan `pq_pubkey` ikut ditandatangani
  dan ikut di-hash, jadi separuh PQ tidak bisa dicopot atau diganti.
- **Supply cap.** `total_supply` dilacak di state dan reward dibatasi
  `MAX_SUPPLY` (21.000.000 KLT, halving 210.000 blok).
- **Keystore.** AES-256-GCM + Argon2id (m=19 MiB, t=2, p=1), parameter KDF
  disimpan di file, address diikat sebagai AAD, file dibuat `0600`, dan
  `keygen` menolak menimpa tanpa `--force`.

## Konfigurasi Node

```toml
node_id = "node-1"
validator_address = "klt0..."           # wajib ada di genesis.validators
validator_secret_hex = "0101...01"      # opsional; harus menurunkan address di atas
p2p_addr = "127.0.0.1:7001"
rpc_addr = "127.0.0.1:8001"
rpc_api_key = "change-me"               # opsional; melindungi POST /mine
db_path = "data/solo/chain.redb"
genesis_path = "config/genesis.json"
peers = []                              # P2P statis
min_block_interval_secs = 1             # opsional
```

Startup memvalidasi: validator ada di genesis, secret cocok dengan address,
database belum terikat ke chain/genesis lain.

## Storage

redb v3: `blocks` (height → JSON blok), `tx_index` (tx hash → height),
`accounts` (address → JSON akun, hanya akun yang berubah per blok ditulis),
`meta` (tip height, schema version, chain_id, genesis hash). Migrasi otomatis
dari format lama (blob state tunggal) saat `Storage::open`.

## Batasan yang Diketahui

- Tanpa fork-choice/reorg: hanya blok `tip + 1` yang diterima. Cocok untuk PoA
  deterministik, bukan untuk partisi jaringan.
- Peer statis dari config; belum ada peer discovery, ban list persisten, atau
  pruning state/blok.
- P2P plaintext TCP, RPC tanpa TLS — jalankan hanya di localhost/private
  network atau di belakang reverse proxy TLS.
- Secret validator di config adalah kunci development; untuk deployment
  gunakan secret manager dan `rpc_api_key`.
- `alice.keystore.json` di-ignore git (berisi kunci terenkripsi password
  `rahasia`).

## Lisensi

MIT — lihat `LICENSE`.
