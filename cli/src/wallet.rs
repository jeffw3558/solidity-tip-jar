//! Loads a signer from a Foundry keystore (the files `cast wallet import` makes).

use alloy::signers::local::PrivateKeySigner;
use eyre::{Result, WrapErr, eyre};
use std::path::PathBuf;

/// Env var to supply the keystore password without a prompt (e.g. in scripts).
pub const PASSWORD_ENV: &str = "TIPJAR_KEYSTORE_PASSWORD";

/// `account` is a keystore name in `~/.foundry/keystores/` (like forge's
/// `--account`), or a path to a keystore file.
pub fn load(account: &str) -> Result<PrivateKeySigner> {
    let path = keystore_path(account)?;
    if !path.exists() {
        return Err(eyre!(
            "keystore not found at {}. Create it with: cast wallet import {account} --interactive",
            path.display()
        ));
    }

    let password = match std::env::var(PASSWORD_ENV) {
        Ok(p) => p,
        Err(_) => rpassword::prompt_password(format!("Enter keystore password for {account}: "))
            .wrap_err("reading password")?,
    };

    PrivateKeySigner::decrypt_keystore(&path, password)
        .map_err(|e| eyre!("could not unlock {}: {e} (wrong password?)", path.display()))
}

fn keystore_path(account: &str) -> Result<PathBuf> {
    if account.contains(std::path::MAIN_SEPARATOR) {
        return Ok(PathBuf::from(account));
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .ok_or_else(|| eyre!("cannot find your home folder"))?;
    Ok(PathBuf::from(home)
        .join(".foundry")
        .join("keystores")
        .join(account))
}
