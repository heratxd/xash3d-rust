//! Порт `xash3d/engine/server/sv_cmds.c` — серверные консольные команды.
//!
//! Глобалы движка (`sv`/`svs`/`host`/`svgame`, `Cmd_*`, `Msg`, cvar, `Cbuf_*`,
//! FS, NET) вынесены в трейты [`CmdEngine`]/[`ServerHost`]. Один объект движка
//! реализует оба трейта (`E: CmdEngine + ServerHost`), вся логика обработчиков —
//! реальная, поверх трейтов. Глубокие движковые операции (`SV_SpawnServer`,
//! `SV_WriteEntityPatch`, `SV_UpdateResourceList`) — трейтовые методы:
//! хост движка переопределяет их под свой движок, дефолт нейтрален
//! (`false`/no-op по C-вызывающим), конкретного хоста в этом файле нет.
//! Типы, дублирующие заголовки движка, помечены `dedup`.

#![allow(non_snake_case, non_camel_case_types)]

// ------------------------------------------------------------------ dedup types

/// dedup: `messagelevel_t` (common.h). Порядок важен: фильтр `level < messagelevel`.
pub const PRINT_LOW: i32 = 0; // pickup messages
pub const PRINT_MEDIUM: i32 = 1; // death messages
pub const PRINT_HIGH: i32 = 2; // critical messages
pub const PRINT_CHAT: i32 = 3; // chat messages

/// dedup: `svc_print` (protocol.h).
pub const SVC_PRINT: i32 = 8;
/// dedup: `svc_stufftext` (protocol.h).
pub const SVC_STUFFTEXT: i32 = 9;

/// dedup: `sv_state_t` (server.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ServerState {
    #[default]
    Dead, // ss_dead
    Loading, // ss_loading
    Active, // ss_active
}

/// dedup: `cl_state_t` (server.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClientState {
    #[default]
    Free, // cs_free = 0
    Zombie, // cs_zombie
    Connected, // cs_connected
    Spawned, // cs_spawned
}

/// dedup: mapvalid-флаги (server.h).
pub const MAP_IS_EXIST: i32 = 1 << 0;
pub const MAP_HAS_SPAWNPOINT: i32 = 1 << 1;
pub const MAP_HAS_LANDMARK: i32 = 1 << 2;
pub const MAP_INVALID_VERSION: i32 = 1 << 3;

/// dedup: уровни `MsgDev` (common.h).
pub const D_INFO: i32 = 1;
pub const D_WARN: i32 = 2;
pub const D_ERROR: i32 = 3;

/// dedup: `SVF_PLAYERSONLY` (server.h).
pub const SVF_PLAYERSONLY: i32 = 1 << 1;
/// dedup: `MAX_HEARTBEAT` (common.h).
pub const MAX_HEARTBEAT: f64 = -99999.0;
/// dedup: `MAX_STRING` (common.h).
pub const MAX_STRING: usize = 256;
/// dedup: `MAX_SYSPATH` = PATH_MAX (common.h, linux).
pub const MAX_SYSPATH: usize = 4096;
/// dedup: `MAX_LOCALINFO` (server.h).
pub const MAX_LOCALINFO: usize = 4096;
/// dedup: `MAX_EVENTS` (protocol.h, 1<<10).
pub const MAX_EVENTS: usize = 1024;
/// dedup: `MAX_MODELS` (protocol.h, 1<<11).
pub const MAX_MODELS: usize = 2048;
/// dedup: `MAX_SOUNDS` (protocol.h, 1<<11).
pub const MAX_SOUNDS: usize = 2048;
/// dedup: `MAX_CUSTOM` (protocol.h).
pub const MAX_CUSTOM: usize = 1024;
/// dedup: `MAX_INFO_STRING` (common.h; для key/value буферов Info_*).
pub const MAX_INFO_STRING: usize = 256;

/// dedup: минимальное подмножество `sv_client_t` (server.h), нужное этому файлу.
/// Снапшот: хост отдаёт `Vec<SvClientInfo>` копиями, обработчики не держат borrow.
#[derive(Debug, Clone, Default)]
pub struct SvClientInfo {
    pub state: ClientState,
    pub name: String,
    pub messagelevel: i32,
    pub fakeclient: bool,
    pub userid: i32,
    pub frags: i32, // (int)cl->edict->v.frags
    pub ping: f32,
    pub lastmessage: f64,
    pub is_loopback: bool, // netchan.remote_address.type == NA_LOOPBACK
    pub address: String, // NET_BaseAdrToString
    pub qport: i32,
    pub useragent: String,
    pub userinfo: String,
}

/// dedup: минимальное подмножество `edict_t` (engine/common/edict.h), нужное `SV_EntityInfo_f`.
#[derive(Debug, Clone, Default)]
pub struct EdictInfo {
    pub valid: bool, // SV_IsValidEdict: e && !e->free
    pub origin: [f32; 3],
    pub classname: Option<String>, // None = v.classname == 0
    pub globalname: Option<String>,
    pub targetname: Option<String>,
    pub target: Option<String>,
    pub model: Option<String>,
}

/// dedup: precache-списки `sv` (server.h): model/sound/event/files precache.
#[derive(Debug, Clone, Default)]
pub struct PrecacheLists {
    pub models: Vec<String>, // индекс 0 = precache[0], как в C-массивах
    pub sounds: Vec<String>,
    pub events: Vec<String>,
    pub files: Vec<String>,
}

/// dedup: запись `sv.reslist` (server.h): restype (`t_sound`) + resname.
#[derive(Debug, Clone, Default)]
pub struct ResourceEntry {
    pub is_sound: bool, // restype == t_sound
    pub name: String,
}

/// Статика файла: `startingdefmap` (file-static) + `mapinit` (function-static `SV_Map_f`).
#[derive(Debug, Clone, Copy, Default)]
pub struct SvCmdsState {
    pub startingdefmap: bool,
    pub mapinit: bool,
}

// ------------------------------------------------------------------ traits

/// Консольный движок: доступ к аргументам, сообщения, cvar, регистрация команд.
pub trait CmdEngine {
    fn argc(&self) -> i32;
    /// `Cmd_Argv`: вне диапазона — пустая строка.
    fn argv(&self, index: i32) -> String;
    /// `Cmd_Args`: строка после имени команды.
    fn args(&self) -> String;
    fn msg(&mut self, text: &str);
    /// `MsgDev(level, ...)`.
    fn msg_dev(&mut self, level: i32, text: &str);
    fn cvar_int(&self, name: &str) -> i32;
    /// `Cvar_VariableString`: отсутствующая cvar — пустая строка.
    fn cvar_string(&self, name: &str) -> String;
    /// `convar->modified`.
    fn cvar_modified(&self, name: &str) -> bool;
    /// `Cvar_FullSet(name, value, cvar_flags)`; `latch` = CVAR_LATCH.
    fn cvar_full_set(&mut self, name: &str, value: &str, latch: bool);
    /// `Cmd_AddCommand(name, ..., description)`.
    fn register(&mut self, name: &str, description: &str);
    /// `Cmd_RemoveCommand(name)`.
    fn remove_command(&mut self, name: &str);
}

