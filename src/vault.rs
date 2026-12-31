//! Orbit's user-created vault is independent of the runtime's autofill database.
//! v1 layout: magic | Argon2id salt | XChaCha20 nonce | authenticated ciphertext.
use crate::profile::destination;
use anyhow::{Context, Result, bail, ensure};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{AeadInPlace, OsRng, rand_core::RngCore},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use zeroize::{ZeroizeOnDrop, Zeroizing};

const MAGIC: &[u8; 8] = b"ORBITV01";
const MAX_BYTES: usize = 8 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Serialize, Deserialize, ZeroizeOnDrop)]
struct Login {
    id: u32,
    site: String,
    user: String,
    password: String,
}

struct Session {
    _exclusive: File,
    key: Zeroizing<[u8; 32]>,
    salt: [u8; 16],
    last: Instant,
}

pub struct Vault {
    path: PathBuf,
    session: Option<Session>,
}

impl Vault {
    pub fn new(root: &Path) -> Self {
        Self {
            path: root.join("logins.orbit"),
            session: None,
        }
    }

    pub fn lock(&mut self) {
        self.session = None;
    }
    pub fn unlocked(&self) -> bool {
        self.session.is_some()
    }
    pub fn touch(&mut self) {
        if let Some(session) = self.session.as_mut() {
            session.last = Instant::now();
        }
    }

    pub fn expire(&mut self) -> bool {
        if self
            .session
            .as_ref()
            .is_some_and(|s| s.last.elapsed() >= TIMEOUT)
        {
            self.lock();
            return true;
        }
        false
    }

