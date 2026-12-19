//! Порт `xash3d/engine/server/sv_main.c` (1128 строк) — server main loop.
//!
//! Реальная (чистая) логика: SV_Init (таблица cvar), SV_CalcPings/PacketLoss,
//! SV_HasActivePlayers, SV_UpdateMovevars/ServerInfo, SV_CheckCmdTimes,
//! SV_CheckTimeouts, классификация пакетов (connectionless/netsplit/qport),
//! Master_Heartbeat/Add/Shutdown, SV_AddToMaster (info-строка),
//! SV_ProcessUserAgent, SV_IsSimulating/RunGameFrame, Host_ServerFrame
//! (порядок вызовов), SV_FinalMessage (байты), SV_Shutdown.
//!
//! Движковые зависимости — локальный трейт [`SvHost`] (все методы с
//! безопасными дефолтами-заглушками) + минимальные типы, помеченные
//! `integrator: dedup`. См. SUMMARY.md (NEEDS).

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::fmt;

// ===================== dedup consts (integrator: dedup) =====================

/// C: `typedef unsigned char byte;`
pub type byte = u8;
/// C: `qboolean` (int 0/1).
pub type qboolean = bool;

pub const MAX_LOCALINFO: usize = 4096;
/// C: `-99999` (common.h) — sentinel last_heartbeat при повторной попытке.
pub const MAX_HEARTBEAT: i32 = -99999;
/// C: `60.0f` при sv_nat != 0.
pub const HEARTBEAT_SECONDS_NAT: f32 = 60.0;
/// C: `300.0f` иначе.
pub const HEARTBEAT_SECONDS: f32 = 300.0;
/// C: `#define HEARTBEAT_SECONDS (sv_nat->integer?60.0f:300.0f)`
pub fn heartbeat_seconds(sv_nat_integer: i32) -> f32 {
    if sv_nat_integer != 0 { HEARTBEAT_SECONDS_NAT } else { HEARTBEAT_SECONDS }
}

pub const PROTOCOL_VERSION: i32 = 48;
pub const PROTOCOL_VERSION_STR: &str = "48";
pub const PORT_SERVER: i32 = 27015;
pub const PORT_SERVER_STR: &str = "27015";
pub const PORT_MASTER: i32 = 27010;
pub const NETSPLIT_HEADER_SIZE: usize = 18;
pub const MULTIPLAYER_BACKUP: i32 = 128;
pub const SINGLEPLAYER_BACKUP: i32 = 16;
pub const MAX_MODELS: usize = 2048;
pub const MAX_SOUNDS: usize = 2048;
pub const MAX_EVENTS: usize = 1024;
pub const MAX_CUSTOM: usize = 1024;
pub const XASH_VERSION: &str = "0.19.3";
pub const DEFAULT_SV_FORCESIMULATING: &str = "0";
pub const DEFAULT_SV_FORCESIMULATING_DEDICATED: &str = "1";

pub const ENGINE_WRITE_LARGE_COORD: u32 = 1 << 0;
// hostflags (server.h)
pub const SVF_SKIPLOCALHOST: i32 = 1 << 0;
pub const SVF_PLAYERSONLY: i32 = 1 << 1;
pub const SVF_PORTALPASS: i32 = 1 << 2;
// print levels (common.h PRINT_LOW=0)
pub const PRINT_LOW: i32 = 0;
pub const PRINT_MEDIUM: i32 = 1;
pub const PRINT_HIGH: i32 = 2;
pub const PRINT_CHAT: i32 = 3;
// svc_ (protocol.h)
pub const svc_disconnect: u8 = 2;
pub const svc_changing: u8 = 3;
pub const svc_print: u8 = 8;
pub const svc_serverinfo: u8 = 33;
// input devices (common.h)
pub const INPUT_DEVICE_MOUSE: i32 = 1 << 0;
pub const INPUT_DEVICE_TOUCH: i32 = 1 << 1;
pub const INPUT_DEVICE_JOYSTICK: i32 = 1 << 2;
pub const INPUT_DEVICE_VR: i32 = 1 << 3;
// entity flags/effects (const.h) — dedup
pub const FL_FAKECLIENT: u32 = 1 << 13;
pub const FL_SPECTATOR: u32 = 1 << 26;
pub const EF_MUZZLEFLASH: u32 = 2;
pub const EF_NOINTERP: u32 = 32;
// cvar flags (crtlib.h)
pub const CVAR_ARCHIVE: i32 = 1 << 0;
pub const CVAR_USERINFO: i32 = 1 << 1;
pub const CVAR_SERVERNOTIFY: i32 = 1 << 2;
pub const CVAR_EXTDLL: i32 = 1 << 3;
pub const CVAR_CLIENTDLL: i32 = 1 << 4;
pub const CVAR_PROTECTED: i32 = 1 << 5;
pub const CVAR_SPONLY: i32 = 1 << 6;
pub const CVAR_PRINTABLEONLY: i32 = 1 << 7;
pub const CVAR_UNLOGGED: i32 = 1 << 8;
pub const CVAR_NOEXTRAWHITESPACE: i32 = 1 << 9;
pub const CVAR_SERVERINFO: i32 = 1 << 10;
pub const CVAR_PHYSICINFO: i32 = 1 << 11;
pub const CVAR_RENDERINFO: i32 = 1 << 12;
pub const CVAR_CHEAT: i32 = 1 << 13;
pub const CVAR_INIT: i32 = 1 << 14;
pub const CVAR_LATCH: i32 = 1 << 15;
pub const CVAR_READ_ONLY: i32 = 1 << 16;
pub const CVAR_LATCH_VIDEO: i32 = 1 << 17;

/// SV_UPDATE_MASK macro как функция (backup — переменная в C).
pub fn sv_update_mask(sv_update_backup: i32) -> i32 { sv_update_backup - 1 }

// ===================== minimal types (integrator: dedup) =====================

/// C: `cl_state_t` (server.h).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClientState {
    #[default]
    Free = 0,
    Zombie = 1,
    Connected = 2,
    Spawned = 3,
}
impl ClientState {
    pub fn as_i32(self) -> i32 { self as i32 }
    pub fn at_least_connected(self) -> bool { self.as_i32() >= ClientState::Connected.as_i32() }
}

/// C: `netadr_t` минимально (integrator: dedup с netadr).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetAdr { pub ip: [u8; 4], pub port: u16 }
impl NetAdr {
    pub fn new(ip: [u8; 4], port: u16) -> Self { Self { ip, port } }
}
impl fmt::Display for NetAdr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}.{}:{}", self.ip[0], self.ip[1], self.ip[2], self.ip[3], self.port)
    }
}
/// C: `NET_CompareBaseAdr` — адрес без порта.
pub fn compare_base_adr(a: &NetAdr, b: &NetAdr) -> bool { a.ip == b.ip }

/// C: `client_frame_t.latency` (float; -1 = потерян).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ClientFrame { pub latency: f32 }

/// C: `sv_client_t` — только поля, нужные sv_main.c (integrator: dedup).
#[derive(Debug, Clone, Default)]
pub struct SvClient {
    pub state: ClientState,
    pub name: String,
    pub fakeclient: bool,
    pub ping: i32,
    pub frames: Vec<ClientFrame>,
    pub incoming_acknowledged: i32,
    pub lastmessage: f64,
    pub last_cmdtime: f64,
    pub last_movetime: f64,
    pub next_movetime: f64,
    pub send_message: bool,
    pub remote_address: NetAdr,
    pub qport: i32,
    pub split: bool,
    pub has_edict: bool,
    pub edict_flags: u32,
    pub incoming_filename: String,
}

/// C: `edict_t` минимально для SV_PrepWorldFrame (integrator: dedup).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EdictStub { pub free: bool, pub effects: u32 }

/// C: `movevars_t` (pm_movevars.h); skyName[32].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MoveVars {
    pub gravity: f32, pub stopspeed: f32, pub maxspeed: f32, pub spectatormaxspeed: f32,
    pub accelerate: f32, pub airaccelerate: f32, pub wateraccelerate: f32,
    pub friction: f32, pub edgefriction: f32, pub waterfriction: f32,
    pub entgravity: f32, pub bounce: f32, pub stepsize: f32, pub maxvelocity: f32,
    pub zmax: f32, pub waveHeight: f32,
    pub footsteps: bool,
    pub skyName: [u8; 32],
    pub rollangle: f32, pub rollspeed: f32,
    pub skycolor_r: f32, pub skycolor_g: f32, pub skycolor_b: f32,
    pub skyvec_x: f32, pub skyvec_y: f32, pub skyvec_z: f32,
    pub features: i32, pub fog_settings: i32,
    pub wateralpha: f32,
    pub skydir_x: f32, pub skydir_y: f32, pub skydir_z: f32,
    pub skyangle: f32,
}
impl MoveVars {
    pub fn sky_name(&self) -> String {
        let end = self.skyName.iter().position(|&b| b == 0).unwrap_or(32);
        String::from_utf8_lossy(&self.skyName[..end]).into_owned()
    }
    pub fn set_sky_name(&mut self, s: &str) {
        self.skyName = [0; 32];
        let b = s.as_bytes(); let n = b.len().min(31);
        self.skyName[..n].copy_from_slice(&b[..n]);
    }
}

/// C: коновый atoi (ведущий знак+цифры, иначе 0).
pub fn c_atoi(s: &str) -> i32 {
    let t = s.trim_start();
    let mut end = 0usize; let b = t.as_bytes();
    if end < b.len() && (b[end] == b'+' || b[end] == b'-') { end += 1; }
    let start_digits = end;
    while end < b.len() && b[end].is_ascii_digit() { end += 1; }
    if end == start_digits { return 0; }
    t[..end].parse::<i32>().unwrap_or(0)
}
/// C: коновый atof (ведущий числовой префикс).
pub fn c_atof(s: &str) -> f32 {
    let t = s.trim_start(); let b = t.as_bytes();
    let mut end = 0usize;
    if end < b.len() && (b[end] == b'+' || b[end] == b'-') { end += 1; }
    let mut any = false;
    while end < b.len() && (b[end].is_ascii_digit() || b[end] == b'.') {
        if b[end].is_ascii_digit() { any = true; } end += 1;
    }
    if end < b.len() && (b[end] == b'e' || b[end] == b'E') {
        let mut e2 = end + 1;
        if e2 < b.len() && (b[e2] == b'+' || b[e2] == b'-') { e2 += 1; }
        let mut any_e = false;
        while e2 < b.len() && b[e2].is_ascii_digit() { any_e = true; e2 += 1; }
        if any_e { end = e2; }
    }
    if !any { return 0.0; }
    t[..end].parse::<f32>().unwrap_or(0.0)
}

/// C: `convar_t` минимально (integrator: dedup с cvar).
#[derive(Debug, Clone, PartialEq)]
pub struct Cvar {
    pub name: String, pub string: String, pub flags: i32,
    pub value: f32, pub integer: i32, pub modified: bool, pub description: String,
}
impl Cvar {
    pub fn new(name: &str, default: &str, flags: i32, description: &str) -> Self {
        Self { name: name.into(), string: default.into(), flags,
            value: c_atof(default), integer: c_atoi(default), modified: false, description: description.into() }
    }
    pub fn set_string(&mut self, s: &str) {
        self.string = s.into(); self.value = c_atof(s); self.integer = c_atoi(s); self.modified = true;
    }
    pub fn set_float(&mut self, v: f32) {
        let s = format!("{}", v); self.set_string(&s);
    }
}

