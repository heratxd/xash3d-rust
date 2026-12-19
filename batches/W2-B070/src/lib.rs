//! Порт `xash3d/engine/server/sv_init.c` (814 строк): инициализация/спавн
//! сервера — map load sequence, precache-таблицы, activate/deactivate,
//! level init, init game/new game.
//!
//! Чистая init-state логика реализована реально и тестируемо: precache
//! индексы (dedupe case-insensitive, `!`-префиксы, сброс resource cache,
//! лимиты MAX_*), выбор entity script по времени файлов `.ent` vs `.bsp`,
//! обрезка `numEntities` в `SV_FreeOldEntities`, расчёт `numFrames` и
//! settle-physics в `SV_ActivateServer`, cvar-логика `SV_InitGame`
//! (deathmatch/teamplay/coop, `maxplayers`, `SV_UPDATE_BACKUP`,
//! `num_client_entities`), wipe/restore состояния в `SV_SpawnServer`,
//! `skill` rounding/bounding, reset полей в `SV_DeactivateServer`.
//!
//! Движковые зависимости (FS, world/model, game DLL, cvars, сеть,
//! консоль/лог) вынесены в локальный трейт [`SvInitHost`]
//! (`integrator: dedup`) с нейтральными дефолтами (REALIZATION: пустой
//! cvar/fs/world, no-op void-хуки, `load_progs`/`map_is_valid` = success-
//! путь вызывающих; боевой движок переопределяет). Глобалы C
//! (`svs`/`svgame`/`sv`/`SV_UPDATE_BACKUP`) собраны в одну структуру
//! [`ServerInit`].

/// `CS_SIZE` (common.h): размер одной config string, precache-имя режется до 63.
pub const CS_SIZE: usize = 64;
/// `MAX_MODEL_BITS` / `MAX_MODELS` (protocol.h).
pub const MAX_MODEL_BITS: i32 = 11;
pub const MAX_MODELS: usize = 1 << MAX_MODEL_BITS;
/// `MAX_SOUND_BITS` / `MAX_SOUNDS`.
pub const MAX_SOUND_BITS: i32 = 11;
pub const MAX_SOUNDS: usize = 1 << MAX_SOUND_BITS;
/// `MAX_EVENT_BITS` / `MAX_EVENTS`.
pub const MAX_EVENT_BITS: i32 = 10;
pub const MAX_EVENTS: usize = 1 << MAX_EVENT_BITS;
/// `MAX_CUSTOM` (protocol.h).
pub const MAX_CUSTOM: usize = 1024;
/// `MAX_CLIENT_BITS` / `MAX_CLIENTS` (protocol.h).
pub const MAX_CLIENT_BITS: i32 = 5;
pub const MAX_CLIENTS: i32 = 1 << MAX_CLIENT_BITS;
/// `SINGLEPLAYER_BACKUP` / `MULTIPLAYER_BACKUP` (netchan.h).
pub const SINGLEPLAYER_BACKUP: i32 = 16;
pub const MULTIPLAYER_BACKUP: i32 = 128;
/// `MAX_HEARTBEAT` (common.h): `svs.last_heartbeat` при старте игры.
pub const MAX_HEARTBEAT: f64 = -99999.0;
/// `svc_soundindex` / `svc_modelindex` / `svc_eventindex` (protocol.h).
pub const SVC_SOUNDINDEX: i32 = 28;
pub const SVC_MODELINDEX: i32 = 31;
pub const SVC_EVENTINDEX: i32 = 34;
/// `FL_KILLME` (common/const.h): `(1U << 30)`.
pub const FL_KILLME: u32 = 1 << 30;
/// Флаги cvar (`CVAR_LATCH`/`CVAR_READ_ONLY`, crtlib.h).
pub const CVAR_LATCH: i32 = 1 << 15;
pub const CVAR_READ_ONLY: i32 = 1 << 16;
/// Длина C `string` (char[256]) для `sv.name`/`sv.startspot`/`entfilename`.
pub const STRING_LEN: usize = 256;

// ============================ dedup типы (integrator: dedup) ============================

/// `sv_state_t` (server.h): `ss_dead=0, ss_loading=1, ss_active=2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SvState {
    #[default]
    Dead,
    Loading,
    Active,
}
impl SvState {
    pub fn as_c_int(self) -> i32 {
        match self {
            SvState::Dead => 0,
            SvState::Loading => 1,
            SvState::Active => 2,
        }
    }
    pub fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(SvState::Dead),
            1 => Some(SvState::Loading),
            2 => Some(SvState::Active),
            _ => None,
        }
    }
}

/// `cl_state_t` (server.h): порядок важен (`>= cs_connected`, `> cs_connected`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ClientState {
    #[default]
    Free,
    Zombie,
    Connected,
    Spawned,
}
impl ClientState {
    pub fn as_c_int(self) -> i32 {
        match self {
            ClientState::Free => 0,
            ClientState::Zombie => 1,
            ClientState::Connected => 2,
            ClientState::Spawned => 3,
        }
    }
    pub fn from_c_int(v: i32) -> Option<Self> {
        match v {
            0 => Some(ClientState::Free),
            1 => Some(ClientState::Zombie),
            2 => Some(ClientState::Connected),
            3 => Some(ClientState::Spawned),
            _ => None,
        }
    }
}

/// Минимальный `model_t` (dedup mod_local.h): только поля, читаемые sv_init.c.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WorldModel {
    pub name: String,
    /// Внутренние entities из BSP (`worldmodel->entities`).
    pub entities: String,
    pub numsubmodels: i32,
}

/// Результат `Mod_LoadWorld(path, &checksum, multiplayer)` (dedup).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoadedWorld {
    pub checksum: u32,
    pub model: WorldModel,
}

/// Минимальный `edict_t` (dedup edict.h): `free` (`SV_IsValidEdict`) + `v.flags`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Edict {
    pub free: bool,
    pub flags: u32,
}

/// Минимальный `globalvars_t` (dedup eiface.h): поля, трогаемые sv_init.c.
/// `mapname`/`startspot` — `string_t` (оффсет в string pool, `0` = пусто).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Globals {
    pub max_clients: i32,
    pub max_entities: i32,
    pub changelevel: bool,
    pub frametime: f32,
    pub time: f64,
    pub startspot: u32,
    pub mapname: u32,
    pub deathmatch: i32,
    pub teamplay: i32,
    pub coop: i32,
}

/// Минимальный `movevars_t` (dedup pm_movevars.h): в sv_init.c только memset.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MoveVars {
    pub time: f64,
    pub frametime: f32,
}

/// Минимальный `sv_client_t` (dedup server.h): слот клиента.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClientSlot {
    pub state: ClientState,
    /// `frames != NULL` (указатель в C; здесь — флаг наличия аллокации).
    pub frames_present: bool,
    pub delta_sequence: i32,
    /// Индекс edict игрока (`EDICT_NUM(i+1)`, `-1` до `SV_InitGame`).
    pub edict_index: i32,
}

/// `server_static_t svs` (server.h, dedup).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ServerStatic {
    pub initialized: bool,
    pub timestart: f64,
    pub spawncount: i32,
    pub clients: Vec<ClientSlot>,
    pub num_client_entities: i32,
    /// Размер аллокации `packet_entities` (`num_client_entities` элементов).
    pub packet_entities_len: i32,
    /// Размер аллокации `baselines` (`GI->max_edicts` элементов).
    pub baselines_len: i32,
    pub last_heartbeat: f64,
}

/// `svgame_static_t svgame` (server.h, dedup).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GameStatic {
    /// `hInstance != NULL` (game DLL загружена).
    pub has_instance: bool,
    pub num_entities: i32,
    pub globals: Globals,
    pub edicts: Vec<Edict>,
    pub oldmovevars: MoveVars,
}

/// `server_t sv` (server.h, dedup): per-level состояние, вайпится в SpawnServer.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    pub state: SvState,
    pub background: bool,
    pub loadgame: bool,
    pub changelevel: bool,
    pub time: f64,
    pub hostflags: i32,
    pub name: String,
    pub startspot: String,
    pub model_precache: Vec<String>,
    pub sound_precache: Vec<String>,
    pub files_precache: Vec<String>,
    pub event_precache: Vec<String>,
    /// `worldmodel != NULL`.
    pub worldmodel: Option<WorldModel>,
    pub checksum: u32,
    pub write_bad_message: bool,
    pub paused: bool,
    pub resourcelistcache: bool,
    /// `reslist.rescount` (сама resourcelist_t — в сетевом батче).
    pub reslist_rescount: i32,
    pub num_consistency_resources: i32,
    /// Эффективный entity-текст, переданный в `spawn_entities` из
    /// `sv_level_init` (свежий `.ent`-патч либо entities мира). Пустой
    /// до level init; геттеры спавна тогда падают на `worldmodel.entities`.
    pub spawned_entities_text: String,
}

impl Server {
    pub fn new() -> Self {
        Server {
            state: SvState::Dead,
            background: false,
            loadgame: false,
            changelevel: false,
            time: 0.0,
            hostflags: 0,
            name: String::new(),
            startspot: String::new(),
            model_precache: vec![String::new(); MAX_MODELS],
            sound_precache: vec![String::new(); MAX_SOUNDS],
            files_precache: vec![String::new(); MAX_CUSTOM],
            event_precache: vec![String::new(); MAX_EVENTS],
            worldmodel: None,
            checksum: 0,
            write_bad_message: false,
            paused: false,
            resourcelistcache: false,
            reslist_rescount: 0,
            num_consistency_resources: 0,
            spawned_entities_text: String::new(),
        }
    }
}
impl Default for Server {
    fn default() -> Self {
        Server::new()
    }
}

// ============================ хост-трейт (dedup) ============================

/// Внешние движковые зависимости sv_init.c (REALIZATION: нейтральные
/// дефолты). Реальный движок переопределяет всё; дефолты подобраны по
/// вызывающим в этом файле — пустой мир/cvar/fs (`0`/`false`/`None`/
/// пустые строки, `load_game_state=false` => спавн из entity script),
/// no-op void-хуки и success-путь там, где вызывающий выходит при
/// неудаче (`load_progs=true`, `map_is_valid=true` не ветирует).
/// Контракты: `host_error` в C не возвращается (`Host_Error` — longjmp),
/// поэтому нейтральный дефолт — `panic!` (не заглушка); если реализация
/// вернулась, вызывающий код возвращает `0`, как в C после недостижимого
/// return. `load_progs=true` => [`ServerInit`] ставит
/// `svgame.has_instance = true` (в C это делает сам `SV_LoadProgs`).
pub trait SvInitHost {
    // ---- cvars (Cvar_* / convar_t) ----
    fn cvar_int(&self, name: &str) -> i32 {
        let _ = name;
        0
    }
    fn cvar_float(&self, name: &str) -> f32 {
        let _ = name;
        0.0
    }
    fn cvar_string(&self, name: &str) -> String {
        let _ = name;
        String::new()
    }
    fn cvar_set_float(&mut self, name: &str, value: f32) {
        let _ = (name, value);
    }
    fn cvar_full_set(&mut self, name: &str, value: &str, flags: i32) {
        let _ = (name, value, flags);
    }
    fn cvar_reset(&mut self, name: &str) {
        let _ = name;
    }
    /// `convar_t.modified` (sv_maxclients и др.).
    fn cvar_modified(&self, name: &str) -> bool {
        let _ = name;
        false
    }
    fn cvar_clear_modified(&mut self, name: &str) {
        let _ = name;
    }
    // ---- консоль / лог / хост ----
    fn host_error(&mut self, msg: &str) {
        let _ = msg;
        panic!("{msg}")
    }
    fn msg_dev(&mut self, text: &str) {
        let _ = text;
    }
    fn msg(&mut self, text: &str) {
        let _ = text;
    }
    fn sys_warn(&mut self, text: &str) {
        let _ = text;
    }
    fn log_printf(&mut self, text: &str) {
        let _ = text;
    }
    fn log_open(&mut self) {
    }
    fn log_print_server_vars(&mut self) {
    }
    fn is_dedicated(&self) -> bool {
        false
    }
    fn is_in_menu(&self) -> bool {
        false
    }
    fn double_time(&self) -> f64 {
        0.0
    }
    fn host_set_server_state(&mut self, state: SvState) {
        let _ = state;
    }
    /// `Cmd_ExecuteString(cmd, src_command)`.
    fn execute_string(&mut self, cmd: &str) {
        let _ = cmd;
    }
    fn cbuf_add_text(&mut self, text: &str) {
        let _ = text;
    }
    fn cbuf_insert_text(&mut self, text: &str) {
        let _ = text;
    }
    /// `STRING(offset)` / `SV_GetString`.
    fn get_string(&self, offset: u32) -> String {
        let _ = offset;
        String::new()
    }
    /// `physinfo->modified = true` (cvar `@physinfo`).
    fn physinfo_set_modified(&mut self, value: bool) {
        let _ = value;
    }
    fn netchan_clear(&mut self, client_index: i32) {
        let _ = client_index;
    }
    fn master_add(&mut self) {
    }
    // ---- FS / world / model ----
    /// `FS_FileTime(name, gamedir)`; `None` = `(size_t)-1` (файла нет).
    fn fs_file_time(&self, name: &str, gamedir: bool) -> Option<u64> {
        let _ = (name, gamedir);
        None
    }
    /// `FS_LoadFile(name, NULL, true)`.
    fn fs_load_file(&self, name: &str) -> Option<String> {
        let _ = name;
        None
    }
    /// `Mod_LoadWorld(path, &checksum, multiplayer)` + `Mod_Handle(1)`.
    fn load_world(&mut self, path: &str, multiplayer: bool) -> LoadedWorld {
        let _ = (path, multiplayer);
        LoadedWorld::default()
    }
    fn register_model(&mut self, name: &str, index: i32) {
        let _ = (name, index);
    }
    fn sequence_on_level_load(&mut self, map_name: &str) {
        let _ = map_name;
    }
    fn clear_world(&mut self) {
    }
    /// `BF_Init(&buf, name, ...)` для datagram/reliable/multicast/signon/spectator.
    fn bf_init(&mut self, name: &str) {
        let _ = name;
    }
    /// `BF_WriteByte(svc_*) + BF_WriteUBitLong + BF_WriteString` в reliable_datagram.
    fn write_modelindex(&mut self, index: i32, name: &str) {
        let _ = (index, name);
    }
    fn write_soundindex(&mut self, index: i32, name: &str) {
        let _ = (index, name);
    }
    fn write_eventindex(&mut self, index: i32, name: &str) {
        let _ = (index, name);
    }
    // ---- game DLL / прочий движок ----
    /// `pfnPrecacheModel` (game API, внутри — `SV_ModelIndex`).
    fn pfn_precache_model(&mut self, name: &str) -> i32 {
        let _ = name;
        0
    }
    fn server_activate(&mut self, num_entities: i32, max_clients: i32) {
        let _ = (num_entities, max_clients);
    }
    fn server_deactivate(&mut self) {
    }
    fn reset_global_state(&mut self) {
    }
    fn register_encoders(&mut self) {
    }
    fn create_instanced_baselines(&mut self) {
    }
    /// `SV_BaselineForEntity` (sv_game.c) для валидного edict.
    fn baseline_for_entity(&mut self, entity_num: i32) {
        let _ = entity_num;
    }
    /// `SV_FreeEdict` (sv_game.c). [`ServerInit`] сам ставит `free=true`
    /// перед вызовом (цикл/trim в sv_init.c смотрят именно этот флаг).
    fn free_edict(&mut self, entity_num: i32) {
        let _ = entity_num;
    }
    fn spawn_entities(&mut self, map_name: &str, entities: Option<&str>) {
        let _ = (map_name, entities);
    }
    /// PFNSPAWN LIVE: static mapname для `globals.mapname`/`MAKE_STRING(sv.name)`
    /// при живом спавне (C `SV_SpawnEntities`). Дефолт пустой — вызывающие
    /// без DLL не трогают. Реальный хост переопределяет полем конфига.
    fn spawn_static_mapname(&self) -> String {
        String::new()
    }
    /// `SV_LoadGameState(level, 1)`: `true` = состояние загружено (спавн не нужен).


    fn load_game_state(&mut self, level: &str, create_players: bool) -> bool {
        let _ = (level, create_players);
        false
    }
    fn load_adjacent_ents(&mut self, old_level: &str, landmark: Option<&str>) {
        let _ = (old_level, landmark);
    }
    fn clear_save_dir(&mut self) {
    }
    fn set_string_array_mode(&mut self, dynamic: bool) {
        let _ = dynamic;
    }
    fn empty_string_pool(&mut self) {
    }
    fn clear_phys_ents(&mut self) {
    }
    fn free_edicts(&mut self) {
    }
    fn transfer_consistency_info(&mut self) -> i32 {
        0
    }
    fn physics(&mut self) {
    }
    fn update_movevars(&mut self, initialize: bool) {
        let _ = initialize;
    }
    fn init_edict(&mut self, entity_num: i32) {
        let _ = entity_num;
    }
    fn net_config(&mut self, multiplayer: bool, enable: bool) {
        let _ = (multiplayer, enable);
    }
    /// `SV_LoadProgs(gamedll)`: `true` = загружено (см. контракт трейта).
    fn load_progs(&mut self, gamedll: &str) -> bool {
        let _ = gamedll;
        true
    }
    fn unload_progs(&mut self) {
    }
    fn reset_library_error(&mut self) {
    }
    fn library_error(&self) -> String {
        String::new()
    }
    /// `SI.gamedll`.
    fn game_dll(&self) -> String {
        String::new()
    }
    /// `GI->max_edicts`.
    fn gameinfo_max_edicts(&self) -> i32 {
        0
    }
    /// `GI->sp_entity`.
    fn gameinfo_sp_entity(&self) -> String {
        String::new()
    }
    fn map_is_valid(&self, map_name: &str, spawn_entity: &str, landmark: Option<&str>) -> bool {
        let _ = (map_name, spawn_entity, landmark);
        true
    }
    fn delta_init(&mut self) {
    }
    fn cl_drop(&mut self) {
    }
    /// `SV_Shutdown(reconnect)`.
    fn sv_shutdown(&mut self, reconnect: bool) {
        let _ = reconnect;
    }
    fn stop_all_sounds(&mut self) {
    }
    fn mod_free_unused(&mut self) {
    }
}

/// Нейтральный хост: пустой impl трейта, все вызовы — нейтральные дефолты
/// [`SvInitHost`] (точка подключения движка у интегратора). Имя
/// `TodoSvInitHost` сохранено для совместимости API.
#[derive(Debug)]
pub struct TodoSvInitHost;
impl SvInitHost for TodoSvInitHost {}

/// Прозрачный алиас нейтрального хоста (REALIZATION).
pub type NeutralSvInitHost = TodoSvInitHost;

// ============================ RealSvInitHost (RUNTIME INTEGRATION) ============================

use std::collections::{HashMap, HashSet};
use w2_b039::CvarHost as _;

/// Консольный адаптер для [`w2_b043::CvarSystem`]: команды, зарегистрированные
/// через `Cvar_Init`/`Cmd_AddCommand`, и сообщения cvar-подсистемы.
#[derive(Debug, Default)]
pub struct RealCvarConsoleHost {
    pub messages: Vec<String>,
    pub commands: Vec<String>,
}

impl w2_b043::ConsoleHost for RealCvarConsoleHost {
    fn cmd_exists(&self, name: &str) -> bool {
        self.commands.iter().any(|c| c.eq_ignore_ascii_case(name))
    }
    fn msg(&mut self, text: &str) {
        self.messages.push(text.to_string());
    }
    fn add_command(&mut self, name: &str, _desc: &str) {
        if !self.cmd_exists(name) {
            self.commands.push(name.to_string());
        }
    }
}

/// [`w2_b054::ByteSource`] поверх [`w2_b045::Filesystem`] (search path, как в C).
struct FsByteSource<'a>(&'a w2_b045::Filesystem);

impl w2_b054::ByteSource for FsByteSource<'_> {
    fn load(&self, path: &str) -> Result<Vec<u8>, w2_b054::ModError> {
        self.0
            .load_file(path, false)
            .ok_or_else(|| w2_b054::ModError::FileNotFound(path.to_string()))
    }
    fn exists(&self, path: &str) -> bool {
        self.0.file_exists(path, false)
    }
}

fn bsp_path_for(map_name: &str) -> String {
    if map_name.to_ascii_lowercase().ends_with(".bsp") {
        fix_slashes(map_name)
    } else {
        format!("maps/{}.bsp", fix_slashes(map_name))
    }
}

/// `CRC32_MapFile` (crclib.c): в сингле (non-dedicated) — константа `'HSAX'`,
/// в мультиплеере — CRC32 по всем лампам, кроме ENTITIES (и PLANES при
/// BlueShift-свапе) исходного BSP.
pub fn map_file_checksum(bytes: &[u8], multiplayer: bool) -> u32 {
    if !multiplayer {
        return 0x4853_4158; // ('H'<<24)+('S'<<16)+('A'<<8)+'X'
    }
    let rd32 = |off: usize| -> u32 {
        bytes
            .get(off..off + 4)
            .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
            .unwrap_or(0)
    };
    if bytes.len() < 4 {
        return 0;
    }
    let version = rd32(0) as i32;
    let num_lumps = if version == w2_b054::XTBSP_VERSION { 17 } else { 15 };
    let ent_ofs = rd32(4);
    let ent_len = rd32(8);
    let blue_shift = ent_ofs <= 1024 && ent_len % w2_b054::DPLANE_SIZE as u32 == 0;
    let mut crc: u32 = 0xFFFF_FFFF;
    let mut process = |slice: &[u8]| {
        for &b in slice {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
    };
    for i in 0..num_lumps {
        if i == 0 || (blue_shift && i == 1) {
            continue;
        }
        let ofs = rd32(4 + i * 8) as usize;
        let len = rd32(8 + i * 8) as usize;
        let slice = bytes
            .get(ofs..ofs.saturating_add(len))
            .unwrap_or(&[]);
        process(slice);
    }
    crc ^ 0xFFFF_FFFF
}

/// Результат dlopen-пробы игровой DLL (`SV_LoadProgs`, sv_game.c:5183).
/// Проба только открывает библиотеку и резолвит 4 экспортированных
/// имени; ни одна функция DLL при этом НЕ вызывается — хендшейк
/// (`GiveFnptrsToDll` -> `GetEntityAPI2`/`GetEntityAPI` ->
/// `GetNewDLLFunctions` -> `pfnGameInit`) требует живых
/// `enginefuncs_t`/`globalvars_t` у интегратора (см. W2-B069).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameDllProbe {
    /// Как просили (`SI.gamedll` / аргумент `load_progs`).
    pub requested: String,
    /// Полный хостовый путь после `FS_FindLibrary` (`w2_b045`); для
    /// абсолютного пути — он сам.
    pub resolved_path: String,
    /// Хэндл `dlopen` (`w3_b081::dlopen_native`), 0 = не открыта.
    pub handle: usize,
    pub give_fnptrs_to_dll: bool,
    pub get_entity_api: bool,
    /// Немангленое имя `GetEntityAPI2` (у ReGameDLL `cs_amd64.so` оно
    /// только в C++-мангле `_Z13GetEntityAPI2P13DLL_FUNCTIONSPi`).
    pub get_entity_api2: bool,
    pub get_new_dll_functions: bool,
}

