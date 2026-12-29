# Kilat Wire Formats

Semua angka waktu adalah Unix epoch dalam detik. Semua hash adalah hex
lowercase SHA-256 (64 karakter). Semua address adalah `klt0` + 32 byte hex
lowercase (66 karakter).

## Address

`klt0` + hex(Ed25519 public key). Validasi dilakukan saat deserialisasi: prefix
opsional diterima, casing dinormalisasi, panjang harus tepat 32 byte.

## Transaction

```json
{
  "chain_id": "kilat-local-1",
  "from": "klt0...",
  "to": "klt0...",
  "amount": 150000000,
  "fee": 1,
  "nonce": 0,
  "timestamp": 1767000000,
  "signature": "<64-byte hex>",
  "sig_scheme": "ed25519 | hybrid-ed25519-dilithium3",
  "pq_pubkey": "<hex | absent>",
  "pq_signature": "<hex | absent>"
}
```

Payload yang ditandatangani dan di-hash (`canonical_bytes`) adalah JSON dengan
urutan field tetap:

```json
{"chain_id":"...","from":"...","to":"...","amount":0,"fee":0,"nonce":0,"timestamp":0,"sig_scheme":"...","pq_pubkey":null}
```

`pq_pubkey` selalu ada di payload (null untuk ed25519), sehingga skema dan
public key PQ ikut terikat ke tanda tangan. Mode `ed25519` tidak boleh membawa
field PQ; mode hybrid wajib membawa keduanya. Hash transaksi = SHA-256 dari
payload kanonik tersebut.

## Block

```json
{
  "header": {
    "height": 1,
    "prev_hash": "<hex>",
    "tx_root": "<hex>",
    "timestamp": 1767000000,
    "proposer": "klt0..."
  },
  "hash": "<hex>",
  "signature": "<64-byte hex>",
  "transactions": [ ... ]
}
```

- `hash` = SHA-256 dari JSON `header`.
- `tx_root` = Merkle root biner: leaf = hash tx, parent = SHA-256 dari
  konkatenasi hex kedua anak, leaf ganjil diduplikasi tiap level; blok kosong =
  SHA-256 dari string kosong.
- `signature` = Ed25519(proposer, bytes(hash)). Genesis (`height = 0`) tidak
  ditandatangani.
- Validasi: jumlah tx ≤ 1000, `tx_root` cocok, `hash` cocok, `height = prev+1`,
  `prev_hash` cocok, timestamp ≥ timestamp blok sebelumnya.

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
  "address": "klt0...",
  "salt_b64": "<16 byte>",
  "nonce_b64": "<12 byte>",
  "ciphertext_b64": "<AES-256-GCM>",
  "kdf": { "m_cost": 19456, "t_cost": 2, "p_cost": 1 }
}
```

Kunci = Argon2id(password, salt, kdf). Plaintext = 32-byte Ed25519 secret.
AAD = `address` (versi 2+). Versi 1 (tanpa `version`/`kdf`) tetap bisa dibuka
memakai parameter default dan tanpa AAD.

## Storage (redb)

| Table | Key → Value |
| --- | --- |
| `blocks` | height (`u64`) → JSON Block |
| `tx_index` | tx hash (`&str`) → height (`u64`) |
| `accounts` | address (`&str`) → JSON Account `{ balance, nonce }` |
| `meta` | `tip_height`, `schema_version`, `chain_id`, `genesis_hash` |

Setiap blok baru menulis blok, entri `tx_index`, **hanya akun yang berubah**
(`State::dirty`), dan `tip_height` dalam satu transaksi redb.
