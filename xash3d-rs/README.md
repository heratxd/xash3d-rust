# xash3d-rs

Rust port of FWGS Xash3D. C/C++ source (read-only): `../xash3d`.
Pure `std`, zero external crates, edition 2021.

Build and test:

    cargo test

Skeleton status: `mathlib` (vec3) and `crc` (CRC32) are real implementations
with tests; `types`/`consts` are ported aliases/constants (consts is a subset);
`random`, `net_buffer`, `pm_shared` are typed stubs; `client`, `server`,
`render`, `mainui` are placeholders. Porting protocol: `PORTING.md`.
