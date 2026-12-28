//! Five controls over the existing bank. Changing views never reconfigures the DAC.
use super::*;

const TONES: [(&str, f32); 5] = [
    ("Bass", 100.),
    ("Warmth", 250.),
    ("Midrange", 1000.),
    ("Presence", 3000.),
    ("Treble", 10000.),
];

fn matches_tone(b: &Band, hz: f32) -> bool {
    b.enabled && b.kind == Kind::PK && b.hz == hz && b.q == 1. && b.gain.abs() <= 6.
}
fn neutral(b: &Band) -> bool {
    b.gain == 0. && (!b.enabled || b.kind == Kind::PK)
}

// Reserve existing controls first, including ones set to zero. Never reuse a
// disabled band with stored gain or an active crossover, shelf or custom cut.
fn slots(p: &Profile) -> [Option<usize>; 5] {
    let mut result = TONES.map(|(_, hz)| p.bands.iter().position(|b| matches_tone(b, hz)));
    for (i, (_, hz)) in TONES.iter().enumerate() {
        if result[i].is_some() {
            continue;
        }
        result[i] = p
            .bands
            .iter()
            .enumerate()
            .filter(|(j, b)| neutral(b) && !result.contains(&Some(*j)))
            .min_by(|(_, a), (_, b)| (a.hz / hz).ln().abs().total_cmp(&(b.hz / hz).ln().abs()))
            .map(|(j, _)| j);
    }
    result
}

fn adjust(p: &mut Profile, tone: usize, gain: f32) {
    if let Some(i) = slots(p)[tone] {
        p.bands[i] = Band {
            kind: Kind::PK,
            hz: TONES[tone].1,
            q: 1.,
            gain: gain.clamp(-6., 6.),
            enabled: true,
            bw: None,
        };
    }
}

// The device stores the combined post gain. Track just our automatic part,
// bound to the full verified slot so a changed profile keeps its own level.
type Records = [Option<(Profile, i32)>; 10];

#[derive(Default)]
pub(super) struct Levels {
    path: Option<PathBuf>,
    saved: Records,
}
impl Levels {
    pub(super) fn load(path: PathBuf) -> Self {
        let saved = std::fs::read(&path)
            .ok()
            .and_then(|s| serde_json::from_slice(&s).ok())
            .unwrap_or_default();
        Self {
            path: Some(path),
            saved,
        }
    }
    fn store(&self) {
        if let Some(path) = &self.path
            && let Ok(data) = serde_json::to_vec(&self.saved)
            && let Err(e) = std::fs::write(path, data)
        {
            tracing::warn!("Could not save Simple gain history: {e}");
        }
    }
    pub(super) fn update(&mut self, slot: usize, p: &Profile, base: i32) {
        self.saved[slot] = (p.post < base).then(|| (p.clone(), base));
        self.store();
    }
    pub(super) fn clear(&mut self, slot: usize) {
        if self.saved[slot].take().is_some() {
            self.store();
        }
    }
    pub(super) fn clear_all(&mut self) {
        self.saved = Default::default();
        self.store();
    }
    fn baseline(&self, slot: usize, actual: &Profile) -> i32 {
        self.saved[slot]
            .as_ref()
            .filter(|(known, base)| known.same(actual) && (actual.post..=0).contains(base))
            .map_or(actual.post, |(_, base)| *base)
    }
}

fn with_headroom(mut p: Profile, fs: f64, base: i32) -> Option<Profile> {
    // Recompute from the level before Simple's first adjustment. Post gain is
    // integral. Ignore floating-point noise at exact integer peaks.
    p.post = 0;
    let peak = Model::new(&p, fs).peak().1;
    p.post = base.min(-((peak - 1e-5).max(0.).ceil() as i32));
    (-50..=0).contains(&p.post).then_some(p)
}

