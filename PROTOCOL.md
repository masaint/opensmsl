# SU-1 DSP HID
Independent interoperability notes for SMSL's [WebHID editor](https://smsleq.com/) v1.7.0. No site scripts required.

Windows HID 152A:85DD MI_03 (collection 1, usage FF83:0001). The second collection is consumer input and must be excluded. Interrupt input and output and a feature report use ID 01 plus 63 payload bytes. Offsets below exclude the ID. Header 77 then command. Zero-fill unused output bytes. Little endian multibyte values. Serialize transactions. The editor sends outputs and receives input, with feature reads as a fallback. Authenticate before reading configuration.

C0 suboperation 00, version 01, random 32-byte challenge. Read two signature fragments with C0 01 followed by index 0 or 1. Check status and verify Ed25519 over the ASCII project tag XMOS-A316-AUTH-V1 followed by the challenge. The verification key is public protocol data. Stop on failure.

Read 8F identity, F1 length-prefixed version, 91 mode counts, B4 band count, 9E enable state, 8B mode (FF current), 8E mode and band (zero based). The editor represents filter parameters as four IEEE binary32 numbers starting at payload offset 5, after mode, index and type. The order is frequency in Hz, Q, bandwidth in Hz and gain in dB.

