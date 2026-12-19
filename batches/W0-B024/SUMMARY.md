# W0-B024 — порт `xash3d/pm_shared/pm_shared.h`

Источник: `pm_shared.h` (32 строки). В файле только объявления трёх
функций и константы spectator-режимов; тел функций нет (они в `.c`).
Тронут только `batches/W0-B024/`. Zero deps, `unsafe` нет (только
`#[repr(C)]` на плейсхолдере структуры).

## API (`src/lib.rs`)

| C | Rust |
|---|---|
| `struct playermove_s *` (forward-decl) | `playermove_s` — непрозрачный `#[repr(C)]` плейсхолдер (`_opaque: [u8; 0]`), полное определение в `pm_defs.h` |
| `OBS_NONE` … `OBS_MAP_CHASE` | `OBS_NONE: i32 = 0` … `OBS_MAP_CHASE: i32 = 6` (7 шт., подряд, без дырок; хранятся в `pev->iuser1`) |
| `void PM_Init(struct playermove_s *ppmove)` | `pm_init(&mut playermove_s)` — stub |
| `void PM_Move(struct playermove_s *ppmove, int server)` | `pm_move(&mut playermove_s, server: i32)` — stub |
| `char PM_FindTextureType(char *name)` | `pm_find_texture_type(&str) -> i8` — stub (`char` = `i8` на x86/Linux, как в W0-B020) |

Указатели C заменены безопасными ссылками/срезами (`&mut`, `&str`),
поэтому `unsafe` не требуется.

## Stubs (`todo!()`, ожидают реализации pm move)

Все три объявления из заголовка — сигнатуры с `todo!()`-телами,
каждая покрыта `#[should_panic]`-тестом:

- `pm_init` — `PM_Init`: тело в `.c` (инициализация playermove), в
  заголовке отсутствует.
- `pm_move` — `PM_Move`: тело в `.c` (основное движение игрока).
- `pm_find_texture_type` — `PM_FindTextureType`: тело в `.c`
  (определение типа текстуры по имени, результат — `char`,
  см. `CHAR_TEX_*` в W0-B022).

## Тесты (6, все зелёные)

Значения всех 7 `OBS_*` точно (0..6) и их попарная различность;
плейсхолдер `playermove_s` нулевого размера (до интеграции);
3 `should_panic`-теста на стабы.

## NEEDS

- **Реализация pm move**: перенести тела `PM_Init`/`PM_Move`/
  `PM_FindTextureType` из соответствующих `.c` файлов `pm_shared/`
  (в заголовке их нет) — тянут типы и колбэки из `pm_defs.h`.
- **Интегратору**: заменить непрозрачный `playermove_s` реальным
  определением из W0-B020 (`playermove_t`, `pm_defs.h`) и
  дедуплицировать; размер плейсхолдера (0) не настоящий.

## REALIZATION (W0-B024 cleanup)

Before: 3× `todo!()` (`pm_init`/`pm_move`/`pm_find_texture_type`,
каждый под `#[should_panic]`), 6 тестов. After: 0× `todo!()`/`panic`-тел,
10 тестов, `cargo test` GREEN
(`CARGO_TARGET_DIR=/tmp/opencode/real-w0b024`).

Проверка диска: в `xash3d/pm_shared/` только заголовки (`pm_shared.h`,
`pm_defs.h`, …) — `.c` тел нет; движок получает `PM_*` от игрового DLL
(`pfnPM_*` в `eiface.h`, вызовы в `sv_pmove.c`). Каноничные тела взяты
из HLSDK `pm_shared/pm_shared.c` (alliedmodders/hlsdk).

- `pm_init` — реальное тело над плейсхолдером: `PM_CreateStuckTable()`
  (53 записи из 54, последний слот — memset-нуль; little/multi-axis/
  big moves), пустая таблица текстур (C при `!pMemFile` из
  `sound/materials.txt` делает так же), флаг `pm_shared_initialized`.
  C-`assert(!initialized)` заменён идемпотентным no-op.
- `pm_find_texture_type` — реальное тело: бинарный поиск `strnicmp`
  на `CBTEXTURENAMEMAX-1`=12 символов по отсортированной таблице,
  miss/пустая таблица → `CHAR_TEX_CONCRETE`. Добавлен порт парсера
  `PM_InitTextureTypes`/`PM_SortTextures`
  (`pm_init_texture_types_from_str`, аддитивный API) + константы
  `CHAR_TEX_*`/`CBTEXTURENAMEMAX`/`CTEXTURESMAX` из `pm_materials.h`.
- `pm_move` — нейтральный no-op (NEEDS): нужен полный
  playermove/physent мир (`PM_PlayerMove`: trace/contents/duck/
  water/ladder/spectator/step-sounds). Типы соседей W0-B020
  (`playermove_t` 335320 байт), W1-B040 (`PlayerMove` cl_pmove),
  W1-B049 (sv_pmove) с непрозрачным плейсхолдером этого батча
  чисто не стыкуются — path-deps не использованы.

API/тесты сохранены (`OBS_*`, сигнатуры, плейсхолдер 0 байт);
`should_panic`-стаб-тесты заменены тестами реального поведения.
NEEDS интегратору: привязка `pmove = ppmove`, загрузка реального
`sound/materials.txt` через колбэки `playermove_t` (W0-B020) в
`pm_init_texture_types_from_str`, тело `PM_Move`.
