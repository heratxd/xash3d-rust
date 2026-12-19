# W3-B190 — xash3d/mainui/menus/Main.cpp

Источник: `/home/heratxd/dev/xash3drust/xash3d/mainui/menus/Main.cpp` (393 строки).
Файлов: 3 (`Cargo.toml`, `src/lib.rs`, `SUMMARY.md`). Deps: 0. Package `w3_b190`, edition 2021. PASS 1 — только запись файлов, `cargo test` не запускался (центрально, оркестратор).

## Сделано (реальная логика, не стабы)

- `MenuMain` (`CMenuMain`, ctor-имя `"CMenuMain"`): все поля оригинала — `console`, `resumeGame`, `disconnect`, `newGame`, `hazardCourse`, `configuration`, `saveRestore`, `multiPlayer`, `customGame`, `previews`, `quit`, `minimizeBtn`, `quitButton`, `dialog`, `bTrainMap`, `bCustomGame` (+ унаследованные `background`/`banner`, список `AddItem`).
- `_Init` -> `init(eng, game_info)`: `bTrainMap` (trainmap непуст и `stricmp != startmap`), `bCustomGame` (`host_allow_changegame != 0`); все 10 pic-кнопок (имя/статус через `L()`, пиктограммы `PC_*`, `QMF_NOTIFY`), saveRestore без имени (имя — в _VidInit), угловые bitmap-кнопки (`iFlags = QMF_MOUSEONLY` присваиванием, `QM_HIGHLIGHTIFFOCUS`, minimize = `SetCommand(FALSE,"minimize\n")`); grayed-матрица: `MULTIPLAYER_ONLY || startmap пуст` -> newGame, `SINGLEPLAYER_ONLY` -> multiPlayer, `MULTIPLAYER_ONLY` -> saveRestore+hazardCourse, `!CheckGameDll()` -> saveRestore+hazardCourse+newGame; `dialog.Link(this)`; порядок AddItem: background, banner, [console при developer], disconnect, resumeGame, newGame, [hazardCourse при bTrainMap], saveRestore, configuration, multiPlayer, [customGame при bCustomGame], previews, quit, minimizeBtn, quitButton.
- `_VidInit` -> `vid_init(eng, ui, base)`: Show/Hide resume/disconnect по `CL_IsActive()`, `console.pos.y = 130/230` только при `developer`, `ClearButtonStack()`, координаты x=72 (resume 230, disconnect 180, newGame 280, hazard 330, далее от bTrainMap/bCustomGame: saveRestore 330/380, configuration 380/430, multiPlayer 430/480, customGame 480/530, previews 480/530/530/580, quit 530/580/580/630 по квадранту), saveRestore имя/пикча по клиенту (`Save\Load Game`/`PC_SAVE_LOAD_GAME` vs `GameUI_LoadGame`/`PC_LOAD_GAME`), previews grayed при `strlen(MenuStrings[402]) <= 3`, rect-ы minimize (`width-72,13,32,32`) и quit (`width-36,13,32,32`).
- `KeyDown` -> `key_down`: Escape (`K_ESCAPE=27`, `K_B_BUTTON=208` без `XASH_DISABLE_FWGS_EXTENSIONS`) + клиент + диалог скрыт -> `UI_CloseMenu()`; + клиент + диалог виден -> ничего; без клиента -> `quit_dialog`; всегда `true`; иначе база. Хелпер `is_escape`.
- Диалоги: `quit_dialog` (`StringsList_235` только при `CL && host_serverstate && maxplayers==1.0`, иначе `StringsList_236`; positive = `Command{false,"quit\n"}`), `disconnect_dialog_cb` (positive = дословная строка `cmd disconnect;endgame disconnect;wait;wait;wait;menu_options;menu_main\n`, сообщение `Really disconnect?`), `hazard_course_dialog_cb` (positive = `HazardCourseCb`, `StringsList_234`).
- `hazard_course_cb`: `host_serverstate && maxplayers>1` -> `HostEndGame(L("end of the game"))`; cvar-ы по порядку skill=1, deathmatch=0, teamplay=0, pausable=1, coop=0, maxplayers=1; `PlayBackgroundTrack(NULL,NULL)`; `ClientCmd(FALSE,"hazardcourse\n")`.
- Баннер: `banner_draw` + чистый `logo_rect` — проверки `!ShouldDrawLogoMovie`, `GetLogoLength()<=0.05 || GetLogoWidth()<=32` (short-circuit), геометрия `scaleX=ScreenWidth/640`, `scaleY=ScreenHeight/480`, `w=LogoW*scaleX`, `h=LogoH*scaleY*uiStatic.scaleY`, `y=70*scaleY*uiStatic.scaleY`, `DrawLogo("logo.avi",0,y,w,h)`.
- `ui_main_precache`: PIC_Load min_n/min_f/min_d/cls_n/cls_f/cls_d + `PrecacheLogo("logo.avi")`. `ui_main_menu`: `Show()`. Константа регистрации `MENU_MAIN_CMD="menu_main"` (ADD_MENU).
- Колбэки: `EventCallback::{None,Command{execute_now,command},Action(MainAction)}`, `MainAction` (13 вариантов: 7 навигаций UI_*, Console, ShellExecutePreviews, DisconnectDialogCb, HazardCourseDialogCb, HazardCourseCb, QuitDialog); `invoke_action`/`invoke_callback`, выбор `onReleasedClActive` vs `onReleased` как в BaseItem.cpp (`PicButton::released_callback`, short-circuit), `release_pic_button`/`release_bitmap_button`, `press_dialog_positive` (YesNo: `bAutoHide -> Hide`, затем onPositive).

