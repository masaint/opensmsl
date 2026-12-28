# OpenSMSL

**Offline hardware parametric EQ for the SMSL SU-1 DSP · Windows 11 x64 · Rust**

[Download the desktop app and CLI](https://github.com/masaint/opensmsl/releases/latest) · [User guide](docs/GUIDE.md) · [Hardware test report](docs/TESTING.md) · [Protocol](PROTOCOL.md)

> **Experimental and unofficial.** This program changes settings on a real DAC. Switching EQ, applying filters or restoring a bank can suddenly increase volume, cause clipping, overwrite settings or damage hearing, speakers and amplifiers. Turn down the physical amplifier, pause playback and back up your settings before making changes. Treat USB reconnects as potentially full volume.

Use entirely at your own risk. You are responsible for deciding whether to use this project, checking compatibility, making backups and managing playback levels. The software is provided as is, without warranty. To the fullest extent permitted by law, the authors, maintainers and contributors accept no liability for damage, loss, injury or expenses arising from its use. See [LICENSE](LICENSE).

OpenSMSL sends HID reports directly to the DAC. The DAC runs the filters and keeps explicitly saved profiles. There is no browser, network service, cloud account, virtual sound device, audio interception or PC equalizer. The application includes no updater, bootloader controls or factory reset. It does not manage Windows volume.

**Supported target** · SMSL SU-1 DSP with VID 152A, PID 85DD, bcdDevice 0815 and HID firmware string `hf87611_v8.1.5_b00`. The original SU-1 is a different product. The tested unit had a modified USB audio descriptor. Stock units with the same identity are expected to work but have not been independently verified. The [separate volume patch research](https://github.com/masaint/su1-dsp-volume) is optional, carries significant bricking risk and is unnecessary for EQ. No firmware binaries are distributed.

## First run

1. Download and extract the Windows ZIP. The binaries are unsigned. Compare the SHA-256 manifest with the files before running. Build locally if you prefer.
2. Close other SMSL editors. Run **OpenSMSL.exe** with the DAC connected. Allow time for signature verification, reading ten slots and a verified backup. No sign-in, browser or administrator rights are required.
3. Choose a user slot. **Live** sends changes after a short idle period. Turn it off to stage a draft. **Apply** sends the draft. Enabling EQ or leaving bypass can raise the level.
4. Wait for readback. **Save to DAC** writes the selected user slot to device memory. Wait for confirmation before closing or disconnecting. Export a local JSON as well.

Local data, diagnostic logs, editable profiles and timestamped bank backups live in `%LOCALAPPDATA%\OpenSMSL`. Keep backups private. Restore from Settings with the amplifier off. Use one editor at a time.

## Features

- Seven read-only factory modes and three writable user slots. Hardware layouts of 8, 16, 24 or 32 bands. Global bypass, individual filter bypass, names and integer post gain.
- Interactive logarithmic response graph with seven filter types, phase, peak estimate, safety margin and optional bass limit. A/B and undo/redo are local editor features.
- Local categories, favourites, snapshots, clipboard and file exchange. Versioned JSON plus a supported subset of Equalizer APO, AutoEQ and REW parametric text.
- Measurement overlays with averaging, smoothing, a tilted target and a bounded, local bell-fit preview. Results are estimates. No microphone capture.
- **opensmsl-cli.exe** for scripts. Start with `opensmsl-cli.exe help`. Every command that changes EQ requires `--apply`.

## Build and test

Install Rust stable for x86_64-pc-windows-msvc and Visual Studio Build Tools with Desktop development with C++ and the Windows SDK. A modern OpenGL-capable graphics driver is required by the desktop renderer. From the repository root in PowerShell, run

~~~powershell
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo test --workspace --locked --release
cargo build --workspace --locked --release
~~~

The two executables are under `target\release`. Cargo needs dependencies for the first build. After fetching them, add `--offline`. Running the binaries requires no Rust installation or network. The tests use an isolated fixture backend and do not write to physical hardware.

The seven crates separate HID transport, wire protocol, authenticated device operations, DSP, presets, GUI and CLI. See [development status](PROGRESS.md) and [changes](CHANGELOG.md). MIT licensed. Third-party dependencies have their own licences. No affiliation with or endorsement by SMSL, XMOS, AKM or Thesycon.

