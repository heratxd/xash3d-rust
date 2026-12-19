//! W2-B046: порт `xash3d/engine/common/host.c` (1454 строки) в Rust.
//!
//! PASS 1: trait-driven ядро главного цикла. Чистая тайминг/сиквенс-логика
//! (`Host_Frame`, `Host_FilterTime`, `Host_Autosleep`, `Host_RunFrame`,
//! `Host_FrameLoop`, `Host_Error`, `Host_EndGame`, `Host_Shutdown`, декали,
//! консольные команды exec/game/memlist/userconfigd, restart sounds/decals)
//! реализована РЕАЛЬНО на [`HostState`]; все вызовы движка/платформы — через
//! [`HostServices`] (интегратор обязан реализовать семантику C-функций).
//!
//! C → Rust mapping:
//! - глобалы `host`, `pChangeGame`, статики `num_decals`, `oldtime` в
//!   FilterTime/RunFrame, `hosterror1/2`, `recursive` → поля [`HostState`];
//! - `setjmp/longjmp` (`Host_AbortCurrentFrame`) → `Result<(), FrameAbort>`
//!   на шагах кадра + [`FrameOutcome::Aborted`];
//! - `Sys_Error`/`Sys_Break` (C: `Sys_Quit` → `Host_Shutdown` → `exit`,
//!   никогда не возвращаются) → trait-вызов + [`HostErrorOutcome::Fatal`]
//!   (ядро дальше НЕ продолжает работу);
//! - `*(int*)0` (`Host_Crash_f`) → `HostServices::crash_now` (по умолчанию panic);
//! - varargs `Host_Error("%s", ...)` → вызывающий передаёт уже отформатированную строку.

/// D_INFO = 1 ("-dev 1"). // dedup: common.h enum D_*
pub const D_INFO: i32 = 1;
/// D_WARN = 2. // dedup
pub const D_WARN: i32 = 2;
/// D_ERROR = 3. // dedup
pub const D_ERROR: i32 = 3;
/// D_AICONSOLE = 4. // dedup
pub const D_AICONSOLE: i32 = 4;
/// D_NOTE = 5. // dedup
pub const D_NOTE: i32 = 5;

/// MIN_FPS (common.h): host minimum fps value for maxfps.
pub const MIN_FPS: f64 = 15.0;
/// MAX_FPS (common.h): upper limit for maxfps.
pub const MAX_FPS: f64 = 500.0;
/// MAX_FRAMETIME (common.h).
pub const MAX_FRAMETIME: f64 = 0.1;
/// MIN_FRAMETIME (common.h).
pub const MIN_FRAMETIME: f64 = 0.000001;
/// DEFAULT_DEV (defaults.h,ifndef → 0).
pub const DEFAULT_DEV: i32 = 0;
/// MAX_DECALS (common.h).
pub const MAX_DECALS: usize = 512;
/// CS_SIZE (common.h): размер config string.
pub const CS_SIZE: usize = 64;
/// MAX_STRING (common.h).
pub const MAX_STRING: usize = 256;
/// CVAR_ARCHIVE = BIT(0). // dedup: crtlib.h cvar_flags_t
pub const CVAR_ARCHIVE: i32 = 1 << 0;
/// CVAR_INIT = BIT(14). // dedup
pub const CVAR_INIT: i32 = 1 << 14;
/// CVAR_LATCH = BIT(15). // dedup
pub const CVAR_LATCH: i32 = 1 << 15;
/// CVAR_READ_ONLY = BIT(16). // dedup
pub const CVAR_READ_ONLY: i32 = 1 << 16;
/// CHAN_STATIC = 6 (const.h). // dedup
pub const CHAN_STATIC: u8 = 6;
/// FDECAL_STUDIO = 0x40 (protocol.h). // dedup
pub const FDECAL_STUDIO: u32 = 0x40;
/// ENGINE_WRITE_LARGE_COORD = 1<<0 (engine_features.h). // dedup
pub const ENGINE_WRITE_LARGE_COORD: u32 = 1 << 0;
/// ENGINE_BUILD_SURFMESHES = 1<<1. // dedup
pub const ENGINE_BUILD_SURFMESHES: u32 = 1 << 1;
/// ENGINE_LOAD_DELUXEDATA = 1<<2. // dedup
pub const ENGINE_LOAD_DELUXEDATA: u32 = 1 << 2;
/// ENGINE_TRANSFORM_TRACE_AABB = 1<<3. // dedup
pub const ENGINE_TRANSFORM_TRACE_AABB: u32 = 1 << 3;
/// ENGINE_LARGE_LIGHTMAPS = 1<<4. // dedup
pub const ENGINE_LARGE_LIGHTMAPS: u32 = 1 << 4;
/// ENGINE_COMPENSATE_QUAKE_BUG = 1<<5. // dedup
pub const ENGINE_COMPENSATE_QUAKE_BUG: u32 = 1 << 5;

/// C-макрос `bound(low, num, high)` из mathlib.h, дословно:
/// `boundmin(boundmax(num, high), low)`, т.е.
/// `(num < high ? num : high) >= low ? that : low`.
/// Семантика на NaN — как в C (NaN → high, т.к. `NaN < high` ложно), НЕ как `f64::clamp`.
pub fn bound(low: f64, num: f64, high: f64) -> f64 {
    let v = if num < high { num } else { high };
    if v >= low { v } else { low }
}

/// `Host_CompareFileTime`: -1/0/1 по сравнению двух времён.
pub fn compare_file_time(ft1: i32, ft2: i32) -> i32 {
    if ft1 < ft2 { -1 } else if ft1 > ft2 { 1 } else { 0 }
}

/// Префиксный `Q_atoi`: читает опциональный знак и начальные цифры, стоп на первой не-цифре.
fn q_atoi_prefix(s: &str) -> i32 {
    let mut n: i64 = 0;
    let mut sign: i64 = 1;
    let mut started = false;
    for ch in s.chars() {
        if !started && (ch == '-' || ch == '+') {
            if ch == '-' { sign = -1; }
            continue;
        }
        if ch.is_ascii_digit() {
            started = true;
            n = n * 10 + (ch as i64 - '0' as i64);
        } else {
            break;
        }
    }
    (sign * n) as i32
}

/// Логика уровня разработчика из `Host_InitCommon`:
/// `developer = DEFAULT_DEV`; `-console` → `developer = 1`;
/// `-dev` присутствует: если есть параметр и его ПЕРВЫЙ символ — цифра →
/// `developer = abs(Q_atoi(param))` (присваивание!), иначе `developer++`.
pub fn compute_developer_level(console_flag: bool, dev_present: bool, dev_param: Option<&str>) -> i32 {
    let mut dev = DEFAULT_DEV;
    if console_flag {
        dev = 1;
    }
    if dev_present {
        match dev_param {
            Some(p) if p.chars().next().is_some_and(|c| c.is_ascii_digit()) => {
                dev = q_atoi_prefix(p).abs();
            }
            _ => dev += 1,
        }
    }
    dev
}

/// Предсказание типа инстанса (Host_InitCommon, не-XASH_DEDICATED ветка):
/// `-dedicated` или progname начинается с '#' → Dedicated, иначе Normal.
pub fn determine_instance(dedicated_flag: bool, progname: &str) -> HostInstance {
    if dedicated_flag || progname.starts_with('#') {
        HostInstance::Dedicated
    } else {
        HostInstance::Normal
    }
}

/// Снимает ОДИН завершающий '/' (C: `s[strlen-1] = 0` один раз).
/// Отличие от C: пустая строка — no-op (в C это чтение `s[-1]`, UB).
pub fn strip_one_trailing_slash(s: &mut String) {
    if s.ends_with('/') {
        s.pop();
    }
}

/// Приоритет rodir: аргумент `-rodir` → env `XASH3D_RODIR` → пустая строка (отключён).
pub fn choose_rodir(arg: Option<&str>, env: Option<&str>) -> String {
    match arg {
        Some(a) => a.to_string(),
        None => env.unwrap_or("").to_string(),
    }
}

/// `host_state` из common.h (дискриминанты = C enum).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostRunState {
    /// HOST_INIT = 0: initialize operations.
    Init = 0,
    /// HOST_FRAME = 1: host running.
    Frame = 1,
    /// HOST_SHUTDOWN = 2: shutdown operations.
    Shutdown = 2,
    /// HOST_ERR_FATAL = 3: sys error.
    ErrFatal = 3,
    /// HOST_SLEEP = 4: sleeped by different reason, e.g. minimize window.
    Sleep = 4,
    /// HOST_NOFOCUS = 5: same as HOST_FRAME, but disable mouse.
    NoFocus = 5,
    /// HOST_RESTART = 6: during the changes video mode.
    Restart = 6,
    /// HOST_CRASHED = 7: an exception handler called.
    Crashed = 7,
}

/// `instance_t` из common.h.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostInstance {
    /// HOST_UNKNOWN = 0: prevent detecting as normal before host.type set.
    Unknown = 0,
    /// HOST_NORMAL = 1: listen server, singleplayer.
    Normal = 1,
    /// HOST_DEDICATED = 2.
    Dedicated = 2,
}

/// Сигнал аборта текущего кадра. В C это `longjmp(host.abortframe, 1)`
/// в точку `setjmp` в начале `Host_Frame` — кадр завершается досрочно,
/// `framecount` НЕ инкрементируется.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameAbort;

/// Итог одного кадра (`Host_Frame` / `Host_RunFrame`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    /// Кадр выполнен полностью, `framecount` увеличен.
    Completed,
    /// `Host_FilterTime` отклонил кадр (fps-лимит): остальные шаги пропущены.
    FilteredOut,
    /// Кадр прерван (`longjmp`): оставшиеся шаги пропущены, `framecount` не тронут.
    Aborted,
}

/// Итог `Host_Error`-семейства.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostErrorOutcome {
    /// Вызван `sys_error`/`sys_break` (C: процесс завершается через Sys_Quit → exit).
    Fatal,
    /// Ошибка обработана, текущий кадр должен быть прерван (`Host_AbortCurrentFrame`).
    AbortRequested,
    /// `state == HOST_SHUTDOWN`: ранний return после показа сообщения (C-поведение).
    Suppressed,
    /// Только информационное сообщение (MapDesignError при выключенном fatal).
    MessageOnly,
}

/// Итог `Host_EndGame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndGameOutcome {
    /// Был активен сервер: finalmsg задан, `SV_Shutdown`, return.
    ServerShutdown,
    /// Обычный путь: disconnect/clear/mod_clear + аборт текущего кадра.
    Aborted,
    /// Dedicated: `Sys_Break` (C: Sys_Quit → exit, fallthrough недостижим).
    Fatal,
}

/// Итог инициализации.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitOutcome {
    /// Инициализация пройдена.
    Ready,
    /// Родитель демона: C делает `exit(0)` — цикл не запускаем.
    ParentExit,
    /// Фатальная ошибка (help → Sys_Error; смена cwd не удалась → Sys_Error).
    Fatal,
}

/// Результат `daemonize()`-хука. В C: fork>0 → родитель `exit(0)`, fork==0 → setsid/umask/redirect stdio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonOutcome {
    /// Продолжаем как дочерний процесс.
    Child,
    /// Родитель завершается (C: exit(0)).
    ParentExit,
}

/// Минимальный снимок `soundlist_t` (common.h) для `Host_RestartAmbientSounds`. // dedup
#[derive(Debug, Clone, PartialEq)]
pub struct StaticSound {
    /// soundlist_t.name[64].
    pub name: String,
    /// soundlist_t.entnum (C: short; -1 = не привязан).
    pub entnum: i32,
    /// soundlist_t.looping.
    pub looping: bool,
    /// soundlist_t.channel.
    pub channel: u8,
    /// soundlist_t.pitch.
    pub pitch: u8,
    /// soundlist_t.volume.
    pub volume: f32,
    /// soundlist_t.attenuation.
    pub attenuation: f32,
}

/// Минимальный снимок записи `decallist_t` (render_api.h) для `Host_RestartDecals`. // dedup
#[derive(Debug, Clone, PartialEq)]
pub struct DecalEntry {
    /// entry->name.
    pub name: String,
    /// entry->entityIndex.
    pub entity_index: i32,
    /// entry->flags (FDECAL_STUDIO = 0x40).
    pub flags: u32,
    /// entry->position.
    pub position: [f32; 3],
    /// entry->impactPlaneNormal (для студийных декалей — старт трейса, см. C-комментарий).
    pub impact_plane_normal: [f32; 3],
    /// entry->scale (BSP-декы).
    pub scale: f32,
}

/// Сервисы движка/платформы, которые дёргает ядро host.c.
///
/// Все методы имеют default no-op/zero-реализации, чтобы моки и интегратор
/// переопределяли только нужное. ВАЖНО: `sys_error`/`sys_break` в C никогда
/// не возвращаются (`Sys_Quit` → `Host_Shutdown` → `exit(...)`); ядро после
/// их вызова возвращает `Fatal` и работу прекращает — реальная реализация
/// обязана завершить процесс (или эквивалент). Вызовы кадра возвращают
/// `Err(FrameAbort)` вместо C-`longjmp`.
pub trait HostServices {
    /// RUNTIME: Sys_Quit-эквивалент на стороне glue. C-цикл останавливается
    /// флагом `host.shutdown_issued` (ставит Host_Shutdown внутри Sys_Quit);
    /// glue (RealHostServices) не имеет backref на HostState, поэтому
    /// quit-состояние живёт в самом сервисе. Дефолт `false` — семантика
    /// существующих моков/интеграторов без изменений.
    fn quit_requested(&self) -> bool { false }

    // ---- время / платформа ----
    /// `Sys_DoubleTime()` (секунды).
    fn double_time(&mut self) -> f64 { 0.0 }
    /// `Sys_Sleep(msec)`.
    fn sleep_ms(&mut self, _msec: u32) {}
    /// Платформенные события перед кадром (SDLash_RunEvents / Android_RunEvents).
    fn run_platform_events(&mut self) {}
    /// `Sys_SendKeyEvents()` (WndProc на Win32).
    fn send_key_events(&mut self) {}
    /// C: голый `rand()` ради «keep the random time dependent» (результат игнорируется).
    fn rand_tick(&mut self) {}
    /// `getenv(name)`.
    fn env_var(&self, name: &str) -> Option<String> { std::env::var(name).ok() }
    /// Определение rootdir без env (SDL_GetBasePath / getcwd / iOS docs / SAILFISH GAMEPATH).
    fn detect_rootdir(&self) -> String { String::new() }
    /// fork+setsid+umask+redirect stdio в /dev/null. Ошибка fork в C → Host_Error (см. NEEDS).
    fn daemonize(&mut self) -> DaemonOutcome { DaemonOutcome::Child }
    /// `Sys_SetupCrashHandler()` (пропускается при `-noch`).
    fn setup_crash_handler(&mut self) {}
    /// `SetCurrentDirectory(rootdir)`: true = успех (C Win32: != 0).
    fn set_current_directory(&mut self, _path: &str) -> bool { true }
    /// SDL-инициализация таймера/видео из InitCommon: false → warn + принудительный Dedicated.
    fn sdl_init(&mut self) -> bool { true }

    // ---- шаги кадра (порядок = Host_Frame) ----
    /// `Host_InputFrame()`.
    fn input_frame(&mut self) -> Result<(), FrameAbort> { Ok(()) }
    /// `Host_ClientBegin()` — в C исключён только compile-time XASH_DEDICATED;
    /// ядро вызывает при `instance != Dedicated` (рантайм-эквивалент, см. SUMMARY).
    fn client_begin(&mut self) -> Result<(), FrameAbort> { Ok(()) }
    /// `Host_ServerFrame()`.
    fn server_frame(&mut self) -> Result<(), FrameAbort> { Ok(()) }
    /// `Host_ClientFrame()` (внутри C делает и SCR update; отдельного вызова в Host_Frame нет).
    fn client_frame(&mut self) -> Result<(), FrameAbort> { Ok(()) }
    /// `HTTP_Run()`.
    fn http_run(&mut self) -> Result<(), FrameAbort> { Ok(()) }

    // ---- cvar-значения host.c (указатели convar_t в C) ----
    /// `host_maxfps->value` (cvar `fps_max`, default 72).
    fn host_max_fps(&self) -> f32 { 0.0 }
    /// `host_framerate->value` (cvar `host_framerate`, default 0).
    fn host_framerate(&self) -> f32 { 0.0 }
    /// `host_sleeptime->integer` (cvar `sleeptime`, default 1).
    fn host_sleeptime_ms(&self) -> i32 { 0 }
    /// `host_serverstate->integer` (cvar `host_serverstate`) — тело `Host_ServerState()`.
    fn host_serverstate_cvar(&self) -> i32 { 0 }
    /// `host_mapdesign_fatal->integer` (cvar default 1).
    fn host_mapdesign_fatal(&self) -> i32 { 1 }

    // ---- запросы активности ----
    fn sv_active(&self) -> bool { false }
    fn cl_active(&self) -> bool { false }
    fn cl_is_in_game(&self) -> bool { false }
    fn cl_is_in_menu(&self) -> bool { false }
    /// `CL_GetMaxClients()`.
    fn cl_max_clients(&self) -> i32 { 0 }

    // ---- вывод / UI / фатальные ошибки ----
    fn msg(&mut self, _text: &str) {}
    fn msg_dev(&mut self, _level: i32, _text: &str) {}
    /// `MSGBOX2(text)` (только текст ошибки).
    fn msgbox(&mut self, _text: &str) {}
    /// `Rcon_Print(txt)` — первая половина `Host_Print`.
    fn rcon_print(&mut self, _text: &str) {}
    /// `Con_Print(txt)` — вторая половина `Host_Print`.
    fn con_print(&mut self, _text: &str) {}
    fn log_printf(&mut self, _text: &str) {}
    fn log_close(&mut self) {}
    /// SDL `SDL_ShowCursor(show)` (в C — только XASH_SDL ветка Host_Error).
    fn show_cursor(&mut self, _show: bool) {}
    /// `UI_SetActiveMenu(active)`.
    fn ui_set_active_menu(&mut self, _active: bool) {}
    /// `Key_SetKeyDest(key_console)`.
    fn key_set_console_dest(&mut self) {}
    /// `Sys_Error(...)`: C никогда не возвращается (Sys_Quit → exit). Реализация обязана не возвращаться.
    fn sys_error(&mut self, _text: &str) {}
    /// `Sys_Break(...)`: то же, что Sys_Error по эффекту (system.c).
    fn sys_break(&mut self, _text: &str) {}
    /// `Host_Crash_f`: C `*(int *)0 = 0xffffffff`. По умолчанию — panic.
    fn crash_now(&mut self) {
        panic!("Host_Crash_f: deliberate crash requested (C: *(int*)0 = 0xffffffff)");
    }

    // ---- консоль / cmdbuffer / cvar-регистрация ----
    /// `Sys_Input()`: одна строка консольного ввода или None (конец).
    fn sys_input(&mut self) -> Option<String> { None }
    /// `Cbuf_AddText(text)`.
    fn cbuf_add_text(&mut self, _text: &str) {}
    /// `Cbuf_InsertText(text)` (вставка в голову буфера; порядок вызовов важен, см. exec).
    fn cbuf_insert_text(&mut self, _text: &str) {}
    fn cbuf_execute(&mut self) {}
    /// `Cbuf_Clear()`.
    fn cbuf_clear(&mut self) {}
    /// `Cmd_ExecuteString(text, src_command)`.
    fn cmd_execute_string(&mut self, _text: &str) {}
    /// `Cmd_AddCommand(name, fn, help)`.
    fn add_command(&mut self, _name: &str, _help: &str) {}
    /// `Cmd_RemoveCommand(name)`.
    fn remove_command(&mut self, _name: &str) {}
    /// `Cvar_Get(name, default, flags, description)`.
    fn cvar_get(&mut self, _name: &str, _default: &str, _flags: i32, _description: &str) {}
    /// `Cvar_FullSet(name, value, flags)`.
    fn cvar_full_set(&mut self, _name: &str, _value: &str, _flags: i32) {}
    /// `Cvar_SetFloat(name, value)`.
    fn cvar_set_float(&mut self, _name: &str, _value: f32) {}
    /// `Cvar_SetCheatState(restore)`.
    fn cvar_set_cheat_state(&mut self, _restore: bool) {}
    /// `Cvar_VariableString(name)`.
    fn cvar_string(&self, _name: &str) -> String { String::new() }
    /// `Cvar_VariableValue(name)`.
    fn cvar_value(&self, _name: &str) -> f32 { 0.0 }

    // ---- файловая система ----
    /// `FS_LoadFile(path)` → содержимое или None.
    fn fs_load_file(&self, _path: &str) -> Option<String> { None }
    /// `FS_DefaultExtension(path, ext)`: добавить ext, если у basename нет расширения. // dedup: filesystem.c
    fn fs_default_extension(&self, path: &str, ext: &str) -> String {
        let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
        if base.contains('.') {
            path.to_string()
        } else {
            format!("{path}{ext}")
        }
    }
    /// `FS_Search(pattern)` → список файлов (C: search_t.filenames).
    fn fs_search(&self, _pattern: &str) -> Vec<String> { Vec::new() }
    /// `FS_FileBase(in)`: имя файла без пути и расширения. // dedup: filesystem.c (сверить семантику!)
    fn fs_file_base(&self, path: &str) -> String {
        let base = path.rsplit(['/', '\\']).next().unwrap_or(path);
        match base.rfind('.') {
            Some(i) if i > 0 => base[..i].to_string(),
            _ => base.to_string(),
        }
    }
    /// `FS_FileExists(name, _)`.
    fn fs_file_exists(&self, _path: &str) -> bool { false }
    /// `FS_LoadGameInfo` результат: `GI->gamefolder` загруженной игры.
    fn loaded_gamefolder(&self) -> String { String::new() }
    /// Поиск игры по папке (case-insensitive, как `Q_stricmp` в Host_ChangeGame_f):
    /// Some(title) если папка есть в SI.games, иначе None.
    fn game_title(&self, _folder: &str) -> Option<String> { None }

    // ---- жизненный цикл сервера/клиента/модулей ----
    fn sv_shutdown(&mut self, _restart: bool) {}
    fn sv_shutdown_filter(&mut self) {}
    fn sv_unload_progs(&mut self) {}
    fn sv_force_error(&mut self) {}
    /// `SV_NewGame(mapName, loadGame)`.
    fn sv_new_game(&mut self, _map_name: &str, _load_game: bool) -> bool { false }
    /// `SV_StartSound(ent, CHAN_STATIC, name, volume, attenuation, 0, pitch)`.
    fn sv_start_sound(&mut self, _entity: i32, _channel: u8, _name: &str, _volume: f32, _attenuation: f32, _flags: i32, _pitch: u8) {}
    /// `SV_StartMusic(cur, loop, position)`.
    fn sv_start_music(&mut self, _curtrack: &str, _looptrack: &str, _position: i64) {}
    fn cl_disconnect(&mut self) {}
    fn cl_drop(&mut self) {}
    fn cl_clear_edicts(&mut self) {}
    fn cl_shutdown(&mut self) {}
    /// `CL_WriteMessageHistory()`.
    fn cl_write_message_history(&mut self) {}
    /// `Mod_ClearAll(force)`.
    fn mod_clear_all(&mut self, _force: bool) {}
    fn mod_shutdown(&mut self) {}
    fn net_shutdown(&mut self) {}
    fn http_shutdown(&mut self) {}
    fn con_clear(&mut self) {}
    /// `Wcon_Clear()` (в C — только XASH_W32CON; по умолчанию no-op платформы).
    fn wcon_clear(&mut self) {}
    /// `Con_ClearAutoComplete()`.
    fn con_clear_auto_complete(&mut self) {}
    fn cmd_shutdown(&mut self) {}
    fn image_shutdown(&mut self) {}
    fn sound_shutdown(&mut self) {}
    fn netchan_shutdown(&mut self) {}
    fn fs_shutdown(&mut self) {}
    /// `Mem_FreePool(&host.mempool)`.
    fn mem_free_pool(&mut self) {}
    fn sys_destroy_console(&mut self) {}
    /// `Sys_CloseLog()`.
    fn sys_close_log(&mut self) {}
    /// `Sys_RestoreCrashHandler()`.
    fn sys_restore_crash_handler(&mut self) {}
    /// `Host_WriteConfig()`.
    fn host_write_config(&mut self) {}
    /// `Touch_WriteConfig()` (в C — внутри `#ifndef XASH_DEDICATED` ветки shutdown).
    fn touch_write_config(&mut self) {}
    /// `SDL_MinimizeWindow(hWnd)` (вызывается только при has_window).
    fn minimize_window(&mut self) {}
    /// `Mem_PrintList(bytes)`.
    fn mem_print_list(&mut self, _bytes: i64) {}
    fn mem_print_stats(&mut self) {}
    /// `pChangeGame(name)` из hl.exe: true если обработчик существует и вызван.
    fn change_game(&mut self, _name: &str) -> bool { false }

    // ---- restart ambient sounds / decals ----
    /// `S_GetCurrentStaticSounds(buf, 64)` → снимок списка.
    fn get_current_static_sounds(&mut self) -> Vec<StaticSound> { Vec::new() }
    /// `S_StopSound(entnum, channel, name)`.
    fn stop_sound(&mut self, _entnum: i32, _channel: u8, _name: &str) {}
    /// `S_StreamGetCurrentState(cur, loop, &pos)`: Some((cur, loop, pos)) если играет.
    fn stream_current_state(&mut self) -> Option<(String, String, i64)> { None }
    /// `pfnPEntityOfEntIndex(entnum)` → opaque handle сущности (здесь: сам индекс). // dedup
    fn entity_of_index(&mut self, entnum: i32) -> i32 { entnum }
    /// `R_CreateDecalList(list, false)`: построить список декалей рендерера. // dedup
    fn create_decal_list(&mut self) -> Vec<DecalEntry> { Vec::new() }
    /// `R_ClearAllDecals()`.
    fn clear_all_decals(&mut self) {}
    /// `pfnPEntityOfEntIndex(entry->entityIndex)->v.modelindex`.
    fn entity_model_index(&mut self, _entity_index: i32) -> i32 { 0 }
    /// `SV_RestoreCustomDecal(entry, ent, false)`: true = игра переопределила, пропускаем.
    fn sv_restore_custom_decal(&mut self, _entry: &DecalEntry) -> bool { false }
    /// `pfnDecalIndex(name)`.
    fn decal_index(&mut self, _name: &str) -> i32 { 0 }
    /// `SV_CreateStudioDecal(msg, pos, impactNormal, decalIdx, entIdx, modelIdx, flags, &studio_state)`.
    /// Упрощено: запись в reliable datagram — внутренность trait-реализации, msg не передаётся.
    fn sv_create_studio_decal(&mut self, _entry: &DecalEntry, _decal_index: i32, _model_index: i32) {}
    /// `SV_CreateDecal(msg, pos, decalIdx, entIdx, modelIdx, flags, scale)`.
    fn sv_create_decal(&mut self, _entry: &DecalEntry, _decal_index: i32, _model_index: i32) {}

    // ---- init-хуки (порядок вызовов = Host_InitCommon / Host_Main) ----
    /// `Sys_ParseCommandLine(argc, argv)` (аргументы заранее распарсены в *Args реального glue).
    fn parse_command_line(&mut self) {}
    /// `Sys_MergeCommandLine()` (только dedicated).
    fn merge_command_line(&mut self) {}
    fn init_log(&mut self) {}
    /// `Mem_AllocPool("Zone Engine")` → host.mempool.
    fn alloc_mempool(&mut self) {}
    fn base_cmd_init(&mut self) {}
    fn cmd_init(&mut self) {}
    fn cvar_init(&mut self) {}
    fn fs_init(&mut self) {}
    fn image_init(&mut self) {}
    fn sound_init(&mut self) {}
    /// `FS_LoadGameInfo(NULL)` (после — `loaded_gamefolder()`).
    fn fs_load_game_info(&mut self) {}
    fn hpak_init(&mut self) {}
    /// `IN_Init()`.
    fn input_init(&mut self) {}
    fn key_init(&mut self) {}
    fn mod_init(&mut self) {}
    fn net_init(&mut self) {}
    fn net_init_masters(&mut self) {}
    fn netchan_init(&mut self) {}
    /// `NET_Config(true, true)`.
    fn net_config(&mut self, _wants: bool, _listens: bool) {}
    fn sv_init(&mut self) {}
    /// `SV_InitGameProgs()`.
    fn sv_init_game_progs(&mut self) {}
    fn cl_init(&mut self) {}
    fn http_init(&mut self) {}
    fn id_init(&mut self) {}
    /// `CSCR_LoadDefaultCVars(file)`.
    fn cscr_load_default_cvars(&mut self, _file: &str) {}
    /// `Touch_InitConfig()`.
    fn touch_init_config(&mut self) {}
    /// `SCR_CheckStartupVids()`.
    fn scr_check_startup_vids(&mut self) {}
    /// SDL `SDL_StopTextInput()`.
    fn sdl_stop_text_input(&mut self) {}
}

/// Аргументы `Host_InitCommon` (результат парсинга командной строки платформой).
#[derive(Debug, Clone, Default)]
pub struct InitCommonArgs {
    /// Progname как есть ('#' НЕ срезан; срез делается в ядре для ModuleName).
    pub progname: String,
    /// `-daemonize` присутствует.
    pub daemonize: bool,
    /// `-noch` присутствует (пропустить crash handler).
    pub noch: bool,
    /// `-nodll` присутствует (enabledll = false).
    pub nodll: bool,
    /// `-console` присутствует.
    pub console_flag: bool,
    /// `-dev` присутствует.
    pub dev_present: bool,
    /// Параметр после `-dev` (`Sys_GetParmFromCmdLine`), если есть.
    pub dev_param: Option<String>,
    /// `-dedicated` присутствует.
    pub dedicated_flag: bool,
    /// `-disablehelp` присутствует.
    pub disable_help: bool,
    /// Одна из `-help`/`-h`/`--help` присутствует.
    pub help_flag: bool,
    /// Параметр `-rodir`, если задан.
    pub rodir_arg: Option<String>,
}

/// Аргументы `Host_Main`.
#[derive(Debug, Clone, Default)]
pub struct HostMainArgs {
    /// Аргументы InitCommon.
    pub init: InitCommonArgs,
    /// `bChangeGame` из Host_Main (host.change_game до init).
    pub b_change_game: bool,
    /// `func` (pfnChangeGame) != NULL.
    pub has_change_game_handler: bool,
    /// `+map` на командной строке (dedicated: не добавлять startdefaultmap).
    pub has_plus_map: bool,
    /// `Q_buildnum_compat()` для cvar `build`/`ver`.
    pub build_compat: i32,
    /// PROTOCOL_VERSION для cvar `ver`. // dedup
    pub protocol_version: i32,
    /// BASED_VERSION (0.98) для cvar `ver`. // dedup
    pub based_version: f32,
    /// `Q_buildnum()` для cvar `host_build`.
    pub host_build: i32,
    /// Готовая строка `host_ver` (buildnum + версия + os/arch/commit в C через va()).
    pub host_ver: String,
}

