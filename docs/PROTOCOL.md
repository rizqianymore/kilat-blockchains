# Kilat Wire Formats

Semua angka waktu adalah Unix epoch dalam detik. Semua hash adalah hex
lowercase SHA-256 (64 karakter). Semua address kanonik adalah string **Bech32m**
`klt1...` (BIP-350, payload 32 byte).

## Address

Address = encode Bech32m (HRP `klt`) dari 32-byte Ed25519 public key. Checksum
Bech32m mendeteksi hingga 4 karakter salah ketik dan menolak huruf campur
tangan (mixed case).

- Encode: 32 byte → konversi bit 8→5 → checksum `0x2bc830a3` → `klt1<data><checksum>`.
- Decode: verifikasi checksum, lalu konversi balik 5→8 bit; hasil wajib 32 byte.
- **Kompatibilitas**: `klt0<64 hex>` (format lama) dan 64 hex tanpa prefix tetap
  diterima saat deserialisasi, lalu dinormalisasi ke bentuk kanonik `klt1...`.
  Keystore/konfigurasi lama karena itu tidak perlu diubah manual.
- `Address` di memori selalu bentuk kanonik, sehingga perbandingan byte aman.

## Transaction

```json
{
  "chain_id": "kilat-local-1",
  "from": "klt1...",
  "to": "klt1...",
  "amount": 150000000,
  "fee": 1,
  "nonce": 0,
  "timestamp": 1767000000,
  "unlock_time": 0,
  "signature": "<64-byte hex>",
  "sig_scheme": "ed25519 | hybrid-ed25519-dilithium3",
  "pq_pubkey": "<hex | absent>",
  "pq_signature": "<hex | absent>",
  "multisig": { "threshold": 2, "approvers": ["klt1...", "klt1..."] },
  "approvals": ["<64-byte hex>", "..."]
}
```

Field opsional `unlock_time`, `multisig`, dan `approvals` tidak dikirim saat
kosong/0 (backward compatible).

### Time-lock

`unlock_time = 0` berarti tanpa lock. Jika > 0, transaksi hanya boleh masuk blok
dengan `block.header.timestamp >= unlock_time`; sebelum itu `apply_tx` gagal
dengan `TxLocked` dan producer mengembalikannya ke mempool. Mempool tidak
menghapusnya karena TTL bila `unlock_time` masih di masa depan, sehingga
vesting jangka panjang tetap bisa di-queue.

### Multisig (native M-of-N)

- Tanda tangan `from` **selalu** wajib.
- `threshold` = jumlah approver berbeda yang harus ikut menandatangani,
  di samping tanda tangan pengirim.
- `approvers`: maksimal 16 address unik, tidak boleh memuat `from`.
  `threshold` harus ≥ 1 dan ≤ jumlah approver.
- `approvals` berisi tanda tangan Ed25519 dari approver atas payload kanonik.
  Setiap approval harus cocok dengan approver yang belum terpakai; duplikat
  atau tanda tangan asing ditolak (`InvalidMultisig`).
- Tanda tangan approval **tidak** termasuk payload kanonik (karena mereka
  adalah tanda tangan itu sendiri), jadi menambah co-signature tidak
  membatalkan tanda tangan utama.

Payload yang ditandatangani dan di-hash (`canonical_bytes`) adalah JSON dengan
urutan field tetap:

```json
{"chain_id":"...","from":"...","to":"...","amount":0,"fee":0,"nonce":0,"timestamp":0,"unlock_time":0,"sig_scheme":"...","pq_pubkey":null,"multisig":null}
```

`pq_pubkey` dan `multisig` selalu ada di payload (null bila tidak dipakai),
sehingga skema, public key PQ, time-lock, dan daftar approver ikut terikat ke
tanda tangan. Mode `ed25519` tidak boleh membawa field PQ; mode hybrid wajib
membawa keduanya. Hash transaksi = SHA-256 dari payload kanonik tersebut.

## Block

```json
{
  "header": {
    "height": 1,
    "prev_hash": "<hex>",
    "tx_root": "<hex>",
    "state_root": "<hex>",
    "timestamp": 1767000000,
    "proposer": "klt1..."
  },
  "hash": "<hex>",
  "signature": "<64-byte hex>",
  "transactions": [ ... ]
}
```

- `hash` = SHA-256 dari JSON `header`.
- `tx_root` = merkle root RFC 6962: leaf = SHA-256(`0x00 || hex(tx_hash)`),
  parent = SHA-256(`0x01 || left || right`), node ganjil **dipromosikan**
  tanpa duplikasi; blok kosong = SHA-256 dari string kosong.
