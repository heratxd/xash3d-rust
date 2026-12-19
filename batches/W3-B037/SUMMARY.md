# W3-B037 — touch.c (1877) + touch.h (47) → Rust

Crate: `batches/W3-B037/`, logic in `src/lib.rs`, package `w3_b037`, edition 2021, zero deps.
PASS 1: files only; central `cargo test` by orchestrator (not run here).

## API done (real logic)

Types: `TouchEventType{Down,Up,Motion}`, `TouchButtonType{Command,Move,Joy,Dpad,Look}`
(+ `from_command` keywords `_look/_move/_joy/_dpad`), `TouchState{None,Edit,EditMove}`,
`TouchRound{None,Grid,Aspect}`, `TouchButton`, `TouchDefaultButton`, `TouchSystem`
(list_user/list_edit as `Vec`, C pointers → indices), `TouchSettings` (cvar defaults
from Touch_Init; `touch_enable=false` desktop default of `DEFAULT_TOUCH_ENABLE`),
`TOUCH_FL_*` constants (from mobility_int.h), `TOUCH_COMMANDS[23]`, `TOUCH_SHUTDOWN_COMMANDS[20]`
(shutdown omission of deleteprofile/fade/toggleselection kept faithful).

Header API (all implemented): `draw` (Touch_Draw), `touch_edit_clear`,
`set_client_only`, `remove_button`, `hide_buttons`, `add_client_button`,
`add_default_button`, `init_config`, `write_config`, `init`, `shutdown`,
`get_move`/`get_move_into`, `reset_default_buttons`, `touch_event` (IN_TouchEvent),
`touch_key_event` (Touch_KeyEvent).

Core math/logic (REAL, unit-tested):
- `touch_check_coords` — min size 2 grid cells, [0,1] shift-clamp, grid rounding X/Y
  (GRID_X/GRID_Y/GRID_COUNT_Y macros); `grid_x/grid_y/grid_count_*` helpers.
- Layout: `load_defaults` (aspect recompute, incl. `'#'` char-ratio branch),
  `add_client_button` (round=aspect → `y2=y1+(x2-x1)*(SCR_W/SCR_H)*aspect`), editor init layout.
- Hit-testing: strict bounds front-to-back; command down/up (`+cmd`→`-cmd`),
  PRECISION flag; move/joy/dpad init (center + instant values, dpad round),
  look init; finger-conflict guards + recovery loops; move/look release.
- Motion: move (zone-relative), joy (center-relative × joy_radius), dpad
  (round × dpad_radius), all clamped [-1,1]; look with precise amount and
  nonlinear look (exp/pow rescale, tiny-motion NaN guards) → yaw/pitch.
- Editor: enable/disable edit, `edit_move` shift + resize by second finger,
  `button_edit` (top-left cell toggles edit buttons, edit-list press,
  bring-command-to-front, NOEDIT skip), selection + hide-button texture update,
  toggle selection, reload config.
- Visibility: clientonly, edit-forces-visible, HIDE, SP/MP by max_clients.
- Draw logic: fade update toward fadeend, highlight multiply (pressed,
  non-client), alpha×fade, stroke frame rects, editor overlays, grid lines,
  selection info block, move indicator geometry; `draw_texture`,
  `draw_character`/`draw_text` (line wrap on `\n`/`;`, alpha premultiply).
- Config: `write_config_text`/`config_text` (cvar block `%f`, buttons with
  DEF_SHOW/DEF_HIDE flag fixup, CLIENT skip, escaped command),
  `export_config` (presets path rename + aspect + touch_roundall trailer),
  `generate_code_text` (color-change dedup, round=2/1/0 rule), `write_config`
  .new/.bak rename dance via host FS. `escape_command`, `file_base` helpers.
- Command wrappers (`*_cmd`, argv incl. name at [0]): addbutton (12/8/4-arg
  forms + flags/aspect), setcolor/settexture/setflags/setcommand/show/hide/
  fade/stroke/list (host UI callback + configchanged)/deleteprofile/
  generate_code/export_config argc guards (usage strings incl. C typos).
