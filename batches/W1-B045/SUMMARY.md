# W1-B045 — `xash3d/engine/common/pm_local.h` → Rust (standalone crate `w1_b045`)

## Файлы
- `Cargo.toml` — package `w1_b045`, edition 2021, zero deps.
- `src/lib.rs` — порт.
- `tests/pm_local.rs` — внешние тесты.
- `SUMMARY.md` — этот файл.

## API

В C-заголовке (40 строк) собственных struct/констант/макросов нет: только
1 typedef и 9 объявлений функций (`#include "pm_defs.h"`).

### Typedef (1)
- `pfnIgnore = Option<unsafe extern "C" fn(*mut physent_t) -> c_int>` —
  C: `typedef int (*pfnIgnore)(physent_t *pe);` (custom trace filter).
  `Option` вместо голого указателя: `None` ≡ NULL, размер — один указатель
  (проверено тестом).

### Функции (9, все — REALIZATION neutral bodies, имена и порядок как в C)
Секция `pm_trace.c`:
1. `Pmove_Init()`
2. `PM_InitBoxHull()`
3. `PM_HullForBsp(pe: *mut physent_t, pmove: *mut playermove_t, offset: *mut c_float) -> *mut hull_t`
   (в C `offset` — `float *`, не `vec3_t *`)
4. `PM_PlayerTraceExt(pm: *mut playermove_t, p1: vec3_t, p2: vec3_t, flags: c_int, numents: c_int, ents: *mut physent_t, ignore_pe: c_int, pmFilter: pfnIgnore) -> pmtrace_t`
5. `PM_TestPlayerPosition(pmove: *mut playermove_t, pos: vec3_t, ptrace: *mut pmtrace_t, pmFilter: pfnIgnore) -> c_int`
6. `PM_HullPointContents(hull: *mut hull_t, num: c_int, p: vec3_t) -> c_int`
   (C: `const vec3_t p`)

Секция `pm_surface.c`:
7. `PM_TraceTexture(pe: *mut physent_t, vstart: vec3_t, vend: vec3_t) -> *const c_char`
8. `PM_RecursiveSurfCheck(model: *mut model_t, node: *mut mnode_t, p1: vec3_t, p2: vec3_t) -> *mut msurface_t`
9. `PM_TraceSurface(pe: *mut physent_t, start: vec3_t, end: vec3_t) -> *mut msurface_t`

Отклонение (зафиксировано в lib.rs): параметры `vec3_t` в C при передаче
распадаются в указатель на массив; здесь это `vec3_t = [f32; 3]` по значению
(`Copy`) — для stub-сигнатур эквивалентно, через параметр никто не пишет.
Все остальные указатели — сырые `*mut T`/`*const c_char`, функции — обычные
`pub fn` (не `unsafe`), разыменование при будущей реализации — как в C.

### Dedup-типы (локальные минимальные, `integrator: dedup`)
- Базовые (`xash3d_types.h`/`mathlib.h`): `vec_t = f32`, `vec3_t = [vec_t; 3]`,
  `qboolean` — `#[repr(C)]`-enum `False=0/True=1`, 4 байта (+ `From<bool>` в обе стороны).
- Целиком из `pmtrace.h` (нужны по значению в сигнатурах): `#[repr(C)]`
  `pmplane_t` (2 поля, 16 байт) и `pmtrace_t` (10 полей, 68 байт, offsets
  0,4,8,12,16,20,32,48,52,64) + алиас `pmtrace_s`.
- Opaque placeholder'ы (только за указателями, `_private: [u8; 0]`,
  `size_of = 0`), каждый с алиасом на C-tag `*_s = *_t`:
  `physent_t`, `playermove_t` (из `pm_defs.h`);
  `hull_t`, `msurface_t`, `model_t`, `mnode_t` (из `com_model.h`).

## REALIZATION (neutral cleanup, W1-B045 only)

Before: 9 тел — паникующие stub-макросы todo (grep по `src/lib.rs`:
9 вызовов; примечание постановки «1 todo» не подтвердилось по диску).
After: 0 макросов todo в `src/` и `tests/` (grep пуст), все 9 функций —
нейтральные тела без разыменований входных указателей и без записи
в out-параметры (`offset`/`*ptrace` не трогаются):

- `Pmove_Init`, `PM_InitBoxHull` — no-op `{}`.
- `PM_HullForBsp` → `null_mut()`; `PM_TraceTexture` → `null()`;
  `PM_RecursiveSurfCheck`, `PM_TraceSurface` → `null_mut()`.
- `PM_PlayerTraceExt` → no-hit: `fraction=1.0`, `endpos=p2`, `ent=-1`,
  остальные поля `pmtrace_t::default()` (0/false).
- `PM_TestPlayerPosition` → `-1` (ни одна сущность; сентинэл «нет» в C/W1-B047).
- `PM_HullPointContents` → `0` (`CONTENTS_NONE` в W1-B047).

### Почему НЕ forwarding в W1-B047 (`pm_trace`) / W1-B046 (`pm_surface`)

Path-зависимости НЕ добавлены (Cargo.toml не тронут, deps по-прежнему
пусты): API обоих крейтов не совпадает с C-указательными сигнатурами
этого заголовка, честный форвардинг без выдуманных lifetimes невозможен.

