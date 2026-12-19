# W3-B151 — порт `controls/Bitmap.cpp` (184) + `Bitmap.h` (83)

Standalone-крейт `w3_b151`, edition 2021, ноль зависимостей. Файлы только в `batches/W3-B151/` (PASS 1: `cargo test` не запускался — центральный прогон у оркестратора). В `src/lib.rs` — 13 unit-тестов с mock-окружением, записывающим вызовы рендера/звука/PIC_*.

## API done (реальная логика, не стабы)

- `MenuBitmap` (= `CMenuBitmap`): `new()` (NULL-пикчи, все режимы `QM_DRAWNORMAL`; базовый ctor — `QM_DEFAULTFONT`, rect 0, флаги 0, `QM_NOFOCUSANIMATION`), `set_picture(pic, focus, press: Option<&str>)`, `set_render_mode(mode, focus_mode, press_mode)`, `set_coord/set_size/set_rect`, `set_char_size(EFontSizes)` (`font = fs+1`, высоты 26/20/40), `is_pressed()`, `event(MenuEvent)` (`QM_PRESSED` → `pressed=true`), `play_local_sound` (гейт `QMF_SILENT`).
- `vid_init(env)`: `SetDefault(white)` на `color_base/color_focus` ДО базы → prompt-цвета базы не применяются; затем `env.calc_position/calc_sizes` + prompt/input дефолты; fallback `sz_focus_pic = sz_pic`, если не задан.
- `key_up(key, env) -> bool`: enter (+не `MOUSEONLY`) или левая мышь при `HASMOUSEFOCUS` → `_Event(QM_PRESSED)` + звук `media/launch_select2.wav`; возврат «назначен звук» даже при `QMF_SILENT` (verbatim).
- `key_down(key) -> bool`: та же проверка, только `_Event`, без звука.
- `draw(env, is_at_cursor)`: все 6 веток 1:1 — нет пикчи → `fill_rect(color_base)`; `GRAYED` → `UI_COLOR_DK_GREY (0x80404040)`; `MOUSEONLY` без mousefocus → база; не под курсором → база; под курсором: pressed-пикча (может быть `None` = NULL) и fallthrough БЕЗ return в focus-switch: `HIGHLIGHTIFFOCUS` (focus-пикча), `PULSEIFFOCUS` (`alpha = (255*(0.5+0.5*sin(realTime/75.0))) as u32`, `pack_alpha` OR-стиль verbatim), default (базовая пикча).
- `MenuBannerBitmap` (= `CMenuBannerBitmap`, `Deref/DerefMut` к `inner`): ctor `QMF_INACTIVE`, `SetCharSize(QM_BIGFONT)`, rect `(72,72,736,128)`, `QM_DRAWADDITIVE`; `set_inactive`/`toggle_inactive` — пустые no-op override (verbatim); `draw(env, parent: Option<&ParentWindowInfo>, is_at_cursor)`: guard `GetTitleTransFraction() < 1.0`, guard root-окна в `ANIM_OUT`, иначе `inner.draw`; `draw_cs16client(env)`: `GetLastButtonText` → `draw_string(hBigFont, …, uiPromptTextColor, sc_ch_size, QM_LEFT, ETF_SHADOW|ETF_NOSIZELIMIT)`; `vid_init(env)`: база → `PIC_Load` (fail/нет пикчи → выход) → `factor = sc_h/pic_h`, `sc_w = pic_w*factor` → `SetupTitleQuadForLast(xOffset+pos.x, yOffset+pos.y, w, h)` → повторный `PIC_Load` + `SetTransPicForLast` (ветка `TA_ALT_MODE2 && !TA_ALT_MODE`); `vid_init_cs16client(env)`: только база.
- Трейты окружения: `BitmapEnv` (fill_rect/draw_pic/draw_string/play_local_sound/real_time/x_offset/y_offset/h_big_font/prompt-цвета/pic_load/pic_size/calc_position/calc_sizes) и `PicButtonEnv` (title_trans_fraction/last_button_text/setup_title_quad_for_last/set_trans_pic_for_last).
- Хелперы/константы: `pack_alpha` (OR verbatim), `is_enter` (13/169/207), `is_left_mouse` (241), `UI_PULSE_DIVISOR=75.0`, `UI_COLOR_WHITE=0xFFFFFFFF`, `UI_COLOR_DK_GREY=0x80404040`, `UI_SOUND_LAUNCH(_CS16)`.

## Stub / не портировано

- Тела `CalcPosition/CalcSizes` (Framework/Primitive::Scale) — вызываются через `BitmapEnv`, в тестах mock копирует `pos/size → sc_*`.
- Колбэк `onPressed` (`CEventCallback`, EventSystem) в `_Event` не хранится и не вызывается — только побочка `m_bPressed=true`.
- `ParentWindowInfo` — снимок, не живой `CMenuItemsHolder/CMenuBaseWindow`; равенство `ItemAtCursor() == this` считает вызывающий (`is_at_cursor: bool`).

