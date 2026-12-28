use anyhow::{Context, Result, ensure};
use device::{Controller, backup, cache::PresetCache, storage};
use eframe::egui;
use protocol::{Bank, Profile};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};
use transport::Usb;
#[derive(Clone, Debug)]
pub enum Op {
    Pick(String),
    Refresh,
    Edit(Profile),
    Tone(Profile, i32),
    Flat(Profile),
    Select(u8),
    Enable(bool),
    Save,
    Size(u8),
    Restore(PathBuf, bool),
}
pub enum Event {
    Ports(Vec<String>),
    Progress(String),
    Offline(String),
    Ready(Bank, bool),
    Checked(Bank),
    CacheError,
    Ack(Bank, String),
    Error(String),
    External,
}
pub struct Worker {
    pub tx: Sender<Op>,
    pub rx: Receiver<Event>,
}
fn cache_for(path: &str, d: &Controller<Usb>) -> PresetCache {
    PresetCache::new(storage().join("cache"), path, &d.firmware)
}

fn remember(cache: &PresetCache, b: &Bank, emit: &impl Fn(Event)) {
    if let Err(e) = cache.store(b) {
        tracing::warn!("Preset cache unavailable: {e}");
        emit(Event::CacheError);
    }
}

fn load(d: &mut Controller<Usb>, path: &str, force: bool, emit: &impl Fn(Event)) -> Result<Bank> {
    let cache = cache_for(path, d);
    let cached = std::cell::Cell::new(false);
    let bank = d.editor_bank(
        &cache,
        force,
        |s| emit(Event::Progress(s)),
        |b| {
            cached.set(true);
            emit(Event::Ready(b.clone(), true));
        },
    )?;
    backup(&storage().join("backups"), &bank)?;
    remember(&cache, &bank, emit);
    if cached.get() {
        emit(Event::Checked(bank.clone()));
    } else {
        emit(Event::Ready(bank.clone(), false));
    }
    Ok(bank)
}
fn perform(
    d: &mut Controller<Usb>,
    b: &mut Bank,
    op: Op,
    emit: &impl Fn(Event),
    cache: &PresetCache,
) -> Result<String> {
    d.check(b)?;
    let m = b.active;
    match op {
        Op::Flat(p) => {
            ensure!(
                m >= b.factory
                    && p.post == 0
                    && p.bands
                        .iter()
                        .all(|band| band.kind == protocol::Kind::PK && band.gain == 0.),
                "Invalid flat reset"
            );
            let before = d.read()?;
            ensure!(
                before.active == m
                    && before.current().same(b.current())
                    && before.enabled == b.enabled,
                "Slot changed. Read DAC before resetting."
            );
            backup(&storage().join("backups"), &before)?;
            d.apply(m, b.current(), &p, b.count)?;
            b.slots[m as usize] = p;
            Ok("Flat slot verified. Save to DAC to keep it.".into())
        }
        Op::Edit(p) | Op::Tone(p, _) => {
            d.apply(m, b.current(), &p, b.count)?;
            b.slots[m as usize] = p;
            Ok("Live verified".into())
        }
        Op::Enable(on) => {
            d.enable(on)?;
            b.enabled = on;
            Ok("EQ verified".into())
        }
        Op::Save => {
            d.save_checked(m, b.current(), b.count)?;
            Ok("Saved to DAC".into())
        }
        Op::Select(n) => {
            d.select(n)?;
            b.active = n;
            b.slots[n as usize] = d.read_profile(n, b.count)?;
            b.enabled = d.enabled()?;
            Ok("Slot verified".into())
        }
        Op::Size(n) => {
            ensure!(!b.enabled, "Bypass EQ before switching band count");
            let current = d.read()?;
            backup(&storage().join("backups"), &current)?;
            d.resize(n)?;
            *b = d.editor_bank(cache, true, |s| emit(Event::Progress(s)), |_| {})?;
            backup(&storage().join("backups"), b)?;
            Ok("Layout verified".into())
        }
        Op::Restore(path, save) => {
            let target: Bank = serde_json::from_slice(&std::fs::read(path)?)?;
            *b = d.restore(&target, save)?;
            Ok(if save { "Bank saved" } else { "Bank restored" }.into())
        }
        _ => anyhow::bail!("Unexpected request"),
    }
}
pub fn start(ctx: egui::Context) -> Worker {
    let (tx, requests) = mpsc::channel();
    let (events, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let emit = |e| {
            let _ = events.send(e);
            ctx.request_repaint();
        };
        let mut chosen = None;
        let mut ports = Vec::new();
        let mut online: Option<(Controller<Usb>, Bank, std::fs::File, String)> = None;
        let mut next = Instant::now();
        let mut poll = 0;
        let mut suspended = false;
        let mut force = false;
        loop {
            match requests.recv_timeout(Duration::from_millis(100)) {
                Err(RecvTimeoutError::Disconnected) => return,
                Ok(Op::Pick(p)) => {
                    force = false;
                    chosen = Some(p);
                    online = None;
                    next = Instant::now();
                    suspended = false;
                }
                Ok(Op::Refresh) => {
                    force = true;
                    online = None;
                    next = Instant::now();
                    suspended = false;
                }
                Ok(op) => {
                    if let Some((dev, bank, _, path)) = &mut online {
                        let cache = cache_for(path, dev);
                        tracing::info!("processing EQ request");
                        match perform(dev, bank, op, &emit, &cache) {
                            Ok(s) => {
                                remember(&cache, bank, &emit);
                                emit(Event::Ack(bank.clone(), s));
                            }
                            Err(e) => {
                                emit(Event::Error(format!("{e:#}")));
                                online = None;
                                suspended = true;
                            }
                        }
                    } else {
                        emit(Event::Error("Disconnected. Edit was not replayed.".into()))
                    }
                }
                _ => {}
            }
            if Instant::now() < next {
                continue;
            }
            next = Instant::now() + Duration::from_millis(1800);
            let fresh = match transport::list() {
                Ok(x) => x
                    .into_iter()
                    .filter(|e| e.supported())
                    .map(|e| e.path)
                    .collect::<Vec<String>>(),
                Err(e) => {
                    online = None;
                    emit(Event::Offline(e.to_string()));
                    continue;
                }
            };
            if fresh != ports {
                ports = fresh;
                emit(Event::Ports(ports.clone()));
                suspended = false
            }
            let path = if let Some(p) = &chosen {
                ports.iter().find(|t| *t == p).cloned()
            } else if ports.len() == 1 {
                Some(ports[0].clone())
            } else {
                None
            };
            let Some(path) = path else {
                online = None;
                emit(Event::Offline(
                    if ports.len() > 1 {
                        "Choose a DAC"
                    } else {
                        "Waiting for SU-1 DSP"
                    }
                    .into(),
                ));
                continue;
            };
            if suspended {
                continue;
            }
            if let Some((dev, b, _, current)) = &mut online {
                if *current != path {
                    online = None;
                    continue;
                }
                let result = (|| -> Result<bool> {
                    let meta = dev.meta(255)?;
                    let i = poll % b.count;
                    poll = poll.wrapping_add(1);
                    Ok(meta.0 != b.active
                        || meta.1 != b.current().post
                        || meta.2 != b.current().name
                        || dev.enabled()? != b.enabled
                        || dev.count()? != b.count
                        || !dev
                            .band(b.active, i)?
                            .equivalent(&b.current().bands[i as usize]))
                })();
                match result {
                    Ok(false) => {}
                    Ok(true) => {
                        suspended = true;
                        online = None;
                        emit(Event::External)
                    }
                    Err(e) => {
                        online = None;
                        emit(Event::Offline(format!("{e:#}")))
                    }
                }
            } else {
                emit(Event::Progress("Verifying DAC signature".into()));
                let r = (|| -> Result<_> {
                    let lock = device::acquire()?;
                    let mut dev = device::physical(&path).context("Opening DAC")?;
                    let bank = load(&mut dev, &path, force, &emit)?;
                    Ok((dev, bank, lock, path))
                })();
                match r {
                    Ok((d, b, l, p)) => {
                        force = false;
                        online = Some((d, b, l, p));
                    }
                    Err(e) => {
                        emit(Event::Offline(format!("{e:#}")));
                        next = Instant::now() + Duration::from_secs(5);
                    }
                }
            }
        }
    });
    Worker { tx, rx }
}
