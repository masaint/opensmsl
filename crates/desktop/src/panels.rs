use super::*;
use anyhow::{Result, ensure};
impl App {
    pub(super) fn editor(&mut self, ui: &mut Ui, mut p: Profile) {
        let can_edit =
            self.writable() && (self.busy.is_none() || matches!(self.busy, Some(Op::Edit(_))));
        let selected = self.graph.selected.min(p.bands.len() - 1);
        let model = Model::new(&p, self.fs);
        let peak = match &self.cache {
            Some((a, f, v)) if *a == p && *f == self.fs => *v,
            _ => {
                let v = model.peak();
                self.cache = Some((p.clone(), self.fs, v));
                v
            }
        };
        let suggestion = (p.post as f64 - peak.1 - self.margin + 1e-7)
            .floor()
            .min(0.) as i32;
        let is_factory = self.bank.as_ref().is_some_and(|b| b.active < b.factory);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Response").strong().size(21.));
            ui.label(small(format!("MODEL   /   {} kHz", self.fs / 1000.)));
            if self.bank.as_ref().is_some_and(|b| !b.enabled) {
                ui.label(RichText::new("Bypassed").color(WARN));
            }
            if !self.verified {
                ui.label("Offline preview");
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("range")
                    .selected_text(format!("±{} dB", self.range))
                    .width(78.)
                    .show_ui(ui, |ui| {
                        for r in [6., 12., 18., 24., 36., 48.] {
                            ui.selectable_value(&mut self.range, r, format!("±{r} dB"));
                        }
                    });
                ui.toggle_value(&mut self.graph.phase, "Phase");
                if btn(ui, "Overlay").clicked() {
                    self.measurement = true
                }
                ui.label(
                    RichText::new(format!("Peak  {:+.1} dB", peak.1)).color(if peak.1 > 0.05 {
                        WARN
                    } else {
                        ACC
                    }),
                )
                .on_hover_text(format!(
                    "Estimated at {:.0} Hz including post gain. Positive peaks may clip.",
                    peak.0
                ));
            });
        });
        let h = (ui.available_height() - 178.).max(196.);
        self.graph.show(ui, &mut p, &model, self.range, can_edit, h);
        ui.horizontal(|ui| {
            let w = ((ui.available_width() - 3. * (p.bands.len() - 1) as f32)
                / p.bands.len() as f32)
                .floor();
            ui.spacing_mut().button_padding.x = 2.;
            ui.spacing_mut().interact_size.x = 12.;
            ui.spacing_mut().item_spacing.x = 3.;
            for (i, b) in p.bands.iter().enumerate() {
                let on = self.graph.selected == i;
                let c = if b.enabled || on { colour(i) } else { DIM };
                let r = ui.add_sized(
                    [w.min(62.), 27.],
                    Button::new(RichText::new((i + 1).to_string()).size(12.).color(if on {
                        BASE
                    } else {
                        c
                    }))
                    .fill(if on { c } else { CARD })
                    .corner_radius(5),
                );
                if r.on_hover_text(format!(
                    "{}   {:.1} Hz   {:+.2} dB",
                    b.kind.name(),
                    b.hz,
                    b.gain
                ))
                .clicked()
                {
                    self.graph.select(i)
                }
            }
        });
        let i = self.graph.selected.min(p.bands.len() - 1);
        let n = p.bands.len();
        let b = &mut p.bands[i];
        card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.x = ((ui.available_width() - 660.) / 10.).clamp(6., 37.);
            ui.spacing_mut().interact_size.y = 32.;
            ui.add_enabled_ui(can_edit, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!("BAND  {:02}", i + 1))
                                .color(colour(i))
                                .strong()
                                .size(12.),
                        );
                        let on = b.enabled;
                        ui.toggle_value(&mut b.enabled, if on { "On" } else { "Off" });
                    });
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.label(small("FILTER"));
                        ComboBox::from_id_salt("filter")
                            .width(106.)
                            .selected_text(b.kind.name())
                            .show_ui(ui, |ui| {
                                for kind in Kind::ALL {
                                    if ui
                                        .selectable_value(&mut b.kind, kind, kind.name())
                                        .clicked()
                                        && !kind.gain()
                                    {
                                        b.gain = 0.;
                                    }
                                }
                            });
                    });
                    ui.vertical(|ui| {
                        ui.label(small("FREQUENCY"));
                        let r = ui.add(
                            DragValue::new(&mut b.hz)
                                .range(20.0..=20000.)
                                .speed(1.)
                                .max_decimals(2)
                                .suffix(" Hz"),
                        );
                        if r.changed() {
                            b.bw = None
                        }
                    });
                    ui.vertical(|ui| {
                        ui.label(small("GAIN"));
                        ui.add_enabled(
                            b.kind.gain(),
                            DragValue::new(&mut b.gain)
                                .range(-24.0..=12.)
                                .speed(0.05)
                                .fixed_decimals(2)
                                .suffix(" dB"),
                        );
                    });
                    ui.vertical(|ui| {
                        ui.label(small("Q FACTOR"));
                        if ui
                            .add(
                                DragValue::new(&mut b.q)
                                    .range(0.1..=12.)
                                    .speed(0.01)
                                    .max_decimals(3)
                                    .min_decimals(2),
                            )
                            .changed()
                        {
                            b.bw = None
                        }
                    });
                    ui.vertical(|ui| {
                        ui.label(small("WIDTH"));
                        ui.label(RichText::new(format!("{:.1} Hz", b.width())).color(DIM));
                    });
                    if ui
                        .button("Reset")
                        .on_hover_text("Reset selected filter")
                        .clicked()
                    {
                        *b = Band::flat(dsp::hz_at(i as f64 / (n - 1).max(1) as f64) as f32)
                    }
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.label(small("POST GAIN"));
                        ui.add(
                            DragValue::new(&mut p.post)
                                .range(-50..=0)
                                .suffix(" dB")
                                .speed(0.1),
                        );
                    });
                });
            });
        });
        ui.horizontal(|ui|{
 if is_factory{ui.label(RichText::new("Factory · read only").color(DIM));}
 else{
 ui.add_enabled_ui(can_edit,|ui|{
 if ui.toggle_value(&mut self.live,"Live").on_hover_text("Send verified edits after 155 ms idle").changed()&&self.live{self.last_edit=Instant::now()}
 if !self.live&&ui.add_enabled(self.unsynced(),Button::new("Apply")).clicked(){
 if self.bass&&p.bands.iter().any(|b|b.enabled&&b.hz<150.&&b.gain>6.){self.problem="Bass limit active".into()}else{self.send(Op::Edit(p.clone()))}
 }
 if ui.add_enabled(self.dirty(),Button::new("Revert")).clicked()&&let Some(b)=&self.bank{p=self.reference[b.active as usize].clone();}
 if ui.button("Rename slot").clicked(){self.rename=Some((usize::MAX,p.name.clone(),String::new()))}
 });
 }
 if self.unsynced(){ui.label(RichText::new("Pending").color(WARN));}
 else if self.dirty(){ui.label(RichText::new("Unsaved").color(WARN));}
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
 if suggestion>=-50{
 ui.add_enabled_ui(can_edit,|ui|{
 if ui.button(format!("Set {suggestion} dB")).on_hover_text("Estimated headroom, includes safety margin").clicked(){p.post=suggestion}
 if ui.checkbox(&mut self.auto,"Auto cut").on_hover_text("Only reduces post gain on edits. Cannot prevent internal clipping.").changed()&&self.auto{p.post=p.post.min(suggestion)}
 });
 }else{ui.label(RichText::new("Beyond gain range").color(WARN));}
 if peak.1>0.05{ui.label(RichText::new("Clip risk").color(WARN));}
 });
 });
        if can_edit && self.edit.as_ref() != Some(&p) && selected < p.bands.len() {
            self.change(p)
        }
    }
    fn import_text(&mut self, s: &str, name: &str) {
        match presets::import(s, name) {
            Ok((p, w)) => {
                let msg = w.join("\n");
                self.imported = Some((p, msg));
            }
            Err(e) => self.problem = format!("Import: {e:#}"),
        }
    }
    pub(super) fn library_panel(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.heading("Library");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .toggle_value(&mut self.favs, "★")
                    .on_hover_text("Favourites")
                    .clicked()
                {
                    self.notice.clear();
                }
            });
        });
        ui.add(
            TextEdit::singleline(&mut self.query)
                .desired_width(f32::INFINITY)
                .hint_text("Search names or categories"),
        );
        ui.horizontal(|ui| {
            if btn(ui, "Import").clicked()
                && let Some(path) = file().pick_file()
            {
                match std::fs::read_to_string(&path) {
                    Ok(s) => self.import_text(
                        &s,
                        path.file_stem()
                            .unwrap_or_default()
                            .to_str()
                            .unwrap_or("Imported"),
                    ),
                    Err(e) => self.problem = e.to_string(),
                }
            }
            if btn(ui, "Paste").clicked() {
                match arboard::Clipboard::new().and_then(|mut a| a.get_text()) {
                    Ok(t) => self.import_text(&t, "Clipboard"),
                    Err(e) => self.problem = e.to_string(),
                }
            }
        });
        ui.separator();
        if let Some(b) = &self.bank {
            ui.label(small("ON DEVICE"));
            let enabled = self.verified && self.busy.is_none() && !self.unsynced();
            let active = b.active;
            let slots = b
                .slots
                .iter()
                .skip(7)
                .map(|p| p.name.clone())
                .collect::<Vec<_>>();
            for (i, name) in slots.into_iter().enumerate() {
                let m = 7 + i as u8;
                let checked = m == active;
                let label = format!("{}    {}", i + 1, name);
                if ui
                    .add_enabled(
                        enabled,
                        Button::new(RichText::new(label).color(if checked { ACC } else { INK }))
                            .fill(if checked {
                                Color32::from_rgb(35, 63, 65)
                            } else {
                                CARD
                            })
                            .min_size(vec2(ui.available_width(), 30.)),
                    )
                    .clicked()
                    && !checked
                {
                    if self.dirty() || self.bank.as_ref().unwrap().enabled {
                        self.ask(
                            "Switch slot? This can change playback and discard unsaved settings.",
                            Op::Select(m),
                        )
                    } else {
                        self.send(Op::Select(m))
                    }
                }
            }
            ui.separator();
        }
        ui.horizontal(|ui| {
            ui.label(small("LOCAL PROFILES"));
            if self.removed.is_some() && ui.small_button("Undo delete").clicked() {
                self.library.entries.insert(0, self.removed.take().unwrap());
                self.store();
            }
        });
        let h = (ui.available_height() - 133.).max(70.);
        ScrollArea::vertical()
            .max_height(h)
            .min_scrolled_height(h)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.library.entries.is_empty() {
                    ui.add_space(7.);
                    ui.label(
                        RichText::new("Store a snapshot or import filters.")
                            .color(DIM)
                            .size(13.),
                    );
                }
                for i in 0..self.library.entries.len() {
                    let e = self.library.entries[i].clone();
                    let p = &e.profile;
                    if self.favs && !e.favorite
                        || !format!("{} {}", p.name, e.category)
                            .to_lowercase()
                            .contains(&self.query.to_lowercase())
                    {
                        continue;
                    }
                    let mut delete = false;
                    ui.horizontal(|ui| {
                        if ui
                            .small_button(if e.favorite { "★" } else { "☆" })
                            .clicked()
                        {
                            self.library.entries[i].favorite = !e.favorite;
                            self.store();
                        }
                        let r = ui.add_sized(
                            [ui.available_width() - 37., 27.],
                            Button::new(&p.name).truncate().frame(false),
                        );
                        if r.clicked() {
                            self.imported = Some((p.clone(), String::new()))
                        }
                        ui.menu_button("...", |ui| {
                            if ui.button("Rename / category").clicked() {
                                self.rename = Some((i, p.name.clone(), e.category.clone()));
                                ui.close()
                            }
                            if ui.button("Duplicate").clicked() {
                                let mut copy = e.clone();
                                copy.profile.name.push_str(" copy");
                                self.library.entries.push(copy);
                                self.store();
                                ui.close()
                            }
                            if ui.button("Delete").clicked() {
                                delete = true;
                                ui.close()
                            }
                        });
                    });
                    ui.label(
                        RichText::new(format!(
                            "       {}    ·    {} bands",
                            e.category,
                            p.bands.len()
                        ))
                        .color(DIM)
                        .size(11.),
                    );
                    if delete {
                        self.removed = Some(self.library.entries.remove(i));
                        self.store();
                        break;
                    }
                }
            });
        ui.separator();
        ui.add_enabled_ui(self.edit.is_some(), |ui| {
            if ui
                .add_sized(
                    [ui.available_width(), 30.],
                    Button::new("+  Store snapshot"),
                )
                .clicked()
            {
                let p = self.edit.clone().unwrap();
                self.add_local(p, "Local");
                self.rename = Some((
                    0,
                    self.library.entries[0].profile.name.clone(),
                    "Local".into(),
                ));
            }
            ui.horizontal(|ui| {
                if btn(ui, "Export").clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("OpenSMSL JSON", &["json"])
                        .add_filter("APO text", &["txt"])
                        .set_file_name("profile.json")
                        .save_file()
                {
                    let p = self.edit.as_ref().unwrap();
                    let r = if path
                        .extension()
                        .is_some_and(|x| x.eq_ignore_ascii_case("txt"))
                    {
                        presets::apo(p)
                    } else {
                        presets::json(p)
                    };
                    if let Err(e) = r.and_then(|s| Ok(std::fs::write(path, s)?)) {
                        self.problem = e.to_string()
                    } else {
                        self.notice = "Exported".into()
                    }
                }
                ui.menu_button("Copy", |ui| {
                    for txt in [false, true] {
                        if ui.button(if txt { "APO text" } else { "JSON" }).clicked() {
                            let p = self.edit.as_ref().unwrap();
                            let r = if txt {
                                presets::apo(p)
                            } else {
                                presets::json(p)
                            };
                            if let Err(e) =
                                r.and_then(|s| Ok(arboard::Clipboard::new()?.set_text(s)?))
                            {
                                self.problem = e.to_string()
                            } else {
                                self.notice = "Copied profile".into()
                            }
                            ui.close()
                        }
                    }
                });
            });
        });
    }

    pub(super) fn dialogs(&mut self, ctx: &Context) {
        if let Some((txt, op)) = self.pending.clone() {
            Modal::new(Id::new("confirm")).show(ctx, |ui| {
                ui.set_width(390.);
                ui.heading("Confirm change");
                ui.label(txt);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.pending = None
                    }
                    if primary(ui, "Continue").clicked() {
                        self.pending = None;
                        self.send(op);
                    }
                });
            });
        }
        if let Some((i, mut name, mut cat)) = self.rename.clone() {
            Modal::new(Id::new("rename")).show(ctx, |ui| {
                ui.set_width(315.);
                ui.heading("Profile details");
                ui.label("Name");
                ui.text_edit_singleline(&mut name);
                if i != usize::MAX {
                    ui.label("Category");
                    ui.text_edit_singleline(&mut cat);
                } else {
                    ui.label("Device limit · 16 UTF-8 bytes");
                }
                self.rename = Some((i, name.clone(), cat.clone()));
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.rename = None
                    }
                    if ui
                        .add_enabled(
                            !name.trim().is_empty() && (i != usize::MAX || name.len() <= 16),
                            Button::new("Update"),
                        )
                        .clicked()
                    {
                        if i == usize::MAX && self.writable() {
                            let mut p = self.edit.clone().unwrap();
                            p.name = name;
                            self.change(p)
                        } else if let Some(e) = self.library.entries.get_mut(i) {
                            e.profile.name = name;
                            e.category = cat;
                            self.store()
                        }
                        self.rename = None;
                    }
                });
            });
        }
        if let Some((p, msg)) = self.imported.clone() {
            Modal::new(Id::new("profile")).show(ctx,|ui|{
 ui.set_width(390.);ui.heading(&p.name);ui.label(format!("{} filters   /   Post gain {} dB   /   Estimated peak {:+.1} dB",p.bands.len(),p.post,Model::new(&p,self.fs).peak().1));
 if !msg.is_empty(){ui.colored_label(WARN,msg);}
 let n=self.bank.as_ref().map(|b|b.count as usize).unwrap_or_default();
 if self.verified{
 ui.label("Load replaces the current user filters and post gain. The slot name stays unchanged. Live mode sends changes immediately.");
 if n>p.bands.len(){ui.label(format!("{} extra positions will be disabled.",n-p.bands.len()));}
 if n<p.bands.len(){ui.colored_label(WARN,"Choose a larger device layout first.");}
 if !self.writable(){ui.label("Choose a user slot for hardware edits.");}
 }
 ui.horizontal_wrapped(|ui|{
 if ui.button("Close").clicked(){self.imported=None}
 if ui.button("Save locally").clicked(){self.add_local(p.clone(),"Imported");self.imported=None}
 if self.bank.is_none()&&ui.button("Preview").clicked(){self.reset_view(p.clone());self.imported=None}
 if ui.add_enabled(self.writable()&&self.busy.is_none()&&p.bands.len()<=n,Button::new("Load filters")).clicked(){
 match presets::fit(p,n){Ok(mut q)=>{q.name=self.edit.as_ref().unwrap().name.clone();self.change(q)},Err(e)=>self.problem=e.to_string()}
 self.imported=None;}
 });
 });
        }
        let mut open = self.settings;
        Window::new("Settings").open(&mut open).resizable(false).collapsible(false).default_width(440.).show(ctx,|ui|{
 ui.label(small("DEVICE    /    USB HID"));
 if let Some(b)=&self.bank{ui.label(format!("{}     ·     152A:85DD     ·     {} slots",b.firmware,b.slots.len()));}
 ui.label("Hardware band count affects all user slots. Bypass first.");
 let can=self.verified&&self.busy.is_none()&&!self.unsynced();
 ui.add_enabled_ui(can&&self.bank.as_ref().is_some_and(|b|!b.enabled),|ui|{
 ui.horizontal(|ui|{for n in [8,16,24,32]{
 let sel=self.bank.as_ref().is_some_and(|b|b.count==n);
 if ui.selectable_label(sel,format!("{n} bands")).clicked()&&!sel{
 self.ask("Switch layouts across all slots? The DAC may recall different filters. A backup is made first. No filters are automatically redistributed.",Op::Size(n))}
 }});
 });
 ui.separator();ui.label(small("RESPONSE MODEL"));
 ui.horizontal(|ui|{
 ui.label("Sample rate");
 ComboBox::from_id_salt("rate").selected_text(format!("{} Hz",self.fs)).show_ui(ui,|ui|{for f in [44100.,48000.,88200.,96000.,176400.,192000.,352800.,384000.]{ui.selectable_value(&mut self.fs,f,format!("{f} Hz"));}});
 });
 ui.label("RBJ biquads at the selected rate. Actual internal rate, processing order and coefficient precision are unknown.");
 ui.add(Slider::new(&mut self.margin,0.0..=6.).step_by(0.5).text("Safety margin (dB)"));
 ui.checkbox(&mut self.bass,"Block live boosts above +6 dB below 150 Hz");
 ui.label("Auto cut estimates post gain. It cannot guarantee protection against clipping or sudden level changes.");
 ui.separator();ui.label(small("BACKUPS"));
 if ui.button("Open local data folder").clicked(){let _=std::process::Command::new("explorer.exe").arg(device::storage()).spawn();}
 ui.checkbox(&mut self.save_restore,"Also save restored user slots to device memory");
 ui.add_enabled_ui(can,|ui|{
 if ui.button("Restore bank from JSON…").clicked()&&let Some(path)=rfd::FileDialog::new().set_directory(device::storage().join("backups")).add_filter("Bank",&["json"]).pick_file(){
 self.ask("Replace all user slots, mode, layout and bypass from backup? Pause playback and turn off the amplifier.",Op::Restore(path,self.save_restore));}
 if ui.button("Restore first connection this session").clicked()&&let Some(b)=&self.original{
 match device::backup(&device::storage().join("backups"),b){Ok(path)=>self.ask("Restore the session's original hardware bank? Switch off the amplifier first.",Op::Restore(path,self.save_restore)),Err(e)=>self.problem=e.to_string()}
 }
 });
 if ui.add(Slider::new(&mut self.zoom,0.8..=1.4).step_by(0.05).text("UI scale")).drag_stopped(){ctx.set_zoom_factor(self.zoom)}
 });
        self.settings = open;
        let mut visible = self.measurement;
        Window::new("Measurement overlay").open(&mut visible).resizable(false).show(ctx,|ui|{
 ui.set_width(410.);
 ui.label("Load REW text or CSV with Hz and dB columns. Grey is measured deviation from target. Amber is the model prediction.");
 ui.horizontal(|ui|{
 if ui.button("Add traces").clicked()&&let Some(paths)=rfd::FileDialog::new().add_filter("Measurement",&["txt","csv","frd"]).pick_files(){
 for path in paths{match measurement(path){Ok(t)=>self.traces.push(t),Err(e)=>self.problem=e.to_string()}}
 self.graph.overlay=dsp::measurement::average(&self.traces,self.graph.fit.smooth);
 if !self.graph.overlay.is_empty(){self.graph.target=self.graph.overlay.iter().map(|x|x.1).sum::<f64>()/self.graph.overlay.len()as f64}
 else{self.problem="No common frequency interval".into();}
 }
 ui.label(format!("{} traces",self.traces.len()));
 if ui.button("Clear").clicked(){self.traces.clear();self.graph.overlay.clear();}
 });
 let fit=&mut self.graph.fit;
 ui.horizontal(|ui|{
 ui.label("Target at 1 kHz");ui.add(DragValue::new(&mut self.graph.target).speed(0.1).suffix(" dB"));
 ui.add(DragValue::new(&mut fit.tilt).range(-3.0..=3.).speed(0.05).suffix(" dB/oct"));
 });
 if ui.add(Slider::new(&mut fit.smooth,0.0..=1.0).text("Smoothing · octaves")).changed(){self.graph.overlay=dsp::measurement::average(&self.traces,fit.smooth);}
 ui.separator();ui.label(small("OPTIONAL BELL FIT   /   EMPTY OR FLAT BANDS"));
 ui.horizontal(|ui|{
 ui.add(DragValue::new(&mut fit.low).range(20.0..=19999.).prefix("From ").suffix(" Hz"));
 ui.add(DragValue::new(&mut fit.high).range(21.0..=20000.).prefix("To ").suffix(" Hz"));
 ui.add(DragValue::new(&mut fit.limit).range(1..=12).suffix(" bands"));
 });
 ui.add(Slider::new(&mut fit.cut,0.0..=12.).text("Max cut per filter · dB"));
 ui.add(Slider::new(&mut fit.boost,0.0..=3.).text("Max boost per filter · dB"));
 ui.label("Preview turns Live off. Check peak level and filters before applying.");
 if ui.add_enabled(self.writable()&&self.busy.is_none()&&!self.graph.overlay.is_empty(),Button::new("Preview fit locally")).clicked(){
 let profile=self.graph.fit.preview(self.edit.as_ref().unwrap(),&self.graph.overlay,self.graph.target,self.fs);
 if let Some(p)=profile{self.live=false;self.change(p);self.notice="Preview only · use Apply or Undo".into()}
 else{self.problem="No improving fit. Check range and available bands.".into()}
 }
 });
        self.measurement = visible;
    }
}
fn measurement(path: PathBuf) -> Result<Vec<(f64, f64)>> {
    let text = std::fs::read_to_string(path)?;
    let mut out = vec![];
    for line in text.lines() {
        let mut fields = line
            .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .filter(|x| !x.is_empty());
        if let (Some(Ok(h)), Some(Ok(db))) = (
            fields.next().map(str::parse::<f64>),
            fields.next().map(str::parse::<f64>),
        ) && (20.0..=20000.).contains(&h)
            && db.is_finite()
        {
            out.push((h, db))
        }
    }
    ensure!(out.len() >= 2, "Expected at least two rows of Hz and dB");
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out)
}
