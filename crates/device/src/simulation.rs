//! Test-only protocol peer, built from one anonymised flat user slot.
//! No production selector or authentication override is exported.
use super::*;
#[derive(Clone)]
struct Sim {
    bank: Bank,
    flash: Bank,
    connected: bool,
    drop_write: bool,
    fail_save: bool,
    writes: usize,
}
impl Sim {
    fn fresh() -> Self {
        let flat: Profile =
            serde_json::from_str(include_str!("../../../fixtures/flat.json")).unwrap();
        let bank = Bank {
            firmware: "hf87611_v8.1.5_b00".into(),
            active: 8,
            count: 32,
            factory: 7,
            enabled: false,
            slots: vec![flat; 10],
        };
        Self {
            flash: bank.clone(),
            bank,
            connected: true,
            drop_write: false,
            fail_save: false,
            writes: 0,
        }
    }
    fn controller(self) -> Controller<Self> {
        Controller {
            firmware: self.bank.firmware.clone(),
            link: self,
        }
    }
}
impl Link for Sim {
    fn send(&mut self, r: Frame) -> Result<()> {
        ensure!(self.connected, "disconnected");
        self.writes += 1;
        if self.drop_write {
            return Ok(());
        }
        let m = r[3] as usize;
        match r[2] {
            138 => self.bank.active = r[3],
            140 => {
                self.bank.slots[m].post = i32::from_le_bytes(r[4..8].try_into()?);
                self.bank.slots[m].name = text(&r[8..24])?;
            }
            141 => {
                let mut t = r;
                t[2] = 142;
                self.bank.slots[m].bands[r[4] as usize] = Band::decode(&t, r[3], r[4])?;
            }
            _ => anyhow::bail!("Unknown simulated output"),
        }
        Ok(())
    }
    fn exchange(&mut self, r: Frame) -> Result<Frame> {
        ensure!(self.connected, "disconnected");
        let m = if r[3] == 255 { self.bank.active } else { r[3] };
        let mut out = frame(r[2], &[]);
        match r[2] {
            180 => out[3] = self.bank.count,
            158 => out[3] = self.bank.enabled as u8,
            157 => self.bank.enabled = r[3] != 0,
            139 => {
                let p = &self.bank.slots[m as usize];
                out[3] = m;
                out[4..8].copy_from_slice(&p.post.to_le_bytes());
                out[8..8 + p.name.len()].copy_from_slice(p.name.as_bytes());
            }
            142 => {
                out = encode_band(8, r[4], &self.bank.slots[m as usize].bands[r[4] as usize])?;
                out[3] = m;
                out[2] = 142;
            }
            146 => {
                if self.fail_save {
                    out[3] = 1
                } else {
                    self.flash.slots[m as usize] = self.bank.slots[m as usize].clone();
                    self.bank.active = m;
                    self.flash.active = m;
                }
            }
            _ => anyhow::bail!("Unknown simulated command"),
        }
        Ok(out)
    }
}
#[test]
fn disconnect_and_reconnect() {
    let mut c = Sim::fresh().controller();
    let initial = c.read().unwrap();
    c.link.connected = false;
    assert!(c.set_band(8, 3, &Band::flat(100.), 32).is_err());
    assert!(c.read().is_err());
    c.link.connected = true;
    assert_eq!(initial, c.read().unwrap());
    assert_eq!(c.link.writes, 0)
}
#[test]
fn rejection() {
    let mut c = Sim::fresh().controller();
    let b = c.read().unwrap();
    c.link.drop_write = true;
    assert!(c.set_band(8, 0, &Band::flat(100.), 32).is_err());
    c.link.fail_save = true;
    assert!(c.save_checked(8, b.current(), 32).is_err());
    assert!(c.set_meta(1, 0, "factory").is_err());
}
#[test]
fn change_and_save() {
    let mut c = Sim::fresh().controller();
    let b = c.read().unwrap();
    let mut p = b.current().clone();
    p.bands[5].gain = -3.;
    p.post = -2;
    c.apply(8, b.current(), &p, 32).unwrap();
    assert_eq!(c.link.writes, 2);
    assert_eq!(c.link.flash, b);
    assert!(c.save_checked(8, b.current(), 32).is_err());
    c.save_checked(8, &p, 32).unwrap();
    assert!(c.link.flash.current().same(&p));
}
#[test]
fn external_edits() {
    let mut c = Sim::fresh().controller();
    let b = c.read().unwrap();
    let mut p = b.current().clone();
    p.bands[5].gain = -3.;
    c.link.bank.slots[8].bands[5].gain = -2.;
    assert!(c.apply(8, b.current(), &p, 32).is_err());
    assert_eq!(c.link.writes, 0)
}
