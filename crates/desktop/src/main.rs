#![windows_subsystem = "windows"]
mod fluent;
mod graph;
mod panels;
mod simple;
mod worker;
use dsp::Model;
use eframe::egui::*;
use presets::{Entry, History, Library};
use protocol::{Band, Bank, Kind, Profile};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use worker::{Event, Op, Worker};
const ACC: Color32 = Color32::from_rgb(78, 226, 194);
const BASE: Color32 = Color32::from_rgb(15, 20, 26);
const BG: Color32 = Color32::TRANSPARENT;
const CARD: Color32 = Color32::from_rgba_premultiplied(13, 13, 13, 13);
const BORDER: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
const INK: Color32 = Color32::from_rgb(248, 249, 250);
const DIM: Color32 = Color32::from_rgb(190, 194, 201);
const WARN: Color32 = Color32::from_rgb(255, 204, 122);
fn colour(i: usize) -> Color32 {
    let h = (0.49 + i as f32 * 0.095) % 1.;
    ecolor::Hsva::new(h, 0.52, 0.97, 1.).into()
}
fn small(t: impl Into<String>) -> RichText {
    RichText::new(t).size(13.).color(DIM)
}
fn btn(ui: &mut Ui, t: &str) -> Response {
    ui.add(
        Button::new(RichText::new(t).size(13.))
            .min_size(vec2(0., 30.))
            .corner_radius(4),
    )
}
fn primary(ui: &mut Ui, t: &str) -> Response {
    ui.add(
        Button::new(RichText::new(t).color(BASE).strong())
            .fill(ACC)
            .min_size(vec2(0., 32.))
            .corner_radius(4),
    )
}
fn card() -> Frame {
    Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(7)
        .inner_margin(13)
}
fn file() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("EQ", &["json", "txt", "peq", "cfg"])
}
fn lib_path() -> PathBuf {
    device::storage().join("library.json")
}
struct App {
    acrylic: bool,
    levels: simple::Levels,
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
    simple: bool,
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
        let mut app = Self::init(
            ctx,
            worker::start(ctx.clone()),
            Library::load(&lib_path()),
            std::fs::read_to_string(device::storage().join("view.txt"))
                .is_ok_and(|s| s.trim() == "simple"),
        );
        app.acrylic = fluent::backdrop(cc);
        app.levels = simple::Levels::load(device::storage().join("simple-levels.json"));
        app
    }
    fn init(ctx: &Context, io: Worker, loaded: anyhow::Result<Library>, simple: bool) -> Self {
        fluent::theme(ctx);
        let lib_error = loaded.is_err();
        let problem = loaded
            .as_ref()
            .err()
            .map(|e| format!("Library locked to prevent overwrite: {e}"))
            .unwrap_or_default();
        Self {
            acrylic: false,
            levels: Default::default(),
            io,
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
            simple,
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
            Op::Edit(_) | Op::Tone(..) => "Writing live",
            Op::Flat(_) => "Backing up and resetting this slot",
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
                Event::CacheError => {
                    self.notice =
                        "Could not update preset cache. Next launch may take longer.".into()
                }
                Event::Checked(b) => {
                    if self.original.is_none() {
                        self.original = Some(b.clone());
                    }
                    self.reference = b.slots.clone();
                    self.bank = Some(b);
                    // Do not overwrite a draft created while the other slots loaded.
                    if self.busy.is_none() {
                        self.status = "In sync".into();
                    }
                }
                Event::Ready(b, cached) => {
                    self.pending = None;
                    self.verified = true;
                    self.busy = None;
                    if self.unsynced()
                        && let Some(p) = self.edit.clone()
                    {
                        self.add_local(p, "Recovered");
                        self.notice = "Previous unsent draft saved to Library".into()
                    }
                    if !cached && self.original.is_none() {
                        self.original = Some(b.clone())
                    }
                    self.reference = b.slots.clone();
                    self.reset_view(b.current().clone());
                    self.bank = Some(b);
                    self.status = if cached {
                        "Active preset verified · Checking remaining user slots"
                    } else {
                        "In sync"
                    }
                    .into();
                }
                Event::Ack(b, s) => {
                    let op = self.busy.take();
                    let m = b.active as usize;
                    match op {
                        Some(Op::Tone(_, base)) => {
                            self.edit = Some(b.current().clone());
                            self.levels.update(m, b.current(), base);
                        }
                        Some(Op::Flat(_)) => {
                            self.reset_view(b.current().clone());
                            self.levels.clear(m);
                        }
                        Some(Op::Edit(_)) => self.levels.clear(m),
                        Some(Op::Save) => self.reference[b.active as usize] = b.current().clone(),
                        Some(Op::Select(_)) => self.reset_view(b.current().clone()),
                        Some(Op::Size(_) | Op::Restore(..)) => {
                            self.levels.clear_all();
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
                    self.pending = None;
                    self.busy = None;
                    self.status = s;
                }
                Event::Error(s) => {
                    self.verified = false;
                    self.pending = None;
                    self.busy = None;
                    self.problem = s;
                    self.status = "Read DAC to retry".into();
                }
                Event::External => {
                    self.verified = false;
                    self.pending = None;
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
        if self.auto && !self.simple {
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
 ui.label(RichText::new("\u{e9e9}").size(19.).color(if self.verified{ACC}else{DIM}));
 ui.label(fluent::title("SU-1 DSP",16.));ui.add_space(12.);
 let switch=idle && !self.unsynced() && self.pending.is_none() && self.imported.is_none();
 ui.add_enabled_ui(switch,|ui|{
 for (simple,label) in [(true,"Simple"),(false,"Advanced")] {
 ui.add_space(6.);
 if fluent::tab(ui,label,self.simple==simple).clicked() && self.simple!=simple {
 self.simple=simple;
 self.gesture=None;
 if let Err(e)=std::fs::write(device::storage().join("view.txt"),if simple {"simple"}else{"advanced"}) {
 self.notice=format!("Could not remember the view. {e}");
 }
 }
 }
 }).response.on_disabled_hover_text("Apply or discard pending edits before switching views");
 if self.ports.len()>1 || self.chosen.is_some() {
 ui.add_enabled_ui(idle,|ui|{
 ComboBox::from_id_salt("device").selected_text("SU-1 DSP").width(110.).show_ui(ui,|ui|{
 if self.ports.is_empty(){ui.label("No compatible DAC");}
 for (i,path) in self.ports.clone().into_iter().enumerate(){
 if ui.selectable_label(self.chosen.as_ref()==Some(&path)||self.ports.len()==1,format!("SU-1 DSP · {}",i+1)).on_hover_text(&path).clicked(){
 self.chosen=Some(path.clone());self.original=None;self.send(Op::Pick(path));}}
 });
 });
 }
 ui.add_space(10.);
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
 if fluent::tool(ui,self.history.can_undo(),"\u{e7a7}","Undo   Ctrl+Z").clicked(){self.history(true)}
 if fluent::tool(ui,self.history.can_redo(),"\u{e7a6}","Redo   Ctrl+Y").clicked(){self.history(false)}
 if !self.simple {
 if ui.selectable_label(!self.side_b,"A").clicked()&&self.side_b{self.comparison()}
 if ui.selectable_label(self.side_b,"B").clicked()&&!self.side_b{self.comparison()}
 }
 });
 ui.add_enabled_ui(ready&&!self.unsynced(),|ui|{
 if fluent::power(ui,b.enabled).on_hover_text(if b.enabled {"Bypass the hardware EQ"} else {"Enable the hardware EQ"}).clicked(){
 self.ask(if b.enabled {"Turn EQ off? Removing cuts may raise output. Lower the amplifier first."} else {"Turn EQ on for this slot? Boosts can raise output. Lower the amplifier first."},Op::Enable(!b.enabled))}
 });
 }
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
 if fluent::tool(ui,true,"\u{e713}","Settings").clicked(){self.settings=true}
 ui.add_enabled_ui(edit&&!self.unsynced(),|ui|{if primary(ui,"Save to DAC").on_hover_text("Persist active user slot to flash").clicked(){self.ask("Write the verified active user slot to device memory?",Op::Save)}});
 if idle&&btn(ui,"\u{e72c}   Read DAC").on_hover_text("Read all 10 presets directly from the DAC and rebuild the cache").clicked(){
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
        if self.simple {
            return;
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
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        if self.acrylic {
            [0.012, 0.014, 0.018, 0.38]
        } else {
            [0.115, 0.118, 0.13, 1.]
        }
    }
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
    }
}
impl App {
    fn render(&mut self, ctx: &Context) {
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
                    .fill(Color32::from_white_alpha(5))
                    .inner_margin(Margin::symmetric(16, 0))
                    .stroke(Stroke::new(1.0_f32, BORDER)),
            )
            .show(ctx, |ui| self.toolbar(ui));
        if self.verified && self.bank.as_ref().is_some_and(|b| !b.enabled) {
            TopBottomPanel::top("bypass").exact_height(35.)
            .frame(Frame::new().fill(Color32::from_rgba_unmultiplied(161,103,30,40)).inner_margin(Margin::symmetric(16,0)))
            .show(ctx,|ui|{ui.horizontal_centered(|ui|{
                ui.label(RichText::new("\u{e946}").size(16.).color(WARN));
                ui.label("Bypassed   ·   Enable EQ to hear preset and filter changes.");
                if ui.add_enabled(self.busy.is_none() && !self.unsynced(), Button::new("Enable EQ")).clicked(){
                    self.ask("Turn EQ on for this slot? Boosts can raise output. Lower the amplifier first.",Op::Enable(true));
                }
            });});
        }
        TopBottomPanel::bottom("status")
            .exact_height(36.)
            .frame(
                Frame::new()
                    .fill(Color32::from_black_alpha(35))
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
                                    if self.simple || !self.live {
                                        "Draft only · Apply to hear changes"
                                    } else {
                                        "Pending live changes"
                                    }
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
                                "{}     ·     {} bands     ·     USB",
                                b.firmware, b.count
                            )));
                        } else {
                            ui.label(small("LOCAL LIBRARY    /    USB HID"));
                        }
                    });
                });
            });
        if !self.simple {
            SidePanel::right("library")
                .default_width(245.)
                .width_range(220.0..=330.)
                .resizable(true)
                .frame(
                    Frame::new()
                        .fill(Color32::from_black_alpha(27))
                        .inner_margin(13),
                )
                .show(ctx, |ui| self.library_panel(ui));
        }
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(16))
            .show(ctx, |ui| {
                if let Some(p) = self.edit.clone() {
                    if self.simple {
                        self.simple_editor(ui, p)
                    } else {
                        self.editor(ui, p)
                    }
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
                            } else if self.status.starts_with("First sync"){
                                    ui.label("The first sync normally takes 10–20 seconds. Presets are cached for faster starts.");
                                }else if self.status.starts_with("Checking the active"){
                                    ui.label("Using cached presets and checking your current settings.");
                                }else{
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
            && !self.simple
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
    let opts = window_options();
    eframe::run_native(
        "OpenSMSL · Hardware Equalizer",
        opts,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

fn window_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_transparent(true)
            .with_inner_size([1380., 820.])
            .with_min_inner_size([1160., 690.])
            .with_icon(icon()),
        ..Default::default()
    }
}

#[cfg(test)]
mod ui_tests;
