# W3-B233 — vgui_input.cpp → Rust (PASS 1)

Источник: `xash3d/vgui_support/vgui_input.cpp` (86 строк).
Крейт: `w3_b233`, edition 2021, zero deps, `src/lib.rs`.

## Что сделано (done)

Три функции файла портированы дословно по логике:

| C++ | Rust | Поведение |
|-----|------|-----------|
| `VGUI_Key(action, code)` (`:31-50`) | `vgui_key` + алиас `VGUI_Key` | `!surface` → return; иначе `internal_key_pressed/released/typed(KeyCode::from_i32(code), surface)` по `action` |
| `VGUI_Mouse(action, code)` (`:52-75`) | `vgui_mouse` + алиас `VGUI_Mouse` | `!surface` → return; клики — `MouseCode::from_i32(code)`, колесо — сырой `i32` без каста (как в C++) |
| `VGUI_MouseMove(x, y)` (`:77-85`) | `vgui_mouse_move` + алиас `VGUI_MouseMove` | `!surface` → return; иначе `internal_cursor_moved(x, y, surface)` |

Типы портированы полностью из `xash3d/engine/vgui_api.h`:

- `VguiKeyCode` — все 104 варианта `KEY_0=0..KEY_LAST=103` (`:38-144`), `as_i32`/`from_i32`/`ALL`.
- `VguiKeyAction` — `KA_TYPED=0, KA_PRESSED, KA_RELEASED` (`:146-151`).
- `VguiMouseAction` — `MA_PRESSED=0, MA_RELEASED, MA_DOUBLE, MA_WHEEL` (`:152-158`).

Глобали оригинала заменены явными параметрами: `App::getInstance()` →
`app: &mut dyn VguiApp`, `extern CEngineSurface *surface` →
`Option<&EngineSurface>` (`None` ≡ NULL, ранний return сохранён).
Закомментированные `fprintf` оригинала не портированы.

Тесты (8): null-surface подавляет все 3 диспетчера; диспетчеризация
клавиш/мыши/колеса (сырой −120) и движения; алиасы `VGUI_*`; дискриминанты
всех enum по `vgui_api.h`; касты `KeyCode/MouseCode` без проверки диапазона.
`cargo test` в `batches/W3-B233/`: PASS, 8 passed / 0 failed.

## Stub / dedup (локальные типы, заменяются при слиянии)

- `KeyCode(i32)` / `MouseCode(i32)` — внутренние коды Valve VGUI
  (`VGUI_KeyCode.h`/`VGUI_MouseCode.h` в репозитории отсутствуют). Только
  прозрачная обёртка над `i32` (C-каст число не меняет); имена вариантов
  внутреннего enum не выдумывались.
- `EngineSurface` — маркер `CEngineSurface` (`vgui_main.h:117`); тело и
  `SurfaceBase`-методы — батч vgui_surf.
- `trait VguiApp` — интерфейс `vgui::App` (`VGUI_App.h`, внешний Valve VGUI)
  в объёме 8 вызываемых из этого файла методов `internal*`; реализации нет.

## NEEDS

- Подключить реальные `App`/`CEngineSurface` и глобальные синглтоны
  (`getInstance()`, `surface`) на этапе интеграции; вынести `VguiKeyCode`/
  `VguiKeyAction`/`VguiMouseAction` в общий источник (`engine/vgui_api.h`
  порт) и убрать dedup-копии.
- Если появятся `VGUI_KeyCode.h`/`VGUI_MouseCode.h` — заменить обёртки
  `KeyCode/MouseCode` на настоящие enum с сохранением каста.
- Проверить порядок `getInstance()` до null-проверки: в C++ бесполезен при
  `!surface`, наблюдаемых эффектов в этом файле нет — в Rust не воспроизведён.