/// Текст `Sys_PrintUsage` (host.c): платформенно-зависимые строки
/// (Android/Win32/mobile/GL) опущены — печатается через `sys_error`, как в C.
pub const USAGE: &str = "Usage:\n\
\t    <xash_binary> [options] [+command1] [+command2 arg]\n\
Available options:\n\
   -dev <level>     set developer level\n\
   -log             write log to \"engine.log\"\n\
   -toconsole       start witn console open\n\
   -nowriteconfig   disable config save\n\
   -casesensitive   disable case-insensitive FS emulation\n\
   -daemonize       run engine in background(only for dedicated)\n\
   -width <n>       specifies width of engine window\n\
   -height <n>      specifies height of engine window\n\
   -fullscreen      runs engine in fullscreen mode\n\
   -windowed        runs engine in windowed mode\n\
   -nojoy           disable joystick support\n\
   -nosound         disable sound\n\
   -noenginemouse   disable mouse completely\n\
   -dedicated       run in dedicated server mode\n\
   -noip            disable TCP/IP\n\
   -noch            disable crashhandler\n\
   -disablehelp     disable this message\n\
   -dll <path>      override server DLL path\n\
   -clientlib <path>override client DLL path\n\
   -rodir <path>    set read-only base directory, experimental\n\
   -gldebug         enable OpenGL debug log through GL_EXT_debug_output, depends on platform\n";

/// Состояние хоста: поля `host_parm_t` (common.h), на которые опирается host.c,
/// плюс бывшие function-local статики C (filter/run oldtime, num_decals,
/// hosterror2, recursive) и SI.ModuleName.
#[derive(Debug)]
pub struct HostState {
    /// host.state.
    pub state: HostRunState,
    /// host.type.
    pub instance: HostInstance,
    /// SI.ModuleName (progname без ведущего '#').
    pub module_name: String,
    /// pChangeGame != NULL (глобал в C).
    pub has_change_game_handler: bool,
    /// host.realtime — накопленное время хоста.
    pub realtime: f64,
    /// host.frametime — (возможно, подменённое host_framerate) время кадра.
    pub frametime: f64,
    /// host.realframetime — всегда clamped вариант сырого дельта-времени.
    pub realframetime: f64,
    /// static oldtime в Host_FilterTime. На reject НЕ обновляется (накопление долга).
    pub filter_oldtime: f64,
    /// static oldtime в Host_RunFrame (C проверяет `!oldtime`, т.е. == 0.0).
    pub run_oldtime: f64,
    /// host.framecount.
    pub framecount: u32,
    /// host.errorframe — защита от мульти-ошибок в одном кадре.
    pub errorframe: u32,
    /// host.developer.
    pub developer: i32,
    /// host.old_developer.
    pub old_developer: i32,
    /// host.finalmsg (C char[MAX_STRING=256]; здесь String, обрезание — на glue).
    pub finalmsg: String,
    /// host.mouse_visible.
    pub mouse_visible: bool,
    /// host.shutdown_issued.
    pub shutdown_issued: bool,
    /// host.crashed.
    pub crashed: bool,
    /// host.change_game.
    pub change_game: bool,
    /// host.skip_configs.
    pub skip_configs: bool,
    /// host.stuffcmdsrun (ставит исполнитель stuffcmds на glue-стороне).
    pub stuffcmdsrun: bool,
    /// host.con_showalways.
    pub con_showalways: bool,
    /// host.textmode.
    pub textmode: bool,
    /// host.enabledll.
    pub enabledll: bool,
    /// host.daemonized.
    pub daemonized: bool,
    /// host.key_overstrike.
    pub key_overstrike: bool,
    /// host.decal_loading.
    pub decal_loading: bool,
    /// host.overview_loading.
    pub overview_loading: bool,
    /// host.force_draw_version.
    pub force_draw_version: bool,
    /// host.write_to_clipboard.
    pub write_to_clipboard: bool,
    /// host.force_draw_version_time.
    pub force_draw_version_time: f64,
    /// host.features (битмаска ENGINE_*).
    pub features: u32,
    /// host.rodir (readonly root, "" = отключён).
    pub rodir: String,
    /// host.rootdir.
    pub rootdir: String,
    /// host.gamefolder (default gamefolder = GI->gamefolder после LoadGameInfo).
    pub gamefolder: String,
    /// host.hWnd != NULL (SDL): гейтит Minimize.
    pub has_window: bool,
    /// host.draw_decals[]: MAX_DECALS слотов CS_SIZE; слот 0 Host_RegisterDecal не использует.
    pub draw_decals: Vec<String>,
    /// static num_decals в host.c (счётчик зарегистрированных декалей).
    pub num_decals: i32,
    /// host.numdecals (транзиентно внутри Host_RestartDecals).
    pub numdecals: i32,
    /// static hosterror2 в Host_Error (предыдущее сообщение об ошибке).
    pub hosterror2: String,
    /// static recursive в Host_Error.
    pub error_recursive: bool,
}

impl Default for HostState {
    fn default() -> Self {
        Self::new()
    }
}

impl HostState {
    /// Нулевое состояние, как C `host_parm_t host;` (zero-init) поверх дефолтов ниже:
    /// state=Init(0), instance=Unknown(0), всё false/0/"", draw_decals — 512 пустых слотов.
    pub fn new() -> Self {
        HostState {
            state: HostRunState::Init,
            instance: HostInstance::Unknown,
            module_name: String::new(),
            has_change_game_handler: false,
            realtime: 0.0,
            frametime: 0.0,
            realframetime: 0.0,
            filter_oldtime: 0.0,
            run_oldtime: 0.0,
            framecount: 0,
            errorframe: 0,
            developer: 0,
            old_developer: 0,
            finalmsg: String::new(),
            mouse_visible: false,
            shutdown_issued: false,
            crashed: false,
            change_game: false,
            skip_configs: false,
            stuffcmdsrun: false,
            con_showalways: false,
            textmode: false,
            enabledll: false,
            daemonized: false,
            key_overstrike: false,
            decal_loading: false,
            overview_loading: false,
            force_draw_version: false,
            write_to_clipboard: false,
            force_draw_version_time: 0.0,
            features: 0,
            rodir: String::new(),
            rootdir: String::new(),
            gamefolder: String::new(),
            has_window: false,
            draw_decals: vec![String::new(); MAX_DECALS],
            num_decals: 0,
            numdecals: 0,
            hosterror2: String::new(),
            error_recursive: false,
        }
    }

    /// `Host_IsDedicated()`: instance == HOST_DEDICATED.
    pub fn is_dedicated(&self) -> bool {
        self.instance == HostInstance::Dedicated
    }

    /// `Sys_PrintUsage()`: печать через Sys_Error (в C не возвращается).
    pub fn print_usage<S: HostServices>(&mut self, svc: &mut S) {
        svc.sys_error(USAGE);
    }

    /// `Host_ServerState()`: текущее значение cvar host_serverstate.
    pub fn server_state<S: HostServices>(&self, svc: &S) -> i32 {
        svc.host_serverstate_cvar()
    }

    /// `Host_SetServerState(state)`: Cvar_FullSet("host_serverstate", "%i", CVAR_INIT).
    pub fn set_server_state<S: HostServices>(&mut self, svc: &mut S, state: i32) {
        svc.cvar_full_set("host_serverstate", &state.to_string(), CVAR_INIT);
    }

    /// `Host_PrintEngineFeatures()`: по одному MsgDev(D_AICONSOLE) на выставленный бит.
    pub fn print_engine_features<S: HostServices>(&mut self, svc: &mut S) {
        let feats = [
            (ENGINE_WRITE_LARGE_COORD, "^3EXT:^7 Big world support enabled\n"),
            (ENGINE_BUILD_SURFMESHES, "^3EXT:^7 Surfmeshes enabled\n"),
            (ENGINE_LOAD_DELUXEDATA, "^3EXT:^7 Deluxemap support enabled\n"),
            (ENGINE_TRANSFORM_TRACE_AABB, "^3EXT:^7 Transform trace AABB enabled\n"),
            (ENGINE_LARGE_LIGHTMAPS, "^3EXT:^7 Large lightmaps enabled\n"),
            (ENGINE_COMPENSATE_QUAKE_BUG, "^3EXT:^7 Quake bug compensation enabled\n"),
        ];
        for (bit, text) in feats {
            if self.features & bit != 0 {
                svc.msg_dev(D_AICONSOLE, text);
            }
        }
    }

    /// `Host_ShutdownServer()`.
    pub fn shutdown_server<S: HostServices>(&mut self, svc: &mut S) {
        if !svc.sv_active() {
            return;
        }
        self.finalmsg = "Server was killed".to_string();
        svc.log_printf("Server shutdown\n");
        svc.log_close();
        svc.sv_shutdown(false);
    }

    /// `Host_NewGame(mapName, loadGame)`: прямая делегация в SV_NewGame.
    pub fn new_game<S: HostServices>(&mut self, svc: &mut S, map_name: &str, load_game: bool) -> bool {
        svc.sv_new_game(map_name, load_game)
    }

    /// `Host_AbortCurrentFrame()`: при framecount==0 — Sys_Break("Could not abort
    /// current frame") (C никогда не longjmp'ает в этом случае), иначе longjmp.
    /// В обоих случаях наружу — Err(FrameAbort) (C после Sys_Break не возвращается).
    pub fn abort_current_frame<S: HostServices>(&mut self, svc: &mut S) -> Result<(), FrameAbort> {
        if self.framecount == 0 {
            svc.sys_break("Could not abort current frame");
        }
        Err(FrameAbort)
    }

    /// `Host_EndGame(message)`.
    pub fn end_game<S: HostServices>(&mut self, svc: &mut S, message: &str) -> EndGameOutcome {
        svc.msg_dev(D_INFO, &format!("Host_EndGame: {message}\n"));
        if svc.sv_active() {
            self.finalmsg = format!("Host_EndGame: {message}");
            svc.sv_shutdown(false);
            return EndGameOutcome::ServerShutdown;
        }
        if self.is_dedicated() {
            // C: Sys_Break → Sys_Quit → exit: строки ниже недостижимы на dedicated.
            svc.sys_break(&format!("Host_EndGame: {message}\n"));
            return EndGameOutcome::Fatal;
        }
        svc.sv_shutdown(false);
        svc.cl_disconnect();
        svc.cl_clear_edicts();
        svc.mod_clear_all(true);
        match self.abort_current_frame(svc) {
            Err(_) => EndGameOutcome::Aborted,
            Ok(()) => unreachable!("abort_current_frame always returns Err"),
        }
    }

    /// `Host_NewInstance(name, finalmsg)`: без pChangeGame — no-op.
    pub fn new_instance<S: HostServices>(&mut self, svc: &mut S, name: &str, finalmsg: &str) {
        if !self.has_change_game_handler {
            return;
        }
        self.change_game = true;
        self.finalmsg = finalmsg.to_string();
        svc.change_game(name);
    }

    /// `Host_ChangeGame_f`: args[0] — имя команды (Cmd_Argv(0)), нужен argc == 2.
    pub fn change_game_f<S: HostServices>(&mut self, svc: &mut S, args: &[&str]) {
        if args.len() != 2 {
            svc.msg("Usage: game <directory>\n");
            return;
        }
        let arg = args[1];
        let title = match svc.game_title(arg) {
            Some(t) => t,
            None => {
                svc.msg(&format!("{arg} not exist\n"));
                return;
            }
        };
        if self.gamefolder.eq_ignore_ascii_case(arg) {
            svc.msg(&format!("{arg} already active\n"));
            return;
        }
        let arg1 = if self.instance == HostInstance::Normal {
            arg.to_string()
        } else {
            format!("#{arg}")
        };
        let arg2 = format!("change game to '{title}'");
        self.new_instance(svc, &arg1, &arg2);
    }

    /// `Host_Exec_f`: args[0] — команда, нужен argc == 2.
    pub fn exec_f<S: HostServices>(&mut self, svc: &mut S, args: &[&str]) {
        if args.len() != 2 {
            svc.msg("Usage: exec <filename>\n");
            return;
        }
        let arg1 = args[1];
        let lservercfg = svc.cvar_string("lservercfgfile");
        let is_lserver = lservercfg.eq_ignore_ascii_case(arg1);
        // HACKHACK: don't execute listenserver.cfg in singleplayer
        if is_lserver && svc.cvar_value("maxplayers") == 1.0 {
            return;
        }
        let cfgpath = svc.fs_default_extension(arg1, ".cfg");
        let contents = match svc.fs_load_file(&cfgpath) {
            Some(c) => c,
            None => {
                svc.msg_dev(D_NOTE, &format!("couldn't exec {arg1}\n"));
                return;
            }
        };
        if is_lserver
            && contents.contains("//=======================================================================")
            && contents.contains("//\t\t\tCopyright XashXT Group")
            && contents.contains("//\t\t\tserver.cfg - server temp")
        {
            svc.msg("^1Found old generated xash3d listenserver config, skipping!\n");
            svc.msg("^1Remove Xash3D header to use it\n");
            return;
        }
        svc.msg_dev(D_INFO, &format!("execing {arg1}\n"));
        // В C порядок обратный порядку исполнения: сначала "\n", потом текст файла.
        svc.cbuf_insert_text("\n");
        svc.cbuf_insert_text(&contents);
    }

    /// `Host_Clear_f`: Con_Clear (не на dedicated) + Wcon_Clear (платформенный no-op по умолчанию).
    pub fn clear_f<S: HostServices>(&mut self, svc: &mut S) {
        if !self.is_dedicated() {
            svc.con_clear();
        }
        svc.wcon_clear();
    }

    /// `Host_MemStats_f`: argc 1 → без лимита, argc 2 → atoi(arg1)*1024 байт, иначе usage.
    pub fn mem_stats_f<S: HostServices>(&mut self, svc: &mut S, args: &[&str]) {
        match args.len() {
            1 => {
                svc.mem_print_list(1 << 30);
                svc.mem_print_stats();
            }
            2 => {
                svc.mem_print_list(q_atoi_prefix(args[1]) as i64 * 1024);
                svc.mem_print_stats();
            }
            _ => svc.msg("Usage: memlist <all>\n"),
        }
    }

    /// `Host_Minimize_f`: только при hWnd != NULL.
    pub fn minimize_f<S: HostServices>(&mut self, svc: &mut S) {
        if self.has_window {
            svc.minimize_window();
        }
    }

    /// `Host_IsLocalGame()`: !dedicated && CL_Active && SV_Active && maxclients == 1.
    pub fn is_local_game<S: HostServices>(&self, svc: &S) -> bool {
        if self.is_dedicated() {
            return false;
        }
        svc.cl_active() && svc.sv_active() && svc.cl_max_clients() == 1
    }

    /// `Host_IsLocalClient()`: CL_Active && SV_Active.
    pub fn is_local_client<S: HostServices>(&self, svc: &S) -> bool {
        svc.cl_active() && svc.sv_active()
    }

    /// `Host_RegisterDecal(name)`: поиск case-insensitive со СЛОТА 1;
    /// слот 0 не используется. При переполнении — MsgDev(D_ERROR) и false.
    pub fn register_decal<S: HostServices>(&mut self, svc: &mut S, name: &str) -> bool {
        if name.is_empty() {
            return false;
        }
        let shortname = svc.fs_file_base(name);
        let mut i = 1usize;
        while i < MAX_DECALS && !self.draw_decals[i].is_empty() {
            if self.draw_decals[i].eq_ignore_ascii_case(&shortname) {
                return true;
            }
            i += 1;
        }
        if i == MAX_DECALS {
            svc.msg_dev(D_ERROR, "Host_RegisterDecal: MAX_DECALS limit exceeded\n");
            return false;
        }
        self.draw_decals[i] = shortname;
        self.num_decals += 1;
        true
    }

    /// `Host_InitDecals()`: сброс таблицы + регистрация всех файлов decals.wad/*.*.
    /// Останавливается на первой неудачной регистрации (как break в C).
    pub fn init_decals<S: HostServices>(&mut self, svc: &mut S) {
        for d in self.draw_decals.iter_mut() {
            d.clear();
        }
        self.num_decals = 0;
        for file in svc.fs_search("decals.wad/*.*") {
            if !self.register_decal(svc, &file) {
                break;
            }
        }
        svc.msg_dev(D_NOTE, &format!("InitDecals: {} decals\n", self.num_decals));
    }

    /// `Host_RestartAmbientSounds()`: перезапуск зацикленных статических звуков
    /// и саундтрека в демку. Требуется активный сервер.
    pub fn restart_ambient_sounds<S: HostServices>(&mut self, svc: &mut S) {
        if !svc.sv_active() {
            return;
        }
        let sounds = svc.get_current_static_sounds();
        for s in &sounds {
            if !s.looping || s.entnum == -1 {
                continue;
            }
            svc.msg_dev(D_NOTE, &format!("Restarting sound {}...\n", s.name));
            svc.stop_sound(s.entnum, s.channel, &s.name);
            let ent = svc.entity_of_index(s.entnum);
            svc.sv_start_sound(ent, CHAN_STATIC, &s.name, s.volume, s.attenuation, 0, s.pitch);
        }
        if let Some((curtrack, looptrack, position)) = svc.stream_current_state() {
            svc.sv_start_music(&curtrack, &looptrack, position);
        }
    }

    /// `Host_RestartDecals()`: снять все декали с карты и переписать их
    /// (поштучно: custom-декы игры пропускаются, студийные — отдельным сообщением).
    pub fn restart_decals<S: HostServices>(&mut self, svc: &mut S) {
        if !svc.sv_active() {
            return;
        }
        let entries = svc.create_decal_list();
        self.numdecals = entries.len() as i32;
        svc.clear_all_decals();
        for entry in &entries {
            let model_index = svc.entity_model_index(entry.entity_index);
            if svc.sv_restore_custom_decal(entry) {
                continue;
            }
            let decal_index = svc.decal_index(&entry.name);
            if entry.flags & FDECAL_STUDIO != 0 {
                svc.sv_create_studio_decal(entry, decal_index, model_index);
            } else {
                svc.sv_create_decal(entry, decal_index, model_index);
            }
        }
        self.numdecals = 0;
    }

    /// `Host_GetConsoleCommands()`: drain Sys_Input → Cbuf_AddText + Cbuf_Execute.
    pub fn get_console_commands<S: HostServices>(&mut self, svc: &mut S) {
        while let Some(cmd) = svc.sys_input() {
            svc.cbuf_add_text(&cmd);
            svc.cbuf_execute();
        }
    }

    /// `Host_FilterTime(time)`: РЕАЛЬНАЯ тайминг-логика host.c.
    /// Квирки C сохранены: на fps-reject `filter_oldtime` НЕ обновляется
    /// (realtime уже продвинут — долг копится); ветка host_framerate для
    /// локальной игры берёт значение КАК ЕСТЬ при <= 1 (без clamp!), и как 1/x при > 1.
    pub fn filter_time<S: HostServices>(&mut self, svc: &mut S, time: f32) -> bool {
        // C: host.realtime (double) += time (float) — float расширяется в double.
        self.realtime += time as f64;

        // C: float fps/minframetime; bound(...) присваивается обратно в float,
        // 1.0f/fps — float-деление, затем minframetime (float) сравнивается с double-разностью.
        let fps_raw = svc.host_max_fps();
        if fps_raw != 0.0 {
            let fps = bound(MIN_FPS, fps_raw as f64, MAX_FPS) as f32;
            let minframetime = (1.0f32 / fps) as f64;
            if (self.realtime - self.filter_oldtime) < minframetime {
                return false; // framerate too high; oldtime не трогаем
            }
        }

        self.frametime = self.realtime - self.filter_oldtime;
        self.realframetime = bound(MIN_FRAMETIME, self.frametime, MAX_FRAMETIME);
        self.filter_oldtime = self.realtime;

        // C: float fps = host_framerate->value; if (fps > 1) fps = 1.0f/fps; host.frametime = fps.
        let framerate = svc.host_framerate();
        if framerate > 0.0 && self.is_local_game(svc) {
            let f = if framerate > 1.0 {
                1.0f32 / framerate
            } else {
                framerate
            };
            self.frametime = f as f64;
        } else {
            self.frametime = bound(MIN_FRAMETIME, self.frametime, MAX_FRAMETIME);
        }
        true
    }

    /// `Host_Autosleep()`.
    pub fn autosleep<S: HostServices>(&mut self, svc: &mut S) {
        let sleeptime = svc.host_sleeptime_ms();
        if self.is_dedicated() {
            svc.sleep_ms(sleeptime as u32);
            return;
        }
        match self.state {
            HostRunState::NoFocus => {
                if self.server_state(svc) != 0 && svc.cl_is_in_game() {
                    svc.sleep_ms(sleeptime as u32); // listenserver
                } else {
                    svc.sleep_ms(20);
                }
            }
            HostRunState::Sleep => svc.sleep_ms(20),
            _ => svc.sleep_ms(sleeptime as u32),
        }
    }

    /// `Host_Frame(time)`: сетап аборта (setjmp) → Autosleep → FilterTime →
    /// rand → SendKeyEvents → InputFrame → ClientBegin → GetConsoleCommands →
    /// ServerFrame → ClientFrame (не dedicated) → HTTP_Run → framecount++.
    pub fn frame<S: HostServices>(&mut self, svc: &mut S, time: f32) -> FrameOutcome {
        self.autosleep(svc);
        if !self.filter_time(svc, time) {
            return FrameOutcome::FilteredOut;
        }
        svc.rand_tick(); // keep the random time dependent
        svc.send_key_events();
        if svc.input_frame().is_err() {
            return FrameOutcome::Aborted;
        }
        // C: compile-time #ifndef XASH_DEDICATED; здесь рантайм-эквивалент.
        if !self.is_dedicated() && svc.client_begin().is_err() {
            return FrameOutcome::Aborted;
        }
        self.get_console_commands(svc);
        if svc.server_frame().is_err() {
            return FrameOutcome::Aborted;
        }
        if !self.is_dedicated() && svc.client_frame().is_err() {
            return FrameOutcome::Aborted;
        }
        if svc.http_run().is_err() {
            return FrameOutcome::Aborted;
        }
        self.framecount = self.framecount.wrapping_add(1);
        FrameOutcome::Completed
    }

    /// `Host_RunFrame()`: первое дельта-время — почти ноль (oldtime выставляется
    /// прямо перед замером). C-проверка `!oldtime` сохранена дословно:
    /// пока часы возвращают ровно 0.0, oldtime каждый раз пересчитывается.
    pub fn run_frame<S: HostServices>(&mut self, svc: &mut S) -> FrameOutcome {
        if self.run_oldtime == 0.0 {
            self.run_oldtime = svc.double_time();
        }
        svc.run_platform_events();
        let newtime = svc.double_time();
        let dt = (newtime - self.run_oldtime) as f32;
        let outcome = self.frame(svc, dt);
        self.run_oldtime = newtime;
        outcome
    }

    /// `Host_FrameLoop()`: `while (!crashed && !shutdown_issued) Host_RunFrame();`
    /// Возвращает число выполненных кадров (в C — бесконечный цикл; остановка
    /// происходит только через флаги, которые выставляет Sys_Quit/Host_Shutdown glue).
    /// RUNTIME: дополнительно проверяется `svc.quit_requested()` — эквивалент
    /// Sys_Quit на стороне glue (quit-команда, SDL Quit, бюджет кадров в тестах);
    /// дефолт trait-метода `false`, существующие реализации не затрагиваются.
    pub fn frame_loop<S: HostServices>(&mut self, svc: &mut S) -> u32 {
        let mut frames: u32 = 0;
        while !self.crashed && !self.shutdown_issued && !svc.quit_requested() {
            self.run_frame(svc);
            frames += 1;
        }
        frames
    }

    /// `Host_Print(txt)`: Rcon_Print + Con_Print.
    pub fn print<S: HostServices>(&mut self, svc: &mut S, txt: &str) {
        svc.rcon_print(txt);
        svc.con_print(txt);
    }

    /// `Host_Error(error)`: РЕАЛЬНАЯ сиквенс-логика host.c.
    /// framecount<3 → Sys_Error(InitError); повтор в том же кадре →
    /// Sys_Error(MultiError, hosterror2); developer>0 → меню off + key_console +
    /// красное сообщение, иначе MSGBOX; state==Shutdown → return; recursive →
    /// сообщение + Sys_Error; иначе: finalmsg, Cbuf_Clear, SV_Shutdown(false),
    /// CL_Drop, Mod_ClearAll(false), аборт кадра.
    pub fn host_error<S: HostServices>(&mut self, svc: &mut S, error: &str) -> HostErrorOutcome {
        if self.mouse_visible && !svc.cl_is_in_menu() {
            svc.show_cursor(false);
            self.mouse_visible = false;
        }
        svc.cl_write_message_history();

        if self.framecount < 3 {
            svc.sys_error(&format!("Host_InitError: {error}"));
            return HostErrorOutcome::Fatal;
        } else if self.framecount == self.errorframe {
            svc.sys_error(&format!("Host_MultiError: {}", self.hosterror2));
            return HostErrorOutcome::Fatal;
        } else if self.developer > 0 {
            svc.ui_set_active_menu(false);
            svc.key_set_console_dest();
            svc.msg(&format!("^1Host_Error: ^7{error}"));
        } else {
            svc.msgbox(error);
        }

        if self.state == HostRunState::Shutdown {
            return HostErrorOutcome::Suppressed;
        }

        if self.error_recursive {
            svc.msg(&format!("Host_RecursiveError: {}", self.hosterror2));
            svc.sys_error(error);
            return HostErrorOutcome::Fatal;
        }

        self.error_recursive = true;
        self.hosterror2 = error.to_string();
        self.errorframe = self.framecount; // to avoid multiple calls per frame
        self.finalmsg = format!("Server crashed: {error}");

        svc.cbuf_clear();
        svc.sv_shutdown(false);
        svc.cl_drop();
        svc.mod_clear_all(false);

        self.error_recursive = false;
        match self.abort_current_frame(svc) {
            Err(_) => HostErrorOutcome::AbortRequested,
            Ok(()) => unreachable!("abort_current_frame always returns Err"),
        }
    }

    /// `Host_Error_f`: аргумент из консоли, дефолт "Invoked host error".
    pub fn host_error_f<S: HostServices>(&mut self, svc: &mut S, args: &[&str]) -> HostErrorOutcome {
        let arg = args.get(1).copied().unwrap_or("");
        let error = if arg.is_empty() { "Invoked host error" } else { arg };
        self.host_error(svc, &format!("{error}\n"))
    }

    /// `Sys_Error_f`: аргумент из консоли, дефолт "Invoked sys error".
    /// Возвращает Fatal всегда (Sys_Error не возвращается).
    pub fn sys_error_f<S: HostServices>(&mut self, svc: &mut S, args: &[&str]) -> HostErrorOutcome {
        let arg = args.get(1).copied().unwrap_or("");
        let error = if arg.is_empty() { "Invoked sys error" } else { arg };
        svc.sys_error(&format!("{error}\n"));
        HostErrorOutcome::Fatal
    }

    /// `Net_Error_f`: finalmsg = arg1, SV_ForceError().
    pub fn net_error_f<S: HostServices>(&mut self, svc: &mut S, args: &[&str]) {
        self.finalmsg = args.get(1).copied().unwrap_or("").to_string();
        svc.sv_force_error();
    }

    /// `Host_Crash_f`: преднамеренный краш для отладки (только developer>=3).
    pub fn crash_f<S: HostServices>(&mut self, svc: &mut S) {
        svc.crash_now();
    }

    /// `Host_MapDesignError(format)`: fatal-cvar решает Error vs Msg.
    pub fn map_design_error<S: HostServices>(&mut self, svc: &mut S, text: &str) -> HostErrorOutcome {
        if svc.host_mapdesign_fatal() != 0 {
            self.host_error(svc, &format!("Map Design Error: {text}\n"))
        } else {
            svc.msg(&format!("^1Map Design Error: ^3{text}"));
            HostErrorOutcome::MessageOnly
        }
    }

    /// `Host_Userconfigd_f`: очередь `exec <file>\n` для каждого *.cfg из userconfig.d/.
    pub fn userconfigd_f<S: HostServices>(&mut self, svc: &mut S) {
        for file in svc.fs_search("userconfig.d/*.cfg") {
            svc.cbuf_add_text(&format!("exec {file}\n"));
        }
    }

    /// `Host_InitCommon(argc, argv, progname, bChangeGame)`: хост-собственные
    /// решения и порядок init-хуков по C. Парсинг argv (Sys_CheckParm и т.п.)
    /// выполняет glue и передаёт результат в [`InitCommonArgs`].
    /// Платформенные куски (fork/setsid/umask/редирект, SDL init, смена cwd)
    /// — через trait-хуки, см. NEEDS в SUMMARY.md.
    pub fn init_common<S: HostServices>(&mut self, svc: &mut S, args: &InitCommonArgs) -> InitOutcome {
        svc.parse_command_line();

        if args.daemonize {
            self.daemonized = true;
            match svc.daemonize() {
                DaemonOutcome::ParentExit => return InitOutcome::ParentExit,
                DaemonOutcome::Child => {}
            }
        }

        self.enabledll = !args.nodll;
        self.shutdown_issued = false;
        self.crashed = false;

        self.rootdir = match svc.env_var("XASH3D_BASEDIR") {
            Some(d) => d,
            None => svc.detect_rootdir(),
        };
        self.rodir = choose_rodir(args.rodir_arg.as_deref(), svc.env_var("XASH3D_RODIR").as_deref());

        if !args.disable_help && args.help_flag {
            self.print_usage(svc);
            return InitOutcome::Fatal;
        }

        strip_one_trailing_slash(&mut self.rootdir);
        strip_one_trailing_slash(&mut self.rodir);

        if !args.noch {
            svc.setup_crash_handler();
        }

        self.state = HostRunState::Init; // initialization started
        self.developer = DEFAULT_DEV;
        self.old_developer = DEFAULT_DEV;
        self.textmode = false;

        svc.alloc_mempool();

        self.developer = compute_developer_level(args.console_flag, args.dev_present, args.dev_param.as_deref());

        self.instance = determine_instance(args.dedicated_flag, &args.progname);
        self.con_showalways = true;
        self.mouse_visible = false;

        if !svc.sdl_init() {
            svc.msg_dev(D_WARN, "SDL_Init failed\n");
            self.instance = HostInstance::Dedicated;
        }

        let rootdir = self.rootdir.clone();
        if rootdir.is_empty() || svc.set_current_directory(&rootdir) {
            svc.msg_dev(D_INFO, &format!("{rootdir} is working directory now\n"));
        } else {
            svc.sys_error(&format!("Changing working directory to {rootdir} failed.\n"));
            return InitOutcome::Fatal;
        }

        svc.init_log();

        self.module_name = args.progname.strip_prefix('#').unwrap_or(&args.progname).to_string();

        if self.is_dedicated() {
            svc.merge_command_line();
            if self.developer < 3 {
                self.developer = 3; // otherwise we see empty console
            }
        } else if self.developer < D_WARN {
            self.con_showalways = false;
        }
        self.old_developer = self.developer;

        svc.msg_dev(D_NOTE, "Console initialized\n");

        svc.base_cmd_init();
        svc.cmd_init();
        svc.cvar_init();

        svc.add_command("clear", "clear console history");
        let dev_level = self.developer.to_string();
        svc.cvar_get("developer", &dev_level, CVAR_INIT, "current developer level");
        svc.add_command("exec", "execute a script file");
        svc.add_command("memlist", "prints memory pool information");
        svc.add_command("userconfigd", "execute all scripts from userconfig.d");
        svc.cvar_get("cmd_scripting", "0", CVAR_ARCHIVE, "enable simple condition checking and variable operations");

        svc.fs_init();
        svc.image_init();
        svc.sound_init();

        svc.fs_load_game_info();
        self.gamefolder = svc.loaded_gamefolder();

        svc.hpak_init();
        svc.input_init();
        svc.key_init();

        InitOutcome::Ready
    }

