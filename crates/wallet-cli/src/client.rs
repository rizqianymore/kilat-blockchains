use chain_core::{Block, StateProof, Transaction};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct BalanceResponse {
    pub address: String,
    pub balance: u64,
    pub nonce: u64,
}

#[derive(Debug, Deserialize)]
pub struct StatusResponse {
    pub node_id: String,
    pub chain_id: String,
    #[serde(default)]
    pub genesis_hash: String,
    pub tip_height: u64,
    pub mempool_size: usize,
    pub validator_address: String,
    #[serde(default)]
    pub next_proposer: String,
    #[serde(default)]
    pub state_root: String,
    #[serde(default)]
    pub rpc_requires_api_key: bool,
}

#[derive(Debug, Deserialize)]
pub struct ProofResponse {
    pub address: String,
    pub balance: u64,
    pub nonce: u64,
    pub height: u64,
    pub state_root: String,
    pub proof: StateProof,
}

#[derive(Debug, Deserialize)]
pub struct TxSubmitResponse {
    pub tx_hash: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct TxLookupResponse {
    pub tx_hash: String,
    pub status: String,
    pub block_height: Option<u64>,
    pub transaction: Transaction,
}

#[derive(Debug, Deserialize)]
pub struct SupplyResponse {
    pub circulating_supply: u64,
    pub circulating_formatted: String,
    pub max_supply: u64,
    pub next_block_reward: u64,
    pub tip_height: u64,
}

#[derive(Debug, Deserialize)]
pub struct AddressTxEntry {
    pub tx_hash: String,
    pub block_height: u64,
    pub transaction: Transaction,
}

#[derive(Debug, Deserialize)]
pub struct MineResponse {
    pub height: u64,
    pub hash: String,
    pub tx_count: usize,
    pub proposer: String,
    pub reward: u64,
}

pub struct RpcClient {
    base_url: String,
    http: reqwest::Client,
    api_key: Option<String>,
}

impl RpcClient {
    pub fn new(base_url: impl Into<String>, api_key: Option<String>) -> Self {
        Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            http: reqwest::Client::new(),
            api_key,
        }
    }

    fn authorized(&self, builder: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match self.api_key.as_deref() {
            Some(key) => builder.header("x-api-key", key),
            None => builder,
        }
    }

    pub async fn status(&self) -> Result<StatusResponse, Box<dyn std::error::Error>> {
        let url = format!("{}/status", self.base_url);
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.json().await?)
    }

    pub async fn balance(
        &self,
        address: &str,
    ) -> Result<BalanceResponse, Box<dyn std::error::Error>> {
        let url = format!("{}/balance/{address}", self.base_url);
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.json().await?)
    }

    /// Fetches an account's Merkle inclusion proof and the state root of the
    /// block it belongs to.
    pub async fn proof(&self, address: &str) -> Result<ProofResponse, Box<dyn std::error::Error>> {
        let url = format!("{}/proof/{address}", self.base_url);
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.json().await?)
    }

    pub async fn submit_tx(
        &self,
        tx: &Transaction,
    ) -> Result<TxSubmitResponse, Box<dyn std::error::Error>> {
        let url = format!("{}/tx", self.base_url);
        let resp = self.http.post(url).json(tx).send().await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("RPC error {status}: {body}").into());
        }
        Ok(resp.json().await?)
    }

    pub async fn tx_lookup(
        &self,
        hash: &str,
    ) -> Result<TxLookupResponse, Box<dyn std::error::Error>> {
        let url = format!("{}/tx/{hash}", self.base_url);
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.json().await?)
    }

    pub async fn supply(&self) -> Result<SupplyResponse, Box<dyn std::error::Error>> {
        let url = format!("{}/supply", self.base_url);
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.json().await?)
    }

    pub async fn address_txs(
        &self,
        address: &str,
    ) -> Result<Vec<AddressTxEntry>, Box<dyn std::error::Error>> {
        let url = format!("{}/address/{address}/txs", self.base_url);
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.json().await?)
    }

    /// Asks this node to produce the next block. The node must be the
    /// scheduled proposer and must hold its validator key.
    pub async fn mine(&self) -> Result<MineResponse, Box<dyn std::error::Error>> {
        let url = format!("{}/mine", self.base_url);
        let resp = self
            .authorized(self.http.post(url))
            .json(&serde_json::json!({}))
            .send()
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("RPC error {status}: {text}").into());
        }
        Ok(resp.json().await?)
    }

    pub async fn blocks(&self) -> Result<Vec<Block>, Box<dyn std::error::Error>> {
        let url = format!("{}/blocks", self.base_url);
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.json().await?)
    }
}
