# W2-B019 — cl_main.c (2419 строк)

Источник: `xash3d/engine/client/cl_main.c`. Крейт `w2_b019`, edition 2021.
Файлы: `src/lib.rs` (2141 строка после REALIZATION + RUNTIME INTEGRATION
секция в конце), `tests/pure_helpers.rs` (37) + `tests/realization.rs` (13) +
`tests/runtime.rs` (6) — все зелёные (56), `todo!()` в src: 0. Deps — см.
RUNTIME INTEGRATION ниже.

## Done (REAL, чистая логика, покрыта тестами)

Константы/лейаут:
- `MAX_TOTAL_CMDS=16`, `MIN_CMD_RATE=10.0`, `MAX_CMD_BUFFER=4000`, `CONNECTION_PROBLEM_TIME=15.0`, `MAX_BACKUP_COMMANDS=16`, `MAX_HEARTBEAT=-99999`, `PORT_SERVER=27015`, `PROTOCOL_VERSION=48`, `CLC_*` (move=2/stringcmd=3/delta=4/userinfo=6), `NET_EXT_*`, `INPUT_DEVICE_*`, CVAR-флаги (ARCHIVE/USERINFO/PRINTABLEONLY/CHEAT/LATCH/READ_ONLY).
- `ConnState` (repr(C), 0..5, порядок как в C — сравнения `<=ca_disconnected`/`>=ca_connected`), `KeyDest` (0..3).
- `DECLARED_GLOBAL_CVARS` — 41 имя convar_t* из шапки файла в исходном порядке (вкл. `cl_lw`, который регистрируется не здесь).
- `CLIENT_CVARS` — 50 шт. из CL_InitLocal (name/default/flags/desc), `CLIENT_COMMANDS` — 48 шт. (name/desc/has_local_handler; `packet` закомментирован в C — отсутствует).

Предикаты (9): `cl_active`, `cl_is_in_game` (dedicated/maxclients>1/key_dest), `cl_is_in_menu/console`, `cl_is_intermission`, `cl_is_playback_demo`, `cl_disable_visibility`, `cl_is_background_demo/map`.

Чистые хелперы (~35 фн.):
- `lerp_point` (CL_LerpPoint 1:1, вкл. мутацию mtime[1] и пороги ±0.01), `compute_packet_loss` (гейт recalc-time + окно по маске), `apply_frame_lerp`+`should_update_frame_lerp`.
- `clamp_updaterate` [10,102], `DriftInterp::drift` (статика 0.1, maxmove=frametime*0.05, bound 0..100, включая форму веток C), `compute_client_interp` (interp_min=max(0.001,1/updaterate), форсинг ex_interp в [min..0.2] с ±0.001, дрейф к исходному значению).
- `clamp_cmd_msec` (>250→100, <=0→1), `move_message_is_dumped` (первые 10), `create_cmd_active`, `light_level`, `write_usercmd_ranges_ok` (from=-1 или [0,128), to∈[0,128)).
- CL_WritePacket ядро: `decide_write_packet` → `Skip|Send|HeldBack` (numbackup=bound(0,cmdbackup,16), 0 при Connected; send при maxclients==1/local&&!limitlocal/realtime>=nextcmdtime&&can_packet/force_send; connection-problem при outgoing-ack>=mask && stale>15s; newcmds=bound(0,…,16), 0 при Connected и на первом пакете из-за сброса lastoutgoing=-1; nextcmdtime), `write_packet_cmd_numbers` (порядок записи (outgoing-i)&mask).
- Connect: `connect_extensions` (splithuff только без huff), `input_devices_bits`, `resend_due` (≥10с), `classify_resend` (0=bad/2=blocked/1=getchallenge), `maxpacket_userinfo_flag` (99<v<40000 → USERINFO).
- Rcon: `com_escape_command` (порт con_utils.c: `"`→`\"`, при scripting `$`→`$$`), `build_rcon_message` (None→err; пустой пароль→первый арг пароль; `0xFF*4`+`rcon pw "arg" …`, обрезка 1024).
- `warn_lost_split_packet` (++==8 → disconnect), `try_save_config_action` (state<=Disconnected → WriteNow).
- `build_internet_query` (`MS_SCAN_REQUEST` + `\nat\…\gamedir\…\clver\…`, лимит 512), `expand_packet_contents` (CL_Packet_f: `\n`→перевод строки, префикс 0xFF*4, кап 2048).
- `match_net_request` (context/type, timeout>now→Answered{ping=now-timesend, clear=!multiple}, иначе Expired+очистка слота).
- `precache_count/step/progress_step` (цикл по precache[i+1], step=count/10, шаги 5.0/75.0), `is_from_connecting_server` (local || ==serveradr).
- `classify_connectionless` (13 видов + UserHandler), `client_connect_plan` (EXT_SPLIT: force 1400 при maxpacket≥40000||<100; maxoutpacket<100→cl_maxpacket после форсинга; splithuff/huff), `updatemsg_prefer_store`.
- `classify_incoming` (connectionless -1 первым, затем state<Connected→Skip, len<8→Runt, foreign→Skip), `is_netsplit_packet` (0xFFFFFFFE), `check_timeout` (local→None до всего; in-state-not-timed-out счётчик НЕ сбрасывает; ++>5→Disconnect), `advance_client_time`.
- `process_file_transition` (id==count-1: state<Connecting→CompletedEarly без сброса, иначе CompletedReset; иначе Advance), `precache_sv_cheats` (argc>2&&atoi≠0→1.0), `escape_action` (menu/credits→Nothing, cinematic→NextMovie, иначе OpenMenu).
- `reconnect_action`+`apply_reconnect_connected`, `apply_disconnect`, `should_client_begin`, `atoi_c`, `bound_i32/f32`.
- Оркестрация над трейтом (REAL): `init_local` (регистрирует таблицы), `cl_quit_f`, `cl_disconnect_f`, `cl_try_save_config_f`, `cl_disconnect`, `cl_drop`, `cl_crashed`, `cl_escape_f` (кроме NextMovie), `cl_userinfo_f/physinfo_f`, `cl_send_cmd` (create+write+modified=false), `cl_clear_state` (engine-clear + дефолты), `cl_send_disconnect_message` (гейт disconnected).

## Stub (todo!) — superseded REALIZATION-проходом ниже

## REALIZATION (W2-B019, замена всех стабов реальными телами)

