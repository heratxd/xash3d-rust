# W2-B001 — порт `xash3d/engine/custom.h` (93 строки)

Standalone-крейт `w2_b001`, edition 2021, ноль зависимостей. `cargo test` — зелёный (4 unit + 1 integration).

## API

Типы (все `#[repr(C)]`, исходные имена полей; поле `type` → `r#type`):

- `resourcetype_t` — enum: `t_sound=0, t_skin=1, t_model=2, t_decal=3, t_generic=4, t_eventscript=5, t_world=6` (`t_world` — фейковый тип, на деле `t_model`).
- `_resourceinfo_t { size: i32 }` (4 Б).
- `resourceinfo_s` / алиас `resourceinfo_t { info: [_resourceinfo_t; 8] }` (32 Б).
- `resource_s` / алиас `resource_t` (144 Б, align 8): `szFileName: [c_char; 64]`, `type: resourcetype_t` @64, `nIndex` @68, `nDownloadSize` @72, `ucFlags: u8` @76, `rgucMD5_hash: [u8; 16]` @77, `playernum: u8` @93, `rguc_reserved: [u8; 32]` @94, `pNext: *mut resource_s` @128, `pPrev: *mut resource_s` @136. `Default` ручной (`[c_char; 64]` не реализует `Default` через derive), указатели — `null_mut()`.
- `customization_s` / алиас `customization_t` (192 Б, align 8): `bInUse: qboolean` @0, `resource: resource_t` @8, `bTranslated: qboolean` @152, `nUserData1` @156, `nUserData2` @160, `pInfo: *mut c_void` @168, `pBuffer: *mut c_void` @176, `pNext: *mut customization_s` @184.

Константы (`u32`, как `1U << n` в C):

- `RES_FATALIFMISSING=1<<0`, `RES_WASMISSING=1<<1`, `RES_CUSTOM=1<<2`, `RES_REQUESTED=1<<3`, `RES_PRECACHED=1<<4`, `RES_ALWAYS=1<<5`, `RES_CHECKFILE=1<<7` (бит 6 в оригинале пропущен).
- `FCUST_FROMHPAK=1<<0`, `FCUST_WIPEDATA=1<<1`, `FCUST_IGNOREINIT=1<<2`.

Размеры/оффсеты сверены с C-компиляцией оригинала (gcc x86_64) и закреплены в тестах.

## NEEDS (интегратору)

- **dedup `qboolean`**: локальный тип из `xash3d_types.h` помечен `integrator: dedup`. В C это `enum { false, true }` (4 Б) — портирован как `#[repr(C)]`-enum `qboolean::{False,True}` + `FALSE`/`TRUE` + `From<bool>` в обе стороны. **Конфликт:** в главном крейте `xash3d-rs/src/types.rs` принят `qboolean = bool` (1 Б). Для `customization_t` общий размер/оффсеты полей из-за паддинга совпали бы случайно, но ширина самих полей в C — 4 Б, и при обмене с C-кодом это важно. Нужно единое решение; здесь приоритет — точные размеры оригинала.
- `pInfo`/`pBuffer` — непрозрачные `void *` (`*mut c_void`): при порте владельцев (`cachewad_t` и т.п.) замапить на конкретные типы. SAFETY: nullable, разыменование — только валидных указателей (см. doc в `lib.rs`).
- Цепочки `resource_t`/`customization_t` (`pNext`/`pPrev`) — голые указатели; владение/освобождение остаётся на вызывающем коде движка.
- `Vec3` в заголовке не упоминается — локально не вводился. Функций и function-pointer'ов в файле нет.