/// Конкретный [`SvInitHost`] поверх соседних батчей: FS — `w2_b045`, cvars —
/// `w2_b043`, консоль/буфер команд — `w2_b039`, мир/модели — `w2_b054`.
/// Хуки игровых/физических/сетевых подсистем (другой периметр, вне списка
/// этого батча) ведут наблюдаемое состояние хоста (счётчики, очереди,
/// последние вызовы) вместо пустых тел; `load_progs` — success-путь по
/// контракту трейта (загрузчик DLL — периметр W3-B081).
pub struct RealSvInitHost {
    pub fs: w2_b045::Filesystem,
    pub cvars: w2_b043::CvarSystem,
    pub console: RealCvarConsoleHost,
    pub cmd: w2_b039::CmdSystem,
    pub models: w2_b054::ModelRegistry,
    /// Зеркало cvar для `w2_b039` (`CvarHost`): все записи идут через методы
    /// этого хоста и синкаются в обе стороны.
    cmd_cvars: w2_b039::MemoryCvars,
    /// `convar_t.modified`, сброшенный через [`SvInitHost::cvar_clear_modified`]
    /// (в `w2_b043` нет публичного сброса флага; сеттеры хоста снимают пометку).
    cleared_modified: HashSet<String>,
    pub events: Vec<String>,
    pub errors: Vec<String>,
    pub sys_warnings: Vec<String>,
    pub dedicated: bool,
    pub in_menu: bool,
    pub server_state: SvState,
    pub string_pool: HashMap<u32, String>,
    pub physinfo_modified: bool,
    pub log_lines: Vec<String>,
    pub log_opened: bool,
    pub bf_buffers: Vec<String>,
    pub svc_modelindex: Vec<(i32, String)>,
    pub svc_soundindex: Vec<(i32, String)>,
    pub svc_eventindex: Vec<(i32, String)>,
    pub netchan_cleared: Vec<i32>,
    pub last_sequence_map: String,
    pub registered_models: Vec<(String, i32, bool)>,
    pub loaded_world: Option<Box<w2_b054::BrushModel>>,
    pub last_load_world: Option<(String, bool)>,
    pub precache_model_requests: Vec<String>,
    pub spawned_entities: Vec<(String, Option<String>)>,
    pub load_game_state_calls: Vec<(String, bool)>,
    pub adjacent_ents_calls: Vec<(String, Option<String>)>,
    pub init_edict_calls: Vec<i32>,
    pub baseline_calls: Vec<i32>,
    pub freed_edicts: Vec<i32>,
    pub movevars_updates: Vec<bool>,
    pub net_config_value: Option<(bool, bool)>,
    pub last_server_activate: Option<(i32, i32)>,
    pub last_shutdown_reconnect: Option<bool>,
    pub string_array_dynamic: Option<bool>,
    pub consistency_info_value: i32,
    pub master_add_count: u32,
    pub reset_global_state_count: u32,
    pub register_encoders_count: u32,
    pub instanced_baselines_count: u32,
    pub free_edicts_count: u32,
    pub clear_phys_count: u32,
    pub empty_string_pool_count: u32,
    pub clear_save_dir_count: u32,
    pub clear_world_count: u32,
    pub physics_count: u32,
    pub delta_init_count: u32,
    /// DELTA.LST: распарсенные таблицы игры (W2-B064); пусто = builtin.
    pub delta_tables: w2_b064::DeltaTables,
    /// DELTA.LST: ошибка парсинга последнего `delta_init` (пусто = ок/нет файла).
    pub delta_lst_error: String,
    pub cl_drop_count: u32,
    pub sv_shutdown_count: u32,
    pub stop_sounds_count: u32,
    pub unload_progs_count: u32,
    pub server_deactivate_count: u32,
    /// `SI.gamedll` (конфиг хоста; заполняет интегратор из gameinfo).
    pub game_dll_name: String,
    /// `GI->max_edicts` (конфиг хоста из gameinfo).
    pub max_edicts: i32,
    /// `GI->sp_entity` (конфиг хоста из gameinfo).
    pub sp_entity: String,
    pub library_error_text: String,
    pub progs_loaded: bool,
    pub progs_load_attempts: Vec<String>,
    /// Явный opt-in на legacy stub-success `load_progs` (true без загрузки):
    /// нужен только in-batch e2e без DLL. По умолчанию false — тогда
    /// `load_progs` честно пробует dlopen и возвращает false при
    /// незавершённом хендшейке (см. `GameDllProbe`).
    pub allow_stub_progs: bool,
    /// Хэндл dlopen игровой DLL; 0 = закрыта/не открывалась.
    pub game_dll_handle: usize,
    /// Последняя удачная проба DLL; `None` после `unload_progs`.
    pub game_dll_probe: Option<GameDllProbe>,
    /// `true` только когда интегратор реально выполнил полный хендшейк.
    /// В этом батче всегда false.
    pub game_dll_handshake_complete: bool,
    /// Точки спавна из последнего `spawn_entities` (парсинг текста;
    /// `pfnSpawn` DLL не вызывается).
    pub spawned_player_spawns: Vec<PlayerSpawn>,
    /// PFNSPAWN LIVE: настоящий хендшейк игровой DLL (W2-B069
    /// `handshake_game_dll`). Жив своим handle; `None` до `load_progs` и
    /// после `unload_progs`. Enginefuncs таблицы патчатся spawn-телами из
    /// W2-B069 перед каждым спавном (`install_spawn_enginefuncs`).
    pub game_handshake: Option<w2_b069::GameDllHandshake>,
    /// PFNSPAWN LIVE: живое состояние спавн-фазы (edict-пул + string-pool +
    /// precache-реестры). Создаётся при первом живом `spawn_entities`
    /// (размер пула = `max_edicts` хоста, минимум 16); переиспользуется
    /// между спавнами, пока хендшейк жив.
    pub spawn_state: Option<w2_b069::SpawnState>,
    /// PFNSPAWN LIVE: счётчик реально вызванных `DLL_FUNCTIONS.pfnSpawn`
    /// (включая worldspawn) за последний живой `spawn_entities`.
    pub pfn_spawn_calls: usize,
    /// PFNSPAWN LIVE: счётчик заспавненных сущностей (успешный `pfnSpawn`
    /// != -1 и нет FL_KILLME) за последний живой `spawn_entities`.
    pub spawned_edict_count: usize,
    /// PFNSPAWN LIVE: число заблокированных/убитых сущностей последнего
    /// живого спавна (pfnSpawn != 0-ответ/FL_KILLME/нет spawn-fn).
    pub spawn_inhibited: usize,
    /// PFNSPAWN LIVE: classname первой живой сущности (worldspawn).
    pub spawned_worldspawn_classname: String,
    /// PFNSPAWN LIVE: origin `info_player_start` из живых edict'ов
    /// (пост-spawn; `None`, если живого спавна не было).
    pub live_player_start_origin: Option<[f32; 3]>,
}

impl RealSvInitHost {
    /// Пустой FS задаётся вызывающим; cvar-система инициализируется как
    /// `Cvar_Init` + серверные cvar с дефолтами `sv_main.c`.
    pub fn new(fs: w2_b045::Filesystem) -> Self {
        let mut console = RealCvarConsoleHost::default();
        let mut cvars = w2_b043::CvarSystem::new();
        cvars.init(&mut console);
        let mut cmd = w2_b039::CmdSystem::with_builtins();
        let cmd_cvars = w2_b039::MemoryCvars::new();
        cmd.set_memory_cvars(cmd_cvars.clone());
        let mut host = RealSvInitHost {
            fs,
            cvars,
            console,
            cmd,
            models: w2_b054::ModelRegistry::new(),
            cmd_cvars,
            cleared_modified: HashSet::new(),
            events: Vec::new(),
            errors: Vec::new(),
            sys_warnings: Vec::new(),
            dedicated: false,
            in_menu: false,
            server_state: SvState::Dead,
            string_pool: HashMap::new(),
            physinfo_modified: false,
            log_lines: Vec::new(),
            log_opened: false,
            bf_buffers: Vec::new(),
            svc_modelindex: Vec::new(),
            svc_soundindex: Vec::new(),
            svc_eventindex: Vec::new(),
            netchan_cleared: Vec::new(),
            last_sequence_map: String::new(),
            registered_models: Vec::new(),
            loaded_world: None,
            last_load_world: None,
            precache_model_requests: Vec::new(),
            spawned_entities: Vec::new(),
            load_game_state_calls: Vec::new(),
            adjacent_ents_calls: Vec::new(),
            init_edict_calls: Vec::new(),
            baseline_calls: Vec::new(),
            freed_edicts: Vec::new(),
            movevars_updates: Vec::new(),
            net_config_value: None,
            last_server_activate: None,
            last_shutdown_reconnect: None,
            string_array_dynamic: None,
            consistency_info_value: 0,
            master_add_count: 0,
            reset_global_state_count: 0,
            register_encoders_count: 0,
            instanced_baselines_count: 0,
            free_edicts_count: 0,
            clear_phys_count: 0,
            empty_string_pool_count: 0,
            clear_save_dir_count: 0,
            clear_world_count: 0,
            physics_count: 0,
            delta_init_count: 0,
            delta_tables: w2_b064::DeltaTables::default(),
            delta_lst_error: String::new(),
            cl_drop_count: 0,
            sv_shutdown_count: 0,
            stop_sounds_count: 0,
            unload_progs_count: 0,
            server_deactivate_count: 0,
            game_dll_name: String::new(),
            max_edicts: 0,
            sp_entity: String::new(),
            library_error_text: String::new(),
            progs_loaded: false,
            progs_load_attempts: Vec::new(),
            allow_stub_progs: false,
            game_dll_handle: 0,
            game_dll_probe: None,
            game_dll_handshake_complete: false,
            spawned_player_spawns: Vec::new(),
            game_handshake: None,
            spawn_state: None,
            pfn_spawn_calls: 0,
            spawned_edict_count: 0,
            spawn_inhibited: 0,
            spawned_worldspawn_classname: String::new(),
            live_player_start_origin: None,
        };
        // Регистрация серверных переменных (sv_main.c): sv_maxclients и
        // maxplayers в C — один convar_t, здесь две записи с синком сеттеров.
        host.register_cvar(
            "sv_maxclients",
            "1",
            w2_b043::CVAR_LATCH | w2_b043::CVAR_SERVERNOTIFY,
        );
        host.register_cvar(
            "maxplayers",
            "1",
            w2_b043::CVAR_LATCH | w2_b043::CVAR_SERVERNOTIFY,
        );
        host.register_cvar("deathmatch", "0", 0);
        host.register_cvar("teamplay", "0", 0);
        host.register_cvar("coop", "0", 0);
        host.register_cvar("skill", "1", 0);
        host.register_cvar("host_serverstate", "0", 0);
        host.register_cvar("sv_cheats", "0", 0);
        host.register_cvar("sv_newunit", "0", 0);
        host.register_cvar("xashds_hacks", "0", 0);
        host.register_cvar("public_server", "0", 0);
        host
    }

    /// `Cvar_Get(name, default, flags)` + синк в консольное зеркало.
    pub fn register_cvar(&mut self, name: &str, default: &str, flags: i32) {
        self.cvars
            .get(&mut self.console, name, Some(default), flags, None);
        self.mirror_cvar_to_cmd(name);
    }

    pub fn set_string(&mut self, offset: u32, value: &str) {
        self.string_pool.insert(offset, value.to_string());
    }

    pub fn has_event(&self, prefix: &str) -> bool {
        self.events.iter().any(|e| e.starts_with(prefix))
    }

    /// SERVER SPAWN FIX: кандидаты gamedir для поиска карт при промахе FS.
    /// Корни берутся только из существующих полей FS хоста: `basedir`,
    /// `rootdir`, `gamedir` и plain-пути search path (+ их родители);
    /// кандидаты — сами корни (FS построен с basedir=gamedir) и их
    /// подкаталоги с `liblist.gam` по имени (FS построен с basedir=root,
    /// gamedir `cstrike/`/`valve/` не зарегистрирован — случай фасада
    /// W2-B046 `sibling_fs` до `fs_load_game_info`, loaded_gamefolder пуст).
    /// Семантика — как `world_game_dir_candidates` в W2-B019.
    fn world_game_dir_candidates(&self) -> Vec<std::path::PathBuf> {
        let mut roots: Vec<std::path::PathBuf> = Vec::new();
        let push_root = |roots: &mut Vec<std::path::PathBuf>, p: std::path::PathBuf| {
            if !p.as_os_str().is_empty() && !roots.contains(&p) {
                roots.push(p);
            }
        };
        let trim = |s: &str| s.trim_end_matches(['/', '\\']).to_string();
        push_root(&mut roots, std::path::PathBuf::from(trim(&self.fs.basedir)));
        if !self.fs.rootdir.is_empty() {
            push_root(&mut roots, std::path::PathBuf::from(trim(&self.fs.rootdir)));
        }
        if !self.fs.gamedir.is_empty() {
            push_root(&mut roots, std::path::PathBuf::from(trim(&self.fs.gamedir)));
        }
        for sp in self.fs.search_paths() {
            if sp.pack.is_none() && sp.wad.is_none() {
                let p = std::path::PathBuf::from(trim(&sp.filename));
                push_root(&mut roots, p.clone());
                if let Some(parent) = p.parent() {
                    push_root(&mut roots, parent.to_path_buf());
                }
            }
        }
        let mut out: Vec<std::path::PathBuf> = Vec::new();
        let push = |out: &mut Vec<std::path::PathBuf>, p: std::path::PathBuf| {
            if p.is_dir() && !out.contains(&p) {
                out.push(p);
            }
        };
        for r in &roots {
            push(&mut out, r.clone());
        }
        for root in &roots {
            let mut names: Vec<String> = Vec::new();
            if let Ok(rd) = std::fs::read_dir(root) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() && p.join("liblist.gam").is_file() {
                        names.push(e.file_name().to_string_lossy().into_owned());
                    }
                }
            }
            names.sort();
            for n in names {
                push(&mut out, root.join(n));
            }
        }
        out
    }

    /// SERVER SPAWN FIX: прямой fallback чтения карты (как
    /// `read_world_map_direct` в W2-B019): если FS карту не отдал
    /// (search-path не знает gamedir), читаем `<кандидат>/<path>` напрямую
    /// с диска по кандидатам `world_game_dir_candidates`.
    fn read_world_map_direct(&self, path: &str) -> Option<Vec<u8>> {
        for cand in self.world_game_dir_candidates() {
            if let Ok(bytes) = std::fs::read(cand.join(path)) {
                return Some(bytes);
            }
        }
        None
    }

    /// Байты файла мира: сначала FS (`load_file_with_size`, точный размер
    /// без хвостового NUL), при промахе — прямой fallback по кандидатам.
    fn world_file_bytes(&self, path: &str) -> Option<Vec<u8>> {
        let fs_bytes = self.fs.load_file_with_size(path, false).map(|(mut bytes, size)| {
            bytes.truncate(size.max(0) as usize);
            bytes
        });
        match fs_bytes {
            Some(b) => Some(b),
            None => self.read_world_map_direct(path),
        }
    }

    /// Главная точка спавна из последнего `spawn_entities` хоста
    /// (парсинг entity-текста; DLL `pfnSpawn` не вызывается).
    pub fn primary_player_spawn(&self) -> Option<PlayerSpawn> {
        self.spawned_player_spawns
            .iter()
            .find(|s| s.classname.eq_ignore_ascii_case("info_player_start"))
            .cloned()
            .or_else(|| self.spawned_player_spawns.first().cloned())
    }

    /// Реальная проба игровой DLL: резолв пути через `FS_FindLibrary`
    /// (`w2_b045`, как `Com_LoadLibrary` в `SV_LoadProgs`), dlopen и
    /// dlsym четырёх экспортов через `w3_b081::NativeEngineLoader`.
    /// Функции DLL НЕ вызываются; успех пробы = "библиотека открылась
    /// и символы есть", не "игра загружена" (хендшейк — за интегратором,
    /// флаг `game_dll_handshake_complete` остаётся false).
    pub fn probe_game_dll(&mut self, gamedll: &str) -> Result<GameDllProbe, String> {
        let requested = if gamedll.is_empty() {
            self.game_dll_name.clone()
        } else {
            gamedll.to_string()
        };
        if requested.is_empty() {
            let err = "SV_LoadProgs: no game dll configured (SI.gamedll empty)\n".to_string();
            self.library_error_text = err.clone();
            self.record_error(&err);
            return Err(err);
        }
        if self.game_dll_handle != 0 {
            let old = self.game_dll_handle;
            self.game_dll_handle = 0;
            w3_b081::dlclose_native(old);
            self.game_dll_probe = None;
        }
        let resolved_path = if requested.starts_with('/') {
            requested.clone() // прямой абсолютный путь
        } else {
            match self.fs.find_library(&requested, false) {
                Some(user) => user.full_path,
                None => {
                    // FS GAMEINFO-провал: sibling FS мог строиться до
                    // регистрации gamedir (cstrike) — ищем файл напрямую
                    // под basedir кандидатами с liblist.gam, как карта.
                    let rel = requested.replace('\\', "/");
                    let mut found: Option<String> = None;
                    for cand in self.world_game_dir_candidates() {
                        let p = cand.join(&rel);
                        if p.is_file() {
                            found = Some(p.to_string_lossy().into_owned());
                            break;
                        }
                    }
                    found.unwrap_or_else(|| requested.clone())
                }
            }
        };
        // 64-бит процесс не грузит 32-бит cs.so (wrong ELF class) —
        // пробуем соседний amd64 вариант того же имени, как ищет C
        // FS_FindLibrary по суффиксам платформы.
        let mut handle = w3_b081::dlopen_native(&resolved_path);
        if handle == 0 {
            let alt = resolved_path.replacen(".so", "_amd64.so", 1);
            if alt != resolved_path && std::path::Path::new(&alt).is_file() {
                if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                    eprintln!("[svspawn] dll {} failed, trying {}", resolved_path, alt);
                }
                handle = w3_b081::dlopen_native(&alt);
            }
        }
        if handle == 0 {
            let err = format!(
                "SV_LoadProgs: can't load \"{}\": {}\n",
                resolved_path,
                w3_b081::dlerror_native()
            );
            self.library_error_text = err.clone();
            self.record_error(&err);
            return Err(err);
        }
        let probe = GameDllProbe {
            requested: requested.clone(),
            resolved_path: resolved_path.clone(),
            handle,
            give_fnptrs_to_dll: w3_b081::dlsym_native(handle, "GiveFnptrsToDll") != 0,
            get_entity_api: w3_b081::dlsym_native(handle, "GetEntityAPI") != 0,
            get_entity_api2: w3_b081::dlsym_native(handle, "GetEntityAPI2") != 0,
            get_new_dll_functions: w3_b081::dlsym_native(handle, "GetNewDLLFunctions") != 0,
        };
        self.game_dll_handle = handle;
        self.record(format!(
            "game_dll_probe:{}:give={}:api={}:api2={}:new={}",
            resolved_path,
            probe.give_fnptrs_to_dll,
            probe.get_entity_api,
            probe.get_entity_api2,
            probe.get_new_dll_functions
        ));
        self.game_dll_probe = Some(probe.clone());
        Ok(probe)
    }


    /// PFNSPAWN LIVE: настоящий хендшейк игровой DLL (`SV_LoadProgs`,
    /// sv_game.c:5183) на уже открытом probe-хэндле. Вызывается из
    /// `load_progs` вместо честного `false`-pending: dlopen уже сделан
    /// `probe_game_dll`, здесь — GiveFnptrsToDll -> GetEntityAPI2/
    /// GetEntityAPI -> GetNewDLLFunctions -> проверка pfnSpawn, БЕЗ
    /// `pfnGameInit` (GameInit зовётся здесь один раз — C:5325 — со
    /// стабами handshake-таблицы; spawn-тела патчатся позже, перед спавном).
    /// Успех = таблица жива и pfnSpawn != 0; флаг
    /// `game_dll_handshake_complete=true` и `progs_loaded=true`.
    /// LIVE game-frame: один шаг DLL (StartFrame + Think + Pre/PostThink)
    /// на переданные time/frametime. No-op без хендшейка/пула.
    pub fn live_game_frame(&mut self, time: f32, frametime: f32) -> Option<w2_b069::FrameStepReport> {
        if self.game_handshake.is_none() || self.spawn_state.is_none() {
            return None;
        }
        // SAFETY: dllapi жив в game_handshake; state — пул edict'ов.
        unsafe {
            let hs = self.game_handshake.as_mut().expect("checked above");
            let st = self.spawn_state.as_mut().expect("checked above");
            let mut frame = w2_b069::GameFrame { dllapi: &hs.dllapi, state: st };
            Some(w2_b069::game_frame_step(&mut frame, time, frametime))
        }
    }

    /// DELTA.LST: активные поля таблицы для кодеков (parsed thắng, иначе builtin).
    pub fn delta_fields_for(&self, table: &str) -> Vec<w2_b064::DeltaField> {
        self.delta_tables.fields_for(table, false)
    }

    pub fn handshake_live_game_dll(&mut self, call_game_init: bool) -> Result<String, String> {
        if self.game_handshake.is_some() {
            return Ok("already_handshaken".to_string());
        }
        let handle = self.game_dll_handle;
        if handle == 0 {
            let err = "SV_LoadProgs: no open game dll handle (probe first)\n".to_string();
            self.library_error_text = err.clone();
            self.record_error(&err);
            return Err(err);
        }
        // SAFETY: handle — живой dlopen из probe_game_dll; библиотека
        // не закрывается до unload_progs. Таблицы handshake живут в Box
        // внутри GameDllHandshake (адреса стабильны, как gpEngfuncs).
        let hs = unsafe { w2_b069::handshake_game_dll(handle, call_game_init) };
        match hs {
            Ok(hs) => {
                let has_spawn = hs.dllapi.pfn_spawn() != 0;
                let has_keyvalue = hs.dllapi.pfn_key_value() != 0;
                self.record(format!(
                    "game_handshake:spawn={}:keyvalue={}:game_init={}",
                    has_spawn, has_keyvalue, hs.game_init_called
                ));
                if !has_spawn {
                    let err = "SV_LoadProgs: dllapi.pfnSpawn is null after handshake\n".to_string();
                    self.library_error_text = err.clone();
                    self.record_error(&err);
                    return Err(err);
                }
                self.game_handshake = Some(hs);
                self.game_dll_handshake_complete = true;
                self.progs_loaded = true;
                self.library_error_text.clear();
                Ok("handshaken".to_string())
            }
            Err(e) => {
                let err = format!("SV_LoadProgs: handshake failed: {}\n", e);
                self.library_error_text = err.clone();
                self.record_error(&err);
                Err(err)
            }
        }
    }

    /// PFNSPAWN LIVE: доступ к entity-пулу без borrow-конфликта с вызывающим
    /// (тесты/интегратор читают classname/origin живых edict'ов).
    pub fn live_edict(&self, index: usize) -> Option<&w2_b069::EdictFfi> {
        self.spawn_state.as_ref().and_then(|st| st.edicts.get(index))
    }

    /// PFNSPAWN LIVE: classname живого edict'а по индексу (через string-pool).
    pub fn live_edict_classname(&self, index: usize) -> String {
        let Some(st) = &self.spawn_state else { return String::new() };
        let Some(ent) = st.edicts.get(index) else { return String::new() };
        st.cstr_of(ent.v.classname)
    }