Проверка по диску перед работой: исполняемых `todo!()` — **43** (27 дефолтов трейта
`ClientHost` + 16 сайтов в свободных функциях), а не 4; все заменены.
`grep 'todo!' src/lib.rs` = 0, слово `todo` в src тоже убрано из комментариев.
`CARGO_TARGET_DIR=/tmp/opencode/real-w2b019b cargo test` — **50 passed** (37 прежних
`tests/pure_helpers.rs` без изменений + 13 новых `tests/realization.rs`), 0 ворнингов.
API прежних pub-сигнатур сохранён; новые швы — только с нейтральными дефолтами трейта,
новые stateful-варианты — отдельными функциями (`*_state`).

Трейт `ClientHost` (REALIZATION): все прежние 27 методов — нейтральные дефолты
(0.0/false/пусто/`change_game_engine`=false), плюс новые швы с дефолтами:
cvar-запросы (`cvar_int/float/string`, `cvar_has_userinfo`, `set_cvar_userinfo`,
`set_cvar_read_only`, `set_userinfo_modified`, `userinfo_string`), адрес/сеть
(`parse_address`→None, `parse_address_nb`→(0,default), `net_config`,
`send_out_of_band`, `send_packet_bytes`, `send_rcon_payload`, `send_to_masters`→false,
`send_connect_packet_engine`, `check_for_resend_engine`; `read_packets_engine` по
умолчанию делегирует в `read_net_message_engine`), движок (`server_running`→false,
`shutdown_local_server`, `disconnect_engine`, `http_clear`, `stop_all_sounds`,
`clear_netchan_engine`, `write_stringcmd_engine`, `startup_demo_header`, `next_movie`,
`predict_movement`, `set_cheat_state_engine`, `third_person_engine`,
`menu_frame_engine`, `vgui_run_frame`, `game_frame_engine`, `vid_check_changes`,
`update_screen_engine`, `render_audio_engine`, `decay_lights_engine`,
`run_cinematic_engine`, `run_console_engine`, `write_gl_video_config_engine`),
метаданные (`game_folder`, `app_version`, `build_num/os/arch`, `id_md5`,
`update_backup`=16, `precache_spawn_count`=0). Новый чистый хелпер `adr_to_string`.

Connect/state (реальные тела по C):
- `cl_send_connect_packet_state`: parse → port по умолчанию PORT_SERVER, qport из
  `net_qport`, `userinfo->modified=false`; не-loopback — `connect_extensions` +
  `input_devices_bits` + lock cvar'ов (READ_ONLY) + useragent `\d\v\b\o\a\i`;
  loopback — unlock + пустой useragent; текст `connect %i %i %i "%s" %d %s\n`.
  Bad address → MsgDev + `connect_time=0`. Старая host-only версия делегирует в шов.
- `cl_check_for_resend`: internet-drain (`cl_internet_servers_f`: NET_Config,
  мастер-запрос, wait/pending из `send_to_masters`), loopback auto-connect,
  окно 10с, NB-парс: bad→MsgDev+Disconnected+очистка serveradr, blocked(2)→
  `connect_time=MAX_HEARTBEAT`, ok→adr/servername/connect_time + `getchallenge\n`.
- `cl_connect_f`: usage; USERINFO-флаги cl_maxpacket/cl_maxpayload через
  `maxpacket_userinfo_flag` + modified=true; `server_running`→SV_Shutdown;
  NET_Config(true,!cl_nat); Msg `server %s`; CL_Disconnect-шов; HTTP_Clear;
  state=Connecting, servername, connect_time=MAX_HEARTBEAT.
- `cl_rcon_f_state`: пароль-гейт, NET_Config(true,false), payload-билдер;
  dest = netchan.remote_address при state>=Connected, иначе parse rcon_address
  (пустой→Msg, порт по умолчанию); NET_SendPacket. Старая версия → шов payload.
- `cl_local_servers_f` (broadcast `info 48`), `cl_query_server_f` (parse→info/Bad
  address), `cl_packet_f` (parse, порт, expand `\n`, send) — реальные.
- `cl_reconnect_f`: S_StopAllSounds для всех не-Disconnected (C-порядок);
  connected-ветка: clear netchan + stringcmd "new" + StartupDemoHeader
  (после apply_reconnect_connected); active→CL_Disconnect-шов + re-arm
  (`reconnecting...`), connecting→MAX_HEARTBEAT.
- `cl_read_packets_state`: read_net → CL_LerpPoint (lerpFrac/lerpBack) →
  thirdperson-шов → frame-lerp → timeout по `check_timeout`+`cl_timeout`:
  6-й таймаут → Msg + disconnect + clear_edicts. Старая host-only → `read_packets_engine`.
- `cl_precache_f`: PrepSound→PrepVideo→sv_cheats→SetCheatState(false)→
  stringcmd `begin %i\n` (spawncount — шов, argv[1] нет в сохранённой сигнатуре).
- `cl_escape_f` NextMovie → шов `next_movie`; `host_client_begin`: guard +
  stateful SendCommand + predict-шов (старый `cl_send_command` → `check_for_resend_engine`).
- `host_client_frame`: advance time → menu/VGui швы → (initialized) game frame,
  ReadPackets(state), VID, PrepVideo/Sound при Active+!prepped, SendCommand(state)+
  Predict при !SV_Active → UpdateScreen → (initialized) audio/lights/cinematic →
  console → framecount++.
- `cl_init`: init_engine-шов + настоящий `init_local` (регистрация таблиц);
  `cl_shutdown`: MsgDev, конфиги только initialized&&!crashed, teardown-шов, сброс initialized.
- `cl_send_cmd`: + `set_userinfo_modified(false)` шов (зеркало &mut bool параметра).