/// C: одна строка `Cvar_Get(name, default, flags, desc)` из SV_Init.
#[derive(Debug, Clone, Copy)]
pub struct CvarSpec { pub name: &'static str, pub default: &'static str, pub flags: i32, pub description: &'static str }

// ===================== engine host trait =====================

/// Движковые зависимости sv_main.c. Дефолты — безопасные заглушки
/// (реальные тела в sv_client.c/sv_frame.c/net_chan.c/... , см. NEEDS).
pub trait SvHost {
    fn gamefolder(&self) -> &str { "" }
    fn is_dedicated(&self) -> bool { false }
    fn calc_ping(&mut self, _cl: &SvClient) -> i32 { 0 } // SV_CalcPing (sv_client.c)
    fn physics(&mut self) {} // SV_Physics
    fn send_client_messages(&mut self) {} // SV_SendClientMessages
    fn net_send_to_masters(&mut self, _data: &[u8]) -> bool { false } // NET_SendToMasters(NS_SERVER,...)
    fn net_config_allow_remote(&mut self, _allow: bool) {} // NET_Config(true,false) в Master_Shutdown
    fn send_packet(&mut self, _to: NetAdr, _data: &[u8]) {} // NET_SendPacket
    fn out_of_band_print(&mut self, _to: NetAdr, _text: &str) {} // Netchan_OutOfBandPrint
    fn broadcast_printf(&mut self, _level: i32, _msg: &str) {} // SV_BroadcastPrintf
    fn drop_client(&mut self, _idx: usize) {} // SV_DropClient
    fn toggle_pause(&mut self, _msg: &str) {} // SV_TogglePause (sv_client.c)
    fn write_delta_movevars(&mut self, _old: &MoveVars, _new: &MoveVars) -> bool { false } // MSG_WriteDeltaMovevars
    fn connectionless_packet(&mut self, _from: NetAdr, _packet: &[u8]) {} // SV_ConnectionlessPacket
    fn remote_command(&mut self, _from: NetAdr, _line: &str) {} // SV_RemoteCommand
    fn execute_client_message(&mut self, _idx: usize, _packet: &[u8]) {} // SV_ExecuteClientMessage
    fn netchan_process(&mut self, _idx: usize, _packet: &[u8]) -> bool { false } // Netchan_Process
    fn netchan_incoming_ready(&self, _idx: usize) -> bool { false }
    fn copy_normal_fragments(&self, _idx: usize) -> Option<Vec<u8>> { None }
    fn copy_file_fragments(&self, _idx: usize) -> Option<(String, Vec<u8>)> { None }
    fn netsplit_get_long(&mut self, _idx: usize, _from: NetAdr, _data: &[u8]) -> Option<Vec<u8>> { None }
    fn is_local_address(&self, _adr: NetAdr) -> bool { false } // NET_IsLocalAddress
    fn check_id(&self, _id: &str) -> bool { false } // SV_CheckID
    fn cl_active(&self) -> bool { false }
    fn cl_in_console(&self) -> bool { false }
    fn cl_in_game(&self) -> bool { false }
    fn fs_file_exists(&self, _path: &str) -> bool { false } // FS_FileExists
    fn http_add_download(&mut self, _path: &str) {} // HTTP_AddDownload(path,-1,false)
    fn end_redirect(&mut self) {} // SV_EndRedirect
    fn deactivate_server(&mut self) {} // SV_DeactivateServer
    fn sequence_purge(&mut self) {} // Sequence_PurgeEntries(true)
    fn set_server_state(&mut self, _state: i32) {} // Host_SetServerState
    fn transmit_final(&mut self, _idx: usize, _data: &[u8]) {} // Netchan_Transmit
    fn init_operator_commands(&mut self) {}
    fn log_init_cvars(&mut self) {}
    fn add_command(&mut self, _name: &str) {}
    fn init_filter(&mut self) {}
    fn clear_save_dir(&mut self) {}
    fn log_dev(&mut self, _msg: &str) {} // MsgDev(D_INFO,...)
}

// ===================== info-string helpers (infostring.c, dedup) =====================

fn info_pairs(s: &str) -> Vec<(String, String)> {
    let mut parts: Vec<&str> = s.split('\\').collect();
    // "\k\v" -> первый сегмент пуст; "0\n\k\v" (AddToMaster) -> заголовок.
    // Иначе (без ведущего '\') все сегменты — пары как в C.
    if s.starts_with('\\') || s.starts_with("0\n") {
        if !parts.is_empty() { parts.remove(0); }
    }
    let mut out = Vec::new(); let mut i = 0;
    while i + 1 < parts.len() { out.push((parts[i].to_string(), parts[i + 1].to_string())); i += 2; }
    // хвост без значения: C Info_ValueForKey вернёт "" — в пары не попадает
    out
}
/// C: `Info_ValueForKey` — отсутствует => "" (никогда не NULL!).
pub fn info_value_for_key(s: &str, key: &str) -> String {
    for (k, v) in info_pairs(s) { if k == key { return v; } }
    String::new()
}
pub fn info_remove_key(s: &mut String, key: &str) -> bool {
    let prefix_end = s.find('\\').unwrap_or(s.len());
    let had = info_pairs(s).iter().any(|(k, _)| k == key);
    if !had { return false; }
    let prefix = s[..prefix_end].to_string();
    let mut rebuilt = prefix;
    for (k, v) in info_pairs(s) { if k != key { rebuilt.push('\\'); rebuilt.push_str(&k); rebuilt.push('\\'); rebuilt.push_str(&v); } }
    *s = rebuilt; true
}
/// C: `Info_SetValueForKey`->StarKey (без force-add важных ключей: в этом
/// файле таких нет). На overflow C возвращает true, не сохранив значение.
pub fn info_set_value_for_key(s: &mut String, key: &str, value: &str, maxsize: usize) -> bool {
    if key.starts_with('*') { return false; }
    if key.contains('\\') || value.contains('\\') || key.contains(';')
        || key.contains('"') || value.contains('"') || key.len() > 63 || value.len() > 63 { return false; }
    info_remove_key(s, key);
    if value.is_empty() { return true; }
    let new = format!("\\{key}\\{value}");
    if new.len() + s.len() > maxsize { return true; } // C: превышение — не сохранено
    for ch in new.chars() { if (ch as u32) >= 32 { s.push(ch); } }
    true
}

// ===================== packet helpers (pure) =====================

pub fn little_u32(data: &[u8]) -> u32 {
    let mut b = [0u8; 4];
    let n = data.len().min(4); b[..n].copy_from_slice(&data[..n]);
    u32::from_le_bytes(b)
}
/// C: `BF_GetMaxBytes>=4 && *(int*)pData==-1` (native = LE на практике).
pub fn is_connectionless(data: &[u8]) -> bool { data.len() >= 4 && little_u32(data) == 0xFFFF_FFFF }
/// C: `LittleLong(...) == 0xFFFFFFFE`.
pub fn is_netsplit(data: &[u8]) -> bool { data.len() >= 4 && little_u32(data) == 0xFFFF_FFFE }
/// C: `BF_ReadStringLine` после курсора offset (до '\n'/'\0'), + новый курсор.
pub fn read_string_line(data: &[u8], offset: usize) -> (String, usize) {
    let mut end = offset.min(data.len());
    while end < data.len() && data[end] != b'\n' && data[end] != 0 { end += 1; }
    let s = String::from_utf8_lossy(&data[offset.min(data.len())..end]).into_owned();
    (s, if end < data.len() { end + 1 } else { end })
}
pub fn first_token(s: &str) -> &str { s.split_whitespace().next().unwrap_or("") }
/// C: seq1,seq2 (long), qport (short & 0xffff). None если <10 байт (в C
/// BF вернёт 0/мусор — расхождение помечено в NEEDS).
pub fn parse_client_header(data: &[u8]) -> Option<(i32, i32, i32)> {
    if data.len() < 10 { return None; }
    let seq1 = little_u32(&data[0..4]) as i32;
    let seq2 = little_u32(&data[4..8]) as i32;
    let qport = (u16::from_le_bytes([data[8], data[9]]) as i32) & 0xFFFF;
    Some((seq1, seq2, qport))
}
fn client_limit(maxclients: i32, len: usize) -> usize {
    if maxclients <= 0 { 0 } else { (maxclients as usize).min(len) }
}
/// Поиск клиента для netsplit: state!=free, не fake, base-adr, split включён.
/// NB: в C в цикле нет `break` (баг): после цикла i==max всегда →
/// netsplit-пакеты всегда дропаются как unknown. Порт делает intended break.
pub fn find_netsplit_client(clients: &[SvClient], from: &NetAdr, maxclients: i32) -> Option<usize> {
    for i in 0..client_limit(maxclients, clients.len()) {
        let cl = &clients[i];
        if cl.state == ClientState::Free || cl.fakeclient { continue; }
        if !compare_base_adr(from, &cl.remote_address) { continue; }
        if !cl.split { continue; }
        return Some(i);
    }
    None
}
/// Поиск клиента по base-adr + qport (исправление порта — вне).
pub fn find_client_by_qport(clients: &[SvClient], from: &NetAdr, qport: i32, maxclients: i32) -> Option<usize> {
    for i in 0..client_limit(maxclients, clients.len()) {
        let cl = &clients[i];
        if cl.state == ClientState::Free || cl.fakeclient { continue; }
        if !compare_base_adr(from, &cl.remote_address) { continue; }
        if cl.qport != qport { continue; }
        return Some(i);
    }
    None
}

#[derive(Debug, Clone, PartialEq)]
pub enum PacketDispatch {
    /// До инициализации, первая команда connectionless-пакета == "rcon".
    Rcon { line: String },
    /// До инициализации всё остальное игнорируется (allow rcon only).
    IgnoredUninitialized,
    Connectionless,
    NetsplitTooShort,
    Netsplit { client: Option<usize> },
    Client { client: Option<usize>, qport: i32, seq1: i32, seq2: i32 },
    TooShortClient,
}
/// Чистая классификация одного пакета по веткам SV_ReadPackets.
pub fn classify_packet(data: &[u8], clients: &[SvClient], maxclients: i32, from: &NetAdr, initialized: bool) -> PacketDispatch {
    if !initialized {
        if is_connectionless(data) {
            let (line, _) = read_string_line(data, 4);
            if first_token(&line) == "rcon" { return PacketDispatch::Rcon { line }; }
        }
        return PacketDispatch::IgnoredUninitialized;
    }
    if is_netsplit(data) {
        if data.len() <= NETSPLIT_HEADER_SIZE { return PacketDispatch::NetsplitTooShort; }
        return PacketDispatch::Netsplit { client: find_netsplit_client(clients, from, maxclients) };
    }
    if is_connectionless(data) { return PacketDispatch::Connectionless; }
    match parse_client_header(data) {
        Some((seq1, seq2, qport)) => PacketDispatch::Client {
            client: find_client_by_qport(clients, from, qport, maxclients), qport, seq1, seq2 },
        None => PacketDispatch::TooShortClient,
    }
}

/// C: SV_CalcPacketLoss. frames пустой -> 100 (в C разыменование alloc'а).
pub fn sv_calc_packet_loss(cl: &SvClient, sv_update_backup: i32) -> i32 {
    if cl.fakeclient { return 0; }
    let numsamples = sv_update_backup / 2;
    if numsamples <= 0 || cl.frames.is_empty() { return 100; }
    let mask = sv_update_mask(sv_update_backup);
    let (mut lost, mut count) = (0i32, 0i32);
    for i in 0..numsamples {
        let idx = ((cl.incoming_acknowledged - 1 - i) & mask) as usize;
        let f = &cl.frames[idx % cl.frames.len()];
        count += 1;
        if f.latency == -1.0 { lost += 1; }
    }
    if count == 0 { return 100; }
    (100.0f32 * lost as f32 / count as f32) as i32
}

// ===================== ServerMain =====================

/// Глобальное состояние sv_main.c (sv/svs подмножество + cvars).
#[derive(Debug, Clone)]
pub struct ServerMain {
    pub cvars: Vec<Cvar>,
    pub clients: Vec<SvClient>,
    pub has_clients: bool, // svs.clients != NULL
    pub initialized: bool, // svs.initialized
    pub last_heartbeat: f64,
    pub time: f64, // sv.time
    pub realtime: f64, // host.realtime (ставит вызывающий)
    pub frametime: f64,
    pub paused: bool, // sv.paused
    pub background: bool, // sv.background
    pub loadgame: bool, pub changelevel: bool,
    pub name: String, // sv.name (карта)
    pub hostflags: i32,
    pub features: u32, // host.features
    pub movevars: MoveVars, pub oldmovevars: MoveVars,
    pub reliable_datagram: Vec<u8>,
    pub edicts: Vec<EdictStub>,
    pub num_entities: usize,
    pub sv_update_backup: i32,
    pub localinfo: Vec<u8>,
    pub finalmsg: String, // host.finalmsg
    pub game_max_clients: i32, // svgame.globals->maxClients
    pub gamefolder: String,
    pub model_precache: Vec<String>, pub sound_precache: Vec<String>,
    pub event_precache: Vec<String>, pub files_precache: Vec<String>,
    cmd_lastreset: f64,
}
impl Default for ServerMain {
    fn default() -> Self {
        Self { cvars: Vec::new(), clients: Vec::new(), has_clients: false, initialized: false,
            last_heartbeat: 0.0, time: 0.0, realtime: 0.0, frametime: 0.0,
            paused: false, background: false, loadgame: false, changelevel: false,
            name: String::new(), hostflags: 0, features: 0,
            movevars: MoveVars::default(), oldmovevars: MoveVars::default(),
            reliable_datagram: Vec::new(), edicts: Vec::new(), num_entities: 0,
            sv_update_backup: SINGLEPLAYER_BACKUP, localinfo: vec![0; MAX_LOCALINFO],
            finalmsg: String::new(), game_max_clients: 1, gamefolder: String::new(),
            model_precache: Vec::new(), sound_precache: Vec::new(),
            event_precache: Vec::new(), files_precache: Vec::new(), cmd_lastreset: 0.0 }
    }
}
impl ServerMain {
    pub fn new() -> Self { Self::default() }
    pub fn localinfo_string(&self) -> String {
        let end = self.localinfo.iter().position(|&b| b == 0).unwrap_or(self.localinfo.len());
        String::from_utf8_lossy(&self.localinfo[..end]).into_owned()
    }
    // ---- cvar helpers ----
    pub fn cvar(&self, name: &str) -> Option<&Cvar> { self.cvars.iter().find(|c| c.name == name) }
    pub fn cvar_mut(&mut self, name: &str) -> Option<&mut Cvar> { self.cvars.iter_mut().find(|c| c.name == name) }
    pub fn cvar_value(&self, name: &str) -> f32 { self.cvar(name).map(|c| c.value).unwrap_or(0.0) }
    pub fn cvar_int(&self, name: &str) -> i32 { self.cvar(name).map(|c| c.integer).unwrap_or(0) }
    pub fn cvar_string(&self, name: &str) -> String { self.cvar(name).map(|c| c.string.clone()).unwrap_or_default() }
    pub fn set_cvar_string(&mut self, name: &str, s: &str) -> bool {
        match self.cvar_mut(name) { Some(c) => { c.set_string(s); true } None => false } }
    pub fn set_cvar_float(&mut self, name: &str, v: f32) -> bool {
        match self.cvar_mut(name) { Some(c) => { c.set_float(v); true } None => false } }
    pub fn maxclients(&self) -> i32 { self.cvar_int("maxplayers") }
    pub fn lim(&self) -> usize { client_limit(self.maxclients(), self.clients.len()) }
    fn special_modified(&self, name: &str) -> bool { self.cvar(name).map(|c| c.modified).unwrap_or(false) }
    fn set_special_modified(&mut self, name: &str, v: bool) { if let Some(c) = self.cvar_mut(name) { c.modified = v; } }

