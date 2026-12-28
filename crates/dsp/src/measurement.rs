//! Offline room-response preview. No audio capture or I/O.
use crate::{Biquad, Model, hz_at};
use protocol::{Band, Profile};
pub type Trace = Vec<(f64, f64)>;

/// Arithmetic average of SPL in dB, interpolated at even log frequency steps.
/// Restrict to the common measured interval. Smooth in fractions of an octave.
pub fn average(traces: &[Trace], octaves: f64) -> Trace {
    if traces.is_empty() || traces.iter().any(|t| t.len() < 2) {
        return vec![];
    }
    let mut avg = vec![];
    for i in 0..=960 {
        let f = hz_at(i as f64 / 960.);
        let mut sum = 0.;
        let mut complete = true;
        for t in traces {
            if f < t[0].0 || f > t.last().unwrap().0 {
                complete = false;
                break;
            }
            let j = t.partition_point(|v| v.0 < f).clamp(1, t.len() - 1);
            let ((x, a), (y, b)) = (t[j - 1], t[j]);
            sum += if x == y {
                b
            } else {
                a + (b - a) * (f / x).ln() / (y / x).ln()
            };
        }
        if complete {
            avg.push((f, sum / traces.len() as f64))
        }
    }
    if octaves <= 0. {
        return avg;
    }
    let half = (octaves * 48.).round() as usize;
    avg.iter()
        .enumerate()
        .map(|(i, (f, _))| {
            let win = &avg[i.saturating_sub(half)..(i + half + 1).min(avg.len())];
            (*f, win.iter().map(|p| p.1).sum::<f64>() / win.len() as f64)
        })
        .collect()
}
pub struct Fit {
    pub low: f64,
    pub high: f64,
    pub cut: f64,
    pub boost: f64,
    pub tilt: f64,
    pub limit: usize,
    pub smooth: f64,
}
impl Default for Fit {
    fn default() -> Self {
        Self {
            low: 30.,
            high: 500.,
            cut: 5.,
            boost: 0.,
            tilt: 0.,
            limit: 5,
            smooth: 1. / 6.,
        }
    }
}
impl Fit {
    pub fn target(&self, reference: f64, f: f64) -> f64 {
        reference + self.tilt * (f / 1000.).log2()
    }
    /// Greedy, bounded bell fit. Only use spare positions and require lower squared error.
    pub fn preview(
        &self,
        src: &Profile,
        trace: &Trace,
        reference: f64,
        fs: f64,
    ) -> Option<Profile> {
        let mut p = src.clone();
        let mut changed = false;
        let points: Trace = trace
            .iter()
            .copied()
            .filter(|v| v.0 >= self.low && v.0 <= self.high)
            .step_by(3)
            .collect();
        if points.len() < 6 {
            return None;
        }
        let mut used: Vec<f64> = vec![];
        for i in (0..src.bands.len())
            .filter(|&i| {
                let b = &src.bands[i];
                !b.enabled || (b.kind == protocol::Kind::PK && b.gain == 0.)
            })
            .take(self.limit)
        {
            let model = Model::new(&p, fs);
            let residual: Vec<f64> = points
                .iter()
                .map(|&(f, db)| db + model.at(f).0 - self.target(reference, f))
                .collect();
            let mut score = residual.iter().map(|v| v * v).sum::<f64>() * 0.998;
            let mut best = None;
            for (j, &(f, _)) in points.iter().enumerate().step_by(2) {
                if used.iter().any(|k| (f / k).log2().abs() < 0.3) {
                    continue;
                }
                let g = (-residual[j]).clamp(-self.cut, self.boost);
                if g.abs() < 0.5 || g > 0. && residual[j] < -6. {
                    continue;
                }
                for q in [0.75, 1.4, 2.5, 4.0, 6.0] {
                    let b = Band {
                        q,
                        gain: g as f32,
                        enabled: true,
                        ..Band::flat(f as f32)
                    };
                    let filt = Biquad::new(&b, fs)?;
                    let mut err = 0.;
                    for ((x, _), r) in points.iter().zip(&residual) {
                        let add = filt.at(*x, fs).0;
                        if *r < -6. && add > 0.5 {
                            err = f64::INFINITY;
                            break;
                        }
                        err += (r + add).powi(2)
                    }
                    if err < score {
                        score = err;
                        best = Some(b)
                    }
                }
            }
            if let Some(b) = best {
                used.push(b.hz as f64);
                p.bands[i] = b;
                changed = true
            } else {
                break;
            }
        }
        changed.then_some(p)
    }
}
#[test]
fn correction() {
    let traces = vec![
        vec![(20., 80.), (100., 86.), (500., 80.)],
        vec![(20., 78.), (100., 84.), (500., 78.)],
    ];
    let v = average(&traces, 1. / 6.);
    let p = Profile {
        version: 1,
        name: "preview".into(),
        post: 0,
        bands: vec![Band::flat(100.); 8],
    };
    let out = Fit::default().preview(&p, &v, 79., 48000.).unwrap();
    assert!(out.bands.iter().any(|b| b.gain < 0.));
    assert!(out.bands.iter().all(|b| b.gain >= -5. && b.gain <= 0.));
    assert!(
        Fit::default()
            .preview(&p, &vec![(20., 60.), (500., 60.)], 79., 48000.)
            .is_none()
    );
}
