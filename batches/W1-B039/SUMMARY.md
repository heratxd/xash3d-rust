# W1-B039 — `xash3d/engine/progdefs.h` (218 строк) → Rust (crate `w1_b039`)

## Файлы
- `Cargo.toml` — package `w1_b039`, edition 2021, **ноль зависимостей**.
- `src/lib.rs` — порт заголовка.
- `tests/api.rs` — интеграционные тесты (размеры/оффсеты/Default-мутации).
- `SUMMARY.md` — этот файл.

Трогалась только `batches/W1-B039/`.

## API (портировано)

В оригинале только две структуры и ноль `#define`/функций — QuakeC ABI
(`globalvars_t` — глобалы VM, `entvars_t` — поля сущности `edict->v`).

### Структуры: 2 (`#[repr(C)]`, порядок/типы полей точно как в C)
- `globalvars_t` — 31 поле: `time`, `frametime`, `force_retouch`, `mapname`
  (`string_t`), `startspot`, `deathmatch`, `coop`, `teamplay`, `serverflags`,
  `found_secrets`, `v_forward`/`v_up`/`v_right` (`vec3_t`), блок
  `trace_*` (`trace_ent: *mut edict_t`, `trace_inopen`/`trace_inwater: f32`,
  `trace_hitgroup`/`trace_flags: i32`), `changelevel`, `cdAudioTrack`,
  `maxClients`, `maxEntities`, `pStringBase: *const c_char`,
  `pSaveData: *mut c_void`, `vecLandmarkOffset`.
- `entvars_t` — 123 поля: `classname`/`globalname`, векторы движения
  (`origin`…`movedir`, `angles`, `avelocity`, `punchangle`, `v_angle`,
  параметрические `endpos`/`startpos`), `fixangle`…`yaw_speed`,
  `modelindex`, `model`, `viewmodel`, `weaponmodel`, bbox
  (`absmin`/`absmax`/`mins`/`maxs`/`size`), `ltime`/`nextthink`,
  `movetype`/`solid`, `skin`/`body`/`effects`/`gravity`/`friction`,
  `light_level`, анимация (`sequence`, `gaitsequence`, `frame`, `animtime`,
  `framerate`, `controller: [byte; 4]`, `blending: [byte; 2]`), рендер
  (`scale`, `rendermode`, `renderamt`, `rendercolor`, `renderfx`),
  `health`/`frags`/`weapons`/`takedamage`, `deadflag`, `view_ofs`,
  `button`/`impulse`, указатели сущности (`chain`, `dmg_inflictor`,
  `enemy`, `aiment`, `owner`, `groundentity` — все `*mut edict_t`),
  `spawnflags`/`flags`, `colormap`/`team`, броня/вода
  (`max_health`…`watertype`), строки (`target`…`message`, `noise`…`noise3`
  — `string_t`), урон (`dmg_take`…`dmgtime`), `speed`…`radsuit_finished`,
  `pContainingEntity`, игрок (`playerclass`, `maxspeed`, `fov`,
  `weaponanim`, `pushmsec`), duck/swim (`bInDuck`…`flFallVelocity`),
  `gamestate`/`oldbuttons`/`groupinfo`, mod-поля
  (`iuser1..4`, `fuser1..4`, `vuser1..4`, `euser1..4: *mut edict_t`).
- `entvars_s` — алиас-тег на `entvars_t` (C: `struct entvars_s`).
  У `globalvars_t` тега в C нет (анонимная структура) — алиаса не выдумывал.

Обе структуры: `#[derive(Debug, Clone, Copy, PartialEq, Default)]`
(указатели по умолчанию — null, как memset-нуль в C).

### Зависимые типы (локально, integrator: dedup)
- `byte = u8` — C `common/xash3d_types.h`: `typedef unsigned char byte`.
- `vec_t = f32` — C `common/xash3d_types.h`: `typedef float vec_t`.
- `Vec3 { x, y, z: f32 }` (`#[repr(C)]`, 12 байт) + `Vec3::new` —
  локальный вместо C `vec3_t = vec_t[3]`; алиас `vec3_t = Vec3`.
  integrator: dedup со скелетным `Vec3`.
- `string_t = i32` — C `common/const.h`: `typedef int string_t`.
- `edict_t` — opaque-заглушка (`struct { _opaque: () }`): в C это неполный
  `struct edict_s`, здесь только указатели. integrator: dedup с основным
  определением `edict_t`.

### Константы и функции
Нет: в `progdefs.h` нет ни одного `#define` (кроме include-guard),
enum'ов и функций. Портировать нечего, ничего не выдумано.

## Layout (проверено компилятором C, Linux/x86_64)

| Тип | size | align | Ключевые оффсеты |
|---|---|---|---|
| `globalvars_t` | 192 | 8 | `trace_ent` 120, `pStringBase` 160, `pSaveData` 168, `vecLandmarkOffset` 176 |
| `entvars_t` | 720 | 8 | `controller` 316, `blending` 320, `scale` 324, `chain` 392, `pContainingEntity` 544, `vuser1` 640, `euser1` 688, `euser4` 712 |
| `Vec3`/`vec3_t` | 12 | 4 | — |

Padding как в C: перед указателями (align 8 на 64-бит) и после
`blending[2]` перед `scale`. Тесты размеров/оффсетов — под
`cfg(target_pointer_width = "64")`; на 32-бит размеры другие
(указатели 4 байта), layout полей тот же.

## NEEDS
- integrator: dedup — заменить локальные `Vec3`/`vec3_t`, `byte`, `vec_t`,
  `string_t`, `edict_t` на типы скелета (имена и layout уже совпадают).
- Потребителю при работе с указателями: `trace_ent`/`chain`/… —
  `*mut edict_t` на opaque-тип; разыменование требует настоящего
  определения `edict_t` из скелета.

## Тесты
`cargo test`: **7 passed, 0 failed** (0 unit, 7 интеграционных, 0 doc) —
размеры зависимых типов, `size_of`/`align_of` обеих структур и оффсеты
полей против C-эталона, Default-smoke обеих структур (нули/null-указатели),
мутации полей.

## DEDUP wave1E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`).

- **Заменено (5 имён)**: `byte` (`u8`), `vec_t` (`f32`), `string_t` (`i32`) — тождественны канону; `Vec3` — тот же `#[repr(C)] Vec3{x,y,z: f32}` с `const fn new`, `vec3_t = Vec3` как локальный алиас. Локальные определения удалены → `pub use xtypes::{byte, string_t, vec_t, Vec3, vec3_t};`.
- **Оставлено локально**: нет (кроме не-канонического opaque `edict_t`, который в xtypes отсутствует).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W1-B039 cargo test`): lib 0, интеграционный `tests/api.rs`: `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`, doc-tests 0 — итого **7 passed, 0 failed**.
