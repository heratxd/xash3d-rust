# W2-B046 — port `engine/common/host.c` (1454 lines) → Rust

Package `w2_b046`, edition 2021, zero deps. Files: `Cargo.toml`, `src/lib.rs`
(incl. tests), this summary. Verified locally with `cargo test`: compiles clean,
**32/32 unit tests pass** (FIX PASS: central was 30 passed / 2 failed — see section
at the end).

## Design

`host.c` is a sequencing/timing core glued to the whole engine, so it is ported
as a trait-driven core:

- **`HostState`** replaces the C globals `host` (`host_parm_t`, common.h) plus
  host.c file statics (`num_decals`, `hosterror2`, `recursive`, and both
  `static oldtime`s from `Host_FilterTime`/`Host_RunFrame` → `filter_oldtime` /
  `run_oldtime`). C enums ported with discriminants preserved:
  `HostRunState` (=`host_state`, Init=0..Crashed=7), `HostInstance` (=`instance_t`).
- **`HostServices`** (one trait, default no-op impls) carries every call into
  the rest of the engine/platform: time (`double_time`, `sleep_ms`,
  `run_platform_events`, `rand_tick`), frame steps (`input_frame`,
  `client_begin`, `server_frame`, `client_frame`, `http_run`), cvar/activity
  queries (`host_max_fps`, `host_framerate`, `host_sleeptime_ms`,
  `host_serverstate_cvar`, `sv_active`, `cl_*`, ...), console/cmdbuffer,
  output (`msg`/`msg_dev`/`msgbox`/`sys_error`/`sys_break`), FS
  (`fs_load_file`, `fs_search`, `fs_file_base`, `fs_default_extension`, ...),
  lifecycle (`sv_shutdown`, `cl_drop`, `mod_clear_all`, ...), sound/decal
  demo-restart data, and the `Host_InitCommon`/`Host_Main` subsystem init
  hooks in C order. The integrator only overrides what it needs; the real
  glue MUST implement the effectful ones (time, sleep, frames, cvars,
  cmdbuffer, `Sys_Error` must not return, etc.).
- Frame abort: C `setjmp/longjmp(host.abortframe)` → services return
  `Result<(), FrameAbort>`; `HostState::frame` propagates it to
  `FrameOutcome::Aborted` without incrementing `framecount` (the C `setjmp`
  path). `Sys_Error`/`Sys_Break` are noreturn in C (→ `Sys_Quit` → `exit`) —
  here the core returns a `Fatal` outcome and stops; the glue must exit.
- SCR update: there is no separate SCR call in `Host_Frame` in C —
  `SCR_Update` lives inside `Host_ClientFrame`, i.e. inside `client_frame`.
- Minimal types marked dedup (in code comments): `HostRunState`,
  `HostInstance`, dev levels `D_*`, cvar flags (`CVAR_ARCHIVE/INIT/LATCH/
  READ_ONLY`), `ENGINE_*` feature bits, `StaticSound` (⊂ `soundlist_t`),
  `DecalEntry` (⊂ `decallist_t`, `studio_state` stays opaque in the service),
  `CHAN_STATIC`, `FDECAL_STUDIO`, `fs_file_base`/`fs_default_extension`
  defaults.

## API done (real logic, C-faithful incl. quirks)

- **Frame loop**: `run_frame` (delta, platform events, `oldtime==0.0`
  re-init quirk — a clock starting at 0 loses the first interval),
  `frame_loop` (`while !crashed && !shutdown_issued`), `frame` exact step
  order: autosleep → filter → rand → send-key-events → input → client-begin
  (!dedicated) → console commands → server → client (!dedicated) → HTTP →
  `framecount++` (wrapping).
- **Timing**: `filter_time` — fps cap with debt carry-over (rejection leaves
  `filter_oldtime`/`frametime` untouched), fps clamped to [15, 500],
  frametime clamped to [1e-6, 0.1], `host_framerate` lock-in quirks
  (value ≤1 taken literally as unclamped seconds — 0.5 stays 0.5; >1 → 1/v),
  `realframetime` always the clamped raw delta. `bound()` replicates the C
  macro incl. NaN behaviour. `autosleep` all branches (dedicated / NOFOCUS
  listen-server vs 20 ms / SLEEP 20 ms / else sleeptime).
- **Error handling**: `host_error` full sequencing (cursor hide, message
  history, `framecount<3` InitError, same-frame MultiError, dev-console vs
  msgbox, SHUTDOWN bail-out, recursion guard, teardown order
  cbuf_clear→sv_shutdown→cl_drop→mod_clear_all, frame abort),
  `map_design_error`, `end_game` (3 paths; dedicated `Sys_Break` never falls
  through, as in C), `abort_current_frame` (framecount==0 → `Sys_Break`).
- **Shutdown/quit**: `shutdown` (idempotent; config save skipped for
  INIT/CRASHED/ERR_FATAL; ERR_FATAL state preserved — C quirk; finalmsg
  unless `change_game`; fixed teardown order), `free_common`,
  `shutdown_server`, `request_quit` (shutdown entry point the `quit` command
  must call to end `frame_loop`), `new_game`, `new_instance`.
- **Init decisions**: `compute_developer_level` (-console/-dev incl.
  `-dev -console == 2`, digit-first param → `abs(atoi)`), `determine_instance`
  (`-dedicated` or `#progname`), `strip_one_trailing_slash` (exactly one),
  `choose_rodir` (arg > env), `q_atoi_prefix`. `init_common`: C-ordered
  decisions + hooks (daemonize parent-exit, rootdir env/detect, help→usage,
  crash-handler unless -noch, mempool, developer, type, SDL-init failure →
  Dedicated, chdir, init-log, `#` strip → `module_name`, dedicated
  merge-cmdline + dev floor 3 / normal `con_showalways` rule, cmd/cvar
  registration, FS/image/sound/gameinfo/input/key init).
  `host_main`: debug commands if dev≥3, all host cvars with C defaults
  (fps_max 72, sleeptime 1, mapdesign_fatal 1, versions...), cheat auto-on
  dev>1, subsystem init, `game` command iff handler, NORMAL fallthrough into
  the dedicated rc-check (incl. the C `"%s.rc\n"` literal-newline filename
  quirk, preserved), dedicated branch (quit/exit, `startdefaultmap` iff no
  `+map`, net_config), non-dedicated configs, `setr`/`setgl` removal,
  userconfigd, touch/SCR startup vids, INIT→FRAME, frame loop, returns 0.
- **Commands/data**: `change_game_f` (not-exist / already-active / `#` prefix
  rules), `exec_f` (listenserver.cfg SP skip, old-generated-header guard,
  reverse cbuf insert order), `mem_stats_f`, `clear_f`, `minimize_f`,
  `userconfigd_f`, `host_error_f`/`sys_error_f`/`net_error_f`/`crash_f`,
  `print`, `print_engine_features`, `server_state`/`set_server_state`,
  `is_local_game`/`is_local_client`, `get_console_commands`,
  `register_decal` (slots from 1, case-insensitive dedup, MAX_DECALS error),
  `init_decals`, `restart_ambient_sounds`, `restart_decals` (custom-skip,
  studio vs BSP message branch),
  `compare_file_time`, `USAGE` const + `print_usage` (core options only).