    /// C: SV_Active() == svs.initialized.
    pub fn sv_active(&self) -> bool { self.initialized }

    // ---- SV_Init ----
    /// C: SV_Init — только старт. Динамические дефолты: protocol/port —
    /// из netchan.h, gamedir из host, sv_forcesimulating от dedicated.
    pub fn sv_init(&mut self, host: &mut dyn SvHost) {
        host.init_operator_commands();
        host.log_init_cvars();
        self.gamefolder = host.gamefolder().to_string();
        for spec in SV_SPECS {
            if self.cvar(spec.name).is_some() { continue; } // Cvar_Get: существующая
            let def: String = match spec.name {
                "gamedir" => self.gamefolder.clone(),
                "sv_forcesimulating" => if host.is_dedicated() {
                    DEFAULT_SV_FORCESIMULATING_DEDICATED.into() } else { DEFAULT_SV_FORCESIMULATING.into() },
                _ => spec.default.to_string(),
            };
            self.cvars.push(Cvar::new(spec.name, &def, spec.flags, spec.description));
        }
        host.add_command("download_resources");
        host.add_command("logaddress");
        host.add_command("log");
        #[cfg(target_pointer_width = "64")]
        host.add_command("str64stats"); // #ifdef XASH_64BIT
        host.init_filter();
        host.clear_save_dir();
        // BF_Init(&net_message,...) — буфер пакета не моделируется.
    }

    // ---- SV_CalcPings ----
    pub fn sv_calc_pings(&mut self, host: &mut dyn SvHost) {
        for i in 0..self.lim() {
            if self.clients[i].state != ClientState::Spawned { continue; }
            let cl = self.clients[i].clone();
            let p = host.calc_ping(&cl);
            self.clients[i].ping = p;
        }
    }

    /// C: SV_HasActivePlayers.
    pub fn sv_has_active_players(&self) -> bool {
        if !self.has_clients { return false; }
        (0..self.lim()).any(|i| self.clients[i].state == ClientState::Spawned)
    }
    pub fn sv_calc_packet_loss(&self, idx: usize) -> i32 {
        match self.clients.get(idx) { Some(cl) => sv_calc_packet_loss(cl, self.sv_update_backup), None => 100 }
    }

    // ---- SV_UpdateMovevars ----
    /// Возвращает true если записан delta-update (не initialize).
    pub fn sv_update_movevars(&mut self, initialize: bool, host: &mut dyn SvHost) -> bool {
        if !initialize && !self.special_modified("@physinfo") { return false; }
        let large = self.features & ENGINE_WRITE_LARGE_COORD != 0;
        let zmax = self.cvar_value("sv_zmax");
        if zmax < 256.0 { self.set_cvar_float("sv_zmax", 256.0); }
        else if large && zmax > 131070.0 { self.set_cvar_float("sv_zmax", 131070.0); }
        else if !large && zmax > 32767.0 { self.set_cvar_float("sv_zmax", 32767.0); }
        let sky = self.cvar_string("sv_skyname");
        let (gravity, stopspeed, maxspeed, spectatormaxspeed, accelerate, airaccelerate,
             wateraccelerate, friction, edgefriction, waterfriction, bounce, stepsize,
             maxvelocity, zmax2, waveHeight, footsteps, rollangle, rollspeed,
             skycolor_r, skycolor_g, skycolor_b, skyvec_x, skyvec_y, skyvec_z,
             skydir_x, skydir_y, skydir_z, skyangle, wateralpha, features) = (
            self.cvar_value("sv_gravity"), self.cvar_value("sv_stopspeed"),
            self.cvar_value("sv_maxspeed"), self.cvar_value("sv_spectatormaxspeed"),
            self.cvar_value("sv_accelerate"), self.cvar_value("sv_airaccelerate"),
            self.cvar_value("sv_wateraccelerate"), self.cvar_value("sv_friction"),
            self.cvar_value("edgefriction"), self.cvar_value("sv_waterfriction"),
            self.cvar_value("sv_wallbounce"), self.cvar_value("sv_stepsize"),
            self.cvar_value("sv_maxvelocity"), self.cvar_value("sv_zmax"),
            self.cvar_value("sv_wateramp"), self.cvar_int("mp_footsteps") != 0,
            self.cvar_value("sv_rollangle"), self.cvar_value("sv_rollspeed"),
            self.cvar_value("sv_skycolor_r"), self.cvar_value("sv_skycolor_g"),
            self.cvar_value("sv_skycolor_b"), self.cvar_value("sv_skyvec_x"),
            self.cvar_value("sv_skyvec_y"), self.cvar_value("sv_skyvec_z"),
            self.cvar_value("sv_skydir_x"), self.cvar_value("sv_skydir_y"),
            self.cvar_value("sv_skydir_z"), self.cvar_value("sv_skyangle"),
            self.cvar_value("sv_wateralpha"), self.features as i32);
        let mv = &mut self.movevars;
        mv.gravity = gravity; mv.stopspeed = stopspeed; mv.maxspeed = maxspeed;
        mv.spectatormaxspeed = spectatormaxspeed; mv.accelerate = accelerate;
        mv.airaccelerate = airaccelerate; mv.wateraccelerate = wateraccelerate;
        mv.friction = friction; mv.edgefriction = edgefriction; mv.waterfriction = waterfriction;
        mv.bounce = bounce; mv.stepsize = stepsize; mv.maxvelocity = maxvelocity;
        mv.zmax = zmax2; mv.waveHeight = waveHeight;
        mv.set_sky_name(&sky);
        mv.footsteps = footsteps;
        mv.rollangle = rollangle; mv.rollspeed = rollspeed;
        mv.skycolor_r = skycolor_r; mv.skycolor_g = skycolor_g; mv.skycolor_b = skycolor_b;
        mv.skyvec_x = skyvec_x; mv.skyvec_y = skyvec_y; mv.skyvec_z = skyvec_z;
        mv.skydir_x = skydir_x; mv.skydir_y = skydir_y; mv.skydir_z = skydir_z;
        mv.skyangle = skyangle; mv.wateralpha = wateralpha; mv.features = features;
        if initialize { return false; }
        let written = host.write_delta_movevars(&self.oldmovevars.clone(), &self.movevars.clone());
        if written { self.oldmovevars = self.movevars.clone(); }
        self.set_special_modified("@physinfo", false);
        written
    }

    // ---- SV_UpdateServerInfo ----
    /// C: pfnUpdateServerInfo — пишет svc_serverinfo только для modified.
    pub fn pfn_update_server_info(&mut self, key: &str, value: &str) -> bool {
        let changed = match self.cvar(key) { Some(c) => c.modified, None => return false };
        if !changed { return false; }
        self.reliable_datagram.push(svc_serverinfo);
        self.reliable_datagram.extend_from_slice(key.as_bytes()); self.reliable_datagram.push(0);
        self.reliable_datagram.extend_from_slice(value.as_bytes()); self.reliable_datagram.push(0);
        if let Some(c) = self.cvar_mut(key) { c.modified = false; }
        true
    }
    pub fn sv_update_server_info(&mut self) -> bool {
        if !self.special_modified("@serverinfo") { return false; }
        let pairs: Vec<(String, String)> = self.cvars.iter()
            .filter(|c| c.flags & CVAR_SERVERINFO != 0).map(|c| (c.name.clone(), c.string.clone())).collect();
        for (k, v) in pairs { self.pfn_update_server_info(&k, &v); }
        self.set_special_modified("@serverinfo", false);
        true
    }

    // ---- SV_CheckCmdTimes ----
    pub fn sv_check_cmd_times(&mut self) {
        let now = self.realtime;
        if now - self.cmd_lastreset < 1.0 { return; }
        self.cmd_lastreset = now;
        let cw = self.cvar_value("clockwindow") as f64;
        for i in 0..self.lim() {
            if self.clients[i].state != ClientState::Spawned { continue; }
            if self.clients[i].last_cmdtime == 0.0 { self.clients[i].last_cmdtime = now; }
            let tw = self.clients[i].last_movetime + self.clients[i].last_cmdtime - now;
            if tw > cw {
                self.clients[i].next_movetime = cw + now;
                self.clients[i].last_movetime = now - self.clients[i].last_cmdtime;
            } else if tw < -cw {
                self.clients[i].last_movetime = now - self.clients[i].last_cmdtime;
            }
        }
    }