## API / Трейты (dedup)

- `MainEngine` (← `EngFuncs` + макрос `CL_IsActive()` + `UI_*` + `L()`/`MenuStrings[]`): `cl_is_active`, `get_cvar_float`, `cvar_set_value`, `check_game_dll`, `client_cmd(bool)`, `host_end_game`, `play_background_track(Option,Option)`, `key_set_dest`, `shell_execute(url,args,close_engine)`, `pic_load`, `precache_logo`, `get_logo_length()->f32`, `get_logo_width/height()->i32`, `draw_logo`, `localize`, `menu_string`, `ui_close_menu`, `ui_set_active_menu`, `ui_new_game/load_game/save_load/multiplayer/options/custom_game_menu`.
- `FrameworkBaseOps` (← `CMenuFramework`/`CMenuBaseWindow` + статик `CMenuPicButton`): `base_key_down`, `clear_button_stack`.
- Минимальные типы (dedup): `Point`/`Size`, `FocusAnimation`+`QM_HIGHLIGHTIFFOCUS`, `EDefaultBtns` (12 использованных значений с оригинальными дискриминантами + алиасы `PC_*`, `PC_BUTTONCOUNT=71`), `GameInfo` (trainmap/startmap/gamemode), `UiStaticSnapshot` (width/scale_y/screen_*), `LogoRect`, `MenuBaseItem` (iFlags/pos/size/имя/статус/eFocusAnimation/onReleased/onReleasedClActive + SetGrayed/Show/Hide/IsVisible), `PicButton` (ctor: DROPSHADOW+HIGHLIGHTIFFOCUS+240x40), `MenuBitmap` (SetPicture тремя путями), `MainBannerBitmap` (INACTIVE, rect 72/72/736/128, DRAWADDITIVE), `MenuBackgroundBitmap` (`enable_logo_movie=false` по умолчанию + `should_draw_logo_movie()`), `YesNoMessageBox` (message/on_positive/on_negative/visible/linked/b_auto_hide=true), `ItemKind` (15 слотов AddItem), `ButtonSlot` (11), `BitmapSlot` (2). Все константы оригинала (ART_* ×6, LOGO_*, BUTTON_X/coords, GAME_*, KEY_*, K_ESCAPE/K_B_BUTTON, QMF_*, IDS_MEDIA_PREVIEWURL=402) — с дискриминантами из заголовков.

## Стабы / упрощения (только владение, не поведение)

- статик `uiMain` не моделируется: экземпляр создаёт интегратор; `banner_draw` читает `self.background` вместо глобального `uiMain.background`; `ui_main_menu(menu)` принимает экземпляр.
- Регистрация `ADD_MENU(menu_main, UI_Main_Precache, UI_Main_Menu)` — только константа `MENU_MAIN_CMD` + две свободные функции (в C++ — статик-таблица `CMenuEntry`, dedup).
- `dialog.Link(this)` -> флаг `linked`; `Show()` главного окна -> флаг `shown` (без стека окон `CMenuBaseWindow`); `AddItem` не вызывает `item->Init()` (как в прочих Framework-портах) и не очищает список при повторном `init` (дословно).
- Загрузка картинок (`hPic = PIC_Load/buttonsPics[ID]`), `SetCharSize(QM_BIGFONT)` баннера, fallback `szFocusPic = szPic` в Bitmap::VidInit, рендер/анимации кнопок — движковая часть за пределами файла (см. NEEDS).