Отклонения логического вида (осознанные): userinfo cvar-объекта нет — `modified`
живёт в шве `set_userinfo_modified` (параметр `&mut bool` прежних функций сохранён);
`clgame.entities` нет — thirdperson вынесен в шов; menu.hInstance нет — гейт в шве
`menu_frame_engine`; spawncount для `begin` — шов `precache_spawn_count`;
rcon-адрес при битом parse — Msg "Bad address" (C игнорирует результат парса);
NUL в конце rcon-payload по-прежнему нет (NEEDS #2 выше не изменился).

Не трогалось: таблицы/константы/прежние тесты, dedup-типы, NEEDS #1/#3/#4/#5/#6
(интеграционные; #6 частично закрыт швом `disconnect_engine`).

- Трейт `ClientHost`: 27 методов, все по умолчанию `todo!()` (realtime/frametime/sv_active/is_dedicated/is_local_client/set_cvar_float/register_cvar/register_command/msg/cbuf_add_text/host_error/sys_quit/stop_demo/send_disconnect_message/clear_state_engine/change_game_engine/clear_edicts/write_packet_bytes/create_cmd_engine/prep_sound_engine/prep_video_engine/read_net_message_engine/connectionless_engine/init_engine/shutdown_engine/ui_set_active_menu/write_config_now).
- Свободные фн. с todo в теле (~17 сайтов): `cl_send_connect_packet`, `cl_check_for_resend` (NET_StringToAdrNB+getchallenge; loopback-ветка реальна), `cl_connect_f` (SV_Shutdown/NET_Config/HTTP_Clear; state/имя/connect_time выставляются), `cl_rcon_f` (адрес+NET_SendPacket), `cl_local_servers_f`, `cl_query_server_f`, `cl_packet_f` (отправка), `cl_reconnect_f` connected-ветка (S_StopAllSounds/Netchan_Clear/BF "new"/StartupDemoHeader), `cl_read_packets` (wiring lerp/prep), `cl_precache_f` (CL_PrepVideo + BF "begin"), `cl_escape_f` NextMovie (SCR_NextMovie), `host_client_begin` (CL_PredictMovement), `host_client_frame` (весь пайплайн, time-advance реален), `cl_shutdown` (WriteOpenGL/VideoConfig), `cl_send_command` (CheckForResend).

## Dedup (минимальные типы под слияние в skeleton)

- `NetAddr` (ty/ip/port), `NetChanStub` (8 полей netchan), `ClientStatic`/`Client` (только поля, нужные cl_main.c; НЕ repr(C)-клон client.h, а логический вид), `NetRequestStub`, `frames_receivedtime: [f64;128]` вместо frame_t. `qboolean` не заводился — предикаты возвращают `bool`.
- CVAR-флаги и `CLC_*`/`NET_EXT_*`/`MAX_REQUESTS` продублированы локально — слить с общими.

## NEEDS

1. Интегратору: заменить dedup-типы на skeleton `netadr_t/netchan_t/client_t/client_static_t/net_request_t/frame_t`; `ConnState`/`KeyDest` сверить с общими enum.
2. `build_rcon_message`: в C payload[4]=0 и длина `Q_strlen(message)+1` — выглядит как усечение по встроенному NUL; проверить реальный путь отправки перед подключением NET_SendPacket (у нас NUL не вставляется).
3. `build_internet_query`: формат Info_SetValueForKey аппроксимирован плоскими `\key\value` — сверить с infostring-крейтом (разделители/эскейп).
4. `expand_packet_contents`: в C нет bounds-check на буфер 2048 — Rust капит; поведение при >2048 отличается намеренно.
5. Cvar `name`: default пуст вместо `Sys_GetCurrentUser()` — интегратор заполняет в рантайме.
6. `cl_quit_f` ходит через stop_demo+send_disconnect_message как прокси CL_Disconnect (в трейты не заведён `client_disconnect`, чтобы не было цикла) — переподключить на реальный disconnect.

## RUNTIME INTEGRATION (W2-B019)

Конкретный `RealClientHost` в `src/lib.rs` (секция RUNTIME INTEGRATION в конце
файла): `svc.cl_init()`/`host_client_frame` поверх него делают реальную работу
headless (без окна/SDL/GPU). Прежний pub API и нейтральные дефолты трейта не
тронуты; прежние 50 тестов зелёные без изменений.

Подключённые path-deps (Cargo.toml, только реально вызываемые API):
`w2_b043` (cvar), `w2_b039` (cmd), `w2_b045` (filesystem), `w2_b055` (net_chan).

Не подключены (shape mismatch, осознанно):
- `w3_b076` (SDL): в `ClientHost` нет SDL/event-шва вообще — точки вызова для
  `RealSdlEvents` в трейтовом пайплайне нет; добавление inherent-поля только
  ради dep потянуло бы линк libSDL2 в headless-тесты без пользы. SDL остаётся
  нейтральным (как vid/ui ниже).
- `w0_b016` (Sizebuf): ни один шов трейта не принимает/не возвращает Sizebuf;
  стейджинг stringcmd живёт в `w2_b055::NetChan::message` (его внутренний
  SizeBuf). Отдельный w0_b016-стейджинг продублировал бы буфер — не заведён.
- `CmdSystem`'s `CvarHost` (`w2_b039`): оставлен Null. Трейт-объект требует
  `'static`+shared-владение CvarSystem (Rc<RefCell<..>>), а RealClientHost
  владеет CvarSystem уникально; обратный путь «cvar как команда» внутри
  CmdSystem потому не маршрутизируется (cvar-методы ClientHost идут напрямую
  в w2_b043, что покрывает cl_main.c вызовы этого файла).

Делегирование (ClientHost: переопределено 75/75 методов; ~35 — реальные
вызовы в сиблинги/OS, остальные — recorded-neutral счётчики/флаги):
- cvar (w2_b043): `register_cvar`→`CvarSystem::get` (для `name` default =
  $USER/$USERNAME как Sys_GetCurrentUser), `set_cvar_float`→`set_float`,
  `cvar_int/float/string`→`variable_*`, `cvar_has_userinfo`→флаг,
  `set_cvar_userinfo`→`or_flags`/`full_set`, `set_cvar_read_only`→`full_set`
  с CVAR_READ_ONLY, `userinfo_string`→`info_string(CVAR_USERINFO)`,
  `set_cheat_state_engine`→`set_cheat_state`. Мутации идут через
  `CvarCmdShim` (w2_b043::ConsoleHost поверх своих же полей cmds/messages —
  disjoint borrows полей). Плюс inherent `set_cvar_string`→`CvarSystem::set`
  и trait-impl `w2_b043::ConsoleHost for RealClientHost` (3 метода).
- cmd (w2_b039): `register_command`→`CmdSystem::add_command` (no-op замыкание:
  тела команд — другие cl_*.c порты; NULL-handler из C тоже no-op),
  `cbuf_add_text`→`cbuf_add_text`, `run_console_engine`→`cbuf_execute`,
  `init_engine`→`CmdSystem::cmd_init` (builtins echo/wait/…) +
  `CvarSystem::init` (@userinfo-сентиилы + cvar-команды, идемпотентно),
  `shutdown_engine`→`cmd_shutdown`.
- fs (w2_b045): конструктор создаёт gamedir, `Filesystem::with_basedir` +
  `add_game_directory(FS_GAMEDIR_PATH)`. `game_folder()` — имя папки из fs.
  `write_config_now`→`cvars.write_variables()` + `fs.write_file("config.cfg")`
  (реальный файл в gamedir). `change_game_engine`→`clear_search_path` (при
  reset) + `add_game_directory`, false для отсутствующей папки. Inherent:
  `fs_file_exists`/`fs_read_file` (load_file, trailing NUL как в C)/
  `fs_write_file`.
- net (w2_b055 + std::net::UdpSocket): новый `UdpTransport` —
  `w2_b055::Transport` поверх неблокирующегося UDP-сокета (bind
  127.0.0.1:0, broadcast on; send_to/recv_from, WouldBlock→None, счётчики
  sent/errors). `RealClientHost { transport, netchan: Option<NetChan> }`,
  `connect_netchan(adr)` = Netchan_Setup (NS_CLIENT, qport из net_qport).
  `send_packet_bytes`→сырой `Transport::send_packet` (NET_SendPacket, без
  префикса/сиквенса); `send_out_of_band`→`netchan_out_of_band_print`
  (префикс -1 добавляет w2_b055); `send_rcon_payload`→UDP на remote_adr;
  `send_to_masters`→UDP на master_adr (setter; без мастера false);
  `write_stringcmd_engine`→`chan.message.write_byte(CLC_STRINGCMD)+write_string`
  (без канала — fallback `staged_bytes`); `write_packet_bytes`→
  `chan.transmit(...)` (реальный сегментированный пакет); `read_net_message_engine`→
  `chan.receive_one` (payload/from сохраняются в полях хоста) либо raw recv;
  `clear_netchan_engine`→`message.clear()+chan.clear()`;
  `disconnect_engine`→drop канала; `send_disconnect_message`→3×
  stringcmd+transmit при живом канале. Хост-онли швы
  `send_connect_packet_engine`/`check_for_resend_engine`/`read_packets_engine`
  ходят в настоящие `*_state`-тела на собственном `own_cls`/`own_cl` хоста.
  Адреса: свободные `parse_net_address` (numeric/localhost без DNS, прочие
  имена — ToSocketAddrs IPv4; None=битый адрес; NB: ok=1/bad=0, blocked=2
  не возвращается — нет неблокирующего резолвера) + конверсии
  `netaddr_to_w055`/`w055_to_netaddr`/`netaddr_to_socket_addr`/
  `socket_addr_to_netaddr`. Семантика C: числовой 127.0.0.1 = NA_IP (не
  NA_LOOPBACK; NA_LOOPBACK — только литерал "loopback"), иначе
  w2_b055 `compare_adr` (kind+ip+port) не матчится на реальных датаграммах.
- clock/state: `realtime`/`frametime` от Instant (+override-сеттеры для
  тестов; frametime потребляет дельту первым вызовом за кадр — как
  advance_client_time в пайплайне). `is_local_client` из own_cls.serveradr,
  `sv_active`/`is_dedicated`/`server_running` — флаги (локального серва/
  dedicated в батче нет). `msg`→лог сообщений хоста; `host_error`/`sys_quit`
  записывают состояние вместо выхода (headless).
- neutral-recorded (счётчик/флаг, подсистемы вне батча): stop_demo,
  clear_state(+чистка payload), clear_edicts, create_cmd, prep_sound/video,
  connectionless(+лог kind), ui_set_active_menu(флаг), http_clear,
  stop_all_sounds, startup_demo, next_movie, predict, third_person,
  menu_frame, vgui, game_frame, vid_check, update_screen, render_audio,
  decay_lights, cinematic, write_gl_video_config. Метаданные
  app_version/build_*/id_md5/update_backup/precache_spawn_count — поля
  (id_md5 пуст: хеша бинаря в батче нет).

Тесты: новый `tests/runtime.rs` (6): cl_init smoke на temp-gamedir +
host_client_frame + echo через cbuf + cl_shutdown; cvar roundtrip
(set_float/userinfo string/USERINFO toggle/READ_ONLY/config.cfg на диск);
fs roundtrip (файл с диска виден через search path, запись через FS =
реальный файл в gamedir); raw UDP на test-bound сокет через cl_packet_f и
OOB (префиксы 0xFF*4); sequenced roundtrip stringcmd через два NetChan
(peer принимает, payload содержит CLC_STRINGCMD+строку) + disconnect×3;
парсинг адресов + connect→resend: реальный `getchallenge` датаграмма на
peer-сокет. Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b019 cargo test`
— 56 passed / 0 failed (37 pure_helpers + 13 realization + 6 runtime),
0 warnings. Артефакты: target только в /tmp/opencode/rt-w2b019, в батче
новых файлов кроме tests/runtime.rs нет (Cargo.lock обновлён новыми deps).

## RUNTIME RENDER (W2-B019)

`update_screen_engine()` теперь рисует реальный кадр в ТЕКУЩИЙ внешний
GL-контекст (окно/контекст этот батч не создаёт — шов владельца окна
w2_b046: `set_gl_enabled(true)` + `set_vid_size(w,h)`). Гейт:
`own_cls.initialized && gl_enabled` — иначе ни одного GL-вызова
(`screen_update_calls` растёт всегда). Один нарисованный кадр:

1. w3_b015 `Renderer::render_frame(fd, draw_world=false, None, RealGlHost)`
   (+ `begin_frame`): реальные `R_SetupGL` (viewport/матрицы) и `R_Clear`
   через `RealGlHost` (GL-слой — настоящий FFI); сценные хуки у
   `RealGlHost` нейтральны, мира/сущностей в батче нет. Renderer ленивый
   (`renderer: Option<Renderer>`), `config.width/height` синхронизируются
   с viewport каждый кадр (в setup_gl деление на width — 0 недопустим).
2. Тёмно-синий clear поверх серого R_Clear: локальный FFI `glClearColor
   (0.05,0.08,0.18,1)` + `glViewport` (в трейтах w3_b003/w3_b015 такого
   нет) и w3_b003 `RealGl::clear(GL_COLOR_BUFFER_BIT|GL_DEPTH_BUFFER_BIT)`.
   Сразу `get_error()`: ненулевой — записать в `gl_last_error` и выйти,
   без паники и без счёта кадра.
3. Сброс перспективной матрицы в орто: w3_b003 `matrix_mode/load_identity`
   + локальный `glOrtho(0,w,h,0,-1,1)` (y вниз, пиксели окна).
4. Центрированный квад в пол-окна: w3_b003 `color4f/begin(GL_QUADS)/
   vertex2f×4/end`. Цвет — `quad_tint()`: cvars `gl_quad_r/g/b`, если
   зарегистрированы, иначе белый (в батче готовых color-cvar нет).
   После квада ещё `get_error()`; `gl_frames_drawn` растёт только при 0.

Viewport (`effective_vid_size`): `set_vid_size` поля окна -> cvars
`vid_width/vid_height` (если зарегистрированы) -> 640x480. В трейтах
ClientHost scr_width/height швов нет, в cls/cl полей размера нет
(проверено по `ClientStatic`/`Client` в lib.rs).

`vid_check_changes()` — реальная логика: текущий `VidMode{width,height,
fullscreen(cvar vid_fullscreen),vsync(cvar gl_vsync)}` (`current_vid_mode`)
против `stored_vid_mode`; первая фиксация — не изменение, смена — счётчик
`vid_mode_changes` + сообщение в лог хоста. Окно не пересоздаётся
(задокументированный шов владельца окна).

Подключены и реально вызываются только 2 из 4 кандидатов (path deps в
Cargo.toml): `w3_b003` (RealGl: clear/get_error/matrix_mode/load_identity/
color4f/begin/vertex2f/end; константы GL_COLOR_BUFFER_BIT, GL_QUADS) и
`w3_b015` (Renderer/RealGlHost/RefParams/EngineConfig/Overview).
НЕ подключены (проверено по lib.rs, shape mismatch):
- `w3_b017`: `RealRmiscBackend::new(root)` реален, но единственная
  GL-реальная операция — `gl_load_texture` (нужен TGA-ассет + контекст);
  текстурного шва/ассетов в кадровом пайплайне батча нет — вызов был бы фикцией.
- `w3_b020`: `RealGl` реален (`begin_polygon/color4f/vertex3fv/end_polygon/
  get_error`), но его путь — поверхности мира (Model/Surface), которых в
  батче нет; immediate-polygon дублирует уже использованный квад w3_b003.

Остальные швы кадра не тронуты: menu/game/audio/decay/cinematic —
нейтральные счётчики (проверено: не паникуют каждый кадр), `run_console` —
реальный `cbuf_execute` как раньше.

Headless: тесты идут без контекста и без единого GL-вызова (гейт выше —
даже при `initialized=true` и `gl_enabled=false`). Отдельная проба вне
сьюта показала, что на этом Mesa вызовы без контекста — no-op с err=0,
но включённый путь в сьют сознательно не заведён (зависит от драйвера).

Тесты: новый `runtime_render_headless_update_screen_and_vid_mode` в
`tests/runtime.rs` (initialized=false и true+без контекста -> 0 кадров,
рендерер не создан; дефолт 640x480/белый тинт; cvar-тинт; vid_check:
фиксация/нет-смены/смена размера/смена fullscreen-cvar). Проверка:
`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b019r cargo test` — 57 passed /
0 failed (37 pure_helpers + 13 realization + 7 runtime), 0 warnings.
Артефакты батча после прогона почищены (target нет, Cargo.lock удалён).

## RUNTIME RENDER WORLD (W2-B019)

`update_screen_engine()` теперь, при загруженной мире, идёт настоящим
мировым путём, а не только clear+quad. Гейт прежний и без изменений:
`own_cls.initialized && gl_enabled` — иначе ни одного GL-вызова.

Подключённые path-deps (Cargo.toml, только реально вызываемые API):
- `w3_b015` (уже был): `Renderer::begin_frame/render_frame` с
  `RefParams` из cl_view-refdef; `config.has_world` выставляется по
  наличию модели; `setup_frustum` (free fn) — источник frustum для обхода.
- `w3_b020` (новый): `Model/Surface/SurfaceChains/VboState/LightmapTextures/
  RealGl/NullHooks`, `gl_build_polygon_from_surface`, `gl_subdivide_surface`,
  `generate_vbo`, `draw_world_walk`, `draw_texture_chains`,
  `build_texture_gamma_table`.
- `w3_b026` (новый): cl_view runtime API в хвосте lib.rs —
  `compute_frame_view_from_host` (`ViewHost` + `FrameViewInput`/
  `FrameViewState`/`FrameRefDef`). Реально вызывается каждый кадр:
  viewport по `viewsize`/`sb_lines`, `fov=bound(10,scr_fov,150)` ->
  `V_CalcFov`, `vieworg=origin+view_ofs`, `angles+=punchangle`.
  Адаптер `W3B026ViewStateShim` (impl ViewHost для поля `view_state` —
  орфан-правило: чужой трейт для чужого типа напрямую нельзя).

Что рисуется теперь:
1. С моделью (`world_model: Option<w3_b020::Model>`, поле хоста):
   refdef (w3_b026) -> `Renderer::render_frame(fd, draw_world=true)` ->
   `draw_world_frame_with(surf_gl: w3_b020::RealGl, ...)`: ленивый prep
   (`gl_build_polygon_from_surface`/`gl_subdivide_surface` по поверхностям
   с пустым `polys` + `generate_vbo`), обход `draw_world_walk`
   (texture/sky-цепочки, NullHooks: cull=false — чужие подсистемы вне
   батча), `draw_texture_chains` на RealGl (bind текстуры, DrawGLPoly,
   цепочки световых карт). Успех — `world_frames_drawn+=1` и
   `gl_frames_drawn+=1` при нулевом `get_error()`; Rsurf-ошибка —
   `world_draw_errors+=1` + `world_last_error`, без паники и без квада.
   Публичные швы: `set_world_model(Option<Model>)`, `has_world_model()`,
   `prepare_world_surfaces() -> bool` (чистый CPU-prep, тестируется
   headless), `compute_frame_refdef()`, `draw_world_frame_with<G: GlBackend>`
   (pub — для RecordingGl в тестах; боевой путь зовёт её с RealGl через
   take поля `surf_gl`). Статистика: `world_vbo_generations`,
   `world_frames_drawn`, `world_draw_errors`, `world_last_error`,
   `last_refdef`.
2. Без модели (`world_model=None`, дефолт): прежний путь как есть —
   тёмно-синий clear + центрированный квад в орто (w3_b003), только
   viewport/FOV в `render_frame` теперь из cl_view-refdef, а не
   захардкоженные 90/90 без viewport-расчёта.

Missing-model seam (точно, что не хватает): в `RealClientHost` НЕТ
загруженной мировой модели и нет поля под неё в `own_cls`/`own_cl`
(проверено по `ClientStatic`/`Client` в lib.rs — полей модели/BrushModel
нет вообще). Существующий правильный загрузчик — `w2_b054::load_brush_model`
(`BrushModel` + `MSurface/MTexInfo/...`), а w3_b020 работает на своём
`Model` (`Surface/TextureDef/BspNode/GlPoly`). Конвертера
`w2_b054::BrushModel -> w3_b020::Model` ни в одном из сиблингов нет
(проверено grep'ом по обоим lib.rs и SUMMARY). Поэтому:
- dep `w2_b054` НЕ заведён (вызывать некого — только ради dep было бы
  фикцией; `fs.load_file("maps/<map>.bsp")` из w2_b045 байты даст, но
  парсить в BrushModel и конвертить в rsurf-Model здесь некому);
- недостающий вызов ровно один: интегратор мира должен положить
  `w3_b020::Model` в `host.set_world_model(Some(model))` (или собрать
  конвертер BrushModel->Model в w2_b054/w3_b020). До этого момента
  путь (1) недостижим в бою, но полностью собран и покрыт тестом на
  синтетической модели; путь (2) — живой фолбэк.
- `draw_vbo` не вызывается: у `w3_b020::RealGl` нет BufferData-аплоада
  (только bind/delete/draw_elements), грузить VBO нечем — `generate_vbo`
  готовит CPU-стейт, отрисовка идёт immediate-полигонами цепочек.
- `cam`/`vieworg` по умолчанию нулевые: `FrameViewState` ставит
  владелец/клиентская DLL (в C это `pfnCalcRefdef`); поле хоста
  `view_state` — этот шов, дефолт = origin/angles 0, `viewsize=120`.

Headless-тесты (без дисплея и без GL-контекста): гейт при
`gl_enabled=false` с моделью — ни один GL/счётчик мира не движется,
`renderer`/`last_refdef` не создаются; `compute_frame_refdef` на
scr_fov=200/viewsize=100 даёт fov=150, viewport [0,0,640,432],
vieworg/punch как в cl_view; синтетическая модель (текстура+квад-
поверхность+узел/лист) проходит `prepare_world_surfaces` (полигон
построен, VBO сгенерирован) и `draw_world_frame_with` на
`w3_b020::RecordingGl` (вызовы бэкенда непусты, `world_frames_drawn=1`).

Тесты: новые `runtime_render_world_headless_gate_and_refdef` и
`runtime_render_world_synthetic_model_prep_and_draw_recording` в
`tests/runtime.rs` (9 тестов там). Проверка:
`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b019w cargo test` — 59 passed /
0 failed (37 pure_helpers + 13 realization + 9 runtime), 0 warnings.
Артефакты: target только в /tmp/opencode/rt-w2b019w; Cargo.lock в батче
удалён после прогона.

## RUNTIME WORLD MODEL (W2-B019)

Закрывает missing-model seam из секции выше (тот абзац superseded).
Новая секция в хвосте `src/lib.rs`: `brush_to_render_model` +
`RealClientHost::load_world_model`. Dep-ы: `w2_b054` добавлен (path),
`w2_b045` уже был (переиспользован, нового доступа не понадобилось).
Сиблинги не тронуты.

Путь загрузки (`load_world_model(&mut self, map_name) -> Result<usize,String>`):
1. `world_map_path`: слэши нормализуются, ведущий `maps/` не дублируется,
   `.bsp` дописывается (case-insensitive проверка суффикса); пустое имя
   и `*submodel` -> Err до чтения.
2. Байты: `self.fs.load_file_with_size(path, false)` (w2_b045, search
   path целиком; `truncate(size)` срезает FS_LoadFile-терминальный NUL).
   Нет файла -> Err с резолвнутым путём.
3. Парс: `w2_b054::load_brush_model(bytes, path,
   &LoadContext::for_world(), &NoTextureLoader, None)` — GL-номера
   текстур остаются 0 (аплоад — шов GL-владельца, не этого батча);
   ошибка парса -> Err с Display ModError.
4. Конверт -> существующий шов `set_world_model(Some(model))`
   (сбрасывает цепочки/VBO). Возврат — `model.surfaces.len()`.
   При Err прежняя модель не трогается, паник нет.
Авто-загрузки при connect НЕТ сознательно: только явный pub-вызов;
подключение к client-connect — позже wiring-проход.

Конверсия `brush_to_render_model(&BrushModel) -> w3_b020::Model`
(явное поле-в-поле, без transmute; битые индексы не паникуют):

| Мишень w3_b020 | Источник w2_b054 | Как |
|---|---|---|
| `Model.name/mins/maxs/radius` | `name/mins/maxs/radius` | напрямую |
| `Model.is_brush/is_submodel` | — | derived: `true` / `name[0]=='*'` |
| `Model.surfaces[]` | `surfaces[]` + `planes[]` + `texinfo[]` | по поверхности ниже |
| `Surface.visframe/firstedge/numedges/texturemins/extents/styles` | те же у `MSurface` | напрямую |
| `Surface.plane` | `planes[surf.plane]` | `MPlane{normal,dist,typ,signbits}` -> `Plane{...,ty:typ,...}`; OOB -> `Plane::default()` |
| `Surface.flags` | `MSurface.flags i32` | `as u32` bit-preserving (SURF_REFLECT=1<<31 цел) |
| `Surface.texinfo` | `texinfo[surf.texinfo]` | `vecs/flags` напрямую; `texture: usize` -> `Some(i)` если `i < textures.len()`, иначе `None`; OOB texinfo -> `TexInfoDef::default()` |
| `Surface.samples_offset` | `light_sample_ofs: Option<usize>` | `Some` verbatim; `None` -> sentinel `lightdata.len()` (не 0: `surface_samples()` даст пусто, а не чужие сэмплы) |
| `Surface.light_s/light_t/dlightframe/dlightbits/lightmaptexturenum/cached_light/has_decals`, `polys` | — | zero-fill: runtime w3_b020 (lightmap-аллокатор + ленивый prep хоста строит xyz/s/t/lm из texinfo.vecs; texcoord в BrushModel нет) |
| `Model.textures[]: Option<TextureDef>` | `TextureInfo` | `name/width/height/anim_total/anim_min/anim_max/anim_next/alternate_anims` напрямую; `gl_texturenum u32->i32` cast; `fb/nm u32->u16` saturating (потолок `u16::MAX`) |
| `TextureDef.dt_texturenum/xscale/yscale` | — | zero-fill: `0 / 1.0 / 1.0` (в w2_b054 таких полей нет) |
| `Model.vertexes/edges/surfedges` | `MVertex.position` / `MEdge.v` / `surfedges` | напрямую (`cached_edge_offset` пропущен) |
| `Model.nodes[]` | `MNode` | `contents/visframe/minmaxs/parent` напрямую; `plane` резолвится как у Surface; `TreeRef::{Node,Leaf}` -> `NodeRef` одноимённо; `firstsurface/numsurfaces u16->usize` |
| `Model.leafs[]` | `MLeaf` | `contents/visframe/minmaxs/parent` напрямую; `marksurfaces: Vec<usize>` резолвится срезом `marksurfaces[firstmarksurface..+nummarksurfaces]` (хвост за границей отрезается); `has_efrags=false` |
| `Model.lightdata/deluxedata` | `Vec<Color24>` оба | `r/g/b` напрямую; пустой deluxe -> `None`, непустой -> `Some` |
| `Model.has_lightdata` | — | derived `!lightdata.is_empty()` |
| `Model.firstmodelsurface/nummodelsurfaces` | `submodel_views[0]` (фолбэк `submodels[0].firstface/numfaces`) | `max(0) as usize`; нет сабмоделей -> `0/0` |
| `Model.extras[]` | — | `vec![ExtraSurf::default(); surfaces.len()]` (параллельный массив; `surf_info_mut` в w3 достроит сам) |

Пропущено целиком (нет полей-мишеней в w3_b020::Model):
`BrushModel.version`, `world: WorldInfo` целиком (вкл. `lm_sample_size`/
`block_size` — prep хоста идёт дефолтами `SubdivideCtx` 16/128,
mapversion, размеры лампов, `has_mirrors/sky_sphere`, message, hull_sizes),
`submodels/submodel_views` сверх пары first/num выше (origin, headnode-халлы,
per-submodel bounds/radius/flags/numleafs), `visdata`, `pas_data`,
`entities`, `hulls[4]` с клипнодами (коллизия, не рендер), `numclipnodes`,
`numframes`, `numleafs`, `flags`, `wadlist`, `max_surfaces`,
глобальный `marksurfaces` (потреблён в листы, отдельной копии нет),
`MTexInfo.mipadjust`, `MEdge.cached_edge_offset`,
`MLeaf.compressed_vis_ofs/compressed_pas_ofs/ambient_sound_level`.

Тесты (baseline перед работой перепроверен: 59 = 37+13+9):
новые 3 в `tests/runtime.rs` — синтетический BrushModel литералом
(2 поверхности, вторая с висячими plane/texinfo и `light_sample_ofs=None`:
counts + plane/texinfo/resolve/sentinel/leaf-marks/lightdata проверки);
`load_world_model` на отсутствующую карту -> Err с путём, модель не
поставлена, без паники (пустое имя и `*0` — тоже Err); temp-gamedir с
ручным крошечным HL-BSP v30 на диске (`maps/tiny.bsp`, 1 грань) ->
`Ok(1)` по голому имени `"tiny"` и по `"maps/tiny.bsp"`,
`world_model.is_some()`, `prepare_world_surfaces()` строит полигон.
Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b019m cargo test` —
62 passed / 0 failed (37 pure_helpers + 13 realization + 12 runtime),
0 warnings. Артефакты: target только в /tmp/opencode/rt-w2b019m;
target/Cargo.lock в батче после прогона удалены.

## WORLD LOAD FS FIX (W2-B019)

Баг (воспроизведён на facade-бинарнике): `load_world_model` падал с
"cannot read 'maps/awp_lego_2.bsp' via filesystem". Причина: фасад зовёт
`load_world_model_for_render` ДО host-flow (`fs_load_game_info`), поэтому
ленивый cl_host строится с gamedir = сам root (gamefolder ещё пуст) —
конструктор `RealClientHost` регистрирует в свой FS только root/, а карта
лежит в root/cstrike/maps/. FS карты не находит — ни одного настоящего
gamedir (cstrike) на нём не зарегистрировано.

Фикс (только W2-B019, `src/lib.rs`): перед `load_file_with_size` —
`ensure_world_game_dirs()`:

- Кандидаты (`world_game_dir_candidates`, приоритетный порядок): 1)
  специфичная папка хоста — `gamedir_path` как есть и
  `<корень>/<game_folder_name>`; 2) каждый существующий подкаталог корней
  с `liblist.gam` (sorted; cstrike/valve/...). Корни — только существующие
  поля хоста: `gamedir_path` + его родитель, `fs.basedir`, `fs.rootdir`
  (при непустом). Отдельного `+game`/env-поля у хоста нет — специфичная
  папка это `game_folder_name`.
