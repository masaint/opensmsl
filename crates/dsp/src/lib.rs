//! RBJ biquad model. The DAC receives parameters, not these coefficients.
use protocol::{Band, Kind, Profile};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy)]
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 3],
}
impl Biquad {
    pub fn new(b: &Band, fs: f64) -> Option<Self> {
        if !b.enabled || b.validate().is_err() || !fs.is_finite() || 2. * b.hz as f64 >= fs {
            return None;
        }
        let w = TAU * b.hz as f64 / fs;
        let (s, c) = w.sin_cos();
        let a = 10f64.powf(b.gain as f64 / 40.);
        let t = s / (2. * b.q as f64);
        let u = 2. * a.sqrt() * t;
        let p = a + 1.;
        let m = a - 1.;
        let den = [1. + t, -2. * c, 1. - t];
        let (mut num, mut d) = match b.kind {
            Kind::PK => (
                [1. + t * a, -2. * c, 1. - t * a],
                [1. + t / a, -2. * c, 1. - t / a],
            ),
            Kind::LP => ([(1. - c) / 2., 1. - c, (1. - c) / 2.], den),
            Kind::HP => ([(1. + c) / 2., -1. - c, (1. + c) / 2.], den),
            Kind::BP => ([t, 0., -t], den),
            Kind::AP => ([1. - t, -2. * c, 1. + t], den),
            Kind::LS => (
                [
                    a * (p - m * c + u),
                    2. * a * (m - p * c),
                    a * (p - m * c - u),
                ],
                [p + m * c + u, -2. * (m + p * c), p + m * c - u],
            ),
            Kind::HS => (
                [
                    a * (p + m * c + u),
                    -2. * a * (m + p * c),
                    a * (p + m * c - u),
                ],
                [p - m * c + u, 2. * (m - p * c), p - m * c - u],
            ),
        };
        let a0 = d[0];
        for v in num.iter_mut().chain(&mut d) {
            *v /= a0;
        }
        if d[2].abs() >= 1. || 1. + d[2] <= d[1].abs() {
            return None;
        }
        Some(Self { b: num, a: d })
    }
    pub fn at(self, hz: f64, fs: f64) -> (f64, f64) {
        let (s, c) = (-TAU * hz.min(fs * 0.5) / fs).sin_cos();
        let eval = |x: [f64; 3]| {
            (
                x[0] + c * x[1] + (2. * c * c - 1.) * x[2],
                s * (x[1] + 2. * c * x[2]),
            )
        };
        let (r, i) = eval(self.b);
        let (u, v) = eval(self.a);
        (
            10. * ((r * r + i * i).max(1e-30) / (u * u + v * v).max(1e-30)).log10(),
            i.atan2(r) - v.atan2(u),
        )
    }
}
pub fn hz_at(x: f64) -> f64 {
    20. * 1000f64.powf(x)
}
pub fn log_at(hz: f64) -> f64 {
    (hz / 20.).log(1000.)
}
pub struct Model {
    pub fs: f64,
    pub filters: Vec<Option<Biquad>>,
    pub post: f64,
}
impl Model {
    pub fn new(p: &Profile, fs: f64) -> Self {
        Self {
            fs,
            filters: p.bands.iter().map(|b| Biquad::new(b, fs)).collect(),
            post: p.post as f64,
        }
    }
    pub fn at(&self, f: f64) -> (f64, f64) {
        let (mut db, mut phase) = (self.post, 0.);
        for b in self.filters.iter().flatten() {
            let (g, p) = b.at(f, self.fs);
            db += g;
            phase += p
        }
        (db, (phase + PI).rem_euclid(TAU) - PI)
    }
    pub fn peak(&self) -> (f64, f64) {
        let mut best = (0., self.at(0.).0);
        let hi = self.fs * 0.5;
        let grid = |i: usize| hi.powf(i as f64 / 2048.);
        let mut prev = self.at(1.).0;
        let mut left = self.at(0.).0;
        for i in 1..=2048 {
            let f = grid(i);
            let g = self.at(f).0;
            if g > best.1 {
                best = (f, g)
            }
            if i > 1 && prev > left + 1e-9 && prev >= g {
                let (mut l, mut h) = (grid(i - 2), f);
                for _ in 0..14 {
                    let x = (2. * l + h) / 3.;
                    let y = (l + 2. * h) / 3.;
                    if self.at(x).0 > self.at(y).0 {
                        h = y
                    } else {
                        l = x
                    }
                }
                let x = (l + h) / 2.;
                let val = self.at(x).0;
                if val > best.1 {
                    best = (x, val)
                }
            }
            left = prev;
            prev = g;
        }
        best
    }
    pub fn suggestion(&self, margin: f64) -> Option<i32> {
        let x = (self.post - self.peak().1 - margin).floor().min(0.) as i32;
        (x >= -50).then_some(x)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn bell() -> Band {
        Band {
            enabled: true,
            gain: 6.,
            q: 12.,
            ..Band::flat(1345.)
        }
    }
    #[test]
    fn peak() {
        let b = bell();
        let mut p = Profile {
            version: 1,
            name: "test".into(),
            post: -1,
            bands: vec![b.clone(), b],
        };
        let m = Model::new(&p, 48000.);
        assert!((m.peak().1 - 11.).abs() < 0.001);
        assert_eq!(m.suggestion(0.5), Some(-13));
        p.bands[0].enabled = false;
        assert!((Model::new(&p, 48000.).at(1345.).0 - 5.).abs() < 0.001)
    }
    #[test]
    fn properties() {
        let mut b = bell();
        for k in Kind::ALL {
            b.kind = k;
            assert!(Biquad::new(&b, 2000.).is_none());
            let f = Biquad::new(&b, 44100.).unwrap();
            for x in [0., 20., 1345., 20000., 22050.] {
                let (db, p) = f.at(x, 44100.);
                assert!(db.is_finite() && p.is_finite());
                if k == Kind::AP {
                    assert!(db.abs() < 1e-5)
                }
            }
        }
        b.kind = Kind::LS;
        assert!((Biquad::new(&b, 48000.).unwrap().at(0., 48000.).0 - 6.).abs() < 0.001);
    }
}
pub mod measurement;
