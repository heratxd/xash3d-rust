# W3-B148 — BaseClientWindow.cpp (41) + BaseClientWindow.h (30)

Порт одного класса `CMenuBaseClientWindow : public CMenuBaseWindow` в Rust:
standalone-крейт `w3_b148`, edition 2021, ноль зависимостей, `src/lib.rs`.
PASS 1: файлы только записаны, `cargo test` не запускался — центральный прогон у оркестратора.

## API

- `MenuBaseClientWindow` (алиас `CMenuBaseClientWindow`) — `class CMenuBaseClientWindow` (BaseClientWindow.h:21-28).
  Наследования в Rust нет: поле `base: MenuBaseWindow` — базовый подобъект
  (`typedef CMenuBaseWindow BaseClass`, алиас `BaseClass` на уровне модуля).
  - `new(name)` / `with_default_name()` / `Default` — ctor (BaseClientWindow.h:25 дефолт `"BaseClientWindow"`, BaseClientWindow.cpp:18-22):
    сначала `MenuBaseWindow::new(name)` (ставит `&uiStatic.menu`, BaseWindow.cpp:27),
    затем перезапись `m_pStack = &uiStatic.client` (строка 21 cpp) — двухшагово, как в C++.
  - `key_down(backend, key: i32) -> bool` — `KeyDown override` (cpp:24-39), дословно:
    Escape -> `key_set_dest(Game)`, `client_cmd(FALSE=0, "escape\n")`, `return true` (базовый `KeyDown` не зовётся);
    иначе '`' (96) -> `key_set_dest(Console)`, без возврата — fallthrough в `base_key_down(key)`;
    остальное -> сразу `base_key_down(key)`, его результат возвращается как есть.
  - `base()`/`base_mut()`, `name()`, `window_stack()` — доступ к подобъекту/`szName`/`m_pStack`.
  - `DEFAULT_NAME = "BaseClientWindow"`.
- `ClientWindowBackend` — локальный шов окружения: `key_set_dest` (`EngFuncs::KEY_SetDest`, enginecallback_menu.h:193-194),
  `client_cmd` (`EngFuncs::ClientCmd`, там же 112-113), `base_key_down` (`CMenuBaseWindow::KeyDown`, BaseWindow.cpp:93-106).
  `NoopClientWindowBackend`: движок — no-op, `base_key_down` всегда `false` (заглушка, не поведение базы — см. NEEDS).
- Dedup-локальные (`integrator: dedup`):
  - `KeyDest::{Console=0, Game=1, Menu=2}` + `KEY_CONSOLE/KEY_GAME/KEY_MENU: i32` (Primitive.h:45-50, `#[repr(i32)]`, `Default=Console`);
  - `K_ESCAPE=27`, `K_B_BUTTON=208` (= `K_AUX2`, keydefs.h:24,91-92), `FALSE: i32=0` (extdll_menu.h:60);
  - `is_escape(key)` — `UI::Key::IsEscape` (Utils.h:206-217), ветка по умолчанию дерева (без `XASH_DISABLE_FWGS_EXTENSIONS`: `K_ESCAPE | K_B_BUTTON`);
  - `WindowStackId::{Menu, Client}` — идентичность `&uiStatic.menu` / `&uiStatic.client` (`CWindowStack*` m_pStack сравнивается в C адресом, BaseWindow.cpp:66);
  - `MenuBaseWindow` (алиас `CMenuBaseWindow`) — минимальный стаб базового класса: только `name` (`szName`) и `stack` (`m_pStack`),
    ctor повторяет BaseWindow.cpp:26-27 в этой части. Полный порт `CMenuBaseWindow` — отдельный батч.

