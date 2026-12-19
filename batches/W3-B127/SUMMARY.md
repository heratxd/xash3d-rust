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

## MAINUI MENU (2026-12-19, аудит+фасад главного меню)

Аудит против C (`xash3d/mainui/BaseMenu.cpp/.h`): ядро REAL (скейл, cursor,
draw_string с wrap/ellipsis/^N-цветами, key/char/mouse routing, vid_init,
update_menu, bgmaplist, colors.lst) за трейтами `UiBackend`/`FontBackend`
(дефолты no-op) + `SimpleWindowStack`. Заглушки: `NullBackend` (все дефолты),
`UiBackend::main_menu/load_background/load_bmp_buttons/clear_button_stack`
— no-op; 32 `UI_*_Menu` из заголовка не портированы (только реестр +
`MENU_SHOW_NAMES`). `draw_mouse_cursor` — только fast-path (Win32-цикл в C
багнутый, на не-Win32 TODO no-op).

Реализовано для меню: модуль `main_menu` — фасад `CMenuMain`
(`menus/Main.cpp:177-364`, сам Main.cpp — батч W3-B190, вне scope):
пункты Console/Resume/Disconnect/NewGame/HazardCourse/SaveRestore/
Configuration/MultiPlayer/CustomGame/Previews/Quit/Minimize/QuitButton,
grayed-правила gamemode+CheckGameDll, `_VidInit` координаты x=72,
`KeyDown` Escape (в игре close, вне игры QuitDialog), диалоги
quit/disconnect/hazard (тексты команд дословно), `HazardCourseCb`
cvar-окружение. Draw идёт через `UiBackend::pic_draw`, ввод — `key_down`/
`mouse_move`/`mouse_up`/`item_at`.

Интегратор-спека (W2-B019):
```rust
pub mod main_menu {
  pub const K_ESCAPE: i32 = 27; pub const GAME_NORMAL/SINGLEPLAYER_ONLY/MULTIPLAYER_ONLY: i32;
  pub enum MainMenuItem { Console, ResumeGame, Disconnect, NewGame, HazardCourse,
      SaveRestore, Configuration, MultiPlayer, CustomGame, Previews, Quit, MinimizeBtn, QuitButton }
  pub enum MainMenuAction { Console, ResumeGame, DisconnectDialog, NewGameMenu,
      HazardCourse, HazardCourseDialog, SaveLoadMenu, LoadGameMenu, OptionsMenu,
      MultiPlayerMenu, CustomGameMenu, Previews, QuitDialog, Minimize }
  pub trait MainMenuBackend: UiBackend {
      fn cl_active_live(&self) -> bool;            // CL_IsActive()
      fn localize(&self, &str) -> String;          // L()
      fn get_cvar_float_named(&self, &str) -> f32; // EngFuncs::GetCvarFloat
      fn cvar_set_value(&mut self, &str, f32);
      fn host_end_game(&mut self, &str);
      fn play_background_track_stop(&mut self);
      fn check_game_dll(&self) -> bool;
      fn shell_execute_url(&mut self, &str);
      fn preview_url(&self) -> String;             // MenuStrings[IDS_MEDIA_PREVIEWURL]
      fn close_menu(&mut self); fn set_active_menu(&mut self, bool);
      fn key_set_dest_menu(&mut self, i32); fn show_menu(&mut self, &str);
  }
  pub struct MainMenu { /* items, b_train_map, b_custom_game, dialog_* */ }
  impl MainMenu {
      pub fn new<B: MainMenuBackend>(gi: &GameInfo, eng: &mut B) -> Self; // _Init
      pub fn vid_init<B: MainMenuBackend>(&mut self, eng: &mut B, cl_active: bool,
          screen_w: f32, screen_h: f32, scale_x: f32, scale_y: f32); // _VidInit
      pub fn draw<B: MainMenuBackend>(&self, eng: &mut B);           // PIC по видимым пунктам
      pub fn key_down<B: MainMenuBackend>(&mut self, eng: &mut B, key: i32) -> bool;
      pub fn mouse_move(&self, x: i32, y: i32) -> Option<MainMenuItem>;
      pub fn mouse_up<B: MainMenuBackend>(&mut self, eng: &mut B, x: i32, y: i32) -> Option<MainMenuAction>;
      pub fn quit_dialog/disconnect_dialog/hazard_course_cb/confirm_yes_no<B: MainMenuBackend>(...);
  }
  pub struct RecordingMainMenuBackend { /* cvars/cmds/commands/draw_pics/shows, host_allow_changegame, game_dll, active */ }
}
```
_DRAW_NOTES:_ `draw` зовёт только `UiBackend::pic_draw` по видимым пунктам
(240x40, grayed не отсекается — PicButton рисует интегратор); имя/статус
пункта — `UiStatic::draw_string` интегратора. Banner (`DrawLogo logo.avi`)
и background — не здесь (BackgroundBitmap B147 + B135 DrawLogo).
Тесты: `34 passed; 0 failed; 0 ignored` (baseline 31 + 3 новых main_menu:
draw/key recording MP-grayed, hazard/quit/disconnect, in-game Escape).

