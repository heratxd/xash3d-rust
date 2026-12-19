//! W2-B064 — port of `xash3d/engine/server/sv_client.c` (3699 lines):
//! server-side client management — connectionless packets, connect handshake,
//! challenge/password gating, userinfo parsing, spawn (`new`/`begin`),
//! resource/model/sound/event/lightstyle/usermsg/deltainfo/baselines
//! signon sequence, per-client `clc_*` message parsing (move/userinfo/delta/
//! stringcmd/resourcelist/cvar replies), drop/disconnect, rcon + redirect,
//! status/info/netinfo/TSource queries, ping/timebase maths and the
//! `ent_*` tool commands.
//!
//! Engine/world effects that live outside this file (game DLL callbacks,
//! BSP trace, delta-format encode/decode, filesystem access, command
//! execution, master-server/game-packet plumbing) are behind the local
//! [`Transport`] / [`EngineHooks`] traits. Types that duplicate
//! `server.h`/`protocol.h`/`netchan.h` are marked `dedup:` for the integrator.

#![forbid(unsafe_code)]

// ---------------------------------------------------------------- constants
// protocol.h / common.h / netchan.h / server.h (dedup: central consts)
pub const PROTOCOL_VERSION: i32 = 48;
pub const MAX_INFO_STRING: usize = 256;
pub const CS_SIZE: usize = 64;
pub const MAX_CHALLENGES: usize = 1024;
pub const MAX_HEARTBEAT: f64 = -99999.0;
pub const MAX_CLIENT_BITS: u32 = 5;
pub const MAX_MODEL_BITS: u32 = 11;
pub const MAX_MODELS: usize = 1 << MAX_MODEL_BITS;
pub const MAX_SOUND_BITS: u32 = 11;
pub const MAX_SOUNDS: usize = 1 << MAX_SOUND_BITS;
pub const MAX_EVENT_BITS: u32 = 10;
pub const MAX_EVENTS: usize = 1 << MAX_EVENT_BITS;
pub const MAX_CUSTOM: usize = 1024;
pub const MAX_USER_MESSAGES: usize = 191;
pub const MAX_LIGHTSTYLES: usize = 256;
pub const MAX_RESOURCES: usize = MAX_MODELS + MAX_SOUNDS + MAX_CUSTOM + MAX_EVENTS;
pub const MULTIPLAYER_BACKUP: usize = 128;
pub const SINGLEPLAYER_BACKUP: usize = 16;
pub const NET_MAX_PAYLOAD: i32 = 80000;
pub const MIN_RATE: i32 = 1000;
pub const MAX_RATE: i32 = 20000;
pub const DEFAULT_RATE: i32 = 9999;
pub const NET_EXT_HUFF: u32 = 1 << 0;
pub const NET_EXT_SPLIT: u32 = 1 << 1;
pub const NET_EXT_SPLITHUFF: u32 = 1 << 2;
pub const NETAPI_REQUEST_PING: i32 = 1;
pub const NETAPI_REQUEST_RULES: i32 = 2;
pub const NETAPI_REQUEST_PLAYERS: i32 = 3;
pub const NETAPI_REQUEST_DETAILS: i32 = 4;

// svc_* (protocol.h subset used by this file)
pub const SVC_DISCONNECT: u8 = 2;
pub const SVC_SETVIEW: u8 = 5;
pub const SVC_PRINT: u8 = 8;
pub const SVC_STUFFTEXT: u8 = 9;
pub const SVC_SETANGLE: u8 = 10;
pub const SVC_SERVERDATA: u8 = 11;
pub const SVC_LIGHTSTYLE: u8 = 12;
pub const SVC_UPDATEUSERINFO: u8 = 13;
pub const SVC_SPAWNBASELINE: u8 = 22;
pub const SVC_SETPAUSE: u8 = 24;
pub const SVC_SOUNDINDEX: u8 = 28;
pub const SVC_MODELINDEX: u8 = 31;
pub const SVC_CDTRACK: u8 = 32;
pub const SVC_EVENTINDEX: u8 = 34;
pub const SVC_WEAPONANIM: u8 = 35;
pub const SVC_USERMESSAGE: u8 = 39;
pub const SVC_RESOURCELIST: u8 = 43;
pub const SVC_DELTAMOVEARS: u8 = 44;

// clc_* (protocol.h)
pub const CLC_BAD: u8 = 0;
pub const CLC_NOP: u8 = 1;
pub const CLC_MOVE: u8 = 2;
pub const CLC_STRINGCMD: u8 = 3;
pub const CLC_DELTA: u8 = 4;
pub const CLC_RESOURCELIST: u8 = 5;
pub const CLC_USERINFO: u8 = 6;
pub const CLC_FILECONSISTENCY: u8 = 7;
pub const CLC_VOICEDATA: u8 = 8;
pub const CLC_REQUESTCVARVALUE: u8 = 9;
pub const CLC_REQUESTCVARVALUE2: u8 = 10;
/// `clc_strings[11]` from the C file.
pub const CLC_STRINGS: [&str; 11] = [
    "clc_bad", "clc_nop", "clc_move", "clc_stringcmd", "clc_delta",
    "clc_resourcelist", "clc_userinfo", "clc_fileconsistency", "clc_voicedata",
    "clc_requestcvarvalue", "clc_requestcvarvalue2",
];

// redirect targets (common.h)
pub const RD_NONE: i32 = 0;
pub const RD_CLIENT: i32 = 1;
pub const RD_PACKET: i32 = 2;
// print levels (common.h)
pub const PRINT_LOW: i32 = 0;
pub const PRINT_CHAT: i32 = 1;
pub const PRINT_CONSOLE: i32 = 2;
pub const PRINT_HIGH: i32 = 3;
// ent flags (const.h subset)
pub const FL_GODMODE: u32 = 1 << 6;
pub const FL_NOTARGET: u32 = 1 << 7;
pub const FL_FROZEN: u32 = 1 << 12;
pub const FL_FAKECLIENT: u32 = 1 << 13;
pub const FL_PROXY: u32 = 1 << 20;
pub const EF_NOINTERP: i32 = 32;
pub const MOVETYPE_WALK: i32 = 3;
pub const MOVETYPE_NOCLIP: i32 = 8;
pub const MOVETYPE_FOLLOW: i32 = 12;
pub const MOVETYPE_PUSHSTEP: i32 = 13;
pub const SOLID_BSP: i32 = 4;
// resourcetype_t (custom.h)
pub type ResType = i32;
pub const T_SOUND: ResType = 0;
pub const T_SKIN: ResType = 1;
pub const T_MODEL: ResType = 2;
pub const T_DECAL: ResType = 3;
pub const T_GENERIC: ResType = 4;
pub const T_EVENTSCRIPT: ResType = 5;
pub const T_WORLD: ResType = 6;

/// User-command names (`ucmds[]` table, without the NULL terminator).
pub const UCMDS: [&str; 21] = [
    "new", "god", "begin", "pause", "noclip", "sendres", "notarget", "baselines",
    "deltainfo", "info", "modellist", "soundlist", "eventlist", "disconnect",
    "usermsgs", "lightstyles", "getresourcelist", "continueloading", "kill",
    "_sv_build_info", "userinfo_disabled_note",
];
/// Entity-tool command names (`enttoolscmds[]` table).
pub const ENTTOOLS_CMDS: [&str; 5] =
    ["ent_list", "ent_info", "ent_fire", "ent_create", "ent_getvars"];

pub type Vec3 = [f32; 3];

// ------------------------------------------------------------------- types
// dedup: netadr_t (net_api.h)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetAddr {
    pub ip: String,
    pub port: i32,
}
impl NetAddr {
    pub fn new(ip: &str, port: i32) -> Self { NetAddr { ip: ip.to_string(), port } }
    pub fn is_local_addr(&self) -> bool {
        self.ip.starts_with("127.") || self.ip == "loopback" || self.ip == "localhost" || self.ip.is_empty()
    }
    pub fn compare_adr(a: &NetAddr, b: &NetAddr) -> bool { a.ip == b.ip && a.port == b.port }
    pub fn compare_base_adr(a: &NetAddr, b: &NetAddr) -> bool { a.ip == b.ip }
    pub fn to_display(&self) -> String {
        if self.ip.is_empty() { "loopback".to_string() } else { format!("{}:{}", self.ip, self.port) }
    }
    pub fn parse(s: &str) -> Option<NetAddr> {
        if s == "loopback" { return Some(NetAddr::default()); }
        let (ip, port) = s.rsplit_once(':')?;
        Some(NetAddr { ip: ip.to_string(), port: q_atoi(port) })
    }
}

/// Client connection state (server.h `client_state_t`, order matters:
/// `cs_connected`/`cs_spawned` compare `>= cs_connected` in the C code).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum ClientState {
    Free = 0,
    Zombie = 1,
    Connected = 2,
    Spawned = 3,
}
impl Default for ClientState { fn default() -> Self { ClientState::Free } }

// dedup: challenge_t (server.h)
#[derive(Clone, Debug)]
pub struct Challenge {
    pub adr: Option<NetAddr>,
    pub challenge: i32,
    pub time: f64,
    pub connected: bool,
}
impl Default for Challenge {
    fn default() -> Self { Challenge { adr: None, challenge: 0, time: 0.0, connected: false } }
}

// dedup: client_frame_t (server.h)
#[derive(Clone, Copy, Debug, Default)]
pub struct ClientFrame {
    pub ping_time: f32,
    pub latency: f32,
    pub senttime: f32,
}

// dedup: usercmd_t (common/usercmd.h)
#[derive(Clone, Copy, Debug, Default)]
pub struct UserCmd {
    pub lerp_msec: i16,
    pub msec: u8,
    pub viewangles: Vec3,
    pub forwardmove: f32,
    pub sidemove: f32,
    pub upmove: f32,
    pub lightlevel: u8,
    pub buttons: u16,
    pub impulse: u8,
    pub weaponselect: u8,
    pub impact_index: i32,
    pub impact_position: Vec3,
}

// dedup: resourcelist_t (protocol.h) — Vec-backed instead of fixed arrays.
#[derive(Clone, Debug, Default)]
pub struct ResourceList {
    pub restype: Vec<ResType>,
    pub resnames: Vec<String>,
}
impl ResourceList {
    pub fn rescount(&self) -> i32 { self.restype.len() as i32 }
}

// dedup: lightstyle_t (server.h)
#[derive(Clone, Debug, Default)]
pub struct Lightstyle { pub pattern: String, pub time: f32 }

// dedup: sv_user_message_t (server.h)
#[derive(Clone, Debug, Default)]
pub struct UserMessage { pub name: String, pub number: u8, pub size: i32 }

// dedup: entvars subset used by this file (physent/const ent fields flattened).
#[derive(Clone, Debug, Default)]
pub struct EntView {
    pub valid: bool,
    pub free: bool,
    pub serialnumber: i32,
    pub classname: String,
    pub targetname: String,
    pub target: String,
    pub globalname: String,
    pub model: String,
    pub message: String,
    pub netname: String,
    pub origin: Vec3,
    pub angles: Vec3,
    pub v_angle: Vec3,
    pub view_ofs: Vec3,
    pub absmin: Vec3,
    pub absmax: Vec3,
    pub size: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub health: f32,
    pub gravity: f32,
    pub movetype: i32,
    pub solid: i32,
    pub flags: u32,
    pub spawnflags: u32,
    pub rendermode: i32,
    pub renderfx: i32,
    pub renderamt: f32,
    pub rendercolor: Vec3,
    pub maxspeed: f32,
    pub effects: i32,
    pub fixangle: i32,
    pub modelindex: i32,
    pub colormap: i32,
    pub frags: f32,
    pub button: i32,
    pub light_level: i32,
    pub animtime: f32,
    pub owner: Option<usize>,
    pub enemy: Option<usize>,
    pub aiment: Option<usize>,
    pub has_private_data: bool,
}
impl EntView {
    pub fn borigin(&self) -> Vec3 {
        [(self.absmin[0] + self.absmax[0]) * 0.5, (self.absmin[1] + self.absmax[1]) * 0.5,
         (self.absmin[2] + self.absmax[2]) * 0.5]
    }
}

// dedup: host redirect state (common.h `rd_*`), String buffer instead of char*.
#[derive(Clone, Debug, Default)]
pub struct Redirect {
    pub target: i32,
    pub buffer: String,
    pub buffersize: usize,
    pub address: NetAddr,
    pub lines: i32,
    pub has_flush: bool,
}

// dedup: cvar bundle read by sv_client.c (sv_main.c defaults noted per field).
#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub maxclients: i32,
    pub max_entities: i32,
    pub protocol_version: i32,
    pub password: String,
    pub rcon_password: String,
    pub hostname: String,
    pub gamefolder: String,
    pub map_name: String,
    pub worldmodel_name: String,
    pub serverinfo: String,
    pub features: i32,
    pub sv_maxpacket: i32,          // sv_maxpacket = 2000
    pub reconnect_limit: f64,       // sv_reconnect_limit = 3
    pub allow_compress: bool,       // sv_allow_compress = 1
    pub allow_split: bool,          // sv_allow_split = 1
    pub allow_download: bool,       // sv_allow_download = 0
    pub allow_fragment: bool,       // sv_allow_fragment = 0
    pub allow_noclip: bool,         // sv_allow_noclip = 1
    pub cheats: bool,               // sv_cheats
    pub pausable: bool,             // pausable = 1
    pub downloadurl: String,        // sv_downloadurl
    pub deathmatch: bool,
    pub teamplay: bool,
    pub coop: bool,
    pub dedicated: bool,
    pub os_char: u8,                // 'w'/'m'/'l' per platform (linux here)
    pub cd_audio_track: u8,
    pub userinfo_penalty_enabled: bool, // sv_userinfo_enable_penalty = 1
    pub userinfo_penalty_time: f64,     // sv_userinfo_penalty_time = 0.3
    pub userinfo_penalty_multiplier: f64, // sv_userinfo_penalty_multiplier = 2
    pub userinfo_penalty_attempts: f64,   // sv_userinfo_penalty_attempts = 4
    pub unlag_samples: i32,             // sv_unlagsamples = 1
    pub enttools_enable: bool,          // sv_enttools_enable = 0
    pub enttools_maxfire: i32,          // sv_enttools_maxfire = 5
}
impl Default for ServerConfig {
    fn default() -> Self {
        ServerConfig {
            maxclients: 1, max_entities: 4096, protocol_version: PROTOCOL_VERSION,
            password: String::new(), rcon_password: String::new(), hostname: "Xash3D".into(),
            gamefolder: "valve".into(), map_name: String::new(), worldmodel_name: String::new(),
            serverinfo: String::new(), features: 0, sv_maxpacket: 2000, reconnect_limit: 3.0,
            allow_compress: true, allow_split: true, allow_download: false, allow_fragment: false,
            allow_noclip: true, cheats: false, pausable: true, downloadurl: String::new(),
            deathmatch: false, teamplay: false, coop: false, dedicated: false, os_char: b'l',
            cd_audio_track: 0, userinfo_penalty_enabled: true, userinfo_penalty_time: 0.3,
            userinfo_penalty_multiplier: 2.0, userinfo_penalty_attempts: 4.0, unlag_samples: 1,
            enttools_enable: false, enttools_maxfire: 5,
        }
    }
}

// dedup: sv_client_t (server.h) — netchan fields flattened, `frames` is a Vec
// (empty == NULL: fake clients / not yet connected).
#[derive(Clone, Debug)]
pub struct SvClient {
    pub state: ClientState,
    pub name: String,
    pub userinfo: String,
    pub physinfo: String,
    pub useragent: String,
    pub userid: i32,
    pub challenge: i32,
    pub edict_num: usize, // 0 == NULL, else edict index (slot+1)
    pub fakeclient: bool,
    pub hltv_proxy: bool,
    pub frames: Vec<ClientFrame>,
    // netchan subset
    pub remote: NetAddr,
    pub qport: i32,
    pub rate: i32,
    pub compress: bool,
    pub split: bool,
    pub splitcompress: bool,
    pub maxpacket: i32,
    pub incoming_acknowledged: i32,
    pub incoming_sequence: i32,
    pub outgoing: BitBuf,
    pub lastmessage: f64,
    pub lastconnect: f64,
    pub lastcmd: UserCmd,
    pub last_cmdtime: f64,
    pub last_movetime: f64,
    pub next_movetime: f64,
    pub delta_sequence: i32,
    pub resources_sent: i32,
    pub resources_count: i32,
    pub hasusrmsgs: bool,
    pub next_messagetime: f64,
    pub next_checkpingtime: f64,
    pub cl_updaterate: f32,
    pub maxpayload: i32,
    pub messagelevel: i32,
    pub local_weapons: bool,
    pub lag_compensation: bool,
    pub modelindex: i32,
    pub ping: i32,
    pub latency: f32,
    pub timebase: f64,
    pub packet_loss: u8,
    pub sendinfo: bool,
    pub authentication_method: i32,
    pub won_id: u64,
    pub auth_id: String,
    pub p_view_entity: Option<usize>,
    pub customization_count: i32,
    pub userinfo_penalty: f64,
    pub userinfo_next_changetime: f64,
    pub userinfo_change_attempts: i32,
}
impl Default for SvClient {
    fn default() -> Self {
        SvClient {
            state: ClientState::Free, name: String::new(), userinfo: String::new(),
            physinfo: String::new(), useragent: String::new(), userid: 0, challenge: 0,
            edict_num: 0, fakeclient: false, hltv_proxy: false, frames: Vec::new(),
            remote: NetAddr::default(), qport: 0, rate: DEFAULT_RATE, compress: false,
            split: false, splitcompress: false, maxpacket: 0, incoming_acknowledged: 0,
            incoming_sequence: 0, outgoing: BitBuf::new(), lastmessage: 0.0, lastconnect: 0.0,
            lastcmd: UserCmd::default(), last_cmdtime: 0.0, last_movetime: 0.0,
            next_movetime: 0.0, delta_sequence: 0, resources_sent: 0, resources_count: 0,
            hasusrmsgs: false, next_messagetime: 0.0, next_checkpingtime: 0.0,
            cl_updaterate: 0.05, maxpayload: 0, messagelevel: 0, local_weapons: false,
            lag_compensation: false, modelindex: 0, ping: 0, latency: 0.0, timebase: 0.0,
            packet_loss: 0, sendinfo: false, authentication_method: 0, won_id: 0,
            auth_id: String::new(), p_view_entity: None, customization_count: 0,
            userinfo_penalty: 0.0, userinfo_next_changetime: 0.0, userinfo_change_attempts: 0,
        }
    }
}

// ------------------------------------------------------------- bit buffer
// dedup: sizebuf_t/BF_* bit stream (common.h). LSB-first bit order.
#[derive(Clone, Debug, Default)]
pub struct BitBuf {
    pub data: Vec<u8>,
    pub bit_pos: usize,
}
impl BitBuf {
    pub fn new() -> Self { BitBuf { data: Vec::new(), bit_pos: 0 } }
    pub fn clear(&mut self) { self.data.clear(); self.bit_pos = 0; }
    pub fn num_bits_written(&self) -> usize { self.bit_pos }
    pub fn num_bytes_written(&self) -> usize { self.data.len() }
    pub fn real_bytes_written(&self) -> usize { (self.bit_pos + 7) / 8 }
    pub fn seek_to_bit(&mut self, pos: usize) { self.bit_pos = pos; }
    pub fn write_bit(&mut self, v: bool) {
        let byte = self.bit_pos / 8;
        if byte >= self.data.len() { self.data.push(0); }
        let mask = 1u8 << (self.bit_pos % 8);
        if v { self.data[byte] |= mask; } else { self.data[byte] &= !mask; }
        self.bit_pos += 1;
    }
    pub fn write_bits(&mut self, value: u32, bits: u32) {
        for i in 0..bits { self.write_bit((value >> i) & 1 != 0); }
    }
    pub fn write_ubits(&mut self, value: u32, bits: u32) { self.write_bits(value, bits); }
    pub fn write_byte(&mut self, v: u8) { self.write_bits(v as u32, 8); }
    pub fn write_word(&mut self, v: u16) { self.write_bits(v as u32, 16); }
    pub fn write_short(&mut self, v: i16) { self.write_bits(v as u16 as u32, 16); }
    pub fn write_long(&mut self, v: i32) { self.write_bits(v as u32, 32); }
    pub fn write_float(&mut self, v: f32) { self.write_bits(v.to_bits(), 32); }
    pub fn write_one_bit(&mut self, v: bool) { self.write_bit(v); }
    pub fn write_string(&mut self, s: &str) {
        for b in s.bytes() { self.write_byte(b); }
        self.write_byte(0);
    }
    pub fn write_bit_angle(&mut self, angle: f32, bits: u32) {
        // BF_WriteBitAngle: quantize 360 degrees into 2^bits steps.
        let scale = (1u32 << bits) as f32 / 360.0;
        let v = ((angle * scale) as i64 & ((1i64 << bits) - 1)) as u32;
        self.write_bits(v, bits);
    }
    pub fn append_bits_from(&mut self, other: &BitBuf, num_bits: usize) {
        for i in 0..num_bits { self.write_bit(other.bit_at(i)); }
    }
    fn bit_at(&self, pos: usize) -> bool {
        let byte = pos / 8;
        byte < self.data.len() && (self.data[byte] >> (pos % 8)) & 1 != 0
    }
}

