# W3-B176 — AdvancedControls.cpp → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/menus/AdvancedControls.cpp` (235 строк), класс `CAdvancedControls : public CMenuFramework`.
Крейт: `batches/W3-B176/`, package `w3_b176`, edition 2021, **zero deps**, `src/lib.rs` (1409 строк с тестами).

## API done — 8/8 функций файла, все реальные

Класс `CAdvancedControls` (база — композиция `framework: CMenuFramework` вместо наследования, поля виджетов `done/input_dev/crosshair/invert_mouse/mouse_look/look_spring/look_strafe/look_filter/autoaim/sensitivity`):

- `init(eng)` — `_Init`: баннер `ART_BANNER`, все `SetNameAndStatus`/`QMF_NOTIFY`/координаты (72×: inputDev 230, crosshair 280, invert 330, mlook 380, spring 430, strafe 480, filter 530, autoaim 580, sensitivity 660, done 680), `sensitivity.Setup(0.0, 20.0, 0.1)`, серость `inputDev` при `CL_IsActive() && host_serverstate == 0`, `AddItem` в порядке background/banner/done/inputDev/…/sensitivity; колбэки C отражены диспетчерами `press_done`/`press_input_dev`/`toggle_invert_mouse`/`toggle_mouse_look` + полем `on_released: PicButtonAction`.
- `vid_init(eng)` — `_VidInit` = только `get_config`.
- `get_config(eng)` — как в C: `invertMouse.bChecked=true` только при `m_pitch<0` (без else, прямое поле); `mouseLook` по `KEY_GetState("in_mlook")` (`state & 1`, нет кнопки → grayed+checked); линковка cvar в порядке crosshair/lookspring/lookstrafe/look_filter/sv_aim/sensitivity; финал `toggle_look_checkboxes(false)`; invert/mouseLook не линкуются.
- `pitch_invert(eng)` — знак `m_pitch` при несовпадении с `invertMouse.bChecked` (`-m_pitch`), при 0 — ничего.
- `toggle_look_checkboxes(write, eng)` — spring/strafe серые при включённом mlook; при `write`: `+mlook\nbind _force_write\n` / `-mlook\nbind _force_write\n` (`ClientCmd(FALSE, …)`).
- `save_and_pop_menu(eng)` — `WriteCvar` по порядку C; `m_filter` только при непустой строке `GetCvarString("m_filter")`, значение — `look_filter.b_checked` как float; затем `toggle(true)` и база (`trysaveconfig\n` + hide).
- Свободные: `ui_adv_controls_precache(eng)` (`PIC_Load(ART_BANNER)`), `ui_adv_controls_menu(screen)` (`Show()`), глобал-зеркало статика `uiAdvControls` — `global_adv_controls()`.
- Draw (своего `Draw` у экрана в C нет): `draw_commands()`/`draw(&mut dyn UiDraw)` — снимки виджетов в порядке `AddItem`; `RecordingUi` для тестов.

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- Типы: `Point`/`Size`, `KButton{state}` (`kbutton_t` без `next`), `QMF_GRAYED/QMF_DROPSHADOW/QMF_NOTIFY`, `EDefaultBtns::Done=19`/`PC_DONE` (остальные значения enum опущены).
- Виджеты-минимумы: `MenuBaseItem` (pos/size/iFlags/name/status + SetCoord/SetNameAndStatus/SetGrayed дословно), `CMenuBitmap`+алиасы Banner/Background, `CMenuEditable` (только `CVAR_VALUE`: force-link → `SetOriginalValue`/`SetCvarValue`/`WriteCvar`, без onCvar*-колбэков; `bUpdateImmediately=false` как у zero-init статика), `CMenuCheckBox` (ctor 32×32/cb_*-картинки/`UpdateEditable = !!GetCvarFloat`, `toggle` как KeyUp без звука/фокуса), `CMenuSlider` (ctor 200×14/range=1.0, `Setup`/`SetCurrentValue` тернарный кламп/`UpdateEditable`), `CMenuPicButton` (`SetPicture(EDefaultBtns)`, `on_released`-действие enum'ом), `CMenuFramework` (name/background/banner/items + `show`/`hide`/`save_and_pop_menu` из BaseWindow.cpp; стек окон и анимации опущены, состояние — флаги `shown/popped`).
- За трейтами: `EngFuncs{get_cvar_float, get_cvar_string, cvar_set_value, client_cmd, key_get_state, pic_load, cl_is_active}`, `InputDevicesOpener{ui_input_devices_menu}`, `UiDraw{draw_item}` + `RecordingUi`/`DrawCmd`.

## NEEDS (для сведения в общий крейт)

- Реальные `EngFuncs`/`CL_IsActive`/`PIC_Load`/`KEY_GetState`+`kbutton_t`, локализация `L(..)` (ключи пока хранятся как есть), настоящий `CMenuFramework`/`CMenuBaseWindow` (стек, `Hide`/`Show`, анимации, наследование вместо композиции), настоящие `CMenuCheckBox`/`CMenuSlider`/`CMenuPicButton` (Draw/KeyUp-звук/фокус, картинки, onCvar*-колбэки Editable), `UI_InputDevices_Menu` (`InputDevices.cpp`), регистрация `ADD_MENU(menu_advcontrols, …)`, `CMenuBannerBitmap`/`CMenuBackgroundBitmap` целиком.
- Сохранённые квирки C: `invertMouse` без else при `m_pitch >= 0`; прямая запись `bChecked` в `GetConfig` не синхронизирует `m_flValue` (invert/mouseLook и не пишутся в `SaveAndPopMenu` — эффект через `PitchInvert`/`+mlook`); пропуск `m_filter` при пустой строке.

## Тесты

11 юнит-тестов в `lib.rs`: layout/порядок `AddItem`, серость inputDev, `GetConfig` (mlook есть/нет/выкл), матрица `PitchInvert` 6 случаев, команды `ToggleLook`, порядок `SaveAndPopMenu` + guard `m_filter`, диспетчеры onChanged, precache/show/inputDev, draw-порядок, клампы слайдера. Проверены локально `rustc --test` (11/11 ok, без `target/` в крейте); центральный `cargo test` — оркестратор (PASS 1).

## DEDUP wave2E

Канон: `xash3d-rs/xtypes` (`xtypes = { path = "../../xash3d-rs/xtypes" }` добавлен в `Cargo.toml`; `xtypes` не правился).

- **Заменено (2)**: `Point { x, y: i32 }`, `Size { w, h: i32 }` (Coord.h/Primitive.h) — локальные определения и `impl new` удалены, `pub use xtypes::{Point, Size};` (публичные имена сохранены). Канонический `new` тождествен по сигнатуре (const fn — суперсет). Доступы к полям без изменений.
- **Rect**: в файле отсутствует — мигрировать нечего. **KEPT локально: ничего** (beyond-canon impls/полей у Point/Size нет).
- **Тесты** (`CARGO_TARGET_DIR=/tmp/opencode/dedup2e-W3-B176 cargo test`): `test result: ok. 11 passed; 0 failed; 0 ignored` (+ doctests `0 passed`). Baseline до миграции — тот же счётчик 11.
