# Working with the equalizer

## Connection and safety

Keep amplifier gain low when switching presets, reconnecting USB, bypassing or restoring. A negative post gain is not a master volume or guaranteed anti-clipping limiter. Close the SMSL browser editor and other OpenSMSL processes. The UI and CLI share a device lock. If a stale window owns it, close that window.

Connect the supported USB DAC. **The first sync normally takes 10–20 seconds.** This is expected after updating from 0.2.0, on a new device path or when there is no valid cache for the firmware and layout. The editor reads ten presets, verifies a backup and caches the bank under `%LOCALAPPDATA%\OpenSMSL\cache`. The cache stays private on your PC.

On subsequent launches, the editor verifies the device identity, current preset, band layout, bypass and user preset labels against the DAC before showing the editor. You can start adjusting the active preset while remaining user slots are checked. The worker queues edits until the local bank backup is verified. **In sync** means the checks are complete. Inactive factory presets are reused from cache. Selecting any slot reads its filters from hardware. Verified edits, switches and saves update the cache. Only **Save to DAC** explicitly persists your edited slot on the device. The cache never replays edits.

**Read DAC** ignores the cache and reads every preset again. A missing or invalid cache automatically triggers a full sync. The status bar shows discovery and any connection errors. The app backs up the current hardware bank locally before editing. If there is more than one matching DAC choose one explicitly. On disconnect the editor retains the last view and suspends hardware changes. It reopens and reads the device on return. Use **Read DAC** after a failure or external modification. A failed batch can leave some changes applied. Writes are never automatically replayed after a connection loss.

## Simple view

Select **Simple** in the top bar and choose a user slot. Factory modes stay read-only. The five sliders are Bass (100 Hz), Warmth (250 Hz), Midrange (1 kHz), Presence (3 kHz) and Treble (10 kHz). Each uses a bell with Q 1 and half-decibel steps from −6 to +6 dB. Double-click or use **Zero** to centre one slider. **Zero five sliders** preserves other filters and the original post gain, releasing any extra attenuation Simple added when the full response allows.

OpenSMSL reuses matching bells or neutral positions. Other active filters still affect the sound. A slider marked *In use* has no free position. The DAC's 8, 16, 24 or 32 band layout stays unchanged. An existing bell at the same frequency and Q inside the slider range is treated as that slider. Use Advanced to inspect the complete slot.

Changes stay in a draft until **Apply**. Simple rounds the full modelled peak up to a whole dB and uses only enough attenuation to cover it, with no extra safety margin. For example, a single +2 dB boost from flat leads to −2 dB post gain. It respects existing manual cuts. It remembers the original gain locally in `simple-levels.json` only while the verified slot matches, so reducing a boost can release the automatic cut. A gain increase or a cut greater than 4 dB needs confirmation. This estimate cannot prevent all clipping. **Discard draft** returns to the latest hardware readback. Apply or discard pending edits before changing views. For changes to be audible, lower amplifier gain and turn on the EQ switch. Choose **Save to DAC** to persist the applied slot.

If zeroing the five sliders still sounds quiet, check the post gain and the other active filters. An old profile without matching gain history keeps its existing post gain. To start over, pause playback and turn the amplifier down. **Reset slot to flat** backs up the bank, clears all filters in this user slot, and restores 0 dB post gain. This is a live change after confirmation. It can increase output substantially. Wait for readback before **Save to DAC**.

## Advanced view

