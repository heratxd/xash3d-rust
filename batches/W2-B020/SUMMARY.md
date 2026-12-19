# W2-B020

PASS 1 порт. Центральный cargo test: PASS (19 passed, 0 failed) — BATCH_TEST_REPORT2.md.

Порт `xash3d/engine/client/cl_menu.c` (1154 строки) в standalone crate: взаимодействие движка с Menu DLL (`menu.dll`/`libxashmenu.so`).  Что портировано реально (чистая логика, покрыта тестами): - проброс вызовов в Menu DLL при загруженной библиотеке и дефолты без неё   (`UI_*`, `Host_Credits`); - геометрия `PIC_Scissor`/`PIC_DrawGeneric` (UV, разм

## API
- pub fn: 92 — apply_userinfo, bound, change_instance_target, char_should_skip, char_uv, check_game_dll_decision, client_cmd_text, client_join_text, convert_game_info, convert_mods_info, default_extension, format_cvar_value, format_g, host_credits, host_end_game_message, host_new_game_target, info_value_for_key, logo_path, logo_time_advance, menu_dll_candidates, new, pfn_change_instance, pfn_check_game_dll, pfn_client_cmd, pfn_client_join, pfn_cvar_set, pfn_cvar_set_value, pfn_draw_character, pfn_enable_text_input, pfn_fill_rgba, pfn_get_clipboard_data, pfn_get_files_list, pfn_get_game_info, pfn_get_games_list, pfn_get_player_model
- pub типов: 17 — AddTouchButtonToListFn, ClEntity, EngineHost, GameInfoIn, GameInfoOut, GameuiDraw, Himage, MenuDll, MenuState, NetAdr, PicDrawPlan, PlayerInfo, RefParams, Rgba, TouchButtonFn, UiGlobalVars, Wrect
- pub const: 24
- todo!() в коде: 0 (после REALIZATION ниже; было 1)

NEEDS: dedup локальных типов с остальными батчами при интеграции (помечены в коде); движковые зависимости — за трейтами.

## REALIZATION (W2-B020 cleanup, 2026-12-14)

- Единственный оставшийся `MenuState::ui_load_progs` (`todo!()` в PASS 1) заменён реальным телом по C `UI_LoadProgs` (`cl_menu.c:1074`): unload предыдущего инстанса → кандидаты `menu_dll_candidates("<dll_path>/<MENUDLL>", "../<MENUDLL>", "<MENUDLL>")` → `FS_AllowDirectPaths(true)` только на фолбэках и `false` на успехе/полном отказе → проверка экспорта `GetMenuAPI` (нет: `free_menu_library` + `MsgDev NOTE "UI_LoadProgs: can't init menu API\n"`, return false, пул ещё не аллоцирован) → `Mem_AllocPool` → `GetMenuAPI` (отказ: free lib + тот же NOTE + free pool) → `use_text_api = GiveTextAPI`-экспорт и его результат → опциональный экспорт `AddTouchButtonToList` → конвертация `SI.games`/текущей игры (`setup_game_infos`) → `globals.developer = host.developer` → `pfnInit` → true.
- Загрузчик Menu DLL — за существующим трейтом [`EngineHost`], только аддитивно (12 новых методов с нейтральными дефолтами `false`/`None`/пусто/no-op, существующие impl'ы не ломаются): `try_load_menu_library`, `fs_allow_direct_paths`, `menu_dll_path`, `menu_dll_name`, `menu_export_present`, `menu_get_menu_api`, `menu_alloc_pool`, `menu_give_text_api`, `menu_add_touch_button_export`, `menu_games`, `menu_current_game`, `host_developer`. Боевой интегратор переопределяет их реальными `Com_LoadLibrary`/`Com_GetProcAddress`/`GetMenuAPI`/`FS_AllowDirectPaths`/`SI`/`host.developer`. Сигнатура `ui_load_progs(&mut self, host: &dyn EngineHost) -> bool` и остальной публичный API не менялись.
- Тесты: `load_progs_is_todo` (should_panic) заменён на 8 сценариев: нейтральные дефолты (return false, перебор 3 кандидатов, direct on/off), успех с 1-го кандидата (полный порядок пул→GetMenuAPI→GiveTextAPI→touch, `pfnInit`, игры, developer), фолбэк на 2-й кандидат с порядком direct-toggles, все кандидаты мимо, нет экспорта `GetMenuAPI`, отказ `GetMenuAPI` (free lib+pool), нет text-api/touch, reload с предварительным unload (shutdown старого). Прочие 18 тестов PASS 1 сохранены; мёртвые хелперы мока `MockDll` убраны (warning).
- Проверка: `CARGO_TARGET_DIR=/tmp/opencode/real-w2b020 cargo test` — **26 passed, 0 failed** (0 unit + 26 в `tests/api.rs` + 0 doc), без ворнингов; `todo!` в `src/`/`tests/` не осталось. Перед работой диск проверен (mtime/md5 стабильны, параллельного писателя нет); правки только в этом батче.
