# OpenSMSL

**Offline hardware parametric EQ for the SMSL SU-1 DSP · Windows 11 x64 · Rust**

[Download the desktop app and CLI](https://github.com/masaint/opensmsl/releases/latest) · [User guide](docs/GUIDE.md) · [Hardware test report](docs/TESTING.md) · [Protocol](PROTOCOL.md)

> **Experimental and unofficial.** This program changes settings on a real DAC. Switching EQ, applying filters or restoring a bank can suddenly increase volume, cause clipping, overwrite settings or damage hearing, speakers and amplifiers. Turn down the physical amplifier, pause playback and back up your settings before making changes. Treat USB reconnects as potentially full volume.

Use entirely at your own risk. You are responsible for deciding whether to use this project, checking compatibility, making backups and managing playback levels. The software is provided as is, without warranty. To the fullest extent permitted by law, the authors, maintainers and contributors accept no liability for damage, loss, injury or expenses arising from its use. See [LICENSE](LICENSE).

OpenSMSL sends HID reports directly to the DAC. The DAC runs the filters and keeps explicitly saved profiles. There is no browser, network service, cloud account, virtual sound device, audio interception or PC equalizer. The application includes no updater, bootloader controls or factory reset. It does not manage Windows volume.

**Supported target** · SMSL SU-1 DSP with VID 152A, PID 85DD, bcdDevice 0815 and HID firmware string `hf87611_v8.1.5_b00`. The original SU-1 is a different product. The tested unit had a modified USB audio descriptor. Stock units with the same identity are expected to work but have not been independently verified. The [separate volume patch research](https://github.com/masaint/su1-dsp-volume) is optional, carries significant bricking risk and is unnecessary for EQ. No firmware binaries are distributed.

## Windows downloads

[Install for my account](https://github.com/masaint/opensmsl/releases/download/v0.2.1/OpenSMSL-0.2.1-Setup-x64.exe) · [Portable ZIP](https://github.com/masaint/opensmsl/releases/download/v0.2.1/OpenSMSL-0.2.1-windows-x64.zip) · [SHA-256 checksums](https://github.com/masaint/opensmsl/releases/download/v0.2.1/SHA256SUMS.txt)

Setup installs the editor, command-line utility, documentation and examples under `%LOCALAPPDATA%\Programs\OpenSMSL`. It adds a Start menu shortcut and an optional desktop shortcut. Close the editor and CLI before upgrading. To uninstall, go to **Settings → Apps → Installed apps → OpenSMSL**. Your library, backups and preferences remain in `%LOCALAPPDATA%\OpenSMSL`. Setup needs no administrator access and adds no startup task or drivers. The ZIP runs from any extracted folder. Both editions use the same local data and device lock.

**Simple** gives you five colour-coded sliders. Adjust a user slot, click **Apply**, then **Save to DAC** if you want to keep it. **Advanced** opens the complete editor and remains the default. Switching views changes only your local preference. An **EQ OFF** banner means the hardware is bypassed, even when the curve changes.

The Windows build uses Desktop Acrylic on supported Windows 11 systems and reads Segoe UI and Fluent icons from Windows. The operating system controls transparency and may show a solid background. If the backdrop API is unavailable, the editor uses an opaque dark background.

## First run

1. Run Setup or extract the Windows ZIP. The binaries are unsigned. Compare the SHA-256 manifest with the files before running. Build locally if you prefer.
2. Close other SMSL editors. Run **OpenSMSL.exe** with the DAC connected. **A 10–20 second first sync is normal.** The editor verifies the DAC, reads all ten presets and makes a local backup. On later starts it checks the active slot first and finishes checking the remaining user slots in the background. **Read DAC** forces a full refresh. No sign-in, browser or administrator rights are required.
3. Choose a user slot. In Advanced, **Live** sends changes after a short idle period. Turn it off to stage a draft. **Apply** sends the draft. Enabling EQ or leaving bypass can raise the level.
4. Wait for readback. **Save to DAC** writes the selected user slot to device memory. Wait for confirmation before closing or disconnecting. Export a local JSON as well.

Local data, diagnostic logs, cached presets, editable profiles and timestamped bank backups live in `%LOCALAPPDATA%\OpenSMSL`. Keep backups private. Restore from Settings with the amplifier off. Use one editor at a time.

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


## Packaging

From the repository root, run the release build above. Use Python 3.11 or later, NSIS 3 with the Modern UI headers and a third-party notices file covering the locked dependencies and fonts. With the published binaries you can find this file in the matching portable ZIP. Recheck licences if dependencies change.

~~~powershell
python installer/package.py --notices path/to/NOTICES.txt --makensis "C:\Program Files (x86)\NSIS\makensis.exe"
~~~

The script stages the allowlisted contents, builds Setup and the portable ZIP, then writes SHA256SUMS.txt under `dist`. The compiler and licence collection are build inputs only.