    // ---- SV_ReadPackets ----
    pub fn sv_read_packets(&mut self, host: &mut dyn SvHost, packets: &[(NetAdr, Vec<u8>)]) {
        for (from, data) in packets {
            let from = *from;
            // классификация на клоне клиентов не нужна: dispatch владеет данными
            let dispatch = classify_packet(data, &self.clients, self.maxclients(), &from, self.initialized);
            match dispatch {
                PacketDispatch::Rcon { line } => host.remote_command(from, &line),
                PacketDispatch::IgnoredUninitialized | PacketDispatch::TooShortClient
                | PacketDispatch::NetsplitTooShort => {}
                PacketDispatch::Connectionless => host.connectionless_packet(from, data),
                PacketDispatch::Netsplit { client: None } => {
                    host.log_dev(&format!("netsplit from unknown addr {from}\n"));
                }
                PacketDispatch::Netsplit { client: Some(idx) } => {
                    if let Some(mut merged) = host.netsplit_get_long(idx, from, data) {
                        // C: merged переписывает буфер и идёт дальше по конвейеру.
                        if is_connectionless(&merged) {
                            host.connectionless_packet(from, &merged);
                        } else if let Some((_, _, qport)) = parse_client_header(&merged) {
                            if let Some(ci) = find_client_by_qport(&self.clients, &from, qport, self.maxclients()) {
                                let m = std::mem::take(&mut merged);
                                self.process_client_packet(host, from, &m, ci);
                            }
                        }
                    }
                }
                PacketDispatch::Client { client: Some(idx), .. } => {
                    self.process_client_packet(host, from, data, idx);
                }
                PacketDispatch::Client { client: None, .. } => {}
            }
        }
    }
    fn process_client_packet(&mut self, host: &mut dyn SvHost, from: NetAdr, data: &[u8], idx: usize) {
        if self.clients[idx].remote_address.port != from.port {
            host.log_dev("SV_ReadPackets: fixing up a translated port\n");
            self.clients[idx].remote_address.port = from.port;
        }
        if host.netchan_process(idx, data) {
            if self.maxclients() == 1 || self.clients[idx].state != ClientState::Spawned {
                self.clients[idx].send_message = true;
            }
            if self.clients[idx].state != ClientState::Zombie {
                self.clients[idx].lastmessage = self.realtime;
                host.execute_client_message(idx, data);
            }
        }
        if host.netchan_incoming_ready(idx) {
            if let Some(frag) = host.copy_normal_fragments(idx) {
                host.execute_client_message(idx, &frag);
            }
            if let Some((filename, _)) = host.copy_file_fragments(idx) {
                self.sv_process_file(idx, &filename, host);
            }
        }
    }

    // ---- SV_CheckTimeouts ----
    /// Возвращает numclients по C (реальные игроки, для pause-release).
    pub fn sv_check_timeouts(&mut self, host: &mut dyn SvHost) -> i32 {
        let now = self.realtime;
        let droppoint = now - self.cvar_value("sv_timeout") as f64;
        let zombiepoint = now - self.cvar_value("zombietime") as f64;
        let mut numclients = 0i32;
        for i in 0..self.lim() {
            let (state, fake, has_edict, flags, name, remote, lastmessage) = {
                let cl = &self.clients[i];
                (cl.state, cl.fakeclient, cl.has_edict, cl.edict_flags, cl.name.clone(), cl.remote_address, cl.lastmessage)
            };
            if state.at_least_connected() && has_edict && flags & (FL_SPECTATOR | FL_FAKECLIENT) == 0 {
                numclients += 1;
            }
            if fake { self.clients[i].lastmessage = now; }
            let mut lastmessage = self.clients[i].lastmessage;
            if lastmessage > now { lastmessage = now; self.clients[i].lastmessage = now; }
            if state == ClientState::Zombie && lastmessage < zombiepoint {
                self.clients[i].state = ClientState::Free;
                continue;
            }
            if (state == ClientState::Connected || state == ClientState::Spawned)
                && lastmessage < droppoint && !host.is_local_address(remote) {
                host.broadcast_printf(PRINT_HIGH, &format!("{name} timed out\n"));
                host.drop_client(i);
                self.clients[i].state = ClientState::Free;
            }
        }
        if self.paused && numclients == 0 {
            host.toggle_pause("Pause released since no players are left.");
            self.paused = false;
        }
        let _ = numclients;
        numclients
    }

    // ---- SV_PrepWorldFrame / SV_ProcessFile / SV_DownloadResources_f ----
    pub fn sv_prep_world_frame(&mut self) {
        let n = if self.num_entities > 0 { self.num_entities.min(self.edicts.len()) } else { self.edicts.len() };
        for ent in self.edicts.iter_mut().take(n).skip(1) {
            if ent.free { continue; }
            ent.effects &= !(EF_MUZZLEFLASH | EF_NOINTERP);
        }
    }
    pub fn sv_process_file(&mut self, idx: usize, filename: &str, host: &mut dyn SvHost) {
        let name = self.clients.get(idx).map(|c| c.name.clone()).unwrap_or_default();
        host.log_dev(&format!("Received file {filename} from {name}\n"));
        // C: только MsgDev, больше ничего.
    }
    /// C: SV_DownloadResources_f. Возвращает число добавленных загрузок.
    pub fn sv_download_resources_f(&mut self, host: &mut dyn SvHost) -> usize {
        let types = self.cvar_string("download_types");
        let mut added = 0usize;
        let walk = |list: &[String], limit: usize| -> Vec<String> {
            let mut out = Vec::new();
            for index in 1..limit {
                match list.get(index) { Some(s) if !s.is_empty() => out.push(s.clone()), _ => break }
            } out
        };
        if types.contains('m') {
            for name in walk(&self.model_precache, MAX_MODELS) {
                if name.starts_with('*') { continue; }
                if !host.fs_file_exists(&name) { host.http_add_download(&name); added += 1; }
            }
        }
        if types.contains('s') {
            for name in walk(&self.sound_precache, MAX_SOUNDS) {
                let p = format!("sound/{name}");
                if !host.fs_file_exists(&p) { host.http_add_download(&p); added += 1; }
            }
        }
        if types.contains('e') {
            for name in walk(&self.event_precache, MAX_EVENTS) {
                if !host.fs_file_exists(&name) { host.http_add_download(&name); added += 1; }
            }
        }
        if types.contains('c') {
            for name in walk(&self.files_precache, MAX_CUSTOM) {
                if !host.fs_file_exists(&name) { host.http_add_download(&name); added += 1; }
            }
        }
        added
    }

    // ---- SV_IsSimulating / SV_RunGameFrame / Host_ServerFrame ----
    pub fn sv_is_simulating(&self, host: &dyn SvHost) -> bool {
        if self.cvar_int("sv_forcesimulating") != 0 { return true; }
        if self.background && self.sv_active() && host.cl_active() {
            if host.cl_in_console() { return false; }
            return true;
        }
        if self.hostflags & SVF_PLAYERSONLY != 0 { return false; }
        if !self.sv_has_active_players() { return false; }
        if !self.paused && host.cl_in_game() { return true; }
        false
    }
    pub fn sv_run_game_frame(&mut self, host: &mut dyn SvHost) -> bool {
        if !self.sv_is_simulating(host) { return false; }
        host.physics();
        self.time += self.frametime;
        true
    }
    /// C: Host_ServerFrame — порядок как в оригинале.
    pub fn host_server_frame(&mut self, host: &mut dyn SvHost, packets: &[(NetAdr, Vec<u8>)]) {
        if !self.initialized {
            self.sv_read_packets(host, packets); // allow rcon
            return;
        }
        self.sv_check_timeouts(host);
        self.sv_check_cmd_times();
        self.sv_read_packets(host, packets);
        self.sv_calc_pings(host);
        self.sv_update_server_info();
        let _ = self.sv_update_movevars(false, host);
        self.sv_run_game_frame(host);
        host.send_client_messages();
        self.sv_prep_world_frame();
        self.master_heartbeat(host);
    }

    // ---- Master_* ----
    pub fn master_add(&mut self, host: &mut dyn SvHost) {
        if host.net_send_to_masters(b"q\xFF") { self.last_heartbeat = MAX_HEARTBEAT as f64; }
    }
    /// Возвращает true если heartbeat был отправлен в этом вызове.
    pub fn master_heartbeat(&mut self, host: &mut dyn SvHost) -> bool {
        if self.cvar_int("public") == 0 || self.maxclients() == 1 { return false; }
        if self.last_heartbeat > self.realtime { self.last_heartbeat = self.realtime; }
        if self.realtime - self.last_heartbeat < heartbeat_seconds(self.cvar_int("sv_nat")) as f64 { return false; }
        self.last_heartbeat = self.realtime;
        self.master_add(host);
        true
    }
    pub fn master_shutdown(&mut self, host: &mut dyn SvHost) {
        host.net_config_allow_remote(true);
        while host.net_send_to_masters(b"\x62\x0A") {}
    }

    /// Чистый билдер info-ответа SV_AddToMaster (s[4096]="0\n" заголовок).
    pub fn build_add_to_master_info(&self, challenge: u32, dedicated: bool, os: &str) -> String {
        let (mut clients, mut bots) = (0i32, 0i32);
        if self.has_clients {
            for i in 0..self.lim() {
                let cl = &self.clients[i];
                if cl.state.at_least_connected() {
                    if cl.fakeclient { bots += 1; } else { clients += 1; }
                }
            }
        }
        let password = self.cvar_string("sv_password");
        let have_password = !password.is_empty() && !password.eq_ignore_ascii_case("none");
        let gamedir = self.cvar_string("gamedir");
        let mut s = String::from("0\n");
        let kv: Vec<(&str, String)> = vec![
            ("protocol", PROTOCOL_VERSION.to_string()),
            ("challenge", challenge.to_string()),
            ("players", clients.to_string()),
            ("max", self.cvar_string("maxplayers")),
            ("bots", bots.to_string()),
            ("gamedir", gamedir.clone()),
            ("map", self.name.clone()),
            ("type", if dedicated { "d" } else { "l" }.into()),
            ("password", if have_password { "1" } else { "0" }.into()),
            ("os", os.into()),
            ("secure", "0".into()), ("lan", "0".into()),
            ("version", XASH_VERSION.into()), ("region", "255".into()),
            ("product", gamedir), ("nat", self.cvar_string("sv_nat")),
        ];
        for (k, v) in kv { info_set_value_for_key(&mut s, k, &v, 4096); }
        s
    }
    /// C: SV_AddToMaster — challenge читается битами из msg (здесь аргумент).
    pub fn sv_add_to_master(&mut self, host: &mut dyn SvHost, from: NetAdr, challenge: u32) {
        let dedicated = host.is_dedicated();
        let os = if cfg!(target_os = "windows") { "w" } else { "l" };
        let info = self.build_add_to_master_info(challenge, dedicated, os);
        host.send_packet(from, info.as_bytes());
    }

