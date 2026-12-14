//! The cloud-notes API key, kept in the macOS Keychain and never in a file.

use std::collections::HashMap;
use std::sync::Mutex;

/// The Keychain service name the app's keys are stored under. The account is
/// the cloud service id (e.g. "anthropic:api.anthropic.com").
pub const KEYCHAIN_SERVICE: &str = "io.github.moabbas7.habibi.cloud-notes";

pub trait SecretStore: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    fn set(&self, account: &str, secret: &str) -> Result<(), String>;
    fn delete(&self, account: &str) -> Result<(), String>;
}

/// The login Keychain, under one service name.
pub struct Keychain {
    service: String,
}

impl Keychain {
    pub fn new(service: &str) -> Self {
        Self {
            service: service.to_string(),
        }
    }

    pub fn app() -> Self {
        Self::new(KEYCHAIN_SERVICE)
    }
}

#[cfg(target_os = "macos")]
const NOT_FOUND: i32 = -25300; // errSecItemNotFound

#[cfg(target_os = "macos")]
impl SecretStore for Keychain {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        match security_framework::passwords::get_generic_password(&self.service, account) {
            Ok(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| "The saved key is unreadable.".to_string()),
            Err(e) if e.code() == NOT_FOUND => Ok(None),
            Err(e) => Err(format!("Could not read the key from the Keychain: {e}")),
        }
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), String> {
        security_framework::passwords::set_generic_password(
            &self.service,
            account,
            secret.as_bytes(),
        )
        .map_err(|e| format!("Could not save the key in the Keychain: {e}"))
    }

    fn delete(&self, account: &str) -> Result<(), String> {
        match security_framework::passwords::delete_generic_password(&self.service, account) {
            Ok(()) => Ok(()),
            Err(e) if e.code() == NOT_FOUND => Ok(()),
            Err(e) => Err(format!("Could not remove the key from the Keychain: {e}")),
        }
    }
}

#[cfg(not(target_os = "macos"))]
impl SecretStore for Keychain {
    fn get(&self, _: &str) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn set(&self, _: &str, _: &str) -> Result<(), String> {
        Err("Saving keys needs the macOS Keychain.".into())
    }
    fn delete(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

/// Save the API key for a cloud service. Only the Keychain ever holds it:
/// settings.json records which service is set up, never the key.
pub fn save_cloud_key(
    store: &dyn SecretStore,
    cloud: &crate::notes::cloud::CloudConfig,
    key: &str,
) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("Enter the API key.".into());
    }
    if key.len() > 4096 || key.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("That doesn't look like an API key (it has spaces or is very long).".into());
    }
    cloud.validate()?;
    store.set(&cloud.service_id(), key)
}

/// Whether a key is saved for the service (the key itself is never returned to the interface).
pub fn has_cloud_key(store: &dyn SecretStore, cloud: &crate::notes::cloud::CloudConfig) -> bool {
    store.get(&cloud.service_id()).ok().flatten().is_some()
}

/// An in-memory store, for tests.
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, String>>);

impl SecretStore for MemoryStore {
    fn get(&self, account: &str) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().get(account).cloned())
    }
    fn set(&self, account: &str, secret: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(account.into(), secret.into());
        Ok(())
    }
    fn delete(&self, account: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(account);
        Ok(())
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    /// A real round trip through the login Keychain, under a test-only
    /// service name, removed afterwards.
    #[test]
    fn keychain_round_trip() {
        if std::env::var("HABIBI_SKIP_KEYCHAIN_TESTS").as_deref() == Ok("1") {
            eprintln!("skipped: HABIBI_SKIP_KEYCHAIN_TESTS=1");
            return;
        }
        let k = Keychain::new("io.github.moabbas7.habibi.test");
        let account = format!("test:{}", std::process::id());
        assert_eq!(k.get(&account).unwrap(), None);
        k.set(&account, "sk-test-1").unwrap();
        assert_eq!(k.get(&account).unwrap().as_deref(), Some("sk-test-1"));
        k.set(&account, "sk-test-2").unwrap();
        assert_eq!(k.get(&account).unwrap().as_deref(), Some("sk-test-2"));
        k.delete(&account).unwrap();
        assert_eq!(k.get(&account).unwrap(), None);
        k.delete(&account).unwrap();
    }
}
