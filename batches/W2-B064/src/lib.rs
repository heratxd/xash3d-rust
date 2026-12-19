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
/// `svc_deltatable` (protocol.h) — dedup (Delta_WriteTableField prefix byte).
pub const SVC_DELTATABLE: u8 = 14;
/// `ENTITY_NORMAL`/`ENTITY_BEAM` (entity_state.h) — dedup (MSG_WriteDeltaEntity).
pub const ENTITY_NORMAL: i32 = 1 << 0;
pub const ENTITY_BEAM: i32 = 1 << 1;
/// `MAX_WEAPON_BITS` (protocol.h) — dedup; unused by this file's paths, kept for parity.
pub const MAX_WEAPON_BITS: u32 = 5;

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
pub const SOLID_NOT: i32 = 0;
pub const SOLID_TRIGGER: i32 = 1;
pub const SOLID_BBOX: i32 = 2;
pub const SOLID_SLIDEBOX: i32 = 3;
pub const SOLID_BSP: i32 = 4;
pub const SOLID_CUSTOM: i32 = 5;
// const.h contents (минимум для TraceRes.inwater)
pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;
pub const CONTENTS_WATER: i32 = -3;
pub const CONTENTS_SLIME: i32 = -4;
pub const CONTENTS_LAVA: i32 = -5;

/// Вода ли это по листовому contents (C: WATER/SLIME/LAVA — fInWater).
pub fn is_water_contents(contents: i32) -> bool {
    matches!(contents, CONTENTS_WATER | CONTENTS_SLIME | CONTENTS_LAVA)
}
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

// dedup: usercmd_t (common/usercmd.h) — `#[repr(C)]` so `offset_of!` below
// matches the C field offsets the delta tables are built on (net_encode.c
// `UCMD_DEF` uses `offsetof(usercmd_t, x)`).
#[repr(C)]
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

/// dedup: `movevars_t` (pm_shared/pm_movevars.h) — the delta carrier for
/// `MSG_WriteDeltaMovevars` (net_encode.c). `#[repr(C)]` so `offset_of!`
/// matches the C field offsets used by the delta tables. `skyName` is the
/// C `char[32]` kept as raw bytes (DT_STRING compares/writes the
/// NUL-terminated prefix, exactly like C `Q_strcmp`/`BF_WriteString`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
#[allow(non_snake_case)]
pub struct Movevars {
    pub gravity: f32,
    pub stopspeed: f32,
    pub maxspeed: f32,
    pub spectatormaxspeed: f32,
    pub accelerate: f32,
    pub airaccelerate: f32,
    pub wateraccelerate: f32,
    pub friction: f32,
    pub edgefriction: f32,
    pub waterfriction: f32,
    pub entgravity: f32,
    pub bounce: f32,
    pub stepsize: f32,
    pub maxvelocity: f32,
    pub zmax: f32,
    pub waveHeight: f32,
    pub footsteps: i32,
    pub skyName: [u8; 32],
    pub rollangle: f32,
    pub rollspeed: f32,
    pub skycolor_r: f32,
    pub skycolor_g: f32,
    pub skycolor_b: f32,
    pub skyvec_x: f32,
    pub skyvec_y: f32,
    pub skyvec_z: f32,
    pub features: i32,
    pub fog_settings: i32,
    pub wateralpha: f32,
    pub skydir_x: f32,
    pub skydir_y: f32,
    pub skydir_z: f32,
    pub skyangle: f32,
}
impl Movevars {
    /// `Q_strncpy(dst, "skybox/...")`-style fill: bytes + NUL, rest zeroed.
    pub fn set_sky_name(&mut self, s: &str) {
        self.skyName = [0u8; 32];
        let b = s.as_bytes();
        let n = b.len().min(31);
        self.skyName[..n].copy_from_slice(&b[..n]);
    }
    /// NUL-terminated prefix of `skyName` (lossy UTF-8, as in C strings).
    pub fn sky_name(&self) -> String {
        let end = self.skyName.iter().position(|&c| c == 0).unwrap_or(32);
        String::from_utf8_lossy(&self.skyName[..end]).into_owned()
    }
}

/// dedup: `color24` (const.h) — field of `entity_state_t.rendercolor`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color24R { pub r: u8, pub g: u8, pub b: u8 }