    /// `Host_FreeCommon()`: Image/Sound/Netchan/FS shutdown + free mempool.
    pub fn free_common<S: HostServices>(&mut self, svc: &mut S) {
        svc.image_shutdown();
        svc.sound_shutdown();
        svc.netchan_shutdown();
        svc.fs_shutdown();
        svc.mem_free_pool();
    }

    /// `Host_Shutdown()`: идемпотентна (shutdown_issued). Квирки C сохранены:
    /// в состояниях Init/Crashed/ErrFatal конфиг не сохраняется, а ErrFatal
    /// НЕ перезаписывается в Shutdown; warn печатается только не-dedicated.
    pub fn shutdown<S: HostServices>(&mut self, svc: &mut S) {
        if self.shutdown_issued {
            return;
        }
        self.shutdown_issued = true;

        match self.state {
            HostRunState::Init | HostRunState::Crashed | HostRunState::ErrFatal => {
                if !self.is_dedicated() {
                    svc.msg_dev(
                        D_WARN,
                        &format!("Not shutting down normally ({}), skipping config save!\n", self.state as i32),
                    );
                }
                if self.state != HostRunState::ErrFatal {
                    self.state = HostRunState::Shutdown;
                }
            }
            _ => {
                if !self.is_dedicated() && !self.skip_configs {
                    svc.cvar_set_cheat_state(true);
                    svc.host_write_config();
                    svc.touch_write_config();
                    self.skip_configs = false;
                }
                self.state = HostRunState::Shutdown;
            }
        }

        if !self.change_game {
            self.finalmsg = "Server shutdown".to_string();
        }

        svc.log_printf("Server shutdown\n");
        svc.log_close();
        svc.sv_shutdown(false);
        svc.sv_shutdown_filter();
        svc.sv_unload_progs();
        svc.cl_shutdown();
        svc.mod_shutdown();
        svc.net_shutdown();
        svc.http_shutdown();
        svc.con_clear_auto_complete();
        svc.cmd_shutdown();
        self.free_common(svc);
        svc.sys_destroy_console();
        svc.sys_close_log();
        svc.sys_restore_crash_handler();
    }

    /// `Host_Main(...)`: init_common → регистрация cvar/команд → подсистемы →
    /// post-init ветки normal/dedicated → state Init→Frame → FrameLoop → 0.
    /// В C возврат недостижим (exit изнутри); здесь 0 — нормальная остановка цикла,
    /// 1 — фатальная ошибка init, 0 также при ParentExit демона (C exit(0)).
    pub fn host_main<S: HostServices>(&mut self, svc: &mut S, args: &HostMainArgs) -> i32 {
        self.has_change_game_handler = args.has_change_game_handler;
        self.change_game = args.b_change_game;

        match self.init_common(svc, &args.init) {
            InitOutcome::ParentExit => return 0,
            InitOutcome::Fatal => return 1,
            InitOutcome::Ready => {}
        }

        if self.developer >= 3 {
            svc.add_command("sys_error", "just throw a fatal error to test shutdown procedures");
            svc.add_command("host_error", "just throw a host error to test shutdown procedures");
            svc.add_command("crash", "a way to force a bus error for development reasons");
            svc.add_command("net_error", "send network bad message from random place");
        }

        svc.cvar_get("sv_cheats", "0", CVAR_LATCH, "allow usage of cheat commands and variables");
        svc.cvar_get("fps_max", "72", CVAR_ARCHIVE, "host fps upper limit");
        svc.cvar_get("sleeptime", "1", CVAR_ARCHIVE, "higher value means lower accuracy");
        svc.cvar_get("host_framerate", "0", 0, "locks frame timing to this value in seconds");
        svc.cvar_get("host_serverstate", "0", CVAR_INIT, "displays current server state");
        svc.cvar_get("host_gameloaded", "0", CVAR_INIT, "indicates a loaded game library");
        svc.cvar_get("host_clientloaded", "0", CVAR_INIT, "indicates a loaded client library");
        svc.cvar_get("host_limitlocal", "0", 0, "apply cl_cmdrate and rate to loopback connection");
        svc.cvar_get("con_mapfilter", "1", CVAR_ARCHIVE, "when enabled, show only maps in game folder (no maps from base folder when running mod)");
        svc.cvar_get("download_types", "msec", CVAR_ARCHIVE, "list of types to download: Model, Sounds, Events, Custom");
        let build = args.build_compat.to_string();
        svc.cvar_get("build", &build, CVAR_INIT, "returns an original xash3d build number. left for compatibility");
        let ver = format!("{}/{}.{}", args.protocol_version, args.based_version, args.build_compat);
        svc.cvar_get("ver", &ver, CVAR_INIT, "shows an engine version. left for compatibility");
        let host_build = args.host_build.to_string();
        svc.cvar_get("host_build", &host_build, CVAR_INIT, "returns current build number");
        svc.cvar_get("host_ver", &args.host_ver, CVAR_INIT, "detailed info about this build");
        svc.cvar_get("host_mapdesign_fatal", "1", CVAR_ARCHIVE, "make map design errors fatal");
        svc.cvar_get("xashds_hacks", "0", 0, "hacks for xashds in singleplayer");
        svc.cvar_get("violence_hgibs", "1", CVAR_ARCHIVE, "show human gib entities");
        svc.cvar_get("violence_agibs", "1", CVAR_ARCHIVE, "show alien gib entities");
        svc.cvar_get("violence_hblood", "1", CVAR_ARCHIVE, "draw human blood");
        svc.cvar_get("violence_ablood", "1", CVAR_ARCHIVE, "draw alien blood");

        if !self.is_dedicated() {
            if self.developer > 1 {
                svc.cvar_set_float("sv_cheats", 1.0);
            }
            svc.cbuf_add_text("exec video.cfg\n");
        }

        svc.mod_init();
        svc.net_init();
        svc.net_init_masters();
        svc.netchan_init();

        if self.has_change_game_handler {
            svc.add_command("game", "change active game/mod");
            svc.cvar_get("host_allow_changegame", "1", CVAR_READ_ONLY, "whether changing game/mod is allowed");
        } else {
            svc.cvar_get("host_allow_changegame", "0", CVAR_READ_ONLY, "allows to change games");
        }

        svc.sv_init();
        svc.cl_init();
        svc.http_init();
        svc.id_init();

        match self.instance {
            HostInstance::Normal => {
                svc.cbuf_add_text(&format!("exec {}.rc\n", self.gamefolder));
                svc.cscr_load_default_cvars("settings.scr");
                svc.cscr_load_default_cvars("user.scr");
                // intentional fallthrough в Dedicated-ветку ниже
                self.host_main_dedicated_tail(svc, args);
            }
            HostInstance::Dedicated => {
                self.host_main_dedicated_tail(svc, args);
            }
            HostInstance::Unknown => {}
        }

        if self.is_dedicated() {
            svc.add_command("quit", "quit the game");
            svc.add_command("exit", "quit the game");
            svc.sv_init_game_progs();
            svc.cbuf_add_text("exec config.cfg\n");
            if !args.has_plus_map {
                svc.cbuf_add_text("startdefaultmap");
            }
            svc.cvar_full_set("xashds_hacks", "0", CVAR_READ_ONLY);
            svc.cbuf_execute(); // apply port cvar
            svc.net_config(true, true);
        } else {
            svc.add_command("minimize", "minimize main window to taskbar");
            svc.cbuf_add_text("exec config.cfg\n");
            if svc.fs_file_exists("game.cfg") {
                svc.cbuf_add_text("exec game.cfg\n");
            }
            svc.cbuf_add_text("exec gamesettings.cfg\n");
            svc.add_command("host_writeconfig", "force save configs. use with care");
        }

        self.errorframe = 0;
        self.change_game = false;
        svc.remove_command("setr");
        svc.remove_command("setgl");

        if !self.is_dedicated() {
            svc.cmd_execute_string("exec config.cfg\n");
        }
        svc.cbuf_execute();
        self.userconfigd_f(svc);
        if !self.stuffcmdsrun {
            svc.cbuf_add_text("stuffcmds\n");
        }

        svc.touch_init_config();
        svc.scr_check_startup_vids();
        svc.sdl_stop_text_input();

        if self.state == HostRunState::Init {
            self.state = HostRunState::Frame;
        }

        self.frame_loop(svc);
        0
    }

    /// Общий хвост switch в Host_Main (C: fallthrough Normal → Dedicated):
    /// `if (!FS_FileExists("<ModuleName>.rc\n")) Cbuf_AddText("stuffcmds\n")`.
    /// C-баг сохранён дословно: в проверяемом имени файла есть литеральный '\n'.
    fn host_main_dedicated_tail<S: HostServices>(&mut self, svc: &mut S, _args: &HostMainArgs) {
        let rc = format!("{}.rc\n", self.module_name);
        if !svc.fs_file_exists(&rc) {
            svc.cbuf_add_text("stuffcmds\n");
        }
    }
}

// ===========================================================================
// RUNTIME INTEGRATION: RealHostServices — реальная реализация HostServices
// поверх соседних батч-крейтов (см. SUMMARY.md, секция RUNTIME).
//
// Делегирование (реальные типы сиблингов, состояние принадлежит сервису):
// - cvar:    w2_b043::CvarSystem (get/full_set/set_float/set_cheat_state/
//            variable_*), мост w2_b043::ConsoleHost -> CmdSystem-имена/очередь.
// - cmd:     w2_b039::CmdSystem (cbuf_*, execute_string, add/remove_command,
//            cmd_init/cmd_shutdown), мост w2_b039::CvarHost -> тот же
//            CvarSystem (Rc<RefCell<..>>), cvar-builtins (set/toggle/...)
//            привязаны замыканиями к реальным CvarSystem::*_f.
// - fs:      w2_b045::Filesystem (load_file/search/file_exists, хелперы
//            file_base/default_extension). FS_LoadGameInfo в W2-B045 —
//            todo!()-стаб, поэтому gamefolder детектится здесь (valve/ или
//            первый подкаталог с liblist.gam), search-пути ставит fs_init.
// - random:  w0_b017::Rng (ran1) — rand_tick.
// - sdl:     w3_b076::RealSdlEvents (SDL2 FFI poll) + SdlashEvents::run_events
//            с RealSdlSink (EngineSink) — только когда включён флаг SDL;
//            по умолчанию headless: sdl_init=true, pump-методы только считают.
// RUNTIME WIRING (W2-B070/W2-B019/W2-B040): ленивые RealSvInitHost+ServerInit,
// RealClientHost и RealCommonEngine как поля RealHostServices; sv_init/
// cl_init/client_begin/client_frame/lifecycle/activity делегируются им,
// cvar/fs между хостом и сиблингами синкаются в обе стороны при построении
// и зеркалятся при последующих сеттерах (остаточный рассинхрон — SUMMARY).
// Остальное — нейтральные (C no-op-семантика) тела с записью в neutral_log /
// счётчики. Sys_Error/Sys_Break записываются и ставят quit-флаг
// (frame_loop по нему выходит); crash_now — преднамеренная panic как C `*(int*)0`.
// ===========================================================================

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};
use w3_b076::SdlEvents as _;
// RUNTIME WIRING: трейты сиблингов нужны для вызовов на Real*-хостах.
use w2_b019::ClientHost as _;
use w2_b040::CommonEngine as _;

/// `w2_b043::ConsoleHost` адаптер: cmd_exists — по зеркальному списку имён
/// команд (Rc), msg/add_command — в очереди (Rc). Очереди нужны, чтобы не
/// заимствовать CmdSystem повторно, пока он уже занят вызовом execute_string.
struct CvarConsoleHost {
    cmd_names: Rc<RefCell<Vec<String>>>,
    pending_msgs: Rc<RefCell<Vec<String>>>,
    pending_cmds: Rc<RefCell<Vec<(String, String)>>>,
}

impl w2_b043::ConsoleHost for CvarConsoleHost {
    fn cmd_exists(&self, name: &str) -> bool {
        self.cmd_names.borrow().iter().any(|n| n == name)
    }
    fn msg(&mut self, text: &str) {
        self.pending_msgs.borrow_mut().push(text.to_string());
    }
    fn add_command(&mut self, name: &str, desc: &str) {
        self.pending_cmds.borrow_mut().push((name.to_string(), desc.to_string()));
    }
}

/// `w2_b039::CvarHost` мост поверх того же `CvarSystem`, что у RealHostServices.
struct CmdCvarBridge {
    cvars: Rc<RefCell<w2_b043::CvarSystem>>,
    cmd_names: Rc<RefCell<Vec<String>>>,
    pending_msgs: Rc<RefCell<Vec<String>>>,
    pending_cmds: Rc<RefCell<Vec<(String, String)>>>,
}

impl CmdCvarBridge {
    fn make_host(&self) -> CvarConsoleHost {
        CvarConsoleHost {
            cmd_names: Rc::clone(&self.cmd_names),
            pending_msgs: Rc::clone(&self.pending_msgs),
            pending_cmds: Rc::clone(&self.pending_cmds),
        }
    }
    fn info(c: &w2_b043::Cvar) -> w2_b039::CvarInfo {
        w2_b039::CvarInfo {
            name: c.name.clone(),
            string: c.string.clone(),
            flags: c.flags,
            reset_string: Some(c.reset_string.clone()),
            description: c.description.clone(),
        }
    }
}

impl w2_b039::CvarHost for CmdCvarBridge {
    fn find_var(&self, name: &str) -> Option<w2_b039::CvarInfo> {
        self.cvars.borrow().find(name).map(Self::info)
    }
    fn variable_string(&self, name: &str) -> String {
        self.cvars.borrow().variable_string(name).to_string()
    }
    fn variable_integer(&self, name: &str) -> i32 {
        self.cvars.borrow().variable_integer(name)
    }
    fn command(&mut self, argv: &[String], _args: &str) -> bool {
        let refs: Vec<&str> = argv.iter().map(|s| s.as_str()).collect();
        let mut host = self.make_host();
        self.cvars.borrow_mut().command(&mut host, &refs)
    }
    fn vars(&self) -> Vec<w2_b039::CvarInfo> {
        let sys = self.cvars.borrow();
        sys.names().iter().filter_map(|n| sys.find(n)).map(Self::info).collect()
    }
}

/// `w2_b043::ConsoleHost` шим поверх полей `RealClientHost` (cmds/messages):
/// нужен, чтобы регистрировать хост-cvar в реестре клиента при синке
/// (публичный `ClientHost::register_cvar` принимает только `&'static CvarSpec`).
struct ClCvarShim<'a> {
    cmds: &'a mut w2_b039::CmdSystem,
    messages: &'a mut Vec<String>,
}

impl w2_b043::ConsoleHost for ClCvarShim<'_> {
    fn cmd_exists(&self, name: &str) -> bool {
        self.cmds.cmd_exists(name)
    }
    fn msg(&mut self, text: &str) {
        self.messages.push(text.to_string());
    }
    fn add_command(&mut self, name: &str, desc: &str) {
        let _ = self.cmds.add_command(name, |_| {}, desc);
    }
}

/// Регистрация/сет cvar в реестре `RealClientHost`: существующий — `set`
/// (значение хоста побеждает), отсутствующий — `get` с значением хоста как дефолтом.
fn cl_register_or_set(cl: &mut w2_b019::RealClientHost, name: &str, value: &str, flags: i32) {
    if cl.cvars.find(name).is_some() {
        let _ = cl.set_cvar_string(name, value);
    } else {
        let mut shim = ClCvarShim { cmds: &mut cl.cmds, messages: &mut cl.messages };
        cl.cvars.get(&mut shim, name, Some(value), flags, None);
    }
}

/// EngineSink для SdlashEvents::run_events (W3-B076): host-состояние —
/// локальное зеркало (у RealHostServices нет backref на HostState поля),
/// cvar-чтения — настоящие (тот же CvarSystem), Sys_Quit ставит общий quit-флаг.
struct RealSdlSink {
    cvars: Rc<RefCell<w2_b043::CvarSystem>>,
    quit_flag: Rc<Cell<bool>>,
    cmd_names: Rc<RefCell<Vec<String>>>,
    pending_msgs: Rc<RefCell<Vec<String>>>,
    pending_cmds: Rc<RefCell<Vec<(String, String)>>>,
    start: Instant,
    mirror_state: w3_b076::HostState,
    mirror_textmode: bool,
    key_events: Vec<(i32, bool)>,
    char_events: Vec<i32>,
    notes: Vec<String>,
}

impl RealSdlSink {
    fn note(&mut self, s: String) {
        if self.notes.len() > 4096 {
            self.notes.drain(0..2048);
        }
        self.notes.push(s);
    }
    fn cvar_int(&self, name: &str) -> i32 {
        self.cvars.borrow().variable_integer(name)
    }
    fn cvar_float(&self, name: &str) -> f32 {
        self.cvars.borrow().variable_value(name)
    }
}

impl w3_b076::EngineSink for RealSdlSink {
    fn host_crashed(&self) -> bool { false }
    fn host_shutdown_issued(&self) -> bool { self.quit_flag.get() }
    fn host_textmode(&self) -> bool { self.mirror_textmode }
    fn set_host_textmode(&mut self, on: bool) { self.mirror_textmode = on; }
    fn host_mouse_visible(&self) -> bool { false }
    fn host_state(&self) -> w3_b076::HostState { self.mirror_state }
    fn set_host_state(&mut self, state: w3_b076::HostState) { self.mirror_state = state; }
    fn host_is_dedicated(&self) -> bool { false }
    fn host_realtime(&self) -> f32 { self.start.elapsed().as_secs_f32() }
    fn force_draw_version(&mut self, until: f32) { self.note(format!("force_draw_version:{until}")); }
    fn mouse_initialized(&self) -> bool { false }
    fn m_ignore(&self) -> bool { self.cvar_int("m_ignore") != 0 }
    fn vid_fullscreen(&self) -> bool { self.cvar_int("fullscreen") != 0 }
    fn snd_mute_losefocus(&self) -> bool { self.cvar_int("snd_mute_losefocus") != 0 }
    fn scr_width(&self) -> f32 { self.cvar_float("scr_width") }
    fn scr_height(&self) -> f32 { self.cvar_float("scr_height") }
    fn charset_is_utf8(&self) -> bool {
        match self.cvars.borrow().find("cl_charset") {
            None => true,
            Some(c) => c.string.eq_ignore_ascii_case("utf-8"),
        }
    }
    fn check_parm(&self, _name: &str) -> bool { false }
    fn joy_is_active(&self) -> bool { false }
    fn key_event(&mut self, keynum: i32, down: bool) { self.key_events.push((keynum, down)); }
    fn char_event(&mut self, ch: i32) { self.char_events.push(ch); }
    fn utf_process_char_force(&self, byte: u8) -> i32 { byte as i32 }
    fn in_mouse_event(&mut self, dx: i32) { self.note(format!("in_mouse_event:{dx}")); }
    fn in_activate_mouse(&mut self, on: bool) { self.note(format!("in_activate_mouse:{on}")); }
    fn in_deactivate_mouse(&mut self) { self.note("in_deactivate_mouse".into()); }
    fn in_touch_event(&mut self, typ: w3_b076::TouchEventType, finger_id: i64, x: f32, y: f32, dx: f32, dy: f32) {
        self.note(format!("in_touch_event:{typ:?}:{finger_id}:{x}:{y}:{dx}:{dy}"));
    }
    fn joy_axis_motion(&mut self, which: i32, axis: i32, value: i16) { self.note(format!("joy_axis:{which}:{axis}:{value}")); }
    fn joy_ball_motion(&mut self, which: i32, ball: u8, xrel: i32, yrel: i32) { self.note(format!("joy_ball:{which}:{ball}:{xrel}:{yrel}")); }
    fn joy_hat_motion(&mut self, which: i32, hat: u8, value: u8) { self.note(format!("joy_hat:{which}:{hat}:{value}")); }
    fn joy_button_event(&mut self, which: i32, button: u8, state: u8) { self.note(format!("joy_button:{which}:{button}:{state}")); }
    fn joy_add_event(&mut self, which: i32) { self.note(format!("joy_add:{which}")); }
    fn joy_remove_event(&mut self, which: i32) { self.note(format!("joy_remove:{which}")); }
    fn sys_quit(&mut self) { self.quit_flag.set(true); }
    fn cvar_set_float(&mut self, name: &str, value: f32) {
        let mut host = CvarConsoleHost {
            cmd_names: Rc::clone(&self.cmd_names),
            pending_msgs: Rc::clone(&self.pending_msgs),
            pending_cmds: Rc::clone(&self.pending_cmds),
        };
        self.cvars.borrow_mut().set_float(&mut host, name, value);
    }
    fn vid_set_mode(&mut self) { self.note("vid_set_mode".into()); }
    fn vid_restore_screen_resolution(&mut self) { self.note("vid_restore_resolution".into()); }
    fn s_activate(&mut self, on: bool) { self.note(format!("s_activate:{on}")); }
    fn change_display_settings_fast(&mut self, w: i32, h: i32) { self.note(format!("change_display:{w}x{h}")); }
    fn msg_dev_info(&mut self, msg: String) { self.note(msg); }
}

/// Реальная реализация [`HostServices`] поверх батч-крейтов W2-B043/W2-B039/
/// W2-B045/W0-B017/W3-B076. Время — `Instant`, sleep — настоящая пауза треда,
/// вывод консоли/лог — в собственные буферы ([`output_text`](Self::output_text)/
/// [`log_text`](Self::log_text)) ради наблюдаемости в embed-окружении без
/// настоящего Con_Print. Регистрация команд ядра (exec/clear/quit/...) —
/// только имена в CmdSystem: handler-функций trait не несёт, поэтому
/// quit/exit привязаны к quit-флагу, cvar-builtins — к CvarSystem, остальные
/// — null-замыкания (HostState::*_f вызываются напрямую интегратором).
/// Не Send/Sync (те же ограничения у CmdSystem: Box<dyn FnMut>).
pub struct RealHostServices {
    cvars: Rc<RefCell<w2_b043::CvarSystem>>,
    cmds: Rc<RefCell<w2_b039::CmdSystem>>,
    cmd_names: Rc<RefCell<Vec<String>>>,
    pending_msgs: Rc<RefCell<Vec<String>>>,
    pending_cmds: Rc<RefCell<Vec<(String, String)>>>,
    quit_flag: Rc<Cell<bool>>,
    fs: w2_b045::Filesystem,
    rng: w0_b017::Rng,
    rng_seeded: bool,
    start: Instant,
    rootdir_hint: Option<String>,
    module_name: String,
    loaded_gamefolder: String,
    games: Vec<(String, String)>,
    output: Vec<String>,
    log_lines: Vec<String>,
    config_snapshot: String,
    last_error: String,
    neutral_log: Vec<String>,
    input_lines: VecDeque<String>,
    frame_budget: Option<u64>,
    run_platform_calls: u64,
    /// PERF: оверрайд fps_max от фасада (argv `+fps_max`): cvar-путь
    /// перезаписывается cvar_get("72") внутри host_main и exec config.cfg,
    /// поэтому лимит держим полем и отдаём из host_max_fps минуя cvar.
    /// None = читать cvar как раньше.
    fps_override: Option<f32>,
    step_calls: Vec<String>,
    rand_ticks: u64,
    sdl_enabled: bool,
    sdl: w3_b076::RealSdlEvents,
    sdlash: w3_b076::SdlashEvents,
    sdl_sink: RealSdlSink,
    /// RUNTIME WINDOW: открытое окно+GL-контекст (W3-B079 `WindowGlContext`).
    /// `None` = окна нет (headless по умолчанию); `Drop` при `take()` в
    /// [`close_window`](Self::close_window) уничтожает контекст/окно.
    window: Option<w3_b079::WindowGlContext>,
    /// RUNTIME TEXT: ленивое состояние консоли W2-B028 (`w2_b028::Console`,
    /// `Con_Init` при построении). Строится в `draw_console_frame` при первом
    /// кадре с открытым окном; без окна остаётся `None`.
    console: Option<w2_b028::Console>,
    /// RUNTIME TEXT: шрифт меню уже загружен (`BitmapMenuFontLoader` +
    /// GL-текстура листа): `true` только после успешной загрузки при живом
    /// GL-контексте (без окна загрузка не предпринимается, флаг `false`).
    font_loaded: bool,
    /// RUNTIME TEXT: GL-хэндл текстуры листа меню-шрифта (`0` = не загружена).
    /// Обязан переживать кадры: `GlConsoleRenderer` при `texture == 0` квады
    /// символов не шлёт (только advance по метрикам).
    font_texture: u32,
    /// RUNTIME TEXT: момент прошлого `draw_console_frame` — `realframetime`
    /// для анимации `frac` консоли (`Con_RunConsole`).
    console_last_draw: Option<Instant>,
    sv_active_flag: bool,
    cl_active_flag: bool,
    cl_in_game_flag: bool,
    cl_in_menu_flag: bool,
    cl_max_clients_flag: i32,
    cursor_shown: bool,
    ui_menu_active: bool,
    // ---- RUNTIME WIRING: ленивые настоящие sv/cl/common хосты сиблингов ----
    // Конструируются при первом делегированном вызове (sv_init/cl_init/frame/
    // lifecycle/common при fs_load_game_info); до этого None и старые
    // flag-сеттеры интегратора работают как прежде (activity-геттеры = OR).
    sv_host: Option<w2_b070::RealSvInitHost>,
    sv_state: Option<w2_b070::ServerInit>,
    cl_host: Option<w2_b019::RealClientHost>,
    /// Внешний cls/cl для свободных fn w2_b019 (cl_init/host_client_frame/...);
    /// `RealClientHost::own_cls/own_cl` остаются полями внутри швов *_engine.
    cl_cls: w2_b019::ClientStatic,
    cl_cl: w2_b019::Client,
    cl_userinfo_modified: bool,
    common: Option<w2_b040::RealCommonEngine>,
    /// Конфиг-подсказки, применяемые при ленивом конструировании (полей
    /// developer/instance у сервиса нет — их владелец HostState).
    sv_dedicated_hint: bool,
    sv_max_edicts_hint: i32,
    sv_sp_entity_hint: String,
    sv_game_dll_hint: String,
    cl_dedicated_hint: bool,
    common_developer_hint: i32,
}

impl Default for RealHostServices {
    fn default() -> Self {
        Self::new()
    }
}

impl RealHostServices {
    /// Пустой сервис: CvarSystem/CmdSystem/Filesystem/Rng созданы, SDL выключен
    /// (headless), бюджет кадров не задан (цикл до quit/shutdown).
    pub fn new() -> Self {
        let cvars = Rc::new(RefCell::new(w2_b043::CvarSystem::new()));
        let cmd_names: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let pending_msgs: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let pending_cmds: Rc<RefCell<Vec<(String, String)>>> = Rc::new(RefCell::new(Vec::new()));
        let quit_flag = Rc::new(Cell::new(false));
        let mut cmds = w2_b039::CmdSystem::new();
        cmds.set_cvar_host(CmdCvarBridge {
            cvars: Rc::clone(&cvars),
            cmd_names: Rc::clone(&cmd_names),
            pending_msgs: Rc::clone(&pending_msgs),
            pending_cmds: Rc::clone(&pending_cmds),
        });
        let start = Instant::now();
        let sdl_sink = RealSdlSink {
            cvars: Rc::clone(&cvars),
            quit_flag: Rc::clone(&quit_flag),
            cmd_names: Rc::clone(&cmd_names),
            pending_msgs: Rc::clone(&pending_msgs),
            pending_cmds: Rc::clone(&pending_cmds),
            start,
            mirror_state: w3_b076::HostState::Frame,
            mirror_textmode: false,
            key_events: Vec::new(),
            char_events: Vec::new(),
            notes: Vec::new(),
        };
        RealHostServices {
            cmds: Rc::new(RefCell::new(cmds)),
            cvars,
            cmd_names,
            pending_msgs,
            pending_cmds,
            quit_flag: Rc::clone(&quit_flag),
            fs: w2_b045::Filesystem::new(),
            rng: w0_b017::Rng::new(),
            rng_seeded: false,
            start,
            rootdir_hint: None,
            module_name: String::new(),
            loaded_gamefolder: String::new(),
            games: Vec::new(),
            output: Vec::new(),
            log_lines: Vec::new(),
            config_snapshot: String::new(),
            last_error: String::new(),
            neutral_log: Vec::new(),
            input_lines: VecDeque::new(),
            frame_budget: None,
            fps_override: None,
            run_platform_calls: 0,
            step_calls: Vec::new(),
            rand_ticks: 0,
            sdl_enabled: false,
            sdl: w3_b076::RealSdlEvents::new(),
            sdlash: w3_b076::SdlashEvents::new(),
            sdl_sink,
            window: None,
            console: None,
            font_loaded: false,
            font_texture: 0,
            console_last_draw: None,
            sv_active_flag: false,
            cl_active_flag: false,
            cl_in_game_flag: false,
            cl_in_menu_flag: false,
            cl_max_clients_flag: 0,
            cursor_shown: false,
            ui_menu_active: false,
            sv_host: None,
            sv_state: None,
            cl_host: None,
            cl_cls: w2_b019::ClientStatic::default(),
            cl_cl: w2_b019::Client::default(),
            cl_userinfo_modified: false,
            common: None,
            sv_dedicated_hint: false,
            sv_max_edicts_hint: 0,
            sv_sp_entity_hint: String::new(),
            sv_game_dll_hint: String::new(),
            cl_dedicated_hint: false,
            common_developer_hint: 0,
        }
    }