/// Сервисы сервера/движка, используемые обработчиками.
pub trait ServerHost {
    // --- состояниеsv/svs/host ---
    fn server_state(&self) -> ServerState;
    /// `sv.background`.
    fn server_background(&self) -> bool;
    fn set_server_background(&mut self, background: bool);
    fn set_server_changelevel(&mut self, changelevel: bool);
    fn set_server_loadgame(&mut self, loadgame: bool);
    /// `sv.name` (текущая карта).
    fn server_name(&self) -> String;
    /// `sv.hostflags & SVF_PLAYERSONLY` и т.п. (полное значение).
    fn hostflags(&self) -> i32;
    fn set_hostflags(&mut self, flags: i32);
    /// `sv.net_framenum`.
    fn net_framenum(&self) -> i32;
    /// `sv_maxclients->integer`.
    fn maxclients(&self) -> i32;
    /// `svs.clients != NULL`.
    fn has_clients(&self) -> bool;
    /// `svs.initialized`.
    fn svs_initialized(&self) -> bool;
    /// `svs.currentPlayer/currentPlayerNum`; `None` = NULL/0.
    fn set_current_player(&mut self, client: Option<usize>);
    fn current_player(&self) -> Option<SvClientInfo>;
    /// Все слоты `svs.clients` (длина = maxclients), включая cs_free.
    fn clients(&self) -> Vec<SvClientInfo>;
    /// `SV_ClientById(userid)` → индекс слота.
    fn find_client_by_userid(&self, userid: i32) -> Option<usize>;
    /// `SV_ClientByName(name)` → индекс слота.
    fn find_client_by_name(&self, name: &str) -> Option<usize>;
    /// `host.realtime`.
    fn realtime(&self) -> f64;
    fn is_dedicated(&self) -> bool;
    /// `host.stuffcmdsrun`.
    fn stuffcmds_run(&self) -> bool;
    /// `host.finalmsg` (обрезка до MAX_STRING — на хосте).
    fn set_finalmsg(&mut self, text: &str);
    /// `svs.last_heartbeat` (SV_Heartbeat_f пишет константу).
    fn set_last_heartbeat_deadline(&mut self, when: f64);
    /// `host.rd.target != NULL`.
    fn redirect_target(&self) -> bool;
    fn set_redirect_lines(&mut self, lines: i32);

    // --- game info / карты ---
    fn game_folder(&self) -> String;
    fn game_base_dir(&self) -> String;
    /// `GI->sp_entity` / `GI->mp_entity`.
    fn sp_entity(&self) -> String;
    fn mp_entity(&self) -> String;
    fn startmap(&self) -> String;
    fn trainmap(&self) -> String;
    /// `SV_MapIsValid` → битфлаги MAP_*.
    fn map_is_valid(&self, mapname: &str, spawn_entity: &str, landmark: &str) -> i32;

    // --- консоль / хост ---
    /// `Cbuf_AddText`.
    fn cbuf_add(&mut self, text: &str);
    /// `Cbuf_InsertText`.
    fn cbuf_insert(&mut self, text: &str);
    fn cbuf_execute(&mut self);
    /// `Host_Error`: в C не возвращается (longjmp); после вызова обработчик выходит.
    fn host_error(&mut self, text: &str);
    /// `Host_NewGame(map, false)`.
    fn host_new_game(&mut self, map: &str);
    /// `Host_EndGame(msg)`.
    fn host_end_game(&mut self, msg: &str);
    fn cl_disconnect(&mut self);
    fn cl_is_in_menu(&self) -> bool;
    /// `Sys_Warn` (не Msg).
    fn sys_warn(&mut self, text: &str);
    /// `SCR_BeginLoadingPlaque(background)`.
    fn begin_loading_plaque(&mut self, background: bool);

    // --- сеть / клиенты ---
    /// `BF_WriteByte(svc_print); BF_WriteByte(level); BF_WriteString(text)` в netchan клиента.
    fn client_write_print(&mut self, client: usize, level: i32, text: &str);
    /// `BF_WriteByte(svc_stufftext); BF_WriteString(text)` в `sv.reliable_datagram`.
    fn broadcast_stufftext(&mut self, text: &str);
    /// `SV_DropClient(cl)`.
    fn drop_client(&mut self, client: usize);
    /// `SV_GetClientIDString(cl)`.
    fn client_id_string(&self, client: usize) -> String;
    /// `cl->lastmessage = value` (SV_Kick_f после DropClient).
    fn set_client_lastmessage(&mut self, client: usize, when: f64);
    /// `Netchan_OutOfBandPrint(NS_SERVER, adr, text)`; adr хост знает по индексу слота.
    fn out_of_band_print(&mut self, client: usize, text: &str);
    /// `Log_Printf`.
    fn log_printf(&mut self, text: &str);
    /// `SV_Active()`.
    fn active_server(&self) -> bool;
    /// `NET_Config(multiplayer, listen)`.
    fn net_config(&mut self, multiplayer: bool, listen: bool);

    // --- жизненный цикл сервера ---
    /// `SV_DeactivateServer()`.
    fn deactivate_server(&mut self);
    fn activate_server(&mut self);
    /// `SV_Shutdown(quiet)`: quiet=true — background shutdown в SV_MapBackground_f.
    fn shutdown(&mut self, quiet: bool);
    /// `Host_ShutdownServer()`.
    fn shutdown_server(&mut self);
    /// `SV_ClearSaveDir()`.
    fn clear_save_dir(&mut self);
    /// `SV_SpawnServer(map, NULL)` → успех. Engine-bound: хост движка
    /// переопределяет. Дефолт нейтрален: `false` — по C-вызывающему
    /// `SV_Map_f` (`if (!SV_SpawnServer(...)) { Msg(...); return; }`, без
    /// `SV_LevelInit`/`SV_ActivateServer`); `SV_MapBackground_f` результат
    /// в C игнорирует. Без переопределения сервер не спавнится.
    fn spawn_server(&mut self, _mapname: &str) -> bool {
        false
    }
    /// `SV_LevelInit(map, NULL, NULL, false)`.
    fn level_init(&mut self, mapname: &str);
    /// `SV_ChangeLevel(landmark, map, landmark_name)`; пустой landmark_name = NULL.
    fn change_level(&mut self, landmark: bool, mapname: &str, landmark_name: &str);
    /// `SV_SaveGame(name)` / `SV_LoadGame(name)`.
    fn save_game(&mut self, name: &str);
    fn load_game(&mut self, name: &str);
    /// `SV_InactivateClients()`.
    fn inactivate_clients(&mut self);
    /// `SV_GetLatestSave()` → путь или None.
    fn get_latest_save(&self) -> Option<String>;
    /// `SV_WriteEntityPatch(map)`. Engine-bound: хост движка переопределяет.
    /// Дефолт нейтрален: no-op (void в C, вызывающий `SV_EntPatch_f` ничего
    /// не проверяет и не ждёт результата — патч просто не пишется).
    fn write_entity_patch(&mut self, _mapname: &str) {}
    /// `SV_FinalMessage(message, reconnect)`.
    fn final_message(&mut self, message: &str, reconnect: bool);

    // --- FS ---
    fn fs_delete(&mut self, path: &str);
    /// `FS_Search(pattern, false, true)` → список файлов или None (нет списка).
    fn fs_search(&self, pattern: &str) -> Option<Vec<String>>;
    /// `FS_Open(name, "w", false)` + запись + `FS_Close`: false = файл не открыт.
    fn write_text_file(&mut self, name: &str, content: &str) -> bool;

