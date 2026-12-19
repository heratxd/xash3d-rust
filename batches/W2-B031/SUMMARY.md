# W2-B031 — `xash3d/engine/client/keys.c` → Rust (crate `w2_b031`)

## Файлы
- `Cargo.toml` — package `w2_b031`, edition 2021, ноль зависимостей.
- `src/lib.rs` — порт модуля (~880 строк C → Rust).
- `tests/api.rs` — интеграционные тесты (37 тестов).
- `SUMMARY.md` — этот файл.

## API done (полный порт логики файла)

Константы и типы:
- 107 констант `K_*` из `engine/keydefs.h` — сверено скриптом: 107/107, имена совпадают.
- `MAX_STRING = 256` (`common/common.h`) — integrator: dedup.
- Enum'ы (все `#[repr(C)]`, значения как в C) — integrator: dedup:
  `host_state` (8 вариантов, `HOST_INIT..HOST_CRASHED`, `common/common.h`),
  `keydest_t` (4: `key_console=0, key_game, key_menu, key_message` + `as_c_int/from_c_int`,
  `common/common.h`), `connstate_t` (6: `ca_uninitialized..ca_cinematic`, `client/client.h`).
- `engine_key_t { down: bool, repeats: c_int, binding: Option<String> }` (keys.c;
  `Option<String>` вместо `const char *` + `copystring`).
- `keyname_t { name, keynum, binding }` (`client/input.h`).
- `KEYNAMES` — таблица `keynames[]` точно: **91 запись**, порядок/имена/keynum/дефолтные
  биндинги сверены скриптом с C (91/91; терминатор `{NULL,0,NULL}` заменён срезом).
- `KEY_COMMANDS` (6): `bind/unbind/unbindall/resetkeys/bindlist/makehelp` с описаниями из `Key_Init`.

Свободные функции — настоящая логика, не заглушки:
- `Key_StringToKeynum`: пусто→-1, 1 байт→сам байт, `0xNN` ровно 4 байта с квирком C
  (цифры только `0-9`/`a-f` нижним регистром, прочее→0), иначе case-insensitive поиск по таблице.
- `Key_KeynumToString`: `-1`→`<KEY NOT FOUND>`, вне 0..=255→`<OUT OF RANGE>`, printable
  (кроме `"` и `;`)→символ, иначе первое имя в таблице, иначе `0xNN`.
- `Com_EscapeCommand(old, scripting, len)` (+ обёртка `com_escape_command`) —
  integrator: dedup, оригинал в `common/con_utils.c`; усечение по `len` как в C.
- `parse_key_up_commands` / `parse_key_down_plus_commands` — вынос чистого разбора
  `;`-сегментов из `Key_AddKeyUpCommands` и `+`-ветки `Key_Event` (чанки `Cbuf_AddText`).

