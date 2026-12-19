# W2-B039

PASS 1 порт. Центральный cargo test: PASS (41 passed, 0 failed) — BATCH_TEST_REPORT2.md.

Порт `xash3d/engine/common/cmd.c` (1382 строки) — ядро командной системы Xash3D: токенизация (`Cmd_TokenizeString` поверх `COM_ParseFile` из `common.c`), регистрация/диспетчер команд, алиасы, командный буфер (`Cbuf_*`), построчный `Cbuf_Execute`, встроенные скриптовые команды (`echo/wait/alias/unalias/if/else/cmdlist/apropos/stuffcmds/testfilter/cm

## API
- pub fn: 80 — add, add_client_command, add_command, add_command_box, add_command_ex, add_full, add_game_command, add_restricted_command, alias_f, alias_get, aliases, apropos_f, argc, args, argv, argv_list, buffer_len, buffer_maxsize, buffer_text, cbuf_add_filter_text, cbuf_add_text, cbuf_clear, cbuf_execute, cbuf_init, cbuf_insert_text, clear_output, cmd_exists, cmd_init, cmd_list_f, cmd_lookup_cmds, cmd_remove_command, cmd_shutdown, cmd_unlink, com_parse_file, commands
- pub типов: 9 — AliasInfo, CmdLookup, CmdSource, CmdSystem, CommandFn, CommandInfo, CvarHost, CvarInfo, MemoryCvars
- pub const: 12
- todo!() в коде: 0

NEEDS: dedup локальных типов с остальными батчами при интеграции (помечены в коде); движковые зависимости — за трейтами.
