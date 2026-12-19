# W3-B127 — BaseMenu.cpp (1250) + BaseMenu.h (308) → Rust

Пакет `w3_b127`, edition 2021, ноль зависимостей, один `src/lib.rs`.
Проверка: `cargo test` — 31 passed (target был в /tmp, в crate только исходники).

## Сделано (REAL, чистая логика)

- Все константы заголовка: размеры/лимиты, имена картинок стрелок, звуки
  (не-CS16CLIENT вариант), дефолтные цвета + `COLOR_TABLE[8]`, `DLG_X`.
- `UiStatic` (≈ `uiStatic_t` + глобалы/статики .cpp полями): скейлинг
  (`scale_coords` — pointer-оверлоад, `scale_xy/rect/point/size`, `Point/Size::scale`),
  `cursor_in_rect` (inclusive), alpha-factor с клэмпом `bound(0,a,1)`.
- Рисование через trait: `draw_pic` (включая fallthrough Normal→Trans при
  alpha-factor и пропуск при failed load), `fill_rect`,
  `draw_rectangle_ext` (порядок рёбер left/right/top/bottom, `outline==0` →
  глобальная ширина).
- `draw_string` — полный порт: word-wrap по последнему пробелу, ellipsis
  `...` + giveup без вертикального места, `^N`-цвета (FORCECOL, `^7` →
  базовый цвет), тень со сдвигом `charH/8`, выравнивание left/right/center.
- События: `key_event` (K_MOUSE1 → cursor_down, client-only vs menu routing),
  `char_event`, `mouse_move` (cursorDY-аккумуляция с сохранённым багом
  `prevDown` никогда не сбрасывается, кламп курсора, mouseInRect до клампа).
- Жизненный цикл: `update_menu` (one-shot load строк/скрипта, nextFrameActive →
  main_menu, client/menu тики, `cl_background`, firstDraw + фоновая карта,
  музыка один раз, enterSound по времени), `start_background_map` (один раз,
  random, `map_background`), `close_menu`, `set_active_menu`.
- `vid_init`: порог 4:3, скейл по высоте/ширине, yOffset, ширина, центр курсора,
  скейл outline и кнопок 240×40; textInput-ветка → только IME-resize, возврат 0.
  Баг `calledOnce` (всегда true) сохранён.
- `precache` (9 картинок + записи реестра), `init`/`shutdown` (cvars, команды
  из реестра, `host_ver` → isForked, gameinfo, очистка стека кнопок, memset-zero).
- Парсинг: `apply_custom_colors` (colors.lst, case-insensitive ключи, EOF →
  255, console color), `load_background_map_list` (пропуск digit-first токенов,
  кап 32 — C++ там переполняет массив на 33-м токене, здесь безопасно),
  `parse_color_tokens`, `atoi_c`, `tokenize_config` (кавычки/`//`/`/* */`/`{}`/`;`).
- `MenuRegistry` — `CMenuEntry` + `s_pEntries`: регистрация в голову списка
  (обратный порядок), `precache_all`, register/remove commands.
- `CMenu` + `open_update_page` (engine/empty url → platform/generic page,
  иначе url игры), `UpdateDialog` (ignore/preferStore из argv1, positive →
  update page, negative → ignore), `UiFileDialogGlobal` (капы 32×255).
- `com_extract_extension`, `sys_double_time` (монотонно, Instant),
  `UtfDecoder` (инкрементальный UTF-8 со сбросом на 0 и проверкой overlong).

## Trait-границы (движок/рендер — за трейтами, дефолты no-op)

- `UiBackend` (≈ EngFuncs + gpGlobals): pic_*, fill_rgba, звуки, cvars,
  команды, файлы, shell_execute, random, время, флаги состояния и вызовы
  чужих MainUI-юнитов (main_menu, load_background/bmp_buttons, credits,
  custom strings, script config, clear_button_stack).
- `FontBackend` (≈ CFontManager): `char_width_scaled`, `draw_character`,
  `ellipsis_wide`, `utf_process_char`, `vid_init`. Дефолты — ASCII-метрики.
- `WindowStack` (≈ CWindowStack) + реальный `SimpleWindowStack`
  (count/active + счётчики событий для тестов).
- `NullBackend` — все трейты на дефолтах (smoke-тест).

## NEEDS / dedup при интеграции

- Типы-дубли с пометкой dedup в коде: `Point/Size/Rect`, QM/QMF,
  `bound`, pack/unpack RGBA, `HFont/HImage`, `GameInfo`, `PC_*`
  (BtnsBMPTable: PC_BUTTONCOUNT=71), `K_MOUSE1/KEY_*`, update-page макросы.