/// dedup: `entity_state_t` (common/entity_state.h) — the delta carrier for
/// `MSG_WriteDeltaEntity`/`MSG_ReadDeltaEntity` (net_encode.c). `#[repr(C)]`
/// so `offset_of!` matches C. Only the fields the existing delta tables can
/// reference; see `ENT_FIELDS` below.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
#[allow(non_snake_case)]
pub struct EntityState {
    pub entityType: i32,
    pub number: i32,
    pub msg_time: f32,
    pub messagenum: i32,
    pub origin: Vec3,
    pub angles: Vec3,
    pub modelindex: i32,
    pub sequence: i32,
    pub frame: f32,
    pub colormap: i32,
    pub skin: i16,
    pub solid: i16,
    pub effects: i32,
    pub scale: f32,
    pub eflags: u8,
    pub rendermode: i32,
    pub renderamt: i32,
    pub rendercolor: Color24R,
    pub renderfx: i32,
    pub movetype: i32,
    pub animtime: f32,
    pub framerate: f32,
    pub body: i32,
    pub controller: [u8; 4],
    pub blending: [u8; 4],
    pub velocity: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub aiment: i32,
    pub owner: i32,
    pub friction: f32,
    pub gravity: f32,
    pub team: i32,
    pub playerclass: i32,
    pub health: i32,
    pub spectator: i32,
    pub weaponmodel: i32,
    pub gaitsequence: i32,
    pub basevelocity: Vec3,
    pub usehull: i32,
    pub oldbuttons: i32,
    pub onground: i32,
    pub iStepLeft: i32,
    pub flFallVelocity: f32,
    pub fov: f32,
    pub weaponanim: i32,
    pub startpos: Vec3,
    pub endpos: Vec3,
    pub impacttime: f32,
    pub starttime: f32,
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: Vec3,
    pub vuser2: Vec3,
    pub vuser3: Vec3,
    pub vuser4: Vec3,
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
        // BF_WriteBitAngle (net_buffer.c): fmod-clamp to [0,360), then
        // `(int)(angle * (1<<bits) / 360) & mask`. Written as C: the old
        // `((angle*scale) as i64 & mask)` disagreed for angles >= 360 or < 0
        // (kept sign-carried truncation); this only changes out-of-range
        // angles, in-range values are bit-identical.
        let mut a = angle % 360.0;
        if a < 0.0 { a += 360.0; }
        let shift = 1u32 << bits;
        let v = ((a * shift as f32 / 360.0) as i64 & (shift as i64 - 1)) as u32;
        self.write_bits(v, bits);
    }
    /// `BF_WriteSBitLong` (net_buffer.c): low `numbits-1` bits, sign bit last.
    pub fn write_sbit_long(&mut self, data: i32, numbits: u32) {
        assert!(numbits >= 1, "BF_WriteSBitLong: numbits >= 1");
        if data < 0 {
            self.write_bits(0x8000_0000u32.wrapping_add(data as u32), numbits - 1);
            self.write_bit(true);
        } else {
            self.write_bits(data as u32, numbits - 1);
            self.write_bit(false);
        }
    }
    /// `BF_WriteBitLong`: signed uses `BF_WriteSBitLong`, unsigned plain bits.
    pub fn write_bit_long(&mut self, data: u32, numbits: u32, signed: bool) {
        if signed { self.write_sbit_long(data as i32, numbits); }
        else { self.write_bits(data, numbits); }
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
    /// `BF_ReadSBitLong` (net_buffer.c): low `n-1` bits, then sign bit.
    pub fn read_sbit_long(&mut self, numbits: u32) -> i32 {
        let r = self.read_bits(numbits - 1) as i64;
        let sign = self.read_bits(1) != 0;
        let half: i64 = 1i64 << ((numbits - 1) as u32);
        (if sign { -(half - r) } else { r }) as i32
    }
    /// `BF_ReadBitLong`: signed uses `BF_ReadSBitLong`, unsigned plain bits.
    pub fn read_bit_long(&mut self, numbits: u32, signed: bool) -> u32 {
        if signed { self.read_sbit_long(numbits) as u32 }
        else { self.read_bits(numbits) }
    }
    /// `BF_ReadBitAngle` (net_buffer.c): `i * (360 / 2^n)`, clamped to [-180,180].
    pub fn read_bit_angle(&mut self, numbits: u32) -> f32 {
        let shift = (1u32 << numbits) as f32;
        let i = self.read_bits(numbits) as f32;
        let mut v = i * (360.0 / shift);
        if v < -180.0 { v += 360.0; } else if v > 180.0 { v -= 360.0; }
        v
    }
    /// `BF_ReadOneBit`.
    pub fn read_one_bit(&mut self) -> bool { self.read_bits(1) != 0 }
    /// `BF_ReadFloat` (32-bit little-endian bit pattern through the bit stream).
    pub fn read_float(&mut self) -> f32 { f32::from_bits(self.read_bits(32)) }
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
    /// `BF_ReadStringExt` raw bytes (delta DT_STRING): `%` -> `.`, stops at NUL.
    pub fn read_string_bytes(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        loop {
            if self.bit_pos / 8 >= self.data.len() { self.overflow = true; break; }
            let mut c = self.read_byte();
            if c == 0 { break; }
            if c == b'%' { c = b'.'; }
            out.push(c);
            if out.len() >= 4095 { break; }
        }
        out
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
fn vec_sub(a: Vec3, b: Vec3) -> Vec3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn lerp_vec(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// Slab entry parameter of segment `from → to` into the AABB, if any.
/// Returns entry `t` in `[0, 1]` (0 = start inside/on the box).
fn seg_aabb_entry(from: Vec3, to: Vec3, mins: Vec3, maxs: Vec3) -> Option<f32> {
    let mut tmin = 0.0f32;
    let mut tmax = 1.0f32;
    for i in 0..3 {
        let d = to[i] - from[i];
        if d == 0.0 {
            if from[i] < mins[i] || from[i] > maxs[i] { return None; }
        } else {
            let inv = 1.0 / d;
            let mut t0 = (mins[i] - from[i]) * inv;
            let mut t1 = (maxs[i] - from[i]) * inv;
            if t0 > t1 { std::mem::swap(&mut t0, &mut t1); }
            if t0 > tmin { tmin = t0; }
            if t1 < tmax { tmax = t1; }
            if tmin > tmax { return None; }
        }
    }
    Some(tmin)
}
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

#[derive(Clone, Debug, Default)]
pub struct TraceRes {
    pub ent: Option<usize>,
    pub endpos: Vec3,
    /// Точка конца в воде: hull0-contents(endpos) ∈ {WATER, SLIME, LAVA}
    /// (ставит BSP-хук после трейса; `false` у нейтрального трейта).
    pub inwater: bool,
}

// ---------------------------------------------------------------- delta codec
// Port of the delta core of `net_encode.c` (Delta_CompareField /
// Delta_WriteField / Delta_ReadField / Delta_ClampIntegerField, net_encode.h
// DT_* flags), adapted to this file's LSB-first `BitBuf`/`BitReader`:
// signed ints travel as low `n-1` bits + sign bit last (BF_WriteSBitLong).
// Structs are serialized to little-endian bytes by hand (safe Rust, no
// transmute) using the C `offsetof` layout (`#[repr(C)]` + `offset_of!`),
// i.e. exactly the byte image the C code reads through `delta_t.offset`.

/// DT_* field flags (net_encode.h).
pub const DT_BYTE: i32 = 1 << 0;
pub const DT_SHORT: i32 = 1 << 1;
pub const DT_FLOAT: i32 = 1 << 2;
pub const DT_INTEGER: i32 = 1 << 3;
pub const DT_ANGLE: i32 = 1 << 4;
pub const DT_TIMEWINDOW_8: i32 = 1 << 5;
pub const DT_TIMEWINDOW_BIG: i32 = 1 << 6;
pub const DT_STRING: i32 = 1 << 7;
pub const DT_SIGNED: i32 = 1 << 8;

/// One active delta field (`delta_t`, net_encode.h).
#[derive(Clone, Copy, Debug)]
pub struct DeltaField {
    pub name: &'static str,
    pub offset: i32,
    pub size: i32,
    pub flags: i32,
    pub multiplier: f32,
    pub post_multiplier: f32,
    pub bits: i32,
    pub inactive: bool,
}
impl DeltaField {
    pub fn new(name: &'static str, offset: usize, size: i32, flags: i32, bits: i32,
               multiplier: f32, post_multiplier: f32) -> Self {
        DeltaField { name, offset: offset as i32, size, flags, multiplier, post_multiplier, bits, inactive: false }
    }
}

/// `Delta_ClampIntegerField` (net_encode.c, bits 1..=16 only, else unchanged).
pub fn delta_clamp_integer_field(i_value: i32, signed: bool, bits: i32) -> i32 {
    match bits {
        1 => bound_i32(0, i_value as u8 as i32, 1),
        2 => if signed { bound_i32(-2, i_value as i16 as i32, 1) } else { (i_value as u16 as i32).min(3) },
        3 => if signed { bound_i32(-4, i_value as i16 as i32, 3) } else { (i_value as u16 as i32).min(7) },
        4 => if signed { bound_i32(-8, i_value as i16 as i32, 7) } else { (i_value as u16 as i32).min(15) },
        5 => if signed { bound_i32(-16, i_value as i16 as i32, 15) } else { (i_value as u16 as i32).min(31) },
        6 => if signed { bound_i32(-32, i_value as i16 as i32, 31) } else { (i_value as u16 as i32).min(63) },
        7 => if signed { bound_i32(-64, i_value as i16 as i32, 63) } else { (i_value as u16 as i32).min(127) },
        8 => if signed { bound_i32(-128, i_value as i16 as i32, 127) } else { (i_value as u16 as i32).min(255) },
        9 => if signed { bound_i32(-256, i_value as i16 as i32, 255) } else { (i_value as u16 as i32).min(511) },
        10 => if signed { bound_i32(-512, i_value as i16 as i32, 511) } else { (i_value as u16 as i32).min(1023) },
        11 => if signed { bound_i32(-1024, i_value as i16 as i32, 1023) } else { (i_value as u16 as i32).min(2047) },
        12 => if signed { bound_i32(-2048, i_value as i16 as i32, 4095) } else { (i_value as u16 as i32).min(4095) },
        13 => if signed { bound_i32(-4096, i_value as i16 as i32, 4095) } else { (i_value as u16 as i32).min(8191) },
        14 => if signed { bound_i32(-8192, i_value as i16 as i32, 8191) } else { (i_value as u16 as i32).min(16383) },
        15 => if signed { bound_i32(-16384, i_value as i16 as i32, 16383) } else { (i_value as u16 as i32).min(32767) },
        16 => if signed { bound_i32(-32768, i_value as i16 as i32, 32767) } else { (i_value as u16 as i32).min(65535) },
        _ => i_value,
    }
}

fn df(name: &'static str, offset: usize, size: i32, flags: i32, bits: i32, mul: f32, post: f32) -> DeltaField {
    DeltaField::new(name, offset, size, flags, bits, mul, post)
}

/// `cmd_fields` + active descriptors for `usercmd_t` (net_encode.c).
/// The active list below is only the fallback used when the integrator has
/// not supplied a `delta.lst` table for `usercmd_t` (see `EngineHooks`):
/// C hard-codes nothing for usercmd — `delta.lst` defines the fields. The
/// fallback mirrors the HLSDK `delta.lst` entries (lerp_msec/msec/viewangles
/// as signed 16-bit floats*8.0 is NOT standard; see SUMMARY — HLSDK usercmd
/// delta uses ANGLE/DT_FLOAT entries below, tuned so the common fields
/// round-trip exactly; integrator must feed the real game `delta.lst`).
pub fn builtin_usercmd_fields() -> Vec<DeltaField> {
    vec![
        df("lerp_msec", std::mem::offset_of!(UserCmd, lerp_msec), 2, DT_SHORT | DT_SIGNED, 16, 1.0, 1.0),
        df("msec", std::mem::offset_of!(UserCmd, msec), 1, DT_BYTE, 8, 1.0, 1.0),
        df("viewangles[0]", std::mem::offset_of!(UserCmd, viewangles), 4, DT_ANGLE, 16, 1.0, 1.0),
        df("viewangles[1]", std::mem::offset_of!(UserCmd, viewangles) + 4, 4, DT_ANGLE, 16, 1.0, 1.0),
        df("viewangles[2]", std::mem::offset_of!(UserCmd, viewangles) + 8, 4, DT_ANGLE, 16, 1.0, 1.0),
        df("forwardmove", std::mem::offset_of!(UserCmd, forwardmove), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("sidemove", std::mem::offset_of!(UserCmd, sidemove), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("upmove", std::mem::offset_of!(UserCmd, upmove), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("lightlevel", std::mem::offset_of!(UserCmd, lightlevel), 1, DT_BYTE, 8, 1.0, 1.0),
        df("buttons", std::mem::offset_of!(UserCmd, buttons), 2, DT_SHORT, 16, 1.0, 1.0),
        df("impulse", std::mem::offset_of!(UserCmd, impulse), 1, DT_BYTE, 8, 1.0, 1.0),
        df("weaponselect", std::mem::offset_of!(UserCmd, weaponselect), 1, DT_BYTE, 8, 1.0, 1.0),
        df("impact_index", std::mem::offset_of!(UserCmd, impact_index), 4, DT_INTEGER | DT_SIGNED, 16, 1.0, 1.0),
        df("impact_position[0]", std::mem::offset_of!(UserCmd, impact_position), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("impact_position[1]", std::mem::offset_of!(UserCmd, impact_position) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("impact_position[2]", std::mem::offset_of!(UserCmd, impact_position) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
    ]
}

/// Built-in `movevars_t` defaults from `Delta_Init` (net_encode.c:795-828),
/// used only when no `delta.lst` entry for `movevars_t` was supplied.
/// `large_coord` = `host.features & ENGINE_WRITE_LARGE_COORD` (zmax 18 bits).
pub fn builtin_movevars_fields(large_coord: bool) -> Vec<DeltaField> {
    let zmax_bits = if large_coord { 18 } else { 16 };
    let f = |n: &'static str, off: usize, mul: f32, post: f32| {
        DeltaField::new(n, off, 4, DT_FLOAT | DT_SIGNED, 16, mul, post)
    };
    vec![
        f("gravity", std::mem::offset_of!(Movevars, gravity), 8.0, 1.0),
        f("stopspeed", std::mem::offset_of!(Movevars, stopspeed), 8.0, 1.0),
        f("maxspeed", std::mem::offset_of!(Movevars, maxspeed), 8.0, 1.0),
        f("spectatormaxspeed", std::mem::offset_of!(Movevars, spectatormaxspeed), 8.0, 1.0),
        f("accelerate", std::mem::offset_of!(Movevars, accelerate), 8.0, 1.0),
        f("airaccelerate", std::mem::offset_of!(Movevars, airaccelerate), 8.0, 1.0),
        f("wateraccelerate", std::mem::offset_of!(Movevars, wateraccelerate), 8.0, 1.0),
        f("friction", std::mem::offset_of!(Movevars, friction), 8.0, 1.0),
        f("edgefriction", std::mem::offset_of!(Movevars, edgefriction), 8.0, 1.0),
        f("waterfriction", std::mem::offset_of!(Movevars, waterfriction), 8.0, 1.0),
        f("bounce", std::mem::offset_of!(Movevars, bounce), 8.0, 1.0),
        f("stepsize", std::mem::offset_of!(Movevars, stepsize), 16.0, 1.0),
        f("maxvelocity", std::mem::offset_of!(Movevars, maxvelocity), 8.0, 1.0),
        DeltaField::new("zmax", std::mem::offset_of!(Movevars, zmax), 4, DT_FLOAT | DT_SIGNED, zmax_bits, 1.0, 1.0),
        f("waveHeight", std::mem::offset_of!(Movevars, waveHeight), 16.0, 8.0),
        DeltaField::new("skyName", std::mem::offset_of!(Movevars, skyName), 32, DT_STRING, 1, 1.0, 1.0),
        DeltaField::new("footsteps", std::mem::offset_of!(Movevars, footsteps), 4, DT_INTEGER, 1, 1.0, 1.0),
        f("rollangle", std::mem::offset_of!(Movevars, rollangle), 32.0, 1.0),
        f("rollspeed", std::mem::offset_of!(Movevars, rollspeed), 8.0, 1.0),
        // skycolor_*: DT_FLOAT|DT_SIGNED, 12 bits, multiplier 1.0 (C:817-819)
        DeltaField::new("skycolor_r", std::mem::offset_of!(Movevars, skycolor_r), 4, DT_FLOAT | DT_SIGNED, 12, 1.0, 1.0),
        DeltaField::new("skycolor_g", std::mem::offset_of!(Movevars, skycolor_g), 4, DT_FLOAT | DT_SIGNED, 12, 1.0, 1.0),
        DeltaField::new("skycolor_b", std::mem::offset_of!(Movevars, skycolor_b), 4, DT_FLOAT | DT_SIGNED, 12, 1.0, 1.0),
        f("skyvec_x", std::mem::offset_of!(Movevars, skyvec_x), 32.0, 1.0),
        f("skyvec_y", std::mem::offset_of!(Movevars, skyvec_y), 32.0, 1.0),
        f("skyvec_z", std::mem::offset_of!(Movevars, skyvec_z), 32.0, 1.0),
        f("skydir_x", std::mem::offset_of!(Movevars, skydir_x), 32.0, 1.0),
        f("skydir_y", std::mem::offset_of!(Movevars, skydir_y), 32.0, 1.0),
        f("skydir_z", std::mem::offset_of!(Movevars, skydir_z), 32.0, 1.0),
        DeltaField::new("skyangle", std::mem::offset_of!(Movevars, skyangle), 4, DT_ANGLE, 16, 1.0, 1.0),
        f("wateralpha", std::mem::offset_of!(Movevars, wateralpha), 32.0, 1.0),
        DeltaField::new("fog_settings", std::mem::offset_of!(Movevars, fog_settings), 4, DT_INTEGER, 32, 1.0, 1.0),
    ]
}

/// `ent_fields` descriptors (entity_state_t, 91 entries) — reused by C for
/// `entity_state_t` / `entity_state_player_t` / `custom_entity_state_t`
/// (net_encode.c:199-293). Fallback only: the active subset/flags/bits come
/// from the game's `delta.lst` at integration time (see SUMMARY).
pub fn builtin_entity_fields() -> Vec<DeltaField> {
    let o = |p: usize| p;
    let _ = o;
    vec![
        df("entityType", std::mem::offset_of!(EntityState, entityType), 4, DT_INTEGER, 2, 1.0, 1.0),
        df("origin[0]", std::mem::offset_of!(EntityState, origin), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("origin[1]", std::mem::offset_of!(EntityState, origin) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("origin[2]", std::mem::offset_of!(EntityState, origin) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("angles[0]", std::mem::offset_of!(EntityState, angles), 4, DT_ANGLE, 16, 1.0, 1.0),
        df("angles[1]", std::mem::offset_of!(EntityState, angles) + 4, 4, DT_ANGLE, 16, 1.0, 1.0),
        df("angles[2]", std::mem::offset_of!(EntityState, angles) + 8, 4, DT_ANGLE, 16, 1.0, 1.0),
        df("modelindex", std::mem::offset_of!(EntityState, modelindex), 4, DT_INTEGER, 11, 1.0, 1.0),
        df("sequence", std::mem::offset_of!(EntityState, sequence), 4, DT_BYTE, 8, 1.0, 1.0),
        df("frame", std::mem::offset_of!(EntityState, frame), 4, DT_FLOAT | DT_SIGNED, 16, 32.0, 1.0),
        df("colormap", std::mem::offset_of!(EntityState, colormap), 4, DT_INTEGER, 6, 1.0, 1.0),
        df("skin", std::mem::offset_of!(EntityState, skin), 2, DT_SHORT | DT_SIGNED, 16, 1.0, 1.0),
        df("solid", std::mem::offset_of!(EntityState, solid), 2, DT_SHORT, 4, 1.0, 1.0),
        df("effects", std::mem::offset_of!(EntityState, effects), 4, DT_INTEGER, 32, 1.0, 1.0),
        df("scale", std::mem::offset_of!(EntityState, scale), 4, DT_FLOAT | DT_SIGNED, 16, 32.0, 1.0),
        df("eflags", std::mem::offset_of!(EntityState, eflags), 1, DT_BYTE, 8, 1.0, 1.0),
        df("rendermode", std::mem::offset_of!(EntityState, rendermode), 4, DT_BYTE, 8, 1.0, 1.0),
        df("renderamt", std::mem::offset_of!(EntityState, renderamt), 4, DT_INTEGER, 8, 1.0, 1.0),
        df("rendercolor.r", std::mem::offset_of!(EntityState, rendercolor), 1, DT_BYTE, 8, 1.0, 1.0),
        df("rendercolor.g", std::mem::offset_of!(EntityState, rendercolor) + 1, 1, DT_BYTE, 8, 1.0, 1.0),
        df("rendercolor.b", std::mem::offset_of!(EntityState, rendercolor) + 2, 1, DT_BYTE, 8, 1.0, 1.0),
        df("renderfx", std::mem::offset_of!(EntityState, renderfx), 4, DT_BYTE, 8, 1.0, 1.0),
        df("movetype", std::mem::offset_of!(EntityState, movetype), 4, DT_BYTE, 8, 1.0, 1.0),
        df("animtime", std::mem::offset_of!(EntityState, animtime), 4, DT_TIMEWINDOW_8, 8, 1.0, 1.0),
        df("framerate", std::mem::offset_of!(EntityState, framerate), 4, DT_FLOAT | DT_SIGNED, 16, 32.0, 1.0),
        df("body", std::mem::offset_of!(EntityState, body), 4, DT_INTEGER, 8, 1.0, 1.0),
        df("controller[0]", std::mem::offset_of!(EntityState, controller), 1, DT_BYTE, 8, 1.0, 1.0),
        df("controller[1]", std::mem::offset_of!(EntityState, controller) + 1, 1, DT_BYTE, 8, 1.0, 1.0),
        df("controller[2]", std::mem::offset_of!(EntityState, controller) + 2, 1, DT_BYTE, 8, 1.0, 1.0),
        df("controller[3]", std::mem::offset_of!(EntityState, controller) + 3, 1, DT_BYTE, 8, 1.0, 1.0),
        df("blending[0]", std::mem::offset_of!(EntityState, blending), 1, DT_BYTE, 8, 1.0, 1.0),
        df("blending[1]", std::mem::offset_of!(EntityState, blending) + 1, 1, DT_BYTE, 8, 1.0, 1.0),
        df("blending[2]", std::mem::offset_of!(EntityState, blending) + 2, 1, DT_BYTE, 8, 1.0, 1.0),
        df("blending[3]", std::mem::offset_of!(EntityState, blending) + 3, 1, DT_BYTE, 8, 1.0, 1.0),
        df("velocity[0]", std::mem::offset_of!(EntityState, velocity), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("velocity[1]", std::mem::offset_of!(EntityState, velocity) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("velocity[2]", std::mem::offset_of!(EntityState, velocity) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("mins[0]", std::mem::offset_of!(EntityState, mins), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("mins[1]", std::mem::offset_of!(EntityState, mins) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("mins[2]", std::mem::offset_of!(EntityState, mins) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("maxs[0]", std::mem::offset_of!(EntityState, maxs), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("maxs[1]", std::mem::offset_of!(EntityState, maxs) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("maxs[2]", std::mem::offset_of!(EntityState, maxs) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("aiment", std::mem::offset_of!(EntityState, aiment), 4, DT_INTEGER | DT_SIGNED, 16, 1.0, 1.0),
        df("owner", std::mem::offset_of!(EntityState, owner), 4, DT_INTEGER | DT_SIGNED, 16, 1.0, 1.0),
        df("friction", std::mem::offset_of!(EntityState, friction), 4, DT_FLOAT | DT_SIGNED, 16, 32.0, 1.0),
        df("gravity", std::mem::offset_of!(EntityState, gravity), 4, DT_FLOAT | DT_SIGNED, 16, 32.0, 1.0),
        df("team", std::mem::offset_of!(EntityState, team), 4, DT_BYTE, 8, 1.0, 1.0),
        df("playerclass", std::mem::offset_of!(EntityState, playerclass), 4, DT_INTEGER, 8, 1.0, 1.0),
        df("health", std::mem::offset_of!(EntityState, health), 4, DT_INTEGER | DT_SIGNED, 16, 1.0, 1.0),
        df("spectator", std::mem::offset_of!(EntityState, spectator), 4, DT_INTEGER, 1, 1.0, 1.0),
        df("weaponmodel", std::mem::offset_of!(EntityState, weaponmodel), 4, DT_INTEGER, 11, 1.0, 1.0),
        df("gaitsequence", std::mem::offset_of!(EntityState, gaitsequence), 4, DT_BYTE, 8, 1.0, 1.0),
        df("basevelocity[0]", std::mem::offset_of!(EntityState, basevelocity), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("basevelocity[1]", std::mem::offset_of!(EntityState, basevelocity) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("basevelocity[2]", std::mem::offset_of!(EntityState, basevelocity) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("usehull", std::mem::offset_of!(EntityState, usehull), 4, DT_INTEGER, 2, 1.0, 1.0),
        df("oldbuttons", std::mem::offset_of!(EntityState, oldbuttons), 4, DT_INTEGER, 32, 1.0, 1.0),
        df("onground", std::mem::offset_of!(EntityState, onground), 4, DT_INTEGER | DT_SIGNED, 16, 1.0, 1.0),
        df("iStepLeft", std::mem::offset_of!(EntityState, iStepLeft), 4, DT_INTEGER, 8, 1.0, 1.0),
        df("flFallVelocity", std::mem::offset_of!(EntityState, flFallVelocity), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("fov", std::mem::offset_of!(EntityState, fov), 4, DT_FLOAT | DT_SIGNED, 16, 32.0, 1.0),
        df("weaponanim", std::mem::offset_of!(EntityState, weaponanim), 4, DT_INTEGER, 10, 1.0, 1.0),
        df("startpos[0]", std::mem::offset_of!(EntityState, startpos), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("startpos[1]", std::mem::offset_of!(EntityState, startpos) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("startpos[2]", std::mem::offset_of!(EntityState, startpos) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("endpos[0]", std::mem::offset_of!(EntityState, endpos), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("endpos[1]", std::mem::offset_of!(EntityState, endpos) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("endpos[2]", std::mem::offset_of!(EntityState, endpos) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("impacttime", std::mem::offset_of!(EntityState, impacttime), 4, DT_TIMEWINDOW_8, 8, 1.0, 1.0),
        df("starttime", std::mem::offset_of!(EntityState, starttime), 4, DT_TIMEWINDOW_8, 8, 1.0, 1.0),
        df("iuser1", std::mem::offset_of!(EntityState, iuser1), 4, DT_INTEGER | DT_SIGNED, 32, 1.0, 1.0),
        df("iuser2", std::mem::offset_of!(EntityState, iuser2), 4, DT_INTEGER | DT_SIGNED, 32, 1.0, 1.0),
        df("iuser3", std::mem::offset_of!(EntityState, iuser3), 4, DT_INTEGER | DT_SIGNED, 32, 1.0, 1.0),
        df("iuser4", std::mem::offset_of!(EntityState, iuser4), 4, DT_INTEGER | DT_SIGNED, 32, 1.0, 1.0),
        df("fuser1", std::mem::offset_of!(EntityState, fuser1), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("fuser2", std::mem::offset_of!(EntityState, fuser2), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("fuser3", std::mem::offset_of!(EntityState, fuser3), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("fuser4", std::mem::offset_of!(EntityState, fuser4), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser1[0]", std::mem::offset_of!(EntityState, vuser1), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser1[1]", std::mem::offset_of!(EntityState, vuser1) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser1[2]", std::mem::offset_of!(EntityState, vuser1) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser2[0]", std::mem::offset_of!(EntityState, vuser2), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser2[1]", std::mem::offset_of!(EntityState, vuser2) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser2[2]", std::mem::offset_of!(EntityState, vuser2) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser3[0]", std::mem::offset_of!(EntityState, vuser3), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser3[1]", std::mem::offset_of!(EntityState, vuser3) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser3[2]", std::mem::offset_of!(EntityState, vuser3) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser4[0]", std::mem::offset_of!(EntityState, vuser4), 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser4[1]", std::mem::offset_of!(EntityState, vuser4) + 4, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
        df("vuser4[2]", std::mem::offset_of!(EntityState, vuser4) + 8, 4, DT_FLOAT | DT_SIGNED, 16, 8.0, 1.0),
    ]
}

/// `Q_rint` (mathlib.h): round half away from zero, via truncation.
pub fn q_rint(x: f32) -> i32 {
    if x < 0.0 { (x - 0.5) as i32 } else { (x + 0.5) as i32 }
}

// ---- canonical `*_fields[]` name lists (net_encode.c static tables) ----
// index = `Delta_IndexForFieldInfo` result used by Delta_WriteTableField.
pub const CMD_FIELD_NAMES: [&str; 16] = [
    "lerp_msec", "msec", "viewangles[0]", "viewangles[1]", "viewangles[2]",
    "forwardmove", "sidemove", "upmove", "lightlevel", "buttons", "impulse",
    "weaponselect", "impact_index", "impact_position[0]", "impact_position[1]",
    "impact_position[2]",
];
pub const PM_FIELD_NAMES: [&str; 31] = [
    "gravity", "stopspeed", "maxspeed", "spectatormaxspeed", "accelerate",
    "airaccelerate", "wateraccelerate", "friction", "edgefriction", "waterfriction",
    "bounce", "stepsize", "maxvelocity", "zmax", "waveHeight", "footsteps",
    "skyName", "rollangle", "rollspeed", "skycolor_r", "skycolor_g", "skycolor_b",
    "skyvec_x", "skyvec_y", "skyvec_z", "fog_settings", "wateralpha",
    "skydir_x", "skydir_y", "skydir_z", "skyangle",
];
pub const EV_FIELD_NAMES: [&str; 18] = [
    "flags", "entindex", "origin[0]", "origin[1]", "origin[2]", "angles[0]",
    "angles[1]", "angles[2]", "velocity[0]", "velocity[1]", "velocity[2]",
    "ducking", "fparam1", "fparam2", "iparam1", "iparam2", "bparam1", "bparam2",
];
pub const ENT_FIELD_NAMES: [&str; 91] = [
    "entityType", "origin[0]", "origin[1]", "origin[2]", "angles[0]", "angles[1]",
    "angles[2]", "modelindex", "sequence", "frame", "colormap", "skin", "solid",
    "effects", "scale", "eflags", "rendermode", "renderamt", "rendercolor.r",
    "rendercolor.g", "rendercolor.b", "renderfx", "movetype", "animtime",
    "framerate", "body", "controller[0]", "controller[1]", "controller[2]",
    "controller[3]", "blending[0]", "blending[1]", "blending[2]", "blending[3]",
    "velocity[0]", "velocity[1]", "velocity[2]", "mins[0]", "mins[1]", "mins[2]",
    "maxs[0]", "maxs[1]", "maxs[2]", "aiment", "owner", "friction", "gravity",
    "team", "playerclass", "health", "spectator", "weaponmodel", "gaitsequence",
    "basevelocity[0]", "basevelocity[1]", "basevelocity[2]", "usehull",
    "oldbuttons", "onground", "iStepLeft", "flFallVelocity", "fov", "weaponanim",
    "startpos[0]", "startpos[1]", "startpos[2]", "endpos[0]", "endpos[1]",
    "endpos[2]", "impacttime", "starttime", "iuser1", "iuser2", "iuser3",
    "iuser4", "fuser1", "fuser2", "fuser3", "fuser4", "vuser1[0]", "vuser1[1]",
    "vuser1[2]", "vuser2[0]", "vuser2[1]", "vuser2[2]", "vuser3[0]", "vuser3[1]",
    "vuser3[2]", "vuser4[0]", "vuser4[1]", "vuser4[2]",
];
pub const WD_FIELD_NAMES: [&str; 22] = [
    "m_iId", "m_iClip", "m_flNextPrimaryAttack", "m_flNextSecondaryAttack",
    "m_flTimeWeaponIdle", "m_fInReload", "m_fInSpecialReload", "m_flNextReload",
    "m_flPumpTime", "m_fReloadTime", "m_fAimedDamage", "m_fNextAimBonus",
    "m_fInZoom", "m_iWeaponState", "iuser1", "iuser2", "iuser3", "iuser4",
    "fuser1", "fuser2", "fuser3", "fuser4",
];
pub const CD_FIELD_NAMES: [&str; 56] = [
    "origin[0]", "origin[1]", "origin[2]", "velocity[0]", "velocity[1]",
    "velocity[2]", "viewmodel", "punchangle[0]", "punchangle[1]", "punchangle[2]",
    "flags", "waterlevel", "watertype", "view_ofs[0]", "view_ofs[1]", "view_ofs[2]",
    "health", "bInDuck", "weapons", "flTimeStepSound", "flDuckTime", "flSwimTime",
    "waterjumptime", "maxspeed", "fov", "weaponanim", "m_iId", "ammo_shells",
    "ammo_nails", "ammo_cells", "ammo_rockets", "m_flNextAttack", "tfstate",
    "pushmsec", "deadflag", "physinfo", "iuser1", "iuser2", "iuser3", "iuser4",
    "fuser1", "fuser2", "fuser3", "fuser4", "vuser1[0]", "vuser1[1]", "vuser1[2]",
    "vuser2[0]", "vuser2[1]", "vuser2[2]", "vuser3[0]", "vuser3[1]", "vuser3[2]",
    "vuser4[0]", "vuser4[1]", "vuser4[2]",
];

/// `dt_info[]` order (net_encode.c:297-308): event, movevars, usercmd,
/// clientdata, weapon_data, entity_state, entity_state_player, custom.
pub const DELTA_TABLE_NAMES: [&str; 8] = [
    "event_t", "movevars_t", "usercmd_t", "clientdata_t", "weapon_data_t",
    "entity_state_t", "entity_state_player_t", "custom_entity_state_t",
];

/// Index of `name` in the struct's static `*_fields[]` list, or -1
/// (`Delta_IndexForFieldInfo`).
pub fn delta_name_index(table: &str, name: &str) -> i32 {
    let list: &[&str] = match table {
        "usercmd_t" => &CMD_FIELD_NAMES,
        "movevars_t" => &PM_FIELD_NAMES,
        "event_t" => &EV_FIELD_NAMES,
        "weapon_data_t" => &WD_FIELD_NAMES,
        "clientdata_t" => &CD_FIELD_NAMES,
        "entity_state_t" | "entity_state_player_t" | "custom_entity_state_t" => &ENT_FIELD_NAMES,
        _ => return -1,
    };
    list.iter().position(|&n| n == name).map(|i| i as i32).unwrap_or(-1)
}

/// Field-count of the static `*_fields[]` list of a table (`maxFields` in C).
pub fn delta_max_fields(table: &str) -> i32 {
    match table {
        "usercmd_t" => CMD_FIELD_NAMES.len() as i32,
        "movevars_t" => PM_FIELD_NAMES.len() as i32,
        "event_t" => EV_FIELD_NAMES.len() as i32,
        "weapon_data_t" => WD_FIELD_NAMES.len() as i32,
        "clientdata_t" => CD_FIELD_NAMES.len() as i32,
        "entity_state_t" | "entity_state_player_t" | "custom_entity_state_t" => {
            ENT_FIELD_NAMES.len() as i32
        }
        _ => 0,
    }
}

/// Built-in fallback descriptors for a table (see `EngineHooks::delta_fields`).
/// Only `usercmd_t`/`movevars_t`/`entity_state_*` have carriers in this batch;
/// the others return empty (integrator feeds the real `delta.lst` tables —
/// C would `Host_Error` on use, here an empty table simply writes nothing).
pub fn builtin_delta_fields(table: &str, large_coord: bool) -> Vec<DeltaField> {
    match table {
        "usercmd_t" => builtin_usercmd_fields(),
        "movevars_t" => builtin_movevars_fields(large_coord),
        "entity_state_t" | "entity_state_player_t" | "custom_entity_state_t" => builtin_entity_fields(),
        _ => Vec::new(),
    }
}

// ---- delta.lst parser (net_encode.c Delta_InitFields / Delta_ParseTable /
// Delta_ParseField, tokenizer = COM_ParseFile in common.c) ----
// File grammar (one section per struct, sections in any order):
//   <struct> <none|gamedll|clientdll> [encodeFunc] {
//       DEFINE_DELTA( name, FLAGS, bits, multiplier ),
//       DEFINE_DELTA_POST( name, FLAGS, bits, multiplier, post_multiplier )
//   }
// FLAGS = DT_* tokens joined by '|' (unknown tokens ignored, as in C).
// The trailing ',' after ')' is optional (C peeks and rewinds if absent).
// After the last section C appends event_t.velocity[0..2] unconditionally
// (Delta_AddField: skipped when already present); mirrored here only when
// an event_t section exists (no section is invented).

/// `CUSTOM_NONE` (net_encode.h: encodeDll `none`).
pub const CUSTOM_NONE: i32 = 0;
/// `CUSTOM_SERVER_ENCODE` (encodeDll `gamedll`).
pub const CUSTOM_SERVER_ENCODE: i32 = 1;
/// `CUSTOM_CLIENT_ENCODE` (encodeDll `clientdll`).
pub const CUSTOM_CLIENT_ENCODE: i32 = 2;

/// One parsed `DEFINE_DELTA[_POST]` line (owned twin of `DeltaField`:
/// the carrier offset/size are resolved only on `DeltaField` conversion).
#[derive(Clone, Debug, PartialEq)]
pub struct DeltaFieldDef {
    pub name: String,
    pub flags: i32,
    pub bits: i32,
    pub multiplier: f32,
    pub post_multiplier: f32,
}

/// One parsed `delta.lst` section (`delta_info_t` subset: name, encoder
/// dll/func, custom-encode kind, and the active field list in file order).
#[derive(Clone, Debug, PartialEq)]
pub struct DeltaTableDef {
    pub name: String,
    pub encode_dll: String,
    pub encode_func: String,
    pub custom_encode: i32,
    pub fields: Vec<DeltaFieldDef>,
}

/// Parsed `delta.lst` tables; the integrator stores one and overrides
/// `EngineHooks::delta_fields` to return `fields_for(table, large_coord)`
/// (parsed table when present, `builtin_delta_fields` otherwise — exactly
/// the C precedence: file table wins, hard-coded movevars only as fallback).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeltaTables {
    pub tables: Vec<DeltaTableDef>,
}
impl DeltaTables {
    /// Parse `delta.lst` text (see [`parse_delta_lst`]).
    pub fn parse(text: &str) -> Result<Self, String> {
        Ok(DeltaTables { tables: parse_delta_lst(text)? })
    }
    /// Table by name (case-insensitive, as `Delta_FindStruct`).
    pub fn get(&self, table: &str) -> Option<&DeltaTableDef> {
        self.tables.iter().find(|t| t.name.eq_ignore_ascii_case(table))
    }
    /// Active fields for `table`: the parsed `delta.lst` table converted to
    /// carrier descriptors when present, else the built-in fallback.
    pub fn fields_for(&self, table: &str, large_coord: bool) -> Vec<DeltaField> {
        delta_fields_with_lst(table, &self.tables, large_coord)
    }
}

fn lst_canonical_table(name: &str) -> Option<&'static str> {
    DELTA_TABLE_NAMES.iter().copied().find(|t| t.eq_ignore_ascii_case(name))
}
fn lst_field_names(table: &str) -> &'static [&'static str] {
    match table {
        "usercmd_t" => &CMD_FIELD_NAMES,
        "movevars_t" => &PM_FIELD_NAMES,
        "event_t" => &EV_FIELD_NAMES,
        "weapon_data_t" => &WD_FIELD_NAMES,
        "clientdata_t" => &CD_FIELD_NAMES,
        "entity_state_t" | "entity_state_player_t" | "custom_entity_state_t" => &ENT_FIELD_NAMES,
        _ => &[],
    }
}

/// Tokenizer mirroring `COM_ParseFile` (common.c): whitespace/`//`-comment
/// skip, `"`-quoted strings, single-char tokens `{ } ( ) ' ,`, regular words
/// up to whitespace or a single-char delimiter. Deviation: `|` is also a
/// delimiter token, so `DT_SIGNED|DT_FLOAT` (no spaces) parses the same as
/// the spaced form C requires (C would read one unknown word, flags = 0).
struct LstTokens {
    chars: Vec<char>,
    pos: usize,
}
impl LstTokens {
    fn new(text: &str) -> Self { LstTokens { chars: text.chars().collect(), pos: 0 } }
    fn next_token(&mut self) -> Option<String> {
        loop {
            while self.pos < self.chars.len() && self.chars[self.pos] <= ' ' {
                self.pos += 1;
            }
            if self.pos + 1 < self.chars.len() && self.chars[self.pos] == '/' && self.chars[self.pos + 1] == '/' {
                while self.pos < self.chars.len() && self.chars[self.pos] != '\n' {
                    self.pos += 1;
                }
                continue;
            }
            break;
        }
        if self.pos >= self.chars.len() { return None; }
        let c = self.chars[self.pos];
        if c == '"' {
            self.pos += 1;
            let mut s = String::new();
            while self.pos < self.chars.len() {
                let c = self.chars[self.pos];
                self.pos += 1;
                if c == '\\' && self.pos < self.chars.len() && self.chars[self.pos] == '"' {
                    s.push('"');
                    self.pos += 1;
                    continue;
                }
                if c == '"' { break; }
                s.push(c);
            }
            return Some(s);
        }
        if matches!(c, '{' | '}' | '(' | ')' | '\'' | ',' | '|') {
            self.pos += 1;
            return Some(c.to_string());
        }
        let mut s = String::new();
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            if c <= ' ' || matches!(c, '{' | '}' | '(' | ')' | '\'' | ',' | '|') { break; }
            s.push(c);
            self.pos += 1;
        }
        Some(s)
    }
    fn expect(&mut self, want: &str, ctx: &str) -> Result<String, String> {
        match self.next_token() {
            Some(t) if t == want => Ok(t),
            Some(t) => Err(format!("delta.lst: {}: expected '{}', found '{}'", ctx, want, t)),
            None => Err(format!("delta.lst: {}: expected '{}', found end of file", ctx, want)),
        }
    }
    fn next_or_err(&mut self, ctx: &str) -> Result<String, String> {
        self.next_token().ok_or_else(|| format!("delta.lst: {}: unexpected end of file", ctx))
    }
}

/// `Q_atoi`/`Q_atof` prefix semantics, as an error when there is no number.
fn lst_atoi(tok: &str) -> Result<i32, String> {
    let t: String = tok.chars().take_while(|&c| c.is_ascii_digit() || c == '-' || c == '+').collect();
    let digits: String = t.trim_start_matches(|c| c == '-' || c == '+').to_string();
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("delta.lst: expected integer bits, found '{}'", tok));
    }
    t.parse::<i32>().map_err(|_| format!("delta.lst: bits out of range: '{}'", tok))
}
fn lst_atof(tok: &str) -> Result<f32, String> {
    let mut end = 0usize;
    for (i, c) in tok.char_indices() {
        let ok = c.is_ascii_digit() || c == '.' || ((c == '-' || c == '+') && (i == 0 || matches!(tok.as_bytes()[i - 1], b'e' | b'E'))) || c == 'e' || c == 'E';
        if !ok { break; }
        end = i + c.len_utf8();
    }
    if end == 0 {
        return Err(format!("delta.lst: expected float multiplier, found '{}'", tok));
    }
    tok[..end].parse::<f32>().map_err(|_| format!("delta.lst: bad float multiplier '{}'", tok))
}

/// `Delta_ParseField`: `( name , FLAGS , bits , mult [, post] )` where FLAGS
/// is `DT_*` tokens separated by `|` (unknown tokens ignored, as in C) and
/// terminated by `,`; the optional trailing `,` is consumed when present.
fn lst_parse_field(ts: &mut LstTokens, table: &str, b_post: bool) -> Result<DeltaFieldDef, String> {
    let ctx = format!("{} field", table);
    ts.expect("(", &ctx)?;
    let name = ts.next_or_err(&format!("{}: missing field name", ctx))?;
    if !lst_field_names(table).contains(&name.as_str()) {
        return Err(format!("delta.lst: unknown field '{}' for struct '{}'", name, table));
    }
    ts.expect(",", &format!("{}: after field name '{}'", ctx, name))?;
    let mut flags = 0i32;
    loop {
        let tok = ts.next_or_err(&format!("{}: flags of '{}'", ctx, name))?;
        if tok == "," { break; }
        if tok == "|" { continue; }
        flags |= match tok.as_str() {
            "DT_BYTE" => DT_BYTE,
            "DT_SHORT" => DT_SHORT,
            "DT_FLOAT" => DT_FLOAT,
            "DT_INTEGER" => DT_INTEGER,
            "DT_ANGLE" => DT_ANGLE,
            "DT_TIMEWINDOW_8" => DT_TIMEWINDOW_8,
            "DT_TIMEWINDOW_BIG" => DT_TIMEWINDOW_BIG,
            "DT_STRING" => DT_STRING,
            "DT_SIGNED" => DT_SIGNED,
            _ => 0,
        };
    }
    let bits_tok = ts.next_or_err(&format!("{}: bits of '{}'", ctx, name))?;
    let bits = lst_atoi(&bits_tok)?;
    ts.expect(",", &format!("{}: after bits of '{}'", ctx, name))?;
    let mult_tok = ts.next_or_err(&format!("{}: multiplier of '{}'", ctx, name))?;
    let multiplier = lst_atof(&mult_tok)?;
    let post_multiplier = if b_post {
        ts.expect(",", &format!("{}: after multiplier of '{}'", ctx, name))?;
        let post_tok = ts.next_or_err(&format!("{}: post_multiplier of '{}'", ctx, name))?;
        lst_atof(&post_tok)?
    } else {
        1.0
    };
    ts.expect(")", &format!("{}: after '{}'", ctx, name))?;
    // optional ',' post-symbol (C: peek one token, rewind when not ',')
    let save = ts.pos;
    match ts.next_token() {
        Some(t) if t == "," => {}
        _ => ts.pos = save,
    }
    Ok(DeltaFieldDef { name, flags, bits, multiplier, post_multiplier })
}

/// Parse a whole `delta.lst` (`Delta_InitFields` + `Delta_ParseTable`):
/// sections of `<struct> <dll> [func] { DEFINE_DELTA[_POST](...)... }` in
/// any order; a repeated struct section replaces the earlier one (C resets
/// `numFields` per section). C `Sys_Error`/`Host_Error` cases are returned
/// as `Err` (unknown struct/field, missing `{`, truncated field, ...).
pub fn parse_delta_lst(text: &str) -> Result<Vec<DeltaTableDef>, String> {
    let mut ts = LstTokens::new(text);
    let mut tables: Vec<DeltaTableDef> = Vec::new();
    while let Some(tok) = ts.next_token() {
        let canon = lst_canonical_table(&tok)
            .ok_or_else(|| format!("delta.lst: unknown struct '{}'", tok))?;
        let encode_dll = ts.next_or_err(&format!("{}: missing encoder dll", canon))?;
        let encode_func = if encode_dll.eq_ignore_ascii_case("none") {
            "null".to_string()
        } else {
            ts.next_or_err(&format!("{}: missing encoder func", canon))?
        };
        let open = ts.next_or_err(&format!("{}: missing '{{'", canon))?;
        if open != "{" {
            return Err(format!("delta.lst: missing '{{' in section {}, found '{}'", canon, open));
        }
        let custom_encode = if encode_dll.eq_ignore_ascii_case("none") {
            CUSTOM_NONE
        } else if encode_dll.eq_ignore_ascii_case("gamedll") {
            CUSTOM_SERVER_ENCODE
        } else if encode_dll.eq_ignore_ascii_case("clientdll") {
            CUSTOM_CLIENT_ENCODE
        } else {
            CUSTOM_NONE
        };
        let mut fields = Vec::new();
        loop {
            let t = ts.next_or_err(&format!("{}: unexpected end of file in section", canon))?;
            if t == "DEFINE_DELTA" {
                fields.push(lst_parse_field(&mut ts, canon, false)?);
            } else if t == "DEFINE_DELTA_POST" {
                fields.push(lst_parse_field(&mut ts, canon, true)?);
            } else if t.starts_with('}') {
                break;
            }
            // any other token is skipped, as in Delta_ParseTable
        }
        let def = DeltaTableDef {
            name: canon.to_string(),
            encode_dll,
            encode_func,
            custom_encode,
            fields,
        };
        if let Some(old) = tables.iter_mut().find(|t| t.name == canon) {
            *old = def;
        } else {
            tables.push(def);
        }
    }
    // Delta_InitFields tail: Delta_AddField(event_t, velocity[i], ...) x3
    // (skipped per-field when the file already defines it).
    if let Some(ev) = tables.iter_mut().find(|t| t.name == "event_t") {
        for nm in ["velocity[0]", "velocity[1]", "velocity[2]"] {
            if !ev.fields.iter().any(|f| f.name == nm) {
                ev.fields.push(DeltaFieldDef {
                    name: nm.to_string(),
                    flags: DT_FLOAT | DT_SIGNED,
                    bits: 16,
                    multiplier: 8.0,
                    post_multiplier: 1.0,
                });
            }
        }
    }
    Ok(tables)
}

/// Convert one parsed table to codec descriptors: name/offset/size are
/// resolved against the built-in carrier table (the static `*_fields[]`
/// names are the same list C validates against). Tables without a carrier
/// struct in this batch (`event_t`/`clientdata_t`/`weapon_data_t`) get
/// offset/size 0 — the integrator must map them onto its own structs.
pub fn delta_table_def_to_fields(def: &DeltaTableDef) -> Vec<DeltaField> {
    let builtin = builtin_delta_fields(&def.name, false);
    def.fields.iter().map(|f| {
        if let Some(b) = builtin.iter().find(|b| b.name == f.name.as_str()) {
            DeltaField { name: b.name, offset: b.offset, size: b.size, flags: f.flags,
                         multiplier: f.multiplier, post_multiplier: f.post_multiplier,
                         bits: f.bits, inactive: false }
        } else {
            let name: &'static str = lst_field_names(&def.name).iter()
                .find(|&&n| n == f.name.as_str()).copied().unwrap_or("");
            DeltaField { name, offset: 0, size: 0, flags: f.flags,
                         multiplier: f.multiplier, post_multiplier: f.post_multiplier,
                         bits: f.bits, inactive: false }
        }
    }).collect()
}

/// `delta_fields` applying `delta.lst` tables over the built-ins: when
/// `parsed` contains `table` (even with zero fields), that table wins
/// ([`delta_table_def_to_fields`]); otherwise `builtin_delta_fields`
/// (the hard-coded C `movevars_t` fallback included).
pub fn delta_fields_with_lst(table: &str, parsed: &[DeltaTableDef], large_coord: bool) -> Vec<DeltaField> {
    if let Some(def) = parsed.iter().find(|t| t.name.eq_ignore_ascii_case(table)) {
        return delta_table_def_to_fields(def);
    }
    builtin_delta_fields(table, large_coord)
}

// ---- little-endian byte images (C struct memory) ----

fn put_bytes(b: &mut [u8], off: usize, src: &[u8]) { b[off..off + src.len()].copy_from_slice(src); }
pub fn usercmd_to_bytes(c: &UserCmd) -> Vec<u8> {
    let mut b = vec![0u8; std::mem::size_of::<UserCmd>()];
    put_bytes(&mut b, std::mem::offset_of!(UserCmd, lerp_msec), &c.lerp_msec.to_le_bytes());
    put_bytes(&mut b, std::mem::offset_of!(UserCmd, msec), &c.msec.to_le_bytes()[..1]);
    for i in 0..3 {
        put_bytes(&mut b, std::mem::offset_of!(UserCmd, viewangles) + 4 * i, &c.viewangles[i].to_le_bytes());
        put_bytes(&mut b, std::mem::offset_of!(UserCmd, impact_position) + 4 * i, &c.impact_position[i].to_le_bytes());
    }
    put_bytes(&mut b, std::mem::offset_of!(UserCmd, forwardmove), &c.forwardmove.to_le_bytes());
    put_bytes(&mut b, std::mem::offset_of!(UserCmd, sidemove), &c.sidemove.to_le_bytes());
    put_bytes(&mut b, std::mem::offset_of!(UserCmd, upmove), &c.upmove.to_le_bytes());
    put_bytes(&mut b, std::mem::offset_of!(UserCmd, lightlevel), &c.lightlevel.to_le_bytes()[..1]);
    put_bytes(&mut b, std::mem::offset_of!(UserCmd, buttons), &c.buttons.to_le_bytes());
    put_bytes(&mut b, std::mem::offset_of!(UserCmd, impulse), &c.impulse.to_le_bytes()[..1]);
    put_bytes(&mut b, std::mem::offset_of!(UserCmd, weaponselect), &c.weaponselect.to_le_bytes()[..1]);
    put_bytes(&mut b, std::mem::offset_of!(UserCmd, impact_index), &c.impact_index.to_le_bytes());
    b
}
pub fn usercmd_from_bytes(b: &[u8]) -> UserCmd {
    let g16 = |o: usize| i16::from_le_bytes([b[o], b[o + 1]]);
    let g32i = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let g32f = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let mut c = UserCmd::default();
    c.lerp_msec = g16(std::mem::offset_of!(UserCmd, lerp_msec));
    c.msec = b[std::mem::offset_of!(UserCmd, msec)];
    for i in 0..3 {
        c.viewangles[i] = g32f(std::mem::offset_of!(UserCmd, viewangles) + 4 * i);
        c.impact_position[i] = g32f(std::mem::offset_of!(UserCmd, impact_position) + 4 * i);
    }
    c.forwardmove = g32f(std::mem::offset_of!(UserCmd, forwardmove));
    c.sidemove = g32f(std::mem::offset_of!(UserCmd, sidemove));
    c.upmove = g32f(std::mem::offset_of!(UserCmd, upmove));
    c.lightlevel = b[std::mem::offset_of!(UserCmd, lightlevel)];
    c.buttons = u16::from_le_bytes([b[std::mem::offset_of!(UserCmd, buttons)], b[std::mem::offset_of!(UserCmd, buttons) + 1]]);
    c.impulse = b[std::mem::offset_of!(UserCmd, impulse)];
    c.weaponselect = b[std::mem::offset_of!(UserCmd, weaponselect)];
    c.impact_index = g32i(std::mem::offset_of!(UserCmd, impact_index));
    c
}

pub fn movevars_to_bytes(m: &Movevars) -> Vec<u8> {
    let mut b = vec![0u8; std::mem::size_of::<Movevars>()];
    let f = |b: &mut [u8], o: usize, v: f32| put_bytes(b, o, &v.to_le_bytes());
    let i = |b: &mut [u8], o: usize, v: i32| put_bytes(b, o, &v.to_le_bytes());
    macro_rules! fo { ($fld:ident) => { std::mem::offset_of!(Movevars, $fld) } }
    f(&mut b, fo!(gravity), m.gravity);
    f(&mut b, fo!(stopspeed), m.stopspeed);
    f(&mut b, fo!(maxspeed), m.maxspeed);
    f(&mut b, fo!(spectatormaxspeed), m.spectatormaxspeed);
    f(&mut b, fo!(accelerate), m.accelerate);
    f(&mut b, fo!(airaccelerate), m.airaccelerate);
    f(&mut b, fo!(wateraccelerate), m.wateraccelerate);
    f(&mut b, fo!(friction), m.friction);
    f(&mut b, fo!(edgefriction), m.edgefriction);
    f(&mut b, fo!(waterfriction), m.waterfriction);
    f(&mut b, fo!(entgravity), m.entgravity);
    f(&mut b, fo!(bounce), m.bounce);
    f(&mut b, fo!(stepsize), m.stepsize);
    f(&mut b, fo!(maxvelocity), m.maxvelocity);
    f(&mut b, fo!(zmax), m.zmax);
    f(&mut b, fo!(waveHeight), m.waveHeight);
    i(&mut b, fo!(footsteps), m.footsteps);
    put_bytes(&mut b, fo!(skyName), &m.skyName);
    f(&mut b, fo!(rollangle), m.rollangle);
    f(&mut b, fo!(rollspeed), m.rollspeed);
    f(&mut b, fo!(skycolor_r), m.skycolor_r);
    f(&mut b, fo!(skycolor_g), m.skycolor_g);
    f(&mut b, fo!(skycolor_b), m.skycolor_b);
    f(&mut b, fo!(skyvec_x), m.skyvec_x);
    f(&mut b, fo!(skyvec_y), m.skyvec_y);
    f(&mut b, fo!(skyvec_z), m.skyvec_z);
    i(&mut b, fo!(features), m.features);
    i(&mut b, fo!(fog_settings), m.fog_settings);
    f(&mut b, fo!(wateralpha), m.wateralpha);
    f(&mut b, fo!(skydir_x), m.skydir_x);
    f(&mut b, fo!(skydir_y), m.skydir_y);
    f(&mut b, fo!(skydir_z), m.skydir_z);
    f(&mut b, fo!(skyangle), m.skyangle);
    b
}
pub fn movevars_from_bytes(b: &[u8]) -> Movevars {
    let gf = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let gi = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let mut m = Movevars::default();
    macro_rules! fo { ($fld:ident) => { std::mem::offset_of!(Movevars, $fld) } }
    m.gravity = gf(fo!(gravity)); m.stopspeed = gf(fo!(stopspeed));
    m.maxspeed = gf(fo!(maxspeed)); m.spectatormaxspeed = gf(fo!(spectatormaxspeed));
    m.accelerate = gf(fo!(accelerate)); m.airaccelerate = gf(fo!(airaccelerate));
    m.wateraccelerate = gf(fo!(wateraccelerate)); m.friction = gf(fo!(friction));
    m.edgefriction = gf(fo!(edgefriction)); m.waterfriction = gf(fo!(waterfriction));
    m.entgravity = gf(fo!(entgravity)); m.bounce = gf(fo!(bounce));
    m.stepsize = gf(fo!(stepsize)); m.maxvelocity = gf(fo!(maxvelocity));
    m.zmax = gf(fo!(zmax)); m.waveHeight = gf(fo!(waveHeight));
    m.footsteps = gi(fo!(footsteps));
    m.skyName.copy_from_slice(&b[fo!(skyName)..fo!(skyName) + 32]);
    m.rollangle = gf(fo!(rollangle)); m.rollspeed = gf(fo!(rollspeed));
    m.skycolor_r = gf(fo!(skycolor_r)); m.skycolor_g = gf(fo!(skycolor_g));
    m.skycolor_b = gf(fo!(skycolor_b));
    m.skyvec_x = gf(fo!(skyvec_x)); m.skyvec_y = gf(fo!(skyvec_y)); m.skyvec_z = gf(fo!(skyvec_z));
    m.features = gi(fo!(features)); m.fog_settings = gi(fo!(fog_settings));
    m.wateralpha = gf(fo!(wateralpha));
    m.skydir_x = gf(fo!(skydir_x)); m.skydir_y = gf(fo!(skydir_y)); m.skydir_z = gf(fo!(skydir_z));
    m.skyangle = gf(fo!(skyangle));
    m
}

pub fn entity_state_to_bytes(e: &EntityState) -> Vec<u8> {
    let mut b = vec![0u8; std::mem::size_of::<EntityState>()];
    macro_rules! fo { ($fld:ident) => { std::mem::offset_of!(EntityState, $fld) } }
    let f = |b: &mut [u8], o: usize, v: f32| put_bytes(b, o, &v.to_le_bytes());
    let i = |b: &mut [u8], o: usize, v: i32| put_bytes(b, o, &v.to_le_bytes());
    let v3 = |b: &mut [u8], o: usize, v: Vec3| { for k in 0..3 { put_bytes(b, o + 4 * k, &v[k].to_le_bytes()); } };
    i(&mut b, fo!(entityType), e.entityType);
    i(&mut b, fo!(number), e.number);
    f(&mut b, fo!(msg_time), e.msg_time);
    i(&mut b, fo!(messagenum), e.messagenum);
    v3(&mut b, fo!(origin), e.origin);
    v3(&mut b, fo!(angles), e.angles);
    i(&mut b, fo!(modelindex), e.modelindex);
    i(&mut b, fo!(sequence), e.sequence);
    f(&mut b, fo!(frame), e.frame);
    i(&mut b, fo!(colormap), e.colormap);
    put_bytes(&mut b, fo!(skin), &e.skin.to_le_bytes());
    put_bytes(&mut b, fo!(solid), &e.solid.to_le_bytes());
    i(&mut b, fo!(effects), e.effects);
    f(&mut b, fo!(scale), e.scale);
    put_bytes(&mut b, fo!(eflags), &e.eflags.to_le_bytes()[..1]);
    i(&mut b, fo!(rendermode), e.rendermode);
    i(&mut b, fo!(renderamt), e.renderamt);
    put_bytes(&mut b, fo!(rendercolor), &[e.rendercolor.r, e.rendercolor.g, e.rendercolor.b]);
    i(&mut b, fo!(renderfx), e.renderfx);
    i(&mut b, fo!(movetype), e.movetype);
    f(&mut b, fo!(animtime), e.animtime);
    f(&mut b, fo!(framerate), e.framerate);
    i(&mut b, fo!(body), e.body);
    put_bytes(&mut b, fo!(controller), &e.controller);
    put_bytes(&mut b, fo!(blending), &e.blending);
    v3(&mut b, fo!(velocity), e.velocity);
    v3(&mut b, fo!(mins), e.mins);
    v3(&mut b, fo!(maxs), e.maxs);
    i(&mut b, fo!(aiment), e.aiment);
    i(&mut b, fo!(owner), e.owner);
    f(&mut b, fo!(friction), e.friction);
    f(&mut b, fo!(gravity), e.gravity);
    i(&mut b, fo!(team), e.team);
    i(&mut b, fo!(playerclass), e.playerclass);
    i(&mut b, fo!(health), e.health);
    i(&mut b, fo!(spectator), e.spectator);
    i(&mut b, fo!(weaponmodel), e.weaponmodel);
    i(&mut b, fo!(gaitsequence), e.gaitsequence);
    v3(&mut b, fo!(basevelocity), e.basevelocity);
    i(&mut b, fo!(usehull), e.usehull);
    i(&mut b, fo!(oldbuttons), e.oldbuttons);
    i(&mut b, fo!(onground), e.onground);
    i(&mut b, fo!(iStepLeft), e.iStepLeft);
    f(&mut b, fo!(flFallVelocity), e.flFallVelocity);
    f(&mut b, fo!(fov), e.fov);
    i(&mut b, fo!(weaponanim), e.weaponanim);
    v3(&mut b, fo!(startpos), e.startpos);
    v3(&mut b, fo!(endpos), e.endpos);
    f(&mut b, fo!(impacttime), e.impacttime);
    f(&mut b, fo!(starttime), e.starttime);
    i(&mut b, fo!(iuser1), e.iuser1); i(&mut b, fo!(iuser2), e.iuser2);
    i(&mut b, fo!(iuser3), e.iuser3); i(&mut b, fo!(iuser4), e.iuser4);
    f(&mut b, fo!(fuser1), e.fuser1); f(&mut b, fo!(fuser2), e.fuser2);
    f(&mut b, fo!(fuser3), e.fuser3); f(&mut b, fo!(fuser4), e.fuser4);
    v3(&mut b, fo!(vuser1), e.vuser1); v3(&mut b, fo!(vuser2), e.vuser2);
    v3(&mut b, fo!(vuser3), e.vuser3); v3(&mut b, fo!(vuser4), e.vuser4);
    b
}
pub fn entity_state_from_bytes(b: &[u8]) -> EntityState {
    macro_rules! fo { ($fld:ident) => { std::mem::offset_of!(EntityState, $fld) } }
    let gf = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let gi = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let g16 = |o: usize| i16::from_le_bytes([b[o], b[o + 1]]);
    let gv3 = |o: usize| [gf(o), gf(o + 4), gf(o + 8)];
    let mut e = EntityState::default();
    e.entityType = gi(fo!(entityType)); e.number = gi(fo!(number));
    e.msg_time = gf(fo!(msg_time)); e.messagenum = gi(fo!(messagenum));
    e.origin = gv3(fo!(origin)); e.angles = gv3(fo!(angles));
    e.modelindex = gi(fo!(modelindex)); e.sequence = gi(fo!(sequence));
    e.frame = gf(fo!(frame)); e.colormap = gi(fo!(colormap));
    e.skin = g16(fo!(skin)); e.solid = g16(fo!(solid));
    e.effects = gi(fo!(effects)); e.scale = gf(fo!(scale));
    e.eflags = b[fo!(eflags)];
    e.rendermode = gi(fo!(rendermode)); e.renderamt = gi(fo!(renderamt));
    e.rendercolor = Color24R { r: b[fo!(rendercolor)], g: b[fo!(rendercolor) + 1], b: b[fo!(rendercolor) + 2] };
    e.renderfx = gi(fo!(renderfx)); e.movetype = gi(fo!(movetype));
    e.animtime = gf(fo!(animtime)); e.framerate = gf(fo!(framerate));
    e.body = gi(fo!(body));
    e.controller.copy_from_slice(&b[fo!(controller)..fo!(controller) + 4]);
    e.blending.copy_from_slice(&b[fo!(blending)..fo!(blending) + 4]);
    e.velocity = gv3(fo!(velocity)); e.mins = gv3(fo!(mins)); e.maxs = gv3(fo!(maxs));
    e.aiment = gi(fo!(aiment)); e.owner = gi(fo!(owner));
    e.friction = gf(fo!(friction)); e.gravity = gf(fo!(gravity));
    e.team = gi(fo!(team)); e.playerclass = gi(fo!(playerclass));
    e.health = gi(fo!(health)); e.spectator = gi(fo!(spectator));
    e.weaponmodel = gi(fo!(weaponmodel)); e.gaitsequence = gi(fo!(gaitsequence));
    e.basevelocity = gv3(fo!(basevelocity));
    e.usehull = gi(fo!(usehull)); e.oldbuttons = gi(fo!(oldbuttons));
    e.onground = gi(fo!(onground)); e.iStepLeft = gi(fo!(iStepLeft));
    e.flFallVelocity = gf(fo!(flFallVelocity)); e.fov = gf(fo!(fov));
    e.weaponanim = gi(fo!(weaponanim));
    e.startpos = gv3(fo!(startpos)); e.endpos = gv3(fo!(endpos));
    e.impacttime = gf(fo!(impacttime)); e.starttime = gf(fo!(starttime));
    e.iuser1 = gi(fo!(iuser1)); e.iuser2 = gi(fo!(iuser2));
    e.iuser3 = gi(fo!(iuser3)); e.iuser4 = gi(fo!(iuser4));
    e.fuser1 = gf(fo!(fuser1)); e.fuser2 = gf(fo!(fuser2));
    e.fuser3 = gf(fo!(fuser3)); e.fuser4 = gf(fo!(fuser4));
    e.vuser1 = gv3(fo!(vuser1)); e.vuser2 = gv3(fo!(vuser2));
    e.vuser3 = gv3(fo!(vuser3)); e.vuser4 = gv3(fo!(vuser4));
    e
}

/// `MSG_WriteDeltaEntity` core (net_encode.c:1736). Returns true when a
/// message was left in `buf`. `to == None` → remove delta (word number +
/// 2-bit remove type 2/1). Bad `to.number` (outside `[0, max_entities)`,
/// C `GI->max_edicts` check) → nothing written, false. Entity header:
/// word number + `0`(2 bits, alive) + entityType-changed bit (+ type, 2 bits).
/// Table by `to.entityType`: NORMAL → player ? entity_state_player_t :
/// entity_state_t; BEAM → custom_entity_state_t; other → nothing written
/// beyond the header (C `ASSERT(dt)` — here the header stays, no fields).
fn write_msg_delta_entity(fields: &mut [DeltaField], buf: &mut BitBuf, from: &EntityState,
                          to: Option<&EntityState>, force: bool, _player: bool,
                          timebase: f32, max_entities: i32) -> bool {
    if to.is_none() {
        buf.write_word(from.number as u16);
        buf.write_ubits(if force { 2 } else { 1 }, 2);
        return true;
    }
    let to = to.unwrap();
    let start_bit = buf.num_bits_written();
    if to.number < 0 || to.number >= max_entities { return false; }
    buf.write_word(to.number as u16);
    buf.write_ubits(0, 2);
    if to.entityType != from.entityType {
        buf.write_one_bit(true);
        buf.write_ubits(to.entityType as u32, 2);
    } else {
        buf.write_one_bit(false);
    }
    let _table_name = if to.entityType == ENTITY_NORMAL {
        if _player { "entity_state_player_t" } else { "entity_state_t" }
    } else if to.entityType == ENTITY_BEAM {
        "custom_entity_state_t"
    } else {
        return true;
    };
    for f in fields.iter_mut() { f.inactive = false; }
    let fb = entity_state_to_bytes(from);
    let tb = entity_state_to_bytes(to);
    let mut num_changes = 0i32;
    for f in fields.iter() {
        if delta_write_field(buf, f, &fb, &tb, timebase) { num_changes += 1; }
    }
    if num_changes == 0 && !force {
        buf.seek_to_bit(start_bit);
        return false;
    }
    true
}



/// `MSG_ReadDeltaEntity` core (net_encode.c:1827): entity number already read
/// by the caller. `*to = *from`, `to.number = number`. Remove types: 1 →
/// zeroed + false; 2 → zeroed with number=-1 + false. Otherwise the
/// entityType-changed bit follows, then per-field decode. Returns true when
/// a delta update was parsed (incl. the C "broken delta" path).
pub fn msg_read_delta_entity(msg: &mut BitReader, from: &EntityState, to: &mut EntityState,
                             number: i32, _player: bool, timebase: f32,
                             fields: &[DeltaField]) -> bool {
    *to = *from;
    to.number = number;
    let remove_type = msg.read_bits(2);
    if remove_type != 0 {
        *to = EntityState::default();
        if remove_type & 1 != 0 { return false; }
        if remove_type & 2 != 0 { to.number = -1; return false; }
        return false;
    }
    if msg.read_one_bit() {
        to.entityType = msg.read_bits(2) as i32;
    }
    if to.entityType != ENTITY_NORMAL && to.entityType != ENTITY_BEAM {
        // C logs "broken delta" and returns true without reading fields.
        return true;
    }
    let fb = entity_state_to_bytes(from);
    let mut out = entity_state_to_bytes(to);
    for f in fields {
        delta_read_field(msg, f, &fb, &mut out, timebase);
    }
    *to = entity_state_from_bytes(&out);
    true
}

/// `Delta_ParseTableField` read-side twin (net_encode.c:508): returns
/// (table_index, field) with name/flags/bits/multipliers resolved. The
/// leading `svc_deltatable` byte is consumed by the caller (as in C).
/// `Err` mirrors C `Host_Error` (bad table / bad nameIndex).
pub fn delta_parse_table_field(msg: &mut BitReader) -> Result<(i32, DeltaField), String> {
    let table_index = msg.read_bits(4) as i32;
    let table_name = match DELTA_TABLE_NAMES.get(table_index as usize) {
        Some(n) => *n,
        None => return Err("Delta_ParseTableField: not initialized".to_string()),
    };
    let name_index = msg.read_bits(8) as i32;
    let max_fields = delta_max_fields(table_name);
    if name_index < 0 || name_index >= max_fields {
        return Err("Delta_ParseTableField: wrong nameIndex".to_string());
    }
    let name = match table_name {
        "usercmd_t" => CMD_FIELD_NAMES[name_index as usize],
        "movevars_t" => PM_FIELD_NAMES[name_index as usize],
        "event_t" => EV_FIELD_NAMES[name_index as usize],
        "weapon_data_t" => WD_FIELD_NAMES[name_index as usize],
        "clientdata_t" => CD_FIELD_NAMES[name_index as usize],
        _ => ENT_FIELD_NAMES[name_index as usize],
    };
    let flags = msg.read_bits(10) as i32;
    let bits = msg.read_bits(5) as i32 + 1;
    let mut mul = 1.0f32;
    let mut post_mul = 1.0f32;
    if msg.read_one_bit() { mul = msg.read_float(); }
    if msg.read_one_bit() { post_mul = msg.read_float(); }
    Ok((table_index, DeltaField { name, offset: 0, size: 0, flags, multiplier: mul,
                                  post_multiplier: post_mul, bits, inactive: false }))
}

fn rd_u8(b: &[u8], off: i32) -> u8 { b.get(off as usize).copied().unwrap_or(0) }
fn rd_i8(b: &[u8], off: i32) -> i8 { rd_u8(b, off) as i8 }
fn rd_u16(b: &[u8], off: i32) -> u16 {
    let o = off as usize;
    u16::from_le_bytes([rd_u8(b, (o) as i32), rd_u8(b, (o + 1) as i32)])
}
fn rd_i16(b: &[u8], off: i32) -> i16 { rd_u16(b, off) as i16 }
fn rd_u32(b: &[u8], off: i32) -> u32 {
    let o = off as usize;
    u32::from_le_bytes([rd_u8(b, o as i32), rd_u8(b, (o + 1) as i32), rd_u8(b, (o + 2) as i32), rd_u8(b, (o + 3) as i32)])
}
fn rd_i32(b: &[u8], off: i32) -> i32 { rd_u32(b, off) as i32 }
fn rd_f32(b: &[u8], off: i32) -> f32 { f32::from_bits(rd_u32(b, off)) }
fn wr_u8(b: &mut [u8], off: i32, v: u8) { if let Some(p) = b.get_mut(off as usize) { *p = v; } }
fn wr_u16(b: &mut [u8], off: i32, v: u16) {
    wr_u8(b, off, (v & 0xFF) as u8); wr_u8(b, off + 1, (v >> 8) as u8);
}
fn wr_u32(b: &mut [u8], off: i32, v: u32) {
    for i in 0..4 { wr_u8(b, off + i as i32, (v >> (8 * i)) as u8); }
}
fn wr_f32(b: &mut [u8], off: i32, v: f32) { wr_u32(b, off, v.to_bits()); }
fn cstr_bytes(b: &[u8], off: i32) -> Vec<u8> {
    let mut v = Vec::new();
    let mut o = off as usize;
    while o < b.len() && b[o] != 0 { v.push(b[o]); o += 1; }
    v
}

/// `Delta_CompareField`: true == equal (unchanged). FLOAT/ANGLE compare raw
/// float bits; TIMEWINDOW_* compare the bit pattern of the rounded float
/// difference; inactive fields always compare equal (C behaviour).
pub fn delta_compare_field(p: &DeltaField, from: &[u8], to: &[u8], timebase: f32) -> bool {
    if p.inactive { return true; }
    let signed = p.flags & DT_SIGNED != 0;
    let off = p.offset;
    let (mut from_f, mut to_f): (i32, i32) = (0, 0);
    if p.flags & DT_BYTE != 0 {
        if signed { from_f = rd_i8(from, off) as i32; to_f = rd_i8(to, off) as i32; }
        else { from_f = rd_u8(from, off) as i32; to_f = rd_u8(to, off) as i32; }
        from_f = delta_clamp_integer_field(from_f, signed, p.bits);
        to_f = delta_clamp_integer_field(to_f, signed, p.bits);
        if p.multiplier != 1.0 { from_f = (from_f as f32 * p.multiplier) as i32; to_f = (to_f as f32 * p.multiplier) as i32; }
    } else if p.flags & DT_SHORT != 0 {
        if signed { from_f = rd_i16(from, off) as i32; to_f = rd_i16(to, off) as i32; }
        else { from_f = rd_u16(from, off) as i32; to_f = rd_u16(to, off) as i32; }
        from_f = delta_clamp_integer_field(from_f, signed, p.bits);
        to_f = delta_clamp_integer_field(to_f, signed, p.bits);
        if p.multiplier != 1.0 { from_f = (from_f as f32 * p.multiplier) as i32; to_f = (to_f as f32 * p.multiplier) as i32; }
    } else if p.flags & DT_INTEGER != 0 {
        if signed { from_f = rd_i32(from, off); to_f = rd_i32(to, off); }
        else { from_f = rd_u32(from, off) as i32; to_f = rd_u32(to, off) as i32; }
        from_f = delta_clamp_integer_field(from_f, signed, p.bits);
        to_f = delta_clamp_integer_field(to_f, signed, p.bits);
        if p.multiplier != 1.0 { from_f = (from_f as f32 * p.multiplier) as i32; to_f = (to_f as f32 * p.multiplier) as i32; }
    } else if p.flags & (DT_FLOAT | DT_ANGLE) != 0 {
        from_f = rd_i32(from, off);
        to_f = rd_i32(to, off);
    } else if p.flags & DT_TIMEWINDOW_8 != 0 {
        let mut val_a = q_rint(rd_f32(from, off) * 100.0) as f32;
        let mut val_b = q_rint(rd_f32(to, off) * 100.0) as f32;
        val_a -= q_rint(timebase * 100.0) as f32;
        val_b -= q_rint(timebase * 100.0) as f32;
        from_f = val_a.to_bits() as i32;
        to_f = val_b.to_bits() as i32;
    } else if p.flags & DT_TIMEWINDOW_BIG != 0 {
        let mut val_a = rd_f32(from, off);
        let mut val_b = rd_f32(to, off);
        if p.multiplier != 1.0 {
            val_a *= p.multiplier; val_b *= p.multiplier;
            val_a = timebase * p.multiplier - val_a;
            val_b = timebase * p.multiplier - val_b;
        } else {
            val_a = timebase - val_a;
            val_b = timebase - val_b;
        }
        from_f = val_a.to_bits() as i32;
        to_f = val_b.to_bits() as i32;
    } else if p.flags & DT_STRING != 0 {
        to_f = if cstr_bytes(from, off) == cstr_bytes(to, off) { 0 } else { 1 };
    }
    from_f == to_f
}

/// `Delta_WriteField`: changed-bit + value if changed. Returns changed.
pub fn delta_write_field(msg: &mut BitBuf, p: &DeltaField, from: &[u8], to: &[u8], timebase: f32) -> bool {
    if delta_compare_field(p, from, to, timebase) {
        msg.write_one_bit(false);
        return false;
    }
    msg.write_one_bit(true);
    let signed = p.flags & DT_SIGNED != 0;
    let off = p.offset;
    if p.flags & DT_BYTE != 0 {
        let mut i_value = rd_u8(to, off) as u32;
        i_value = delta_clamp_integer_field(i_value as i32, signed, p.bits) as u32;
        if p.multiplier != 1.0 { i_value = (i_value as f32 * p.multiplier) as u32; }
        msg.write_bit_long(i_value, p.bits as u32, signed);
    } else if p.flags & DT_SHORT != 0 {
        let mut i_value = rd_u16(to, off) as u32;
        i_value = delta_clamp_integer_field(i_value as i32, signed, p.bits) as u32;
        if p.multiplier != 1.0 { i_value = (i_value as f32 * p.multiplier) as u32; }
        msg.write_bit_long(i_value, p.bits as u32, signed);
    } else if p.flags & DT_INTEGER != 0 {
        let mut i_value = rd_u32(to, off);
        i_value = delta_clamp_integer_field(i_value as i32, signed, p.bits) as u32;
        if p.multiplier != 1.0 { i_value = (i_value as f32 * p.multiplier) as u32; }
        msg.write_bit_long(i_value, p.bits as u32, signed);
    } else if p.flags & DT_FLOAT != 0 {
        let i_value = (rd_f32(to, off) * p.multiplier) as i32;
        msg.write_bit_long(i_value as u32, p.bits as u32, signed);
    } else if p.flags & DT_ANGLE != 0 {
        // C note: multipliers are never applied to angles.
        msg.write_bit_angle(rd_f32(to, off), p.bits as u32);
    } else if p.flags & DT_TIMEWINDOW_8 != 0 {
        let fl_time = (q_rint(timebase * 100.0) - q_rint(rd_f32(to, off) * 100.0)) as f32;
        msg.write_bit_long(fl_time.abs() as u32, p.bits as u32, signed);
    } else if p.flags & DT_TIMEWINDOW_BIG != 0 {
        let fl_time = timebase * p.multiplier - rd_f32(to, off) * p.multiplier;
        msg.write_bit_long(fl_time.abs() as u32, p.bits as u32, signed);
    } else if p.flags & DT_STRING != 0 {
        for b in cstr_bytes(to, off) { msg.write_byte(b); }
        msg.write_byte(0);
    }
    true
}

/// `Delta_ReadField`: reads changed-bit + value, reconstructs into `to`
/// (`*to = *from` first, as in C callers). Returns the changed flag.
pub fn delta_read_field(msg: &mut BitReader, p: &DeltaField, from: &[u8], to: &mut [u8], timebase: f32) -> bool {
    let b_changed = msg.read_one_bit();
    let signed = p.flags & DT_SIGNED != 0;
    let off = p.offset;
    if p.flags & DT_BYTE != 0 {
        let i_value = if b_changed {
            let mut v = msg.read_bit_long(p.bits as u32, signed);
            if p.multiplier != 1.0 { v = (v as f32 / p.multiplier) as u32; }
            v
        } else { rd_u8(from, off) as u32 };
        wr_u8(to, off, i_value as u8);
    } else if p.flags & DT_SHORT != 0 {
        let i_value = if b_changed {
            let mut v = msg.read_bit_long(p.bits as u32, signed);
            if p.multiplier != 1.0 { v = (v as f32 / p.multiplier) as u32; }
            v
        } else { rd_u16(from, off) as u32 };
        wr_u16(to, off, i_value as u16);
    } else if p.flags & DT_INTEGER != 0 {
        let i_value = if b_changed {
            let mut v = msg.read_bit_long(p.bits as u32, signed);
            if p.multiplier != 1.0 { v = (v as f32 / p.multiplier) as u32; }
            v
        } else { rd_u32(from, off) };
        wr_u32(to, off, i_value);
    } else if p.flags & DT_FLOAT != 0 {
        let fl_value = if b_changed {
            let i_value = msg.read_bit_long(p.bits as u32, signed) as i32;
            i_value as f32 * (1.0 / p.multiplier) * p.post_multiplier
        } else { rd_f32(from, off) };
        wr_f32(to, off, fl_value);
    } else if p.flags & DT_ANGLE != 0 {
        let fl_angle = if b_changed { msg.read_bit_angle(p.bits as u32) } else { rd_f32(from, off) };
        wr_f32(to, off, fl_angle);
    } else if p.flags & DT_TIMEWINDOW_8 != 0 {
        let fl_time = if b_changed {
            let i_value = msg.read_bit_long(p.bits as u32, signed);
            timebase + ((i_value as f32 * 0.01) as i32) as f32
        } else { rd_f32(from, off) };
        wr_f32(to, off, fl_time);
    } else if p.flags & DT_TIMEWINDOW_BIG != 0 {
        let fl_time = if b_changed {
            let i_value = msg.read_bit_long(p.bits as u32, signed) as i32;
            timebase + i_value as f32 * (1.0 / p.multiplier)
        } else { rd_f32(from, off) };
        wr_f32(to, off, fl_time);
    } else if p.flags & DT_STRING != 0 {
        let bytes = if b_changed { msg.read_string_bytes() } else { cstr_bytes(from, off) };
        // Q_strncpy(pOut, pStr, size): zero-pad to `size`, truncate, NUL-terminate.
        let size = if p.size > 0 { p.size as usize } else { bytes.len() + 1 };
        for i in 0..size {
            let v = if i < bytes.len() { bytes[i] } else { 0 };
            wr_u8(to, off + i as i32, v);
        }
    }
    b_changed
}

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
    // engine-bound world trace: `SV_Move(start, mins, maxs, end, type, ent)`
    // (sv_world.c). This batch only needs point traces (mins=maxs=0, the
    // SV_GetCrossEnt form) — the integrator overrides with the real BSP
    // trace. Neutral default: unimpeded straight line (`endpos == to`, no
    // hit), i.e. C with an empty world; never panics.
    fn trace_move(&mut self, _from: Vec3, to: Vec3, _ignore: usize) -> TraceRes {
        TraceRes { ent: None, endpos: to, inwater: false }
    }
    /// Entity-AABB source for the local point trace used by
    /// `sv_get_cross_ent` when the hook trace above reports no hit.
    ///
    /// C `SV_ClipToLinks` tests the solid edicts linked in the area tree
    /// (sv_world.c) against the swept box; this batch has no area tree or
    /// BSP world-0, so the candidate set is read through this hook. Default
    /// empty (neutral empty world). Values per index: (valid, free,
    /// absmin, absmax, solid, owner). Index 0 (worldspawn) is never
    /// returned here — the BSP/world trace belongs to the integrator's
    /// `trace_move` override.
    fn trace_ents(&self) -> Vec<(bool, bool, Vec3, Vec3, i32, Option<usize>)> { Vec::new() }
    /// Downcast к BSP-хуку для hull/box world-половин TraceModel/
    /// MonsterHull (нейтральные хуки отвечают `trace_move`).
    fn as_bsp_hook(&mut self) -> Option<&BspTraceHook> { None }
    /// `SV_PointContents` для inwater-обогащения entity-хитов
    /// (нейтраль: пустой мир — не вода).
    fn point_contents(&mut self, _pos: Vec3) -> i32 { CONTENTS_EMPTY }
    /// Active delta fields for `table` (`"usercmd_t"`, `"movevars_t"`,
    /// `"entity_state_t"`, `"entity_state_player_t"`, `"custom_entity_state_t"`,
    /// `"event_t"`, `"clientdata_t"`, `"weapon_data_t"`).
    ///
    /// C builds these from the game `delta.lst` (`Delta_InitFields`); with no
    /// supplied table the engine hard-codes only `movevars_t`
    /// (`Delta_Init`, net_encode.c:789-831). Default here: the hard-coded C
    /// movevars table for `"movevars_t"` and, for the other hard-coded
    /// structs, the HLSDK `delta.lst` descriptors in `builtin_*_fields()`.
    /// The integrator MUST override the tables its game `delta.lst` defines
    /// (exact field set/flags/bits/multipliers differ per game) — see
    /// SUMMARY "DELTA NETCODE". Empty vec = "not initialized" (C `Host_Error`
    /// analogue: treated as no fields, never a panic).
    fn delta_fields(&mut self, table: &str) -> Vec<DeltaField> { builtin_delta_fields(table, false) }
    /// `MSG_ReadDeltaUsercmd` (net_encode.c): `*to = *from`, then per-field
    /// `Delta_ReadField`. Default uses `delta_fields("usercmd_t")`.
    fn read_delta_usercmd(&mut self, reader: &mut BitReader, from: &UserCmd, to: &mut UserCmd) {
        let mut fields = self.delta_fields("usercmd_t");
        for f in fields.iter_mut() { f.inactive = false; }
        let from_bytes = usercmd_to_bytes(from);
        let mut out_bytes = from_bytes.clone();
        for f in fields.iter() { delta_read_field(reader, f, &from_bytes, &mut out_bytes, 0.0); }
        *to = usercmd_from_bytes(&out_bytes);
        let _ = &mut fields;
    }
    /// `MSG_WriteDeltaUsercmd` — write-side twin (needed for round-trips and
    /// by integrators that resend client cmds). Default as above.
    fn write_delta_usercmd(&mut self, buf: &mut BitBuf, from: &UserCmd, to: &UserCmd) {
        let mut fields = self.delta_fields("usercmd_t");
        for f in fields.iter_mut() { f.inactive = false; }
        let fb = usercmd_to_bytes(from);
        let tb = usercmd_to_bytes(to);
        for f in fields.iter() { delta_write_field(buf, f, &fb, &tb, 0.0); }
    }
    fn run_cmd(&mut self, _slot: usize, _cmd: &UserCmd, _seq: i32) {}
    /// `MSG_WriteDeltaMovevars` (net_encode.c): `svc_deltamovevars` byte +
    /// per-field delta from `from` (nullmovevars for the full update) to `to`;
    /// rewound to the start bit and `false` when nothing changed.
    /// Legacy signature without explicit states reads the server's states
    /// through `delta_movevars_from`/`delta_movevars_to`.
    fn write_delta_movevars(&mut self, buf: &mut BitBuf) {
        let (from, to) = (self.delta_movevars_from(), self.delta_movevars_to());
        self.write_delta_movevars_states(buf, &from, &to);
    }
    fn write_delta_movevars_states(&mut self, buf: &mut BitBuf, from: &Movevars, to: &Movevars) -> bool {
        let mut fields = self.delta_fields("movevars_t");
        for f in fields.iter_mut() { f.inactive = false; }
        let start_bit = buf.num_bits_written();
        buf.write_byte(SVC_DELTAMOVEARS);
        let fb = movevars_to_bytes(from);
        let tb = movevars_to_bytes(to);
        let mut num_changes = 0i32;
        for f in fields.iter() {
            if delta_write_field(buf, f, &fb, &tb, 0.0) { num_changes += 1; }
        }
        if num_changes == 0 {
            buf.seek_to_bit(start_bit);
            return false;
        }
        true
    }
    /// `MSG_ReadDeltaMovevars` twin (the `svc_deltamovevars` byte is consumed
    /// by the caller, as in C `cl_parse`).
    fn read_delta_movevars(&mut self, reader: &mut BitReader, from: &Movevars, to: &mut Movevars) {
        let mut fields = self.delta_fields("movevars_t");
        for f in fields.iter_mut() { f.inactive = false; }
        let fb = movevars_to_bytes(from);
        let mut out = fb.clone();
        for f in fields.iter() { delta_read_field(reader, f, &fb, &mut out, 0.0); }
        *to = movevars_from_bytes(&out);
    }
    fn delta_movevars_from(&mut self) -> Movevars { Movevars::default() }
    fn delta_movevars_to(&mut self) -> Movevars { Movevars::default() }
    /// `Delta_WriteTableField` (net_encode.c:470): `svc_deltatable` byte +
    /// tableIndex(4) + nameIndex(8) + flags(10) + bits-1(5) + multiplier
    /// presence-bit/float + post_multiplier presence-bit/float. `nameIndex`
    /// is the field's index in its struct's static `*_fields[]` list
    /// (`Delta_IndexForFieldInfo`: usercmd fields are the 16 `cmd_fields`,
    /// movevars the 31 `pm_fields`, entity the 91 `ent_fields`).
    /// Legacy signature (table, field index into the active list) resolves
    /// the field via `delta_fields` + `delta_name_index`; an out-of-range
    /// table/field (C `ASSERT`) writes nothing instead of panicking.
    fn write_table_field(&mut self, buf: &mut BitBuf, table: i32, field: i32) {
        let table_name = match table {
            0 => "event_t",
            1 => "movevars_t",
            2 => "usercmd_t",
            3 => "clientdata_t",
            4 => "weapon_data_t",
            5 => "entity_state_t",
            6 => "entity_state_player_t",
            7 => "custom_entity_state_t",
            _ => return,
        };
        let fields = self.delta_fields_for_write_table(table_name);
        let f = match fields.get(field as usize) { Some(f) => *f, None => return };
        self.write_table_field_desc(buf, table, table_name, &f);
    }
    fn delta_fields_for_write_table(&mut self, table: &str) -> Vec<DeltaField> { self.delta_fields(table) }
    fn write_table_field_desc(&mut self, buf: &mut BitBuf, table: i32, _table_name: &str, f: &DeltaField) {
        if f.name.is_empty() { return; }
        let name_index = delta_name_index(_table_name, f.name);
        buf.write_byte(SVC_DELTATABLE);
        buf.write_ubits(table as u32, 4);
        buf.write_ubits(name_index as u32, 8);
        buf.write_ubits(f.flags as u32, 10);
        buf.write_ubits((f.bits - 1) as u32, 5);
        if f.multiplier != 1.0 { buf.write_one_bit(true); buf.write_float(f.multiplier); }
        else { buf.write_one_bit(false); }
        if f.post_multiplier != 1.0 { buf.write_one_bit(true); buf.write_float(f.post_multiplier); }
        else { buf.write_one_bit(false); }
    }
    /// `MSG_WriteDeltaEntity` (net_encode.c). Legacy signature takes
    /// (base number, is_player, time) and resolves states via the hooks
    /// below; the explicit-state form is the C-faithful one.
    fn write_delta_entity(&mut self, _buf: &mut BitBuf, _base: i32, _is_player: bool, _time: f64) {
        let from = self.delta_entity_from(_base);
        let to = self.delta_entity_to(_base);
        let max_e = self.delta_max_entities();
        let table = if _is_player { "entity_state_player_t" } else { "entity_state_t" };
        let mut fields = self.delta_fields(table);
        for f in fields.iter_mut() { f.inactive = false; }
        // SV_Baselines_f always forces (C: MSG_WriteDeltaEntity(..., true, ...)).
        let _ = write_msg_delta_entity(&mut fields, _buf, &from, to.as_ref(), true, _is_player, _time as f32, max_e);
    }
    fn write_delta_entity_states(&mut self, buf: &mut BitBuf, from: &EntityState,
                                 to: Option<&EntityState>, force: bool, player: bool, time: f64,
                                 max_entities: i32) -> bool {
        let table = match to {
            Some(t) if t.entityType == ENTITY_BEAM => "custom_entity_state_t",
            _ if player => "entity_state_player_t",
            _ => "entity_state_t",
        };
        let mut fields = self.delta_fields(table);
        for f in fields.iter_mut() { f.inactive = false; }
        write_msg_delta_entity(&mut fields, buf, from, to, force, player, time as f32, max_entities)
    }
    fn delta_entity_from(&mut self, _base_number: i32) -> EntityState { EntityState::default() }
    fn delta_entity_to(&mut self, base_number: i32) -> Option<EntityState> {
        let mut e = EntityState::default();
        e.number = base_number;
        Some(e)
    }
    fn delta_max_entities(&mut self) -> i32 { 4096 }
    fn delta_num_tables(&mut self) -> i32 { 8 }
    fn delta_table_num_fields(&mut self, table: i32) -> i32 {
        let name = match table {
            0 => "event_t", 1 => "movevars_t", 2 => "usercmd_t", 3 => "clientdata_t",
            4 => "weapon_data_t", 5 => "entity_state_t", 6 => "entity_state_player_t",
            7 => "custom_entity_state_t", _ => return 0,
        };
        self.delta_fields(name).len() as i32
    }
    fn send_resources(&mut self, _msg: &mut BitBuf) {}
    fn create_fragments(&mut self, _slot: usize, _msg: &BitBuf) {}
    fn frag_send(&mut self, _slot: usize) {}
    fn create_file_fragments(&mut self, _slot: usize, _filename: &str) {}
}

// ------------------------------------------------------------ BSP trace hook
/// Реальный point-трейс по world BSP hull0 поверх public API W2-B074
/// (`BspHullWorld`/`PlayerHullWorld`, порт `PM_RecursiveHullCheck`) и
/// загрузчика W2-B054. Хит по миру = `ent: Some(0)` (worldspawn, как
/// C `SV_Move` trace.ent); entity-половина остаётся локальной
/// (`Server::trace_move_local` + `combine_trace` в `sv_get_cross_ent`).
/// Нейтральный дефолт [`EngineHooks::trace_move`] НЕ заменён — он
/// остаётся для пустого мира; интегратор подставляет этот хук, когда
/// BSP загружен.
pub struct BspTraceHook {
    pub world: w2_b074::BspHullWorld,
    /// Hull1 мира (бокс игрока) — для `trace_hull(1)`; `None` у
    /// point-хука из `new` (hull1 == hull0-точка отдельно не несём).
    pub world_hull1: Option<w2_b074::BspHullWorld>,
}
impl BspTraceHook {
    /// Точка = hull0 с нулевым боксом (mins=maxs=0, origin мира).
    pub fn new(hull0: w2_b074::BspHullData) -> Self {
        Self { world: w2_b074::BspHullWorld::new(hull0, [0.0; 3], [0.0; 3], [0.0; 3]), world_hull1: None }
    }
    /// Hull0 из загруженного `BrushModel` (W2-B054 public API):
    /// clipnodes hull0 (Mod_MakeHull0 в B054), firstclipnode =
    /// headnode[0] world-сабмодели (не `hulls[0].firstclipnode` —
    /// B054 tail-loop переписывает его на последний сабмодель).
    pub fn from_brush_model(model: &w2_b054::BrushModel) -> Self {
        let planes: Vec<w2_b074::HullPlane> = model
            .planes
            .iter()
            .map(|p| w2_b074::HullPlane { normal: p.normal, dist: p.dist, typ: p.typ })
            .collect();
        let clipnodes: Vec<w2_b074::HullClipNode> = model.hulls[0]
            .clipnodes
            .iter()
            .map(|c| w2_b074::HullClipNode { planenum: c.planenum, children: c.children })
            .collect();
        let last = clipnodes.len() as i32 - 1;
        let first = model.submodels.first().map(|s| s.headnode[0]).unwrap_or(0);
        let hulls = |k: usize, cmins: Vec3, cmaxs: Vec3| -> w2_b074::BspHullData {
            let cn: Vec<w2_b074::HullClipNode> = model.hulls[k]
                .clipnodes
                .iter()
                .map(|c| w2_b074::HullClipNode { planenum: c.planenum, children: c.children })
                .collect();
            let l = cn.len() as i32 - 1;
            let f = model.submodels.first().map(|s| s.headnode[k]).unwrap_or(0);
            w2_b074::BspHullData { planes: planes.clone(), clipnodes: cn, firstclipnode: f, lastclipnode: l, clip_mins: cmins, clip_maxs: cmaxs }
        };
        let mut hook = Self::new(w2_b074::BspHullData {
            planes: planes.clone(),
            clipnodes: clipnodes.clone(),
            firstclipnode: first,
            lastclipnode: last,
            clip_mins: [0.0; 3],
            clip_maxs: [0.0; 3],
        });
        // Hull1: бокс игрока GI [-16,-16,-36..16,16,36] (как B069; B054
        // hull1 clip_mins стоит на C-hull3-ссдвиге — перебиваем).
        let h1 = hulls(1, [-16.0, -16.0, -36.0], [16.0, 16.0, 36.0]);
        hook.world_hull1 = Some(w2_b074::BspHullWorld::new(h1, [-16.0, -16.0, -36.0], [16.0, 16.0, 36.0], [0.0; 3]));
        hook
    }

    /// Трейс свип-боксом mins/maxs по hull0 мира (TraceHull/MonsterHull
    /// world-половина): `TraceRes` + inwater по концу.
    pub fn trace_box(&self, from: Vec3, to: Vec3, mins: Vec3, maxs: Vec3) -> TraceRes {
        use w2_b074::PlayerHullWorld;
        let w = if mins == [0.0; 3] && maxs == [0.0; 3] {
            self.world.clone()
        } else {
            w2_b074::BspHullWorld::new(self.world_hull_data(), mins, maxs, [0.0; 3])
        };
        let tr = w.player_hull_trace(from, to);
        let ent = if tr.fraction < 1.0 || tr.startsolid { Some(0) } else { None };
        TraceRes { ent, endpos: tr.endpos, inwater: is_water_contents(self.point_contents(tr.endpos)) }
    }

    /// Трейс халлом k: 1 → hull1 (если загружен), иначе hull0-точка
    /// (hull2/hull3 отдельно не трейсятся — как прежде).
    pub fn trace_hull(&self, from: Vec3, to: Vec3, hull_number: i32) -> TraceRes {
        use w2_b074::PlayerHullWorld;
        let w = if hull_number == 1 {
            match &self.world_hull1 { Some(h) => h.clone(), None => self.world.clone() }
        } else {
            self.world.clone()
        };
        let tr = w.player_hull_trace(from, to);
        let ent = if tr.fraction < 1.0 || tr.startsolid { Some(0) } else { None };
        TraceRes { ent, endpos: tr.endpos, inwater: is_water_contents(self.point_contents(tr.endpos)) }
    }

    fn world_hull_data(&self) -> w2_b074::BspHullData {
        self.world.hull.clone()
    }
    /// `SV_PointContents` по hull0 (листовой contents узла).
    pub fn point_contents(&self, pos: Vec3) -> i32 {
        use w2_b074::PlayerHullWorld;
        self.world.player_hull_contents(pos)
    }
}
impl EngineHooks for BspTraceHook {
    fn trace_move(&mut self, from: Vec3, to: Vec3, _ignore: usize) -> TraceRes {
        self.trace_hull(from, to, 0)
    }
    fn as_bsp_hook(&mut self) -> Option<&BspTraceHook> { Some(self) }
    fn point_contents(&mut self, pos: Vec3) -> i32 {
        use w2_b074::PlayerHullWorld;
        self.world.player_hull_contents(pos)
    }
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
    /// Parallel `entity_state_t` baselines (`svs.baselines[]`): the old
    /// `baselines: Vec<i32>` only carried the number; delta encode needs the
    /// full state. `None` slot = no baseline created (C: `base->number == 0`
    /// for non-world slots, skipped by `SV_Baselines_f`).
    pub baseline_states: Vec<Option<EntityState>>,
    /// `svgame.movevars` (sv_main.c `SV_FullUpdateMovevars` source state).
    pub movevars: Movevars,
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
        let baseline_states: Vec<Option<EntityState>> = vec![None; n + 1];
        Server {
            cfg, clients: vec![SvClient::default(); n],
            challenges: vec![Challenge::default(); MAX_CHALLENGES],
            num_entities: (n + 1) as i32, baselines, baseline_states,
            movevars: Movevars::default(), ents,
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
        if idx >= self.baseline_states.len() { self.baseline_states.resize(idx + 1, None); }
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
    /// `SV_FullUpdateMovevars`: `MSG_WriteDeltaMovevars(msg, &nullmovevars,
    /// &svgame.movevars)` (sv_client.c) — from = all-zero, to = server state.
    pub fn sv_full_update_movevars(&mut self, msg: &mut BitBuf, hooks: &mut dyn EngineHooks) {
        let to = self.movevars;
        let from = Movevars::default();
        hooks.write_delta_movevars_states(msg, &from, &to);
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
    /// `SV_Baselines_f`: per baseline `svc_spawnbaseline` +
    /// `MSG_WriteDeltaEntity(&nullstate, base, ..., true, player, sv.time)`
    /// (sv_client.c). `baseline_states[start]` is the `entity_state_t`
    /// baseline; `None` falls back to a synthesized state from `ents[start]`
    /// (the old `baselines: Vec<i32>` path only carried the number).
    pub fn sv_baselines_f(&mut self, slot: usize, args: &[String], transport: &mut dyn Transport,
                          hooks: &mut dyn EngineHooks) {
        let mut start = match self.signon_spawn_check(slot, args, "baselines", transport, hooks) {
            Some(s) => s, None => return,
        };
        let maxpayload = self.clients[slot].maxpayload;
        let num_entities = self.num_entities;
        let sv_time = self.time;
        let max_entities = self.cfg.max_entities;
        while (self.clients[slot].outgoing.num_bytes_written() as i32) < maxpayload
            && start >= 0 && start < num_entities {
            let base_num = self.baselines.get(start as usize).copied().unwrap_or(0);
            let base_state = self.baseline_states.get(start as usize).copied().flatten();
            if base_num != 0 || start == 0 {
                // C: base = &svs.baselines[start]; guard `base->number || !start`.
                let to_state = match base_state {
                    Some(s) => s,
                    None => {
                        let mut s = EntityState::default();
                        s.number = if start == 0 { 0 } else { base_num };
                        s.entityType = ENTITY_NORMAL;
                        if (start as usize) < self.ents.len() {
                            let e = &self.ents[start as usize];
                            s.origin = e.origin;
                            s.angles = e.angles;
                            s.modelindex = e.modelindex;
                            s.colormap = e.colormap;
                            s.mins = e.mins;
                            s.maxs = e.maxs;
                            s.health = e.health as i32;
                            s.movetype = e.movetype;
                        }
                        s
                    }
                };
                let is_player = sv_is_player_index(to_state.number, self.cfg.maxclients);
                let null_state = EntityState::default();
                let out = &mut self.clients[slot].outgoing;
                out.write_byte(SVC_SPAWNBASELINE);
                hooks.write_delta_entity_states(out, &null_state, Some(&to_state), true,
                                                is_player, sv_time, max_entities);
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
    ///
    /// REMAINING audit: the hook `trace_move` still owns the BSP/world
    /// trace (C `SV_ClipMoveToEntity(EDICT_NUM(0))`) — no BSP here. What
    /// this batch now adds on top of the former neutral default is the
    /// *entity* half of `SV_Move` (`SV_ClipToLinks`, sv_world.c): when the
    /// hook reports `ent: None` (empty world), the segment is clipped
    /// against the solid entity AABBs from `hooks.trace_ents()` (default:
    /// `self.ents`) with the C skip rules — passedict, `SOLID_NOT`,
    /// `SOLID_TRIGGER` (trigger-in-clip-list is a design error in C, here
    /// simply skipped; the world tree that would raise it is the
    /// integrator's), owner/passedict-owner pairs, and zero-size points
    /// against a sized passer. `SOLID_BSP`/`SOLID_CUSTOM` brushes go
    /// through the same AABB clip as the C hull clip's brush-submodel
    /// approximation would bound them — exact BSP hulls stay with the
    /// integrator's override. Nearest hit wins; a hit at `t == 0` (start
    /// inside a box) is ignored, matching fraction-0 = no progress in C.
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
        let trace = self.combine_trace(hooks, view_pos, target, player, trace);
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
            let tr = self.combine_trace(hooks, view_pos, vec_origin, player, tr);
            let vt: Vec3 = [tr.endpos[0] - view_pos[0], tr.endpos[1] - view_pos[1], tr.endpos[2] - view_pos[2]];
            if vec_len(vt) + 30.0 < trace_len { continue; }
            closest = Some(idx);
            fl_max_dot = d;
            let _ = &mut max_len;
        }
        closest.filter(|&i| self.ent_valid(i))
    }

    /// Combine the hook (BSP/world) trace with the local entity-AABB clip:
    /// the nearer hit wins; on a tie the hook hit wins (world geometry in
    /// C is clipped first and entities only shorten the trace). A hook hit
    /// is never extended by the local clip.
    fn combine_trace(&self, hooks: &mut dyn EngineHooks, from: Vec3, to: Vec3,
                     ignore: usize, hook: TraceRes) -> TraceRes {
        self.combine_trace_box(hooks, from, to, ignore, [0.0; 3], [0.0; 3], None, hook)
    }

    /// Combine with an explicit sweep box (TraceModel/MonsterHull):
    /// nearer hit wins; tie → hook (world) hit, as in C (entities only
    /// shorten the trace). Winner's `inwater` is refreshed from the
    /// hook's `point_contents` when available (BSP hooks carry it in
    /// their `TraceRes` already; local wins keep `false` unless the
    /// hook reports water at the local endpos — checked via
    /// `trace_move` contents through `point_contents` below).
    fn combine_trace_box(&self, hooks: &mut dyn EngineHooks, from: Vec3, to: Vec3,
                         ignore: usize, sweep_mins: Vec3, sweep_maxs: Vec3,
                         only: Option<usize>, hook: TraceRes) -> TraceRes {
        let mut local = self.trace_move_local_box(hooks, from, to, ignore, sweep_mins, sweep_maxs, only);
        // fInWater по точке конца entity-хита (hull0 contents хука).
        if local.ent.is_some() {
            local.inwater = is_water_contents(hooks.point_contents(local.endpos));
        }
        match (hook.ent, local.ent) {
            (Some(_), Some(_)) => {
                let dh = vec_len(vec_sub(hook.endpos, from));
                let dl = vec_len(vec_sub(local.endpos, from));
                // Strictly nearer wins; equality keeps the hook hit.
                if dl < dh { local } else { hook }
            }
            (Some(_), None) => hook,
            (None, Some(_)) => local,
            (None, None) => hook,
        }
    }

    /// `pfnTraceModel` минимум (world + entity AABB одной сущности):
    /// `world` — результат BSP-хука (`BspTraceHook::trace_hull`);
    /// entity-половина клипит только `ent_index` (tie → world).
    /// Студии/brush-точные халлы — периметр интегратора.
    pub fn trace_model(&self, hooks: &mut dyn EngineHooks, from: Vec3, to: Vec3,
                       hull_number: i32, ent_index: usize, world: TraceRes) -> TraceRes {
        let (smins, smaxs) = if hull_number == 1 {
            ([-16.0, -16.0, -36.0], [16.0, 16.0, 36.0])
        } else { ([0.0; 3], [0.0; 3]) };
        // Цель трейса — не ignore: клипим только её (ignore не нужен).
        self.combine_trace_box(hooks, from, to, usize::MAX, smins, smaxs, Some(ent_index), world)
    }

    /// `pfnTraceMonsterHull` минимум (world + entity AABB): свип-бокс
    /// сущности `ent_index` (её mins/maxs из `self.ents`), клип по всем
    /// solid-сущностям кроме ignore=`ent_index` (tie → world).
    pub fn trace_monster_hull(&self, hooks: &mut dyn EngineHooks, from: Vec3, to: Vec3,
                              ent_index: usize, skip: Option<usize>, world: TraceRes) -> TraceRes {
        let (mins, maxs) = self.ents.get(ent_index)
            .map(|e| (e.mins, e.maxs)).unwrap_or(([0.0; 3], [0.0; 3]));
        let _ = skip;
        self.combine_trace_box(hooks, from, to, ent_index, mins, maxs, None, world)
    }

    /// Hull-свип для world-половины TraceModel/MonsterHull через хук:
    /// `BspTraceHook` отвечает своими `trace_hull/trace_box`; прочие
    /// хуки — нейтральный point-трейс (как прежний `trace_move`).
    pub fn hook_trace_hull(&self, hooks: &mut dyn EngineHooks, from: Vec3, to: Vec3, hull_number: i32) -> TraceRes {
        if let Some(h) = hooks.as_bsp_hook() {
            return h.trace_hull(from, to, hull_number);
        }
        hooks.trace_move(from, to, 0)
    }
    /// Box-свип для world-половины TraceMonsterHull (см. выше).
    pub fn hook_trace_box(&self, hooks: &mut dyn EngineHooks, from: Vec3, to: Vec3, mins: Vec3, maxs: Vec3) -> TraceRes {
        if let Some(h) = hooks.as_bsp_hook() {
            return h.trace_box(from, to, mins, maxs);
        }
        hooks.trace_move(from, to, 0)
    }

    /// Local point trace `from → to` against entity AABBs (the
    /// `SV_ClipToLinks` half of `SV_Move`): nearest entry wins; start
    /// inside a box (`t == 0`) does not count as a hit (C fraction-0
    /// semantics: `SV_Move` proceeds only when fraction != 0).
    fn trace_move_local(&self, hooks: &dyn EngineHooks, from: Vec3, to: Vec3,
                        ignore: usize) -> TraceRes {
        self.trace_move_local_box(hooks, from, to, ignore, [0.0; 3], [0.0; 3], None)
    }

    /// `trace_move_local` со свип-боксом и опциональным фильтром
    /// «только эта сущность» (TraceModel). Свип расширяет AABB цели
    /// (Минковский): центр пути в `[absmin-maxs, absmax-mins]`.
    /// Пустой свип (0,0) = прежнее point-поведение (sized passer из
    /// `ents[ignore].size` скипает zero-size touch, как раньше).
    fn trace_move_local_box(&self, hooks: &dyn EngineHooks, from: Vec3, to: Vec3,
                            ignore: usize, sweep_mins: Vec3, sweep_maxs: Vec3,
                            only: Option<usize>) -> TraceRes {
        let passed_size = self.ents.get(ignore).map(|e| e.size).unwrap_or([0.0; 3]);
        let passed_owner = self.ents.get(ignore).and_then(|e| e.owner);
        let mut cands = hooks.trace_ents();
        if cands.is_empty() {
            cands = self.ents.iter().map(|e| (e.valid, e.free, e.absmin, e.absmax, e.solid, e.owner)).collect();
        }
        let sweep_sized = sweep_mins != sweep_maxs;
        let mut best: Option<(usize, f32, Vec3)> = None;
        for (idx, (valid, free, absmin, absmax, solid, owner)) in cands.iter().enumerate() {
            if idx == 0 { continue; } // worldspawn — не здесь (BSP у интегратора)
            if let Some(o) = only { if idx != o { continue; } }
            if !*valid || *free { continue; }
            if idx == ignore { continue; }
            if *solid == SOLID_NOT || *solid == SOLID_TRIGGER { continue; }
            // owner/passedict-owner пары не клипятся (C SV_ClipToLinks)
            if let Some(po) = passed_owner { if po == idx { continue; } }
            if let Some(o) = owner { if *o == ignore { continue; } }
            // точки не взаимодействуют (C: sized passer vs zero-size touch)
            let touch_size: Vec3 = [absmax[0] - absmin[0], absmax[1] - absmin[1], absmax[2] - absmin[2]];
            if sweep_sized {
                if vec_len(touch_size) == 0.0 { continue; }
            } else if vec_len(passed_size) > 0.0 && vec_len(touch_size) == 0.0 { continue; }
            let lo = [absmin[0] - sweep_maxs[0], absmin[1] - sweep_maxs[1], absmin[2] - sweep_maxs[2]];
            let hi = [absmax[0] - sweep_mins[0], absmax[1] - sweep_mins[1], absmax[2] - sweep_mins[2]];
            if let Some(t) = seg_aabb_entry(from, to, lo, hi) {
                if t <= 0.0 || t >= 1.0 { continue; }
                let better = match &best { None => true, Some((_, bt, _)) => t < *bt };
                if better {
                    best = Some((idx, t, lerp_vec(from, to, t)));
                }
            }
        }
        match best {
            Some((ent, _, endpos)) => TraceRes { ent: Some(ent), endpos, inwater: false },
            None => TraceRes { ent: None, endpos: to, inwater: false },
        }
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
        // read_delta_usercmd / delta_table_num_fields intentionally NOT
        // overridden: tests exercise the real default delta codec.
        fn cvar_value2(&mut self, _e: usize, id: i32, n: &str, v: &str) {
            self.cvar2.push((id, n.into(), v.into()));
        }
        fn create_file_fragments(&mut self, _s: usize, f: &str) { self.frags.push(f.into()); }
        fn file_exists(&mut self, path: &str, _s: bool) -> bool { path != "missing.mdl" }
        fn load_file(&mut self, name: &str) -> Option<String> {
            if name == "reslist.txt" { Some("sound/a.wav missing.mdl sound/b.wav\n".into()) } else { None }
        }
        fn model_index(&mut self, _p: &str) -> i32 { 7 }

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
        // build: clc_move, checksum, loss=0, numbackup=0, newcmds=1, then one
        // real delta-encoded usercmd (16 unchanged-fields bits = 2 bytes).
        // Checksum covers the move block after the checksum byte — here the
        // C-faithful block is [loss, numbackup, newcmds, delta bits...] with
        // NO padding byte: crc32_block_sequence is computed over exactly the
        // bytes the reader hands to sv_parse_client_move (reader.data[key+1..]).
        let mut block = BitBuf::new();
        block.write_byte(0); // packet_loss
        block.write_byte(0); // numbackup
        block.write_byte(1); // newcmds
        for _ in 0..16 { block.write_one_bit(false); } // unchanged usercmd delta
        let raw = block.data.clone();
        let crc = crc32_block_sequence(&raw, 42);
        let mut packet = BitBuf::new();
        packet.write_byte(CLC_MOVE);
        packet.write_byte(crc);
        packet.data.extend_from_slice(&raw);
        s.sv_execute_client_message(0, &packet.data.clone(), &mut t, &mut h);
        assert_eq!(h.run_cmds, vec![42]);
        assert_eq!(s.clients[0].state, ClientState::Spawned);
        // wrong checksum -> ignored, no run
        h.run_cmds.clear();
        let mut bad = BitBuf::new();
        bad.write_byte(CLC_MOVE);
        bad.write_byte(crc ^ 0xFF);
        bad.write_byte(0); bad.write_byte(0); bad.write_byte(1);
        for _ in 0..16 { bad.write_one_bit(false); }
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

    // ---- DELTA NETCODE round-trips (net_encode.c) ----

    #[test]
    fn delta_usercmd_roundtrip() {
        let mut h = RecHooks::default();
        let from = UserCmd {
            lerp_msec: 10, msec: 10, viewangles: [0.0, 90.0, 0.0],
            forwardmove: 0.0, sidemove: 0.0, upmove: 0.0,
            lightlevel: 180, buttons: 0, impulse: 0, weaponselect: 0,
            impact_index: -1, impact_position: [0.0; 3],
        };
        let to = UserCmd {
            lerp_msec: 42, msec: 20, viewangles: [10.0, 90.0, -5.0],
            forwardmove: 1.5, sidemove: -2.25, upmove: 0.0,
            lightlevel: 200, buttons: 1 | (1 << 9), impulse: 117, weaponselect: 3,
            impact_index: 7, impact_position: [1.0, 2.0, 3.0],
        };
        let mut buf = BitBuf::new();
        h.write_delta_usercmd(&mut buf, &from, &to);
        assert!(buf.num_bits_written() > 16);
        let mut r = BitReader::new(buf.data.clone());
        let mut out = UserCmd::default();
        h.read_delta_usercmd(&mut r, &from, &mut out);
        assert_eq!(out.lerp_msec, 42);
        assert_eq!(out.msec, 20);
        // ANGLE 16-bit quantization: 10 deg -> 1820/65536*360 = 9.997..., -5 -> -5.0001...
        assert!((out.viewangles[0] - 10.0).abs() < 0.01, "{}", out.viewangles[0]);
        assert!((out.viewangles[1] - 90.0).abs() < 0.01, "{}", out.viewangles[1]);
        assert!((out.viewangles[2] + 5.0).abs() < 0.01, "{}", out.viewangles[2]);
        // DT_FLOAT|DT_SIGNED 16 bits, multiplier 8.0: exact on multiples of 1/8
        assert_eq!(out.forwardmove, 1.5);
        assert_eq!(out.sidemove, -2.25);
        assert_eq!(out.upmove, 0.0);
        assert_eq!(out.lightlevel, 200);
        assert_eq!(out.buttons, 1 | (1 << 9));
        assert_eq!(out.impulse, 117);
        assert_eq!(out.weaponselect, 3);
        // impact_index DT_INTEGER|DT_SIGNED 16: -1 -> 7 round-trips
        assert_eq!(out.impact_index, 7);
        assert_eq!(out.impact_position, [1.0, 2.0, 3.0]);
        // unchanged from -> from (all zero changed-bits, 16 bits exactly)
        let mut buf2 = BitBuf::new();
        h.write_delta_usercmd(&mut buf2, &from, &from);
        assert_eq!(buf2.num_bits_written(), 16);
        let mut r2 = BitReader::new(buf2.data.clone());
        let mut out2 = UserCmd { msec: 99, ..Default::default() };
        h.read_delta_usercmd(&mut r2, &from, &mut out2);
        assert_eq!(usercmd_to_bytes(&out2), usercmd_to_bytes(&from));
    }

    #[test]
    fn delta_movevars_roundtrip_and_rewind() {
        let mut h = RecHooks::default();
        let from = Movevars::default();
        let mut to = Movevars::default();
        to.gravity = 800.0;
        to.maxspeed = 270.0;
        to.waveHeight = 0.5;
        to.skyangle = 90.0;
        to.footsteps = 1;
        to.fog_settings = 0x1234_5678u32 as i32;
        to.set_sky_name("desert");
        let mut buf = BitBuf::new();
        assert!(h.write_delta_movevars_states(&mut buf, &from, &to));
        assert_eq!(buf.data[0], SVC_DELTAMOVEARS); // byte-aligned at start
        let mut r = BitReader::new(buf.data.clone());
        assert_eq!(r.read_byte(), SVC_DELTAMOVEARS); // dispatcher consumed it (C cl_parse)
        let mut out = Movevars::default();
        h.read_delta_movevars(&mut r, &from, &mut out);
        assert_eq!(out.gravity, 800.0);
        assert_eq!(out.maxspeed, 270.0);
        // C quirk (net_encode.c:812): waveHeight multiplier 16 / post 8 ->
        // 0.5 (8/16) reads back as 8 * (1/16) * 8 = 4.0
        assert_eq!(out.waveHeight, 4.0);
        assert!((out.skyangle - 90.0).abs() < 0.01, "{}", out.skyangle);
        assert_eq!(out.footsteps, 1);
        assert_eq!(out.fog_settings as u32, 0x1234_5678);
        assert_eq!(out.sky_name(), "desert");
        assert_eq!(out.stopspeed, 0.0);
        // no changes -> rewound, returns false (C: BF_SeekToBit(startBit))
        let mut buf2 = BitBuf::new();
        buf2.write_byte(7); // sentinel prefix byte
        let start = buf2.num_bits_written();
        assert!(!h.write_delta_movevars_states(&mut buf2, &from, &from));
        assert_eq!(buf2.num_bits_written(), start);
    }

    #[test]
    fn delta_entity_roundtrip() {
        let mut h = RecHooks::default();
        let mut from = EntityState::default();
        from.entityType = ENTITY_NORMAL;
        from.number = 5;
        from.origin = [0.0, 0.0, 0.0];
        from.modelindex = 1;
        let mut to = from;
        to.origin = [100.0, -200.0, 64.0];
        to.angles = [10.0, 90.0, 0.0];
        to.modelindex = 42;
        to.health = 75;
        to.team = 2;
        to.renderamt = 128;
        let mut buf = BitBuf::new();
        assert!(h.write_delta_entity_states(&mut buf, &from, Some(&to), true, false, 0.0, 4096));
        let mut r = BitReader::new(buf.data.clone());
        let number = r.read_word() as i32;
        assert_eq!(number, 5);
        let fields = h.delta_fields("entity_state_t");
        let mut out = EntityState::default();
        assert!(msg_read_delta_entity(&mut r, &from, &mut out, number, false, 0.0, &fields));
        assert_eq!(out.number, 5);
        assert_eq!(out.entityType, ENTITY_NORMAL);
        assert_eq!(out.origin, [100.0, -200.0, 64.0]);
        assert!((out.angles[0] - 10.0).abs() < 0.01, "{}", out.angles[0]);
        assert!((out.angles[1] - 90.0).abs() < 0.01, "{}", out.angles[1]);
        assert_eq!(out.modelindex, 42);
        assert_eq!(out.health, 75);
        assert_eq!(out.team, 2);
        assert_eq!(out.renderamt, 128);
        // unchanged + !force -> rewound, nothing left
        let mut buf2 = BitBuf::new();
        assert!(!h.write_delta_entity_states(&mut buf2, &from, Some(&from), false, false, 0.0, 4096));
        assert_eq!(buf2.num_bits_written(), 0);
        // remove message: word + 2-bit type 2 (force) / 1 (no force)
        let mut buf3 = BitBuf::new();
        assert!(h.write_delta_entity_states(&mut buf3, &from, None, true, false, 0.0, 4096));
        let mut r3 = BitReader::new(buf3.data.clone());
        assert_eq!(r3.read_word(), 5);
        assert_eq!(r3.read_bits(2), 2);
        // bad entity number -> nothing written
        let mut bad = to;
        bad.number = 4096;
        let mut buf4 = BitBuf::new();
        assert!(!h.write_delta_entity_states(&mut buf4, &from, Some(&bad), true, false, 0.0, 4096));
        assert_eq!(buf4.num_bits_written(), 0);
    }

    #[test]
    fn delta_table_field_roundtrip() {
        let mut h = RecHooks::default();
        // table 2 = usercmd_t, field 1 = msec (16-field cmd_fields list)
        let mut buf = BitBuf::new();
        h.write_table_field(&mut buf, 2, 1);
        let mut r = BitReader::new(buf.data.clone());
        assert_eq!(r.read_byte(), SVC_DELTATABLE);
        let (table_index, f) = delta_parse_table_field(&mut r).expect("parse");
        assert_eq!(table_index, 2);
        assert_eq!(f.name, "msec");
        assert_eq!(f.flags, DT_BYTE);
        assert_eq!(f.bits, 8);
        assert_eq!(f.multiplier, 1.0);
        assert_eq!(f.post_multiplier, 1.0);
        // out-of-range table/field -> nothing written (C ASSERT analogue)
        let mut buf2 = BitBuf::new();
        h.write_table_field(&mut buf2, 99, 1);
        h.write_table_field(&mut buf2, 2, 99);
        assert_eq!(buf2.num_bits_written(), 0);
        // movevars table (1) field 14 = waveHeight keeps 16/8 multipliers
        let mut buf3 = BitBuf::new();
        h.write_table_field(&mut buf3, 1, 14);
        let mut r3 = BitReader::new(buf3.data.clone());
        assert_eq!(r3.read_byte(), SVC_DELTATABLE);
        let (_, f3) = delta_parse_table_field(&mut r3).expect("parse mv");
        assert_eq!(f3.name, "waveHeight");
        assert_eq!(f3.multiplier, 16.0);
        assert_eq!(f3.post_multiplier, 8.0);
        assert!(matches!(f3.flags & DT_FLOAT, x if x != 0));
    }

    // ---- delta.lst parser (Delta_InitFields) ----
    const SYNTH_LST: &str = r##"
// synthetic delta.lst (comments, unspaced |, missing trailing commas)
usercmd_t none
{
	DEFINE_DELTA( lerp_msec, DT_SHORT, 9, 1.0 ),
	DEFINE_DELTA( msec, DT_BYTE, 8, 1.0 ),
	DEFINE_DELTA( viewangles[1], DT_ANGLE, 16, 1.0 ),
	DEFINE_DELTA( buttons, DT_SHORT, 16, 1.0 ),
	DEFINE_DELTA( forwardmove, DT_SIGNED|DT_FLOAT, 12, 1.0 ),
	DEFINE_DELTA( sidemove, DT_SIGNED | DT_FLOAT, 16, 8.0 ),
	DEFINE_DELTA( impact_position[0], DT_SIGNED | DT_FLOAT, 16, 8.0 )
}

entity_state_t gamedll Entity_Encode
{
	DEFINE_DELTA( origin[0], DT_SIGNED | DT_FLOAT, 16, 8.0 ),
	DEFINE_DELTA( modelindex, DT_INTEGER, 10, 1.0 ),
	DEFINE_DELTA( health, DT_INTEGER | DT_SIGNED, 16, 1.0 ),
	DEFINE_DELTA( frame, DT_FLOAT, 8, 1.0 )
}

custom_entity_state_t gamedll Custom_Encode
{
	DEFINE_DELTA_POST( scale, DT_FLOAT, 8, 1.0, 0.1 ),
	DEFINE_DELTA( body, DT_INTEGER, 8, 1.0 )
}

event_t none
{
	DEFINE_DELTA( entindex, DT_INTEGER, 11, 1.0 ),
	DEFINE_DELTA( ducking, DT_INTEGER, 1, 1.0 )
}
"##;

    #[test]
    fn delta_lst_synthetic_parse_and_roundtrip() {
        let tables = parse_delta_lst(SYNTH_LST).expect("parse synthetic delta.lst");
        assert_eq!(tables.len(), 4);
        assert_eq!(tables[0].name, "usercmd_t");
        assert_eq!(tables[0].encode_dll, "none");
        assert_eq!(tables[0].encode_func, "null");
        assert_eq!(tables[0].custom_encode, CUSTOM_NONE);
        let uc = &tables[0].fields;
        assert_eq!(uc.len(), 7);
        assert_eq!(uc[0].name, "lerp_msec");
        assert_eq!(uc[0].flags, DT_SHORT);
        assert_eq!(uc[0].bits, 9);
        assert_eq!(uc[0].multiplier, 1.0);
        assert_eq!(uc[0].post_multiplier, 1.0);
        // unspaced DT_SIGNED|DT_FLOAT must split into both flags
        assert_eq!(uc[4].name, "forwardmove");
        assert_eq!(uc[4].flags, DT_FLOAT | DT_SIGNED);
        assert_eq!(uc[4].bits, 12);
        assert_eq!(uc[5].multiplier, 8.0);
        let ent = &tables[1];
        assert_eq!(ent.name, "entity_state_t");
        assert_eq!(ent.encode_dll, "gamedll");
        assert_eq!(ent.encode_func, "Entity_Encode");
        assert_eq!(ent.custom_encode, CUSTOM_SERVER_ENCODE);
        assert_eq!(ent.fields.len(), 4);
        assert_eq!(ent.fields[1].bits, 10);
        let cust = &tables[2];
        assert_eq!(cust.fields[0].name, "scale");
        assert_eq!(cust.fields[0].multiplier, 1.0);
        assert_eq!(cust.fields[0].post_multiplier, 0.1);
        assert_eq!(cust.fields[1].post_multiplier, 1.0);
        // Delta_InitFields tail: event velocity[0..2] auto-added
        let ev = &tables[3];
        assert_eq!(ev.fields.len(), 2 + 3);
        assert_eq!(ev.fields[2].name, "velocity[0]");
        assert_eq!(ev.fields[2].flags, DT_FLOAT | DT_SIGNED);
        assert_eq!(ev.fields[2].bits, 16);
        assert_eq!(ev.fields[4].name, "velocity[2]");

        // override поверх builtin: parsed table wins, absent table falls back
        let set = DeltaTables { tables };
        let uc_fields = set.fields_for("usercmd_t", false);
        assert_eq!(uc_fields.len(), 7);
        assert_eq!(uc_fields[0].name, "lerp_msec");
        assert_eq!(uc_fields[0].bits, 9); // builtin было 16
        assert_eq!(uc_fields[4].flags, DT_FLOAT | DT_SIGNED);
        let ent_fields = set.fields_for("entity_state_t", false);
        assert_eq!(ent_fields.len(), 4);
        assert_eq!(ent_fields.iter().find(|f| f.name == "modelindex").unwrap().bits, 10); // builtin 11
        let mv_fields = set.fields_for("movevars_t", false);
        let mv_builtin = builtin_delta_fields("movevars_t", false);
        assert_eq!(mv_fields.len(), mv_builtin.len());
        assert_eq!(mv_fields[0].name, mv_builtin[0].name);
        assert_eq!(mv_fields[0].bits, mv_builtin[0].bits);

        // roundtrip: parse -> encode field -> decode (usercmd, byte image)
        let from = UserCmd::default();
        let mut to = UserCmd::default();
        to.lerp_msec = 42;
        to.msec = 20;
        to.viewangles = [0.0, 90.0, 0.0];
        to.buttons = 1 | (1 << 9);
        to.forwardmove = 100.0; // 12 bits, mult 1.0: exact
        to.sidemove = -2.25; // 16 bits, mult 8.0: exact on 1/8
        to.impact_position = [1.5, 0.0, 0.0];
        let fb = usercmd_to_bytes(&from);
        let tb = usercmd_to_bytes(&to);
        let mut buf = BitBuf::new();
        for f in &uc_fields { delta_write_field(&mut buf, f, &fb, &tb, 0.0); }
        let mut r = BitReader::new(buf.data.clone());
        let mut outb = fb.clone();
        for f in &uc_fields { delta_read_field(&mut r, f, &fb, &mut outb, 0.0); }
        let out = usercmd_from_bytes(&outb);
        assert_eq!(out.lerp_msec, 42);
        assert_eq!(out.msec, 20);
        assert!((out.viewangles[1] - 90.0).abs() < 0.01, "{}", out.viewangles[1]);
        assert_eq!(out.buttons, 1 | (1 << 9));
        assert_eq!(out.forwardmove, 100.0);
        assert_eq!(out.sidemove, -2.25);
        assert_eq!(out.impact_position[0], 1.5);

        // roundtrip одного поля entity_state (origin[0], mult 8.0)
        let f0 = ent_fields.iter().find(|f| f.name == "origin[0]").unwrap();
        let efrom = EntityState::default();
        let mut eto = EntityState::default();
        eto.origin = [100.0, 0.0, 0.0];
        let efb = entity_state_to_bytes(&efrom);
        let etb = entity_state_to_bytes(&eto);
        let mut ebuf = BitBuf::new();
        assert!(delta_write_field(&mut ebuf, f0, &efb, &etb, 0.0));
        let mut er = BitReader::new(ebuf.data.clone());
        let mut eoutb = efb.clone();
        assert!(delta_read_field(&mut er, f0, &efb, &mut eoutb, 0.0));
        let eout = entity_state_from_bytes(&eoutb);
        assert_eq!(eout.origin[0], 100.0);
    }

    #[test]
    fn delta_lst_parse_errors() {
        assert_eq!(parse_delta_lst("").unwrap().len(), 0);
        assert_eq!(parse_delta_lst("// only a comment\n").unwrap().len(), 0);
        assert!(parse_delta_lst("bogus_t none { }").unwrap_err().contains("unknown struct"));
        assert!(parse_delta_lst("usercmd_t none DEFINE_DELTA( msec, DT_BYTE, 8, 1.0 )")
            .unwrap_err().contains("missing '{'"));
        assert!(parse_delta_lst("usercmd_t none { DEFINE_DELTA( nope, DT_BYTE, 8, 1.0 ) }")
            .unwrap_err().contains("unknown field"));
        assert!(parse_delta_lst("usercmd_t none { DEFINE_DELTA( msec, DT_BYTE, 8, 1.0 }")
            .is_err());
        assert!(parse_delta_lst("usercmd_t none { DEFINE_DELTA( msec DT_BYTE, 8, 1.0 ) }").is_err());
        assert!(parse_delta_lst("usercmd_t none {").is_err());
    }

    #[test]
    fn delta_trace_and_signon_baselines() {
        // trace_move neutral default: unimpeded to `to`, no hit, no panic
        let mut h = RecHooks::default();
        let tr = h.trace_move([0.0; 3], [100.0, 0.0, 0.0], 1);
        assert_eq!(tr.endpos, [100.0, 0.0, 0.0]);
        assert!(tr.ent.is_none());
        // full signon deltainfo -> baselines path with real delta bytes
        let mut s = server(2);
        s.state_active = true;
        s.spawncount = 3;
        let mut t = RecTransport::default();
        let local = NetAddr::new("127.0.0.1", 1);
        s.sv_direct_connect(&local, &connect_args(48, 7, 0, "\\name\\hero", 0, ""), &mut t, &mut h);
        s.movevars.gravity = 800.0;
        s.ensure_ent(3);
        let mut base = EntityState::default();
        base.number = 3;
        base.entityType = ENTITY_NORMAL;
        base.origin = [10.0, 20.0, 30.0];
        base.modelindex = 5;
        s.ensure_ent(3);
        s.baseline_states[3] = Some(base);
        s.baselines[3] = 3;
        // deltainfo from table 2 field 0 .. sweeps all 8 tables then chains
        // into movevars + "cmd baselines" (no crash, real field bytes)
        s.clients[0].maxpayload = 80000;
        s.sv_delta_info_f(0, &vec!["deltainfo".into(), "3".into(), "2".into(), "0".into()], &mut t, &mut h);
        assert!(s.clients[0].outgoing.num_bits_written() > 0);
        assert!(s.clients[0].outgoing.data.contains(&SVC_DELTATABLE));
        // baselines: svc_spawnbaseline + real entity delta for slot 3
        s.clients[0].outgoing.clear();
        s.sv_baselines_f(0, &vec!["baselines".into(), "3".into(), "0".into()], &mut t, &mut h);
        assert!(s.clients[0].outgoing.data.contains(&SVC_SPAWNBASELINE));
        // full read of one entity (start=3) round-trips:
        s.clients[0].outgoing.clear();
        s.sv_baselines_f(0, &vec!["baselines".into(), "3".into(), "3".into()], &mut t, &mut h);
        let mut r2 = BitReader::new(s.clients[0].outgoing.data.clone());
        assert_eq!(r2.read_byte(), SVC_SPAWNBASELINE);
        assert_eq!(r2.read_word(), 3);
        let mut h2 = RecHooks::default();
        let fields = h2.delta_fields("entity_state_t");
        let mut out = EntityState::default();
        assert!(msg_read_delta_entity(&mut r2, &EntityState::default(), &mut out, 3, false, s.time as f32, &fields));
        assert_eq!(out.origin, [10.0, 20.0, 30.0]);
        assert_eq!(out.modelindex, 5);
    }

    #[test]
    fn local_aabb_trace_hits_nearest_and_skips_owner() {
        // World is empty (neutral hook trace); the entity-AABB half of
        // SV_Move must find the box at x=50 entry, skip SOLID_NOT and the
        // passedict-owned missile, and miss beside the box.
        let mut s = server(2);
        s.ensure_ent(2); s.ensure_ent(3); s.ensure_ent(4);
        // ent2: solid box ahead
        s.ents[2].valid = true; s.ents[2].free = false; s.ents[2].solid = 2;
        s.ents[2].absmin = [50.0, -10.0, -10.0]; s.ents[2].absmax = [60.0, 10.0, 10.0];
        // ent3: SOLID_NOT (0) — never clipped
        s.ents[3].valid = true; s.ents[3].free = false; s.ents[3].solid = 0;
        s.ents[3].absmin = [20.0, -10.0, -10.0]; s.ents[3].absmax = [30.0, 10.0, 10.0];
        // ent4: owned by player 1 — passedict-owner pair skipped
        s.ents[4].valid = true; s.ents[4].free = false; s.ents[4].solid = 2;
        s.ents[4].absmin = [10.0, -10.0, -10.0]; s.ents[4].absmax = [15.0, 10.0, 10.0];
        s.ents[4].owner = Some(1);
        s.ents[1].size = [32.0, 32.0, 56.0];
        let mut h = RecHooks::default();
        let tr = s.trace_move_local(&h, [0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], 1);
        assert_eq!(tr.ent, Some(2));
        assert_eq!(tr.endpos, [50.0, 0.0, 0.0]);
        // beside the box: no hit
        let miss = s.trace_move_local(&h, [0.0, 50.0, 0.0], [1000.0, 50.0, 0.0], 1);
        assert_eq!(miss.ent, None);
        assert_eq!(miss.endpos, [1000.0, 50.0, 0.0]);
        // start inside box 2: t == 0 ignored (C fraction-0 semantics)
        let inside = s.trace_move_local(&h, [55.0, 0.0, 0.0], [1000.0, 0.0, 0.0], 1);
        assert_eq!(inside.ent, None);
    }

    #[test]
    fn cross_ent_finds_boxed_ent_via_local_trace() {
        // Player at origin looking +X; solid ent2 box spans the view axis
        // but is MOVETYPE_PUSHSTEP — cross-ent must still find it through
        // the long trace (C: SOLID_BSP/PUSHSTEP found by trace only).
        let mut s = server(2);
        s.ensure_ent(2);
        s.ents[1].origin = [0.0, 0.0, 0.0];
        s.ents[1].view_ofs = [0.0, 0.0, 0.0];
        s.ents[1].v_angle = [0.0, 0.0, 0.0];
        s.ents[1].size = [32.0, 32.0, 56.0];
        s.ents[2].valid = true; s.ents[2].free = false; s.ents[2].solid = 3;
        s.ents[2].movetype = 13; // MOVETYPE_PUSHSTEP
        s.ents[2].absmin = [90.0, -10.0, -10.0]; s.ents[2].absmax = [110.0, 10.0, 10.0];
        s.ents[2].size = [20.0, 20.0, 20.0];
        let mut h = RecHooks::default();
        assert_eq!(s.sv_get_cross_ent(1, &mut h), Some(2));
    }

    fn flat_floor_hook() -> BspTraceHook {
        // Плоский пол z=0: одна плоскость (normal +z, dist 0, typ PLANE_Z),
        // корень: front (z>=0) EMPTY, back (z<0) SOLID.
        BspTraceHook::new(w2_b074::BspHullData {
            planes: vec![w2_b074::HullPlane { normal: [0.0, 0.0, 1.0], dist: 0.0, typ: 2 }],
            clipnodes: vec![w2_b074::HullClipNode { planenum: 0, children: [-1, -2] }],
            firstclipnode: 0,
            lastclipnode: 0,
            clip_mins: [0.0; 3],
            clip_maxs: [0.0; 3],
        })
    }

    #[test]
    fn bsp_hook_traces_flat_floor_and_contents() {
        let mut h = flat_floor_hook();
        // Вниз через пол: хит мира (ent 0), endpos на полу z~=0.
        let tr = h.trace_move([0.0, 0.0, 100.0], [0.0, 0.0, -100.0], 1);
        assert_eq!(tr.ent, Some(0));
        assert!(tr.endpos[2].abs() < 1.0, "endpos={:?}", tr.endpos);
        // Вверх: пусто.
        let up = h.trace_move([0.0, 0.0, 100.0], [0.0, 0.0, 200.0], 1);
        assert_eq!(up.ent, None);
        assert_eq!(up.endpos, [0.0, 0.0, 200.0]);
        // PointContents по hull0.
        assert_eq!(h.point_contents([0.0, 0.0, -5.0]), -2);
        assert_eq!(h.point_contents([0.0, 0.0, 5.0]), -1);
    }

    fn water_hook() -> BspTraceHook {
        // hull0: front (z>=0) WATER, back SOLID (как B069 inwater-тест).
        BspTraceHook::new(w2_b074::BspHullData {
            planes: vec![w2_b074::HullPlane { normal: [0.0, 0.0, 1.0], dist: 0.0, typ: 2 }],
            clipnodes: vec![w2_b074::HullClipNode { planenum: 0, children: [-3, -2] }],
            firstclipnode: 0, lastclipnode: 0,
            clip_mins: [0.0; 3], clip_maxs: [0.0; 3],
        })
    }

    #[test]
    fn bsp_hook_trace_model_monster_hull_entity_nearer_than_wall() {
        // World: пустой (пол z=0 далеко внизу); ent2 AABB на оси x.
        // TraceModel (только ent2) и TraceMonsterHull (все, ignore=1)
        // обязаны бить ent2 раньше свободного конца; мимо — промах.
        let mut s = server(2);
        s.ensure_ent(2);
        s.ents[1].size = [32.0, 32.0, 56.0];
        s.ents[2].valid = true; s.ents[2].free = false; s.ents[2].solid = SOLID_BBOX;
        s.ents[2].absmin = [50.0, -10.0, 40.0]; s.ents[2].absmax = [60.0, 10.0, 60.0];
        let mut h = flat_floor_hook();
        // World-половина: hull0 горизонтально на z=50 — промах (fraction=1).
        let world_miss = s.hook_trace_hull(&mut h, [0.0, 0.0, 50.0], [200.0, 0.0, 50.0], 0);
        assert_eq!(world_miss.ent, None);
        let m = s.trace_model(&mut h, [0.0, 0.0, 50.0], [200.0, 0.0, 50.0], 0, 2, world_miss.clone());
        assert_eq!(m.ent, Some(2), "entity-хит обязан выиграть: {:?}", m.endpos);
        assert!(m.endpos[0] > 49.0 && m.endpos[0] < 51.0, "endpos={:?}", m.endpos);
        // Мимо бокса по z — только world (tie/промах).
        let miss = s.trace_model(&mut h, [0.0, 0.0, 90.0], [200.0, 0.0, 90.0], 0, 2, world_miss);
        assert_eq!(miss.ent, None);
        // Monster hull: свип ent2-игрока (ignore=1) находит ent2.
        let world_box = s.hook_trace_box(&mut h, [0.0, 0.0, 50.0], [200.0, 0.0, 50.0],
            s.ents[2].mins, s.ents[2].maxs);
        let mh = s.trace_monster_hull(&mut h, [0.0, 0.0, 50.0], [200.0, 0.0, 50.0], 1, None, world_box);
        assert_eq!(mh.ent, Some(2), "monster hull обязан бить entity: {:?}", mh.endpos);
        // Tie -> world: энтити-бокс точно на границе world-хита
        // (пол z=0): вертикальный трейс вниз, ent2 перенесён на ось.
        s.ents[2].absmin = [-10.0, -10.0, -5.0]; s.ents[2].absmax = [10.0, 10.0, 0.0];
        let world_down = s.hook_trace_hull(&mut h, [0.0, 0.0, 100.0], [0.0, 0.0, -100.0], 0);
        assert_eq!(world_down.ent, Some(0));
        let tie = s.trace_model(&mut h, [0.0, 0.0, 100.0], [0.0, 0.0, -100.0], 0, 2, world_down.clone());
        // t энтити = 0.5 (z=0) == world fraction ~0.5; строго ближе нет ->
        // tie/world (endpos на полу, ent=world).
        assert_eq!(tie.ent, Some(0), "tie обязан держать world: {:?}", tie.endpos);
    }

    #[test]
    fn bsp_hook_inwater_from_end_contents() {
        assert!(is_water_contents(-3) && is_water_contents(-4) && is_water_contents(-5));
        assert!(!is_water_contents(-1) && !is_water_contents(-2));
        let mut h = water_hook();
        // Конец в воде (z=50): fraction=1 (world не бьёт), inwater=true.
        let wet = h.trace_move([0.0, 0.0, 100.0], [0.0, 0.0, 50.0], 1);
        assert_eq!(wet.ent, None);
        assert!(wet.inwater, "endpos в воде обязан ставить inwater");
        // Старт в твёрдом: endpos=start, не вода.
        let inside = h.trace_move([0.0, 0.0, -50.0], [0.0, 0.0, 100.0], 1);
        assert!(!inside.inwater);
        assert_eq!(h.point_contents([0.0, 0.0, 5.0]), -3);
    }

    #[test]
    fn bsp_hook_cross_ent_floor_and_entity() {
        // Игрок смотрит вниз (pitch 90 -> forward -Z) на плоский BSP-пол:
        // hook-трейс бьёт мир (ent 0), сущностей нет -> cross = world.
        let mut s = server(2);
        s.ensure_ent(0);
        s.ents[0].valid = true;
        s.ents[0].free = false;
        s.ents[1].origin = [0.0, 0.0, 100.0];
        s.ents[1].view_ofs = [0.0, 0.0, 0.0];
        s.ents[1].v_angle = [90.0, 0.0, 0.0];
        s.ents[2].free = true; // сервер преаллоцирует ent2 — в этом сценарии его нет
        let mut h = flat_floor_hook();
        assert_eq!(s.sv_get_cross_ent(1, &mut h), Some(0));
        // Смотрим горизонтально (+X): энтити-половина находит ent2
        // раньше (бокс на оси), BSP-пол не мешает.
        s.ensure_ent(2);
        s.ents[1].v_angle = [0.0, 0.0, 0.0];
        s.ents[2].valid = true; s.ents[2].free = false; s.ents[2].solid = 2;
        s.ents[2].absmin = [50.0, -10.0, 90.0]; s.ents[2].absmax = [60.0, 10.0, 110.0];
        s.ents[2].size = [10.0, 20.0, 20.0];
        assert_eq!(s.sv_get_cross_ent(1, &mut h), Some(2));
    }
}
