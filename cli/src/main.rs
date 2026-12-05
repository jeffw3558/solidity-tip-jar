//! `tipjar`: a terminal companion for the TipJar smart contract.

mod contract;
mod leaderboard;
mod wallet;

use alloy::primitives::{Address, U256, utils::parse_ether};
use alloy::providers::{Provider, ProviderBuilder};
use alloy::transports::http::reqwest::Url;
use clap::{Parser, Subcommand};
use eyre::{Result, WrapErr, bail};
use std::path::PathBuf;

use contract::{ITipJar, Network, address_link, chain_name, tx_link};
use leaderboard::eth;

#[derive(Parser)]
#[command(
    name = "tipjar",
    version,
    about = "Terminal companion for the TipJar contract: stats, leaderboard, tipping and withdrawals."
)]
struct Cli {
    /// Which deployment to use.
    #[arg(long, value_enum, default_value_t = Network::Sepolia, global = true, env = "TIPJAR_NETWORK")]
    network: Network,

    /// RPC URL (overrides the network's default).
    #[arg(long, global = true, env = "TIPJAR_RPC_URL")]
    rpc_url: Option<String>,

    /// TipJar contract address (overrides the network's default).
    #[arg(long, global = true, env = "TIPJAR_CONTRACT")]
    contract: Option<Address>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show the jar's owner, balance, lifetime total and number of tippers.
    Info,
    /// Rank every tipper by how much they've tipped.
    Leaderboard {
        /// Only show the top N tippers.
        #[arg(long)]
        top: Option<usize>,
        /// Print JSON instead of a table.
        #[arg(long)]
        json: bool,
        /// Write the JSON to this file (implies --json).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Show how much one address has tipped.
    Tipper { address: Address },
    /// Send a tip by calling tip() on the contract.
    Tip {
        /// Amount in ETH, e.g. 0.001
        #[arg(long)]
        amount: String,
        /// Foundry keystore name (from `cast wallet import`) or a keystore file path.
        #[arg(long)]
        account: String,
    },
    /// Withdraw the jar's balance to the owner (owner only).
    Withdraw {
        /// Foundry keystore name of the owner wallet, or a keystore file path.
        #[arg(long)]
        account: String,
    },
}

#[tokio::main]
async fn main() {
    // Print errors as one readable line ("Error: what failed: why") instead of
    // a Rust backtrace-style report.
    if let Err(err) = run(Cli::parse()).await {
        eprintln!("Error: {}", describe(&err));
        std::process::exit(1);
    }
}

/// Joins an error and its causes with ": ", skipping causes whose text is
/// already part of an earlier message (alloy errors repeat their sources).
fn describe(err: &eyre::Report) -> String {
    let mut parts: Vec<String> = Vec::new();
    for cause in err.chain() {
        let msg = cause.to_string();
        if !parts.iter().any(|p| p.contains(&msg)) {
            parts.push(msg);
        }
    }
    parts.join(": ")
}

async fn run(cli: Cli) -> Result<()> {
    let rpc: Url = cli
        .rpc_url
        .as_deref()
        .unwrap_or(cli.network.default_rpc())
        .parse()
        .wrap_err("invalid --rpc-url")?;
    let contract = cli.contract.unwrap_or(cli.network.default_contract());

    match cli.command {
        Command::Info => {
            let provider = ProviderBuilder::new().connect_http(rpc);
            info(&provider, contract).await
        }
        Command::Leaderboard { top, json, out } => {
            let provider = ProviderBuilder::new().connect_http(rpc);
            show_leaderboard(&provider, contract, top, json, out).await
        }
        Command::Tipper { address } => {
            let provider = ProviderBuilder::new().connect_http(rpc);
            let jar = ITipJar::new(contract, &provider);
            let amount = jar.tips(address).call().await?;
            println!("{address} has tipped {} ETH", eth(amount));
            Ok(())
        }
        Command::Tip { amount, account } => {
            let value = parse_ether(&amount).wrap_err("invalid --amount, use ETH like 0.001")?;
            if value.is_zero() {
                bail!("Tip value must be greater than 0");
            }
            let signer = wallet::load(&account)?;
            let from = signer.address();
            let provider = ProviderBuilder::new().wallet(signer).connect_http(rpc);
            tip(&provider, contract, from, value).await
        }
        Command::Withdraw { account } => {
            let signer = wallet::load(&account)?;
            let from = signer.address();
            let provider = ProviderBuilder::new().wallet(signer).connect_http(rpc);
            withdraw(&provider, contract, from).await
        }
    }
}

async fn info<P: Provider>(provider: &P, contract: Address) -> Result<()> {
    let chain_id = provider.get_chain_id().await?;
    let jar = ITipJar::new(contract, provider);
    let owner = jar
        .Owner()
        .call()
        .await
        .wrap_err("calling Owner() — is this the TipJar address on this network?")?;
    let balance = jar.viewBalance().call().await?;
    let total = jar.tipTotal().call().await?;
    let tippers = jar.viewTippers().call().await?;

    println!("TipJar on {} (chain {chain_id})", chain_name(chain_id));
    println!("  Contract  {contract}");
    println!("  Owner     {owner}");
    println!("  Balance   {} ETH (waiting to be withdrawn)", eth(balance));
    println!("  Total     {} ETH tipped all-time", eth(total));
    println!("  Tippers   {}", tippers.len());
    if let Some(link) = address_link(chain_id, contract) {
        println!("  Explorer  {link}");
    }
    Ok(())
}

async fn show_leaderboard<P: Provider>(
    provider: &P,
    contract: Address,
    top: Option<usize>,
    json: bool,
    out: Option<PathBuf>,
) -> Result<()> {
    let mut board = leaderboard::fetch(provider, contract).await?;
    if let Some(n) = top {
        board.entries.truncate(n);
    }

    if let Some(path) = out {
        let text = serde_json::to_string_pretty(&board)?;
        std::fs::write(&path, text + "\n")
            .wrap_err_with(|| format!("writing {}", path.display()))?;
        eprintln!(
            "Wrote {} tipper(s) to {} (block {})",
            board.entries.len(),
            path.display(),
            board.block_number
        );
        return Ok(());
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&board)?);
        return Ok(());
    }

    println!(
        "TipJar leaderboard on {} at block {}: {} ETH from {} tipper(s)",
        board.network, board.block_number, board.total_tipped_eth, board.tipper_count
    );
    if board.entries.is_empty() {
        println!("No tips yet. Be the first: tipjar tip --amount 0.001 --account <name>");
        return Ok(());
    }
    println!("{:<5} {:<42}  {:>14}", "Rank", "Address", "Tipped (ETH)");
    for e in &board.entries {
        println!("{:<5} {:<42}  {:>14}", e.rank, e.address, e.amount_eth);
    }
    Ok(())
}