## Stub / via trait (no real engine logic here, by design)

All `HostServices` methods themselves (frame bodies, FS, net, rendering,
sound, cvars storage, cmdbuffer...); `daemonize` default stays in foreground
(no fork); `sdl_init` default succeeds; `crash_now` default panics instead of
null-deref; `fs_file_base`/`fs_default_extension` defaults are approximations
marked dedup; `detect_rootdir` default is empty (real glue: SDL base path /
getcwd); `USAGE` omits platform-conditional option lines.

## NEEDS (integrator / dedup)

1. Wire `quit`/`exit` → `HostState::shutdown` (`Sys_Quit` equivalent) so
   `frame_loop` terminates mid-loop; real `Sys_Error`/`Sys_Break` must set
   state ERR_FATAL + exit (`Sys_Quit` → `Host_Shutdown`).
2. Real `daemonize` (fork/setsid/umask/stdio redirect; fork-failure path),
   SDL init details, `SetCurrentDirectory` failure reporting, rootdir
   detection errors — currently hook-level only.
3. Dedup against central crate: `soundlist_t`/`decallist_t` shapes, FS
   helpers, cvar flag values, dev levels — constants copied from
   common.h/crtlib.h/engine_features.h/protocol.h/const.h.
4. `Host_WriteConfig`, `Touch_*`, `SCR_CheckStartupVids`, `CSCR_LoadDefaultCVars`,
   `ID_Init`, `HPAK_Init`, `IN_Init`/`Key_Init` bodies belong to their files.
5. `NO_SJLJ`/`__EMSCRIPTEN__` variants of `Host_AbortCurrentFrame`/
   `Host_FrameLoop` not ported (only the setjmp semantics); `DEPRECATED_SECURE`
   dev-wipe in `Host_InitCommon` not ported.
6. `Crash` handler integration (`HOST_CRASHED` state transitions happen in
   crashhandler.c/system.c, not here); `host.crashed` flag is only read.
7. `finalmsg` truncation to `MAX_STRING` not enforced (C fixed buffers).

## Tests

