const SERVICE: &str = "com.prpilot.desktop";

pub fn save_secret(account: &str, value: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, account)
        .map_err(|error| format!("Secure storage is unavailable: {error}"))?;
    entry
        .set_password(value)
        .map_err(|error| format!("Could not save credential in OS secure storage: {error}"))
}

pub fn get_secret(account: &str) -> Result<String, String> {
    let entry = keyring::Entry::new(SERVICE, account)
        .map_err(|error| format!("Secure storage is unavailable: {error}"))?;
    entry.get_password().map_err(|error| match error {
        keyring::Error::NoEntry => {
            format!("No {account} is configured. Add it in Settings.")
        }
        _ => format!("Could not read {account} from OS secure storage: {error}"),
    })
}

pub fn verify_secret(account: &str, expected: &str) -> Result<(), String> {
    let stored = get_secret(account)?;
    if stored == expected {
        Ok(())
    } else {
        Err(format!(
            "OS secure storage returned a different value for {account} after saving."
        ))
    }
}

pub fn has_secret(account: &str) -> bool {
    keyring::Entry::new(SERVICE, account)
        .and_then(|entry| entry.get_password())
        .map(|value| !value.is_empty())
        .unwrap_or(false)
}