W1-B047 (`w1_b047`, deps: xtypes):
- типы owned и иные: `Vec3{x,y,z}` (xtypes) vs `[f32;3]`; свои
  `PhysEnt`/`PlayerMove`/`Hull`/`PmTrace` (поля `bool`) vs opaque
  zero-size `*mut` этого крейта и `pmtrace_t` (`qboolean`-enum);
- `pmove_init() -> Hull` / `init_box_hull() -> Hull` vs `()`
  (инициализация C-статиков);
- `hull_for_bsp(&PhysEnt, &PlayerMove) -> (&Hull, Vec3)` vs
  `(*mut physent_t, *mut playermove_t, *mut c_float) -> *mut hull_t`;
- `player_trace_ext<W: PmWorld>(&W, &PlayerMove, Vec3, Vec3, i32,
  &[PhysEnt], i32, Option<&dyn Fn(&PhysEnt)->bool>) -> PmTrace` и
  `test_player_position<W: PmWorld>(...) -> i32` требуют `PmWorld` +
  трейтовый фильтр вместо `pfnIgnore`;
- `hull_point_contents(Option<&Hull>, i32, Vec3) -> i32` vs
  `(*mut hull_t, i32, [f32;3]) -> c_int`.
Из `*mut playermove_t` (zero-size opaque) нельзя безопасно получить
`&PlayerMove` — понадобился бы transmute с выдуманными полями.

W1-B046 (`w1_b046`, zero deps):
- `PM_RecursiveSurfCheck(&Model, node: usize, ...) -> Option<usize>` vs
  `(*mut model_t, *mut mnode_t, ...) -> *mut msurface_t`: индексы в
  owned-аренах `nodes/surfaces`; указатель↔индекс не конвертится без базы арены;
- `PM_TraceSurface(&PhysEnt, ...) -> Option<usize>` vs
  `(*mut physent_t, ...) -> *mut msurface_t`;
- `PM_TraceTexture(&PhysEnt, ...) -> Option<&str>` (заимствование из `&pe`)
  vs `(*mut physent_t, ...) -> *const c_char`.
Возврат указателя на поверхность/текстуру потребовал бы утечки арены.

Итог: тела остаются здесь нейтральными до dedup типов (см. NEEDS);
реальная логика живёт в W1-B047/W1-B046 и при интеграции подменит эти
тела одним проходом по трём крейтам, а не форвардерами-адаптерами.

## NEEDS
- Интегратору заменить dedup-типы на общие: полные `physent_t`/`playermove_t`
  из `pm_defs.h` (для `playermove_t` уже есть порт W0-B020), `hull_t`/`model_t`/
  `mnode_t`/`msurface_t` из `com_model.h`, `pmplane_t`/`pmtrace_t` из `pmtrace.h`,
  базовые `vec3_t`/`qboolean` — свернуть в общие типы скелета.
- Реализация тел: `pm_trace.c`/`pm_surface.c` тянут движковые глобалы
  (box hulls, `PM_GetModelType`/`PM_GetModelBounds` и прочие колбэки из
  `playermove_t`, `CONTENTS_*`), в этом заголовке их нет — переносить при
  портировании самих `.c`-файлов.
- NEEDS (REALIZATION): подключить реальные тела W1-B047 (`pm_trace`) /
  W1-B046 (`pm_surface`) можно только после dedup типов — их owned
  `Vec3`/`PhysEnt`/`PlayerMove`/`Hull`/`PmTrace`/`Model`-арены должны
  совпасть с opaque-указателями этого заголовка или сигнатуры должны
  измениться на индексные/`Option<usize>`/`&str` формы (B046) и
  `PmWorld`-generic формы (B047). До этого нейтральные дефолты выше —
  единственное безопасное тело: вызывающим нельзя полагаться на
  no-hit trace / `-1` / NULL как на результат настоящего трейса.
- Внимание при слиянии: в `playermove_t` (`pm_defs.h`) есть поля-колбэки с теми же
  именами, но другими сигнатурами — `PM_TestPlayerPosition(float*, pmtrace_t*)`,
  `PM_TraceTexture(int, float*, float*)`, `PM_TraceSurface(int, float*, float*)`
  против свободных функций этого заголовка. В Rust колisions нет (free fn vs
  поле), но интегратору не смешивать.

## Проверка
- `CARGO_TARGET_DIR=/tmp/opencode/real-w1b045 cargo test`:
  **15 passed, 0 failed** (0 unit в lib, 15 внешних, 0 doc-tests), без варнингов.
  Покрыто: layout `pmplane_t`/`pmtrace_t` (size/align/offsets всех полей),
  `qboolean`/`vec3_t`, roundtrip+`Default` для `pmtrace_t`, zero-size и алиасы
  всех 6 opaque-типов, форма `pfnIgnore` (`Option`, размер указателя, вызов
  `Some(...)`), нейтральные дефолты всех 9 функций (no-op / NULL / `-1` /
  `0` / no-hit `pmtrace_t`).
- Grep макросов todo по `src/`+`tests/`: пусто (before: 9 вызовов в `src/lib.rs`).