32 unit tests in `src/lib.rs` (`#[cfg(test)]`, recording `Mock` service):
bound/NaN, compare_file_time, filter_time (fps reject debt, fps/frametime
clamps, framerate lock-in quirks), frame sequence exact order (normal +
dedicated), filtered-out, abort at input/client steps, run_frame delta +
zero-clock quirk, frame_loop stopped conditions, autosleep branches,
is_local_*, host_error (teardown order, multi-error, init-error, dev
console, shutdown/recursion guards, abort-at-0 break), end_game 3 paths,
shutdown (order, idempotence, abnormal states, ERR_FATAL preservation,
skip_configs, change_game finalmsg), shutdown_server, decal registry
(dedup/overflow/init), restart_ambient_sounds, restart_decals, pure init
helpers, engine features, change_game/exec/memlist/clear/minimize/error
commands, map_design_error, new_game, init_common (decisions, hook order,
SDL failure, daemonize parent, rootdir/help), host_main dedicated + normal
(reaches frame loop; loop broken by mock panic, see NEEDS #1).

## FIX PASS (tests)

Central: 30 passed / 2 failed → now **32 passed / 0 failed** (`cargo test` GREEN).
Only `batches/W2-B046/` touched (+ log section in `BATCH_TEST_REPORT2.md`).

Суд по C (`xash3d/engine/common/host.c:685-728`, `common.h:182-183,399-401`):
`Host_FilterTime(float time)`, `host.realtime/frametime/realframetime` — `double`,
локальный `fps`/`minframetime` и `host_framerate->value`/`host_maxfps->value` — `float`.

- `filter_time_fps_reject_accumulates_debt` (assert `realtime == 0.001`, left
  0.0010000000474974513): виноват тест. C делает `double += float`, т.е.
  `0.001f32 as f64`; ожидание и накопленные 0.021-приросты приведены к f32-derived
  значениям (точные `assert_eq!` вместо f64-литералов с допуском 1e-12,
  недостижимым для f32-входа ~1e-10).
- `filter_time_framerate_local_game_quirks` (assert `realframetime ≈ 0.016` с
  допуском 1e-12): виноват тест по той же причине — `realframetime` в C
  присваивается до framerate-ветки из double-разности float-приростов
  (`0.016f32 as f64`), не из f64-литерала 0.016. Финальный non-local ассерт
  того же теста приведён к `0.016f32 as f64` (иначе падал бы следующим).
- Заодно реализация в `filter_time` не повторяла C float-деления: было
  `1.0/fps` и `1.0/f` в f64, в C — `1.0f/fps` (float `fps` после bound,
  присваиваемого обратно в float) и `1.0f/fps` в framerate-ветке. Исправлено
  на f32-деления с расширением в double на присваивании в `frametime`/
  сравнении — бит-в-бит как C; ожидание `1/30` в тесте приведено к
  `(1.0f32/30.0f32) as f64`.

## RUNTIME INTEGRATION (W2-B046 only: `src/lib.rs` + `Cargo.toml` + this section)

Goal achieved: `HostState::host_main` now runs on a REAL `HostServices`
implementation instead of neutral defaults:

- **`pub struct RealHostServices`** implements **all 134 trait methods
  explicitly** (133 original + new `quit_requested`, default `false` in the
  trait; `frame_loop` also stops on it — Sys_Quit equivalent on the glue side,
  existing mocks unaffected). **44 delegated** to sibling crates' real types,
  **90 neutral** (recorded no-op / field-backed flags, C no-op semantics).
  No `todo!()` and no placeholder `panic!` in the impl (the only `panic!` is
  `crash_now` — deliberate, C `*(int*)0` semantics; the only `todo!` mentions
  are comments about the W2-B045 stub we deliberately do NOT call).
- **Convenience entries** (exact names):
  `pub fn run_host_main(args: HostMainArgs) -> i32` — builds
  `HostState::new()` + `RealHostServices::new()` (honouring `args.init.rodir_arg`
  as rootdir hint) and calls `host_main`, returning its code;
  `pub fn run_host_main_with_services(args: HostMainArgs, svc: &mut RealHostServices) -> i32`
  — same with a pre-configured service (rootdir hint / frame budget / SDL flag).

### Path deps added (`Cargo.toml`, all task-listed siblings wired, none skipped)

- `w2_b043 = { path = "../W2-B043" }` — `CvarSystem` (cvar.c port):
  `get/full_set/set_float/set_cheat_state/variable_*`, `init`, `write_variables`.
- `w2_b039 = { path = "../W2-B039" }` — `CmdSystem` (cmd.c port):
  `cbuf_add_text/insert_text/execute/clear`, `execute_string`, `add_command_box`,
  `cmd_remove_command`, `cmd_init`, `cmd_shutdown`, builtins (echo/stuffcmds/...).
- `w2_b045 = { path = "../W2-B045" }` — `Filesystem` (filesystem.c port):
  `load_file/search/file_exists/add_plain_path/add_game_directory/clear_search_path`,
  free fns `file_base`/`default_extension`.
- `w0_b017 = { path = "../W0-B017" }` — `Rng` (ran1) for `rand_tick`.
- `w3_b076 = { path = "../W3-B076" }` — `RealSdlEvents` (SDL2 FFI, links
  `libSDL2`) + `SdlashEvents::run_events` with a local `EngineSink`
  (`RealSdlSink`). **Conditional**: `sdl_enabled=false` by default (headless,
  `sdl_init()==true`, pump methods only count) — no SDL calls and no window in
  tests; enabled via `with_sdl_enabled(true)`/`set_sdl_enabled` it really
  calls `SDL_Init(EVENTS)`/`SDL_PollEvent` loop/`SDL_StopTextInput`.

### Bridges (the hard part, all inside `src/lib.rs`)

- `CvarSystem` and `CmdSystem` share one `Rc<RefCell<CvarSystem>>`:
  `CmdCvarBridge` implements `w2_b039::CvarHost` over it (find/variable_*/
  command/vars), and `CvarConsoleHost` implements `w2_b043::ConsoleHost`
  (`cmd_exists` over a mirrored name list; `msg`/`add_command` go to pending
  queues flushed after the CmdSystem borrow is released — no re-borrow panic
  inside `execute_string`). `cvar_init` flush turns `CvarSystem::init`'s
  commands into real CmdSystem registrations.
- Command handlers: trait `add_command(name, help)` carries no handler, so
  `quit`/`exit` closures set the shared quit-flag, cvar builtins
  (`set/seta/setu/setinfo/setp/sets/setr/setgl/toggle/reset/latch/vidlatch/
  cvarlist/unsetall/@unlink`) call the real `CvarSystem::*_f` with live argv,
  everything else (exec/clear/minimize/host-error cmds registered by
  `HostState`) is a null closure — `HostState::*_f` remains directly callable
  (e.g. `exec_f` works end-to-end through the real FS + cbuf).

### Delegated (44)

Time/platform (10): `double_time` (Instant elapsed), `sleep_ms` (real thread
sleep), `run_platform_events`*, `send_key_events`* (*budget counter + SDL pump
when enabled), `rand_tick` (w0_b017 `Rng::lran1`, seeded from time once),
`env_var`, `detect_rootdir` (hint/cwd), `set_current_directory` (real
`set_current_dir` + records hint), `sdl_init`* (true when disabled),
`sdl_stop_text_input`*.
Cvar reads (5): `host_max_fps/host_framerate/host_sleeptime_ms/
host_serverstate_cvar/host_mapdesign_fatal` ← `CvarSystem`.
Console/cmd/cvar (17): `sys_input` (own injected queue; stdin not read),
`cbuf_add_text/cbuf_insert_text/cbuf_execute/cbuf_clear`, `cmd_execute_string`
(`CmdSource::Command`), `add_command`, `remove_command`, `cvar_get`,
`cvar_full_set`, `cvar_set_float`, `cvar_set_cheat_state`, `cvar_string`,
`cvar_value`, `cmd_shutdown`, `cmd_init` (`CmdSystem::cmd_init(module)`),
`cvar_init` (`CvarSystem::init` + flush of its commands).
FS (10): `fs_load_file` (w2_b045 + direct-path fallback), `fs_default_extension`,
`fs_search`, `fs_file_base`, `fs_file_exists`, `loaded_gamefolder`,
`game_title` (registered games), `fs_init` (basedir + plain path),
`fs_load_game_info` (fallback detector: `valve/` else first subdir with
`liblist.gam`, then `add_game_directory`; **w2_b045 `load_game_info` is a
`todo!()` stub and is NOT called**), `fs_shutdown` (`clear_search_path`).
Other (2): `host_write_config` (real snapshot via `CvarSystem::write_variables`,
not written to disk), `quit_requested` (shared flag: quit command / SDL Quit /
sys_error / frame budget).

### Neutral (90)

Frame steps `input_frame/client_begin/server_frame/client_frame/http_run`
(counters, `Ok(())` — no sv/cl crates in this batch), activity queries
(field-backed flags, setters provided), output family
(`msg/msg_dev/msgbox/rcon_print/con_print/log_printf` recorded to internal
buffers, `log_close/show_cursor/ui_set_active_menu/key_set_console_dest`),
`sys_error/sys_break` (recorded + quit-flag; `run_host_main` returns the
`host_main` code — the embedder must exit, Rust glue does not `exit()`),
`crash_now` (intentional panic), `daemonize` (foreground `Child` — no libc
dep), `setup_crash_handler`, all sv/cl/mod/net/http/image/sound lifecycle
hooks, `sv_new_game=false`, sound/decal restart surface (empty lists),
`change_game=false`, `mem_print_*`, `minimize_window`, and the remaining
init hooks (`parse_command_line/merge_command_line/alloc_mempool/base_cmd_init/
image_init/sound_init/hpak_init/input_init/key_init/mod_init/net_init*/
netchan_init/net_config/sv_init*/cl_init/http_init/id_init/
cscr_load_default_cvars/touch_init_config/scr_check_startup_vids`).
`RealHostServices` is `!Send`/`!Sync` (same constraint as sibling `CmdSystem`).

### Tests (verbatim counts)

Baseline before this pass: **32 passed / 0 failed**. Existing public API and
all 32 tests kept green (one pre-existing `unused_mut` warning in
`local_game_client_combos` fixed). Added 5 tests (all headless, no SDL calls,
temp gamedir under `std::env::temp_dir()` with `valve/`, cwd/env restored):

- `real_cvar_and_cmd_roundtrip` — cvar get/set/full_set/float through
  `RealHostServices`, console cvar assignment via the CvarHost bridge,
  `set` builtin via cbuf, `echo` builtin output.
- `real_fs_roundtrip_temp_gamedir` — `fs_init`/`fs_load_game_info`, load/search/
  exists/file_base/default_extension/`game_title`, `HostState::exec_f` queues
  the real file into the real cbuf.
- `real_rand_and_no_panic_smoke` — every trait method exercised (crash_now via
  `catch_unwind`), `rand_tick` advances `Rng`, `host_error` teardown path.
- `real_boots_host_main_to_frame_loop` — full `host_main` boot on temp gamedir
  reaches `HostRunState::Frame`, `gamefolder=valve`, `fps_max=72`, stops via
  frame budget (3 `run_platform_events` calls), returns 0.
- `run_host_main_entry_points` — exact `run_host_main` (`-help` → 1) and
  `run_host_main_with_services` (budget 2 → 0).

Final verification (`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b046 cargo test`,
also re-run with `--test-threads=1`):

```
test result: ok. 37 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

i.e. **37 passed / 0 failed** (32 pre-existing + 5 new), 0 doc-tests.
Batch dir cleaned: no `target/` in the batch (external target dir used);
pre-existing `Cargo.lock` kept (regenerated for the new path deps).

## RUNTIME WIRING (W2-B046 -> W2-B070/W2-B019/W2-B040)

Тот же `RealHostServices`, теперь с ленивыми настоящими хостами сиблингов
(поля `sv_host`/`sv_state`/`cl_host`/`common` + внешний `cl_cls`/`cl_cl` для
свободных fn w2_b019): делегировано **64/134** методов (было 44), нейтральных
осталось **70**. Прирост +20 — таблица ниже. Трейт `HostServices` и прежний
API (`run_host_main`, `run_host_main_with_services`) не тронуты; добавлен
тривиальный алиас `pub fn run_engine_headless(args) -> i32` (= `run_host_main`,
SDL по умолчанию выключен). Новые path-deps в `Cargo.toml`:
`w2_b070 = { path = "../W2-B070" }`, `w2_b019 = { path = "../W2-B019" }`,
`w2_b040 = { path = "../W2-B040" }` (существовавшие не дублировались).
Ленивые акцессоры/хелперы: `sv_host_mut()` (конструирует + синкает cvar),
`cl_host_mut() -> Option<...>` (только конструирует транспорт/FS, без cl_init
и без синка — см. ниже почему), `common_mut()`, инспекторы `sv_host()`/
`sv_server_init()`/`cl_host()`/`common_engine()`/`client_static()`/`client()`,
конфиг-подсказки `set_sv_dedicated/set_sv_max_edicts/set_sv_sp_entity/
set_sv_game_dll/set_cl_dedicated/set_common_developer` (применяются при
конструировании; у сервиса нет полей developer/instance HostState).

### Делегированная таблица host -> sv/cl/common (новые +20)

| HostServices | Куда | Как |
|---|---|---|
| `client_begin` | w2_b019 | `host_client_begin(host, cls, &mut userinfo_modified)` |
| `client_frame` | w2_b019 | `host_client_frame(host, cls, cl)` (меню/VGui/game/readpackets/VID/prep/send/predict/screen/audio/console внутри сиблинга) |
| `sv_active` | w2_b070 | флаг интегратора OR `ServerInit::sv_active()` (если построен) |
| `cl_active` | w2_b019 | флаг OR `cl_active(&cls)` (state == Active) |
| `cl_is_in_game` | w2_b019 | флаг OR `cl_is_in_game(&cls, dedicated, maxclients)` |
| `cl_is_in_menu` | w2_b019 | флаг OR `cl_is_in_menu(&cls)` (key_dest == Menu) |
| `cl_max_clients` | w2_b019 | флаг (если != 0) иначе `cl.maxclients` |
| `sv_shutdown(restart)` | w2_b070 | композит: `SvInitHost::sv_shutdown` + `ServerInit::sv_deactivate_server` |
| `sv_unload_progs` | w2_b070 | `ServerInit::sv_free_game_progs` (-> `unload_progs` шов, если не initialized) |
| `sv_force_error` | w2_b070 | `ServerInit::sv_force_error` |
| `sv_new_game(map, load)` | w2_b070 | `ServerInit::sv_new_game(&mut host, map, load)` -> bool (валидация BSP, spawn, activate) |
| `cl_disconnect` | w2_b019 | `cl_disconnect(host, cls, cl, gamefolder, false)` |
| `cl_drop` | w2_b019 | `cl_drop(host, cls, cl, gamefolder)` |
| `cl_clear_edicts` | w2_b019 | `ClientHost::clear_edicts` (шов RealClientHost) |
| `cl_shutdown` | w2_b019 | `cl_shutdown(host, cls, crashed=false)` |
| `netchan_shutdown` | w2_b019 | `RealClientHost::disconnect_netchan()`, только если cl уже построен |
| `net_config(wants, listens)` | w2_b070 | `SvInitHost::net_config(multiplayer=wants, enable=listens)` |
| `sv_init` | w2_b070 | единого entry нет (C `SV_Init` — cvar-регистрация в sv_main.c): ленивое `RealSvInitHost::new(fs)` (регистрирует cvar-подмножество sv_main) + `ServerInit::new()` + синк |
| `sv_init_game_progs` | w2_b070 | `ServerInit::sv_init_game_progs(&mut host)` (-> `load_progs` success-шов) |
| `cl_init` | w2_b019 | `cl_init(host, cls, cl)` (init_engine + init_local: CLIENT_CVARS/COMMANDS) |

Усилены уже делегированные (счёт не меняется): `cvar_get` зеркалится во все
построенные реестры (sv `register_cvar`, cl register-or-set, common
`CommonEngine::cvar_get`); `cvar_full_set`/`cvar_set_float` — в построенные
sv+cl; `fs_load_game_info` строит common и добавляет gamedir в FS
построенных sv/cl/common (`sync_fs_to_siblings`); `fs_file_exists` OR-ит
`common.fs_get_disk_path` (если построен); `fs_shutdown` чистит search-path
построенных sv/cl FS.

Близкие по имени, но НЕ делегированные (семантика/параметры расходятся):
`change_game` (это pChangeGame из hl.exe, не `w2_b019::cl_change_game`;
reset-флага в сигнатуре нет — остался `false`); `mod_clear_all`/`mod_shutdown`
(`SvInitHost::mod_free_unused` — это Mod_FreeUnusedModels, не ClearAll);
`net_config` в cl (`allow_remote, nat` против хостовых `wants, listens`);
`net_init`/`net_init_masters`/`netchan_init` (NET_* из network.c/w2_b055 —
транспорт и NetChan клиента сиблинг строит в конструкторе/`connect_netchan`,
не в этих хуках); output-семейство `msg/msg_dev/sys_print`-аналогов common
(RealCommonEngine печатает в stdout/stderr — двойной вывод и чужие буферы;
хостовые буферы остаются авторитетными); `mem_free_pool` (common `mem_free`
освобождает только собственный fs_load-реестр, не zone-пул хоста);
`host_write_config` (уже делегирован хост-CvarSystem снапшоту; cl
`write_config_now` пишет config.cfg через свою FS — не зовём).

### Синк-стратегия (только внутри W2-B046, сиблинги не редактировались)

- **Момент построения**: sv — при первом sv-вызове/`sv_init` (в `host_main`
  это после регистраций cvar/команд и после `fs_load_game_info` в
  init_common, поэтому снапшот полный), FS — `sibling_fs()` (basedir=root,
  plain `root/`, `add_game_directory(root/<gf>/)`). Cl — при первом
  cl-вызове/`cl_init`, gamedir = `root/<gf>` или сам root (конструктор
  сиблинга сам ставит basedir=parent + gamedir). Common — в
  `fs_load_game_info` (root/gamefolder уже известны; developer — только
  подсказка `set_common_developer`, дефолт 0), плюс реплей уже
  зарегистрированных хост-cvar в его реестр.
- **Cvar снапшот при построении**: хост -> сиблинг форсит значения
  (sv: `register_cvar` + `full_set`; cl: существующий `set_cvar_string`,
  отсутствующий `get` через локальный `ClCvarShim` — публичный
  `CvarSpec<'static>` рантайм-имена не принимает). Обратно сиблинг -> хост
  идут только ОТСУТСТВУЮЩИЕ в хосте имена (хост побеждает при коллизии:
  fps_max=72 хоста не перетирается дефолтами сиблингов, а cl_cmdrate=30 и
  skill/maxplayers докладываются в хост). Для cl снапшот хост->cl делается
  СТРОГО ПОСЛЕ настоящего `w2_b019::cl_init`: до него заполнение реестра
  сломало бы гейт `if cvars.is_empty() { Cvar_Init }` внутри `init_engine`.
- **Живые зеркала**: после построения `cvar_get` регистрируется во всех
  построенных реестрах, `cvar_full_set`/`cvar_set_float` — в sv+cl (у
  common сеттера в трейте нет). Геттеры (`cvar_string/value`, `host_*`)
  читают только хост-реестр. Activity-геттеры — OR флаг/сиблинг (см. таблицу).
- **FS**: инстансы разные (w2_b045 `Filesystem` не Clone) — копии путей;
  `fs_load_game_info` досыпает gamedir уже построенным. `cl.messages`
  дрейнется в хостовый output после cl делегирований и cvar-зеркал.

### Остаточный рассинхрон (честно)

1. Три cvar-реестра + три CmdSystem: изменения внутри сиблингов (их консоль,
   exec конфигов, latch) обратно в хост не текут; команды, зарегистрированные
   только у сиблингов (CLIENT_COMMANDS и т.п.), хостовому CmdSystem не видны,
   и наоборот (host quit/exec внутри сиблинг-консолей — no-op замыкания).
2. FS: переинициализация хост `fs_init` и поздние search-path правки у
   построенных сиблингов не обновляются (кроме add_game_directory в
   fs_load_game_info); списки pak/wad снимаются в момент add.
3. Common: developer/root/gamefolder заморожены в момент построения
   (билдеры по значению, сеттера developer нет); значения cvar, обновлённые
   полным сетом после регистрации, в common устаревают.
4. Cl двойное состояние: внешний cls/cl (здесь, для свободных fn) против
   `RealClientHost::own_cls/own_cl` внутри швов `*_engine` — сиблинговая
   архитектура, обе копии живут по-своему.
5. Sv `load_progs` — success-шов сиблинга (всегда true, DLL не грузится):
   `has_instance=true` не означает загруженную game DLL. Полного C
   `SV_Shutdown` (sv_main.c) в w2_b070 нет — композит выше; sibling
   deactivate не сбрасывает `svs.initialized`, поэтому `sv_active()` может
   остаться true после shutdown.
6. Dedicated/developer подсказки по умолчанию false/0: сервис не знает
   instance/developer HostState — пока интегратор не вызовет сеттеры до
   первого делегирования, ветки сиблингов (dedicated deathmatch-форс,
   mod_free_unused в activate, гейты Con_Printf* в common) идут по дефолту.

### Оставшиеся нейтральные (70) по причинам

- **Вывод/UI/фаталы, записанные в буферы хоста (13)**: `msg`, `msg_dev`,
  `msgbox`, `rcon_print`, `con_print`, `log_printf`, `log_close`,
  `show_cursor`, `ui_set_active_menu`, `key_set_console_dest`, `sys_error`,
  `sys_break`, `crash_now` — реальная запись + quit-флаг (panic у crash_now);
  делегации в stdout/stderr сиблингов сознательно отклонены выше.
- **Шаги кадра и init без сиблинга (24)**: `input_frame` (IN_*),
  `server_frame` (SV_RunFrame в sv_main/sv_phys — у ServerInit фрейм-шага
  нет), `http_run`; платформенные решения `daemonize`, `setup_crash_handler`,
  `parse_command_line`, `merge_command_line`, `init_log`, `alloc_mempool`,
  `base_cmd_init`; init-хуки подсистем, которых нет среди сиблингов:
  `image_init`, `sound_init`, `hpak_init`, `input_init`, `key_init`,
  `mod_init`, `net_init`, `net_init_masters`, `netchan_init`, `http_init`,
  `id_init`, `cscr_load_default_cvars`, `touch_init_config`,
  `scr_check_startup_vids` (scr_vid, не update_screen сиблинга).
- **Lifecycle/shutdown без контрчасти в периметре (22)**:
  `sv_shutdown_filter`, `sv_start_sound`, `sv_start_music` (sv_game),
  `cl_write_message_history`, `mod_clear_all`, `mod_shutdown`,
  `net_shutdown`, `http_shutdown`, `image_shutdown`, `sound_shutdown`,
  `mem_free_pool`, `con_clear`, `wcon_clear`, `con_clear_auto_complete`,
  `sys_destroy_console`, `sys_close_log`, `sys_restore_crash_handler`,
  `touch_write_config`, `minimize_window`, `mem_print_list`,
  `mem_print_stats`, `change_game` (pChangeGame — см. отклонённые выше).
- **Restart sounds/decals целиком (11)**: `get_current_static_sounds`,
  `stop_sound`, `stream_current_state`, `entity_of_index`,
  `create_decal_list`, `clear_all_decals`, `entity_model_index`,
  `sv_restore_custom_decal`, `decal_index`, `sv_create_studio_decal`,
  `sv_create_decal` (S_/R_/sv_game периметр; у w2_b070/w2_b019 таких швов нет).

Итого 13+24+22+11 = **70**.

Точный нейтральный список (70): daemonize, setup_crash_handler, input_frame,
server_frame, http_run, msg, msg_dev, msgbox, rcon_print, con_print,
log_printf, log_close, show_cursor, ui_set_active_menu, key_set_console_dest,
sys_error, sys_break, crash_now, sv_shutdown_filter, sv_start_sound,
sv_start_music, cl_write_message_history, mod_clear_all, mod_shutdown,
net_shutdown, http_shutdown, con_clear, wcon_clear, con_clear_auto_complete,
image_shutdown, sound_shutdown, mem_free_pool, sys_destroy_console,
sys_close_log, sys_restore_crash_handler, touch_write_config,
minimize_window, mem_print_list, mem_print_stats, change_game,
get_current_static_sounds, stop_sound, stream_current_state, entity_of_index,
create_decal_list, clear_all_decals, entity_model_index,
sv_restore_custom_decal, decal_index, sv_create_studio_decal, sv_create_decal,
parse_command_line, merge_command_line, init_log, alloc_mempool,
base_cmd_init, image_init, sound_init, hpak_init, input_init, key_init,
mod_init, net_init, net_init_masters, netchan_init, http_init, id_init,
cscr_load_default_cvars, touch_init_config, scr_check_startup_vids.

### Тесты (verbatim)

Baseline до wiring: **37 passed / 0 failed** (все зелёные и после wiring,
до новых тестов). Добавлено 2 (итого **39 passed / 0 failed**, 0 doc-tests,
0 warnings; повтор `-- --test-threads=1` — тот же результат):

- `wiring_boot_smoke_sv_cl_common` — temp gamedir (`valve/` + минимальный
  `liblist.gam` + config.cfg), полный `host_main` с бюджетом 40 итераций:
  rc=0, state Frame, gamefolder valve, без Sys_Error в output; sv/cl/common
  построены хуками, `cl_cls.initialized`, шаги client_begin/client_frame/
  server_frame в step_calls; синк: sv fps_max=72, хост cl_cmdrate=30 от cl,
  common fps_max=72; прямые вызовы: client_frame инкрементит cls.framecount,
  `sv_new_game` на отсутствующую карту = false, `sv_init_game_progs` ставит
  has_instance.
- `wiring_direct_sv_cl_lifecycle_counters` — прямые делегирования без цикла:
  maxplayers=1 от sv в хосте, progs_loaded true->false через unload,
  sv_shutdown_count=1, cl init_engine_calls=1, framecount=1,
  clear_edicts_calls=1, disconnect->Disconnected, shutdown сбрасывает
  initialized, net_config(true,true) записан именно в sv-шов.

Проверка: `CARGO_TARGET_DIR=/tmp/opencode/rt-w2b046w cargo test` GREEN.
В батче не оставлены `target/` (внешний таргет) и `Cargo.lock` (удалён,
регенерируется первым cargo-вызовом). SDL по-прежнему выключен по умолчанию.

## RUNTIME WINDOW (W2-B046 -> W3-B079 WindowGlContext)

Прикреплено окно к `RealHostServices` (только этот батч: `Cargo.toml`,
`src/lib.rs`, этот раздел). Sibling API проверен в `batches/W3-B079/src/lib.rs`
перед врезкой: `pub struct WindowGlContext`,
`create_window_gl(title, w, h, fullscreen) -> Result<Self, String>`,
`swap_buffers(&self)`, `size(&self) -> (i32, i32)`, `Drop` удаляет GL-контекст
и окно (без `SDL_QuitSubSystem`).

- Dep: `w3_b079 = { path = "../W3-B079" }` добавлен в `[dependencies]`.
- Поле: `window: Option<w3_b079::WindowGlContext>` в `RealHostServices`,
  init `None` в `new()` (SDL по умолчанию выключен, окна в host-flow не было).
- API (точные имена, на `RealHostServices`):
  - `pub fn open_window(&mut self, title: &str, w: i32, h: i32, fullscreen: bool) -> Result<(), String>` —
    если `sdl_enabled == false`, сначала `set_sdl_enabled(true)`; затем
    `WindowGlContext::create_window_gl(...)` кладётся в `self.window`,
    ошибка sibling'а маппится в `Err(String)` с контекстом
    `open_window(title, WxH, fullscreen=...): ...`. Если окно уже открыто —
    идемпотентный `Ok(())` (выбран этот вариант): существующее окно не
    пересоздаётся и параметры не меняются.
  - `pub fn close_window(&mut self)` — `self.window.take()` (Drop уничтожает
    контекст/окно); идемпотентно, без окна — no-op.
  - `pub fn swap_window_buffers(&self)` — `Some` -> `swap_buffers()`, иначе no-op.
  - `pub fn window_size(&self) -> Option<(i32, i32)>` — `window.size()`, иначе `None`.

### Точка врезки в кадровый путь

`HostServices::run_platform_events` у `RealHostServices` (его зовёт
`HostState::run_frame` раз за кадр из `frame_loop`): после существующего
`self.pump_sdl()` (только если `sdl_enabled`) добавлен блок —
`if self.window.is_some() { self.swap_window_buffers(); }` с комментарием
RUNTIME WINDOW. Ровно один swap за вызов, строго после pump'а событий.
`host_main`/`frame_loop`/`run_frame` не перестраивались, `send_key_events`
не тронут.

### Headless-поведение

В дефолтных тестах реальное окно НЕ открывается. Тест
`window_open_headless_dummy_fails_gracefully` ставит
`SDL_VIDEODRIVER=dummy` через `std::env::set_var` ДО вызова `open_window`:
dummy-GL не даёт контекста, поэтому возвращается graceful `Err` с контекстом
`open_window`, без паники, `window` остаётся `None`, `window_size()` = `None`,
а `sdl_enabled` после вызова = `true` (флаг выставляется до создания).
`close_window`/`swap_window_buffers` после фейла — no-op. Env-переменная
восстанавливается после теста. Остальные два теста — только no-op пути без окна.

### Тесты (verbatim)

Baseline до WINDOW: **39 passed / 0 failed** (все зелёные и после WINDOW,
до новых тестов). Добавлено 3 (`window_open_headless_dummy_fails_gracefully`,
`window_close_without_window_is_idempotent`,
`window_swap_without_window_is_noop`):

```
test result: ok. 42 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Итого **42 passed / 0 failed**, 0 doc-tests (повтор `-- --test-threads=1` —
тот же результат). Проверка:
`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b046win cargo test` GREEN (единственный
warning — pre-existing `non_camel_case_types` на `qboolean` в sibling'е
`w3_b079`; предупреждений в самом `w2_b046` нет). В батче не оставлены
`target/` (внешний таргет) и `Cargo.lock` (удалён после проверки —
регенерируется первым cargo-вызовом, как в предыдущих проходах).

## RUNTIME GL ENABLE (W2-B046 -> W2-B019 RealClientHost)

Привязка успеха открытия окна к разрешению клиенту рисовать. Sibling API
проверен в `batches/W2-B019/src/lib.rs` перед врезкой: `pub fn
set_gl_enabled(&mut self, on: bool)`, `pub fn set_vid_size(&mut self,
width: i32, height: i32)`, pub-поля `gl_enabled: bool`, `vid_width: i32`,
`vid_height: i32`, `gl_frames_drawn: u64` (**поле**, не метод — в отличие
от предположения в задаче на этот проход). `update_screen_engine` сиблинга
рисует (и инкрементит `gl_frames_drawn`) только при
`own_cls.initialized && gl_enabled`; до этой врезки `gl_enabled` никто не
ставил, поэтому ни одного кадра в окно не уходило. Dep `w2_b019` в
`Cargo.toml` уже был (RUNTIME WIRING), новых нет. Только этот батч.

### Точки врезки (точные имена, на `RealHostServices`)

- `fn enable_client_gl_for_window(&mut self, w: i32, h: i32)` (private) —
  вся enable-логика одним местом: ленивый `cl_host_mut()` (существующий
  get-or-construct хелпер из WIRING; при фейле конструирования — no-op с
  note `enable_client_gl_for_window(cl_host_unavailable)`), затем
  `cl.set_gl_enabled(true)` + `cl.set_vid_size(w, h)`. Выделено отдельно,
  тестируется без окна/дисплея.
- `pub fn open_window(...)` — только в success path, ПОСЛЕ
  `self.window = Some(ctx)`: `let (vw, vh) = self.window_size().unwrap_or((w, h))`
  (фактический drawable-размер, HiDPI-aware; fallback — аргументы), затем
  `enable_client_gl_for_window(vw, vh)`. При ошибке создания GL не трогается
  (cl_host даже не конструируется). Идемпотентный путь (окно уже открыто):
  параметры окна как прежде не меняются, но если GL ещё не включён —
  до-включается по фактическому `window_size()` (например, первый enable
  не построил хост).
- `pub fn close_window(&mut self)` — ДО `self.window.take()`:
  `cl.set_gl_enabled(false)` на уже построенном `cl_host` через `as_mut()`
  (НЕ через `cl_host_mut()` — конструировать хост ради отключения нельзя;
  если хоста нет, его дефолтный `gl_enabled=false` и так корректен). Затем
  Drop окна как прежде.
- `pub fn gl_frames_drawn(&self) -> u64` — делегат в pub-поле сиблинга:
  `cl_host.gl_frames_drawn`, `0` если хост не построен (без ленивого
  конструирования в геттере).

### Порядок кадра (swap vs draw) — НЕ перестраивался

Проверено по коду: `HostState::run_frame` сначала зовёт
`svc.run_platform_events()`, потом `frame(svc, dt)`, а внутри `frame` —
`svc.client_frame()` → `host_client_frame` → `update_screen_engine`.
У `RealHostServices` точка swap'а — конец `run_platform_events` (после
pump'а). Итог по итерациям: в начале кадра N свапаются пиксели, нарисованные
кадром N-1; кадр N рисуется только после этого. То есть draw кадра N
показывается в начале N+1 — ровно 1 кадр латентности, как во многих
движках. Порядок сознательно оставлен как есть (задача требовала не
перестраивать frame order), задокументирован здесь.

### Поведение без окна/клиента

GL включается только при успешном создании окна; до `cl_init`
(`own_cls.initialized=false`) `update_screen_engine` по-прежнему молчит —
включение флага заранее безопасно. `close_window` без хоста/окна — no-op
как прежде (плюс не конструирует хост).

### Тесты (verbatim)

Baseline до GL ENABLE: **42 passed / 0 failed** (все зелёные и после врезки,
до новых тестов). Добавлено 2, существующий dummy-тест расширен ассертами
GL (при фейле `open_window` под `SDL_VIDEODRIVER=dummy`: `cl_host` не
построен, `gl_enabled=false`, `gl_frames_drawn()==0` — и после
`close_window`):

- `gl_enable_client_for_window_sets_gl_and_vid_size` — fresh
  `RealHostServices` на temp-rootdir: `enable_client_gl_for_window(1024, 768)`
  напрямую (без дисплея) → cl_host построен лениво, `gl_enabled==true`,
  `vid_width/vid_height==1024/768`, `gl_frames_drawn()==0`; затем
  `close_window()` → `gl_enabled==false`.
- `gl_frames_drawn_zero_without_cl_host` — геттер на свежем сервисе = 0 и
  не конструирует хост; `close_window` без хоста тоже не конструирует.

```
test result: ok. 44 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Итого **44 passed / 0 failed**, 0 doc-tests (повтор `-- --test-threads=1` —
тот же результат). Проверка:
`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b046gl cargo test` GREEN
(единственный warning — pre-existing `non_camel_case_types` на `qboolean`
в sibling'е `w3_b079`; предупреждений в самом `w2_b046` нет). В батче не
оставлены `target/` (внешний таргет) и `Cargo.lock` (удалён после проверки).

## RUNTIME TEXT (W2-B046 -> W2-B028 Console + GlConsoleRenderer)

Привязка отрисовки консоли к GL-контексту открытого окна. Sibling API
проверен в `batches/W2-B028/src/lib.rs` перед врезкой: состояние —
`pub struct Console` (`Console::new()` + `init()` = Con_Init, поле
`initialized`, `fonts[3]`, `cur_font_index`); загрузка шрифта —
`Console::load_conchars(loader: &mut dyn FontLoader, screen_width, fontnum)`;
реальный загрузчик — `BitmapMenuFontLoader` (`FontLoader`: `load_font`
через W3-B169/BitmapFont + W3-B138 BMP, `decoded_rgba()` кэш,
`sheet_size()` = 256x256) и `upload_menu_font_texture(rgba, w, h) -> u32`
(прямой GL FFI сиблинга); draw-входы — `Console::run_console`
(анимация frac), `Console::draw_console_decision(&DrawConsoleParams)
-> DrawOutcome::{None,Solid{frac,fill},Notify}`,
`Console::draw_solid_console(renderer, dec, frac, fill, sw, sh, black,
alpha, developer, progress_active, key_dest, blink_off, build_string)`,
`Console::draw_notify(...)`; рендерер — `GlConsoleRenderer<G:
w3_b003::GlBackend>: Renderer` (`with_direct_gl_bind`: `glBindTexture`
прямым FFI при текущем контексте). Реэкспортов w3_b003 в W2-B028 нет,
поэтому dep'ы оба: `w2_b028 = { path = "../W2-B028" }` и
`w3_b003 = { path = "../W3-B003" }` (`RealGl::new()` инстанцируется
здесь). Только этот батч (`Cargo.toml`, `src/lib.rs`, этот раздел);
W2-B028 не редактировался.

### Поля и точка врезки

- Поля `RealHostServices`: `console: Option<w2_b028::Console>` (None до
  первого кадра с окном), `font_loaded: bool`, `font_texture: u32`
  (GL-хэндл листа, обязан переживать кадры — при `texture == 0`
  `GlConsoleRenderer` квады символов не шлёт), `console_last_draw:
  Option<Instant>` (dt для анимации frac).
- `fn draw_console_frame(&mut self)` (private): гард `window.is_none()`
  -> ранний return (консоль не строится, шрифт не грузится, паник нет).
  С окном: ленивый `Console::new()` + `init()`; если `!font_loaded` —
  один раз `BitmapMenuFontLoader::new()` + `load_conchars(loader,
  screen_width, -1)` + `upload_menu_font_texture(loader.decoded_rgba(),
  256, 256)`; `font_loaded = font.valid && texture != 0`, иначе note
  `draw_console_frame(font_load_failed)` и graceful retry следующим
  кадром. Затем `run_console(developer>0, key_dest, state, conspeed,
  dt)` + `draw_console_decision` и ветка по исходу: `Solid` ->
  `draw_solid_console(..., progress_active=false, build_string=None)`,
  `Notify` -> `draw_notify(...)`, `None` -> ничего. Рендерер на кадр:
  `GlConsoleRenderer::with_direct_gl_bind(w3_b003::RealGl::new(),
  cur_font, font_texture)` — путь, который при текущем контексте
  реально эмитит GL (квады + bind текстуры). State/key_dest мапятся из
  внешнего `cl_cls` (w2_b019 `ConnState`/`KeyDest`) в типы W2-B028
  один-в-один. Cvar-ы хостового реестра с фолбэками на дефолты
  `w2_b028::CON_CVARS`: scr_conspeed=600, con_maxfrac=1,
  con_halffrac=0.5, con_notifytime=3, con_alpha (fallback 1.0),
  con_black, developer (variable_integer напрямую).
- **Insertion point (выбран по фактическому порядку кадра)**:
  `RealHostServices::run_platform_events` — `pump_sdl()` ->
  **`draw_console_frame()`** -> `swap_window_buffers()`, т.е. draw
  строго перед swap в той же итерации. Альтернатива через
  `run_console_engine` отклонена по коду: у трейта `HostServices`
  этого батча такого метода нет (grep по lib.rs — 0), а
  `w2_b019::ClientHost::run_console_engine` реализован sibling'ом
  `RealClientHost` (счётчик `console_calls` + `cbuf_execute`) и из
  B046 недостижим без правки соседа; к тому же вызов идёт внутри
  `host_client_frame` в `client_frame`, а `HostState::run_frame`
  зовёт `run_platform_events` (с текущим swap) ДО `frame()` —
  draw там лёг бы после свапа итерации. В выбранной точке консоль
  рисуется поверх пикселей прошлого `client_frame`, ещё лежащих в
  backbuffer, и показывается этим же swap'ом.

### Headless-поведение

Реальное окно в дефолтных тестах не открывается, живой font-load путь
(нужен текущий GL-контекст и настоящий `WindowGlContext`; fake'а у
sibling'а нет) не упражняется — он недостижим при `window.is_none()`
по построению. Dummy-путь проверен: после фейла `open_window` под
`SDL_VIDEODRIVER=dummy` draw остаётся no-op с `font_loaded=false`.

### Тесты (verbatim)

Baseline до TEXT: **44 passed / 0 failed** (все зелёные и после врезки,
до новых тестов). Добавлено 2:

- `console_draw_without_window_is_noop` — `cl_cls.state=Active`,
  `key_dest=Console` выставлены вручную; прямые вызовы
  `draw_console_frame()` (дважды) и `run_platform_events()` без окна:
  `console.is_none()`, `font_loaded=false`, `font_texture=0`, без паник.
- `console_draw_after_failed_window_open_stays_unloaded` —
  `SDL_VIDEODRIVER=dummy` до `open_window` (Err, `window=None`), затем
  `draw_console_frame()`: no-op, `font_loaded=false`, текстуры нет;
  env восстанавливается.

```
test result: ok. 46 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Итого **46 passed / 0 failed**, 0 doc-tests (повтор `-- --test-threads=1` —
тот же результат). Проверка:
`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b046t cargo test` GREEN
(warnings только sibling'ов: `xtypes` non_camel_case_types x26,
`w3_b079` и `w3_b169` по одному; предупреждений в самом `w2_b046` нет).
В батче не оставлены `target/` (внешний таргет) и `Cargo.lock` (удалён
после проверки — регенерируется первым cargo-вызовом).

## RUNTIME WORLD LOAD (W2-B046 -> W2-B019 RealClientHost)

Привязка загрузки мира карты к рендеру через тот же `RealHostServices`
(только этот батч: `src/lib.rs`, этот раздел; `Cargo.toml` не тронут —
dep `w2_b019 = { path = "../W2-B019" }` уже существовал с RUNTIME WIRING).

Sibling API проверен в `batches/W2-B019/src/lib.rs` перед врезкой
(точные сигнатуры):

```rust
pub fn load_world_model(&mut self, map_name: &str) -> Result<usize, String>
pub fn has_world_model(&self) -> bool
```

`load_world_model` читает `maps/<map>.bsp` через FS-сиблинга
(`gamedironly=false`), парсит `w2_b054::load_brush_model`
(`for_world` + `NoTextureLoader`), конвертит и ставит мир
`set_world_model(Some(..))`; возвращает число поверхностей.

### API (точные сигнатуры, на `RealHostServices`, impl-блок)

```rust
pub fn load_world_model_for_render(&mut self, map_name: &str) -> Result<usize, String>
pub fn has_world_model(&self) -> bool
```

- `load_world_model_for_render` — тело: существующий ленивый
  `cl_host_mut()` (get-or-construct; логика конструирования `ensure_cl_host`
  не дублируется) -> `cl.load_world_model(map_name)`; `None`-хост маппится
  в `Err("load_world_model_for_render: cl host unavailable")`.
  Ставит render-world для `update_screen_engine` сиблинга (рисует при
  включённом GL + initialized клиенте). Предусловие (в doc-комментарии):
  fs-gamedir уже определён — host-flow `fs_load_game_info` или rootdir-hint
  (`with_rootdir`); вызывающие грузят ПОСЛЕ init. Ошибка загрузки прежнюю
  мировую модель не трогает, паник нет.
- `has_world_model` — делегат:
  `self.cl_host.as_ref().map(|h| h.has_world_model()).unwrap_or(false)`;
  геттер хост лениво НЕ конструирует (`false`, если хост не построен).
- Точка врезки: сразу после `gl_frames_drawn` в секции RUNTIME GL ENABLE
  (та же рендер-группа методов).

### Тесты (verbatim)

Baseline до WORLD LOAD фактически **46 passed / 0 failed** (перепроверено
прогоном ДО правок; «44» в постановке — счёт до секции TEXT выше).
Добавлено 2 (дисплей не требуется, window не открывается, BSP-байты не
нужны — tiny-BSP билдер из тестов W2-B019 НЕ копировался):

- `world_load_missing_map_for_render_is_err` — temp-rootdir (`valve/`),
  `fs_init` + `fs_load_game_info` (`loaded_gamefolder == valve`), до
  загрузки `cl_host.is_none()` и `has_world_model()==false`;
  `load_world_model_for_render("does_not_exist_map")` -> `Err` с
  `maps/does_not_exist_map.bsp`, cl_host построен делегатом лениво,
  мир не установлен; пустое имя — тоже `Err`.
- `world_load_has_world_model_delegates_to_cl_host` — smoke без BSP:
  свежий сервис `has_world_model()==false` без конструирования хоста;
  через `cl_host_mut()` + `set_world_model(Some(Default::default()))`
  (тип выводится из сигнатуры сиблинга; `w3_b020` в deps батча нет)
  делегат видит `true`, после `set_world_model(None)` — снова `false`.

```
test result: ok. 48 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Итого **48 passed / 0 failed**, 0 doc-tests (повтор `-- --test-threads=1` —
тот же результат). Проверка:
`CARGO_TARGET_DIR=/tmp/opencode/rt-w2b046m cargo test` GREEN
(warnings только sibling'ов: `xtypes` non_camel_case_types x26,
`w3_b079`/`w3_b169` по одному; предупреждений в самом `w2_b046` нет).
В батче не оставлены `target/` (внешний таргет) и `Cargo.lock` (удалён
после проверки — регенерируется первым cargo-вызовом).