- `state_root` = akar Merkle RFC 6962 atas seluruh akun **setelah** blok
  diterapkan (termasuk subsidy). Genesis memuat root dari alokasi awal.
  Light client memakai field ini untuk memverifikasi saldo tanpa mengunduh
  chain (lihat State Proof).
- `signature` = Ed25519(proposer, bytes(hash)). Genesis (`height = 0`) tidak
  ditandatangani.
- Validasi: jumlah tx ≤ 1000, `tx_root` cocok, `hash` cocok, `height = prev+1`,
  `prev_hash` cocok, timestamp ≥ timestamp blok sebelumnya, dan `state_root`
  harus sama dengan root state hasil eksekusi ulang transaksi + reward.

## State Proof

`GET /proof/:address` mengembalikan inklusi akun terhadap `state_root` blok tip:

```json
{
  "address": "klt1...",
  "balance": 500000000,
  "nonce": 2,
  "height": 42,
  "state_root": "<hex>",
  "proof": {
    "address": "klt1...",
    "balance": 500000000,
    "nonce": 2,
    "leaf_index": 3,
    "siblings": ["<32-byte hex>", null, "<32-byte hex>"]
  }
}
```

- Leaf = SHA-256(`0x00 || bytes(address) || balance_le_u64 || nonce_le_u64`),
  dengan `bytes(address)` adalah string kanonik `klt1...` (bukan public key).
- `siblings[i]` = sibling pada level ke-i; `null` berarti node dipromosikan
  (jumlah node ganjil pada level itu).
- Verifikasi: mulai dari leaf, gabungkan dengan sibling sesuai paritas
  `leaf_index` (`index` genap → kiri, ganjil → kanan), lalu bagi index dengan
  dua setiap level. Hasil akhir harus sama dengan `state_root`.
- Akun yang tidak ada di state tidak punya bukti; RPC mengembalikan 404 dan
  saldonya secara protokol 0.

## P2P

TCP, satu pesan JSON per baris (`\n`), maksimum 2 MB per baris. Setiap koneksi
harus diawali:

```json
{"type":"Hello","payload":{"chain_id":"kilat-local-1","genesis_hash":"<hex>"}}
```

Lalu salah satu pesan:

| type | payload | arah |
| --- | --- | --- |
| `Ping` / `Pong` | `null` | dua arah |
| `NewTx` | Transaction | broadcast |
| `NewBlock` | Block | broadcast |
| `GetBlocks` | `{ "from_height": u64 }` | broadcast |
| `Blocks` | `[Block]` (≤ 50) | balasan di koneksi yang sama |

Node membuka satu koneksi per pesan dan mengirim `Hello` lalu pesan. Peer
dengan `chain_id`/`genesis_hash` berbeda diputus sebelum pesan state diproses.
Koneksi ditutup setelah 5 pesan gagal (malformed, tx/blok ditolak, batch
melebihi batas).

## Keystore

```json
{
  "version": 2,
  "address": "klt1...",
  "salt_b64": "<16 byte>",
  "nonce_b64": "<12 byte>",
  "ciphertext_b64": "<AES-256-GCM>",
  "kdf": { "m_cost": 65536, "t_cost": 3, "p_cost": 4 }
}
```

Kunci = Argon2id(password, salt, kdf). AAD = `address` (versi 2+).

- **Versi 2**: plaintext = 32-byte Ed25519 secret.
- **Versi 3** (hybrid PQ): plaintext = JSON
  `{"ed25519_secret_hex":"...","dilithium_public_key_hex":"...","dilithium_secret_hex":"..."}`.
  Kedua kunci disegel bersama, sehingga file tidak pernah membocorkan salah
  satunya. Public key Dilithium diperlukan karena `PqKeypair::from_bytes`
  membutuhkan pasangan pk/sk.
- **Kompatibilitas**: file v1 (tanpa `version`/`kdf`) tetap dibuka dengan
  parameter default dan tanpa AAD. File v2 lama yang memakai AAD `klt0<hex>`
  tetap dibuka: loader mencoba AAD kanonik lebih dulu, lalu string address
  mentah yang tersimpan.

## Storage (redb)

| Table | Key → Value |
| --- | --- |
| `blocks` | height (`u64`) → JSON Block |
| `tx_index` | tx hash (`&str`) → height (`u64`) |
| `accounts` | address (`&str`) → JSON Account `{ balance, nonce }` |
| `meta` | `tip_height`, `schema_version`, `chain_id`, `genesis_hash` |

Setiap blok baru menulis blok, entri `tx_index`, **hanya akun yang berubah**
(`State::dirty`), dan `tip_height` dalam satu transaksi redb.
