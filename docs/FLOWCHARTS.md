# Logic Flowcharts — Kilat Blockchain

Technical flowcharts documenting the core execution, security, and networking paths of **Kilat Blockchain** (suitable for research, audits, and onboarding).

---

## 1. Transaction Lifecycle

```mermaid
flowchart TD
    A["User (wallet-cli shell/send)"] --> B["Unlock Keystore (Argon2id + AES-256-GCM + AAD)"]
    B --> C["Fetch chain_id & nonce (GET /status, /balance)"]
    C --> D["Canonical JSON Serialization + Sign (Ed25519 / Hybrid PQ)"]
    D --> E["POST /tx (Body <= 256 KiB, Rate Limit)"]
    E --> F{"Valid chain_id, sig, amount > 0?"}
    F -- "No" --> G["400 Bad Request"]
    F -- "Yes" --> H["Insert into Bounded Mempool (max 5,000)"]
    H --> I["Broadcast NewTx via P2P"]
    I --> J["Included in Next Block -> redb tx_index & accounts"]
```

---

## 2. Block Production & RFC 6962 Merkle Verification

```mermaid
flowchart TD
    A["PoA Producer (tick) or POST /mine"] --> B{"Expected proposer == validator_address?"}
    B -- "No" --> C["Reject (UnauthorizedProposer)"]
    B -- "Yes" --> D["Drain Mempool (fee desc, nonce asc)"]
    D --> E["Apply Txs Atomically (requeue future nonces)"]
    E --> F["Apply Block Reward (50 KLT, halving / 210k, cap 21M)"]
    F --> G["Compute tx_root (RFC 6962: 0x00 leaf / 0x01 node, no dup)"]
    G --> H["Sign Block Header Hash (Ed25519)"]
    H --> I["Atomic Commit to redb v3 (blocks, tx_index, accounts)"]
    I --> J["Broadcast NewBlock to Peers"]
```

---

## 3. P2P Security, Handshake & Sync

```mermaid
flowchart TD
    A["Incoming TCP Connection"] --> B{"Global Semaphore < 128?"}
    B -- "No" --> C["Drop Connection (warn log)"]
    B -- "Yes" --> D{"Per-IP Limit < 8? (Heilman 2015)"}
    D -- "No" --> C
    D -- "Yes" --> E["Read Line Capped (<= 2 MiB, 30s timeout)"]
    E --> F{"First Msg == Hello(chain_id, genesis_hash)?"}
    F -- "No" --> G["Close Connection"]
    F -- "Yes" --> H{"Message Type"}
    H -- "Ping" --> I["Reply Pong"]
    H -- "NewTx" --> J["Validate & Add to Mempool"]
    H -- "NewBlock (height == tip + 1)" --> K["Verify Integrity + Sig + Apply"]
    H -- "NewBlock (height > tip + 1)" --> L["Request GetBlocks { from_height: tip + 1 }"]
    H -- "GetBlocks" --> M["Send Blocks Batch (max 50)"]
```

---

## 4. Hybrid Post-Quantum Transaction Verification (`Ed25519 + Dilithium3`)

```mermaid
flowchart LR
    T["Transaction"] --> S1["Verify Ed25519 Signature"]
    S1 -- "Invalid" --> R["Reject (InvalidSignature)"]
    S1 -- "Valid" --> S2{"sig_scheme == hybrid-ed25519-dilithium3?"}
    S2 -- "No (Legacy)" --> OK["Accepted"]
    S2 -- "Yes" --> S3["Verify Dilithium3 Detached Signature"]
    S3 -- "Invalid" --> R
    S3 -- "Valid" --> OK
```

---

## 5. Keystore Encryption & Memory Hygiene

```mermaid
flowchart LR
    P["rpassword (hidden prompt)"] --> Z1["Zeroizing<String>"]
    Z1 --> KDF["Argon2id (RFC 9106: 64 MiB, t=3, p=4, 16B salt)"]
    KDF --> Z2["Zeroizing<[u8; 32]> key"]
    Z2 --> AEAD["AES-256-GCM (12B nonce, AAD = klt1 address)"]
    AEAD --> F["wallet.keystore.json (Unix mode 0600)"]
    Z2 -. "On Drop" .-> W["Volatile Memory Wiped"]
```
