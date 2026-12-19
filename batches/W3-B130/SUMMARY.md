# W3-B130 — порт `xash3d/mainui/BtnsBMPTable.h` (103 строки)

Standalone-крейт `w3_b130`, edition 2021, ноль зависимостей. Файлы только в `batches/W3-B130/` (PASS 1: `cargo test` не запускался — центральный прогон у оркестратора).

## FIX PASS (повторный прогон)

- Было: `error[E0665]: cannot derive Default for enum with more than one variant` — `#[derive(Default)]` на `EDefaultBtns` без `#[default]`-варианта (1 ошибка компиляции либы и lib test).
- Фикс (минимальный, семантика сохранена): `#[default]` на `PC_NEW_GAME = 0` — первый вариант/нулевое значение C-enum (`EDefaultBtns::default() == PC_NEW_GAME`). Остальные дискриминанты, `ALL`, хелперы и константы не тронуты.
- Проверка: `cargo test` в `batches/W3-B130/` — **GREEN**: 2 passed, 0 failed, 0 ignored (+ 0 doc-tests).

## API

- `EDefaultBtns` (`#[repr(C)]`, без `typedef` в C — тип пишется `enum EDefaultBtns`): 72 варианта с явными дискриминантами `0..=71` verbatim, `PC_NEW_GAME=0` … `PC_SPECTATE_GAMES=70`, sentinel `PC_BUTTONCOUNT=71` последним («must be last», в C — размер `HIMAGE buttonsPics[PC_BUTTONCOUNT]` в `BaseMenu.h:111`). Размер enum 4 Б (как C `int`), закреплено unit-тестом.
- Хелперы: `EDefaultBtns::ALL: [Self; 72]` (все варианты по порядку, sentinel последний), `BUTTON_COUNT = 71` (`PC_BUTTONCOUNT as usize`), `as_usize()` / `as_i32()`, `from_usize(0..=71)` / `from_i32(...) -> Option<Self>` (`None` вне диапазона).
- Строковые макросы (НЕ варианты enum, в оригинале `#define` после enum): `PC_GAMEPAD = "gfx/shell/btn_gamepad"`, `PC_TOUCH = "gfx/shell/btn_touch"` (`&str`).
- Состояния кнопки (`i32`): `BUTTON_NOFOCUS = 0`, `BUTTON_FOCUS = 1`, `BUTTON_PRESSED = 2`.

## NEEDS

- Зависимых типов нет (в заголовке нет `#include`): dedup не требуется, локальных dep-типов не вводилось.
- Интегратору: `PC_GAMEPAD`/`PC_TOUCH` не имеют числового индекса enum — не подставлять в индексные массивы; это имена картинок нестандартных кнопок.
- Sentinel: при порте потребителей (`buttonsPics[PC_BUTTONCOUNT]`) не включать `PC_BUTTONCOUNT` в перебор реальных кнопок; `ALL` его содержит последним умышленно (индекс = дискриминант).
- Таблица/функций в файле нет — только enum + 5 `#define`; константных массивов в оригинале нет, `ALL` — производная обёртка, не замена таблице картинок вне крейта.

## MAINUI MENU (2026-12-19, аудит)

Аудит против `BtnsBMPTable.h`: REAL — enum `EDefaultBtns` (PC_NEW_GAME=0
… PC_BUTTONCOUNT=71) + имена картинок. Заглушек нет, функций нет.
Интегратор: `PC_GAMEPAD`/`PC_TOUCH` без числового индекса — не в индексные
массивы; `PC_BUTTONCOUNT` sentinel не перебирать.
Тесты: `2 passed; 0 failed; 0 ignored` (baseline).