#[derive(Clone, Debug, Default)]
pub struct BitReader {
    pub data: Vec<u8>,
    pub bit_pos: usize,
    pub overflow: bool,
}
impl BitReader {
    pub fn new(data: Vec<u8>) -> Self { BitReader { data, bit_pos: 0, overflow: false } }
    pub fn from_slice(data: &[u8]) -> Self { BitReader::new(data.to_vec()) }
    pub fn num_bits_left(&self) -> i64 { self.data.len() as i64 * 8 - self.bit_pos as i64 }
    pub fn real_bytes_read(&self) -> usize { (self.bit_pos + 7) / 8 }
    pub fn check_overflow(&self) -> bool { self.overflow }
    pub fn read_bits(&mut self, bits: u32) -> u32 {
        let mut v: u32 = 0;
        for i in 0..bits {
            let byte = self.bit_pos / 8;
            if byte >= self.data.len() { self.overflow = true; }
            else if (self.data[byte] >> (self.bit_pos % 8)) & 1 != 0 { v |= 1 << i; }
            self.bit_pos += 1;
        }
        v
    }
    pub fn read_byte(&mut self) -> u8 { self.read_bits(8) as u8 }
    pub fn read_word(&mut self) -> u16 { self.read_bits(16) as u16 }
    pub fn read_long(&mut self) -> i32 { self.read_bits(32) as i32 }
    pub fn read_string(&mut self) -> String {
        let mut s = Vec::new();
        loop {
            if self.bit_pos / 8 >= self.data.len() { self.overflow = true; break; }
            let b = self.read_byte();
            if b == 0 { break; }
            s.push(b);
        }
        String::from_utf8_lossy(&s).into_owned()
    }
    pub fn read_string_line(&mut self) -> String {
        let mut s = Vec::new();
        loop {
            if self.bit_pos / 8 >= self.data.len() { break; }
            let b = self.read_byte();
            if b == b'\n' || b == 0 { break; }
            s.push(b);
        }
        String::from_utf8_lossy(&s).into_owned()
    }
}

// CRC32_BlockSequence (common/crclib.c) — 60-byte cap, appends 4 bytes taken
// from the CRC table bytes at offset (sequence % 0x3FC), returns low byte.
const fn make_crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; k += 1; }
        t[i] = c;
        i += 1;
    }
    t
}
pub const CRC32_TABLE: [u32; 256] = make_crc_table();
pub fn crc32_block_sequence(data: &[u8], sequence: i32) -> u8 {
    let seq = sequence.unsigned_abs() as usize;
    let off = seq % 0x3FC;
    let mut table_bytes = [0u8; 1024];
    for (i, v) in CRC32_TABLE.iter().enumerate() {
        table_bytes[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    }
    let len = data.len().min(60);
    let mut buf: Vec<u8> = Vec::with_capacity(len + 4);
    buf.extend_from_slice(&data[..len]);
    buf.extend_from_slice(&table_bytes[off..off + 4]);
    let mut crc: u32 = 0xFFFF_FFFF;
    for b in &buf { crc = CRC32_TABLE[((crc ^ *b as u32) & 0xFF) as usize] ^ (crc >> 8); }
    (crc ^ 0xFFFF_FFFF) as u8
}

// -------------------------------------------------------------- pure utils
pub fn q_atoi(s: &str) -> i32 {
    let mut chars = s.chars().peekable();
    while matches!(chars.peek(), Some(c) if c.is_whitespace()) { chars.next(); }
    let mut neg = false;
    if matches!(chars.peek(), Some('-') | Some('+')) { neg = chars.next() == Some('-'); }
    let mut v: i64 = 0;
    let mut any = false;
    for c in chars {
        if let Some(d) = c.to_digit(10) { v = v * 10 + d as i64; any = true; } else { break; }
    }
    if !any { return 0; }
    (if neg { -v } else { v }) as i32
}
pub fn q_atof(s: &str) -> f64 {
    let mut end = 0usize;
    for (i, c) in s.char_indices() {
        if c.is_ascii_digit() || c == '.' || c == '-' || c == '+' || c == 'e' || c == 'E' { end = i + c.len_utf8(); }
        else { break; }
    }
    if end == 0 { return 0.0; }
    s[..end].parse::<f64>().unwrap_or(0.0)
}
/// C `bound(low,num,high)` macro: `min(max(num,high),low)` semantics.
pub fn bound_i32(low: i32, num: i32, high: i32) -> i32 {
    let t = if num > high { high } else { num };
    if t < low { low } else { t }
}
pub fn bound_f32(low: f32, num: f32, high: f32) -> f32 {
    let t = if num > high { high } else { num };
    if t < low { low } else { t }
}
pub fn trim_space(s: &str) -> String { s.trim().to_string() }
fn is_digit_str(s: &str) -> bool { s.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) }
fn eq_ci(a: &str, b: &str) -> bool { a.eq_ignore_ascii_case(b) }
fn trunc_info(s: &str) -> String { s.chars().take(MAX_INFO_STRING - 1).collect() }

/// `Q_stricmpext`: case-insensitive, `?`=any single, `*`=star (recursive),
/// `\` escapes the next char. Note the C quirk: returns true when the
/// *pattern* is exhausted even if text remains.
pub fn str_icmp_ext(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    fn go(p: &[char], t: &[char]) -> bool {
        let mut pi = 0usize; let mut ti = 0usize;
        while pi < p.len() {
            match p[pi] {
                '?' => { if ti >= t.len() { return false; } ti += 1; }
                '\\' => {
                    pi += 1;
                    if pi >= p.len() || ti >= t.len() || !p[pi].eq_ignore_ascii_case(&t[ti]) { return false; }
                    ti += 1;
                }
                '*' => return go(&p[pi + 1..], &t[ti.saturating_sub(0)..]) || (ti < t.len() && go(p, &t[ti..])),
                c => {
                    if ti >= t.len() || !c.eq_ignore_ascii_case(&t[ti]) { return false; }
                    ti += 1;
                }
            }
            pi += 1;
        }
        true
    }
    go(&p, &t)
}

/// `Cmd_TokenizeString` approximation: whitespace splitting, `"..."` quoted.
pub fn cmd_tokenize(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut has = false;
    for c in s.chars() {
        match c {
            '"' => { quoted = !quoted; has = true; }
            c if c.is_whitespace() && !quoted => {
                if has || !cur.is_empty() { out.push(std::mem::take(&mut cur)); has = false; }
            }
            c => { cur.push(c); has = true; }
        }
    }
    if has || !cur.is_empty() { out.push(cur); }
    out
}
pub fn cmd_arg(args: &[String], i: usize) -> String { args.get(i).cloned().unwrap_or_default() }

