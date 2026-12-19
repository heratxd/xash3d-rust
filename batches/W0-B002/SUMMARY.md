# W0-B002 — `xash3d/common/defaults.h` → Rust (standalone crate `w0_b002`)

Источник: `xash3d/common/defaults.h` (165 строк) + включённый им
`xash3d/common/backends.h` (значения бэкендов). Пакет `w0_b002`, edition 2021,
zero deps, без `unsafe`. Тронут только `batches/W0-B002/`.

## Структура файла-источника

Файл почти целиком — условная компиляция: выбор `XASH_VIDEO`/`XASH_TIMER`/
`XASH_INPUT`/`XASH_SOUND`/`XASH_CRASHHANDLER` каскадом `#ifndef` (SDL-ветка →
Android-ветка → platform-fallback → `*_NULL`), marker-макросы без значений
и build-зависимые строковые дефолты. Поэтому порт — в двух формах:

1. **Хост-константы** с C-именами (дефолтная не-dedicated, не-SDL Linux-сборка).
2. **Резолверы** `select_backends` / `select_defaults` (`const fn`) —
   C-каскады один-в-один; сборочные макросы (`XASH_DEDICATED`, `XASH_SDL`,
   `__ANDROID__`, `_WIN32`, `DBGHELP`, `CRASHHANDLER`, `TARGET_OS_IPHONE`,
   `__SAILFISH__`, `__EMSCRIPTEN__`, `XASH_NANOGL`, `XASH_WES`, `XASH_REGAL`)
   передаются bool-полями `BackendOptions`/`DefaultOptions`, внешние
   `#ifndef`-переопределения — `Option`-полями `*_override`.

## Public API: 39 элементов

- **33 `pub const`** (каждый с `/// C: \`NAME\``):
  - 17 значений из `backends.h` (`i32`): `VIDEO_NULL` 0/`VIDEO_SDL` 1/
    `VIDEO_ANDROID` 2; `SOUND_NULL` 0/`SOUND_SDL` 1/`SOUND_OPENSLES` 2;
    `CRASHHANDLER_NULL` 0/`CRASHHANDLER_UCONTEXT` 1/`CRASHHANDLER_DBGHELP` 2/
    `CRASHHANDLER_WIN32` 3; `INPUT_NULL` 0/`INPUT_SDL` 1/`INPUT_ANDROID` 2;
    `TIMER_NULL` 0/`TIMER_SDL` 1/`TIMER_LINUX` 2/`TIMER_WIN32` 3.
  - 5 выбранных: `XASH_VIDEO`/`XASH_TIMER`/`XASH_INPUT`/`XASH_SOUND`/
    `XASH_CRASHHANDLER` — на хосте: `(VIDEO_NULL, TIMER_LINUX, INPUT_NULL,
    SOUND_NULL, CRASHHANDLER_NULL)` = (0,2,0,0,0).
  - 3 marker-bool на хосте: `XASH_INTERNAL_GAMELIBS`/`XASH_GLES`/
    `XASH_GL_STATIC` = `false` (internal — `cfg!` android/ios/wasm32).
  - 8 дефолтов: `DEFAULT_TOUCH_ENABLE` `"0"`, `DEFAULT_M_IGNORE` `"0"`,
    `DEFAULT_PRIMARY_MASTER` `"ms.xash.su:27010"`,
    `DEFAULT_SECONDARY_MASTER` `"ms2.xash.su:27010"`,
    `DEFAULT_SV_FORCESIMULATING` `"0"` (не-dedicated; dedicated → `"1"`),
    `DEFAULT_DEV` 0, `DEFAULT_FULLSCREEN` 1, `DEFAULT_CON_MAXFRAC` `"1"`.
- **4 `pub struct`**: `BackendOptions` (6 bool-флагов + 5 override),
  `BackendSelection` (video/timer/input/sound `i32`,
  `crashhandler: Option<i32>`), `DefaultOptions` (8 bool),
  `DefaultValues` (3 строки touch/m_ignore/forcesimulating + con_maxfrac
  + 3 bool marker-а).
- **2 `pub const fn`**: `select_backends`, `select_defaults`.

Полнота проверена скриптом: все 17 `#define` из `defaults.h` присутствуют
в `src/lib.rs` (missing = []).

## Пропущено (skipped) и почему

- `DEFAULTS_H` — include guard, не константа.
- `#include "backends.h"` как директива — заменена локальными константами
  значений (см. NEEDS про dedup).
- Сборочные feature-макросы (`XASH_SDL`, `XASH_DEDICATED`, `__ANDROID__`,
  `_WIN32`, `DBGHELP`, `CRASHHANDLER`, `TARGET_OS_IPHONE`, `__SAILFISH__`,
  `__EMSCRIPTEN__`, `XASH_NANOGL`, `XASH_WES`, `XASH_REGAL`) не портированы
  как константы: в C это входные условия выбора, в Rust — bool-поля опций.
  Их значения (`true/false`) задаёт интегратор из build.rs/cfg.
- Значения marker-макросов в C — пустые (`#define XASH_GLES` без тела);
  в Rust это `bool` «defined?» — другого представления у пустого макроса нет.

## Сохранённый quirk оригинала

На `_WIN32` без `DBGHELP` блок crashhandler в C ничего не определяет
(`#elif defined CRASHHANDLER` недостижим) — `XASH_CRASHHANDLER` остаётся
undefined. В порте это `BackendSelection.crashhandler == None`;
покрыто тестом (в т.ч. случай `_WIN32 + CRASHHANDLER` без `DBGHELP` → всё
равно `None`).

## Tests

`cargo test`: **12 passed, 0 failed**, 0 doc-tests. Spot-value и ветки:
все 17 значений `backends.h`; хост-форма (0/2/0/0/0, `"0"`, `DEFAULT_DEV` 0,
`DEFAULT_FULLSCREEN` 1 — дословно); master-строки; SDL-ветка (все 1);
Android-ветка (2/2/2/2) и приоритет SDL над Android при обоих флагах;
dedicated пропускает SDL/Android; timer-fallback Linux vs Windows;
все 4 crashhandler-ветки + quirk; override побеждают всё;
`select_defaults`: desktop, Android/iPhone/Sailfish-touch, iPhone
`con_maxfrac` `"0.5"`, Emscripten → только `internal_gamelibs`,
dedicated → forcesimulating `"1"`, NANOGL/WES/REGAL → `gles`+`gl_static`.

## NEEDS (для интегратора)

- **dedup**: 17 констант из `backends.h` (помечены в коде) принадлежат
  отдельному батчу/общему модулю бэкендов — не держать две копии.
- Хост-константы `XASH_*`/`DEFAULT_*` верны только для дефолтной
  Linux-сборки (нет SDL/dedicated/NANOGL/WES/REGAL). Для остальных сборок
  интегратор обязан использовать `select_backends`/`select_defaults`,
  заполняя опции из build-флагов/cfg основного крейта; в частности
  SDL-сборка и dedicated-сборка (`DEFAULT_SV_FORCESIMULATING "1"`)
  хост-константами не покрываются.
- Детект Sailfish и Emscripten через Rust `cfg!` ненадёжен (Sailfish —
  нестандартный `target_os`, Emscripten ≈ wasm32): основной крейт должен
  выставлять эти флаги сам (build.rs) и передавать в `DefaultOptions`.
- Windows crashhandler без `DBGHELP`: решить, оставить ли `None`
  (как в C — макрос не определён) или подставить `CRASHHANDLER_WIN32`;
  порт фиксирует поведение C, молча «исправлять» не стал.
