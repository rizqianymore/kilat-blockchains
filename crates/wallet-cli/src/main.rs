mod client;
mod keystore;
mod shell;
mod tui;

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use chain_core::{format_amount, parse_amount, Address, Keypair, Transaction, COIN_TICKER};
use clap::{Parser, Subcommand};
use qrcode::render::unicode;
use qrcode::QrCode;
use zeroize::Zeroizing;

use crate::client::RpcClient;
use crate::keystore::{load_keystore, save_keystore};

fn resolve_password(
    provided: Option<String>,
) -> Result<Zeroizing<String>, Box<dyn std::error::Error>> {
    match provided {
        Some(pw) => Ok(Zeroizing::new(pw)),
        None => {
            let pw = rpassword::prompt_password("Password: ")?;
            Ok(Zeroizing::new(pw))
        }
    }
}

#[derive(Parser, Debug)]
#[command(name = "wallet-cli", about = "Kilat blockchain wallet CLI")]
struct Cli {
    #[arg(long, default_value = "http://127.0.0.1:8001")]
    rpc: String,

    /// API key for nodes that require one (used by `mine`)
    #[arg(long, env = "KILAT_API_KEY")]
    api_key: Option<String>,

    #[command(subcommand)]
    command: Option<Commands>,
}

const DEFAULT_KEYSTORE: &str = "wallet.keystore.json";

fn resolve_wallet(
    address: Option<String>,
    keystore: Option<String>,
    password: Option<String>,
) -> Result<(String, Option<Keypair>), Box<dyn std::error::Error>> {
    if let Some(addr) = address {
        return Ok((Address::from_hex(&addr)?.to_string(), None));
    }
    let ks_path = keystore.unwrap_or_else(|| DEFAULT_KEYSTORE.to_string());
    if Path::new(&ks_path).exists() {
        let pw = resolve_password(password)?;
        let kp = load_keystore(&ks_path, pw.as_str())?;
        Ok((kp.address().to_string(), Some(kp)))
    } else {
        println!("No keystore found at '{ks_path}'. Creating a new wallet...");
        let pw = resolve_password(password)?;
        let kp = Keypair::generate();
        let ks = save_keystore(&ks_path, &kp, pw.as_str())?;
        println!("Created {ks_path} ({})", ks.address);
        Ok((ks.address, Some(kp)))
    }
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Create a new encrypted keystore
    Keygen {
        #[arg(long, default_value = "wallet.keystore.json")]
        out: String,
        /// Optional password (omit to prompt securely without shell history leak)
        #[arg(long)]
        password: Option<String>,
        /// Overwrite an existing keystore file
        #[arg(long)]
        force: bool,
    },
    /// Print the klt0 address derived from a 32-byte hex secret (genesis tooling)
    Addr {
        #[arg(long)]
        secret_hex: String,
    },
    /// Query balance and nonce for an address
    Balance { address: String },
    /// Sign and send a transaction (amount & fee in KLT, e.g. 1.5)
    Send {
        #[arg(long, default_value = "wallet.keystore.json")]
        keystore: String,
        /// Optional password (omit to prompt securely without shell history leak)
        #[arg(long)]
        password: Option<String>,
        #[arg(long)]
        to: String,
        #[arg(long)]
        amount: String,
        #[arg(long, default_value = "0.00000001")]
        fee: String,
    },
    /// Look up transaction status by hash
    Tx { hash: String },
    /// Show QR code in terminal for any KLT address (e.g. for receiving funds)
    Qr { address: String },
    /// Show recent transaction history for an address
    History { address: String },
    /// Show circulating supply, max supply, and next block reward
    Supply,
    /// Mine the next block using real SHA-256 Proof-of-Work and submit it to the node
    Mine {
        #[arg(long, default_value_t = chain_core::pow::DEFAULT_POW_DIFFICULTY)]
        difficulty: usize,
    },
    /// Plain Monero-style interactive wallet prompt
    Shell {
        #[arg(long)]
        address: Option<String>,
        #[arg(long)]
        keystore: Option<String>,
        #[arg(long)]
        password: Option<String>,
    },
    /// Launch interactive terminal wallet UI (ratatui)
    Tui {
        #[arg(long)]
        address: Option<String>,
        #[arg(long)]
        keystore: Option<String>,
        #[arg(long)]
        password: Option<String>,
    },
    /// Show node status and recent blocks
    Chain,
}

