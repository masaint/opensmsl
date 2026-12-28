use super::*;
use std::collections::HashMap;
use std::sync::mpsc;

fn draw(ctx: &Context, app: &mut App, events: Vec<EventInput>) -> HashMap<String, Rect> {
    let size = vec2(1160., 690.);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events,
        ..Default::default()
    };
    let out = ctx.run(input, |ctx| app.render(ctx));
    let mut labels = HashMap::new();
    for s in out.shapes {
        if let Shape::Text(t) = s.shape {
            let r = t.visual_bounding_rect();
            labels.insert(t.galley.text().trim().to_string(), r);
        }
    }
    labels
}
type EventInput = eframe::egui::Event;
fn click(ctx: &Context, app: &mut App, pos: Pos2) {
    for pressed in [true, false] {
        draw(
            ctx,
            app,
            vec![
                EventInput::PointerMoved(pos),
                EventInput::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
}
#[test]
fn simple_ui_stages_edits_until_apply() {
    let ctx = Context::default();
    let (tx, commands) = mpsc::channel();
    let (events, rx) = mpsc::channel();
    let mut app = App::init(&ctx, Worker { tx, rx }, Ok(Library::default()), true);
    let profile: Profile =
        serde_json::from_str(include_str!("../../../fixtures/flat.json")).unwrap();
    let bank = Bank {
        firmware: "fixture".into(),
        active: 7,
        enabled: false,
        count: 32,
        factory: 7,
        slots: vec![profile; 10],
    };
    events
        .send(worker::Event::Ready(bank.clone(), true))
        .unwrap();
    draw(&ctx, &mut app, vec![]);
    let ui = draw(&ctx, &mut app, vec![]);
    for label in [
        "Simple",
        "Advanced",
        "EQ OFF",
        "Enable EQ",
        "Save to DAC",
        "Bass",
        "Treble",
        "Apply",
        "Discard draft",
        "Zero five sliders",
        "Reset slot to flat",
    ] {
        let r = ui[label];
        assert!(
            r.min.x >= 0. && r.right() < 1160. && r.min.y >= 0. && r.bottom() < 690.,
            "{label} {r:?}"
        );
    }
    let y = (ui["Bass"].center().y + ui["100 Hz"].center().y) * 0.5;
    click(&ctx, &mut app, pos2(430., y));
    assert!(app.unsynced());
    assert!(app.original.is_none());
    let draft = app.edit.clone();
    let mut checked = bank.clone();
    checked.slots[9].post = -3;
    events.send(worker::Event::Checked(checked)).unwrap();
    draw(&ctx, &mut app, vec![]);
    assert_eq!(app.edit, draft);
    assert_eq!(app.original.as_ref().unwrap().slots[9].post, -3);
    assert!(app.unsynced());
    app.last_edit = Instant::now() - Duration::from_secs(1);
    let ui = draw(&ctx, &mut app, vec![]);
    assert!(commands.try_recv().is_err());
    click(&ctx, &mut app, ui["Discard draft"].center());
    assert!(!app.unsynced());
    click(&ctx, &mut app, pos2(430., y));
    click(&ctx, &mut app, ui["Apply"].center());
    let Op::Tone(p, 0) = commands.try_recv().unwrap() else {
        panic!("expected draft")
    };
    assert_eq!(p.bands.len(), 32);
    assert_eq!(p.bands.iter().filter(|b| b.gain < 0.).count(), 1);
    assert!(commands.try_recv().is_err());

    let mut bank = bank;
    bank.slots[7] = p;
    events
        .send(worker::Event::Ack(bank.clone(), "ok".into()))
        .unwrap();
    draw(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, pos2(680., y));
    let ui = draw(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, ui["Apply"].center());
    let Op::Tone(boosted, 0) = commands.try_recv().unwrap() else {
        panic!("expected boost")
    };
    assert!(boosted.post < 0);
    bank.slots[7] = boosted;
    events.send(worker::Event::Ack(bank, "ok".into())).unwrap();
    let ui = draw(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, ui["Zero five sliders"].center());
    let ui = draw(&ctx, &mut app, vec![]);
    assert!(app.unsynced());
    assert!(
        app.edit
            .as_ref()
            .unwrap()
            .bands
            .iter()
            .all(|b| b.gain == 0.)
    );
    click(&ctx, &mut app, ui["Apply"].center());
    assert!(commands.try_recv().is_err());
    assert!(matches!(app.pending,Some((_,Op::Tone(ref p,0))) if p.post==0));
    app.pending = None;
    draw(&ctx, &mut app, vec![]);
    let ui = draw(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, ui["Reset slot to flat"].center());
    assert!(commands.try_recv().is_err());
    assert!(matches!(app.pending,Some((_,Op::Flat(ref p))) if p.post==0));
}