    // --- edicts / precache / reslist ---
    /// `pfnNumberOfEntities()`.
    fn number_of_entities(&self) -> i32;
    /// `svgame.globals->maxEntities`.
    fn max_entities(&self) -> i32;
    /// `EDICT_NUM(i)` для i in 0..numEntities; valid=false — пропускается.
    fn edicts(&self) -> Vec<EdictInfo>;
    fn precache_lists(&self) -> PrecacheLists;
    fn resource_list(&self) -> Vec<ResourceEntry>;
    /// `sv.resourcelistcache`.
    fn resourcelist_cached(&self) -> bool;
    /// `SV_UpdateResourceList()`. Engine-bound: хост движка переопределяет.
    /// Дефолт нейтрален: no-op (void в C; вызывающие `SV_DumpResList_f` /
    /// команда `updatereslist` после вызова читают уже закэшированный
    /// `resource_list()` хоста — без переопределения дампится текущее).
    fn update_resource_list(&mut self) {}

    // --- info-строки ---
    /// `Cvar_Serverinfo()`.
    fn serverinfo_string(&self) -> String;
    /// Глобальный `localinfo` буфер (server.h).
    fn localinfo_string(&self) -> String;
    fn set_localinfo_string(&mut self, value: String);
}

// ------------------------------------------------------------- dedup helpers

/// dedup: `Q_atoi` (crtlib.c, обёртка над `atoi`).
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] as char).is_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        v = v * 10 + (b[i] - b'0') as i64;
        i += 1;
    }
    if neg {
        v = -v;
    }
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// dedup: `Q_isdigit(s)`: первый символ — цифра (пустая строка — false).
pub fn q_isdigit(s: &str) -> bool {
    s.bytes().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
}

