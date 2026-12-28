use anyhow::{Context, Result, bail, ensure};
use hidapi::{HidApi, HidDevice};
use protocol::{Frame, parse};
use std::{
    ffi::CString,
    time::{Duration, Instant},
};
#[derive(Clone, Debug, PartialEq)]
pub struct Endpoint {
    pub path: String,
    pub revision: u16,
    pub product: String,
    pub interface: i32,
    pub page: u16,
    pub usage: u16,
}
impl Endpoint {
    pub fn supported(&self) -> bool {
        self.page == 0xff83
            && self.usage == 1
            && self.path.to_ascii_lowercase().contains("mi_03")
            && self.revision == 0x815
    }
}
pub fn list() -> Result<Vec<Endpoint>> {
    let api = HidApi::new()?;
    Ok(api
        .device_list()
        .filter(|d| d.vendor_id() == 0x152a && d.product_id() == 0x85dd)
        .map(|d| Endpoint {
            path: d.path().to_string_lossy().into_owned(),
            revision: d.release_number(),
            product: d.product_string().unwrap_or_default().to_owned(),
            interface: d.interface_number(),
            page: d.usage_page(),
            usage: d.usage(),
        })
        .collect())
}
pub trait Link: Send {
    fn send(&mut self, r: Frame) -> Result<()>;
    fn exchange(&mut self, r: Frame) -> Result<Frame>;
}
pub struct Usb {
    dev: HidDevice,
    last: Instant,
}
impl Usb {
    pub fn open(path: &str) -> Result<Self> {
        let ep = list()?
            .into_iter()
            .find(|e| e.path == path && e.supported())
            .context("No matching SU-1 DSP V8.15 control interface")?;
        let dev = HidApi::new()?.open_path(&CString::new(ep.path)?)?;
        Ok(Self {
            dev,
            last: Instant::now(),
        })
    }
}
impl Link for Usb {
    fn send(&mut self, r: Frame) -> Result<()> {
        ensure!(
            r[0] == 1
                && r[1] == 0x77
                && matches!(
                    r[2],
                    0xc0 | 0x8f
                        | 0xf1
                        | 0x91
                        | 0x9e
                        | 0x8b
                        | 0x8e
                        | 0xb4
                        | 0x8a
                        | 0x8c
                        | 0x8d
                        | 0x92
                        | 0x9d
                        | 0xb3
                ),
            "Command outside EQ allowlist"
        );
        std::thread::sleep(Duration::from_millis(26).saturating_sub(self.last.elapsed()));
        let mut buf = [0; 64];
        for _ in 0..32 {
            if self.dev.read_timeout(&mut buf, 0)? == 0 {
                break;
            }
        }
        tracing::debug!(command = r[2], "HID out");
        ensure!(self.dev.write(&r)? == 64, "Short HID write");
        self.last = Instant::now();
        Ok(())
    }
    fn exchange(&mut self, r: Frame) -> Result<Frame> {
        self.send(r)?;
        let deadline =
            Instant::now() + Duration::from_millis(if r[2] == 0x92 { 8000 } else { 1350 });
        let mut b = [0; 64];
        let mut feature = false;
        while Instant::now() < deadline {
            let n = self
                .dev
                .read_timeout(&mut b, if r[2] == 0xc0 { 100 } else { 30 })?;
            if n == 0 {
                if !feature
                    && self.last.elapsed().as_millis()
                        >= if r[2] == 0xc0 {
                            150
                        } else if r[2] == 0x92 {
                            600
                        } else {
                            25
                        }
                {
                    feature = true;
                    let mut reply = [0; 64];
                    reply[0] = 1;
                    let len = self.dev.get_feature_report(&mut reply)?;
                    if reply[..3] == r[..3] && len == 64 {
                        tracing::debug!("feature response");
                        return Ok(reply);
                    }
                    tracing::debug!(len, "unexpected feature reply");
                }
                continue;
            }
            let f = parse(&b[..n])?;
            if f[2] == r[2] {
                return Ok(f);
            }
            tracing::debug!(command = f[2], "unrelated input");
        }
        bail!(
            "Timeout waiting for {:02X}. Check connection and close other EQ editors.",
            r[2]
        )
    }
}
#[test]
fn collections() {
    let mut e = Endpoint {
        path: "hid#mi_03".into(),
        product: String::new(),
        page: 0xff83,
        usage: 1,
        revision: 0x815,
        interface: 3,
    };
    assert!(e.supported());
    e.page = 12;
    assert!(!e.supported())
}