fn print_qr(data: &str) {
    if let Ok(code) = QrCode::new(data.as_bytes()) {
        let image = code
            .render::<unicode::Dense1x2>()
            .dark_color(unicode::Dense1x2::Light)
            .light_color(unicode::Dense1x2::Dark)
            .build();
        println!("{image}");
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn is_nonce_error(err: &(dyn std::error::Error + 'static)) -> bool {
    err.to_string().contains("nonce")
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let client = RpcClient::new(&cli.rpc, cli.api_key.clone());

    let command = cli.command.unwrap_or(Commands::Shell {
        address: None,
        keystore: None,
        password: None,
    });

    match command {
        Commands::Keygen {
            out,
            password,
            force,
        } => {
            if Path::new(&out).exists() && !force {
                return Err(format!(
                    "{out} already exists; refusing to overwrite a keystore (use --force)"
                )
                .into());
            }
            let password = resolve_password(password)?;
            let kp = Keypair::generate();
            let ks = save_keystore(&out, &kp, password.as_str())?;
            println!("Address : {}", ks.address);
            println!("Keystore: {out}");
        }
        Commands::Addr { secret_hex } => {
            let bytes = hex::decode(secret_hex.trim())?;
            let arr: [u8; 32] = bytes
                .try_into()
                .map_err(|_| "secret must be 32 bytes (64 hex chars)")?;
            let kp = Keypair::from_secret_bytes(&arr);
            println!("{}", kp.address());
        }
        Commands::Balance { address } => {
            let bal = client.balance(&address).await?;
            println!("Address: {}", bal.address);
            println!(
                "Balance: {} {COIN_TICKER} ({} base units)",
                format_amount(bal.balance),
                bal.balance
            );
            println!("Nonce  : {}", bal.nonce);
        }
        Commands::Send {
            keystore,
            password,
            to,
            amount,
            fee,
        } => {
            let password = resolve_password(password)?;
            let kp = load_keystore(&keystore, password.as_str())?;
            let status = client.status().await?;
            let to_addr = Address::from_hex(&to)?;
            let amount_raw = parse_amount(&amount)?;
            let fee_raw = parse_amount(&fee)?;
            if amount_raw == 0 {
                return Err("amount must be greater than zero".into());
            }

            // Retry once on a nonce race (another wallet spent from this key).
            let mut attempt = 0u8;
            let res = loop {
                let acct = client.balance(kp.address().as_str()).await?;
                let tx = Transaction::new_signed(
                    &kp,
                    status.chain_id.clone(),
                    to_addr.clone(),
                    amount_raw,
                    fee_raw,
                    acct.nonce,
                    now_secs(),
                )?;
                match client.submit_tx(&tx).await {
                    Ok(res) => break res,
                    Err(e) if attempt == 0 && is_nonce_error(e.as_ref()) => {
                        attempt += 1;
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            };
            println!("Submitted tx: {}", res.tx_hash);
            println!("Status      : {}", res.status);
        }
        Commands::Tx { hash } => {
            let info = client.tx_lookup(&hash).await?;
            println!("Hash  : {}", info.tx_hash);
            println!("Status: {}", info.status);
            if let Some(h) = info.block_height {
                println!("Block : #{h}");
            }
            println!(
                "From  : {} -> To: {} | Amount: {} {COIN_TICKER} | Fee: {} {COIN_TICKER}",
                info.transaction.from,
                info.transaction.to,
                format_amount(info.transaction.amount),
                format_amount(info.transaction.fee)
            );
        }
        Commands::Qr { address } => {
            let normalized = Address::from_hex(&address)?;
            println!("Address: {normalized}");
            print_qr(normalized.as_str());
        }
        Commands::History { address } => {
            let normalized = Address::from_hex(&address)?;
            let entries = client.address_txs(normalized.as_str()).await?;
            if entries.is_empty() {
                println!("No transactions found for {normalized}");
            } else {
                for e in entries {
                    println!(
                        "  #{} {} | {} -> {} | {} {COIN_TICKER}",
                        e.block_height,
                        &e.tx_hash[..12.min(e.tx_hash.len())],
                        e.transaction.from,
                        e.transaction.to,
                        format_amount(e.transaction.amount)
                    );
                }
            }
        }
        Commands::Supply => {
            let s = client.supply().await?;
            println!(
                "Circulating : {} {COIN_TICKER} ({} base units)",
                s.circulating_formatted, s.circulating_supply
            );
            println!(
                "Max Supply  : {} {COIN_TICKER}",
                format_amount(s.max_supply)
            );
            println!(
                "Next Reward : {} {COIN_TICKER}",
                format_amount(s.next_block_reward)
            );
            println!("Tip Height  : {}", s.tip_height);
        }
        Commands::Mine { difficulty } => {
            let status = client.status().await?;
            let tip_hash = client
                .blocks()
                .await?
                .last()
                .map(|b| b.hash.clone())
                .unwrap_or_else(|| status.genesis_hash.clone());
            println!(
                "Mining on height #{} (difficulty={difficulty})...",
                status.tip_height + 1
            );
            let sol = chain_core::pow::mine_pow(&tip_hash, difficulty);
            println!(
                "Found nonce={} hash={} in {}ms ({:.0} H/s, {} attempts)",
                sol.nonce,
                &sol.hash[..16.min(sol.hash.len())],
                sol.elapsed_ms,
                sol.hashrate_hps(),
                sol.attempts
            );
            let res = client.mine().await?;
            println!("Produced block #{} ({})", res.height, res.hash);
            println!(
                "Txs: {} | Proposer: {} | Reward: {} {COIN_TICKER}",
                res.tx_count,
                res.proposer,
                format_amount(res.reward)
            );
        }
        Commands::Shell {
            address,
            keystore,
            password,
        } => {
            let (addr, kp) = resolve_wallet(address, keystore, password)?;
            shell::run_shell(&client, addr, kp).await?;
        }
        Commands::Tui {
            address,
            keystore,
            password,
        } => {
            let (addr, kp) = resolve_wallet(address, keystore, password)?;
            tui::run_tui(&client, addr, kp).await?;
        }
        Commands::Chain => {
            let status = client.status().await?;
            println!(
                "Node: {} | Chain: {} | Height: {} | Mempool: {} | Validator: {}",
                status.node_id,
                status.chain_id,
                status.tip_height,
                status.mempool_size,
                status.validator_address
            );
            println!(
                "Genesis: {} | Next proposer: {} | RPC auth: {}",
                status.genesis_hash,
                status.next_proposer,
                if status.rpc_requires_api_key {
                    "required"
                } else {
                    "open"
                }
            );
            let blocks = client.blocks().await?;
            for b in blocks {
                println!(
                    "  #{} hash={} txs={} proposer={}",
                    b.header.height,
                    &b.hash[..12.min(b.hash.len())],
                    b.transactions.len(),
                    &b.header.proposer.as_str()[..12.min(b.header.proposer.as_str().len())]
                );
            }
        }
    }

    Ok(())
}