## MENU PICS (2026-12-19, аудит+адаптер загрузки PIC)

Baseline B127 `cargo test`: `34 passed; 0 failed; 0 ignored`.
Итог: `39 passed; 0 failed; 0 ignored` (+ doctest-блок `0 passed`).
Advisory env: `CARGO_TARGET_DIR=/tmp/opencode/rt-W3-B127pic`.

### Аудит имён (C: xash3d/mainui + движок)

- **Диск CS16**: `valve/gfx/shell/` содержит ТОЛЬКО `kb_act.lst`, `kb_def.lst`,
  `kb_keys.lst`; `cstrike/gfx/shell/` — `kb_act.lst`, `kb_def.lst`. Файлов
  `min_n/min_f/min_d/cls_n/cls_f/cls_d/btns_main/splash/larrow*` на диске НЕТ
  (проверено find по CS16 — 0 совпадений). В C их грузит движок через
  `pfnPIC_Load` (`cl_menu.c:366`) -> `GL_LoadTexture(name, raw, size, TF_IMAGE)`:
  imagelib пробует расширения сам (W3-B010 `LoaderKind::Auto`).
- **CMenuMain (`menus/Main.cpp`)**:
  - угловые bitmap-кнопки `SetPicture(ART_*)` + `PIC_Load` в precache:
    `gfx/shell/min_n|min_f|min_d`, `gfx/shell/cls_n|cls_f|cls_d` (без расширения);
  - pic-кнопки Default — НЕ файлы: `buttonsPics[PC_*]` из `UI_LoadBmpButtons`
    (`Btns.cpp`): `gfx/shell/btns_main.bmp` режется на куски `width x 78`,
    каждый грузится как `#btns_<i>.bmp` с raw-буфером; `PicButton::Draw`
    рисует `rect[state]` (0/26/52..78). Используемые Main PC_*:
    `Console=55, ResumeGame=1, Disconnect=54, NewGame=0, HazardCourse=2,
    SaveRestore=PC_LOAD_GAME(4)/PC_SAVE_LOAD_GAME(5) по CL, Config=3,
    MultiPlayer=8, CustomGame=62, Previews=59, Quit=7`.
- **BaseMenu (`BaseMenu.cpp:944-952` precache)**: `UI_LEFTARROW*`, `UI_RIGHTARROW*`,
  `UI_UPARROW*`, `UI_DOWNARROW*` (`gfx/shell/larrowdefault|larrowflyover|...` без
  расширения) + `gfx/shell/splash` (фон: `ART_BACKGROUND=gfx/shell/splash.bmp`).
- **W3-B190**: `MainEngine::pic_load(path)` — void/no-op в recording-моке;
  `MainDrawBackend::pic_set(name,...)` получает SLOT-имя (`newGame`, ...), не путь;
  `draw_pic/pic_draw_additive_rect` — без id. Пробел: id Default-кнопок и путь
  bitmap-кнопок до адаптера не разрешались (серые блоки).
- **W3-B127 (до)**: `UiBackend::pic_load` дефолт = `1` (фиктивный id) — серый блок
  в W2-B019 (`MenuBackendShim::pic_draw` рисует заливку 0.75/0.78/0.85);
  `pic_set/pic_draw*` — no-op дефолты. GlBackend-шов в B127 ОТСУТСТВУЕТ
  (grep GlBackend/gl_/texture — 0) — настоящий шов = сам `UiBackend`.

### Реализовано (только B127, B190 не тронут)

- `PicSource` trait (`read(rel)->Option<Vec<u8>>`) + `FsPicSource`
  (корень = `CS16_DIR`/явный `root`; кандидаты: дословный путь, `<root>/<rel>`,
  `<root>/valve/<rel>`, `<root>/cstrike/<rel>`).