- Регистрация: `fs.add_game_directory("{cand}/", FS_GAMEDIR_PATH)` только
  для отсутствующих — проверка через аксессор `fs.search_paths()`
  (plain-путь в w2_b045 НЕ дедуплицируется: безусловный insert(0), дедуп
  есть только у паков/WAD). Плюс приватный флаг `world_fs_ready: bool` —
  повторные вызовы скан корней не повторяют; сброс флага — в
  `change_game_engine` при `reset` (там же `clear_search_path`). Порядок
  регистрации обратный приоритету: insert(0) ставит специфичный gamedir
  первым в поиске.
- Fallback: если `load_file_with_size` после регистрации всё равно None —
  `read_world_map_direct`: прямой `std::fs::read(<кандидат>/<path>)` по
  тем же кандидатам в том же порядке, байты — в тот же парс-путь. Err —
  только если и fallback ничего не отдал (текст ошибки прежний).
  В новом тесте карта нашлась через FS после регистрации (cstrike в
  search path — ассертится), fallback не понадобился; он — страховка на
  случай расхождения search-path семантики.

Тест: новый `load_world_model_registers_gamedir_from_root_liblist_subdir`
в `tests/runtime.rs` — `RealClientHost::new(&root)` с
root/cstrike/{liblist.gam, maps/tiny.bsp} (тот же `tiny_bsp()`-билдер),
БЕЗ предрегистрации: до загрузки cstrike в search path нет, после —
`load_world_model("tiny") == Ok(1)`, cstrike зарегистрирован, повторная
загрузка search path не удлиняет. Baseline перед работой проверен:
62 = 37+13+12. Проверка:
`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b019fix cargo test` —
63 passed / 0 failed (37 pure_helpers + 13 realization + 13 runtime),
0 warnings. Артефакты: target только в /tmp/opencode/rt-w2b019fix;
target/Cargo.lock в батче после прогона удалены.

