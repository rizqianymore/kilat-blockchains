**Bahasa:** [English](USAGE_GUIDE.md) | Bahasa Indonesia

# Panduan Penggunaan — Kilat Blockchain

Panduan lengkap menjalankan node, menggunakan wallet, mining, dan mengintegrasikan API **Kilat Blockchain**.

---

## 1. Persiapan & Build

Pastikan **Rust (`cargo`)** sudah terpasang, lalu jalankan dari folder root proyek:

```bash
# Jalankan seluruh unit & integration test (39 test)
cargo test --workspace

# Build binary release (Linux / macOS / Windows)
cargo build --release --workspace
```

Hasil binary ada di:
- Linux/macOS: `target/release/node` dan `target/release/wallet-cli`
- Windows: `target\release\node.exe` dan `target\release\wallet-cli.exe`

---

## 2. Menjalankan Node (Backend)

### Single Node (Lokal)
```bash
RUST_LOG=info ./target/release/node --config config/node-1.toml
```

Akses setelah node menyala:
- **Web Block Explorer**: `http://127.0.0.1:8001/explorer`
- **Prometheus Metrics**: `http://127.0.0.1:8001/metrics`
- **Health Check**: `http://127.0.0.1:8001/health`
- **Status RPC**: `http://127.0.0.1:8001/status`
- **P2P Port**: `127.0.0.1:7001`

### Menggunakan Docker Compose
```bash
docker compose up --build
```

### Multi-Node Testnet (3 Node Lokal)
- Linux/macOS: `./scripts/run-local-net.sh`
- Windows PowerShell: `.\scripts\run-local-net.ps1`

*(Catatan: tekan `Ctrl+C` untuk menghentikan node dengan aman / graceful shutdown.)*

---

## 3. Menggunakan Wallet CLI

### Mode Interaktif Polos (Monero-style — Default)
Cukup jalankan tanpa argumen:
```bash
./target/release/wallet-cli
```
- Jika `wallet.keystore.json` **belum ada**, wallet otomatis meminta password baru (tersembunyi, tidak masuk `.bash_history`) dan membuatnya.
- Jika `wallet.keystore.json` **sudah ada**, wallet langsung meminta password lalu membuka prompt `[wallet klt0...]:`.

Perintah di dalam prompt:

| Perintah | Fungsi |
| :--- | :--- |
| `help` | Tampilkan daftar perintah |
| `address` | Tampilkan alamat `klt0...` wallet |
| `balance` | Cek saldo `KLT` dan nonce |
| `transfer <tujuan> <jumlah> [fee]` | Kirim `KLT` (contoh: `transfer klt0... 2.5 0.0001`) |
| `tx <hash>` | Cek status transaksi (`pending` / `confirmed`) |
| `history` | Tampilkan riwayat transaksi masuk/keluar |
| `blocks` | Tampilkan 10 blok terbaru |
| `supply` | Tampilkan supply beredar, max supply (`21M`), & reward blok |
| `status` | Cek status node, height, & ukuran mempool |
| `mine` | Jalankan mining PoW & ajukan blok berikutnya |
| `qr` | Tampilkan QR code alamat di terminal |
| `exit` | Keluar dari wallet |

### Perintah Sekali Jalan (Direct CLI)
```bash
# Cek saldo
./target/release/wallet-cli balance klt0...

# Kirim 1.5 KLT (password diminta interaktif tanpa echo)
./target/release/wallet-cli send --keystore wallet.keystore.json --to klt0... --amount 1.5

# Mining PoW dengan difficulty kustom
./target/release/wallet-cli mine --difficulty 4

# Tampilkan QR code
./target/release/wallet-cli qr klt0...

# Mode TUI sederhana (opsional)
./target/release/wallet-cli tui
```

---

## 4. Instalasi Mudah di Windows

Cross-compile dari Linux (jika belum ada `mingw-w64`: `sudo apt install -y mingw-w64`):
```bash
rustup target add x86_64-pc-windows-gnu
cargo build --release --workspace --target x86_64-pc-windows-gnu
```

Di Windows PowerShell, jalankan installer sekali saja:
```powershell
.\scripts\install-windows.ps1
```
Setelah selesai, cukup **double-click ikon `Kilat Wallet` di Desktop** (atau jalankan `scripts\Kilat-Wallet.bat`).

---

## 5. Integrasi Backend & Frontend (API / SDK)

Semua endpoint HTTP RPC sudah dilengkapi header keamanan (`nosniff`, `DENY`, `no-store`) dan **CORS** agar bisa diakses langsung dari frontend browser.

### Contoh Python
```bash
python3 examples/client.py
```

### Contoh Node.js / Browser
```bash
node examples/client.mjs
```

### Daftar Endpoint RPC
| Method | Endpoint | Keterangan |
| :--- | :--- | :--- |
| `GET` | `/explorer` | Web Block Explorer bawaan |
| `GET` | `/metrics` | Metrik Prometheus |
| `GET` | `/health` | Health check & tinggi blok |
| `GET` | `/status` | Info node, `chain_id`, `tip_height`, `mempool_size` |
| `GET` | `/supply` | Total supply beredar, `max_supply`, `next_block_reward` |
| `GET` | `/peers` | Daftar peer P2P |
| `GET` | `/mempool` | Daftar transaksi pending |
| `GET` | `/balance/:address` | Saldo & nonce akun `klt0...` |
| `GET` | `/address/:address/txs` | Riwayat transaksi akun `klt0...` |
| `GET` | `/blocks` | Daftar blok terbaru |
| `GET` | `/blocks/:height` | Detail blok berdasarkan tinggi |
| `POST` | `/tx` | Kirim transaksi bertanda tangan (JSON) |
| `GET` | `/tx/:hash` | Cek status transaksi berdasarkan hash |
| `POST` | `/mine` | Produksi blok baru (pakai `X-API-Key` jika dikonfigurasi) |

---

## 6. Keamanan & Best Practices

- **Backup Keystore**: Simpan salinan `wallet.keystore.json` di tempat aman. Jangan pernah meng-upload file `*.keystore.json` ke Git (sudah masuk `.gitignore`).
- **Jangan Pakai Flag `--password`**: Biarkan kosong agar wallet meminta password secara tersembunyi (tidak tercatat di `.bash_history` atau `ps aux`).
- **Proteksi `POST /mine`**: Untuk deployment non-lokal, aktifkan `rpc_api_key = "..."` di `config/node-1.toml` dan kirim header `X-API-Key` (`wallet-cli --api-key ...`).
- **Reset Data Node**: Hentikan node (`Ctrl+C`), jalankan `rm -rf data/`, lalu jalankan ulang node untuk memulai dari genesis baru (`#0`).