## NEEDS (dedup при слиянии)

- Локальные копии, заменить каноничными: `Point/Size` (Primitive.h, W3-B140 — там ещё багованный `Size==`: только `w`; здесь корректный derived, Bitmap его не использует), `CColor` (Color.h; ctor от `u32` с `init=false` сохранён), `ERenderMode/EFocusAnimation/QMF_*` (Primitive.h), `EFontSizes/HFont`/высоты (FontRenderer.h, без `CLIENT_DLL`-ветки `QM_DEFAULTFONT=1` и без `QM_LIGHTBLUR/HEAVYBLUR`), `EAnimation/ParentWindowInfo` (BaseWindow.h), `MenuEvent` (EventSystem.h), `HImage` (menu_int.h), ключи/`UI::Key::*`/`PackAlpha` (keydefs.h/Utils.h), `UI_PULSE_DIVISOR`/цвета/звуки (BaseMenu.h/.cpp), поля `CMenuBaseItem` (BaseItem.h — здесь подмножество).
- `is_at_cursor` и `ParentWindowInfo`: в C++ `m_pParent` разыменовывается без проверки (в `Draw` и в banner `Draw`) — NULL там UB. Интегратор должен подавать `false`/None-семантику осознанно; для баннера `parent=None` → окно отсутствует → рисует (в оригинале — краш).
- `set_render_mode` без C++-дефолтов параметров — все три аргумента обязательны.
- `sz_*_pic` — `Option<String>` (владение), в C++ голые `const char*` без копирования. `last_button_text` возвращает клон `String` (borrow на время `draw_string` невозможен через тот же env).
- Pulse: деление `realTime/75.0` — float как в C++, затем `sin` в f64 (промоушен в C++); `as u32` — усечение. `PackAlpha` не очищает старую альфу `colorBase` (при белом дефолте пульс-альфа невидима) — баг оригинала сохранён, тестом закреплён.
- Banner `vid_init` при `pic_size.h == 0`: в C++ float-деление на 0 (Inf/UB при касте), в Rust —Inf с насыщением `as i32`. Не «чинить» молча при dedup.
- Вариант сборки: `UI_SOUND_LAUNCH` — не-CS16CLIENT значение; CS16CLIENT-ветки — отдельные методы `*_cs16client`.
- Глобалки `uiStatic` (realTime/xOffset/yOffset/hBigFont) и цвета prompt — через `BitmapEnv`; интегратор подставляет настоящие.

## FIX PASS (формат-строки)

- `src/lib.rs:824` (mock `draw_string`): было 9 плейсхолдеров при 8 аргументах (`font,size.w,size.h,char_h,color,text,justify,flags` — порядок как в C `UI_DrawString(hBigFont,m_scPos,m_scSize,text,color,chSize,QM_LEFT,flags)`); убран лишний завершающий `: {}`.
- `src/lib.rs:1175` (тест `banner_cs16_draw_and_vidinit`): в `format!` было 2 плейсхолдера (`h{}`, `Play:{}:`) при 1 аргументе; добавлен `QM_LEFT` — префикс теперь проверяет и justify после текста, как в реальной строке мока.
- Production-логика не менялась — только тест-мок и его ожидание в тестах; остальные файлы не трогались.
- Проверка: `cargo test` в `batches/W3-B151` — **13 passed, 0 failed** (doc-tests 0).

## DEDUP wave2

- Итог: **migrated Point, Size**.
- Локальные `Point`/`Size` (Primitive.h) удалены, вместо них `pub use xtypes::{Point, Size};`. Локальные inherent impl содержали только `new`, идентичный каноническому, — API не изменился (поля, `new`, derived Eq; у канона дополнительно `Hash`). `Rect` в батче нет.
- В `Cargo.toml` добавлена зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }`.
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/dedup2b-W3-B151 cargo test` — `13 passed; 0 failed` (+ doc-tests 0).

## FULL MENU (2026-12-19)

Аудит против `controls/Bitmap.cpp/.h`: REAL `CMenuBitmap` (6 draw-веток, pulse OR-баг сохранён) + `CMenuBannerBitmap` (ctor rect 72/72/736/128 ADDITIVE, vid_init PIC_Load+SetupTitleQuad). Стабы: `CalcPosition/CalcSizes` через `BitmapEnv` (в тестах mock pos->sc), `onPressed` не хранится, `is_at_cursor` считает вызывающий.

Изменений нет (аудит-only): W3-B190 banner-draw = logo-movie ветка Main.cpp (DrawLogo), не banner-pic; угловые minimize/quit идут через `draw_pic` ветку bitmap.

Тесты: `13 passed; 0 failed; 0 ignored` (baseline, `CARGO_TARGET_DIR=/tmp/opencode/rt-b151menu2 cargo test`).

Спека для W3-B127: `BitmapEnv` поверх `UiBackend` (pic_load/pic_size, calc_position/sizes через W3-B149, draw_pic/draw_string, play_local_sound, realTime/xOffset/yOffset). Для W2-B019: не нужен.
