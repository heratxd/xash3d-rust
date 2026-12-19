# PORTING.md — protocol for porting FWGS Xash3D (C/C++) to Rust

Source tree (read-only): `../xash3d`. This crate: `xash3d-rs`, pure `std`,
zero external crates, no `unsafe` except approved FFI (see rule 6).

## Rules

1. **1 subagent = 1 C file/header pair = 1 Rust module.** A porting subagent
   edits exactly one Rust module file (plus its tests inside the same file).
   It never edits `lib.rs`, `Cargo.toml`, `types.rs`, or other modules.
2. **Frozen shared API.** `crate::types::*` and `crate::mathlib::Vec3` (with
   `vector_add`, `dot_product`, `vector_normalize`, …) are fixed: import them
   (`use crate::types::byte;`), never redefine them locally. `f32` semantics
   everywhere; preserve C behavior including edge cases (e.g. normalizing the
   zero vector yields the zero vector; CRC seed chaining as in `crc.rs`).
3. **Tests are part of the port.** Each port adds unit tests with known values
   from C behavior (`#[cfg(test)]` in the same file), runs `cargo test` in
   `xash3d-rs`, and reports the output. No test vectors invented — derive them
   from the C code / standard check values (e.g. CRC32 of `"123456789"`).
4. **Naming.** Functions are `snake_case`; keep the original C name in a doc
   comment, e.g. `/// C: VectorAdd`. Struct fields are `snake_case` with the C
   name in the field doc comment. Constants keep the C `UPPER_SNAKE` name;
   C mixed-case enums (`kRenderNormal`, `svc_version`) become
   `K_RENDER_NORMAL` / `SVC_VERSION` with the C name in the comment.
5. **Wave order.** Wave 0 leaf: `mathlib`, `crc`, `random`, `consts`,
   `net_buffer`. Wave 1: `pm_shared` / protocol (`usercmd`, `pmtrace`,
   `movevars`). Wave 2: engine `server` / `client` / `common`. Wave 3:
   `render` / platform / `mainui`.
6. **No external crates** without orchestrator approval. `unsafe` only for
   FFI, with a comment justifying it; the skeleton is safe Rust only.
7. **Mapping table** below: orchestrator updates the `status` column.

## Parallel work (N subagents, no conflicts) — mandatory

- Orchestrator creates a per-agent git worktree
  (`git worktree add ../wt-<batch> -b port/<batch>`) and a per-agent
  `CARGO_TARGET_DIR` (e.g. `/tmp/opencode/xash3d-target-<batch>`) so parallel
  `cargo test` runs never block on the shared target-directory lock.
- 1 agent = 1 C pair = 1 Rust module file + its tests inside the same file
  (`#[cfg(test)]`). Never edit `lib.rs`, `Cargo.toml`, `types.rs`, or other
  modules — modules are fully disjoint files, so merges cannot collide.
- Frozen shared API in `types.rs` / `mathlib::Vec3`: never redefine, only
  import `crate::types::...` / `crate::mathlib::Vec3`.
- **Stub-first:** before implementing, the agent ensures its module compiles
  with `todo!()` stubs. The main branch must stay GREEN at all times —
  broken code never merges.
- **Integration:** only the orchestrator merges a worktree branch, runs the
  full `cargo test`, and fixes `lib.rs` wiring. A batch is accepted only if
  isolated `cargo test <module>` passed in its worktree.
- If a needed type/function is missing from the frozen API, the agent does
  **not** invent it — it reports `NEEDS: <signature>` in its summary, and
  the orchestrator adds it to `types.rs` (or the owning frozen module) in a
  separate integrating commit.

## Mapping table

| C file | Rust module | Status |
|---|---|---|
| `common/xash3d_types.h` | `types` | done (aliases; `vec3_t` = `mathlib::Vec3`) |
| `common/const.h` (+ `protocol.h` subset) | `consts` | partial — subset, rest in wave-0 task |
| `common/mathlib.h`, `engine/common/mathlib.h`, vec3 parts of `engine/common/mathlib.c` | `mathlib` | done (core vec3 API + tests) |
| `engine/common/crclib.c` (CRC32 part) | `crc` | done (CRC32; MD5/file parts TODO) |
| `engine/common/random.c` | `random` | TODO — typed stub |
| `engine/common/net_buffer.h` / `.c` | `net_buffer` | TODO — typed stub (+ real `BF_Get*` helpers) |
| `pm_shared/pm_defs.h`, `pm_movevars.h`, `pm_shared.h`, `common/usercmd.h`, `common/pmtrace.h` | `pm_shared` | TODO — typed stub |
| `engine/client/` | `client` | TODO — placeholder (wave 3) |
| `engine/server/` | `server` | TODO — placeholder (wave 3) |
| `engine/renderer/`, ref drivers | `render` | TODO — placeholder (wave 3) |
| `mainui/` (`mainui_cpp`) | `mainui` | TODO — placeholder (wave 3) |
