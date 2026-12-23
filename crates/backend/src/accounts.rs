//! Personal accounts from a file with one `name:argon2id-hash` per line. The
//! session only holds the name, so this is all a single sign-on would replace.

use anyhow::{Context, ensure};
use argon2::{Argon2, PasswordHash, PasswordVerifier, password_hash};
use std::collections::HashMap;

pub struct Accounts {
    hashes: HashMap<String, String>,
    /// Checked for unknown names, so that they take as long as known ones.
    decoy: String,
}

impl Accounts {
    /// Refuses a file without accounts or with a line it cannot use.
    pub fn parse(text: &str) -> anyhow::Result<Accounts> {
        let mut hashes = HashMap::new();
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let context = || format!("line {} of the accounts file", number + 1);
            let (name, hash) = line.split_once(':').with_context(context)?;
            // `backups --by` accepts these characters.
            ensure!(
                !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)),
                "{}: a name has only letters, digits, `_`, `.` and `-`",
                context()
            );
            let parsed: Result<PasswordHash, password_hash::Error> = PasswordHash::new(hash);
            ensure!(
                parsed.is_ok_and(|h| h.algorithm.as_str() == "argon2id" && h.hash.is_some()),
                "{}: not an argon2id hash",
                context()
            );
            ensure!(
                hashes.insert(name.to_string(), hash.to_string()).is_none(),
                "{}: {name} is listed twice",
                context()
            );
        }
        let decoy = hashes
            .values()
            .next()
            .context("the accounts file has no accounts")?
            .clone();
        Ok(Accounts { hashes, decoy })
    }

    /// The name when the password is right. Slow by design: call it off the
    /// async threads.
    pub fn check(&self, name: &str, password: &str) -> Option<String> {
        let known = self.hashes.get(name);
        let hash = PasswordHash::new(known.unwrap_or(&self.decoy)).ok()?;
        let right = Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok();
        (right && known.is_some()).then(|| name.to_string())
    }
}
