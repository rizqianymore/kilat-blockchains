use std::io::{self, BufRead, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use chain_core::{format_amount, parse_amount, Address, Keypair, Transaction, COIN_TICKER};

use crate::client::RpcClient;
use crate::print_qr;

/// Monero-style plain interactive CLI wallet prompt (no full-screen TUI).
pub async fn run_shell(
    client: &RpcClient,
    address: String,
    keypair: Option<Keypair>,
) -> Result<(), Box<dyn std::error::Error>> {
    let short_addr = &address[..address.len().min(10)];
    println!("Kilat wallet CLI (plain mode). Type 'help' for commands, 'exit' to quit.");
    println!("Address: {address}");
    if keypair.is_none() {
        println!("Mode   : read-only (pass --keystore and --password to transfer)");
    }
    print_balance(client, &address).await;

    let stdin = io::stdin();
    let mut stdout = io::stdout();

    loop {
        print!("\n[wallet {short_addr}]: ");
        stdout.flush()?;

        let mut line = String::new();
        if stdin.lock().read_line(&mut line)? == 0 {
            println!();
            break;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        let Some(&cmd) = parts.first() else {
            continue;
        };

        match cmd {
            "help" | "?" => {
                println!("Commands:");
                println!(
                    "  address                       Show wallet address (klt0 & klt1 Bech32m)"
                );
                println!("  balance                       Show balance and nonce");
                println!(
                    "  transfer <to> <amount> [fee]  Send KLT with confirmation (alias: send)"
                );
                println!("  tx <hash>                     Look up transaction status");
                println!("  history                       Show recent transactions");
                println!("  blocks                        Show latest blocks");
                println!("  supply                        Show circulating supply & reward");
                println!("  status                        Show node height & mempool");
                println!("  mine                          Mine pending txs into a new block");
                println!("  qr                            Print QR code for wallet address");
                println!("  exit                          Quit (alias: quit)");
            }
            "address" => {
                println!("klt0 : {address}");
                if let Ok(addr) = Address::from_hex(&address) {
                    if let Ok(bytes) = addr.to_bytes() {
                        if let Ok(klt1) = chain_core::bech32m::encode_klt1(&bytes) {
                            println!("klt1 : {klt1}  (Bech32m checksummed)");
                        }
                    }
                }
            }
            "balance" | "refresh" => print_balance(client, &address).await,
            "status" => match client.status().await {
                Ok(s) => println!(
                    "Node: {} | Chain: {} | Height: {} | Mempool: {}",
                    s.node_id, s.chain_id, s.tip_height, s.mempool_size
                ),
                Err(e) => println!("Error: {e}"),
            },
            "supply" => match client.supply().await {
                Ok(s) => println!(
                    "Circulating: {} / {} {COIN_TICKER} | Reward: {} {COIN_TICKER} | Height: {}",
                    s.circulating_formatted,
                    format_amount(s.max_supply),
                    format_amount(s.next_block_reward),
                    s.tip_height
                ),
                Err(e) => println!("Error: {e}"),
            },
            "blocks" => match client.blocks().await {
                Ok(blocks) => {
                    for b in blocks.iter().rev().take(10) {
                        println!(
                            "  #{}  {}  txs={}  proposer={}",
                            b.header.height,
                            &b.hash[..16.min(b.hash.len())],
                            b.transactions.len(),
                            b.header.proposer
                        );
                    }
                }
                Err(e) => println!("Error: {e}"),
            },
            "history" | "show_transfers" => match client.address_txs(&address).await {
                Ok(entries) if entries.is_empty() => println!("No transactions found."),
                Ok(entries) => {
                    for e in entries {
                        let dir = if e.transaction.from.as_str() == address {
                            "out"
                        } else {
                            "in "
                        };
                        println!(
                            "  #{}  {dir}  {}  {} {COIN_TICKER}  to={}",
                            e.block_height,
                            &e.tx_hash[..12.min(e.tx_hash.len())],
                            format_amount(e.transaction.amount),
                            e.transaction.to
                        );
                    }
                }
                Err(e) => println!("Error: {e}"),
            },
            "tx" => {
                let Some(&hash) = parts.get(1) else {
                    println!("Usage: tx <hash>");
                    continue;
                };
                match client.tx_lookup(hash).await {
                    Ok(info) => {
                        let blk = info
                            .block_height
                            .map(|h| format!("#{h}"))
                            .unwrap_or_else(|| "pending".into());
                        println!(
                            "Hash: {} | Status: {} ({blk}) | {} -> {} | {} {COIN_TICKER} (fee {})",
                            info.tx_hash,
                            info.status,
                            info.transaction.from,
                            info.transaction.to,
                            format_amount(info.transaction.amount),
                            format_amount(info.transaction.fee)
                        );
                    }
                    Err(e) => println!("Error: {e}"),
                }
            }
            "transfer" | "send" => {
                let Some(ref kp) = keypair else {
                    println!("Read-only mode: restart with --keystore and --password to transfer.");
                    continue;
                };
                if parts.len() < 3 {
                    println!("Usage: transfer <to> <amount> [fee]");
                    continue;
                }
                let to_addr = match Address::from_hex(parts[1]) {
                    Ok(a) => a,
                    Err(e) => {
                        println!("Invalid address: {e}");
                        continue;
                    }
                };
                let amount_raw = match parse_amount(parts[2]) {
                    Ok(v) => v,
                    Err(e) => {
                        println!("Invalid amount: {e}");
                        continue;
                    }
                };
                let fee_str = parts.get(3).copied().unwrap_or("0.0001");
                let fee_raw = match parse_amount(fee_str) {
                    Ok(v) => v,
                    Err(e) => {
                        println!("Invalid fee: {e}");
                        continue;
                    }
                };
                print!(
                    "Confirm send {} {COIN_TICKER} to {} (fee {} {COIN_TICKER})? [y/N]: ",
                    format_amount(amount_raw),
                    to_addr,
                    format_amount(fee_raw)
                );
                stdout.flush()?;
                let mut confirm = String::new();
                if stdin.lock().read_line(&mut confirm)? == 0 {
                    println!("Cancelled.");
                    continue;
                }
                if !matches!(confirm.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
                    println!("Cancelled.");
                    continue;
                }

                let status = match client.status().await {
                    Ok(s) => s,
                    Err(e) => {
                        println!("Error reading node status: {e}");
                        continue;
                    }
                };
                let acct = match client.balance(&address).await {
                    Ok(b) => b,
                    Err(e) => {
                        println!("Error reading balance: {e}");
                        continue;
                    }
                };
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let tx = match Transaction::new_signed(
                    kp,
                    status.chain_id,
                    to_addr,
                    amount_raw,
                    fee_raw,
                    acct.nonce,
                    ts,
                ) {
                    Ok(t) => t,
                    Err(e) => {
                        println!("Sign error: {e}");
                        continue;
                    }
                };
                match client.submit_tx(&tx).await {
                    Ok(res) => println!("Submitted tx: {} ({})", res.tx_hash, res.status),
                    Err(e) => println!("Submit failed: {e}"),
                }
            }
            "mine" => match client.mine().await {
                Ok(res) => println!(
                    "Mined block #{} ({}) | txs={} | proposer={} | reward={} {COIN_TICKER}",
                    res.height,
                    &res.hash[..16.min(res.hash.len())],
                    res.tx_count,
                    res.proposer,
                    format_amount(res.reward)
                ),
                Err(e) => println!("Mine failed: {e}"),
            },
            "qr" => print_qr(&address),
            "exit" | "quit" => break,
            other => println!("Unknown command '{other}'. Type 'help' for commands."),
        }
    }

    Ok(())
}

async fn print_balance(client: &RpcClient, address: &str) {
    match client.balance(address).await {
        Ok(b) => println!(
            "Balance: {} {COIN_TICKER} (nonce: {})",
            format_amount(b.balance),
            b.nonce
        ),
        Err(e) => println!("Balance unavailable: {e}"),
    }
}