/// dedup: `Q_stricmp` (ASCII, только для ASCII-имён карт/landmark эквивалентен).
pub fn q_stricmp(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// dedup: `FS_FileExtension` (common/filesystem.c): расширение после последней
/// точки в имени файла; нет точки — пустая строка.
pub fn fs_file_extension(path: &str) -> String {
    match path.rfind('.') {
        Some(i) if !path[i + 1..].contains('/') => path[i + 1..].to_owned(),
        _ => String::new(),
    }
}

/// dedup: `FS_FileBase` (common/filesystem.c): имя без каталога и расширения.
pub fn fs_file_base(path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or(path);
    match base.rfind('.') {
        Some(i) => base[..i].to_owned(),
        None => base.to_owned(),
    }
}

/// dedup: `Q_stristr` — подстрока без учёта регистра (ASCII).
pub fn q_stristr(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let h = haystack.to_ascii_lowercase();
    let n = needle.to_ascii_lowercase();
    h.contains(&n)
}

/// Приближение C `%g` (как B014: Rust Display для f64, не бит-в-бит).
pub fn fmt_g(v: f64) -> String {
    format!("{}", v)
}

// ------------------------------------------------------------- Info_* (dedup infostring.c)

/// dedup: `Info_Print` (infostring.c): пары `\key\value`, ключ дополняется
/// пробелами до 20 символов; ключ без значения — `(null)\n`.
pub fn info_print<E: CmdEngine>(e: &mut E, s: &str) {
    let b = s.as_bytes();
    let mut i = 0usize;
    if !b.is_empty() && b[0] == b'\\' {
        i = 1;
    }
    while i < b.len() {
        let start = i;
        while i < b.len() && b[i] != b'\\' {
            i += 1;
        }
        let mut key = s[start..i].to_owned();
        if key.len() < 20 {
            while key.len() < 20 {
                key.push(' ');
            }
        }
        e.msg(&key);
        if i >= b.len() {
            e.msg("(null)\n");
            return;
        }
        i += 1; // skip '\\'
        let vstart = i;
        while i < b.len() && b[i] != b'\\' {
            i += 1;
        }
        let value = &s[vstart..i];
        e.msg(&format!("{}\n", value));
        if i < b.len() {
            i += 1; // skip '\\'
        }
    }
}

/// dedup: `Info_ValueForKey` (infostring.c): значение по ключу или "".
/// Пары разделяются `\`, терминатор пары — также `\n`.
pub fn info_value_for_key(s: &str, key: &str) -> String {
    let b = s.as_bytes();
    let mut i = 0usize;
    if !b.is_empty() && b[0] == b'\\' {
        i = 1;
    }
    loop {
        let start = i;
        while i < b.len() && b[i] != b'\\' && b[i] != b'\n' {
            i += 1;
        }
        if i >= b.len() {
            return String::new();
        }
        let pkey = &s[start..i];
        i += 1;
        let vstart = i;
        while i < b.len() && b[i] != b'\\' && b[i] != b'\n' {
            i += 1;
        }
        if i >= b.len() && {
            // C: `if (!*s) return "";` внутри цикла чтения значения — но
            // последнее значение без терминатора всё же считывается до NUL;
            // пустая строка на этой ветке эквивалентна "" для пустого значения.
            vstart == i
        } {
            return String::new();
        }
        let value = &s[vstart..i];
        if pkey == key {
            return value.to_owned();
        }
        if i >= b.len() {
            return String::new();
        }
        i += 1;
    }
}

/// dedup: `Info_RemoveKey` (infostring.c).
pub fn info_remove_key(s: &mut String, key: &str) -> bool {
    if key.contains('\\') {
        return false;
    }
    let b: Vec<u8> = s.bytes().collect();
    let mut i = 0usize;
    while i < b.len() {
        let seg_start = i; // C: start = s (перед опциональным '\\')
        if b[i] == b'\\' {
            i += 1;
        }
        let kstart = i;
        while i < b.len() && b[i] != b'\\' {
            i += 1;
        }
        if i >= b.len() {
            return false;
        }
        let pkey = &s[kstart..i];
        i += 1;
        let vstart = i;
        while i < b.len() && b[i] != b'\\' {
            i += 1;
        }
        if i >= b.len() {
            return false;
        }
        let matched = pkey == key;
        let _ = vstart;
        if matched {
            let rest = s[i..].to_owned();
            s.truncate(seg_start);
            s.push_str(&rest);
            return true;
        }
        // i указывает на '\\' следующего ключа: сегмент уже включает его —
        // цикл начнётся с него (C: `start = s` без пропуска разделителя нет;
        // в C после значения s стоит на '\\', следующий start берёт его).
    }
    false
}

/// dedup: `Info_SetValueForKey`/`Info_SetValueForStarKey` (infostring.c).
/// Ошибки — текст сообщения `MsgDev(D_ERROR, ...)` из C; `Err` всё равно
/// означает, что `RemoveKey` мог уже изменить строку (как в C: буфер
/// модифицируется на месте, возвращается true). Эвикция самого большого
/// ключа для important-ключей НЕ портирована (см. SUMMARY NEEDS).
pub fn info_set_value_for_key(s: &mut String, key: &str, value: &str, maxsize: usize) -> Result<bool, String> {
    if key.starts_with('*') {
        return Err("Can't set *keys\n".to_owned());
    }
    if key.contains('\\') || value.contains('\\') {
        return Err("SetValueForKey: can't use keys or values with a \\\n".to_owned());
    }
    if key.contains(';') {
        return Err("SetValueForKey: can't use keys or values with a semicolon\n".to_owned());
    }
    if key.contains('"') || value.contains('"') {
        return Err("SetValueForKey: can't use keys or values with a \"\n".to_owned());
    }
    // MAX_INFO_KEY=64, MAX_INFO_VALUE=64 (infostring.c)
    if key.len() > 63 || value.len() > 63 {
        return Err(format!(
            "SetValueForKey: keys and values must be < {} characters.\n",
            64
        ));
    }
    info_remove_key(s, key);
    if value.is_empty() {
        return Ok(true); // just clear variable
    }
    let new = format!("\\{}\\{}", key, value);
    if new.len() + s.len() > maxsize {
        // Эвикция largest-key для important ключей не портирована; для
        // не-important C тоже только логирует и возвращает true.
        return Err("SetValueForKey: info string length exceeded\n".to_owned());
    }
    s.push_str(&new);
    Ok(true)
}

// ------------------------------------------------------------- print / broadcast

/// `SV_ClientPrintf(cl, level, text)` — фильтр `level < messagelevel || fakeclient`.
pub fn sv_client_printf<E: CmdEngine + ServerHost>(e: &mut E, client: usize, level: i32, text: &str) {
    let clients = e.clients();
    let cl = match clients.get(client) {
        Some(c) => c,
        None => return,
    };
    if level < cl.messagelevel || cl.fakeclient {
        return;
    }
    e.client_write_print(client, level, text);
}

/// `SV_BroadcastPrintf(level, text)` — echo в dedicated-консоль + рассылка spawned не-ботам.
pub fn sv_broadcast_printf<E: CmdEngine + ServerHost>(e: &mut E, level: i32, text: &str) {
    if e.server_state() == ServerState::Dead {
        return;
    }
    if e.is_dedicated() {
        e.msg(text);
    }
    let clients = e.clients();
    let max = e.maxclients();
    for (i, cl) in clients.iter().enumerate() {
        if (i as i32) >= max {
            break;
        }
        if level < cl.messagelevel {
            continue;
        }
        if cl.state != ClientState::Spawned {
            continue;
        }
        if cl.fakeclient {
            continue;
        }
        e.client_write_print(i, level, text);
    }
}

/// `SV_BroadcastCommand(text)` — stufftext всем через reliable_datagram.
pub fn sv_broadcast_command<E: CmdEngine + ServerHost>(e: &mut E, text: &str) {
    if e.server_state() == ServerState::Dead {
        return;
    }
    e.broadcast_stufftext(text);
}

/// `SV_SetPlayer` — выбор currentPlayer по argv(1): слот / номер / имя.
pub fn sv_set_player<E: CmdEngine + ServerHost>(e: &mut E) -> bool {
    if !e.has_clients() || e.server_background() {
        e.msg("^3No server running.\n");
        return false;
    }
    if e.maxclients() == 1 || e.argc() < 2 {
        e.set_current_player(Some(0));
        return true;
    }
    let s = e.argv(1);
    // numeric values are just slot numbers
    let numeric = q_isdigit(&s) || (s.starts_with('-') && q_isdigit(&s[1..]));
    if numeric {
        let idnum = q_atoi(&s);
        if idnum < 0 || idnum >= e.maxclients() {
            e.msg(&format!("Bad client slot: {}\n", idnum));
            return false;
        }
        e.set_current_player(Some(idnum as usize));
        let clients = e.clients();
        let active = clients
            .get(idnum as usize)
            .map(|c| c.state != ClientState::Free)
            .unwrap_or(false);
        if !active {
            e.msg(&format!("Client {} is not active\n", idnum));
            return false;
        }
        return true;
    }
    // check for a name match
    let clients = e.clients();
    let max = e.maxclients();
    for (i, cl) in clients.iter().enumerate() {
        if (i as i32) >= max {
            break;
        }
        if cl.state == ClientState::Free {
            continue;
        }
        if cl.name == s {
            e.set_current_player(Some(i));
            return true;
        }
    }
    e.msg(&format!("Userid {} is not on the server\n", s));
    e.set_current_player(None);
    false
}

// ------------------------------------------------------------- map commands

/// `SV_Map_f` — прямая загрузка карты (dev). Статика файла — в `state`.
pub fn sv_map_f<E: CmdEngine + ServerHost>(e: &mut E, state: &mut SvCmdsState) {
    if e.argc() != 2 {
        e.msg("Usage: map <mapname>\n");
        return;
    }
    if e.cvar_int("host_xashds_hacks") != 0 {
        e.cl_disconnect();
        e.cbuf_insert(&format!("wait;rcon map {}\n", e.argv(1)));
        e.cbuf_add("wait;connect 127.0.0.1\n");
        return;
    }
    if state.mapinit {
        e.host_error("Wrong usage of \"map\" in config files\n");
        return; // в C Host_Error не возвращается
    }
    let mapname = e.argv(1);
    let spawn_entity = if e.maxclients() == 1 {
        e.sp_entity()
    } else {
        e.mp_entity()
    };
    if e.is_dedicated() && !state.startingdefmap {
        if !e.stuffcmds_run() {
            e.cbuf_execute();
        }
        let cfg = e.cvar_string("servercfgfile");
        e.cbuf_add(&format!("exec {}\n", cfg));
    } else {
        state.startingdefmap = false;
    }
    state.mapinit = true;
    e.cbuf_execute();
    state.mapinit = false;

    let flags = e.map_is_valid(&mapname, &spawn_entity, "");
    if flags & MAP_INVALID_VERSION != 0 {
        let text = format!("SV_NewMap: map {} is invalid or not supported\n", mapname);
        if e.cl_is_in_menu() {
            e.sys_warn(&text);
        } else {
            e.msg(&text);
        }
        return;
    }
    if flags & MAP_IS_EXIST == 0 {
        let text = format!("SV_NewMap: map {} doesn't exist\n", mapname);
        if e.cl_is_in_menu() {
            e.sys_warn(&text);
        } else {
            e.msg(&text);
        }
        return;
    }
    if flags & MAP_HAS_SPAWNPOINT == 0 {
        let text = format!("SV_NewMap: map {} doesn't have a valid spawnpoint\n", mapname);
        if e.cl_is_in_menu() {
            e.sys_warn(&text);
        } else {
            e.msg(&text);
        }
        return;
    }

    e.net_config(e.maxclients() > 1, true);
    if e.cvar_modified("sv_maxclients")
        || e.cvar_modified("deathmatch")
        || e.cvar_modified("coop")
        || e.cvar_modified("teamplay")
    {
        e.shutdown_server();
    }
    e.begin_loading_plaque(false);
    e.set_server_changelevel(false);
    e.set_server_background(false);
    e.set_server_loadgame(false);
    e.clear_save_dir();

    e.deactivate_server();
    if !e.spawn_server(&mapname) {
        e.msg("Could not spawn server!\n");
        return;
    }
    e.level_init(&mapname);
    e.activate_server();
}

/// `SV_Maps_f` — список карт по подстроке (`maps *` — все).
pub fn sv_maps_f<E: CmdEngine + ServerHost>(e: &mut E) {
    const SEPARATOR: &str = "-------------------";
    if e.argc() != 2 {
        e.msg("Usage:  maps <substring>\nmaps * for full listing\n");
        return;
    }
    let arg = e.argv(1);
    let pattern = format!("maps/*{}*.bsp", arg);
    let list = match e.fs_search(&pattern) {
        Some(l) => l,
        None => {
            let gf = e.game_folder();
            e.msg(&format!("No related map found in \"{}/maps\"\n", gf));
            return;
        }
    };
    e.msg(&format!("{}\n", SEPARATOR));
    for name in &list {
        if fs_file_extension(name) != "bsp" {
            continue;
        }
        if arg == "*" || q_stristr(name, &arg) {
            // C: &mapName[5] — пропуск "maps/"
            let shown = name.get(5..).unwrap_or(name.as_str());
            e.msg(&format!("{}\n", shown));
        }
    }
    let base = e.game_base_dir();
    // В C печатается mapList->numfilenames (все найденные, не только показанные).
    e.msg(&format!(
        "{}\nDirectory: \"{}/maps\" - Maps listed: {}\n",
        SEPARATOR,
        base,
        list.len()
    ));
}

/// `SV_MapBackground_f` — фоновая карта (physics в меню).
pub fn sv_map_background_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.argc() != 2 {
        e.msg("Usage: map_background <mapname>\n");
        return;
    }
    if e.server_state() == ServerState::Active && !e.server_background() {
        e.msg("SV_NewMap: can't set background map while game is active\n");
        return;
    }
    let mapname = e.argv(1);
    let sp = e.sp_entity();
    let flags = e.map_is_valid(&mapname, &sp, "");
    if flags & MAP_IS_EXIST == 0 {
        e.msg(&format!("SV_NewMap: map {} doesn't exist\n", mapname));
        return;
    }
    if flags & MAP_HAS_SPAWNPOINT == 0 {
        e.msg_dev(
            D_WARN,
            &format!("SV_NewMap: map {} doesn't have a valid spawnpoint\n", mapname),
        );
    }
    e.set_finalmsg("");
    e.shutdown(true);
    e.net_config(false, false);
    e.set_server_changelevel(false);
    e.set_server_background(true);
    e.set_server_loadgame(false);
    e.cvar_full_set("coop", "0", true);
    e.cvar_full_set("teamplay", "0", true);
    e.cvar_full_set("deathmatch", "0", true);
    e.cvar_full_set("maxplayers", "1", true);
    e.begin_loading_plaque(true);
    e.spawn_server(&mapname);
    e.level_init(&mapname);
    e.activate_server();
}

