# Development record
1. Inspected SU-1 DSP HID MI_03, FF83:01, report 1 on V8.15. Confirmed stock USB audio controls were separately modified on the test unit. Web editor 1.7.0 uses Ed25519 project authentication, then report 1 queries. No firmware operations in this project.
2. Workspace builds with stable Rust, eframe 0.33.3, hidapi and serde. Next verify readback before enabling writes.

3. Read all 320 filters twice. Compared seven factory slot parameter sets with independently parsed V8.15 firmware. Kept the private device backup outside the repository. Tested -1, -2, 0 dB and post gain -1, 0 on User 2. Compared outgoing messages with editor generated frames and verified full slot restoration.
4. Verified mode changes and EQ on/off, saved a single test cut with an explicit 92 transaction. Await power-cycle check and restoration.
5. USB power cycle confirmed persistence of saved cut in User 2. Restored User 2 then User 1. All 320 bands, modes and flags matched original afterward. Also tested seven filter codes, disabled state, Q and frequency, 32 to 8 to 16 to 24 to 32 and verified exact bank equality. No more automated writes to hardware. User permitted normal playback again. Private backup outside repo. Hardware verification used transient Rust test harnesses with the same device module.
6. Implemented complete bank snapshot/restore, verified delta edits and RBJ response with refined peak search. Next desktop, CLI, presets, tests, release.
