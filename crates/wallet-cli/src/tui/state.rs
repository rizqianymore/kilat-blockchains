use std::time::{Instant, SystemTime, UNIX_EPOCH};

use chain_core::{parse_amount, Address, Block as ChainBlock, Keypair, Transaction, COIN_TICKER};
use qrcode::render::unicode;
use qrcode::QrCode;

use crate::client::{AddressTxEntry, BalanceResponse, RpcClient, StatusResponse, SupplyResponse};

pub const AUTO_REFRESH_SECS: u64 = 1;

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Tab {
    History,
    Send,
    Blocks,
    Mining,
}

impl Tab {
    pub fn next(self) -> Self {
        match self {
            Tab::History => Tab::Send,
            Tab::Send => Tab::Blocks,
            Tab::Blocks => Tab::Mining,
            Tab::Mining => Tab::History,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Tab::History => 0,
            Tab::Send => 1,
            Tab::Blocks => 2,
            Tab::Mining => 3,
        }
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum SendField {
    To,
    Amount,
    Fee,
}

pub struct TuiState {
    pub address: String,
    pub keypair: Option<Keypair>,
    pub balance: Option<BalanceResponse>,
    pub status: Option<StatusResponse>,
    pub supply: Option<SupplyResponse>,
    pub history: Vec<AddressTxEntry>,
    pub blocks: Vec<ChainBlock>,
    pub qr_text: String,
    pub tab: Tab,
    pub active_field: SendField,
    pub to_input: String,
    pub amount_input: String,
    pub fee_input: String,
    pub message: String,
    pub last_refresh: Instant,
}

impl TuiState {
    pub fn new(address: String, keypair: Option<Keypair>) -> Self {
        let qr_text = QrCode::new(address.as_bytes())
            .map(|code| {
                code.render::<unicode::Dense1x2>()
                    .dark_color(unicode::Dense1x2::Light)
                    .light_color(unicode::Dense1x2::Dark)
                    .build()
            })
            .unwrap_or_else(|_| "QR unavailable".to_string());

        Self {
            address,
            keypair,
            balance: None,
            status: None,
            supply: None,
            history: Vec::new(),
            blocks: Vec::new(),
            qr_text,
            tab: Tab::History,
            active_field: SendField::To,
            to_input: String::new(),
            amount_input: String::new(),
            fee_input: "0.0001".to_string(),
            message: "[r] refresh | [Tab] switch | [q] quit".to_string(),
            last_refresh: Instant::now(),
        }
    }

    pub async fn refresh(&mut self, client: &RpcClient) {
        self.balance = client.balance(&self.address).await.ok();
        self.status = client.status().await.ok();
        self.supply = client.supply().await.ok();
        self.history = client.address_txs(&self.address).await.unwrap_or_default();
        self.blocks = client.blocks().await.unwrap_or_default();
        self.last_refresh = Instant::now();
        self.message = if self.status.is_some() {
            "Realtime (1s)".to_string()
        } else {
            "Node offline — check --rpc URL".to_string()
        };
    }

    pub async fn submit_send(&mut self, client: &RpcClient) {
        let Some(ref kp) = self.keypair else {
            self.message = "Read-only: pass --keystore and --password to send".to_string();
            return;
        };

        let chain_id = match self.status.as_ref() {
            Some(s) => s.chain_id.clone(),
            None => {
                self.message = "Node status unavailable".to_string();
                return;
            }
        };
        let to_addr = match Address::from_hex(self.to_input.trim()) {
            Ok(a) => a,
            Err(e) => {
                self.message = format!("Invalid recipient: {e}");
                return;
            }
        };
        let amount_raw = match parse_amount(&self.amount_input) {
            Ok(v) if v > 0 => v,
            Ok(_) => {
                self.message = "Amount must be > 0".to_string();
                return;
            }
            Err(e) => {
                self.message = format!("Invalid amount: {e}");
                return;
            }
        };
        let fee_raw = match parse_amount(&self.fee_input) {
            Ok(v) => v,
            Err(e) => {
                self.message = format!("Invalid fee: {e}");
                return;
            }
        };

        let mut attempt = 0u8;
        loop {
            let nonce = self.balance.as_ref().map(|b| b.nonce).unwrap_or(0);
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let tx = match Transaction::new_signed(
                kp,
                chain_id.clone(),
                to_addr.clone(),
                amount_raw,
                fee_raw,
                nonce,
                ts,
            ) {
                Ok(t) => t,
                Err(e) => {
                    self.message = format!("Sign error: {e}");
                    return;
                }
            };
            match client.submit_tx(&tx).await {
                Ok(res) => {
                    self.message = format!(
                        "Sent! tx={} ({COIN_TICKER})",
                        &res.tx_hash[..16.min(res.tx_hash.len())]
                    );
                    self.to_input.clear();
                    self.amount_input.clear();
                    self.refresh(client).await;
                    return;
                }
                Err(e) if attempt == 0 && e.to_string().contains("nonce") => {
                    // Another wallet spent from this key: refresh the nonce and retry.
                    attempt += 1;
                    if let Ok(bal) = client.balance(&self.address).await {
                        self.balance = Some(bal);
                    }
                }
                Err(e) => {
                    self.message = format!("Submit failed: {e}");
                    return;
                }
            }
        }
    }
}
