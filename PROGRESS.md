# Release status

## 0.2.1

Added local preset caching, a first-sync explanation and a forced refresh. Compared full and cached hardware reads, including all user and factory bands. See [timings](docs/TESTING.md).


## 0.2.0

Added a per-user NSIS installer and a remembered five-slider view. Tested both editor layouts with an isolated fixture, checked native Windows backdrop support and verified installation. No additional DAC write tests for this release.


1. Identified the SU-1 DSP control collection and the v1.7.0 editor framing. Implemented offline project-signature verification.
2. Verified hardware reads and backed up the ten-slot bank before writes. Confirmed agreement between two reads and independent factory data.
3. Compared encoded packets with the reference editor. Verified reversible filter and post-gain changes, explicit save across power loss, restoration and all four layouts.
4. Built the native GUI and command-line tool, local library, graph, readback checks and backup path. Inspected the first desktop build with the actual DAC connected. Corrected missing symbols and band-button spacing in the release build.
5. Added measurement overlays, smoothing, averaging and a bounded local fit preview. Added simulator failure tests, user guide and release safeguards.
6. Remaining validation includes final GUI write interactions, optical/coaxial behavior, stock firmware, hot-plug during real writes and high-DPI device testing. Keep all future bench snapshots and manufacturer code outside Git.

See [test details](docs/TESTING.md) and [protocol](PROTOCOL.md).

