use crate::{ACC, BASE, DIM, INK, colour};
use dsp::{Model, hz_at, log_at};
use eframe::egui::*;
use protocol::{Band, Kind, Profile};
#[derive(Default)]
pub struct Graph {
    pub selected: usize,
    pub group: Vec<usize>,
    drag: Option<(usize, Pos2, Vec<Band>)>,
    pub phase: bool,
    pub overlay: Vec<(f64, f64)>,
    pub target: f64,
    pub fit: dsp::measurement::Fit,
}
impl Graph {
    pub fn select(&mut self, i: usize) {
        self.selected = i;
        self.group = vec![i];
        self.drag = None
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        p: &mut Profile,
        model: &Model,
        range: f32,
        editable: bool,
        height: f32,
    ) {
        let (outer, res) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click_and_drag());
        let area = outer.shrink2(vec2(45., 27.));
        if area.width() < 80. || area.height() < 60. {
            return;
        }
        let clip = ui.painter_at(outer);
        clip.rect(
            outer,
            7.,
            Color32::from_black_alpha(49),
            Stroke::new(1.0_f32, Color32::from_white_alpha(25)),
            StrokeKind::Inside,
        );
        let paint = clip.with_clip_rect(area);
        let x = |hz: f64| area.left() + log_at(hz) as f32 * area.width();
        let y = |g: f32| area.center().y - g * area.height() / (2. * range);
        let freq = |u: f32| hz_at(((u - area.left()) / area.width()).clamp(0., 1.) as f64) as f32;
        let db = |v: f32| (area.center().y - v) * range * 2. / area.height();
        let label = |pos: Pos2, a: Align2, t: String, c: Color32| {
            clip.text(pos, a, t, FontId::proportional(12.), c);
        };
        for base in [10., 100., 1000., 10000.] {
            for i in 1..10 {
                let f = base * i as f64;
                if !(20.0..=20000.0).contains(&f) {
                    continue;
                }
                let major = matches!(i, 1 | 2 | 5);
                let u = x(f);
                paint.vline(
                    u,
                    area.y_range(),
                    Stroke::new(
                        1.0_f32,
                        Color32::from_white_alpha(if major { 22 } else { 9 }),
                    ),
                );
                if major || i == 3 && area.width() > 1000. {
                    label(
                        pos2(u, area.bottom() + 8.),
                        Align2::CENTER_TOP,
                        if f >= 1000. {
                            format!("{}k", f / 1000.)
                        } else {
                            format!("{f}")
                        },
                        DIM,
                    );
                }
            }
        }
        for j in -4..=4 {
            let value = range * j as f32 / 4.;
            let v = y(value);
            paint.hline(
                area.x_range(),
                v,
                Stroke::new(
                    1.0_f32,
                    Color32::from_white_alpha(if j == 0 { 76 } else { 16 }),
                ),
            );
            let t = if value == 0. {
                "0".to_string()
            } else {
                format!("{value:+}")
            };
            label(
                pos2(area.left() - 9., v),
                Align2::RIGHT_CENTER,
                t,
                if j == 0 { INK } else { DIM },
            );
            if self.phase && j % 2 == 0 {
                label(
                    pos2(area.right() + 7., v),
                    Align2::LEFT_CENTER,
                    format!("{}°", 45 * j),
                    DIM,
                )
            }
        }
        let n = (area.width() as usize).clamp(360, 1600);
        let point = |i: usize| {
            let t = i as f64 / n as f64;
            (area.left() + area.width() * t as f32, hz_at(t))
        };
        if self.overlay.len() > 1 {
            let mut prev = None;
            let mut pred = None;
            for &(hz, level) in &self.overlay {
                let u = x(hz);
                let a = pos2(u, y((level - self.fit.target(self.target, hz)) as f32));
                let b = pos2(
                    u,
                    y((level - self.fit.target(self.target, hz) + model.at(hz).0) as f32),
                );
                if let Some(q) = prev {
                    paint.line_segment([q, a], Stroke::new(1.0_f32, Color32::from_gray(116)));
                }
                if let Some(q) = pred {
                    paint.line_segment(
                        [q, b],
                        Stroke::new(1.5_f32, Color32::from_rgb(243, 183, 103)),
                    );
                }
                prev = Some(a);
                pred = Some(b);
            }
        }
        let mut total = vec![];
        let mut phase = vec![];
        let mut fill = Mesh::default();
        for i in 0..=n {
            let (u, f) = point(i);
            let (g, a) = model.at(f);
            let pt = pos2(u, y(g as f32));
            total.push(pt);
            fill.colored_vertex(pt, Color32::from_rgba_unmultiplied(66, 218, 195, 39));
            fill.colored_vertex(
                pos2(u, y(0.)),
                Color32::from_rgba_unmultiplied(66, 218, 195, 4),
            );
            if i > 0 {
                let k = 2 * i as u32;
                fill.add_triangle(k - 2, k - 1, k);
                fill.add_triangle(k, k - 1, k + 1);
            }
            if self.phase {
                let q = pos2(u, y((a / std::f64::consts::PI) as f32 * range));
                if phase
                    .last()
                    .is_some_and(|v: &Pos2| (q.y - v.y).abs() > area.height() * 0.55)
                {
                    paint.add(Shape::line(
                        std::mem::take(&mut phase),
                        Stroke::new(1.0_f32, Color32::from_rgb(183, 152, 255)),
                    ));
                }
                phase.push(q);
            }
        }
        paint.add(Shape::mesh(fill));
        if phase.len() > 1 {
            paint.add(Shape::line(
                phase,
                Stroke::new(1.0_f32, Color32::from_rgb(183, 152, 255)),
            ));
        }
        for (i, filter) in model.filters.iter().enumerate() {
            if let Some(b) = filter {
                if p.bands[i].gain == 0. && p.bands[i].kind.gain() && i != self.selected {
                    continue;
                }
                let pts = (0..=n)
                    .step_by(2)
                    .map(|j| {
                        let (u, f) = point(j);
                        pos2(u, y(b.at(f, model.fs).0 as f32))
                    })
                    .collect();
                paint.add(Shape::line(
                    pts,
                    Stroke::new(
                        if i == self.selected { 1.8_f32 } else { 1.1_f32 },
                        colour(i).gamma_multiply(if i == self.selected { 0.95 } else { 0.55 }),
                    ),
                ));
            }
        }
        paint.add(Shape::line(total, Stroke::new(2.1_f32, ACC)));
        let node = |b: &Band| {
            pos2(
                x(b.hz as f64),
                y(if b.kind.gain() { b.gain } else { 0. }).clamp(area.top(), area.bottom()),
            )
        };
        let hit = |pt: Pos2| {
            p.bands
                .iter()
                .enumerate()
                .filter(|(i, b)| b.enabled || *i == self.selected)
                .map(|(i, b)| (i, node(b).distance(pt)))
                .filter(|(_, d)| *d < 13.)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|v| v.0)
        };
        let hover = res.hover_pos().and_then(hit);
        let pressed = ui.input(|i| i.pointer.press_origin()).and_then(hit);
        for (i, b) in p.bands.iter().enumerate() {
            if !b.enabled && i != self.selected {
                continue;
            }
            let center = node(b);
            let c = if b.enabled { colour(i) } else { DIM };
            if i == self.selected || self.group.len() > 1 && self.group.contains(&i) {
                clip.circle_stroke(center, 10., Stroke::new(1.6_f32, c));
            }
            clip.circle(
                center,
                if i == self.selected || Some(i) == hover {
                    6.5
                } else {
                    3.5
                },
                if b.enabled { c } else { BASE },
                Stroke::new(1.3_f32, if b.enabled { BASE } else { c }),
            );
        }
        if let Some(pt) = res.hover_pos().filter(|pt| area.contains(*pt)) {
            let f = freq(pt.x);
            paint.vline(
                pt.x,
                area.y_range(),
                Stroke::new(1.0_f32, Color32::from_white_alpha(48)),
            );
            let s = if let Some(i) = hover {
                let b = &p.bands[i];
                format!(
                    "{}   {:.1} Hz   {:+.2} dB   Q {:.2}",
                    i + 1,
                    b.hz,
                    b.gain,
                    b.q
                )
            } else {
                format!("{f:.1} Hz  {:+.2} dB", model.at(f as f64).0)
            };
            label(
                area.left_top() + vec2(5., -17.),
                Align2::LEFT_CENTER,
                s,
                INK,
            );
        }
        if (res.clicked() || res.secondary_clicked() || res.drag_started())
            && let Some(i) = pressed.or(hover)
        {
            if ui.input(|i| i.modifiers.ctrl) && !self.group.contains(&i) {
                self.group.push(i);
                self.selected = i;
            } else if !self.group.contains(&i) || !res.drag_started() {
                self.select(i)
            } else {
                self.selected = i
            }
            if res.drag_started() && editable {
                self.drag = Some((
                    i,
                    ui.input(|i| i.pointer.press_origin()).unwrap(),
                    p.bands.clone(),
                ))
            }
        }
        if !editable {
            return;
        }
        if res.dragged()
            && let Some((i, start, bands)) = &self.drag
            && let Some(pt) = res.interact_pointer_pos()
        {
            let scale = if ui.input(|i| i.modifiers.shift) {
                0.15
            } else {
                1.
            };
            let delta = (pt - *start) * scale;
            for &j in &self.group {
                if j >= bands.len() || j >= p.bands.len() {
                    continue;
                }
                let b = &mut p.bands[j];
                let old = &bands[j];
                b.hz = freq(node(old).x + delta.x);
                b.bw = None;
                if b.kind.gain() {
                    b.gain = (old.gain + db(y(0.) + delta.y)).clamp(-24., 12.)
                }
                if j == *i {
                    b.enabled = true
                }
            }
        }
        if res.drag_stopped() {
            self.drag = None
        }
        if let Some(i) = hover {
            let dy = ui.input(|i| i.raw_scroll_delta.y);
            if dy != 0. {
                let b = &mut p.bands[i];
                b.q = (b.q * (dy * 0.003).exp()).clamp(0.1, 12.);
                b.bw = None;
                self.select(i)
            }
        }
        if res.double_clicked()
            && hover.is_none()
            && let Some(pt) = res.interact_pointer_pos().filter(|p| area.contains(*p))
        {
            let idx = p.bands.iter().position(|b| !b.enabled).or_else(|| {
                p.bands
                    .iter()
                    .position(|b| b.kind == Kind::PK && b.gain == 0.)
            });
            if let Some(i) = idx {
                self.select(i);
                p.bands[i] = Band {
                    gain: db(pt.y).clamp(-24., 12.),
                    enabled: true,
                    ..Band::flat(freq(pt.x))
                }
            }
        }
        res.context_menu(|ui| {
            let i = self.selected;
            let b = &mut p.bands[i];
            ui.strong(format!("Band {}", i + 1));
            if ui
                .button(if b.enabled { "Disable" } else { "Enable" })
                .clicked()
            {
                b.enabled = !b.enabled;
                ui.close();
            }
            if ui.button("Reset band").clicked() {
                *b = Band::flat(b.hz);
                ui.close();
            }
            for k in Kind::ALL {
                if ui.selectable_value(&mut b.kind, k, k.name()).clicked() {
                    if !k.gain() {
                        b.gain = 0.
                    }
                    ui.close();
                }
            }
        });
    }
}