## NEEDS

- Dedup при центральной дедупликации: `MainEngine`+`FrameworkBaseOps` заменить общими `EngFuncs`/UI-трейтами; `Point`/`Size`/`FocusAnimation`/`EDefaultBtns`(дополнить до полного enum `PC_*`)/`GameInfo`/`UiStaticSnapshot`/`MenuBaseItem`/`PicButton`/`MenuBitmap`/`MainBannerBitmap`/`MenuBackgroundBitmap`/`YesNoMessageBox`/`EventCallback` — с настоящими controls (помечены `dedup` в коде). `CL_IsActive()` — макрос `ClientInGame() && !GetCvarFloat("cl_background")`, у интегратора раскрыть внутри реализации трейта.
- Собственно статичный `uiMain` + `ADD_MENU`-регистрация в таблице меню мейн-крейта.
- `EventCallback` как enum вместо `Box<dyn FnMut>`/указателей: при интеграции маппить `MainAction` на реальные колбэки или оставить диспетчер в `MenuMain`.
- Тесты (PASS 1): 21 тест в `src/lib.rs` (ctor, _Init-матрицы grayed/train/custom/developer и порядок AddItem, _VidInit-координаты всех квадрантов + short-URL, KeyDown-ветки, три диалога, hazard cb порядок логов, banner условия/геометрия, precache/show, release-диспетчер cl-active, bitmap-кнопки, хелперы). Файлы только записаны, `cargo test` не запускался — проверка на стороне оркестратора.

## FIX PASS W3-B190 — E0277 MenuBaseItem: Eq not satisfied

- Ошибка: `MenuBackgroundBitmap` (src/lib.rs:694) имел `#[derive(Clone, Debug, Default, PartialEq, Eq)]`, но поле `base: MenuBaseItem` не реализует `Clone`/`Debug`/`PartialEq`/`Eq` (4 ошибки: E0277 ×3 + E0369).
- Фикс (минимальный, только эта папка): с `MenuBackgroundBitmap` скинут derive `Clone, Debug, PartialEq, Eq`, оставлен `#[derive(Default)]` (нужен `new()` через `Self::default()`). `MenuBaseItem` и остальные типы не тронуты; равенство/clone/debug для `MenuBackgroundBitmap` тестами и кодом не используются.
- Проверка: `cargo test` — GREEN, 21 passed / 0 failed / 0 ignored (+ 0 doc-tests).