/// `SV_NewGame_f`
pub fn sv_new_game_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.argc() != 1 {
        e.msg("Usage: newgame\n");
        return;
    }
    let startmap = e.startmap();
    e.host_new_game(&startmap);
}

/// `SV_StartDefaultMap_f` — dedicated-only (регистрация в Init).
pub fn sv_start_default_map_f<E: CmdEngine + ServerHost>(e: &mut E, state: &mut SvCmdsState) {
    if e.argc() != 1 {
        e.msg("Usage: startdefaultmap\n");
        return;
    }
    if !e.stuffcmds_run() {
        e.cbuf_execute();
    }
    let cfg = e.cvar_string("servercfgfile");
    e.cbuf_add(&format!("exec {}\n", cfg));
    e.cbuf_execute();
    let defaultmap = e.cvar_string("defaultmap");
    if defaultmap.is_empty() {
        e.msg("Please add \"defaultmap\" cvar with default map name to your server.cfg!\n");
    } else {
        e.cbuf_add(&format!("map {}\n", defaultmap));
    }
    state.startingdefmap = true;
}

/// `SV_HazardCourse_f`
pub fn sv_hazard_course_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.argc() != 1 {
        e.msg("Usage: hazardcourse\n");
        return;
    }
    let trainmap = e.trainmap();
    e.host_new_game(&trainmap);
}

/// `SV_EndGame_f`
pub fn sv_end_game_f<E: CmdEngine + ServerHost>(e: &mut E) {
    let msg = e.argv(1);
    e.host_end_game(&msg);
}

/// `SV_KillGame_f`
pub fn sv_kill_game_f<E: CmdEngine + ServerHost>(e: &mut E) {
    e.host_end_game("The End");
}

// ------------------------------------------------------------- save/load

/// `SV_Load_f`
pub fn sv_load_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.argc() != 2 {
        e.msg("Usage: load <savename>\n");
        return;
    }
    let arg = e.argv(1);
    if e.cvar_int("host_xashds_hacks") != 0 {
        e.cbuf_insert(&format!("rcon load {}\n", arg));
        e.cbuf_add("connect 127.0.0.1\n");
        return;
    }
    if e.is_dedicated() {
        e.inactivate_clients();
        e.deactivate_server();
    }
    e.load_game(&arg);
    if e.is_dedicated() {
        e.activate_server();
    }
}

/// `SV_QuickLoad_f`
pub fn sv_quick_load_f<E: CmdEngine + ServerHost>(e: &mut E) {
    e.cbuf_add("echo Quick Loading...; wait; load quick");
}

/// `SV_Save_f` — при argc=1 имя "new"; ds-hacks ветка в C использует Cmd_Argv(1) даже при argc=1 (пусто) — сохранено.
pub fn sv_save_f<E: CmdEngine + ServerHost>(e: &mut E) {
    let name = match e.argc() {
        1 => "new".to_owned(),
        2 => e.argv(1),
        _ => {
            e.msg("Usage: save <savename>\n");
            return;
        }
    };
    if e.cvar_int("host_xashds_hacks") != 0 {
        e.cbuf_insert(&format!("rcon save {}\n", e.argv(1)));
        return;
    }
    e.save_game(&name);
}

/// `SV_QuickSave_f`
pub fn sv_quick_save_f<E: CmdEngine + ServerHost>(e: &mut E) {
    e.cbuf_add("echo Quick Saving...; wait; save quick");
}

/// `SV_DeleteSave_f`
pub fn sv_delete_save_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.argc() != 2 {
        e.msg("Usage: killsave <name>\n");
        return;
    }
    let arg = e.argv(1);
    e.fs_delete(&format!("save/{}.sav", arg));
    e.fs_delete(&format!("save/{}.bmp", arg));
}

/// `SV_AutoSave_f`
pub fn sv_auto_save_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.argc() != 1 {
        e.msg("Usage: autosave\n");
        return;
    }
    e.save_game("autosave");
}

// ------------------------------------------------------------- changelevel / restart / reload

/// `SV_ChangeLevel_f`
pub fn sv_change_level_f<E: CmdEngine + ServerHost>(e: &mut E) {
    let mut c = e.argc();
    if c < 2 {
        e.msg("Usage: changelevel <map> [landmark]\n");
        return;
    }
    if e.cvar_int("host_xashds_hacks") != 0 {
        e.cbuf_insert(&format!(
            "rcon changelevel {} {}\n",
            e.argv(1),
            e.argv(2)
        ));
        return;
    }
    let mapname = e.argv(1);
    let spawn_entity = if e.maxclients() == 1 {
        e.sp_entity()
    } else {
        e.mp_entity()
    };
    let landmark_arg = e.argv(2);
    let flags = e.map_is_valid(&mapname, &spawn_entity, &landmark_arg);
    if flags & MAP_INVALID_VERSION != 0 {
        e.msg(&format!(
            "SV_ChangeLevel: Map {} is invalid or not supported\n",
            mapname
        ));
        return;
    }
    if flags & MAP_IS_EXIST == 0 {
        e.msg(&format!("SV_ChangeLevel: Map {} doesn't exist\n", mapname));
        return;
    }
    if c >= 3 && flags & MAP_HAS_LANDMARK == 0 {
        if e.cvar_int("sv_validate_changelevel") != 0 {
            e.msg_dev(
                D_INFO,
                &format!(
                    "SV_ChangeLevel: map {} exists but doesn't contain\n",
                    mapname
                ),
            );
            e.msg_dev(
                D_INFO,
                &format!(
                    "landmark with name {}. Run classic Quake changelevel.\n",
                    landmark_arg
                ),
            );
            c = 2; // reduce args
        }
    }
    if c >= 3 && q_stricmp(&e.server_name(), &e.argv(1)) {
        e.msg_dev(D_INFO, "SV_ChangeLevel: Can't changelevel with same map. Ignored.\n");
        return;
    }
    if c == 2 && flags & MAP_HAS_SPAWNPOINT == 0 {
        if e.cvar_int("sv_validate_changelevel") != 0 {
            e.msg_dev(
                D_INFO,
                &format!(
                    "SV_ChangeLevel: Map {} doesn't have a valid spawnpoint. Ignored.\n",
                    mapname
                ),
            );
            return;
        }
    }
    if e.net_framenum() < 30 {
        if e.cvar_int("sv_validate_changelevel") != 0 && !e.is_dedicated() {
            e.msg_dev(D_INFO, "SV_ChangeLevel: An infinite changelevel detected.\n");
            e.msg_dev(
                D_INFO,
                "Changelevel will be disabled until the next save\\restore.\n",
            );
            return;
        }
    }
    if e.server_state() != ServerState::Active {
        e.msg_dev(D_INFO, "Only the server may changelevel\n");
        return;
    }
    e.begin_loading_plaque(false);
    if e.server_background() {
        e.cbuf_add(&format!("map {}\n", mapname));
        return;
    }
    if c == 2 {
        e.change_level(false, &mapname, "");
    } else {
        e.change_level(true, &mapname, &landmark_arg);
    }
}

