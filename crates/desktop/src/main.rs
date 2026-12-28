#![windows_subsystem = "windows"]
mod graph;
mod panels;
mod worker;
use dsp::Model;
use eframe::egui::*;
use presets::{Entry, History, Library};
use protocol::{Band, Bank, Kind, Profile};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use worker::{Event, Op, Worker};
const ACC: Color32 = Color32::from_rgb(78, 226, 194);
const BASE: Color32 = Color32::from_rgb(16, 20, 26);
const BG: Color32 = Color32::from_rgb(22, 26, 33);
const CARD: Color32 = Color32::from_rgb(31, 36, 45);
const BORDER: Color32 = Color32::from_rgb(51, 58, 69);
const INK: Color32 = Color32::from_rgb(230, 236, 243);
const DIM: Color32 = Color32::from_rgb(155, 169, 186);
const WARN: Color32 = Color32::from_rgb(255, 177, 104);
fn colour(i: usize) -> Color32 {
    let h = (0.49 + i as f32 * 0.095) % 1.;
    ecolor::Hsva::new(h, 0.52, 0.97, 1.).into()
}
fn small(t: impl Into<String>) -> RichText {
    RichText::new(t).size(11.).strong().color(DIM)
}
fn btn(ui: &mut Ui, t: &str) -> Response {
    ui.add(
        Button::new(RichText::new(t).size(13.))
            .min_size(vec2(0., 30.))
            .corner_radius(6),
    )
}
fn primary(ui: &mut Ui, t: &str) -> Response {
    ui.add(
        Button::new(RichText::new(t).color(BASE).strong())
            .fill(ACC)
            .min_size(vec2(0., 32.))
            .corner_radius(6),
    )
}
fn card() -> Frame {
    Frame::new().fill(CARD).corner_radius(9).inner_margin(13)
}
fn file() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("EQ", &["json", "txt", "peq", "cfg"])
}
fn lib_path() -> PathBuf {
    device::storage().join("library.json")
}
struct App {
    io: Worker,
    ports: Vec<String>,
    chosen: Option<String>,
    bank: Option<Bank>,
    original: Option<Bank>,
    reference: Vec<Profile>,
    edit: Option<Profile>,
    pair: Option<Profile>,
    side_b: bool,
    history: History,
    gesture: Option<Profile>,
    graph: graph::Graph,
    busy: Option<Op>,
    verified: bool,
    status: String,
    problem: String,
    notice: String,
    last_edit: Instant,
    live: bool,
    library: Library,
    lib_error: bool,
    removed: Option<Entry>,
    query: String,
    favs: bool,
    rename: Option<(usize, String, String)>,
    settings: bool,
    fs: f64,
    range: f32,
    margin: f64,
    auto: bool,
    bass: bool,
    pending: Option<(String, Op)>,
    imported: Option<(Profile, String)>,
    measurement: bool,
    traces: Vec<dsp::measurement::Trace>,
    cache: Option<(Profile, f64, (f64, f64))>,
    zoom: f32,
    save_restore: bool,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let mut style = (*ctx.style()).clone();
        style.visuals = Visuals::dark();
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = CARD;
        style.visuals.extreme_bg_color = BASE;
        style.visuals.override_text_color = Some(INK);
        style.visuals.selection.bg_fill = Color32::from_rgb(35, 96, 88);
        style.visuals.selection.stroke = Stroke::new(1.5_f32, ACC);
        style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(43, 50, 61);
        style.visuals.widgets.inactive.bg_fill = BORDER;
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(54, 66, 79);
        style.visuals.widgets.active.weak_bg_fill = Color32::from_rgb(43, 101, 94);
        style.spacing.item_spacing = vec2(7., 7.);
        style.spacing.button_padding = vec2(10., 5.);
        style.spacing.interact_size.y = 27.;
        style
            .text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
        style
            .text_styles
            .insert(TextStyle::Button, FontId::proportional(13.5));
        ctx.set_style(style);
        let loaded = Library::load(&lib_path());
        let lib_error = loaded.is_err();
        let problem = loaded
            .as_ref()
            .err()
            .map(|e| format!("Library locked to prevent overwrite: {e}"))
            .unwrap_or_default();
        Self {
            io: worker::start(ctx.clone()),
            ports: vec![],
            chosen: None,
            bank: None,
            original: None,
            reference: vec![],
            edit: None,
            pair: None,
            side_b: false,
            history: History::default(),
            gesture: None,
            graph: Default::default(),
            busy: None,
            verified: false,
            status: "Discovering USB devices".into(),
            problem,
            notice: String::new(),
            last_edit: Instant::now(),
            live: true,
            library: loaded.unwrap_or_default(),
            lib_error,
            removed: None,
            query: String::new(),
            favs: false,
            rename: None,
            settings: false,
            fs: 48000.,
            range: 24.,
            margin: 1.,
            auto: false,
            bass: false,
            pending: None,
            imported: None,
            measurement: false,
            traces: vec![],
            cache: None,
            zoom: 1.,
            save_restore: false,
        }
    }
    fn reset_view(&mut self, p: Profile) {
        self.history = History::default();
        self.pair = Some(p.clone());
        self.side_b = false;
        self.gesture = None;
        self.graph.select(
            p.bands
                .iter()
                .position(|b| b.enabled && b.gain != 0.)
                .unwrap_or(0),
        );
        self.edit = Some(p);
        self.auto = false;
    }
    fn unsynced(&self) -> bool {
        match (&self.edit, &self.bank) {
            (Some(p), Some(b)) => !p.same(b.current()),
            _ => false,
        }
    }
    fn dirty(&self) -> bool {
        if let (Some(b), Some(p)) = (&self.bank, &self.edit) {
            self.reference
                .get(b.active as usize)
                .is_some_and(|a| !a.same(p))
        } else {
            false
        }
    }
    fn writable(&self) -> bool {
        self.verified && self.bank.as_ref().is_some_and(|b| b.active >= b.factory)
    }
    fn send(&mut self, op: Op) {
        if self.busy.is_some() {
            return;
        }
        if !self.verified && !matches!(op, Op::Refresh | Op::Pick(_)) {
            return;
        }
        self.problem.clear();
        self.notice.clear();
        self.status = match op {
            Op::Save => "Saving and verifying",
            Op::Restore(..) => "Restoring bank",
            Op::Edit(_) => "Writing live",
            _ => "Synchronising",
        }
        .into();
        if self.io.tx.send(op.clone()).is_ok() {
            self.busy = Some(op)
        } else {
            self.problem = "Worker stopped. Reopen the app.".into();
            self.verified = false;
        }
    }
    fn receive(&mut self) {
        while let Ok(event) = self.io.rx.try_recv() {
            match event {
                Event::Progress(s) => self.status = s,
                Event::Ports(p) => self.ports = p,
                Event::Ready(b) => {
                    self.verified = true;
                    self.busy = None;
                    if self.unsynced()
                        && let Some(p) = self.edit.clone()
                    {
                        self.add_local(p, "Recovered");
                        self.notice = "Previous unsent draft saved to Library".into()
                    }
                    if self.original.is_none() {
                        self.original = Some(b.clone())
                    }
                    self.reference = b.slots.clone();
                    self.reset_view(b.current().clone());
                    self.bank = Some(b);
                    self.status = "In sync".into();
                }
                Event::Ack(b, s) => {
                    let op = self.busy.take();
                    match op {
                        Some(Op::Save) => self.reference[b.active as usize] = b.current().clone(),
                        Some(Op::Select(_)) => self.reset_view(b.current().clone()),
                        Some(Op::Size(_) | Op::Restore(..)) => {
                            self.reset_view(b.current().clone());
                            self.reference = b.slots.clone();
                        }
                        _ => {}
                    }
                    self.bank = Some(b);
                    self.status = s;
                }
                Event::Offline(s) => {
                    self.verified = false;
                    self.busy = None;
                    self.status = s;
                }
                Event::Error(s) => {
                    self.verified = false;
                    self.busy = None;
                    self.problem = s;
                    self.status = "Read DAC to retry".into();
                }
                Event::External => {
                    self.verified = false;
                    self.busy = None;
                    self.problem = "Device changed externally. Read DAC to refresh.".into();
                    self.status = "Out of sync".into()
                }
            }
        }
    }
    fn store(&mut self) {
        if self.lib_error {
            self.problem = "Library was unreadable. Export separately.".into();
            return;
        }
        if let Err(e) = self.library.save(&lib_path()) {
            self.problem = e.to_string()
        }
    }
    fn add_local(&mut self, p: Profile, cat: &str) {
        let mut entry = Entry::new(p);
        entry.category = cat.into();
        self.library.entries.insert(0, entry);
        self.store()
    }
    fn ask(&mut self, msg: &str, op: Op) {
        self.pending = Some((msg.into(), op))
    }
    fn change(&mut self, mut p: Profile) {
        if self.auto {
            let m = Model::new(&p, self.fs);
            if let Some(g) = m.suggestion(self.margin) {
                p.post = p.post.min(g)
            } else {
                self.problem = "Insufficient post gain range".into();
                return;
            }
        }
        if let Some(prev) = &self.edit
            && *prev != p
        {
            self.notice.clear();
            self.problem.clear();
            if self.gesture.is_none() {
                self.history.push(prev.clone());
            }
            self.last_edit = Instant::now();
            self.edit = Some(p);
        }
    }
    fn history(&mut self, undo: bool) {
        if !self.writable() {
            return;
        }
        self.gesture = None;
        if let Some(p) = self.edit.as_mut() {
            if undo {
                self.history.undo(p)
            } else {
                self.history.redo(p)
            }
            self.last_edit = Instant::now();
        }
    }
    fn comparison(&mut self) {
        if let (Some(a), Some(b)) = (self.edit.clone(), self.pair.take()) {
            self.pair = Some(a);
            self.side_b = !self.side_b;
            self.change(b);
        }
    }
    fn toolbar(&mut self, ui: &mut Ui) {
        let idle = self.busy.is_none();
        ui.spacing_mut().button_padding.x = 8.;
        let edit = self.writable() && idle;
        let ready = idle && self.verified;
        ui.horizontal_centered(|ui|{
 let (r,_)=ui.allocate_exact_size(vec2(28.,28.),Sense::hover());
 for(i,h)in[4.,9.,13.,7.,3.].iter().enumerate(){let x=r.left()+3.+i as f32*5.;ui.painter().line_segment([pos2(x,r.center().y-h),pos2(x,r.center().y+h)],Stroke::new(2.6_f32,ACC));}
 ui.label(RichText::new("OpenSMSL").strong().size(19.));ui.add_space(4.);
 let (r,_)=ui.allocate_exact_size(Vec2::splat(9.),Sense::hover());ui.painter().circle_filled(r.center(),4.,if self.verified{ACC}else{WARN});
 ui.add_enabled_ui(idle,|ui|{
 ComboBox::from_id_salt("device").selected_text("SU-1 DSP").width(110.).show_ui(ui,|ui|{
 if self.ports.is_empty(){ui.label("No compatible DAC");}
 for (i,path) in self.ports.clone().into_iter().enumerate(){
 if ui.selectable_label(self.chosen.as_ref()==Some(&path)||self.ports.len()==1,format!("SU-1 DSP · {}",i+1)).on_hover_text(&path).clicked(){
 self.chosen=Some(path.clone());self.original=None;self.send(Op::Pick(path));}}
 });
 });
 if let Some(b)=self.bank.clone(){
 ui.add_enabled_ui(ready&&!self.unsynced(),|ui|{
 ComboBox::from_id_salt("slot").selected_text(format!("{}{}",b.current().name,if self.dirty(){" *"}else{""})).width(132.).show_ui(ui,|ui|{
 for(i,p)in b.slots.iter().enumerate(){if i==0||i==7{ui.label(small(if i==0{"FACTORY"}else{"USER"}));}
 if ui.selectable_label(i==b.active as usize,&p.name).clicked()&&i!=b.active as usize{
 let op=Op::Select(i as u8);
 if b.enabled||self.dirty(){self.ask("Switch slot? Output can change. Unsaved live edits may be lost.",op)}else{self.send(op)}
 }}
 });});
 ui.add_enabled_ui(edit,|ui|{
 if ui.add_enabled(self.history.can_undo(),Button::new("Undo")).on_hover_text("Undo · Ctrl Z").clicked(){self.history(true)}
 if ui.add_enabled(self.history.can_redo(),Button::new("Redo")).on_hover_text("Redo · Ctrl Y").clicked(){self.history(false)}
 if ui.selectable_label(!self.side_b,"A").clicked()&&self.side_b{self.comparison()}
 if ui.selectable_label(self.side_b,"B").clicked()&&!self.side_b{self.comparison()}
 });
 ui.add_enabled_ui(ready&&!self.unsynced(),|ui|{
 if ui.add(Button::new(RichText::new(if b.enabled{"EQ on"}else{"Bypass"}).color(if b.enabled{ACC}else{WARN}))).on_hover_text("Toggle hardware EQ").clicked(){
 self.ask("Change hardware bypass? This may raise output. Lower amplifier volume first.",Op::Enable(!b.enabled))}
 });
 }
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
 if btn(ui,"Settings").clicked(){self.settings=true}
 ui.add_enabled_ui(edit&&!self.unsynced(),|ui|{if primary(ui,"Save to DAC").on_hover_text("Persist active user slot to flash").clicked(){self.ask("Write the verified active user slot to device memory?",Op::Save)}});
 if idle&&btn(ui,"Read DAC").on_hover_text("Refresh from the device").clicked(){
 if self.dirty()||self.unsynced(){self.ask("Reload from hardware? The undo history will clear.",Op::Refresh)}else{self.send(Op::Refresh)}
 }
 });
 });
    }
    fn process_keys(&mut self, ctx: &Context) {
        if ctx.wants_keyboard_input()
            || self.settings
            || self.pending.is_some()
            || self.imported.is_some()
            || self.rename.is_some()
        {
            return;
        }
        let key = |k| ctx.input(|i| i.key_pressed(k));
        if ctx.input(|i| i.modifiers.ctrl) {
            if key(Key::Z) {
                self.history(true)
            }
            if key(Key::Y) {
                self.history(false)
            }
        }
        if let Some(mut p) = self.edit.clone() {
            let n = p.bands.len();
            let i = self.graph.selected;
            if key(Key::ArrowLeft) {
                self.graph.select((i + n - 1) % n)
            }
            if key(Key::ArrowRight) {
                self.graph.select((i + 1) % n)
            }
            if self.writable() && key(Key::Delete) {
                for j in &self.graph.group {
                    p.bands[*j].enabled = false
                }
                self.change(p)
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.receive();
        if self.busy.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.notice = "Let the current operation finish before closing.".into();
        }
        self.process_keys(ctx);
        let old = self.edit.clone();
        if self.gesture.is_none() && ctx.input(|i| i.pointer.primary_pressed()) {
            self.gesture = old.clone()
        }
        TopBottomPanel::top("top")
            .exact_height(64.)
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(16, 0))
                    .stroke(Stroke::new(1.0_f32, BORDER)),
            )
            .show(ctx, |ui| self.toolbar(ui));
        TopBottomPanel::bottom("status")
            .exact_height(36.)
            .frame(
                Frame::new()
                    .fill(BASE)
                    .inner_margin(Margin::symmetric(16, 0)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let text = if !self.problem.is_empty() {
                        &self.problem
                    } else if !self.notice.is_empty() && self.busy.is_none() {
                        &self.notice
                    } else {
                        &self.status
                    };
                    let colour = if !self.problem.is_empty() {
                        WARN
                    } else if self.verified {
                        ACC
                    } else {
                        DIM
                    };
                    ui.add(
                        Label::new(
                            RichText::new(
                                if self.unsynced()
                                    && self.verified
                                    && self.busy.is_none()
                                    && self.problem.is_empty()
                                {
                                    "Pending live changes"
                                } else {
                                    text
                                },
                            )
                            .size(13.)
                            .color(colour),
                        )
                        .truncate(),
                    )
                    .on_hover_text(text);
                    if (!self.problem.is_empty() || !self.notice.is_empty())
                        && ui.small_button("×").clicked()
                    {
                        self.problem.clear();
                        self.notice.clear();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(b) = &self.bank {
                            ui.label(small(format!(
                                "{}    /    {} bands    /    USB HID",
                                b.firmware, b.count
                            )));
                        } else {
                            ui.label(small("LOCAL LIBRARY    /    USB HID"));
                        }
                    });
                });
            });
        SidePanel::right("library")
            .default_width(245.)
            .width_range(220.0..=330.)
            .resizable(true)
            .frame(
                Frame::new()
                    .fill(Color32::from_rgb(26, 31, 39))
                    .inner_margin(13),
            )
            .show(ctx, |ui| self.library_panel(ui));
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(16))
            .show(ctx, |ui| {
                if let Some(p) = self.edit.clone() {
                    self.editor(ui, p)
                } else {
                    ui.centered_and_justified(|ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space((ui.available_height() * 0.35).max(0.));
                            ui.label(RichText::new("SU-1 DSP").size(29.).strong());
                            ui.label(RichText::new(&self.status).size(15.).color(ACC));
                            if self.ports.len() == 1 && self.problem.is_empty() {
                                ui.spinner();
                            }
                            if self.ports.is_empty() {
                                ui.label("Connect your DAC or open a profile in the library.");
                            } else {
                                ui.label("Reading hardware settings and preparing a local backup.");
                            }
                        });
                    });
                }
            });
        self.dialogs(ctx);
        if ctx.input(|i| i.pointer.any_released())
            && let Some(p) = self.gesture.take()
            && self.edit.as_ref() != Some(&p)
            && self
                .edit
                .as_ref()
                .is_some_and(|e| e.bands.len() == p.bands.len())
            && (self.busy.is_none() || matches!(self.busy, Some(Op::Edit(_))))
        {
            self.history.push(p)
        }
        if self.verified
            && self.writable()
            && self.live
            && self.busy.is_none()
            && self.unsynced()
            && self.pending.is_none()
        {
            if self.last_edit.elapsed() >= Duration::from_millis(155) {
                let p = self.edit.as_ref().unwrap().clone();
                if let Err(e) = p.validate() {
                    self.problem = e.to_string()
                } else if self.bass
                    && p.bands
                        .iter()
                        .any(|b| b.enabled && b.hz < 150. && b.gain > 6.)
                {
                    self.problem = "Bass limit · lower boosts below 150 Hz to +6 dB or less".into();
                } else {
                    self.send(Op::Edit(p))
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(32))
            }
        }
        if self.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80))
        }
    }
}
fn icon() -> IconData {
    let mut rgba = vec![];
    for y in 0i32..64 {
        for x in 0i32..64 {
            let mark = [8, 17, 24, 14, 6]
                .into_iter()
                .enumerate()
                .any(|(i, h)| (x - 12 - i as i32 * 10).abs() < 3 && (y - 32).abs() < h);
            rgba.extend(if mark {
                [78, 226, 194, 255]
            } else {
                [23, 28, 34, 255]
            });
        }
    }
    IconData {
        rgba,
        width: 64,
        height: 64,
    }
}
fn main() -> eframe::Result {
    let data = device::storage();
    let _ = std::fs::create_dir_all(&data);
    if let Ok(f) = std::fs::File::create(data.join("last-run.log")) {
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_writer(std::sync::Mutex::new(f))
            .try_init();
    }
    let opts = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1380., 820.])
            .with_min_inner_size([1160., 690.])
            .with_icon(icon()),
        ..Default::default()
    };
    eframe::run_native(
        "OpenSMSL · Hardware Equalizer",
        opts,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}
