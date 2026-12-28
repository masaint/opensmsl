# Development record
1. Inspected SU-1 DSP HID MI_03, FF83:01, report 1 on V8.15. Confirmed stock USB audio controls were separately modified on the test unit. Web editor 1.7.0 uses Ed25519 project authentication, then report 1 queries. No firmware operations in this project.
2. Workspace builds with stable Rust, eframe 0.33.3, hidapi and serde. Next verify readback before enabling writes.