- Декодеры (копии семантики сиблингов под периметр B127, без новых deps
  на B010/B017 — Cargo B127 только `xtypes` + `w3_b190`):
  `decode_tga` (типы 2/3/10/11, 24/32bpp + 8bpp gray, ориентация по descriptor;
  как W3-B017), `decode_bmp` (1/4/8bpp палитра, 24/32bpp BI_RGB, top-down/
  bottom-up; как W3-B010 `load_bmp`), `decode_pic_bytes` (BM -> BMP, иначе
  TGA->BMP), `normalize_pic_name` (lower, `\`->`/`, срезать `.tga/.bmp/.png/.jpg`),
  `pic_path_candidates` (`.tga`, `.bmp`, без расширения).
- `slice_btns_main` (`Btns.cpp`): BMP высотой кратной 78 -> `Vec<DecodedImage>`
  по 78 строк; PC0 = верхний срез (`img_data` в C стартует с последнего среза
  файла = верха при bottom-up и шагает вверх).
- `MenuPicBackend<B: UiBackend, S: PicSource>`: `pic_load(name)` перехватывает:
  нормализация -> кэш -> `#btns_<pc>.bmp` = `button_pic(pc)` (ленивая нарезка
  `gfx/shell/btns_main.bmp`) / кандидаты расширений -> декод -> монотонный
  ненулевой id кэшируется (`loads`, `decoded: HashMap<HImage,DecodedImage>`,
  `decoded_of(id)`, `cached_id(name)`); промах -> 0 (как C `GL_LoadTexture` -> 0).
  `pic_draw*` проксируются в inner только при `current != 0`. GL-аплоад не
  выдумывается: inner `pic_load` дергается для подъёма; RGBA — `decoded_of`.
  `GlUpload`/`RecordingGlUpload` — опциональный шов интегратора (ids с 1).
- `MainDrawAdapter<'a, B, S>`: `w3_b190::MainDrawBackend` поверх `MenuPicBackend`:
  `pic_set(slot,...)` -> `pic_button_id(slot)` (slot->PC_*->`button_pic`, иначе
  `pic_load_decoded(slot)`) -> inner `pic_set(id,...)`; `pic_draw_additive_rect`
  -> inner `pic_draw_additive` + журнал `(id,x,y,w,h,top,bottom)` (UV-срез —
  интегратор); `draw_pic` (bitmap: путь -> `pic_load_decoded` -> set+draw);
  `fill_rect/draw_rectangle` -> inner `fill_rgba`. `sets/draws` журналы.
  `saveRestore` в адаптере = `PC_LOAD_GAME` (CL-зависимый выбор — вне draw;
  интегратор переопределяет перед draw при CL).
- `MainMenu::draw` (фасад B127) теперь `pic_load(#btns_<pic>.bmp) -> pic_set ->
  pic_draw`, id==0 пропускается (как `UiStatic::draw_pic` при failed load).
- Новые тесты (5): `menu_pic_decode_tga_bmp_and_slice`,
  `menu_pic_backend_loads_and_caches`, `menu_pic_cs16_dir_listing_files`
  (реальный CS16_DIR: kb_act.lst резолвится в valve/gfx/shell; pic-имён на
  диске нет — честный промах), `menu_pic_main_menu_draw_emits_loaded_ids`
  (фасад B127: sets с id!=0, decoded 2x78),
  `menu_pic_b190_draw_emits_loaded_ids` (MenuMain B190 поверх адаптера:
  pic_set/pic_draw с id!=0 из btns_main 71x78 synth).

### Спека подключения для W2-B019 (интегратор, код не тронут)

```rust
// Cargo: w3_b127 уже в deps W2-B019; добавить при желании w3_b190 — не нужен,
// MenuMain B190 подключается в B127-адаптере.
// Тонкая обёртка хоста: MenuBackendShim остаётся inner UiBackend (GL-заливки),
// картинки поверх неё:
type MenuPics<H> = w3_b127::MenuPicBackend< /* inner shim */, w3_b127::FsPicSource >;
let root = std::env::var_os("CS16_DIR").map(std::path::PathBuf::from)
    .unwrap_or_else(|| std::path::PathBuf::from(".")); // или FsPicSource::from_env()
let mut pic = w3_b127::MenuPicBackend::new(shim, w3_b127::FsPicSource::new(root));
// GL-подъём: на каждый новый id из pic.decoded (или в pic_load-колбэке inner)
// glGenTextures+glTexImage2D(rgba) — как upload_rgba_texture в W2-B019;
// pic_set(id,...) в shim уже ставит текущий id/gl-texture;
// pic_draw* shim рисует текущий id вместо серой заливки.
// precache: for n in ["gfx/shell/min_n","gfx/shell/min_f","gfx/shell/min_d",
//   "gfx/shell/cls_n","gfx/shell/cls_f","gfx/shell/cls_d"] { pic.pic_load(n); }
//   + pic.button_pic(pc) для всех используемых PC_* (см. аудит);
//   фон: pic.pic_load("gfx/shell/splash.bmp") при наличии файла.
// draw B190: let mut ad = w3_b127::MainDrawAdapter::new(&mut pic);
//   menu_main.draw(&ui_snapshot, &mut eng, &mut ad);
// draw фасада B127: mm.draw(&mut pic) — сам грузит #btns_<pc>.bmp.
```

Честный остаток: на диске CS16 pic-файлов меню НЕТ (`btns_main.bmp`,
`min_*`/`cls_*` отсутствуют) — в C основная масса кнопок это btns_main.bmp,
который в раздаче отсутствует, поэтому без файлов `pic_load` = 0 и кнопка
честно не рисуется; реальный путь (декод+кэш+id) покрыт synthetic-тестами
и `FsPicSource` по `CS16_DIR`.

