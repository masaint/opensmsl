use anyhow::{Context, Result, bail, ensure};
use protocol::{Band, Kind, Profile};
use serde::{Deserialize, Serialize};
use std::{fmt::Write, fs, path::Path};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub profile: Profile,
    pub category: String,
    pub favorite: bool,
}
impl Entry {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            category: "Local".into(),
            favorite: false,
        }
    }
}
#[derive(Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Library {
    pub entries: Vec<Entry>,
}
impl Library {
    pub fn load(path: &Path) -> Result<Self> {
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let all: Self = serde_json::from_slice(&fs::read(path)?)?;
        for e in &all.entries {
            e.profile.validate()?
        }
        Ok(all)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        for e in &self.entries {
            e.profile.validate()?
        }
        if let Some(d) = path.parent() {
            fs::create_dir_all(d)?
        }
        let t = path.with_extension("tmp");
        fs::write(&t, serde_json::to_vec_pretty(self)?)?;
        ensure!(Self::load(&t)? == *self, "Library check failed");
        if path.exists() {
            fs::copy(path, path.with_extension("previous.json"))?;
        }
        fs::rename(t, path)?;
        Ok(())
    }
}
#[derive(Default)]
pub struct History {
    past: Vec<Profile>,
    future: Vec<Profile>,
}
impl History {
    pub fn push(&mut self, v: Profile) {
        if self.past.last() != Some(&v) {
            if self.past.len() >= 128 {
                self.past.remove(0);
            }
            self.past.push(v)
        }
        self.future.clear()
    }
    pub fn undo(&mut self, p: &mut Profile) {
        if let Some(x) = self.past.pop() {
            self.future.push(std::mem::replace(p, x))
        }
    }
    pub fn redo(&mut self, p: &mut Profile) {
        if let Some(x) = self.future.pop() {
            self.past.push(std::mem::replace(p, x))
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}
pub fn fit(mut p: Profile, n: usize) -> Result<Profile> {
    p.validate()?;
    ensure!(
        p.bands.len() <= n,
        "{} filters exceed {n} slots. Change band count first.",
        p.bands.len()
    );
    while p.bands.len() < n {
        p.bands.push(Band::flat(
            20. * 1000f32.powf(p.bands.len() as f32 / (n - 1) as f32),
        ))
    }
    p.validate()?;
    Ok(p)
}
pub fn json(p: &Profile) -> Result<String> {
    p.validate()?;
    Ok(serde_json::to_string_pretty(p)?)
}
pub fn apo(p: &Profile) -> Result<String> {
    p.validate()?;
    let mut s = format!("Preamp: {} dB\n", p.post);
    for (i, b) in p.bands.iter().enumerate() {
        let k = match b.kind {
            Kind::LS => "LSC",
            Kind::HS => "HSC",
            Kind::HP => "HPQ",
            Kind::LP => "LPQ",
            Kind::PK => "PK",
            Kind::BP => "BP",
            Kind::AP => "AP",
        };
        write!(
            s,
            "Filter {}: {} {} Fc {} Hz",
            i + 1,
            if b.enabled { "ON" } else { "OFF" },
            k,
            b.hz
        )?;
        if b.kind.gain() {
            write!(s, " Gain {} dB", b.gain)?;
        }
        writeln!(s, " Q {}", b.q)?;
    }
    Ok(s)
}
fn number(s: &str) -> Result<f32> {
    let x: f32 = s.replace(',', ".").parse()?;
    ensure!(x.is_finite(), "Nonfinite value");
    Ok(x)
}
pub fn import(s: &str, name: &str) -> Result<(Profile, Vec<String>)> {
    let s = s.trim_start_matches('\u{feff}').trim();
    if s.starts_with('{') {
        let p: Profile = serde_json::from_str(s)?;
        p.validate()?;
        return Ok((p, vec![]));
    }
    let mut bands = vec![];
    let mut post = None;
    let mut warnings = vec![];
    for (idx, line) in s.lines().enumerate() {
        let t = line.split('#').next().unwrap().trim().to_ascii_uppercase();
        if t.is_empty() || t.starts_with('*') {
            continue;
        }
        let words = t.split_whitespace().collect::<Vec<_>>();
        let field = |key: &str| -> Result<f32> {
            let v = words
                .iter()
                .position(|w| w.trim_end_matches(':') == key)
                .and_then(|i| words.get(i + 1))
                .with_context(|| format!("Missing {key} at line {}", idx + 1))?;
            number(v)
        };
        if t.starts_with("PREAMP:") {
            ensure!(post.is_none(), "Multiple preamps");
            let g = field("PREAMP")?;
            ensure!((-50.0..=0.).contains(&g), "Unsupported preamp {g}");
            if g.fract() != 0. {
                warnings.push(format!("Post gain {g} rounded down to {} dB", g.floor()))
            }
            post = Some(g.floor() as i32);
            continue;
        }
        if t.starts_with("FILTER SETTINGS")
            || t.starts_with("ROOM EQ WIZARD")
            || t.starts_with("EQUALISER:")
            || t.starts_with("EQUALIZER:")
            || t.starts_with("NOTES:")
            || t.starts_with("DATED:")
            || t.starts_with("NAME:")
            || t.starts_with("REW V")
            || t.starts_with("MEASUREMENT:")
        {
            continue;
        }
        ensure!(
            t.starts_with("FILTER ") || t.starts_with("FILTER:"),
            "Unsupported directive at line {}: {line}",
            idx + 1
        );
        let a = words
            .iter()
            .position(|x| *x == "ON" || *x == "OFF")
            .context("Missing filter switch")?;
        let code = *words.get(a + 1).context("Missing type")?;
        let enabled = words[a] == "ON";
        let kind = match code {
            "NONE" if !enabled => {
                warnings.push(format!("Empty REW slot at line {} omitted", idx + 1));
                continue;
            }
            "PK" | "PEQ" | "P" => Kind::PK,
            "LS" | "LSC" | "LSQ" => Kind::LS,
            "HS" | "HSC" | "HSQ" => Kind::HS,
            "LP" | "LPQ" => Kind::LP,
            "HP" | "HPQ" => Kind::HP,
            "BP" => Kind::BP,
            "AP" => Kind::AP,
            _ => bail!("Unsupported filter {code} at line {}", idx + 1),
        };
        ensure!(
            !words
                .iter()
                .any(|w| w.starts_with("BW") || *w == "SLOPE" || *w == "OCT" || *w == "DB/OCT"),
            "Expected Q format at line {}",
            idx + 1
        );
        let hz = field("FC")?;
        let gain = if kind.gain() || words.contains(&"GAIN") {
            field("GAIN")?
        } else {
            0.
        };
        ensure!(kind.gain() || gain == 0., "Gain unsupported for {code}");
        let q = if !words.contains(&"Q") && matches!(code, "LP" | "HP" | "LS" | "HS") {
            warnings.push(format!("Assuming Q 0.7071 for {code}"));
            std::f32::consts::FRAC_1_SQRT_2
        } else {
            field("Q")?
        };
        bands.push(Band {
            kind,
            hz,
            gain,
            q,
            enabled,
            bw: None,
        });
    }
    let p = Profile {
        version: 1,
        name: name.into(),
        post: post.unwrap_or(0),
        bands,
    };
    p.validate()?;
    Ok((p, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    const EX: &str = "Preamp: -3 dB\nFilter 1: ON PK Fc 500 Hz Gain -1 dB Q 1.5\nFilter 2: OFF HSC Fc 9000 Hz Gain -2 dB Q 0.7";
    #[test]
    fn roundtrip() {
        let (p, _) = import(EX, "Demo").unwrap();
        assert_eq!(import(&json(&p).unwrap(), "").unwrap().0, p);
        assert_eq!(import(&apo(&p).unwrap(), "Demo").unwrap().0, p);
        assert_eq!(fit(p, 32).unwrap().bands.len(), 32)
    }
    #[test]
    fn reject() {
        for bad in [
            "",
            "{}",
            "Filter 1: ON NO Fc 30 Hz Q 1",
            "Channel: L",
            "Filter 1: ON PK Fc 10 Hz Gain 14 dB Q 1",
        ] {
            assert!(import(bad, "BAD").is_err())
        }
    }
    #[test]
    fn history() {
        let (mut p, _) = import(EX, "Demo").unwrap();
        let mut h = History::default();
        h.push(p.clone());
        p.post = -5;
        h.undo(&mut p);
        assert_eq!(p.post, -3);
        h.redo(&mut p);
        assert_eq!(p.post, -5)
    }
}