## STATE SYNC FIX (W2-B019)

Баг (black screen): state split между внешним `cls` хоста (W2-B046 держит
свой `cl_cls`) и `RealClientHost::own_cls`. `w2_b019::cl_init(host, cls, cl)`
ставит `initialized=true` на ПЕРЕДАННЫЙ внешний `cls` (src/lib.rs,
`cls.initialized = true` в `cl_init`), а трейтовый
`update_screen_engine(&mut self)` параметра `cls` не имеет и гейтится по
`self.own_cls.initialized` — который в facade-прогоне навсегда `false` =>
ранний return до любого GL (swap в хосте при этом идёт — чёрное окно).
`draw_gl_frame`/`compute_frame_refdef` точно так же читают только
`own_cls`/`own_cl` (framecount, scr_fov, demoplayback и т.д.).
Частично бриджившие take-паттерны (`send_connect_packet_engine`/
`check_for_resend_engine`/`read_packets_engine`: `mem::take(&mut own_cls)` ->
`*_state` -> put-back) были консистентны и НЕ тронуты.

Фикс (только W2-B019; W2-B046 зовёт sync из хоста — вне батча): новые
inherent pub-хелперы на `RealClientHost` (wholesale clone внешнего в own,
не merge; внутри крейта типы без префикса — внешне `w2_b019::ClientStatic`
/ `w2_b019::Client`):

