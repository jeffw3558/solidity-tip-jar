//! TipJar contract bindings, network presets and chain helpers.

use alloy::primitives::{Address, address};
use alloy::sol;
use clap::ValueEnum;

// Rust bindings for the deployed TipJar contract (src/TipJar.sol).
// This only describes the contract's public interface (its ABI) so Rust can
// call it; the contract itself lives in src/TipJar.sol.
sol! {
    #[sol(rpc)]
    interface ITipJar {
        function Owner() external view returns (address);
        function tipTotal() external view returns (uint256);
        function Tippers(uint256 index) external view returns (address);
        function tips(address tipper) external view returns (uint256);
        function viewTippers() external view returns (address[] memory);
        function viewBalance() external view returns (uint256);
        function tip() external payable;
        function withdrawl() external;
    }
}

/// Where the TipJar is deployed. `--rpc-url` and `--contract` override these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Network {
    /// Ethereum Sepolia testnet (verified contract used for the course demo).
    Sepolia,
    /// Base mainnet (real ETH).
    Base,
}

impl Network {
    pub fn default_rpc(self) -> &'static str {
        match self {
            Network::Sepolia => "https://ethereum-sepolia-rpc.publicnode.com",
            Network::Base => "https://mainnet.base.org",
        }
    }

    pub fn default_contract(self) -> Address {
        match self {
            Network::Sepolia => address!("0x08f7169723CB0fCb8EEf7DF8C9B7b9C59B91959f"),
            Network::Base => address!("0xdA3B02DB0D8bAe95340F1a7FF55bB56a30cad3F5"),
        }
    }
}

/// Human-readable name for a chain id.
pub fn chain_name(chain_id: u64) -> &'static str {
    match chain_id {
        1 => "Ethereum",
        11_155_111 => "Sepolia",
        8453 => "Base",
        84_532 => "Base Sepolia",
        31_337 => "Anvil (local)",
        _ => "unknown chain",
    }
}

/// Block explorer base URL for a chain id, if we know one.
pub fn explorer(chain_id: u64) -> Option<&'static str> {
    match chain_id {
        1 => Some("https://etherscan.io"),
        11_155_111 => Some("https://sepolia.etherscan.io"),
        8453 => Some("https://basescan.org"),
        84_532 => Some("https://sepolia.basescan.org"),
        _ => None,
    }
}

pub fn address_link(chain_id: u64, addr: Address) -> Option<String> {
    explorer(chain_id).map(|base| format!("{base}/address/{addr}"))
}

pub fn tx_link(chain_id: u64, hash: impl std::fmt::Display) -> Option<String> {
    explorer(chain_id).map(|base| format!("{base}/tx/{hash}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_point_at_the_deployed_contracts() {
        assert_eq!(
            Network::Sepolia.default_contract().to_string(),
            "0x08f7169723CB0fCb8EEf7DF8C9B7b9C59B91959f"
        );
        assert_eq!(
            Network::Base.default_contract().to_string(),
            "0xdA3B02DB0D8bAe95340F1a7FF55bB56a30cad3F5"
        );
    }

    #[test]
    fn explorer_links() {
        let a = Network::Sepolia.default_contract();
        assert_eq!(
            address_link(11_155_111, a).unwrap(),
            format!("https://sepolia.etherscan.io/address/{a}")
        );
        assert_eq!(explorer(999), None);
        assert_eq!(chain_name(8453), "Base");
    }
}