/// PFNSPAWN LIVE: живой спавн сущностей в хендшейкнутую DLL по C
    /// `SV_SpawnEntities`/`SV_LoadFromFile`/`SV_ParseEdict` (sv_game.c):
    /// 1) пул edict'ов (`SpawnState`, размер = `max_edicts` хоста, мин. 16);
    ///    `globals.max_entities/max_clients/mapname/p_string_base` выставлены
    ///    ДО спавна (C `SV_AllocStringPool`: string_t = байт-оффсет);
    /// 2) spawn-тела enginefuncs (W2-B069 `install_spawn_enginefuncs`) —
    ///    иначе neutral-стабы вернули бы 0-указатели тел;
    /// 3) worldspawn: уже инициализированная поля C SV_SpawnEntities
    ///    (`model=model_precache[1]`, `modelindex=1`, `solid=SOLID_BSP`,
    ///    `movetype=MOVETYPE_PUSH`), мир прекешируется индексом 1;
    /// 4) per-entity: `SV_AllocPrivateData`-эквивалент — alloc edict,
    ///    `v.classname=ALLOC_STRING(classname)`, per-class spawn-fn по
    ///    `dlsym(handle, classname)` (если есть), затем пары ключ/значение
    ///    через `dllapi.pfnKeyValue` (angle->angles, light->light_level,
    ///    как C SV_ParseEdict), затем `dllapi.pfnSpawn(ent)`;
    /// 5) `pfnSpawn == -1` без FL_KILLME -> `SV_FreeEdict` + inhibited++
    ///    (C:5076); `FL_KILLME` после спавна — inhibited++ но без free
    ///    (C free-цикл уберёт). После всех: origin/angles worldspawn clear.
    ///
    /// Без тела `pfnKeyValue` (NULL) спавн честно пропускает KeyValue-фазу
    /// (per-class тела CS сами читают entvars-поля по умолчанию — но для
    /// cs_amd64.so pfnKeyValue живой, idx 6). Тела спавна, которых нет в
    /// стабах-возвратах, доведены в W2-B069 (precache-индексы, cvar, alloc).
    fn spawn_live_entities(&mut self, entities_text: &str) {
        use w2_b069::{EdictFfi, EntVarsFfi};

        // (0) VARIADIC+EXECUTE: C `sv.spawncount++` на каждый спавн
        // (гейт pfnChangeLevel в W2-B069 читает SpawnState::spawncount).
        if let Some(st) = &mut self.spawn_state {
            st.bump_spawncount();
        }
        // (1) init pool / state if needed
        if self.spawn_state.is_none() {
            let n = if self.max_edicts > 16 { self.max_edicts } else { 16 };
            self.spawn_state = Some(w2_b069::SpawnState::new(n, 32));
            // Первый спавн: bump выше не сработал (state ещё не было) —
            // добиваем здесь, чтобы гейт ChangeLevel видел инкремент.
            if let Some(st) = &mut self.spawn_state {
                st.bump_spawncount();
            }
        }
        // BSP TRACES: загруженный мир — в SpawnState (hull0/hull1 для
        // настоящих трейсов DLL; без этого pfnTrace* остались бы плоскими).
        if let Some(st) = &mut self.spawn_state {
            if st.bsp_hulls.is_none() {
                if let Some(world) = &self.loaded_world {
                    let hulls = w2_b069::BspWorldHulls::from_brush_model(world);
                    st.set_bsp_hulls(hulls);
                }
            }
        }
        let state_ptr: *mut w2_b069::SpawnState = {
            let st = self.spawn_state.as_mut().expect("spawn_state just init");
            // мир прекешируется индексом 1 (C sv.model_precache[1])
            if st.model_precache.is_empty() {
                st.precache_model("maps/world.bsp");
            }
            st as *mut _
        };

        // DELTA.LST LIVE: C-массивы delta_t тел pfnDelta* — из текущих
        // таблиц хоста (delta_init мог не вызываться — таблицы мог выставить
        // интегратор напрямую в pub-поле).
        rebuild_delta_t_registry(&self.delta_tables);
        // (2) globals + spawn bodies on the handshake table
        let static_mapname = self.spawn_static_mapname();
        let max_clients_val: i32 = self.cvars.variable_integer("maxplayers").clamp(1, 32);
        let (pfn_spawn_raw, pfn_keyvalue_raw, dll_handle) = {
            let hs = self.game_handshake.as_mut().expect("handshake checked by caller");
            hs.globals.max_entities = self
                .spawn_state
                .as_ref()
                .map(|st| st.max_entities)
                .unwrap_or(0);
            hs.globals.max_clients = max_clients_val;
            let mapname = {
                let st = self.spawn_state.as_mut().expect("state");
                let mn = static_mapname.clone();
                let name = if mn.is_empty() { String::new() } else { mn };
                st.alloc_string(&name)
            };
            hs.globals.mapname = mapname;
            // C SV_AllocStringPool: pStringBase MUST point at the arena
            // before any STRING() in DLL spawn bodies (string_t = byte
            // offset; NULL base -> STRING(79)=0x4f crash, gdb CLadder).
            hs.globals.p_string_base = self
                .spawn_state
                .as_ref()
                .map(|st| st.string_base())
                .unwrap_or(std::ptr::null());
            // pfnMakeVectors пишет v_forward/up в gpGlobals: даём SpawnState
            // указатель на ту же CGlobalVars, что отдана DLL в GiveFnptrs.
            {
                let gptr: *mut w2_b069::CGlobalVars = &mut *hs.globals;
                if let Some(st) = self.spawn_state.as_mut() {
                    st.globals = gptr;
                }
            }
            hs.globals.time = {
                let st = self.spawn_state.as_ref().expect("state");
                st.time
            };
            let dll_copy = w3_b081::dlsym_native(hs.handle, "g_engfuncs");
            // SAFETY: hs.handle — живой dlopen; символ g_engfuncs в BSS
            // DLL (ReGameDLL копирует таблицу memcpy 0x4f0 в GiveFnptrs).
            w2_b069::install_spawn_enginefuncs_with_dll_copy(&mut hs.enginefuncs, state_ptr, dll_copy);
            // DELTA.LST LIVE: поверх тел W2-B069 — pfnDelta* с C-сигнатурами
            // (delta_t*, name|index) и реестром из delta_tables (host-таблица
            // и частная копия DLL, как сам install выше).
            patch_delta_enginefuncs(&mut hs.enginefuncs);
            if dll_copy != 0 {
                // SAFETY: dll_copy — живой символ g_engfuncs DLL (см. выше).
                let copy = unsafe { &mut *(dll_copy as *mut w2_b069::EngineFuncs) };
                patch_delta_enginefuncs(copy);
            }
            (
                hs.dllapi.pfn_spawn(),
                hs.dllapi.pfn_key_value(),
                hs.handle,
            )
        };

        // (3) parse blocks (reuse existing tokenizer via player_spawns path:
        // parse_entity_lump gives full KV in file order)
        let parsed = parse_entity_lump(entities_text);
        w2_b069::reset_stub_hits();
        let mut pfn_calls = 0usize;
        let mut spawned = 0usize;
        let mut inhibited = 0usize;
        let mut worldspawn_classname = String::new();
        let mut live_start_origin: Option<[f32; 3]> = None;

        // worldspawn = EDICT_NUM(0) already init'd
        {
            let st = self.spawn_state.as_mut().expect("state");
            st.init_edict_in_pool(0);
            st.num_entities = st.num_entities.max(1);
            let ent0 = unsafe { &mut *edict_at_mut(st, 0) };
            // C SV_SpawnEntities presets before SV_LoadFromFile:
            // model = sv.model_precache[1] (index 1), modelindex=1,
            // solid=SOLID_BSP(4), movetype=MOVETYPE_PUSH(7)
            let world_model_idx = st.precache_model("maps/world.bsp");
            ent0.v.modelindex = 1;
            ent0.v.model = st.alloc_string("maps/world.bsp");
            ent0.v.solid = 4;
            ent0.v.movetype = 7;
            let _ = world_model_idx;
        }

        for ent_parsed in &parsed {
            let idx = ent_parsed.index;
            // alloc: worldspawn reuses 0; others SV_AllocEdict
            let ent_ptr: *mut EdictFfi = {
                let st = self.spawn_state.as_mut().expect("state");
                if idx == 0 {
                    edict_at_mut(st, 0)
                } else {
                    match st.alloc_edict() {
                        Some(p) => p,
                        None => {
                            inhibited += 1;
                            self.record(format!("spawn_live:no_free_edict:{}", ent_parsed.classname));
                            continue;
                        }
                    }
                }
            };
            // classname first (SV_AllocPrivateData sets it before spawn-fn)
            {
                let st = self.spawn_state.as_mut().expect("state");
                let ent = unsafe { &mut *ent_ptr };
                ent.v.classname = st.alloc_string(&ent_parsed.classname);
            }
            if idx == 0 {
                worldspawn_classname = ent_parsed.classname.clone();
            }

            // per-class spawn-fn by classname symbol (C Com_GetProcAddress)
            let class_spawn_addr = w3_b081::dlsym_native(dll_handle, &ent_parsed.classname);
            if class_spawn_addr != 0 {
                // SAFETY: classname — имя из entity-лампа карты; DLL
                // экспортирует тела под этими именами (LINK_ENTITY_FUNC:
                // void (*)(entvars_t*)). Вызов на entvars указатель.
                let f: w2_b069::LinkEntityFn = unsafe { std::mem::transmute(class_spawn_addr) };
                let var_ptr = unsafe { &mut (*ent_ptr).v as *mut EntVarsFfi as *mut std::ffi::c_void };
                unsafe { f(var_ptr) };
                self.record(format!("spawn_live:class_spawn:{}:idx={}", ent_parsed.classname, idx));
                // C SV_ParseEdict:4984: invalid/FL_KILLME после AllocPrivateData
                // -> KV и pfnSpawn не вызываются.
                let (dead, flags_now) = {
                    let st = self.spawn_state.as_ref().expect("state");
                    let i = if idx == 0 { 0 } else { index_of_ptr(st, ent_ptr) };
                    match st.edicts.get(i) {
                        Some(e) => (e.free != 0, e.v.flags),
                        None => (true, 0),
                    }
                };
                if dead || ((flags_now as u32) & FL_KILLME) != 0 {
                    inhibited += 1;
                    self.record(format!("spawn_live:parse_rejected:idx={}:class={}", idx, ent_parsed.classname));
                    continue;
                }
            }
            // KV pairs -> pfnKeyValue (skipped if DLL has none)
            if pfn_keyvalue_raw != 0 && !ent_parsed.key_values.is_empty() {
                let kv_fn: w2_b069::KeyValueFn = unsafe { std::mem::transmute(pfn_keyvalue_raw) };
                for (k, v) in &ent_parsed.key_values {
                    if k.eq_ignore_ascii_case("classname") { continue; }
                    if k.eq_ignore_ascii_case("wad") { continue; }
                    if v.is_empty() || k.is_empty() { continue; }
                    // C SV_ParseEdict rewrites before pfnKeyValue:
                    let (k2, v2): (String, String) = if k.eq_ignore_ascii_case("angle") {
                        let yaw: f32 = v.trim().parse().unwrap_or(0.0);
                        let cur = unsafe { (*ent_ptr).v.angles };
                        let s = if yaw >= 0.0 {
                            format!("{} {} {}", cur[0], yaw, cur[2])
                        } else if yaw == -1.0 {
                            "-90 0 0".to_string()
                        } else if yaw == -2.0 {
                            "90 0 0".to_string()
                        } else {
                            "0 0 0".to_string()
                        };
                        ("angles".to_string(), s)
                    } else if k.eq_ignore_ascii_case("light") {
                        ("light_level".to_string(), v.clone())
                    } else {
                        (k.clone(), v.clone())
                    };
                    let mut kb = k2.as_bytes().to_vec(); kb.push(0);
                    let mut vb = v2.as_bytes().to_vec(); vb.push(0);
                    let mut cb = ent_parsed.classname.as_bytes().to_vec(); cb.push(0);
                    let mut kv = w2_b069::KeyValueDataFfi {
                        sz_class_name: cb.as_ptr(),
                        sz_key_name: kb.as_mut_ptr(),
                        sz_value: vb.as_mut_ptr(),
                        f_handled: 0,
                    };
                    // SAFETY: ent — живой edict пула; строки из KV-пара
                    // живут весь вызов.
                    unsafe { kv_fn(ent_ptr as *mut std::ffi::c_void, &mut kv) };
                }
            }

            // pfnSpawn(ent) — C:5076
            let spawn_ret = if pfn_spawn_raw != 0 {
                pfn_calls += 1;
                // SAFETY: spawn-тела enginfuncs уже установлены выше.
                unsafe { w2_b069::call_spawn_entry(pfn_spawn_raw, ent_ptr as *mut std::ffi::c_void) }
            } else {
                0
            };
            let (is_free, flags_now, origin_now) = {
                let st = self.spawn_state.as_ref().expect("state");
                let i = if idx == 0 { 0 } else { index_of_ptr(st, ent_ptr) };
                match st.edicts.get(i) {
                    Some(e) => (e.free != 0, e.v.flags, e.v.origin),
                    None => (true, 0, [0.0, 0.0, 0.0]),
                }
            };
            let killme = (flags_now as u32) & FL_KILLME != 0;
            if spawn_ret == -1 && !killme {
                // rejected: free (C SV_FreeEdict) + inhibited++
                let st = self.spawn_state.as_mut().expect("state");
                let i = if idx == 0 { 0 } else { index_of_ptr(st, ent_ptr) };
                st.free_edict(i);
                inhibited += 1;
            } else if killme || is_free {
                inhibited += 1;
            } else {
                spawned += 1;
                if ent_parsed.classname.eq_ignore_ascii_case("info_player_start")
                    && live_start_origin.is_none()
                {
                    live_start_origin = Some(origin_now);
                }
            }
            self.record(format!(
                "spawn_live:idx={}:class={}:ret={}:killme={}",
                idx, ent_parsed.classname, spawn_ret, killme
            ));
        }

        // C: reset world origin/angles after load
        {
            let st = self.spawn_state.as_mut().expect("state");
            let w = unsafe { &mut *edict_at_mut(st, 0) };
            w.v.origin = [0.0, 0.0, 0.0];
            w.v.angles = [0.0, 0.0, 0.0];
        }

        self.pfn_spawn_calls = pfn_calls;
        self.spawned_edict_count = spawned;
        self.spawn_inhibited = inhibited;
        self.spawned_worldspawn_classname = worldspawn_classname;
        self.live_player_start_origin = live_start_origin;
        self.record(format!(
            "spawn_live_done:pfn_spawn={}:spawned={}:inhibited={}",
            pfn_calls, spawned, inhibited
        ));
        // VARIADIC+EXECUTE: C после спавна исполняет очередь серверных
        // команд (pfnServerExecute в DLL-фазах спавна дренируется в
        // pending-список SpawnState; здесь — в CmdSystem хоста).
        self.execute_server_commands();
    }

    /// VARIADIC+EXECUTE: исполнить очередь серверных команд DLL
    /// (`SpawnState.server_commands` + pending от `pfnServerExecute`)
    /// через консоль хоста `RealSvInitHost::execute_string` (CmdSystem
    /// w2_b039). Источник правды — `SpawnState` W2-B069 (тела
    /// pfnServerCommand/pfnAddServerCommand/pfnServerExecute кладут
    /// очередь туда). Возврат — сколько команд исполнено этим вызовом;
    /// без spawn_state — 0 (нечего дренировать).
    pub fn execute_server_commands(&mut self) -> usize {
        let mut cmds: Vec<String> = Vec::new();
        if let Some(st) = &mut self.spawn_state {
            cmds.extend(st.drain_server_commands());
            cmds.extend(st.take_server_executed_commands());
        }
        let n = cmds.len();
        for c in &cmds {
            self.execute_string(c);
        }
        if n > 0 {
            self.record(format!("server_execute:executed={}", n));
        }
        n
    }

    fn record(&mut self, event: String) {
        self.events.push(event);
    }

    fn record_error(&mut self, msg: &str) {
        self.errors.push(msg.to_string());
        self.record(format!("host_error:{}", msg));
    }

    fn mirror_cvar_to_cmd(&mut self, name: &str) {
        let Some(c) = self.cvars.find(name) else { return };
        let (string, flags) = (c.string.clone(), c.flags);
        if self.cmd_cvars.get(name).is_none() {
            self.cmd_cvars
                .add_full(w2_b039::CvarInfo::new(name, &string, flags));
        } else {
            self.cmd_cvars.set_string(name, &string);
        }
    }

    /// В C `sv_maxclients` и `maxplayers` — один и тот же `convar_t`:
    /// запись одного имени обязана читаться через другое.
    fn sync_alias_from(&mut self, changed: &str) {
        let other = match changed {
            "sv_maxclients" => "maxplayers",
            "maxplayers" => "sv_maxclients",
            _ => return,
        };
        let Some(src) = self.cvars.find(changed) else { return };
        let (string, flags) = (src.string.clone(), src.flags);
        self.cvars.full_set(&mut self.console, other, &string, flags);
        self.cleared_modified.remove(&changed.to_ascii_lowercase());
        self.cleared_modified.remove(&other.to_ascii_lowercase());
        self.mirror_cvar_to_cmd(changed);
        self.mirror_cvar_to_cmd(other);
    }

    /// Изменения, сделанные `w2_b039` в зеркале (исполнение строк), — обратно
    /// в канонический реестр `w2_b043`.
    fn pull_cmd_cvars_to_b043(&mut self) {
        let vars = self.cmd_cvars.vars();
        for v in vars {
            match self.cvars.find(&v.name).map(|c| c.string.clone()) {
                None => {
                    self.cvars.get(
                        &mut self.console,
                        &v.name,
                        Some(&v.string),
                        v.flags,
                        None,
                    );
                }
                Some(s) if s != v.string => {
                    self.cvars.set(&mut self.console, &v.name, &v.string);
                }
                _ => continue,
            }
            self.cleared_modified.remove(&v.name.to_ascii_lowercase());
            self.sync_alias_from(&v.name);
        }
        for name in self.cvars.names().to_vec() {
            self.mirror_cvar_to_cmd(&name);
        }
    }
}

// ============================ DELTA.LST LIVE WIRING ============================
// C: `SV_InitGame` -> `Delta_Init()` (sv_init.c:664) парсит `<gamedir>/delta.lst`
// (`Delta_InitFields`, net_encode.c:737) в глобальные `delta_info_t` таблицы;
// файловая таблица побеждает, hard-coded `movevars_t` — только когда в файле
// нет секции `movevars_t` (`Delta_Init`, net_encode.c:779). W2-B064 зеркалит
// это в `DeltaTables::fields_for` (parsed wins, иначе `builtin_delta_fields`).
// Трейт `EngineHooks::delta_fields` живёт в W2-B064 (не в W2-B069: там
// `ServerHostHooks` delta_fields не имеет) — живой хост обязан его
// переопределить таблицами из `delta_init` (контракт W2-B064:1362).
// Слоты pfnDelta* в W2-B069 имели 1-аргументные стабы; C-сигнатуры —
// `(delta_t*, name|index)` (eiface.h:236-243). Патчим их после
// `install_spawn_enginefuncs_with_dll_copy` телами с верными сигнатурами
// поверх C-layout массива `delta_t` (net_encode.h:60) из загруженных таблиц.

/// C `delta_t` (net_encode.h:60-70), `#[repr(C)]` — layout 1-в-1.
#[repr(C)]
struct CDeltaT {
    name: *const u8,
    offset: i32,
    size: i32,
    flags: i32,
    multiplier: f32,
    post_multiplier: f32,
    bits: i32,
    b_inactive: i32,
}

/// Один зарегистрированный массив `delta_t[]` таблицы (C `dt->pFields`).
/// Имена полей — NUL-терминированные боксы: `&'static str` из W2-B064
/// годится лишь до конца строки в rodata (CStr читал бы дальше).
struct DeltaTArray {
    #[allow(dead_code)] // читает только delta_t_base_for (тесты/диспетчер)
    table: String,
    names: Vec<Box<[u8]>>,
    fields: Box<[CDeltaT]>,
}

thread_local! {
    static DELTA_T_REGISTRY: std::cell::RefCell<Vec<DeltaTArray>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Перестроить реестр C-массивов из текущих таблиц хоста. Старые массивы
/// дропаются (диспетчера custom-encode в live-пути ещё нет — указатели
/// никто не держит; позовёт B069-сторона при появлении диспетчера).
fn rebuild_delta_t_registry(tables: &w2_b064::DeltaTables) {
    let mut arrays = Vec::with_capacity(tables.tables.len());
    for def in &tables.tables {
        let fields = tables.fields_for(&def.name, false);
        let names: Vec<Box<[u8]>> = fields
            .iter()
            .map(|f| {
                let mut b = f.name.as_bytes().to_vec();
                b.push(0);
                b.into_boxed_slice()
            })
            .collect();
        let ct: Vec<CDeltaT> = fields
            .iter()
            .enumerate()
            .map(|(i, f)| CDeltaT {
                name: names[i].as_ptr(),
                offset: f.offset,
                size: f.size,
                flags: f.flags,
                multiplier: f.multiplier,
                post_multiplier: f.post_multiplier,
                bits: f.bits,
                b_inactive: f.inactive as i32,
            })
            .collect();
        arrays.push(DeltaTArray { table: def.name.clone(), names, fields: ct.into_boxed_slice() });
    }
    DELTA_T_REGISTRY.with(|r| *r.borrow_mut() = arrays);
}

/// База массива `delta_t[]` таблицы (для тел pfnDelta* и тестов).
#[allow(dead_code)] // пока только тесты; диспетчер custom-encode — за B069
fn delta_t_base_for(table: &str) -> Option<*mut CDeltaT> {
    DELTA_T_REGISTRY.with(|r| {
        let reg = r.borrow();
        reg.iter()
            .find(|a| a.table.eq_ignore_ascii_case(table) && !a.fields.is_empty())
            .map(|a| a.fields.as_ptr() as *mut CDeltaT)
    })
}

fn delta_cstr(ptr: *const u8) -> Option<Vec<u8>> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: вызывающий (DLL) отдаёт NUL-terminated имя поля по контракту C.
    Some(unsafe { std::ffi::CStr::from_ptr(ptr as *const i8) }.to_bytes().to_vec())
}

fn delta_field_name_eq(fld: &CDeltaT, name: &[u8]) -> bool {
    if fld.name.is_null() {
        return false;
    }
    // SAFETY: имена — NUL-терминированные боксы реестра (см. DeltaTArray).
    unsafe { std::ffi::CStr::from_ptr(fld.name as *const i8) }.to_bytes() == name
}

fn with_delta_array<R>(pfields: *mut CDeltaT, f: impl FnOnce(&mut [CDeltaT]) -> R) -> Option<R> {
    if pfields.is_null() {
        return None;
    }
    DELTA_T_REGISTRY.with(|r| {
        let mut reg = r.borrow_mut();
        let arr = reg
            .iter_mut()
            .find(|a| !a.fields.is_empty() && a.fields.as_ptr() as *mut CDeltaT == pfields)?;
        Some(f(&mut arr.fields))
    })
}

/// C `Delta_SetField` (net_encode.c:1956): `bInactive=false` по имени.
extern "C" fn delta_set_field_c(pfields: *mut CDeltaT, fieldname: *const u8) {
    let Some(name) = delta_cstr(fieldname) else { return };
    if name.is_empty() {
        return;
    }
    let _ = with_delta_array(pfields, |arr| {
        for fld in arr.iter_mut() {
            if delta_field_name_eq(fld, &name) {
                fld.b_inactive = 0;
                return;
            }
        }
    });
}