`KeyState` (вместо глобалок `keys[256]` + полей `cls`/`host`):
`keys`, `key_dest`, `keybind_changed`, `host_state` (зеркало `host.state`). Методы 1:1 с C:
`new/Default`, `Key_Init`, `init_defaults`, `Key_IsDown`, `Key_IsBind`, `Key_SetBinding`
(ESC нельзя переназначить при занятом биндинге; флаг `keybind_changed` только при смене
значения и `host_state != HOST_INIT`; пустой биндинг не хранится), `Key_GetBinding`,
`Key_GetKey`, `Key_Unbind_f`, `Key_Unbindall_f`, `Key_Reset_f` (ESC переживает reset —
как в C), `Key_Bind_f` (включая `_force_write` и запрос без команды),
`Key_WriteBindings`/`write_bindings_with_scripting` (`unbindall\n` + `bind …`, escape по `MAX_STRING`),
`bindlist_lines`/`Key_Bindlist_f`, `Key_AddKeyUpCommands`, `Key_Event` (вся цепочка:
autorepeat-правило, console-key `` ` ``/`~`, спецобработка ESC по dest, menu printable+SHIFT,
`-cmd` на key-up даже в консоли, cinematic-гард, `mouse_visible`-гард),
`Key_EnableTextInput`, `Key_SetKeyDest`/`Key_SetKeyDest_c` (включая `IN_ToggleClientMouse`
до свитча и ветку ошибки), `Key_ClearStates`, `CL_CharEvent`.

Аргументы консольных команд: `argv: &[&str]`, `argv[0]` — имя команды (как `Cmd_Argv` в C).
`Key_WriteBindings` возвращает `String` вместо `file_t *`.

## Stub / integrator: dedup

Все внешние зависимости свёрнуты в трейт `KeyHooks` (дефолты — no-op/нейтральные
значения), помечен `integrator: dedup`. Реальное поведение — снаружи:
- запросы: `client_state` (дефолт `ca_active`), `mouse_visible`, `con_visible`,
  `is_background`, `menu_use_text_api`, `host_textmode`, `xashds_hacks`,
  `refdef_paused`, `has_client_dll`;
- действия: `register_command`, `cbuf_add_text/execute/insert_text`, `msg/msg_dev`,
  `toggle_console`, `console_key`/`message_key` (это `Key_Console`/`Key_Message` из
  `console.c` — вне портируемого файла, здесь только вызовы), `ui_key_event/ui_char_event`,
  `con_char_event`, `vgui_key_event`, `touch_key_event`,
  `client_key_event` (дефолт `true` — разбирать binding локально),
  `client_clear_states`, `toggle_client_mouse(new: c_int, old)`,
  `enable_text_input` (платформенная SDL/Android-развилка из `Key_EnableTextInput`),
  `set_active_menu`, `set_refdef_paused`, `host_error` (в C `Host_Error` фатальна,
  здесь только хук).
- `makehelp` (`Key_EnumCmds_f`, `con_utils.c`) не портировался — в таблице команд
  только регистрация имени/описания.
- `CL_CharEvent`: гард от `` ` ``/`~` воспроизведён как `cfg!(windows)` (в C `#ifdef _WIN32`).

Отступления ради безопасности (на валидных входах поведение совпадает):
keynum вне 0..=255 в state-методах → no-op/`None`/`false` вместо UB; строки биндингов
не урезаются по `cmd[1024]`.

## NEEDS
- Интегратор: реализовать `KeyHooks` поверх настоящих подсистем (Cmd/Cbuf/Console/UI/VGUI/
  Touch/client DLL/input), синхронизировать `KeyState.host_state` с `host.state` и при
  необходимости прокинуть cvar `cmd_scripting` в `write_bindings_with_scripting`
  (дефолт `Key_WriteBindings` = `false`, как дефолт cvar `"0"`).
- Слить dedup-типы с каноническими крейтами: `K_*` (`keydefs.h`), `host_state`/`keydest_t`/
  `MAX_STRING` (`common.h`), `connstate_t` (`client.h`), `Com_EscapeCommand` (`con_utils.c`),
  `keyname_t` (`input.h`).

## Тесты
`cargo test`: **37 passed, 0 failed** (0 unit, 37 интеграционных, 0 doc).
Покрытие: форма таблицы (91 запись, уникальность keynum, порядок MOUSE2/MOUSE3);
107/107 констант `K_*` и 91/91 записей таблицы сверены скриптами с C;
roundtrip имя→номер→имя (spot-check по 36 именам + printable-символы), hex-квирки
`0xAB`/`0xzz`/`0X1b`; bind/unbind/unbindall/reset (вкл. ESC-иммьютабл и `_force_write`),
флаг `keybind_changed` при HOST_INIT/FRAME и регистре, write-bindings + escape
(кавычки, `$$`, усечение по len), bindlist; разбор up/down `+cmd` (`;`, пробелы после `;`,
down-only сегменты, trailing `;`); `Key_Event` (autorepeat-исключения BACKSPACE/PAUSE,
console-toggle `` ` ``/`~`, все ESC-пути по dest, cinematic, mouse_visible, menu+SHIFT,
client-handled ветка), `Key_SetKeyDest` (все dest, невалидный 99, xashds-хак с паузой),
`Key_ClearStates`, `CL_CharEvent` dispatch.
