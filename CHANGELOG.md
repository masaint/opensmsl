# 0.2.1 · Faster startup

- Cache verified presets per Windows HID path, firmware and band count. Open the active slot first and verify remaining user slots in the background.
- Explain the normal first-sync delay and keep Read DAC available for a complete refresh.

# 0.2.0 · Windows Acrylic and Simple view

- Optional per-user Setup with Start menu integration, desktop shortcut and uninstall support. Portable builds remain available.
- Five colour-coded tone controls, draft Apply, explicit discard and estimated headroom. No layout change on switching views.
- Simple recalculates headroom as boosts fall. Large cuts and post-gain increases require confirmation. Reset slot to flat clears all filters and post gain in just the selected user slot after a backup.
- Windows Desktop Acrylic, local Segoe fonts, coloured graph bands, a dedicated hardware EQ switch and a visible bypass banner.

# 0.1.0 · Experimental Windows preview

Initial native editor, CLI, authenticated HID driver, bank backup and recovery, live verification, explicit save, local preset library, response model and measurement preview. Hardware coverage is limited to one V8.15 SU-1 DSP. See [test report](docs/TESTING.md).