- Pattern matching: `is_match` + faithful `str_icmp_ext` port (case-insens,
  `?`, `\` escape, `*` starcmp incl. raw-char-after-`*` and pattern-exhausted
  quirk). `atoi`/`atof` prefix parsers (c-fn wrappers). `bound`.

touch.h API: 14/14 declared functions present (IN_TouchSetCommand/SetTexture/
SetColor were commented out in C — ported as `set_command/set_texture/set_color`).

## Stub / via trait `TouchHost` (dedup — central engine later)

All platform calls go through `TouchHost` (default no-op impls + `NullTouchHost`):
- Rendering: `set_color`, `set_render_mode`, `draw_stretch_pic` (R_DrawStretchPic),
  `draw_string` (Con_DrawString), `load_texture` (GL_LoadTexture), `fill_image`.
- Font: `font_valid/font_texture/font_char/font_char_width/font_char_height` (creditsFont).
- Input/menu: `key_dest`, `mouse_move`, `key_event`, `enable_text_input`,
  `con_bottom/page_up/page_down`, `vgui_active/mouse_move/key_event`,
  `client_touch_event` (pfnTouchEvent), `mouse_position`, `max_clients`,
  `screen_wh/screen_wh_int`, `frame_time`, `char_height_ratio` (scrInfo).
- SDL/platform: `set_mouse_visible`, `sdl_set_client_only` (SDL relative-mouse +
  cursor + deactivate), `android_separate_mouse_and_touch` hint.
- FS/system: `fs_exists/fs_write/fs_delete/fs_rename`, `check_parm`
  (-nowriteconfig), `update_screen_info`, `exec_command` (Cbuf), `msg`,
  `register_command/unregister_command`, `ui_add_touch_button`.
- Minimal local types marked dedup: `TouchSettings` (cvars), `KeyDest`,
  `RenderMode`, `FontChar`, `K_MOUSE1=241`.

## NEEDS (orchestrator / integration)

1. Central `cargo test` run (PASS 1 did not execute cargo).
2. Merge dedup items into central crates: cvars (`TouchSettings` ← Cvar system,
   incl. `touch_enable` default per-platform and `joy_texture_modified` flag),
   scr_width/height, CL_GetMaxClients, host.frametime, cls fillImage/creditsFont,
   FS, Cbuf, Cmd registration, SDL hints/mouse, `Q_timestamp` year
   (`current_year_str()` placeholder returns "YEAR").
3. `Com_EscapeCommand` full semantics (currently quote/backslash only).

## Intentional divergences (documented in code)

- C `Touch_RemoveButtonFromList(list,…)` searches `list_user` hardcoded even for
  the edit list (linked-list corruption on name clash). Port: user-list dedup is
  faithful; edit-list adds never dedup — preserving the duplicate "close" editor
  buttons Touch_InitEditor relies on, without the corruption.
- `grid_count<=0`: C divides by zero; port yields 0 and skips grid ops.
- Button indices instead of raw pointers: indices adjusted on remove/reorder;
  move button on edit list not tracked (edit buttons are commands only).
- Strings truncated to C array capacities (name 31, texture/command 255 chars).
- WriteConfig move_indicator written as i32 (C `%d` on cvar integer).

Tests: in-module suite with recording `TestHost` (coords/grid, hit-test +/-, move/
joy/dpad/look incl. nonlinear & precision, conflicts, visibility, wildcards,
aspect layouts, editor flow, fade, config text/file dance, codegen, menu/console
branches, gates, cmd parsers, font text, init_config, key-event emulation).

## FIX PASS (2026-12-12)

Было 22 passed / 4 failed → стало 26 passed / 0 failed (`cargo test` GREEN).
Прод-код не тронут — все 4 падения были багами тестов, реализация совпадает с C
(`xash3d/engine/client/touch.c`, `engine/common/crtlib.c`):

- `visibility_sp_mp_clientonly`: в C `Touch_IsVisible` проверка clientonly стоит
  ДО `state >= state_edit`, поэтому edit не воскрешает non-CLIENT кнопку в
  clientonly. Тест теперь фиксирует этот порядок + отдельно проверяет override
  MP-правила при выключенном clientonly.
- `wildcard_match_and_hide`: `Touch_IsMatch` зовёт `Q_stricmpext` только если в
  паттерне есть `*`, иначе только `strncmp(...,32)==0`. `is_match("jum?","jump")`
  в C — false; сам `str_icmp_ext("jum?","jump")` — true (проверяется отдельно).
- `client_button_aspect_and_flags`: `Touch_AddClientButton` сначала гоняет
  `IN_TouchCheckCoords` (grid 50 по умолчанию): `GRID_COUNT_Y=37.5`, y1 снапится
  в `4/37.5=0.106667`; итог `y2 = 0.106667 + 0.2*(800/600) = 0.373333` (тест ждал
  0.366667 без грид-снапа).
- `key_event_emulation`: `Touch_KeyEvent` в clientonly доходит только до CLIENT
  кнопок (`Touch_ButtonPress` скипает невидимые). Тесту выставлен `TOUCH_FL_CLIENT`
  на кнопке jump.