    /// Сервис с подсказкой rootdir (detect_rootdir вернёт её; HostState потом
    /// позовёт set_current_directory на неё же). Удобно для тестов с tempdir.
    pub fn with_rootdir(rootdir: impl Into<String>) -> Self {
        let mut s = Self::new();
        s.rootdir_hint = Some(rootdir.into());
        s
    }

    /// Ограничить число run_frame-итераций (run_platform_events-вызовов):
    /// по достижении бюджет выставляет quit-флаг, frame_loop выходит штатно.
    /// Для настоящего запуска не задаётся (None).
    pub fn with_frame_budget(mut self, budget: u64) -> Self {
        self.frame_budget = Some(budget);
        self
    }
    pub fn set_frame_budget(&mut self, budget: Option<u64>) {
        self.frame_budget = budget;
    }
    /// Включить реальные SDL-вызовы (W3-B076 FFI): sdl_init/pump поверх
    /// libSDL2. По умолчанию false — тесты headless, окно не создаётся.
    pub fn with_sdl_enabled(mut self, enabled: bool) -> Self {
        self.sdl_enabled = enabled;
        self
    }
    pub fn set_sdl_enabled(&mut self, enabled: bool) {
        self.sdl_enabled = enabled;
    }

    // ---- RUNTIME WINDOW: окно+GL (W3-B079 `WindowGlContext`) ----

    /// Открыть окно с GL-контекстом (`w3_b079::WindowGlContext::create_window_gl`:
    /// init видео, если не поднята, окно `OPENGL|SHOWN` (+fullscreen desktop),
    /// GL-контекст current, swap interval 0).
    ///
    /// Если SDL был выключен (`sdl_enabled == false`), перед созданием окна
    /// выставляется `set_sdl_enabled(true)` — иначе кадр не качал бы события
    /// под живое окно. Если окно уже открыто — идемпотентный `Ok(())`:
    /// существующее окно не пересоздаётся, его параметры/размер не меняются
    /// (вызывающий при необходимости сначала зовёт [`close_window`](Self::close_window)).
    ///
    /// Ошибка создания (headless без видеодрайвера, dummy-GL и т.п.) —
    /// `Err(String)` с контекстом `open_window` поверх текста sibling'а;
    /// `self.window` при этом остаётся `None`, паники нет. Успешно/нет,
    /// `sdl_enabled` после вызова равен `true`.
    ///
    /// RUNTIME GL ENABLE: после успешного создания окна клиенту включается
    /// GL (`enable_client_gl_for_window`):
    /// `cl_host.set_gl_enabled(true)` + `set_vid_size(drawable)` — иначе
    /// `update_screen_engine` сиблинга молча не рисует ни кадра. При ошибке
    /// создания GL не трогается (остаётся выключен).
    pub fn open_window(
        &mut self,
        title: &str,
        w: i32,
        h: i32,
        fullscreen: bool,
    ) -> Result<(), String> {
        if self.window.is_some() {
            // Идемпотентно: окно уже открыто, не пересоздаём; GL клиенту
            // перепроверяем по фактическому размеру (мог не включиться при
            // первом открытии, если cl_host тогда не построился).
            if let Some((vw, vh)) = self.window_size() {
                let already = self.cl_host.as_ref().map(|h| h.gl_enabled).unwrap_or(false);
                if !already {
                    self.enable_client_gl_for_window(vw, vh);
                }
            }
            return Ok(());
        }
        if !self.sdl_enabled {
            self.set_sdl_enabled(true);
        }
        let ctx = w3_b079::WindowGlContext::create_window_gl(title, w, h, fullscreen)
            .map_err(|e| format!("open_window({title:?}, {w}x{h}, fullscreen={fullscreen}): {e}"))?;
        self.window = Some(ctx);
        let (vw, vh) = self.window_size().unwrap_or((w, h));
        self.enable_client_gl_for_window(vw, vh);
        Ok(())
    }

    /// RUNTIME GL ENABLE: включить клиенту рисование в открытый GL-контекст —
    /// `set_gl_enabled(true)` + `set_vid_size(w, h)` на ленивом
    /// [`cl_host_mut`](Self::cl_host_mut) (строит `RealClientHost` при первом
    /// обращении). Выделено отдельно, чтобы логику можно было тестировать без
    /// настоящего окна/дисплея. Если хост построить не удалось — тихий no-op
    /// с note (GL остаётся выключен, как дефолт сиблинга).
    fn enable_client_gl_for_window(&mut self, w: i32, h: i32) {
        match self.cl_host_mut() {
            Some(cl) => {
                cl.set_gl_enabled(true);
                cl.set_vid_size(w, h);
            }
            None => self.note("enable_client_gl_for_window(cl_host_unavailable)"),
        }
    }

    /// Закрыть окно: сначала клиенту выключается GL
    /// (`set_gl_enabled(false)` на уже построенном `cl_host`, без ленивого
    /// конструирования ради отключения), затем `take()` поля `window` —
    /// `Drop` у `WindowGlContext` удаляет GL-контекст и уничтожает окно
    /// (без `SDL_QuitSubSystem` — refcount видео-подсистемы остаётся за
    /// хостом, как у sibling'а).
    /// Идемпотентно: без открытого окна — тихий no-op (GL при этом всё равно
    /// выключится, если хост был построен и включён).
    pub fn close_window(&mut self) {
        if let Some(cl) = self.cl_host.as_mut() {
            cl.set_gl_enabled(false);
        }
        let _ = self.window.take();
    }

    /// `SDL_GL_SwapWindow` открытого окна; без окна (`None`) — no-op.
    /// В кадровом пути зовётся из `run_platform_events` после pump'а событий.
    pub fn swap_window_buffers(&self) {
        if let Some(window) = self.window.as_ref() {
            window.swap_buffers();
        }
    }

    /// Drawable-размер открытого окна (`SDL_GL_GetDrawableSize`, HiDPI-aware);
    /// `None`, если окно не открыто.
    pub fn window_size(&self) -> Option<(i32, i32)> {
        self.window.as_ref().map(|window| window.size())
    }

    /// RUNTIME GL ENABLE: кадры, реально нарисованные клиентом в GL-контекст
    /// (`w2_b019::RealClientHost::gl_frames_drawn`, pub-поле сиблинга).
    /// `0`, если клиентский хост ещё не построен.
    pub fn gl_frames_drawn(&self) -> u64 {
        self.cl_host.as_ref().map(|h| h.gl_frames_drawn).unwrap_or(0)
    }

    // ---- RUNTIME WORLD LOAD: мир для рендера (W2-B019 RealClientHost) ----

    /// RUNTIME WORLD LOAD: загрузить мировую модель карты для рендера.
    /// Делегирует [`w2_b019::RealClientHost::load_world_model`] на лениво
    /// построенном cl-хосте ([`cl_host_mut`](Self::cl_host_mut) — существующий
    /// get-or-construct хелпер, логика конструирования здесь не дублируется):
    /// читает `maps/<map>.bsp` через FS сиблинга, парсит
    /// (`w2_b054::load_brush_model`), конвертит и ставит мир
    /// (`set_world_model(Some(..))`). После успеха именно этот мир рисует
    /// `update_screen_engine` сиблинга (при включённом GL и initialized
    /// клиенте). Возвращает число поверхностей загруженной модели.
    ///
    /// Предусловие: gamedir уже должен быть определён — пройден host-flow
    /// (`fs_load_game_info` в init) или задан rootdir-hint
    /// ([`with_rootdir`](Self::with_rootdir)); вызывать ПОСЛЕ init.
    /// Ошибки без паник: cl-хост не построился —
    /// `Err("load_world_model_for_render: cl host unavailable")`;
    /// отсутствующая/непарсящаяся карта — `Err` сиблинга с путём/этапом.
    /// Прежняя мировая модель при ошибке не трогается.
    pub fn load_world_model_for_render(&mut self, map_name: &str) -> Result<usize, String> {
        match self.cl_host_mut() {
            Some(cl) => cl.load_world_model(map_name),
            None => Err("load_world_model_for_render: cl host unavailable".to_string()),
        }
    }

    /// SERVER SPAWN: загрузить карту серверной стороной (W2-B070
    /// `sv_spawn_server` + `sv_level_init` → `spawn_entities`) и вернуть
    /// первичную точку спавна игрока оттуда. Клиентский мир грузится всё
    /// тем же путём, что и раньше; точка спавна берётся с сервера, а не
    /// клиентским сканом entity-лампа.
    /// Возвращает `(origin, angles)`; `None` — сервер не поднялся.
    pub fn server_spawn_point(&mut self, map_name: &str) -> Option<([f32; 3], [f32; 3])> {
        self.ensure_sv_host();
        let (host, state) = match (&mut self.sv_host, &mut self.sv_state) {
            (Some(h), Some(s)) => (h, s),
            _ => return None,
        };
        // PFNSPAWN LIVE: load_progs теперь делает настоящий хендшейк
        // (W2-B069 handshake_live_game_dll на cs_amd64.so) и pfnSpawn
        // вызывается в spawn_entities. Stub-opt-in больше не нужен:
        // без gamedll в хинте load_progs честно вернёт false.
        // Хендшейку нужен открытый probe-хэндл: пробуем DLL заранее
        // (game_dll из gameinfo-хинта; пустой — probe даст честную ошибку
        // в library_error и sv_init_game останется неинициализированным).
        let dbg = std::env::var_os("XASH_RUST_PIXELCHECK").is_some();
        if host.game_dll_handle == 0 && !host.game_dll_name.is_empty() {
            match host.probe_game_dll(&host.game_dll_name.clone()) {
                Ok(p) => {
                    if dbg {
                        eprintln!("[svspawn] probe ok: {} handle={:#x}", p.resolved_path, p.handle);
                    }
                }
                Err(e) => {
                    if dbg {
                        eprintln!("[svspawn] probe failed for {:?}: {}", host.game_dll_name, e);
                    }
                }
            }
        } else if dbg {
            eprintln!("[svspawn] no probe: handle={:#x} dll={:?}", host.game_dll_handle, host.game_dll_name);
        }
        state.sv_init_game(host);
        if dbg {
            eprintln!(
                "[svspawn] after init_game: initialized={} progs_loaded={} handshake={} liberr={:?}",
                state.svs.initialized,
                host.progs_loaded,
                host.game_dll_handshake_complete,
                host.library_error_text
            );
        }
        if !state.sv_spawn_server(host, map_name, None) {
            return None;
        }
        state.sv_level_init(host, map_name, None, None, false);
        host.primary_player_spawn().map(|s| (s.origin, s.angles))
    }

    /// RUNTIME WORLD LOAD: есть ли загруженный мир у cl-хоста
    /// ([`w2_b019::RealClientHost::has_world_model`]). `false`, если хост
    /// ещё не построен; ленивое конструирование здесь НЕ выполняется.
    pub fn has_world_model(&self) -> bool {
        self.cl_host.as_ref().map(|h| h.has_world_model()).unwrap_or(false)
    }

    /// Диагностика рендера мира (для живого разбора серого кадра):
    /// (screen_update_calls, gl_frames_drawn, world_frames_drawn,
    /// world_draw_errors, world_last_error, render_skip_reason).
    /// Все поля pub у RealClientHost; без хоста — нули/None.
    pub fn render_diag(&self) -> (u64, u64, u64, u64, Option<String>, Option<&'static str>) {
        match self.cl_host.as_ref() {
            Some(h) => (
                h.screen_update_calls,
                h.gl_frames_drawn,
                h.world_frames_drawn,
                h.world_draw_errors,
                h.world_last_error.clone(),
                h.render_skip_reason,
            ),
            None => (0, 0, 0, 0, None, None),
        }
    }

    /// Сколько поверхностей в загруженной мировой модели (0 = мира нет).
    pub fn world_surface_count(&self) -> usize {
        self.cl_host
            .as_ref()
            .and_then(|h| h.world_model.as_ref())
            .map(|m| m.surfaces.len())
            .unwrap_or(0)
    }

    /// RUNTIME TEXT: один кадр отрисовки консоли (W2-B028) в текущий
    /// GL-контекст открытого окна. Вызывается из `run_platform_events`
    /// после `pump_sdl()` и СТРОГО до `swap_window_buffers()` в той же
    /// итерации (см. комментарий там): `run_console_engine` трейта
    /// `HostServices` в этом батче нет, а `w2_b019::ClientHost::
    /// run_console_engine` принадлежит sibling'у `RealClientHost`
    /// (счётчик + `cbuf_execute`) и недостижим отсюда без правки соседа.
    ///
    /// Гард: без окна (`window.is_none()`) GL-контекст не текущ — no-op:
    /// консоль даже не строится, шрифт не грузится (`font_loaded`
    /// остаётся `false`), паник нет. С окном: лениво строится
    /// [`w2_b028::Console`] (`init()` = `Con_Init`), один раз грузится
    /// шрифт [`w2_b028::BitmapMenuFontLoader`] (`load_conchars`, индекс
    /// `-1` = выбор по ширине экрана) и его текстура
    /// ([`w2_b028::upload_menu_font_texture`], прямой GL FFI сиблинга
    /// при текущем контексте), затем `run_console` (анимация frac) +
    /// `draw_console_decision` и ветка draw через
    /// [`w2_b028::GlConsoleRenderer`] поверх [`w3_b003::RealGl`] с
    /// direct-bind текстуры (`with_direct_gl_bind`): путь, который при
    /// текущем контексте реально эмитит GL-квады. Cvar-значения
    /// консоли берутся из хостового реестра с фолбэками на дефолты
    /// `w2_b028::CON_CVARS` (scr_conspeed=600, con_maxfrac=1,
    /// con_halffrac=0.5, con_notifytime=3, con_alpha=1), `developer` —
    /// из cvar напрямую. State/key_dest мапятся из внешнего
    /// `cl_cls` (w2_b019) в типы W2-B028 один-в-один по вариантам.
    fn draw_console_frame(&mut self) {
        if self.window.is_none() {
            return;
        }
        let (sw, sh) = self.window_size().unwrap_or((640, 480));

        // Ленивая инициализация состояния консоли (Con_Init внутри).
        if self.console.is_none() {
            let mut c = w2_b028::Console::new();
            c.init();
            self.console = Some(c);
        }

        // Одноразовая загрузка шрифта + текстуры листа. Только при живом
        // GL-контексте выше: upload зовёт glGenTextures/glTexImage2D.
        if !self.font_loaded {
            let mut loader = w2_b028::BitmapMenuFontLoader::new();
            let (tw, th) = loader.sheet_size();
            let font_ok = {
                let console = self.console.as_mut().expect("console just built");
                console.load_conchars(&mut loader, sw, -1);
                console.cur_font().map(|f| f.valid).unwrap_or(false)
            };
            if self.font_texture == 0 {
                if let Some(rgba) = loader.decoded_rgba() {
                    self.font_texture = w2_b028::upload_menu_font_texture(rgba, tw, th);
                }
            }
            // Флаг — только при валидном шрифте И загруженной текстуре;
            // иначе graceful retry в следующем кадре (текстура при этом
            // не пересоздаётся, если уже ненулевая).
            self.font_loaded = font_ok && self.font_texture != 0;
            if !self.font_loaded {
                self.note("draw_console_frame(font_load_failed)");
            }
        }

        let now = Instant::now();
        let dt = self
            .console_last_draw
            .map(|t| now.duration_since(t).as_secs_f32())
            .unwrap_or(0.0);
        self.console_last_draw = Some(now);
        let realtime = self.start.elapsed().as_secs_f64();
        let blink_off = ((realtime * 4.0) as u64 & 1) == 1;

        let developer = self.cvars.borrow().variable_integer("developer");
        let cvar_fallback =
            |svc: &Self, name: &str, fallback: f32| -> f32 {
                let v = svc.cvars.borrow().variable_value(name);
                if v > 0.0 { v } else { fallback }
            };
        let conspeed = cvar_fallback(self, "scr_conspeed", 600.0);
        let max_frac = cvar_fallback(self, "con_maxfrac", 1.0);
        let half_frac = cvar_fallback(self, "con_halffrac", 0.5);
        let notify_time = cvar_fallback(self, "con_notifytime", 3.0);
        let alpha_raw = self.cvars.borrow().variable_value("con_alpha");
        let alpha = if alpha_raw > 0.0 { alpha_raw.clamp(0.0, 1.0) } else { 1.0 };
        let black = self.cvars.borrow().variable_integer("con_black") != 0;

        let state = match self.cl_cls.state {
            w2_b019::ConnState::Uninitialized => w2_b028::ClientState::Uninitialized,
            w2_b019::ConnState::Disconnected => w2_b028::ClientState::Disconnected,
            w2_b019::ConnState::Connecting => w2_b028::ClientState::Connecting,
            w2_b019::ConnState::Connected => w2_b028::ClientState::Connected,
            w2_b019::ConnState::Active => w2_b028::ClientState::Active,
            w2_b019::ConnState::Cinematic => w2_b028::ClientState::Cinematic,
        };
        let key_dest = match self.cl_cls.key_dest {
            w2_b019::KeyDest::Console => w2_b028::KeyDest::Console,
            w2_b019::KeyDest::Game => w2_b028::KeyDest::Game,
            w2_b019::KeyDest::Menu => w2_b028::KeyDest::Menu,
            w2_b019::KeyDest::Message => w2_b028::KeyDest::Message,
        };

        let font = self
            .console
            .as_ref()
            .and_then(|c| c.cur_font().copied())
            .unwrap_or_default();
        let mut renderer = w2_b028::GlConsoleRenderer::with_direct_gl_bind(
            w3_b003::RealGl::new(),
            font,
            self.font_texture,
        );
        let mut dec = w2_b028::UtfDecoder::default();

        let console = self.console.as_mut().expect("console just built");
        console.run_console(developer > 0, key_dest, state, conspeed, dt);
        let params = w2_b028::DrawConsoleParams {
            state,
            key_dest,
            developer,
            allow_levelshots: false,
            has_background: console.background != 0,
            max_frac,
            half_frac,
            conspeed,
            realframetime: dt,
            screen_width: sw,
            gl_initialized: true,
        };
        match console.draw_console_decision(&params) {
            w2_b028::DrawOutcome::Solid { frac, fill } => {
                console.draw_solid_console(
                    &mut renderer,
                    &mut dec,
                    frac,
                    fill,
                    sw,
                    sh,
                    black,
                    alpha,
                    developer > 0,
                    false,
                    key_dest,
                    blink_off,
                    None,
                );
            }
            w2_b028::DrawOutcome::Notify => {
                console.draw_notify(
                    &mut renderer,
                    &mut dec,
                    realtime,
                    notify_time,
                    developer > 0,
                    false,
                    key_dest,
                    blink_off,
                );
            }
            w2_b028::DrawOutcome::None => {}
        }
    }

    pub fn set_module_name(&mut self, name: impl Into<String>) {
        self.module_name = name.into();
    }
    /// Зарегистрировать игру (folder -> title) для game_title/Host_ChangeGame_f.
    pub fn register_game(&mut self, folder: impl Into<String>, title: impl Into<String>) {
        let folder = folder.into();
        let title = title.into();
        if let Some(e) = self.games.iter_mut().find(|(f, _)| f.eq_ignore_ascii_case(&folder)) {
            e.1 = title;
        } else {
            self.games.push((folder, title));
        }
    }
    /// Очередь sys_input (stdin в headless-рантайме не читается — блокировал бы).
    pub fn push_input_line(&mut self, line: impl Into<String>) {
        self.input_lines.push_back(line.into());
    }
    pub fn set_sv_active(&mut self, v: bool) { self.sv_active_flag = v; }
    pub fn set_cl_active(&mut self, v: bool) { self.cl_active_flag = v; }
    pub fn set_cl_in_game(&mut self, v: bool) { self.cl_in_game_flag = v; }
    pub fn set_cl_in_menu(&mut self, v: bool) { self.cl_in_menu_flag = v; }
    pub fn set_cl_max_clients(&mut self, v: i32) { self.cl_max_clients_flag = v; }

    pub fn is_quit_requested(&self) -> bool { self.quit_flag.get() }
    pub fn frames_seen(&self) -> u64 { self.run_platform_calls }
    pub fn rand_ticks(&self) -> u64 { self.rand_ticks }
    pub fn rng_idum(&self) -> i32 { self.rng.idum() }
    pub fn output_text(&self) -> String { self.output.concat() }
    pub fn take_output(&mut self) -> String { std::mem::take(&mut self.output).concat() }
    pub fn log_text(&self) -> String { self.log_lines.concat() }
    pub fn last_error(&self) -> &str { &self.last_error }
    pub fn config_snapshot(&self) -> &str { &self.config_snapshot }
    pub fn neutral_calls(&self) -> &[String] { &self.neutral_log }
    pub fn step_calls(&self) -> &[String] { &self.step_calls }
    pub fn cmd_output_text(&self) -> String { self.cmds.borrow().output_text() }
    pub fn cmd_buffer_text(&self) -> String { self.cmds.borrow().buffer_text() }
    pub fn cmd_exists_real(&self, name: &str) -> bool { self.cmds.borrow().cmd_exists(name) }
    pub fn cvar_names(&self) -> Vec<String> { self.cvars.borrow().names().to_vec() }
    /// Значение cvar для диагностики фасада (после host_main).
    pub fn cvar_value_pub(&self, name: &str) -> f32 {
        self.cvars.borrow().variable_value(name)
    }
    /// PERF: оверрайд лимита fps от фасада (минуя cvar-путь, см. поле).
    pub fn set_fps_override(&mut self, fps: f32) {
        self.fps_override = Some(fps);
    }
    /// FPS: публичный сеттер cvar для фасада (`+fps_max` из argv до
    /// host_main: cvar ещё не зарегистрирован — set_float создаст запись).
    pub fn cvar_set_float_pub(&mut self, name: &str, value: f32) {
        use HostServices as _;
        self.cvar_set_float(name, value);
    }
    pub fn filesystem(&self) -> &w2_b045::Filesystem { &self.fs }
    pub fn filesystem_mut(&mut self) -> &mut w2_b045::Filesystem { &mut self.fs }
    pub fn sdl_key_events(&self) -> &[(i32, bool)] { &self.sdl_sink.key_events }

    // ---- RUNTIME WIRING: доступ и ленивое конструирование sv/cl/common ----

    pub fn sv_host(&self) -> Option<&w2_b070::RealSvInitHost> { self.sv_host.as_ref() }
    pub fn sv_server_init(&self) -> Option<&w2_b070::ServerInit> { self.sv_state.as_ref() }
    pub fn cl_host(&self) -> Option<&w2_b019::RealClientHost> { self.cl_host.as_ref() }
    pub fn common_engine(&self) -> Option<&w2_b040::RealCommonEngine> { self.common.as_ref() }
    pub fn client_static(&self) -> &w2_b019::ClientStatic { &self.cl_cls }
    pub fn client(&self) -> &w2_b019::Client { &self.cl_cl }

    /// Конфиг-подсказки для лениво создаваемых хостов (применяются в момент
    /// конструирования и, где поле публично у сиблинга, сразу на живой хост).
    pub fn set_sv_dedicated(&mut self, v: bool) {
        self.sv_dedicated_hint = v;
        if let Some(h) = self.sv_host.as_mut() { h.dedicated = v; }
    }
    pub fn set_sv_max_edicts(&mut self, v: i32) {
        self.sv_max_edicts_hint = v;
        if let Some(h) = self.sv_host.as_mut() { h.max_edicts = v; }
    }
    pub fn set_sv_sp_entity(&mut self, v: impl Into<String>) {
        self.sv_sp_entity_hint = v.into();
        if let Some(h) = self.sv_host.as_mut() { h.sp_entity = self.sv_sp_entity_hint.clone(); }
    }
    pub fn set_sv_game_dll(&mut self, v: impl Into<String>) {
        self.sv_game_dll_hint = v.into();
        if let Some(h) = self.sv_host.as_mut() { h.game_dll_name = self.sv_game_dll_hint.clone(); }
    }
    /// FS GAMEINFO: папка игры из `-game` (приоритет в fs_load_game_info).
    /// Ставится фасадом ДО fs_init/fs_load_game_info, когда настоящий
    /// мутатор loaded_gamefolder ещё не существует как pub.
    pub fn set_loaded_gamefolder(&mut self, v: impl Into<String>) {
        self.loaded_gamefolder = v.into();
    }
    pub fn set_cl_dedicated(&mut self, v: bool) {
        self.cl_dedicated_hint = v;
        if let Some(h) = self.cl_host.as_mut() { h.dedicated = v; }
    }
    /// Developer для RealCommonEngine (гейты Con_Printf*): применим только
    /// до конструирования (у сиблинга нет сеттера поля).
    pub fn set_common_developer(&mut self, v: i32) {
        self.common_developer_hint = v;
    }

    /// Свежий Filesystem с теми же search-paths, что у хоста после
    /// fs_init/fs_load_game_info (Filesystem в w2_b045 не Clone — копия путей,
    /// а неshared состояние; рассинхрон задокументирован в SUMMARY).
    fn sibling_fs(&self) -> w2_b045::Filesystem {
        let root = self.resolved_root();
        let mut fs = w2_b045::Filesystem::with_basedir(&root);
        if !root.is_empty() {
            fs.add_plain_path(&format!("{root}/"), 0);
        }
        if !self.loaded_gamefolder.is_empty() && !root.is_empty() {
            fs.add_game_directory(
                &format!("{root}/{}/", self.loaded_gamefolder),
                w2_b045::FS_GAMEDIR_PATH,
            );
        }
        fs
    }

    fn host_cvar_snapshot(&self) -> Vec<(String, String, i32)> {
        let sys = self.cvars.borrow();
        sys.names()
            .iter()
            .filter_map(|n| sys.find(n))
            .map(|c| (c.name.clone(), c.string.clone(), c.flags))
            .collect()
    }

    /// Лениво построить RealSvInitHost + ServerInit (без синка; синк — отдельно).
    /// Возвращает true, если только что сконструированы.
    fn ensure_sv_host(&mut self) -> bool {
        if self.sv_host.is_some() && self.sv_state.is_some() {
            return false;
        }
        let mut host = w2_b070::RealSvInitHost::new(self.sibling_fs());
        host.dedicated = self.sv_dedicated_hint;
        host.max_edicts = self.sv_max_edicts_hint;
        host.sp_entity = self.sv_sp_entity_hint.clone();
        host.game_dll_name = self.sv_game_dll_hint.clone();
        self.sv_host = Some(host);
        if self.sv_state.is_none() {
            self.sv_state = Some(w2_b070::ServerInit::new());
        }
        true
    }

    /// Публичный ленивый доступ к sv-хосту: при первом конструировании
    /// выполняет синк cvar хост<->sv (см. sync_cvars_to_sv/from_sv).
    pub fn sv_host_mut(&mut self) -> &mut w2_b070::RealSvInitHost {
        if self.ensure_sv_host() {
            self.sync_cvars_to_sv();
            self.sync_cvars_from_sv();
        }
        self.sv_host.as_mut().expect("sv host just constructed")
    }

    /// Gamedir для RealClientHost::new: root/<gamefolder>, иначе сам root
    /// (конструктор сиблинга создаёт каталог — корень уже существует).
    fn cl_gamedir_path(&self) -> std::path::PathBuf {
        let root = self.resolved_root();
        if self.loaded_gamefolder.is_empty() || root.is_empty() {
            std::path::PathBuf::from(root)
        } else {
            std::path::Path::new(&root).join(&self.loaded_gamefolder)
        }
    }

    /// Лениво построить RealClientHost (UDP-транспорт сиблинга + свой FS).
    /// Ошибка бинда сокета не паникует: хост остаётся None, вызывающий пишет note.
    fn ensure_cl_host(&mut self) -> bool {
        if self.cl_host.is_some() {
            return false;
        }
        match w2_b019::RealClientHost::new(self.cl_gamedir_path()) {
            Ok(mut h) => {
                h.dedicated = self.cl_dedicated_hint;
                self.cl_host = Some(h);
                true
            }
            Err(e) => {
                self.note(&format!("cl_host_construct_failed:{e}"));
                false
            }
        }
    }

    /// Публичный ленивый доступ к cl-хосту. Только конструирование:
    /// cl_init (и синк cvar) выполняет хук HostServices::cl_init, потому что
    /// синк ДО w2_b019::cl_init сломал бы пустоту-гейт CvarSystem::init у сиблинга.
    pub fn cl_host_mut(&mut self) -> Option<&mut w2_b019::RealClientHost> {
        self.ensure_cl_host();
        self.cl_host.as_mut()
    }

    /// Лениво построить RealCommonEngine с root/gamefolder/developer-подсказками
    /// и FS-копией путей хоста; уже зарегистрированные хост-cvar реплеится в него.
    fn ensure_common(&mut self) -> bool {
        if self.common.is_some() {
            return false;
        }
        let snapshot = self.host_cvar_snapshot();
        let root = self.resolved_root();
        let game_folder = if self.loaded_gamefolder.is_empty() {
            None
        } else {
            Some(self.loaded_gamefolder.as_bytes().to_vec())
        };
        let engine = w2_b040::RealCommonEngine::new()
            .with_developer(self.common_developer_hint)
            .with_root_dir(root.into_bytes())
            .with_game_folder(game_folder)
            .with_filesystem(self.sibling_fs());
        self.common = Some(engine);
        if let Some(common) = self.common.as_ref() {
            for (name, value, flags) in &snapshot {
                common.cvar_get(Some(name.as_bytes()), Some(value.as_bytes()), *flags, b"");
            }
        }
        true
    }

    pub fn common_mut(&mut self) -> &mut w2_b040::RealCommonEngine {
        self.ensure_common();
        self.common.as_mut().expect("common just constructed")
    }

    /// Хост -> sv: каждый хост-cvar регистрируется в sv и форсится полным сетом
    /// (register_cvar один не перетирает существующее значение в w2_b043).
    fn sync_cvars_to_sv(&mut self) {
        let snapshot = self.host_cvar_snapshot();
        if let Some(sv) = self.sv_host.as_mut() {
            for (name, value, flags) in &snapshot {
                sv.register_cvar(name, value, *flags);
                <w2_b070::RealSvInitHost as w2_b070::SvInitHost>::cvar_full_set(sv, name, value, *flags);
            }
        }
    }