    fn open(&mut self, create: bool, master: &str) -> Result<()> {
        self.lock();
        let file = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.path.with_extension("lock"))?;
        file.try_lock()
            .context("Lock the vault in other Orbit windows first.")?;
        ensure!(master.len() <= 1024, "Master password is too long.");
        let mut salt = [0u8; 16];
        if create {
            ensure!(
                !self.path.try_exists()?,
                "A vault already exists. Unlock it instead."
            );
            ensure!(
                master.trim().chars().count() >= 12,
                "Use at least 12 characters for the master password."
            );
            OsRng
                .try_fill_bytes(&mut salt)
                .map_err(|_| anyhow::anyhow!("Random generator unavailable"))?;
        } else {
            let bytes = self.load_bytes()?;
            salt.copy_from_slice(&bytes[8..24]);
        }
        let mut key = Zeroizing::new([0u8; 32]);
        let params = Params::new(19 * 1024, 2, 1, Some(32)).expect("fixed Argon2id parameters");
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(master.as_bytes(), &salt, key.as_mut())
            .map_err(|_| anyhow::anyhow!("Cannot derive the vault key."))?;
        let session = Session {
            _exclusive: file,
            key,
            salt,
            last: Instant::now(),
        };
        if create {
            self.write(&session, &[])?;
        } else {
            self.read(&session)?;
        }
        self.session = Some(session);
        Ok(())
    }

    fn load_bytes(&self) -> Result<Vec<u8>> {
        ensure!(
            fs::metadata(&self.path)?.len() <= MAX_BYTES as u64,
            "Vault is too large."
        );
        let data = fs::read(&self.path)?;
        ensure!(
            data.len() >= 64 && data.starts_with(MAGIC),
            "Invalid or unsupported vault file."
        );
        Ok(data)
    }

    fn read(&self, s: &Session) -> Result<Vec<Login>> {
        let mut data = Zeroizing::new(self.load_bytes()?);
        ensure!(
            data[8..24] == s.salt,
            "Vault changed. Lock it and unlock again."
        );
        let nonce = XNonce::clone_from_slice(&data[24..48]);
        data.drain(..48);
        let cipher = XChaCha20Poly1305::new((&*s.key).into());
        cipher
            .decrypt_in_place(&nonce, MAGIC, &mut *data)
            .map_err(|_| anyhow::anyhow!("Incorrect master password or damaged vault."))?;
        serde_json::from_slice(&data).context("Invalid vault data.")
    }

    fn write(&self, s: &Session, entries: &[Login]) -> Result<()> {
        let mut nonce = XNonce::default();
        OsRng
            .try_fill_bytes(&mut nonce)
            .map_err(|_| anyhow::anyhow!("Random generator unavailable"))?;
        let mut bytes = Zeroizing::new(serde_json::to_vec(entries)?);
        ensure!(bytes.len() + 64 <= MAX_BYTES, "Vault size limit reached.");
        let cipher = XChaCha20Poly1305::new((&*s.key).into());
        cipher
            .encrypt_in_place(&nonce, MAGIC, &mut *bytes)
            .map_err(|_| anyhow::anyhow!("Could not protect passwords."))?;
        let path = self.path.with_extension("pending");
        let mut file = File::create(&path)?;
        file.write_all(MAGIC)?;
        file.write_all(&s.salt)?;
        file.write_all(&nonce)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(path, &self.path)?;
        Ok(())
    }

    pub fn handle(
        &mut self,
        action: &str,
        id: u32,
        site: &str,
        user: &str,
        password: &str,
    ) -> Result<Value> {
        self.expire();
        match action {
            "vaultLock" => self.lock(),
            "vaultCreate" | "vaultUnlock" => self.open(action == "vaultCreate", password)?,
            "vaultState" => {}
            _ if self.session.is_none() => bail!("Unlock your vault first."),
            _ => {}
        }
        let Some(s) = self.session.as_mut() else {
            return Ok(json!({"vault":{"exists":self.path.try_exists()?,"locked":true}}));
        };
        s.last = Instant::now();
        let session = self.session.as_ref().unwrap();
        let mut entries = self.read(session)?;
        match action {
            "vaultGet" => {
                let entry = entries
                    .iter()
                    .find(|l| l.id == id)
                    .context("Login not found.")?;
                return Ok(json!({"login":entry}));
            }
            "vaultDelete" => {
                let index = entries
                    .iter()
                    .position(|l| l.id == id)
                    .context("Login not found.")?;
                entries.remove(index);
                self.write(session, &entries)?;
            }
            "vaultSave" => {
                let url = url::Url::parse(&destination(site, "")?)?;
                let origin = url.origin().ascii_serialization();
                ensure!(
                    origin.len() <= 512
                        && user.len() <= 1024
                        && !password.is_empty()
                        && password.len() <= 4096,
                    "Check the site, username and password length."
                );
                ensure!(
                    !entries
                        .iter()
                        .any(|l| l.id != id && l.site == origin && l.user == user),
                    "That login already exists. Edit it instead."
                );
                let new_id = if id == 0 {
                    entries
                        .iter()
                        .map(|e| e.id)
                        .max()
                        .unwrap_or(0)
                        .checked_add(1)
                        .context("No IDs available")?
                } else {
                    id
                };
                let entry = Login {
                    id: new_id,
                    site: origin,
                    user: user.into(),
                    password: password.into(),
                };
                if id == 0 {
                    entries.push(entry);
                } else {
                    *entries
                        .iter_mut()
                        .find(|e| e.id == id)
                        .context("Login not found.")? = entry;
                }
                self.write(session, &entries)?;
            }
            "vaultState" | "vaultCreate" | "vaultUnlock" => {}
            _ => bail!("Unknown vault operation."),
        }
        let list: Vec<_> = entries
            .iter()
            .map(|e| json!({"id":e.id,"site":e.site,"user":e.user}))
            .collect();
        Ok(json!({"vault":{"locked":false,"items":list}}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vault_lifecycle() -> Result<()> {
        let root = std::env::temp_dir().join(format!("orbit-vault-test-{}", std::process::id()));
        fs::create_dir(&root)?;
        let mut v = Vault::new(&root);
        let master = "synthetic master phrase";
        assert!(v.open(true, "short").is_err());
        v.open(true, master)?;
        assert!(Vault::new(&root).open(false, master).is_err());
        let list = v.handle(
            "vaultSave",
            0,
            "example.org/path",
            "test@invalid",
            "sample-secret",
        )?;
        assert!(!list.to_string().contains("sample-secret"));
        assert_eq!(list["vault"]["items"][0]["site"], "https://example.org");
        let bytes = fs::read(&v.path)?;
        for value in ["sample-secret", "test@invalid", "example.org", master] {
            assert!(!bytes.windows(value.len()).any(|s| s == value.as_bytes()));
        }
        v.handle("vaultSave", 0, "example.org", "other", "other-secret")?;
        assert!(
            v.handle("vaultSave", 0, "example.org", "other", "duplicate")
                .is_err()
        );
        v.lock();
        assert!(v.handle("vaultGet", 1, "", "", "").is_err());
        assert!(v.open(false, "wrong password").is_err());
        assert!(v.open(true, master).is_err());
        v.open(false, master)?;
        assert_eq!(
            v.handle("vaultGet", 1, "", "", "")?["login"]["password"],
            "sample-secret"
        );
        v.handle("vaultSave", 1, "example.net", "updated", "replacement")?;
        v.lock();
        v.open(false, master)?;
        assert_eq!(
            v.handle("vaultGet", 1, "", "", "")?["login"]["password"],
            "replacement"
        );
        v.handle("vaultDelete", 1, "", "", "")?;
        assert!(v.handle("vaultGet", 1, "", "", "").is_err());
        assert_eq!(
            v.handle("vaultGet", 2, "", "", "")?["login"]["password"],
            "other-secret"
        );
        v.session.as_mut().unwrap().last -= TIMEOUT;
        assert!(v.expire());
        let mut altered = fs::read(&v.path)?;
        *altered.last_mut().unwrap() ^= 1;
        fs::write(&v.path, altered)?;
        assert!(v.open(false, master).is_err());
        fs::remove_file(&v.path)?;
        fs::remove_file(v.path.with_extension("lock"))?;
        fs::remove_dir(root)?;
        Ok(())
    }
}