fn info_pairs(info: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let parts: Vec<&str> = info.split('\\').collect();
    let mut i = 1usize; // element 0 is before the leading backslash
    while i + 1 < parts.len() + 1 && i < parts.len() {
        let k = parts[i];
        let v = if i + 1 < parts.len() { parts[i + 1] } else { "" };
        if !k.is_empty() { pairs.push((k.to_string(), v.to_string())); }
        i += 2;
    }
    pairs
}
fn info_serialize(pairs: &[(String, String)], max_size: usize) -> String {
    let mut s = String::new();
    for (k, v) in pairs { s.push('\\'); s.push_str(k); s.push('\\'); s.push_str(v); }
    if max_size > 0 { s.chars().take(max_size - 1).collect() } else { s }
}
pub fn info_value_for_key(info: &str, key: &str) -> String {
    for (k, v) in info_pairs(info) { if k == key { return v; } }
    String::new()
}
pub fn info_set_value_for_key(info: &mut String, key: &str, value: &str) {
    info_set_value_for_key_sized(info, key, value, MAX_INFO_STRING);
}
pub fn info_set_value_for_key_sized(info: &mut String, key: &str, value: &str, size: usize) {
    let mut pairs = info_pairs(info);
    let mut found = false;
    for (k, v) in pairs.iter_mut() {
        if k == key { *v = value.to_string(); found = true; break; }
    }
    if !found { pairs.push((key.to_string(), value.to_string())); }
    *info = info_serialize(&pairs, size);
}
pub fn info_remove_key(info: &mut String, key: &str) {
    let pairs: Vec<(String, String)> = info_pairs(info).into_iter().filter(|(k, _)| k != key).collect();
    *info = info_serialize(&pairs, MAX_INFO_STRING);
}
pub fn info_remove_prefixed_keys(info: &mut String, prefix: char) {
    let pairs: Vec<(String, String)> = info_pairs(info).into_iter()
        .filter(|(k, _)| !k.starts_with(prefix)).collect();
    *info = info_serialize(&pairs, MAX_INFO_STRING);
}
/// `COM_EscapeCommand` approximation used by rcon forwarding.
pub fn escape_command(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c == '"' || c == '\\' { out.push('\\'); }
        out.push(c);
    }
    out
}
fn deg2rad(d: f32) -> f32 { d * std::f32::consts::PI / 180.0 }
fn vec_len(v: Vec3) -> f32 { (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() }
fn dot(a: Vec3, b: Vec3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }

// ------------------------------------------------------------------- traits
// dedup: netchan / NET_* transport surface used by this file.
pub trait Transport {
    fn out_of_band_print(&mut self, from: &NetAddr, msg: &str);
    fn out_of_band(&mut self, _from: &NetAddr, _data: &[u8]) {}
    fn send_packet(&mut self, _from: &NetAddr, _data: &[u8]) {}
    fn is_local(&self, adr: &NetAddr) -> bool { adr.is_local_addr() }
    fn compare_adr(&self, a: &NetAddr, b: &NetAddr) -> bool { NetAddr::compare_adr(a, b) }
    fn compare_base_adr(&self, a: &NetAddr, b: &NetAddr) -> bool { NetAddr::compare_base_adr(a, b) }
    fn adr_to_string(&self, adr: &NetAddr) -> String { adr.to_display() }
    /// `SV_CheckIP` (ban list, sv_main.c).
    fn is_banned(&self, _adr: &NetAddr) -> bool { false }
    fn process_user_agent(&mut self, _from: &NetAddr, _agent: &str) -> bool { true }
    /// `NET_StringToAdr`.
    fn string_to_adr(&self, s: &str) -> Option<NetAddr> { NetAddr::parse(s) }
    /// `SV_AddToMaster` ('s' connectionless command) — sv_main.c.
    fn add_to_master(&mut self, _from: &NetAddr, _line: &str) {}
}

#[derive(Clone, Debug)]
pub struct TraceRes { pub ent: Option<usize>, pub endpos: Vec3 }

// dedup: svgame.dllFuncs / physFuncs + FS/Mod/SV_* world surface used here.
pub trait EngineHooks {
    // game DLL callbacks -------------------------------------------------
    /// `pfnClientConnect` → (accepted, reject-reason-string).
    fn client_connect(&mut self, _ent: usize, _name: &str, _addr: &str, _userinfo: &mut String) -> (bool, String) { (true, String::new()) }
    fn client_disconnect(&mut self, _ent: usize) {}
    fn client_put_in_server(&mut self, _ent: usize) {}
    fn client_userinfo_changed(&mut self, _ent: usize, _userinfo: &str) {}
    fn client_kill(&mut self, _ent: usize) {}
    fn client_command(&mut self, _ent: usize, _args: &[String]) {}
    /// `pfnConnectionlessPacket` → Some(reply bytes) if handled.
    fn connectionless_packet(&mut self, _from: &NetAddr, _line: &str, _args: &[String]) -> Option<Vec<u8>> { None }
    fn cvar_value(&mut self, _ent: usize, _value: &str) {}
    fn cvar_value2(&mut self, _ent: usize, _id: i32, _name: &str, _value: &str) {}
    /// `pfnKeyValue` → handled?
    fn key_value(&mut self, _ent: usize, _classname: &str, _key: &str, _value: &str) -> bool { false }
    fn touch(&mut self, _ent: usize, _other: usize) {}
    fn pfn_use(&mut self, _ent: usize, _other: usize) {}
    fn spawn_ent(&mut self, _ent: usize) {}
    fn think_ent(&mut self, _ent: usize) {}
    fn on_free_ent_private_data(&mut self, _ent: usize) {}
    fn get_game_description(&mut self) -> String { String::new() }
    // world / FS / model -------------------------------------------------
    fn file_exists(&mut self, _path: &str, _search: bool) -> bool { false }
    fn load_file(&mut self, _name: &str) -> Option<String> { None }
    fn set_model(&mut self, _ent: usize, _path: &str) {}
    fn model_index(&mut self, _path: &str) -> i32 { 0 }
    fn register_model(&mut self, _path: &str, _index: i32) {}
    fn model_index_of_ent(&mut self, _ent: usize) -> i32 { 0 }
    fn link_edict(&mut self, _ent: usize, _awake: bool) {}
    fn drop_to_floor(&mut self, _ent: usize) {}
    fn alloc_private_data(&mut self, _kind: i32, _classname: &str) -> Option<usize> { None }
    fn alloc_edict(&mut self) -> Option<usize> { None }
    fn free_edict(&mut self, _ent: usize) {}
    fn has_create_entity(&mut self) -> bool { false }
    /// `physFuncs.SV_CreateEntity` → 0 ok, -1 fail (C convention).
    fn create_entity(&mut self, _ent: usize, _classname: &str) -> i32 { -1 }
    fn has_create_restore(&mut self) -> bool { false }
    fn create_entities_in_restore_list(&mut self, _classname: &str) -> Option<usize> { None }
    // console / host -----------------------------------------------------
    fn execute_string(&mut self, _cmd: &str) {}
    fn broadcast_printf(&mut self, _level: i32, _msg: &str) {}
    fn info_print(&mut self, _info: &str) {}
    fn host_msg(&mut self, _msg: &str) {}
    fn log(&mut self, _msg: &str) {}
    fn restart_ambient_sounds(&mut self) {}
    fn restart_decals(&mut self) {}
    fn restart_static_ents(&mut self) {}
    fn is_in_game(&mut self) -> bool { true }
    fn credits_active(&mut self) -> bool { false }
    fn build_info(&mut self) -> String {
        "Server running Xash3D FWGS unknown (build 0-unknown, unknown-unknown)\n".to_string()
    }
    fn angle_vectors(&mut self, angles: Vec3) -> Vec3 {
        let (p, y) = (deg2rad(angles[0]), deg2rad(angles[1]));
        [p.cos() * y.cos(), p.cos() * y.sin(), -p.sin()]
    }
    // engine-bound wire formats: integrator MUST override (see SUMMARY NEEDS)
    fn trace_move(&mut self, _from: Vec3, _to: Vec3, _ignore: usize) -> TraceRes {
        todo!("SV_Move trace (world BSP) — integrator wires engine trace")
    }
    fn read_delta_usercmd(&mut self, _reader: &mut BitReader, from: &UserCmd, _to: &mut UserCmd) {
        let _ = from;
        todo!("MSG_ReadDeltaUsercmd (net_encode) — integrator wires delta decode")
    }
    fn run_cmd(&mut self, _slot: usize, _cmd: &UserCmd, _seq: i32) {}
    fn write_delta_movevars(&mut self, _buf: &mut BitBuf) {
        todo!("MSG_WriteDeltaMovevars (net_encode) — integrator wires delta encode")
    }
    fn write_delta_entity(&mut self, _buf: &mut BitBuf, _base: i32, _is_player: bool, _time: f64) {
        todo!("MSG_WriteDeltaEntity (net_encode) — integrator wires delta encode")
    }
    fn write_table_field(&mut self, _buf: &mut BitBuf, _table: i32, _field: i32) {
        todo!("Delta_WriteTableField (delta) — integrator wires delta tables")
    }
    fn delta_num_tables(&mut self) -> i32 { 0 }
    fn delta_table_num_fields(&mut self, _table: i32) -> i32 { 0 }
    fn send_resources(&mut self, _msg: &mut BitBuf) {}
    fn create_fragments(&mut self, _slot: usize, _msg: &BitBuf) {}
    fn frag_send(&mut self, _slot: usize) {}
    fn create_file_fragments(&mut self, _slot: usize, _filename: &str) {}
}

// ------------------------------------------------------------ pure helpers
/// `SV_CalcPing` over a frames ring (pure; C reads `cl->frames/netchan`).
pub fn sv_calc_ping(frames: &[ClientFrame], incoming_acknowledged: i32, backup: usize, fakeclient: bool) -> i32 {
    if fakeclient || frames.is_empty() || backup == 0 { return 0; }
    let mask = backup as i32 - 1;
    let back: i32 = if backup as i32 <= 31 {
        let b = backup as i32 / 2;
        if b <= 0 { return 0; }
        b
    } else { 16 };
    let mut ping = 0f32;
    let mut count = 0i32;
    for i in 0..back {
        let idx = ((incoming_acknowledged - (i + 1)) & mask) as usize;
        let f = frames[idx % frames.len()];
        if f.ping_time > 0.0 { ping += f.ping_time; count += 1; }
    }
    if count == 0 { 0 } else { ((ping / count as f32) * 1000.0) as i32 }
}

/// `SV_CalcClientTime` (pure).
pub fn sv_calc_client_time(frames: &[ClientFrame], incoming_acknowledged: i32, backup: usize, unlagsamples: i32) -> f32 {
    if frames.is_empty() || backup == 0 { return 0.0; }
    let mask = backup as i32 - 1;
    let cap = (backup as i32).min(16);
    let backtrack = unlagsamples.max(1).min(cap);
    if backtrack <= 0 { return 0.0; }
    let at = |i: i32| frames[((incoming_acknowledged - i) & mask) as usize % frames.len()];
    let mut ping = 0f32;
    let mut count = 0i32;
    for i in 0..backtrack {
        let f = at(i);
        if f.ping_time <= 0.0 { continue; }
        ping += f.ping_time; count += 1;
    }
    if count == 0 { return 0.0; }
    let mut minping = 9999.0f32;
    let mut maxping = -9999.0f32;
    ping /= count as f32;
    for i in 0..(backup as i32).min(4) {
        let f = at(i);
        if f.ping_time <= 0.0 { continue; }
        if f.ping_time < minping { minping = f.ping_time; }
        if f.ping_time > maxping { maxping = f.ping_time; }
    }
    if maxping < minping || (maxping - minping).abs() <= 0.2 { ping } else { 0.0 }
}

/// `SV_EstablishTimeBase` maths (pure): returns the new `cl->timebase`.
pub fn sv_establish_time_base(sv_time: f64, frametime: f64, lastcmd_msec: u8,
                              cmds: &[UserCmd], dropped: i32, numbackup: i32, newcmds: i32) -> f64 {
    let mut runcmd_time = 0.0f64;
    let mut cmdnum = dropped;
    let mut n = newcmds;
    if dropped < 24 {
        if dropped > numbackup {
            cmdnum = dropped - (dropped - numbackup);
            runcmd_time = lastcmd_msec as f64 * (dropped - numbackup) as f64 / 1000.0;
        }
        while cmdnum > 0 {
            let idx = (cmdnum - 1 + n) as usize;
            if idx < cmds.len() { runcmd_time += cmds[idx].msec as f64 / 1000.0; }
            cmdnum -= 1;
        }
    }
    while n > 0 {
        let idx = (n - 1) as usize;
        if idx < cmds.len() { runcmd_time += cmds[idx].msec as f64 / 1000.0; }
        n -= 1;
    }
    sv_time + frametime - runcmd_time
}

/// `SV_FullClientUpdate` wire build (pure over the client snapshot).
pub fn sv_full_client_update_build(cl: &SvClient, slot: usize, msg: &mut BitBuf) {
    msg.write_byte(SVC_UPDATEUSERINFO);
    msg.write_ubits(slot as u32, MAX_CLIENT_BITS);
    if !cl.name.is_empty() {
        msg.write_one_bit(true);
        let mut info = cl.userinfo.clone();
        info_remove_prefixed_keys(&mut info, '_');
        msg.write_string(&info);
    } else {
        msg.write_one_bit(false);
    }
}

/// `SV_IsPlayerIndex`.
pub fn sv_is_player_index(idx: i32, maxclients: i32) -> bool { idx > 0 && idx <= maxclients }

// ------------------------------------------------------------------- server
// dedup: server_state_t + sv_t + host subset (server.h/common.h).
pub struct Server {
    pub cfg: ServerConfig,
    pub clients: Vec<SvClient>,
    pub challenges: Vec<Challenge>,
    pub ents: Vec<EntView>,
    pub num_entities: i32,
    pub baselines: Vec<i32>,
    pub current_player: Option<usize>,
    pub current_player_num: i32,
    pub next_userid: i32, // g_userid, starts at 1
    pub initialized: bool,
    pub spawncount: i32,
    pub last_heartbeat: f64,
    pub state_active: bool, // sv.state == ss_active
    pub paused: bool,
    pub background: bool,
    pub loadgame: bool,
    pub changelevel: bool,
    pub time: f64,
    pub realtime: f64,
    pub frametime: f64,
    pub checksum: i32,
    pub viewentity: i32,
    pub reslist: ResourceList,
    pub resourcelistcache: bool,
    pub model_precache: Vec<String>,
    pub sound_precache: Vec<String>,
    pub event_precache: Vec<String>,
    pub files_precache: Vec<String>,
    pub lightstyles: Vec<Lightstyle>,
    pub user_messages: Vec<UserMessage>,
    pub reliable_datagram: BitBuf,
    pub multicast_datagram: BitBuf,
    pub signon: BitBuf,
    pub redirect: Redirect,
    pub update_backup: usize,
    pub net_drop: i32,
    rng_state: u64,
}

impl Server {
    pub fn new(cfg: ServerConfig) -> Self {
        let n = cfg.maxclients.max(0) as usize;
        let mut ents = vec![EntView::default(); n + 1];
        if !ents.is_empty() { ents[0].valid = true; }
        for e in ents.iter_mut().skip(1) { e.valid = true; }
        let mut baselines = vec![0i32; n + 1];
        if !baselines.is_empty() { baselines[0] = 0; }
        Server {
            cfg, clients: vec![SvClient::default(); n],
            challenges: vec![Challenge::default(); MAX_CHALLENGES],
            num_entities: (n + 1) as i32, baselines, ents,
            current_player: None, current_player_num: 0, next_userid: 1,
            initialized: false, spawncount: 0, last_heartbeat: 0.0, state_active: false,
            paused: false, background: false, loadgame: false, changelevel: false,
            time: 0.0, realtime: 0.0, frametime: 0.0, checksum: 0, viewentity: 0,
            reslist: ResourceList::default(), resourcelistcache: false,
            model_precache: Vec::new(), sound_precache: Vec::new(), event_precache: Vec::new(),
            files_precache: Vec::new(), lightstyles: Vec::new(), user_messages: Vec::new(),
            reliable_datagram: BitBuf::new(), multicast_datagram: BitBuf::new(),
            signon: BitBuf::new(), redirect: Redirect::default(),
            update_backup: MULTIPLAYER_BACKUP, net_drop: 0, rng_state: 0x9E37_79B9_7F4A_7C15,
        }
    }
    fn maxclients(&self) -> usize { self.cfg.maxclients.max(0) as usize }
    fn backup_mask(&self) -> i32 { self.update_backup as i32 - 1 }
    fn next_rand(&mut self) -> u64 {
        // xorshift64stand-in for rand() (integrator may swap for engine rand).
        let mut x = self.rng_state;
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        self.rng_state = x;
        x
    }
    fn alloc_userid(&mut self) -> i32 { let id = self.next_userid; self.next_userid += 1; id }
    fn ensure_ent(&mut self, idx: usize) {
        if idx >= self.ents.len() { self.ents.resize(idx + 1, EntView::default()); }
        if idx >= self.baselines.len() { self.baselines.resize(idx + 1, 0); }
        if idx + 1 > self.num_entities as usize { self.num_entities = (idx + 1) as i32; }
    }
    pub fn ent_valid(&self, idx: usize) -> bool {
        idx < self.ents.len() && self.ents[idx].valid && !self.ents[idx].free
    }
    fn set_current(&mut self, slot: usize) {
        self.current_player = Some(slot);
        self.current_player_num = slot as i32;
    }
    /// `SV_ClientPrintf`: svc_print + level + string into the client channel.
    pub fn sv_client_printf(&mut self, slot: usize, level: i32, msg: &str) {
        if slot >= self.clients.len() { return; }
        let c = &mut self.clients[slot];
        c.outgoing.write_byte(SVC_PRINT);
        c.outgoing.write_byte(level as u8);
        c.outgoing.write_string(msg);
    }
    fn stufftext(&mut self, slot: usize, cmd: &str) {
        if slot >= self.clients.len() { return; }
        let c = &mut self.clients[slot];
        c.outgoing.write_byte(SVC_STUFFTEXT);
        c.outgoing.write_string(cmd);
    }
    fn cl_out(&mut self, slot: usize) -> &mut BitBuf { &mut self.clients[slot].outgoing }

    // ---------------------------------------------------------- challenge
    /// `SV_GetChallenge`. Returns the challenge number sent to `from`.
    pub fn sv_get_challenge(&mut self, from: &NetAddr, transport: &mut dyn Transport) -> i32 {
        let mut oldest = 0usize;
        let mut oldest_time = f64::MAX;
        let mut found: Option<usize> = None;
        for i in 0..MAX_CHALLENGES {
            let ch = &self.challenges[i];
            if !ch.connected {
                if let Some(adr) = &ch.adr {
                    if transport.compare_adr(from, adr) { found = Some(i); break; }
                }
            }
            if ch.time < oldest_time { oldest_time = ch.time; oldest = i; }
        }
        let idx = match found {
            Some(i) => i,
            None => {
                let r1 = self.next_rand();
                let r2 = self.next_rand();
                let ch = &mut self.challenges[oldest];
                ch.challenge = (((r1 as u32) << 16) ^ r2 as u32) as i32;
                ch.adr = Some(from.clone());
                ch.time = self.realtime;
                ch.connected = false;
                oldest
            }
        };
        let value = self.challenges[idx].challenge;
        transport.out_of_band_print(from, &format!("challenge {}", value));
        value
    }

    // ------------------------------------------------------------- connect
    /// `SV_DirectConnect` — `args` are the tokenized connectionless args
    /// (argv[1]=version 2=qport 3=challenge 4=userinfo 5=extensions 6=useragent).
    pub fn sv_direct_connect(&mut self, from: &NetAddr, args: &[String],
                             transport: &mut dyn Transport, hooks: &mut dyn EngineHooks) {
        let errorpacket = if args.len() > 6 { "errormsg" } else { "print" };
        if !self.initialized {
            transport.out_of_band_print(from, &format!("{}\nServer not running any map!\n", errorpacket));
            transport.out_of_band_print(from, "disconnect\n");
            return;
        }
        let version = q_atoi(&cmd_arg(args, 1));
        if version != self.cfg.protocol_version {
            transport.out_of_band_print(from, &format!("print\nServer uses protocol version {}.\n", self.cfg.protocol_version));
            transport.out_of_band_print(from, &format!("errormsg\nServer uses protocol version {}.\n", self.cfg.protocol_version));
            hooks.log(&format!("SV_DirectConnect: rejected connect from version {}", version));
            transport.out_of_band_print(from, "disconnect\n");
            return;
        }
        if !transport.process_user_agent(from, &cmd_arg(args, 6)) {
            transport.out_of_band_print(from, "disconnect\n");
            return;
        }
        let qport = q_atoi(&cmd_arg(args, 2));
        let challenge = q_atoi(&cmd_arg(args, 3));
        let mut userinfo = trunc_info(&cmd_arg(args, 4));
        let requested_extensions = q_atoi(&cmd_arg(args, 5)) as u32;
        let maxc = self.maxclients();

        // quick reject: same base address + qport/port, too-soon reconnect
        for cl in self.clients.iter().take(maxc) {
            if cl.state == ClientState::Free || cl.state == ClientState::Zombie { continue; }
            if transport.compare_base_adr(from, &cl.remote)
                && (cl.qport == qport || from.port == cl.remote.port) {
                if !transport.is_local(from) && (self.realtime - cl.lastconnect) < self.cfg.reconnect_limit {
                    hooks.log(&format!("{}:reconnect rejected : too soon", transport.adr_to_string(from)));
                    transport.out_of_band_print(from, "disconnect\n");
                    return;
                }
                break;
            }
        }

        if !transport.is_local(from) {
            let mut valid: Option<usize> = None;
            for i in 0..MAX_CHALLENGES {
                let ch = &self.challenges[i];
                if let Some(adr) = &ch.adr {
                    if transport.compare_adr(from, adr) && challenge == ch.challenge { valid = Some(i); break; }
                }
            }
            let idx = match valid {
                Some(i) => i,
                None => {
                    transport.out_of_band_print(from, &format!("{}\nNo or bad challenge for address.\n", errorpacket));
                    transport.out_of_band_print(from, "disconnect\n");
                    return;
                }
            };
            hooks.log(&format!("Client {} connecting with challenge {:x}", idx, challenge));
            self.challenges[idx].connected = true;
            let pw = self.cfg.password.clone();
            if !pw.is_empty() && !eq_ci(&pw, "none")
                && !eq_ci(&pw, &info_value_for_key(&userinfo, "password")) {
                transport.out_of_band_print(from, &format!("{}\nInvalid server password.\n", errorpacket));
                transport.out_of_band_print(from, "disconnect\n");
                return;
            }
        }

        let ip_str = transport.adr_to_string(from);
        info_set_value_for_key(&mut userinfo, "ip", &ip_str);

        // reuse slot for this ip+qport/port, else first free slot
        let mut slot: Option<usize> = None;
        for (i, cl) in self.clients.iter().take(maxc).enumerate() {
            if cl.state == ClientState::Free || cl.state == ClientState::Zombie { continue; }
            if transport.compare_base_adr(from, &cl.remote)
                && (cl.qport == qport || from.port == cl.remote.port) {
                hooks.log(&format!("{}:reconnect", ip_str));
                slot = Some(i);
                break;
            }
        }
        if slot.is_none() {
            for (i, cl) in self.clients.iter().take(maxc).enumerate() {
                if cl.state == ClientState::Free { slot = Some(i); break; }
            }
        }
        let slot = match slot {
            Some(s) => s,
            None => {
                transport.out_of_band_print(from, &format!("{}\nServer is full.\n", errorpacket));
                hooks.log("SV_DirectConnect: rejected a connection.");
                transport.out_of_band_print(from, "disconnect\n");
                return;
            }
        };

        // gotnewcl: the only place a client is initialized
        let single = self.cfg.maxclients == 1;
        let saved_phys = if single { self.clients[slot].physinfo.clone() } else { String::new() };
        self.clients[slot] = SvClient::default();
        if single { self.clients[slot].physinfo = saved_phys; }

        let useragent = trunc_info(&cmd_arg(args, 6));
        let auth_id = info_value_for_key(&useragent, "i");
        {
            let cl = &mut self.clients[slot];
            cl.useragent = useragent;
            if !auth_id.is_empty() {
                let hex: String = auth_id.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
                cl.won_id = u64::from_str_radix(&hex, 16).unwrap_or(0);
            }
            cl.auth_id = auth_id;
        }
        self.set_current(slot);
        let edict_num = slot + 1;
        self.ensure_ent(edict_num);
        let userid = self.alloc_userid();
        let backup = self.update_backup;
        let rt = self.realtime;
        {
            let cl = &mut self.clients[slot];
            cl.edict_num = edict_num;
            cl.challenge = challenge;
            cl.frames = vec![ClientFrame::default(); backup];
            cl.userid = userid;
            cl.authentication_method = 2;
            cl.remote = from.clone();
            cl.qport = qport;
        }
        let mut extensions: u32 = 0;
        if self.cfg.allow_compress && requested_extensions & NET_EXT_HUFF != 0 {
            extensions |= NET_EXT_HUFF;
            self.clients[slot].compress = true;
        }
        if self.cfg.allow_split && requested_extensions & NET_EXT_SPLIT != 0 {
            let mut maxpacket = q_atoi(&info_value_for_key(&userinfo, "cl_maxpacket"));
            extensions |= NET_EXT_SPLIT;
            self.clients[slot].split = true;
            if maxpacket < 100 || maxpacket >= NET_MAX_PAYLOAD / 2 { maxpacket = 1400; }
            if maxpacket > self.cfg.sv_maxpacket { maxpacket = self.cfg.sv_maxpacket; }
            self.clients[slot].maxpacket = maxpacket;
            if self.cfg.allow_compress && self.cfg.allow_split
                && requested_extensions & NET_EXT_HUFF == 0
                && requested_extensions & NET_EXT_SPLITHUFF != 0 {
                self.clients[slot].splitcompress = true;
                extensions |= NET_EXT_SPLITHUFF;
            }
        }
        self.clients[slot].cl_updaterate = 0.05;
        self.sv_userinfo_changed(slot, &userinfo, hooks);
        transport.out_of_band_print(from, &format!("client_connect {}\n", extensions));
        let name_ui = info_value_for_key(&userinfo, "name");
        let id_str = self.sv_get_client_id_string(Some(slot), transport);
        hooks.log(&format!("\"{}<{}><{}><>\" connected, address \"{}\"", name_ui, userid, id_str, ip_str));
        {
            let cl = &mut self.clients[slot];
            cl.state = ClientState::Connected;
            cl.lastmessage = rt;
            cl.lastconnect = rt;
            cl.delta_sequence = -1;
            cl.resources_sent = 1;
            cl.hasusrmsgs = false;
            cl.next_messagetime = rt + cl.cl_updaterate as f64;
        }
        let count = self.clients.iter().take(maxc).filter(|c| c.state >= ClientState::Connected).count() as i32;
        if count == 1 || count == self.cfg.maxclients { self.last_heartbeat = MAX_HEARTBEAT; }
    }

    /// `SV_DisconnectClient` (gameDLL ClientDisconnect + modelindex=0).
    pub fn sv_disconnect_client(&mut self, ent_num: usize, hooks: &mut dyn EngineHooks) {
        if ent_num == 0 { return; }
        hooks.client_disconnect(ent_num);
        self.ensure_ent(ent_num);
        self.ents[ent_num].modelindex = 0;
    }

    /// `SV_FakeConnect`: game-module (bot) connect. Returns edict number.
    pub fn sv_fake_connect(&mut self, netname: &str, hooks: &mut dyn EngineHooks) -> Option<usize> {
        let mut userinfo = String::new();
        info_set_value_for_key(&mut userinfo, "name", netname);
        info_set_value_for_key(&mut userinfo, "model", "gordon");
        info_set_value_for_key(&mut userinfo, "topcolor", "0");
        info_set_value_for_key(&mut userinfo, "bottomcolor", "0");
        info_set_value_for_key(&mut userinfo, "ip", "127.0.0.1");

        let maxc = self.maxclients();
        let mut slot: Option<usize> = None;
        for (i, cl) in self.clients.iter().take(maxc).enumerate() {
            if cl.state == ClientState::Free { slot = Some(i); break; }
        }
        let slot = slot?;
        self.clients[slot] = SvClient::default();
        self.set_current(slot);
        let edict_num = slot + 1;
        self.ensure_ent(edict_num);
        let userid = self.alloc_userid();
        let rt = self.realtime;
        {
            let cl = &mut self.clients[slot];
            cl.edict_num = edict_num;
            cl.challenge = -1;
            cl.fakeclient = true;
            cl.delta_sequence = -1;
            cl.userid = userid;
            cl.frames = Vec::new();
        }
        if !self.sv_client_connect(edict_num, &mut userinfo, hooks) {
            hooks.log("SV_DirectConnect: game rejected a connection.");
            return None;
        }
        self.sv_userinfo_changed(slot, &userinfo, hooks);
        self.ents[edict_num].flags |= FL_FAKECLIENT;
        {
            let cl = &mut self.clients[slot];
            cl.state = ClientState::Spawned;
            cl.lastmessage = rt;
            cl.lastconnect = rt;
            cl.sendinfo = true;
        }
        Some(edict_num)
    }

    /// `SV_ClientConnect`: lets the game DLL reject/modify; stores `rejmsg`.
    pub fn sv_client_connect(&mut self, ent_num: usize, userinfo: &mut String,
                             hooks: &mut dyn EngineHooks) -> bool {
        self.ensure_ent(ent_num);
        if !self.loadgame { self.ents[ent_num].flags = 0; }
        let name = info_value_for_key(userinfo, "name");
        let addr = info_value_for_key(userinfo, "ip");
        hooks.log("SV_ClientConnect()");
        let (result, reason) = hooks.client_connect(ent_num, &name, &addr, userinfo);
        if !reason.is_empty() { info_set_value_for_key(userinfo, "rejmsg", &reason); }
        result
    }

    /// `SV_DropClient`.
    pub fn sv_drop_client(&mut self, slot: usize, transport: &mut dyn Transport,
                          hooks: &mut dyn EngineHooks) {
        if slot >= self.clients.len() { return; }
        if self.clients[slot].state == ClientState::Zombie { return; }
        let (fake, edict_num) = (self.clients[slot].fakeclient, self.clients[slot].edict_num);
        if !fake { self.cl_out(slot).write_byte(SVC_DISCONNECT); }
        self.sv_disconnect_client(edict_num, hooks);
        let remote = self.clients[slot].remote.clone();
        let rd_addr = self.redirect.address.clone();
        {
            let cl = &mut self.clients[slot];
            cl.fakeclient = false;
            cl.hltv_proxy = false;
            cl.state = ClientState::Zombie;
            cl.name.clear();
            cl.frames = Vec::new();
            cl.customization_count = 0;
            cl.outgoing.clear();
            cl.userinfo.clear();
            cl.physinfo.clear();
        }
        if transport.compare_base_adr(&remote, &rd_addr) { self.sv_end_redirect(transport); }
        if edict_num > 0 {
            self.ensure_ent(edict_num);
            self.ents[edict_num].frags = 0.0;
        }
        // SV_FullClientUpdate(drop, &sv.reliable_datagram)
        let snapshot = self.clients[slot].clone();
        sv_full_client_update_build(&snapshot, slot, &mut self.reliable_datagram);
        let any_connected = self.clients.iter().take(self.maxclients())
            .any(|c| c.state >= ClientState::Connected);
        if !any_connected { self.last_heartbeat = MAX_HEARTBEAT; }
    }

    // ------------------------------------------------------------ redirect
    /// `SV_BeginRedirect`.
    pub fn sv_begin_redirect(&mut self, adr: &NetAddr, target: i32, buffer: String,
                             buffersize: usize, has_flush: bool) {
        if target == 0 || buffersize == 0 || !has_flush { return; }
        let rd = &mut self.redirect;
        rd.target = target;
        rd.buffer = buffer;
        rd.buffersize = buffersize;
        rd.address = adr.clone();
        rd.has_flush = true;
        rd.buffer.clear();
        if rd.lines == 0 { rd.lines = -1; }
    }
    /// `SV_FlushRedirect`.
    pub fn sv_flush_redirect(&mut self, adr: &NetAddr, dest: i32, buf: &str,
                             transport: &mut dyn Transport) {
        if let Some(cur) = self.current_player {
            if cur < self.clients.len() && self.clients[cur].fakeclient { return; }
        }
        match dest {
            RD_PACKET => {
                transport.out_of_band_print(adr, &format!("print\n{}", buf));
            }
            RD_CLIENT => {
                let slot = match self.current_player { Some(s) => s, None => return };
                let c = &mut self.clients[slot];
                c.outgoing.write_byte(SVC_PRINT);
                c.outgoing.write_byte(PRINT_HIGH as u8);
                c.outgoing.write_string(buf);
            }
            _ => { /* RD_NONE: C logs an error */ }
        }
    }
    /// `SV_EndRedirect`: flushes (unless `lines > 0`) and clears the target.
    pub fn sv_end_redirect(&mut self, transport: &mut dyn Transport) {
        if self.redirect.lines > 0 { return; }
        if self.redirect.has_flush {
            let (adr, target, buf) = (self.redirect.address.clone(), self.redirect.target,
                                      self.redirect.buffer.clone());
            self.sv_flush_redirect(&adr, target, &buf, transport);
        }
        self.redirect.target = 0;
        self.redirect.buffer.clear();
        self.redirect.buffersize = 0;
        self.redirect.has_flush = false;
    }
    /// `Rcon_Print` (flush callback injected as `transport`; C stores a fn ptr).
    pub fn rcon_print(&mut self, msg: &str, transport: &mut dyn Transport) {
        if self.redirect.target != 0 && self.redirect.lines != 0 && self.redirect.has_flush {
            let room = self.redirect.buffersize.saturating_sub(1);
            let cur_len = self.redirect.buffer.len();
            let take = msg.len().min(room.saturating_sub(cur_len));
            self.redirect.buffer.push_str(&msg[..take]);
            if self.redirect.buffer.ends_with('\n') {
                let (adr, target, buf) = (self.redirect.address.clone(), self.redirect.target,
                                          self.redirect.buffer.clone());
                self.sv_flush_redirect(&adr, target, &buf, transport);
                if self.redirect.lines > 0 { self.redirect.lines -= 1; }
                self.redirect.buffer.clear();
            }
        }
    }

    // -------------------------------------------------- status/info queries
    /// `SV_StatusString`.
    pub fn sv_status_string(&self) -> String {
        let mut status = self.cfg.serverinfo.clone();
        status.push('\n');
        for cl in self.clients.iter().take(self.maxclients()) {
            if cl.state == ClientState::Connected || cl.state == ClientState::Spawned {
                let frags = if cl.edict_num > 0 && cl.edict_num < self.ents.len() {
                    self.ents[cl.edict_num].frags as i32
                } else { 0 };
                let player = format!("{} {} \"{}\"\n", frags, cl.ping, cl.name);
                if status.len() + player.len() >= 4096 { break; }
                status.push_str(&player);
            }
        }
        status
    }
    /// `SV_GetClientIDString`.
    pub fn sv_get_client_id_string(&self, slot: Option<usize>,
                                   transport: &dyn Transport) -> String {
        let cl = match slot { Some(s) if s < self.clients.len() => &self.clients[s], _ => return String::new() };
        if cl.authentication_method == 0 {
            format!("{:010}", cl.won_id)
        } else if cl.authentication_method == 2 {
            if transport.is_local(&cl.remote) {
                "VALVE_ID_LOOPBACK".to_string()
            } else if !cl.auth_id.is_empty() {
                format!("VALVE_XASH_{}", cl.auth_id)
            } else if cl.won_id == 0 {
                "VALVE_ID_PENDING".to_string()
            } else {
                format!("VALVE_{:010}", cl.won_id)
            }
        } else {
            "UNKNOWN".to_string()
        }
    }
    /// `SV_ClientById`.
    pub fn sv_client_by_id(&self, id: i32) -> Option<usize> {
        if id < 0 { return None; }
        self.clients.iter().position(|cl| cl.state != ClientState::Free && cl.userid == id)
    }
    /// `SV_ClientByName`.
    pub fn sv_client_by_name(&self, name: &str) -> Option<usize> {
        if name.is_empty() { return None; }
        self.clients.iter().position(|cl| cl.state != ClientState::Free && cl.name == name)
    }
    /// `SV_SetCurrentClient`.
    pub fn sv_set_current_client(&mut self, slot: usize) -> bool {
        if slot >= self.clients.len() { return false; }
        self.set_current(slot);
        true
    }
    pub fn sv_client_from_edict(&self, ent_num: usize) -> Option<usize> {
        if ent_num == 0 { return None; }
        self.clients.iter().position(|cl| cl.edict_num == ent_num)
    }
    /// `SV_Status`.
    pub fn sv_status(&mut self, from: &NetAddr, transport: &mut dyn Transport) {
        let s = self.sv_status_string();
        transport.out_of_band_print(from, &format!("print\n{}", s));
    }
    /// `SV_Ack`.
    pub fn sv_ack(&self, from: &NetAddr, transport: &dyn Transport, hooks: &mut dyn EngineHooks) {
        hooks.host_msg(&format!("ping {}\n", transport.adr_to_string(from)));
    }
    /// `SV_Ping`.
    pub fn sv_ping(&mut self, from: &NetAddr, transport: &mut dyn Transport) {
        transport.out_of_band_print(from, "ack");
    }
    /// `SV_Info`.
    pub fn sv_info(&mut self, from: &NetAddr, version: i32, transport: &mut dyn Transport) {
        if self.cfg.maxclients == 1 || !self.initialized { return; }
        let mut string = String::new();
        if version != self.cfg.protocol_version {
            string = format!("{}: wrong version\n", self.cfg.hostname);
        } else {
            let count = self.clients.iter().take(self.maxclients())
                .filter(|c| c.state >= ClientState::Connected && !c.fakeclient).count();
            let have_password = !self.cfg.password.is_empty() && !eq_ci(&self.cfg.password, "none");
            info_set_value_for_key(&mut string, "host", &self.cfg.hostname);
            info_set_value_for_key(&mut string, "map", &self.cfg.map_name.clone());
            info_set_value_for_key(&mut string, "dm", if self.cfg.deathmatch { "1" } else { "0" });
            info_set_value_for_key(&mut string, "team", if self.cfg.teamplay { "1" } else { "0" });
            info_set_value_for_key(&mut string, "coop", if self.cfg.coop { "1" } else { "0" });
            info_set_value_for_key(&mut string, "numcl", &count.to_string());
            info_set_value_for_key(&mut string, "maxcl", &self.cfg.maxclients.to_string());
            info_set_value_for_key(&mut string, "gamedir", &self.cfg.gamefolder.clone());
            info_set_value_for_key(&mut string, "password", if have_password { "1" } else { "0" });
        }
        transport.out_of_band_print(from, &format!("info\n{}", string));
    }
    /// `SV_BuildNetAnswer` (netinfo ping/rules/players/details).
    pub fn sv_build_net_answer(&mut self, from: &NetAddr, args: &[String],
                               transport: &mut dyn Transport) {
        if self.cfg.maxclients == 1 || !self.initialized { return; }
        let version = q_atoi(&cmd_arg(args, 1));
        let context = q_atoi(&cmd_arg(args, 2));
        let typ = q_atoi(&cmd_arg(args, 3));
        if version != self.cfg.protocol_version { return; }
        match typ {
            NETAPI_REQUEST_PING => {
                transport.out_of_band_print(from, &format!("netinfo {} {}\n", context, typ));
            }
            NETAPI_REQUEST_RULES => {
                transport.out_of_band_print(from,
                    &format!("netinfo {} {} {}\n", context, typ, self.cfg.serverinfo));
            }
            NETAPI_REQUEST_PLAYERS => {
                let mut string = String::new();
                let mut count = 0i32;
                for cl in self.clients.iter().take(self.maxclients()) {
                    if cl.state >= ClientState::Connected {
                        let frags = if cl.edict_num > 0 && cl.edict_num < self.ents.len() {
                            self.ents[cl.edict_num].frags as i32
                        } else { 0 };
                        let time = self.realtime - cl.lastconnect;
                        string.push_str(&format!("{}\\{}\\{}\\{:.6}\\", count, cl.name, frags, time));
                        if string.len() > MAX_INFO_STRING - 1 { string.truncate(MAX_INFO_STRING - 1); }
                        count += 1;
                    }
                }
                transport.out_of_band_print(from, &format!("netinfo {} {} {}\n", context, typ, string));
            }
            NETAPI_REQUEST_DETAILS => {
                let count = self.clients.iter().take(self.maxclients())
                    .filter(|c| c.state >= ClientState::Connected).count();
                let have_password = !self.cfg.password.is_empty() && !eq_ci(&self.cfg.password, "none");
                let mut string = String::new();
                info_set_value_for_key(&mut string, "hostname", &self.cfg.hostname.clone());
                info_set_value_for_key(&mut string, "gamedir", &self.cfg.gamefolder.clone());
                info_set_value_for_key(&mut string, "current", &count.to_string());
                info_set_value_for_key(&mut string, "max", &self.cfg.maxclients.to_string());
                info_set_value_for_key(&mut string, "map", &self.cfg.map_name.clone());
                info_set_value_for_key(&mut string, "password", if have_password { "1" } else { "0" });
                transport.out_of_band_print(from, &format!("netinfo {} {} {}\n", context, typ, string));
            }
            _ => {}
        }
    }
    /// `SV_TSourceEngineQuery` (A2S_INFO, Source format branch `#if 1`).
    pub fn sv_tsource_engine_query(&mut self, from: &NetAddr, transport: &mut dyn Transport,
                                   hooks: &mut dyn EngineHooks) {
        let mut count = 0i32;
        let mut bots = 0i32;
        for cl in self.clients.iter().take(self.maxclients()) {
            if cl.state >= ClientState::Connected {
                if cl.fakeclient { bots += 1; } else { count += 1; }
            }
        }
        // C-faithful quirk: havePassword is inverted (1 == no password).
        let have_password: u8 = if !self.cfg.password.is_empty() && !eq_ci(&self.cfg.password, "none") { 0 } else { 1 };
        let game_desc = hooks.get_game_description();
        let mut buf = BitBuf::new();
        buf.write_long(-1);
        buf.write_byte(b'I');
        buf.write_byte(self.cfg.protocol_version as u8);
        buf.write_string(&self.cfg.hostname.clone());
        buf.write_string(&self.cfg.map_name.clone());
        buf.write_string(&self.cfg.gamefolder.clone());
        buf.write_string(&game_desc);
        buf.write_short(0);
        buf.write_byte(count as u8);
        buf.write_byte(self.cfg.maxclients as u8);
        buf.write_byte(bots as u8);
        buf.write_byte(if self.cfg.dedicated { b'd' } else { b'l' });
        buf.write_byte(self.cfg.os_char);
        buf.write_byte(have_password);
        buf.write_byte(0);
        transport.send_packet(from, &buf.data);
    }

    // --------------------------------------------------------------- rcon
    /// `Rcon_Validate`: `args[1]` vs `rcon_password` (empty password never validates).
    pub fn rcon_validate(&self, args: &[String]) -> bool {
        if self.cfg.rcon_password.is_empty() { return false; }
        cmd_arg(args, 1) == self.cfg.rcon_password
    }
    /// `SV_RemoteCommand`: redirect output to the packet, run quoted args[2..].
    pub fn sv_remote_command(&mut self, from: &NetAddr, args: &[String],
                             transport: &mut dyn Transport, hooks: &mut dyn EngineHooks) {
        hooks.log(&format!("Rcon from {}:", transport.adr_to_string(from)));
        self.sv_begin_redirect(from, RD_PACKET, String::new(), 2048, true);
        if self.rcon_validate(args) {
            let mut remaining = String::new();
            for a in args.iter().skip(2) {
                remaining.push('"');
                remaining.push_str(&escape_command(a));
                remaining.push_str("\" ");
            }
            hooks.execute_string(&remaining);
        } else {
            hooks.log("Bad rcon_password.");
        }
        self.sv_end_redirect(transport);
    }

    // ------------------------------------------------------------ ping/time
    /// `SV_CalcPing` on a client slot.
    pub fn sv_calc_ping(&self, slot: usize) -> i32 {
        let cl = &self.clients[slot];
        sv_calc_ping(&cl.frames, cl.incoming_acknowledged, self.update_backup, cl.fakeclient)
    }
    /// `SV_CalcClientTime` on a client slot.
    pub fn sv_calc_client_time(&self, slot: usize) -> f32 {
        let cl = &self.clients[slot];
        sv_calc_client_time(&cl.frames, cl.incoming_acknowledged, self.update_backup, self.cfg.unlag_samples)
    }
    /// `SV_EstablishTimeBase`.
    pub fn sv_establish_time_base(&mut self, slot: usize, cmds: &[UserCmd], dropped: i32, numbackup: i32, numcmds: i32) {
        let last_msec = self.clients[slot].lastcmd.msec;
        let tb = sv_establish_time_base(self.time, self.frametime, last_msec, cmds, dropped, numbackup, numcmds);
        self.clients[slot].timebase = tb;
    }
    /// `SV_FullClientUpdate` into an arbitrary sizebuf.
    pub fn sv_full_client_update(&self, slot: usize, msg: &mut BitBuf) {
        sv_full_client_update_build(&self.clients[slot], slot, msg);
    }
    /// `SV_RefreshUserinfo`.
    pub fn sv_refresh_userinfo(&mut self) {
        let n = self.maxclients();
        for cl in self.clients.iter_mut().take(n) {
            if cl.state >= ClientState::Connected { cl.sendinfo = true; }
        }
    }
    /// `SV_FullUpdateMovevars` (null → current movevars via hook).
    pub fn sv_full_update_movevars(&mut self, msg: &mut BitBuf, hooks: &mut dyn EngineHooks) {
        hooks.write_delta_movevars(msg);
    }
    /// `SV_ShouldUpdatePing`.
    pub fn sv_should_update_ping(&mut self, slot: usize) -> bool {
        let cl = &mut self.clients[slot];
        if self.realtime > cl.next_checkpingtime {
            cl.next_checkpingtime = self.realtime + 2.0;
            true
        } else { false }
    }
    /// `SV_IsPlayerIndex` (server-bound wrapper).
    pub fn sv_is_player_index(&self, idx: i32) -> bool { sv_is_player_index(idx, self.cfg.maxclients) }

    // ---------------------------------------------------------------- spawn
    /// `SV_PutClientInServer` (spawn/respawn + loadgame restore branch).
    pub fn sv_put_client_in_server(&mut self, ent_num: usize, transport: &mut dyn Transport,
                                   hooks: &mut dyn EngineHooks) {
        let slot = match self.sv_client_from_edict(ent_num) {
            Some(s) => s,
            None => { hooks.log("SV_PutClientInServer: you have broken clients!"); return; }
        };
        self.ensure_ent(ent_num);
        if !self.loadgame {
            let has_priv = self.ents[ent_num].has_private_data;
            if has_priv {
                hooks.on_free_ent_private_data(ent_num);
                self.ents[ent_num].has_private_data = false;
            }
            // memset ent->v
            let (idx, serial, valid) = (ent_num, self.ents[ent_num].serialnumber, self.ents[ent_num].valid);
            self.ents[ent_num] = EntView { valid, serialnumber: serial, ..EntView::default() };
            let _ = idx;
            let hltv = self.clients[slot].hltv_proxy;
            let cname = self.clients[slot].name.clone();
            {
                let ent = &mut self.ents[ent_num];
                ent.colormap = ent_num as i32;
                ent.flags = if hltv { FL_PROXY } else { 0 };
                ent.netname = cname;
            }
            self.time = self.time; // svgame.globals->time = sv.time (same clock here)
            hooks.client_put_in_server(ent_num);
            if self.background {
                self.ents[ent_num].flags |= FL_GODMODE | FL_NOTARGET;
            }
            self.clients[slot].p_view_entity = None;
        } else {
            let gamefolder = self.cfg.gamefolder.clone();
            if (self.ents[ent_num].flags & (FL_GODMODE | FL_NOTARGET)) != 0 && eq_ci(&gamefolder, "invasion") {
                self.sv_execute_client_command(slot, "test\n", transport, hooks);
            }
            if self.ents[ent_num].fixangle == 1 {
                let a = self.ents[ent_num].angles;
                let out = &mut self.clients[slot].outgoing;
                out.write_byte(SVC_SETANGLE);
                out.write_bit_angle(a[0], 16);
                out.write_bit_angle(a[1], 16);
                out.write_bit_angle(a[2], 16);
                self.ents[ent_num].fixangle = 0;
            }
            self.ents[ent_num].effects |= EF_NOINTERP;
            {
                let out = &mut self.clients[slot].outgoing;
                out.write_byte(SVC_WEAPONANIM);
                out.write_byte(0);
                out.write_byte(0);
            }
            let ve = self.viewentity;
            self.clients[slot].p_view_entity =
                if ve > 0 && (ve as usize) < self.ents.len() { Some(ve as usize) } else { None };
        }
        {
            let cl = &mut self.clients[slot];
            cl.last_cmdtime = 0.0;
            cl.last_movetime = 0.0;
            cl.next_movetime = 0.0;
            cl.state = ClientState::Spawned;
        }
        if !self.clients[slot].fakeclient {
            let signon = self.signon.clone();
            let view_ent = self.clients[slot].p_view_entity.unwrap_or(ent_num);
            let out = &mut self.clients[slot].outgoing;
            let bits = signon.num_bits_written();
            out.append_bits_from(&signon, bits);
            out.write_byte(SVC_SETVIEW);
            out.write_word(view_ent as u16);
        }
        self.changelevel = false;
        self.loadgame = false;
        self.paused = false;
    }
    /// `SV_TogglePause`.
    pub fn sv_toggle_pause(&mut self, msg: Option<&str>, hooks: &mut dyn EngineHooks) {
        if self.background { return; }
        self.paused = !self.paused;
        if let Some(m) = msg { hooks.broadcast_printf(PRINT_HIGH, m); }
        self.reliable_datagram.write_byte(SVC_SETPAUSE);
        self.reliable_datagram.write_one_bit(self.paused);
    }

    // ------------------------------------------------------- signon commands
    /// `SV_New_f`: serverdata + game connect gate + first stufftext.
    pub fn sv_new_f(&mut self, slot: usize, transport: &mut dyn Transport,
                    hooks: &mut dyn EngineHooks) {
        if self.clients[slot].state != ClientState::Connected {
            hooks.log("new is not valid from the console");
            return;
        }
        let playernum = slot as i32;
        let edict_num = slot + 1;
        self.ensure_ent(edict_num);
        let (proto, spawncount, checksum, maxcl, maxent, feats) = (
            self.cfg.protocol_version, self.spawncount, self.checksum,
            self.cfg.maxclients, self.cfg.max_entities as u16, self.cfg.features);
        let (map_name, world_msg, gamedir) = (
            self.cfg.map_name.clone(), self.ents[0].message.clone(), self.cfg.gamefolder.clone());
        let background = self.background;
        {
            let out = &mut self.clients[slot].outgoing;
            out.write_byte(SVC_SERVERDATA);
            out.write_long(proto);
            out.write_long(spawncount);
            out.write_long(checksum);
            out.write_byte(playernum as u8);
            out.write_byte(maxcl as u8);
            out.write_word(maxent);
            out.write_string(&map_name);
            out.write_string(&world_msg);
            out.write_one_bit(background);
            out.write_string(&gamedir);
            out.write_long(feats);
        }
        let track = self.cfg.cd_audio_track;
        if track != 0 {
            let out = &mut self.clients[slot].outgoing;
            out.write_byte(SVC_CDTRACK);
            out.write_byte(track);
            out.write_byte(track);
            self.cfg.cd_audio_track = 0;
        }
        self.sv_refresh_userinfo();
        let mut userinfo = self.clients[slot].userinfo.clone();
        if !self.sv_client_connect(edict_num, &mut userinfo, hooks) {
            let errorpacket = if !self.clients[slot].useragent.is_empty() { "errormsg" } else { "print" };
            let rej = info_value_for_key(&userinfo, "rejmsg");
            let remote = self.clients[slot].remote.clone();
            if !rej.is_empty() {
                transport.out_of_band_print(&remote,
                    &format!("{}\n{}\nConnection refused.\n", errorpacket, rej));
            } else {
                transport.out_of_band_print(&remote,
                    &format!("{}\nConnection refused.\n", errorpacket));
            }
            hooks.log("game rejected a connection.");
            transport.out_of_band_print(&remote, "disconnect\n");
            self.sv_drop_client(slot, transport, hooks);
            return;
        }
        // game rejected nothing → commit possibly-modified userinfo
        self.clients[slot].userinfo = userinfo;
        if self.state_active {
            self.clients[slot].edict_num = edict_num;
            if self.cfg.maxclients == 1 || !self.cfg.allow_download {
                self.clients[slot].lastcmd = UserCmd::default();
                let cmd = format!("cmd modellist {} {}\n", self.spawncount, 0);
                self.stufftext(slot, &cmd);
            } else {
                let urls: Vec<String> = cmd_tokenize(&self.cfg.downloadurl.clone());
                for tok in urls {
                    let cmd = format!("http_addcustomserver {}\n", tok);
                    self.stufftext(slot, &cmd);
                }
                self.stufftext(slot, "cmd getresourcelist\n");
            }
        }
    }
    /// `SV_ContinueLoading_f`.
    pub fn sv_continue_loading_f(&mut self, slot: usize, transport: &mut dyn Transport,
                                 hooks: &mut dyn EngineHooks) {
        if self.clients[slot].state != ClientState::Connected {
            hooks.log("continueloading is not valid from the console");
            return;
        }
        self.clients[slot].lastcmd = UserCmd::default();
        if self.clients[slot].resources_sent < self.clients[slot].resources_count {
            self.sv_send_resource_list_f(slot, hooks);
            return;
        }
        let cmd = format!("cmd modellist {} {}\n", self.spawncount, 0);
        self.stufftext(slot, &cmd);
        let _ = transport;
    }
    /// `SV_AppendToResourceList` (C guard is `> MAX_RESOURCES`, kept faithful).
    pub fn sv_append_to_resource_list(list: &mut ResourceList, typ: ResType, file: &str) {
        if list.rescount() > MAX_RESOURCES as i32 { return; }
        list.restype.push(typ);
        list.resnames.push(file.chars().take(CS_SIZE - 1).collect());
    }
    /// `SV_ParseResListFile` (FS load + tokenize; `sound/` prefix → t_sound).
    pub fn sv_parse_res_list_file(list: &mut ResourceList, name: &str, hooks: &mut dyn EngineHooks) {
        let content = match hooks.load_file(name) { Some(c) => c, None => return };
        for token in cmd_tokenize(&content) {
            if !hooks.file_exists(&token, true) { continue; }
            let (typ, tok) = if let Some(rest) = token.strip_prefix("sound/") {
                (T_SOUND, rest.to_string())
            } else { (T_GENERIC, token) };
            if list.resnames.iter().any(|n| n == &tok) { continue; }
            Self::sv_append_to_resource_list(list, typ, &tok);
        }
    }
    /// `SV_UpdateResourceList`.
    pub fn sv_update_resource_list(&mut self, hooks: &mut dyn EngineHooks) {
        Self::sv_append_to_resource_list(&mut self.reslist, T_WORLD, "NULL");
        let models = self.model_precache.clone();
        let sounds = self.sound_precache.clone();
        let events = self.event_precache.clone();
        let files = self.files_precache.clone();
        for m in models.iter().skip(1) {
            if m.starts_with('*') || m.is_empty() { continue; }
            if !hooks.file_exists(m, true) { continue; }
            Self::sv_append_to_resource_list(&mut self.reslist, T_MODEL, m);
        }
        for s in sounds.iter().skip(1) {
            if s.is_empty() { continue; }
            if !hooks.file_exists(&format!("sound/{}", s), true) { continue; }
            Self::sv_append_to_resource_list(&mut self.reslist, T_SOUND, s);
        }
        for e in events.iter().skip(1) {
            if e.is_empty() || !hooks.file_exists(e, true) { continue; }
            Self::sv_append_to_resource_list(&mut self.reslist, T_EVENTSCRIPT, e);
        }
        for f in files.iter().skip(1) {
            if f.is_empty() || !hooks.file_exists(f, true) { continue; }
            Self::sv_append_to_resource_list(&mut self.reslist, T_GENERIC, f);
        }
        Self::sv_parse_res_list_file(&mut self.reslist, "reslist.txt", hooks);
        let mut mapres = self.cfg.worldmodel_name.clone();
        if let Some(pos) = mapres.rfind('.') {
            if !mapres[..pos].contains('/') || mapres[..pos].rfind('/').map(|s| pos > s).unwrap_or(true) {
                mapres.truncate(pos);
            }
        }
        mapres.push_str(".res");
        Self::sv_parse_res_list_file(&mut self.reslist, &mapres, hooks);
        self.resourcelistcache = true;
    }
    /// `SV_SendResourceList_f` (svc_resourcelist, chunked by maxpayload,
    /// count word back-patched at msg_start like the C code).
    pub fn sv_send_resource_list_f(&mut self, slot: usize, hooks: &mut dyn EngineHooks) {
        let urls: Vec<String> = cmd_tokenize(&self.cfg.downloadurl.clone());
        for tok in urls {
            let cmd = format!("http_addcustomserver {}\n", tok);
            self.stufftext(slot, &cmd);
        }
        if !self.resourcelistcache { self.sv_update_resource_list(hooks); }
        let rescount = self.reslist.rescount();
        let msg_size = self.clients[slot].outgoing.real_bytes_written();
        let mut index = self.clients[slot].resources_sent;
        let sent_before = index;
        let maxpayload = self.clients[slot].maxpayload;
        let msg_start;
        let msg_end;
        {
            let out = &mut self.clients[slot].outgoing;
            out.write_byte(SVC_RESOURCELIST);
            msg_start = out.num_bits_written();
            out.write_word(rescount as u16);
            while index < rescount && (out.num_bytes_written() as i32) < maxpayload {
                out.write_word(self.reslist.restype[index as usize] as u16);
                let nm = self.reslist.resnames[index as usize].clone();
                out.write_string(&nm);
                index += 1;
            }
            msg_end = out.num_bits_written();
            out.seek_to_bit(msg_start);
            out.write_word((index - sent_before + 1) as u16);
            out.seek_to_bit(msg_end);
        }
        self.clients[slot].resources_sent = index;
        self.clients[slot].resources_count = rescount;
        let _ = msg_size;
    }
    fn signon_spawn_check(&mut self, slot: usize, args: &[String], name: &str,
                          transport: &mut dyn Transport, hooks: &mut dyn EngineHooks) -> Option<i32> {
        if self.clients[slot].state != ClientState::Connected {
            hooks.log(&format!("{} is not valid from the console", name));
            return None;
        }
        if q_atoi(&cmd_arg(args, 1)) != self.spawncount {
            hooks.log(&format!("{} from different level", name));
            self.sv_new_f(slot, transport, hooks);
            return None;
        }
        Some(q_atoi(&cmd_arg(args, 2)))
    }
    /// `SV_WriteModels_f`.
    pub fn sv_write_models_f(&mut self, slot: usize, args: &[String], transport: &mut dyn Transport,
                             hooks: &mut dyn EngineHooks) {
        let mut start = match self.signon_spawn_check(slot, args, "modellist", transport, hooks) {
            Some(s) => s, None => return,
        };
        let maxpayload = self.clients[slot].maxpayload;
        let precache = self.model_precache.clone();
        while (self.clients[slot].outgoing.num_bytes_written() as i32) < maxpayload
            && start >= 0 && (start as usize) < MAX_MODELS {
            let nm = precache.get(start as usize).cloned().unwrap_or_default();
            if !nm.is_empty() {
                let out = &mut self.clients[slot].outgoing;
                out.write_byte(SVC_MODELINDEX);
                out.write_ubits(start as u32, MAX_MODEL_BITS);
                out.write_string(&nm);
            }
            start += 1;
        }
        let cmd = if start as usize == MAX_MODELS {
            format!("cmd soundlist {} {}\n", self.spawncount, 0)
        } else {
            format!("cmd modellist {} {}\n", self.spawncount, start)
        };
        self.stufftext(slot, &cmd);
    }
    /// `SV_WriteSounds_f`.
    pub fn sv_write_sounds_f(&mut self, slot: usize, args: &[String], transport: &mut dyn Transport,
                             hooks: &mut dyn EngineHooks) {
        let mut start = match self.signon_spawn_check(slot, args, "soundlist", transport, hooks) {
            Some(s) => s, None => return,
        };
        let maxpayload = self.clients[slot].maxpayload;
        let precache = self.sound_precache.clone();
        while (self.clients[slot].outgoing.num_bytes_written() as i32) < maxpayload
            && start >= 0 && (start as usize) < MAX_SOUNDS {
            let nm = precache.get(start as usize).cloned().unwrap_or_default();
            if !nm.is_empty() {
                let out = &mut self.clients[slot].outgoing;
                out.write_byte(SVC_SOUNDINDEX);
                out.write_ubits(start as u32, MAX_SOUND_BITS);
                out.write_string(&nm);
            }
            start += 1;
        }
        let cmd = if start as usize == MAX_SOUNDS {
            format!("cmd eventlist {} {}\n", self.spawncount, 0)
        } else {
            format!("cmd soundlist {} {}\n", self.spawncount, start)
        };
        self.stufftext(slot, &cmd);
    }
    /// `SV_WriteEvents_f`.
    pub fn sv_write_events_f(&mut self, slot: usize, args: &[String], transport: &mut dyn Transport,
                             hooks: &mut dyn EngineHooks) {
        let mut start = match self.signon_spawn_check(slot, args, "eventlist", transport, hooks) {
            Some(s) => s, None => return,
        };
        let maxpayload = self.clients[slot].maxpayload;
        let precache = self.event_precache.clone();
        while (self.clients[slot].outgoing.num_bytes_written() as i32) < maxpayload
            && start >= 0 && (start as usize) < MAX_EVENTS {
            let nm = precache.get(start as usize).cloned().unwrap_or_default();
            if !nm.is_empty() {
                let out = &mut self.clients[slot].outgoing;
                out.write_byte(SVC_EVENTINDEX);
                out.write_ubits(start as u32, MAX_EVENT_BITS);
                out.write_string(&nm);
            }
            start += 1;
        }
        let cmd = if start as usize == MAX_EVENTS {
            format!("cmd lightstyles {} {}\n", self.spawncount, 0)
        } else {
            format!("cmd eventlist {} {}\n", self.spawncount, start)
        };
        self.stufftext(slot, &cmd);
    }
    /// `SV_WriteLightstyles_f`.
    pub fn sv_write_lightstyles_f(&mut self, slot: usize, args: &[String], transport: &mut dyn Transport,
                                  hooks: &mut dyn EngineHooks) {
        let mut start = match self.signon_spawn_check(slot, args, "lightstyles", transport, hooks) {
            Some(s) => s, None => return,
        };
        let maxpayload = self.clients[slot].maxpayload;
        let styles = self.lightstyles.clone();
        while (self.clients[slot].outgoing.num_bytes_written() as i32) < maxpayload
            && start >= 0 && (start as usize) < MAX_LIGHTSTYLES {
            if let Some(ls) = styles.get(start as usize) {
                if !ls.pattern.is_empty() {
                    let out = &mut self.clients[slot].outgoing;
                    out.write_byte(SVC_LIGHTSTYLE);
                    out.write_byte(start as u8);
                    out.write_string(&ls.pattern);
                    out.write_float(ls.time);
                }
            }
            start += 1;
        }
        let cmd = if start as usize == MAX_LIGHTSTYLES {
            format!("cmd usermsgs {} {}\n", self.spawncount, 0)
        } else {
            format!("cmd lightstyles {} {}\n", self.spawncount, start)
        };
        self.stufftext(slot, &cmd);
    }
    /// `SV_UserMessages_f`.
    pub fn sv_user_messages_f(&mut self, slot: usize, args: &[String], transport: &mut dyn Transport,
                              hooks: &mut dyn EngineHooks) {
        let mut start = match self.signon_spawn_check(slot, args, "usermessages", transport, hooks) {
            Some(s) => s, None => return,
        };
        let maxpayload = self.clients[slot].maxpayload;
        let msgs = self.user_messages.clone();
        while (self.clients[slot].outgoing.num_bytes_written() as i32) < maxpayload
            && start >= 0 && (start as usize) < MAX_USER_MESSAGES {
            if let Some(m) = msgs.get(start as usize) {
                if !m.name.is_empty() {
                    let out = &mut self.clients[slot].outgoing;
                    out.write_byte(SVC_USERMESSAGE);
                    out.write_byte(m.number);
                    out.write_byte(m.size as u8);
                    out.write_string(&m.name);
                }
            }
            start += 1;
        }
        let cmd = if start as usize == MAX_USER_MESSAGES {
            self.clients[slot].hasusrmsgs = true;
            format!("cmd deltainfo {} 0 0\n", self.spawncount)
        } else {
            format!("cmd usermsgs {} {}\n", self.spawncount, start)
        };
        self.stufftext(slot, &cmd);
    }
    /// `SV_DeltaInfo_f` (field bytes via `write_table_field` hook).
    pub fn sv_delta_info_f(&mut self, slot: usize, args: &[String], transport: &mut dyn Transport,
                           hooks: &mut dyn EngineHooks) {
        if self.clients[slot].state != ClientState::Connected {
            hooks.log("deltainfo is not valid from the console");
            return;
        }
        if q_atoi(&cmd_arg(args, 1)) != self.spawncount {
            hooks.log("deltainfo from different level");
            self.sv_new_f(slot, transport, hooks);
            return;
        }
        let mut table_index = q_atoi(&cmd_arg(args, 2));
        let mut field_index = q_atoi(&cmd_arg(args, 3));
        let num_tables = hooks.delta_num_tables();
        let maxpayload = self.clients[slot].maxpayload;
        while (self.clients[slot].outgoing.num_bytes_written() as i32) < maxpayload
            && table_index < num_tables {
            // C loops over dt->numFields; hook exposes the count via -1 sentinel
            // convention: write_table_field returns nothing, so the integrator
            // reports fields through `delta_table_num_fields` below. With the
            // default hook (0 tables) this loop never runs.
            let nfields = self.delta_table_num_fields(table_index, hooks);
            while field_index < nfields {
                hooks.write_table_field(&mut self.clients[slot].outgoing, table_index, field_index);
                field_index += 1;
                if (self.clients[slot].outgoing.num_bytes_written() as i32) >= maxpayload { break; }
            }
            if field_index >= nfields && nfields >= 0 {
                field_index = 0;
                table_index += 1;
            } else { break; }
        }
        let cmd;
        if table_index >= num_tables {
            let mut out = BitBuf::new();
            self.sv_full_update_movevars(&mut out, hooks);
            self.clients[slot].outgoing.append_bits_from(&out, out.num_bits_written());
            cmd = format!("cmd baselines {} {}\n", self.spawncount, 0);
        } else {
            cmd = format!("cmd deltainfo {} {} {}\n", self.spawncount, table_index, field_index);
        }
        self.stufftext(slot, &cmd);
    }
    fn delta_table_num_fields(&mut self, _table: i32, hooks: &mut dyn EngineHooks) -> i32 {
        // Extension point (C: dt->numFields). Default 0 = empty tables.
        hooks.delta_table_num_fields(_table)
    }
    /// `SV_Baselines_f` (entity bytes via `write_delta_entity` hook).
    pub fn sv_baselines_f(&mut self, slot: usize, args: &[String], transport: &mut dyn Transport,
                          hooks: &mut dyn EngineHooks) {
        let mut start = match self.signon_spawn_check(slot, args, "baselines", transport, hooks) {
            Some(s) => s, None => return,
        };
        let maxpayload = self.clients[slot].maxpayload;
        let num_entities = self.num_entities;
        let sv_time = self.time;
        while (self.clients[slot].outgoing.num_bytes_written() as i32) < maxpayload
            && start >= 0 && start < num_entities {
            let base = self.baselines.get(start as usize).copied().unwrap_or(0);
            if base != 0 || start == 0 {
                let is_player = sv_is_player_index(base, self.cfg.maxclients);
                let out = &mut self.clients[slot].outgoing;
                out.write_byte(SVC_SPAWNBASELINE);
                hooks.write_delta_entity(out, base, is_player, sv_time);
            }
            start += 1;
        }
        let cmd = if start >= num_entities {
            format!("precache {} {}\n", self.spawncount, if self.cfg.cheats { 1 } else { 0 })
        } else {
            format!("cmd baselines {} {}\n", self.spawncount, start)
        };
        self.stufftext(slot, &cmd);
    }
    /// `SV_Begin_f`.
    pub fn sv_begin_f(&mut self, slot: usize, args: &[String], transport: &mut dyn Transport,
                      hooks: &mut dyn EngineHooks) {
        if self.clients[slot].state != ClientState::Connected {
            hooks.log("begin is not valid from the console");
            return;
        }
        if q_atoi(&cmd_arg(args, 1)) != self.spawncount {
            hooks.log("begin from different level");
            self.sv_new_f(slot, transport, hooks);
            return;
        }
        let ent_num = self.clients[slot].edict_num;
        self.sv_put_client_in_server(ent_num, transport, hooks);
        if self.paused {
            self.reliable_datagram.write_byte(SVC_SETPAUSE);
            self.reliable_datagram.write_byte(1);
            self.sv_client_printf(slot, PRINT_HIGH, "Server is paused.\n");
        }
    }
    /// `SV_Disconnect_f`.
    pub fn sv_disconnect_f(&mut self, slot: usize, transport: &mut dyn Transport,
                           hooks: &mut dyn EngineHooks) {
        self.sv_drop_client(slot, transport, hooks);
    }
    /// `SV_ShowServerinfo_f`.
    pub fn sv_show_serverinfo_f(&mut self, _slot: usize, hooks: &mut dyn EngineHooks) {
        let info = self.cfg.serverinfo.clone();
        hooks.info_print(&info);
    }
    /// `SV_Pause_f`.
    pub fn sv_pause_f(&mut self, slot: usize, hooks: &mut dyn EngineHooks) {
        if hooks.credits_active() { return; }
        if !self.cfg.pausable {
            self.sv_client_printf(slot, PRINT_HIGH, "Pause not allowed.\n");
            return;
        }
        if self.clients[slot].hltv_proxy {
            self.sv_client_printf(slot, PRINT_HIGH, "Spectators can not pause.\n");
            return;
        }
        let name = self.clients[slot].name.clone();
        let msg = if !self.paused {
            format!("^2{}^7 paused the game\n", name)
        } else {
            format!("^2{}^7 unpaused the game\n", name)
        };
        self.sv_toggle_pause(Some(&msg), hooks);
    }
    /// `SV_SendRes_f`.
    pub fn sv_send_res_f(&mut self, slot: usize, hooks: &mut dyn EngineHooks) {
        if self.clients[slot].state != ClientState::Connected {
            hooks.log("sendres is not valid from the console");
            return;
        }
        let mut msg = BitBuf::new();
        hooks.send_resources(&mut msg);
        hooks.create_fragments(slot, &msg);
        hooks.frag_send(slot);
    }

    // ------------------------------------------------------------- userinfo
    /// `SV_ShouldUpdateUserinfo` (penalty gate; mutates penalty state).
    pub fn sv_should_update_userinfo(&mut self, slot: usize, hooks: &mut dyn EngineHooks) -> bool {
        if !self.cfg.userinfo_penalty_enabled { return true; }
        let (fake, name) = {
            let cl = &self.clients[slot];
            (cl.fakeclient, cl.name.clone())
        };
        if fake { return true; }
        let (mut penalty, mut attempts, mut next_change) = {
            let cl = &self.clients[slot];
            (cl.userinfo_penalty, cl.userinfo_change_attempts, cl.userinfo_next_changetime)
        };
        if penalty == 0.0 { penalty = self.cfg.userinfo_penalty_time; }
        let mut allow = true;
        let mult = self.cfg.userinfo_penalty_multiplier;
        if self.realtime < next_change + penalty * mult {
            if self.realtime < next_change {
                hooks.log(&format!("SV_ShouldUpdateUserinfo: ignore userinfo update for {}: penalty {}, attempts {}",
                                   name, penalty, attempts));
                allow = false;
            }
            attempts += 1;
        }
        if (attempts as f64) > self.cfg.userinfo_penalty_attempts {
            hooks.log(&format!("SV_ShouldUpdateUserinfo: penalty set {} for {}", penalty, name));
            penalty *= mult;
            attempts = 0;
        }
        next_change = self.realtime + penalty;
        {
            let cl = &mut self.clients[slot];
            cl.userinfo_penalty = penalty;
            cl.userinfo_change_attempts = attempts;
            cl.userinfo_next_changetime = next_change;
        }
        allow
    }
    /// `SV_UserinfoChanged`: name dedup, rate/msg/hltv/flags, maxpayload,
    /// updaterate, playermodel selection, game-DLL override hook.
    pub fn sv_userinfo_changed(&mut self, slot: usize, userinfo: &str, hooks: &mut dyn EngineHooks) {
        if userinfo.is_empty() { return; }
        if !self.sv_should_update_userinfo(slot, hooks) { return; }
        let ent_num = self.clients[slot].edict_num;
        self.ensure_ent(ent_num);
        let mut ui = trunc_info(userinfo);
        self.clients[slot].userinfo = ui.clone();

        let raw_name = info_value_for_key(&ui, "name");
        let mut temp1 = trim_space(&raw_name); // trimmed name
        let mut val = raw_name.clone();
        info_remove_key(&mut ui, "password"); // hide password from other users

        if eq_ci(&temp1, "console") {
            info_set_value_for_key(&mut ui, "name", "unnamed");
            val = info_value_for_key(&ui, "name");
            temp1 = val.clone();
        } else if temp1 != val {
            info_set_value_for_key(&mut ui, "name", &temp1);
            val = info_value_for_key(&ui, "name");
        }
        if temp1.is_empty() {
            info_set_value_for_key(&mut ui, "name", "unnamed");
            val = info_value_for_key(&ui, "name");
            temp1 = "unnamed".to_string();
            let _ = &val;
        }
        // duplicate-name resolution against spawned clients
        let mut dupc: u32 = 1;
        let mut final_name = temp1.clone();
        loop {
            let mut clash = false;
            for (i, other) in self.clients.iter().enumerate() {
                if i == slot || other.state != ClientState::Spawned { continue; }
                if i >= self.maxclients() { break; }
                if eq_ci(&other.name, &val) { clash = true; break; }
            }
            if clash {
                final_name = format!("{} ({})", temp1, dupc);
                dupc += 1;
                info_set_value_for_key(&mut ui, "name", &final_name);
                val = final_name.clone();
            } else {
                if dupc == 1 { final_name = temp1.clone(); }
                break;
            }
        }
        self.clients[slot].name = final_name.clone();
        self.clients[slot].userinfo = ui.clone();

        // rate
        let rate_v = info_value_for_key(&ui, "rate");
        self.clients[slot].rate = if !rate_v.is_empty() {
            bound_i32(MIN_RATE, q_atoi(&rate_v), MAX_RATE)
        } else { DEFAULT_RATE };
        // msg (messagelevel)
        let msg_v = info_value_for_key(&ui, "msg");
        if !msg_v.is_empty() { self.clients[slot].messagelevel = q_atoi(&msg_v); }
        self.clients[slot].hltv_proxy = q_atoi(&info_value_for_key(&ui, "hltv")) != 0;
        self.clients[slot].local_weapons = q_atoi(&info_value_for_key(&ui, "cl_lw")) != 0;
        self.clients[slot].lag_compensation = q_atoi(&info_value_for_key(&ui, "cl_lc")) != 0;

        // max payload
        let split = self.clients[slot].split;
        let sv_maxpacket = self.cfg.sv_maxpacket;
        let mut maxpayload: i32;
        let v_payload = info_value_for_key(&ui, "cl_maxpayload");
        let v_packet = info_value_for_key(&ui, "cl_maxpacket");
        if !v_payload.is_empty() {
            maxpayload = bound_i32(100, q_atoi(&v_payload), sv_maxpacket);
        } else if !v_packet.is_empty() {
            let mp = q_atoi(&v_packet);
            if !split {
                maxpayload = bound_i32(100, mp, sv_maxpacket / 2);
            } else {
                maxpayload = bound_i32(100, sv_maxpacket, (mp as f64 * 1.4) as i32);
            }
        } else {
            maxpayload = sv_maxpacket;
        }
        if self.cfg.maxclients == 1 { maxpayload = NET_MAX_PAYLOAD / 2; }
        self.clients[slot].maxpayload = maxpayload;

        let upd = info_value_for_key(&ui, "cl_updaterate");
        if !upd.is_empty() {
            let i = bound_i32(10, q_atoi(&upd), 300);
            self.clients[slot].cl_updaterate = 1.0f32 / i as f32;
        }

        // playermodel
        let model = info_value_for_key(&ui, "model");
        let mut modelindex = 0i32;
        if !model.is_empty() && !eq_ci(&model, "player") {
            let path = format!("models/player/{}/{}.mdl", model, model);
            if hooks.file_exists(&path, false) {
                let midx = hooks.model_index(&path);
                hooks.register_model(&path, midx);
                hooks.set_model(ent_num, &path);
                if ent_num > 0 {
                    self.ents[ent_num].modelindex = hooks.model_index_of_ent(ent_num);
                    modelindex = self.ents[ent_num].modelindex;
                }
            }
        }
        self.clients[slot].modelindex = modelindex;
        if modelindex == 0 {
            info_set_value_for_key(&mut ui, "model", "player");
            let midx = hooks.model_index("models/player.mdl");
            hooks.register_model("models/player.mdl", midx);
            hooks.set_model(ent_num, "models/player.mdl");
            self.clients[slot].userinfo = ui.clone();
        }
        hooks.client_userinfo_changed(ent_num, &ui);
        if ent_num > 0 { self.ents[ent_num].netname = final_name; }
        if self.clients[slot].state >= ClientState::Connected {
            self.clients[slot].sendinfo = true;
        }
    }
    /// `SV_UpdateUserinfo_f` — compiled out (`#if 0`) in C and absent from
    /// `ucmds[]`; kept for parity, intentionally not dispatched.
    pub fn sv_update_userinfo_f(&mut self, slot: usize, args: &[String], hooks: &mut dyn EngineHooks) {
        let s = cmd_arg(args, 1);
        self.sv_userinfo_changed(slot, &s, hooks);
    }

    // ------------------------------------------------------ cheat commands
    /// `SV_Noclip_f`.
    pub fn sv_noclip_f(&mut self, slot: usize) {
        if !self.cfg.cheats || self.background || !self.cfg.allow_noclip { return; }
        let ent_num = self.clients[slot].edict_num;
        self.ensure_ent(ent_num);
        if self.ents[ent_num].movetype != MOVETYPE_NOCLIP {
            self.ents[ent_num].movetype = MOVETYPE_NOCLIP;
            self.sv_client_printf(slot, PRINT_HIGH, "noclip ON\n");
        } else {
            self.ents[ent_num].movetype = MOVETYPE_WALK;
            self.sv_client_printf(slot, PRINT_HIGH, "noclip OFF\n");
        }
    }
    /// `SV_Kill_f`.
    pub fn sv_kill_f(&mut self, slot: usize, hooks: &mut dyn EngineHooks) {
        if self.background { return; }
        let ent_num = self.clients[slot].edict_num;
        if ent_num == 0 || !self.ent_valid(ent_num) { return; }
        if self.clients[slot].state != ClientState::Spawned {
            self.sv_client_printf(slot, PRINT_HIGH, "Can't suicide -- not connected!\n");
            return;
        }
        if self.ents[ent_num].health <= 0.0 {
            self.sv_client_printf(slot, PRINT_HIGH, "Can't suicide -- already dead!\n");
            return;
        }
        hooks.client_kill(ent_num);
    }
    /// `SV_Godmode_f`.
    pub fn sv_godmode_f(&mut self, slot: usize) {
        if !self.cfg.cheats || self.background || !self.cfg.allow_noclip { return; }
        let ent_num = self.clients[slot].edict_num;
        self.ensure_ent(ent_num);
        self.ents[ent_num].flags ^= FL_GODMODE;
        if self.ents[ent_num].flags & FL_GODMODE == 0 {
            self.sv_client_printf(slot, PRINT_HIGH, "godmode OFF\n");
        } else {
            self.sv_client_printf(slot, PRINT_HIGH, "godmode ON\n");
        }
    }
    /// `SV_Notarget_f`.
    pub fn sv_notarget_f(&mut self, slot: usize) {
        if !self.cfg.cheats || self.background { return; }
        let ent_num = self.clients[slot].edict_num;
        self.ensure_ent(ent_num);
        self.ents[ent_num].flags ^= FL_NOTARGET;
        if self.ents[ent_num].flags & FL_NOTARGET == 0 {
            self.sv_client_printf(slot, PRINT_HIGH, "notarget OFF\n");
        } else {
            self.sv_client_printf(slot, PRINT_HIGH, "notarget ON\n");
        }
    }
    /// `SV_SendBuildInfo_f`.
    pub fn sv_send_build_info_f(&mut self, slot: usize, hooks: &mut dyn EngineHooks) {
        let s = hooks.build_info();
        self.sv_client_printf(slot, PRINT_HIGH, &s.clone());
    }

    // --------------------------------------------------------- ent tools
    /// `SV_GetCrossEnt`: entity under the player's crosshair (trace + dot
    /// scan with box-clamped LOS), exactly the C selection loop.
    pub fn sv_get_cross_ent(&mut self, player: usize, hooks: &mut dyn EngineHooks) -> Option<usize> {
        self.ensure_ent(player);
        let (origin, view_ofs, v_angle) = {
            let e = &self.ents[player];
            (e.origin, e.view_ofs, e.v_angle)
        };
        let forward = hooks.angle_vectors(v_angle);
        let view_pos: Vec3 = [origin[0] + view_ofs[0], origin[1] + view_ofs[1], origin[2] + view_ofs[2]];
        let target: Vec3 = [view_pos[0] + forward[0] * 1000.0, view_pos[1] + forward[1] * 1000.0,
                            view_pos[2] + forward[2] * 1000.0];
        let trace = hooks.trace_move(view_pos, target, player);
        let mut closest = trace.ent;
        let dv: Vec3 = [view_pos[0] - trace.endpos[0], view_pos[1] - trace.endpos[1], view_pos[2] - trace.endpos[2]];
        let mut max_len = vec_len(dv) + 30.0;
        let mut fl_max_dot = 0.94f32;
        let num = self.num_entities;
        for i in 1..num {
            let idx = i as usize;
            if idx >= self.ents.len() { break; }
            let (free, solid, movetype, absmin, absmax, size) = {
                let e = &self.ents[idx];
                (e.free || !e.valid, e.solid, e.movetype, e.absmin, e.absmax, e.size)
            };
            if free { continue; }
            if solid == SOLID_BSP || movetype == MOVETYPE_PUSHSTEP { continue; }
            if movetype == MOVETYPE_FOLLOW { continue; }
            if idx == player { continue; }
            let vec_origin: Vec3 = [(absmin[0] + absmax[0]) * 0.5, (absmin[1] + absmax[1]) * 0.5,
                                    (absmin[2] + absmax[2]) * 0.5];
            let mut vec_los: Vec3 = [vec_origin[0] - view_pos[0], vec_origin[1] - view_pos[1],
                                     vec_origin[2] - view_pos[2]];
            let trace_len = vec_len(vec_los);
            if trace_len > max_len { continue; }
            let box_size: Vec3 = [size[0] * 0.5, size[1] * 0.5, size[2] * 0.5];
            for k in 0..3 {
                if vec_los[k] > box_size[k] { vec_los[k] -= box_size[k]; }
                else if vec_los[k] < -box_size[k] { vec_los[k] += box_size[k]; }
                else { vec_los[k] = 0.0; }
            }
            let l = vec_len(vec_los);
            if l <= 0.0 { continue; }
            vec_los = [vec_los[0] / l, vec_los[1] / l, vec_los[2] / l];
            let d = dot(vec_los, forward);
            if d <= fl_max_dot { continue; }
            let tr = hooks.trace_move(view_pos, vec_origin, player);
            let vt: Vec3 = [tr.endpos[0] - view_pos[0], tr.endpos[1] - view_pos[1], tr.endpos[2] - view_pos[2]];
            if vec_len(vt) + 30.0 < trace_len { continue; }
            closest = Some(idx);
            fl_max_dot = d;
            let _ = &mut max_len;
        }
        closest.filter(|&i| self.ent_valid(i))
    }
    /// `SV_EntList_f`.
    pub fn sv_ent_list_f(&mut self, slot: usize, args: &[String]) {
        let filter = cmd_arg(args, 1);
        let has_filter = args.len() > 1 && !filter.is_empty();
        let num = self.num_entities;
        for i in 0..num {
            let idx = i as usize;
            if idx >= self.ents.len() { break; }
            if !self.ent_valid(idx) { continue; }
            let e = self.ents[idx].clone();
            if has_filter
                && !str_icmp_ext(&filter, &e.classname)
                && !str_icmp_ext(&filter, &e.targetname) { continue; }
            let b = e.borigin();
            self.sv_client_printf(slot, PRINT_LOW, &format!("{:5} origin: {:.0} {:.0} {:.0}", i, e.origin[0], e.origin[1], e.origin[2]));
            self.sv_client_printf(slot, PRINT_LOW, &format!("{:5} borigin: {:.0} {:.0} {:.0}", i, b[0], b[1], b[2]));
            if !e.classname.is_empty() {
                self.sv_client_printf(slot, PRINT_LOW, &format!(", class: {}", e.classname));
            }
            if !e.globalname.is_empty() {
                self.sv_client_printf(slot, PRINT_LOW, &format!(", global: {}", e.globalname));
            }
            if !e.targetname.is_empty() {
                self.sv_client_printf(slot, PRINT_LOW, &format!(", name: {}", e.targetname));
            }
            if !e.target.is_empty() {
                self.sv_client_printf(slot, PRINT_LOW, &format!(", target: {}", e.target));
            }
            if !e.model.is_empty() {
                self.sv_client_printf(slot, PRINT_LOW, &format!(", model: {}", e.model));
            }
            self.sv_client_printf(slot, PRINT_LOW, "\n");
        }
    }
    /// `SV_EntFindSingle`: `<num>` | `!cross` | `!<num>_<serial>` | targetname pattern.
    pub fn sv_ent_find_single(&mut self, slot: usize, pattern: &str,
                              hooks: &mut dyn EngineHooks) -> Option<usize> {
        let num = self.num_entities;
        let idx: usize;
        if is_digit_str(pattern) {
            let i = q_atoi(pattern);
            if i < 0 || i >= num { return None; }
            idx = i as usize;
        } else if eq_ci(pattern, "!cross") {
            let player = self.clients[slot].edict_num;
            idx = self.sv_get_cross_ent(player, hooks)?;
        } else if let Some(rest) = pattern.strip_prefix('!') {
            let i = q_atoi(rest);
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let after = &rest[digits.len()..];
            let serial_str = after.strip_prefix('_')?;
            if i < 0 || i >= num { return None; }
            idx = i as usize;
            if idx >= self.ents.len() || self.ents[idx].serialnumber != q_atoi(serial_str) { return None; }
        } else {
            let start = (self.cfg.maxclients + 1).max(0) as usize;
            let mut found = None;
            for i in start..(num.max(0) as usize) {
                if i >= self.ents.len() { break; }
                if !self.ent_valid(i) { continue; }
                if str_icmp_ext(pattern, &self.ents[i].targetname) { found = Some(i); break; }
            }
            idx = found?;
        }
        if self.ent_valid(idx) { Some(idx) } else { None }
    }
    /// `SV_EntInfo_f`.
    pub fn sv_ent_info_f(&mut self, slot: usize, args: &[String], hooks: &mut dyn EngineHooks) {
        if args.len() != 2 {
            self.sv_client_printf(slot, PRINT_LOW, "Use ent_info <index|name|inst>\n");
            return;
        }
        let pat = cmd_arg(args, 1);
        let idx = match self.sv_ent_find_single(slot, &pat, hooks) { Some(i) => i, None => return };
        let e = self.ents[idx].clone();
        let b = e.borigin();
        let p = |s: String, me: &mut Self| me.sv_client_printf(slot, PRINT_LOW, &s);
        p(format!("origin: {:.0} {:.0} {:.0}\n", e.origin[0], e.origin[1], e.origin[2]), self);
        p(format!("angles: {:.0} {:.0} {:.0}\n", e.angles[0], e.angles[1], e.angles[2]), self);
        p(format!("borigin: {:.0} {:.0} {:.0}\n", b[0], b[1], b[2]), self);
        if !e.classname.is_empty() { p(format!("class: {}\n", e.classname), self); }
        if !e.globalname.is_empty() { p(format!("global: {}\n", e.globalname), self); }
        if !e.targetname.is_empty() { p(format!("name: {}\n", e.targetname), self); }
        if !e.target.is_empty() { p(format!("target: {}\n", e.target), self); }
        if !e.model.is_empty() { p(format!("model: {}\n", e.model), self); }
        p(format!("health: {:.0}\n", e.health), self);
        if e.gravity != 1.0 { p(format!("gravity: {:.2}\n", e.gravity), self); }
        p(format!("movetype: {}\n", e.movetype), self);
        p(format!("rendermode: {}\n", e.rendermode), self);
        p(format!("renderfx: {}\n", e.renderfx), self);
        p(format!("renderamt: {}\n", e.renderamt), self);
        p(format!("rendercolor: {} {} {}\n", e.rendercolor[0], e.rendercolor[1], e.rendercolor[2]), self);
        p(format!("maxspeed: {}\n", e.maxspeed), self);
        if e.solid != 0 { p(format!("solid: {}\n", e.solid), self); }
        p(format!("flags: 0x{:x}\n", e.flags), self);
        p(format!("spawnflags: 0x{:x}\n", e.spawnflags), self);
    }
    /// `SV_EntSendVars`.
    pub fn sv_ent_send_vars(&mut self, slot: usize, ent_idx: usize) {
        if ent_idx == 0 && !self.ent_valid(0) { /* C checks !ent only */ }
        if ent_idx >= self.ents.len() { return; }
        let e = self.ents[ent_idx].clone();
        let cmds: Vec<String> = vec![
            format!("set ent_last_name \"{}\"\n", e.targetname),
            format!("set ent_last_num {}\n", ent_idx),
            format!("set ent_last_inst !{}_{}\n", ent_idx, e.serialnumber),
            format!("set ent_last_origin \"{:.6} {:.6} {:.6}\"\n", e.origin[0], e.origin[1], e.origin[2]),
            format!("set ent_last_class \"{}\"\n", e.classname),
            "ent_getvars_cb\n".to_string(),
        ];
        for c in cmds { self.stufftext(slot, &c); }
    }
    /// `SV_EntGetVars_f`.
    pub fn sv_ent_get_vars_f(&mut self, slot: usize, args: &[String], hooks: &mut dyn EngineHooks) {
        if args.len() != 2 {
            self.sv_client_printf(slot, PRINT_LOW, "Use ent_getvars <index|name|inst>\n");
            return;
        }
        let pat = cmd_arg(args, 1);
        let idx = match self.sv_ent_find_single(slot, &pat, hooks) { Some(i) => i, None => return };
        self.sv_ent_send_vars(slot, idx);
    }
    /// `SV_EntFire_f`.
    pub fn sv_ent_fire_f(&mut self, slot: usize, args: &[String], hooks: &mut dyn EngineHooks) {
        if args.len() < 3 {
            self.sv_client_printf(slot, PRINT_LOW,
                "Use ent_fire <index||pattern> <command> [<values>]\nUse ent_fire 0 help to get command list\n");
            return;
        }
        let target = cmd_arg(args, 1);
        let mut single = true;
        let mut i: i32;
        if is_digit_str(&target) {
            i = q_atoi(&target);
            if i < 0 || i >= self.num_entities { return; }
        } else if eq_ci(&target, "!cross") {
            let player = self.clients[slot].edict_num;
            match self.sv_get_cross_ent(player, hooks) {
                Some(idx) => { i = idx as i32; }
                None => return,
            }
        } else if target.starts_with('!') {
            let rest = &target[1..];
            i = q_atoi(rest);
            let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
            let after = &rest[digits.len()..];
            let serial_str = match after.strip_prefix('_') { Some(s) => s, None => return };
            if i < 0 || i >= self.num_entities { return; }
            if (i as usize) >= self.ents.len() || self.ents[i as usize].serialnumber != q_atoi(serial_str) { return; }
        } else {
            single = false;
            i = self.cfg.maxclients + 1;
        }
        let cmd_name = cmd_arg(args, 2);
        let arg = |n: usize| cmd_arg(args, n);
        let maxfire = self.cfg.enttools_maxfire;
        let player_ent = self.clients[slot].edict_num;
        let player_angles = if player_ent > 0 && player_ent < self.ents.len() {
            self.ents[player_ent].angles
        } else { [0.0; 3] };
        let player_origin = if player_ent > 0 && player_ent < self.ents.len() {
            self.ents[player_ent].origin
        } else { [0.0; 3] };
        let mut count = 0i32;
        while i < self.num_entities && count < maxfire {
            let idx = i as usize;
            if !self.ent_valid(idx) {
                if single { break; }
                i += 1;
                continue;
            }
            if !single {
                let (tn, cn) = (self.ents[idx].targetname.clone(), self.ents[idx].classname.clone());
                if !str_icmp_ext(&target, &tn) && !str_icmp_ext(&target, &cn) { i += 1; continue; }
            }
            self.sv_client_printf(slot, PRINT_LOW, &format!("entity {}\n", i));
            count += 1;
            let c = cmd_name.as_str();
            if eq_ci(c, "health") {
                self.ents[idx].health = q_atoi(&arg(3)) as f32;
            } else if eq_ci(c, "gravity") {
                self.ents[idx].gravity = q_atof(&arg(3)) as f32;
            } else if eq_ci(c, "movetype") {
                self.ents[idx].movetype = q_atoi(&arg(3));
            } else if eq_ci(c, "solid") {
                self.ents[idx].solid = q_atoi(&arg(3));
            } else if eq_ci(c, "rename") {
                self.ents[idx].targetname = arg(3);
            } else if eq_ci(c, "settarget") {
                self.ents[idx].target = arg(3);
            } else if eq_ci(c, "setmodel") {
                hooks.set_model(idx, &arg(3));
            } else if eq_ci(c, "set") {
                if args.len() != 5 { return; }
                let handled = hooks.key_value(idx, &self.ents[idx].classname.clone(), &arg(3), &arg(4));
                if handled { self.sv_client_printf(slot, PRINT_LOW, "value set successfully!\n"); }
            } else if eq_ci(c, "touch") {
                if args.len() == 4 {
                    let pat = arg(3);
                    if let Some(other) = self.sv_ent_find_single(slot, &pat, hooks) {
                        if self.ents[other].has_private_data { hooks.touch(idx, other); }
                    }
                } else { hooks.touch(idx, player_ent); }
            } else if eq_ci(c, "use") {
                if args.len() == 4 {
                    let pat = arg(3);
                    if let Some(other) = self.sv_ent_find_single(slot, &pat, hooks) {
                        if self.ents[other].has_private_data { hooks.pfn_use(idx, other); }
                    }
                } else { hooks.pfn_use(idx, player_ent); }
            } else if eq_ci(c, "movehere") {
                let yaw = deg2rad(player_angles[1]);
                let e = &mut self.ents[idx];
                e.origin[2] = player_origin[2] + 25.0;
                e.origin[1] = player_origin[1] + 100.0 * yaw.sin();
                e.origin[0] = player_origin[0] + 100.0 * yaw.cos();
                hooks.link_edict(idx, true);
            } else if eq_ci(c, "drop2floor") {
                hooks.drop_to_floor(idx);
            } else if eq_ci(c, "moveup") {
                let mut dist: f32 = 25.0;
                if args.len() >= 4 { dist = q_atof(&arg(3)) as f32; }
                self.ents[idx].origin[2] += dist;
                if args.len() >= 5 {
                    let d2 = q_atof(&arg(4)) as f32;
                    let yaw = deg2rad(player_angles[1]);
                    self.ents[idx].origin[0] += d2 * yaw.cos();
                    self.ents[idx].origin[1] += d2 * yaw.sin();
                }
            } else if eq_ci(c, "becomeowner") {
                self.ents[idx].owner = if args.len() == 4 {
                    let pat = arg(3); self.sv_ent_find_single(slot, &pat, hooks)
                } else { Some(player_ent) };
            } else if eq_ci(c, "becomeenemy") {
                self.ents[idx].enemy = if args.len() == 4 {
                    let pat = arg(3); self.sv_ent_find_single(slot, &pat, hooks)
                } else { Some(player_ent) };
            } else if eq_ci(c, "becomeaiment") {
                self.ents[idx].aiment = if args.len() == 4 {
                    let pat = arg(3); self.sv_ent_find_single(slot, &pat, hooks)
                } else { Some(player_ent) };
            } else if eq_ci(c, "hullmin") {
                if args.len() != 6 { return; }
                self.ents[idx].mins = [q_atof(&arg(3)) as f32, q_atof(&arg(4)) as f32, q_atof(&arg(5)) as f32];
            } else if eq_ci(c, "hullmax") {
                if args.len() != 6 { return; }
                self.ents[idx].maxs = [q_atof(&arg(3)) as f32, q_atof(&arg(4)) as f32, q_atof(&arg(5)) as f32];
            } else if eq_ci(c, "rendercolor") {
                if args.len() != 6 { return; }
                self.ents[idx].rendercolor = [q_atof(&arg(3)) as f32, q_atof(&arg(4)) as f32, q_atof(&arg(5)) as f32];
            } else if eq_ci(c, "renderamt") {
                self.ents[idx].renderamt = q_atof(&arg(3)) as f32;
            } else if eq_ci(c, "renderfx") {
                self.ents[idx].renderfx = q_atoi(&arg(3));
            } else if eq_ci(c, "rendermode") {
                self.ents[idx].rendermode = q_atoi(&arg(3));
            } else if eq_ci(c, "angles") {
                self.ents[idx].angles = [q_atof(&arg(3)) as f32, q_atof(&arg(4)) as f32, q_atof(&arg(5)) as f32];
            } else if eq_ci(c, "setflag") {
                let n = q_atoi(&arg(3));
                if (0..32).contains(&n) { self.ents[idx].flags |= 1u32 << n; }
                let f = self.ents[idx].flags;
                self.sv_client_printf(slot, PRINT_LOW, &format!("flags set to 0x{:x}\n", f));
            } else if eq_ci(c, "clearflag") {
                let n = q_atoi(&arg(3));
                if (0..32).contains(&n) { self.ents[idx].flags &= !(1u32 << n); }
                let f = self.ents[idx].flags;
                self.sv_client_printf(slot, PRINT_LOW, &format!("flags set to 0x{:x}\n", f));
            } else if eq_ci(c, "setspawnflag") {
                let n = q_atoi(&arg(3));
                if (0..32).contains(&n) { self.ents[idx].spawnflags |= 1u32 << n; }
                let f = self.ents[idx].spawnflags;
                self.sv_client_printf(slot, PRINT_LOW, &format!("spawnflags set to 0x{:x}\n", f));
            } else if eq_ci(c, "clearspawnflag") {
                let n = q_atoi(&arg(3));
                if (0..32).contains(&n) { self.ents[idx].spawnflags &= !(1u32 << n); }
                // C prints ent->v.flags here (bug kept faithful)
                let f = self.ents[idx].flags;
                self.sv_client_printf(slot, PRINT_LOW, &format!("spawnflags set to 0x{:x}\n", f));
            } else if eq_ci(c, "help") {
                self.sv_client_printf(slot, PRINT_LOW, ENT_FIRE_HELP);
                return;
            } else {
                self.sv_client_printf(slot, PRINT_LOW,
                    &format!("Unknown command {}!\nUse \"ent_fire 0 help\" to list commands.\n", cmd_name));
                return;
            }
            if single { break; }
            i += 1;
        }
    }
    /// `SV_EntCreate_f`.
    pub fn sv_ent_create_f(&mut self, slot: usize, args: &[String], hooks: &mut dyn EngineHooks) {
        if args.len() < 2 {
            self.sv_client_printf(slot, PRINT_LOW, "Use ent_create <classname> <key1> <value1> <key2> <value2> ...\n");
            return;
        }
        let classname = cmd_arg(args, 1);
        let mut ent = hooks.alloc_private_data(0, &classname);
        if ent.is_none() && hooks.has_create_entity() {
            if let Some(e) = hooks.alloc_edict() {
                self.ensure_ent(e);
                self.ents[e].classname = classname.clone();
                if hooks.create_entity(e, &classname) == -1 {
                    let free_now = e < self.ents.len() && !self.ents[e].free;
                    if free_now { hooks.free_edict(e); }
                    ent = None;
                } else { ent = Some(e); }
            }
        }
        if ent.is_none() && hooks.has_create_restore() {
            ent = hooks.create_entities_in_restore_list(&classname);
        }
        let ent_idx = match ent {
            Some(e) => e,
            None => {
                self.sv_client_printf(slot, PRINT_LOW, "Invalid entity!\n");
                return;
            }
        };
        self.ensure_ent(ent_idx);
        self.ents[ent_idx].valid = true;
        if self.ents[ent_idx].classname.is_empty() { self.ents[ent_idx].classname = classname.clone(); }
        let player_ent = self.clients[slot].edict_num;
        let (porigin, pangles) = if player_ent > 0 && player_ent < self.ents.len() {
            (self.ents[player_ent].origin, self.ents[player_ent].angles)
        } else { ([0.0; 3], [0.0; 3]) };
        let (yaw_s, yaw_c) = deg2rad(pangles[1]).sin_cos();
        {
            let e = &mut self.ents[ent_idx];
            e.origin[2] = porigin[2] + 25.0;
            e.origin[1] = porigin[1] + 100.0 * yaw_s;
            e.origin[0] = porigin[0] + 100.0 * yaw_c;
        }
        hooks.link_edict(ent_idx, false);
        // pre-spawn keyvalues until "|" separator
        let mut i = 2usize;
        while i + 1 < args.len() {
            if args[i] == "|" { break; }
            let (k, v) = (args[i].clone(), args[i + 1].clone());
            let cls = self.ents[ent_idx].classname.clone();
            if hooks.key_value(ent_idx, &cls, &k, &v) {
                self.sv_client_printf(slot, PRINT_LOW, &format!("value \"{}\" set to \"{}\"!\n", k, v));
            }
            i += 2;
        }
        if self.ents[ent_idx].targetname.is_empty() {
            let cname = self.clients[slot].name.clone();
            let userid = self.clients[slot].userid;
            let mut clientname = String::new();
            for ch in cname.chars() {
                let lc = ch.to_ascii_lowercase();
                clientname.push(if lc.is_ascii_lowercase() { lc } else { '_' });
            }
            let newname = format!("{}_{}_e{}", clientname, userid, ent_idx).to_ascii_lowercase();
            self.ents[ent_idx].targetname = newname;
            self.sv_ent_send_vars(slot, ent_idx);
        }
        let tn = self.ents[ent_idx].targetname.clone();
        self.sv_client_printf(slot, PRINT_LOW,
            &format!("Created {}: {}, targetname {}\n", ent_idx, classname, tn));
        hooks.spawn_ent(ent_idx);
        hooks.drop_to_floor(ent_idx);
        hooks.think_ent(ent_idx);
        hooks.drop_to_floor(ent_idx);
        // post-spawn keyvalues (after the "|" separator)
        let mut j = i + 1;
        while j + 1 < args.len() {
            let (k, v) = (args[j].clone(), args[j + 1].clone());
            let cls = self.ents[ent_idx].classname.clone();
            if hooks.key_value(ent_idx, &cls, &k, &v) {
                self.sv_client_printf(slot, PRINT_LOW, &format!("value \"{}\" set to \"{}\"!\n", k, v));
            }
            j += 2;
        }
    }

    // ---------------------------------------------------- client commands
    /// `SV_ExecuteClientCommand`: ucmds → enttools (gated) → game DLL.
    pub fn sv_execute_client_command(&mut self, slot: usize, s: &str,
                                     transport: &mut dyn Transport, hooks: &mut dyn EngineHooks) {
        if slot >= self.clients.len() { return; }
        self.set_current(slot);
        let args = cmd_tokenize(s);
        if args.is_empty() { return; }
        let name = args[0].clone();
        let mut matched = true;
        match name.as_str() {
            "new" => self.sv_new_f(slot, transport, hooks),
            "god" => self.sv_godmode_f(slot),
            "begin" => self.sv_begin_f(slot, &args, transport, hooks),
            "pause" => self.sv_pause_f(slot, hooks),
            "noclip" => self.sv_noclip_f(slot),
            "sendres" => self.sv_send_res_f(slot, hooks),
            "notarget" => self.sv_notarget_f(slot),
            "baselines" => self.sv_baselines_f(slot, &args, transport, hooks),
            "deltainfo" => self.sv_delta_info_f(slot, &args, transport, hooks),
            "info" => self.sv_show_serverinfo_f(slot, hooks),
            "modellist" => self.sv_write_models_f(slot, &args, transport, hooks),
            "soundlist" => self.sv_write_sounds_f(slot, &args, transport, hooks),
            "eventlist" => self.sv_write_events_f(slot, &args, transport, hooks),
            "disconnect" => self.sv_disconnect_f(slot, transport, hooks),
            "usermsgs" => self.sv_user_messages_f(slot, &args, transport, hooks),
            "lightstyles" => self.sv_write_lightstyles_f(slot, &args, transport, hooks),
            "getresourcelist" => self.sv_send_resource_list_f(slot, hooks),
            "continueloading" => self.sv_continue_loading_f(slot, transport, hooks),
            "kill" => self.sv_kill_f(slot, hooks),
            "_sv_build_info" => self.sv_send_build_info_f(slot, hooks),
            _ => { matched = false; }
        }
        if matched { return; }
        if self.cfg.enttools_enable && !self.background {
            let mut enttool_matched = true;
            match name.as_str() {
                "ent_list" => self.sv_ent_list_f(slot, &args),
                "ent_info" => self.sv_ent_info_f(slot, &args, hooks),
                "ent_fire" => self.sv_ent_fire_f(slot, &args, hooks),
                "ent_create" => self.sv_ent_create_f(slot, &args, hooks),
                "ent_getvars" => self.sv_ent_get_vars_f(slot, &args, hooks),
                _ => { enttool_matched = false; }
            }
            if enttool_matched {
                let id_str = self.sv_get_client_id_string(Some(slot), transport);
                let uname = info_value_for_key(&self.clients[slot].userinfo.clone(), "name");
                let uid = self.clients[slot].userid;
                let adr = transport.adr_to_string(&self.clients[slot].remote.clone());
                hooks.log(&format!("\"{}<{}><{}><>\" performed: {}\n", uname, uid, id_str, s));
                let _ = adr;
                return;
            }
        }
        if self.state_active {
            let is_full_update = name == "fullupdate";
            let ent_num = self.clients[slot].edict_num;
            hooks.client_command(ent_num, &args);
            if is_full_update {
                hooks.restart_ambient_sounds();
                hooks.restart_decals();
                hooks.restart_static_ents();
                self.sv_refresh_userinfo();
            }
        }
    }

    // ------------------------------------------------- connectionless input
    /// `SV_ConnectionlessPacket`: `packet` includes the 4×0xFF (-1) prefix.
    pub fn sv_connectionless_packet(&mut self, from: &NetAddr, packet: &[u8],
                                    transport: &mut dyn Transport, hooks: &mut dyn EngineHooks) {
        if transport.is_banned(from) { return; } // SV_CheckIP
        let body: &[u8] = if packet.len() >= 4 { &packet[4..] } else { &packet[..] };
        let mut reader = BitReader::from_slice(body);
        let line = reader.read_string_line();
        let args = cmd_tokenize(&line);
        if args.is_empty() { return; }
        hooks.log(&format!("SV_ConnectionlessPacket: {} : {}", transport.adr_to_string(from), args[0]));
        match args[0].as_str() {
            "ping" => self.sv_ping(from, transport),
            "ack" => self.sv_ack(from, transport, hooks),
            "status" => self.sv_status(from, transport),
            "info" => { let v = q_atoi(&cmd_arg(&args, 1)); self.sv_info(from, v, transport); }
            "getchallenge" => { self.sv_get_challenge(from, transport); }
            "connect" => self.sv_direct_connect(from, &args, transport, hooks),
            "rcon" => self.sv_remote_command(from, &args, transport, hooks),
            "netinfo" => self.sv_build_net_answer(from, &args, transport),
            "s" => transport.add_to_master(from, &line),
            "TSource" => self.sv_tsource_engine_query(from, transport, hooks),
            "c" => {
                if let Some(to) = transport.string_to_adr(&cmd_arg(&args, 1)) {
                    let pv = self.cfg.protocol_version;
                    self.sv_info(&to, pv, transport);
                }
            }
            "i" => transport.out_of_band_print(from, "j"),
            _ => {
                match hooks.connectionless_packet(from, &line, &args) {
                    Some(reply) => {
                        if !reply.is_empty() { transport.out_of_band(from, &reply); }
                    }
                    None => {
                        hooks.log(&format!("bad connectionless packet from {}:\n{}", transport.adr_to_string(from), line));
                    }
                }
            }
        }
    }

    // ----------------------------------------------------- clc_* parsing
    /// `SV_ParseClientMove`.
    pub fn sv_parse_client_move(&mut self, slot: usize, reader: &mut BitReader,
                                transport: &mut dyn Transport, hooks: &mut dyn EngineHooks) {
        if self.clients[slot].frames.is_empty() { return; }
        let backup = self.update_backup;
        let mask = self.backup_mask();
        let frame_idx = ((self.clients[slot].incoming_acknowledged & mask) as usize) % backup.max(1);
        let _ = frame_idx;
        let player = self.clients[slot].edict_num;
        self.ensure_ent(player);

        let key = reader.real_bytes_read();
        let checksum1 = reader.read_byte() as i32;
        self.clients[slot].packet_loss = reader.read_byte();
        let numbackup = reader.read_byte() as i32;
        let newcmds = reader.read_byte() as i32;
        let numcmds = numbackup + newcmds;
        self.net_drop += 1 - newcmds;

        if numcmds < 0 || numcmds > 28 {
            let nm = self.clients[slot].name.clone();
            hooks.log(&format!("{} sent too many commands: {}", nm, numcmds));
            self.sv_drop_client(slot, transport, hooks);
            return;
        }

        let mut cmds: Vec<UserCmd> = vec![UserCmd::default(); 32];
        let mut from_cmd = UserCmd::default(); // nullcmd baseline
        let mut i = numcmds - 1;
        while i >= 0 {
            let to = &mut cmds[i as usize];
            hooks.read_delta_usercmd(reader, &from_cmd.clone(), to);
            from_cmd = cmds[i as usize];
            i -= 1;
        }

        if self.clients[slot].state != ClientState::Spawned {
            self.clients[slot].delta_sequence = -1;
            return;
        }

        // checksum over the move block (native-endian C path uses the byte CRC)
        let size = reader.real_bytes_read().saturating_sub(key).saturating_sub(1);
        let start = (key + 1).min(reader.data.len());
        let end = (start + size).min(reader.data.len());
        let seq = self.clients[slot].incoming_sequence;
        let checksum2 = crc32_block_sequence(&reader.data[start..end], seq) as i32;
        if checksum2 != checksum1 {
            let nm = self.clients[slot].name.clone();
            hooks.log(&format!("SV_UserMove: failed command checksum for {} ({} != {})", nm, checksum2, checksum1));
            return;
        }

        let frozen = player > 0 && player < self.ents.len() && (self.ents[player].flags & FL_FROZEN) != 0;
        let in_game = hooks.is_in_game();
        if self.paused || self.loadgame || self.background || !in_game || frozen {
            for c in cmds.iter_mut().take(newcmds.max(0) as usize) {
                c.msec = 0; c.forwardmove = 0.0; c.sidemove = 0.0; c.upmove = 0.0; c.buttons = 0;
                if frozen || self.background { c.impulse = 0; }
                if player > 0 && player < self.ents.len() {
                    self.ents[player].v_angle = c.viewangles;
                }
            }
            self.net_drop = 0;
        } else if player > 0 && player < self.ents.len() && self.ents[player].fixangle == 0 {
            self.ents[player].v_angle = cmds[0].viewangles;
        }

        if player > 0 && player < self.ents.len() {
            self.ents[player].button = cmds[0].buttons as i32;
            self.ents[player].light_level = cmds[0].lightlevel as i32;
        }

        self.sv_establish_time_base(slot, &cmds, self.net_drop, numbackup, newcmds);

        if self.net_drop < 24 {
            while self.net_drop > numbackup {
                let last = self.clients[slot].lastcmd;
                hooks.run_cmd(slot, &last, 0);
                self.net_drop -= 1;
            }
            while self.net_drop > 0 {
                let i = self.net_drop + newcmds - 1;
                let seq = self.clients[slot].incoming_sequence - i;
                let c = cmds[(i.max(0) as usize).min(cmds.len() - 1)];
                hooks.run_cmd(slot, &c, seq);
                self.net_drop -= 1;
            }
        }
        let mut i = newcmds - 1;
        while i >= 0 {
            let seq = self.clients[slot].incoming_sequence - i;
            let c = cmds[i as usize];
            hooks.run_cmd(slot, &c, seq);
            i -= 1;
        }

        {
            let cl = &mut self.clients[slot];
            cl.lastcmd = cmds[0];
            cl.lastcmd.buttons = 0; // avoid multiple fires on lag
        }
        // frame->latency -= lastcmd.msec * 0.5 / 1000, clamped at 0
        let msec = self.clients[slot].lastcmd.msec as f32;
        if frame_idx < self.clients[slot].frames.len() {
            let f = &mut self.clients[slot].frames[frame_idx];
            f.latency = (f.latency - msec * 0.5 / 1000.0).max(0.0);
        }
        if player > 0 && player < self.ents.len() {
            let limit = (self.time + self.frametime) as f32;
            if self.ents[player].animtime > limit { self.ents[player].animtime = limit; }
        }
    }
    /// `SV_ParseResourceList`.
    pub fn sv_parse_resource_list(&mut self, slot: usize, reader: &mut BitReader,
                                  transport: &mut dyn Transport, hooks: &mut dyn EngineHooks) {
        if self.cfg.allow_fragment {
            let fname = reader.read_string();
            hooks.create_file_fragments(slot, &fname);
            hooks.frag_send(slot);
        } else {
            self.sv_client_printf(slot, PRINT_HIGH, "Direct download not allowed on this sever\n");
            self.sv_drop_client(slot, transport, hooks);
        }
    }
    /// `SV_ParseCvarValue`.
    pub fn sv_parse_cvar_value(&mut self, slot: usize, reader: &mut BitReader,
                               hooks: &mut dyn EngineHooks) {
        let value = reader.read_string();
        let ent_num = self.clients[slot].edict_num;
        hooks.cvar_value(ent_num, &value);
    }
    /// `SV_ParseCvarValue2`.
    pub fn sv_parse_cvar_value2(&mut self, slot: usize, reader: &mut BitReader,
                                hooks: &mut dyn EngineHooks) {
        let request_id = reader.read_long();
        let name = reader.read_string();
        let value = reader.read_string();
        let ent_num = self.clients[slot].edict_num;
        hooks.cvar_value2(ent_num, request_id, &name, &value);
    }
    /// `SV_ExecuteClientMessage`: clc_* loop for one client packet.
    pub fn sv_execute_client_message(&mut self, slot: usize, packet: &[u8],
                                     transport: &mut dyn Transport, hooks: &mut dyn EngineHooks) {
        if slot >= self.clients.len() { return; }
        let backup = self.update_backup.max(1);
        let mask = self.backup_mask();
        let frame_idx = ((self.clients[slot].incoming_acknowledged & mask) as usize) % backup;
        // ping-time bookkeeping (before the loop, like C)
        {
            let (realtime, cl_updaterate, lastconnect) = (
                self.realtime, self.clients[slot].cl_updaterate, self.clients[slot].lastconnect);
            if frame_idx < self.clients[slot].frames.len() {
                let f = &mut self.clients[slot].frames[frame_idx];
                f.ping_time = realtime as f32 - f.senttime - cl_updaterate;
                if f.senttime == 0.0 { f.latency = 0.0; f.ping_time = 0.0; }
                if (realtime - lastconnect) < 2.0 && f.latency > 0.0 {
                    f.latency = 0.0; f.ping_time = 0.0;
                }
            }
        }
        let lat = self.sv_calc_client_time(slot);
        self.clients[slot].latency = lat;
        self.clients[slot].delta_sequence = -1;
        self.set_current(slot);

        let mut reader = BitReader::from_slice(packet);
        self.execute_client_message_loop(slot, &mut reader, transport, hooks);
    }
    fn execute_client_message_loop(&mut self, slot: usize, reader: &mut BitReader,
                                   transport: &mut dyn Transport, hooks: &mut dyn EngineHooks) {
        let mut string_cmd_count = 0i32;
        let mut move_issued = false;
        while self.clients[slot].state != ClientState::Zombie {
            if reader.check_overflow() {
                hooks.log("SV_ReadClientMessage: clc_bad");
                self.sv_drop_client(slot, transport, hooks);
                return;
            }
            if reader.num_bits_left() < 8 { break; }
            let c = reader.read_byte();
            match c {
                CLC_NOP => {}
                CLC_USERINFO => {
                    let s = reader.read_string();
                    self.sv_userinfo_changed(slot, &s, hooks);
                }
                CLC_DELTA => {
                    self.clients[slot].delta_sequence = reader.read_byte() as i32;
                }
                CLC_MOVE => {
                    if move_issued { return; } // cheat attempt
                    move_issued = true;
                    self.sv_parse_client_move(slot, reader, transport, hooks);
                }
                CLC_STRINGCMD => {
                    let s = reader.read_string();
                    string_cmd_count += 1;
                    if string_cmd_count < 8 {
                        self.sv_execute_client_command(slot, &s, transport, hooks);
                    }
                    if self.clients[slot].state == ClientState::Zombie { return; }
                }
                CLC_RESOURCELIST => self.sv_parse_resource_list(slot, reader, transport, hooks),
                CLC_REQUESTCVARVALUE => self.sv_parse_cvar_value(slot, reader, hooks),
                CLC_REQUESTCVARVALUE2 => self.sv_parse_cvar_value2(slot, reader, hooks),
                _ => {
                    hooks.log("SV_ReadClientMessage: clc_bad");
                    self.sv_drop_client(slot, transport, hooks);
                    return;
                }
            }
        }
    }
}

pub const ENT_FIRE_HELP: &str = "Available commands:\n\
Set fields:\n\
        (Only set entity field, does not call any functions)\n\
    health\n\
    gravity\n\
    movetype\n\
    solid\n\
    rendermode\n\
    rendercolor (vector)\n\
    renderfx\n\
    renderamt\n\
    hullmin (vector)\n\
    hullmax (vector)\n\
Actions\n\
    rename: set entity targetname\n\
    settarget: set entity target (only targetnames)\n\
    setmodel: set entity model\n\
    set: set <key> <value> by server library\n\
        See game FGD to get list.\n\
        command takes two arguments\n\
    touch: touch entity by current player.\n\
    use: use entity by current player.\n\
    movehere: place entity in player fov.\n\
    drop2floor: place entity to nearest floor surface\n\
    moveup: move entity to 25 units up\n\
Flags:\n\
        (Set/clear specified flag bit, arg is bit number)\n\
    setflag\n\
    clearflag\n\
    setspawnflag\n\
    clearspawnflag\n\
";

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecTransport {
        prints: Vec<String>,
        packets: Vec<Vec<u8>>,
        oob: Vec<Vec<u8>>,
        banned: bool,
    }
    impl Transport for RecTransport {
        fn out_of_band_print(&mut self, from: &NetAddr, msg: &str) {
            self.prints.push(format!("{}:{}", from.ip, msg));
        }
        fn out_of_band(&mut self, from: &NetAddr, data: &[u8]) {
            self.oob.push(format!("{}:", from.ip).into_bytes());
            self.oob.last_mut().unwrap().extend_from_slice(data);
        }
        fn send_packet(&mut self, _from: &NetAddr, data: &[u8]) { self.packets.push(data.to_vec()); }
        fn is_banned(&self, _adr: &NetAddr) -> bool { self.banned }
    }

    #[derive(Default)]
    struct RecHooks {
        run_cmds: Vec<i32>,
        executed: Vec<String>,
        client_commands: Vec<Vec<String>>,
        frags: Vec<String>,
        killed: bool,
        cvar2: Vec<(i32, String, String)>,
        disconnects: Vec<usize>,
        connects: Vec<usize>,
        reject: bool,
    }
    impl EngineHooks for RecHooks {
        fn client_connect(&mut self, ent: usize, _name: &str, _addr: &str, _ui: &mut String) -> (bool, String) {
            self.connects.push(ent);
            if self.reject { (false, "banned".into()) } else { (true, String::new()) }
        }
        fn client_disconnect(&mut self, ent: usize) { self.disconnects.push(ent); }
        fn client_kill(&mut self, _ent: usize) { self.killed = true; }
        fn client_command(&mut self, _ent: usize, args: &[String]) { self.client_commands.push(args.to_vec()); }
        fn execute_string(&mut self, cmd: &str) { self.executed.push(cmd.to_string()); }
        fn run_cmd(&mut self, _slot: usize, _cmd: &UserCmd, seq: i32) { self.run_cmds.push(seq); }
        fn read_delta_usercmd(&mut self, _r: &mut BitReader, from: &UserCmd, to: &mut UserCmd) { *to = *from; }
        fn cvar_value2(&mut self, _e: usize, id: i32, n: &str, v: &str) {
            self.cvar2.push((id, n.into(), v.into()));
        }
        fn create_file_fragments(&mut self, _s: usize, f: &str) { self.frags.push(f.into()); }
        fn file_exists(&mut self, path: &str, _s: bool) -> bool { path != "missing.mdl" }
        fn load_file(&mut self, name: &str) -> Option<String> {
            if name == "reslist.txt" { Some("sound/a.wav missing.mdl sound/b.wav\n".into()) } else { None }
        }
        fn model_index(&mut self, _p: &str) -> i32 { 7 }
        fn delta_table_num_fields(&mut self, _t: i32) -> i32 { 0 }
    }

    fn server(maxclients: i32) -> Server {
        let mut cfg = ServerConfig::default();
        cfg.maxclients = maxclients;
        cfg.map_name = "crossfire".into();
        cfg.serverinfo = "\\hostname\\test".into();
        let mut s = Server::new(cfg);
        s.initialized = true;
        s
    }
    fn connect_args(version: i32, qport: i32, challenge: i32, userinfo: &str, ext: i32, ua: &str) -> Vec<String> {
        vec!["connect".into(), version.to_string(), qport.to_string(),
             challenge.to_string(), userinfo.to_string(), ext.to_string(), ua.to_string()]
    }

    #[test]
    fn challenge_reused_for_same_addr() {
        let mut s = server(2);
        let mut t = RecTransport::default();
        let from = NetAddr::new("1.2.3.4", 27015);
        let c1 = s.sv_get_challenge(&from, &mut t);
        let c2 = s.sv_get_challenge(&from, &mut t);
        assert_eq!(c1, c2);
        assert!(t.prints.iter().any(|p| p.contains(&format!("challenge {}", c1))));
        let from2 = NetAddr::new("5.6.7.8", 27015);
        let c3 = s.sv_get_challenge(&from2, &mut t);
        assert_ne!(c1, c3);
    }

    #[test]
    fn direct_connect_local_and_version_reject() {
        let mut s = server(2);
        let mut t = RecTransport::default();
        let mut h = RecHooks::default();
        let from = NetAddr::new("127.0.0.1", 27015);
        // wrong version rejected with protocol message + disconnect
        s.sv_direct_connect(&from, &connect_args(47, 1, 0, "\\name\\x", 0, ""), &mut t, &mut h);
        assert!(t.prints.iter().any(|p| p.contains("protocol version 48")));
        // good local connect (no challenge needed)
        let ui = "\\name\\player1\\rate\\5000\\cl_updaterate\\20";
        s.sv_direct_connect(&from, &connect_args(48, 111, 0, ui, 1, "\\i\\abc123"), &mut t, &mut h);
        let cl = &s.clients[0];
        assert_eq!(cl.state, ClientState::Connected);
        assert_eq!(cl.name, "player1");
        assert_eq!(cl.rate, 5000);
        assert_eq!(cl.cl_updaterate, 0.05);
        assert!(cl.compress);
        assert_eq!(cl.won_id, 0xabc123);
        assert_eq!(cl.userid, 1);
        assert!(t.prints.iter().any(|p| p.contains("client_connect 1")));
        // userinfo got forced ip key
        assert_eq!(info_value_for_key(&cl.userinfo, "ip"), "127.0.0.1:27015");
    }

    #[test]
    fn direct_connect_remote_needs_challenge_and_password() {
        let mut s = server(2);
        s.cfg.password = "secret".into();
        let mut t = RecTransport::default();
        let mut h = RecHooks::default();
        let from = NetAddr::new("9.9.9.9", 27015);
        let cw = s.sv_get_challenge(&from, &mut t);
        // bad challenge
        s.sv_direct_connect(&from, &connect_args(48, 1, cw + 1, "\\password\\secret", 0, ""), &mut t, &mut h);
        assert_eq!(s.clients[0].state, ClientState::Free);
        // good challenge, wrong password
        s.sv_direct_connect(&from, &connect_args(48, 1, cw, "\\password\\wrong", 0, ""), &mut t, &mut h);
        assert_eq!(s.clients[0].state, ClientState::Free);
        // good challenge, right password
        s.sv_direct_connect(&from, &connect_args(48, 1, cw, "\\password\\secret\\name\\p2", 0, ""), &mut t, &mut h);
        assert_eq!(s.clients[0].state, ClientState::Connected);
        assert_eq!(s.clients[0].name, "p2");
        assert_eq!(info_value_for_key(&s.clients[0].userinfo, "password"), "");
    }

    #[test]
    fn full_signon_flow_new_begin() {
        let mut s = server(2);
        s.state_active = true;
        s.spawncount = 3;
        let mut t = RecTransport::default();
        let mut h = RecHooks::default();
        let from = NetAddr::new("127.0.0.1", 27015);
        s.sv_direct_connect(&from, &connect_args(48, 7, 0, "\\name\\hero", 0, ""), &mut t, &mut h);
        // new -> serverdata + stufftext modellist (download off)
        s.sv_execute_client_command(0, "new", &mut t, &mut h);
        assert!(!s.clients[0].outgoing.data.is_empty());
        // Wire format is LSB-first bitstream: serverdata's 1-bit background flag
        // shifts the following stufftext off byte alignment, so decode, don't grep raw bytes.
        let mut r = BitReader::new(s.clients[0].outgoing.data.clone());
        assert_eq!(r.read_byte(), SVC_SERVERDATA);
        assert_eq!(r.read_long(), s.cfg.protocol_version);
        assert_eq!(r.read_long(), 3); // spawncount
        let _checksum = r.read_long();
        let _playernum = r.read_byte();
        let _maxcl = r.read_byte();
        let _maxent = r.read_word();
        assert_eq!(r.read_string(), "crossfire"); // map name
        let _world_msg = r.read_string();
        let _background = r.read_bits(1);
        let _gamedir = r.read_string();
        let _feats = r.read_long();
        assert_eq!(r.read_byte(), SVC_STUFFTEXT);
        assert_eq!(r.read_string(), "cmd modellist 3 0\n");
        // begin -> spawned
        s.sv_begin_f(0, &vec!["begin".into(), "3".into()], &mut t, &mut h);
        assert_eq!(s.clients[0].state, ClientState::Spawned);
    }

    #[test]
    fn new_rejected_by_game_drops_client() {
        let mut s = server(2);
        s.state_active = true;
        let mut t = RecTransport::default();
        let mut h = RecHooks { reject: true, ..Default::default() };
        let from = NetAddr::new("127.0.0.1", 27015);
        s.sv_direct_connect(&from, &connect_args(48, 7, 0, "\\name\\hero", 0, ""), &mut t, &mut h);
        s.sv_new_f(0, &mut t, &mut h);
        assert_eq!(s.clients[0].state, ClientState::Zombie);
        assert!(t.prints.iter().any(|p| p.contains("banned")));
        assert!(t.prints.iter().any(|p| p.contains("disconnect")));
    }

    #[test]
    fn userinfo_dup_names_and_empty() {
        let mut s = server(4);
        let mut t = RecTransport::default();
        let local = NetAddr::new("127.0.0.1", 1);
        let mut h = RecHooks::default();
        // two spawned clients with same requested name
        s.sv_direct_connect(&local, &connect_args(48, 1, 0, "\\name\\same", 0, ""), &mut t, &mut h);
        s.clients[0].state = ClientState::Spawned;
        s.sv_direct_connect(&NetAddr::new("127.0.0.2", 1), &connect_args(48, 2, 0, "\\name\\same", 0, ""), &mut t, &mut h);
        assert_eq!(s.clients[1].name, "same (1)");
        // empty name -> unnamed
        let mut s2 = server(2);
        s2.sv_direct_connect(&local, &connect_args(48, 1, 0, "\\name\\  ", 0, ""), &mut t, &mut h);
        assert_eq!(s2.clients[0].name, "unnamed");
        // console keyword -> unnamed
        let mut s3 = server(2);
        s3.sv_direct_connect(&local, &connect_args(48, 1, 0, "\\name\\console", 0, ""), &mut t, &mut h);
        assert_eq!(s3.clients[0].name, "unnamed");
    }

    #[test]
    fn userinfo_penalty_gates_fast_updates() {
        let mut s = server(2);
        s.cfg.userinfo_penalty_time = 10.0;
        let mut t = RecTransport::default();
        let mut h = RecHooks::default();
        let local = NetAddr::new("127.0.0.1", 1);
        s.sv_direct_connect(&local, &connect_args(48, 1, 0, "\\name\\first", 0, ""), &mut t, &mut h);
        assert_eq!(s.clients[0].name, "first");
        // immediate second update inside penalty window is ignored
        s.sv_userinfo_changed(0, "\\name\\second", &mut h);
        assert_eq!(s.clients[0].name, "first");
        // after window it applies
        s.realtime = 1000.0;
        s.sv_userinfo_changed(0, "\\name\\second", &mut h);
        assert_eq!(s.clients[0].name, "second");
    }

    #[test]
    fn execute_client_message_stringcmd_and_bad() {
        let mut s = server(2);
        let mut t = RecTransport::default();
        let mut h = RecHooks::default();
        let local = NetAddr::new("127.0.0.1", 1);
        s.sv_direct_connect(&local, &connect_args(48, 1, 0, "\\name\\p", 0, ""), &mut t, &mut h);
        // clc_stringcmd "kill" (not spawned -> kill prints), stringcmd count gate
        let mut buf = BitBuf::new();
        buf.write_byte(CLC_STRINGCMD);
        buf.write_string("kill");
        buf.write_byte(CLC_NOP);
        s.sv_execute_client_message(0, &buf.data, &mut t, &mut h);
        assert_eq!(s.clients[0].state, ClientState::Connected);
        // 9 stringcmds: only first 7 execute (C: ++count < 8)
        h.run_cmds.clear();
        let mut buf2 = BitBuf::new();
        for _ in 0..9 { buf2.write_byte(CLC_STRINGCMD); buf2.write_string("unknowncmd"); }
        s.state_active = true;
        s.sv_execute_client_message(0, &buf2.data.clone(), &mut t, &mut h);
        assert_eq!(h.client_commands.len(), 7);
        // bad clc -> drop
        let mut buf3 = BitBuf::new();
        buf3.write_byte(99);
        s.sv_execute_client_message(0, &buf3.data.clone(), &mut t, &mut h);
        assert_eq!(s.clients[0].state, ClientState::Zombie);
    }

    #[test]
    fn parse_client_move_good_and_checksum_fail() {
        let mut s = server(2);
        let mut t = RecTransport::default();
        let mut h = RecHooks::default();
        let local = NetAddr::new("127.0.0.1", 1);
        s.sv_direct_connect(&local, &connect_args(48, 1, 0, "\\name\\p", 0, ""), &mut t, &mut h);
        s.clients[0].state = ClientState::Spawned;
        s.clients[0].incoming_sequence = 42;
        // build: clc_move, checksum, loss=0, numbackup=0, newcmds=1 (delta=default: no bits)
        let block = [0u8, 0, 1];
        let crc = crc32_block_sequence(&block, 42);
        let mut buf = BitBuf::new();
        buf.write_byte(CLC_MOVE);
        buf.write_byte(crc);
        buf.write_byte(0);
        buf.write_byte(0);
        buf.write_byte(1);
        s.sv_execute_client_message(0, &buf.data.clone(), &mut t, &mut h);
        assert_eq!(h.run_cmds, vec![42]);
        assert_eq!(s.clients[0].state, ClientState::Spawned);
        // wrong checksum -> ignored, no run
        h.run_cmds.clear();
        let mut bad = BitBuf::new();
        bad.write_byte(CLC_MOVE);
        bad.write_byte(crc ^ 0xFF);
        bad.write_byte(0); bad.write_byte(0); bad.write_byte(1);
        s.sv_execute_client_message(0, &bad.data.clone(), &mut t, &mut h);
        assert!(h.run_cmds.is_empty());
    }

    #[test]
    fn calc_ping_and_client_time() {
        let mut frames = vec![ClientFrame { ping_time: 0.02, latency: 0.0, senttime: 1.0 }; 128];
        frames[127].ping_time = 0.04;
        // ack=0 -> indices -1, -2 ... & 127 → 127,126,...
        assert_eq!(sv_calc_ping(&frames, 0, 128, false), 21); // (0.04 + 15*0.02)/16*1000 = 21.25 -> 21
        assert_eq!(sv_calc_ping(&frames, 0, 128, true), 0); // fakeclient
        let ct = sv_calc_client_time(&frames, 0, 128, 1);
        assert!((ct - 0.02).abs() < 1e-6); // C: frames[ack - i], so i=0 -> frames[0]=0.02 (CalcPing uses ack-(i+1))
    }

    #[test]
    fn drop_and_fake_connect() {
        let mut s = server(2);
        let mut t = RecTransport::default();
        let mut h = RecHooks::default();
        let ent = s.sv_fake_connect("bot1", &mut h).expect("fake connect");
        assert_eq!(ent, 1);
        assert_eq!(s.clients[0].state, ClientState::Spawned);
        assert!(s.clients[0].fakeclient);
        assert!(s.clients[0].frames.is_empty());
        assert_eq!(s.clients[0].name, "bot1");
        s.sv_drop_client(0, &mut t, &mut h);
        assert_eq!(s.clients[0].state, ClientState::Zombie);
        assert!(!h.disconnects.is_empty());
        // dropping again is a no-op (zombie guard)
        let n = h.disconnects.len();
        s.sv_drop_client(0, &mut t, &mut h);
        assert_eq!(h.disconnects.len(), n);
    }

    #[test]
    fn connectionless_dispatch_and_rcon() {
        let mut s = server(2);
        s.cfg.rcon_password = "pw".into();
        let mut t = RecTransport::default();
        let mut h = RecHooks::default();
        let from = NetAddr::new("1.2.3.4", 9999);
        let pkt = |s_: &str| { let mut v = vec![0xFF, 0xFF, 0xFF, 0xFF]; v.extend_from_slice(s_.as_bytes()); v };
        s.sv_connectionless_packet(&from, &pkt("ping\n"), &mut t, &mut h);
        assert!(t.prints.iter().any(|p| p.ends_with(":ack")));
        s.sv_connectionless_packet(&from, &pkt("i\n"), &mut t, &mut h);
        assert!(t.prints.iter().any(|p| p.ends_with(":j")));
        // rcon with bad password executes nothing; good password runs quoted args
        s.sv_connectionless_packet(&from, &pkt("rcon wrong say hi\n"), &mut t, &mut h);
        assert!(h.executed.is_empty());
        s.sv_connectionless_packet(&from, &pkt("rcon pw say hi\n"), &mut t, &mut h);
        assert_eq!(h.executed, vec!["\"say\" \"hi\" ".to_string()]);
        // rcon output was flushed as a packet print to the sender
        assert!(t.prints.iter().any(|p| p.contains("print\n")));
    }

    #[test]
    fn status_info_and_tsource() {
        let mut s = server(4);
        let mut t = RecTransport::default();
        let mut h = RecHooks::default();
        let local = NetAddr::new("127.0.0.1", 1);
        s.sv_direct_connect(&local, &connect_args(48, 1, 0, "\\name\\hero", 0, ""), &mut t, &mut h);
        s.clients[0].ping = 33;
        let st = s.sv_status_string();
        assert!(st.contains("33 1 \"hero\"") || st.contains("0 33 \"hero\""));
        t.prints.clear();
        s.sv_info(&local, 48, &mut t);
        assert!(t.prints.iter().any(|p| p.contains("info\n") && p.contains("numcl")));
        t.packets.clear();
        s.sv_tsource_engine_query(&local, &mut t, &mut h);
        assert_eq!(t.packets.len(), 1);
        assert_eq!(&t.packets[0][4..5], b"I");
        assert_eq!(t.packets[0][5], 48);
    }

    #[test]
    fn resource_list_parse_and_append() {
        let mut list = ResourceList::default();
        Server::sv_append_to_resource_list(&mut list, T_WORLD, "NULL");
        let mut h = RecHooks::default();
        Server::sv_parse_res_list_file(&mut list, "reslist.txt", &mut h);
        // missing.mdl does not exist per hook, so it is skipped
        assert_eq!(list.resnames, vec!["NULL", "a.wav", "b.wav"]);
        assert_eq!(list.restype, vec![T_WORLD, T_SOUND, T_SOUND]);
    }

    #[test]
    fn ent_fire_and_find() {
        let mut s = server(2);
        s.cfg.enttools_enable = true;
        let mut t = RecTransport::default();
        let mut h = RecHooks::default();
        let local = NetAddr::new("127.0.0.1", 1);
        s.sv_direct_connect(&local, &connect_args(48, 1, 0, "\\name\\p", 0, ""), &mut t, &mut h);
        s.ensure_ent(5);
        s.ents[5].valid = true;
        s.ents[5].serialnumber = 42;
        s.ents[5].targetname = "crate".into();
        s.ents[5].health = 10.0;
        assert_eq!(s.sv_ent_find_single(0, "5", &mut h), Some(5));
        assert_eq!(s.sv_ent_find_single(0, "!5_42", &mut h), Some(5));
        assert_eq!(s.sv_ent_find_single(0, "!5_41", &mut h), None);
        s.cfg.maxclients = 2;
        assert_eq!(s.sv_ent_find_single(0, "crate", &mut h), Some(5));
        s.sv_ent_fire_f(0, &vec!["ent_fire".into(), "5".into(), "health".into(), "77".into()], &mut h);
        assert_eq!(s.ents[5].health, 77.0);
        s.sv_ent_fire_f(0, &vec!["ent_fire".into(), "5".into(), "setflag".into(), "3".into()], &mut h);
        assert!(s.ents[5].flags & (1 << 3) != 0);
    }

    #[test]
    fn redirect_begin_print_end() {
        let mut s = server(2);
        let mut t = RecTransport::default();
        let from = NetAddr::new("3.3.3.3", 1);
        s.sv_begin_redirect(&from, RD_PACKET, String::new(), 2048, true);
        s.rcon_print("hello\n", &mut t);
        assert!(t.prints.iter().any(|p| p.contains("print\nhello")));
        s.rcon_print("tail", &mut t);
        s.sv_end_redirect(&mut t);
        assert!(t.prints.iter().any(|p| p.contains("tail")));
        assert_eq!(s.redirect.target, 0);
    }

    #[test]
    fn id_string_variants() {
        let mut s = server(2);
        let t = RecTransport::default();
        s.clients[0].authentication_method = 0;
        s.clients[0].won_id = 123;
        assert_eq!(s.sv_get_client_id_string(Some(0), &t), "0000000123");
        s.clients[0].authentication_method = 9;
        assert_eq!(s.sv_get_client_id_string(Some(0), &t), "UNKNOWN");
        s.clients[0].authentication_method = 2;
        s.clients[0].remote = NetAddr::new("8.8.8.8", 1);
        s.clients[0].won_id = 0;
        assert_eq!(s.sv_get_client_id_string(Some(0), &t), "VALVE_ID_PENDING");
        s.clients[0].auth_id = "xyz".into();
        assert_eq!(s.sv_get_client_id_string(Some(0), &t), "VALVE_XASH_xyz");
        assert_eq!(s.sv_get_client_id_string(None, &t), "");
    }

    #[test]
    fn wildcard_and_info_helpers() {
        assert!(str_icmp_ext("cr*", "crate"));
        assert!(str_icmp_ext("cr?te", "crate"));
        assert!(!str_icmp_ext("cr?te", "crte"));
        assert!(str_icmp_ext("CRATE", "crate"));
        let mut info = "\\name\\bob\\rate\\2500".to_string();
        assert_eq!(info_value_for_key(&info, "rate"), "2500");
        info_set_value_for_key(&mut info, "rate", "3000");
        assert_eq!(info_value_for_key(&info, "rate"), "3000");
        info_set_value_for_key(&mut info, "_hidden", "1");
        info_remove_prefixed_keys(&mut info, '_');
        assert_eq!(info_value_for_key(&info, "_hidden"), "");
        assert_eq!(q_atoi("  -12x"), -12);
        assert_eq!(q_atoi("abc"), 0);
    }
}