Тесты (9): ctor (дефолт/явное имя/стек Client, у голого стаба — Menu), escape и B-button (порядок set_dest->cmd, base не зовётся),
'`'` (set_dest Console, затем base; возврат base true/false), прочие ключи (только base), таблица `is_escape`, дискриминанты `KeyDest`, noop-backend.

## NEEDS

- `MenuBaseWindow` — dedup-стаб: заменить полным каноническим портом `CMenuBaseWindow`
  (BaseWindow.h/.cpp, свой батч), сохранив семантику `szName` и начальной перезаписи стека.
  Поля базы вне этого порта (`bAllowDrag`, `m_bHolding`, транзишены, `background`, `Show/Hide/Draw/KeyUp/...`) здесь не моделируются.
- `base_key_down` в [`ClientWindowBackend`] — шов на `CMenuBaseWindow::KeyDown`: при интеграции
  подключить реальную базу. `NoopClientWindowBackend::base_key_down = false` — заглушка
  (реальная база на части ключей возвращает `true`). Escape-ветка базы из этого override недостижима — как в C++.
- `WindowStackId` вместо `*const CWindowStack`: при интеграции заменить на ссылку/ID
  канонического `CWindowStack` из `uiStatic` (menu/client) — сравнимость адресов из C++ (`== &uiStatic.menu`) сохранить.
- `KeyDest`/`KEY_*`, `K_*`, `FALSE`, `is_escape` — dedup-копии (Primitive.h, keydefs.h, extdll_menu.h, Utils.h): свести с общими модулями.
  При сборке с `XASH_DISABLE_FWGS_EXTENSIONS` ветку `K_B_BUTTON` в `is_escape` убрать (падч-интегратору на cfg).
  `EngFuncs::KEY_SetDest(int)` в C принимает голый int — enum здесь `#[repr(i32)]` с теми же дискриминантами; конверсия на границе — за интегратором.
- Имя окна: в C++ `const char* szName` (может быть NULL, не владеет) — здесь owned `String`, NULL не представим; если какому-то потребителю нужен nullable — `Option<String>` на интеграции.
- `src/lib.rs` — один файл; `cargo test` (PASS 1) не запускался.

## СЧЁТ

- Источник: BaseClientWindow.h 30 строк + BaseClientWindow.cpp 41 строка (из них код: класс, ctor, KeyDown — 3 сущности).
- Порт: 1 класс (`MenuBaseClientWindow`) + 1 dedup-стаб базы + 1 трейт + 2 enum + 9 тестов; публичных имён ~20.

## DEDUP wave2

- Итог: **none**.
- Типов `Point`/`Size`/`Rect` в батче нет (ни определений, ни использований) — мигрировать нечего, только добавлена зависимость `xtypes`.
- В `Cargo.toml` добавлена зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup2b-W3-B148 cargo test` — `9 passed; 0 failed` (+ doc-tests 0).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `BaseClientWindow.cpp/.h`: REAL ctor + KeyDown-override
(Escape при своём стеке → KEY_GAME). Заглушки: `MenuBaseWindow` dedup-стаб
(только name/stack), `NoopClientWindowBackend::base_key_down=false`
(реальная база возвращает true на части ключей — подключить при интеграции).
Интегратор: заменить стаб полным BaseWindow (B150 — вне scope).
Тесты: `9 passed; 0 failed; 0 ignored` (baseline).

## FULL MENU (2026-12-19)

Аудит против `controls/BaseClientWindow.cpp/.h` (client-окна, НЕ root Framework главного меню): REAL `key_down` (ESC->KEY_SetDest(Game)+escape, '`'->Console fallthrough, иначе база) за `ClientWindowBackend`. Стаб: `MenuBaseWindow` минимальный (name/stack), `NoopClientWindowBackend::base_key_down=false`. Для главного меню не нужен (CMenuMain : CMenuFramework : CMenuBaseWindow, стек menu, не client) — bridge не трогали.

Изменений нет (аудит-only). Тесты: `9 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b148menu2 cargo test`).

Спека для W3-B127: при wire-up client-окон заменить стаб полным W3-B150 BaseWindow; `base_key_down` подключить к реальному `CMenuBaseWindow::KeyDown`. Для W2-B019: `key_set_dest`/`client_cmd` уже за трейтом.
