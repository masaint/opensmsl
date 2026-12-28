use super::*;

#[cfg(windows)]
pub fn backdrop(cc: &eframe::CreationContext<'_>) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attr: u32, value: *const c_void, size: u32) -> i32;
        fn DwmExtendFrameIntoClientArea(hwnd: isize, margins: *const [i32; 4]) -> i32;
    }
    let Ok(handle) = cc.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(w) = handle.as_raw() else {
        return false;
    };
    let hwnd = w.hwnd.get();
    let set = |attr, value: i32| {
        // The creation context owns the live Win32 window for these synchronous calls.
        unsafe { DwmSetWindowAttribute(hwnd, attr, (&value as *const i32).cast(), 4) >= 0 }
    };
    set(20, 1); // DWMWA_USE_IMMERSIVE_DARK_MODE
    if !set(38, 3) {
        return false;
    } // DWMSBT_TRANSIENTWINDOW (Desktop Acrylic)
    // MARGINS is four signed 32-bit fields. -1 extends glass across the client.
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &[-1; 4]) >= 0 }
}
#[cfg(not(windows))]
pub fn backdrop(_: &eframe::CreationContext<'_>) -> bool {
    false
}

pub fn theme(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let base = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("Fonts");
    for (file, name) in [
        ("segoeui.ttf", "Segoe UI"),
        ("SegoeIcons.ttf", "Fluent"),
        ("seguisb.ttf", "Semibold"),
    ] {
        if let Ok(bytes) = std::fs::read(base.join(file)) {
            fonts
                .font_data
                .insert(name.into(), FontData::from_owned(bytes).into());
            if name == "Semibold" {
                let mut list = fonts.families[&FontFamily::Proportional].clone();
                list.insert(0, name.into());
                fonts
                    .families
                    .insert(FontFamily::Name("heading".into()), list);
            } else if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
                if name == "Fluent" {
                    list.push(name.into())
                } else {
                    list.insert(0, name.into())
                }
            }
        }
    }
    let heading = FontFamily::Name("heading".into());
    if !fonts.families.contains_key(&heading) {
        fonts.families.insert(
            heading.clone(),
            fonts.families[&FontFamily::Proportional].clone(),
        );
    }
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::dark();
    let v = &mut style.visuals;
    v.panel_fill = BG;
    v.window_fill = Color32::from_rgb(40, 41, 44);
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.extreme_bg_color = Color32::from_black_alpha(60);
    v.override_text_color = Some(INK);
    v.selection.bg_fill = Color32::from_rgb(34, 91, 84);
    v.selection.stroke = Stroke::new(1.5_f32, ACC);
    for (w, opacity) in [
        (&mut v.widgets.inactive, 17),
        (&mut v.widgets.hovered, 30),
        (&mut v.widgets.active, 43),
        (&mut v.widgets.open, 29),
    ] {
        w.weak_bg_fill = Color32::from_white_alpha(opacity);
        w.bg_fill = Color32::from_gray(70 + opacity);
        w.fg_stroke = Stroke::new(1.4_f32, INK);
        w.bg_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(20));
        w.corner_radius = 4.into();
        w.expansion = 0.;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, DIM);
    style.spacing.item_spacing = vec2(7., 7.);
    style.spacing.button_padding = vec2(10., 4.);
    style.spacing.interact_size.y = 28.;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::new(20., heading));
    ctx.set_style(style);
}

pub fn title(s: &str, size: f32) -> RichText {
    RichText::new(s).font(FontId::new(size, FontFamily::Name("heading".into())))
}

pub fn tab(ui: &mut Ui, label: &str, selected: bool) -> Response {
    let r = ui.add(
        Button::new(title(label, 15.).color(if selected { INK } else { DIM }))
            .frame(false)
            .min_size(vec2(0., 38.)),
    );
    if selected {
        let center = r.rect.center_bottom() - vec2(0., 3.);
        ui.painter()
            .rect_filled(Rect::from_center_size(center, vec2(22., 3.)), 2., ACC);
    }
    r
}
pub fn tool(ui: &mut Ui, enabled: bool, glyph: &str, description: &str) -> Response {
    ui.add_enabled(
        enabled,
        Button::new(RichText::new(glyph).size(16.))
            .frame(false)
            .min_size(vec2(32., 32.)),
    )
    .on_hover_text(description)
}
pub fn power(ui: &mut Ui, on: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(102., 32.), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, 4., CARD);
    }
    ui.painter().text(
        rect.left_center() + vec2(4., 0.),
        Align2::LEFT_CENTER,
        if on { "EQ ON" } else { "EQ OFF" },
        FontId::proportional(14.),
        if on { ACC } else { WARN },
    );
    let center = pos2(rect.right() - 20., rect.center().y);
    let track = Rect::from_center_size(center, vec2(34., 18.));
    ui.painter().rect(
        track,
        10.,
        if on { ACC } else { Color32::TRANSPARENT },
        Stroke::new(1.0_f32, if on { ACC } else { DIM }),
        StrokeKind::Inside,
    );
    ui.painter().circle_filled(
        center + vec2(if on { 8. } else { -8. }, 0.),
        5.5,
        if on { BASE } else { INK },
    );
    response
}