/// C `Delta_UnsetField`: `bInactive=true` по имени.
extern "C" fn delta_unset_field_c(pfields: *mut CDeltaT, fieldname: *const u8) {
    let Some(name) = delta_cstr(fieldname) else { return };
    if name.is_empty() {
        return;
    }
    let _ = with_delta_array(pfields, |arr| {
        for fld in arr.iter_mut() {
            if delta_field_name_eq(fld, &name) {
                fld.b_inactive = 1;
                return;
            }
        }
    });
}

/// C `Delta_FindField`: индекс в массиве таблицы или -1.
extern "C" fn delta_find_field_c(pfields: *mut CDeltaT, fieldname: *const u8) -> std::os::raw::c_int {
    let Some(name) = delta_cstr(fieldname) else { return -1 };
    if name.is_empty() {
        return -1;
    }
    with_delta_array(pfields, |arr| {
        arr.iter().position(|fld| delta_field_name_eq(fld, &name)).map(|i| i as std::os::raw::c_int).unwrap_or(-1)
    })
    .unwrap_or(-1)
}

/// C `Delta_SetFieldByIndex`: `bInactive=false` по индексу, границы проверены.
extern "C" fn delta_set_field_by_index_c(pfields: *mut CDeltaT, field_number: std::os::raw::c_int) {
    let _ = with_delta_array(pfields, |arr| {
        if field_number >= 0 && (field_number as usize) < arr.len() {
            arr[field_number as usize].b_inactive = 0;
        }
    });
}

/// C `Delta_UnsetFieldByIndex`: `bInactive=true` по индексу.
extern "C" fn delta_unset_field_by_index_c(pfields: *mut CDeltaT, field_number: std::os::raw::c_int) {
    let _ = with_delta_array(pfields, |arr| {
        if field_number >= 0 && (field_number as usize) < arr.len() {
            arr[field_number as usize].b_inactive = 1;
        }
    });
}

/// Патч слотов pfnDelta* поверхности `EngineFuncs` (host-таблица и/или
/// DLL-копия `g_engfuncs`) телами выше. Слот 129 `pfnDeltaAddEncoder`
/// не трогаем (тело W2-B069): регистрация в `dt->userCallback` и вызов
/// custom-encode из кодеков — периметр W2-B069/B064 (см. отчёт).
fn patch_delta_enginefuncs(table: &mut w2_b069::EngineFuncs) {
    table.set_by_name("pfnDeltaSetField", delta_set_field_c as *const () as usize);
    table.set_by_name("pfnDeltaUnsetField", delta_unset_field_c as *const () as usize);
    table.set_by_name("pfnDeltaFindField", delta_find_field_c as *const () as usize);
    table.set_by_name("pfnDeltaSetFieldByIndex", delta_set_field_by_index_c as *const () as usize);
    table.set_by_name("pfnDeltaUnsetFieldByIndex", delta_unset_field_by_index_c as *const () as usize);
}

/// Живой кодек W2-B064 поверх загруженных таблиц: `delta_fields` отдаёт
/// поля `delta.lst`, отсутствующую таблицу — builtin (семантика
/// `DeltaTables::fields_for`, `large_coord=false` как у дефолта трейта).
impl w2_b064::EngineHooks for RealSvInitHost {
    fn delta_fields(&mut self, table: &str) -> Vec<w2_b064::DeltaField> {
        self.delta_fields_for(table)
    }
}

impl SvInitHost for RealSvInitHost {
    // ---- cvars -> w2_b043 ----
    fn cvar_int(&self, name: &str) -> i32 {
        self.cvars.variable_integer(name)
    }
    fn cvar_float(&self, name: &str) -> f32 {
        self.cvars.variable_value(name)
    }
    fn cvar_string(&self, name: &str) -> String {
        self.cvars.variable_string(name).to_string()
    }
    fn cvar_set_float(&mut self, name: &str, value: f32) {
        self.cvars.set_float(&mut self.console, name, value);
        self.cleared_modified.remove(&name.to_ascii_lowercase());
        self.mirror_cvar_to_cmd(name);
        self.sync_alias_from(name);
    }
    fn cvar_full_set(&mut self, name: &str, value: &str, flags: i32) {
        self.cvars.full_set(&mut self.console, name, value, flags);
        self.cleared_modified.remove(&name.to_ascii_lowercase());
        self.mirror_cvar_to_cmd(name);
        self.sync_alias_from(name);
    }
    fn cvar_reset(&mut self, name: &str) {
        self.cvars.reset(&mut self.console, name);
        self.cleared_modified.remove(&name.to_ascii_lowercase());
        self.mirror_cvar_to_cmd(name);
        self.sync_alias_from(name);
    }
    fn cvar_modified(&self, name: &str) -> bool {
        self.cvars.find(name).map(|c| c.modified).unwrap_or(false)
            && !self.cleared_modified.contains(&name.to_ascii_lowercase())
    }
    fn cvar_clear_modified(&mut self, name: &str) {
        self.cleared_modified.insert(name.to_ascii_lowercase());
    }

    // ---- консоль / лог / хост -> w2_b039 + локальное состояние ----
    fn host_error(&mut self, msg: &str) {
        // Возврат вместо C longjmp: вызывающие в этом крейте после
        // недостижимого в C return отдают 0 (см. контракт трейта).
        self.record_error(msg);
    }
    fn msg_dev(&mut self, text: &str) {
        self.cmd.msg_dev(text.to_string());
        self.record(format!("msg_dev:{}", text));
    }
    fn msg(&mut self, text: &str) {
        self.cmd.msg(text.to_string());
        self.record(format!("msg:{}", text));
    }
    fn sys_warn(&mut self, text: &str) {
        self.sys_warnings.push(text.to_string());
        self.cmd.msg(text.to_string());
        self.record(format!("sys_warn:{}", text));
    }
    fn log_printf(&mut self, text: &str) {
        self.log_lines.push(text.to_string());
        self.record(format!("log:{}", text));
    }
    fn log_open(&mut self) {
        self.log_opened = true;
        self.record("log_open".to_string());
    }
    fn log_print_server_vars(&mut self) {
        for name in self.cvars.names().to_vec() {
            if let Some(c) = self.cvars.find(&name) {
                self.log_lines
                    .push(format!("{} = {}\n", c.name, c.string));
            }
        }
        self.record("log_vars".to_string());
    }
    fn is_dedicated(&self) -> bool {
        self.dedicated
    }
    fn is_in_menu(&self) -> bool {
        self.in_menu
    }
    fn double_time(&self) -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0)
    }
    fn host_set_server_state(&mut self, state: SvState) {
        self.server_state = state;
        self.record(format!("state:{}", state.as_c_int()));
        let v = state.as_c_int().to_string();
        self.cvars.set(&mut self.console, "host_serverstate", &v);
        self.mirror_cvar_to_cmd("host_serverstate");
    }
    fn execute_string(&mut self, cmd: &str) {
        self.record(format!("exec:{}", cmd));
        let trimmed = cmd.trim();
        let first = trimmed.split_whitespace().next().unwrap_or("");
        let rest = trimmed[first.len()..]
            .trim()
            .trim_matches('"')
            .trim()
            .to_string();
        if first.eq_ignore_ascii_case("latch") {
            // `Cvar_Latched_f` зарегистрирован Cvar_Init в w2_b043.
            let before = (
                self.cvar_string("sv_maxclients"),
                self.cvar_string("maxplayers"),
            );
            self.cvars.latched_f(&mut self.console);
            // Алиас одного convar: победило имя, которое реально изменилось
            // от latch (InitGame пишет в maxplayers), второе подтягиваем.
            let (sv_now, mp_now) = (self.cvar_string("sv_maxclients"), self.cvar_string("maxplayers"));
            if mp_now != before.1 && mp_now != sv_now {
                self.sync_alias_from("maxplayers");
            } else if sv_now != before.0 && sv_now != mp_now {
                self.sync_alias_from("sv_maxclients");
            }
            for name in self.cvars.names().to_vec() {
                let cleared = name.to_ascii_lowercase();
                self.cleared_modified.remove(&cleared);
                self.mirror_cvar_to_cmd(&name);
            }
            return;
        }
        if first.eq_ignore_ascii_case("exec") && !rest.is_empty() {
            // `Cmd_Exec_f`: файл через FS в консольный буфер и исполнение.
            match SvInitHost::fs_load_file(self, &rest) {
                Some(text) => {
                    self.cmd.cbuf_insert_text(&text);
                    self.cmd.cbuf_execute();
                    self.pull_cmd_cvars_to_b043();
                }
                None => self.record_error(&format!("exec: can't open {}\n", rest)),
            }
            return;
        }
        self.cmd
            .execute_string(cmd, w2_b039::CmdSource::Command);
        self.pull_cmd_cvars_to_b043();
    }
    fn cbuf_add_text(&mut self, text: &str) {
        self.cmd.cbuf_add_text(text);
        self.record(format!("cbuf_add:{}", text));
    }
    fn cbuf_insert_text(&mut self, text: &str) {
        self.cmd.cbuf_insert_text(text);
        self.record(format!("cbuf_insert:{}", text));
    }
    fn get_string(&self, offset: u32) -> String {
        self.string_pool.get(&offset).cloned().unwrap_or_default()
    }
    fn physinfo_set_modified(&mut self, value: bool) {
        self.physinfo_modified = value;
        self.record(format!("physinfo_mod:{}", value));
    }
    fn netchan_clear(&mut self, client_index: i32) {
        self.netchan_cleared.push(client_index);
        self.record(format!("netchan_clear:{}", client_index));
    }
    fn master_add(&mut self) {
        self.master_add_count += 1;
        self.record("master_add".to_string());
    }

    // ---- FS / world / model -> w2_b045 + w2_b054 ----
    fn fs_file_time(&self, name: &str, gamedir: bool) -> Option<u64> {
        match self.fs.file_time(name, gamedir) {
            t if t >= 0 => Some(t as u64),
            _ => None,
        }
    }
    fn fs_load_file(&self, name: &str) -> Option<String> {
        let bytes = self.fs.load_file(name, false)?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        // FS_LoadFile добавляет хвостовой NUL (terminator C-строки).
        Some(text.strip_suffix('\0').map(|s| s.to_string()).unwrap_or(text))
    }
    fn load_world(&mut self, path: &str, multiplayer: bool) -> LoadedWorld {
        self.record(format!("load_world:{}:{}", path, multiplayer));
        self.last_load_world = Some((path.to_string(), multiplayer));
        // SERVER SPAWN FIX: FS может не видеть карту, если хост построен
        // без gamedir в search path (W2-B046 sibling_fs до fs_load_game_info:
        // basedir=root, loaded_gamefolder пуст) — тогда world_file_bytes
        // читает байты напрямую по кандидатам (см. read_world_map_direct).
        // Без fallback entities мира пустые => sv_entity_script пуст =>
        // primary_player_spawn None.
        let Some(bytes) = self.world_file_bytes(path) else {
            self.record_error(&format!("Mod_LoadWorld: can't open {}\n", path));
            return LoadedWorld::default();
        };
        let checksum = map_file_checksum(&bytes, multiplayer);
        match w2_b054::load_brush_model(
            &bytes,
            path,
            &w2_b054::LoadContext::for_world(),
            &w2_b054::NoTextureLoader,
            None,
        ) {
            Ok(brush) => {
                let entities = String::from_utf8_lossy(&brush.entities).into_owned();
                let num_submodels = brush.submodels.len() as i32;
                if let Some(slot) = self.models.find_name(path, true) {
                    self.models.slots[slot].loaded =
                        Some(w2_b054::LoadedModel::Brush(Box::new(brush.clone())));
                    if self.models.handles.len() > 1 {
                        self.models.handles[1] = Some(slot); // Mod_Handle(1)
                    }
                }
                self.loaded_world = Some(Box::new(brush));
                LoadedWorld {
                    checksum,
                    model: WorldModel {
                        name: path.to_string(),
                        entities,
                        numsubmodels: num_submodels,
                    },
                }
            }
            Err(e) => {
                self.record_error(&format!("Mod_LoadWorld: {}: {:?}\n", path, e));
                LoadedWorld {
                    checksum,
                    model: WorldModel {
                        name: path.to_string(),
                        entities: String::new(),
                        numsubmodels: 0,
                    },
                }
            }
        }
    }
    fn register_model(&mut self, name: &str, index: i32) {
        let ok = {
            let src = FsByteSource(&self.fs);
            self.models.register_model(
                name,
                index,
                &src,
                &w2_b054::NoTextureLoader,
                &w2_b054::LoadContext::default(),
            )
        };
        self.registered_models
            .push((name.to_string(), index, ok));
        self.record(format!("reg_model:{}:{}:{}", name, index, ok));
    }
    fn sequence_on_level_load(&mut self, map_name: &str) {
        self.last_sequence_map = map_name.to_string();
        self.record(format!("sequence:{}", map_name));
    }
    fn clear_world(&mut self) {
        // C: SV_ClearWorld чистит physics-links (sv_world), не модели мира.
        self.clear_world_count += 1;
        self.record("clear_world".to_string());
    }
    fn bf_init(&mut self, name: &str) {
        self.bf_buffers.push(name.to_string());
        self.record(format!("bf_init:{}", name));
    }
    fn write_modelindex(&mut self, index: i32, name: &str) {
        self.svc_modelindex.push((index, name.to_string()));
        self.record(format!("svc_model:{}:{}", index, name));
    }
    fn write_soundindex(&mut self, index: i32, name: &str) {
        self.svc_soundindex.push((index, name.to_string()));
        self.record(format!("svc_sound:{}:{}", index, name));
    }
    fn write_eventindex(&mut self, index: i32, name: &str) {
        self.svc_eventindex.push((index, name.to_string()));
        self.record(format!("svc_event:{}:{}", index, name));
    }

    // ---- game DLL / прочий движок: состояние хоста, без соседних API ----
    fn pfn_precache_model(&mut self, name: &str) -> i32 {
        // Прекеш живёт в ServerInit::sv_model_index; у хоста нет обратки к
        // нему, поэтому фиксируем запрос и не выдаём чужой индекс.
        self.precache_model_requests.push(name.to_string());
        self.record(format!("precache_model:{}", name));
        0
    }
    fn server_activate(&mut self, num_entities: i32, max_clients: i32) {
        self.last_server_activate = Some((num_entities, max_clients));
        self.record(format!("server_activate:{}:{}", num_entities, max_clients));
        // LIVE: настоящий pfnServerActivate в DLL (W2-B069), если
        // хендшейкнуто и пул заспавнен; иначе только запись выше.
        if self.game_handshake.is_some() && self.spawn_state.is_some() {
            // SAFETY: edicts — Box<[EdictFfi]> пула; dllapi жив в game_handshake.
            unsafe {
                let hs = self.game_handshake.as_mut().expect("checked above");
                let st = self.spawn_state.as_mut().expect("checked above");
                w2_b069::call_server_activate(&hs.dllapi, st);
            }
        }
    }
    fn server_deactivate(&mut self) {
        self.server_deactivate_count += 1;
        self.record("server_deactivate".to_string());
    }
    fn reset_global_state(&mut self) {
        self.reset_global_state_count += 1;
        self.record("reset_global_state".to_string());
    }
    fn register_encoders(&mut self) {
        self.register_encoders_count += 1;
        self.record("register_encoders".to_string());
    }
    fn create_instanced_baselines(&mut self) {
        self.instanced_baselines_count += 1;
        self.record("instanced_baselines".to_string());
    }
    fn baseline_for_entity(&mut self, entity_num: i32) {
        self.baseline_calls.push(entity_num);
        self.record(format!("baseline:{}", entity_num));
    }
    fn free_edict(&mut self, entity_num: i32) {
        self.freed_edicts.push(entity_num);
        self.record(format!("free_edict:{}", entity_num));
    }
    fn spawn_entities(&mut self, map_name: &str, entities: Option<&str>) {
        self.spawned_entities
            .push((map_name.to_string(), entities.map(|s| s.to_string())));
        // Реальный парсинг текста (как SV_LoadFromFile до pfnSpawn):
        // точки спавна доступны интегратору сразу.
        self.spawned_player_spawns = entities
            .map(player_spawns_from_entities)
            .unwrap_or_default();
        self.record(format!(
            "spawn_entities:{}:player_spawns={}",
            map_name,
            self.spawned_player_spawns.len()
        ));
        // PFNSPAWN LIVE: если игровая DLL хендшейкнута — живой спавн
        // по C SV_SpawnEntities/SV_LoadFromFile (см. spawn_live_entities).
        // Без хендшейка путь прежний (парсинг только, edict'ов не аллоцируем).
        if self.game_handshake.is_some() {
            if let Some(text) = entities {
                self.spawn_live_entities(text);
            }
        }
    }
    fn load_game_state(&mut self, level: &str, create_players: bool) -> bool {
        // Сейв-подсистема вне периметра батча: без неё честный false —
        // вызывающий спавнит из entity script.
        self.load_game_state_calls
            .push((level.to_string(), create_players));
        self.record(format!("load_game_state:{}:{}", level, create_players));
        false
    }
    fn load_adjacent_ents(&mut self, old_level: &str, landmark: Option<&str>) {
        self.adjacent_ents_calls
            .push((old_level.to_string(), landmark.map(|s| s.to_string())));
        self.record(format!("adjacent:{}:{:?}", old_level, landmark));
    }
    fn clear_save_dir(&mut self) {
        self.clear_save_dir_count += 1;
        self.record("clear_save_dir".to_string());
    }
    fn set_string_array_mode(&mut self, dynamic: bool) {
        self.string_array_dynamic = Some(dynamic);
        self.record(format!("string_array_mode:{}", dynamic));
    }
    fn empty_string_pool(&mut self) {
        self.string_pool.clear();
        self.empty_string_pool_count += 1;
        self.record("empty_string_pool".to_string());
    }
    fn clear_phys_ents(&mut self) {
        self.clear_phys_count += 1;
        self.record("clear_phys".to_string());
    }
    fn free_edicts(&mut self) {
        self.free_edicts_count += 1;
        self.record("free_edicts".to_string());
    }
    fn transfer_consistency_info(&mut self) -> i32 {
        self.record("transfer_consistency".to_string());
        self.consistency_info_value
    }
    fn physics(&mut self) {
        self.physics_count += 1;
        self.record("physics".to_string());
        // LIVE: настоящий игровой кадр поверх physics-счётчика.
        // time/frametime — из SpawnState (ставит спавн/интегратор);
        // фолбэк 1.0/0.016 как на первом кадре C после спавна.
        let (t, ft) = self
            .spawn_state
            .as_ref()
            .map(|s| (s.time, 0.016f32))
            .unwrap_or((1.0, 0.016));
        let _ = self.live_game_frame(t, ft);
    }
    fn update_movevars(&mut self, initialize: bool) {
        self.movevars_updates.push(initialize);
        self.record(format!("update_movevars:{}", initialize));
    }
    fn init_edict(&mut self, entity_num: i32) {
        self.init_edict_calls.push(entity_num);
        self.record(format!("init_edict:{}", entity_num));
    }
    fn net_config(&mut self, multiplayer: bool, enable: bool) {
        self.net_config_value = Some((multiplayer, enable));
        self.record(format!("net_config:{}:{}", multiplayer, enable));
    }
    fn load_progs(&mut self, gamedll: &str) -> bool {
        // Честно, без фейкового успеха: по умолчанию — реальный dlopen
        // через w3_b081 (см. probe_game_dll). Полный хендшейк
        // GiveFnptrsToDll/GetEntityAPI*/pfnGameInit требует живых
        // enginefuncs/globalvars (интегратор, W2-B069: 144/158 слотов
        // ещё NULL) — вызывать DLL с пустой таблицей нельзя. Поэтому
        // даже после удачного dlopen возвращаем false с объяснением в
        // library_error, а SV_InitGame остаётся неинициализированным.
        // Legacy success-путь доступен только при явном allow_stub_progs.
        self.progs_load_attempts.push(gamedll.to_string());
        self.record(format!("load_progs:{}", gamedll));
        if self.allow_stub_progs {
            self.progs_loaded = true;
            self.library_error_text.clear();
            self.record(format!("load_progs_stub_success:{}", gamedll));
            return true;
        }
        match self.probe_game_dll(gamedll) {
            Err(err) => {
                self.progs_loaded = false;
                self.library_error_text = err;
                false
            }
            Ok(probe) => {
                // PFNSPAWN LIVE: настоящий хендшейк на probe-хэндле
                // (GiveFnptrsToDll -> GetEntityAPI2/GetEntityAPI ->
                // GetNewDLLFunctions -> pfnGameInit). pfnGameInit зовётся
                // здесь (C:5325) на нейтральных стабах handshake-таблицы —
                // проверено живым cs_amd64.so (W2-B069). Spawn-тела
                // патчатся позже, перед первым спавном.
                let _ = &probe;
                match self.handshake_live_game_dll(true) {
                    Ok(_) => true,
                    Err(e) => {
                        self.progs_loaded = false;
                        self.library_error_text = e;
                        false
                    }
                }
            }
        }
    }
    fn unload_progs(&mut self) {
        // PFNSPAWN LIVE: таблицы handshake умирают до dlclose (DLL хранит
        // указатели на gpEngfuncs/gpGlobals; dlclose раньше — UAF в DLL).
        self.game_handshake = None;
        self.spawn_state = None;
        self.progs_loaded = false;
        self.game_dll_handshake_complete = false;
        self.unload_progs_count += 1;
        if self.game_dll_handle != 0 {
            let handle = self.game_dll_handle;
            self.game_dll_handle = 0;
            w3_b081::dlclose_native(handle);
            self.game_dll_probe = None;
        }
        self.record("unload_progs".to_string());
    }
    fn reset_library_error(&mut self) {
        self.library_error_text.clear();
        self.record("reset_lib_err".to_string());
    }
    fn library_error(&self) -> String {
        self.library_error_text.clone()
    }
    fn game_dll(&self) -> String {
        self.game_dll_name.clone()
    }
    fn gameinfo_max_edicts(&self) -> i32 {
        self.max_edicts
    }
    fn gameinfo_sp_entity(&self) -> String {
        self.sp_entity.clone()
    }
    fn map_is_valid(&self, map_name: &str, spawn_entity: &str, _landmark: Option<&str>) -> bool {
        // FS + парс мира через w2_b054: файл обязан читаться и содержать
        // spawn-entity в entities worldspawn-энтити (как SV_MapIsValid).
        // SERVER SPAWN FIX: тот же fallback, что в load_world (FS без gamedir).
        let path = bsp_path_for(map_name);
        let Some(bytes) = self.world_file_bytes(&path) else {
            return false;
        };
        match w2_b054::load_brush_model(
            &bytes,
            &path,
            &w2_b054::LoadContext::for_world(),
            &w2_b054::NoTextureLoader,
            None,
        ) {
            Ok(world) => {
                if spawn_entity.is_empty() {
                    // Пустой sp_entity: проверка спавн-энтити пропускается.
                    true
                } else {
                    String::from_utf8_lossy(&world.entities).contains(spawn_entity)
                }
            }
            Err(_) => false,
        }
    }
    fn delta_init(&mut self) {
        self.delta_init_count += 1;
        self.record("delta_init".to_string());
        // DELTA.LST: читаем `<gamedir>/delta.lst` через FS хоста (+ прямой
        // fallback по кандидатам, как карта). Нет файла/ошибка парсинга —
        // честный builtin (ошибка в delta_lst_error, без паники).
        self.delta_tables = w2_b064::DeltaTables::default();
        self.delta_lst_error.clear();
        let mut loaded: Option<Vec<u8>> = None;
        for cand in ["delta.lst", "valve/delta.lst"] {
            if let Some(b) = self.fs.load_file(cand, false) {
                loaded = Some(b);
                break;
            }
        }
        if loaded.is_none() {
            for dir in self.world_game_dir_candidates() {
                if let Ok(b) = std::fs::read(dir.join("delta.lst")) {
                    loaded = Some(b);
                    break;
                }
            }
        }
        if let Some(bytes) = loaded {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            match w2_b064::DeltaTables::parse(&text) {
                Ok(t) => {
                    let n = t.tables.len();
                    self.delta_tables = t;
                    self.record(format!("delta_lst:tables={n}"));
                }
                Err(e) => {
                    self.delta_lst_error = e.clone();
                    self.record(format!("delta_lst_err:{e}"));
                }
            }
        }
        // Тела pfnDelta* (spawn-install) видят те же таблицы, что и кодек.
        rebuild_delta_t_registry(&self.delta_tables);
    }

    fn cl_drop(&mut self) {
        self.cl_drop_count += 1;
        self.record("cl_drop".to_string());
    }
    fn sv_shutdown(&mut self, reconnect: bool) {
        self.sv_shutdown_count += 1;
        self.last_shutdown_reconnect = Some(reconnect);
        self.record(format!("sv_shutdown:{}", reconnect));
    }
    fn stop_all_sounds(&mut self) {
        self.stop_sounds_count += 1;
        self.record("stop_sounds".to_string());
    }
    fn mod_free_unused(&mut self) {
        self.models.free_unused();
        self.record("mod_free_unused".to_string());
    }
}