/// `SV_ChangeLevel2_f` — Half-Life style: без landmark/spawnpoint-проверок и без ss_active-гейта.
pub fn sv_change_level2_f<E: CmdEngine + ServerHost>(e: &mut E) {
    let c = e.argc();
    if c < 2 {
        e.msg("Usage: changelevel2 <map> [landmark]\n");
        return;
    }
    if e.cvar_int("host_xashds_hacks") != 0 {
        e.cbuf_insert(&format!(
            "rcon changelevel2 {} {}\n",
            e.argv(1),
            e.argv(2)
        ));
        return;
    }
    let mapname = e.argv(1);
    let spawn_entity = if e.maxclients() == 1 {
        e.sp_entity()
    } else {
        e.mp_entity()
    };
    let landmark_arg = e.argv(2);
    let flags = e.map_is_valid(&mapname, &spawn_entity, &landmark_arg);
    if flags & MAP_INVALID_VERSION != 0 {
        e.msg(&format!(
            "SV_ChangeLevel: Map {} is invalid or not supported.\n",
            mapname
        ));
        return;
    }
    if flags & MAP_IS_EXIST == 0 {
        e.msg(&format!("SV_ChangeLevel: Map {} doesn't exist.\n", mapname));
        return;
    }
    if c >= 3 && q_stricmp(&e.server_name(), &e.argv(1)) {
        e.msg_dev(D_INFO, "SV_ChangeLevel: Can't changelevel with same map. Ignored.\n");
        return;
    }
    if e.net_framenum() < 30 {
        if e.cvar_int("sv_validate_changelevel") != 0 {
            e.msg_dev(D_INFO, "SV_ChangeLevel: An infinite changelevel detected.\n");
            e.msg_dev(
                D_INFO,
                "Changelevel will be disabled until the next save\\restore.\n",
            );
            return;
        }
    }
    // ss_active-проверка в C закомментирована
    e.begin_loading_plaque(false);
    e.change_level(true, &mapname, &landmark_arg);
}

/// `SV_Restart_f`
pub fn sv_restart_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.server_state() != ServerState::Active {
        return;
    }
    let name = e.server_name();
    if e.server_background() {
        e.cbuf_add(&format!("map_background {}\n", name));
    } else {
        e.cbuf_add(&format!("map {}\n", name));
    }
}

/// `SV_Reload_f`
pub fn sv_reload_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.server_state() != ServerState::Active || e.server_background() {
        return;
    }
    match e.get_latest_save() {
        Some(save) => {
            let loadname = fs_file_base(&save);
            e.cbuf_add(&format!("load {}\n", loadname));
        }
        None => e.cbuf_add("newgame\n"),
    }
}

// ------------------------------------------------------------- kick / entpatch / status

/// `SV_Kick_f`
pub fn sv_kick_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if !e.active_server() {
        e.msg("Can't kick when not running local server.");
        return;
    }
    if e.argc() < 2 {
        e.msg("Usage: kick <#id|name> [reason]\n");
        return;
    }
    let param = e.argv(1);
    let found = if param.starts_with('#')
        && param.len() > 1
        && param[1..].bytes().next().map(|c| c.is_ascii_digit()).unwrap_or(false)
    {
        e.find_client_by_userid(q_atoi(&param[1..]))
    } else {
        e.find_client_by_name(&param)
    };
    let idx = match found {
        Some(i) => i,
        None => {
            e.msg("Client is not on the server\n");
            return;
        }
    };
    let clients = e.clients();
    let cl = match clients.get(idx) {
        Some(c) => c.clone(),
        None => {
            e.msg("Client is not on the server\n");
            return;
        }
    };
    if cl.is_loopback {
        e.msg("The local player cannot be kicked!\n");
        return;
    }
    let reason = e.argv(2);
    if !reason.is_empty() {
        sv_client_printf(
            e,
            idx,
            PRINT_HIGH,
            &format!("You were kicked from the game with message: \"{}\"\n", reason),
        );
    } else {
        sv_client_printf(e, idx, PRINT_HIGH, "You were kicked from the game\n");
    }
    // C копирует name/adr/userid/clientId до DropClient (cl после дропа ещё жив).
    let name = cl.name.clone();
    let userid = cl.userid;
    let client_id = e.client_id_string(idx);
    let useragent = cl.useragent.clone();

    e.drop_client(idx);

    if !reason.is_empty() {
        sv_broadcast_printf(
            e,
            PRINT_HIGH,
            &format!("{} was kicked with message: \"{}\"\n", name, reason),
        );
        e.log_printf(&format!(
            "Kick: \"{}<{}><{}><>\" was kicked by \"Console\" (message \"{}\")\n",
            name, userid, client_id, reason
        ));
    } else {
        sv_broadcast_printf(e, PRINT_HIGH, &format!("{} was kicked\n", name));
        e.log_printf(&format!(
            "Kick: \"{}<{}><{}><>\" was kicked by \"Console\"\n",
            name, userid, client_id
        ));
    }
    if !useragent.is_empty() {
        if !reason.is_empty() {
            e.out_of_band_print(idx, &format!("errormsg\nKicked with message:\n{}\n", reason));
        } else {
            e.out_of_band_print(idx, "errormsg\nYou were kicked from the game\n");
        }
    }
    let now = e.realtime();
    e.set_client_lastmessage(idx, now);
}

/// `SV_EntPatch_f`
pub fn sv_ent_patch_f<E: CmdEngine + ServerHost>(e: &mut E) {
    let mapname = if e.argc() < 2 {
        if e.server_state() != ServerState::Dead {
            e.server_name()
        } else {
            e.msg("Usage: entpatch <mapname>\n");
            return;
        }
    } else {
        e.argv(1)
    };
    e.write_entity_patch(&mapname);
}