- Choose a user profile at right. The toolbar also lists factory profiles. To copy a factory curve, store a snapshot, switch to a user slot, open that snapshot and load its filters.
- Select a numbered band or click its node. Drag for log frequency and gain. Shift-drag makes finer adjustments. Ctrl-select nodes to move them together. Wheel over a node changes Q. Right click for type, reset and bypass. Double-click empty graph space to reuse a disabled or flat bell position if one exists.
- Left and right arrows move between bands. Delete disables selected filters. Use Ctrl+Z / Ctrl+Y or Undo / Redo. Click a numeric field to type a precise value. Double-click selects text in edit mode. Use Reset to return the selected band to a disabled bell at its default frequency.
- **Live** starts enabled. Turn it off before experimenting if you prefer manual **Apply**. **Pending** means a draft differs from last hardware readback. **Live verified** means the edited parameters read back successfully. **Unsaved** compares with the current session baseline. Hardware has no known independent dirty flag.
- A and B start identical. Switch, edit and compare. These are two local drafts for the current slot. With Live enabled, switching sends the chosen settings. **Revert** returns to the session baseline or last verified save. A refresh starts a new baseline.
- The graph shows the configured response even while bypassed. **EQ OFF** indicates bypass. **EQ ON** indicates enabled. The switch changes playback globally. **Save to DAC** explicitly persists the current user slot. Never remove USB during a write. Switching layouts in Settings requires bypass. This can recall different sets for every user slot. Back up first. No automatic redistribution or silent truncation.

## Files and recovery

**Save snapshot** saves locally. Use the star and search by category or name. The menu on each entry can duplicate, rename, change category or delete. The last deletion can be undone. Import adds no hardware settings until you choose to load. Loading retains the destination slot name. Export as JSON for full fields. APO-style text expresses the conventional filter parameters. Post gain maps to preamp for text exchange, which can change internal headroom. Unsupported types, out-of-range values and unknown directives are rejected. Integer post gain ranges from −50 to 0 dB. The text importer warns and rounds fractional preamp down. Empty OFF NONE rows can be omitted with a warning. Extra device positions are disabled when a shorter preset is loaded. Use Q-based text with Hz and dB units. Verify the filter list before applying.

Settings can restore the first full bank captured in the session or a previous bank JSON in the backups folder. With the save option off, restore writes the working parameters without explicitly saving slots. Enable the option only for a deliberate persistent restore. It commits all user slots and may select them in sequence. Factory modes cannot be written. Verify your final bypass and slot. Layout and enable commands can have independent persistence. A bank describes one band layout, not other layouts or a flash dump.

## Response and measurement

Set the model rate to the intended playback rate. The DAC does not supply the internal DSP clock through the observed EQ commands. Phase wraps at ±180°. **Auto cut** can reduce post gain after edits. Estimated peak is the model's magnitude maximum through Nyquist. Internal clipping can occur before attenuation. The optional bass limit blocks editor transfers with individual enabled boosts above +6 dB below 150 Hz. It is not a device-wide limiter.

Overlay accepts two-column Hz/SPL text, CSV or FRD using decimal points. Export REW measurements without phase if possible. Further columns are ignored. Import a measurement made with EQ off. Grey is measured deviation from the reference plus octave tilt. Amber is the prediction after applying the model. Multiple traces are averaged in dB on their shared log interval. Smoothing uses an octave-width moving window. Preview fit greedily adds bells in unused or neutral slots within the chosen range. Max boost starts at zero. The fit avoids boosting measured deficits deeper than 6 dB. It turns Live off and requires Apply. This is an experimental estimate, not a substitute for measuring again.

## CLI

Use PowerShell in the extracted directory. Close the desktop editor first. Slots and bands are one based. Use fresh filenames for exports.

~~~powershell
.\opensmsl-cli.exe list
.\opensmsl-cli.exe info
.\opensmsl-cli.exe read
.\opensmsl-cli.exe backup original.json
.\opensmsl-cli.exe export current.json
.\opensmsl-cli.exe convert current.json current.txt
~~~

The next examples change device settings. Pause playback, turn off the amplifier and verify the destination slot before using them.

~~~powershell
.\opensmsl-cli.exe select 9 --apply
.\opensmsl-cli.exe band 1 PK 1000 -1 1.4 --apply
.\opensmsl-cli.exe save --apply
.\opensmsl-cli.exe restore original.json --apply --save
~~~

The CLI reads a complete bank and writes a verified local backup before changes. A save can take several seconds. For JSON load, use a name of 1–16 UTF-8 bytes. CLI load uses the file name field as the hardware slot label. Run help for the full command list.