// ============================ чистые хелперы (REAL) ============================

/// `bound(min, val, max)` для int.
pub fn bound_i32(min: i32, val: i32, max: i32) -> i32 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

/// `COM_FixSlashes`: `\` -> `/`.
pub fn fix_slashes(name: &str) -> String {
    name.chars()
        .map(|c| if c == '\\' { '/' } else { c })
        .collect()
}

/// `Q_strncpy(dst, src, CS_SIZE)`: обрезка до `CS_SIZE-1` символов.
pub fn truncate_cs(name: &str) -> String {
    name.chars().take(CS_SIZE - 1).collect()
}

/// `Q_strncpy` в `string` (256): обрезка до 255 символов.
pub fn truncate_string(name: &str) -> String {
    name.chars().take(STRING_LEN - 1).collect()
}

/// `Q_stricmp == 0` (ASCII case-insensitive, как в C для путей-моделей).
pub fn eq_ignore_case(a: &str, b: &str) -> bool {
    a.chars()
        .zip(b.chars())
        .all(|(x, y)| x.eq_ignore_ascii_case(&y))
        && a.chars().count() == b.chars().count()
}

/// Нормализация precache-имени: `Q_strncpy(name[64])` + `COM_FixSlashes`.
fn precache_name(filename: &str) -> String {
    fix_slashes(&truncate_cs(filename))
}

/// Сканирование precache-таблицы как в C: `i=1; i<MAX && tab[i][0]; i++`.
/// Возвращает `(found_index, first_empty_or_len)`.
fn precache_scan(table: &[String], name: &str) -> (Option<i32>, usize) {
    let mut i = 1usize;
    while i < table.len() && !table[i].is_empty() {
        if eq_ignore_case(&table[i], name) {
            return (Some(i as i32), i);
        }
        i += 1;
    }
    (None, i)
}

/// `FS_MapFileBase` (filesystem.c) 1-в-1, включая квирк: режется только
/// первый `maps/`, прочие директории остаются (`foo/x.bsp` -> `foo/x`).
pub fn fs_map_file_base(input: &str) -> String {
    if input.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len() as i32;
    let mut end = len - 1;
    while end > 0
        && chars[end as usize] != '.'
        && chars[end as usize] != '/'
        && chars[end as usize] != '\\'
    {
        end -= 1;
    }
    if chars[end as usize] != '.' {
        end = len - 1;
    } else {
        end -= 1;
    }
    let start = match input.find("maps/") {
        Some(byte_idx) => input[..byte_idx].chars().count() as i32 + 5,
        None => 0,
    };
    if end < start {
        return String::new();
    }
    chars[start as usize..=end as usize].iter().collect()
}

/// `FS_StripExtension` (filesystem.c), включая квирк: точка в `[0]` не режется.
pub fn fs_strip_extension(path: &str) -> String {
    let mut chars: Vec<char> = path.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    let mut length = chars.len() - 1;
    while length > 0 && chars[length] != '.' {
        length -= 1;
        if chars[length] == '/' || chars[length] == '\\' || chars[length] == ':' {
            return path.to_string();
        }
    }
    if length > 0 {
        chars.truncate(length);
    }
    chars.iter().collect()
}

/// `FS_DefaultExtension` (filesystem.c): точка на нулевой позиции не видна
/// (цикл в C останавливается на `src == path`, не проверив `[0]`).
pub fn fs_default_extension(path: &str, extension: &str) -> String {
    let chars: Vec<char> = path.chars().collect();
    if chars.is_empty() {
        return extension.to_string();
    }
    let mut i = chars.len() - 1;
    while i > 0 {
        if chars[i] == '/' {
            break;
        }
        if chars[i] == '.' {
            return path.to_string();
        }
        i -= 1;
    }
    format!("{}{}", path, extension)
}

// ============================ entity parse / player spawn (SERVER SPAWN) ============================
//
// C-аналог: `SV_LoadFromFile`/`SV_SpawnEntities` (sv_game.c) разбирают
// entity-текст блоками `{ "k" "v" ... }`, первый блок — worldspawn
// (edict 0), остальные аллоцируются и уходят в `pfnSpawn` DLL.
// Здесь парсинг честный и полный по тексту, но `pfnSpawn`/аллокация
// edict'ов — периметр DLL-хендшейка (см. `RealSvInitHost::load_progs`).

/// Одна распарсенная сущность из entity-лампа BSP (или `.ent`-патча).
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedEntity {
    /// Индекс блока в файле (0 — worldspawn в норме).
    pub index: usize,
    pub classname: String,
    /// Все пары ключ/значение блока в порядке файла (дубли сохранены).
    pub key_values: Vec<(String, String)>,
    /// `"origin"` как 3 float; `None`, если ключа нет/значение не парсится.
    pub origin: Option<[f32; 3]>,
    /// `"angles"` (pitch yaw roll); иначе `"angle"` (yaw) -> `[0, yaw, 0]`;
    /// иначе `[0, 0, 0]`. Как `player_start_from_entities` в W2-B019.
    pub angles: [f32; 3],
    /// `"team"` как i32, если ключ есть. Командный выбор спавна — дело
    /// игровой DLL, здесь только сырой ключ сущности.
    pub team: Option<i32>,
}

impl ParsedEntity {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.key_values
            .iter()
            .rev()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }
}


/// PFNSPAWN LIVE: указатель на edict пула по индексу (адрес стабилен —
/// пул в `Box<[EdictFfi]>`, двигается только пересозданием SpawnState).
fn edict_at_mut(st: &mut w2_b069::SpawnState, index: usize) -> *mut w2_b069::EdictFfi {
    let base = st.edicts.as_mut_ptr();
    unsafe { base.add(index) }
}

/// PFNSPAWN LIVE: индекс edict по указателю (для post-spawn чтения флагов).
fn index_of_ptr(st: &w2_b069::SpawnState, ptr: *mut w2_b069::EdictFfi) -> usize {
    let base = st.edicts.as_ptr() as *mut w2_b069::EdictFfi;
    let size = core::mem::size_of::<w2_b069::EdictFfi>();
    if size == 0 { return 0; }
    let d = (ptr as usize).wrapping_sub(base as usize);
    if d % size != 0 { return 0; }
    d / size
}

/// Точка спавна игрока для клиентского интегратора (камера).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSpawn {
    /// `"classname"`: `info_player_start` / `info_player_deathmatch` /
    /// `info_player_team` / `info_player_coop`.
    pub classname: String,
    pub origin: [f32; 3],
    pub angles: [f32; 3],
    /// Сырой ключ `"team"`, если есть; иначе `None` (см. [`ParsedEntity::team`]).
    pub team: Option<i32>,
    /// Индекс сущности в entity-лампе.
    pub entity_index: usize,
}

/// Класснеймы точек спавна игрока.
pub const PLAYER_SPAWN_CLASSNAMES: [&str; 4] = [
    "info_player_start",
    "info_player_deathmatch",
    "info_player_team",
    "info_player_coop",
];

fn parse_vec3(s: &str) -> Option<[f32; 3]> {
    let mut it = s.split_whitespace().filter_map(|t| t.parse::<f32>().ok());
    Some([it.next()?, it.next()?, it.next().unwrap_or(0.0)])
}

/// Парсинг entity-текста (`{ "k" "v" ... }` блоки) в [`ParsedEntity`].
/// Токенизатор уважает кавычки; текст вне блоков и обрезанные пары
/// игнорируются (C в этом месте `Host_Error`, здесь — мягкий пропуск,
/// чтобы интегратор мог показать частичный результат на битом лампе).
pub fn parse_entity_lump(text: &str) -> Vec<ParsedEntity> {
    let bytes: Vec<char> = text.chars().collect();
    let mut tokens: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            '{' | '}' => {
                tokens.push(bytes[i].to_string());
                i += 1;
            }
            '"' => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != '"' {
                    i += 1;
                }
                tokens.push(bytes[start..i].iter().collect());
                if i < bytes.len() {
                    i += 1; // closing quote
                }
            }
            _ => i += 1,
        }
    }
    let mut out: Vec<ParsedEntity> = Vec::new();
    let mut idx = 0usize;
    while idx < tokens.len() {
        if tokens[idx] != "{" {
            idx += 1;
            continue;
        }
        idx += 1;
        let mut kv: Vec<(String, String)> = Vec::new();
        while idx < tokens.len() && tokens[idx] != "}" {
            if idx + 1 < tokens.len() && tokens[idx + 1] != "}" && tokens[idx + 1] != "{" {
                kv.push((tokens[idx].clone(), tokens[idx + 1].clone()));
                idx += 2;
            } else {
                idx += 1;
            }
        }
        if idx < tokens.len() && tokens[idx] == "}" {
            idx += 1;
        }
        let get = |key: &str| -> Option<&str> {
            kv.iter()
                .rev()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v.as_str())
        };
        let classname = get("classname").unwrap_or("").to_string();
        let origin = get("origin").and_then(parse_vec3);
        let angles = get("angles")
            .and_then(parse_vec3)
            .or_else(|| get("angle").and_then(|s| s.trim().parse::<f32>().ok()).map(|yaw| [0.0, yaw, 0.0]))
            .unwrap_or([0.0, 0.0, 0.0]);
        let team = get("team")
            .and_then(|s| s.trim().parse::<i32>().ok())
            .or_else(|| get("team").and_then(|s| s.trim().parse::<f32>().ok()).map(|f| f as i32));
        let index = out.len();
        out.push(ParsedEntity { index, classname, key_values: kv, origin, angles, team });
    }
    out
}

/// Все сущности из entity-текста, являющиеся спавном игрока (есть origin).
pub fn player_spawns_from_entities(text: &str) -> Vec<PlayerSpawn> {
    parse_entity_lump(text)
        .iter()
        .filter(|e| PLAYER_SPAWN_CLASSNAMES.iter().any(|c| e.classname.eq_ignore_ascii_case(c)))
        .filter_map(|e| {
            e.origin.map(|origin| PlayerSpawn {
                classname: e.classname.clone(),
                origin,
                angles: e.angles,
                team: e.team,
                entity_index: e.index,
            })
        })
        .collect()
}

/// Первая точка спавна: `info_player_start` (как W2-B019), иначе первая
/// из остальных в порядке файла.
pub fn primary_player_spawn_from_entities(text: &str) -> Option<PlayerSpawn> {
    let spawns = player_spawns_from_entities(text);
    if let Some(s) = spawns.iter().find(|s| s.classname.eq_ignore_ascii_case("info_player_start")) {
        return Some(s.clone());
    }
    spawns.into_iter().next()
}

/// Совместимый с W2-B019 геттер `(origin, angles)` по байтам entity-лампа.
pub fn player_start_from_entities(entities: &[u8]) -> Option<([f32; 3], [f32; 3])> {
    let text = String::from_utf8_lossy(entities);
    primary_player_spawn_from_entities(&text).map(|s| (s.origin, s.angles))
}

/// Первая сущность с `classname == "worldspawn"` в entity-тексте.
pub fn worldspawn_from_entities(text: &str) -> Option<ParsedEntity> {
    parse_entity_lump(text)
        .into_iter()
        .find(|e| e.classname.eq_ignore_ascii_case("worldspawn"))
}

// ============================ ServerInit (svs+svgame+sv) ============================

/// Глобалы C: `svs`, `svgame`, `sv`, `SV_UPDATE_BACKUP` (+`host.frametime`
/// и `host.finalmsg`, которые трогает sv_init.c).
#[derive(Debug, Clone, PartialEq)]
pub struct ServerInit {
    /// `SV_UPDATE_BACKUP`, изначально `SINGLEPLAYER_BACKUP`.
    pub sv_update_backup: i32,
    pub svs: ServerStatic,
    pub svgame: GameStatic,
    pub sv: Server,
    /// `host.frametime` (ставится в Activate: `0.1f`).
    pub host_frametime: f32,
    /// `host.finalmsg` (ставится в InitGame при рестарте).
    pub finalmsg: String,
}

impl Default for ServerInit {
    fn default() -> Self {
        ServerInit {
            sv_update_backup: SINGLEPLAYER_BACKUP,
            svs: ServerStatic::default(),
            svgame: GameStatic::default(),
            sv: Server::new(),
            host_frametime: 0.0,
            finalmsg: String::new(),
        }
    }
}

impl ServerInit {
    pub fn new() -> Self {
        ServerInit::default()
    }

    fn ensure_edicts(&mut self, count: usize) {
        if self.svgame.edicts.len() < count {
            self.svgame.edicts.resize(count, Edict::default());
        }
    }

    fn edict_valid(&self, num: i32) -> bool {
        // SV_IsValidEdict: (e && !e->free); вне вектора — невалиден.
        num >= 0
            && (num as usize) < self.svgame.edicts.len()
            && !self.svgame.edicts[num as usize].free
    }

    /// `SV_ModelIndex`: `None`/`""` -> 0; ведущий `!` отрезается ДО копии.
    /// Новая модель вне ss_loading рассылается всем (`svc_modelindex`).
    pub fn sv_model_index<H: SvInitHost>(
        &mut self,
        host: &mut H,
        filename: Option<&str>,
    ) -> i32 {
        let filename = match filename {
            Some(f) if !f.is_empty() => f,
            _ => return 0,
        };
        let stripped = filename.strip_prefix('!').unwrap_or(filename);
        let name = precache_name(stripped);
        let (found, slot) = precache_scan(&self.sv.model_precache, &name);
        if let Some(i) = found {
            return i;
        }
        if slot == MAX_MODELS {
            host.host_error("SV_ModelIndex: MAX_MODELS limit exceeded\n");
            return 0;
        }
        self.sv.model_precache[slot] = name.clone();
        if self.sv.state != SvState::Loading {
            host.write_modelindex(slot as i32, &name);
        }
        slot as i32
    }

    /// `SV_SoundIndex`: `!`-имена НЕ прекешируются (sentence names) -> 0.
    /// Новая запись сбрасывает resource list cache.
    pub fn sv_sound_index<H: SvInitHost>(
        &mut self,
        host: &mut H,
        filename: Option<&str>,
    ) -> i32 {
        let filename = match filename {
            Some(f) if !f.is_empty() && !f.starts_with('!') => f,
            _ => return 0,
        };
        let name = precache_name(filename);
        let (found, slot) = precache_scan(&self.sv.sound_precache, &name);
        if let Some(i) = found {
            return i;
        }
        if slot == MAX_SOUNDS {
            host.host_error("SV_SoundIndex: MAX_SOUNDS limit exceeded\n");
            return 0;
        }
        self.sv.resourcelistcache = false;
        self.sv.reslist_rescount = 0;
        self.sv.sound_precache[slot] = name.clone();
        if self.sv.state != SvState::Loading {
            host.write_soundindex(slot as i32, &name);
        }
        slot as i32
    }

    /// `SV_EventIndex`: как model, но без `!`-стрипа и без сброса reslist.
    pub fn sv_event_index<H: SvInitHost>(
        &mut self,
        host: &mut H,
        filename: Option<&str>,
    ) -> i32 {
        let filename = match filename {
            Some(f) if !f.is_empty() => f,
            _ => return 0,
        };
        let name = precache_name(filename);
        let (found, slot) = precache_scan(&self.sv.event_precache, &name);
        if let Some(i) = found {
            return i;
        }
        if slot == MAX_EVENTS {
            host.host_error("SV_EventIndex: MAX_EVENTS limit exceeded\n");
            return 0;
        }
        self.sv.event_precache[slot] = name.clone();
        if self.sv.state != SvState::Loading {
            host.write_eventindex(slot as i32, &name);
        }
        slot as i32
    }

    /// `SV_GenericIndex` (GAME_EXPORT): в C сначала поиск (существующий
    /// индекс отдаётся даже вне загрузки), затем для НОВОЙ записи вне
    /// ss_loading — `Host_Error` и 0.
    pub fn sv_generic_index<H: SvInitHost>(
        &mut self,
        host: &mut H,
        filename: Option<&str>,
    ) -> i32 {
        let filename = match filename {
            Some(f) if !f.is_empty() => f,
            _ => return 0,
        };
        let name = precache_name(filename);
        let (found, slot) = precache_scan(&self.sv.files_precache, &name);
        if let Some(i) = found {
            return i;
        }
        if slot == MAX_CUSTOM {
            host.host_error("SV_GenericIndex: MAX_RESOURCES limit exceeded\n");
            return 0;
        }
        if self.sv.state != SvState::Loading {
            host.host_error(&format!(
                "SV_PrecacheGeneric: ( {} ). Precache can only be done in spawn functions.",
                name
            ));
            return 0;
        }
        self.sv.resourcelistcache = false;
        self.sv.reslist_rescount = 0;
        self.sv.files_precache[slot] = name;
        slot as i32
    }

    /// `SV_EntityScript`: `.ent`-патч применяется только если он НЕ старше
    /// BSP (`ft_bsp > ft_ent` -> ignored); пропущенный/нечитаемый патч —
    /// внутренние entities из `worldmodel->entities`. Нет worldmodel -> None.
    pub fn sv_entity_script<H: SvInitHost>(&self, host: &mut H) -> Option<String> {
        let world = self.sv.worldmodel.as_ref()?;
        let entfilename = truncate_string(&fs_default_extension(
            &fs_strip_extension(&world.name),
            ".ent",
        ));
        let ft1 = host
            .fs_file_time(&world.name, false)
            .unwrap_or(u64::MAX); // (size_t)-1 в C: BSP всегда "новее" патча
        if let Some(ft2) = host.fs_file_time(&entfilename, true) {
            if ft1 > ft2 {
                host.msg_dev(&format!(
                    "^1Entity patch {} is older than BSP. Ignored.\n",
                    entfilename
                ));
            } else if let Some(ents) = host.fs_load_file(&entfilename) {
                host.msg_dev(&format!("^2Read entity patch:^7 {}\n", entfilename));
                return Some(ents);
            }
        }
        Some(world.entities.clone())
    }

    /// `SV_CreateBaseline` + `pfnCreateInstancedBaselines()`.
    pub fn sv_create_baseline<H: SvInitHost>(&self, host: &mut H) {
        for e in 0..self.svgame.num_entities {
            if self.edict_valid(e) {
                host.baseline_for_entity(e);
            }
        }
        host.create_instanced_baselines();
    }

    /// `SV_FreeOldEntities`: убивает `FL_KILLME` от `maxClients+1` и
    /// ужимает `numEntities`, пока хвостовой edict свободен.
    pub fn sv_free_old_entities<H: SvInitHost>(&mut self, host: &mut H) {
        let start = self.svgame.globals.max_clients + 1;
        for i in start..self.svgame.num_entities {
            if i < 0 || i as usize >= self.svgame.edicts.len() {
                continue;
            }
            let idx = i as usize;
            if self.svgame.edicts[idx].free {
                continue;
            }
            if self.svgame.edicts[idx].flags & FL_KILLME != 0 {
                self.svgame.edicts[idx].free = true;
                host.free_edict(i);
            }
        }
        while self.svgame.num_entities > 0 {
            let last = (self.svgame.num_entities - 1) as usize;
            match self.svgame.edicts.get(last) {
                Some(ent) if ent.free => self.svgame.num_entities -= 1,
                _ => break,
            }
        }
    }

    /// `SV_ActivateServer`: precache спрайтов muzzle/flare/ricochet,
    /// `pfnServerActivate`, baseline, consistency, settle-physics кадры,
    /// hostflags=0, state=ss_active, cfg-exec и master list.
    pub fn sv_activate_server<H: SvInitHost>(&mut self, host: &mut H) {
        if !self.svs.initialized {
            return;
        }
        for spr in [
            "sprites/muzzleflash.spr",
            "sprites/muzzleflash1.spr",
            "sprites/muzzleflash2.spr",
            "sprites/muzzleflash3.spr",
            "sprites/animglow01.spr",
            "sprites/richo1.spr",
        ] {
            host.pfn_precache_model(spr);
        }
        let (num_entities, max_clients) =
            (self.svgame.num_entities, self.svgame.globals.max_clients);
        host.server_activate(num_entities, max_clients);
        host.set_string_array_mode(true);
        self.sv_create_baseline(host);
        self.sv.num_consistency_resources = host.transfer_consistency_info();
        let sv_maxclients = host.cvar_int("sv_maxclients");
        for i in 0..sv_maxclients.max(0) {
            let idx = i as usize;
            if idx < self.svs.clients.len()
                && self.svs.clients[idx].state >= ClientState::Connected
            {
                host.netchan_clear(i);
                self.svs.clients[idx].delta_sequence = -1;
            }
        }
        let mut num_frames: i32 = if self.sv.loadgame { 1 } else { 2 };
        if !self.sv.loadgame || self.svgame.globals.changelevel {
            self.host_frametime = 0.1;
        }
        // GoldSrc rules: умножение на maxclients (ломает звук func_rotating в MP)
        num_frames *= host.cvar_int("sv_maxclients");
        for _ in 0..num_frames {
            host.physics();
        }
        self.svgame.oldmovevars = MoveVars::default();
        self.svgame.globals.changelevel = false;
        self.sv.hostflags = 0;
        if self.svgame.globals.max_clients > 1 {
            host.msg_dev(&format!(
                "{} player server started\n",
                self.svgame.globals.max_clients
            ));
            host.cvar_reset("clockwindow");
        } else {
            if !host.is_dedicated() {
                host.cvar_set_float("clockwindow", 0.0);
            }
            host.msg_dev("Game started\n");
        }
        let mapname = host.get_string(self.svgame.globals.mapname);
        host.log_printf(&format!("Started map \"{}\" (CRC \"0\")\n", mapname));
        if host.is_dedicated() {
            host.mod_free_unused();
        }
        self.sv.state = SvState::Active;
        host.physinfo_set_modified(true);
        self.sv.changelevel = false;
        self.sv.paused = false;
        host.host_set_server_state(self.sv.state);
        if host.cvar_int("sv_maxclients") > 1 {
            if !host.is_dedicated() {
                let cfg = host.cvar_string("lservercfgfile");
                if !cfg.is_empty() {
                    host.cbuf_add_text(&format!("exec {}\n", cfg));
                }
            }
            if host.cvar_int("public_server") != 0 {
                host.msg_dev("Adding your server to master server list\n");
                host.master_add();
            }
        }
        let mapchangecfg = host.cvar_string("mapchangecfgfile");
        if !mapchangecfg.is_empty() {
            host.cbuf_add_text(&format!("exec {}\n", mapchangecfg));
        }
    }

