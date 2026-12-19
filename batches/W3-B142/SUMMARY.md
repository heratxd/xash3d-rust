# W3-B142 — mainui/udll_int.cpp

Источник: `xash3d/mainui/udll_int.cpp` (82 строки) — только DLL-вход MainUI,
меню-логики нет.
Крейт: `w3_b142`, edition 2021, ZERO deps (один feature-флаг без зависимостей),
`src/lib.rs`.

## API — сделано (REAL)

- Константы `FALSE=0` / `TRUE=1` (+ алиасы `C_FALSE`/`C_TRUE`),
  `UI_FUNCTIONS_COUNT=16`, `UI_ENGINEFUNCS_SLOTS=81`,
  `FWGS_EXTENSIONS_ENABLED` (зеркало `#ifndef XASH_DISABLE_FWGS_EXTENSIONS`,
  фича `disable-fwgs-extensions` в Cargo.toml).
- `UiGlobalVars` — точный `ui_globalvars_t` из `engine/menu_int.h:31-45`
  (8 числовых полей + `demoname[64]`/`maptitle[64]`), `ZEROED`/`Default`.
- `UiTextFuncs` — точный `ui_textfuncs_t` (`menu_int.h:168-173`), 4 типизированных
  `Option<unsafe extern "C" fn>` слота, `ZEROED`/`is_zeroed()`.
- `UiFunctions` — точный `UI_FUNCTIONS` (`menu_int.h:175-193`), 16 слотов в
  C++-порядке, типы `PfnVidInit`…`PfnFinalCredits` с сигнатурами из хедера;
  `new()` (16 аргументов в порядке инициализатора `gFunctionTable`,
  строки 28–46), `ZEROED`, `count_set()`, `is_complete()`.
- Трейт-стаб `MenuCallbacks` (16 геттеров `UI_*`-указателей) +
  `function_table_from_callbacks(&dyn MenuCallbacks) -> UiFunctions`;
  `UiFunctions` — identity-реализация трейта для себя.
- `MenuDllState` (инстанс-форма глобалов C++: `engfuncs`, `textfuncs`,
  `globals`, `function_table`) с REAL-логикой:
  - `get_menu_api(out, eng, globals) -> c_int`: `FALSE` без побочных
    эффектов при `None` в out/eng; иначе копия таблицы наружу, копия
    engfuncs внутрь, `memset`-обнуление textfuncs (только fwgs-сборки),
    `gpGlobals = globals` **без проверки на null** (квирк C++ сохранён), `TRUE`;
  - `give_text_api(text) -> c_int`: `FALSE` при `None`, иначе копия внутрь + `TRUE`;
  - `register_function_table` / `register_callbacks`, `globals_ptr()`, `new`/`Default`.
- Extern "C" экспорты под точными C++-именами (общее ядро с `MenuDllState`):
  - `GetMenuAPI` (`#[no_mangle]`, строки 51–67);
  - `GiveTextAPI` (строки 70–81) под `#[cfg(not(feature = "disable-fwgs-extensions"))]`;
  - глобалы-статики: `ENG_FUNCS` (`EngFuncs::engfuncs`), `TEXT_FUNCS`
    (`EngFuncs::textfuncs`), `GP_GLOBALS` (`gpGlobals`), `G_MENU` (`gMenu`),
    `G_FUNCTION_TABLE` (`gFunctionTable`) + `set_g_function_table` (unsafe);
  - typedefs `MENUAPI`/`UITEXTAPI` из `menu_int.h:195-197`.
- Типы-алиасы слотов таблицы: 16 шт. (`PfnVidInit`, `PfnInit`, `PfnShutdown`,
  `PfnRedraw`, `PfnKeyEvent`, `PfnMouseMove`, `PfnSetActiveMenu`,
  `PfnAddServerToList`, `PfnGetCursorPos`, `PfnSetCursorPos`, `PfnShowCursor`,
  `PfnCharEvent`, `PfnMouseInRect`, `PfnIsVisible`, `PfnCreditsActive`,
  `PfnFinalCredits`) + 4 слота textfuncs.

## Dedup (минимальные типы, помечены в коде)

- `UiEngineFuncs` — **dedup-стаб**: `[usize; 81]` вместо типизированного
  `ui_enginefuncs_t` (81 fn-указатель, `menu_int.h:47-166`). Байт-в-байт
  совпадает с `memcpy` этого файла; сигнатуры полей нужны только
  вызывающим файлам. Методы `word(i)`/`set_word(i,v)`, `ZEROED`.