    /// Sv -> хост: только отсутствующие в хосте имена (хост побеждает при коллизии).
    fn sync_cvars_from_sv(&mut self) {
        let snapshot: Vec<(String, String, i32)> = match self.sv_host.as_ref() {
            Some(sv) => sv.cvars
                .names()
                .iter()
                .filter_map(|n| sv.cvars.find(n))
                .map(|c| (c.name.clone(), c.string.clone(), c.flags))
                .collect(),
            None => Vec::new(),
        };
        for (name, value, flags) in snapshot {
            if self.cvars.borrow().find(&name).is_none() {
                self.cvar_get(&name, &value, flags, "");
            }
        }
    }

    /// Хост -> cl (после настоящего cl_init): существующие — set, отсутствующие — get.
    fn sync_cvars_to_cl(&mut self) {
        let snapshot = self.host_cvar_snapshot();
        if let Some(cl) = self.cl_host.as_mut() {
            for (name, value, flags) in &snapshot {
                cl_register_or_set(cl, name, value, *flags);
            }
        }
        self.drain_cl_messages();
    }

    /// Cl -> хост: только отсутствующие в хосте имена (хост побеждает при коллизии).
    fn sync_cvars_from_cl(&mut self) {
        let snapshot: Vec<(String, String, i32)> = match self.cl_host.as_ref() {
            Some(cl) => cl.cvars
                .names()
                .iter()
                .filter_map(|n| cl.cvars.find(n))
                .map(|c| (c.name.clone(), c.string.clone(), c.flags))
                .collect(),
            None => Vec::new(),
        };
        for (name, value, flags) in snapshot {
            if self.cvars.borrow().find(&name).is_none() {
                self.cvar_get(&name, &value, flags, "");
            }
        }
    }

    /// Живые зеркала после конструирования сиблингов: регистрация — во все
    /// построенные реестры; полный сет/float — в sv/cl (у common сеттера нет —
    /// только регистрация, задокументированный остаточный рассинхрон).
    fn mirror_cvar_get_to_siblings(&mut self, name: &str, default: &str, flags: i32) {
        if let Some(sv) = self.sv_host.as_mut() {
            sv.register_cvar(name, default, flags);
        }
        if let Some(cl) = self.cl_host.as_mut() {
            cl_register_or_set(cl, name, default, flags);
        }
        if let Some(common) = self.common.as_ref() {
            common.cvar_get(Some(name.as_bytes()), Some(default.as_bytes()), flags, b"");
        }
        self.drain_cl_messages();
    }
    fn mirror_cvar_full_set_to_siblings(&mut self, name: &str, value: &str, flags: i32) {
        if let Some(sv) = self.sv_host.as_mut() {
            <w2_b070::RealSvInitHost as w2_b070::SvInitHost>::cvar_full_set(sv, name, value, flags);
        }
        if let Some(cl) = self.cl_host.as_mut() {
            cl_register_or_set(cl, name, value, flags);
        }
        self.drain_cl_messages();
    }
    fn mirror_cvar_set_float_to_siblings(&mut self, name: &str, value: f32) {
        if let Some(sv) = self.sv_host.as_mut() {
            <w2_b070::RealSvInitHost as w2_b070::SvInitHost>::cvar_set_float(sv, name, value);
        }
        if let Some(cl) = self.cl_host.as_mut() {
            cl.set_cvar_float(name, value);
        }
        self.drain_cl_messages();
    }

    /// Тот же gamedir в FS уже построенных сиблингов (fs_load_game_info).
    fn sync_fs_to_siblings(&mut self) {
        if self.loaded_gamefolder.is_empty() {
            return;
        }
        let root = self.resolved_root();
        if root.is_empty() {
            return;
        }
        let dir = format!("{root}/{}/", self.loaded_gamefolder);
        if let Some(sv) = self.sv_host.as_mut() {
            sv.fs.add_game_directory(&dir, w2_b045::FS_GAMEDIR_PATH);
        }
        if let Some(cl) = self.cl_host.as_mut() {
            cl.fs.add_game_directory(&dir, w2_b045::FS_GAMEDIR_PATH);
        }
        if let Some(common) = self.common.as_ref() {
            common.fs_add_game_directory(dir.as_bytes(), w2_b045::FS_GAMEDIR_PATH as i32);
        }
    }

    /// Сообщение сиблинга-клиента -> хостовый output (единая консоль на вид).
    fn drain_cl_messages(&mut self) {
        let msgs = match self.cl_host.as_mut() {
            Some(cl) => std::mem::take(&mut cl.messages),
            None => return,
        };
        for m in msgs {
            Self::push_bounded(&mut self.output, m);
        }
    }

    /// ServerInit + RealSvInitHost одной пачкой: состояние забирается и
    /// возвращается вокруг вызова (disjoint borrows полей).
    fn with_sv_state<R>(&mut self, f: impl FnOnce(&mut w2_b070::ServerInit, &mut w2_b070::RealSvInitHost) -> R) -> R {
        if self.ensure_sv_host() {
            self.sync_cvars_to_sv();
            self.sync_cvars_from_sv();
        }
        let mut state = self.sv_state.take().unwrap_or_default();
        let result = {
            let host = self.sv_host.as_mut().expect("sv host constructed by ensure");
            f(&mut state, host)
        };
        self.sv_state = Some(state);
        result
    }

    /// RealClientHost + внешний cls/cl/userinfo_modified одной пачкой.
    /// None — cl-хост не сконструировался (bind UDP упал; note уже записан).
    fn with_cl<R>(&mut self, f: impl FnOnce(&mut w2_b019::RealClientHost, &mut w2_b019::ClientStatic, &mut w2_b019::Client, &mut bool) -> R) -> Option<R> {
        self.ensure_cl_host();
        if self.cl_host.is_none() {
            return None;
        }
        let mut cls = std::mem::take(&mut self.cl_cls);
        let mut cl = std::mem::take(&mut self.cl_cl);
        let mut um = self.cl_userinfo_modified;
        let result = {
            let host = self.cl_host.as_mut().expect("checked is_some");
            f(host, &mut cls, &mut cl, &mut um)
        };
        self.cl_cls = cls;
        self.cl_cl = cl;
        self.cl_userinfo_modified = um;
        Some(result)
    }

    fn make_host(&self) -> CvarConsoleHost {
        CvarConsoleHost {
            cmd_names: Rc::clone(&self.cmd_names),
            pending_msgs: Rc::clone(&self.pending_msgs),
            pending_cmds: Rc::clone(&self.pending_cmds),
        }
    }
    fn push_bounded(v: &mut Vec<String>, s: String) {
        if v.len() > 8192 {
            v.drain(0..4096);
        }
        v.push(s);
    }
    fn note(&mut self, name: &str) {
        Self::push_bounded(&mut self.neutral_log, name.to_string());
    }
    fn step(&mut self, name: &str) -> Result<(), FrameAbort> {
        if self.step_calls.len() > 8192 {
            self.step_calls.drain(0..4096);
        }
        self.step_calls.push(name.to_string());
        Ok(())
    }
    fn flush_pending_msgs(&mut self) {
        let msgs: Vec<String> = self.pending_msgs.borrow_mut().drain(..).collect();
        for m in msgs {
            Self::push_bounded(&mut self.output, m);
        }
    }
    fn flush_pending_cmds(&mut self) {
        let pending: Vec<(String, String)> = self.pending_cmds.borrow_mut().drain(..).collect();
        for (name, desc) in pending {
            self.register_command_real(&name, &desc);
        }
    }
    fn register_command_real(&mut self, name: &str, desc: &str) {
        if !self.cmd_names.borrow().iter().any(|n| n == name) {
            self.cmd_names.borrow_mut().push(name.to_string());
        }
        let cvars = Rc::clone(&self.cvars);
        let cmd_names = Rc::clone(&self.cmd_names);
        let pending_msgs = Rc::clone(&self.pending_msgs);
        let pending_cmds = Rc::clone(&self.pending_cmds);
        let quit_flag = Rc::clone(&self.quit_flag);
        let mk_host = move |cn: &Rc<RefCell<Vec<String>>>, pm: &Rc<RefCell<Vec<String>>>, pc: &Rc<RefCell<Vec<(String, String)>>>| CvarConsoleHost {
            cmd_names: Rc::clone(cn),
            pending_msgs: Rc::clone(pm),
            pending_cmds: Rc::clone(pc),
        };
        let closure: w2_b039::CommandFn = match name {
            "quit" | "exit" => Box::new(move |_s: &mut w2_b039::CmdSystem| quit_flag.set(true)),
            "toggle" => Box::new(move |s: &mut w2_b039::CmdSystem| {
                let a = s.argv_list(); let refs: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().toggle_f(&mut h, &refs);
            }),
            "set" => Box::new(move |s: &mut w2_b039::CmdSystem| {
                let a = s.argv_list(); let refs: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().set_f(&mut h, &refs);
            }),
            "setu" | "setinfo" => Box::new(move |s: &mut w2_b039::CmdSystem| {
                let a = s.argv_list(); let refs: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().setu_f(&mut h, &refs);
            }),
            "setp" => Box::new(move |s: &mut w2_b039::CmdSystem| {
                let a = s.argv_list(); let refs: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().setp_f(&mut h, &refs);
            }),
            "sets" => Box::new(move |s: &mut w2_b039::CmdSystem| {
                let a = s.argv_list(); let refs: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().sets_f(&mut h, &refs);
            }),
            "seta" => Box::new(move |s: &mut w2_b039::CmdSystem| {
                let a = s.argv_list(); let refs: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().seta_f(&mut h, &refs);
            }),
            "setr" => Box::new(move |s: &mut w2_b039::CmdSystem| {
                let a = s.argv_list(); let refs: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().setr_f(&mut h, &refs);
            }),
            "setgl" => Box::new(move |s: &mut w2_b039::CmdSystem| {
                let a = s.argv_list(); let refs: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().setgl_f(&mut h, &refs);
            }),
            "reset" => Box::new(move |s: &mut w2_b039::CmdSystem| {
                let a = s.argv_list(); let refs: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().reset_f(&mut h, &refs);
            }),
            "latch" => Box::new(move |_s: &mut w2_b039::CmdSystem| {
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().latched_f(&mut h);
            }),
            "vidlatch" => Box::new(move |_s: &mut w2_b039::CmdSystem| {
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().latched_video_f(&mut h);
            }),
            "cvarlist" => Box::new(move |s: &mut w2_b039::CmdSystem| {
                let a = s.argv_list(); let refs: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().list_f(&mut h, &refs);
            }),
            "unsetall" => Box::new(move |_s: &mut w2_b039::CmdSystem| {
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().restart_f(&mut h);
            }),
            "@unlink" => Box::new(move |_s: &mut w2_b039::CmdSystem| {
                let mut h = mk_host(&cmd_names, &pending_msgs, &pending_cmds);
                cvars.borrow_mut().unlink_f(&mut h);
            }),
            _ => Box::new(|_s: &mut w2_b039::CmdSystem| {}),
        };
        self.cmds.borrow_mut().add_command_box("Cmd_AddCommand", name, closure, desc, 0);
    }
    fn resolved_root(&self) -> String {
        let raw = match &self.rootdir_hint {
            Some(h) if !h.is_empty() => h.clone(),
            _ => std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        };
        let trimmed = raw.trim_end_matches(['/', '\\']);
        if trimmed.is_empty() { raw } else { trimmed.to_string() }
    }
    fn pump_sdl(&mut self) {
        if !self.sdl_enabled {
            return;
        }
        self.sdlash.run_events(&mut self.sdl, &mut self.sdl_sink);
        self.flush_pending_msgs();
        self.flush_pending_cmds();
        // PLAYER INPUT: сырые SDL-события вторым проходом в тот же
        // RealSdlEvents (queue уже осушена run_events выше — poll даст
        // события, прилетевшие между; основной поток идёт через
        // translate_scancode на Key-событиях очереди ниже). Здесь только
        // закрытие окна; клавиши/мышь — в pump_player_input.
        self.pump_player_input();
    }

    /// PLAYER INPUT: poll сырых SDL-событий -> клавиши/мышь клиенту.
    /// Клавиатура: translate_scancode (w3_b076) -> keys_down хоста
    /// (engine keynums); особые — ESC(27) quit как в C Sys_Quit-пути.
    /// Мышь: MouseMotion -> mouse_dx/dy (клиент применяет на шаге).
    /// Окно: Quit -> quit_flag.
    fn pump_player_input(&mut self) {
        use w3_b076::SdlEvents as _;
        // Снапшот quit до заимствования cl_host.
        let mut close = false;
        let mut events: Vec<w3_b076::SdlEvent> = Vec::new();
        if self.sdl_enabled {
            while let Some(ev) = self.sdl.poll_event() {
                events.push(ev);
            }
        }
        if events.is_empty() {
            return;
        }
        let Some(cl) = self.cl_host.as_mut() else { return };
        for ev in &events {
            use w3_b076::{KeyTranslation, SdlEvent};
            match ev {
                SdlEvent::Quit => close = true,
                SdlEvent::Key { key, down } => {
                    if let KeyTranslation::EngineKey(k) =
                        w3_b076::translate_scancode(key.scancode, false)
                    {
                        if *down {
                            cl.keys_down.insert(k);
                        } else {
                            cl.keys_down.remove(&k);
                        }
                        if k == 27 && *down {
                            close = true; // ESC
                        }
                    }
                }
                SdlEvent::MouseMotion(m) => {
                    cl.mouse_dx += m.xrel;
                    cl.mouse_dy += m.yrel;
                }
                _ => {}
            }
        }
        if close {
            self.quit_flag.set(true);
        }
    }
}

impl HostServices for RealHostServices {
    fn quit_requested(&self) -> bool { self.quit_flag.get() }