- `pub fn sync_external_cls(&mut self, cls: &ClientStatic)` —
  `self.own_cls = cls.clone();` Звать всякий раз, когда host-side `cls`
  изменился: минимум после `cl_init(host, cls, cl)` и каждый кадр перед
  `update_screen_engine()`.
- `pub fn sync_external_cl(&mut self, cl: &Client)` —
  `self.own_cl = cl.clone();` То же для `own_cl` (scr_fov/refdef и пр.).

Gate в `update_screen_engine` (impl `ClientHost` для `RealClientHost`)
теперь разделяет причины пропуска — новое pub-поле
`pub render_skip_reason: Option<&'static str>` (init `None`):

- `!own_cls.initialized` -> `Some("not_initialized")`, return (приоритет
  первый: при обоих false причина именно эта);
- initialized, но `!gl_enabled` -> `Some("gl_disabled")`, return;
- оба условия ок -> `render_skip_reason = None`, `draw_gl_frame()`.
`screen_update_calls` по-прежнему инкрементится на каждый вызов.

Cargo.toml НЕ тронут: deps `w3_b020`/`w3_b026`/`w3_b003`/`w2_b054`
уже были (проверено перед работой), недостающих нет.

Тесты: +3 в `tests/runtime.rs` (headless, `set_gl_enabled(false)` дефолт,
без дисплея/GL): sync с `initialized=true` -> gate проходит, причина
`gl_disabled`, `gl_frames_drawn=0`, renderer не создан; sync с
`initialized=false` поверх stale-true -> `not_initialized`; roundtrip
`cl_init` на external cls/cl -> `own_cls.initialized==false` до sync ->
`true` после `sync_external_cls`/`sync_external_cl` (+wholesale, повторный
sync видит `framecount`/`scr_fov`). Baseline перед работой перепроверен
исполнением: 63 = 37+13+13 (в постановке значилось 62 — устарело после
WORLD LOAD FS FIX). Проверка:
`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b019sync cargo test` —
66 passed / 0 failed (37 pure_helpers + 13 realization + 16 runtime).
Артефакты: target только в `/tmp/opencode/rt-w2b019sync`; target/Cargo.lock
в батче после прогона удалены.