## DEDUP wave2F

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; сам `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` — локальные определения удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Локальный `impl new` у обоих удалён: канонический `new` тождествен по сигнатуре. Доступы к полям `Point.x/y`, `Size.w/h` без изменений. `Rect` в файле только в комментарии — типа нет.
- **Оставлено локально**: ничего сверх канона — методов на `Point`/`Size` кроме `new` не было; обёртки с собственными `set_coord`/`set_size`/`set_rect` не тронуты.
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2f-W3-B190 cargo test`): `test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out` (+ doctest-блок `0 passed`). Baseline до миграции — тот же счётчик 21.

## FULL MENU (2026-12-19)

Аудит против `menus/Main.cpp` (393) + `controls/Framework.cpp` (161) +
`PicButton.cpp` (523) + `Bitmap.cpp` (184) + `BackgroundBitmap.cpp`:
REAL были `_Init` (все 11 pic-кнопок + 2 bitmap, grayed-матрица, порядок
AddItem), `_VidInit` (координаты всех квадрантов bTrainMap/bCustomGame,
saveRestore имя/pic по CL, previews-grayed по длине URL), `KeyDown` ESC
(CloseMenu при клиенте+dialog hidden / quit-диалог без клиента / всегда
true), диалоги quit/disconnect/hazard + `hazard_course_cb` (порядок
cvar-ов), banner logo movie геометрия, precache/show. НЕ БЫЛО:
`Draw()` главного меню целиком (Framework status + ItemsHolder per-item),
навигации курсора (стрелки/Tab/Enter/mouse) — только ESC в базовый
`FrameworkBaseOps`, и `background`-draw (dedup-тип без Draw).

Реализовано (аддитивно, публичный API прежних 21 теста не тронут):
- `MenuMain::draw(ui, eng, backend)` — ItemsHolder::Draw порядок
  (`items`: background→banner→pic→bitmap, skip hidden/hiddenbyparent,
  `ui_borderclip` красный бордер) + Framework status-текст по центру низа
  (`(ScreenWidth-len)*0.5`, `yOffset+720*scaleY`, alpha fade
  `bound(0,((rt-fade)-100)*0.01,1)`, цвет `uiColorHelp`).
- Per-item draw: background `fill_rect(colorBase)` (DrawColor-подмножество
  до W3-B147 layout), banner — существующий `banner_draw` (DrawLogo),
  pic-кнопки — PicButton-подмножество без CS16CLIENT/RENDER_TEXT:
  notify-статус справа `290*scaleX`, pic-ветка `PIC_Set+PIC_DrawAdditive(rect[state])`
  (focus+nofocus двойная, фейд-подложка `(512-(now-lastFocus))>>1`, grayed→dkGrey),
  text-ветка `DrawString` при отсутствии pic; bitmap-кнопки — `draw_pic` путями.
- `MainDrawBackend` трейт (no-op дефолты) + `RecordingMainDrawBackend`
  (`commands: Vec<DrawCmd>`, `pic_sets`, `console_strings`) — шов на
  W3-B158 `PicButtonHost`/W3-B151 `BitmapEnv`/W3-B147 `BackgroundBackend`/
  W3-B155 `EngineDraw` при интеграции; `DrawCmd{kind,name,pos,size,rect_index,grayed,text}`.
- Ввод: `key_down_full` (стрелки/Tab=`AdjustCursor` wrap+skip
  inactive/hidden/mouseonly/grayed-пропуск через focusable, Enter/KP_Enter=
  pressed пункту под курсором, `K_MOUSE1`=`mouse_move`+pressed, остальное →
  существующий `key_down` ESC/base), `key_up` (Enter/mouse release →
  `QM_RELEASED` диспатч `release_pic_button/bitmap` с cl-active выбором),
  `mouse_move`, `adjust_cursor`, `item_at_cursor`, `activate_item/release_item`.
  Курсор/фокус: `cursor/cursor_prev`, `apply_keyboard_focus`, первый видимый
  в `vid_init` (BaseWindow::Show MouseMove stand-in).
- Аддитивные поля (дефолты = прежнее поведение): `UiStaticSnapshot`
  scale_x/x_offset/y_offset/real_time/buttons_draw_*/buttons_width/
  ui_color_*/console_char_height/border_clip; `MenuBaseItem`
  sc_pos/sc_size (fallback на pos/size) + `sync_sc_pos_size()`, pressed,
  last_focus_time; `MenuBackgroundBitmap` b_force_color/b_force_won/color_base
  + ctor-флаги `QMF_INACTIVE|QMF_DISABLESCAILING` (C ctor BackgroundBitmap;
  dedup-база их не ставила — курсор садился на фон).

Тесты: `28 passed; 0 failed; 0 ignored` (baseline 21 + 7 FULL MENU:
draw pic-порядок/скрытые resume-disconnect/status-центровка, ESC+Enter,
стрелки wrap/skip inactive, mouse click newGame, banner через draw).
Doc-tests `0 passed`. Команда:
`CARGO_TARGET_DIR=/tmp/opencode/rt-b190menu2 cargo test`.

Спека для W3-B127: подключить `MainDrawBackend` адаптером к `UiBackend`
(`pic_set/pic_draw_additive*/fill_rgba/UI_FillRect/UI_DrawPic`,
`draw_console_string/draw_set_text_color`+`console_string_len`,
`draw_string`); `UiStaticSnapshot` заполнить из `uiStatic`
(scaleX/Y, xOffset/yOffset, realTime, buttons_draw_width/height,
buttons_width, цвета, ConsoleCharacterHeight, ui_borderclip);
`MenuMain::draw` звать из `UiStatic::draw_final_credits`-цепочки/`update_menu`
после `main_menu` Show. Сохранить порядок: background, banner logo,
pic-кнопки по `items`, угловые bitmap, Framework status последним.
Спека для W2-B019: ничего напрямую (cl_main не рисует меню); косвенно —
`CL_IsActive()` (client_in_game && !cl_background) уже за трейтом
`MainEngine::cl_is_active`, интегратор W3-B127 раскрывает.