    // ---- время / платформа (делегировано) ----
    fn double_time(&mut self) -> f64 { self.start.elapsed().as_secs_f64() }
    fn sleep_ms(&mut self, msec: u32) {
        if msec > 0 {
            // PERF: thread::sleep(1ms) на Linux просыпается через ~1.3-2мс
            // (планировщик), а цикл Host_FrameFilter потом режет кадры по
            // minframetime — итог ~65-70 fps потолок при fps_max 0.
            // Для 1мс делаем spin-wait с yield (как Sys_Sleep в C при
            // sleeptime=1 на высокоточном таймере): точнее и дешевле.
            if msec == 1 {
                let start = std::time::Instant::now();
                while start.elapsed() < Duration::from_millis(1) {
                    std::hint::spin_loop();
                }
            } else {
                std::thread::sleep(Duration::from_millis(msec as u64));
            }
        }
    }
    fn run_platform_events(&mut self) {
        self.run_platform_calls += 1;
        if let Some(budget) = self.frame_budget {
            if self.run_platform_calls >= budget {
                self.quit_flag.set(true);
            }
        }
        self.pump_sdl();
        // RUNTIME TEXT: консоль рисуется ЗДЕСЬ — после pump'а событий и
        // СТРОГО до swap'а в этой же итерации run_platform_events, т.е.
        // draw гарантированно до swap_window_buffers (контекст окна
        // текущ на этом потоке, кадр прошлого client_frame ещё в
        // backbuffer — консоль ложится поверх него). Альтернатива через
        // run_console_engine недоступна: у трейта HostServices такого
        // метода нет, ClientHost::run_console_engine принадлежит шву
        // sibling'а RealClientHost (w2_b019, не редактируется), а
        // client_frame в run_frame идёт ПОСЛЕ этого свапа.
        self.draw_console_frame();
        // RUNTIME WINDOW: свап буферов открытого окна — один раз за вызов
        // run_platform_events (раз за кадр из frame_loop -> run_frame),
        // строго ПОСЛЕ pump'а событий выше.
        if self.window.is_some() {
            self.swap_window_buffers();
        }
    }
    fn send_key_events(&mut self) {
        self.note("send_key_events");
        self.pump_sdl();
    }
    fn rand_tick(&mut self) {
        if !self.rng_seeded {
            self.rng.set_random_seed(0);
            self.rng_seeded = true;
        }
        self.rand_ticks += 1;
        let _ = self.rng.lran1();
    }
    fn env_var(&self, name: &str) -> Option<String> { std::env::var(name).ok() }
    fn detect_rootdir(&self) -> String {
        match &self.rootdir_hint {
            Some(h) if !h.is_empty() => h.clone(),
            _ => std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }
    fn daemonize(&mut self) -> DaemonOutcome {
        self.note("daemonize(neutral:foreground/no-libc)");
        DaemonOutcome::Child
    }
    fn setup_crash_handler(&mut self) { self.note("setup_crash_handler"); }
    fn set_current_directory(&mut self, path: &str) -> bool {
        if path.is_empty() {
            return true;
        }
        self.rootdir_hint = Some(path.to_string());
        std::env::set_current_dir(path).is_ok()
    }
    fn sdl_init(&mut self) -> bool {
        if !self.sdl_enabled {
            return true;
        }
        self.sdl.init(w3_b076::SDL_INIT_EVENTS) == 0
    }

    // ---- шаги кадра (RUNTIME WIRING: client_* -> w2_b019, прочее нейтрально) ----
    fn input_frame(&mut self) -> Result<(), FrameAbort> { self.step("input_frame") }
    fn client_begin(&mut self) -> Result<(), FrameAbort> {
        self.step("client_begin")?;
        if self.with_cl(|h, cls, _cl, um| w2_b019::host_client_begin(h, cls, um)).is_none() {
            self.note("client_begin(cl_host_unavailable)");
        }
        self.drain_cl_messages();
        Ok(())
    }
    fn server_frame(&mut self) -> Result<(), FrameAbort> { self.step("server_frame") }
    fn client_frame(&mut self) -> Result<(), FrameAbort> {
        self.step("client_frame")?;
        // STATE SYNC FIX: host_client_frame's render path (update_screen_engine)
        // gates on RealClientHost::own_cls, while cl_init/host_client_frame set
        // `initialized` on the external cls threaded through with_cl. Sync
        // external->own before the frame and own->external after, so the GL
        // gate and refdef see the same state C's single `cls` would.
        if let Some(cl) = self.cl_host.as_mut() {
            let (cls_snap, cl_snap) = (self.cl_cls.clone(), self.cl_cl.clone());
            cl.sync_external_cls(&cls_snap);
            cl.sync_external_cl(&cl_snap);
        }
        if self.with_cl(|h, cls, cl, _um| w2_b019::host_client_frame(h, cls, cl)).is_none() {
            self.note("client_frame(cl_host_unavailable)");
        }
        if let Some(cl) = self.cl_host.as_mut() {
            // ВНЕШНИЙ cls — источник правды для framecount/initialized:
            // host_client_frame инкрементит именно его (cls.framecount+=1),
            // own_cls при этом stale. Мерджим поля, которые ведёт внешняя
            // сторона, поверх own; остальное (render state) — из own.
            let mut merged = cl.own_cls.clone();
            merged.framecount = self.cl_cls.framecount;
            merged.initialized = self.cl_cls.initialized;
            merged.state = self.cl_cls.state;
            merged.key_dest = self.cl_cls.key_dest;
            self.cl_cls = merged;
            self.cl_cl = cl.own_cl.clone();
            // cl.maxclients/предикт ведёт внешняя сторона кадра.
            self.cl_cl.maxclients = self.cl_cl.maxclients;
        }
        self.drain_cl_messages();
        Ok(())
    }
    fn http_run(&mut self) -> Result<(), FrameAbort> { self.step("http_run") }

    // ---- cvar-значения host.c (делегировано в CvarSystem) ----
    fn host_max_fps(&self) -> f32 {
        self.fps_override.unwrap_or_else(|| self.cvars.borrow().variable_value("fps_max"))
    }
    fn host_framerate(&self) -> f32 { self.cvars.borrow().variable_value("host_framerate") }
    fn host_sleeptime_ms(&self) -> i32 { self.cvars.borrow().variable_integer("sleeptime") }
    fn host_serverstate_cvar(&self) -> i32 { self.cvars.borrow().variable_integer("host_serverstate") }
    fn host_mapdesign_fatal(&self) -> i32 { self.cvars.borrow().variable_integer("host_mapdesign_fatal") }

    // ---- запросы активности (RUNTIME WIRING: флаг интегратора OR сиблинг) ----
    fn sv_active(&self) -> bool {
        self.sv_active_flag || self.sv_state.as_ref().map(|s| s.sv_active()).unwrap_or(false)
    }
    fn cl_active(&self) -> bool {
        self.cl_active_flag || w2_b019::cl_active(&self.cl_cls)
    }
    fn cl_is_in_game(&self) -> bool {
        if self.cl_in_game_flag {
            return true;
        }
        let mc = if self.cl_max_clients_flag != 0 { self.cl_max_clients_flag } else { self.cl_cl.maxclients };
        let dedicated = self.cl_host.as_ref().map(|h| h.dedicated).unwrap_or(self.cl_dedicated_hint);
        w2_b019::cl_is_in_game(&self.cl_cls, dedicated, mc)
    }
    fn cl_is_in_menu(&self) -> bool {
        self.cl_in_menu_flag || w2_b019::cl_is_in_menu(&self.cl_cls)
    }
    fn cl_max_clients(&self) -> i32 {
        if self.cl_max_clients_flag != 0 { self.cl_max_clients_flag } else { self.cl_cl.maxclients }
    }

    // ---- вывод / UI / фатальные ошибки (запись + quit-флаг, без panic) ----
    fn msg(&mut self, text: &str) { Self::push_bounded(&mut self.output, text.to_string()); }
    fn msg_dev(&mut self, _level: i32, text: &str) { Self::push_bounded(&mut self.output, text.to_string()); }
    fn msgbox(&mut self, text: &str) { Self::push_bounded(&mut self.output, format!("MSGBOX:{text}")); }
    fn rcon_print(&mut self, text: &str) { Self::push_bounded(&mut self.output, text.to_string()); }
    fn con_print(&mut self, text: &str) { Self::push_bounded(&mut self.output, text.to_string()); }
    fn log_printf(&mut self, text: &str) { Self::push_bounded(&mut self.log_lines, text.to_string()); }
    fn log_close(&mut self) { self.note("log_close"); }
    fn show_cursor(&mut self, show: bool) { self.cursor_shown = show; self.note("show_cursor"); }
    fn ui_set_active_menu(&mut self, active: bool) { self.ui_menu_active = active; self.note("ui_set_active_menu"); }
    fn key_set_console_dest(&mut self) { self.note("key_set_console_dest"); }
    fn sys_error(&mut self, text: &str) {
        self.last_error = text.to_string();
        Self::push_bounded(&mut self.output, format!("Sys_Error: {text}"));
        self.quit_flag.set(true);
    }
    fn sys_break(&mut self, text: &str) {
        self.last_error = text.to_string();
        Self::push_bounded(&mut self.output, format!("Sys_Break: {text}"));
        self.quit_flag.set(true);
    }
    fn crash_now(&mut self) {
        panic!("Host_Crash_f: deliberate crash requested (C: *(int*)0 = 0xffffffff)");
    }

    // ---- консоль / cmdbuffer / cvar-регистрация (делегировано) ----
    fn sys_input(&mut self) -> Option<String> { self.input_lines.pop_front() }
    fn cbuf_add_text(&mut self, text: &str) { self.cmds.borrow_mut().cbuf_add_text(text); }
    fn cbuf_insert_text(&mut self, text: &str) { self.cmds.borrow_mut().cbuf_insert_text(text); }
    fn cbuf_execute(&mut self) {
        self.cmds.borrow_mut().cbuf_execute();
        self.flush_pending_msgs();
        self.flush_pending_cmds();
    }
    fn cbuf_clear(&mut self) { self.cmds.borrow_mut().cbuf_clear(); }
    fn cmd_execute_string(&mut self, text: &str) {
        {
            let mut cmds = self.cmds.borrow_mut();
            cmds.execute_string(text, w2_b039::CmdSource::Command);
        }
        self.flush_pending_msgs();
        self.flush_pending_cmds();
    }
    fn add_command(&mut self, name: &str, help: &str) { self.register_command_real(name, help); }
    fn remove_command(&mut self, name: &str) {
        self.cmds.borrow_mut().cmd_remove_command(name);
        self.cmd_names.borrow_mut().retain(|n| n != name);
    }
    fn cvar_get(&mut self, name: &str, default: &str, flags: i32, description: &str) {
        {
            let mut host = self.make_host();
            self.cvars.borrow_mut().get(&mut host, name, Some(default), flags, Some(description));
        }
        self.flush_pending_msgs();
        self.flush_pending_cmds();
        self.mirror_cvar_get_to_siblings(name, default, flags);
    }
    fn cvar_full_set(&mut self, name: &str, value: &str, flags: i32) {
        let mut host = self.make_host();
        self.cvars.borrow_mut().full_set(&mut host, name, value, flags);
        self.flush_pending_msgs();
        self.mirror_cvar_full_set_to_siblings(name, value, flags);
    }
    fn cvar_set_float(&mut self, name: &str, value: f32) {
        let mut host = self.make_host();
        self.cvars.borrow_mut().set_float(&mut host, name, value);
        self.flush_pending_msgs();
        self.mirror_cvar_set_float_to_siblings(name, value);
    }
    fn cvar_set_cheat_state(&mut self, restore: bool) {
        let mut host = self.make_host();
        self.cvars.borrow_mut().set_cheat_state(&mut host, restore);
        self.flush_pending_msgs();
    }
    fn cvar_string(&self, name: &str) -> String { self.cvars.borrow().variable_string(name).to_string() }
    fn cvar_value(&self, name: &str) -> f32 { self.cvars.borrow().variable_value(name) }

    // ---- файловая система (делегировано в Filesystem) ----
    fn fs_load_file(&self, path: &str) -> Option<String> {
        if let Some(bytes) = self.fs.load_file(path, false) {
            let mut s = String::from_utf8_lossy(&bytes).into_owned();
            if s.ends_with('\0') {
                s.pop();
            }
            return Some(s);
        }
        // fallback прямого пути (search-пути пустые до FS_Init / абсолютные пути)
        std::fs::read_to_string(path).ok()
    }
    fn fs_default_extension(&self, path: &str, ext: &str) -> String {
        w2_b045::default_extension(path, ext)
    }
    fn fs_search(&self, pattern: &str) -> Vec<String> {
        self.fs.search(pattern, true, false).unwrap_or_default()
    }
    fn fs_file_base(&self, path: &str) -> String { w2_b045::file_base(path) }
    fn fs_file_exists(&self, path: &str) -> bool {
        // RUNTIME WIRING: fallback в уже построенный RealCommonEngine (префикс
        // disk path того же gamedir); лениво common здесь не строится.
        let via_common = match self.common.as_ref() {
            Some(c) => c.fs_get_disk_path(Some(path.as_bytes())).is_some(),
            None => false,
        };
        self.fs.file_exists(path, false) || std::path::Path::new(path).is_file() || via_common
    }
    fn loaded_gamefolder(&self) -> String { self.loaded_gamefolder.clone() }
    fn game_title(&self, folder: &str) -> Option<String> {
        self.games.iter().find(|(f, _)| f.eq_ignore_ascii_case(folder)).map(|(_, t)| t.clone())
    }

    // ---- жизненный цикл (RUNTIME WIRING: sv_* -> w2_b070, cl_* -> w2_b019) ----
    fn sv_shutdown(&mut self, restart: bool) {
        // Композит: шов SvInitHost::sv_shutdown + ServerInit::sv_deactivate_server
        // (тела C SV_Shutdown из sv_main.c в w2_b070 нет — см. SUMMARY).
        self.with_sv_state(|state, host| {
            <w2_b070::RealSvInitHost as w2_b070::SvInitHost>::sv_shutdown(host, restart);
            state.sv_deactivate_server(host);
        });
        self.note("sv_shutdown(w2_b070)");
    }
    fn sv_shutdown_filter(&mut self) { self.note("sv_shutdown_filter"); }
    fn sv_unload_progs(&mut self) {
        self.with_sv_state(|state, host| state.sv_free_game_progs(host));
        self.note("sv_unload_progs(w2_b070)");
    }
    fn sv_force_error(&mut self) {
        self.with_sv_state(|state, host| state.sv_force_error(host));
        self.note("sv_force_error(w2_b070)");
    }
    fn sv_new_game(&mut self, map_name: &str, load_game: bool) -> bool {
        let ok = self.with_sv_state(|state, host| state.sv_new_game(host, map_name, load_game));
        self.note("sv_new_game(w2_b070)");
        ok
    }
    fn sv_start_sound(&mut self, _entity: i32, _channel: u8, _name: &str, _volume: f32, _attenuation: f32, _flags: i32, _pitch: u8) { self.note("sv_start_sound"); }
    fn sv_start_music(&mut self, _curtrack: &str, _looptrack: &str, _position: i64) { self.note("sv_start_music"); }
    fn cl_disconnect(&mut self) {
        let gf = self.loaded_gamefolder.clone();
        if self.with_cl(|h, cls, cl, _um| w2_b019::cl_disconnect(h, cls, cl, &gf, false)).is_none() {
            self.note("cl_disconnect(cl_host_unavailable)");
        }
        self.drain_cl_messages();
        self.note("cl_disconnect(w2_b019)");
    }
    fn cl_drop(&mut self) {
        let gf = self.loaded_gamefolder.clone();
        if self.with_cl(|h, cls, cl, _um| w2_b019::cl_drop(h, cls, cl, &gf)).is_none() {
            self.note("cl_drop(cl_host_unavailable)");
        }
        self.drain_cl_messages();
        self.note("cl_drop(w2_b019)");
    }
    fn cl_clear_edicts(&mut self) {
        if self.with_cl(|h, _cls, _cl, _um| h.clear_edicts()).is_none() {
            self.note("cl_clear_edicts(cl_host_unavailable)");
        }
        self.note("cl_clear_edicts(w2_b019)");
    }
    fn cl_shutdown(&mut self) {
        if self.with_cl(|h, cls, _cl, _um| w2_b019::cl_shutdown(h, cls, false)).is_none() {
            self.note("cl_shutdown(cl_host_unavailable)");
        }
        self.drain_cl_messages();
        self.note("cl_shutdown(w2_b019)");
    }
    fn cl_write_message_history(&mut self) { self.note("cl_write_message_history"); }
    fn mod_clear_all(&mut self, _force: bool) { self.note("mod_clear_all"); }
    fn mod_shutdown(&mut self) { self.note("mod_shutdown"); }
    fn net_shutdown(&mut self) { self.note("net_shutdown"); }
    fn http_shutdown(&mut self) { self.note("http_shutdown"); }
    fn con_clear(&mut self) { self.output.clear(); self.note("con_clear"); }
    fn wcon_clear(&mut self) { self.note("wcon_clear"); }
    fn con_clear_auto_complete(&mut self) { self.note("con_clear_auto_complete"); }
    fn cmd_shutdown(&mut self) { self.cmds.borrow_mut().cmd_shutdown(); }
    fn image_shutdown(&mut self) { self.note("image_shutdown"); }
    fn sound_shutdown(&mut self) { self.note("sound_shutdown"); }
    fn netchan_shutdown(&mut self) {
        // RUNTIME WIRING: реальный NetChan клиента сиблинга сбрасывается,
        // если cl-хост уже построен (лениво ради shutdown не конструируется).
        if let Some(cl) = self.cl_host.as_mut() {
            cl.disconnect_netchan();
        }
        self.note("netchan_shutdown");
    }
    fn fs_shutdown(&mut self) {
        self.fs.clear_search_path();
        if let Some(sv) = self.sv_host.as_mut() { sv.fs.clear_search_path(); }
        if let Some(cl) = self.cl_host.as_mut() { cl.fs.clear_search_path(); }
        self.note("fs_shutdown");
    }
    fn mem_free_pool(&mut self) { self.note("mem_free_pool"); }
    fn sys_destroy_console(&mut self) { self.note("sys_destroy_console"); }
    fn sys_close_log(&mut self) { self.note("sys_close_log"); }
    fn sys_restore_crash_handler(&mut self) { self.note("sys_restore_crash_handler"); }
    fn host_write_config(&mut self) {
        self.config_snapshot = self.cvars.borrow().write_variables();
        self.note("host_write_config(snapshot)");
    }
    fn touch_write_config(&mut self) { self.note("touch_write_config"); }
    fn minimize_window(&mut self) { self.note("minimize_window"); }
    fn mem_print_list(&mut self, _bytes: i64) { self.note("mem_print_list"); }
    fn mem_print_stats(&mut self) { self.note("mem_print_stats"); }
    fn change_game(&mut self, _name: &str) -> bool { self.note("change_game"); false }

    // ---- restart ambient sounds / decals (нейтрально: нет sound/renderer) ----
    fn get_current_static_sounds(&mut self) -> Vec<StaticSound> { self.note("get_current_static_sounds"); Vec::new() }
    fn stop_sound(&mut self, _entnum: i32, _channel: u8, _name: &str) { self.note("stop_sound"); }
    fn stream_current_state(&mut self) -> Option<(String, String, i64)> { self.note("stream_current_state"); None }
    fn entity_of_index(&mut self, entnum: i32) -> i32 { entnum }
    fn create_decal_list(&mut self) -> Vec<DecalEntry> { self.note("create_decal_list"); Vec::new() }
    fn clear_all_decals(&mut self) { self.note("clear_all_decals"); }
    fn entity_model_index(&mut self, _entity_index: i32) -> i32 { 0 }
    fn sv_restore_custom_decal(&mut self, _entry: &DecalEntry) -> bool { false }
    fn decal_index(&mut self, _name: &str) -> i32 { 0 }
    fn sv_create_studio_decal(&mut self, _entry: &DecalEntry, _decal_index: i32, _model_index: i32) { self.note("sv_create_studio_decal"); }
    fn sv_create_decal(&mut self, _entry: &DecalEntry, _decal_index: i32, _model_index: i32) { self.note("sv_create_decal"); }

    // ---- init-хуки (cmd/cvar/fs делегированы, остальные нейтральны) ----
    fn parse_command_line(&mut self) { self.note("parse_command_line"); }
    fn merge_command_line(&mut self) { self.note("merge_command_line"); }
    fn init_log(&mut self) { self.note("init_log"); }
    fn alloc_mempool(&mut self) { self.note("alloc_mempool"); }
    fn base_cmd_init(&mut self) { self.note("base_cmd_init"); }
    fn cmd_init(&mut self) {
        let module = self.module_name.clone();
        self.cmds.borrow_mut().cmd_init(&module);
        // cmd_init очищает список команд сиблинга — зеркало cmd_names синхронизируем
        let names: Vec<String> = self.cmds.borrow().commands().iter().map(|c| c.name.clone()).collect();
        *self.cmd_names.borrow_mut() = names;
    }
    fn cvar_init(&mut self) {
        {
            let mut host = self.make_host();
            self.cvars.borrow_mut().init(&mut host);
        }
        self.flush_pending_msgs();
        self.flush_pending_cmds();
    }
    fn fs_init(&mut self) {
        let root = self.resolved_root();
        let mut fs = w2_b045::Filesystem::with_basedir(&root);
        if !root.is_empty() {
            fs.add_plain_path(&format!("{root}/"), 0);
        }
        self.fs = fs;
        self.note("fs_init");
    }
    fn image_init(&mut self) { self.note("image_init"); }
    fn sound_init(&mut self) { self.note("sound_init"); }
    fn fs_load_game_info(&mut self) {
        // FS GAMEINFO: настоящий парсер W2-B045 (gameinfo.txt/liblist.gam).
        // Если нашёл папку — берём gamefolder/title оттуда; фолбэк ниже
        // (valve/ или первый подкаталог с liblist.gam) — для голых корней.
        let root = self.resolved_root();
        // Сначала настоящий парсер: находит папку с gameinfo/liblist и
        // заполняет GameInfo (title/gamedll/...). Запоминаем результат —
        // title из него приоритетнее фолбэк-эвристики ниже.
        let parsed_title = if !root.is_empty() {
            // Приоритет — явная папка из -game (queued как cbuf "game <dir>",
            // но fs_load_game_info зовётся до cbuf_execute — читаем хинт
            // напрямую из поля, если интегратор его выставил). Иначе —
            // первый кандидат парсера (valve), как C.
            let wanted = if !self.loaded_gamefolder.is_empty() {
                let cand = format!("{root}/{}", self.loaded_gamefolder);
                let mut gi = w2_b045::GameInfo {
                    gamefolder: self.loaded_gamefolder.clone(),
                    ..Default::default()
                };
                if w2_b045::parse_game_info(&cand, &mut gi) {
                    if !gi.game_dll_linux.is_empty() {
                        self.sv_game_dll_hint = gi.game_dll_linux.clone();
                    }
                    if !gi.title.is_empty() {
                        Some((gi.gamefolder.clone(), gi.title.clone()))
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            let mut probe_fs = self.sibling_fs();
            if wanted.is_some() {
                wanted
            } else if w2_b045::load_game_info(&mut probe_fs, &root) {
                let folder = probe_fs.gamedir.clone();
                let mut gi = w2_b045::GameInfo { gamefolder: folder.clone(), ..Default::default() };
                let cand = format!("{root}/{folder}");
                if w2_b045::parse_game_info(&cand, &mut gi) && !gi.title.is_empty() {
                    // game_dll из gameinfo — в sv-хинт (для живого хендшейка).
                    if !gi.game_dll_linux.is_empty() {
                        self.sv_game_dll_hint = gi.game_dll_linux.clone();
                    }
                    Some((folder, gi.title))
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        let mut gf = String::new();
        if !root.is_empty() && std::path::Path::new(&format!("{root}/valve")).is_dir() {
            gf = "valve".to_string();
        } else if !root.is_empty() {
            if let Ok(rd) = std::fs::read_dir(&root) {
                let mut dirs: Vec<String> = rd.flatten()
                    .filter(|e| e.path().is_dir())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect();
                dirs.sort();
                for d in dirs {
                    if std::path::Path::new(&format!("{root}/{d}/liblist.gam")).is_file() {
                        gf = d;
                        break;
                    }
                }
            }
        }
        if gf.is_empty() {
            if let Some((folder, _)) = &parsed_title {
                gf = folder.clone();
            }
        }
        self.loaded_gamefolder = gf.clone();
        if !gf.is_empty() {
            self.fs.add_game_directory(&format!("{root}/{gf}/"), w2_b045::FS_GAMEDIR_PATH);
            if !self.games.iter().any(|(f, _)| f.eq_ignore_ascii_case(&gf)) {
                let title = parsed_title
                    .as_ref()
                    .filter(|(f, _)| f.eq_ignore_ascii_case(&gf))
                    .map(|(_, t)| t.clone())
                    .unwrap_or_else(|| {
                        if gf.eq_ignore_ascii_case("valve") {
                            "Half-Life".to_string()
                        } else {
                            gf.clone()
                        }
                    });
                self.games.push((gf, title));
            }
        }
        // RUNTIME WIRING: common строится именно здесь (root/gamefolder уже
        // известны), тот же gamedir добавляется в FS построенных sv/cl/common.
        self.ensure_common();
        self.sync_fs_to_siblings();
        self.note("fs_load_game_info");
    }
    fn hpak_init(&mut self) { self.note("hpak_init"); }
    fn input_init(&mut self) { self.note("input_init"); }
    fn key_init(&mut self) { self.note("key_init"); }
    fn mod_init(&mut self) { self.note("mod_init"); }
    fn net_init(&mut self) { self.note("net_init"); }
    fn net_init_masters(&mut self) { self.note("net_init_masters"); }
    fn netchan_init(&mut self) { self.note("netchan_init"); }
    fn net_config(&mut self, wants: bool, listens: bool) {
        // RUNTIME WIRING: NET_Config -> SvInitHost::net_config (multiplayer, enable);
        // близкий по имени ClientHost::net_config(allow_remote,nat) не зовём —
        // параметры другие, C-вызов один (см. SUMMARY, mapping table).
        self.with_sv_state(|_state, host| {
            <w2_b070::RealSvInitHost as w2_b070::SvInitHost>::net_config(host, wants, listens);
        });
        self.note("net_config(w2_b070)");
    }
    fn sv_init(&mut self) {
        // RUNTIME WIRING: единого SV_Init в w2_b070 нет (C SV_Init — регистрация
        // cvar в sv_main.c); RealSvInitHost::new регистрирует cvar-подмножество.
        // sv_init = ленивое конструирование пары ServerInit+RealSvInitHost + синк.
        if self.ensure_sv_host() {
            self.sync_cvars_to_sv();
            self.sync_cvars_from_sv();
        } else {
            self.sync_cvars_to_sv();
        }
        self.note("sv_init(w2_b070:RealSvInitHost::new)");
    }
    fn sv_init_game_progs(&mut self) {
        self.with_sv_state(|state, host| state.sv_init_game_progs(host));
        self.note("sv_init_game_progs(w2_b070)");
    }
    fn cl_init(&mut self) {
        // RUNTIME WIRING: w2_b019::cl_init(host, cls, cl) по-настоящему
        // (init_engine + init_local); синк cvar — ПОСЛЕ, чтобы не ломать
        // is_empty-гейт CvarSystem::init сиблинга (см. sync_cvars_to_cl).
        if self.with_cl(|h, cls, cl, _um| w2_b019::cl_init(h, cls, cl)).is_some() {
            self.sync_cvars_to_cl();
            self.sync_cvars_from_cl();
            self.drain_cl_messages();
            self.note("cl_init(w2_b019)");
        } else {
            self.note("cl_init(cl_host_unavailable)");
        }
    }
    fn http_init(&mut self) { self.note("http_init"); }
    fn id_init(&mut self) { self.note("id_init"); }
    fn cscr_load_default_cvars(&mut self, file: &str) { self.note(&format!("cscr_load_default_cvars:{file}")); }
    fn touch_init_config(&mut self) { self.note("touch_init_config"); }
    fn scr_check_startup_vids(&mut self) { self.note("scr_check_startup_vids"); }
    fn sdl_stop_text_input(&mut self) {
        if self.sdl_enabled {
            self.sdl.stop_text_input();
        } else {
            self.note("sdl_stop_text_input");
        }
    }
}

/// Удобная точка входа настоящего запуска: `HostState::new()` +
/// [`RealHostServices::new()`] (rootdir — env `XASH3D_BASEDIR`/cwd, SDL
/// выключен, цикл кадров — до quit-команды/SDL Quit/shutdown) → `host_main`.
/// Возвращает код `host_main` (0 — нормальная остановка, 1 — фатальный init).
pub fn run_host_main(args: HostMainArgs) -> i32 {
    let mut svc = RealHostServices::new();
    if let Some(rodir) = &args.init.rodir_arg {
        if svc.rootdir_hint.is_none() {
            svc.rootdir_hint = Some(rodir.clone());
        }
    }
    svc.module_name = args.init.progname.strip_prefix('#').unwrap_or(&args.init.progname).to_string();
    run_host_main_with_services(args, &mut svc)
}

/// Тот же запуск, но с заранее настроенным [`RealHostServices`] (rootdir
/// подсказка, бюджет кадров для тестов/headless-прогонов, SDL-флаг, игры).
pub fn run_host_main_with_services(args: HostMainArgs, svc: &mut RealHostServices) -> i32 {
    let mut host = HostState::new();
    host.host_main(svc, &args)
}

/// Headless convenience: тот же запуск, что [`run_host_main`]
/// (RealHostServices по умолчанию с выключенным SDL — окно не создаётся).
pub fn run_engine_headless(args: HostMainArgs) -> i32 {
    run_host_main(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, VecDeque};

    /// Мок сервисов: пишет лог вызовов, отдаёт настраиваемые значения.
    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        max_fps: f32,
        framerate: f32,
        sleeptime: i32,
        serverstate: i32,
        mapdesign_fatal: i32,
        sv_active: bool,
        cl_active: bool,
        cl_in_game: bool,
        cl_in_menu: bool,
        max_clients: i32,
        times: VecDeque<f64>,
        inputs: VecDeque<String>,
        files: HashMap<String, String>,
        search_results: Vec<String>,
        sounds: Vec<StaticSound>,
        stream: Option<(String, String, i64)>,
        decals: Vec<DecalEntry>,
        custom_decal_names: Vec<String>,
        games: HashMap<String, String>,
        cvar_strings: HashMap<String, String>,
        cvar_values: HashMap<String, f32>,
        loaded_gamefolder: String,
        rootdir_detected: String,
        abort_at: Option<&'static str>,
        server_frame_count: u32,
        panic_after: u32,
        changed_game: Vec<String>,
    }

    impl Mock {
        fn log(&mut self, s: impl Into<String>) {
            self.calls.push(s.into());
        }
        fn step(&mut self, name: &'static str) -> Result<(), FrameAbort> {
            self.log(name);
            if self.abort_at == Some(name) {
                Err(FrameAbort)
            } else {
                Ok(())
            }
        }
        fn has(&self, s: &str) -> bool {
            self.calls.iter().any(|c| c == s)
        }
        fn count(&self, s: &str) -> usize {
            self.calls.iter().filter(|c| *c == s).count()
        }
    }

    impl HostServices for Mock {
        fn double_time(&mut self) -> f64 {
            self.times.pop_front().unwrap_or(0.0)
        }
        fn sleep_ms(&mut self, msec: u32) {
            self.log(format!("sleep:{msec}"));
        }
        fn run_platform_events(&mut self) {
            self.log("run_events");
        }
        fn send_key_events(&mut self) {
            self.log("send_key_events");
        }
        fn rand_tick(&mut self) {
            self.log("rand");
        }
        fn detect_rootdir(&self) -> String {
            self.rootdir_detected.clone()
        }
        fn setup_crash_handler(&mut self) {
            self.log("setup_crash_handler");
        }
        fn sdl_init(&mut self) -> bool {
            self.log("sdl_init");
            true
        }
        fn input_frame(&mut self) -> Result<(), FrameAbort> {
            self.step("input_frame")
        }
        fn client_begin(&mut self) -> Result<(), FrameAbort> {
            self.step("client_begin")
        }
        fn server_frame(&mut self) -> Result<(), FrameAbort> {
            self.server_frame_count += 1;
            if self.panic_after > 0 && self.server_frame_count > self.panic_after {
                panic!("STOP_LOOP");
            }
            self.step("server_frame")
        }
        fn client_frame(&mut self) -> Result<(), FrameAbort> {
            self.step("client_frame")
        }
        fn http_run(&mut self) -> Result<(), FrameAbort> {
            self.step("http_run")
        }
        fn host_max_fps(&self) -> f32 {
            self.max_fps
        }
        fn host_framerate(&self) -> f32 {
            self.framerate
        }
        fn host_sleeptime_ms(&self) -> i32 {
            self.sleeptime
        }
        fn host_serverstate_cvar(&self) -> i32 {
            self.serverstate
        }
        fn host_mapdesign_fatal(&self) -> i32 {
            self.mapdesign_fatal
        }
        fn sv_active(&self) -> bool {
            self.sv_active
        }
        fn cl_active(&self) -> bool {
            self.cl_active
        }
        fn cl_is_in_game(&self) -> bool {
            self.cl_in_game
        }
        fn cl_is_in_menu(&self) -> bool {
            self.cl_in_menu
        }
        fn cl_max_clients(&self) -> i32 {
            self.max_clients
        }
        fn msg(&mut self, t: &str) {
            self.log(format!("msg:{t}"));
        }
        fn msg_dev(&mut self, lvl: i32, t: &str) {
            self.log(format!("msgdev{lvl}:{t}"));
        }
        fn msgbox(&mut self, t: &str) {
            self.log(format!("msgbox:{t}"));
        }
        fn rcon_print(&mut self, t: &str) {
            self.log(format!("rcon:{t}"));
        }
        fn con_print(&mut self, t: &str) {
            self.log(format!("con:{t}"));
        }
        fn log_printf(&mut self, t: &str) {
            self.log(format!("log_printf:{t}"));
        }
        fn log_close(&mut self) {
            self.log("log_close");
        }
        fn show_cursor(&mut self, show: bool) {
            self.log(format!("show_cursor:{show}"));
        }
        fn ui_set_active_menu(&mut self, a: bool) {
            self.log(format!("ui_menu:{a}"));
        }
        fn key_set_console_dest(&mut self) {
            self.log("key_dest_console");
        }
        fn sys_error(&mut self, t: &str) {
            self.log(format!("sys_error:{t}"));
        }
        fn sys_break(&mut self, t: &str) {
            self.log(format!("sys_break:{t}"));
        }
        fn sys_input(&mut self) -> Option<String> {
            self.log("sys_input");
            self.inputs.pop_front()
        }
        fn cbuf_add_text(&mut self, t: &str) {
            self.log(format!("cbuf_add:{t}"));
        }
        fn cbuf_insert_text(&mut self, t: &str) {
            self.log(format!("cbuf_insert:{t}"));
        }
        fn cbuf_execute(&mut self) {
            self.log("cbuf_execute");
        }
        fn cbuf_clear(&mut self) {
            self.log("cbuf_clear");
        }
        fn cmd_execute_string(&mut self, t: &str) {
            self.log(format!("cmd_exec_str:{t}"));
        }
        fn add_command(&mut self, n: &str, _h: &str) {
            self.log(format!("add_cmd:{n}"));
        }
        fn remove_command(&mut self, n: &str) {
            self.log(format!("rm_cmd:{n}"));
        }
        fn cvar_get(&mut self, n: &str, d: &str, f: i32, _h: &str) {
            self.log(format!("cvar_get:{n}={d}/{f}"));
        }
        fn cvar_full_set(&mut self, n: &str, v: &str, f: i32) {
            self.log(format!("cvar_full_set:{n}={v}/{f}"));
        }
        fn cvar_set_float(&mut self, n: &str, v: f32) {
            self.log(format!("cvar_set_float:{n}={v}"));
        }
        fn cvar_set_cheat_state(&mut self, r: bool) {
            self.log(format!("cvar_cheat_state:{r}"));
        }
        fn cvar_string(&self, n: &str) -> String {
            self.cvar_strings.get(n).cloned().unwrap_or_default()
        }
        fn cvar_value(&self, n: &str) -> f32 {
            self.cvar_values.get(n).copied().unwrap_or(0.0)
        }
        fn fs_load_file(&self, p: &str) -> Option<String> {
            self.files.get(p).cloned()
        }
        fn fs_search(&self, _p: &str) -> Vec<String> {
            self.search_results.clone()
        }
        fn loaded_gamefolder(&self) -> String {
            self.loaded_gamefolder.clone()
        }
        fn game_title(&self, folder: &str) -> Option<String> {
            self.games
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(folder))
                .map(|(_, v)| v.clone())
        }
        fn sv_shutdown(&mut self, r: bool) {
            self.log(format!("sv_shutdown:{r}"));
        }
        fn sv_shutdown_filter(&mut self) {
            self.log("sv_shutdown_filter");
        }
        fn sv_unload_progs(&mut self) {
            self.log("sv_unload_progs");
        }
        fn sv_force_error(&mut self) {
            self.log("sv_force_error");
        }
        fn sv_new_game(&mut self, m: &str, l: bool) -> bool {
            self.log(format!("sv_new_game:{m}:{l}"));
            true
        }
        fn sv_start_sound(&mut self, e: i32, c: u8, n: &str, v: f32, a: f32, fl: i32, p: u8) {
            self.log(format!("sv_start_sound:{e}:{c}:{n}:{v}:{a}:{fl}:{p}"));
        }
        fn sv_start_music(&mut self, c: &str, l: &str, pos: i64) {
            self.log(format!("sv_start_music:{c}:{l}:{pos}"));
        }
        fn cl_disconnect(&mut self) {
            self.log("cl_disconnect");
        }
        fn cl_drop(&mut self) {
            self.log("cl_drop");
        }
        fn cl_clear_edicts(&mut self) {
            self.log("cl_clear_edicts");
        }
        fn cl_shutdown(&mut self) {
            self.log("cl_shutdown");
        }
        fn cl_write_message_history(&mut self) {
            self.log("cl_write_history");
        }
        fn mod_clear_all(&mut self, f: bool) {
            self.log(format!("mod_clear_all:{f}"));
        }
        fn mod_shutdown(&mut self) {
            self.log("mod_shutdown");
        }
        fn net_shutdown(&mut self) {
            self.log("net_shutdown");
        }
        fn http_shutdown(&mut self) {
            self.log("http_shutdown");
        }
        fn con_clear(&mut self) {
            self.log("con_clear");
        }
        fn wcon_clear(&mut self) {
            self.log("wcon_clear");
        }
        fn con_clear_auto_complete(&mut self) {
            self.log("con_clear_auto_complete");
        }
        fn cmd_shutdown(&mut self) {
            self.log("cmd_shutdown");
        }
        fn image_shutdown(&mut self) {
            self.log("image_shutdown");
        }
        fn sound_shutdown(&mut self) {
            self.log("sound_shutdown");
        }
        fn netchan_shutdown(&mut self) {
            self.log("netchan_shutdown");
        }
        fn fs_shutdown(&mut self) {
            self.log("fs_shutdown");
        }
        fn mem_free_pool(&mut self) {
            self.log("mem_free_pool");
        }
        fn sys_destroy_console(&mut self) {
            self.log("sys_destroy_console");
        }
        fn sys_close_log(&mut self) {
            self.log("sys_close_log");
        }
        fn sys_restore_crash_handler(&mut self) {
            self.log("sys_restore_crash_handler");
        }
        fn host_write_config(&mut self) {
            self.log("host_write_config");
        }
        fn touch_write_config(&mut self) {
            self.log("touch_write_config");
        }
        fn minimize_window(&mut self) {
            self.log("minimize_window");
        }
        fn mem_print_list(&mut self, b: i64) {
            self.log(format!("mem_print_list:{b}"));
        }
        fn mem_print_stats(&mut self) {
            self.log("mem_print_stats");
        }
        fn change_game(&mut self, n: &str) -> bool {
            self.changed_game.push(n.to_string());
            self.log(format!("change_game:{n}"));
            true
        }
        fn get_current_static_sounds(&mut self) -> Vec<StaticSound> {
            self.sounds.clone()
        }
        fn stop_sound(&mut self, e: i32, c: u8, n: &str) {
            self.log(format!("stop_sound:{e}:{c}:{n}"));
        }
        fn stream_current_state(&mut self) -> Option<(String, String, i64)> {
            self.stream.clone()
        }
        fn create_decal_list(&mut self) -> Vec<DecalEntry> {
            self.decals.clone()
        }
        fn clear_all_decals(&mut self) {
            self.log("clear_all_decals");
        }
        fn entity_model_index(&mut self, e: i32) -> i32 {
            e * 10
        }
        fn sv_restore_custom_decal(&mut self, e: &DecalEntry) -> bool {
            self.log(format!("restore_custom:{}", e.name));
            self.custom_decal_names.iter().any(|n| n == &e.name)
        }
        fn decal_index(&mut self, n: &str) -> i32 {
            n.len() as i32
        }
        fn sv_create_studio_decal(&mut self, e: &DecalEntry, d: i32, m: i32) {
            self.log(format!("studio_decal:{}:{d}:{m}", e.name));
        }
        fn sv_create_decal(&mut self, e: &DecalEntry, d: i32, m: i32) {
            self.log(format!("bsp_decal:{}:{d}:{m}", e.name));
        }
        fn parse_command_line(&mut self) {
            self.log("parse_command_line");
        }
        fn merge_command_line(&mut self) {
            self.log("merge_command_line");
        }
        fn init_log(&mut self) {
            self.log("init_log");
        }
        fn alloc_mempool(&mut self) {
            self.log("alloc_mempool");
        }
        fn base_cmd_init(&mut self) {
            self.log("base_cmd_init");
        }
        fn cmd_init(&mut self) {
            self.log("cmd_init");
        }
        fn cvar_init(&mut self) {
            self.log("cvar_init");
        }
        fn fs_init(&mut self) {
            self.log("fs_init");
        }
        fn image_init(&mut self) {
            self.log("image_init");
        }
        fn sound_init(&mut self) {
            self.log("sound_init");
        }
        fn fs_load_game_info(&mut self) {
            self.log("fs_load_game_info");
        }
        fn hpak_init(&mut self) {
            self.log("hpak_init");
        }
        fn input_init(&mut self) {
            self.log("input_init");
        }
        fn key_init(&mut self) {
            self.log("key_init");
        }
        fn mod_init(&mut self) {
            self.log("mod_init");
        }
        fn net_init(&mut self) {
            self.log("net_init");
        }
        fn net_init_masters(&mut self) {
            self.log("net_init_masters");
        }
        fn netchan_init(&mut self) {
            self.log("netchan_init");
        }
        fn net_config(&mut self, a: bool, b: bool) {
            self.log(format!("net_config:{a}:{b}"));
        }
        fn sv_init(&mut self) {
            self.log("sv_init");
        }
        fn sv_init_game_progs(&mut self) {
            self.log("sv_init_game_progs");
        }
        fn cl_init(&mut self) {
            self.log("cl_init");
        }
        fn http_init(&mut self) {
            self.log("http_init");
        }
        fn id_init(&mut self) {
            self.log("id_init");
        }
        fn cscr_load_default_cvars(&mut self, f: &str) {
            self.log(format!("cscr:{f}"));
        }
        fn touch_init_config(&mut self) {
            self.log("touch_init_config");
        }
        fn scr_check_startup_vids(&mut self) {
            self.log("scr_check_startup_vids");
        }
        fn sdl_stop_text_input(&mut self) {
            self.log("sdl_stop_text_input");
        }
    }

    fn state_with(instance: HostInstance) -> HostState {
        let mut h = HostState::new();
        h.instance = instance;
        h
    }

    #[test]
    fn bound_matches_c_macro_including_nan() {
        assert_eq!(bound(15.0, 72.0, 500.0), 72.0);
        assert_eq!(bound(15.0, 1.0, 500.0), 15.0);
        assert_eq!(bound(15.0, 10000.0, 500.0), 500.0);
        // C: boundmax(NaN, high): NaN < high ложно → high; boundmin → high.
        assert_eq!(bound(15.0, f64::NAN, 500.0), 500.0);
        assert_eq!(bound(MIN_FRAMETIME, 5.0, MAX_FRAMETIME), 0.1);
    }

    #[test]
    fn compare_file_time_basic() {
        assert_eq!(compare_file_time(1, 2), -1);
        assert_eq!(compare_file_time(2, 2), 0);
        assert_eq!(compare_file_time(3, 2), 1);
    }

    #[test]
    fn filter_time_fps_reject_accumulates_debt() {
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.max_fps = 72.0; // minframetime = 1/72 ≈ 0.01389
        assert!(!h.filter_time(&mut m, 0.001));
        // C: Host_FilterTime(float time), host.realtime — double: 0.001f32, расширенный в f64
        // (0.0010000000474974513), а не f64-литерал 0.001.
        assert_eq!(h.realtime, 0.001f32 as f64);
        assert_eq!(h.frametime, 0.0, "на reject frametime не трогается");
        assert_eq!(h.filter_oldtime, 0.0, "на reject oldtime не обновляется");
        // долг накапливается: 0.001f32 + 0.02f32 ≈ 0.021 > 1/72 → кадр проходит
        assert!(h.filter_time(&mut m, 0.02));
        let accumulated = 0.001f32 as f64 + 0.02f32 as f64;
        assert_eq!(h.realtime, accumulated);
        assert_eq!(h.frametime, accumulated);
        assert_eq!(h.realframetime, accumulated);
        assert_eq!(h.filter_oldtime, h.realtime);
    }

    #[test]
    fn filter_time_clamps_fps_and_frametime() {
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.max_fps = 10000.0; // clamp до MAX_FPS=500 → minframetime 0.002
        assert!(!h.filter_time(&mut m, 0.001));
        assert!(h.filter_time(&mut m, 0.002)); // суммарно 0.003 >= 0.002

        let mut h2 = HostState::new();
        let mut m2 = Mock::default();
        m2.max_fps = 0.0; // fps filter выключен
        assert!(h2.filter_time(&mut m2, 5.0));
        assert_eq!(h2.frametime, MAX_FRAMETIME);
        assert_eq!(h2.realframetime, MAX_FRAMETIME);
    }

    #[test]
    fn filter_time_framerate_local_game_quirks() {
        let mut h = state_with(HostInstance::Normal);
        let mut m = Mock::default();
        m.max_fps = 0.0;
        m.cl_active = true;
        m.sv_active = true;
        m.max_clients = 1;
        m.framerate = 30.0; // > 1 → 1/30
        assert!(h.filter_time(&mut m, 0.016));
        // C: fps (float) = host_framerate->value; 1.0f/fps — float-деление, потом в double frametime.
        assert_eq!(h.frametime, (1.0f32 / 30.0f32) as f64);
        // realframetime присвоен ДО framerate-ветки: bound от double-разности, где время — float 0.016f32.
        assert_eq!(h.realframetime, 0.016f32 as f64, "realframetime всегда clamped delta");

        m.framerate = 0.5; // <= 1 → берётся КАК ЕСТЬ (0.5с > MAX_FRAMETIME, без clamp!)
        assert!(h.filter_time(&mut m, 0.016));
        assert_eq!(h.frametime, 0.5);

        m.framerate = 2.0; // → 0.5 тоже
        assert!(h.filter_time(&mut m, 0.016));
        assert_eq!(h.frametime, 0.5);

        // не локальная игра: framerate игнорируется, применяется bound
        // (дельта double-realtime минус предыдущий double-realtime от float-приростов 0.016f32)
        m.cl_active = false;
        assert!(h.filter_time(&mut m, 0.016));
        assert!((h.frametime - 0.016f32 as f64).abs() < 1e-12);
    }

    #[test]
    fn frame_sequence_normal_and_dedicated() {
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Frame;
        let mut m = Mock::default();
        m.sleeptime = 1;
        m.inputs.push_back("hello\n".to_string());
        assert_eq!(h.frame(&mut m, 0.01), FrameOutcome::Completed);
        assert_eq!(h.framecount, 1);
        assert_eq!(
            m.calls,
            vec![
                "sleep:1",
                "rand",
                "send_key_events",
                "input_frame",
                "client_begin",
                "sys_input",
                "cbuf_add:hello\n",
                "cbuf_execute",
                "sys_input",
                "server_frame",
                "client_frame",
                "http_run",
            ]
        );

        let mut hd = state_with(HostInstance::Dedicated);
        hd.state = HostRunState::Frame;
        let mut md = Mock::default();
        md.sleeptime = 1;
        assert_eq!(hd.frame(&mut md, 0.01), FrameOutcome::Completed);
        assert!(!md.has("client_begin"));
        assert!(!md.has("client_frame"));
        assert!(md.has("server_frame") && md.has("http_run"));
    }

    #[test]
    fn frame_filtered_and_aborted() {
        let mut h = state_with(HostInstance::Normal);
        let mut m = Mock::default();
        m.max_fps = 72.0;
        m.sleeptime = 1;
        assert_eq!(h.frame(&mut m, 0.001), FrameOutcome::FilteredOut);
        assert_eq!(m.calls, vec!["sleep:1"], "только autosleep, дальше ни одного шага");
        assert_eq!(h.framecount, 0);

        let mut h2 = state_with(HostInstance::Normal);
        let mut m2 = Mock::default();
        m2.abort_at = Some("input_frame");
        assert_eq!(h2.frame(&mut m2, 0.01), FrameOutcome::Aborted);
        assert!(!m2.has("server_frame"));
        assert_eq!(h2.framecount, 0, "framecount не инкрементируется при аборте");
    }

    #[test]
    fn run_frame_deltas_and_zero_clock_quirk() {
        let mut h = state_with(HostInstance::Normal);
        let mut m = Mock::default();
        m.times = [100.0, 100.05, 100.09].into_iter().collect();
        h.run_frame(&mut m); // old=100.0 (init), new=100.05 → dt 0.05
        assert!((h.realtime - 0.05).abs() < 1e-9);
        h.run_frame(&mut m); // new=100.09 → dt 0.04
        assert!((h.realtime - 0.09).abs() < 1e-9);

        // Квирк C `if (!oldtime)`: пока часы ровно 0.0, oldtime переинициализируется,
        // и первое ненулевое дельта-время теряется.
        let mut h2 = HostState::new();
        let mut m2 = Mock::default();
        m2.times = [0.0, 0.0, 0.02, 0.05].into_iter().collect();
        h2.run_frame(&mut m2); // old=0.0, new=0.0 → dt=0; run_oldtime остаётся 0.0
        h2.run_frame(&mut m2); // old снова 0 → old=0.02; new=0.05 → dt=0.03
        assert!((h2.realtime - 0.03).abs() < 1e-9);
    }

    #[test]
    fn frame_loop_stops_on_flags() {
        let mut h = HostState::new();
        h.crashed = true;
        let mut m = Mock::default();
        assert_eq!(h.frame_loop(&mut m), 0);

        let mut h2 = HostState::new();
        h2.shutdown_issued = true;
        let mut m2 = Mock::default();
        assert_eq!(h2.frame_loop(&mut m2), 0);
    }

    #[test]
    fn autosleep_branches() {
        // dedicated: sleeptime как есть
        let mut h = state_with(HostInstance::Dedicated);
        let mut m = Mock::default();
        m.sleeptime = 3;
        h.autosleep(&mut m);
        assert_eq!(m.calls, vec!["sleep:3"]);

        // normal + Frame: sleeptime
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Frame;
        let mut m = Mock::default();
        m.sleeptime = 3;
        h.autosleep(&mut m);
        assert_eq!(m.calls, vec!["sleep:3"]);

        // NOFOCUS + listenserver в игре: sleeptime
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::NoFocus;
        let mut m = Mock::default();
        m.sleeptime = 3;
        m.serverstate = 1;
        m.cl_in_game = true;
        h.autosleep(&mut m);
        assert_eq!(m.calls, vec!["sleep:3"]);

        // NOFOCUS без игры: 20
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::NoFocus;
        let mut m = Mock::default();
        m.sleeptime = 3;
        m.serverstate = 1;
        m.cl_in_game = false;
        h.autosleep(&mut m);
        assert_eq!(m.calls, vec!["sleep:20"]);

        // SLEEP: 20
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Sleep;
        let mut m = Mock::default();
        m.sleeptime = 3;
        h.autosleep(&mut m);
        assert_eq!(m.calls, vec!["sleep:20"]);
    }

    #[test]
    fn host_error_full_path_and_multi_error() {
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Frame;
        h.framecount = 5;
        h.mouse_visible = true;
        let mut m = Mock::default();
        let out = h.host_error(&mut m, "boom");
        assert_eq!(out, HostErrorOutcome::AbortRequested);
        assert!(m.has("show_cursor:false"));
        assert!(!h.mouse_visible);
        assert!(m.has("cl_write_history"));
        assert!(m.has("msgbox:boom"), "developer=0 → MSGBOX");
        assert!(m.has("cbuf_clear"));
        assert!(m.has("sv_shutdown:false"));
        assert!(m.has("cl_drop"));
        assert!(m.has("mod_clear_all:false"));
        assert_eq!(h.finalmsg, "Server crashed: boom");
        assert_eq!(h.errorframe, 5);
        assert!(!h.error_recursive);
        let shutdowns = m.count("sv_shutdown:false");

        // второй вызов в том же кадре: MultiError через sys_error с hosterror2
        let out2 = h.host_error(&mut m, "again");
        assert_eq!(out2, HostErrorOutcome::Fatal);
        assert!(m.has("sys_error:Host_MultiError: boom"));
        assert_eq!(m.count("sv_shutdown:false"), shutdowns, "повторный shutdown не вызывается");
    }

    #[test]
    fn host_error_early_paths() {
        // framecount < 3 → InitError, без shutdown-процедур
        let mut h = HostState::new();
        h.framecount = 2;
        let mut m = Mock::default();
        assert_eq!(h.host_error(&mut m, "early"), HostErrorOutcome::Fatal);
        assert!(m.has("sys_error:Host_InitError: early"));
        assert!(!m.has("sv_shutdown:false"));

        // state == Shutdown → Suppressed после сообщения
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Shutdown;
        h.framecount = 9;
        let mut m = Mock::default();
        assert_eq!(h.host_error(&mut m, "late"), HostErrorOutcome::Suppressed);
        assert!(m.has("msgbox:late"));
        assert!(!m.has("sv_shutdown:false"));

        // developer > 0: UI menu off + key console + красное сообщение, без msgbox
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Frame;
        h.framecount = 9;
        h.developer = 1;
        let mut m = Mock::default();
        assert_eq!(h.host_error(&mut m, "dev"), HostErrorOutcome::AbortRequested);
        assert!(m.has("ui_menu:false"));
        assert!(m.has("key_dest_console"));
        assert!(m.has("msg:^1Host_Error: ^7dev"));
        assert!(!m.has("msgbox:dev"));

        // recursive уже true → RecursiveError + sys_error(current)
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Frame;
        h.framecount = 9;
        h.error_recursive = true;
        h.hosterror2 = "first".to_string();
        let mut m = Mock::default();
        assert_eq!(h.host_error(&mut m, "second"), HostErrorOutcome::Fatal);
        assert!(m.has("msg:Host_RecursiveError: first"));
        assert!(m.has("sys_error:second"));
        assert!(!m.has("sv_shutdown:false"));
    }

    #[test]
    fn end_game_paths() {
        // активный сервер: только finalmsg + SV_Shutdown
        let mut h = state_with(HostInstance::Normal);
        h.framecount = 5;
        let mut m = Mock::default();
        m.sv_active = true;
        assert_eq!(h.end_game(&mut m, "map ended"), EndGameOutcome::ServerShutdown);
        assert_eq!(h.finalmsg, "Host_EndGame: map ended");
        assert!(m.has("sv_shutdown:false"));
        assert!(!m.has("cl_disconnect"));

        // обычный путь: shutdown+disconnect+clear_edicts+mod_clear_all(true)+abort
        let mut h = state_with(HostInstance::Normal);
        h.framecount = 5;
        let mut m = Mock::default();
        assert_eq!(h.end_game(&mut m, "bye"), EndGameOutcome::Aborted);
        assert!(m.has("cl_disconnect") && m.has("cl_clear_edicts") && m.has("mod_clear_all:true"));

        // dedicated без сервера: Sys_Break (Fatal), disconnect не вызывается
        let mut h = state_with(HostInstance::Dedicated);
        h.framecount = 5;
        let mut m = Mock::default();
        assert_eq!(h.end_game(&mut m, "die"), EndGameOutcome::Fatal);
        assert!(m.has("sys_break:Host_EndGame: die\n"));
        assert!(!m.has("cl_disconnect"));
    }

    #[test]
    fn shutdown_normal_errfatal_and_idempotent() {
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Frame;
        let mut m = Mock::default();
        h.shutdown(&mut m);
        assert_eq!(h.state, HostRunState::Shutdown);
        assert_eq!(h.finalmsg, "Server shutdown");
        assert!(m.has("cvar_cheat_state:true"));
        assert!(m.has("host_write_config") && m.has("touch_write_config"));
        assert!(!h.skip_configs);
        for call in [
            "log_printf:Server shutdown\n",
            "log_close",
            "sv_shutdown:false",
            "sv_shutdown_filter",
            "sv_unload_progs",
            "cl_shutdown",
            "mod_shutdown",
            "net_shutdown",
            "http_shutdown",
            "con_clear_auto_complete",
            "cmd_shutdown",
            "image_shutdown",
            "sound_shutdown",
            "netchan_shutdown",
            "fs_shutdown",
            "mem_free_pool",
            "sys_destroy_console",
            "sys_close_log",
            "sys_restore_crash_handler",
        ] {
            assert!(m.has(call), "missing {call}");
        }
        let n = m.calls.len();
        h.shutdown(&mut m); // идемпотентно
        assert_eq!(m.calls.len(), n);

        // ErrFatal: состояние НЕ перезаписывается, конфиг не пишется, warn для не-dedicated
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::ErrFatal;
        let mut m = Mock::default();
        h.shutdown(&mut m);
        assert_eq!(h.state, HostRunState::ErrFatal);
        assert!(!m.has("host_write_config"));
        assert!(m.has("msgdev2:Not shutting down normally (3), skipping config save!\n"));
        assert_eq!(h.finalmsg, "Server shutdown");

        // change_game=true: finalmsg не перезаписывается
        let mut h = state_with(HostInstance::Dedicated);
        h.state = HostRunState::Frame;
        h.change_game = true;
        h.finalmsg = "change game to 'x'".to_string();
        let mut m = Mock::default();
        h.shutdown(&mut m);
        assert_eq!(h.finalmsg, "change game to 'x'");
        assert!(!m.has("host_write_config"), "dedicated не пишет конфиг");

        // Init → Shutdown без warn? warn есть (не-dedicated), состояние меняется
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Init;
        let mut m = Mock::default();
        h.shutdown(&mut m);
        assert_eq!(h.state, HostRunState::Shutdown);
        assert!(m.has("msgdev2:Not shutting down normally (0), skipping config save!\n"));
    }

    #[test]
    fn shutdown_server_only_when_active() {
        let mut h = HostState::new();
        let mut m = Mock::default();
        h.shutdown_server(&mut m);
        assert!(m.calls.is_empty());
        assert_eq!(h.finalmsg, "");

        let mut m2 = Mock::default();
        m2.sv_active = true;
        h.shutdown_server(&mut m2);
        assert_eq!(h.finalmsg, "Server was killed");
        assert!(m2.has("log_printf:Server shutdown\n") && m2.has("log_close") && m2.has("sv_shutdown:false"));
    }

    #[test]
    fn register_decal_slots_and_overflow() {
        let mut h = HostState::new();
        let mut m = Mock::default();
        assert!(!h.register_decal(&mut m, ""));
        assert!(h.register_decal(&mut m, "decals/{name.wad}".replace("{name", "blood1").as_str()));
        // первый декл — в слоте 1 (слот 0 никогда не используется)
        assert_eq!(h.draw_decals[0], "");
        assert_eq!(h.draw_decals[1], "blood1");
        assert_eq!(h.num_decals, 1);
        // дубль case-insensitive, с другим путём/расширением — уже зарегистрирован
        assert!(h.register_decal(&mut m, "other/BLOOD1.tga"));
        assert_eq!(h.num_decals, 1);

        // заполнение: доступно 511 слотов (1..512), дальше D_ERROR + false
        let mut h = HostState::new();
        let mut m = Mock::default();
        let mut ok = 0;
        for i in 0..600 {
            if h.register_decal(&mut m, &format!("d{i}.wad")) {
                ok += 1;
            } else {
                break;
            }
        }
        assert_eq!(ok, MAX_DECALS - 1);
        assert_eq!(h.num_decals, (MAX_DECALS - 1) as i32);
        assert!(m.has("msgdev3:Host_RegisterDecal: MAX_DECALS limit exceeded\n"));
    }

    #[test]
    fn init_decals_registers_search_results() {
        let mut h = HostState::new();
        h.draw_decals[3] = "stale".to_string();
        h.num_decals = 99;
        let mut m = Mock::default();
        m.search_results = vec!["decals.wad/a.wad".into(), "decals.wad/b.wad".into()];
        h.init_decals(&mut m);
        assert_eq!(h.num_decals, 2);
        assert_eq!(h.draw_decals[3], "");
        assert!(m.has("msgdev5:InitDecals: 2 decals\n"));
    }

    #[test]
    fn restart_ambient_sounds_filters_and_restarts() {
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.sounds.push(StaticSound {
            name: "loop.wav".into(),
            entnum: 7,
            looping: true,
            channel: 6,
            pitch: 100,
            volume: 0.8,
            attenuation: 0.5,
        });
        m.sounds.push(StaticSound {
            name: "once.wav".into(),
            entnum: 8,
            looping: false,
            channel: 1,
            pitch: 100,
            volume: 1.0,
            attenuation: 1.0,
        });
        m.sounds.push(StaticSound {
            name: "orphan.wav".into(),
            entnum: -1,
            looping: true,
            channel: 6,
            pitch: 100,
            volume: 1.0,
            attenuation: 1.0,
        });
        // сервер неактивен → полный no-op
        h.restart_ambient_sounds(&mut m);
        assert!(m.calls.is_empty());

        m.sv_active = true;
        m.stream = Some(("music.mp3".into(), "loop.mp3".into(), 42));
        h.restart_ambient_sounds(&mut m);
        assert!(m.has("stop_sound:7:6:loop.wav"));
        // CHAN_STATIC=6, flags=0, pitch=100
        assert!(m.has("sv_start_sound:7:6:loop.wav:0.8:0.5:0:100"));
        assert!(!m.has("stop_sound:8:1:once.wav"));
        assert!(!m.calls.iter().any(|c| c.contains("orphan")));
        assert!(m.has("sv_start_music:music.mp3:loop.mp3:42"));
    }

    #[test]
    fn restart_decals_custom_and_studio_branches() {
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.decals = vec![
            DecalEntry {
                name: "blood".into(),
                entity_index: 3,
                flags: 0,
                position: [0.0; 3],
                impact_plane_normal: [0.0; 3],
                scale: 1.0,
            },
            DecalEntry {
                name: "studio".into(),
                entity_index: 4,
                flags: FDECAL_STUDIO,
                position: [0.0; 3],
                impact_plane_normal: [0.0; 3],
                scale: 1.0,
            },
            DecalEntry {
                name: "custom".into(),
                entity_index: 5,
                flags: 0,
                position: [0.0; 3],
                impact_plane_normal: [0.0; 3],
                scale: 1.0,
            },
        ];
        m.custom_decal_names = vec!["custom".into()];
        // сервер неактивен → no-op
        h.restart_decals(&mut m);
        assert!(m.calls.is_empty());

        m.sv_active = true;
        h.restart_decals(&mut m);
        assert!(m.has("clear_all_decals"));
        // modelindex мока = ent*10, decal_index = len(name)
        assert!(m.has("bsp_decal:blood:5:30"));
        assert!(m.has("studio_decal:studio:6:40"));
        assert!(!m.calls.iter().any(|c| c.contains("decal:custom:")));
        assert_eq!(h.numdecals, 0);
    }

    #[test]
    fn exec_f_paths() {
        // argc != 2
        let mut h = HostState::new();
        let mut m = Mock::default();
        h.exec_f(&mut m, &["exec"]);
        assert!(m.has("msg:Usage: exec <filename>\n"));

        // listenserver.cfg в сингле (maxplayers==1) — тихий пропуск
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.cvar_strings.insert("lservercfgfile".into(), "listenserver.cfg".into());
        m.cvar_values.insert("maxplayers".into(), 1.0);
        m.files.insert("listenserver.cfg".into(), "bind x".into());
        h.exec_f(&mut m, &["exec", "listenserver.cfg"]);
        assert!(m.calls.is_empty());

        // файл не найден
        let mut h = HostState::new();
        let mut m = Mock::default();
        h.exec_f(&mut m, &["exec", "nope"]);
        assert!(m.has("msgdev5:couldn't exec nope\n"));

        // старый сгенерированный listenserver.cfg — пропуск с предупреждением
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.cvar_strings.insert("lservercfgfile".into(), "listenserver.cfg".into());
        m.cvar_values.insert("maxplayers".into(), 4.0);
        let old = "//=======================================================================\n//\t\t\tCopyright XashXT Group\n//\t\t\tserver.cfg - server temp\nstuff";
        m.files.insert("listenserver.cfg".into(), old.into());
        h.exec_f(&mut m, &["exec", "listenserver.cfg"]);
        assert!(m.has("msg:^1Found old generated xash3d listenserver config, skipping!\n"));
        assert!(!m.has("cbuf_insert:stuff"));

        // happy path: расширение .cfg добавляется, вставка — сначала "\n", потом текст
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.files.insert("auto.cfg".into(), "bind a say_hi".into());
        h.exec_f(&mut m, &["exec", "auto"]);
        assert!(m.has("msgdev1:execing auto\n"));
        let inserts: Vec<&String> = m.calls.iter().filter(|c| c.starts_with("cbuf_insert:")).collect();
        assert_eq!(inserts, vec!["cbuf_insert:\n", "cbuf_insert:bind a say_hi"]);
    }

    #[test]
    fn change_game_f_paths() {
        let setup = |instance: HostInstance| {
            let mut h = state_with(instance);
            h.gamefolder = "valve".to_string();
            h.has_change_game_handler = true;
            let mut m = Mock::default();
            m.games.insert("valve".into(), "Half-Life".into());
            m.games.insert("cstrike".into(), "Counter-Strike".into());
            (h, m)
        };

        // argc != 2
        let (mut h, mut m) = setup(HostInstance::Normal);
        h.change_game_f(&mut m, &["game"]);
        assert!(m.has("msg:Usage: game <directory>\n"));

        // не существует
        let (mut h, mut m) = setup(HostInstance::Normal);
        h.change_game_f(&mut m, &["game", "nope"]);
        assert!(m.has("msg:nope not exist\n"));

        // уже активна (case-insensitive)
        let (mut h, mut m) = setup(HostInstance::Normal);
        h.change_game_f(&mut m, &["game", "VALVE"]);
        assert!(m.has("msg:VALVE already active\n"));

        // normal: без префикса '#'
        let (mut h, mut m) = setup(HostInstance::Normal);
        h.change_game_f(&mut m, &["game", "cstrike"]);
        assert_eq!(m.changed_game, vec!["cstrike".to_string()]);
        assert!(h.change_game);
        assert_eq!(h.finalmsg, "change game to 'Counter-Strike'");

        // dedicated: префикс '#'
        let (mut h, mut m) = setup(HostInstance::Dedicated);
        h.change_game_f(&mut m, &["game", "cstrike"]);
        assert_eq!(m.changed_game, vec!["#cstrike".to_string()]);

        // без хендлера pChangeGame: no-op даже при валидной игре
        let (mut h, mut m) = setup(HostInstance::Normal);
        h.has_change_game_handler = false;
        h.change_game_f(&mut m, &["game", "cstrike"]);
        assert!(m.changed_game.is_empty() && !h.change_game);
    }

    #[test]
    fn mem_stats_and_minimize_and_clear() {
        let mut h = HostState::new();
        let mut m = Mock::default();
        h.mem_stats_f(&mut m, &["memlist"]);
        assert!(m.has("mem_print_list:1073741824") && m.has("mem_print_stats"));

        let mut h = HostState::new();
        let mut m = Mock::default();
        h.mem_stats_f(&mut m, &["memlist", "5"]);
        assert!(m.has("mem_print_list:5120"));

        let mut h = HostState::new();
        let mut m = Mock::default();
        h.mem_stats_f(&mut m, &["memlist", "a", "b"]);
        assert!(m.has("msg:Usage: memlist <all>\n"));

        // minimize только при окне
        let mut h = HostState::new();
        let mut m = Mock::default();
        h.minimize_f(&mut m);
        assert!(!m.has("minimize_window"));
        h.has_window = true;
        h.minimize_f(&mut m);
        assert!(m.has("minimize_window"));

        // clear: con только не-dedicated, wcon всегда (платформенный хук)
        let mut h = state_with(HostInstance::Normal);
        let mut m = Mock::default();
        h.clear_f(&mut m);
        assert!(m.has("con_clear") && m.has("wcon_clear"));
        let mut h = state_with(HostInstance::Dedicated);
        let mut m = Mock::default();
        h.clear_f(&mut m);
        assert!(!m.has("con_clear") && m.has("wcon_clear"));
    }

    #[test]
    fn local_game_client_combos() {
        let h = state_with(HostInstance::Normal);
        let mut m = Mock::default();
        assert!(!h.is_local_game(&m) && !h.is_local_client(&m));
        m.cl_active = true;
        m.sv_active = true;
        m.max_clients = 1;
        assert!(h.is_local_game(&m) && h.is_local_client(&m));
        m.max_clients = 32;
        assert!(!h.is_local_game(&m) && h.is_local_client(&m));

        let hd = state_with(HostInstance::Dedicated);
        assert!(!hd.is_local_game(&m), "dedicated никогда не local game");
    }

    #[test]
    fn print_engine_features_bits() {
        let mut h = HostState::new();
        h.features = ENGINE_WRITE_LARGE_COORD | ENGINE_LARGE_LIGHTMAPS | (1 << 6);
        let mut m = Mock::default();
        h.print_engine_features(&mut m);
        assert_eq!(m.count("msgdev4:^3EXT:^7 Big world support enabled\n"), 1);
        assert_eq!(m.count("msgdev4:^3EXT:^7 Large lightmaps enabled\n"), 1);
        assert_eq!(m.calls.len(), 2, "бит 1<<6 (HD textures) сообщения не имеет");
    }

    #[test]
    fn map_design_error_fatal_toggle() {
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Frame;
        h.framecount = 5;
        let mut m = Mock::default();
        m.mapdesign_fatal = 0;
        assert_eq!(h.map_design_error(&mut m, "bad brush"), HostErrorOutcome::MessageOnly);
        assert!(m.has("msg:^1Map Design Error: ^3bad brush"));
        assert!(!m.has("sv_shutdown:false"));

        let mut m2 = Mock::default();
        m2.mapdesign_fatal = 1;
        assert_eq!(h.map_design_error(&mut m2, "bad brush"), HostErrorOutcome::AbortRequested);
        assert_eq!(h.finalmsg, "Server crashed: Map Design Error: bad brush\n");
    }

    #[test]
    fn error_command_fns() {
        let mut h = state_with(HostInstance::Normal);
        h.state = HostRunState::Frame;
        h.framecount = 5;
        let mut m = Mock::default();
        assert_eq!(h.host_error_f(&mut m, &["host_error"]), HostErrorOutcome::AbortRequested);
        assert_eq!(h.finalmsg, "Server crashed: Invoked host error\n");

        let mut h = HostState::new();
        let mut m = Mock::default();
        assert_eq!(h.sys_error_f(&mut m, &["sys_error", "kaput"]), HostErrorOutcome::Fatal);
        assert!(m.has("sys_error:kaput\n"));

        let mut h = HostState::new();
        let mut m = Mock::default();
        h.net_error_f(&mut m, &["net_error", "bad packet"]);
        assert_eq!(h.finalmsg, "bad packet");
        assert!(m.has("sv_force_error"));
    }

    #[test]
    fn userconfigd_queues_execs() {
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.search_results = vec!["userconfig.d/a.cfg".into(), "userconfig.d/b.cfg".into()];
        h.userconfigd_f(&mut m);
        assert!(m.has("cbuf_add:exec userconfig.d/a.cfg\n"));
        assert!(m.has("cbuf_add:exec userconfig.d/b.cfg\n"));
    }

    #[test]
    fn server_state_roundtrip_via_cvar() {
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.serverstate = 7;
        assert_eq!(h.server_state(&m), 7);
        h.set_server_state(&mut m, 3);
        assert!(m.has(&format!("cvar_full_set:host_serverstate=3/{}", CVAR_INIT)));
    }

    #[test]
    fn developer_level_logic() {
        // только DEFAULT_DEV
        assert_eq!(compute_developer_level(false, false, None), 0);
        // -console → 1 (присваивание)
        assert_eq!(compute_developer_level(true, false, None), 1);
        // голый -dev → ++
        assert_eq!(compute_developer_level(false, true, None), 1);
        assert_eq!(compute_developer_level(true, true, None), 2);
        // -dev 2 → присваивание 2, даже после -console
        assert_eq!(compute_developer_level(false, true, Some("2")), 2);
        assert_eq!(compute_developer_level(true, true, Some("2")), 2);
        assert_eq!(compute_developer_level(false, true, Some("0")), 0);
        // -dev -console: параметр начинается не с цифры → ++
        assert_eq!(compute_developer_level(false, true, Some("-console")), 1);
        assert_eq!(compute_developer_level(true, true, Some("-console")), 2);
        // -dev 2abc → первая цифра → abs(atoi("2abc")) = 2
        assert_eq!(compute_developer_level(false, true, Some("2abc")), 2);
        // -dev -3: '-' не цифра → ++ (не abs(-3)=3!)
        assert_eq!(compute_developer_level(false, true, Some("-3")), 1);
    }

    #[test]
    fn instance_rodir_and_slash_helpers() {
        assert_eq!(determine_instance(true, "xash"), HostInstance::Dedicated);
        assert_eq!(determine_instance(false, "#xash"), HostInstance::Dedicated);
        assert_eq!(determine_instance(false, "xash"), HostInstance::Normal);
        assert_eq!(determine_instance(false, ""), HostInstance::Normal);

        assert_eq!(choose_rodir(Some("arg"), Some("env")), "arg");
        assert_eq!(choose_rodir(None, Some("env")), "env");
        assert_eq!(choose_rodir(None, None), "");

        let mut s = "path/".to_string();
        strip_one_trailing_slash(&mut s);
        assert_eq!(s, "path");
        let mut s = "path//".to_string();
        strip_one_trailing_slash(&mut s);
        assert_eq!(s, "path/", "снимается ровно один слэш");
        let mut s = String::new();
        strip_one_trailing_slash(&mut s);
        assert_eq!(s, "");
    }

    #[test]
    fn init_common_decisions_and_hook_order() {
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.rootdir_detected = "/opt/xash/".to_string();
        m.loaded_gamefolder = "valve".to_string();
        let args = InitCommonArgs {
            progname: "#xash".to_string(), // '#' → Dedicated несмотря на отсутствие -dedicated
            dev_present: true,
            dev_param: None, // голый -dev → 1, dedicated поднимет до 3
            ..Default::default()
        };
        assert_eq!(h.init_common(&mut m, &args), InitOutcome::Ready);
        assert_eq!(h.instance, HostInstance::Dedicated);
        assert_eq!(h.developer, 3);
        assert_eq!(h.old_developer, 3);
        assert!(h.con_showalways);
        assert_eq!(h.state, HostRunState::Init);
        assert_eq!(h.module_name, "xash", "'#' срезан для ModuleName");
        assert_eq!(h.rootdir, "/opt/xash");
        assert_eq!(h.gamefolder, "valve");
        assert!(h.enabledll);

        // порядок ключевых init-хуков по C
        let idx = |s: &str| m.calls.iter().position(|c| c == s).expect(s);
        assert!(idx("parse_command_line") < idx("setup_crash_handler"));
        assert!(idx("setup_crash_handler") < idx("alloc_mempool"));
        assert!(idx("alloc_mempool") < idx("merge_command_line"));
        assert!(idx("merge_command_line") < idx("cmd_init"));
        assert!(idx("cmd_init") < idx("fs_init"));
        assert!(idx("fs_load_game_info") < idx("hpak_init"));
        assert!(m.has("add_cmd:exec") && m.has(&format!("cvar_get:developer=3/{}", CVAR_INIT)));

        // normal + developer < D_WARN → con_showalways=false
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.rootdir_detected = "/tmp/x".to_string();
        let args = InitCommonArgs {
            progname: "xash".to_string(),
            ..Default::default()
        };
        assert_eq!(h.init_common(&mut m, &args), InitOutcome::Ready);
        assert_eq!(h.instance, HostInstance::Normal);
        assert!(!h.con_showalways);

        // -help → Fatal через sys_error(USAGE), init дальше не идёт
        let mut h = HostState::new();
        let mut m = Mock::default();
        let args = InitCommonArgs {
            progname: "xash".to_string(),
            help_flag: true,
            ..Default::default()
        };
        assert_eq!(h.init_common(&mut m, &args), InitOutcome::Fatal);
        assert!(m.calls.iter().any(|c| c.starts_with("sys_error:Usage:")));
        assert!(!m.has("fs_init"));
    }

    #[test]
    fn host_main_reaches_frame_loop() {
        // FrameLoop в C бесконечен; в тесте останавливаем паникой мока server_frame
        // после 2 кадров и проверяем, что main дошёл до цикла и вернул бы 0.
        let mut h = HostState::new();
        let mut m = Mock::default();
        m.panic_after = 2;
        m.rootdir_detected = "/tmp/x".to_string();
        m.loaded_gamefolder = "valve".to_string();
        let args = HostMainArgs {
            init: InitCommonArgs {
                progname: "xash".to_string(),
                dev_present: true,
                dev_param: Some("3".to_string()), // developer>=3 → debug-команды
                ..Default::default()
            },
            has_plus_map: false,
            protocol_version: 48,
            based_version: 0.98,
            host_build: 123,
            host_ver: "123 0.19.3 linux x86 commit".to_string(),
            build_compat: 4554,
            ..Default::default()
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| h.host_main(&mut m, &args)));
        assert!(result.is_err(), "мок остановил бесконечный FrameLoop паникой");
        assert!(m.has("add_cmd:sys_error") && m.has("add_cmd:crash"));
        assert!(m.has("cvar_get:fps_max=72/1"));
        assert!(m.has("cvar_get:build=4554/16384"));
        assert!(m.has("cvar_get:ver=48/0.98.4554/16384"));
        assert!(m.has("cvar_get:host_allow_changegame=0/65536"));
        assert!(m.has("cbuf_add:exec valve.rc\n"));
        assert!(m.has("cscr:settings.scr") && m.has("cscr:user.scr"));
        // normal-ветка: без dedicated stuff (quit/init_game_progs/net_config там нет)
        assert!(!m.has("add_cmd:quit"));
        assert!(m.has("add_cmd:minimize"));
        assert!(m.has("rm_cmd:setr") && m.has("rm_cmd:setgl"));
        assert!(m.has("cmd_exec_str:exec config.cfg\n"));
        assert!(m.has("cbuf_add:stuffcmds\n"), "нет xash.rc → stuffcmds (и C-баг с \\n в FileExists)");
        assert!(m.has("touch_init_config") && m.has("scr_check_startup_vids") && m.has("sdl_stop_text_input"));
        assert_eq!(h.state, HostRunState::Frame, "Init→Frame перед циклом");
        assert_eq!(m.server_frame_count, 3, "3-й server_frame — паника мока");
        assert!(!h.change_game);
        assert_eq!(h.errorframe, 0);
    }

    // ---- RUNTIME: RealHostServices ----

    fn temp_gamedir(tag: &str) -> std::path::PathBuf {
        let mut p = std::env::temp_dir();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        p.push(format!("w2b046-real-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(p.join("valve")).expect("temp valve dir");
        p
    }

    #[test]
    fn real_cvar_and_cmd_roundtrip() {
        let mut svc = RealHostServices::new();
        svc.cmd_init();
        svc.cvar_init();
        assert!(svc.cmd_exists_real("echo"), "builtin CmdSystem::cmd_init");

        svc.cvar_get("fps_max", "72", CVAR_ARCHIVE, "host fps upper limit");
        assert_eq!(svc.host_max_fps(), 72.0);
        assert_eq!(svc.cvar_string("fps_max"), "72");
        assert_eq!(svc.cvar_value("fps_max"), 72.0);

        svc.cvar_full_set("host_serverstate", "3", CVAR_INIT);
        assert_eq!(svc.host_serverstate_cvar(), 3);

        svc.cvar_set_float("fps_max", 120.0);
        assert_eq!(svc.host_max_fps(), 120.0);

        // cvar-присваивание через консоль: CmdSystem -> CvarHost мост -> CvarSystem
        svc.cmd_execute_string("fps_max 99\n");
        assert_eq!(svc.host_max_fps(), 99.0);

        // cvar-builtin `set` (зарегистрирована CvarSystem::init -> flush) через cbuf
        svc.cbuf_add_text("set myvar 41\n");
        assert!(svc.cmd_buffer_text().contains("set myvar 41"));
        svc.cbuf_execute();
        assert_eq!(svc.cvar_string("myvar"), "41");
        assert!(svc.cmd_buffer_text().is_empty());

        // echo-builtin CmdSystem пишет в свой output
        svc.cmd_execute_string("echo hello\n");
        assert!(svc.cmd_output_text().contains("hello"));

        svc.cvar_set_cheat_state(true);
        svc.cvar_get("sleeptime", "1", CVAR_ARCHIVE, "sleep milli");
        assert_eq!(svc.host_sleeptime_ms(), 1);
        svc.cvar_get("host_mapdesign_fatal", "1", CVAR_ARCHIVE, "fatal");
        assert_eq!(svc.host_mapdesign_fatal(), 1);
    }

    #[test]
    fn real_fs_roundtrip_temp_gamedir() {
        let tmp = temp_gamedir("fs");
        std::fs::write(tmp.join("valve/auto.cfg"), "bind x\n").unwrap();
        std::fs::write(tmp.join("valve/liblist.gam"), "game \"Half-Life\"\n").unwrap();

        let mut svc = RealHostServices::with_rootdir(tmp.to_string_lossy().into_owned());
        svc.fs_init();
        svc.fs_load_game_info();
        assert_eq!(svc.loaded_gamefolder(), "valve");
        assert_eq!(svc.game_title("VALVE"), Some("Half-Life".to_string()));
        assert_eq!(svc.fs_load_file("auto.cfg"), Some("bind x\n".to_string()));
        assert!(svc.fs_file_exists("auto.cfg"));
        assert!(!svc.fs_file_exists("nope.cfg"));
        assert!(svc.fs_search("*.cfg").iter().any(|f| f == "auto.cfg"));
        assert_eq!(svc.fs_file_base("valve/auto.cfg"), "auto");
        assert_eq!(svc.fs_default_extension("auto", ".cfg"), "auto.cfg");

        // HostState::exec_f поверх настоящего FS: содержимое в cbuf CmdSystem
        let mut h = HostState::new();
        h.exec_f(&mut svc, &["exec", "auto"]);
        assert!(svc.cmd_buffer_text().contains("bind x"));

        svc.fs_shutdown();
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn real_rand_and_no_panic_smoke() {
        let mut svc = RealHostServices::new();
        svc.cmd_init();
        svc.cvar_init();
        for _ in 0..5 {
            svc.rand_tick();
        }
        assert_eq!(svc.rand_ticks(), 5);
        assert_ne!(svc.rng_idum(), 0, "ran1 после сида от времени продвинулся");

        assert!(svc.double_time() >= 0.0);
        svc.sleep_ms(1);
        svc.run_platform_events();
        svc.send_key_events();
        assert!(svc.env_var("PATH").is_some());
        assert!(!svc.detect_rootdir().is_empty());
        assert!(svc.set_current_directory(""));
        assert!(svc.sdl_init(), "headless-режим: sdl_init true без SDL-вызовов");
        assert_eq!(svc.daemonize(), DaemonOutcome::Child);
        svc.setup_crash_handler();

        assert!(svc.input_frame().is_ok());
        assert!(svc.client_begin().is_ok());
        assert!(svc.server_frame().is_ok());
        assert!(svc.client_frame().is_ok());
        assert!(svc.http_run().is_ok());
        assert!(!svc.sv_active() && !svc.cl_active() && !svc.cl_is_in_game() && !svc.cl_is_in_menu());
        assert_eq!(svc.cl_max_clients(), 0);
        svc.set_sv_active(true);
        svc.set_cl_active(true);
        svc.set_cl_max_clients(1);
        assert!(svc.sv_active() && svc.cl_active());

        svc.msg("привет\n");
        svc.msg_dev(D_INFO, "dev\n");
        svc.msgbox("бокс");
        svc.rcon_print("rcon");
        svc.con_print("con");
        svc.log_printf("лог\n");
        svc.log_close();
        svc.show_cursor(true);
        svc.ui_set_active_menu(false);
        svc.key_set_console_dest();
        assert!(svc.output_text().contains("привет"));
        assert!(svc.log_text().contains("лог"));

        svc.push_input_line("echo hi\n");
        assert_eq!(svc.sys_input(), Some("echo hi\n".to_string()));
        assert_eq!(svc.sys_input(), None);

        // жизненный цикл / звук / декали / init-хуки: ни одного panic
        svc.sv_shutdown(false);
        svc.sv_shutdown_filter();
        svc.sv_unload_progs();
        svc.sv_force_error();
        assert!(!svc.sv_new_game("crossfire", false));
        svc.sv_start_sound(1, CHAN_STATIC, "a.wav", 1.0, 1.0, 0, 100);
        svc.sv_start_music("a", "b", 0);
        svc.cl_disconnect();
        svc.cl_drop();
        svc.cl_clear_edicts();
        svc.cl_shutdown();
        svc.cl_write_message_history();
        svc.mod_clear_all(true);
        svc.mod_shutdown();
        svc.net_shutdown();
        svc.http_shutdown();
        svc.con_clear();
        svc.wcon_clear();
        svc.con_clear_auto_complete();
        svc.cmd_shutdown();
        svc.image_shutdown();
        svc.sound_shutdown();
        svc.netchan_shutdown();
        svc.mem_free_pool();
        svc.sys_destroy_console();
        svc.sys_close_log();
        svc.sys_restore_crash_handler();
        svc.host_write_config();
        svc.touch_write_config();
        svc.minimize_window();
        svc.mem_print_list(1024);
        svc.mem_print_stats();
        assert!(!svc.change_game("cstrike"));
        assert!(svc.get_current_static_sounds().is_empty());
        svc.stop_sound(1, CHAN_STATIC, "a.wav");
        assert_eq!(svc.stream_current_state(), None);
        assert_eq!(svc.entity_of_index(7), 7);
        assert!(svc.create_decal_list().is_empty());
        svc.clear_all_decals();
        let entry = DecalEntry {
            name: "x".into(), entity_index: 1, flags: 0,
            position: [0.0; 3], impact_plane_normal: [0.0; 3], scale: 1.0,
        };
        assert_eq!(svc.entity_model_index(1), 0);
        assert!(!svc.sv_restore_custom_decal(&entry));
        assert_eq!(svc.decal_index("x"), 0);
        svc.sv_create_studio_decal(&entry, 0, 0);
        svc.sv_create_decal(&entry, 0, 0);
        svc.parse_command_line();
        svc.merge_command_line();
        svc.init_log();
        svc.alloc_mempool();
        svc.base_cmd_init();
        svc.image_init();
        svc.sound_init();
        svc.hpak_init();
        svc.input_init();
        svc.key_init();
        svc.mod_init();
        svc.net_init();
        svc.net_init_masters();
        svc.netchan_init();
        svc.net_config(true, true);
        svc.sv_init();
        svc.sv_init_game_progs();
        svc.cl_init();
        svc.http_init();
        svc.id_init();
        svc.cscr_load_default_cvars("settings.scr");
        svc.touch_init_config();
        svc.scr_check_startup_vids();
        svc.sdl_stop_text_input();

        // restart_* на пустых списках при активном сервере — тихо
        let mut h = HostState::new();
        h.restart_ambient_sounds(&mut svc);
        h.restart_decals(&mut svc);

        // host_error поверх Real: teardown-вызовы настоящие, исход AbortRequested
        let mut h = HostState::new();
        h.state = HostRunState::Frame;
        h.framecount = 5;
        assert_eq!(h.host_error(&mut svc, "kaput"), HostErrorOutcome::AbortRequested);

        // sys_error записывает и ставит quit (ядро вернёт Fatal, цикл встанет)
        svc.sys_error("фатал");
        assert!(svc.is_quit_requested());
        assert!(svc.last_error().contains("фатал"));

        // crash_now — преднамеренный panic (C *(int*)0), ловится catch_unwind
        let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| svc.crash_now()));
        assert!(crashed.is_err());
    }

    #[test]
    fn real_boots_host_main_to_frame_loop() {
        let tmp = temp_gamedir("boot");
        std::fs::write(tmp.join("valve/config.cfg"), "// cfg\n").unwrap();
        let orig_cwd = std::env::current_dir().unwrap();
        let saved_basedir = std::env::var("XASH3D_BASEDIR").ok();
        std::env::remove_var("XASH3D_BASEDIR");

        let mut svc = RealHostServices::with_rootdir(tmp.to_string_lossy().into_owned())
            .with_frame_budget(3);
        svc.set_module_name("xash");
        let mut h = HostState::new();
        let args = HostMainArgs {
            init: InitCommonArgs {
                progname: "xash".to_string(),
                ..Default::default()
            },
            protocol_version: 48,
            based_version: 0.98,
            host_build: 123,
            host_ver: "123 test".to_string(),
            build_compat: 4554,
            ..Default::default()
        };
        let rc = h.host_main(&mut svc, &args);

        let _ = std::env::set_current_dir(&orig_cwd);
        match saved_basedir {
            Some(v) => std::env::set_var("XASH3D_BASEDIR", v),
            None => std::env::remove_var("XASH3D_BASEDIR"),
        }

        assert_eq!(rc, 0);
        assert_eq!(h.state, HostRunState::Frame, "Init→Frame перед циклом");
        assert_eq!(h.gamefolder, "valve");
        assert_eq!(h.module_name, "xash");
        assert!(svc.frames_seen() >= 3, "бюджет кадров остановил цикл: {}", svc.frames_seen());
        assert!(svc.is_quit_requested());
        assert_eq!(svc.host_max_fps(), 72.0, "fps_max зарегистрирован host_main");
        assert!(svc.cmd_exists_real("exec"));
        assert!(svc.cvar_names().iter().any(|n| n == "fps_max"));
        assert!(svc.neutral_calls().iter().any(|n| n == "fs_init"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn run_host_main_entry_points() {
        // точная точка входа: -help → Fatal в init_common → код 1 (без цикла)
        let args = HostMainArgs {
            init: InitCommonArgs {
                progname: "xash".to_string(),
                help_flag: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(run_host_main(args), 1);

        // with_services + бюджет кадров: нормальный бут с temp-gamedir
        let tmp = temp_gamedir("entry");
        let orig_cwd = std::env::current_dir().unwrap();
        let saved_basedir = std::env::var("XASH3D_BASEDIR").ok();
        std::env::remove_var("XASH3D_BASEDIR");
        let mut svc = RealHostServices::with_rootdir(tmp.to_string_lossy().into_owned())
            .with_frame_budget(2);
        let args = HostMainArgs {
            init: InitCommonArgs {
                progname: "xash".to_string(),
                ..Default::default()
            },
            ..Default::default()
        };
        let rc = run_host_main_with_services(args, &mut svc);
        let _ = std::env::set_current_dir(&orig_cwd);
        match saved_basedir {
            Some(v) => std::env::set_var("XASH3D_BASEDIR", v),
            None => std::env::remove_var("XASH3D_BASEDIR"),
        }
        assert_eq!(rc, 0);
        assert!(svc.frames_seen() >= 2);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    // ---- RUNTIME WIRING: sv/cl/common делегирование ----

    #[test]
    fn wiring_boot_smoke_sv_cl_common() {
        let tmp = temp_gamedir("wiringboot");
        std::fs::write(tmp.join("valve/liblist.gam"), "game \"Half-Life\"\n").unwrap();
        std::fs::write(tmp.join("valve/config.cfg"), "// cfg\n").unwrap();
        let orig_cwd = std::env::current_dir().unwrap();
        let saved_basedir = std::env::var("XASH3D_BASEDIR").ok();
        std::env::remove_var("XASH3D_BASEDIR");

        // Бюджет 40 итераций: при sleeptime=1мс долг фильтра (1/72с) обязан
        // пройти хотя бы один полный кадр — иначе client_frame не гарантирован.
        let mut svc = RealHostServices::with_rootdir(tmp.to_string_lossy().into_owned())
            .with_frame_budget(40);
        svc.set_module_name("xash");
        let mut h = HostState::new();
        let args = HostMainArgs {
            init: InitCommonArgs {
                progname: "xash".to_string(),
                ..Default::default()
            },
            protocol_version: 48,
            based_version: 0.98,
            host_build: 123,
            host_ver: "123 test".to_string(),
            build_compat: 4554,
            ..Default::default()
        };
        let rc = h.host_main(&mut svc, &args);

        assert_eq!(rc, 0, "boot без фатала: out={}", svc.output_text());
        assert_eq!(h.state, HostRunState::Frame);
        assert_eq!(h.gamefolder, "valve");
        assert!(svc.frames_seen() >= 40);
        assert!(svc.last_error().is_empty(), "fatal: {}", svc.last_error());
        assert!(!svc.output_text().contains("Sys_Error"));

        // sv/cl/common построены хуками host_main и делегирование реально было:
        assert!(svc.sv_host.is_some(), "sv_init построил RealSvInitHost");
        assert!(svc.cl_host.is_some(), "cl_init построил RealClientHost");
        assert!(svc.common.is_some(), "fs_load_game_info построил RealCommonEngine");
        assert!(svc.cl_cls.initialized, "w2_b019::cl_init поднял cls.initialized");
        assert!(svc.neutral_calls().iter().any(|n| n == "sv_init(w2_b070:RealSvInitHost::new)"));
        assert!(svc.neutral_calls().iter().any(|n| n == "cl_init(w2_b019)"));

        // Синк cvar: хост -> sv (fps_max=72), cl -> хост (cl_cmdrate=30,
        // отсутствует в хосте до cl_init), хост -> common (регистрация в момент get).
        let sv = svc.sv_host.as_ref().unwrap();
        assert_eq!(sv.cvars.variable_value("fps_max"), 72.0, "fps_max синкнут в sv");
        assert_eq!(svc.cvar_string("cl_cmdrate"), "30", "cl_cmdrate отдан клаептом в хост");
        let common = svc.common_engine().unwrap();
        assert_eq!(common.cvar_variable_string("fps_max"), "72", "fps_max зарегистрирован в common");

        // Прямые делегированные вызовы после бута: счётчики/состояние сиблингов.
        let frames_before = svc.cl_cls.framecount;
        assert!(svc.client_begin().is_ok());
        assert!(svc.client_frame().is_ok());
        assert_eq!(svc.cl_cls.framecount, frames_before + 1, "host_client_frame инкрементит cls.framecount");
        assert!(svc.cl_host.as_ref().unwrap().console_calls >= 1);
        assert!(!svc.sv_new_game("definitely_missing_map_w2b046", false), "нет BSP — честный false");
        // Тест-хост без живой DLL: явный stub-opt-in (контракт W2-B070).
        if let Some(h) = svc.sv_host.as_mut() {
            h.allow_stub_progs = true;
        }
        svc.sv_init_game_progs();
        assert!(svc.sv_state.as_ref().unwrap().svgame.has_instance, "load_progs success-шов w2_b070");
        // Шаги кадра делегированы (прямые вызовы — детерминированно, в отличие
        // от фильтруемого fps-лимитом цикла выше).
        assert!(svc.server_frame().is_ok());
        assert!(svc.step_calls().iter().any(|n| n == "client_begin"), "client_begin: {:?}", svc.step_calls());
        assert!(svc.step_calls().iter().any(|n| n == "client_frame"), "client_frame: {:?}", svc.step_calls());
        assert!(svc.step_calls().iter().any(|n| n == "server_frame"), "server_frame: {:?}", svc.step_calls());

        let _ = std::env::set_current_dir(&orig_cwd);
        match saved_basedir {
            Some(v) => std::env::set_var("XASH3D_BASEDIR", v),
            None => std::env::remove_var("XASH3D_BASEDIR"),
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn wiring_direct_sv_cl_lifecycle_counters() {
        let tmp = temp_gamedir("wiringdirect");
        std::fs::write(tmp.join("valve/liblist.gam"), "game \"Half-Life\"\n").unwrap();
        let orig_cwd = std::env::current_dir().unwrap();
        let mut svc = RealHostServices::with_rootdir(tmp.to_string_lossy().into_owned());
        svc.set_module_name("xash");
        svc.fs_init();
        svc.fs_load_game_info();
        assert_eq!(svc.loaded_gamefolder(), "valve");
        assert!(svc.common.is_some(), "common построен в fs_load_game_info");

        // sv: init строит хост, регистрирует свои cvar и отдаёт отсутствующие хосту.
        svc.sv_init();
        assert!(svc.sv_host.is_some());
        // Тест-хост без живой DLL: явный stub-opt-in (контракт W2-B070;
        // боевой путь без game_dll честно возвращает false в load_progs).
        if let Some(h) = svc.sv_host.as_mut() {
            h.allow_stub_progs = true;
        }
        assert_eq!(svc.cvar_string("maxplayers"), "1", "sv_maxclients/maxplayers дефолт sv_main синкнут в хост");
        svc.sv_init_game_progs();
        assert!(svc.sv_host.as_ref().unwrap().progs_loaded);
        svc.sv_force_error();
        svc.sv_unload_progs();
        assert!(!svc.sv_host.as_ref().unwrap().progs_loaded, "sv_free_game_progs выгрузил");
        svc.sv_shutdown(false);
        assert_eq!(svc.sv_host.as_ref().unwrap().sv_shutdown_count, 1);

        // cl: init поднимает cls, хост получает cl-cvar, счётчики швов растут.
        svc.cl_init();
        assert!(svc.cl_cls.initialized);
        assert_eq!(svc.cvar_string("cl_cmdrate"), "30");
        assert_eq!(svc.cl_host_mut().map(|c| c.init_engine_calls), Some(1));
        assert!(svc.client_begin().is_ok());
        assert!(svc.client_frame().is_ok());
        assert_eq!(svc.cl_cls.framecount, 1);
        svc.cl_clear_edicts();
        assert_eq!(svc.cl_host.as_ref().unwrap().clear_edicts_calls, 1);
        svc.cl_disconnect();
        assert_eq!(svc.cl_cls.state, w2_b019::ConnState::Disconnected);
        svc.cl_drop();
        svc.cl_shutdown();
        assert!(!svc.cl_cls.initialized);

        // net_config идёт в sv-шов (multiplayer, enable), не в клайентский.
        svc.net_config(true, true);
        assert_eq!(svc.sv_host.as_ref().unwrap().net_config_value, Some((true, true)));

        let _ = std::env::set_current_dir(&orig_cwd);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    // ---- RUNTIME WINDOW (W3-B079): в дефолтных тестах окно НЕ открывается ----

    #[test]
    fn window_open_headless_dummy_fails_gracefully() {
        // Headless: SDL_VIDEODRIVER=dummy ставится ДО вызова (dummy-GL
        // контекста не даст) — open_window обязан вернуть Err с контекстом,
        // без паники, окно остаётся None. Реальное окно в тестах не открываем.
        let saved_driver = std::env::var("SDL_VIDEODRIVER").ok();
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        let mut svc = RealHostServices::new();
        assert!(svc.window.is_none());
        let result = svc.open_window("w2_b046 headless", 64, 64, false);
        let err = result.expect_err("dummy-видеодрайвер не должен дать окно+GL");
        // Контекст open_window поверх ошибки sibling'а (W3-B079).
        assert!(err.contains("open_window"), "нет контекста open_window: {err}");
        assert!(svc.window.is_none(), "при фейле окно не сохраняется");
        assert_eq!(svc.window_size(), None);
        // По контракту open_window сначала включает SDL-флаг.
        assert!(svc.sdl_enabled, "open_window выставил set_sdl_enabled(true) до создания");
        // RUNTIME GL ENABLE: при фейле создания GL клиенту НЕ включается —
        // enable_client_gl_for_window не вызывается, cl_host не строится.
        assert!(svc.cl_host.is_none(), "при фейле open_window cl_host не конструируется");
        assert!(!svc.cl_host().map(|h| h.gl_enabled).unwrap_or(false), "GL остался выключен");
        assert_eq!(svc.gl_frames_drawn(), 0);
        // Закрытие/swap после фейла — no-op без паники.
        svc.close_window();
        svc.swap_window_buffers();
        assert!(!svc.cl_host().map(|h| h.gl_enabled).unwrap_or(false), "GL выключен и после close");
        match saved_driver {
            Some(v) => std::env::set_var("SDL_VIDEODRIVER", v),
            None => std::env::remove_var("SDL_VIDEODRIVER"),
        }
    }

    #[test]
    fn window_close_without_window_is_idempotent() {
        let mut svc = RealHostServices::new();
        svc.close_window();
        svc.close_window();
        assert!(svc.window.is_none());
        assert_eq!(svc.window_size(), None);
    }

    #[test]
    fn window_swap_without_window_is_noop() {
        let mut svc = RealHostServices::new();
        svc.swap_window_buffers(); // без окна: no-op, не паника
        // Кадровый путь без окна: run_platform_events после pump'а ничего не свапает.
        svc.run_platform_events();
        assert!(svc.window.is_none());
        assert_eq!(svc.window_size(), None);
    }

    // ---- RUNTIME GL ENABLE (W2-B019 set_gl_enabled/set_vid_size) ----

    #[test]
    fn gl_enable_client_for_window_sets_gl_and_vid_size() {
        // Без настоящего окна/дисплея: enable-логика тестируется напрямую.
        // До вызова cl_host лениво не построен и GL выключен (дефолт сиблинга).
        let tmp = temp_gamedir("glenable");
        let mut svc = RealHostServices::with_rootdir(tmp.to_string_lossy().into_owned());
        assert!(svc.cl_host.is_none(), "cl_host строится лениво");
        assert_eq!(svc.gl_frames_drawn(), 0);

        svc.enable_client_gl_for_window(1024, 768);

        let cl = svc.cl_host.as_ref().expect("enable построил cl_host (лениво)");
        assert!(cl.gl_enabled, "GL включён для открытого окна");
        assert_eq!(cl.vid_width, 1024);
        assert_eq!(cl.vid_height, 768);
        // Кадров ещё не рисовали: own_cls не initialized, update_screen молчит.
        assert_eq!(svc.gl_frames_drawn(), 0);

        // close_window выключает GL клиенту до Drop окна.
        svc.close_window();
        let cl = svc.cl_host.as_ref().expect("cl_host живёт после close_window");
        assert!(!cl.gl_enabled, "close_window выключил GL клиенту");
        assert_eq!(svc.gl_frames_drawn(), 0);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn gl_frames_drawn_zero_without_cl_host() {
        // Хелпер без построенного хоста: 0, без ленивого конструирования.
        let mut svc = RealHostServices::new();
        assert_eq!(svc.gl_frames_drawn(), 0);
        assert!(svc.cl_host.is_none(), "gl_frames_drawn не должен строить cl_host");
        svc.close_window(); // без хоста/окна: no-op, GL трогать некого
        assert!(svc.cl_host.is_none(), "close_window не конструирует cl_host ради отключения");
        assert_eq!(svc.gl_frames_drawn(), 0);
    }

    // ---- RUNTIME TEXT (W2-B028 console draw): без окна — строгий no-op ----

    #[test]
    fn console_draw_without_window_is_noop() {
        let mut svc = RealHostServices::new();
        // Даже при "открытой" консоли клиента кадр без окна не рисует
        // и шрифт не грузит: GL-контекст не текущ.
        svc.cl_cls.state = w2_b019::ConnState::Active;
        svc.cl_cls.key_dest = w2_b019::KeyDest::Console;
        svc.draw_console_frame(); // no-op, не паника
        svc.draw_console_frame(); // идемпотентно
        assert!(svc.console.is_none(), "без окна консоль не строится");
        assert!(!svc.font_loaded, "без окна шрифт не грузится");
        assert_eq!(svc.font_texture, 0);
        // Кадровый путь без окна: run_platform_events зовёт draw перед
        // (отсутствующим) swap'ом — по-прежнему ничего не грузит.
        svc.run_platform_events();
        assert!(svc.console.is_none());
        assert!(!svc.font_loaded);
        assert_eq!(svc.font_texture, 0);
    }

    #[test]
    fn console_draw_after_failed_window_open_stays_unloaded() {
        // Dummy-видеодрайвер: окно+GL не создаются (как в
        // window_open_headless_dummy_fails_gracefully), поэтому путь
        // загрузки шрифта/текстуры не достигается и фейлится тихо:
        // draw_console_frame — no-op без паники, font_loaded=false.
        // Реальный font-load путь требует живого GL-контекста и в
        // дефолтных тестах не упражняется (fake WindowGlContext'а нет).
        let saved_driver = std::env::var("SDL_VIDEODRIVER").ok();
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        let mut svc = RealHostServices::new();
        assert!(svc.open_window("w2_b046 console headless", 64, 64, false).is_err());
        assert!(svc.window.is_none());
        svc.draw_console_frame(); // no-op после фейла окна
        assert!(svc.console.is_none(), "консоль не построена без окна");
        assert!(!svc.font_loaded, "шрифт не загружен без GL-контекста");
        assert_eq!(svc.font_texture, 0);
        match saved_driver {
            Some(v) => std::env::set_var("SDL_VIDEODRIVER", v),
            None => std::env::remove_var("SDL_VIDEODRIVER"),
        }
    }

    // ---- RUNTIME WORLD LOAD (W2-B019 RealClientHost::load_world_model) ----

    #[test]
    fn world_load_missing_map_for_render_is_err() {
        // Без BSP на диске: делегат обязан вернуть Err с путём (текст
        // сиблинга B019), не паниковать, мир не ставить. Дисплей не нужен.
        // Предусловие по докам метода: gamedir определён ДО загрузки —
        // здесь host-flow fs_init + fs_load_game_info на temp-rootdir.
        let tmp = temp_gamedir("worldmiss");
        let mut svc = RealHostServices::with_rootdir(tmp.to_string_lossy().into_owned());
        svc.fs_init();
        svc.fs_load_game_info();
        assert_eq!(svc.loaded_gamefolder(), "valve");
        assert!(svc.cl_host.is_none(), "cl_host строится лениво, до загрузки его нет");
        assert!(!svc.has_world_model());

        let err = svc.load_world_model_for_render("does_not_exist_map").unwrap_err();
        assert!(err.contains("maps/does_not_exist_map.bsp"), "err: {err}");
        // Делегат построил cl-хост лениво (smoke конструирования без паники),
        // но мир при ошибке не установлен.
        assert!(svc.cl_host.is_some(), "load_world_model_for_render построил cl_host");
        assert!(!svc.has_world_model());
        assert!(svc.load_world_model_for_render("").is_err());
        assert!(!svc.has_world_model());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn world_load_has_world_model_delegates_to_cl_host() {
        // Smoke-обход без BSP: has_world_model на свежем сервисе false и
        // НЕ конструирует хост; после ленивого построения через cl_host_mut
        // и set_world_model(Some(default)) делегат видит мир (true), после
        // сброса — снова false. Тип модели не именуется: Default выводится
        // из сигнатуры set_world_model сиблинга (w3_b020 у батча не в deps).
        let tmp = temp_gamedir("worldsmoke");
        let mut svc = RealHostServices::with_rootdir(tmp.to_string_lossy().into_owned());
        assert!(!svc.has_world_model());
        assert!(svc.cl_host.is_none(), "has_world_model не должен строить cl_host");

        {
            let cl = svc.cl_host_mut().expect("cl_host строится лениво без паники");
            assert!(!cl.has_world_model());
            cl.set_world_model(Some(Default::default()));
            assert!(cl.has_world_model());
        }
        assert!(svc.has_world_model(), "делегат видит мир на cl-хосте");

        svc.cl_host_mut().unwrap().set_world_model(None);
        assert!(!svc.has_world_model());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