    /// `SV_DeactivateServer`: `pfnServerDeactivate`, state=ss_dead, чистка
    /// edicts/phys/strings, кламп maxplayers>32, освобождение client frames,
    /// сброс globals (maxEntities/maxClients/numEntities/startspot/mapname).
    pub fn sv_deactivate_server<H: SvInitHost>(&mut self, host: &mut H) {
        if !self.svs.initialized || self.sv.state == SvState::Dead {
            return;
        }
        host.server_deactivate();
        self.sv.state = SvState::Dead;
        host.free_edicts();
        host.clear_phys_ents();
        host.empty_string_pool();
        if host.cvar_int("sv_maxclients") > 32 {
            host.cvar_set_float("maxplayers", 32.0);
        }
        for i in 0..self.svgame.globals.max_clients.max(0) {
            let idx = i as usize;
            if idx < self.svs.clients.len() {
                self.svs.clients[idx].frames_present = false;
            }
        }
        self.svgame.globals.max_entities = host.gameinfo_max_edicts();
        self.svgame.globals.max_clients = host.cvar_int("sv_maxclients");
        self.svgame.num_entities = self.svgame.globals.max_clients + 1;
        self.svgame.globals.startspot = 0;
        self.svgame.globals.mapname = 0;
    }

    /// `SV_LevelInit`: спавн энтити уровня. loadGame: `SV_LoadGameState`,
    /// при неудаче спавн из entity script; затем adjacent ents. Свежая
    /// игра: `pfnResetGlobalState` + спавн + `frametime=0`. В обоих путях
    /// `sv_newunit` (очистка save dir + сброс cvar) и `SV_FreeOldEntities`.
    pub fn sv_level_init<H: SvInitHost>(
        &mut self,
        host: &mut H,
        p_map_name: &str,
        p_old_level: Option<&str>,
        p_landmark_name: Option<&str>,
        load_game: bool,
    ) {
        if !self.svs.initialized {
            return;
        }
        host.set_string_array_mode(false);
        if load_game {
            if !host.load_game_state(p_map_name, true) {
                let entities = self.sv_entity_script(host);
                self.sv.spawned_entities_text = entities.clone().unwrap_or_default();
                host.spawn_entities(p_map_name, entities.as_deref());
            }
            if let Some(old_level) = p_old_level {
                host.load_adjacent_ents(old_level, p_landmark_name);
            }
            if host.cvar_int("sv_newunit") != 0 {
                host.clear_save_dir();
            }
        } else {
            host.reset_global_state();
            let entities = self.sv_entity_script(host);
            self.sv.spawned_entities_text = entities.clone().unwrap_or_default();
            host.spawn_entities(p_map_name, entities.as_deref());
            self.svgame.globals.frametime = 0.0;
            if host.cvar_int("sv_newunit") != 0 {
                host.clear_save_dir();
            }
        }
        self.sv.resourcelistcache = false;
        self.sv.reslist_rescount = 0;
        host.cvar_set_float("sv_newunit", 0.0);
        self.sv_free_old_entities(host);
    }

    /// `SV_SpawnServer`: подготовка к загрузке новой карты. Сохраняет
    /// loadgame/background/changelevel/paused, вайпит `sv` (`memset 0`),
    /// восстанавливает их + `time=1.0`, инициализирует буферы, понижает
    /// spawned-клиентов до connected, нормализует skill (round+bound 0..3),
    /// выставляет background-cvars, грузит мир `maps/<name>.bsp`, регистрирует
    /// сабмодели `*i`, переходит в ss_loading, чистит мир.
    pub fn sv_spawn_server<H: SvInitHost>(
        &mut self,
        host: &mut H,
        mapname: &str,
        startspot: Option<&str>,
    ) -> bool {
        let saved_loadgame = self.sv.loadgame;
        let saved_background = self.sv.background;
        let saved_changelevel = self.sv.changelevel;
        let saved_paused = self.sv.paused;

        if self.sv.state == SvState::Dead {
            self.sv_init_game(host);
        } else if !host.cvar_modified("sv_maxclients") {
            host.execute_string("latch\n");
        } else {
            host.msg_dev("SV_SpawnServer: while 'maxplayers' was modified.\n");
        }
        for name in ["sv_maxclients", "deathmatch", "teamplay", "coop"] {
            host.cvar_clear_modified(name);
        }
        if !self.svs.initialized {
            return false;
        }
        self.svgame.globals.changelevel = false;
        self.svs.timestart = host.double_time();
        self.svs.spawncount += 1;
        match startspot {
            Some(spot) => host.msg_dev(&format!("Spawn Server: {} [{}]\n", mapname, spot)),
            None => host.msg_dev(&format!("Spawn Server: {}\n", mapname)),
        }
        host.log_open();
        host.log_printf(&format!("Loading map \"{}\"\n", mapname));
        host.log_print_server_vars();

        self.sv.state = SvState::Dead;
        host.host_set_server_state(SvState::Dead);
        self.sv = Server::new(); // Q_memset(&sv, 0, sizeof(sv))
        self.sv.paused = saved_paused;
        self.sv.loadgame = saved_loadgame;
        self.sv.background = saved_background;
        self.sv.changelevel = saved_changelevel;
        self.sv.time = 1.0;
        self.svgame.globals.time = self.sv.time;

        for buf in [
            "Datagram",
            "Datagram R",
            "Multicast",
            "Signon",
            "Spectator Datagram",
        ] {
            host.bf_init(buf);
        }
        let sv_maxclients = host.cvar_int("sv_maxclients");
        for i in 0..sv_maxclients.max(0) {
            let idx = i as usize;
            if idx < self.svs.clients.len()
                && self.svs.clients[idx].state > ClientState::Connected
            {
                self.svs.clients[idx].state = ClientState::Connected;
            }
        }
        if host.cvar_int("coop") != 0 {
            host.cvar_set_float("deathmatch", 0.0);
        }
        let current_skill =
            bound_i32(0, (host.cvar_float("skill") + 0.5) as i32, 3);
        host.cvar_set_float("skill", current_skill as f32);
        let bg = if self.sv.background { "1" } else { "0" };
        host.cvar_full_set("sv_background", bg, CVAR_READ_ONLY);
        host.cvar_full_set("cl_background", bg, CVAR_READ_ONLY);

        self.sv.name = truncate_string(&fs_map_file_base(mapname));
        self.sv.startspot = startspot.map(truncate_string).unwrap_or_default();
        // Q_snprintf(model_precache[1], CS_SIZE, "maps/%s.bsp", sv.name)
        let world_path = truncate_cs(&format!("maps/{}.bsp", self.sv.name));
        self.sv.model_precache[1] = world_path.clone();
        let loaded = host.load_world(&world_path, host.cvar_int("sv_maxclients") > 1);
        self.sv.checksum = loaded.checksum;
        self.sv.worldmodel = Some(loaded.model);
        host.sequence_on_level_load(&self.sv.name.clone());
        let num_sub = self
            .sv
            .worldmodel
            .as_ref()
            .map(|w| w.numsubmodels)
            .unwrap_or(0);
        for i in 1..num_sub {
            let sub_name = format!("*{}", i);
            let idx = (i + 1) as usize;
            if idx < self.sv.model_precache.len() {
                self.sv.model_precache[idx] = truncate_cs(&sub_name);
            }
            host.register_model(&sub_name, i + 1);
        }
        self.sv.state = SvState::Loading;
        host.host_set_server_state(SvState::Loading);
        host.clear_world();
        true
    }

    /// `SV_InitGame`: новая игра. Если уже инициализирован — рестарт
    /// (`finalmsg` + `SV_Shutdown(true)`); иначе грузит progs при отсутствии
    /// instance, `CL_Drop`, `Delta_Init`, `pfnRegisterEncoders`. Далее:
    /// latch, разрешение deathmatch/teamplay/coop, форсинг DM на dedicated,
    /// подбор `maxplayers` по режиму, аллокации клиентов, NET_Config,
    /// gamemode в globals, client edicts, movevars, `initialized=true`.
    pub fn sv_init_game<H: SvInitHost>(&mut self, host: &mut H) {
        if self.svs.initialized {
            self.finalmsg = "Server restarted".to_string();
            host.sv_shutdown(true);
        } else {
            if !self.svgame.has_instance {
                host.reset_library_error();
                let dll = host.game_dll();
                if !host.load_progs(&dll) {
                    let err = host.library_error();
                    let text = format!(
                        "SV_InitGame: can't initialize \"{}\":\n{}",
                        dll, err
                    );
                    if host.is_in_menu() {
                        host.sys_warn(&text);
                    } else {
                        host.msg(&text);
                    }
                    return;
                }
                self.svgame.has_instance = true;
                host.msg_dev("Server loaded\n");
            }
            host.cl_drop();
            host.delta_init();
            host.register_encoders();
        }
        host.execute_string("latch\n");

        if host.cvar_float("coop") != 0.0
            && host.cvar_float("deathmatch") != 0.0
            && host.cvar_float("teamplay") != 0.0
        {
            host.msg_dev("Deathmatch, Teamplay and Coop set, defaulting to Deathmatch\n");
            host.cvar_full_set("coop", "0", CVAR_LATCH);
            host.cvar_full_set("teamplay", "0", CVAR_LATCH);
        }
        if host.is_dedicated()
            && host.cvar_float("coop") == 0.0
            && host.cvar_float("teamplay") == 0.0
        {
            host.cvar_full_set("deathmatch", "1", CVAR_LATCH);
        }
        // init clients: maxplayers по режиму игры
        if host.cvar_float("deathmatch") != 0.0 || host.cvar_float("teamplay") != 0.0 {
            let mc = host.cvar_int("sv_maxclients");
            if mc <= 1 {
                host.cvar_full_set("maxplayers", "8", CVAR_LATCH);
            } else if mc > MAX_CLIENTS {
                host.cvar_full_set("maxplayers", "32", CVAR_LATCH);
            }
        } else if host.cvar_float("coop") != 0.0 {
            if host.cvar_int("sv_maxclients") < 1 {
                host.cvar_full_set("maxplayers", "4", CVAR_LATCH);
            }
        } else {
            host.cvar_full_set("maxplayers", "1", CVAR_LATCH);
        }

        self.svgame.globals.max_clients = host.cvar_int("sv_maxclients");
        let max_clients = self.svgame.globals.max_clients;
        self.sv_update_backup = if max_clients == 1 && !host.is_dedicated() {
            SINGLEPLAYER_BACKUP
        } else {
            MULTIPLAYER_BACKUP
        };
        // аллокации: clients / packet_entities / baselines (размеры — как в C)
        self.svs.clients = vec![ClientSlot::default(); max_clients.max(0) as usize];
        self.svs.num_client_entities = max_clients
            .wrapping_mul(self.sv_update_backup)
            .wrapping_mul(64);
        self.svs.packet_entities_len = self.svs.num_client_entities;
        let max_edicts = host.gameinfo_max_edicts();
        self.svs.baselines_len = max_edicts;
        self.ensure_edicts(max_edicts.max(0) as usize);

        host.net_config(max_clients > 1, true);
        self.svgame.globals.deathmatch = host.cvar_int("deathmatch");
        self.svgame.globals.teamplay = host.cvar_int("teamplay");
        self.svgame.globals.coop = if max_clients > 1 {
            host.cvar_int("coop")
        } else {
            0
        };
        self.svs.last_heartbeat = MAX_HEARTBEAT;
        for i in 0..max_clients.max(0) {
            let ent_num = i + 1;
            self.ensure_edicts((ent_num + 1) as usize);
            host.init_edict(ent_num);
            self.svs.clients[i as usize].edict_index = ent_num;
        }
        host.update_movevars(true);
        self.svgame.num_entities = max_clients + 1;
        self.svs.initialized = true;
    }

    /// `SV_Active`: `svs.initialized`.
    pub fn sv_active(&self) -> bool {
        self.svs.initialized
    }

    /// Эффективный entity-текст текущего уровня: после `sv_level_init` —
    /// текст, ушедший в `spawn_entities` (`.ent`-патч, если применили);
    /// иначе — entities загруженного мира.
    pub fn effective_entity_text(&self) -> &str {
        if !self.sv.spawned_entities_text.is_empty() {
            &self.sv.spawned_entities_text
        } else if let Some(w) = &self.sv.worldmodel {
            &w.entities
        } else {
            ""
        }
    }

    /// Распарсенные сущности эффективного entity-текста (см. [`parse_entity_lump`]).
    pub fn parsed_entities(&self) -> Vec<ParsedEntity> {
        parse_entity_lump(self.effective_entity_text())
    }

    /// Worldspawn-сущность спавненой карты (`None` до загрузки мира).
    pub fn worldspawn_entity(&self) -> Option<ParsedEntity> {
        worldspawn_from_entities(self.effective_entity_text())
    }

    /// Все точки спавна игрока спавненой карты в порядке файла.
    pub fn player_spawns(&self) -> Vec<PlayerSpawn> {
        player_spawns_from_entities(self.effective_entity_text())
    }

    /// Главная точка спавна для камеры/первого игрока: первая
    /// `info_player_start`, иначе первая спавн-сущность (см.
    /// [`primary_player_spawn_from_entities`]). `None` — карты нет.
    pub fn primary_player_spawn(&self) -> Option<PlayerSpawn> {
        primary_player_spawn_from_entities(self.effective_entity_text())
    }

    /// `SV_ForceError` (только singleplayer-тест): `write_bad_message=true`.
    pub fn sv_force_error<H: SvInitHost>(&mut self, host: &mut H) {
        if host.cvar_int("sv_maxclients") != 1 {
            return;
        }
        self.sv.write_bad_message = true;
    }

    /// `SV_InitGameProgs`: загрузить progs, если ещё не загружены; ошибку
    /// сразу сбросить (`Com_ResetLibraryError` безусловен).
    pub fn sv_init_game_progs<H: SvInitHost>(&mut self, host: &mut H) {
        if self.svgame.has_instance {
            return;
        }
        let dll = host.game_dll();
        if host.load_progs(&dll) {
            self.svgame.has_instance = true;
        }
        host.reset_library_error();
    }

    /// `SV_FreeGameProgs`: выгрузить progs, только если сервер неактивен.
    pub fn sv_free_game_progs<H: SvInitHost>(&mut self, host: &mut H) {
        if self.svs.initialized {
            return;
        }
        host.unload_progs();
        self.svgame.has_instance = false;
    }

    /// `SV_NewGame`: полная последовательность запуска карты —
    /// проверка карты / deactivate, spawn server, level init, activate.
    /// При `xashds_hacks` — `wait;rcon map ...; wait;connect` в консоль и
    /// немедленный `true` без спавна.
    pub fn sv_new_game<H: SvInitHost>(
        &mut self,
        host: &mut H,
        map_name: &str,
        load_game: bool,
    ) -> bool {
        if !load_game {
            let sp_entity = host.gameinfo_sp_entity();
            if !host.map_is_valid(map_name, &sp_entity, None) {
                return false;
            }
            host.clear_save_dir();
            host.sv_shutdown(true);
        } else {
            host.stop_all_sounds();
            self.sv_deactivate_server(host);
        }
        if host.cvar_int("xashds_hacks") != 0 {
            host.cbuf_insert_text(&format!("wait;rcon map {}\n", map_name));
            host.cbuf_add_text("wait;connect 127.0.0.1\n");
            return true;
        }
        self.sv.loadgame = load_game;
        self.sv.background = false;
        self.sv.changelevel = false;
        if !self.sv_spawn_server(host, map_name, None) {
            return false;
        }
        self.sv_level_init(host, map_name, None, None, load_game);
        self.sv.loadgame = load_game;
        self.sv_activate_server(host);
        self.sv.state == SvState::Active
    }
}

