//! Local acceleration only. The active profile and all writable slots still
//! come from the DAC before any edit can reach the serial command worker.
use super::*;
use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
};

pub struct PresetCache {
    dir: PathBuf,
    key: u64,
}

impl PresetCache {
    pub fn new(dir: PathBuf, path: &str, firmware: &str) -> Self {
        let mut key = DefaultHasher::new();
        (path.to_ascii_lowercase(), firmware).hash(&mut key);
        Self {
            dir,
            key: key.finish(),
        }
    }

    fn file(&self, count: u8) -> PathBuf {
        self.dir
            .join(format!("bank-v1-{:016x}-{count}.json", self.key))
    }

    pub fn load(&self, firmware: &str, count: u8) -> Option<Bank> {
        let data = fs::read(self.file(count)).ok()?;
        let (digest, bank): (u64, Bank) = serde_json::from_slice(&data).ok()?;
        bank.validate().ok()?;
        (bank.count == count && bank.firmware == firmware && digest == self.digest(&bank).ok()?)
            .then_some(bank)
    }

    // Accidental corruption check only. The cache never authenticates hardware.
    fn digest(&self, b: &Bank) -> Result<u64> {
        let mut hash = DefaultHasher::new();
        self.key.hash(&mut hash);
        serde_json::to_vec(b)?.hash(&mut hash);
        Ok(hash.finish())
    }

    pub fn store(&self, b: &Bank) -> Result<()> {
        b.validate()?;
        fs::create_dir_all(&self.dir)?;
        let dest = self.file(b.count);
        let temp = dest.with_extension("tmp");
        let data = serde_json::to_vec(&(self.digest(b)?, b))?;
        fs::write(&temp, &data)?;
        ensure!(fs::read(&temp)? == data, "Preset cache verification failed");
        fs::rename(temp, dest)?;
        Ok(())
    }
}

impl<L: Link> Controller<L> {
    /// A cached preview is ready for editing after active slot readback. The
    /// caller owns the device lock until the remaining checks and backup finish.
    pub fn editor_bank(
        &mut self,
        cache: &PresetCache,
        force: bool,
        progress: impl Fn(String),
        preview: impl Fn(&Bank),
    ) -> Result<Bank> {
        let count = self.count()?;
        let enabled = self.enabled()?;
        let active = self.meta(255)?.0;
        let bank = if !force && let Some(mut b) = cache.load(&self.firmware, count) {
            progress("Checking the active preset".into());
            b.active = active;
            b.enabled = enabled;
            b.slots[active as usize] = self.read_profile(active, count)?;
            // Labels are visible in the slot picker, so check them before display.
            for m in b.factory..10 {
                if m != active {
                    let (_, post, name) = self.meta(m)?;
                    let slot = &mut b.slots[m as usize];
                    slot.name = name;
                    slot.post = post;
                }
            }
            b.validate()?;
            self.check(&b)?;
            preview(&b);
            // Always refresh writable profiles for session restore. No
            // hardware revision counter exists for edits by other tools.
            for m in b.factory..10 {
                if m != active {
                    b.slots[m as usize] = self.read_profile(m, count)?;
                }
            }
            b
        } else {
            let mut slots = Vec::with_capacity(10);
            for m in 0..10 {
                let action = if force { "Full refresh" } else { "First sync" };
                progress(format!("{action}   ·   Preset {} of 10", m + 1));
                slots.push(self.read_profile(m, count)?);
            }
            Bank {
                firmware: self.firmware.clone(),
                active,
                enabled,
                count,
                factory: 7,
                slots,
            }
        };
        bank.validate()?;
        self.check(&bank)?;
        Ok(bank)
    }
}