    // ---- SV_ProcessUserAgent ----
    pub fn sv_process_user_agent(&mut self, host: &mut dyn SvHost, from: NetAdr, useragent: &str) -> bool {
        let input_devices_str = info_value_for_key(useragent, "d");
        let id = info_value_for_key(useragent, "i");
        if self.cvar_int("sv_allow_noinputdevices") == 0 && input_devices_str.is_empty() {
            host.out_of_band_print(from, "print\nThis server does not allow\nconnect without input devices list.\nPlease update your engine.\n");
            return false;
        }
        // C: if(input_devices_str) — Info_ValueForKey никогда NULL, "" => atoi 0.
        let devices = c_atoi(&input_devices_str);
        if self.cvar_int("sv_allow_touch") == 0 && devices & INPUT_DEVICE_TOUCH != 0 {
            host.out_of_band_print(from, "errormsg\nThis server does not allow touch\nDisable it (touch_enable 0)\nto play on this server\n");
            return false;
        }
        if self.cvar_int("sv_allow_mouse") == 0 && devices & INPUT_DEVICE_MOUSE != 0 {
            host.out_of_band_print(from, "errormsg\nThis server does not allow mouse\nDisable it(m_ignore 1)\nto play on this server\n");
            return false;
        }
        if self.cvar_int("sv_allow_joystick") == 0 && devices & INPUT_DEVICE_JOYSTICK != 0 {
            host.out_of_band_print(from, "errormsg\nThis server does not allow joystick\nDisable it(joy_enable 0)\nto play on this server\n");
            return false;
        }
        if self.cvar_int("sv_allow_vr") == 0 && devices & INPUT_DEVICE_VR != 0 {
            host.out_of_band_print(from, "errormsg\nThis server does not allow VR\n");
            return false;
        }
        // C: if(id) — указатель всегда не-NULL ("" при отсутствии), бан проверяется всегда.
        if host.check_id(&id) {
            host.out_of_band_print(from, "errormsg\nYou are banned!\n");
            return false;
        }
        true
    }

    // ---- SV_FinalMessage / SV_Shutdown ----
    /// Чистые байты финального сообщения (BF_WriteByte/String/OneBit на
    /// выровненной границе: bit пишется младшим битом свежего байта).
    pub fn build_final_message(&self, message: &str, reconnect: bool) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.push(svc_print); buf.push(PRINT_HIGH as u8);
        buf.extend_from_slice(message.as_bytes()); buf.push(b'\n'); buf.push(0);
        if reconnect {
            buf.push(svc_changing);
            let bit = self.loadgame || self.game_max_clients > 1 || self.changelevel;
            buf.push(if bit { 1 } else { 0 });
        } else { buf.push(svc_disconnect); }
        buf
    }
    /// Возвращает отправленные байты. C: send twice, stagger.
    pub fn sv_final_message(&mut self, host: &mut dyn SvHost, message: &str, reconnect: bool) -> Vec<u8> {
        let msg = self.build_final_message(message, reconnect);
        let n = if self.game_max_clients > 0 { (self.game_max_clients as usize).min(self.clients.len()) } else { 0 };
        for _ in 0..2 {
            for idx in 0..n {
                if self.clients[idx].state.at_least_connected() && !self.clients[idx].fakeclient {
                    host.transmit_final(idx, &msg);
                }
            }
        }
        msg
    }
    /// C: SV_Shutdown. Возвращает false если сервер не активен (no-op).
    pub fn sv_shutdown(&mut self, host: &mut dyn SvHost, reconnect: bool) -> bool {
        if !self.sv_active() { return false; }
        host.end_redirect();
        if host.is_dedicated() {
            let m = format!("SV_Shutdown: {}\n", self.finalmsg);
            host.log_dev(&m);
        }
        if self.has_clients {
            let fm = self.finalmsg.clone();
            self.sv_final_message(host, &fm, reconnect);
        }
        if self.cvar_int("public") != 0 && self.maxclients() != 1 {
            self.master_shutdown(host);
        }
        host.sequence_purge();
        host.deactivate_server();
        // Q_memset(&sv,0,...)
        self.time = 0.0; self.paused = false; self.background = false;
        self.loadgame = false; self.changelevel = false; self.name.clear(); self.hostflags = 0;
        host.set_server_state(0);
        if self.has_clients { self.clients.clear(); self.has_clients = false; }
        // svs.baselines/packet_entities — в этом кройте нет полей-аллокаций.
        self.initialized = false;
        true
    }
}

// ===================== SV_Init таблицы =====================

const fn sp(name: &'static str, default: &'static str, flags: i32, description: &'static str) -> CvarSpec {
    CvarSpec { name, default, flags, description }
}

/// Все Cvar_Get из SV_Init (порядок и дефолты как в C; динамические
/// protocol/gamedir/port/forcesimulating разрешаются в sv_init).
pub static SV_SPECS: &[CvarSpec] = &[
    sp("skill", "1", CVAR_LATCH, "game skill level"),
    sp("deathmatch", "0", CVAR_LATCH|CVAR_SERVERINFO, "displays deathmatch state"),
    sp("teamplay", "0", CVAR_LATCH|CVAR_SERVERINFO, "displays teamplay state"),
    sp("coop", "0", CVAR_LATCH|CVAR_SERVERINFO, "displays cooperative state"),
    sp("protocol", PROTOCOL_VERSION_STR, CVAR_INIT, "displays server protocol version"),
    sp("defaultmap", "", CVAR_SERVERNOTIFY, "holds the multiplayer mapname"),
    sp("showtriggers", "0", CVAR_LATCH, "debug cvar shows triggers"),
    sp("sv_aim", "0", CVAR_ARCHIVE, "enable auto-aiming"),
    sp("mapcyclefile", "mapcycle.txt", 0, "name of multiplayer map cycle configuration file"),
    sp("servercfgfile", "server.cfg", 0, "name of dedicated server configuration file"),
    sp("lservercfgfile", "listenserver.cfg", 0, "name of listen server configuration file"),
    sp("mapchangecfgfile", "", 0, "name of map change configuration file"),
    sp("bannedcfgfile", "banned.cfg", 0, "name of banned.cfg file"),
    sp("listipcfgfile", "listip.cfg", 0, "name of listip.cfg file"),
    sp("motdfile", "motd.txt", 0, "name of 'message of the day' file"),
    sp("sv_language", "0", 0, "game language (currently unused)"),
    sp("suitvolume", "0.25", CVAR_ARCHIVE, "HEV suit volume"),
    sp("sv_background", "0", CVAR_READ_ONLY, "indicates that background map is running"),
    sp("gamedir", "", CVAR_SERVERINFO|CVAR_SERVERNOTIFY|CVAR_INIT, "game folder"),
    sp("sv_alltalk", "1", 0, "allow talking for all players (legacy, unused)"),
    sp("sv_airmove", "1", CVAR_SERVERNOTIFY, "enable airmovement (legacy, unused)"),
    sp("mp_autocrosshair", "0", 0, "allow auto crosshair in multiplayer (legacy, unused)"),
    sp("sv_allow_PhysX", "1", CVAR_ARCHIVE, "allow XashXT to use PhysX engine"),
    sp("sv_precache_meshes", "1", CVAR_ARCHIVE, "cache SOLID_CUSTOM meshes before level loads"),
    sp("mp_allowmonsters", "0", CVAR_SERVERNOTIFY|CVAR_LATCH, "allow monsters in multiplayer"),
    sp("port", PORT_SERVER_STR, 0, "network default port"),
    sp("ip_hostport", "0", 0, "network server port"),
    sp("sv_zmax", "4096", CVAR_PHYSICINFO, "zfar server value"),
    sp("sv_wateramp", "0", CVAR_PHYSICINFO, "global water wave height"),
    sp("sv_skycolor_r", "255", CVAR_PHYSICINFO, "skycolor red"),
    sp("sv_skycolor_g", "255", CVAR_PHYSICINFO, "skycolor green"),
    sp("sv_skycolor_b", "255", CVAR_PHYSICINFO, "skycolor blue"),
    sp("sv_skyvec_x", "0", CVAR_PHYSICINFO, "skylight direction x"),
    sp("sv_skyvec_y", "0", CVAR_PHYSICINFO, "skylight direction y"),
    sp("sv_skyvec_z", "0", CVAR_PHYSICINFO, "skylight direction z"),
    sp("sv_skyname", "desert", CVAR_PHYSICINFO, "skybox name (can be dynamically changed in-game)"),
    sp("sv_skydir_x", "0", CVAR_PHYSICINFO, "sky rotation direction x"),
    sp("sv_skydir_y", "0", CVAR_PHYSICINFO, "sky rotation direction y"),
    sp("sv_skydir_z", "1", CVAR_PHYSICINFO, "sky rotation direction z"),
    sp("sv_skyangle", "0", CVAR_PHYSICINFO, "skybox rotational angle (in degrees)"),
    sp("sv_skyspeed", "0", 0, "skybox rotational speed"),
    sp("mp_footsteps", "1", CVAR_PHYSICINFO, "can hear footsteps from other players"),
    sp("sv_wateralpha", "1", CVAR_PHYSICINFO, "world surfaces water transparency factor. 1.0 - solid, 0.0 - fully transparent"),
    sp("rcon_password", "", 0, "remote connect password"),
    sp("sv_stepsize", "18", CVAR_ARCHIVE|CVAR_PHYSICINFO, "how high you can step up"),
    sp("sv_newunit", "0", 0, "sets to 1 while new unit is loading"),
    sp("hostname", "unnamed", CVAR_SERVERNOTIFY|CVAR_ARCHIVE, "host name"),
    sp("sv_timeout", "125", CVAR_SERVERNOTIFY, "connection timeout"),
    sp("zombietime", "2", CVAR_SERVERNOTIFY, "timeout for clients-zombie (who died but not respawned)"),
    sp("pausable", "1", CVAR_SERVERNOTIFY, "allow players to pause or not"),
    sp("sv_allow_studio_attachment_angles", "0", CVAR_ARCHIVE, "enable calc angles for attachment points (on studio models)"),
    sp("sv_allow_rotate_pushables", "0", CVAR_ARCHIVE, "let the pushers rotate pushables with included origin-brush"),
    sp("sv_allow_godmode", "1", CVAR_LATCH, "allow players to be a god when sv_cheats is \"1\""),
    sp("sv_allow_noclip", "1", CVAR_LATCH, "allow players to use noclip when sv_cheats is \"1\""),
    sp("sv_enttools_enable", "0", CVAR_ARCHIVE|CVAR_PROTECTED, "Enable powerful and dangerous entity tools"),
    sp("sv_enttools_maxfire", "5", CVAR_ARCHIVE|CVAR_PROTECTED, "Limit ent_fire actions count to prevent flooding"),
    sp("sv_validate_changelevel", "1", CVAR_ARCHIVE, "test change level for level-designer errors"),
    sp("sv_clienttrace", "1", CVAR_SERVERNOTIFY, "scaling factor for client hitboxes"),
    sp("sv_wallbounce", "1.0", CVAR_PHYSICINFO, "bounce factor for client with MOVETYPE_BOUNCE"),
    sp("sv_spectatormaxspeed", "500", CVAR_PHYSICINFO, "spectator maxspeed"),
    sp("sv_waterfriction", "1", CVAR_PHYSICINFO, "how fast you slow down in water"),
    sp("sv_wateraccelerate", "10", CVAR_PHYSICINFO, "rate at which a player accelerates to sv_maxspeed while in the water"),
    sp("sv_rollangle", "0", CVAR_PHYSICINFO, "how much to tilt the view when strafing"),
    sp("sv_rollspeed", "200", CVAR_PHYSICINFO, "how much strafing is necessary to tilt the view"),
    sp("sv_airaccelerate", "10", CVAR_PHYSICINFO, "player accelleration in air"),
    sp("sv_maxvelocity", "2000", CVAR_PHYSICINFO, "max world velocity"),
    sp("sv_gravity", "800", CVAR_PHYSICINFO, "world gravity"),
    sp("sv_maxspeed", "320", CVAR_PHYSICINFO, "maximum speed a player can accelerate to when on ground"),
    sp("sv_accelerate", "10", CVAR_PHYSICINFO, "rate at which a player accelerates to sv_maxspeed"),
    sp("sv_friction", "4", CVAR_PHYSICINFO, "how fast you slow down"),
    sp("edgefriction", "2", CVAR_PHYSICINFO, "how much you slow down when nearing a ledge you might fall off"),
    sp("sv_stopspeed", "100", CVAR_PHYSICINFO, "how fast you come to a complete stop"),
    sp("maxplayers", "1", CVAR_LATCH|CVAR_SERVERNOTIFY, "server clients limit"),
    sp("sv_check_errors", "0", CVAR_ARCHIVE, "check edicts for errors"),
    sp("@physinfo", "0", CVAR_READ_ONLY, ""),
    sp("@serverinfo", "0", CVAR_READ_ONLY, ""),
    sp("public", "0", 0, "change server type from private to public"),
    sp("r_lighting_modulate", "0.6", CVAR_ARCHIVE, "lightstyles modulate scale"),
    sp("sv_reconnect_limit", "3", CVAR_ARCHIVE, "max reconnect attempts"),
    sp("sv_failuretime", "0.5", 0, "after this long without a packet from client, don't send any more until client starts sending again"),
    sp("sv_unlag", "1", 0, "allow lag compensation on server-side"),
    sp("sv_maxunlag", "0.5", 0, "max latency which can be interpolated"),
    sp("sv_unlagpush", "0.0", 0, "unlag push bias"),
    sp("sv_unlagsamples", "1", 0, "max samples to interpolate"),
    sp("sv_allow_upload", "1", 0, "allow uploading custom resources from clients"),
    sp("sv_allow_download", "0", CVAR_ARCHIVE, "allow clients to download missing resources"),
    sp("sv_allow_fragment", "0", CVAR_ARCHIVE, "allow direct download from server"),
    sp("sv_downloadurl", "", CVAR_ARCHIVE, "custom fastdl server to pass to client"),
    sp("sv_send_logos", "1", 0, "send custom player decals to other clients"),
    sp("sv_send_resources", "1", 0, "send generic resources that are specified in 'mapname.res'"),
    sp("sv_sendvelocity", "1", CVAR_ARCHIVE, "force to send velocity for event_t structure across network"),
    sp("sv_quakehulls", "0", CVAR_ARCHIVE, "using quake style hull select instead of half-life style hull select"),
    sp("mp_consistency", "1", CVAR_SERVERNOTIFY, "enable consistency check in multiplayer"),
    sp("clockwindow", "0.5", 0, "timewindow to execute client moves"),
    sp("sv_novis", "0", 0, "disable server-side visibility checking"),
    sp("sv_skipshield", "0", CVAR_ARCHIVE, "skip shield hitbox"),
    sp("sv_trace_messages", "0", CVAR_ARCHIVE|CVAR_LATCH, "enable server usermessages tracing (good for developers)"),
    sp("sv_corpse_solid", "0", CVAR_ARCHIVE, "make corpses solid"),
    sp("sv_fixmulticast", "1", CVAR_ARCHIVE, "do not send multicast to not spawned clients"),
    sp("sv_allow_compress", "1", CVAR_ARCHIVE, "allow Huffman compression on server"),
    sp("sv_allow_split", "1", CVAR_ARCHIVE, "allow splitting packets on server"),
    sp("sv_maxpacket", "2000", CVAR_ARCHIVE, "limit cl_maxpacket for all clients"),
    sp("sv_forcesimulating", DEFAULT_SV_FORCESIMULATING, 0, "forcing world simulating when server don't have active players"),
    sp("sv_nat", "0", 0, "enable NAT bypass for this server"),
    sp("sv_allow_joystick", "1", CVAR_ARCHIVE, "allow connect with joystick enabled"),
    sp("sv_allow_mouse", "1", CVAR_ARCHIVE, "allow connect with mouse"),
    sp("sv_allow_touch", "1", CVAR_ARCHIVE, "allow connect with touch controls"),
    sp("sv_allow_vr", "1", CVAR_ARCHIVE, "allow connect from vr version"),
    sp("sv_allow_noinputdevices", "1", CVAR_ARCHIVE, "allow connect from old versions without useragent"),
    sp("sv_password", "", CVAR_PROTECTED, "server password. Leave blank or set to \"none\" if none"),
    sp("sv_userinfo_enable_penalty", "1", CVAR_ARCHIVE, "enable penalty time for too fast userinfo updates(name, model, etc)"),
    sp("sv_userinfo_penalty_time", "0.3", CVAR_ARCHIVE, "initial penalty time"),
    sp("sv_userinfo_penalty_multiplier", "2", CVAR_ARCHIVE, "penalty time multiplier"),
    sp("sv_userinfo_penalty_attempts", "4", CVAR_ARCHIVE, "if max attempts count was exceeded, penalty time will be increased"),
];

