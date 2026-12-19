# W3-B200 — TouchOptions.cpp → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/menus/TouchOptions.cpp` (462 строки).
Крейт: `batches/W3-B200/`, package `w3_b200`, edition 2021, **zero deps**, `src/lib.rs`.

## API done — вся логика файла (14/14 функций + модель), реально

- `CProfiliesListModel` (вложенный в C): ctor как `CStringArrayModel(profileDesc, 95, 0)` (`m_i_offset=95`, `m_i_count=0`), `profile_desc: Vec<String>` на `UI_MAXGAMES=1024` строки, `i_highlight`/`first_profile`.
- `CProfiliesListModel::update(host)` — дословно строки 92–136: `Presets:` → список `touch_presets/*.cfg` (filebase, лимит 1024) → при пустом списке строка `Presets:` перезаписывается; `Profiles:` + `default` (`first_profile = i_highlight = i`); список `touch_profiles/*.cfg`, `i_highlight` при полном совпадении пути с `touch_config_file` (в C сравнивается не filebase, а полный путь — сохранено); `m_i_count = i`. `get_text(line)` — `profileDesc[line]` (OOB → `""` вместо UB), `get_rows()`.
- `com_file_base()` — порт `Utils.cpp:COM_FileBase` байт-в-байт (dedup-хелпер движка, нужен самому файлу).
- `CMenuTouchOptions::new()` — ctor `CMenuFramework("CMenuTouchOptions")`, все контролы пустые, `model` с 1024 строками.
- `init(host)` / `_init` — дословно строки 308–407: баннер `ART_BANNER`; `Done`; слайдеры `Look X/Y` (50–500, шаг 5) → `touch_yaw`/`touch_pitch`, `Side`/`Forward` (0.02–1.0, 0.05) → `touch_sidezone`/`touch_forwardzone`; спин `gridsize` (только `szStatusText="Set grid size"`, 25–100 шаг 5, `touch_grid_count` CVAR_VALUE); чекбоксы `Grid`→`touch_grid_enable`, `Enable touch`→`touch_enable`, `Ignore Mouse`→`m_ignore`, `Enable acceleration`→`touch_nonlinear_look`; слайдеры `Power factor` (1–1.7, 0.05), `Power multiplier` (100–1000, 1), `Exponent` (0–100, 1; опечатка `agressive` сохранена). Затем `profiles.SetModel(&model)` (= `model.update`), `UpdateProfilies()`, `onChanged`; `profilename.szName="New Profile:"`, `iMaxLength=16`; кнопки `Reset`/`Delete`/`Activate`/`GameUI_Save` с картинками (`gfx/shell/btn_touch_reset`, `PC_DELETE`, `PC_ACTIVATE`, `gfx/shell/btn_touch_save`); `msgBox.SetPositiveButton("GameUI_OK", PC_OK)`, `msgBox.Link(this)`; `AddItem` — 21 предмет в исходном порядке. Гвард `WasInit` (как `CMenuItemsHolder::Init`).
- `vid_init(ui_width)` — дословно строки 409–441: все `SetCoord`/`SetRect`, `profile_w = 320 + width - 1024`, `other_x = 680 + width - 1024`, `remove.size.w=100`, `apply.size.w=120`.
- `save_and_pop_menu(host)` — `WriteCvar()` 12 контролов в порядке C (grid, gridsize, lookX, lookY, moveX, moveY, enable, nomouse, acceleration, power, multiplier, exponent), затем базовый pop.
- `get_config(host)` — `UpdateEditable()` тех же 12 в порядке C.
- `apply(host)` — дословно: пресет (`exec "touch_presets/<filebase>"`, цикл подбора свободного `touch_profiles/<base> (new).cfg` с break при `snprintf > 255`), default (`exec touch.cfg`), профиль (`exec "touch_profiles/<filebase>"` — без расширения, как в C); всегда `touch_writeconfig`; при отсутствии файла — `touch_config_file=touch.cfg` + индекс на `first_profile`; затем `model.update` + `get_config`.
- `save(host)` — при непустом имени `touch_config_file=touch_profiles/<name>.cfg` (буфер 512), `touch_writeconfig`, `model.update`, `profilename.clear()`.
- `update_profilies(host)` — дословно: grayed-логика `remove`/`apply`, пропуск заголовков (`idx==0 || idx==first_profile-1` → `idx+1`, clamp таблицы по `GetRows`), `isCurrent` считается до переноса индекса — как в C.
- `delete_profile_cb(host)` — guard `idx <= first_profile`, команда `touch_deleteprofile "<desc>"`, `model.update` (без `UpdateProfilies`, как в C).
- `reset_buttons_cb(host)` — те же 10 `ClientCmd` в порядке C (последняя `touch_exp_mult 0` с immediate=true), затем `get_config`.
- `reset_msg_box()` / `delete_msg_box()` — текст + `on_positive` + `show`; `msg_box_fire_positive(host)` — dedup Yes-обработчика: `Hide()` (bAutoHide) затем диспетч в cb.
- `activate(action, host)` — диспетч `onReleased` pic-кнопок (`SaveAndPopMenu`/`ResetMsgBox`/`DeleteMsgBox`/`Apply`/`Save`).
- `ui_touch_options_precache(host)` — `PIC_Load(ART_BANNER)`; `ui_touch_options_menu(opts)` — `Show()`; `ui_touch_options()` — глобальный `static uiTouchOptions` через `OnceLock<Mutex<..>>`; `MENU_TOUCH_OPTIONS` — `ADD_MENU(menu_touchoptions, …)`.
- Константы дословно: `ART_BANNER`, `UI_MAXGAMES=1024` (`BaseMenu.h`), `CS_SIZE=64` (`Utils.h`), ширина строки 95, `UI_MAX_FIELD_LINE=256`, `QMF_GRAYED=1<<1`, `PC_DONE=19/PC_OK=22/PC_DELETE=27/PC_ACTIVATE=63` (`BtnsBMPTable.h`).
- 24 юнит-теста в `lib.rs` (мок-хост моделирует движок: cvar-хранилище, `GetFilesList`, существующие файлы, исполнение `touch_* <float>` и создание файла при `touch_writeconfig`).

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- Трейт `TouchOptionsHost`: `get_files_list(pattern, search_path)`, `get_cvar_string`, `get_cvar_float`, `cvar_set_string`, `cvar_set_value`, `client_cmd(immediate, cmd)`, `file_exists(path, search_path)`, `pic_load` — все `EngFuncs::*` из этого файла.
- `EditableCore` — ядро `CMenuEditable` (`LinkCvar`-хвост `UpdateCvar`/`SetOriginal*`/`SetCvar*`/`WriteCvar`, без `onCvar*`-колбэков и без немедленной записи-пути в Key-обработчиках). Семантика `UpdateEditable` у каждого контрола как в C: слайдер/чекбокс перечитывают движок (`GetCvarFloat` напрямую), спин берёт сохранённое `m_flValue` — поэтому после внешних команд `GetConfig()` спин не освежает (особенность оригинала, сохранена и закреплена тестом).
- `CMenuSlider`/`CMenuCheckBox`/`CMenuSpinControl`/`CMenuField` минимальны: только поля/методы, используемые этим файлом (`Setup`/`LinkCvar`/`WriteCvar`/`UpdateEditable`/`SetCoord`/`SetRect`/`GetBuffer`/`Clear`); без Draw/KeyDown/VidInit-анимаций. У спина только float-`Setup` (модельного варианта нет в этом меню); `Display` без модели = `SetCvarValue` + `"%.*f"` с precision 0. У поля `SetBuffer` без `CutText`-скролла.
- `CMenuTable` минимальна: `current_index`/`SetModel`-флаг/`SetRect`/`onChanged`-флаг; `set_current_index(idx, rows)` повторяет `bound(0, idx, GetRows())` из `Table.cpp` (rows передаёт меню из модели). Вызов `onChanged` при интеракции — на владеющем меню.
- `CMenuPicButton` минимальна: имя/статус/картинка (`ButtonPic::Default(id)|Path`), `flags` с `QMF_GRAYED`, `on_released: Option<PicAction>` вместо `VoidCb`-указателей, `coord`/`size`.
- `CMenuYesNoMessageBox` минимальна: `message`/`on_positive`/`positive_button_{text,pic}`/`linked`/`open`/`b_auto_hide` (ctor C: `bAutoHide=true`); без внутренних yes/no-кнопок и Draw/KeyDown.
- `CMenuFramework`/`CMenuBaseWindow`/`CMenuItemsHolder`/`CStringArrayModel` — композиция полей в самом `CMenuTouchOptions`/`CProfiliesListModel` (`name`/`background`/`banner`/`items`/`was_init`/`shown`; `Show`/`Hide`/`SaveAndPopMenu`-база — флаги вместо window stack). `MenuItem` — enum вместо указателей `AddItem`.
- Защитные отклонения от UB в C (только там, где C неопределён): OOB в `get_text`/`profileDesc` → `""`/пропуск записи; `COM_FileBase` пустой строки/".ext" → `""`; усечения по размерам буферов C (`Q_strncpy` CS_SIZE−1=63 для заголовков, 94 для строки профиля, 255 для `char[256]`, 511 для `char[512]` в `Save`); `WriteCvar`/`UpdateEditable` при пустом имени cvar — no-op (в C `NULL`).
- Строки `L("…")` переданы как есть; резолв локализации — за общим крейтом.

## NEEDS (для сведения в общий крейт)

- Реальные `EngFuncs::*` (`GetFilesList`/`GetCvarString`/`GetCvarFloat`/`CvarSetString`/`CvarSetValue`/`ClientCmd`/`FileExists`/`PIC_Load`); настоящие `CMenuSlider`/`CMenuCheckBox`/`CMenuSpinControl` (с моделью и стрелками)/`CMenuField`/`CMenuTable`/`CMenuPicButton`/`CMenuYesNoMessageBox` целиком (Draw/KeyDown/VidInit, `onChanged`-вызовы таблицы, yes/no), настоящий наследованный `CMenuFramework` (наследование вместо композиции, `AddItem` указателями, window stack в `Show`/`Hide`/`SaveAndPopMenu`, `Init`-гард в ItemsHolder), `CStringArrayModel`/`COM_FileBase`/`Q_strncpy` общими типами, `CMenuEntry`-список и регистрация `menu_touchoptions`, `uiStatic.width` источником для `_VidInit`, локализация `L()` — заменить dedup-стабы общими типами.