/// `SV_Status_f`
pub fn sv_status_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if !e.has_clients() || e.server_background() {
        e.msg("^3No server running.\n");
        return;
    }
    let name = e.server_name();
    e.msg(&format!("map: {}\n", name));
    e.msg("num score ping    name                             lastmsg   address               port  \n");
    e.msg("--- ----- ------- -------------------------------- --------- --------------------- ------\n");
    let clients = e.clients();
    let max = e.maxclients();
    let now = e.realtime();
    for (i, cl) in clients.iter().enumerate() {
        if (i as i32) >= max {
            break;
        }
        if cl.state == ClientState::Free {
            continue;
        }
        e.msg(&format!("{:3} ", cl.userid));
        e.msg(&format!("{:5} ", cl.frags));
        if cl.state == ClientState::Connected {
            e.msg("Connect");
        } else if cl.state == ClientState::Zombie {
            e.msg("Zombie ");
        } else if cl.fakeclient {
            e.msg("Bot   ");
        } else if cl.is_loopback {
            e.msg("Local ");
        } else {
            let ping = (cl.ping.min(9999.0)) as i32;
            e.msg(&format!("{:7} ", ping));
        }
        e.msg(&cl.name);
        let l = 33i64 - cl.name.len() as i64;
        if l > 0 {
            e.msg(&" ".repeat(l as usize));
        }
        e.msg(&format!("{:9} ", fmt_g(now - cl.lastmessage)));
        // C: "%9g " — ширина 9; fmt_g выше уже без паддинга, дополняем до 9.
        let addr = cl.address.clone();
        e.msg(&addr);
        let l2 = 22i64 - addr.len() as i64;
        if l2 > 0 {
            e.msg(&" ".repeat(l2 as usize));
        }
        e.msg(&format!("{:5}", cl.qport));
        e.msg("\n");
    }
    e.msg("\n");
}

/// `SV_ConSay_f` — dedicated-only (регистрация в Init).
pub fn sv_con_say_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.argc() < 2 {
        return;
    }
    if !e.has_clients() || e.server_background() {
        e.msg("^3No server running.\n");
        return;
    }
    let mut text = String::from("console: ");
    let mut p = e.args();
    if p.starts_with('"') {
        p.remove(0);
        p.pop(); // C: p[strlen(p)-1]=0 — на пустой строке UB; здесь безопасный no-op
    }
    text.push_str(&p);
    let clients = e.clients();
    let max = e.maxclients();
    let line = format!("{}\n", text);
    for (i, client) in clients.iter().enumerate() {
        if (i as i32) >= max {
            break;
        }
        if client.state != ClientState::Spawned {
            continue;
        }
        sv_client_printf(e, i, PRINT_CHAT, &line);
    }
}

/// `SV_Heartbeat_f`
pub fn sv_heartbeat_f<E: CmdEngine + ServerHost>(e: &mut E) {
    e.set_last_heartbeat_deadline(MAX_HEARTBEAT);
}

/// `SV_ServerInfo_f`
pub fn sv_server_info_f<E: CmdEngine + ServerHost>(e: &mut E) {
    e.msg("Server info settings:\n");
    let s = e.serverinfo_string();
    info_print(e, &s);
}

/// `SV_LocalInfo_f`
pub fn sv_local_info_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.argc() > 3 {
        e.msg("Usage: localinfo [ <key> [value] ]\n");
        return;
    }
    if e.argc() == 1 {
        e.msg("Local info settings:\n");
        let s = e.localinfo_string();
        info_print(e, &s);
        return;
    }
    if e.argc() == 2 {
        let key = e.argv(1);
        let s = e.localinfo_string();
        let value = info_value_for_key(&s, &key);
        e.msg(&format!(
            "{}: {}\n",
            key,
            if value.is_empty() { "Key not exists" } else { value.as_str() }
        ));
        return;
    }
    let key = e.argv(1);
    if key.starts_with('*') {
        e.msg("Star variables cannot be changed.\n");
        return;
    }
    let value = e.argv(2);
    let mut s = e.localinfo_string();
    match info_set_value_for_key(&mut s, &key, &value, MAX_LOCALINFO) {
        Ok(_) => {}
        Err(msg) => e.msg_dev(D_ERROR, &msg),
    }
    e.set_localinfo_string(s);
}

/// `SV_ClientInfo_f`
pub fn sv_client_info_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.argc() != 2 {
        e.msg("Usage: clientinfo <userid>\n");
        return;
    }
    if !sv_set_player(e) {
        return;
    }
    let cl = e.current_player().unwrap_or_default();
    e.msg("userinfo\n");
    e.msg("--------\n");
    info_print(e, &cl.userinfo);
}

/// `SV_ClientUserAgent_f`
pub fn sv_client_user_agent_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.argc() != 2 {
        e.msg("Usage: clientuseragent <userid>\n");
        return;
    }
    if !sv_set_player(e) {
        return;
    }
    let cl = e.current_player().unwrap_or_default();
    e.msg("useragent\n");
    e.msg("---------\n");
    info_print(e, &cl.useragent);
}

/// `SV_KillServer_f` — dedicated-only (регистрация в Init).
pub fn sv_kill_server_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if !e.svs_initialized() {
        return;
    }
    e.set_finalmsg("Server was killed");
    e.shutdown(false);
    e.net_config(false, false);
}

/// `SV_PlayersOnly_f`
pub fn sv_players_only_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.cvar_int("sv_cheats") == 0 {
        return;
    }
    let flags = e.hostflags() ^ SVF_PLAYERSONLY;
    e.set_hostflags(flags);
    if flags & SVF_PLAYERSONLY == 0 {
        // В C уровень — D_INFO (=1), не PRINT_*; сохранено как есть.
        sv_broadcast_printf(e, D_INFO, "Resume server physics\n");
    } else {
        sv_broadcast_printf(e, D_INFO, "Freeze server physics\n");
    }
}

/// `SV_EdictsInfo_f`
pub fn sv_edicts_info_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.server_state() != ServerState::Active {
        e.msg("^3No server running.\n");
        return;
    }
    let active = e.number_of_entities();
    let total = e.max_entities();
    e.msg(&format!("{:5} used edicts\n", active));
    e.msg(&format!("{:5} free edicts\n", total - active));
    e.msg(&format!("{:5} total\n", total));
}

/// `SV_EntityInfo_f` — формат C: `%.f` (0 знаков после точки).
pub fn sv_entity_info_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if e.server_state() != ServerState::Active {
        e.msg("^3No server running.\n");
        return;
    }
    let edicts = e.edicts();
    for (i, ent) in edicts.iter().enumerate() {
        if !ent.valid {
            continue;
        }
        e.msg(&format!(
            "{:5} origin: {:.0} {:.0} {:.0}",
            i, ent.origin[0], ent.origin[1], ent.origin[2]
        ));
        if let Some(v) = &ent.classname {
            e.msg(&format!(", class: {}", v));
        }
        if let Some(v) = &ent.globalname {
            e.msg(&format!(", global: {}", v));
        }
        if let Some(v) = &ent.targetname {
            e.msg(&format!(", name: {}", v));
        }
        if let Some(v) = &ent.target {
            e.msg(&format!(", target: {}", v));
        }
        if let Some(v) = &ent.model {
            e.msg(&format!(", model: {}", v));
        }
        e.msg("\n");
    }
}

/// `SV_SendReconnect_f`
pub fn sv_send_reconnect_f<E: CmdEngine + ServerHost>(e: &mut E) {
    let message = if e.argc() > 1 {
        e.argv(1)
    } else {
        "Reconnect by console request!\n".to_owned()
    };
    e.final_message(&message, true);
}