/// Cmd_AddCommand из SV_Init (безусловная часть).
pub const SV_COMMANDS: &[&str] = &["download_resources", "logaddress", "log"];
/// `#ifdef XASH_64BIT`
pub const SV_COMMAND_64BIT: &str = "str64stats";

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        events: Vec<String>,
        dedicated: bool,
        folder: String,
        ping: i32,
        delta_written: bool,
        process_ok: bool,
        ready: bool,
        normal: Option<Vec<u8>>,
        file: Option<(String, Vec<u8>)>,
        netsplit_result: Option<Vec<u8>>,
        local: bool,
        banned: Vec<String>,
        masters_results: Vec<bool>,
        exists: Vec<String>,
        cl_active: bool, cl_console: bool, cl_game: bool,
        transmit_count: usize,
        oob: Vec<String>,
        sent: Vec<Vec<u8>>,
    }
    impl SvHost for Mock {
        fn gamefolder(&self) -> &str { &self.folder }
        fn is_dedicated(&self) -> bool { self.dedicated }
        fn calc_ping(&mut self, _cl: &SvClient) -> i32 { self.events.push("ping".into()); self.ping }
        fn physics(&mut self) { self.events.push("physics".into()); }
        fn send_client_messages(&mut self) { self.events.push("send_msgs".into()); }
        fn net_send_to_masters(&mut self, d: &[u8]) -> bool {
            self.events.push(format!("masters:{:?}", d));
            if self.masters_results.is_empty() { false } else { self.masters_results.remove(0) }
        }
        fn net_config_allow_remote(&mut self, _a: bool) { self.events.push("netcfg".into()); }
        fn send_packet(&mut self, _t: NetAdr, d: &[u8]) { self.sent.push(d.to_vec()); }
        fn out_of_band_print(&mut self, _t: NetAdr, text: &str) { self.oob.push(text.into()); }
        fn broadcast_printf(&mut self, _l: i32, m: &str) { self.events.push(format!("bcast:{m}")); }
        fn drop_client(&mut self, i: usize) { self.events.push(format!("drop:{i}")); }
        fn toggle_pause(&mut self, m: &str) { self.events.push(format!("unpause:{m}")); }
        fn write_delta_movevars(&mut self, _o: &MoveVars, _n: &MoveVars) -> bool { self.delta_written }
        fn connectionless_packet(&mut self, _f: NetAdr, _p: &[u8]) { self.events.push("connless".into()); }
        fn remote_command(&mut self, _f: NetAdr, line: &str) { self.events.push(format!("rcon:{line}")); }
        fn execute_client_message(&mut self, i: usize, _p: &[u8]) { self.events.push(format!("exec:{i}")); }
        fn netchan_process(&mut self, _i: usize, _p: &[u8]) -> bool { self.process_ok }
        fn netchan_incoming_ready(&self, _i: usize) -> bool { self.ready }
        fn copy_normal_fragments(&self, _i: usize) -> Option<Vec<u8>> { self.normal.clone() }
        fn copy_file_fragments(&self, _i: usize) -> Option<(String, Vec<u8>)> { self.file.clone() }
        fn netsplit_get_long(&mut self, _i: usize, _f: NetAdr, _d: &[u8]) -> Option<Vec<u8>> { self.netsplit_result.clone() }
        fn is_local_address(&self, _a: NetAdr) -> bool { self.local }
        fn check_id(&self, id: &str) -> bool { self.banned.iter().any(|b| b == id) }
        fn cl_active(&self) -> bool { self.cl_active }
        fn cl_in_console(&self) -> bool { self.cl_console }
        fn cl_in_game(&self) -> bool { self.cl_game }
        fn fs_file_exists(&self, p: &str) -> bool { self.exists.iter().any(|e| e == p) }
        fn http_add_download(&mut self, p: &str) { self.events.push(format!("dl:{p}")); }
        fn end_redirect(&mut self) { self.events.push("endredir".into()); }
        fn deactivate_server(&mut self) { self.events.push("deact".into()); }
        fn sequence_purge(&mut self) { self.events.push("seqpurge".into()); }
        fn set_server_state(&mut self, s: i32) { self.events.push(format!("state:{s}")); }
        fn transmit_final(&mut self, _i: usize, _d: &[u8]) { self.transmit_count += 1; }
        fn init_operator_commands(&mut self) { self.events.push("initops".into()); }
        fn log_init_cvars(&mut self) { self.events.push("logcvars".into()); }
        fn add_command(&mut self, n: &str) { self.events.push(format!("cmd:{n}")); }
        fn init_filter(&mut self) { self.events.push("filter".into()); }
        fn clear_save_dir(&mut self) { self.events.push("clearsave".into()); }
        fn log_dev(&mut self, m: &str) { self.events.push(format!("log:{m}")); }
    }

    fn init_server(mock: &mut Mock) -> ServerMain {
        let mut s = ServerMain::new();
        s.sv_init(mock);
        s
    }
    fn client(state: ClientState) -> SvClient {
        SvClient { state, ..Default::default() }
    }
    fn cl_packet(qport: u16) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&1u32.to_le_bytes()); v.extend_from_slice(&2u32.to_le_bytes());
        v.extend_from_slice(&qport.to_le_bytes()); v.extend_from_slice(b"payload"); v
    }

    #[test]
    fn heartbeat_and_master() {
        assert_eq!(heartbeat_seconds(1), 60.0); assert_eq!(heartbeat_seconds(0), 300.0);
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        s.set_cvar_string("public", "1"); s.set_cvar_string("maxplayers", "4"); s.set_cvar_string("sv_nat", "1");
        s.realtime = 30.0; // last=0 -> не время (60)
        assert!(!s.master_heartbeat(&mut m));
        s.realtime = 61.0; assert!(s.master_heartbeat(&mut m)); // отправил, last=61
        assert!(m.events.iter().any(|e| e == "masters:[113, 255]"));
        // wraparound
        s.last_heartbeat = 1000.0; s.realtime = 10.0;
        assert!(!s.master_heartbeat(&mut m)); assert_eq!(s.last_heartbeat, 10.0);
        // private не шлёт
        s.set_cvar_string("public", "0"); s.realtime = 10000.0;
        assert!(!s.master_heartbeat(&mut m));
    }

    #[test]
    fn packet_loss() {
        let mut cl = client(ClientState::Spawned);
        assert_eq!(sv_calc_packet_loss(&SvClient { fakeclient: true, ..cl.clone() }, 16), 0);
        cl.incoming_acknowledged = 8;
        cl.frames = (0..16).map(|_| ClientFrame { latency: 0.0 }).collect();
        // samples i=0..8 -> idx 7,6,...0 ; теряем idx 7,6,5
        for idx in [7usize, 6, 5] { cl.frames[idx].latency = -1.0; }
        assert_eq!(sv_calc_packet_loss(&cl, 16), 37); // 3/8*100 trunc
        let mut empty = client(ClientState::Spawned);
        assert_eq!(sv_calc_packet_loss(&empty, 16), 100);
        empty.frames = vec![ClientFrame::default()];
        assert_eq!(sv_calc_packet_loss(&empty, 1), 100); // numsamples=0
    }

    #[test]
    fn pings_and_active() {
        let mut m = Mock { ping: 42, ..Default::default() };
        let mut s = init_server(&mut m);
        s.set_cvar_string("maxplayers", "4"); s.has_clients = true;
        s.clients = vec![client(ClientState::Spawned), client(ClientState::Connected),
                         client(ClientState::Spawned), client(ClientState::Free)];
        assert!(s.sv_has_active_players());
        s.sv_calc_pings(&mut m);
        assert_eq!(s.clients[0].ping, 42); assert_eq!(s.clients[1].ping, 0); assert_eq!(s.clients[2].ping, 42);
        let mut s2 = ServerMain::new(); assert!(!s2.sv_has_active_players()); // !clients
    }

    #[test]
    fn movevars_clamp_and_delta() {
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        s.set_cvar_string("sv_zmax", "100");
        s.sv_update_movevars(true, &mut m);
        assert_eq!(s.movevars.zmax, 256.0);
        s.set_cvar_string("sv_zmax", "99999"); // без LARGE_COORD потолок 32767
        s.sv_update_movevars(true, &mut m); assert_eq!(s.movevars.zmax, 32767.0);
        s.features = ENGINE_WRITE_LARGE_COORD;
        s.set_cvar_string("sv_zmax", "999999");
        s.sv_update_movevars(true, &mut m); assert_eq!(s.movevars.zmax, 131070.0);
        assert_eq!(s.movevars.gravity, 800.0); assert_eq!(s.movevars.sky_name(), "desert");
        // не initialize и physinfo не modified -> no-op
        s.set_cvar_string("sv_gravity", "111");
        assert!(!s.sv_update_movevars(false, &mut m)); assert_eq!(s.movevars.gravity, 800.0);
        // C (sv_main.c:273-278): initialize=true рано возвращает, oldmovevars
        // не синхронизируется (sv_init.c: memset 0) — остаётся 0.0, не 800.
        assert_eq!(s.oldmovevars.gravity, 0.0);
        // modified + delta_written=false -> cleared, old не обновлён
        if let Some(c) = s.cvar_mut("@physinfo") { c.modified = true; }
        m.delta_written = false;
        assert!(!s.sv_update_movevars(false, &mut m));
        assert_eq!(s.movevars.gravity, 111.0); assert_eq!(s.oldmovevars.gravity, 0.0);
        assert!(!s.cvar("@physinfo").unwrap().modified);
        // modified + delta_written=true -> old обновлён из movevars
        if let Some(c) = s.cvar_mut("@physinfo") { c.modified = true; }
        m.delta_written = true;
        assert!(s.sv_update_movevars(false, &mut m));
        assert_eq!(s.oldmovevars.gravity, 111.0);
        assert!(!s.cvar("@physinfo").unwrap().modified);
    }

    #[test]
    fn serverinfo_update() {
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        assert!(!s.sv_update_server_info());
        if let Some(c) = s.cvar_mut("@serverinfo") { c.modified = true; }
        assert!(s.sv_update_server_info());
        // deathmatch/teamplay/coop/gamedir — SERVERINFO, но не modified -> datagram пуст
        assert!(s.reliable_datagram.is_empty());
        if let Some(c) = s.cvar_mut("gamedir") { c.modified = true; }
        if let Some(c) = s.cvar_mut("@serverinfo") { c.modified = true; }
        s.set_cvar_string("gamedir", "valve"); // set_string ставит modified
        assert!(s.pfn_update_server_info("gamedir", "valve"));
        let mut expect = vec![svc_serverinfo]; expect.extend_from_slice(b"gamedir\0valve\0");
        assert_eq!(s.reliable_datagram, expect);
        assert!(!s.pfn_update_server_info("gamedir", "valve")); // уже сброшен
        assert!(!s.pfn_update_server_info("nosuch", "x"));
    }

    #[test]
    fn check_cmd_times_window() {
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        s.set_cvar_string("maxplayers", "2");
        let mut cl = client(ClientState::Spawned);
        cl.last_cmdtime = 10.0; cl.last_movetime = 100.0;
        s.clients = vec![cl, client(ClientState::Connected)];
        s.realtime = 50.0; // lastreset 0 -> <1? 50-0>=1 проходит
        s.sv_check_cmd_times();
        // tw=100+10-50=60 > 0.5 -> next=50.5, last_move=50-10=40
        assert_eq!(s.clients[0].next_movetime, 50.5); assert_eq!(s.clients[0].last_movetime, 40.0);
        // второй вызов сразу (<1s) — no-op
        s.clients[0].last_movetime = 999.0; s.sv_check_cmd_times();
        assert_eq!(s.clients[0].last_movetime, 999.0);
    }

    #[test]
    fn timeouts_zombie_drop_local_pause() {
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        s.set_cvar_string("maxplayers", "4"); s.set_cvar_string("sv_timeout", "10"); s.set_cvar_string("zombietime", "2");
        s.realtime = 100.0; s.paused = true;
        let mut z = client(ClientState::Zombie); z.lastmessage = 90.0;
        let mut t = client(ClientState::Connected); t.name = "bob".into(); t.lastmessage = 80.0;
        let mut fake = client(ClientState::Spawned); fake.fakeclient = true; fake.lastmessage = 0.0;
        let mut loc = client(ClientState::Spawned); loc.name = "loc".into(); loc.lastmessage = 0.0; loc.has_edict = true;
        s.clients = vec![z, t, fake, loc]; s.has_clients = true;
        m.local = false;
        // loc тоже таймаутится при local=false; сделаем отдельно ниже
        let n = s.sv_check_timeouts(&mut m);
        assert_eq!(s.clients[0].state, ClientState::Free); // zombie истёк
        assert_eq!(s.clients[1].state, ClientState::Free); // timed out
        assert_eq!(s.clients[2].lastmessage, 100.0); // fakeclient refresh
        assert!(m.events.iter().any(|e| e.contains("bob timed out")));
        // numclients: loc has_edict spawned до drop считался =1 -> pause не отпустил
        assert_eq!(n, 1); assert!(s.paused);
    }

    #[test]
    fn classify_and_read_packets_uninit() {
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        let from = NetAdr::new([1, 2, 3, 4], 27005);
        let mut rcon = vec![0xFFu8, 0xFF, 0xFF, 0xFF]; rcon.extend_from_slice(b"rcon status\n");
        let mut other = vec![0xFFu8, 0xFF, 0xFF, 0xFF]; other.extend_from_slice(b"getstatus x\n");
        assert_eq!(classify_packet(&rcon, &[], 1, &from, false),
            PacketDispatch::Rcon { line: "rcon status".into() });
        assert_eq!(classify_packet(&other, &[], 1, &from, false), PacketDispatch::IgnoredUninitialized);
        assert_eq!(classify_packet(&cl_packet(9), &[], 1, &from, false), PacketDispatch::IgnoredUninitialized);
        s.sv_read_packets(&mut m, &[(from, rcon), (from, other)]);
        assert!(m.events.iter().any(|e| e == "rcon:rcon status"));
        assert_eq!(m.events.iter().filter(|e| e.starts_with("rcon:")).count(), 1);
    }

    #[test]
    fn classify_post_init_and_read_client() {
        let mut m = Mock { process_ok: true, ping: 7, ..Default::default() };
        let mut s = init_server(&mut m);
        s.set_cvar_string("maxplayers", "2"); s.initialized = true; s.has_clients = true; s.realtime = 42.0;
        let from = NetAdr::new([10, 0, 0, 1], 5000);
        let mut cl = client(ClientState::Spawned); cl.qport = 123; cl.remote_address = NetAdr::new([10, 0, 0, 1], 4999);
        let mut other = client(ClientState::Connected); other.qport = 124; other.remote_address = from;
        s.clients = vec![cl, other];
        // connectionless
        let mut conn = vec![0xFFu8, 0xFF, 0xFF, 0xFF]; conn.extend_from_slice(b"getstatus");
        assert_eq!(classify_packet(&conn, &s.clients, 2, &from, true), PacketDispatch::Connectionless);
        // клиент
        let pkt = cl_packet(123);
        assert_eq!(classify_packet(&pkt, &s.clients, 2, &from, true),
            PacketDispatch::Client { client: Some(0), qport: 123, seq1: 1, seq2: 2 });
        assert_eq!(parse_client_header(&pkt[..9]), None);
        // netsplit короткий / unknown
        let mut ns = vec![0xFEu8, 0xFF, 0xFF, 0xFF]; ns.extend_from_slice(&[0u8; 10]);
        assert_eq!(classify_packet(&ns, &s.clients, 2, &from, true), PacketDispatch::NetsplitTooShort);
        // неизвестный qport
        assert!(matches!(classify_packet(&cl_packet(999), &s.clients, 2, &from, true),
            PacketDispatch::Client { client: None, .. }));
        // чтение: port fixup + exec + lastmessage
        s.sv_read_packets(&mut m, &[(from, conn.clone()), (from, pkt)]);
        assert!(m.events.iter().any(|e| e == "connless"));
        assert!(m.events.iter().any(|e| e == "exec:0"));
        assert!(m.events.iter().any(|e| e.contains("fixing up")));
        assert_eq!(s.clients[0].remote_address.port, 5000);
        assert_eq!(s.clients[0].lastmessage, 42.0);
        assert!(!s.clients[0].send_message); // spawned && max!=1 -> C не ставит
    }

    #[test]
    fn read_fragments_and_zombie() {
        let frag = vec![9u8, 9, 9];
        let mut m = Mock { process_ok: true, ready: true, normal: Some(frag.clone()),
            file: Some(("x.dat".into(), vec![1])), ..Default::default() };
        let mut s = init_server(&mut m);
        s.set_cvar_string("maxplayers", "1"); s.initialized = true; s.realtime = 5.0;
        let from = NetAdr::new([1, 1, 1, 1], 1111);
        let mut cl = client(ClientState::Zombie); cl.qport = 7; cl.remote_address = from; cl.name = "z".into();
        s.clients = vec![cl];
        s.sv_read_packets(&mut m, &[(from, cl_packet(7))]);
        // netchan ok, state zombie: send_message=true (max==1), execute только из фрагментов
        assert!(s.clients[0].send_message);
        assert_eq!(m.events.iter().filter(|e| e.as_str() == "exec:0").count(), 1); // normal frag
        assert!(m.events.iter().any(|e| e.contains("Received file x.dat from z")));
    }

    #[test]
    fn netsplit_merge_path() {
        let merged = cl_packet(55);
        let mut m = Mock { process_ok: true, netsplit_result: Some(merged.clone()), ..Default::default() };
        let mut s = init_server(&mut m);
        s.set_cvar_string("maxplayers", "2"); s.initialized = true;
        let from = NetAdr::new([2, 2, 2, 2], 2222);
        let mut cl = client(ClientState::Connected); cl.qport = 55; cl.split = true; cl.remote_address = from;
        s.clients = vec![cl];
        let mut ns = vec![0xFEu8, 0xFF, 0xFF, 0xFF]; ns.extend_from_slice(&[0u8; 20]);
        assert_eq!(classify_packet(&ns, &s.clients, 2, &from, true), PacketDispatch::Netsplit { client: Some(0) });
        s.sv_read_packets(&mut m, &[(from, ns)]);
        assert!(m.events.iter().any(|e| e == "exec:0"));
        // unknown addr -> лог, netsplit_get_long не вызывается (нет exec)
        let mut m2 = Mock { process_ok: true, netsplit_result: Some(merged), ..Default::default() };
        let mut s2 = ServerMain::new(); let mut mm = Mock::default(); s2.sv_init(&mut mm);
        s2.set_cvar_string("maxplayers", "2"); s2.initialized = true; s2.clients = vec![];
        s2.sv_read_packets(&mut m2, &[(from, vec![0xFE, 0xFF, 0xFF, 0xFF].into_iter().chain(std::iter::repeat(0u8).take(20)).collect())]);
        assert!(m2.events.iter().any(|e| e.contains("netsplit from unknown")));
    }

    #[test]
    fn prep_and_download() {
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        s.edicts = vec![
            EdictStub { free: false, effects: 0xFFFF },
            EdictStub { free: false, effects: EF_MUZZLEFLASH | EF_NOINTERP | 64 },
            EdictStub { free: true, effects: EF_MUZZLEFLASH } ];
        s.sv_prep_world_frame();
        assert_eq!(s.edicts[0].effects, 0xFFFF); // с 1
        assert_eq!(s.edicts[1].effects, 64);
        assert_eq!(s.edicts[2].effects, EF_MUZZLEFLASH); // free пропущен
        // download
        s.cvars.push(Cvar::new("download_types", "mse", 0, ""));
        s.model_precache = vec![String::new(), "*bmodel".into(), "maps/x.bsp".into(), String::new(), "late.mdl".into()];
        s.sound_precache = vec![String::new(), "a.wav".into()];
        s.event_precache = vec![String::new(), "ev".into()];
        m.exists = vec!["sound/a.wav".into()];
        let n = s.sv_download_resources_f(&mut m);
        assert_eq!(n, 2); // maps/x.bsp + ev; *skip; sound exists; пустой стопор для late
        assert!(m.events.iter().any(|e| e == "dl:maps/x.bsp"));
        assert!(m.events.iter().any(|e| e == "dl:ev"));
    }

    #[test]
    fn simulating_matrix_and_frame_order() {
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        assert!(!s.sv_is_simulating(&m)); // forcesim=0 listen, нет игроков
        s.set_cvar_string("sv_forcesimulating", "1");
        assert!(s.sv_is_simulating(&m));
        s.set_cvar_string("sv_forcesimulating", "0");
        s.background = true; s.initialized = true; m.cl_active = true;
        assert!(s.sv_is_simulating(&m));
        m.cl_console = true; assert!(!s.sv_is_simulating(&m)); m.cl_console = false;
        s.background = false; s.hostflags = SVF_PLAYERSONLY;
        s.set_cvar_string("maxplayers", "2"); s.has_clients = true;
        s.clients = vec![client(ClientState::Spawned)];
        assert!(!s.sv_is_simulating(&m)); // PLAYERSONLY
        s.hostflags = 0; m.cl_game = true;
        assert!(s.sv_is_simulating(&m));
        // Host_ServerFrame: не инициализирован -> только read_packets (rcon)
        let mut s2 = ServerMain::new(); let mut m2 = Mock::default();
        s2.host_server_frame(&mut m2, &[]);
        assert!(m2.events.is_empty());
        // инициализирован: порядок physics перед send_msgs
        let mut m3 = Mock::default(); let mut s3 = init_server(&mut m3);
        s3.initialized = true; s3.set_cvar_string("sv_forcesimulating", "1"); s3.frametime = 0.1;
        s3.host_server_frame(&mut m3, &[]);
        let phys = m3.events.iter().position(|e| e == "physics").unwrap();
        let send = m3.events.iter().position(|e| e == "send_msgs").unwrap();
        assert!(phys < send); assert_eq!(s3.time, 0.1);
    }

    #[test]
    fn add_to_master_builder() {
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        s.set_cvar_string("maxplayers", "8"); s.set_cvar_string("gamedir", "valve");
        s.name = "crossfire".into(); s.has_clients = true;
        let mut a = client(ClientState::Spawned);
        let mut b = client(ClientState::Connected); b.fakeclient = true;
        let mut c = client(ClientState::Free);
        s.clients = vec![a.clone(), b, c]; a.state = ClientState::Spawned; s.clients[0] = a;
        let info = s.build_add_to_master_info(777, true, "l");
        assert!(info.starts_with("0\n"));
        for needle in ["\\protocol\\48", "\\challenge\\777", "\\players\\1", "\\max\\8",
                       "\\bots\\1", "\\gamedir\\valve", "\\map\\crossfire", "\\type\\d",
                       "\\password\\0", "\\os\\l", "\\version\\0.19.3", "\\region\\255"] {
            assert!(info.contains(needle), "missing {needle} in {info}");
        }
        s.set_cvar_string("sv_password", "secret");
        assert!(s.build_add_to_master_info(1, false, "w").contains("\\password\\1"));
        s.set_cvar_string("sv_password", "NONE");
        assert!(s.build_add_to_master_info(1, false, "w").contains("\\password\\0"));
        // sv_add_to_master отправляет
        let from = NetAdr::new([9, 9, 9, 9], 27010);
        s.sv_add_to_master(&mut m, from, 5);
        assert_eq!(m.sent.len(), 1); assert!(String::from_utf8_lossy(&m.sent[0]).contains("\\challenge\\5"));
    }

    #[test]
    fn process_user_agent_cases() {
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        let from = NetAdr::new([3, 3, 3, 3], 3333);
        // разрешён пустой d (sv_allow_noinputdevices=1), id="" не забанен
        assert!(s.sv_process_user_agent(&mut m, from, "\\d\\1\\i\\abc"));
        // запретить noinput
        s.set_cvar_string("sv_allow_noinputdevices", "0");
        assert!(!s.sv_process_user_agent(&mut m, from, ""));
        assert!(m.oob.last().unwrap().starts_with("print\nThis server does not allow"));
        s.set_cvar_string("sv_allow_noinputdevices", "1");
        // touch запрещён
        s.set_cvar_string("sv_allow_touch", "0");
        assert!(!s.sv_process_user_agent(&mut m, from, "\\d\\2\\i\\abc"));
        assert!(m.oob.last().unwrap().contains("does not allow touch"));
        s.set_cvar_string("sv_allow_touch", "1");
        // vr
        s.set_cvar_string("sv_allow_vr", "0");
        assert!(!s.sv_process_user_agent(&mut m, from, "\\d\\8"));
        s.set_cvar_string("sv_allow_vr", "1");
        // забанен по i (и по пустому "", как в C if(id) всегда true)
        m.banned = vec!["bad".into(), "".into()];
        assert!(!s.sv_process_user_agent(&mut m, from, "\\d\\1\\i\\bad"));
        assert!(!s.sv_process_user_agent(&mut m, from, "\\d\\1"));
        assert!(m.oob.last().unwrap().contains("You are banned"));
    }

    #[test]
    fn sv_init_registers() {
        let mut m = Mock { folder: "mygame".into(), dedicated: true, ..Default::default() };
        let mut s = ServerMain::new(); s.sv_init(&mut m);
        assert_eq!(s.cvars.len(), SV_SPECS.len());
        assert!(SV_SPECS.len() > 100);
        assert_eq!(s.cvar_string("protocol"), "48");
        assert_eq!(s.cvar_string("port"), "27015");
        assert_eq!(s.cvar_string("gamedir"), "mygame");
        assert_eq!(s.cvar_string("sv_forcesimulating"), "1"); // dedicated
        assert_eq!(s.cvar_int("sv_timeout"), 125);
        assert_eq!(s.cvar_int("skill"), 1);
        assert_ne!(s.cvar("deathmatch").unwrap().flags & CVAR_SERVERINFO, 0);
        assert_ne!(s.cvar("sv_gravity").unwrap().flags & CVAR_PHYSICINFO, 0);
        for cmd in SV_COMMANDS { assert!(m.events.iter().any(|e| e == &format!("cmd:{cmd}"))); }
        assert_eq!(m.events.first().unwrap(), "initops");
        // повторный init не дублирует
        s.sv_init(&mut m); assert_eq!(s.cvars.len(), SV_SPECS.len());
        // listen: forcesimulating=0
        let mut m2 = Mock::default(); let mut s2 = ServerMain::new(); s2.sv_init(&mut m2);
        assert_eq!(s2.cvar_string("sv_forcesimulating"), "0");
    }

    #[test]
    fn final_message_and_shutdown() {
        let mut m = Mock::default(); let mut s = init_server(&mut m);
        s.game_max_clients = 2; s.changelevel = true;
        let msg = s.build_final_message("bye", true);
        assert_eq!(msg[0], svc_print); assert_eq!(msg[1], PRINT_HIGH as u8);
        assert!(msg.windows(4).any(|w| w == b"bye\n"));
        assert_eq!(*msg.last().unwrap(), 1); // changing bit
        assert_eq!(*msg.iter().nth(msg.len() - 2).unwrap(), svc_changing);
        s.changelevel = false; s.game_max_clients = 1;
        let msg2 = s.build_final_message("bye", true);
        assert_eq!(*msg2.last().unwrap(), 0);
        let msg3 = s.build_final_message("bye", false);
        assert_eq!(*msg3.last().unwrap(), svc_disconnect);
        // отправка дважды только >=connected не-fake
        s.game_max_clients = 3;
        let a = client(ClientState::Spawned); let mut b = client(ClientState::Spawned); b.fakeclient = true;
        let c = client(ClientState::Free);
        s.clients = vec![a, b, c];
        s.sv_final_message(&mut m, "bye", false);
        assert_eq!(m.transmit_count, 2);
        // shutdown неактивен -> no-op false
        let mut m2 = Mock::default(); let mut s2 = ServerMain::new();
        assert!(!s2.sv_shutdown(&mut m2, false)); assert!(m2.events.is_empty());
        // shutdown активен public -> master shutdown (netcfg + 0x62..), purge, deact, state:0
        let mut m3 = Mock { masters_results: vec![true, false], ..Default::default() };
        let mut s3 = init_server(&mut m3);
        s3.initialized = true; s3.has_clients = true; s3.set_cvar_string("public", "1");
        s3.set_cvar_string("maxplayers", "4"); s3.clients = vec![client(ClientState::Spawned)];
        s3.finalmsg = "going down".into();
        assert!(s3.sv_shutdown(&mut m3, false));
        assert!(!s3.initialized); assert!(s3.clients.is_empty()); assert!(!s3.has_clients);
        assert!(m3.events.iter().any(|e| e.contains("masters:[98, 10]")));
        assert!(m3.events.iter().any(|e| e == "seqpurge"));
        assert!(m3.events.iter().any(|e| e == "state:0"));
        assert!(!s3.sv_shutdown(&mut m3, false)); // повторно no-op
    }

    #[test]
    fn info_helpers() {
        let mut s = String::from("0\n");
        assert!(info_set_value_for_key(&mut s, "protocol", "48", 4096));
        assert_eq!(info_value_for_key(&s, "protocol"), "48");
        assert!(info_set_value_for_key(&mut s, "protocol", "49", 4096));
        assert_eq!(info_value_for_key(&s, "protocol"), "49");
        assert!(!info_set_value_for_key(&mut s, "*bad", "x", 4096));
        assert!(!info_set_value_for_key(&mut s, "k;x", "x", 4096));
        assert!(!info_set_value_for_key(&mut s, "k", "a\\b", 4096));
        assert_eq!(info_value_for_key("\\d\\5\\i\\xyz", "i"), "xyz");
        assert_eq!(info_value_for_key("\\d\\5", "missing"), "");
        assert_eq!(c_atoi("12abc"), 12); assert_eq!(c_atoi("abc"), 0); assert_eq!(c_atoi("-3x"), -3);
        assert_eq!(c_atof("0.25z"), 0.25); assert_eq!(c_atof("zzz"), 0.0);
    }

    #[test]
    fn localinfo_and_mask() {
        let mut s = ServerMain::new();
        assert_eq!(s.localinfo.len(), MAX_LOCALINFO);
        assert_eq!(sv_update_mask(16), 15); assert_eq!(sv_update_mask(128), 127);
        s.localinfo[..3].copy_from_slice(b"abc");
        assert_eq!(s.localinfo_string(), "abc");
    }
}
