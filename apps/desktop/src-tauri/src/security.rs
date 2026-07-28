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
    entry
        .get_password()
        .map_err(|_| format!("No {account} is configured. Add it in Settings."))
}

pub fn has_secret(account: &str) -> bool {
    keyring::Entry::new(SERVICE, account)
        .and_then(|entry| entry.get_password())
        .map(|value| !value.is_empty())
        .unwrap_or(false)
}