/// `SV_DumpPrecache_f`
pub fn sv_dump_precache_f<E: CmdEngine + ServerHost>(e: &mut E) {
    let lists = e.precache_lists();
    let mut out = String::new();
    // Внутренний цикл C: index от 1, пока precache[index][0] != 0 (стоп на пустой).
    for (idx, m) in lists.models.iter().enumerate() {
        if idx == 0 {
            continue;
        }
        if idx >= MAX_MODELS || m.is_empty() {
            break;
        }
        if m.starts_with('*') {
            continue; // internal bmodel
        }
        out.push_str(&format!("{}\n", m));
    }
    for (idx, s) in lists.sounds.iter().enumerate() {
        if idx == 0 {
            continue;
        }
        if idx >= MAX_SOUNDS || s.is_empty() {
            break;
        }
        out.push_str(&format!("sound/{}\n", s));
    }
    for (idx, s) in lists.events.iter().enumerate() {
        if idx == 0 {
            continue;
        }
        if idx >= MAX_EVENTS || s.is_empty() {
            break;
        }
        out.push_str(&format!("{}\n", s));
    }
    for (idx, s) in lists.files.iter().enumerate() {
        if idx == 0 {
            continue;
        }
        if idx >= MAX_CUSTOM || s.is_empty() {
            break;
        }
        out.push_str(&format!("{}\n", s));
    }
    if !e.write_text_file("precache-dump.txt", &out) {
        e.msg("Could not write precache-dump.txt\n");
        return;
    }
    e.msg("Successfully created precache-dump.txt\n");
}

/// `SV_DumpResList_f` — в C успешное сообщение ошибочно про precache-dump.txt; сохранено.
pub fn sv_dump_res_list_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if !e.resourcelist_cached() {
        e.update_resource_list();
    }
    let list = e.resource_list();
    let mut out = String::new();
    for entry in &list {
        if entry.is_sound {
            out.push_str(&format!("sound/{}\n", entry.name));
        } else {
            out.push_str(&format!("{}\n", entry.name));
        }
    }
    if !e.write_text_file("reslist-dump.txt", &out) {
        e.msg("Could not write reslist-dump.txt\n");
        return;
    }
    e.msg("Successfully created precache-dump.txt\n");
}

/// `SV_UpdateResourceList` — зарегистрированная команда `updatereslist`
/// (тело — в другом файле C; здесь только диспетч на хук хоста).
pub fn sv_update_resource_list<E: CmdEngine + ServerHost>(e: &mut E) {
    e.update_resource_list();
}

/// `Rcon_Redirect_f`
pub fn rcon_redirect_f<E: CmdEngine + ServerHost>(e: &mut E) {
    if !e.redirect_target() {
        e.msg("redirect is only valid from rcon\n");
        return;
    }
    let mut lines = 2000;
    if e.argc() == 2 {
        lines = q_atoi(&e.argv(1));
    }
    e.set_redirect_lines(lines);
    e.msg(&format!("Redirection enabled for next {} lines\n", lines));
}

// ------------------------------------------------------------- registration

/// Команды `SV_InitOperatorCommands`, регистрируемые всегда (32, дословно).
pub const OPERATOR_COMMANDS_ALWAYS: &[(&str, &str)] = &[
    ("heartbeat", "send a heartbeat to the master server"),
    ("kick", "kick a player off the server by number or name"),
    ("status", "print server status information"),
    ("serverinfo", "print server settings"),
    ("localinfo", "print local info settings"),
    ("clientinfo", "print user infostring (player num required)"),
    ("clientuseragent", "print user agent (player num required)"),
    ("playersonly", "freezes physics, except for players"),
    ("map", "start new level"),
    ("maps", "list maps"),
    ("newgame", "begin new game"),
    ("endgame", "end current game, takes ending message"),
    ("killgame", "end current game"),
    ("hazardcourse", "start a Hazard Course"),
    ("sendreconnect", "send reconnect message to clients"),
    ("changelevel", "change level"),
    ("changelevel2", "change level, in Half-Life style"),
    ("restart", "restart current level"),
    ("reload", "continue from latest save or restart level"),
    ("entpatch", "write entity patch to allow external editing"),
    ("edicts_info", "show info about edicts"),
    ("entity_info", "show more info about edicts"),
    ("save", "save the game to a file"),
    ("load", "load a saved game file"),
    ("savequick", "save the game to the quicksave"),
    ("loadquick", "load a quick-saved game file"),
    ("killsave", "delete a saved game file and saveshot"),
    ("autosave", "save the game to 'autosave' file"),
    ("redirect", "force enable rcon redirection"),
    ("updatereslist", "force update server resource list"),
    ("dumpreslist", "dump resource list to reslist-dump.txt"),
    ("dumpprecache", "dump precached resources to precache-dump.txt"),
];

/// Дополнительно при dedicated (3, дословно).
pub const OPERATOR_COMMANDS_DEDICATED: &[(&str, &str)] = &[
    ("say", "send a chat message to everyone on the server"),
    ("killserver", "shutdown current server"),
    ("startdefaultmap", "start default map in dedicated server"),
];

/// Дополнительно при НЕ dedicated (1, дословно).
pub const OPERATOR_COMMANDS_NOT_DEDICATED: &[(&str, &str)] =
    &[("map_background", "set background map")];

/// `SV_KillOperatorCommands`: всегда снимаемые (19, дословно; сюда НЕ входят
/// localinfo/clientuseragent/maps/save/load/... и redirect/updatereslist/dump* —
/// как в C, они остаются зарегистрированы при dedicated).
pub const KILL_OPERATOR_COMMANDS_ALWAYS: &[&str] = &[
    "heartbeat",
    "kick",
    "status",
    "serverinfo",
    "clientinfo",
    "playersonly",
    "map",
    "newgame",
    "endgame",
    "killgame",
    "hazardcourse",
    "changelevel",
    "changelevel2",
    "restart",
    "reload",
    "entpatch",
    "edicts_info",
    "entity_info",
    "sendreconnect",
];

/// Дополнительно снимаемые при dedicated (3, дословно).
pub const KILL_OPERATOR_COMMANDS_DEDICATED: &[&str] = &["say", "killserver", "startdefaultmap"];

/// Дополнительно снимаемые при НЕ dedicated (7, дословно).
pub const KILL_OPERATOR_COMMANDS_NOT_DEDICATED: &[&str] = &[
    "map_background", "save", "load", "savequick", "loadquick", "killsave", "autosave",
];

/// `SV_InitOperatorCommands`
pub fn sv_init_operator_commands<E: CmdEngine + ServerHost>(e: &mut E) {
    for &(name, desc) in OPERATOR_COMMANDS_ALWAYS {
        e.register(name, desc);
    }
    if e.is_dedicated() {
        for &(name, desc) in OPERATOR_COMMANDS_DEDICATED {
            e.register(name, desc);
        }
    } else {
        for &(name, desc) in OPERATOR_COMMANDS_NOT_DEDICATED {
            e.register(name, desc);
        }
    }
}

/// `SV_KillOperatorCommands` — включая C-к quirks набора (см. константы выше).
pub fn sv_kill_operator_commands<E: CmdEngine + ServerHost>(e: &mut E) {
    for &name in KILL_OPERATOR_COMMANDS_ALWAYS {
        e.remove_command(name);
    }
    if e.is_dedicated() {
        for &name in KILL_OPERATOR_COMMANDS_DEDICATED {
            e.remove_command(name);
        }
    } else {
        for &name in KILL_OPERATOR_COMMANDS_NOT_DEDICATED {
            e.remove_command(name);
        }
    }
}
