use anyhow::{Context, Result, bail, ensure};
use protocol::*;
use std::fs;
fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(std::io::stderr)
        .init();
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let yes = args.iter().any(|v| v == "--apply");
    let save = args.iter().any(|v| v == "--save");
    args.retain(|v| v != "--apply" && v != "--save");
    let a = |i: usize| {
        args.get(i)
            .map(String::as_str)
            .context("Missing argument. Use help.")
    };
    let cmd = a(0).unwrap_or("help");
    if matches!(cmd, "help" | "--help" | "-h") {
        println!(
            "OpenSMSL 0.2.0 | SMSL SU-1 DSP V8.15
Read: list | info | read | export FILE.json | export FILE.txt | backup FILE.json
Local: convert INPUT OUTPUT
Write: select SLOT | enable on|off | count 8|16|24|32 | load FILE
       band NUMBER PK|LS|HS|HP|LP|BP|AP|OFF HZ GAIN_DB Q
       post DB | save | restore BANK.json
All writes require --apply. Optional --save with load, band, post or restore.
Slot and band numbers start at 1. Slots 8–10 are editable. Turn amplifier down.
Close the desktop app first. Restore --save commits user slots to flash."
        );
        return Ok(());
    }
    let read_preset = |path: &str| -> Result<Profile> {
        let (p, w) = presets::import(&fs::read_to_string(path)?, "Imported")?;
        for msg in w {
            eprintln!("Warning: {msg}")
        }
        Ok(p)
    };
    let export = |p: &Profile, path: &str| -> Result<()> {
        let text = if path.to_lowercase().ends_with(".txt") {
            presets::apo(p)?
        } else {
            presets::json(p)?
        };
        new_file(path, &text)
    };
    if cmd == "convert" {
        return export(&read_preset(a(1)?)?, a(2)?);
    }
    let eps = transport::list()?
        .into_iter()
        .filter(|e| e.supported())
        .collect::<Vec<_>>();
    if cmd == "list" {
        for (i, e) in eps.iter().enumerate() {
            println!(
                "{}  {}  152A:85DD  {:04X}  {:04X}:{:02X}",
                i + 1,
                e.product,
                e.revision,
                e.page,
                e.usage
            )
        }
        return Ok(());
    }
    ensure!(eps.len() == 1, "Connect exactly one SMSL SU-1 DSP V8.15");
    let _lock = device::acquire()?;
    let mut dev = device::physical(&eps[0].path)?;
    if cmd == "info" {
        let (m, g, n) = dev.meta(255)?;
        println!(
            "SMSL SU-1 DSP  {}  {} bands  EQ {}  slot {}  {}  post {} dB",
            dev.firmware.clone(),
            dev.count()?,
            dev.enabled()?,
            m + 1,
            n,
            g
        );
        return Ok(());
    }
    if matches!(cmd, "read" | "export") {
        let m = dev.meta(255)?.0;
        let n = dev.count()?;
        let p = dev.read_profile(m, n)?;
        if cmd == "read" {
            println!("{}", presets::json(&p)?);
            return Ok(());
        }
        return export(&p, a(1)?);
    }
    if cmd == "backup" {
        return new_file(a(1)?, &serde_json::to_string_pretty(&dev.read()?)?);
    }
    ensure!(
        yes,
        "No changes made. Lower amplifier volume and pass --apply."
    );
    ensure!(
        !save || matches!(cmd, "load" | "post" | "band" | "restore"),
        "Invalid --save for this command"
    );
    if cmd == "restore" {
        let b: Bank = serde_json::from_slice(&fs::read(a(1)?)?)?;
        dev.restore(&b, save)?;
        println!("Verified bank restoration");
        return Ok(());
    }
    let bank = dev.read()?;
    let path = device::backup(&device::storage().join("backups"), &bank)?;
    eprintln!("Backup {}", path.display());
    dev.check(&bank)?;
    let m = bank.active;
    match cmd {
        "select" => {
            let slot: u8 = a(1)?.parse()?;
            ensure!((1..=10).contains(&slot), "Slot 1–10");
            dev.select(slot - 1)?
        }
        "enable" => dev.enable(match a(1)? {
            "on" => true,
            "off" => false,
            _ => bail!("Expected on or off"),
        })?,
        "count" => {
            let n = a(1)?.parse()?;
            dev.resize(n)?;
            println!("Read back {} bands. Recheck every slot.", dev.count()?);
        }
        "post" | "load" | "band" | "save" => {
            ensure!(m >= bank.factory, "Choose user slot 8, 9 or 10 first");
            let mut p = bank.current().clone();
            match cmd {
                "load" => p = presets::fit(read_preset(a(1)?)?, bank.count as usize)?,
                "post" => p.post = a(1)?.parse()?,
                "band" => {
                    let idx: usize = a(1)?.parse()?;
                    ensure!((1..=p.bands.len()).contains(&idx), "Invalid band number");
                    let b = &mut p.bands[idx - 1];
                    b.enabled = a(2)? != "OFF";
                    if b.enabled {
                        b.kind = serde_json::from_value(serde_json::json!(a(2)?))?;
                    }
                    b.hz = a(3)?.parse()?;
                    b.gain = a(4)?.parse()?;
                    b.q = a(5)?.parse()?;
                    b.bw = None;
                }
                _ => {}
            }
            dev.apply(m, bank.current(), &p, bank.count)?;
            if save || cmd == "save" {
                dev.save_checked(m, &p, bank.count)?;
                println!("Save acknowledged")
            }
        }
        _ => bail!("Unknown command. Use help."),
    }
    println!("Hardware readback verified");
    Ok(())
}
fn new_file(path: &str, s: &str) -> Result<()> {
    use std::io::Write;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .context("Select a new file path")?;
    file.write_all(s.as_bytes())?;
    Ok(())
}