- Реальные реализации за трейтами: CWindowStack/CMenuBaseWindow
  (WindowSystem), CFontManager/фонты, EngFuncs/`UI_StartSound`
  (EngineCallback), `UI_LoadBmpButtons`, `CMenuBackgroundBitmap`,
  `CMenuPicButton::ClearButtonStack`, YesNoMessageBox, credits,
  custom strings, SCR config — свои батчи.
- 32 функции меню из заголовка не портированы (только реестр и список
  `MENU_SHOW_NAMES`): UI_Main_Menu … UI_InputDevices_Menu и
  `UI_Adv*Options_IsAvailable`.
- `UI_DrawMouseCursor`: портирован только fast-path; Win32-цикл в оригинале
  перечитывает один и тот же item (баг), на не-Win32 — TODO no-op.
- `tokenize_config`: сверить с точной семантикой `COM_ParseFile`
  (скобки и т.п.) — для colors.lst/chapterbackgrounds.txt достаточно.
- Отклонения: `shutdown` сбрасывает и function-statics (в C++ они переживают
  memset); cvar-флаг FCVAR_ARCHIVE в trait не проброшен; CS16CLIENT-звуки и
  `hLightBlur/hHeavyBlur` (MAINUI_RENDER_PICBUTTON_TEXT) не вкючены;
  `ui_precache` cvar в .cpp не регистрируется (живёт в другом юните).
- Баг Primitive.h `Point - Size` (+= h) не воспроизведён — dedup у Primitive.

## Тесты

31 юнит-тест в `src/lib.rs`: скейл/курсор, alpha, pic-режимы, прямоугольники,
draw_string (wrap/ellipsis×2/цвета/тень/выравнивания), mouse_move DY+кламп,
роутинг клавиш, фоновая карта, update_menu (3 сценария), active/close,
курсорные хелперы, vid_init landscape/portrait/IME, colors.lst, bgmaplist
(кап 32), токенизатор, update page/dialog, реестр+init/shutdown,
file-dialog капы, UTF-декодер, монотонность времени, NullBackend smoke.

## DEDUP wave2

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`, `Rect{pt,sz}`); зависимость `xtypes = { path = "../../xash3d-rs/xtypes" }` добавлена в `Cargo.toml`. `xtypes` и фасад не тронуты.

- **Заменено (0)**: нет.
- **Оставлено локально (3)**:
  - `Point` — kept-local: has inherent impls `scale(self, f32, f32)`, `scaled_by(&UiStatic)` сверх канонического `new()` + trait-impls `Add/Sub/AddAssign/SubAssign`, `Add<Size>/Sub<Size>`, `Mul<f32>/Div<f32>` (чужие типы в чужом крейте impl-ится нельзя — orphan rules).
  - `Size` — kept-local: has inherent impls `scale`, `scaled_by`, `add_vertical`, `add_horizontal` + trait-impls `Add/Sub/Mul<f32>/Div<f32>`.
  - `Rect { pt, sz }` — kept-local: has inherent impl `is_inside(&Rect)` (канонический `new(x,y,w,h)` совпадает, но метод в `xtypes` отсутствует).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B127 cargo test`): `test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).

## DEDUP wave2-retry

Канон: `xash3d-rs/xtypes` (`Point{x:i32,y:i32}`, `Size{w,h}`, `Rect{pt,sz}` — `ZERO`/`scale`/`scale_with`/`add`/`sub`/`AddAssign`/`SubAssign`/`add_vertical`/`add_horizontal`/`is_inside` на каноническом типе).

- **Заменено (3)**: `Point`, `Size`, `Rect` — локальные определения удалены, `pub use xtypes::{Point, Rect, Size};`.
- **Оставлено локально (0 типов, 1 хелпер)**: `pub fn rect_contains(outer: &Rect, inner: &Rect) -> bool` — бывший `Rect::is_inside(&Rect)` (rect-in-rect, включительно по краям); у канона `Rect::is_inside` принимает `Point`, метод с `&Rect` чужому типу не добавить (orphan rule). Call-site'ов в батче не было.
- **Смаплено на канон (поведение сохранено)**: `scaled_by(&UiStatic)` -> `scale(st.scale_x, st.scale_y)` (вызовы в `scale_point`/`scale_size` + 1 тест); `Size::add_vertical(Size)`/`add_horizontal(Size)` — канон `add_vertical(i32)`/`add_horizontal(i32)`, вызовов в батче не было.
- **Удалено как impl сверх канона (orphan rule, вызовов в файле не было)**: `impl Add<Size>/Sub<Size> for Point`, `impl Mul<f32>/Div<f32> for Point/Size`.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup-W3-B127 cargo test`): `test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`).
