# W3-B199 — TouchEdit.cpp → Rust (PASS 1, файлы только)

Источник: `xash3d/mainui/menus/TouchEdit.cpp` (118 строк).
Крейт: `batches/W3-B199/`, package `w3_b199`, edition 2021, **zero deps**, `src/lib.rs`.

## API done — вся логика файла (5/5), реально

- `CMenuTouchEdit::new()` — ctor `CMenuFramework("CMenuTouchEdit")`; `save_touch_enable = 0.0` (zero-init статика в C), скрыто.
- `show(host)` — дословно TouchEdit.cpp:44-53: `save_touch_enable = GetCvarFloat("touch_enable")`; `CvarSetValue("touch_enable", 1)`; `CvarSetValue("touch_in_menu", 1)`; `ClientCmd(FALSE, "touch_enableedit")`; затем базовый `Show` (флаг `shown`). Без гарда от повторного Show — как в C++.
- `hide(host)` — дословно 55-62: восстановить `touch_enable` из сохранённого; `touch_in_menu=0`; `ClientCmd(FALSE, "touch_disableedit")`; затем базовый `Hide`.
- `draw(host)` — 74-81: если `GetCvarFloat("touch_in_menu") == 0.0` → `hide(host)` + `UI_TouchButtons_GetButtonList()`, иначе ничего (рисует движок). `draw_animation()` — 64-67: всегда `true`.
- `key_down(key, host)` — 88-97: Escape (`UI::Key::IsEscape`: `K_ESCAPE=27` или `K_B_BUTTON=K_AUX2=208`) → `hide` + `PlayLocalSound(uiSoundOut)` + `true`; прочие клавиши → `false` без вызовов.
- `ui_touch_edit_precache()` — тело пустое (104-107), как в C; `ui_touch_edit_menu(menu, host)` — `uiTouchEdit.Show()` (114-117); `ui_touch_edit()` — глобальный `static uiTouchEdit` через `OnceLock<Mutex<..>>`; `MENU_TOUCHEDIT` — `ADD_MENU(menu_touchedit, …)`.
- Константы дословно: `K_ESCAPE=27`, `K_B_BUTTON=208` (`engine/keydefs.h`), `UI_SOUND_OUT="media/launch_dnmenu1.wav"` (`BaseMenu.cpp:56`).
- 14 юнит-тестов в `lib.rs` (по заданию PASS 1 не гонялись — центральный cargo test оркестратора): ctor/zero-init, порядок и значения Show/Hide (включая повторный Show и Hide без Show), Draw-автоскрытие и no-op ветка, `draw_animation`, Escape обеими клавишами + pass-through прочих, precache, `MENU_TOUCHEDIT`, глобал-статика, константы.

## Stub / dedup (зависимости локально, помечены `dedup` в коде)

- Трейт `TouchEditHost`: `get_cvar_float` / `cvar_set_value` / `client_cmd(execute_now, cmd)` / `play_local_sound` (`enginecallback_menu.h:100-125`, там `FALSE` → `false`), `touch_buttons_get_button_list` (`UI_TouchButtons_GetButtonList`, тело в `menus/TouchButtons.cpp` — вне этого файла).
- `UI::Key::IsEscape` — локальная `is_escape()` + константы `K_ESCAPE`/`K_B_BUTTON` (dedup из `Utils.h`/`keydefs.h`), без cfg `XASH_DISABLE_FWGS_EXTENSIONS`.
- `uiSoundOut` — константа `UI_SOUND_OUT` не-CS16CLIENT ветки; `CS16CLIENT` ветка (`""`) не моделируется.
- База `CMenuFramework`/`CMenuBaseWindow` — только `name` + флаг `shown` вместо window stack; элементов меню нет (меню пустое по замыслу оригинала).
- `MenuEntry`/`MENU_TOUCHEDIT` — dedup `CMenuEntry`+`ADD_MENU` (без связного списка меню).

## NEEDS (для сведения в общий крейт)

- Реальные `EngFuncs::GetCvarFloat`/`CvarSetValue`/`ClientCmd`/`PlayLocalSound`, настоящий `UI_TouchButtons_GetButtonList` (TouchButtons.cpp), наследованный `CMenuFramework` (window stack в Show/Hide вместо флага), общий `UI::Key::IsEscape` и `uiSoundOut` (с `CS16CLIENT`-веткой), `CMenuEntry`-список и регистрация `menu_touchedit`; движковый рендер/редактор touch-кнопок за кадром этого меню — заменить dedup-стабы общими типами.