fn flat_slot(p: &Profile) -> Profile {
    let mut flat = p.clone();
    flat.post = 0;
    let n = p.bands.len();
    if n == 32
        && let Ok(template) =
            serde_json::from_str::<Profile>(include_str!("../../../fixtures/flat.json"))
    {
        flat.bands = template.bands;
        return flat;
    }
    for (i, b) in flat.bands.iter_mut().enumerate() {
        *b = Band {
            enabled: true,
            kind: Kind::PK,
            gain: 0.,
            hz: (20. * 1000_f32.powf(i as f32 / (n - 1) as f32))
                .round()
                .min(20000.),
            q: 1.4,
            bw: None,
        };
    }
    flat
}

impl App {
    pub(super) fn simple_editor(&mut self, ui: &mut Ui, mut p: Profile) {
        let map = slots(&p);
        let custom = p
            .bands
            .iter()
            .enumerate()
            .filter(|(j, b)| b.enabled && !neutral(b) && !map.contains(&Some(*j)))
            .count();
        let can = self.writable() && self.busy.is_none();
        let factory = self.bank.as_ref().is_some_and(|b| b.active < b.factory);
        let width = ui.available_width().min(960.);
        let start = (ui.available_width() - width) / 2.;
        ScrollArea::vertical().show(ui,|ui|{
            ui.add_space(((ui.available_height()-545.)*0.32).clamp(8.,90.));
            ui.horizontal_top(|ui|{
                ui.add_space(start.max(0.));
                ui.vertical(|ui|{
                    ui.set_width(width-12.);
                    ui.horizontal(|ui|{
                        ui.label(fluent::title("Tone controls",26.));
                        ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                            ui.label(small(if factory {"READ ONLY"} else if self.unsynced() {"DRAFT"} else if self.dirty() {"UNSAVED"} else {"SU-1 DSP"}));
                        });
                    });
                    if !self.verified {
                        ui.colored_label(WARN,"Offline preview. Reconnect or use Read DAC.");
                    } else if factory {
                        ui.colored_label(WARN,"Factory preset. Choose a User slot at the top to adjust tone.");
                    } else if map.contains(&None) {
                        ui.colored_label(WARN,"Some controls need a free band. Choose a flat user slot or edit in Advanced.");
                    } else {
                        ui.label("Adjust the sliders, then Apply to audition. Save to DAC keeps the result on the device.");
                    }
                    if custom>0 {
                        ui.colored_label(WARN,format!("This slot also has {custom} active filters. They stay in place. View them in Advanced."));
                    }
                    ui.add_space(8.);
                    card().show(ui,|ui|{
                        ui.set_width(width-40.);
                        for (i,(name,hz)) in TONES.iter().enumerate() {
                            let index=map[i];
                            let tint=colour([0,2,4,6,8][i]);
                            let mut gain=index.map_or(0.,|j|p.bands[j].gain);
                            ui.allocate_ui_with_layout(vec2(ui.available_width(),46.),Layout::left_to_right(Align::Center),|ui|{
                                ui.allocate_ui_with_layout(vec2(130.,42.),Layout::top_down(Align::Min),|ui|{
                                    ui.set_min_width(120.);ui.spacing_mut().item_spacing.y=0.;
                                    ui.label(fluent::title(name,16.).color(tint));
                                    ui.label(small(if *hz>=1000. {format!("{} kHz",hz/1000.)}else{format!("{hz} Hz")}));
                                });
                                ui.spacing_mut().slider_width=(ui.available_width()-168.).max(150.);
                                ui.spacing_mut().slider_rail_height=4.;
                                ui.visuals_mut().selection.bg_fill=tint;
                                ui.visuals_mut().widgets.inactive.bg_fill=Color32::from_white_alpha(65);
                                ui.visuals_mut().widgets.hovered.bg_fill=INK;
                                ui.visuals_mut().widgets.active.bg_fill=tint;
                                ui.visuals_mut().widgets.inactive.fg_stroke=Stroke::new(2.0_f32,tint);
                                let response=ui.add_enabled(can && index.is_some(),
                                    Slider::new(&mut gain,-6.0..=6.0).step_by(0.5).show_value(false)
                                    .handle_shape(style::HandleShape::Circle).trailing_fill(true));
                                let reset=response.double_clicked();
                                let r=response.rect;
                                let x=lerp(r.shrink(0.375*r.height()).x_range(),(gain+6.)/12.);
                                if index.is_some(){
                                    let center=pos2(x,r.center().y);
                                    ui.painter().circle_filled(center,10.,Color32::from_rgb(46,46,49));
                                    ui.painter().circle_filled(center,if response.hovered(){7.5}else{6.},tint);
                                }
                                for tick in 0..=12 {
                                    let x=lerp(r.shrink(11.).x_range(),tick as f32/12.);
                                    let y=r.center().y+12.;
                                    ui.painter().vline(x,y..=y+if tick==6{6.}else{3.},Stroke::new(1.0_f32,if tick==6{tint}else{Color32::from_white_alpha(88)}));
                                }
                                if reset {gain=0.;}
                                ui.add_sized([80.,28.],Label::new(RichText::new(if index.is_some(){format!("{gain:+.1} dB")}else{"In use".into()}).monospace().color(if gain==0.{DIM}else{tint})));
                                let button=ui.add_enabled(can && index.is_some() && gain!=0.,Button::new("Zero"));
                                if can && (response.changed() || reset || button.clicked()) {
                                    adjust(&mut p,i,if button.clicked(){0.}else{gain});
                                }
                            });
                            if i+1<TONES.len(){ui.separator();}
                        }
                    });
                    if can && self.edit.as_ref()!=Some(&p){self.change(p.clone())}
                    ui.add_space(8.);
                    let (current,base)=self.bank.as_ref().map_or((p.post,p.post),|b|
                        (b.current().post,self.levels.baseline(b.active as usize,b.current())));
                    let staged=with_headroom(p.clone(),self.fs,base);
                    let blocked=self.bass && p.bands.iter().any(|b|b.enabled && b.hz<150. && b.gain>6.);
                    ui.horizontal(|ui|{
                        ui.add_enabled_ui(can && self.unsynced() && staged.is_some() && !blocked,|ui|{
                            if primary(ui,"  Apply  ").clicked() && let Some(q)=staged.clone(){
                                let delta=q.post-current;
                                if !(-4..=0).contains(&delta) {
                                    let message=format!("Post gain will change from {current} to {} dB ({delta:+} dB). All active filters count, including those in Advanced. Lower amplifier volume before continuing.",q.post);
                                    self.ask(&message,Op::Tone(q,base));
                                }else{
                                    self.send(Op::Tone(q,base));
                                }
                            }
                        });
                        if ui.add_enabled(can && self.unsynced(),Button::new("Discard draft")).clicked()
                            && let Some(b)=&self.bank { self.change(b.current().clone()); }
                        if ui.add_enabled(can && !factory,Button::new("Zero five sliders")).clicked(){
                            for (i,idx) in map.iter().enumerate(){
                                if let Some(j)=idx && p.bands[*j].gain!=0. {adjust(&mut p,i,0.)}
                            }
                            self.change(p.clone());
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                            if blocked {ui.colored_label(WARN,"Bass limit exceeded. Check Advanced.");}
                            else if let Some(q)=staged{
                                if q.post!=current && self.unsynced(){
                                    ui.colored_label(WARN,format!("Post gain  {current} → {} dB on Apply",q.post));
                                }else{
                                    ui.label(format!("Post gain  {current} dB"));
                                }
                            }else{ui.colored_label(WARN,"Too much boost. Reduce gains in Advanced.");}
                        });
                    });
                    ui.add_space(5.);
                    ui.horizontal(|ui|{
                        if ui.add_enabled(can,Button::new("Reset slot to flat")).clicked(){
                            self.ask("Reset every filter in the selected user slot and set post gain to 0 dB? This can greatly increase volume. Pause playback and lower the amplifier first. A local backup will be made. Save to DAC is separate.",Op::Flat(flat_slot(&p)));
                        }
                        ui.label(RichText::new("Zero affects the five sliders. Flat clears all filters in this slot and restores 0 dB.").color(DIM));
                    });
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flat() -> Profile {
        serde_json::from_str(include_str!("../../../fixtures/flat.json")).unwrap()
    }
    #[test]
    fn layout_is_local_and_reopens_at_every_size() {
        for n in [8, 16, 24, 32] {
            let mut p = flat();
            p.bands.truncate(n);
            let original = p.clone();
            let reserved = slots(&p);
            assert_eq!(p, original);
            for i in [4, 0, 2, 3, 1] {
                adjust(&mut p, i, i as f32 - 2.5);
            }
            let read: Profile = serde_json::from_str(&presets::json(&p).unwrap()).unwrap();
            assert_eq!(slots(&read), reserved);
            assert_eq!(read.bands.len(), n);
            assert_eq!(p.name, original.name);
            for (j, b) in read.bands.iter().enumerate() {
                if !reserved.contains(&Some(j)) {
                    assert_eq!(b, &original.bands[j]);
                }
            }
        }
    }
    #[test]
    fn protects_advanced_filters_when_full() {
        let mut p = flat();
        p.bands.truncate(8);
        for b in &mut p.bands {
            b.gain = -3.;
        }
        p.bands[0].enabled = false;
        p.bands[1].kind = Kind::HP;
        p.bands[1].gain = 0.;
        let original = p.clone();
        assert_eq!(slots(&p), [None; 5]);
        for i in 0..5 {
            adjust(&mut p, i, 2.);
        }
        assert_eq!(p, original);
    }
    #[test]
    fn draft_has_bounded_boost_and_respects_manual_gain() {
        let mut p = flat();
        assert_eq!(with_headroom(p.clone(), 48000., 0).unwrap().post, 0);
        for i in 0..5 {
            adjust(&mut p, i, 12.);
        }
        let mut q = with_headroom(p, 48000., 0).unwrap();
        assert!(q.bands.iter().all(|b| b.gain <= 6.));
        assert!(Model::new(&q, 48000.).peak().1 <= 1e-5);
        q.post = -24;
        assert_eq!(with_headroom(q, 48000., -24).unwrap().post, -24);
    }

    #[test]
    fn headroom_tracks_current_boost_and_recovers_after_reload() {
        let mut levels = Levels::default();
        let mut p = flat();
        for (gain, expected) in [
            (0.5, -1),
            (2., -2),
            (5.5, -6),
            (4., -4),
            (1., -1),
            (0., 0),
            (-3., 0),
        ] {
            let base = levels.baseline(7, &p);
            assert_eq!(base, 0);
            adjust(&mut p, 0, gain);
            p = with_headroom(p, 48000., base).unwrap();
            assert_eq!(p.post, expected);
            levels.update(7, &p, base);
            levels.saved =
                serde_json::from_slice(&serde_json::to_vec(&levels.saved).unwrap()).unwrap();
            assert_eq!(levels.baseline(8, &p), expected);
        }
    }
    #[test]
    fn respects_original_attenuation_and_unrelated_edits() {
        let mut p = flat();
        p.post = -2;
        let mut levels = Levels::default();
        adjust(&mut p, 3, 6.);
        let mut boosted = with_headroom(p, 44100., -2).unwrap();
        assert_eq!(boosted.post, -6);
        levels.update(7, &boosted, -2);
        let base = levels.baseline(7, &boosted);
        let mut changed = boosted.clone();
        changed.bands[1].gain = -1.;
        assert_eq!(levels.baseline(7, &changed), -6);
        adjust(&mut boosted, 3, 0.);
        assert_eq!(with_headroom(boosted, 44100., base).unwrap().post, -2);
    }
    #[test]
    fn full_reset_clears_hidden_filters_but_keeps_slot_and_layout() {
        for n in [8, 16, 24, 32] {
            let mut p = flat();
            p.bands.truncate(n);
            p.bands[1].kind = Kind::HP;
            p.bands[4].gain = 12.;
            p.post = -20;
            let q = flat_slot(&p);
            assert_eq!(q.bands.len(), n);
            assert_eq!(q.name, p.name);
            q.validate().unwrap();
            assert_eq!(q.post, 0);
            assert!(Model::new(&q, 48000.).peak().1.abs() < 1e-5);
            assert!(slots(&q).iter().all(Option::is_some));
        }
    }
}