- `NetAdr` — **dedup-стаб**: непрозрачная единица вместо `netadr_s`
  (значение передаётся в `pfnAddServerToList` по значению; этот файл
  адрес не разбирает, только кладёт указатель в таблицу).
- `UiGlobalVars`, `UiTextFuncs`, `UiFunctions`, `MENUAPI`, `UITEXTAPI` —
  точные локальные копии из `menu_int.h`, при дедупе заменить каноном.
- `CMenuStub` — заглушка `CMenu gMenu` (поведение в этом файле не используется).

## Stub / отклонения

- Реальных `UI_*`-символов здесь нет (они в `BaseMenu.cpp` и др. mainui):
  таблица собирается через `UiFunctions::new` / `MenuCallbacks`-провайдер
  и регистрируется интегратором (`register_*` / `set_g_function_table`).
  До регистрации `G_FUNCTION_TABLE` — все null (в C++ она всегда полная).
- `EXPORT` (dllexport на Windows) заменён на `#[no_mangle]` — финальная
  сборка cdylib/видимости на стороне интегратора.
- Гейт `XASH_DISABLE_FWGS_EXTENSIONS` — feature `disable-fwgs-extensions`:
  без него `GiveTextAPI` не экспортируется и textfuncs при `GetMenuAPI`
  не обнуляется, как в C++ `#ifndef`-ветке. Safe-метод `give_text_api`
  доступен всегда (чистая логика копии).

## NEEDS

- Подключить реальные `UI_*` из портов BaseMenu/mainui через
  `MenuCallbacks` (трамплины `extern "C"`), зарегистрировать до вызова движка.
- Дедуп: заменить `UiEngineFuncs`-слова и `NetAdr` каноническими
  `ui_enginefuncs_t`/`netadr_s`; `CMenuStub` → реальный `CMenu`;
  `UiGlobalVars`/`UiTextFuncs`/`UiFunctions` → канон `menu_int.h`.
- Интеграция: cdylib с именами `GetMenuAPI`/`GiveTextAPI`, решение по
  фиче `disable-fwgs-extensions` под целевую сборку (fwgs ext по умолчанию вкл).

## Тесты

`#[cfg(test)]` в `src/lib.rs` (9 тестов): константы, layout таблиц
(81 слово / 16 слотов / строки 64), полнота и порядок слотов дамми-таблицы,
сборка из `MenuCallbacks`, null-отказ `get_menu_api` без побочных эффектов,
успешная копия + обнуление textfuncs + запись globals, квирк «null globals
допустим», `give_text_api` copy/null, сквозной extern "C" round-trip
(null и успех, восстановление глобалов).
Центральный `cargo test` — за оркестратором (PASS 1: только файлы).

## FIX PASS W3-B142 — E0277 dummy_mouse_in_rect

- Причина: не отсутствие `Debug` у структуры, а fn-item
  `dummy_mouse_in_rect` (как и `dummy_vid_init`/`dummy_add_server`) в
  `assert_eq!` не коэрсился в fn-pointer — отсюда пара E0308+E0277.
  Фикс: явные касты `as unsafe extern "C" fn(...)` в 3 assert'ах теста
  `dummy_table_complete_and_ordered`. `Debug` у `Option<fn-ptr>` есть.
- Попутно (иначе lib не компилится): `[usize; 81]: Default` нет —
  у `UiEngineFuncs` убран `derive(Default)`, добавлен ручной
  `impl Default { ZEROED }` (API сохранён).
- Проверка: `cargo test` — 9 passed / 0 failed; с
  `--features disable-fwgs-extensions` — тоже 9 passed / 0 failed.
  Doc-tests 0. Остались только pre-existing warnings про `static mut`.

## MAINUI MENU (2026-12-19, аудит)

Аудит против `udll_int.cpp`: REAL DLL-вход (`GetMenuAPI` собирает
16-слотовую таблицу `UI_*` из `MenuCallbacks`, `GiveTextAPI` только при
FWGS-ext). Заглушки: `CMenuStub` (gMenu), таблицы до регистрации — null
(в C++ всегда полные).
Интегратор: зарегистрировать трамплины `extern "C"` на настоящие
`UiStatic` методы (B127: init/vid_init/update_menu/key_event/char_event/
mouse_move/precache/shutdown) ДО вызова движка; cdylib с именами
`GetMenuAPI`/`GiveTextAPI`.
Тесты: `9 passed; 0 failed; 0 ignored` (baseline).

