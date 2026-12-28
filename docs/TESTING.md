# Hardware and software test report

## Windows 0.2.1 startup

Two read-only connections to a 32-band SU-1 DSP returned identical banks, including the selected slot, bypass and all 320 filters. The timed library calls included opening the device and authentication. A full read and backup took 12.34 seconds. The cached connection delivered the verified active preset after 2.99 seconds and finished in 5.16 seconds. Timings exclude desktop process startup and vary by system. No settings were written. Automated tests cover corrupted data, other device paths, changed profiles, full refresh and draft preservation during background verification.


## Windows 0.2.0 update

The new Simple view was exercised using simulated input at 1160 × 690 with a fixture and disconnected command sink. Tests cover applying and discarding, no automatic live send, no layout change across four sizes, protecting non-neutral bands and peak attenuation. Both views were previewed with a test profile and Windows accepted the Desktop Acrylic request. Setup was tested per-user on Windows 11. An isolated setup copy passed install, upgrade and uninstall tests. Regression tests also cover post gain recovery, stored manual cuts, confirmation before raising levels and a full slot reset. The new reset path has only been tested offline. The following physical results are from the original device-library tests. The redesigned editor has not had a new physical write or listening test.


## Confirmed on one SU-1 DSP

Windows 11 x64 and XMOS 6.20.0.18673. The test unit already ran V8.15 with a separate experimental change to the USB Audio Class volume descriptors. The HID EQ interface was unmodified. No firmware command was issued by OpenSMSL.

- Enumerated vendor and consumer collections. Verified the project signature on multiple connections, VID/PID, product string, manufacturer, revision and HID version string.
- Read and backed up all ten slots twice. The two banks matched exactly. The seven factory profiles matched an independent comparison of names, post gain, frequency, Q, type, enable and gain values from the local firmware analysis.
- Compared outgoing test frames with the manufacturer's web editor using an offline packet sink. The Rust client wrote a cut on one band in an inactive flat user slot. Readback followed −1, −2 and 0 dB. Separate post-gain changes followed −1 and 0 dB.
- With amplification off, selected the other slot and observed enable and bypass changes. Saved a −1 dB test cut. After a physical USB power cycle, the slot and −1 dB value were present. Restored the data and selection. All 320 band records, names, post gains, active slot, layout and enable flag matched the initial bank.
- Verified readback of seven filter codes, individual bypass, Q, frequency and transitions from 32 to 8, 16, 24 and back to 32 bands. Confirmed exact full bank equality again.
- The native GUI authenticated and loaded live data. The preview showed the active curve and responded to node selection. The CLI identified the restored profile. Hardware writes were exercised via a transient Rust bench using the device library. No audible comparison or live write from the final desktop UI was performed.

## Model and limits

The [Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/) supplies the model. Normalized second-order sections use double precision, the Q form of alpha, constant peak band pass, and Q-based shelves. Transfer functions are evaluated at complex unit-circle points. Log magnitudes and phases add across the cascade. The model checks stability and Nyquist, searches 2,048 log intervals through Nyquist and refines maxima. The wire values have binary32 precision. Actual DSP coefficient quantization, processing order, headroom, sample rate and overload handling remain unknown. Mode post gain is added to the predicted level. Internal clipping is still possible.

No independent hardware master volume protocol was established. The app provides no volume-key hook, tray volume, software audio processing or Windows synchronization. USB power-cycle persistence was tested once. Optical and coaxial playback, other models or builds, sleep/resume, acoustic transfer function, display scaling on 4K/5K hardware and recovery from physical disconnects mid-write were not independently validated.

## Reproducibility

Run `cargo test --release --locked --workspace` with no DAC required. The test-only simulated transport uses a sanitized flat user slot for its model. It covers loss and return of connection, external edits, rejected writes and saves, live vs persistent changes, protocol vectors, range checks, preset parsing and history, cascaded responses, phase, peak search and bounded fitting. The simulator is excluded from production. Hardware tests and personal backups are deliberately excluded from the source distribution.