// ============================ тесты ============================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    #[derive(Debug, Default)]
    struct Mock {
        cvars: HashMap<String, f32>,
        strings: HashMap<String, String>,
        modified: HashSet<String>,
        events: Vec<String>,
        dedicated: bool,
        in_menu: bool,
        load_progs_ok: bool,
        files: HashMap<String, String>,
        file_times: HashMap<String, u64>,
        world_name: String,
        world_entities: String,
        num_submodels: i32,
        load_game_state_ok: bool,
        map_valid: bool,
        consistency: i32,
    }

    impl Mock {
        fn new() -> Self {
            Mock {
                cvars: [
                    ("sv_maxclients", 2.0),
                    ("skill", 1.0),
                    ("xashds_hacks", 0.0),
                ]
                .iter()
                .map(|(k, v)| (k.to_string(), *v))
                .collect(),
                dedicated: false,
                in_menu: false,
                load_progs_ok: true,
                world_name: "maps/c0a0.bsp".to_string(),
                world_entities: "internal-ents".to_string(),
                num_submodels: 1,
                load_game_state_ok: false,
                map_valid: true,
                consistency: 3,
                ..Default::default()
            }
        }
        fn set_cvar(&mut self, name: &str, v: f32) {
            self.cvars.insert(name.to_string(), v);
        }
        fn has(&self, prefix: &str) -> bool {
            self.events.iter().any(|e| e.starts_with(prefix))
        }
        fn count(&self, prefix: &str) -> usize {
            self.events.iter().filter(|e| e.starts_with(prefix)).count()
        }
        fn ev(&mut self, s: String) {
            self.events.push(s);
        }
    }

    impl SvInitHost for Mock {
        fn cvar_int(&self, name: &str) -> i32 {
            self.cvars.get(name).copied().unwrap_or(0.0) as i32
        }
        fn cvar_float(&self, name: &str) -> f32 {
            self.cvars.get(name).copied().unwrap_or(0.0)
        }
        fn cvar_string(&self, name: &str) -> String {
            self.strings.get(name).cloned().unwrap_or_default()
        }
        fn cvar_set_float(&mut self, name: &str, v: f32) {
            self.ev(format!("setfloat:{}={}", name, v));
            self.cvars.insert(name.to_string(), v);
            if name == "maxplayers" {
                self.cvars.insert("sv_maxclients".to_string(), v);
            }
        }
        fn cvar_full_set(&mut self, name: &str, value: &str, flags: i32) {
            self.ev(format!("fullset:{}={}@{}", name, value, flags));
            if let Ok(v) = value.parse::<f32>() {
                self.cvars.insert(name.to_string(), v);
                if name == "maxplayers" {
                    self.cvars.insert("sv_maxclients".to_string(), v);
                }
            }
        }
        fn cvar_reset(&mut self, name: &str) {
            self.ev(format!("cvar_reset:{}", name));
        }
        fn cvar_modified(&self, name: &str) -> bool {
            self.modified.contains(name)
        }
        fn cvar_clear_modified(&mut self, name: &str) {
            self.ev(format!("clear_mod:{}", name));
            self.modified.remove(name);
        }
        fn host_error(&mut self, msg: &str) {
            self.ev(format!("host_error:{}", msg));
        }
        fn msg_dev(&mut self, t: &str) {
            self.ev(format!("msg_dev:{}", t));
        }
        fn msg(&mut self, t: &str) {
            self.ev(format!("msg:{}", t));
        }
        fn sys_warn(&mut self, t: &str) {
            self.ev(format!("sys_warn:{}", t));
        }
        fn log_printf(&mut self, t: &str) {
            self.ev(format!("log:{}", t));
        }
        fn log_open(&mut self) {
            self.ev("log_open".into());
        }
        fn log_print_server_vars(&mut self) {
            self.ev("log_vars".into());
        }
        fn is_dedicated(&self) -> bool {
            self.dedicated
        }
        fn is_in_menu(&self) -> bool {
            self.in_menu
        }
        fn double_time(&self) -> f64 {
            42.5
        }
        fn host_set_server_state(&mut self, s: SvState) {
            self.ev(format!("state:{}", s.as_c_int()));
        }
        fn execute_string(&mut self, c: &str) {
            self.ev(format!("exec:{}", c));
        }
        fn cbuf_add_text(&mut self, t: &str) {
            self.ev(format!("cbuf_add:{}", t));
        }
        fn cbuf_insert_text(&mut self, t: &str) {
            self.ev(format!("cbuf_insert:{}", t));
        }
        fn get_string(&self, offset: u32) -> String {
            if offset == 0 {
                "c0a0".to_string()
            } else {
                format!("str#{}", offset)
            }
        }
        fn physinfo_set_modified(&mut self, v: bool) {
            self.ev(format!("physinfo_mod:{}", v));
        }
        fn netchan_clear(&mut self, i: i32) {
            self.ev(format!("netchan_clear:{}", i));
        }
        fn master_add(&mut self) {
            self.ev("master_add".into());
        }
        fn fs_file_time(&self, name: &str, _gamedir: bool) -> Option<u64> {
            self.file_times.get(name).copied()
        }
        fn fs_load_file(&self, name: &str) -> Option<String> {
            self.files.get(name).cloned()
        }
        fn load_world(&mut self, path: &str, mp: bool) -> LoadedWorld {
            self.ev(format!("load_world:{}:{}", path, mp));
            LoadedWorld {
                checksum: 1234,
                model: WorldModel {
                    name: self.world_name.clone(),
                    entities: self.world_entities.clone(),
                    numsubmodels: self.num_submodels,
                },
            }
        }
        fn register_model(&mut self, name: &str, idx: i32) {
            self.ev(format!("reg_model:{}:{}", name, idx));
        }
        fn sequence_on_level_load(&mut self, m: &str) {
            self.ev(format!("sequence:{}", m));
        }
        fn clear_world(&mut self) {
            self.ev("clear_world".into());
        }
        fn bf_init(&mut self, n: &str) {
            self.ev(format!("bf_init:{}", n));
        }
        fn write_modelindex(&mut self, i: i32, n: &str) {
            self.ev(format!("svc_model:{}:{}", i, n));
        }
        fn write_soundindex(&mut self, i: i32, n: &str) {
            self.ev(format!("svc_sound:{}:{}", i, n));
        }
        fn write_eventindex(&mut self, i: i32, n: &str) {
            self.ev(format!("svc_event:{}:{}", i, n));
        }
        fn pfn_precache_model(&mut self, n: &str) -> i32 {
            self.ev(format!("precache_model:{}", n));
            1
        }
        fn server_activate(&mut self, n: i32, mc: i32) {
            self.ev(format!("server_activate:{}:{}", n, mc));
        }
        fn server_deactivate(&mut self) {
            self.ev("server_deactivate".into());
        }
        fn reset_global_state(&mut self) {
            self.ev("reset_global_state".into());
        }
        fn register_encoders(&mut self) {
            self.ev("register_encoders".into());
        }
        fn create_instanced_baselines(&mut self) {
            self.ev("instanced_baselines".into());
        }
        fn baseline_for_entity(&mut self, e: i32) {
            self.ev(format!("baseline:{}", e));
        }
        fn free_edict(&mut self, e: i32) {
            self.ev(format!("free_edict:{}", e));
        }
        fn spawn_entities(&mut self, m: &str, ents: Option<&str>) {
            self.ev(format!("spawn_entities:{}:{:?}", m, ents));
        }
        fn load_game_state(&mut self, l: &str, cp: bool) -> bool {
            self.ev(format!("load_game_state:{}:{}", l, cp));
            self.load_game_state_ok
        }
        fn load_adjacent_ents(&mut self, old: &str, lm: Option<&str>) {
            self.ev(format!("adjacent:{}:{:?}", old, lm));
        }
        fn clear_save_dir(&mut self) {
            self.ev("clear_save_dir".into());
        }
        fn set_string_array_mode(&mut self, d: bool) {
            self.ev(format!("string_array_mode:{}", d));
        }
        fn empty_string_pool(&mut self) {
            self.ev("empty_string_pool".into());
        }
        fn clear_phys_ents(&mut self) {
            self.ev("clear_phys".into());
        }
        fn free_edicts(&mut self) {
            self.ev("free_edicts".into());
        }
        fn transfer_consistency_info(&mut self) -> i32 {
            self.ev("transfer_consistency".into());
            self.consistency
        }
        fn physics(&mut self) {
            self.ev("physics".into());
        }
        fn update_movevars(&mut self, init: bool) {
            self.ev(format!("update_movevars:{}", init));
        }
        fn init_edict(&mut self, e: i32) {
            self.ev(format!("init_edict:{}", e));
        }
        fn net_config(&mut self, mp: bool, en: bool) {
            self.ev(format!("net_config:{}:{}", mp, en));
        }
        fn load_progs(&mut self, g: &str) -> bool {
            self.ev(format!("load_progs:{}", g));
            self.load_progs_ok
        }
        fn unload_progs(&mut self) {
            self.ev("unload_progs".into());
        }
        fn reset_library_error(&mut self) {
            self.ev("reset_lib_err".into());
        }
        fn library_error(&self) -> String {
            "LIBERR".to_string()
        }
        fn game_dll(&self) -> String {
            "dlls/hl.dll".to_string()
        }
        fn gameinfo_max_edicts(&self) -> i32 {
            64
        }
        fn gameinfo_sp_entity(&self) -> String {
            "info_player_start".to_string()
        }
        fn map_is_valid(&self, m: &str, sp: &str, _lm: Option<&str>) -> bool {
            self.map_valid && !m.is_empty() && !sp.is_empty()
        }
        fn delta_init(&mut self) {
            self.ev("delta_init".into());
        }
        fn cl_drop(&mut self) {
            self.ev("cl_drop".into());
        }
        fn sv_shutdown(&mut self, r: bool) {
            self.ev(format!("sv_shutdown:{}", r));
        }
        fn stop_all_sounds(&mut self) {
            self.ev("stop_sounds".into());
        }
        fn mod_free_unused(&mut self) {
            self.ev("mod_free_unused".into());
        }
    }

    #[test]
    fn model_index_dedupe_fixslashes_bang_and_broadcast() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        assert_eq!(s.sv_model_index(&mut h, None), 0);
        assert_eq!(s.sv_model_index(&mut h, Some("")), 0);
        // !-стрип + слэши + регистронезависимый dedupe
        assert_eq!(s.sv_model_index(&mut h, Some("!models\\Foo.mdl")), 1);
        assert_eq!(s.sv_model_index(&mut h, Some("MODELS/foo.MDL")), 1);
        assert_eq!(s.sv.model_precache[1], "models/Foo.mdl");
        // state != ss_loading -> svc_modelindex в reliable
        assert!(h.has("svc_model:1:models/Foo.mdl"));
        // в ss_loading рассылки нет
        s.sv.state = SvState::Loading;
        assert_eq!(s.sv_model_index(&mut h, Some("models/bar.mdl")), 2);
        assert!(!h.has("svc_model:2:"));
        // обрезка до CS_SIZE-1
        let long = "x".repeat(80);
        let idx = s.sv_model_index(&mut h, Some(&long));
        assert_eq!(s.sv.model_precache[idx as usize].len(), CS_SIZE - 1);
    }

    #[test]
    fn sound_index_bang_rejected_and_reslist_reset_only_on_new() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        assert_eq!(s.sv_sound_index(&mut h, Some("!sentence")), 0);
        assert_eq!(s.sv.model_precache[1], ""); // ничего не записалось
        s.sv.resourcelistcache = true;
        s.sv.reslist_rescount = 7;
        assert_eq!(s.sv_sound_index(&mut h, Some("amb\\wind.wav")), 1);
        assert!(!s.sv.resourcelistcache);
        assert_eq!(s.sv.reslist_rescount, 0);
        assert_eq!(s.sv.sound_precache[1], "amb/wind.wav");
        // дубликат: early return, cache не трогаем
        s.sv.resourcelistcache = true;
        s.sv.reslist_rescount = 7;
        assert_eq!(s.sv_sound_index(&mut h, Some("AMB/WIND.WAV")), 1);
        assert!(s.sv.resourcelistcache && s.sv.reslist_rescount == 7);
    }

    #[test]
    fn generic_index_found_before_loading_gate_new_only_in_loading() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.sv.state = SvState::Loading;
        assert_eq!(s.sv_generic_index(&mut h, Some("gfx/logo.lmp")), 1);
        assert_eq!(s.sv.files_precache[1], "gfx/logo.lmp");
        // уже загруженный отдаётся и вне ss_loading (поиск раньше гейта)
        s.sv.state = SvState::Active;
        assert_eq!(s.sv_generic_index(&mut h, Some("GFX/LOGO.LMP")), 1);
        // новая запись вне загрузки -> Host_Error + 0, не записана
        assert_eq!(s.sv_generic_index(&mut h, Some("new.dat")), 0);
        assert!(h.has("host_error:SV_PrecacheGeneric: ( new.dat )"));
        assert_eq!(s.sv.files_precache[2], "");
    }

    #[test]
    fn event_index_overflow_host_error() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.sv.state = SvState::Loading;
        for i in 0..(MAX_EVENTS as i32 - 1) {
            let name = format!("ev{}", i);
            assert_eq!(s.sv_event_index(&mut h, Some(&name)), i + 1);
        }
        assert_eq!(s.sv_event_index(&mut h, Some("one_too_many")), 0);
        assert!(h.has("host_error:SV_EventIndex: MAX_EVENTS limit exceeded"));
    }

    #[test]
    fn entity_script_patch_freshness() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        // нет worldmodel -> None
        assert_eq!(s.sv_entity_script(&mut h), None);
        s.sv.worldmodel = Some(WorldModel {
            name: "maps/c0a0.bsp".into(),
            entities: "internal".into(),
            numsubmodels: 1,
        });
        h.files
            .insert("maps/c0a0.ent".into(), "patched".into());
        // BSP новее патча -> ignored, внутренние
        h.file_times.insert("maps/c0a0.bsp".into(), 200);
        h.file_times.insert("maps/c0a0.ent".into(), 100);
        assert_eq!(s.sv_entity_script(&mut h).as_deref(), Some("internal"));
        assert!(h.has("msg_dev:^1Entity patch maps/c0a0.ent is older"));
        // равное время -> патч свежий (ft1 > ft2 ложно), грузится
        h.file_times.insert("maps/c0a0.ent".into(), 200);
        assert_eq!(s.sv_entity_script(&mut h).as_deref(), Some("patched"));
        // патч свежее, но файл не читается -> внутренние
        h.file_times.insert("maps/c0a0.ent".into(), 300);
        h.files.remove("maps/c0a0.ent");
        assert_eq!(s.sv_entity_script(&mut h).as_deref(), Some("internal"));
        // патча нет вовсе (ft2 = -1) -> внутренние
        h.file_times.remove("maps/c0a0.ent");
        assert_eq!(s.sv_entity_script(&mut h).as_deref(), Some("internal"));
    }

    #[test]
    fn free_old_entities_killme_and_trailing_trim() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.svgame.globals.max_clients = 2; // слоты 0..=2 защищены
        s.svgame.edicts = vec![
            Edict::default(),                             // 0 world
            Edict::default(),                             // 1 client
            Edict { free: false, flags: FL_KILLME },      // 2 client slot: не трогаем
            Edict { free: false, flags: FL_KILLME },      // 3 killme
            Edict::default(),                             // 4 живой хвост
            Edict { free: false, flags: FL_KILLME },      // 5 killme, хвост
        ];
        s.svgame.num_entities = 6;
        s.sv_free_old_entities(&mut h);
        assert!(!s.svgame.edicts[2].free);
        assert!(s.svgame.edicts[3].free && s.svgame.edicts[5].free);
        assert!(!s.svgame.edicts[4].free);
        assert_eq!(s.svgame.num_entities, 5);
        assert!(h.has("free_edict:3") && h.has("free_edict:5"));
        assert!(!h.has("free_edict:2"));
    }

    #[test]
    fn create_baseline_only_valid_plus_instanced() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.svgame.edicts = vec![
            Edict::default(),
            Edict { free: true, flags: 0 },
            Edict::default(),
        ];
        s.svgame.num_entities = 3;
        s.sv_create_baseline(&mut h);
        assert!(h.has("baseline:0") && h.has("baseline:2"));
        assert!(!h.has("baseline:1"));
        assert!(h.has("instanced_baselines"));
    }

    #[test]
    fn spawn_server_wipes_restores_and_registers_submodels() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        h.set_cvar("sv_maxclients", 2.0);
        h.set_cvar("skill", 3.7); // round 4 -> bound 3
        h.set_cvar("coop", 1.0);
        h.num_submodels = 3;
        s.svs.initialized = true;
        s.svs.clients = vec![
            ClientSlot { state: ClientState::Spawned, ..Default::default() },
            ClientSlot { state: ClientState::Connected, ..Default::default() },
        ];
        s.sv.state = SvState::Active;
        s.sv.paused = true;
        s.sv.loadgame = true;
        s.sv.background = true;
        s.sv.changelevel = true;
        s.sv.model_precache[1] = "stale".into();

        assert!(s.sv_spawn_server(&mut h, "maps/c1a0.bsp", Some("start")));
        assert_eq!(s.svs.spawncount, 1);
        assert_eq!(s.svs.timestart, 42.5);
        assert_eq!(s.sv.time, 1.0);
        assert_eq!(s.svgame.globals.time, 1.0);
        assert!(s.sv.paused && s.sv.loadgame && s.sv.background && s.sv.changelevel);
        assert_eq!(s.sv.name, "c1a0");
        assert_eq!(s.sv.startspot, "start");
        assert_eq!(s.sv.model_precache[1], "maps/c1a0.bsp");
        assert_eq!(s.sv.model_precache[2], "*1");
        assert_eq!(s.sv.model_precache[3], "*2");
        assert_eq!(s.sv.state, SvState::Loading);
        assert_eq!(s.svs.clients[0].state, ClientState::Connected); // spawned -> connected
        assert_eq!(s.svs.clients[1].state, ClientState::Connected);
        assert_eq!(s.sv.checksum, 1234);
        // skill bounded, coop форсит deathmatch=0, background=1 READ_ONLY
        assert_eq!(h.cvar_float("skill"), 3.0);
        assert!(h.has("setfloat:deathmatch=0"));
        assert!(h.has(&format!(
            "fullset:sv_background=1@{}",
            CVAR_READ_ONLY
        )));
        assert_eq!(h.count("bf_init:"), 5);
        assert!(h.has("reg_model:*2:3"));
        assert!(h.has("clear_world"));
        // latch не модифицирован -> execute latch (state != Dead)
        assert!(h.has("exec:latch\n"));
    }

    #[test]
    fn spawn_server_returns_false_when_not_initialized() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.sv.state = SvState::Active; // не Dead -> без InitGame
        s.svs.initialized = false;
        assert!(!s.sv_spawn_server(&mut h, "maps/x.bsp", None));
    }

    #[test]
    fn init_game_dm_all_flags_and_singleplayer_modes() {
        // все три режима -> DM (coop/teamplay сброшены), maxplayers 8
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.svgame.has_instance = true;
        h.set_cvar("coop", 1.0);
        h.set_cvar("deathmatch", 1.0);
        h.set_cvar("teamplay", 1.0);
        h.set_cvar("sv_maxclients", 1.0);
        s.sv_init_game(&mut h);
        assert!(h.has("fullset:coop=0"));
        assert!(h.has("fullset:teamplay=0"));
        assert!(h.has("fullset:maxplayers=8"));
        assert_eq!(s.svgame.globals.max_clients, 8);
        assert_eq!(s.sv_update_backup, MULTIPLAYER_BACKUP);
        assert_eq!(s.svs.num_client_entities, 8 * MULTIPLAYER_BACKUP * 64);
        assert_eq!(s.svs.packet_entities_len, s.svs.num_client_entities);
        assert_eq!(s.svs.baselines_len, 64);
        assert_eq!(s.svs.clients.len(), 8);
        assert_eq!(s.svs.clients[7].edict_index, 8);
        assert_eq!(s.svgame.num_entities, 9);
        assert!(s.svs.initialized && s.sv_active());
        assert_eq!(s.svs.last_heartbeat, MAX_HEARTBEAT);
        assert_eq!(s.svgame.globals.coop, 0); // coop сброшен fullset'ом выше

        // чистый singleplayer -> maxplayers 1, backup 16
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.svgame.has_instance = true;
        s.sv_init_game(&mut h);
        assert!(h.has("fullset:maxplayers=1"));
        assert_eq!(s.sv_update_backup, SINGLEPLAYER_BACKUP);
        assert_eq!(s.svgame.globals.max_clients, 1);
        assert_eq!(s.svs.num_client_entities, 1 * SINGLEPLAYER_BACKUP * 64);
    }

    #[test]
    fn init_game_load_progs_failure_returns_uninitialized() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        h.load_progs_ok = false;
        h.in_menu = true;
        s.sv_init_game(&mut h);
        assert!(!s.svs.initialized);
        assert!(!s.svgame.has_instance);
        assert!(h.has("sys_warn:SV_InitGame: can't initialize \"dlls/hl.dll\":\nLIBERR"));
        assert!(!h.has("cl_drop"));
    }

    #[test]
    fn activate_server_frames_state_and_noop_when_uninitialized() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.sv_activate_server(&mut h);
        assert!(h.events.is_empty());

        s.svs.initialized = true;
        s.svgame.globals.max_clients = 2;
        s.svgame.num_entities = 3;
        s.svs.clients = vec![
            ClientSlot { state: ClientState::Spawned, delta_sequence: 5, ..Default::default() },
            ClientSlot { state: ClientState::Free, delta_sequence: 5, ..Default::default() },
        ];
        s.sv_activate_server(&mut h);
        // 6 спрайтов первыми, physics: 2 кадра * 2 клиента = 4
        assert_eq!(h.count("precache_model:"), 6);
        assert_eq!(h.count("physics"), 4);
        assert_eq!(s.host_frametime, 0.1);
        assert_eq!(s.sv.state, SvState::Active);
        assert_eq!(s.sv.num_consistency_resources, 3);
        assert_eq!(s.svs.clients[0].delta_sequence, -1);
        assert_eq!(s.svs.clients[1].delta_sequence, 5); // cs_free не трогаем
        assert!(!s.svgame.globals.changelevel);
        assert!(h.has("log:Started map \"c0a0\" (CRC \"0\")\n"));
        // прекеш-порядок: muzzleflash.spr первым
        assert_eq!(h.events[0], "precache_model:sprites/muzzleflash.spr");
    }

    #[test]
    fn deactivate_server_resets_globals_and_clamps() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.svs.initialized = true;
        s.sv.state = SvState::Active;
        s.svgame.globals.max_clients = 2;
        s.svgame.globals.mapname = 9;
        s.svgame.globals.startspot = 4;
        s.svs.clients = vec![
            ClientSlot { frames_present: true, ..Default::default() },
            ClientSlot { frames_present: true, ..Default::default() },
        ];
        h.set_cvar("sv_maxclients", 40.0);
        s.sv_deactivate_server(&mut h);
        assert_eq!(s.sv.state, SvState::Dead);
        assert_eq!(h.cvar_float("maxplayers"), 32.0);
        assert_eq!(s.svgame.globals.max_entities, 64);
        // C: sv_maxclients — тот же cvar, что и maxplayers (sv_main.c:963),
        // Cvar_SetFloat меняет его сразу (force=true), кламп идёт ДО
        // maxClients = sv_maxclients->integer (sv_init.c:421-434) -> 32/33.
        assert_eq!(s.svgame.globals.max_clients, 32);
        assert_eq!(s.svgame.num_entities, 33);
        assert_eq!(s.svgame.globals.mapname, 0);
        assert_eq!(s.svgame.globals.startspot, 0);
        assert!(s.svs.clients.iter().all(|c| !c.frames_present));
        // второй вызов на ss_dead — no-op
        let n = h.events.len();
        s.sv_deactivate_server(&mut h);
        assert_eq!(h.events.len(), n);
    }

    #[test]
    fn level_init_paths_loadgame_and_fresh() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.svs.initialized = true;
        s.sv.worldmodel = Some(WorldModel {
            name: "maps/c0a0.bsp".into(),
            entities: "internal".into(),
            numsubmodels: 1,
        });
        s.svgame.globals.frametime = 9.0;
        h.set_cvar("sv_newunit", 1.0);
        s.sv_level_init(&mut h, "c0a0", None, None, false);
        assert!(h.has("reset_global_state"));
        assert!(h.has("spawn_entities:c0a0:Some(\"internal\")"));
        assert_eq!(s.svgame.globals.frametime, 0.0);
        assert!(h.has("clear_save_dir"));
        assert_eq!(h.cvar_float("sv_newunit"), 0.0);

        // loadGame успешен -> спавна нет, adjacent ents есть
        h.events.clear();
        h.load_game_state_ok = true;
        s.sv_level_init(&mut h, "c1", Some("c0a0"), Some("lm"), true);
        assert!(h.has("load_game_state:c1:true"));
        assert!(!h.has("spawn_entities:"));
        assert!(h.has("adjacent:c0a0:Some(\"lm\")"));
        // loadGame неуспешен -> спавн
        h.events.clear();
        h.load_game_state_ok = false;
        s.sv_level_init(&mut h, "c1", None, None, true);
        assert!(h.has("spawn_entities:c1:"));
    }

    #[test]
    fn new_game_end_to_end_and_guards() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        s.svgame.has_instance = true;
        s.sv.state = SvState::Dead;
        assert!(s.sv_new_game(&mut h, "maps/c0a0.bsp", false));
        assert_eq!(s.sv.state, SvState::Active);
        assert!(h.has("load_world:maps/c0a0.bsp:false"));
        assert!(h.has("spawn_entities:maps/c0a0.bsp:"));

        // невалидная карта -> false до спавна
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        h.map_valid = false;
        assert!(!s.sv_new_game(&mut h, "nope", false));
        assert!(!h.has("load_world:"));

        // xashds_hacks -> команды в консоль, без спавна
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        h.set_cvar("xashds_hacks", 1.0);
        s.svgame.has_instance = true;
        assert!(s.sv_new_game(&mut h, "maps/c0a0.bsp", false));
        assert!(h.has("cbuf_insert:wait;rcon map maps/c0a0.bsp\n"));
        assert!(h.has("cbuf_add:wait;connect 127.0.0.1\n"));
        assert!(!h.has("load_world:"));
    }

    #[test]
    fn force_error_and_progs_guards() {
        let mut s = ServerInit::new();
        let mut h = Mock::new();
        h.set_cvar("sv_maxclients", 4.0);
        s.sv_force_error(&mut h);
        assert!(!s.sv.write_bad_message);
        h.set_cvar("sv_maxclients", 1.0);
        s.sv_force_error(&mut h);
        assert!(s.sv.write_bad_message);

        // InitGameProgs: уже загружено -> no-op; иначе грузит и сбрасывает ошибку
        let mut s = ServerInit::new();
        s.svgame.has_instance = true;
        let mut h = Mock::new();
        s.sv_init_game_progs(&mut h);
        assert!(h.events.is_empty());
        let mut s = ServerInit::new();
        s.sv_init_game_progs(&mut h);
        assert!(s.svgame.has_instance);
        assert!(h.has("load_progs:dlls/hl.dll") && h.has("reset_lib_err"));
        // FreeGameProgs при активном сервере — no-op
        s.svs.initialized = true;
        let n = h.events.len();
        s.sv_free_game_progs(&mut h);
        assert_eq!(h.events.len(), n);
        s.svs.initialized = false;
        s.sv_free_game_progs(&mut h);
        assert!(!s.svgame.has_instance);
    }

    #[test]
    fn fs_helpers_mapfilebase_and_extensions() {
        assert_eq!(fs_map_file_base("maps/c0a0.bsp"), "c0a0");
        assert_eq!(fs_map_file_base("valve/maps/c1a1.bsp"), "c1a1");
        // квирк C: без "maps/" директории не режутся
        assert_eq!(fs_map_file_base("foo/c0a0.bsp"), "foo/c0a0");
        assert_eq!(fs_map_file_base("c2a5"), "c2a5");
        assert_eq!(fs_map_file_base(""), "");
        assert_eq!(fs_strip_extension("maps/c0a0.bsp"), "maps/c0a0");
        assert_eq!(fs_strip_extension("maps/noext"), "maps/noext");
        assert_eq!(fs_strip_extension(".bsp"), ".bsp"); // точка в [0] не режется
        assert_eq!(fs_default_extension("maps/c0a0", ".ent"), "maps/c0a0.ent");
        assert_eq!(fs_default_extension("maps/c0a0.bsp", ".ent"), "maps/c0a0.bsp");
        assert_eq!(bound_i32(0, 4, 3), 3);
        assert_eq!(bound_i32(0, -2, 3), 0);
        assert_eq!(bound_i32(0, 2, 3), 2);
        // дискриминанты enum 1-в-1
        assert_eq!(SvState::Loading.as_c_int(), 1);
        assert_eq!(ClientState::from_c_int(3), Some(ClientState::Spawned));
        assert_eq!(ClientState::from_c_int(9), None);
        // дефолтный SV_UPDATE_BACKUP = SINGLEPLAYER_BACKUP
        assert_eq!(ServerInit::new().sv_update_backup, SINGLEPLAYER_BACKUP);
        assert_eq!(MAX_MODELS, 2048);
        assert_eq!(MAX_EVENTS, 1024);
    }

    // ================= REALIZATION: нейтральные дефолты SvInitHost =================

    #[test]
    fn neutral_host_defaults_are_empty_noop_and_success_paths() {
        let mut h: NeutralSvInitHost = TodoSvInitHost;
        // cvar-пустота: отсутствующий cvar в C читается как 0/"".
        assert_eq!(h.cvar_int("sv_maxclients"), 0);
        assert_eq!(h.cvar_float("skill"), 0.0);
        assert_eq!(h.cvar_string("lservercfgfile"), "");
        assert!(!h.cvar_modified("sv_maxclients"));
        h.cvar_set_float("skill", 3.0);
        h.cvar_full_set("maxplayers", "8", CVAR_LATCH);
        h.cvar_reset("clockwindow");
        h.cvar_clear_modified("sv_maxclients");
        // хост/консоль/лог/сеть: no-op, без паник.
        assert!(!h.is_dedicated());
        assert!(!h.is_in_menu());
        assert_eq!(h.double_time(), 0.0);
        assert_eq!(h.get_string(7), "");
        h.msg_dev("x");
        h.msg("x");
        h.sys_warn("x");
        h.log_printf("x");
        h.log_open();
        h.log_print_server_vars();
        h.host_set_server_state(SvState::Loading);
        h.execute_string("latch\n");
        h.cbuf_add_text("exec x\n");
        h.cbuf_insert_text("wait\n");
        h.physinfo_set_modified(true);
        h.netchan_clear(0);
        h.master_add();
        // FS/world пусты: файла нет, мир — дефолтный пустой.
        assert_eq!(h.fs_file_time("maps/c0a0.bsp", false), None);
        assert_eq!(h.fs_load_file("maps/c0a0.ent"), None);
        assert_eq!(h.load_world("maps/c0a0.bsp", false), LoadedWorld::default());
        h.register_model("*1", 2);
        h.sequence_on_level_load("c0a0");
        h.clear_world();
        h.bf_init("Datagram");
        h.write_modelindex(1, "models/x.mdl");
        h.write_soundindex(1, "amb/x.wav");
        h.write_eventindex(1, "events/x");
        // game DLL: success-путь вызывающих (иначе InitGame/NewGame встанут).
        assert_eq!(h.pfn_precache_model("sprites/muzzleflash.spr"), 0);
        h.server_activate(1, 0);
        h.server_deactivate();
        h.reset_global_state();
        h.register_encoders();
        h.create_instanced_baselines();
        h.baseline_for_entity(0);
        h.free_edict(0);
        h.spawn_entities("c0a0", Some(""));
        assert!(!h.load_game_state("c0a0", true)); // сейва нет -> спавн
        h.load_adjacent_ents("c0a0", None);
        h.clear_save_dir();
        h.set_string_array_mode(true);
        h.empty_string_pool();
        h.clear_phys_ents();
        h.free_edicts();
        assert_eq!(h.transfer_consistency_info(), 0);
        h.physics();
        h.update_movevars(true);
        h.init_edict(1);
        h.net_config(false, true);
        assert!(h.load_progs(""));
        h.unload_progs();
        h.reset_library_error();
        assert_eq!(h.library_error(), "");
        assert_eq!(h.game_dll(), "");
        assert_eq!(h.gameinfo_max_edicts(), 0);
        assert_eq!(h.gameinfo_sp_entity(), "");
        assert!(h.map_is_valid("maps/c0a0.bsp", "", None));
        h.delta_init();
        h.cl_drop();
        h.sv_shutdown(true);
        h.stop_all_sounds();
        h.mod_free_unused();
        // алиас и старое имя — один тип.
        let _old_name_host: TodoSvInitHost = h;
    }

    #[test]
    #[should_panic(expected = "boom-neutral")]
    fn neutral_host_error_panics_like_c_host_error() {
        // Host_Error в C не возвращается: panic! — семантика, не заглушка.
        let mut h: NeutralSvInitHost = TodoSvInitHost;
        h.host_error("boom-neutral");
    }

    // ================= RUNTIME: RealSvInitHost =================

    /// Минимальный валидный HL-BSP (version 30, 2 сабмодели) для w2_b054:
    /// пустые лампы допустимы, нужны plane/node/leaf0-solid/model.
    fn minimal_bsp() -> Vec<u8> {
        let mut entities =
            b"{ \"classname\" \"worldspawn\" \"mapversion\" \"220\" }\n{ \"classname\" \"info_player_start\" \"origin\" \"0 0 0\" }"
                .to_vec();
        while entities.len() % w2_b054::DPLANE_SIZE != 0 {
            entities.push(b' ');
        } // не BlueShift-условие (filelen % sizeof(dplane) != 0)
        entities.push(0);
        let mut planes = Vec::new();
        for v in [1.0f32, 0.0, 0.0, 0.0] {
            planes.extend_from_slice(&v.to_le_bytes());
        }
        planes.extend_from_slice(&0i32.to_le_bytes());
        let mut nodes = Vec::new();
        nodes.extend_from_slice(&0i32.to_le_bytes());
        nodes.extend_from_slice(&(-1i16).to_le_bytes());
        nodes.extend_from_slice(&(-1i16).to_le_bytes());
        for x in [-16i16, -16, 0] {
            nodes.extend_from_slice(&x.to_le_bytes());
        }
        for x in [16i16, 16, 16] {
            nodes.extend_from_slice(&x.to_le_bytes());
        }
        nodes.extend_from_slice(&0u16.to_le_bytes());
        nodes.extend_from_slice(&0u16.to_le_bytes());
        assert_eq!(nodes.len(), w2_b054::DNODE_SIZE);
        let mut leafs = Vec::new();
        leafs.extend_from_slice(&w2_b054::CONTENTS_SOLID.to_le_bytes());
        leafs.extend_from_slice(&(-1i32).to_le_bytes());
        for x in [-16i16, -16, 0] {
            leafs.extend_from_slice(&x.to_le_bytes());
        }
        for x in [16i16, 16, 16] {
            leafs.extend_from_slice(&x.to_le_bytes());
        }
        leafs.extend_from_slice(&0u16.to_le_bytes());
        leafs.extend_from_slice(&0u16.to_le_bytes());
        leafs.extend_from_slice(&[0u8; 4]);
        assert_eq!(leafs.len(), w2_b054::DLEAF_SIZE);
        let mut models = Vec::new();
        for _ in 0..2 {
            for v in [[-16.0f32, -16.0, 0.0], [16.0, 16.0, 0.0], [0.0, 0.0, 0.0]] {
                for x in v {
                    models.extend_from_slice(&x.to_le_bytes());
                }
            }
            for _ in 0..4 {
                models.extend_from_slice(&0i32.to_le_bytes());
            }
            models.extend_from_slice(&1i32.to_le_bytes()); // visleafs
            models.extend_from_slice(&0i32.to_le_bytes()); // firstface
            models.extend_from_slice(&0i32.to_le_bytes()); // numfaces
        }
        assert_eq!(models.len(), 2 * w2_b054::DMODEL_SIZE);
        let empty: Vec<u8> = Vec::new();
        let payloads: Vec<&[u8]> = vec![
            &entities,
            &planes,
            &empty,
            &empty,
            &empty,
            &nodes,
            &empty,
            &empty,
            &empty,
            &empty,
            &leafs,
            &empty,
            &empty,
            &empty,
            &models,
        ];
        let hdr_size = 4 + 15 * 8;
        let mut out = vec![0u8; hdr_size];
        out[0..4].copy_from_slice(&w2_b054::HLBSP_VERSION.to_le_bytes());
        let mut ofs = hdr_size as i32;
        for (i, p) in payloads.iter().enumerate() {
            out[4 + i * 8..4 + i * 8 + 4].copy_from_slice(&ofs.to_le_bytes());
            out[8 + i * 8..8 + i * 8 + 4].copy_from_slice(&(p.len() as i32).to_le_bytes());
            ofs += p.len() as i32;
        }
        for p in &payloads {
            out.extend_from_slice(p);
        }
        out
    }

    fn temp_gamedir(tag: &str) -> (std::path::PathBuf, String) {
        let base = std::env::temp_dir().join(format!(
            "w2b070-real-{}-{}",
            tag,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let game = base.join("valve");
        std::fs::create_dir_all(game.join("maps")).unwrap();
        let game_s = format!("{}/", game.display());
        (base, game_s)
    }

    fn real_host_on(game_s: &str) -> RealSvInitHost {
        let mut fs = w2_b045::Filesystem::with_basedir("");
        fs.add_game_directory(game_s, w2_b045::FS_GAMEDIR_PATH);
        RealSvInitHost::new(fs)
    }

    /// DELTA.LST LIVE: после `delta_init` (CS16_DIR, иначе
    /// /home/heratxd/Games/cs16) живой `EngineHooks::delta_fields` хоста
    /// отдаёт поля из `cstrike/delta.lst`, не builtin; отсутствующая в
    /// файле таблица (`movevars_t`) — builtin-фолбэк, как C `Delta_Init`.
    /// Тела pfnDelta* поверх C-массива находят/активируют поля по имени.
    #[test]
    fn delta_lst_live_enginehooks_fields_for() {
        let root = std::env::var("CS16_DIR")
            .ok()
            .filter(|s| !s.is_empty())
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("/home/heratxd/Games/cs16"));
        if !root.join("cstrike/delta.lst").is_file() {
            eprintln!("SKIP: delta.lst not found under {root:?} (set CS16_DIR)");
            return;
        }
        // FS как sibling_fs БЕЗ gamedir (basedir=root): delta_init обязан
        // найти файл прямым fallback-чтением по кандидатам с liblist.gam.
        let root_s = root.to_string_lossy().into_owned();
        let mut fs = w2_b045::Filesystem::with_basedir(&root_s);
        fs.add_plain_path(&format!("{root_s}/"), 0);
        let mut host = RealSvInitHost::new(fs);
        host.delta_init();
        assert!(host.delta_lst_error.is_empty(), "{}", host.delta_lst_error);
        assert!(!host.delta_tables.tables.is_empty(), "delta.lst не загрузился: {:?}", host.events);
        assert!(host.has_event("delta_lst:tables="), "{:?}", host.events);
        assert!(host.delta_tables.get("movevars_t").is_none(), "в CS delta.lst нет movevars_t");
        // inherent-сокращение до trait-займа: те же поля из файла.
        assert_eq!(host.delta_fields_for("usercmd_t")[0].bits, 9);

        {
            // Трейт-путь живого кодека W2-B064.
            let hooks: &mut dyn w2_b064::EngineHooks = &mut host;
            let uc = hooks.delta_fields("usercmd_t");
            let uc_builtin = w2_b064::builtin_delta_fields("usercmd_t", false);
            assert_eq!(uc.len(), 15, "CS delta.lst usercmd_t: 15 полей, builtin 16");
            assert_eq!(uc.len(), uc_builtin.len() - 1);
            assert_eq!(uc[0].name, "lerp_msec");
            assert_eq!(uc[0].bits, 9);
            assert_eq!(uc[0].flags, w2_b064::DT_SHORT);
            assert_ne!(uc[0].bits, uc_builtin[0].bits);

            let ent = hooks.delta_fields("entity_state_t");
            assert_eq!(ent[0].name, "animtime", "первое поле CS-файла, builtin[0]=entityType");
            assert_ne!(ent[0].name, w2_b064::builtin_delta_fields("entity_state_t", false)[0].name);
            let origin0 = ent.iter().find(|f| f.name == "origin[0]").expect("origin[0]");
            assert_eq!(origin0.flags, w2_b064::DT_FLOAT | w2_b064::DT_SIGNED);
            assert_eq!(origin0.bits, 16);
            assert_eq!(origin0.multiplier, 8.0);

            // Нет таблицы в файле -> builtin (C: movevars только hard-coded).
            let mv = hooks.delta_fields("movevars_t");
            assert_eq!(mv.len(), w2_b064::builtin_delta_fields("movevars_t", false).len());
            assert!(!mv.is_empty());

            // Roundtrip через дефолты трейта = кодек реально на lst-полях.
            let from = w2_b064::UserCmd::default();
            let mut to = w2_b064::UserCmd::default();
            to.lerp_msec = 42;
            to.msec = 20;
            to.buttons = 513;
            to.forwardmove = 100.0;
            let mut buf = w2_b064::BitBuf::new();
            hooks.write_delta_usercmd(&mut buf, &from, &to);
            let mut r = w2_b064::BitReader::new(buf.data.clone());
            let mut out = w2_b064::UserCmd::default();
            hooks.read_delta_usercmd(&mut r, &from, &mut out);
            assert_eq!(out.lerp_msec, 42);
            assert_eq!(out.msec, 20);
            assert_eq!(out.buttons, 513);
            assert_eq!(out.forwardmove, 100.0);
        }

        // pfnDelta*-тела поверх реестра (патч слотов spawn-install):
        // find по имени = индекс в CS-таблице entity_state_t.
        let mut table = w2_b069::EngineFuncs::ZEROED;
        patch_delta_enginefuncs(&mut table);
        for n in [
            "pfnDeltaSetField",
            "pfnDeltaUnsetField",
            "pfnDeltaFindField",
            "pfnDeltaSetFieldByIndex",
            "pfnDeltaUnsetFieldByIndex",
        ] {
            assert_ne!(table.slot_by_name(n), Some(0), "слот {n} не пропатчен");
            assert_ne!(table.slot_by_name(n), None, "слот {n} отсутствует");
        }
        let base = delta_t_base_for("entity_state_t").expect("реестр entity_state_t");
        let find_addr = table.slot_by_name("pfnDeltaFindField").unwrap();
        let find_fn: extern "C" fn(*mut CDeltaT, *const u8) -> std::os::raw::c_int =
            unsafe { std::mem::transmute(find_addr) };
        assert_eq!(find_fn(base, b"animtime\0".as_ptr()), 0);
        assert_eq!(find_fn(base, b"origin[0]\0".as_ptr()), 2);
        assert_eq!(find_fn(base, b"no_such_field\0".as_ptr()), -1);
        assert_eq!(find_fn(std::ptr::null_mut(), b"animtime\0".as_ptr()), -1);
        // set/unset по имени и индексу крутят bInactive в C-массиве.
        delta_unset_field_c(base, b"origin[0]\0".as_ptr());
        assert_eq!(unsafe { (*base.add(2)).b_inactive }, 1);
        delta_set_field_c(base, b"origin[0]\0".as_ptr());
        assert_eq!(unsafe { (*base.add(2)).b_inactive }, 0);
        delta_unset_field_by_index_c(base, 0);
        assert_eq!(unsafe { (*base).b_inactive }, 1);
        delta_set_field_by_index_c(base, 0);
        assert_eq!(unsafe { (*base).b_inactive }, 0);
        delta_unset_field_by_index_c(base, 9999); // вне границ — молча, без паники
    }

    #[test]
    fn real_host_e2e_new_game_on_temp_gamedir() {
        let (base, game_s) = temp_gamedir("e2e");
        let bsp = minimal_bsp();
        std::fs::write(format!("{}maps/test.bsp", game_s), &bsp).unwrap();
        std::fs::write(format!("{}maps/test.ent", game_s), "ent-patch-entities").unwrap();
        std::fs::write(format!("{}test.cfg", game_s), "skill 3\n").unwrap();

        let mut host = real_host_on(&game_s);
        host.max_edicts = 64;
        host.sp_entity = "info_player_start".to_string();
        host.game_dll_name = "dlls/hl.dll".to_string();
        // dlls/hl.dll на диске нет: e2e идёт явным stub-success путём.
        // Без этого флага load_progs честно упадёт на dlopen (SERVER SPAWN).
        host.allow_stub_progs = true;
        host.cvar_set_float("sv_maxclients", 2.0);
        host.cvar_set_float("deathmatch", 1.0);
        host.cvar_full_set("mapchangecfgfile", "test.cfg", 0);

        // fs-делегирование (w2_b045): чтение, время файла, валидность карты.
        assert_eq!(host.fs_load_file("maps/test.ent").as_deref(), Some("ent-patch-entities"));
        assert!(host.fs_file_time("maps/test.bsp", false).is_some());
        assert_eq!(host.fs_file_time("maps/nope.bsp", false), None);
        assert!(host.map_is_valid("test", "info_player_start", None));
        assert!(!host.map_is_valid("test", "info_nonexistent", None));
        assert!(!host.map_is_valid("nope", "info_player_start", None));

        let mut s = ServerInit::new();
        assert!(s.sv_new_game(&mut host, "test", false));
        assert_eq!(s.sv.state, SvState::Active);
        assert!(s.svs.initialized && s.svgame.has_instance);
        assert_eq!(s.svgame.globals.max_clients, 2);
        assert_eq!(s.svs.clients.len(), 2);
        assert_eq!(s.svs.baselines_len, 64);
        assert_eq!(s.svs.packet_entities_len, 2 * MULTIPLAYER_BACKUP * 64);
        assert_eq!(s.sv.model_precache[1], "maps/test.bsp");
        assert_eq!(s.sv.model_precache[2], "*1");
        // Чексумма мультиплеера — CRC по лампам; сингл — константа HSAX.
        assert_eq!(s.sv.checksum, map_file_checksum(&bsp, true));
        assert_eq!(map_file_checksum(&bsp, false), 0x4853_4158);
        assert_eq!(s.sv.worldmodel.as_ref().unwrap().name, "maps/test.bsp");
        assert_eq!(s.sv.worldmodel.as_ref().unwrap().numsubmodels, 2);
        // .ent-патч новее/не старше BSP -> spawn получил ent-текст.
        assert_eq!(
            host.spawned_entities,
            vec![("test".to_string(), Some("ent-patch-entities".to_string()))]
        );
        // w2_b054: мир зарегистрирован под handle 1, сабмодель *1 — handle 2.
        let world_slot = host.models.handles[1].expect("world handle 1");
        match &host.models.slots[world_slot].loaded {
            Some(w2_b054::LoadedModel::Brush(m)) => {
                assert!(String::from_utf8_lossy(&m.entities).contains("info_player_start"));
                assert_eq!(m.submodels.len(), 2);
            }
            _ => panic!("world slot must hold a brush model"),
        }
        assert!(host.registered_models.contains(&("*1".to_string(), 2, true)));
        // Activate: settle-кадры 2 (не loadgame) * sv_maxclients(2) = 4.
        assert_eq!(host.physics_count, 4);
        assert_eq!(host.last_server_activate, Some((3, 2)));
        assert_eq!(host.precache_model_requests.len(), 6);
        assert!(host.has_event("sequence:test"));
        assert_eq!(host.clear_world_count, 1);
        assert_eq!(host.net_config_value, Some((true, true)));
        // mapchangecfgfile из Activate попал в консольный буфер w2_b039.
        assert!(host.cmd.buffer_text().contains("exec test.cfg"));
        host.execute_string("exec test.cfg");
        assert_eq!(host.cvar_float("skill"), 3.0);
        // cvar roundtrip после потока.
        host.cvar_set_float("skill", 1.5);
        assert_eq!(host.cvar_float("skill"), 1.5);
        assert_eq!(host.cvar_int("skill"), 1);
        assert_eq!(host.cvar_int("sv_maxclients"), 2);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn real_host_cvar_roundtrip_and_latch() {
        let (base, game_s) = temp_gamedir("cvar");
        let mut host = real_host_on(&game_s);
        assert_eq!(host.cvar_int("sv_maxclients"), 1); // дефолт sv_main.c
        host.cvar_set_float("skill", 2.5);
        assert_eq!(host.cvar_float("skill"), 2.5);
        assert_eq!(host.cvar_int("skill"), 2);
        // Алиас maxplayers <-> sv_maxclients (один convar в C).
        host.cvar_full_set("maxplayers", "8", w2_b043::CVAR_LATCH);
        assert_eq!(host.cvar_int("sv_maxclients"), 8);
        assert_eq!(host.cvar_int("maxplayers"), 8);
        assert!(host.cvar_modified("sv_maxclients"));
        host.cvar_clear_modified("sv_maxclients");
        assert!(!host.cvar_modified("sv_maxclients"));
        host.cvar_set_float("maxplayers", 4.0);
        assert_eq!(host.cvar_int("sv_maxclients"), 4);
        assert!(host.cvar_modified("sv_maxclients"));
        // Latch: отложенное значение применяется только через `latch`.
        host.register_cvar("deathmatch", "0", w2_b043::CVAR_LATCH);
        host.cvar_set_float("deathmatch", 0.0);
        host.host_set_server_state(SvState::Active); // host_serverstate=2 в реестре
        assert_eq!(host.cvar_int("host_serverstate"), 2);
        host.cvars
            .set_latched(&mut host.console, "deathmatch", "1");
        assert_eq!(host.cvar_int("deathmatch"), 0); // ещё не применено
        host.execute_string("latch\n");
        assert_eq!(host.cvar_int("deathmatch"), 1);
        assert!(host.double_time() > 0.0);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn real_host_load_world_errors_are_recorded_not_panicked() {
        let (base, game_s) = temp_gamedir("err");
        std::fs::write(format!("{}maps/bad.bsp", game_s), b"not a bsp at all").unwrap();
        let mut host = real_host_on(&game_s);
        // Мусорный BSP: B054 отклоняет, хост фиксирует ошибку и пустой мир.
        let w = SvInitHost::load_world(&mut host, "maps/bad.bsp", true);
        assert_eq!(w.model.name, "maps/bad.bsp");
        assert_eq!(w.model.numsubmodels, 0);
        assert!(!host.errors.is_empty());
        // Отсутствующий файл: ошибка открытия, нейтральный мир трейта.
        let w2 = SvInitHost::load_world(&mut host, "maps/missing.bsp", false);
        assert_eq!(w2, LoadedWorld::default());
        // host_error не паникует (возврат вызывающим в 0 по контракту трейта).
        host.host_error("boom-real");
        assert!(host.errors.iter().any(|e| e.contains("boom-real")));
        assert!(!host.map_is_valid("bad", "info_player_start", None));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn neutral_host_drives_owned_init_spawn_activate_flow() {
        // Owned-логика настоящая: даже с нейтральным хостом полный путь
        // NewGame (init -> spawn -> level init -> activate) доходит до Active.
        let mut s = ServerInit::new();
        let mut h: NeutralSvInitHost = TodoSvInitHost;
        assert_eq!(s.sv_model_index(&mut h, Some("models/x.mdl")), 1);
        assert!(s.sv_new_game(&mut h, "maps/c0a0.bsp", false));
        assert_eq!(s.sv.state, SvState::Active);
        assert!(s.sv_active() && s.svs.initialized);
        assert!(s.svgame.has_instance); // load_progs=true по нейтральному шву
        assert_eq!(s.svs.spawncount, 1);
        assert_eq!(s.sv.name, "c0a0");
        assert_eq!(s.sv.model_precache[1], "maps/c0a0.bsp");
        assert_eq!(s.sv.num_consistency_resources, 0);
        assert_eq!(s.svs.timestart, 0.0);
        assert_eq!(s.sv.time, 1.0);
    }

    #[test]
    #[cfg(target_arch = "x86_64")]
    fn server_execute_drains_queue_through_cmd_system() {
        // VARIADIC+EXECUTE (сторона B070): очередь DLL (pfnServerCommand/
        // pfnAddServerCommand/pfnServerExecute в SpawnState W2-B069)
        // исполняется консолью хоста через execute_string (CmdSystem
        // w2_b039): cvar-команды реально применяются, списки пустеют.
        let (base, game_s) = temp_gamedir("svx");
        let mut host = real_host_on(&game_s);
        // Без spawn_state — честный ноль (нечего дренировать).
        assert_eq!(host.execute_server_commands(), 0);

        let mut st = w2_b069::SpawnState::new(64, 4);
        st.server_commands.push("skill 3\n".to_string());
        st.server_commands.push("deathmatch 1\n".to_string());
        st.server_executed_commands.push("sv_cheats 1\n".to_string());
        host.spawn_state = Some(st);
        let st_ptr = host.spawn_state.as_mut().unwrap() as *mut w2_b069::SpawnState;

        // Живые тела слотов поверх этого же SpawnState (install ставит
        // thread-local указатель именно на него).
        let mut table = w2_b069::stub_enginefuncs_table();
        w2_b069::install_spawn_enginefuncs(&mut table, st_ptr);
        type ScFn = unsafe extern "C" fn(*const u8);
        let sc: ScFn = unsafe { std::mem::transmute(table.words[39]) };
        let exec: unsafe extern "C" fn() = unsafe { std::mem::transmute(table.words[40]) };
        unsafe { sc(b"coop 1\n\0".as_ptr()) };
        unsafe { exec() }; // дренирует очередь в pending (W2-B069)

        let n = host.execute_server_commands();
        assert_eq!(n, 4, "3 queued + 1 via pfnServerExecute");
        assert_eq!(host.cvar_int("skill"), 3);
        assert_eq!(host.cvar_int("deathmatch"), 1);
        assert_eq!(host.cvar_int("coop"), 1);
        assert_eq!(host.cvar_int("sv_cheats"), 1);
        let st = host.spawn_state.as_ref().unwrap();
        assert!(st.server_commands.is_empty() && st.server_executed_commands.is_empty());
        assert_eq!(st.server_executed_count, 3, "pfnServerExecute дренировал очередь (skill/deathmatch/coop); sv_cheats уже лежал в pending");
        assert_eq!(host.execute_server_commands(), 0, "повторный drain — пусто");
        let _ = std::fs::remove_dir_all(&base);
    }
}
