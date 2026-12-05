//! Builds a ranked leaderboard of tippers from on-chain data.

use alloy::eips::BlockId;
use alloy::primitives::{Address, U256, utils::format_ether};
use alloy::providers::Provider;
use eyre::{Result, WrapErr};
use futures::{StreamExt, TryStreamExt, stream};
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::contract::{ITipJar, chain_name};

/// How many `tips(address)` reads run at once, to stay polite to public RPCs.
const CONCURRENCY: usize = 8;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Leaderboard {
    /// Unix timestamp (seconds) when this snapshot was made.
    pub generated_at: u64,
    pub chain_id: u64,
    pub network: String,
    pub contract: String,
    /// All values were read at this block, so the snapshot is consistent.
    pub block_number: u64,
    pub total_tipped_wei: String,
    pub total_tipped_eth: String,
    pub tipper_count: usize,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub rank: usize,
    pub address: String,
    pub amount_wei: String,
    pub amount_eth: String,
}

/// Reads every tipper and their lifetime total at one block, then ranks them.
pub async fn fetch<P: Provider>(provider: &P, contract: Address) -> Result<Leaderboard> {
    let chain_id = provider.get_chain_id().await.wrap_err("reading chain id")?;
    let block_number = provider
        .get_block_number()
        .await
        .wrap_err("reading latest block")?;
    let at = BlockId::number(block_number);
    let jar = ITipJar::new(contract, provider);

    let tippers: Vec<Address> = jar
        .viewTippers()
        .block(at)
        .call()
        .await
        .wrap_err("calling viewTippers() — is this the TipJar address on this network?")?;
    let total: U256 = jar.tipTotal().block(at).call().await?;

    // Look up each tipper's total, a few at a time, keeping the original order.
    let amounts: Vec<U256> = stream::iter(tippers.iter().copied())
        .map(|who| {
            let jar = &jar;
            async move { jar.tips(who).block(at).call().await }
        })
        .buffered(CONCURRENCY)
        .try_collect()
        .await
        .wrap_err("calling tips(address)")?;

    let entries = rank(tippers.into_iter().zip(amounts).collect());

    Ok(Leaderboard {
        generated_at: now_unix(),
        chain_id,
        network: chain_name(chain_id).to_string(),
        contract: contract.to_string(),
        block_number,
        total_tipped_wei: total.to_string(),
        total_tipped_eth: eth(total),
        tipper_count: entries.len(),
        entries,
    })
}

/// Sorts tippers by amount, highest first, and numbers them 1, 2, 3, ...
/// Ties keep on-chain order, so whoever tipped first ranks higher.
pub fn rank(mut tips: Vec<(Address, U256)>) -> Vec<Entry> {
    // Stable sort: equal amounts stay in first-tip order.
    tips.sort_by_key(|(_, amount)| std::cmp::Reverse(*amount));
    tips.into_iter()
        .enumerate()
        .map(|(i, (who, amount))| Entry {
            rank: i + 1,
            address: who.to_string(),
            amount_wei: amount.to_string(),
            amount_eth: eth(amount),
        })
        .collect()
}

/// Formats wei as ETH without trailing zeros: 1e17 wei -> "0.1", 0 -> "0".
pub fn eth(wei: U256) -> String {
    let s = format_ether(wei);
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy::primitives::utils::parse_ether;

    fn addr(n: u8) -> Address {
        Address::with_last_byte(n)
    }

    #[test]
    fn ranks_highest_first() {
        let ranked = rank(vec![
            (addr(1), parse_ether("0.1").unwrap()),
            (addr(2), parse_ether("2").unwrap()),
            (addr(3), parse_ether("0.5").unwrap()),
        ]);
        let order: Vec<_> = ranked.iter().map(|e| e.address.clone()).collect();
        assert_eq!(
            order,
            vec![
                addr(2).to_string(),
                addr(3).to_string(),
                addr(1).to_string()
            ]
        );
        assert_eq!(
            ranked.iter().map(|e| e.rank).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
        assert_eq!(ranked[0].amount_eth, "2");
        assert_eq!(ranked[0].amount_wei, "2000000000000000000");
    }

    #[test]
    fn ties_keep_first_tipper_first() {
        let one = parse_ether("1").unwrap();
        let ranked = rank(vec![(addr(7), one), (addr(8), one), (addr(9), one)]);
        assert_eq!(ranked[0].address, addr(7).to_string());
        assert_eq!(ranked[1].address, addr(8).to_string());
        assert_eq!(ranked[2].address, addr(9).to_string());
    }

    #[test]
    fn empty_jar_has_no_entries() {
        assert!(rank(vec![]).is_empty());
    }

    #[test]
    fn eth_formatting_trims_zeros() {
        assert_eq!(eth(U256::ZERO), "0");
        assert_eq!(eth(parse_ether("0.1").unwrap()), "0.1");
        assert_eq!(eth(parse_ether("1").unwrap()), "1");
        assert_eq!(eth(parse_ether("12.3456").unwrap()), "12.3456");
        assert_eq!(eth(U256::from(1u64)), "0.000000000000000001");
    }

    #[test]
    fn json_uses_camel_case() {
        let entry = &rank(vec![(addr(1), U256::from(5u64))])[0];
        let json = serde_json::to_value(entry).unwrap();
        assert_eq!(json["rank"], 1);
        assert_eq!(json["amountWei"], "5");
        assert!(json.get("amountEth").is_some());
    }
}
