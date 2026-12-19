# W3-B146 — Action.cpp/Action.h -> Rust

Источник: `xash3d/mainui/controls/Action.cpp` (193 стр.) + `Action.h` (48 стр.)
Crate: `batches/W3-B146/` (`w3_b146`, edition 2021, zero deps, `src/lib.rs`).
Пас 1: только файлы; центральный `cargo test` — за оркестратором.

## DONE (реальная логика, не стабы)

- `MenuAction::new/Default` — ctor C++: `m_szBackground=NULL`,
  `m_bfillBackground=false`, `forceCalcW/Y=false`.
- `vid_init(engine, ui)` — полная логика `CMenuAction::VidInit`:
  `m_iBackcolor.SetDefault(0)`; `forceCalcW = size.w<1` (если не выставлен),
  аналогично Y; при force: картинка (`PIC_Load/Width/Height`, перезаписывает
  ОБА размера — квирк сохранён) либо текст (`GetTextWideScaled` /
  `GetTextHeightExt` по уже новому `size.w`, обе величины делит на `scaleX`,
  НЕ `scaleY` — квирк сохранён) -> `m_bLimitBySize=false`; иначе `true`;
  в конце `base_vid_init()` (= `BaseClass::VidInit()`).
- `key_up` / `key_down` — условие Enter-без-`QMF_MOUSEONLY` или ЛКМ+`QMF_HASMOUSEFOCUS`
  (общий `is_press_key`); KeyUp: `_Event(QM_PRESSED)` + звук `uiSoundLaunch`,
  KeyDown: только событие. `QMF_SILENT`-проверка из `CMenuBaseItem::PlayLocalSound`
  вынесена в `play_local_sound` (событие при этом всё равно срабатывает — как в C++).
- `draw(engine, ui, is_item_at_cursor)` — полная логика `Draw`:
  `textflags` (SHADOW по `QMF_DROPSHADOW`, NOSIZELIMIT по `!m_bLimitBySize`,
  FORCECOL по `bIgnoreColorstring`); stroke-рамка; фон-картинка ИЛИ заливка
  (focused-цвет только при курсоре и не grayed); статус-текст при `QMF_NOTIFY`
  (коорд. `x+16*scaleX`, `y+size.h/2-consoleH/2`, цвет `uiColorHelp` через
  `UnpackRGB`); grayed -> `uiColorDkGrey` + FORCECOL и return; не курсор или
  `QM_NOFOCUSANIMATION` -> `colorBase` и return; HIGHLIGHT -> `colorFocus`;
  PULSE -> `PackAlpha(colorBase, trunc(255*(0.5+0.5*sin(realTime/75.0))))`
  (OR со старым альфа — квирк `Utils.h` сохранён).
- `set_background_pic(path,color)` / `set_background_pic_default(path)`
  (=дефолт `uiColorWhite`) и `set_background_fill(color,focused)` /
  `set_background_fill_default_focused(color)` (=дефолт `0`) — обе перегрузки C++.
- Хелперы dedup: `is_enter` (K_ENTER/K_KP_ENTER/K_A_BUTTON), `is_left_mouse`
  (K_MOUSE1), `unpack_rgb`, `pack_alpha`, константы флагов/цветов/звука.

## STUB / dedup (локальные минимальные типы, помечены в коде)

- `Point`, `Size`, `HFont`, `HImage`, `CColor` (только rgba+init/Set/SetDefault),
  `FocusAnimation`, константы `QMF_*`/`ETF_*`/`QM_PRESSED`/`UI_PULSE_DIVISOR`/
  `UI_COLOR_*`/`K_*` — каноника в соседних батчах (Primitive.h, BaseMenu.h,
  Color.h=W3-B132, Coord.h=W3-B133 и т.д.). При dedup указывать на канонические.
- Поля базы `CMenuBaseItem` лежат плоско в `MenuAction` (только читаемые в Action.cpp).
- Все вызовы движка/родителя — трейт `ActionEngine` (PIC_*, FontMgr, UI_Draw*,
  DrawConsoleString, PlayLocalSound, on_event=_Event, base_vid_init). Реальной
  отрисовки/рендера в крейте нет — это интеграция оркестратора.
- Глобалы (`uiStatic.scaleX/realTime`, `uiColorHelp/DkGrey`, `uiSoundLaunch`) —
  структура `UiGlobals` параметром.
- `this == m_pParent->ItemAtCursor()` — параметр `is_item_at_cursor: bool`.

## NEEDS

1. **Отклонение по необходимости**: `m_bLimitBySize` и `bIgnoreColorstring`
   в C++ ctor НЕ инициализируются (мусорное значение). В Rust = `false`.
   `szName` NULL в C++ -> в Rust пустая строка (FontMgr с пустой строкой != NULL;
   если критично — сделать `Option<String>` при интеграции).
2. `uiSoundLaunch` в крейте = не-CS16CLIENT вариант `"media/launch_select2.wav"`;
   для CS16CLIENT нужен `"sound/UI/buttonclickrelease.wav"` — передаётся через
   `UiGlobals.sound_launch`, выбор за вызывающим.
3. `K_A_BUTTON` в `is_enter` включён (дефолт без `XASH_DISABLE_FWGS_EXTENSIONS`);
   при сборке с этим макросом — убрать из `is_enter`.
4. При dedup-интеграции: заменить локальные `Point/Size/CColor/константы` на
   канонические типы соседних батчей, `ActionEngine` — на реальный движковый слой,
   `is_item_at_cursor` считать из `CMenuItemsHolder::ItemAtCursor`.
5. `UiGlobals.scale_x = 0` даст деление на 0 во float (как в C++ — inf/UB-cast);
   вызывающий обязан выставить scaleX до `vid_init`, как `uiStatic` в оригинале.

## Тесты (в `src/lib.rs`, `#[cfg(test)]`)

19 тестов с MockEngine (лог вызовов): ctor-дефолты, vid_init по тексту/PIC/
без-force/только-Y, обе перегрузки фона (+дефолты), матрица KeyUp/KeyDown
(Enter/KP/A_BUTTON/MOUSEONLY/mousefocus/SILENT), draw: заливки
focused/unfocused/grayed, pic+stroke, textflags, grayed, nofocus/not-at-cursor,
highlight, pulse (OR-альфа, усечение), notify-статус (координаты+цвет).

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`); зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }` добавлена в `Cargo.toml`. `xtypes` и фасад не тронуты.

- **Заменено (2)**: `Point`, `Size` — локальные `pub struct` + impl с единственным методом `new()` (идентичен каноническому) удалены, заменены на `pub use xtypes::{Point, Size};`.
- **Оставлено локально (0)**: нет; `Rect` в файле не определён.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B146 cargo test`): `test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## MAINUI MENU (2026-12-19, аудит)

Аудит против `controls/Action.cpp/.h`: REAL `CMenuAction` (vid_init,
draw-математика, key/mouse) за `ActionEngine` трейтом. Заглушек в логике
нет; движок no-op дефолтами трейта.
Интегратор: `ActionEngine` поверх B135 EngFuncs + B127 UiStatic draw;
`is_item_at_cursor` считать из ItemsHolder (B156).
Тесты: `19 passed; 0 failed; 0 ignored` (baseline).