## GREY FRAME FIX (live render, 19.12.26)

Корень: мир грузился и чейнился (2156 surfaces), кадры без ошибок, но на
экран попадал только clear. Найдено диагностикой (XASH_RUST_PIXELCHECK:
чтение пикселей кадра + XASH_RUST_SHOT дамп PPM):
1. FAR CLIP: `EngineConfig.world_zmax=0` (дефолт) -> C-семантика
   `get_far_clip = zmax*1.5 = 0` -> `setup_projection_matrix` клампит
   z_far в 256. Всё дальше 256 юнитов клиппилось: виден был только кусок
   пола у камеры. Фикс: `renderer.config.world_zmax = 4096.0` каждый кадр
   в `draw_gl_frame` (HL movevars zmax, как C `R_GetFarClip`).
2. TEXTURE/DEPTH ENABLE: `w3_b020::RealGl::bind_texture` делает только
   glBindTexture; GL_TEXTURE_2D никто не включал — фрагменты = glColor
   (белый силуэт). Фикс: локальный FFI `glEnable(GL_TEXTURE_2D)` +
   `glEnable(GL_DEPTH_TEST)` перед миром в `draw_gl_frame`.
3. Текстуры: `load_world_model` использовал `NoTextureLoader` (gl=0 ->
   белые плейсхолдеры). Теперь при `gl_enabled` —
   `BackendTextureLoader<RealGlTextures>` (decode miptex из BSP-лампа ->
   RGBA -> GL, REPEAT). Headless — как раньше (NoTextureLoader).
