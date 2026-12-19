# W0-B020 — pm_defs.h

Source: `xash3d/pm_shared/pm_defs.h` (221 lines) → crate `w0_b020`, edition 2021, zero deps, `src/lib.rs`.

## API

Constants: `MAX_PHYSENTS=600`, `MAX_MOVEENTS=64`, `MAX_CLIP_PLANES=5`,
`PM_NORMAL`, `PM_STUDIO_IGNORE`, `PM_STUDIO_BOX`, `PM_GLASS_IGNORE`,
`PM_WORLD_ONLY`, `PM_CUSTOM_IGNORE`, `PM_TRACELINE_PHYSENTSONLY=0`,
`PM_TRACELINE_ANYVISIBLE=1`.

Types (all `#[repr(C)]`, pub fields, `Default`):
- `physent_t` (+ alias `physent_s`) — 232 bytes on x86_64.
- `playermove_t` (+ alias `playermove_s`) — 335320 bytes on x86_64;
  manual `Default` impl (std has no `Default` for `[T; 600]`/`[T; 256]`).
  Callback fields are `Option<unsafe extern "C" fn(..)>` (nullable in C,
  same 8-byte size); `Con_NPrintf`/`Con_DPrintf`/`Con_Printf` keep C
  variadic `...`; `char*`→`*mut c_char`, `long`→`c_long`, `double`→`f64`,
  `unsigned short`→`u16`. Field names/signatures/order preserved verbatim
  (incl. `PM_TraceLineEx`/`PM_PlaybackEventFull` `pfnIgnore` callbacks as
  inner `Option<unsafe extern "C" fn(*mut physent_t)->i32>` params).
  PartialEq intentionally not derived (fn-pointer fields).

## Inlined dep types (integrator: dedup)

- `pm_info.h`: `MAX_PHYSINFO_STRING=256` only.
- `common/pmtrace.h`: `pmplane_t` (16 B), `pmtrace_t`/`pmtrace_s` (68 B).
- `common/usercmd.h`: `usercmd_t`/`usercmd_s` (52 B).
- `common/xash3d_types.h`: `byte=u8`; `qboolean` as `#[repr(C)]` enum
  `False=0/True=1` (4 B, like the C enum — NOT `bool`, so C layout holds;
  plus `FALSE`/`TRUE` consts and `From<bool>`/`From<qboolean> for bool`).
- Vec3: local `pub struct Vec3{x,y,z:f32}` + `pub type vec3_t = Vec3`
  (integrator will map to skeleton Vec3).
- Opaque pointer-only stubs: `model_s`, `movevars_s`, `hull_s`, `msurface_s`,
  `trace_t` (real `trace_t` lives in `common/const.h` — not one of the
  listed deps; only used behind `*mut` in `PM_TraceModel`).

## Verification

C sizes/offsets cross-checked by compiling the real headers with
`cc -std=gnu17` (x86_64 Linux): physent 232, playermove 335320,
pmtrace 68, pmplane 16, usercmd 52, qboolean 4. Rust tests assert the
same sizes and key `offset_of!` values (pointer-containing asserts
gated on `target_pointer_width="64"`).

Tests: 9 passed, 0 failed (`cargo test`).

## NEEDS

- None blocking. Integrator dedup notes: map local `Vec3`/`vec3_t` to
  skeleton Vec3; replace opaque `trace_t`/`model_s`/`movevars_s`/`hull_s`/
  `msurface_s` stubs with real types; dedup `byte`/`qboolean`/`pmplane_t`/
  `pmtrace_t`/`usercmd_t`/`MAX_PHYSINFO_STRING` against canonical headers
  (note: `qboolean` enum here is 4-byte C layout, unlike an eventual
  `bool` alias — pick one size convention at integration).

## DEDUP wave1

- Добавлено в `Cargo.toml`: `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Заменены на `pub use xtypes::{byte, qboolean, Vec3, vec3_t};`
  (identical shape: `byte=u8`; `qboolean` repr(C) enum False=0/True=1, 4B;
  `Vec3{x,y,z:f32}` repr(C), `vec3_t = Vec3`): локальные `byte`, `qboolean`
  (+`From<bool>`/`From<qboolean> for bool` — есть в xtypes), `Vec3`,
  `vec3_t` удалены. Константы `FALSE`/`TRUE` сохранены как алиасы
  `xtypes::QFALSE`/`QTRUE` (публичные имена без изменений).
- Kept-local: нет. Нюанс: канонический `Vec3` не имеет `new()`; две
  тестовые ссылки переписаны на литералы `Vec3{x:..,y:..,z:..}`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup-W0-B020 cargo test` —
  **9 passed, 0 failed, 0 ignored** (doc-tests: 0 passed).