async fn tip<P: Provider>(
    provider: &P,
    contract: Address,
    from: Address,
    value: U256,
) -> Result<()> {
    let chain_id = provider.get_chain_id().await?;
    let jar = ITipJar::new(contract, provider);

    println!(
        "Tipping {} ETH from {from} on {}...",
        eth(value),
        chain_name(chain_id)
    );
    let pending = jar
        .tip()
        .value(value)
        .send()
        .await
        .wrap_err("sending tip() — does this wallet have enough ETH for the tip plus gas?")?;
    print_sent(chain_id, *pending.tx_hash());

    let receipt = pending.get_receipt().await?;
    if !receipt.status() {
        bail!("transaction reverted");
    }
    let total = jar.tipTotal().call().await?;
    println!(
        "Confirmed in block {}. Thanks! The jar has now received {} ETH in total.",
        receipt.block_number.unwrap_or_default(),
        eth(total)
    );
    Ok(())
}

async fn withdraw<P: Provider>(provider: &P, contract: Address, from: Address) -> Result<()> {
    let chain_id = provider.get_chain_id().await?;
    let jar = ITipJar::new(contract, provider);

    // Check up front so a wrong wallet gets a clear message instead of a revert.
    let owner = jar.Owner().call().await?;
    if from != owner {
        bail!("Only owner can withdrawl! This wallet is {from}, but the owner is {owner}.");
    }
    let balance = jar.viewBalance().call().await?;
    if balance.is_zero() {
        println!("The jar is empty, so there's nothing to withdraw.");
        return Ok(());
    }

    println!(
        "Withdrawing {} ETH to {owner} on {}...",
        eth(balance),
        chain_name(chain_id)
    );
    let pending = jar
        .withdrawl()
        .send()
        .await
        .wrap_err("sending withdrawl()")?;
    print_sent(chain_id, *pending.tx_hash());

    let receipt = pending.get_receipt().await?;
    if !receipt.status() {
        bail!("transaction reverted");
    }
    println!(
        "Confirmed in block {}. {} ETH sent to {owner}.",
        receipt.block_number.unwrap_or_default(),
        eth(balance)
    );
    Ok(())
}

fn print_sent(chain_id: u64, hash: impl std::fmt::Display) {
    println!("Sent: {hash}");
    if let Some(link) = tx_link(chain_id, &hash) {
        println!("      {link}");
    }
    println!("Waiting for confirmation...");
}

#[cfg(test)]
mod tests {
    use super::describe;
    use eyre::WrapErr;

    #[test]
    fn describe_skips_repeated_causes() {
        let inner = std::io::Error::other("invalid digit");
        let err = Err::<(), _>(inner)
            .wrap_err("parse failed: invalid digit")
            .wrap_err("invalid --amount")
            .unwrap_err();
        assert_eq!(
            describe(&err),
            "invalid --amount: parse failed: invalid digit"
        );
    }
}