4. Камера: vieworg=(0,0,0) angles=0. Теперь `load_world_model` ставит
   view_state по первому info_player_start/deathmatch entity-лампа
   (`player_start_from_entities`, глаз = origin+(0,0,28)).
5. Lightmap blend: после `draw_texture_chains` зовётся
   `w3_b020::blend_lightmaps` (StaticPass-цепочки; ошибка пишется в
   world_last_error, кадр не валится) + `surface_chains.clear_all()` в
   конце кадра (иначе головы цепочек росли каждый кадр).
Диагностика (env, default off): XASH_RUST_PIXELCHECK (счётчики+пиксели),
XASH_RUST_SHOT=<ppm>, XASH_RUST_NOCULL, XASH_RUST_YAW/PITCH.

Итог вживую (awp_lego_2, спавн): мир с настоящими текстурами, перспектива
и глубина верны; небо пока серый clear (skybox не рисуется — NullHooks).
Тесты батча: 69 passed (37+13+19).

## SKYBOX+PHYSICS+ENTITY (19.12.26, живой тест)

- SKYBOX: skyname из worldspawn -> gfx/env/<sky>*.tga (w3_b017 decode) ->
  load_texture_internal, storage [rt,bk,lf,ft,up,dn]; SkyHook собирает
  sky-индексы на walk, после мира draw_020 БЕЗ depth-equal (C R_DrawSkyBox;
  EQUAL не проходил — небо было clear) на farclip 4096 (куб farclip>>1=2048
  в пределах far 6144; 1024 давал куб 512 — внутри стен карты).
  GL_CULL_FACE на куб отключается/включается обратно (begin_polygon-эмиссия).
- PHYSICS: W2-B074 player_step по BSP hull1 (GI clip_mins перебиты,
  lastclipnode = count-1, headnode = submodels[0].headnode[1]);
  step_player в update_screen_engine перед кадром; инпут — W2-B046
  pump_player_input (translate_scancode -> keys_down, MouseMotion ->
  mouse_dx/dy; WASD/стрелки/space, мышь sens 0.12). set_world_model
  player_world больше не сбрасывает (порядок загрузки).
- ENTITY: тестовая студийная модель gsg9 у спавна (origin+128 forward):
  parse_studio_model + текстуры Image_LoadMDL-семантика (пиксели за
  mstudiotexture_t по абсолютному index, палитра fin+pixels) ->
  draw_studio_entity через RealStudioGl. ~766 полигонов/кадр.
Тесты: W2-B019 69 passed; W3-B025 22 passed (W2-B046: 2 старых падения
wiring_* progs_loaded — load_progs честно false без handshake, не мои).
Диагностика: [skycheck]/[physcheck]/[entcheck] под XASH_RUST_PIXELCHECK.
