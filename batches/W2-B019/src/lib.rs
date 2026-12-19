//! Port of `xash3d/engine/client/cl_main.c` (2419 lines, client main loop).
//!
//! Layout: constants & global-name tables first, then minimal dedup types
//! (`NetAddr`, `NetChanStub`, `FrameStub` — integrator: merge with the
//! skeleton `netadr_t`/`netchan_t`/`frame_t`), then pure helpers lifted 1:1
//! from the C bodies, then [`ClientHost`] trait with neutral default seams
//! (REALIZATION) + real orchestration over them. Pure helpers are
//! unit-tested in `tests/pure_helpers.rs`.

#![allow(non_camel_case_types, dead_code)]

// ---------------------------------------------------------------------------
// constants from cl_main.c / client.h / protocol.h / netchan.h / common.h
// ---------------------------------------------------------------------------
pub const MAX_TOTAL_CMDS: i32 = 16;
pub const MIN_CMD_RATE: f32 = 10.0;
pub const MAX_CMD_BUFFER: usize = 4000;
pub const CONNECTION_PROBLEM_TIME: f64 = 15.0;

pub const MULTIPLAYER_BACKUP: usize = 128;
pub const SINGLEPLAYER_BACKUP: usize = 16;
pub const NUM_BACKUP_COMMAND_BITS: i32 = 4;
pub const MAX_BACKUP_COMMANDS: i32 = 1 << NUM_BACKUP_COMMAND_BITS; // 16
pub const MAX_REQUESTS: usize = 32;
pub const PROTOCOL_VERSION: i32 = 48;
pub const PORT_SERVER: u16 = 27015;
pub const PORT_MASTER: u16 = 27010;
pub const MAX_HEARTBEAT: f64 = -99999.0; // common.h: "connection time"
pub const MAX_STRING: usize = 256;

/// `CL_UPDATE_BACKUP` starts at SINGLEPLAYER_BACKUP and is switched to
/// MULTIPLAYER_BACKUP by cl_game.c when maxclients > 1 (dedup: runtime var).
pub fn cl_update_mask(update_backup: i32) -> i32 {
    update_backup - 1
}

/// clc_* message ids (protocol.h) used by this file.
pub const CLC_MOVE: u8 = 2;
pub const CLC_STRINGCMD: u8 = 3;
pub const CLC_DELTA: u8 = 4;
pub const CLC_USERINFO: u8 = 6;

pub const NET_EXT_HUFF: u32 = 1 << 0;
pub const NET_EXT_SPLIT: u32 = 1 << 1;
pub const NET_EXT_SPLITHUFF: u32 = 1 << 2;

pub const INPUT_DEVICE_MOUSE: u32 = 1 << 0;
pub const INPUT_DEVICE_TOUCH: u32 = 1 << 1;
pub const INPUT_DEVICE_JOYSTICK: u32 = 1 << 2;
pub const INPUT_DEVICE_VR: u32 = 1 << 3;

// CVAR flags (common/crtlib.h, BIT(n)) — only those used in CL_InitLocal.
pub const CVAR_ARCHIVE: u32 = 1 << 0;
pub const CVAR_USERINFO: u32 = 1 << 1;
pub const CVAR_PRINTABLEONLY: u32 = 1 << 7;
pub const CVAR_CHEAT: u32 = 1 << 13;
pub const CVAR_LATCH: u32 = 1 << 15;
pub const CVAR_READ_ONLY: u32 = 1 << 16;

/// Globals declared at top of cl_main.c (convar_t* names, in source order).
/// Note `cl_lw` is declared here but registered elsewhere.
pub const DECLARED_GLOBAL_CVARS: &[&str] = &[
    "r_oldparticles", "rcon_client_password", "rcon_address", "cl_timeout",
    "cl_predict", "cl_showfps", "cl_showpos", "cl_nodelta", "cl_crosshair",
    "cl_cmdbackup", "cl_showerror", "cl_nosmooth", "cl_smoothtime",
    "cl_draw_particles", "cl_lightstyle_lerping", "cl_idealpitchscale",
    "cl_solid_players", "cl_draw_beams", "cl_cmdrate", "cl_interp",
    "cl_allow_fragment", "cl_lw", "cl_trace_events", "cl_trace_stufftext",
    "cl_trace_messages", "cl_charset", "cl_sprite_nearest", "cl_updaterate",
    "cl_nat", "hud_scale", "cl_maxpacket", "cl_maxpayload", "r_bmodelinterp",
    "hud_utf8", "ui_renderworld", "name", "model", "topcolor", "bottomcolor",
    "rate", "hltv",
];

// ---------------------------------------------------------------------------
// dedup minimal types (skeleton will own the real ones)
// ---------------------------------------------------------------------------
/// `connstate_t` (client.h:225). Declaration order == C values, and C code
/// relies on ordering (`state <= ca_disconnected`, `state >= ca_connected`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConnState {
    Uninitialized = 0,
    Disconnected = 1,
    Connecting = 2,
    Connected = 3,
    Active = 4,
    Cinematic = 5,
}
impl ConnState {
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::Disconnected,
            2 => Self::Connecting,
            3 => Self::Connected,
            4 => Self::Active,
            5 => Self::Cinematic,
            _ => Self::Uninitialized,
        }
    }
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// `keydest_t` (common.h:317).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyDest {
    Console = 0,
    Game = 1,
    Menu = 2,
    Message = 3,
}

pub const NA_UNKNOWN: i32 = 0;
pub const NA_LOOPBACK: i32 = 1;
pub const NA_BROADCAST: i32 = 2;
pub const NA_IP: i32 = 3;

/// dedup: minimal `netadr_t` stand-in (type + IPv4 + port, host order here;
/// C stores port big-endian via BF_BigShort(PORT_SERVER)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct NetAddr {
    pub ty: i32,
    pub ip: [u8; 4],
    pub port: u16,
}
impl NetAddr {
    pub fn loopback() -> Self {
        Self { ty: NA_LOOPBACK, ip: [127, 0, 0, 1], port: 0 }
    }
    pub fn is_local(self) -> bool {
        self.ty == NA_LOOPBACK || self.ip == [127, 0, 0, 1]
    }
}

/// dedup: fields of `netchan_t` touched by cl_main.c only.
#[derive(Clone, Copy, Debug, Default)]
pub struct NetChanStub {
    pub outgoing_sequence: i32,
    pub incoming_sequence: i32,
    pub incoming_acknowledged: i32,
    pub last_received: f64,
    pub remote_address: NetAddr,
    pub maxpacket: i32,
    pub split: bool,
    pub compress: bool,
}

/// dedup: `client_static_t` (cls) — fields used by cl_main.c only.
/// C layout owner is client.h; this is a logic view, not a repr(C) clone.
#[derive(Clone, Debug)]
pub struct ClientStatic {
    pub state: ConnState,
    pub initialized: bool,
    pub changelevel: bool,
    pub changedemo: bool,
    pub key_dest: KeyDest,
    pub framecount: i32,
    pub servername: String,
    pub serveradr: NetAddr,
    pub connect_time: f64,
    pub netchan: NetChanStub,
    pub challenge: i32,
    pub packet_loss: f32,
    pub packet_loss_recalc_time: f64,
    pub nextcmdtime: f32,
    pub lastoutgoingcommand: i32,
    pub demoplayback: bool,
    pub demorecording: bool,
    pub demowaiting: bool,
    pub demonum: i32,
    pub movienum: i32,
    pub olddemonum: i32,
    pub envshot_disable_vis: bool,
    pub need_save_config: bool,
    pub splitcompress: bool,
    pub internetservers_wait: bool,
    pub internetservers_pending: bool,
}
impl Default for ClientStatic {
    /// C: Q_memset(&cls,0) in CL_Init, then demons=-1 / lastoutgoing=-1 set
    /// by the paths that touch them; state=Uninitialized(0) until InitLocal.
    fn default() -> Self {
        Self {
            state: ConnState::Uninitialized,
            initialized: false,
            changelevel: false,
            changedemo: false,
            key_dest: KeyDest::Console,
            framecount: 0,
            servername: String::new(),
            serveradr: NetAddr::default(),
            connect_time: 0.0,
            netchan: NetChanStub::default(),
            challenge: 0,
            packet_loss: 0.0,
            packet_loss_recalc_time: 0.0,
            nextcmdtime: 0.0,
            lastoutgoingcommand: -1,
            demoplayback: false,
            demorecording: false,
            demowaiting: false,
            demonum: -1,
            movienum: -1,
            olddemonum: -1,
            envshot_disable_vis: false,
            need_save_config: false,
            splitcompress: false,
            internetservers_wait: false,
            internetservers_pending: false,
        }
    }
}
impl ClientStatic {
    /// CL_InitLocal's first lines.
    pub fn init_local(&mut self) {
        self.state = ConnState::Disconnected;
        self.serveradr = NetAddr::default();
    }
}

/// dedup: `client_t` (cl) — fields used by cl_main.c only.
#[derive(Clone, Debug)]
pub struct Client {
    pub timeoutcount: i32,
    pub validsequence: i32,
    pub video_prepped: bool,
    pub audio_prepped: bool,
    pub force_refdef: bool,
    pub delta_sequence: i32,
    pub mtime: [f64; 2],
    pub last_command_ack: i32,
    pub force_send_usercmd: bool,
    pub background: bool,
    pub intermission: bool, // cl.refdef.intermission
    pub frame_valid: bool,  // cl.frame.valid
    pub time: f64,
    pub oldtime: f64,
    pub lerp_frac: f32,
    pub lerp_back: f32,
    pub playernum: i32,
    pub maxclients: i32,
    pub movemessages: i32,
    pub checksum: u32,
    pub scr_fov: i32,
    pub lostpackets: i32,
    /// frames[i].receivedtime (MULTIPLAYER_BACKUP slots).
    pub frames_receivedtime: [f64; MULTIPLAYER_BACKUP],
    /// commands[i].frame_lerp
    pub commands_frame_lerp: [f32; MULTIPLAYER_BACKUP],
}
impl Default for Client {
    fn default() -> Self {
        Self {
            timeoutcount: 0,
            validsequence: 0,
            video_prepped: false,
            audio_prepped: false,
            force_refdef: false,
            delta_sequence: 0,
            mtime: [0.0; 2],
            last_command_ack: 0,
            force_send_usercmd: false,
            background: false,
            intermission: false,
            frame_valid: false,
            time: 0.0,
            oldtime: 0.0,
            lerp_frac: 0.0,
            lerp_back: 0.0,
            playernum: 0,
            maxclients: 0,
            movemessages: 0,
            checksum: 0,
            scr_fov: 0,
            lostpackets: 0,
            frames_receivedtime: [0.0; MULTIPLAYER_BACKUP],
            commands_frame_lerp: [0.0; MULTIPLAYER_BACKUP],
        }
    }
}
impl Client {
    /// CL_ClearState's pure defaults (engine calls around them are host seams).
    pub fn apply_clear_state_defaults(&mut self) {
        *self = Self::default();
        self.maxclients = 1; // allow drawing player in menu
        self.scr_fov = 90;
    }
}

// ---------------------------------------------------------------------------
// cvar / command registration tables from CL_InitLocal (real data)
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CvarSpec {
    pub name: &'static str,
    pub default: &'static str,
    pub flags: u32,
    pub description: &'static str,
}

pub const CLIENT_CVARS: &[CvarSpec] = &[
    CvarSpec { name: "cl_predict", default: "0", flags: CVAR_ARCHIVE, description: "enable client movement prediction" },
    CvarSpec { name: "crosshair", default: "1", flags: CVAR_ARCHIVE, description: "show weapon chrosshair" },
    CvarSpec { name: "cl_nodelta", default: "0", flags: 0, description: "disable delta-compression for usercommands" },
    CvarSpec { name: "cl_idealpitchscale", default: "0.8", flags: 0, description: "how much to look up/down slopes and stairs when not using freelook" },
    CvarSpec { name: "cl_solid_players", default: "1", flags: 0, description: "make all players non-solid (can't traceline them)" },
    CvarSpec { name: "ex_interp", default: "0.01", flags: 0, description: "interpolate object positions starting this many seconds in past" },
    CvarSpec { name: "cl_allow_fragment", default: "0", flags: CVAR_ARCHIVE, description: "allow downloading files directly from game server" },
    CvarSpec { name: "cl_timeout", default: "60", flags: 0, description: "connect timeout (in seconds)" },
    CvarSpec { name: "cl_charset", default: "utf-8", flags: CVAR_ARCHIVE, description: "1-byte charset to use (iconv style)" },
    CvarSpec { name: "rcon_password", default: "", flags: 0, description: "remote control client password" },
    CvarSpec { name: "rcon_address", default: "", flags: 0, description: "remote control address" },
    CvarSpec { name: "r_oldparticles", default: "0", flags: CVAR_ARCHIVE, description: "make some particle textures a simple square, like with software rendering" },
    CvarSpec { name: "cl_trace_events", default: "0", flags: CVAR_ARCHIVE | CVAR_CHEAT, description: "enable client event tracing (good for developers)" },
    CvarSpec { name: "cl_trace_messages", default: "0", flags: CVAR_ARCHIVE | CVAR_CHEAT, description: "enable message names tracing (good for developers)" },
    CvarSpec { name: "cl_trace_stufftext", default: "0", flags: CVAR_ARCHIVE | CVAR_CHEAT, description: "enable stufftext commands tracing (good for developers)" },
    CvarSpec { name: "password", default: "", flags: CVAR_USERINFO, description: "player password" },
    CvarSpec { name: "cl_maxpacket", default: "40000", flags: CVAR_ARCHIVE, description: "split packet size" },
    CvarSpec { name: "cl_maxpayload", default: "0", flags: CVAR_ARCHIVE, description: "max netchan size from server durning connection" },
    // C default is Sys_GetCurrentUser() — integrator fills at runtime.
    CvarSpec { name: "name", default: "", flags: CVAR_USERINFO | CVAR_ARCHIVE | CVAR_PRINTABLEONLY, description: "player name" },
    CvarSpec { name: "model", default: "player", flags: CVAR_USERINFO | CVAR_ARCHIVE, description: "player model ('player' is a singleplayer model)" },
    CvarSpec { name: "topcolor", default: "0", flags: CVAR_USERINFO | CVAR_ARCHIVE, description: "player top color" },
    CvarSpec { name: "bottomcolor", default: "0", flags: CVAR_USERINFO | CVAR_ARCHIVE, description: "player bottom color" },
    CvarSpec { name: "rate", default: "25000", flags: CVAR_USERINFO | CVAR_ARCHIVE, description: "player network rate" },
    CvarSpec { name: "hltv", default: "0", flags: CVAR_USERINFO | CVAR_LATCH, description: "HLTV mode" },
    CvarSpec { name: "cl_showfps", default: "1", flags: CVAR_ARCHIVE, description: "show client fps" },
    CvarSpec { name: "cl_showpos", default: "0", flags: CVAR_ARCHIVE, description: "show local player position and velocity" },
    CvarSpec { name: "cl_cmdbackup", default: "10", flags: CVAR_ARCHIVE, description: "how many additional history commands are sent" },
    CvarSpec { name: "cl_cmdrate", default: "30", flags: CVAR_ARCHIVE, description: "max number of command packets sent to server per second" },
    CvarSpec { name: "cl_draw_particles", default: "1", flags: CVAR_ARCHIVE, description: "disable particle effects" },
    CvarSpec { name: "cl_draw_beams", default: "1", flags: CVAR_ARCHIVE, description: "disable view beams" },
    CvarSpec { name: "cl_lightstyle_lerping", default: "0", flags: CVAR_ARCHIVE, description: "enable animated light lerping (perfomance option)" },
    CvarSpec { name: "cl_sprite_nearest", default: "0", flags: CVAR_ARCHIVE, description: "disable texture filtering on sprites" },
    CvarSpec { name: "cl_showerror", default: "0", flags: CVAR_ARCHIVE, description: "show prediction error" },
    CvarSpec { name: "cl_updaterate", default: "60", flags: CVAR_USERINFO | CVAR_ARCHIVE, description: "refresh rate of server messages" },
    CvarSpec { name: "cl_nosmooth", default: "0", flags: CVAR_ARCHIVE, description: "smooth up stair climbing and interpolate position in multiplayer" },
    CvarSpec { name: "cl_smoothtime", default: "0.1", flags: CVAR_ARCHIVE, description: "time to smooth up" },
    CvarSpec { name: "r_bmodelinterp", default: "1", flags: 0, description: "enable bmodel interpolation" },
    CvarSpec { name: "cl_nat", default: "0", flags: 0, description: "Show servers running under nat" },
    CvarSpec { name: "hud_scale", default: "0", flags: CVAR_ARCHIVE | CVAR_LATCH, description: "scale hud at current resolution" },
    CvarSpec { name: "hud_utf8", default: "0", flags: CVAR_ARCHIVE, description: "Use utf-8 encoding for hud text" },
    CvarSpec { name: "ui_renderworld", default: "0", flags: CVAR_ARCHIVE, description: "render world when UI is visible" },
    CvarSpec { name: "skin", default: "", flags: CVAR_USERINFO, description: "player skin" },
    CvarSpec { name: "cl_background", default: "0", flags: CVAR_READ_ONLY, description: "indicates that background map is running" },
    CvarSpec { name: "cl_enable_compress", default: "0", flags: CVAR_ARCHIVE, description: "request huffman compression from server" },
    CvarSpec { name: "cl_enable_split", default: "1", flags: CVAR_ARCHIVE, description: "request packet split from server" },
    CvarSpec { name: "cl_enable_splitcompress", default: "0", flags: CVAR_ARCHIVE, description: "request compressing all splitpackets" },
    CvarSpec { name: "cl_maxoutpacket", default: "0", flags: CVAR_ARCHIVE, description: "max outcoming packet size (equal cl_maxpacket if 0)" },
    CvarSpec { name: "lightgamma", default: "1", flags: 0, description: "ambient lighting level (legacy, unused)" },
    CvarSpec { name: "direct", default: "1", flags: 0, description: "direct lighting level (legacy, unused)" },
    CvarSpec { name: "voice_serverdebug", default: "0", flags: 0, description: "debug voice (legacy, unused)" },
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CommandSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// false = registered with NULL handler (handled by server/other layer).
    pub has_local_handler: bool,
}

pub const CLIENT_COMMANDS: &[CommandSpec] = &[
    CommandSpec { name: "noclip", description: "toggle noclipping mode", has_local_handler: false },
    CommandSpec { name: "notarget", description: "notarget mode (monsters do not see you)", has_local_handler: false },
    CommandSpec { name: "fullupdate", description: "re-init HUD on start of demo recording", has_local_handler: false },
    CommandSpec { name: "give", description: "give specified item or weapon", has_local_handler: false },
    CommandSpec { name: "drop", description: "drop current/specified item or weapon", has_local_handler: false },
    CommandSpec { name: "gametitle", description: "show game logo", has_local_handler: false },
    CommandSpec { name: "god", description: "toggle godmode", has_local_handler: false },
    CommandSpec { name: "fov", description: "set client field of view", has_local_handler: false },
    CommandSpec { name: "kill", description: "commit suicide", has_local_handler: false },
    CommandSpec { name: "ent_list", description: "list entities on server", has_local_handler: false },
    CommandSpec { name: "ent_fire", description: "fire entity command (be careful)", has_local_handler: false },
    CommandSpec { name: "ent_info", description: "dump entity information", has_local_handler: false },
    CommandSpec { name: "ent_create", description: "create entity with specified values (be careful)", has_local_handler: false },
    CommandSpec { name: "ent_getvars", description: "put parameters of specified entities to client's' ent_last_* cvars", has_local_handler: false },
    CommandSpec { name: "pause", description: "pause the game (if the server allows pausing)", has_local_handler: false },
    CommandSpec { name: "localservers", description: "collect info about local servers", has_local_handler: true },
    CommandSpec { name: "internetservers", description: "collect info about internet servers", has_local_handler: true },
    CommandSpec { name: "queryserver", description: "collect info about server by address", has_local_handler: true },
    CommandSpec { name: "cd", description: "play cd-track (not real cd-player of course)", has_local_handler: true },
    CommandSpec { name: "mp3", description: "mp3 command", has_local_handler: true },
    CommandSpec { name: "userinfo", description: "print current client userinfo", has_local_handler: true },
    CommandSpec { name: "physinfo", description: "print current client physinfo", has_local_handler: true },
    CommandSpec { name: "disconnect", description: "disconnect from server", has_local_handler: true },
    CommandSpec { name: "record", description: "record a demo", has_local_handler: true },
    CommandSpec { name: "playdemo", description: "play a demo", has_local_handler: true },
    CommandSpec { name: "killdemo", description: "delete a specified demo file and demoshot", has_local_handler: true },
    CommandSpec { name: "startdemos", description: "start playing back the selected demos sequentially", has_local_handler: true },
    CommandSpec { name: "demos", description: "restart looping demos defined by the last startdemos command", has_local_handler: true },
    CommandSpec { name: "movie", description: "play a movie", has_local_handler: true },
    CommandSpec { name: "stop", description: "stop playing or recording a demo", has_local_handler: true },
    CommandSpec { name: "info", description: "collect info about local servers with specified protocol", has_local_handler: false },
    CommandSpec { name: "escape", description: "escape from game to menu", has_local_handler: true },
    CommandSpec { name: "pointfile", description: "show leaks on a map (if present of course)", has_local_handler: true },
    CommandSpec { name: "linefile", description: "show leaks on a map (if present of course)", has_local_handler: true },
    CommandSpec { name: "quit", description: "quit from game", has_local_handler: true },
    CommandSpec { name: "exit", description: "quit from game", has_local_handler: true },
    CommandSpec { name: "screenshot", description: "takes a screenshot of the next rendered frame", has_local_handler: true },
    CommandSpec { name: "snapshot", description: "takes a snapshot of the next rendered frame", has_local_handler: true },
    CommandSpec { name: "envshot", description: "takes a six-sides cubemap shot with specified name", has_local_handler: true },
    CommandSpec { name: "skyshot", description: "takes a six-sides envmap (skybox) shot with specified name", has_local_handler: true },
    CommandSpec { name: "levelshot", description: "same as \"screenshot\", used to create plaque images", has_local_handler: true },
    CommandSpec { name: "saveshot", description: "used to create save previews with LoadGame menu", has_local_handler: true },
    CommandSpec { name: "demoshot", description: "used to create demo previews with PlayDemo menu", has_local_handler: true },
    CommandSpec { name: "connect", description: "connect to a server by hostname", has_local_handler: true },
    CommandSpec { name: "reconnect", description: "reconnect to current level", has_local_handler: true },
    CommandSpec { name: "rcon", description: "sends a command to the server console (rcon_password and rcon_address required)", has_local_handler: true },
    // "packet" is commented out in C ("this is dangerous to leave in").
    CommandSpec { name: "precache", description: "precache specified resource (by index)", has_local_handler: true },
    CommandSpec { name: "trysaveconfig", description: "schedule config save on disconnected state", has_local_handler: true },
];

// ---------------------------------------------------------------------------
// small C helpers (dedup: crtlib bound / Q_atoi)
// ---------------------------------------------------------------------------
pub fn bound_i32(lo: i32, v: i32, hi: i32) -> i32 {
    v.clamp(lo, hi)
}
pub fn bound_f32(lo: f32, v: f32, hi: f32) -> f32 {
    v.clamp(lo, hi)
}

/// C `Q_atoi`: skip whitespace, optional sign, leading digits; 0 if none.
pub fn atoi_c(s: &str) -> i32 {
    let t = s.trim_start();
    let (sign, rest) = match t.strip_prefix('-') {
        Some(r) => (-1i64, r),
        None => (1i64, t.strip_prefix('+').unwrap_or(t)),
    };
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return 0;
    }
    (sign * digits.parse::<i64>().unwrap_or(0)).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

// ---------------------------------------------------------------------------
// predicates (CL_Active .. CL_IsBackgroundMap) — REAL
// ---------------------------------------------------------------------------
pub fn cl_active(cls: &ClientStatic) -> bool {
    cls.state == ConnState::Active
}
pub fn cl_is_in_game(cls: &ClientStatic, dedicated: bool, maxclients: i32) -> bool {
    if dedicated {
        return true;
    }
    if maxclients > 1 {
        return true;
    }
    cls.key_dest == KeyDest::Game
}
pub fn cl_is_in_menu(cls: &ClientStatic) -> bool {
    cls.key_dest == KeyDest::Menu
}
pub fn cl_is_in_console(cls: &ClientStatic) -> bool {
    cls.key_dest == KeyDest::Console
}
pub fn cl_is_intermission(cl: &Client) -> bool {
    cl.intermission
}
pub fn cl_is_playback_demo(cls: &ClientStatic) -> bool {
    cls.demoplayback
}
pub fn cl_disable_visibility(cls: &ClientStatic) -> bool {
    cls.envshot_disable_vis
}
pub fn cl_is_background_demo(cls: &ClientStatic) -> bool {
    cls.demoplayback && cls.demonum != -1
}
pub fn cl_is_background_map(cl: &Client, cls: &ClientStatic) -> bool {
    cl.background && !cls.demoplayback
}

// ---------------------------------------------------------------------------
// CL_LerpPoint — REAL (incl. mtime[1] mutation on dropped packet)
// ---------------------------------------------------------------------------
pub fn lerp_point(mtime: &mut [f64; 2], time: &mut f64, sv_active: bool) -> f32 {
    let mut f = mtime[0] - mtime[1];
    if f == 0.0 || sv_active {
        *time = mtime[0];
        return 1.0;
    }
    if f > 0.1 {
        mtime[1] = mtime[0] - 0.1;
        f = 0.1;
    }
    let mut frac = (*time - mtime[1]) / f;
    if frac < 0.0 {
        if frac < -0.01 {
            *time = mtime[1];
        }
        frac = 0.0;
    } else if frac > 1.0 {
        if frac > 1.01 {
            *time = mtime[0];
        }
        frac = 1.0;
    }
    frac as f32
}

// ---------------------------------------------------------------------------
// CL_ComputePacketLoss — REAL
// ---------------------------------------------------------------------------
/// Returns None when `realtime < recalc_time` (C early-out); otherwise
/// recomputes every second and returns packet-loss percent.
pub fn compute_packet_loss(
    frames_receivedtime: &[f64],
    incoming_sequence: i32,
    update_backup: i32,
    realtime: f64,
    recalc_time: &mut f64,
) -> Option<f32> {
    if realtime < *recalc_time {
        return None;
    }
    *recalc_time = realtime + 1.0;
    let mask = cl_update_mask(update_backup);
    let (mut count, mut lost) = (0i32, 0i32);
    let mut i = incoming_sequence - update_backup + 1;
    while i <= incoming_sequence {
        let idx = (i & mask) as usize;
        if idx < frames_receivedtime.len() && frames_receivedtime[idx] == -1.0 {
            lost += 1;
        }
        count += 1;
        i += 1;
    }
    Some(if count <= 0 { 0.0 } else { 100.0 * lost as f32 / count as f32 })
}

// ---------------------------------------------------------------------------
// CL_UpdateFrameLerp — guard + index REAL, array write via Client
// ---------------------------------------------------------------------------
pub fn should_update_frame_lerp(cls: &ClientStatic, cl: &Client) -> bool {
    if cls.state != ConnState::Active {
        return false;
    }
    cl.frame_valid && cl.validsequence != 0
}
pub fn frame_lerp_index(outgoing_sequence: i32, update_backup: i32) -> usize {
    ((outgoing_sequence - 1) & cl_update_mask(update_backup)) as usize
}
pub fn apply_frame_lerp(cls: &ClientStatic, cl: &mut Client, update_backup: i32) -> bool {
    if !should_update_frame_lerp(cls, cl) {
        return false;
    }
    let idx = frame_lerp_index(cls.netchan.outgoing_sequence, update_backup);
    if idx < cl.commands_frame_lerp.len() {
        cl.commands_frame_lerp[idx] = cl.lerp_frac;
    }
    true
}

// ---------------------------------------------------------------------------
// CL_CheckUpdateRate / CL_DriftInterpolationAmount /
// CL_ComputeClientInterpAmount — REAL
// ---------------------------------------------------------------------------
pub const CL_UPDATERATE_MIN: f32 = 10.0;
pub const CL_UPDATERATE_MAX: f32 = 102.0;
/// Some(clamped) when C would call Cvar_SetFloat("cl_updaterate", ...).
pub fn clamp_updaterate(v: f32) -> Option<f32> {
    if v < CL_UPDATERATE_MIN {
        Some(CL_UPDATERATE_MIN)
    } else if v > CL_UPDATERATE_MAX {
        Some(CL_UPDATERATE_MAX)
    } else {
        None
    }
}

/// The static `interpolationAmount` inside CL_DriftInterpolationAmount.
#[derive(Clone, Copy, Debug)]
pub struct DriftInterp {
    pub amount: f32,
}
impl Default for DriftInterp {
    fn default() -> Self {
        Self { amount: 0.1 }
    }
}
impl DriftInterp {
    /// Faithful port, incl. the C branch shape (diff may be sign-flipped).
    pub fn drift(&mut self, interp_sec: f32, frametime: f32) -> i32 {
        if interp_sec != self.amount {
            let maxmove = frametime * 0.05;
            let mut diff = interp_sec - self.amount;
            if diff > 0.0 {
                if diff > maxmove {
                    diff = maxmove;
                }
            } else {
                diff = -diff;
                if diff > maxmove {
                    diff = -maxmove;
                }
            }
            self.amount += diff;
        }
        bound_f32(0.0, self.amount * 1000.0, 100.0) as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InterpPlan {
    pub lerp_msec: i32,
    /// Some(new ex_interp) when C would force it up/down.
    pub forced_ex_interp: Option<f32>,
}

/// CL_ComputeClientInterpAmount pure core. Note: C drifts toward the
/// *original* cl_interp value even after forcing the cvar.
pub fn compute_client_interp(
    updaterate: f32,
    interp: f32,
    drift_state: &mut DriftInterp,
    frametime: f32,
) -> InterpPlan {
    let interp_max = 0.2f32; // hltv value
    let interp_min = (1.0f32 / updaterate).max(0.001);
    let forced = if interp + 0.001 < interp_min {
        Some(interp_min)
    } else if interp - 0.001 > interp_max {
        Some(interp_max)
    } else {
        None
    };
    let lerp_msec = drift_state.drift(interp, frametime);
    InterpPlan { lerp_msec, forced_ex_interp: forced }
}

// ---------------------------------------------------------------------------
// CL_CreateCmd pure fragments — REAL
// ---------------------------------------------------------------------------
/// `ms = frametime*1000; if ms>250 ms=100; else if ms<=0 ms=1` (C cast truncates).
pub fn clamp_cmd_msec(frametime: f32) -> i32 {
    let ms = (frametime * 1000.0) as i32;
    if ms > 250 {
        100
    } else if ms <= 0 {
        1
    } else {
        ms
    }
}

/// First ten move messages are dumped: `if (++cl.movemessages <= 10)`.
/// Returns true when the command must be dumped (early return in C;
/// note C still pops PM states and — unless demoplayback — installs the
/// zeroed cmd as refdef.cmd; caller owns that).
pub fn move_message_is_dumped(movemessages: &mut i32) -> bool {
    *movemessages += 1;
    *movemessages <= 10
}

pub fn create_cmd_active(state: ConnState, paused: bool, demoplayback: bool) -> bool {
    state == ConnState::Active && !paused && !demoplayback
}

/// `cmd.lightlevel = (color.r + color.g + color.b) / 3` (integer div in C for bytes).
pub fn light_level(r: i32, g: i32, b: i32) -> i32 {
    (r + g + b) / 3
}

// ---------------------------------------------------------------------------
// CL_WriteUsercmd bounds — REAL (delta write itself is engine/net_encode)
// ---------------------------------------------------------------------------
pub fn write_usercmd_ranges_ok(from: i32, to: i32) -> bool {
    (from == -1 || (0..MULTIPLAYER_BACKUP as i32).contains(&from))
        && (0..MULTIPLAYER_BACKUP as i32).contains(&to)
}

// ---------------------------------------------------------------------------
// CL_WritePacket decision core — REAL (byte buffer / netchan are host seams)
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug)]
pub struct WritePacketInputs {
    pub demoplayback: bool,
    pub state: ConnState,
    pub cmdbackup_int: i32,
    pub maxclients: i32,
    pub is_local_address: bool,
    pub host_limitlocal: bool,
    pub realtime: f64,
    pub nextcmdtime: f32,
    pub can_packet: bool,
    pub force_send_usercmd: bool,
    pub outgoing_sequence: i32,
    pub incoming_acknowledged: i32,
    pub last_received: f64,
    pub update_backup: i32,
    pub nodelta: bool,
    pub lastoutgoingcommand: i32,
    pub cmdrate_int: i32,
    pub cmdrate_value: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WritePacketDecision {
    /// demoplayback/cinematic/disconnected/connecting: C returns immediately.
    Skip,
    Send {
        numbackup: i32,
        newcmds: i32,
        numcmds: i32,
        nextcmdtime: f32,
        clear_force_send: bool,
        connection_problem: bool,
        invalidate_validsequence: bool, // connection problem OR nodelta
        lastoutgoingcommand: i32,
    },
    HeldBack {
        numbackup: i32,
        connection_problem: bool,
        invalidate_validsequence: bool,
    },
}

pub fn decide_write_packet(inp: &WritePacketInputs) -> WritePacketDecision {
    if inp.demoplayback
        || inp.state == ConnState::Cinematic
        || inp.state == ConnState::Disconnected
        || inp.state == ConnState::Connecting
    {
        return WritePacketDecision::Skip;
    }
    let mut numbackup = bound_i32(0, inp.cmdbackup_int, MAX_BACKUP_COMMANDS);
    if inp.state == ConnState::Connected {
        numbackup = 0;
    }
    let mut send_command = false;
    if inp.maxclients == 1 || (inp.is_local_address && !inp.host_limitlocal) {
        send_command = true;
    } else if (inp.realtime as f32) >= inp.nextcmdtime && inp.can_packet {
        send_command = true;
    }
    let mut clear_force = false;
    if inp.force_send_usercmd {
        send_command = true;
        clear_force = true;
    }
    let connection_problem = (inp.outgoing_sequence - inp.incoming_acknowledged)
        >= cl_update_mask(inp.update_backup)
        && (inp.realtime - inp.last_received) > CONNECTION_PROBLEM_TIME;
    let invalidate = connection_problem || inp.nodelta;

    if !send_command {
        return WritePacketDecision::HeldBack {
            numbackup,
            connection_problem,
            invalidate_validsequence: invalidate,
        };
    }
    let nextcmdtime = if inp.cmdrate_int > 0 {
        inp.realtime as f32 + 1.0 / inp.cmdrate_value
    } else {
        inp.realtime as f32
    };
    // C sets lastoutgoingcommand=outgoing_sequence when it was -1, *before*
    // computing newcmds, so a first packet yields newcmds == 0.
    let lastout = if inp.lastoutgoingcommand == -1 {
        inp.outgoing_sequence
    } else {
        inp.lastoutgoingcommand
    };
    let mut newcmds = bound_i32(0, inp.outgoing_sequence - lastout, MAX_TOTAL_CMDS);
    if inp.state == ConnState::Connected {
        newcmds = 0;
    }
    WritePacketDecision::Send {
        numbackup,
        newcmds,
        numcmds: newcmds + numbackup,
        nextcmdtime,
        clear_force_send: clear_force,
        connection_problem,
        invalidate_validsequence: invalidate,
        lastoutgoingcommand: inp.outgoing_sequence,
    }
}

/// Command slot indexes written by CL_WritePacket's loop, in write order:
/// `for (i=numcmds-1; i>=0; i--) cmdnumber=(outgoing-i)&CL_UPDATE_MASK`.
pub fn write_packet_cmd_numbers(
    outgoing_sequence: i32,
    numcmds: i32,
    update_backup: i32,
) -> Vec<i32> {
    let mask = cl_update_mask(update_backup);
    (0..numcmds).map(|k| (outgoing_sequence - (numcmds - 1 - k)) & mask).collect()
}

// ---------------------------------------------------------------------------
// CL_SendConnectPacket pure fragments — REAL
// ---------------------------------------------------------------------------
pub fn connect_extensions(huff: i32, split: i32, splitcompress: i32) -> u32 {
    let mut ext = 0u32;
    let h = huff != 0;
    if h {
        ext |= NET_EXT_HUFF;
    }
    if split != 0 {
        ext |= NET_EXT_SPLIT;
        if !h && splitcompress != 0 {
            ext |= NET_EXT_SPLITHUFF;
        }
    }
    ext
}

pub fn input_devices_bits(
    ignore_mouse: bool,
    touch_enabled: bool,
    joy_enabled: bool,
    joy_found: bool,
) -> u32 {
    let mut d = 0u32;
    if !ignore_mouse {
        d |= INPUT_DEVICE_MOUSE;
    }
    if touch_enabled {
        d |= INPUT_DEVICE_TOUCH;
    }
    if joy_enabled && joy_found {
        d |= INPUT_DEVICE_JOYSTICK;
    }
    d
}

// ---------------------------------------------------------------------------
// CL_CheckForResend pure fragments — REAL
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ResendAction {
    /// <10s since last try (or not connecting / demoplayback).
    Wait,
    /// res == 2 (blocked): C sets connect_time = MAX_HEARTBEAT and returns.
    Blocked,
    /// NET_StringToAdrNB failed: disconnect + clear serveradr.
    BadAddress,
    /// Send "getchallenge\n" out-of-band, connect_time = realtime.
    GetChallenge,
}

/// res==0 means parse failed in C, res==2 blocked, else ok==1.
pub fn resend_due(realtime: f64, connect_time: f64) -> bool {
    (realtime - connect_time) >= 10.0
}
pub fn classify_resend(res: i32) -> ResendAction {
    match res {
        0 => ResendAction::BadAddress,
        2 => ResendAction::Blocked,
        _ => ResendAction::GetChallenge,
    }
}

// ---------------------------------------------------------------------------
// CL_Connect_f pure fragments — REAL
// ---------------------------------------------------------------------------
pub const MAXPACKET_USERINFO_LO: i32 = 99;
pub const MAXPACKET_USERINFO_HI: i32 = 40000;
/// For cl_maxpacket / cl_maxpayload: Some(true)=set CVAR_USERINFO+modified,
/// Some(false)=clear it, None=leave alone.
pub fn maxpacket_userinfo_flag(value: i32, currently_userinfo: bool) -> Option<bool> {
    if value < MAXPACKET_USERINFO_HI && value > MAXPACKET_USERINFO_LO {
        Some(true)
    } else if currently_userinfo {
        Some(false)
    } else {
        None
    }
}
pub fn connect_argc_ok(argc: i32) -> bool {
    argc == 2
}

// ---------------------------------------------------------------------------
// CL_Rcon_f — REAL builder (Com_EscapeCommand port included)
// ---------------------------------------------------------------------------
/// dedup: port of Com_EscapeCommand (con_utils.c) without the len cap logic
/// other than truncation to `max_len` incl. terminator semantics of C:
/// C writes while len>1, escaping '"' (and '$' when scripting) by prefixing.
pub fn com_escape_command(old: &str, scripting: bool) -> String {
    let mut s = String::with_capacity(old.len() + 4);
    for c in old.chars() {
        if c == '"' {
            s.push('\\');
        }
        if scripting && c == '$' {
            s.push('$');
        }
        s.push(c);
    }
    s
}

/// Builds the rcon payload after the 0xFF*4 connectionless prefix.
/// `password=None` mirrors C's NULL-string early-out ("You must set
/// 'rcon_password'..."). Empty password => HACK: args[0] is the password
/// and command args start at 1. Returns Err(message-for-user) like C Msgs.
pub fn build_rcon_message(
    password: Option<&str>,
    args: &[&str],
    scripting: bool,
) -> Result<Vec<u8>, &'static str> {
    let password = match password {
        None => return Err("You must set 'rcon_password' before issuing an rcon command.\n"),
        Some(p) => p,
    };
    let mut out: Vec<u8> = vec![0xFF; 4];
    let mut msg = String::from("rcon ");
    let start = if password.is_empty() {
        msg.push_str(args.first().copied().unwrap_or(""));
        msg.push(' ');
        1usize
    } else {
        msg.push_str(password);
        msg.push(' ');
        0usize
    };
    for a in &args[start..] {
        msg.push('"');
        msg.push_str(&com_escape_command(a, scripting));
        msg.push_str("\" ");
    }
    // C truncates the fixed message[1024] buffer via Q_strncat.
    let room = 1024usize.saturating_sub(4);
    out.extend_from_slice(&msg.as_bytes()[..msg.len().min(room)]);
    Ok(out)
}

// ---------------------------------------------------------------------------
// CL_WarnLostSplitPacket / CL_TrySaveConfig_f — REAL
// ---------------------------------------------------------------------------
/// True when C would disconnect + open the connection-warning menu (==8th).
pub fn warn_lost_split_packet(
    state: ConnState,
    is_local_client: bool,
    lostpackets: &mut i32,
) -> bool {
    if state != ConnState::Connected || is_local_client {
        return false;
    }
    *lostpackets += 1;
    *lostpackets == 8
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SaveConfigAction {
    WriteNow,   // state <= ca_disconnected: Cbuf "host_writeconfig\n"
    Deferred,   // cls.need_save_config = true
}
pub fn try_save_config_action(state: ConnState) -> SaveConfigAction {
    if state <= ConnState::Disconnected {
        SaveConfigAction::WriteNow
    } else {
        SaveConfigAction::Deferred
    }
}

// ---------------------------------------------------------------------------
// CL_InternetServers_f / CL_Packet_f payload builders — REAL
// ---------------------------------------------------------------------------
pub const MS_SCAN_REQUEST: &[u8] = b"1\xFF0.0.0.0:0\0";
pub const INTERNET_QUERY_MAX: usize = 512;
pub const PACKET_SEND_MAX: usize = 2048;

/// Info string appended after MS_SCAN_REQUEST (with `nat`, `gamedir`,
/// `clver` keys, in C order). dedup: Info_SetValueForKey formatting owned by
/// the infostring crate; here `\key\value` pairs joined flat.
pub fn build_internet_query(nat: &str, gamedir: &str, clver: &str) -> Vec<u8> {
    let mut q = MS_SCAN_REQUEST.to_vec();
    // -1: C starts info at `fullquery + sizeof(MS_SCAN_REQUEST)-1` (the NUL).
    let info = format!("\\nat\\{nat}\\gamedir\\{gamedir}\\clver\\{clver}");
    let room = INTERNET_QUERY_MAX.saturating_sub(q.len());
    q.extend_from_slice(&info.as_bytes()[..info.len().min(room)]);
    q
}

/// CL_Packet_f content expansion: 0xFF*4 prefix, literal `\n` -> '\n'.
/// C has no bounds check on the 2048 buffer; we truncate to fit.
pub fn expand_packet_contents(input: &str) -> Vec<u8> {
    let mut out: Vec<u8> = vec![0xFF; 4];
    let b = input.as_bytes();
    let mut i = 0;
    while i < b.len() && out.len() < PACKET_SEND_MAX {
        if b[i] == b'\\' && i + 1 < b.len() && b[i + 1] == b'n' {
            out.push(b'\n');
            i += 2;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

// ---------------------------------------------------------------------------
// CL_ParseNETInfoMessage matching — REAL
// ---------------------------------------------------------------------------
pub const NET_SUCCESS: i32 = 0; // dedup: netchan.h enum value
pub const FNETAPI_MULTIPLE_RESPONSE: i32 = 1; // dedup: netchan.h flag

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetRequestStub {
    pub context: i32,
    pub ty: i32,
    pub timeout: f64,
    pub timesend: f64,
    pub flags: i32,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NetInfoOutcome {
    /// Matched & in time: fill resp (ping=now-timesend); clear unless multiple.
    Answered { ping: f64, clear: bool },
    /// Matched but timed out: C memsets the slot.
    Expired,
    NotFound,
}

pub fn match_net_request(
    reqs: &mut [NetRequestStub],
    context: i32,
    ty: i32,
    realtime: f64,
) -> NetInfoOutcome {
    for nr in reqs.iter_mut() {
        if nr.active && nr.context == context && nr.ty == ty {
            if nr.timeout > realtime {
                let clear = nr.flags & FNETAPI_MULTIPLE_RESPONSE == 0;
                let ping = realtime - nr.timesend;
                if clear {
                    nr.active = false;
                }
                return NetInfoOutcome::Answered { ping, clear };
            }
            nr.active = false;
            return NetInfoOutcome::Expired;
        }
    }
    NetInfoOutcome::NotFound
}

// ---------------------------------------------------------------------------
// CL_PrepSound / CL_PrepVideo counting — REAL fragments
// ---------------------------------------------------------------------------
/// C loops `for (i=0; i<MAX && precache[i+1][0]; i++) count++` then
/// `step = count/10`. Names slice is precache[0..] (index 0 = world/sound 0).
pub fn precache_count(names: &[&str]) -> usize {
    let mut count = 0usize;
    // entries i+1 must exist and be non-empty
    while count + 1 < names.len() && !names[count + 1].is_empty() {
        count += 1;
    }
    count
}
pub fn precache_step(count: usize) -> usize {
    count / 10
}
/// Progress increment per item: sound `5.0/sndcount`, video `75.0/mdlcount`.
pub fn precache_progress_step(total_weight: f32, count: usize) -> f32 {
    if count == 0 {
        0.0
    } else {
        total_weight / count as f32
    }
}

// ---------------------------------------------------------------------------
// CL_IsFromConnectingServer — REAL
// ---------------------------------------------------------------------------
pub fn is_from_connecting_server(serveradr: NetAddr, from: NetAddr) -> bool {
    from.is_local() || serveradr == from
}

// ---------------------------------------------------------------------------
// CL_ConnectionlessPacket classification + client_connect plan — REAL core
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionlessKind {
    ClientConnect,
    Info,
    NetInfo,
    CmdRemote,
    Print,
    ErrorMsg,
    UpdateMsg,
    Ping,
    Challenge,
    Echo,
    Disconnect,
    ServerListF,
    UserHandler, // clgame pfnConnectionlessPacket
    Bad,
}

pub fn classify_connectionless(first_token: &str) -> ConnectionlessKind {
    match first_token {
        "client_connect" => ConnectionlessKind::ClientConnect,
        "info" => ConnectionlessKind::Info,
        "netinfo" => ConnectionlessKind::NetInfo,
        "cmd" => ConnectionlessKind::CmdRemote,
        "print" => ConnectionlessKind::Print,
        "errormsg" => ConnectionlessKind::ErrorMsg,
        "updatemsg" => ConnectionlessKind::UpdateMsg,
        "ping" => ConnectionlessKind::Ping,
        "challenge" => ConnectionlessKind::Challenge,
        "echo" => ConnectionlessKind::Echo,
        "disconnect" => ConnectionlessKind::Disconnect,
        "f" => ConnectionlessKind::ServerListF,
        _ => ConnectionlessKind::UserHandler,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClientConnectPlan {
    pub split: bool,
    pub splitcompress: bool,
    pub compress: bool,
    /// Cvar_SetFloat("cl_maxpacket",1400) would fire.
    pub force_maxpacket_1400: bool,
    /// cls.netchan.maxpacket after C logic (0 when not split).
    pub effective_maxpacket: i32,
    /// cl_maxpacket value used by the fallback (post-1400-forcing).
    pub cl_maxpacket_effective: i32,
}

/// client_connect negotiation (extensions arg parsed by caller via atoi_c).
/// C: if EXT_SPLIT { if maxpacket>=40000||<100 set 1400;
///   netchan.maxpacket = cl_maxoutpacket; if <100 netchan.maxpacket =
///   cl_maxpacket->integer (re-read after possible forcing) }.
pub fn client_connect_plan(
    extensions: u32,
    cl_maxpacket: i32,
    cl_maxoutpacket: i32,
) -> ClientConnectPlan {
    let split = extensions & NET_EXT_SPLIT != 0;
    let force = split && (cl_maxpacket >= 40000 || cl_maxpacket < 100);
    let cl_eff = if force { 1400 } else { cl_maxpacket };
    let effective_maxpacket = if split {
        if cl_maxoutpacket < 100 {
            cl_eff
        } else {
            cl_maxoutpacket
        }
    } else {
        0
    };
    ClientConnectPlan {
        split,
        splitcompress: split && (extensions & NET_EXT_SPLITHUFF != 0),
        compress: extensions & NET_EXT_HUFF != 0,
        force_maxpacket_1400: force,
        effective_maxpacket,
        cl_maxpacket_effective: cl_eff,
    }
}

/// "updatemsg" preference: false only for argv1 == "nostore".
pub fn updatemsg_prefer_store(arg1: &str) -> bool {
    arg1 != "nostore"
}

// ---------------------------------------------------------------------------
// CL_ReadNetMessage packet classification — REAL core
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IncomingAction {
    Connectionless,
    Sequenced,
    /// state < ca_connected (and not connectionless).
    SkipTooEarly,
    /// <8 bytes sequenced packet ("runt packet").
    Runt,
    /// demoplayback=false and from != netchan.remote_address.
    SkipForeign,
}

pub fn classify_incoming(
    first_i32_le: Option<i32>,
    len: usize,
    state: ConnState,
    demoplayback: bool,
    from_matches_remote: bool,
) -> IncomingAction {
    if len >= 4 && first_i32_le == Some(-1) {
        return IncomingAction::Connectionless;
    }
    if state < ConnState::Connected {
        return IncomingAction::SkipTooEarly;
    }
    if len < 8 {
        return IncomingAction::Runt;
    }
    if !demoplayback && !from_matches_remote {
        return IncomingAction::SkipForeign;
    }
    IncomingAction::Sequenced
}

/// Split-packet marker checked first in CL_ReadNetMessage.
pub const NETSPLIT_MAGIC: i32 = 0xFFFFFFFEu32 as i32;
pub fn is_netsplit_packet(first_i32_le: i32) -> bool {
    first_i32_le == NETSPLIT_MAGIC
}

// ---------------------------------------------------------------------------
// CL_ReadPackets timeout — REAL
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeoutAction {
    None,
    ResetCount,
    Disconnect, // ++timeoutcount > 5 after a timed-out frame
}

/// Faithful: local address returns before anything (count untouched);
/// in-state-but-not-timed-out also leaves count untouched (bug-compatible).
pub fn check_timeout(
    state: ConnState,
    demoplayback: bool,
    is_local_address: bool,
    realtime: f64,
    last_received: f64,
    timeout_value: f64,
    timeoutcount: &mut i32,
) -> TimeoutAction {
    if is_local_address {
        return TimeoutAction::None;
    }
    if state >= ConnState::Connected && !demoplayback && state != ConnState::Cinematic {
        if realtime - last_received > timeout_value {
            *timeoutcount += 1;
            if *timeoutcount > 5 {
                return TimeoutAction::Disconnect;
            }
        }
        TimeoutAction::None
    } else {
        *timeoutcount = 0;
        TimeoutAction::ResetCount
    }
}

/// Host_ClientFrame time advance: oldtime=time; time+=frametime.
pub fn advance_client_time(cl: &mut Client, frametime: f64) {
    cl.oldtime = cl.time;
    cl.time += frametime;
}

// ---------------------------------------------------------------------------
// CL_ProcessFile transition — REAL
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProcessFileAction {
    /// id == count-1 and state >= ca_connecting: send "continueloading", reset both to 0.
    CompletedReset,
    /// id == count-1 but state < ca_connecting: menu "dlend", ids untouched.
    CompletedEarly,
    /// otherwise downloadfileid++.
    Advance,
}

pub fn process_file_transition(
    downloadfileid: &mut i32,
    downloadcount: i32,
    state: ConnState,
) -> ProcessFileAction {
    if *downloadfileid == downloadcount - 1 {
        if state < ConnState::Connecting {
            ProcessFileAction::CompletedEarly
        } else {
            *downloadfileid = 0;
            ProcessFileAction::CompletedReset
        }
    } else {
        *downloadfileid += 1;
        ProcessFileAction::Advance
    }
}

// ---------------------------------------------------------------------------
// CL_Precache_f / CL_Escape_f fragments — REAL
// ---------------------------------------------------------------------------
/// sv_cheats normalization: argc>2 ? (atoi(argv2)!=0) : 0, as float 1.0/0.0.
pub fn precache_sv_cheats(argc: i32, arg2: Option<&str>) -> f32 {
    if argc > 2 {
        if atoi_c(arg2.unwrap_or("0")) != 0 {
            1.0
        } else {
            0.0
        }
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscapeAction {
    Nothing,     // already in menu, or credits running
    NextMovie,   // ca_cinematic
    OpenMenu,    // UI_SetActiveMenu(true)
}
pub fn escape_action(key_dest: KeyDest, credits_active: bool, state: ConnState) -> EscapeAction {
    if key_dest == KeyDest::Menu {
        return EscapeAction::Nothing;
    }
    if credits_active {
        return EscapeAction::Nothing;
    }
    if state == ConnState::Cinematic {
        EscapeAction::NextMovie
    } else {
        EscapeAction::OpenMenu
    }
}

// ---------------------------------------------------------------------------
// CL_Reconnect_f / CL_Disconnect pure state writes — REAL
// ---------------------------------------------------------------------------
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReconnectAction {
    /// state == ca_connected branch ("new" stringcmd, clear netchan...).
    ConnectedBranch,
    /// state >= ca_connected (active/cinematic): disconnect, then
    /// connect_time = realtime - 1.5, state = Connecting.
    DisconnectThenReconnect { connect_time: f64 },
    /// state < ca_connected: connect_time = MAX_HEARTBEAT (fire now).
    ConnectingImmediate,
    Nothing,
}

pub fn reconnect_action(
    state: ConnState,
    servername_nonempty: bool,
    realtime: f64,
) -> ReconnectAction {
    if state == ConnState::Disconnected {
        return ReconnectAction::Nothing;
    }
    if state == ConnState::Connected {
        return ReconnectAction::ConnectedBranch;
    }
    if !servername_nonempty {
        return ReconnectAction::Nothing;
    }
    if state >= ConnState::Connected {
        ReconnectAction::DisconnectThenReconnect { connect_time: realtime - 1.5 }
    } else {
        ReconnectAction::ConnectingImmediate
    }
}

/// Writes performed by the ca_connected reconnect branch (netchan clear and
/// "new" stringcmd are engine-side; demo header restart is a host seam).
pub fn apply_reconnect_connected(cls: &mut ClientStatic, cl: &mut Client, realtime: f64) {
    cls.demonum = -1;
    cls.movienum = -1;
    // state stays Connected
    cl.validsequence = 0;
    cl.delta_sequence = -1;
    cls.lastoutgoingcommand = -1;
    cls.nextcmdtime = realtime as f32;
    cl.last_command_ack = -1;
}

/// Pure part of CL_Disconnect: connect_time=0, changedemo=false, state ->
/// Disconnected, serveradr zeroed. False when already disconnected (C bail).
pub fn apply_disconnect(cls: &mut ClientStatic, cl: &mut Client) -> bool {
    if cls.state == ConnState::Disconnected {
        return false;
    }
    cls.connect_time = 0.0;
    cls.changedemo = false;
    cls.state = ConnState::Disconnected;
    cls.serveradr = NetAddr::default();
    let _ = cl;
    true
}

/// Host_ClientBegin guard.
pub fn should_client_begin(initialized: bool, sv_active: bool) -> bool {
    initialized && sv_active
}
// ---------------------------------------------------------------------------
// Engine host trait (dedup) + REALIZATION: все дефолты нейтральны (нет паник) —
// боевой движок переопределяет швы, тесты дают recording-моки.
// ---------------------------------------------------------------------------
/// Everything cl_main.c reaches outside itself. Default impls are neutral
/// no-ops / zero values (REALIZATION): the skeleton engine provides real
/// ones; tests provide recording mocks.
pub trait ClientHost {
    fn realtime(&self) -> f64 { 0.0 }
    fn frametime(&self) -> f64 { 0.0 }
    fn sv_active(&self) -> bool { false }
    fn is_dedicated(&self) -> bool { false }
    fn is_local_client(&self) -> bool { false }
    fn set_cvar_float(&mut self, _name: &str, _v: f32) {}
    fn register_cvar(&mut self, _spec: &CvarSpec) {}
    fn register_command(&mut self, _spec: &CommandSpec) {}
    fn msg(&mut self, _s: &str) {}
    fn cbuf_add_text(&mut self, _s: &str) {}
    /// C Host_Error is noreturn; neutral default just returns.
    fn host_error(&mut self, _s: &str) {}
    fn sys_quit(&mut self) {}
    fn stop_demo(&mut self) {}
    fn send_disconnect_message(&mut self) {}
    fn clear_state_engine(&mut self) {}
    /// Returns false by default (game not changed).
    fn change_game_engine(&mut self, _folder: &str, _reset: bool) -> bool { false }
    fn clear_edicts(&mut self) {}
    fn write_packet_bytes(&mut self) {}
    fn create_cmd_engine(&mut self) {}
    fn prep_sound_engine(&mut self) {}
    fn prep_video_engine(&mut self) {}
    fn read_net_message_engine(&mut self) {}
    fn connectionless_engine(&mut self, _kind: ConnectionlessKind) {}
    fn init_engine(&mut self) {}
    fn shutdown_engine(&mut self) {}
    fn ui_set_active_menu(&mut self, _on: bool) {}
    fn write_config_now(&mut self) {}

    // -- REALIZATION seams: cvar queries --------------------------------------
    fn cvar_int(&self, _name: &str) -> i32 { 0 }
    fn cvar_float(&self, _name: &str) -> f32 { 0.0 }
    fn cvar_string(&self, _name: &str) -> String { String::new() }
    fn cvar_has_userinfo(&self, _name: &str) -> bool { false }
    fn set_cvar_userinfo(&mut self, _name: &str, _on: bool) {}
    /// Cvar_FullSet(name, value, flags|CVAR_READ_ONLY) lock/unlock in
    /// CL_SendConnectPacket.
    fn set_cvar_read_only(&mut self, _name: &str, _value: &str, _readonly: bool) {}
    fn set_userinfo_modified(&mut self, _v: bool) {}
    fn userinfo_string(&self) -> String { String::new() }
    fn game_folder(&self) -> String { String::new() }
    fn app_version(&self) -> String { String::new() }
    fn build_num(&self) -> i32 { 0 }
    fn build_os(&self) -> String { String::new() }
    fn build_arch(&self) -> String { String::new() }
    fn id_md5(&self) -> String { String::new() }
    /// CL_UPDATE_BACKUP runtime value (singleplayer default in C).
    fn update_backup(&self) -> i32 { SINGLEPLAYER_BACKUP as i32 }
    /// Cmd_Argv(1) spawncount for CL_Precache_f "begin %i".
    fn precache_spawn_count(&self) -> i32 { 0 }

    // -- REALIZATION seams: address / net ------------------------------------
    /// NET_StringToAdr: None = bad address.
    fn parse_address(&self, _s: &str) -> Option<NetAddr> { None }
    /// NET_StringToAdrNB: (0=bad, 2=blocked, else ok, resolved address).
    fn parse_address_nb(&self, _s: &str) -> (i32, NetAddr) { (0, NetAddr::default()) }
    /// NET_Config(allow_remote, nat).
    fn net_config(&mut self, _allow_remote: bool, _nat: bool) {}
    /// Netchan_OutOfBandPrint(NS_CLIENT, adr, text).
    fn send_out_of_band(&mut self, _adr: NetAddr, _text: &str) {}
    /// NET_SendPacket(NS_CLIENT, data, adr).
    fn send_packet_bytes(&mut self, _adr: NetAddr, _data: &[u8]) {}
    /// Legacy cl_rcon_f(host, payload) destination lives in the engine.
    fn send_rcon_payload(&mut self, _payload: &[u8]) {}
    /// NET_SendToMasters(NS_CLIENT, data).
    fn send_to_masters(&mut self, _data: &[u8]) -> bool { false }
    /// CL_SendConnectPacket when only the host is available (no cls view).
    fn send_connect_packet_engine(&mut self) {}
    /// CL_CheckForResend when only the host is available (no cls view).
    fn check_for_resend_engine(&mut self) {}
    /// Full CL_ReadPackets pipeline when only the host is available;
    /// default delegates to the single-message seam.
    fn read_packets_engine(&mut self) { self.read_net_message_engine(); }

    // -- REALIZATION seams: engine/misc --------------------------------------
    /// Host_ServerState().
    fn server_running(&self) -> bool { false }
    /// SV_Shutdown(false) (+ host.finalmsg="Server quit" is engine-side).
    fn shutdown_local_server(&mut self) {}
    /// CL_Disconnect() from connect/reconnect/readpackets contexts where the
    /// cls/cl/gamefolder triple is not threaded through the preserved API.
    fn disconnect_engine(&mut self) {}
    fn http_clear(&mut self) {}
    fn stop_all_sounds(&mut self) {}
    /// Netchan_Clear + BF_Clear(cls.netchan.message).
    fn clear_netchan_engine(&mut self) {}
    /// BF_WriteByte(clc_stringcmd) + BF_WriteString(s) into netchan.message.
    fn write_stringcmd_engine(&mut self, _s: &str) {}
    fn startup_demo_header(&mut self) {}
    fn next_movie(&mut self) {}
    /// CL_PredictMovement().
    fn predict_movement(&mut self) {}
    /// Cvar_SetCheatState(on).
    fn set_cheat_state_engine(&mut self, _on: bool) {}
    /// clgame CL_IsThirdPerson() refresh (entities-gated in C; logic view
    /// has no entities pointer, so the gate lives in this seam).
    fn third_person_engine(&mut self) {}
    /// menu.globals time/frametime/demo flags (only when menu.hInstance in C).
    fn menu_frame_engine(&mut self, _realtime: f64, _frametime: f64, _demoplayback: bool, _demorecording: bool) {}
    fn vgui_run_frame(&mut self) {}
    /// clgame.dllFuncs.pfnFrame(frametime).
    fn game_frame_engine(&mut self, _frametime: f64) {}
    fn vid_check_changes(&mut self) {}
    /// SCR_UpdateScreen().
    fn update_screen_engine(&mut self) {}
    /// S_RenderFrame().
    fn render_audio_engine(&mut self) {}
    fn decay_lights_engine(&mut self) {}
    /// SCR_RunCinematic().
    fn run_cinematic_engine(&mut self) {}
    /// Con_RunConsole().
    fn run_console_engine(&mut self) {}
    /// Host_WriteOpenGLConfig + Host_WriteVideoConfig.
    fn write_gl_video_config_engine(&mut self) {}
}

/// NET_AdrToString logic view: loopback name, else dotted-quad:port.
pub fn adr_to_string(adr: NetAddr) -> String {
    if adr.ty == NA_LOOPBACK {
        return "loopback".to_string();
    }
    format!("{}.{}.{}.{}:{}", adr.ip[0], adr.ip[1], adr.ip[2], adr.ip[3], adr.port)
}

fn truncate_name(s: &str) -> String {
    // C: Q_strncpy(dst, src, MAX_STRING) keeps at most MAX_STRING-1 chars.
    s.chars().take(255).collect()
}

/// CL_InitLocal: registers every table entry (pure data -> host calls).
pub fn init_local<H: ClientHost>(host: &mut H, cls: &mut ClientStatic) {
    cls.init_local();
    for spec in CLIENT_CVARS {
        host.register_cvar(spec);
    }
    for spec in CLIENT_COMMANDS {
        host.register_command(spec);
    }
}

/// CL_Quit_f — REAL orchestration over the trait.
pub fn cl_quit_f<H: ClientHost>(host: &mut H) {
    host.stop_demo();
    host.send_disconnect_message();
    host.sys_quit();
}

/// CL_Disconnect_f — Host_Error("Disconnected from server\n").
pub fn cl_disconnect_f<H: ClientHost>(host: &mut H) {
    host.host_error("Disconnected from server\n");
}

/// CL_TrySaveConfig_f — REAL (decision fn + host write).
pub fn cl_try_save_config_f<H: ClientHost>(host: &mut H, cls: &mut ClientStatic) {
    match try_save_config_action(cls.state) {
        SaveConfigAction::WriteNow => host.write_config_now(),
        SaveConfigAction::Deferred => cls.need_save_config = true,
    }
}

/// CL_Disconnect — REAL skeleton; engine steps delegated to the trait.
pub fn cl_disconnect<H: ClientHost>(
    host: &mut H,
    cls: &mut ClientStatic,
    cl: &mut Client,
    gamefolder: &str,
    developer_gt_player: bool,
) -> bool {
    if cls.state == ConnState::Disconnected {
        return false;
    }
    cls.connect_time = 0.0;
    cls.changedemo = false;
    host.stop_demo();
    host.send_disconnect_message();
    host.clear_state_engine();
    cl.apply_clear_state_defaults();
    host.change_game_engine(gamefolder, true);
    cls.state = ConnState::Disconnected;
    cls.serveradr = NetAddr::default();
    if developer_gt_player {
        // C: `if (host.developer > 2) return;` before UI_SetActiveMenu.
        return true;
    }
    host.ui_set_active_menu(true);
    true
}

/// CL_Drop — REAL skeleton over trait.
pub fn cl_drop<H: ClientHost>(host: &mut H, cls: &mut ClientStatic, cl: &mut Client, gamefolder: &str) {
    if cls.state == ConnState::Uninitialized {
        return;
    }
    let _ = cl_disconnect(host, cls, cl, gamefolder, false);
    host.clear_edicts();
    if cls.need_save_config && !host.sv_active() {
        host.cbuf_add_text("host_writeconfig\n");
        cls.need_save_config = false;
    }
}

// --- REALIZATION: engine-bound bodies over ClientHost seams ----------------

/// CL_ChangeGame — experiment; reloads images/fonts/client dll.
pub fn cl_change_game<H: ClientHost>(host: &mut H, gamefolder: &str, reset: bool) -> bool {
    host.change_game_engine(gamefolder, reset)
}

/// CL_CreateCmd — builds usercmd via client dll + IN_EngineAppendMove.
pub fn cl_create_cmd<H: ClientHost>(host: &mut H) {
    host.create_cmd_engine()
}

/// CL_WritePacket — BF buffer, CRC32 checksum byte, Netchan_TransmitBits.
pub fn cl_write_packet<H: ClientHost>(host: &mut H) {
    host.write_packet_bytes()
}

/// CL_SendCmd = CL_CreateCmd + CL_WritePacket + userinfo->modified=false.
pub fn cl_send_cmd<H: ClientHost>(host: &mut H, userinfo_modified: &mut bool) {
    host.create_cmd_engine();
    host.write_packet_bytes();
    *userinfo_modified = false;
    host.set_userinfo_modified(false);
}

/// CL_SendCommand = CL_SendCmd + CL_CheckForResend.
/// Preserved host-only API: the resend step goes through the
/// `check_for_resend_engine` seam (use `cl_send_command_state` when cls is
/// available for the full real body).
pub fn cl_send_command<H: ClientHost>(host: &mut H, userinfo_modified: &mut bool) {
    cl_send_cmd(host, userinfo_modified);
    host.check_for_resend_engine();
}

/// CL_SendCommand with the cls view: send cmd, then real CL_CheckForResend.
pub fn cl_send_command_state<H: ClientHost>(host: &mut H, cls: &mut ClientStatic, userinfo_modified: &mut bool) {
    cl_send_cmd(host, userinfo_modified);
    cl_check_for_resend(host, cls);
}

/// CL_SendConnectPacket — preserved host-only API delegates to the seam
/// (use `cl_send_connect_packet_state` when cls is available).
pub fn cl_send_connect_packet<H: ClientHost>(host: &mut H) {
    host.send_connect_packet_engine();
}

/// CL_SendConnectPacket real body over seams: parse servername, default the
/// port, clear userinfo->modified, negotiate extensions/input devices
/// (non-loopback) or unlock their cvars (loopback), then the out-of-band
/// "connect ..." print. Bad address: message + connect_time = 0 (C).
pub fn cl_send_connect_packet_state<H: ClientHost>(host: &mut H, cls: &mut ClientStatic) {
    let mut adr = match host.parse_address(&cls.servername) {
        Some(a) => a,
        None => {
            host.msg("CL_SendConnectPacket: bad server address\n");
            cls.connect_time = 0.0;
            return;
        }
    };
    if adr.port == 0 {
        adr.port = PORT_SERVER;
    }
    let port = host.cvar_int("net_qport");
    host.set_userinfo_modified(false);
    let (extensions, useragent) = if adr.ty != NA_LOOPBACK {
        let ext = connect_extensions(
            host.cvar_int("cl_enable_compress"),
            host.cvar_int("cl_enable_split"),
            host.cvar_int("cl_enable_splitcompress"),
        );
        let devices = input_devices_bits(
            host.cvar_int("m_ignore") != 0,
            host.cvar_int("touch_enable") != 0,
            host.cvar_int("joy_enable") != 0,
            host.cvar_int("joy_found") != 0,
        );
        // lock input devices change
        host.set_cvar_read_only("touch_enable", &host.cvar_string("touch_enable"), true);
        host.set_cvar_read_only("m_ignore", &host.cvar_string("m_ignore"), true);
        host.set_cvar_read_only("joy_enable", &host.cvar_string("joy_enable"), true);
        let ua = format!(
            "\\d\\{}\\v\\{}\\b\\{}\\o\\{}\\a\\{}\\i\\{}",
            devices,
            host.app_version(),
            host.build_num(),
            host.build_os(),
            host.build_arch(),
            host.id_md5()
        );
        (ext, ua)
    } else {
        // reset to writable state
        host.set_cvar_read_only("touch_enable", &host.cvar_string("touch_enable"), false);
        host.set_cvar_read_only("m_ignore", &host.cvar_string("m_ignore"), false);
        host.set_cvar_read_only("joy_enable", &host.cvar_string("joy_enable"), false);
        (0u32, String::new())
    };
    let text = format!(
        "connect {} {} {} \"{}\" {} {}\n",
        PROTOCOL_VERSION,
        port,
        cls.challenge,
        host.userinfo_string(),
        extensions,
        useragent
    );
    host.send_out_of_band(adr, &text);
}

/// CL_CheckForResend — REAL: internet-servers drain, loopback auto-connect,
/// getchallenge resend gated by the 10s window; NET_StringToAdrNB result
/// classified via `classify_resend` (bad -> disconnect+clear adr,
/// blocked -> connect_time=MAX_HEARTBEAT).
pub fn cl_check_for_resend<H: ClientHost>(host: &mut H, cls: &mut ClientStatic) {
    if cls.internetservers_wait {
        let nat = host.cvar_string("cl_nat");
        let gamedir = host.game_folder();
        let clver = host.app_version();
        cl_internet_servers_f(host, cls, &nat, &gamedir, &clver);
    }
    // if the local server is running and we aren't then connect
    if cls.state == ConnState::Disconnected && host.sv_active() {
        cls.state = ConnState::Connecting;
        cls.connect_time = host.realtime();
        cls.servername = "loopback".to_string();
        cls.serveradr.ty = NA_LOOPBACK;
        // we don't need a challenge on the localhost
        cl_send_connect_packet_state(host, cls);
        return;
    }
    // resend if we haven't gotten a reply yet
    if cls.demoplayback || cls.state != ConnState::Connecting {
        return;
    }
    if !resend_due(host.realtime(), cls.connect_time) {
        return;
    }
    let (res, mut adr) = host.parse_address_nb(&cls.servername);
    match classify_resend(res) {
        ResendAction::BadAddress => {
            host.msg("CL_CheckForResend: bad server address\n");
            cls.state = ConnState::Disconnected;
            cls.serveradr = NetAddr::default();
        }
        ResendAction::Blocked => {
            cls.connect_time = MAX_HEARTBEAT;
        }
        ResendAction::GetChallenge => {
            if adr.port == 0 {
                adr.port = PORT_SERVER;
            }
            cls.connect_time = host.realtime(); // for retransmit requests
            cls.serveradr = adr;
            cls.servername = adr_to_string(adr);
            host.msg(&format!("Connecting to {}...\n", cls.servername));
            host.send_out_of_band(adr, "getchallenge\n");
        }
        ResendAction::Wait => {}
    }
}

/// CL_InternetServers_f — REAL: NET_Config(true,true), master-scan query
/// (builder above), wait/pending flags from NET_SendToMasters.
pub fn cl_internet_servers_f<H: ClientHost>(host: &mut H, cls: &mut ClientStatic, nat: &str, gamedir: &str, clver: &str) {
    host.net_config(true, true);
    let query = build_internet_query(nat, gamedir, clver);
    cls.internetservers_wait = host.send_to_masters(&query);
    cls.internetservers_pending = true;
}

/// CL_Connect_f — REAL: usage gate, cl_maxpacket/cl_maxpayload USERINFO flag
/// maintenance, local-server shutdown, NET_Config(true, !cl_nat), message,
/// disconnect, HTTP clear, then state=Connecting + connect_time=MAX_HEARTBEAT
/// so CL_CheckForResend fires immediately.
pub fn cl_connect_f<H: ClientHost>(host: &mut H, cls: &mut ClientStatic, _cl: &mut Client, argv: &[&str]) {
    if !connect_argc_ok(argv.len() as i32) {
        host.msg("Usage: connect <server>\n");
        return;
    }
    for name in ["cl_maxpacket", "cl_maxpayload"] {
        match maxpacket_userinfo_flag(host.cvar_int(name), host.cvar_has_userinfo(name)) {
            Some(on) => {
                host.set_cvar_userinfo(name, on);
                host.set_userinfo_modified(true);
            }
            None => {}
        }
    }
    let server = truncate_name(argv[1]);
    if host.server_running() {
        // if running a local server, kill it and reissue
        host.shutdown_local_server();
    }
    host.net_config(true, host.cvar_int("cl_nat") == 0);
    host.msg(&format!("server {server}\n"));
    host.disconnect_engine();
    host.http_clear();
    cls.state = ConnState::Connecting;
    cls.servername = server;
    cls.connect_time = MAX_HEARTBEAT; // CL_CheckForResend() will fire immediately
}

/// CL_Rcon_f — preserved host-only API: payload is built by the caller
/// (`build_rcon_message`); the destination lives in the engine seam.
pub fn cl_rcon_f<H: ClientHost>(host: &mut H, payload: &[u8]) {
    host.send_rcon_payload(payload);
}

/// CL_Rcon_f real body with the cls view: password gate, NET_Config(true,
/// false), payload build, destination = netchan.remote_address when
/// connected, else parsed rcon_address (port defaulted), NET_SendPacket.
/// Note: C sends strlen+1 bytes (embedded NUL quirk, see SUMMARY NEEDS);
/// the builder here emits no NUL.
pub fn cl_rcon_f_state<H: ClientHost>(
    host: &mut H,
    cls: &ClientStatic,
    password: Option<&str>,
    rcon_address: &str,
    args: &[&str],
    scripting: bool,
) {
    if password.is_none() {
        host.msg("You must set 'rcon_password' before issuing an rcon command.\n");
        return;
    }
    host.net_config(true, false);
    let payload = match build_rcon_message(password, args, scripting) {
        Ok(p) => p,
        Err(e) => {
            host.msg(e);
            return;
        }
    };
    let dest = if cls.state >= ConnState::Connected {
        cls.netchan.remote_address
    } else {
        if rcon_address.is_empty() {
            host.msg("You must either be connected or set the 'rcon_address' cvar to issue rcon commands\n");
            return;
        }
        match host.parse_address(rcon_address) {
            Some(mut a) => {
                if a.port == 0 {
                    a.port = PORT_SERVER;
                }
                a
            }
            None => {
                host.msg("Bad address\n");
                return;
            }
        }
    };
    host.send_packet_bytes(dest, &payload);
}

/// CL_ClearState — engine calls (S_StopAllSounds/R_ClearVBO/Delta/HTTP...).
pub fn cl_clear_state<H: ClientHost>(host: &mut H, cl: &mut Client) {
    host.clear_state_engine();
    cl.apply_clear_state_defaults();
}

/// CL_SendDisconnectMessage — clc_stringcmd "disconnect", transmitted 3x.
pub fn cl_send_disconnect_message<H: ClientHost>(host: &mut H, cls: &ClientStatic) {
    if cls.state == ConnState::Disconnected {
        return;
    }
    host.send_disconnect_message();
}

/// CL_LocalServers_f — REAL: scan message, NET_Config(true,true), broadcast
/// "info %i" to NA_BROADCAST:PORT_SERVER.
pub fn cl_local_servers_f<H: ClientHost>(host: &mut H) {
    host.msg("Scanning for servers on the local network area...\n");
    host.net_config(true, true);
    let adr = NetAddr { ty: NA_BROADCAST, ip: [255, 255, 255, 255], port: PORT_SERVER };
    host.send_out_of_band(adr, &format!("info {PROTOCOL_VERSION}"));
}

/// CL_QueryServer_f — REAL: usage gate, NET_Config(true,true), "info %i" to
/// the parsed argv[1] address, else "Bad address\n".
pub fn cl_query_server_f<H: ClientHost>(host: &mut H, argv: &[&str]) {
    if argv.len() != 2 {
        host.msg("Usage: queryserver <adr>\n");
        return;
    }
    host.net_config(true, true);
    match host.parse_address(argv[1]) {
        Some(adr) => host.send_out_of_band(adr, &format!("info {PROTOCOL_VERSION}")),
        None => host.msg("Bad address\n"),
    }
}

/// CL_Packet_f (not registered in C) — REAL: NET_Config(true,false), parse
/// destination (port defaulted), expand `\n`, NET_SendPacket.
pub fn cl_packet_f<H: ClientHost>(host: &mut H, argv: &[&str]) {
    if argv.len() != 3 {
        host.msg("packet <destination> <contents>\n");
        return;
    }
    host.net_config(true, false);
    let mut adr = match host.parse_address(argv[1]) {
        Some(a) => a,
        None => {
            host.msg("Bad address\n");
            return;
        }
    };
    if adr.port == 0 {
        adr.port = PORT_SERVER;
    }
    let data = expand_packet_contents(argv[2]);
    host.send_packet_bytes(adr, &data);
}

/// CL_Reconnect_f — see reconnect_action/apply_reconnect_connected (real).
/// Sounds stop for every non-disconnected entry (C order); the >=connected
/// branch also runs CL_Disconnect via the seam before re-arming.
pub fn cl_reconnect_f<H: ClientHost>(host: &mut H, cls: &mut ClientStatic, cl: &mut Client) {
    if cls.state != ConnState::Disconnected {
        host.stop_all_sounds();
    }
    match reconnect_action(cls.state, !cls.servername.is_empty(), host.realtime()) {
        ReconnectAction::ConnectedBranch => {
            let rt = host.realtime();
            apply_reconnect_connected(cls, cl, rt);
            cl_reconnect_connected_side_effects::<H>(host);
        }
        ReconnectAction::DisconnectThenReconnect { connect_time } => {
            host.disconnect_engine();
            cls.demonum = -1;
            cls.movienum = -1;
            cls.state = ConnState::Connecting;
            cls.connect_time = connect_time;
            host.msg("reconnecting...\n");
        }
        ReconnectAction::ConnectingImmediate => {
            cls.demonum = -1;
            cls.movienum = -1;
            cls.state = ConnState::Connecting;
            cls.connect_time = MAX_HEARTBEAT;
            host.msg("reconnecting...\n");
        }
        ReconnectAction::Nothing => {}
    }
}

fn cl_reconnect_connected_side_effects<H: ClientHost>(host: &mut H) {
    // Netchan_Clear + BF_Clear, then clc_stringcmd "new", demo header restart.
    host.clear_netchan_engine();
    host.write_stringcmd_engine("new");
    host.startup_demo_header();
}

/// CL_PrepSound — counting/step are real (above); registration loop is engine.
pub fn cl_prep_sound<H: ClientHost>(host: &mut H, cl: &mut Client) {
    host.prep_sound_engine();
    cl.audio_prepped = true;
}

/// CL_PrepVideo — checksum compare + model loop are engine; flags are real.
pub fn cl_prep_video<H: ClientHost>(host: &mut H, cl: &mut Client) {
    host.prep_video_engine();
    cl.video_prepped = true;
    cl.force_refdef = true;
}

/// CL_Crashed — stop demo + disconnect message, unless dedicated/uninited.
pub fn cl_crashed<H: ClientHost>(host: &mut H, cls: &ClientStatic, host_crashed: &mut bool) {
    if *host_crashed || host.is_dedicated() || !cls.initialized {
        return;
    }
    *host_crashed = true;
    host.stop_demo();
    host.send_disconnect_message();
}

/// CL_ConnectionlessPacket — dispatch table (classify_*) is real; side
/// effects per kind are engine.
pub fn cl_connectionless_packet<H: ClientHost>(host: &mut H, first_token: &str) {
    host.connectionless_engine(classify_connectionless(first_token));
}

/// CL_ParseStatusMessage — MsgDev + UI_AddServerToList.
pub fn cl_parse_status_message<H: ClientHost>(host: &mut H, info_string: &str) {
    host.msg(info_string);
}

/// CL_ReadNetMessage — packet classification is real (classify_incoming).
pub fn cl_read_net_message<H: ClientHost>(host: &mut H) {
    host.read_net_message_engine();
}

/// CL_ReadPackets — preserved host-only API delegates to the pipeline seam
/// (default: single read_net_message_engine call). Use
/// `cl_read_packets_state` when cls/cl are available for the real body.
pub fn cl_read_packets<H: ClientHost>(host: &mut H) {
    host.read_packets_engine();
}

/// CL_ReadPackets real body: read message, CL_LerpPoint -> lerpFrac/lerpBack,
/// third-person refresh seam, CL_UpdateFrameLerp, then the timeout check
/// (local address and in-state frames leave timeoutcount untouched via
/// `check_timeout`); on the 6th timed-out frame: message + disconnect +
/// clear edicts.
pub fn cl_read_packets_state<H: ClientHost>(host: &mut H, cls: &ClientStatic, cl: &mut Client, update_backup: i32) {
    host.read_net_message_engine();
    let frac = lerp_point(&mut cl.mtime, &mut cl.time, host.sv_active());
    cl.lerp_frac = frac;
    cl.lerp_back = 1.0 - frac;
    host.third_person_engine();
    apply_frame_lerp(cls, cl, update_backup);
    let is_local = cls.netchan.remote_address.is_local();
    let timeout = host.cvar_float("cl_timeout") as f64;
    if check_timeout(
        cls.state,
        cls.demoplayback,
        is_local,
        host.realtime(),
        cls.netchan.last_received,
        timeout,
        &mut cl.timeoutcount,
    ) == TimeoutAction::Disconnect
    {
        host.msg("\nServer connection timed out.\n");
        host.disconnect_engine();
        host.clear_edicts();
    }
}

/// CL_Userinfo_f / CL_Physinfo_f — Msg + Info_Print (len is real trivially).
pub fn cl_userinfo_f<H: ClientHost>(host: &mut H, userinfo: &str) {
    host.msg("User info settings:\n");
    host.msg(userinfo);
    host.msg(&format!("Total {} symbols\n", userinfo.len()));
}
pub fn cl_physinfo_f<H: ClientHost>(host: &mut H, physinfo: &str) {
    host.msg("Phys info settings:\n");
    host.msg(physinfo);
    host.msg(&format!("Total {} symbols\n", physinfo.len()));
}

/// CL_Precache_f — REAL order: PrepSound, PrepVideo, sv_cheats write
/// (argc>2 ? arg2 : 0.0), cheat-state clear, clc_stringcmd "begin %i\n"
/// (spawncount from the `precache_spawn_count` seam; argv[1] is not part of
/// the preserved signature).
pub fn cl_precache_f<H: ClientHost>(host: &mut H, cl: &mut Client, argc: i32, arg2: Option<&str>) {
    cl_prep_sound(host, cl);
    cl_prep_video(host, cl);
    host.set_cvar_float("sv_cheats", precache_sv_cheats(argc, arg2));
    host.set_cheat_state_engine(false);
    host.write_stringcmd_engine(&format!("begin {}\n", host.precache_spawn_count()));
}

/// CL_Escape_f — REAL decision over trait UI calls (NextMovie via seam).
pub fn cl_escape_f<H: ClientHost>(host: &mut H, cls: &ClientStatic, credits_active: bool) {
    match escape_action(cls.key_dest, credits_active, cls.state) {
        EscapeAction::Nothing => {}
        EscapeAction::OpenMenu => host.ui_set_active_menu(true),
        EscapeAction::NextMovie => host.next_movie(),
    }
}

/// Host_ClientBegin — REAL: initialized+SV_Active guard, SendCommand
/// (stateful), PredictMovement seam.
pub fn host_client_begin<H: ClientHost>(host: &mut H, cls: &mut ClientStatic, userinfo_modified: &mut bool) {
    if !should_client_begin(cls.initialized, host.sv_active()) {
        return;
    }
    cl_send_command_state(host, cls, userinfo_modified);
    host.predict_movement();
}

/// Host_ClientFrame — REAL pipeline: time advance, menu globals seam, VGui,
/// (initialized) game frame + ReadPackets + VID + prep-if-active +
/// send/predict when no local server, screen update, (initialized)
/// audio/lights/cinematic, console, framecount++.
pub fn host_client_frame<H: ClientHost>(host: &mut H, cls: &mut ClientStatic, cl: &mut Client) {
    advance_client_time(cl, host.frametime());
    host.menu_frame_engine(host.realtime(), host.frametime(), cls.demoplayback, cls.demorecording);
    host.vgui_run_frame();
    if cls.initialized {
        host.game_frame_engine(host.frametime());
        cl_read_packets_state(host, cls, cl, host.update_backup());
        host.vid_check_changes();
        if cls.state == ConnState::Active {
            if !cl.video_prepped {
                cl_prep_video(host, cl);
            }
            if !cl.audio_prepped {
                cl_prep_sound(host, cl);
            }
        }
        if !host.sv_active() {
            // logic view has no userinfo cvar object; the mirrored
            // set_userinfo_modified seam carries the real reset.
            let mut modified = false;
            cl_send_command_state(host, cls, &mut modified);
            host.predict_movement();
        }
    }
    host.update_screen_engine();
    if cls.initialized {
        host.render_audio_engine();
        host.decay_lights_engine();
        host.run_cinematic_engine();
    }
    host.run_console_engine();
    cls.framecount += 1;
}

/// CL_Init — memset cls, dedicated early-out, Con/R/S/Touch init (engine
/// seam), CL_InitLocal registration, LoadProgs assumed by the seam; on
/// success path set initialized/maxclients/demo nums as in C.
pub fn cl_init<H: ClientHost>(host: &mut H, cls: &mut ClientStatic, cl: &mut Client) {
    *cls = ClientStatic::default();
    if host.is_dedicated() {
        return;
    }
    host.init_engine();
    init_local(host, cls);
    cls.initialized = true;
    // cls.keybind_changed = false in C (field omitted from the logic view)
    cl.maxclients = 1;
    cls.olddemonum = -1;
    cls.demonum = -1;
}

/// CL_Shutdown — REAL: log line, config write only when initialized and not
/// crashed, teardown chain (engine seam), initialized cleared at the end.
pub fn cl_shutdown<H: ClientHost>(host: &mut H, cls: &mut ClientStatic, host_crashed: bool) {
    host.msg("CL_Shutdown()\n");
    if cls.initialized && !host_crashed {
        host.write_gl_video_config_engine();
    }
    host.shutdown_engine();
    if cls.initialized {
        cls.initialized = false;
    }
}

// ===========================================================================
// RUNTIME INTEGRATION: RealClientHost — concrete ClientHost over sibling
// crates (w2_b043 cvar, w2_b039 cmd, w2_b045 filesystem, w2_b055 net_chan
// over a std::net::UdpSocket transport). Headless-capable: no window, no
// SDL, no GPU/audio; vid/ui/audio seams stay recorded-neutral (see SUMMARY
// RUNTIME section for the SDL / w0_b016 mismatch notes).
// ===========================================================================

use w2_b055::Transport as _;
use std::cell::Cell;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Parse `host[:port]` / `loopback[:port]` into the local [`NetAddr`] view.
/// Numeric IPv4 and `localhost` never touch DNS; other names go through
/// `ToSocketAddrs` (IPv4 result preferred — the local view is IPv4-only).
/// None on empty/bad input, mirroring NET_StringToAdr failure.
pub fn parse_net_address(s: &str) -> Option<NetAddr> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if s.eq_ignore_ascii_case("loopback") {
        return Some(NetAddr::loopback());
    }
    if let Some(rest) = s.strip_prefix("loopback:") {
        let port: u16 = rest.parse().ok()?;
        return Some(NetAddr { ty: NA_LOOPBACK, ip: [127, 0, 0, 1], port });
    }
    let (host, port) = match s.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && p.parse::<u16>().is_ok() => (h, p.parse().unwrap()),
        _ => (s, 0u16),
    };
    // Numeric/resolved 127.0.0.1 is NA_IP in C (NET_StringToAdr); only the
    // literal "loopback" pseudo-address is NA_LOOPBACK. NetAddr::is_local
    // still matches via the ip field.
    let mk = |ty: i32, ip: [u8; 4]| NetAddr { ty, ip, port };
    if host.eq_ignore_ascii_case("localhost") {
        return Some(mk(NA_IP, [127, 0, 0, 1]));
    }
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        let o = ip.octets();
        let ty = if o == [255, 255, 255, 255] { NA_BROADCAST } else { NA_IP };
        return Some(mk(ty, o));
    }
    let mut it = (host, port).to_socket_addrs().ok()?;
    let sa = it.find(|a| a.is_ipv4())?;
    if let SocketAddr::V4(v4) = sa {
        let o = v4.ip().octets();
        let ty = if v4.ip().is_broadcast() { NA_BROADCAST } else { NA_IP };
        return Some(mk(ty, o));
    }
    None
}

/// Local [`NetAddr`] -> w2_b055 `NetAdr` (kind/ip/port preserved).
pub fn netaddr_to_w055(adr: NetAddr) -> w2_b055::NetAdr {
    let kind = match adr.ty {
        NA_LOOPBACK => w2_b055::NetAdrType::Loopback,
        NA_BROADCAST => w2_b055::NetAdrType::Broadcast,
        NA_IP => w2_b055::NetAdrType::Ip,
        _ => {
            if adr.port != 0 || adr.ip != [0; 4] {
                w2_b055::NetAdrType::Ip
            } else {
                w2_b055::NetAdrType::Unused
            }
        }
    };
    w2_b055::NetAdr { kind, ip: adr.ip, ipx: [0; 10], port: adr.port }
}

/// w2_b055 `NetAdr` -> local [`NetAddr`]. IPX collapses to NA_IP with its
/// (zero) IPv4 field — IPX has no representation in the local view.
pub fn w055_to_netaddr(a: &w2_b055::NetAdr) -> NetAddr {
    match a.kind {
        w2_b055::NetAdrType::Loopback => NetAddr {
            ty: NA_LOOPBACK,
            ip: if a.ip == [0; 4] { [127, 0, 0, 1] } else { a.ip },
            port: a.port,
        },
        w2_b055::NetAdrType::Broadcast => NetAddr { ty: NA_BROADCAST, ip: a.ip, port: a.port },
        w2_b055::NetAdrType::Ip | w2_b055::NetAdrType::Ipx => {
            NetAddr { ty: NA_IP, ip: a.ip, port: a.port }
        }
        _ => NetAddr::default(),
    }
}

/// Local [`NetAddr`] -> UDP socket address. Zero IP means loopback
/// (NetAddr::loopback() carries 127.0.0.1; a zeroed ip with a port is
/// treated the same way rather than failing the send).
pub fn netaddr_to_socket_addr(adr: NetAddr) -> SocketAddr {
    let ip = if adr.ty == NA_LOOPBACK || adr.ip == [0; 4] {
        Ipv4Addr::LOCALHOST
    } else if adr.ty == NA_BROADCAST {
        Ipv4Addr::BROADCAST
    } else {
        Ipv4Addr::new(adr.ip[0], adr.ip[1], adr.ip[2], adr.ip[3])
    };
    SocketAddr::V4(SocketAddrV4::new(ip, adr.port))
}

/// UDP socket address -> local [`NetAddr`] (IPv6: only loopback maps,
/// everything else collapses to a zeroed NA_UNKNOWN — local view is v4).
pub fn socket_addr_to_netaddr(sa: SocketAddr) -> NetAddr {
    match sa {
        SocketAddr::V4(v4) => {
            // Real UDP datagrams carry NA_IP even from 127.0.0.1 (C
            // NET_GetPacket); NA_LOOPBACK is only the local pseudo-address.
            // This also keeps w2_b055 compare_adr (kind+ip+port) working.
            let ip = v4.ip();
            let ty = if ip.is_broadcast() { NA_BROADCAST } else { NA_IP };
            NetAddr { ty, ip: ip.octets(), port: v4.port() }
        }
        SocketAddr::V6(v6) if v6.ip().is_loopback() => {
            NetAddr { ty: NA_LOOPBACK, ip: [127, 0, 0, 1], port: v6.port() }
        }
        SocketAddr::V6(v6) => NetAddr { port: v6.port(), ..NetAddr::default() },
    }
}

/// w2_b055 [`Transport`](w2_b055::Transport) over a non-blocking
/// `std::net::UdpSocket`: real datagrams, WouldBlock reads as `None`.
pub struct UdpTransport {
    pub socket: UdpSocket,
    pub sent: u64,
    pub errors: u64,
    pub last_error: Option<String>,
}

impl UdpTransport {
    /// Ephemeral loopback socket (`127.0.0.1:0`), non-blocking + broadcast.
    pub fn bind_loopback() -> std::io::Result<Self> {
        let socket = UdpSocket::bind("127.0.0.1:0")?;
        socket.set_nonblocking(true)?;
        socket.set_broadcast(true)?;
        Ok(Self { socket, sent: 0, errors: 0, last_error: None })
    }
    pub fn with_socket(socket: UdpSocket) -> Self {
        let _ = socket.set_nonblocking(true);
        let _ = socket.set_broadcast(true);
        Self { socket, sent: 0, errors: 0, last_error: None }
    }
    pub fn local_addr(&self) -> SocketAddr {
        self.socket.local_addr().expect("bound UDP socket")
    }
}

impl w2_b055::Transport for UdpTransport {
    fn send_packet(&mut self, _sock: w2_b055::NetSrc, to: &w2_b055::NetAdr, data: &[u8]) {
        let dest = netaddr_to_socket_addr(w055_to_netaddr(to));
        match self.socket.send_to(data, dest) {
            Ok(_) => self.sent += 1,
            Err(e) => {
                self.errors += 1;
                self.last_error = Some(e.to_string());
            }
        }
    }
    fn recv_packet(&mut self, _sock: w2_b055::NetSrc) -> Option<(w2_b055::NetAdr, Vec<u8>)> {
        let mut buf = vec![0u8; 65535];
        match self.socket.recv_from(&mut buf) {
            Ok((n, from)) => {
                buf.truncate(n);
                Some((netaddr_to_w055(socket_addr_to_netaddr(from)), buf))
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => None,
            Err(e) => {
                self.errors += 1;
                self.last_error = Some(e.to_string());
                None
            }
        }
    }
}

/// w2_b043 ConsoleHost shim over owned fields: lets CvarSystem mutating
/// calls borrow `cmds`/`messages` while `cvars` itself is borrowed mutably
/// (disjoint-field borrows). `msg` lands in the host message log only;
/// cmd-system output stays owned by cmd execution (echo etc.).
struct CvarCmdShim<'a> {
    cmds: &'a mut w2_b039::CmdSystem,
    messages: &'a mut Vec<String>,
}

impl w2_b043::ConsoleHost for CvarCmdShim<'_> {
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

// ---- RUNTIME RENDER: GL frame path (w3_b003 RealGl + w3_b015 Renderer) ----
//
// Этот батч НЕ создаёт окно/контекст (это шов владельца окна, w2_b046):
// `RealClientHost::set_gl_enabled(true)` + `set_vid_size(w,h)` ставит
// владелец окна, когда текущий контекст уже есть. Без этого флага
// `update_screen_engine` не делает ни одного GL-вызова (headless-тесты).

/// Адаптер `w3_b026::FrameViewState` -> `w3_b026::ViewHost` (трейт у сиблинга
/// без поля-состояния; орфан-правило запрещает impl для чужого типа).
struct W3B026ViewStateShim<'a>(&'a w3_b026::FrameViewState);
impl w3_b026::ViewHost for W3B026ViewStateShim<'_> {
    fn frame_view_state(&self) -> w3_b026::FrameViewState {
        *self.0
    }
}

/// Текущий видео-режим для `vid_check_changes`: размер + fullscreen + vsync.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VidMode {
    pub width: i32,
    pub height: i32,
    pub fullscreen: bool,
    pub vsync: i32,
}

// GL- enum'ы, которых нет в w3_b003 (там есть GL_COLOR_BUFFER_BIT/GL_QUADS).
const GL_MODELVIEW_MATRIX: u32 = 0x1700;
const GL_PROJECTION_MATRIX: u32 = 0x1701;
const GL_DEPTH_BUFFER_BIT: u32 = 0x0100;

// Мини-подмножество libGL, отсутствующее в трейтах w3_b003/w3_b015.
// Остальные вызовы кадра идут через сиблингов (RealGl/RealGlHost).
#[link(name = "GL")]
extern "C" {
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glViewport(x: i32, y: i32, w: i32, h: i32);
    fn glOrtho(left: f64, right: f64, bottom: f64, top: f64, z_near: f64, z_far: f64);
    fn glDisable(cap: u32);
    fn glEnable(cap: u32);
    fn glReadPixels(x: i32, y: i32, width: i32, height: i32, format: u32, ty: u32, pixels: *mut std::ffi::c_void);
}

/// Concrete headless [`ClientHost`]: cvar/cmd/fs/net delegated to sibling
/// crates, clock from `Instant`, vid/ui/audio/demo seams recorded counters.
pub struct RealClientHost {
    pub cvars: w2_b043::CvarSystem,
    pub cmds: w2_b039::CmdSystem,
    pub fs: w2_b045::Filesystem,
    pub transport: UdpTransport,
    pub netchan: Option<w2_b055::NetChan>,
    /// Host-owned cls/cl for the legacy host-only seams
    /// (`*_engine` defaults that have no cls/cl parameters).
    pub own_cls: ClientStatic,
    pub own_cl: Client,
    pub messages: Vec<String>,
    pub game_folder_name: String,
    pub gamedir_path: PathBuf,
    pub remote_adr: Option<NetAddr>,
    pub master_adr: Option<NetAddr>,
    pub dedicated: bool,
    pub sv_active_flag: bool,
    pub server_running_flag: bool,
    pub userinfo_modified: bool,
    pub menu_active: bool,
    pub ui_menu_calls: u64,
    pub quit_requested: bool,
    pub host_error_message: Option<String>,
    pub app_version_string: String,
    pub build_number: i32,
    pub build_os_string: String,
    pub build_arch_string: String,
    pub id_md5_string: String,
    pub spawn_count_for_precache: i32,
    pub update_backup_value: i32,
    /// Last stringcmd staged via write_stringcmd_engine (insp. + tests).
    pub stringcmd_log: Vec<String>,
    /// Fallback staging when no NetChan exists yet: CLC_STRINGCMD bytes.
    pub staged_bytes: Vec<u8>,
    pub last_incoming_payload: Vec<u8>,
    pub last_incoming_from: Option<NetAddr>,
    pub last_process_outcome: Option<String>,
    pub received_packets: u64,
    pub sent_packets: u64,
    pub config_writes: u64,
    pub last_config_write_ok: bool,
    pub disconnect_messages: u64,
    pub connectionless_log: Vec<ConnectionlessKind>,
    pub init_engine_calls: u64,
    pub shutdown_engine_calls: u64,
    pub create_cmd_calls: u64,
    pub prep_sound_calls: u64,
    pub prep_video_calls: u64,
    pub clear_edicts_calls: u64,
    pub clear_state_calls: u64,
    pub stop_demo_calls: u64,
    pub stop_all_sounds_calls: u64,
    pub http_clear_calls: u64,
    pub startup_demo_calls: u64,
    pub next_movie_calls: u64,
    pub predict_calls: u64,
    pub third_person_calls: u64,
    pub menu_frame_calls: u64,
    pub vgui_calls: u64,
    pub game_frame_calls: u64,
    pub vid_check_calls: u64,
    pub screen_update_calls: u64,
    pub audio_render_calls: u64,
    pub decay_lights_calls: u64,
    pub cinematic_calls: u64,
    pub console_calls: u64,
    pub gl_video_config_calls: u64,
    /// RUNTIME RENDER: реальный GL-бэкенд (w3_b003) и рендерер gl_rmain (w3_b015).
    pub gl: w3_b003::RealGl,
    pub render_host: w3_b015::RealGlHost,
    /// Лениво создаётся при первом нарисованном кадре (EngineConfig из viewport).
    pub renderer: Option<w3_b015::Renderer>,
    /// Владелец окна ставит true, когда внешний GL-контекст стал текущим.
    /// false (дефолт) = `update_screen_engine` не вызывает GL вообще.
    pub gl_enabled: bool,
    /// Кадры, реально прошедшие clear+quad без GL-ошибки.
    pub gl_frames_drawn: u64,
    /// Последний ненулевой glGetError кадра (0 = ошибок не было/не рисовали).
    pub gl_last_error: u32,
    /// STATE SYNC FIX: причина пропуска последнего `update_screen_engine`:
    /// `Some("not_initialized")` — `own_cls.initialized == false`;
    /// `Some("gl_disabled")` — initialized, но `gl_enabled == false`;
    /// `None` — gate пройден и `draw_gl_frame` вызвана (или вызовов ещё не было).
    pub render_skip_reason: Option<&'static str>,
    /// Размер окна от владельца (0 = не задано -> cvars -> 640x480).
    pub vid_width: i32,
    pub vid_height: i32,
    /// Последний зафиксированный `vid_check_changes` режим.
    pub stored_vid_mode: Option<VidMode>,
    pub vid_mode_changes: u64,
    // ---- RUNTIME RENDER WORLD (w3_b020/w3_b026) ----------------------------
    /// Загруженная миром модель в типе gl_rsurf (w3_b020). Ставится
    /// `set_world_model` напрямую либо `load_world_model` (BSP на диске ->
    /// w2_b054::BrushModel -> `brush_to_render_model`, секция RUNTIME WORLD
    /// MODEL в хвосте файла). None = мира нет, кадр идёт прежним
    /// clear+quad путём.
    pub world_model: Option<w3_b020::Model>,
    /// Цепочки поверхностей мира (texture/lightmap/sky), заполняются
    /// обходом `draw_world_walk`, если модель есть.
    pub surface_chains: w3_b020::SurfaceChains,
    /// Сгенерированный VBO мира (generate_vbo), None — не генерировался.
    pub world_vbo: Option<w3_b020::VboState>,
    /// Текстуры световых карт (индексы GL-текстур берутся из модели).
    pub lightmap_textures: w3_b020::LightmapTextures,
    /// WORLD VIS FIX: аллокатор состояния световых карт для
    /// `w3_b020::gl_build_lightmaps` (`gllightmapstate_t`). Инициализируется
    /// `Default` на хосте, сбрасывается в `set_world_model`.
    pub lightmap_state: w3_b020::LightmapState,
    /// WORLD VIS FIX: световые карты текущей мировой модели уже строились
    /// (или модель без lightdata — попытка больше не нужна). Сброс — в
    /// `set_world_model` при каждой новой модели.
    world_lightmaps_built: bool,
    /// Backend поверхностей (w3_b020 RealGl: настоящий FFI в контекст).
    pub surf_gl: w3_b020::RealGl,
    /// Состояние вида кадра для w3_b026 ViewHost (cl_view): origin/angles
    /// от клиентской DLL в C сюда не приходят — поле ставит хозяин/тест.
    pub view_state: w3_b026::FrameViewState,
    /// MAIN MENU: главное меню (w3_b127 MainMenu); None = ещё не построено.
    pub main_menu: Option<w3_b127::main_menu::MainMenu>,
    /// MAIN MENU: защёлки клавиш (ESC/Enter — edge-trigger).
    menu_esc_latched: bool,
    menu_enter_latched: bool,
    /// MAIN MENU PIC: GL-имена по id MenuPicBackend (переживают кадры).
    pub menu_gl_textures: std::collections::HashMap<i32, u32>,
    pub menu_gl_next: i32,
    /// MAIN MENU PIC: текущий pic_set id (для pic_draw бинда).
    pub menu_pic_current: i32,
    /// Последний посчитанный refdef (w3_b026 compute_frame_view_from_host).
    pub last_refdef: Option<w3_b026::FrameRefDef>,
    /// Кадры, где реально рисовался мир (путь с моделью, без GL-ошибки).
    pub world_frames_drawn: u64,
    /// Кадры, где модель была но prep/рисование мира вернуло Err (фолбэк).
    pub world_draw_errors: u64,
    /// Число сгенерированных VBO мира (generate_vbo успехов).
    pub world_vbo_generations: u64,
    /// Последняя ошибка мира строкой (RsurfError), None — ошибок не было.
    pub world_last_error: Option<String>,
    /// SKYBOX: GL-номера 6 сторон неба в storage-порядке w3_b025
    /// [rt,bk,lf,ft,up,dn]; [0;6] = небо не загружено (draw пропускается).
    pub sky_textures: [i32; 6],
    /// SKYBOX: имя неба текущей карты (из worldspawn "skyname"), пусто = нет.
    pub sky_name: String,
    /// SKYBOX: загрузка 6 сторон уже пробовалась для текущей карты
    /// (guard от повторных read/upload каждый кадр при провале).
    sky_tried: bool,
    // ---- PLAYER PHYSICS (w2_b074 player_step, BSP hull1 world) ----
    /// Hull-мир игрока (BspHullWorld собран из BrushModel при загрузке).
    pub player_world: Option<w2_b074::BspHullWorld>,
    /// Состояние игрока (origin = центр халла).
    pub player_state: w2_b074::PlayerState,
    /// Клавиши (engine keynums из SDL-перевода) — ставит инпут-шов хоста
    /// (W2-B046 pump), W2-B019 только читает на шаге.
    pub keys_down: std::collections::HashSet<i32>,
    /// Накопленная дельта мыши (пиксели) за кадр — ставит инпут-шов.
    pub mouse_dx: i32,
    pub mouse_dy: i32,
    /// Время прошлого шага физики (для msec).
    last_phys_time: f64,
    // ---- ENTITY RENDER (w3_b023 studio, тестовая модель у спавна) ----
    /// Студийный рендерер + бэкенд (lazy init в первом кадре с моделью).
    pub studio_renderer: Option<w3_b023::StudioRenderer>,
    pub studio_gl: w3_b023::RealStudioGl,
    /// Загруженная тестовая студийная модель (player/gsg9) и её HG-текстуры.
    pub test_model: Option<w3_b023::StudioHeader>,
    /// Попытка загрузки тестовой модели уже делалась (guard на кадр).
    test_model_tried: bool,
    // ---- SOUND (w3_b030 SoundEngine поверх SoundBackendCore) ----
    /// Звуковой движок клиента; lazy init в render_audio_engine.
    /// По умолчанию NullSink (тихо); SDL — только XASH_RUST_SDL_SOUND=1.
    pub sound: Option<w3_b030::SoundEngine<w3_b030::SoundBackendCore<w3_b030::NullSink>>>,
    /// SDL-вариант (реальный вывод; создаётся только по env-флагу).
    pub sound_sdl: Option<w3_b030::SoundEngine<w3_b030::RealSoundBackend>>,
    /// Звук уже инициализировался (init() один раз на хост).
    sound_init_done: bool,
    // ---- CL_GAME / VIEWMODEL (w2_b018 ClGame + HudState) ----
    /// Игровое состояние клиента (HUD/viewent/weaponseq).
    pub cl_game: w2_b018::ClGame,
    // LIVE CLIENT DLL bodies (install_live_client_engfuncs): слоты
    // cl_enginefunc_t поверх этого хоста (thread-local указатель, как
    // SpawnState в W2-B069). Хэндлы SPR_Load: (numframes, width, height)
    // из заголовка .spr (per-frame размеры — следующим чанком с GL).
    pub client_spr_handles: Vec<(i32, i32, i32)>,
    pub client_cvar_slots: Vec<ClientCvarSlot>,
    pub client_commands: Vec<(String, usize)>,
    pub client_user_msgs: Vec<(String, usize)>,
    pub client_events: Vec<(String, usize)>,
    pub client_cmd_log: Vec<String>,
    pub client_game_dir_cstr: std::ffi::CString,
    pub client_level_cstr: std::ffi::CString,
    pub client_rng_state: u64,
    // LIVE PMOVE: hull0/hull1 миры (BspHullWorld из BrushModel при
    // загрузке мира, как player_world W2-B074) + scratch для PM-трейсов.
    pub client_hull0: Option<w2_b074::BspHullWorld>,
    pub client_hull1: Option<w2_b074::BspHullWorld>,
    pub client_pm_trace_scratch: w2_b018::PmtraceFfi,
    pub client_pm_steps: u64,
    /// Загруженная viewmodel текущего оружия (v_ak47 по умолчанию).
    pub viewmodel: Option<w2_b018::LoadedViewModel>,
    /// Попытка загрузки viewmodel уже делалась (guard на кадр).
    viewmodel_tried: bool,
    /// Диагностика серого кадра: сколько поверхностей зачейнилось обходом
    /// в последнем кадре мира (texture_chained) и сколько листьев посещено.
    pub world_last_chained: usize,
    pub world_last_leafs: usize,
    pub disconnect_engine_calls: u64,
    pub clear_netchan_calls: u64,
    pub write_packet_calls: u64,
    pub masters_attempts: u64,
    pub commands_register_failed: u64,
    started: Instant,
    last_frame_time: Cell<f64>,
    realtime_override: Option<f64>,
    frametime_override: Option<f64>,
    /// WORLD LOAD FS FIX: `ensure_world_game_dirs` уже отработал на этом
    /// хосте (повторный вызов `load_world_model` не сканирует корни и не
    /// регистрирует дубли). Сброс — в `change_game_engine` при `reset`.
    world_fs_ready: bool,
}

impl RealClientHost {
    /// Bind an ephemeral loopback UDP transport and open `gamedir` in the
    /// filesystem (directory created if missing, game directory added).
    pub fn new(gamedir: impl AsRef<Path>) -> std::io::Result<Self> {
        let transport = UdpTransport::bind_loopback()?;
        let mut h = Self::with_transport(gamedir, transport)?;
        h.arm_client_host_ptr();
        Ok(h)
    }

    /// Вооружить thread-local указатель на этот хост ДО загрузки клиентской
    /// DLL: `Initialize` органической client.dll уже внутри себя зовёт
    /// `Game_HookEvents` (слоты на стабах копии ещё не патчены — телам
    /// нужен только указатель на хост).
    pub fn arm_client_host_ptr(&mut self) {
        CLIENT_HOST_RAW.with(|c| c.set(self as *mut Self));
        self.client_game_dir_cstr =
            std::ffi::CString::new(self.game_folder_name.as_str()).unwrap_or_default();
    }

    pub fn with_transport(gamedir: impl AsRef<Path>, transport: UdpTransport) -> std::io::Result<Self> {
        let gamedir = gamedir.as_ref().to_path_buf();
        std::fs::create_dir_all(&gamedir)?;
        let basedir = gamedir
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| ".".to_string());
        let mut fs = w2_b045::Filesystem::with_basedir(&basedir);
        let dir_slash = format!("{}/", gamedir.to_string_lossy().trim_end_matches('/'));
        fs.add_game_directory(&dir_slash, w2_b045::FS_GAMEDIR_PATH);
        let game_folder_name = gamedir
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| dir_slash.clone());
        Ok(Self {
            cvars: w2_b043::CvarSystem::new(),
            cmds: w2_b039::CmdSystem::new(),
            fs,
            transport,
            netchan: None,
            own_cls: ClientStatic::default(),
            own_cl: Client::default(),
            messages: Vec::new(),
            game_folder_name,
            gamedir_path: gamedir,
            remote_adr: None,
            master_adr: None,
            dedicated: false,
            sv_active_flag: false,
            server_running_flag: false,
            userinfo_modified: false,
            menu_active: false,
            ui_menu_calls: 0,
            quit_requested: false,
            host_error_message: None,
            app_version_string: format!("xash3d-rs {}", env!("CARGO_PKG_VERSION")),
            build_number: 0,
            build_os_string: std::env::consts::OS.to_string(),
            build_arch_string: std::env::consts::ARCH.to_string(),
            id_md5_string: String::new(),
            spawn_count_for_precache: 0,
            update_backup_value: SINGLEPLAYER_BACKUP as i32,
            stringcmd_log: Vec::new(),
            staged_bytes: Vec::new(),
            last_incoming_payload: Vec::new(),
            last_incoming_from: None,
            last_process_outcome: None,
            received_packets: 0,
            sent_packets: 0,
            config_writes: 0,
            last_config_write_ok: false,
            disconnect_messages: 0,
            connectionless_log: Vec::new(),
            init_engine_calls: 0,
            shutdown_engine_calls: 0,
            create_cmd_calls: 0,
            prep_sound_calls: 0,
            prep_video_calls: 0,
            clear_edicts_calls: 0,
            clear_state_calls: 0,
            stop_demo_calls: 0,
            stop_all_sounds_calls: 0,
            http_clear_calls: 0,
            startup_demo_calls: 0,
            next_movie_calls: 0,
            predict_calls: 0,
            third_person_calls: 0,
            menu_frame_calls: 0,
            vgui_calls: 0,
            game_frame_calls: 0,
            vid_check_calls: 0,
            screen_update_calls: 0,
            audio_render_calls: 0,
            decay_lights_calls: 0,
            cinematic_calls: 0,
            console_calls: 0,
            gl_video_config_calls: 0,
            gl: w3_b003::RealGl::new(),
            render_host: w3_b015::RealGlHost::new(),
            renderer: None,
            gl_enabled: false,
            gl_frames_drawn: 0,
            gl_last_error: 0,
            render_skip_reason: None,
            vid_width: 0,
            vid_height: 0,
            stored_vid_mode: None,
            vid_mode_changes: 0,
            world_model: None,
            surface_chains: w3_b020::SurfaceChains::default(),
            world_vbo: None,
            lightmap_textures: w3_b020::LightmapTextures::default(),
            lightmap_state: w3_b020::LightmapState::default(),
            world_lightmaps_built: false,
            surf_gl: w3_b020::RealGl::new(),
            view_state: w3_b026::FrameViewState::default(),
            main_menu: None,
            menu_esc_latched: false,
            menu_gl_textures: std::collections::HashMap::new(),
            menu_gl_next: 1,
            menu_pic_current: 0,
            menu_enter_latched: false,
            last_refdef: None,
            world_frames_drawn: 0,
            world_draw_errors: 0,
            world_vbo_generations: 0,
            world_last_error: None,
            world_last_chained: 0,
            world_last_leafs: 0,
            sky_textures: [0; 6],
            sky_name: String::new(),
            sky_tried: false,
            player_world: None,
            player_state: w2_b074::PlayerState::default(),
            keys_down: std::collections::HashSet::new(),
            mouse_dx: 0,
            mouse_dy: 0,
            last_phys_time: 0.0,
            studio_renderer: None,
            studio_gl: w3_b023::RealStudioGl::new(),
            test_model: None,
            test_model_tried: false,
            sound: None,
            sound_sdl: None,
            sound_init_done: false,
            cl_game: w2_b018::ClGame::default(),
            client_spr_handles: Vec::new(),
            client_cvar_slots: Vec::new(),
            client_commands: Vec::new(),
            client_user_msgs: Vec::new(),
            client_events: Vec::new(),
            client_cmd_log: Vec::new(),
            client_game_dir_cstr: std::ffi::CString::new("cstrike").expect("static"),
            client_level_cstr: std::ffi::CString::new("").expect("static"),
            client_rng_state: 0x9E3779B97F4A7C15,
            client_hull0: None,
            client_hull1: None,
            client_pm_trace_scratch: w2_b018::PmtraceFfi::default(),
            client_pm_steps: 0,
            viewmodel: None,
            viewmodel_tried: false,
            disconnect_engine_calls: 0,
            clear_netchan_calls: 0,
            write_packet_calls: 0,
            masters_attempts: 0,
            commands_register_failed: 0,
            started: Instant::now(),
            last_frame_time: Cell::new(0.0),
            realtime_override: None,
            frametime_override: None,
            world_fs_ready: false,
        })
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.transport.local_addr()
    }
    pub fn set_realtime_override(&mut self, v: Option<f64>) {
        self.realtime_override = v;
    }
    pub fn set_frametime_override(&mut self, v: Option<f64>) {
        self.frametime_override = v;
    }
    pub fn set_master_adr(&mut self, adr: Option<NetAddr>) {
        self.master_adr = adr;
    }
    // -- RUNTIME RENDER: window-owner seams ---------------------------------
    /// Владелец внешнего окна: true = GL-контекст сейчас текущий, можно рисовать.
    pub fn set_gl_enabled(&mut self, on: bool) {
        self.gl_enabled = on;
    }
    // -- STATE SYNC FIX: внешний cls/cl (W2-B046 host) -> own_cls/own_cl --
    /// Скопировать ВНЕШНИЙ `cls` в `own_cls` целиком (wholesale clone;
    /// прежний `own_cls` заменяется). Звать всякий раз, когда host-side
    /// `cls` изменился — минимум после `cl_init(host, cls, cl)` и каждый
    /// кадр перед `update_screen_engine()`: трейтовый
    /// `update_screen_engine(&mut self)` параметра `cls` не имеет и смотрит
    /// только `own_cls`, а `cl_init` ставит `initialized=true` на ПЕРЕДАННЫЙ
    /// ему external `cls`, не на `own_cls` хоста (без sync — вечный
    /// black screen: swap есть, GL нет).
    pub fn sync_external_cls(&mut self, cls: &ClientStatic) {
        self.own_cls = cls.clone();
    }
    /// То же для `cl`: скопировать внешний `cl` в `own_cl` целиком.
    /// Нужен всем путям, читающим `own_cl` (scr_fov/refdef в
    /// `compute_frame_refdef`, framecount мира, is_local_client и т.п.).
    pub fn sync_external_cl(&mut self, cl: &Client) {
        self.own_cl = cl.clone();
    }
    /// Владелец окна: актуальный размер окна в пикселях (<=0 = сброс в cvar/дефолт).
    pub fn set_vid_size(&mut self, width: i32, height: i32) {
        self.vid_width = width;
        self.vid_height = height;
    }
    /// Эффективный viewport: поле окна -> cvars vid_width/vid_height (если
    /// зарегистрированы) -> 640x480. В ClientHost scr_width/height швов нет,
    /// в cls/cl полей размера тоже нет — поэтому источник именно этот.
    pub fn effective_vid_size(&self) -> (i32, i32) {
        if self.vid_width > 0 && self.vid_height > 0 {
            return (self.vid_width, self.vid_height);
        }
        let w = self.cvars.variable_integer("vid_width");
        let h = self.cvars.variable_integer("vid_height");
        if w > 0 && h > 0 {
            (w, h)
        } else {
            (640, 480)
        }
    }
    /// Режим для VID_CheckChanges: размер + cvars vid_fullscreen/gl_vsync
    /// (отсутствуют = false/0; в C это convar_t*, здесь cvar-реестр хоста).
    pub fn current_vid_mode(&self) -> VidMode {
        let (width, height) = self.effective_vid_size();
        VidMode {
            width,
            height,
            fullscreen: self.cvars.variable_integer("vid_fullscreen") != 0,
            vsync: self.cvars.variable_integer("gl_vsync"),
        }
    }
    /// Тинт квада кадра: cvars gl_quad_r/g/b, если зарегистрированы, иначе
    /// белый (1,1,1). Значения клампятся в 0..1.
    pub fn quad_tint(&self) -> [f32; 4] {
        let comp = |name: &str| {
            self.cvars
                .find(name)
                .map(|c| c.value.clamp(0.0, 1.0))
                .unwrap_or(1.0)
        };
        [comp("gl_quad_r"), comp("gl_quad_g"), comp("gl_quad_b"), 1.0]
    }
    // -- RUNTIME RENDER WORLD: view setup (w3_b026 cl_view) -----------------
    /// Посчитать refdef кадра через w3_b026 (`V_SetupRefDef`): viewport по
    /// viewsize/sb_lines, fov = bound(10, scr_fov, 150) -> V_CalcFov,
    /// vieworg = origin+view_ofs, angles += punchangle. Чистый расчёт без
    /// GL — годится и для headless-тестов.
    /// PLAYER PHYSICS: один шаг игрока на кадр по реальному времени.
    /// Инпут: ключи в `keys_down` (engine keynums: 'w','a','s','d',
    /// стрелки, space — шов ставит W2-B046), мышь в mouse_dx/dy.
    /// Результат пишется в player_state + view_state (origin/angles/
    /// view_ofs) — compute_frame_refdef подхватит. Без мира — no-op.
    pub fn step_player(&mut self) {
        let now = self.realtime_now();
        let dt = if self.last_phys_time > 0.0 { (now - self.last_phys_time) as f32 } else { 0.016 };
        self.last_phys_time = now;
        // Мышь: yaw/pitch (кламп pitch [-89,89]), сброс дельты.
        let sens = 0.12f32;
        self.view_state.angles[1] += self.mouse_dx as f32 * sens;
        self.view_state.angles[0] = (self.view_state.angles[0] - self.mouse_dy as f32 * sens)
            .clamp(-89.0, 89.0);
        self.mouse_dx = 0;
        self.mouse_dy = 0;
        let Some(world) = self.player_world.as_ref() else {
            if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                eprintln!("[physcheck] no player_world");
            }
            return;
        };
        let held = |k: i32| self.keys_down.contains(&k);
        // Engine keynums (keydefs/C): стрелки = K_UPARROW 200 etc, space=32.
        let fwd = (held('w' as i32) || held(200)) as i32 - (held('s' as i32) || held(201)) as i32;
        let side = (held('a' as i32) || held(202)) as i32 - (held('d' as i32) || held(203)) as i32;
        let jump = held(' ' as i32);
        let msec = (dt * 1000.0).clamp(0.0, 50.0) as u16;
        let input = w2_b074::PlayerMoveInput {
            forwardmove: (fwd * 320) as f32,
            sidemove: (side * 320) as f32,
            upmove: 0.0,
            buttons: if jump { 1 << 2 } else { 0 }, // IN_JUMP
            viewangles: self.view_state.angles,
            msec,
        };
        let cfg = w2_b074::PlayerStepConfig::default();
        let r = w2_b074::player_step(&self.player_state, &input, world, &cfg);
        self.player_state.origin = r.origin;
        self.player_state.velocity = r.velocity;
        self.player_state.onground = r.onground;
        self.player_state.ducked = r.ducked;
        self.player_state.view_ofs = r.view_ofs;
        self.view_state.origin = r.origin;
        self.view_state.velocity = r.velocity;
        self.view_state.view_ofs = r.view_ofs;
        if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
            eprintln!(
                "[physcheck] dt={:.3} msec={} origin={:?} vel={:?} ong={}",
                dt, msec, r.origin, r.velocity, r.onground
            );
        }
    }

    /// ENTITY TEST: один раз — тестовая студийная модель игрока
    /// (models/player/gsg9/gsg9.mdl) парсится, её встроенные текстуры
    /// (палитровые пиксели в texdataindex) аплодятся на studio_gl и
    /// index каждой StudioTexture переписывается GL-id'ом (как C
    /// R_StudioLoadTextures). Файл ищется через FS хоста, fallback —
    /// прямой read по world_game_dir_candidates.
    /// ВАЖНО: зовётся только из draw_test_entity (первый GL-кадр) —
    /// до открытия окна GL-контекста нет, gen даёт мусорные id.
    fn ensure_test_model(&mut self) {
        if self.test_model_tried {
            return;
        }
        self.test_model_tried = true;
        let rel = "models/player/gsg9/gsg9.mdl";
        let mut bytes = match self.fs.load_file_with_size(rel, false) {
            Some((mut b, size)) => {
                b.truncate(size.max(0) as usize);
                b
            }
            None => Vec::new(),
        };
        if bytes.is_empty() {
            for cand in self.world_game_dir_candidates() {
                if let Ok(b) = std::fs::read(cand.join(rel)) {
                    bytes = b;
                    break;
                }
            }
        }
        if bytes.is_empty() {
            if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                eprintln!("[entcheck] test model not found: {}", rel);
            }
            return;
        }
        let mut header = match w3_b023::parse_studio_model(&bytes) {
            Ok(h) => h,
            Err(e) => {
                if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                    eprintln!("[entcheck] parse failed: {}", e);
                }
                return;
            }
        };
        // Текстуры: texdataindex -> miptex-стиль блоки как в C Image_SetMDLPointer:
        // width/height из StudioTexture, палитра 256*3 в конце всех mip-уровней.
        let base = header.texturedataindex;
        let raw = &bytes;
        for tex in header.textures.iter_mut() {
            let (w, h) = (tex.width.max(0) as usize, tex.height.max(0) as usize);
            if w == 0 || h == 0 {
                continue;
            }
            // Image_LoadMDL (C): пиксели сразу за mstudiotexture_t (80 байт)
            // по абсолютному index, палитра — fin+pixels. Заголовка miptex нет.
            let entry = tex.index.max(0) as usize;
            let _ = base;
            let pix_at = entry + 80;
            let npix = w * h;
            let pal_at = pix_at + npix;
            let pal = raw.get(pal_at..pal_at + 768);
            let Some(pixels) = raw.get(pix_at..pix_at + npix) else { continue };
            let mut rgba = Vec::with_capacity(npix * 4);
            for &idx in pixels {
                let (r, g, b) = match pal {
                    Some(p) => (p[idx as usize * 3], p[idx as usize * 3 + 1], p[idx as usize * 3 + 2]),
                    None => (idx, idx, idx),
                };
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
            // Аплоад мимо трейта load_texture (тот ест TGA): gen/bind/params/image.
            let id = upload_rgba_texture(&mut self.studio_gl, w as i32, h as i32, &rgba);
            if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                eprintln!(
                    "[entcheck] tex {}x{} {} -> id={} glerr={}",
                    w,
                    h,
                    tex.name,
                    id,
                    self.studio_gl.get_error()
                );
            }
            if id > 0 {
                tex.index = id;
            }
        }
        if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
            eprintln!(
                "[entcheck] test model loaded: bodyparts={} textures={} glerr={} texidx={:?}",
                header.bodyparts.len(),
                header.textures.len(),
                self.studio_gl.get_error(),
                header.textures.iter().map(|t| t.index).collect::<Vec<_>>()
            );
        }
        self.test_model = Some(header);
    }

    /// ENTITY TEST: нарисовать тестового бота рядом со спавном (origin
    /// игрока + forward*128), лицом к камере (yaw = angles игрока+180).
    /// Вызывается в кадре после мира. Нет модели — no-op.
    fn draw_test_entity(&mut self, rd: &w3_b026::FrameRefDef) {
        self.ensure_test_model();
        let Some(header) = self.test_model.as_ref() else { return };
        let yaw = rd.angles[1];
        let (fwd, _, _) = w3_b015::angle_vectors([0.0, yaw, 0.0]);
        let origin = [
            self.player_state.origin[0] + fwd[0] * 128.0,
            self.player_state.origin[1] + fwd[1] * 128.0,
            self.player_state.origin[2] - 36.0,
        ];
        let mut ent = w3_b023::EntityLite {
            origin,
            angles: [0.0, yaw + 180.0, 0.0],
            ..Default::default()
        };
        ent.prevorigin = origin;
        ent.prevangles = ent.angles;
        if self.studio_renderer.is_none() {
            let mut r = w3_b023::StudioRenderer::default();
            r.studio_init(640, 480, 90.0);
            self.studio_renderer = Some(r);
        }
        let renderer = self.studio_renderer.as_mut().expect("just set");
        renderer.on_set_header();
        renderer.set_chrome_origin(&rd.vieworg);
        let mut rng = w3_b023::MinRandom;
        let n = w3_b023::draw_studio_entity(
            renderer,
            header,
            &mut ent,
            &mut self.studio_gl,
            rd.realtime as f32,
            false,
            &mut rng,
        );
        if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
            eprintln!("[entcheck] studio polys={} glerr={}", n, self.studio_gl.get_error());
        }
    }

    /// VIEWMODEL: лениво загрузить v_ak47.mdl (как тестовую модель:
    /// текстуры из встроенной палитры — тот же upload-путь MDL-текстур).
    fn ensure_viewmodel(&mut self) {
        if self.viewmodel_tried {
            return;
        }
        self.viewmodel_tried = true;
        let rel = "models/v_ak47.mdl";
        let mut bytes = match self.fs.load_file_with_size(rel, false) {
            Some((mut b, size)) => {
                b.truncate(size.max(0) as usize);
                b
            }
            None => Vec::new(),
        };
        if bytes.is_empty() {
            for cand in self.world_game_dir_candidates() {
                if let Ok(b) = std::fs::read(cand.join(rel)) {
                    bytes = b;
                    break;
                }
            }
        }
        if bytes.is_empty() {
            if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                eprintln!("[vmcheck] viewmodel not found: {}", rel);
            }
            return;
        }
        let mut header = match w3_b023::parse_studio_model(&bytes) {
            Ok(h) => h,
            Err(e) => {
                if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                    eprintln!("[vmcheck] parse failed: {}", e);
                }
                return;
            }
        };
        for tex in header.textures.iter_mut() {
            let (w, h) = (tex.width.max(0) as usize, tex.height.max(0) as usize);
            if w == 0 || h == 0 {
                continue;
            }
            let entry = tex.index.max(0) as usize;
            let pix_at = entry + 80;
            let npix = w * h;
            let pal_at = pix_at + npix;
            let pal = bytes.get(pal_at..pal_at + 768);
            let Some(pixels) = bytes.get(pix_at..pix_at + npix) else { continue };
            let mut rgba = Vec::with_capacity(npix * 4);
            for &idx in pixels {
                let (r, g, b) = match pal {
                    Some(p) => (p[idx as usize * 3], p[idx as usize * 3 + 1], p[idx as usize * 3 + 2]),
                    None => (idx, idx, idx),
                };
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
            let id = upload_rgba_texture(&mut self.studio_gl, w as i32, h as i32, &rgba);
            if id > 0 {
                tex.index = id;
            }
        }
        self.viewmodel = Some(w2_b018::LoadedViewModel {
            path: rel.to_string(),
            header,
        });
        self.cl_game.set_hud_weapon("ak47", 1, 0);
    }

    /// VIEWMODEL: нарисовать оружие в руках (C R_DrawViewModel): origin/
    /// angles камеры, гейты W2-B018 (health>0, first-person, cfg).
    /// Вызывается в кадре после мира; нет модели — no-op.
    fn draw_viewmodel(&mut self, rd: &w3_b026::FrameRefDef) {
        self.ensure_viewmodel();
        if self.viewmodel.is_none() {
            return;
        }
        // Гейты как в C: thirdperson=false, cfg r_drawviewmodel по cvar.
        let cfg_on = self.cvars.variable_integer("r_drawviewmodel") != 0
            || self.cvars.find("r_drawviewmodel").is_none();
        self.cl_game.refdef_viewentity = self.cl_game.playernum + 1;
        if !self.cl_game.viewmodel_visible(true, cfg_on) {
            return;
        }
        // WEAPON ATTACK: ЛКМ (mouse1 -> IN_ATTACK edge в W2-B018) перед
        // setup_viewent_frame — fire/idle seq по заголовку модели.
        // Env XASH_RUST_AUTOFIRE=1 — авто-огонь для headless-проверки.
        let lmb = self.keys_down.contains(&242) || self.keys_down.contains(&241);
        let autofire = std::env::var_os("XASH_RUST_AUTOFIRE").is_some();
        let buttons = if lmb || autofire {
            w2_b018::IN_ATTACK
        } else {
            0
        };
        let hdr = &self.viewmodel.as_ref().expect("checked above").header;
        let ev = self.cl_game.weapon_attack_frame(buttons, Some(hdr));
        if std::env::var_os("XASH_RUST_PIXELCHECK").is_some()
            && !matches!(ev, w2_b018::WeaponAttackEvent::Idle)
        {
            eprintln!("[vmcheck] attack {:?}", ev);
        }
        self.cl_game.clear_muzzleflash();
        let ent = self
            .cl_game
            .setup_viewent_frame(rd.vieworg, rd.angles);
        let mut lite = w2_b018::ClGame::viewent_to_entity_lite(&ent);
        if self.studio_renderer.is_none() {
            let mut r = w3_b023::StudioRenderer::default();
            r.studio_init(640, 480, 90.0);
            self.studio_renderer = Some(r);
        }
        let renderer = self.studio_renderer.as_mut().expect("just set");
        renderer.on_set_header();
        renderer.set_chrome_origin(&rd.vieworg);
        let header = &self.viewmodel.as_ref().expect("checked above").header;
        let mut rng = w3_b023::MinRandom;
        let n = w3_b023::draw_studio_entity(
            renderer,
            header,
            &mut lite,
            &mut self.studio_gl,
            rd.realtime as f32,
            false,
            &mut rng,
        );
        if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
            eprintln!("[vmcheck] viewmodel polys={} glerr={}", n, self.studio_gl.get_error());
        }
    }

    /// MAIN MENU: лениво построить главное меню (C: при старте меню активно).
    pub fn ensure_main_menu(&mut self) {
        if self.main_menu.is_some() {
            return;
        }
        let gi = w3_b127::GameInfo {
            gamefolder: self.game_folder_name.clone(),
            gamemode: 0,
            ..Default::default()
        };
        let (w, h) = self.effective_vid_size();
        let inited = self.own_cls.initialized;
        let mut eng = MenuBackendShim { host: self };
        let mut menu = w3_b127::main_menu::MainMenu::new(&gi, &mut eng);
        menu.vid_init(&mut eng, inited, w as f32, h as f32, 1.0, 1.0);
        self.main_menu = Some(menu);
        self.menu_active = true;
    }

    /// MAIN MENU: клавиши меню из keys_down хоста (ESC=27 — переключить,
    /// Enter=13/Enter keypad — активировать подсвеченный, стрелки 200/201 —
    /// навигация). Клик мыши пока не подсоединён (mouse_up интегратора).
    fn step_menu_input(&mut self) {
        let esc_down = self.keys_down.contains(&27);
        if esc_down && !self.menu_esc_latched {
            self.menu_esc_latched = true;
            if self.menu_active {
                // Закрыть меню (C: MenuKey ESC в игре -> закрыть).
                if let Some(mut menu) = self.main_menu.take() {
                    // key_down сам решает: в игре close, вне — QuitDialog.
                    let mut eng = MenuBackendShim { host: self };
                    let _handled = menu.key_down(&mut eng, 27);
                    self.main_menu = Some(menu);
                }
            } else {
                self.menu_active = true;
            }
        } else if !esc_down {
            self.menu_esc_latched = false;
        }
        if !self.menu_active {
            return;
        }
        // Enter: активировать первый видимый не-grayed пункт (навигация
        // стрелками — следующий проход; Enter позиции 0 как минимум).
        if self.keys_down.contains(&13) && !self.menu_enter_latched {
            self.menu_enter_latched = true;
            let first = self
                .main_menu
                .as_ref()
                .and_then(|m| m.items.iter().find(|e| e.visible && !e.grayed).map(|e| e.kind));
            if let (Some(mut menu), Some(kind)) = (self.main_menu.take(), first) {
                let mut eng = MenuBackendShim { host: self };
                let _action = menu.activate(&mut eng, kind);
                self.main_menu = Some(menu);
            }
        } else if !self.keys_down.contains(&13) {
            self.menu_enter_latched = false;
        }
    }

    /// MAIN MENU: один кадр меню в текущий GL-контекст (2D орто-поверх
    /// последнего кадра мира). Зовётся из draw_gl_frame при menu_active.
    fn draw_menu_frame(&mut self) {
        use w3_b003::GlBackend as _;
        let Some(mut menu) = self.main_menu.take() else { return };
        let (w, h) = self.effective_vid_size();
        self.gl.matrix_mode(GL_PROJECTION_MATRIX);
        self.gl.load_identity();
        unsafe { glOrtho(0.0, w as f64, h as f64, 0.0, -1.0, 1.0) };
        self.gl.matrix_mode(GL_MODELVIEW_MATRIX);
        self.gl.load_identity();
        // Фон: тёмно-синий как у квада-консоли, затем PIC-пункты меню.
        self.gl.color4f(0.05, 0.08, 0.18, 0.85);
        self.gl.begin(w3_b003::GL_QUADS);
        self.gl.vertex2f(0.0, 0.0);
        self.gl.vertex2f(w as f32, 0.0);
        self.gl.vertex2f(w as f32, h as f32);
        self.gl.vertex2f(0.0, h as f32);
        self.gl.end();
        // PIC-меню: MenuPicBackend (FsPicSource по gamedir-кандидатам)
        // поверх шима; новые декодированные id сразу аплоадим в GL.
        // Borrow: menu уже take()нут выше; шим держит только host,
        // gl-карта живёт в полях хоста (PicInnerGl ходит через host).
        let root = self
            .world_game_dir_candidates()
            .into_iter()
            .find(|p| p.is_dir())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let shim = MenuBackendShim { host: self };
        let mut pic = w3_b127::MenuPicBackend::new(
            shim,
            w3_b127::FsPicSource::new(root),
        );
        pic.ensure_buttons_pub();
        if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
            eprintln!(
                "[menucheck] buttons_slices={} cached={}",
                pic.buttons.len(),
                pic.cache.len()
            );
        }
        menu.draw(&mut pic);
        // Поднять в GL всё декодированное, чего ещё нет в текущей сессии.
        upload_menu_pics(&mut pic);
        self.main_menu = Some(menu);
    }

    pub fn compute_frame_refdef(&mut self) -> w3_b026::FrameRefDef {
        let (w, h) = self.effective_vid_size();
        let fov = if self.cvars.find("scr_fov").is_some() {
            self.cvars.variable_value("scr_fov")
        } else if self.own_cl.scr_fov > 0 {
            self.own_cl.scr_fov as f32
        } else {
            90.0
        };
        let input = w3_b026::FrameViewInput {
            realtime: self.realtime_now(),
            frametime: 0.0,
            fov,
            scr_width: w,
            scr_height: h,
        };
        // ViewHost для поля view_state пишем локальным адаптером ниже
        // (impl ViewHost for W3B026ViewStateShim): compute через хост.
        let rd = w3_b026::compute_frame_view_from_host(&input, &W3B026ViewStateShim(&self.view_state));
        self.last_refdef = Some(rd);
        rd
    }
    /// Установить мир (шов владельца карты): модель в типе w3_b020.
    /// Поверхности субдивидятся/строятся лениво в `prepare_world_surfaces`,
    /// VBO генерируется там же. Сброс мира — `set_world_model(None)`.
    pub fn set_world_model(&mut self, model: Option<w3_b020::Model>) {
        self.world_model = model;
        self.surface_chains = w3_b020::SurfaceChains::default();
        self.world_vbo = None;
        // WORLD VIS FIX: световые карты старой модели не переиспользуются —
        // `gl_build_lightmaps` сам освободит/перезапишет `lightmap_textures`
        // при первом кадре новой модели с lightdata.
        self.lightmap_state = w3_b020::LightmapState::default();
        self.world_lightmaps_built = false;
        // SKYBOX: текстуры старого неба не переиспользуются (имена GL для
        // старой карты могли быть освобождены); перегрузка — в первом
        // кадре под новый sky_name (load_world_model ставит его позже).
        self.sky_textures = [0; 6];
        self.sky_tried = false;
        // player_world/player_state НЕ сбрасываем здесь: load_world_model
        // собирает их ДО set_world_model (см. комментарий там); прямой
        // вызов set_world_model со свежей моделью без физики честно
        // оставляет старый hull-мир — переопределит следующая загрузка.
    }
    pub fn has_world_model(&self) -> bool {
        self.world_model.is_some()
    }
    /// Кандидаты в gamedir для поиска карт, в приоритетном порядке:
    /// конкретная папка хоста (`gamedir_path` как есть и
    /// `<корень>/<game_folder_name>`), затем подкаталоги корней с
    /// `liblist.gam` (sorted; cstrike/valve/...). Корни берутся только из
    /// уже существующих полей хоста: `gamedir_path` (+ его родитель = root
    /// при gamedir=root/<game>), `fs.basedir`, `fs.rootdir`. Отдельного
    /// `+game`/env-поля у хоста нет — специфичная папка это
    /// `game_folder_name` (ставит конструктор / `change_game_engine`).
    /// Случай фасада: хост построен с САМИМ root (ленивый cl_host до
    /// fs_load_game_info, gamefolder пуст) — тогда карта находится через
    /// подкаталог root с liblist.gam (root/cstrike/maps/...).
    fn world_game_dir_candidates(&self) -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = Vec::new();
        let push_root = |roots: &mut Vec<PathBuf>, p: PathBuf| {
            if !p.as_os_str().is_empty() && !roots.contains(&p) {
                roots.push(p);
            }
        };
        push_root(&mut roots, self.gamedir_path.clone());
        if let Some(parent) = self.gamedir_path.parent() {
            push_root(&mut roots, parent.to_path_buf());
        }
        push_root(&mut roots, PathBuf::from(self.fs.basedir.trim_end_matches(['/', '\\'])));
        if !self.fs.rootdir.is_empty() {
            push_root(&mut roots, PathBuf::from(self.fs.rootdir.trim_end_matches(['/', '\\'])));
        }

        let mut out: Vec<PathBuf> = Vec::new();
        let push = |out: &mut Vec<PathBuf>, p: PathBuf| {
            if p.is_dir() && !out.contains(&p) {
                out.push(p);
            }
        };
        // 1) Специфичная папка хоста: gamedir как есть + root/<game_folder_name>.
        push(&mut out, self.gamedir_path.clone());
        if !self.game_folder_name.is_empty() {
            for root in &roots {
                push(&mut out, root.join(&self.game_folder_name));
            }
        }
        // 2) Подкаталоги корней с liblist.gam, по имени.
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

    /// Идемпотентно зарегистрировать недостающие gamedir-кандидаты на
    /// `self.fs` (WORLD LOAD FS FIX). `add_game_directory` в w2_b045
    /// plain-путь НЕ дедуплицирует (безусловный insert(0); дедуп есть
    /// только у паков/WAD внутри), поэтому сначала проверка через
    /// аксессор `fs.search_paths()`; плюс флаг `world_fs_ready` —
    /// повторные вызовы `load_world_model` корни повторно не сканируют
    /// (сброс флага — в `change_game_engine` при `reset`).
    fn ensure_world_game_dirs(&mut self) {
        if self.world_fs_ready {
            return;
        }
        let candidates = self.world_game_dir_candidates();
        // Регистрация в обратном приоритету порядке: add_game_directory
        // вставляет в голову search path — специфичный gamedir (первый в
        // списке кандидатов) должен оказаться первым в поиске.
        for cand in candidates.iter().rev() {
            let dir = format!("{}/", cand.to_string_lossy().trim_end_matches('/'));
            let already = self
                .fs
                .search_paths()
                .iter()
                .any(|sp| sp.filename.trim_end_matches('/') == dir.trim_end_matches('/'));
            if !already {
                self.fs.add_game_directory(&dir, w2_b045::FS_GAMEDIR_PATH);
            }
        }
        if !candidates.is_empty() {
            self.world_fs_ready = true;
        }
    }

    /// Прямой fallback чтения карты (WORLD LOAD FS FIX): если FS после
    /// регистрации карту не отдал (search-path семантика разошлась),
    /// читаем `<кандидат>/<path>` напрямую с диска по тем же кандидатам,
    /// в том же приоритетном порядке. Байты идут в тот же парс-путь;
    /// `None` = ни один кандидат файл не отдал.
    fn read_world_map_direct(&self, path: &str) -> Option<Vec<u8>> {
        for cand in self.world_game_dir_candidates() {
            if let Ok(bytes) = std::fs::read(cand.join(path)) {
                return Some(bytes);
            }
        }
        None
    }

    /// Загрузить мир с диска: `maps/<map>.bsp` (`.bsp` дописывается при
    /// отсутствии, ведущий `maps/` как в C не дублируется) -> сначала
    /// `ensure_world_game_dirs` (WORLD LOAD FS FIX: свой FS хоста мог не
    /// знать ни одного gamedir, если загрузка мира зовётся до
    /// fs_load_game_info) -> байты через FS-сиблинг хоста (w2_b045,
    /// `gamedironly=false` — поиск по всему search path, как FS_LoadFile;
    /// при промахе — прямой `std::fs::read` fallback по тем же
    /// кандидатам, см. `read_world_map_direct`) ->
    /// `w2_b054::load_brush_model` (ctx `for_world`, текстуры —
    /// `NoTextureLoader`: GL-номера остаются 0, загрузка текстур — шов
    /// GL-владельца) -> `brush_to_render_model` ->
    /// `set_world_model(Some(..))`. Возвращает число поверхностей
    /// (face) загруженной модели. Любая ошибка — `Err` с контекстом
    /// (путь/этап), прежняя мировая модель не трогается; паник нет.
    ///
    /// Авто-загрузки при connect здесь НЕТ сознательно: вызов только
    /// явный, по pub-методу; подключение к client-connect — отдельный
    /// wiring-проход (см. SUMMARY "RUNTIME WORLD MODEL").
    /// SERVER SPAWN: применить серверную точку спавна (W2-B070
    /// `primary_player_spawn`) к камере/физике. Фасад зовёт это после
    /// загрузки мира, если серверная сторона поднялась; клиентский скан
    /// entity-лампа в `load_world_model` остаётся фолбэком.
    pub fn apply_server_spawn(&mut self, org: [f32; 3], ang: [f32; 3]) {
        self.view_state.origin = org;
        self.view_state.angles = ang;
        self.view_state.view_ofs = [0.0, 0.0, 28.0];
        if self.player_world.is_some() {
            self.player_state = w2_b074::PlayerState {
                origin: [org[0], org[1], org[2] + 36.0],
                ..Default::default()
            };
        }
    }

    pub fn load_world_model(&mut self, map_name: &str) -> Result<usize, String> {
        let path = world_map_path(map_name)
            .ok_or_else(|| format!("load_world_model: empty map name '{map_name}'"))?;
        self.ensure_world_game_dirs();
        // load_file_with_size даёт точный размер: FS_LoadFile-семантика
        // load_file добавляет завершающий NUL, парсеру он не нужен.
        let fs_bytes = self.fs.load_file_with_size(&path, false).map(|(mut bytes, size)| {
            bytes.truncate(size.max(0) as usize);
            bytes
        });
        let bytes = match fs_bytes {
            Some(b) => b,
            None => self
                .read_world_map_direct(&path)
                .ok_or_else(|| format!("load_world_model: cannot read '{path}' via filesystem"))?,
        };
        // WORLD TEXTURES: настоящий лоадер текстур (decode miptex BSP-лампа
        // -> RGBA -> GL upload, REPEAT wrap) вместо NoTextureLoader, НО
        // только когда GL-контекст гарантированно текущий (`gl_enabled`
        // ставит владелец окна ДО загрузки — фасад открывает окно первым).
        // Headless/тесты: NoTextureLoader (gl=0, плейсхолдер-аплоад позже).
        let backend_loader = w2_b054::BackendTextureLoader::new(w2_b054::RealGlTextures::new());
        let noop_loader = w2_b054::NoTextureLoader;
        let loader: &dyn w2_b054::TextureLoader = if self.gl_enabled {
            &backend_loader
        } else {
            &noop_loader
        };
        let brush = w2_b054::load_brush_model(
            &bytes,
            &path,
            &w2_b054::LoadContext::for_world(),
            loader,
            None,
        )
        .map_err(|e| format!("load_world_model: parse '{path}': {e}"))?;
        // SKYBOX: skyname из worldspawn (для загрузки gfx/env/<skyname>*.tga
        // в draw_world_frame_with при первом кадре с GL-контекстом).
        self.sky_name = entity_key_value(&brush.entities, "skyname").unwrap_or_default();
        // Сброс per-map состояния ДО сборки ниже: set_world_model в конце
        // загрузки тоже сбрасывает, но НЕ должен затирать только что
        // собранный player_world (порядок: сборка -> set_world_model;
        // set_world_model player_world больше не трогает).
        self.player_world = None;
        self.player_state = w2_b074::PlayerState::default();
        // WORLD VIEW: камера по умолчанию — первый info_player_start/
        // deathmatch из entity-лампа (без этого vieworg=(0,0,0), angles=0:
        // смотрим в стену из начала координат). Глаз = origin + (0,0,28).
        if let Some((org, ang)) = player_start_from_entities(&brush.entities) {
            self.view_state.origin = org;
            self.view_state.angles = ang;
            self.view_state.view_ofs = [0.0, 0.0, 28.0];
            // PLAYER PHYSICS: HullWorld по hull1 (GI clip_mins перебиты —
            // B054 CM_HULLMINS[1] это C hull3, lastclipnode считаем сами,
            // headnode = submodels[0].headnode[1]; см. W2-B074 SUMMARY).
            let head1 = brush.submodels.first().map(|s| s.headnode[1]).unwrap_or(0);
            let hull_src = &brush.hulls[1];
            if !hull_src.clipnodes.is_empty() {
                let planes: Vec<w2_b074::HullPlane> = brush
                    .planes
                    .iter()
                    .map(|p| w2_b074::HullPlane { normal: p.normal, dist: p.dist, typ: p.typ })
                    .collect();
                let clipnodes: Vec<w2_b074::HullClipNode> = hull_src
                    .clipnodes
                    .iter()
                    .map(|c| w2_b074::HullClipNode { planenum: c.planenum, children: c.children })
                    .collect();
                let hull = w2_b074::BspHullData {
                    planes,
                    clipnodes,
                    firstclipnode: head1,
                    lastclipnode: (hull_src.clipnodes.len() as i32) - 1,
                    clip_mins: w2_b074::PLAYER_HULL1_MINS,
                    clip_maxs: w2_b074::PLAYER_HULL1_MAXS,
                };
                self.player_world = Some(w2_b074::BspHullWorld::new(
                    hull.clone(),
                    w2_b074::PLAYER_HULL1_MINS,
                    w2_b074::PLAYER_HULL1_MAXS,
                    [0.0, 0.0, 0.0],
                ));
                // LIVE PMOVE: тот же мир кладём в клинтские халлы (hull1 —
                // бокс игрока; hull0 — точка из hulls[0] того же BrushModel).
                self.client_hull1 = self.player_world.clone();
                if let Some(h0src) = brush.hulls.get(0) {
                    let p0: Vec<w2_b074::HullPlane> = brush
                        .planes
                        .iter()
                        .map(|p| w2_b074::HullPlane { normal: p.normal, dist: p.dist, typ: p.typ })
                        .collect();
                    let cn0: Vec<w2_b074::HullClipNode> = h0src
                        .clipnodes
                        .iter()
                        .map(|c| w2_b074::HullClipNode { planenum: c.planenum, children: c.children })
                        .collect();
                    let head0 = brush.submodels.first().map(|s| s.headnode[0]).unwrap_or(0);
                    self.client_hull0 = Some(w2_b074::BspHullWorld::new(
                        w2_b074::BspHullData {
                            planes: p0,
                            clipnodes: cn0,
                            firstclipnode: head0,
                            lastclipnode: (h0src.clipnodes.len() as i32) - 1,
                            clip_mins: [0.0; 3],
                            clip_maxs: [0.0; 3],
                        },
                        [0.0; 3],
                        [0.0; 3],
                        [0.0; 3],
                    ));
                }
                // Центр халла = ступни + (0,0,36); спадёт на пол шагом.
                self.player_state = w2_b074::PlayerState {
                    origin: [org[0], org[1], org[2] + 36.0],
                    ..Default::default()
                };
            }
        }
        let mut model = brush_to_render_model(&brush);
        let count = model.surfaces.len();
        // WORLD VIS FIX (B): плейсхолдер-текстуры для GL-номеров 0 (NoTextureLoader
        // при парсе оставляет их нулевыми -> bind 0 -> incomplete texture -> чёрные
        // фрагменты). Грузим только когда GL-контекст гарантированно текущий
        // (`gl_enabled` ставит владелец окна); фасад грузит мир ДО создания окна,
        // поэтому основной путь — ленивый аплоад в `draw_world_frame_with` тем же
        // хелпером на переданном бэкенде.
        if self.gl_enabled {
            let _ = upload_missing_world_textures(&mut self.surf_gl, &mut model);
        }
        self.set_world_model(Some(model));
        // WORLD VIS FIX (B/lightmaps): если контекст уже текущий — строим
        // световые карты сразу; иначе флаг останется false и первый
        // `draw_world_frame_with` построит их лениво (`ensure_world_lightmaps`).
        if self.gl_enabled {
            let mut gl = std::mem::take(&mut self.surf_gl);
            self.ensure_world_lightmaps(&mut gl);
            self.surf_gl = gl;
        }
        Ok(count)
    }
    /// Подготовка поверхностей мира через w3_b020: для каждой поверхности
    /// с пустым `polys` — `gl_build_polygon_from_surface` (коллинеарное
    /// исключение) или `gl_subdivide_surface` (большие грани упираются в
    /// SUBDIVIDE_SIZE-лимит билдера топ-даун — выбираем по числу вершин),
    /// затем `generate_vbo`. Работа только с CPU-данными модели, без GL:
    /// загрузка буферов — seam за интегратор (у RealGl w3_b020 нет
    /// BufferData; draw_vbo не вызывается). Ошибки не паникуют: счётчик +
    /// `world_last_error`, возвращает false.
    pub fn prepare_world_surfaces(&mut self) -> bool {
        let num_lightmaps = self
            .lightmap_textures
            .textures
            .iter()
            .filter(|&&t| t != 0)
            .count()
            .max(1);
        let ctx = w3_b020::SubdivideCtx::default();
        let keep_tjunctions = self.cvars.variable_integer("gl_keeptjunctions") != 0;
        let Some(model) = self.world_model.as_mut() else {
            return false;
        };
        let num_surfs = model.surfaces.len();
        for idx in 0..num_surfs {
            if !model.surfaces[idx].polys.is_empty() {
                continue;
            }
            let built = w3_b020::gl_build_polygon_from_surface(model, idx, keep_tjunctions, &ctx);
            match built {
                Ok(outcome) => {
                    if let Some(poly) = outcome.poly {
                        model.surfaces[idx].polys.push(poly);
                        continue;
                    }
                    // Нет texinfo/текстуры — билдер вернул None; пробуем
                    // субдивижн только если есть грани (иначе пусто).
                    if model.surfaces[idx].numedges <= 2 {
                        continue;
                    }
                }
                Err(e) => {
                    self.world_draw_errors += 1;
                    self.world_last_error = Some(format!("gl_build_polygon_from_surface#{idx}: {e}"));
                    return false;
                }
            }
            match w3_b020::gl_subdivide_surface(model, idx, &ctx) {
                Ok(polys) => model.surfaces[idx].polys = polys,
                Err(e) => {
                    self.world_draw_errors += 1;
                    self.world_last_error = Some(format!("gl_subdivide_surface#{idx}: {e}"));
                    return false;
                }
            }
        }
        match w3_b020::generate_vbo(model, num_lightmaps, &w3_b020::GenerateVboEnv::default()) {
            Ok(outcome) => {
                self.world_vbo = Some(outcome.state);
                self.world_vbo_generations += 1;
                true
            }
            Err(e) => {
                self.world_draw_errors += 1;
                self.world_last_error = Some(format!("generate_vbo: {e}"));
                false
            }
        }
    }
    /// WORLD VIS FIX (B/lightmaps): один раз на модель — `gl_build_lightmaps`
    /// (аллокация поверхностей в блоки, аплоад `*lightmapN` через бэкенд,
    /// попутно сиблинг строит полигоны). Сигнатура сиблинга совпала без
    /// костылей: `models: &mut [Model]` собирается из единственной мировой
    /// модели через take на время вызова. Ошибка билда НЕ валит кадр:
    /// пишется в `world_last_error`, мир дальше рисуется базовыми текстурами
    /// (first-light путь — `blend_lightmaps` хост сознательно не зовёт, см.
    /// `draw_world_frame_with`). Флаг попытки ставится до вызова, чтобы
    /// битая модель не перестраивала карты каждый кадр; сброс — в
    /// `set_world_model`.
    /// SKYBOX: один раз на карту — 6 сторон `gfx/env/<sky>*.tga` через
    /// FS хоста (fallback: прямой read по тем же кандидатам) -> TGA-декод
    /// (w3_b017) -> аплоад на переданный бэкенд. Storage-порядок w3_b025:
    /// [rt,bk,lf,ft,up,dn]. Провал любой стороны: sky_textures остаётся
    /// [0;6], флаг ставится (без повторов каждый кадр), ошибка — в лог.
    fn ensure_sky_textures<G: w3_b020::GlBackend>(&mut self, gl: &mut G) {
        if self.sky_tried || self.sky_name.is_empty() {
            return;
        }
        self.sky_tried = true;
        const SUFFIX: [&str; 6] = ["rt", "bk", "lf", "ft", "up", "dn"];
        let mut ids = [0i32; 6];
        for (i, suf) in SUFFIX.iter().enumerate() {
            let path = format!("gfx/env/{}{}.tga", self.sky_name, suf);
            let mut bytes = match self.fs.load_file_with_size(&path, false) {
                Some((mut b, size)) => {
                    b.truncate(size.max(0) as usize);
                    b
                }
                None => Vec::new(),
            };
            if bytes.is_empty() {
                for cand in self.world_game_dir_candidates() {
                    if let Ok(b) = std::fs::read(cand.join(&path)) {
                        bytes = b;
                        break;
                    }
                }
            }
            match w3_b017::decode_tga(&bytes) {
                Some((w, h, rgba)) => {
                    ids[i] = gl.load_texture_internal(&path, w as i32, h as i32, &rgba);
                }
                None => {
                    if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                        eprintln!("[skycheck] decode failed: {}", path);
                    }
                    return;
                }
            }
            if ids[i] == 0 {
                if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                    eprintln!("[skycheck] upload failed: {}", path);
                }
                return;
            }
        }
        self.sky_textures = ids;
        if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
            eprintln!("[skycheck] loaded {} ids={:?}", self.sky_name, ids);
        }
    }

    fn ensure_world_lightmaps<G: w3_b020::GlBackend>(&mut self, gl: &mut G) {
        if self.world_lightmaps_built {
            return;
        }
        self.world_lightmaps_built = true;
        let has_lightdata = self
            .world_model
            .as_ref()
            .map(|m| m.has_lightdata)
            .unwrap_or(false);
        if !has_lightdata {
            return;
        }
        let Some(model) = self.world_model.take() else {
            return;
        };
        let gamma = w3_b020::build_texture_gamma_table(1.8, 1.0);
        let lightstyle: Vec<i32> = (0..256).map(|_| 255).collect();
        let keep_tjunctions = self.cvars.variable_integer("gl_keeptjunctions") != 0;
        let env = w3_b020::BuildLightmapsEnv {
            block_size: w3_b020::BLOCK_SIZE_DEFAULT,
            lm_sample_size: 16,
            lightstylevalue: &lightstyle,
            tex_gamma: &gamma,
            large_lightmaps: false,
            dlight_texture: 0,
            dlight_texture2: 0,
            is_q1_bsp: false,
            keep_tjunctions,
            sky_sphere: false,
        };
        let mut models = [model];
        let res = w3_b020::gl_build_lightmaps(
            gl,
            &mut self.lightmap_state,
            &mut self.lightmap_textures,
            &mut self.surface_chains,
            &mut models,
            &env,
            &|| {},
            None,
        );
        let model = models.into_iter().next().unwrap_or_default();
        self.world_model = Some(model);
        if let Err(e) = res {
            self.world_last_error = Some(format!("gl_build_lightmaps: {e}"));
        }
    }
    /// Один кадр с миром через w3_b020: `draw_world_walk` (обход BSP ->
    /// texture/sky/VBO цепочки) + `draw_texture_chains` на RealGl.
    /// Вызывается только при initialized && gl_enabled && есть модель.
    /// Ошибки Rsurf — в счётчик/лог, факт отрисовки — по-счётчику.
    pub fn draw_world_frame_with<G: w3_b020::GlBackend>(
        &mut self,
        gl: &mut G,
        refdef: &w3_b026::FrameRefDef,
        w: i32,
        h: i32,
    ) -> bool {
        if self.world_model.is_none() {
            return false;
        }
        let framecount = self.own_cls.framecount + 1;
        // WORLD VIS FIX (B): плейсхолдер-текстуры для номеров 0 — лениво, на
        // переданном бэкенде (в боевом пути это RealGl с текущим контекстом;
        // загрузка в `load_world_model` при этом может идти до окна, см. там).
        {
            let model = self.world_model.as_mut().expect("world_model checked above");
            let _ = upload_missing_world_textures(gl, model);
        }
        // WORLD VIS FIX (B/lightmaps): световые карты один раз на модель,
        // ДО prep (билд попутно строит полигоны; prep достроит остальные).
        // Без lightdata — no-op, кадр идёт только базовыми текстурами.
        self.ensure_world_lightmaps(gl);
        // Полигоны/VBO лениво, только если ещё не построены.
        let need_prep = self
            .world_model
            .as_ref()
            .map(|m| m.surfaces.iter().any(|s| s.polys.is_empty()) || self.world_vbo.is_none())
            .unwrap_or(false);
        if need_prep && !self.prepare_world_surfaces() {
            return false;
        }
        let num_lightmaps = self
            .lightmap_textures
            .textures
            .iter()
            .filter(|&&t| t != 0)
            .count()
            .max(1);
        let fov_y = if refdef.fov_y.is_finite() && refdef.fov_y > 0.0 {
            refdef.fov_y
        } else {
            90.0
        };
        let far_clip = 4096.0f32;
        let frustum = w3_b015::setup_frustum(
            false,
            refdef.vieworg,
            w3_b015::angle_vectors(refdef.angles).1,
            w3_b015::angle_vectors(refdef.angles).2,
            w3_b015::angle_vectors(refdef.angles).0,
            refdef.fov,
            fov_y,
            far_clip,
            &w3_b015::Overview::default(),
        );
        let walk = w3_b020::WorldWalkCtx {
            frustum: frustum.map(|p| w3_b020::Plane {
                normal: p.normal,
                dist: p.dist,
                ty: p.ty,
                signbits: p.signbits,
            }),
            clip_flags: 0,
            modelorg: refdef.vieworg,
            framecount,
            visframecount: framecount,
            sky_sphere: false,
            model_index: 0,
        };
        // SKYBOX: ленивая загрузка 6 сторон неба (нужен текущий контекст —
        // мы внутри кадра с GL). Провал любой стороны = небо не рисуем.
        self.ensure_sky_textures(gl);
        let mut hooks = SkyHook::new();
        let mut stats = w3_b020::WorldWalkStats::default();
        {
            let model = self.world_model.as_mut().expect("world_model checked above");
            // WORLD VIS FIX (A, корень серого экрана): конвертированный BSP
            // несёт visframe=0 у узлов/листьев, а `recursive_inner` w3_b020
            // отсекает всё с visframe != visframecount (= framecount) — без
            // маркировки обход чейнил НОЛЬ поверхностей. Семантика C
            // R_MarkLeaves в mark-all fallback-е (нет PVS/visdata): все
            // узлы и листья помечаются текущим visframecount. Поверхности
            // не трогаем — walk сам ставит surface.visframe = framecount.
            mark_all_visible(model, framecount);
            // WORLD VIS FIX (C/VBO): vbo=None сознательно. `generate_vbo`
            // (prep) готовит только CPU-стейт: у `RealGl` w3_b020
            // `bind_buffer` — это голый glBindBuffer по `glindex` из стейта
            // (всегда дефолтный 0), glBufferData/glGenBuffers и vertex-attrib
            // setup в сиблинге отсутствуют, а `draw_vbo` — PASS1-заглушка
            // без pointer-setup (NEEDS сиблинга). Растеризовать через VBO
            // нечем; рисует immediate-путь texture-цепочок (draw_gl_poly).
            // Если бы передали vbo в walk, поверхности ушли бы в
            // vbo_added ВМЕСТО texture-chained — и не нарисовались бы вовсе.
            if let Err(e) = w3_b020::draw_world_walk(
                model,
                &mut self.surface_chains,
                &mut hooks,
                &walk,
                None,
                w3_b020::NodeRef::Node(0),
                None,
                None,
                &mut stats,
            ) {
                self.world_draw_errors += 1;
                self.world_last_error = Some(format!("draw_world_walk: {e}"));
                return false;
            }
        }
        // WORLD VIS FIX (D): диагностика пустого мира — иначе следующий
        // раунд снова смотрит в серый экран без единой зацепки в логе.
        let has_surfaces = self
            .world_model
            .as_ref()
            .map(|m| !m.surfaces.is_empty())
            .unwrap_or(false);
        self.world_last_chained = stats.texture_chained;
        self.world_last_leafs = stats.leafs;
        if stats.texture_chained == 0 && stats.vbo_added == 0 && has_surfaces {
            self.world_last_error =
                Some("walk chained 0 surfaces (visframe/frustum?)".to_string());
        }
        let _ = (w, h);
        let gamma = w3_b020::build_texture_gamma_table(1.8, 1.0);
        let lightstyle: Vec<i32> = (0..256).map(|_| 255).collect();
        let env = w3_b020::DrawTextureChainsEnv {
            skytexturenum: -1,
            sky_sphere: false,
            wateralpha: 1.0,
            render: w3_b020::RenderBrushPolyEnv {
                brush: w3_b020::BrushPolyEnv {
                    framecount,
                    lightstylevalue: &lightstyle,
                    ..Default::default()
                },
                anim_ctx: w3_b020::TextureAnimCtx::default(),
                fog: None,
                conveyor: None,
                lm_sample_size: 16,
                tex_gamma: &gamma,
                has_lightdata: self
                    .world_model
                    .as_ref()
                    .map(|m| m.has_lightdata)
                    .unwrap_or(false),
            },
        };
        let _ = num_lightmaps;
        // LightmapTextures без Clone — копия полей (массивы Copy).
        let texs = w3_b020::LightmapTextures {
            textures: self.lightmap_textures.textures,
            deluxe: self.lightmap_textures.deluxe,
            mirrors: self.lightmap_textures.mirrors,
        };
        let mut fullbrights = w3_b020::FullbrightStore::default();
        let mut details = w3_b020::DetailStore::default();
        let model = self.world_model.as_mut().expect("world_model checked above");
        match w3_b020::draw_texture_chains(
            gl,
            &mut hooks,
            model,
            0,
            &mut self.surface_chains,
            &mut fullbrights,
            &mut details,
            &texs,
            &env,
        ) {
            Ok(_plans) => {
                // LIGHTMAP BLEND: второй проход света (C R_BlendLightmaps
                // сразу после R_DrawTextureChains). Без него мир рисуется
                // fullbright базовыми текстурами. Карты построены
                // ensure_world_lightmaps выше; chains после базового
                // прохода содержат lightmap-цепочки (StaticChain).
                // Ошибка бленда не валит кадр (база уже нарисована) —
                // пишется в world_last_error для диагностики.
                let has_lightdata = self
                    .world_model
                    .as_ref()
                    .map(|m| m.has_lightdata)
                    .unwrap_or(false);
                if has_lightdata {
                    if let Some(model) = self.world_model.take() {
                        let benv = w3_b020::BlendLightmapsEnv {
                            fullbright_cvar: false,
                            has_lightdata: true,
                            rendermode: None,
                            effects: 0,
                            r_lightmap_cvar: false,
                            overbright: 0,
                            draw_trans: false,
                            r_dynamic: false,
                            block_size: w3_b020::BLOCK_SIZE_DEFAULT,
                            lm_sample_size: 16,
                            lightstylevalue: &lightstyle,
                            tex_gamma: &gamma,
                            dyn_call: None,
                            upload: w3_b020::UploadEnv::default(),
                            fog: None,
                        };
                        let mut models = [model];
                        let bres = w3_b020::blend_lightmaps(
                            gl,
                            &mut self.lightmap_state,
                            &texs,
                            &mut models,
                            &self.surface_chains,
                            &benv,
                        );
                        self.world_model = Some(models.into_iter().next().unwrap_or_default());
                        match &bres {
                            Ok(plan) => {
                                if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                                    let lm_nz = texs.textures.iter().filter(|&&t| t != 0).count();
                                    eprintln!(
                                        "[blendcheck] steps={} lm_textures_nonzero={} chains_total={}",
                                        plan.steps.len(),
                                        lm_nz,
                                        self.surface_chains.total()
                                    );
                                }
                            }
                            Err(e) => {
                                self.world_last_error = Some(format!("blend_lightmaps: {e}"));
                            }
                        }
                    }
                }
                // SKYBOX: куб неба после мира (C R_DrawWorld: после
                // texture-chains + blend). Индексы собрал SkyHook на walk;
                // вершины скармливаем коллектору из живой модели.
                if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                    eprintln!(
                        "[skycheck] sky_surfaces={} sky_textures={:?}",
                        hooks.sky_surfaces.len(),
                        self.sky_textures
                    );
                }
                if self.sky_textures.iter().any(|&t| t != 0) {
                    // CULL OFF для куба: эмиссия через begin_polygon (не
                    // QUADS), winding граней рассчитан под C QUADS-путь;
                    // с включённым GL_CULL_FACE грани режутся целиком.
                    unsafe { glDisable(0x0B44) }; // GL_CULL_FACE
                    let mut wrap = SkyWrap(gl);
                    if !hooks.sky_surfaces.is_empty() {
                        let mut collector =
                            w3_b025::SkyBoxCollector::new(refdef.vieworg, 4096, false, 0.0);
                        collector.begin_frame(refdef.vieworg);
                        if let Some(model) = self.world_model.as_ref() {
                            for &si in &hooks.sky_surfaces {
                                if let Some(surf) = model.surfaces.get(si) {
                                    let slices: Vec<&[[f32; 7]]> =
                                        surf.polys.iter().map(|p| p.verts.as_slice()).collect();
                                    collector.on_surface_verts(&slices);
                                }
                            }
                        }
                        if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                            let vis: Vec<usize> = (0..6)
                                .filter(|&a| collector.bounds.face_visible(a))
                                .collect();
                            eprintln!(
                                "[skycheck] collector seen={} bounds_any={} vis_faces={:?} mins0={:?} maxs0={:?}",
                                collector.seen_surfaces,
                                collector.bounds.any_visible(),
                                vis,
                                collector.bounds.mins[0],
                                collector.bounds.maxs[0]
                            );
                        }
                        // C R_DrawSkyBox: БЕЗ depth-equal обёртки — обычный
                        // проход на farclip>>1 под LEQUAL (EQUAL требовал
                        // depth==1.0 ровно; на части сэмплов небо не проходило).
                        let drew = collector.draw_020(&mut wrap, &self.sky_textures, false, false);
                        if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() {
                            let err = self.surf_gl.get_error();
                            eprintln!("[skycheck] draw_020 faces={} glerr={}", drew, err);
                            // Диагностика: квады куба (мировые pos) — где они?
                            let quads = w3_b025::sky_box_quads(
                                &collector.bounds,
                                collector.farclip,
                                collector.cullorigin,
                            );
                            for (qi, q) in quads.iter().enumerate() {
                                eprintln!(
                                    "[skycheck] quad{} axis={} tex={} pos00={:?}",
                                    qi,
                                    q.axis,
                                    self.sky_textures[q.tex_index],
                                    q.corners[0].pos
                                );
                            }
                        }
                    } else {
                        // Fallback: полный куб (6 граней) без bounds.
                        let mut b = w3_b025::SkyBounds::default();
                        b.force_full();
                        w3_b025::draw_sky_box_020(
                            &mut wrap, &b, &self.sky_textures, 4096, refdef.vieworg, false, false,
                        );
                    }
                    // GL_CULL_FACE обратно (следующий кадр мира его ждёт;
                    // render_frame ставит cull_front в SetupGL каждый кадр).
                    unsafe { glEnable(0x0B44) };
                }
                // Цепочки кадра потреблены (texture — внутри
                // draw_texture_chains, lightmap — blend выше): чистим всё,
                // иначе головы растут каждый кадр (walk на следующем кадре
                // допишет поверх старых; sky/water-остатки тоже утекали).
                self.surface_chains.clear_all();
                self.world_frames_drawn += 1;
                true
            }
            Err(e) => {
                self.world_draw_errors += 1;
                self.world_last_error = Some(format!("draw_texture_chains: {e}"));
                false
            }
        }
    }
    fn draw_world_frame(&mut self, refdef: &w3_b026::FrameRefDef, w: i32, h: i32) -> bool {
        // Раздвоение заимствования полей через take: surf_gl временно
        // вынимается, остальные поля доступны через self.
        let mut gl = std::mem::take(&mut self.surf_gl);
        let ok = self.draw_world_frame_with(&mut gl, refdef, w, h);
        self.surf_gl = gl;
        ok
    }
    /// Один реальный кадр в текущий контекст: w3_b026 refdef -> w3_b015
    /// R_RenderFrame (draw_world = есть модель) -> при модели w3_b020
    /// цепочки поверхностей, иначе прежний тёмно-синий clear + 2D-квад
    /// (w3_b003 RealGl + локальный FFI-поднабор). Вызывается только при
    /// initialized && gl_enabled; ошибок не паникует.
    fn draw_gl_frame(&mut self) {
        use w3_b003::GlBackend as _;
        let (w, h) = self.effective_vid_size();
        let mut rd = self.compute_frame_refdef();
        // Диагностика вида (env, только для живого разбора): 
        // XASH_RUST_YAW/XASH_RUST_PITCH переопределяют углы кадра.
        if let Ok(v) = std::env::var("XASH_RUST_YAW") {
            if let Ok(yaw) = v.parse::<f32>() {
                rd.angles[1] = yaw;
            }
        }
        if let Ok(v) = std::env::var("XASH_RUST_PITCH") {
            if let Ok(p) = v.parse::<f32>() {
                rd.angles[0] = p;
            }
        }
        let draw_world = self.has_world_model();
        let fd = w3_b015::RefParams {
            vieworg: rd.vieworg,
            viewangles: rd.angles,
            time: rd.realtime as f32,
            viewport: rd.viewport,
            fov_x: rd.fov,
            fov_y: rd.fov_y,
            ..Default::default()
        };
        let renderer = self.renderer.get_or_insert_with(|| {
            let mut config = w3_b015::EngineConfig::default();
            config.width = w;
            config.height = h;
            w3_b015::Renderer::new(config, w3_b015::Overview::default())
        });
        renderer.config.width = w;
        renderer.config.height = h;
        renderer.config.has_world = draw_world;
        // FAR CLIP FIX: C R_GetFarClip = movevars.zmax*1.5 (HL movevars
        // zmax=4096). EngineConfig::default world_zmax=0 давал zFar=256 —
        // всё дальше 256sd юнитов клиппилось проекцией (виден был только
        // кусок пола у камеры). Ставим дефолт каждый кадр (как width/height).
        renderer.config.world_zmax = 4096.0;
        renderer.config.client_time = rd.realtime as f32;
        renderer.begin_frame(true, false, false, 1.0, 1.0, false, &mut self.render_host);
        renderer.render_frame(&fd, draw_world, None, &mut self.render_host);

        if draw_world {
            // ENTITY TEST: бот у спавна после мира (тот же контекст).
            self.draw_test_entity(&rd);
            // VIEWMODEL: оружие в руках поверх мира.
            self.draw_viewmodel(&rd);
            // Мир: цепочки/VBO-prep w3_b020 на RealGl. render_frame выше
            // уже поставил перспективу по refdef; квад не рисуем.
            // Диагностика серого кадра: XASH_RUST_NOCULL=1 отключает
            // GL_CULL_FACE на время отрисовки мира (тест гипотезы winding).
            if std::env::var_os("XASH_RUST_NOCULL").is_some() {
                unsafe { glDisable(0x0B44) }; // GL_CULL_FACE
            }
            // TEXTURE/DEPTH ENABLE FIX: в C GL_TEXTURE_2D включается
            // bind-пути/инициализацией GL и остаётся включённым; w3_b020
            // RealGl::bind_texture делает только glBindTexture. Без
            // enable фрагменты = glColor (белый) — мир был белым силуэтом.
            // GL_DEPTH_TEST аналогично: R_Clear ставит только func/range.
            unsafe {
                glEnable(0x0DE1); // GL_TEXTURE_2D
                glEnable(0x0B71); // GL_DEPTH_TEST
            }
            let ok = self.draw_world_frame(&rd, w, h);
            // Диагностика серого кадра: XASH_RUST_PIXELCHECK=1 читает
            // сетку 8x6 пикселей кадра и печатает, сколько не-серых
            // (clear 0.5,0.5,0.5 -> ~128) + цвет центра. Только stderr.
            if std::env::var_os("XASH_RUST_PIXELCHECK").is_some() && ok {
                const GL_RGBA: u32 = 0x1908;
                const GL_UNSIGNED_BYTE: u32 = 0x1401;
                let mut buf = vec![0u8; (w.max(1) * h.max(1) * 4) as usize];
                unsafe {
                    glReadPixels(0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, buf.as_mut_ptr().cast());
                }
                let mut non_gray = 0usize;
                let mut total = 0usize;
                for gy in 0..6 {
                    for gx in 0..8 {
                        let px = ((gx as i32 + 1) * w / 9).min(w - 1).max(0);
                        let py = ((gy as i32 + 1) * h / 7).min(h - 1).max(0);
                        let i = ((py * w + px) * 4) as usize;
                        if i + 2 < buf.len() {
                            total += 1;
                            let (r, g, b) = (buf[i] as i32, buf[i + 1] as i32, buf[i + 2] as i32);
                            if (r - 128).abs() > 6 || (g - 128).abs() > 6 || (b - 128).abs() > 6 {
                                non_gray += 1;
                            }
                        }
                    }
                }
                // XASH_RUST_SHOT=<file.ppm>: дамп кадра (P6, верхняя строка
                // первая) для внешнего просмотра.
                if let Ok(p) = std::env::var("XASH_RUST_SHOT") {
                    if let Ok(mut f) = std::fs::File::create(&p) {
                        use std::io::Write as _;
                        let _ = write!(f, "P6\n{} {}\n255\n", w, h);
                        for row in (0..h).rev() {
                            for col in 0..w {
                                let i = ((row * w + col) * 4) as usize;
                                let _ = f.write_all(&buf[i..i + 3]);
                            }
                        }
                    }
                }
                let ci = (((h / 2) * w + w / 2) * 4) as usize;
                // Диагностика: первые 12 сэмплов сетки как RGB.
                let mut samples = String::new();
                for gy in 0..2 {
                    for gx in 0..6 {
                        let px = ((gx as i32 + 1) * w / 7).min(w - 1).max(0);
                        let py = ((gy as i32 + 1) * h / 3).min(h - 1).max(0);
                        let i = ((py * w + px) * 4) as usize;
                        samples.push_str(&format!(
                            "({},{},{})",
                            buf.get(i).copied().unwrap_or(0),
                            buf.get(i + 1).copied().unwrap_or(0),
                            buf.get(i + 2).copied().unwrap_or(0)
                        ));
                    }
                }
                eprintln!("[pixelcheck] samples={}", samples);
                eprintln!(
                    "[pixelcheck] chained={} leafs={} non_gray={}/{} center=[{},{},{}] vieworg={:?} angles={:?}",
                    self.world_last_chained,
                    self.world_last_leafs,
                    non_gray,
                    total,
                    buf.get(ci).copied().unwrap_or(0),
                    buf.get(ci + 1).copied().unwrap_or(0),
                    buf.get(ci + 2).copied().unwrap_or(0),
                    rd.vieworg,
                    rd.angles
                );
            }
            let err = self.surf_gl.get_error();
            self.gl_last_error = err;
            if ok && err == 0 {
                self.gl_frames_drawn += 1;
            }
            // MAIN MENU: поверх мира этого кадра (как C UI поверх игры).
            if self.menu_active {
                self.draw_menu_frame();
            }
            return;
        }

        // Тёмно-синий clear поверх R_Clear серого; viewport — наш размер.
        unsafe {
            glClearColor(0.05, 0.08, 0.18, 1.0);
            glViewport(0, 0, w, h);
        }
        self.gl.clear(w3_b003::GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
        let err = self.gl.get_error();
        self.gl_last_error = err;
        if err != 0 {
            return;
        }

        // Сброс перспективной матрицы, которую поставил render_frame: орто
        // в пикселях окна (y вниз), затем центрированный квад в пол-окна.
        self.gl.matrix_mode(GL_PROJECTION_MATRIX);
        self.gl.load_identity();
        unsafe { glOrtho(0.0, w as f64, h as f64, 0.0, -1.0, 1.0) };
        self.gl.matrix_mode(GL_MODELVIEW_MATRIX);
        self.gl.load_identity();
        let [r, g, b, a] = self.quad_tint();
        let (qx, qy) = ((w / 4) as f32, (h / 4) as f32);
        let (qx2, qy2) = ((w - w / 4) as f32, (h - h / 4) as f32);
        self.gl.color4f(r, g, b, a);
        self.gl.begin(w3_b003::GL_QUADS);
        self.gl.vertex2f(qx, qy);
        self.gl.vertex2f(qx2, qy);
        self.gl.vertex2f(qx2, qy2);
        self.gl.vertex2f(qx, qy2);
        self.gl.end();
        // MAIN MENU: поверх затемнения — пункты меню (фолбэк-вид).
        if self.menu_active {
            self.draw_menu_frame();
        }

        let err = self.gl.get_error();
        self.gl_last_error = err;
        if err == 0 {
            self.gl_frames_drawn += 1;
        }
    }
    pub fn has_netchan(&self) -> bool {
        self.netchan.is_some()
    }
    /// Netchan_Setup against `adr` (NS_CLIENT, qport from net_qport cvar).
    pub fn connect_netchan(&mut self, adr: NetAddr) {
        let qport = self.cvars.variable_integer("net_qport");
        let now = self.realtime_now();
        self.netchan = Some(w2_b055::NetChan::new(
            w2_b055::NetSrc::Client,
            netaddr_to_w055(adr),
            qport,
            now,
        ));
        self.remote_adr = Some(adr);
    }
    pub fn disconnect_netchan(&mut self) {
        self.netchan = None;
    }
    fn realtime_now(&self) -> f64 {
        match self.realtime_override {
            Some(v) => v,
            None => self.started.elapsed().as_secs_f64(),
        }
    }
    /// Cvar_Set by string (inherent extra; the trait seam is set_cvar_float).
    pub fn set_cvar_string(&mut self, name: &str, value: &str) -> bool {
        let mut shim = CvarCmdShim { cmds: &mut self.cmds, messages: &mut self.messages };
        self.cvars.set(&mut shim, name, value)
    }
    // -- filesystem helpers (the ClientHost trait has no fs seams) ----------
    pub fn fs_file_exists(&self, name: &str) -> bool {
        self.fs.file_exists(name, false)
    }
    /// FS_LoadFile semantics: payload carries the trailing NUL byte.
    pub fn fs_read_file(&self, name: &str) -> Option<Vec<u8>> {
        self.fs.load_file(name, false)
    }
    pub fn fs_write_file(&self, name: &str, data: &[u8]) -> bool {
        self.fs.write_file(name, data)
    }
    /// Drain the last accepted incoming payload (sequenced or raw).
    pub fn take_last_incoming(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.last_incoming_payload)
    }
}

impl w2_b043::ConsoleHost for RealClientHost {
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

impl ClientHost for RealClientHost {
    // -- clock / state --------------------------------------------------------
    fn realtime(&self) -> f64 {
        self.realtime_now()
    }
    fn frametime(&self) -> f64 {
        if let Some(f) = self.frametime_override {
            return f;
        }
        let now = self.started.elapsed().as_secs_f64();
        let last = self.last_frame_time.get();
        self.last_frame_time.set(now);
        (now - last).max(0.0)
    }
    fn sv_active(&self) -> bool {
        self.sv_active_flag
    }
    fn is_dedicated(&self) -> bool {
        self.dedicated
    }
    fn is_local_client(&self) -> bool {
        self.own_cls.serveradr.is_local()
    }

    // -- cvar / cmd -----------------------------------------------------------
    fn set_cvar_float(&mut self, name: &str, v: f32) {
        let mut shim = CvarCmdShim { cmds: &mut self.cmds, messages: &mut self.messages };
        self.cvars.set_float(&mut shim, name, v);
    }
    fn register_cvar(&mut self, spec: &CvarSpec) {
        // C: `name` default is Sys_GetCurrentUser(); approximate with $USER.
        let user_default;
        let value: &str = if spec.name == "name" && spec.default.is_empty() {
            match std::env::var("USER").or_else(|_| std::env::var("USERNAME")) {
                Ok(u) if !u.is_empty() => {
                    user_default = u;
                    &user_default
                }
                _ => spec.default,
            }
        } else {
            spec.default
        };
        let mut shim = CvarCmdShim { cmds: &mut self.cmds, messages: &mut self.messages };
        self.cvars.get(&mut shim, spec.name, Some(value), spec.flags as i32, Some(spec.description));
    }
    fn register_command(&mut self, spec: &CommandSpec) {
        // Handler bodies live in the other cl_*.c ports (not this batch):
        // registered with a no-op closure, observable as Cmd_Exists=true.
        if !self.cmds.add_command(spec.name, |_| {}, spec.description) {
            self.commands_register_failed += 1;
        }
    }
    fn msg(&mut self, s: &str) {
        self.messages.push(s.to_string());
    }
    fn cbuf_add_text(&mut self, s: &str) {
        self.cmds.cbuf_add_text(s);
    }
    fn host_error(&mut self, s: &str) {
        // C Host_Error is noreturn; headless host records instead of exiting.
        self.host_error_message = Some(s.to_string());
        self.messages.push(s.to_string());
    }
    fn sys_quit(&mut self) {
        self.quit_requested = true;
    }
    fn stop_demo(&mut self) {
        self.stop_demo_calls += 1;
    }
    fn send_disconnect_message(&mut self) {
        self.disconnect_messages += 1;
        if self.netchan.is_some() {
            // C transmits the disconnect stringcmd 3 times.
            for _ in 0..3 {
                self.write_stringcmd_engine("disconnect");
                self.write_packet_bytes();
            }
        }
    }
    fn clear_state_engine(&mut self) {
        self.clear_state_calls += 1;
        self.last_incoming_payload.clear();
    }
    fn change_game_engine(&mut self, folder: &str, reset: bool) -> bool {
        if folder.is_empty() {
            return false;
        }
        let basedir = self
            .gamedir_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
        let target = basedir.join(folder);
        if !target.is_dir() {
            return false;
        }
        if reset {
            self.fs.clear_search_path();
            // WORLD LOAD FS FIX: search path очищен — регистрация
            // gamedir-кандидатов для load_world_model нужна заново.
            self.world_fs_ready = false;
        }
        self.fs.add_game_directory(
            &format!("{}/", target.to_string_lossy().trim_end_matches('/')),
            w2_b045::FS_GAMEDIR_PATH,
        );
        self.gamedir_path = target;
        self.game_folder_name = folder.to_string();
        true
    }
    fn clear_edicts(&mut self) {
        self.clear_edicts_calls += 1;
    }
    fn create_cmd_engine(&mut self) {
        // Usercmd construction is CL_CreateCmd/cl_input territory (neutral).
        self.create_cmd_calls += 1;
    }
    fn prep_sound_engine(&mut self) {
        self.prep_sound_calls += 1;
    }
    fn prep_video_engine(&mut self) {
        self.prep_video_calls += 1;
    }
    fn read_net_message_engine(&mut self) {
        let now = self.realtime_now();
        if self.netchan.is_some() {
            let mut chan = self.netchan.take().expect("checked is_some");
            let outcome = chan.receive_one(&mut self.transport, now);
            self.netchan = Some(chan);
            match outcome {
                Some(w2_b055::ProcessOutcome::Accepted(payload)) => {
                    self.received_packets += 1;
                    self.last_incoming_from = self.remote_adr;
                    self.last_incoming_payload = payload;
                    self.last_process_outcome = Some("accepted".to_string());
                }
                Some(other) => {
                    self.last_process_outcome = Some(format!("{other:?}"));
                }
                None => {}
            }
        } else if let Some((from, data)) = self.transport.recv_packet(w2_b055::NetSrc::Client) {
            self.received_packets += 1;
            self.last_incoming_from = Some(w055_to_netaddr(&from));
            self.last_incoming_payload = data;
            self.last_process_outcome = Some("raw".to_string());
        }
    }
    fn connectionless_engine(&mut self, kind: ConnectionlessKind) {
        self.connectionless_log.push(kind);
    }
    fn init_engine(&mut self) {
        self.init_engine_calls += 1;
        if self.cmds.commands().is_empty() {
            self.cmds.cmd_init("xash3d");
        }
        if self.cvars.is_empty() {
            let mut shim = CvarCmdShim { cmds: &mut self.cmds, messages: &mut self.messages };
            self.cvars.init(&mut shim);
        }
    }
    fn shutdown_engine(&mut self) {
        self.shutdown_engine_calls += 1;
        self.cmds.cmd_shutdown();
    }
    fn ui_set_active_menu(&mut self, on: bool) {
        self.menu_active = on;
        self.ui_menu_calls += 1;
    }
    fn write_config_now(&mut self) {
        // Cvar_WriteVariables (w2_b043 reconstruction) -> FS config.cfg.
        let text = self.cvars.write_variables();
        self.last_config_write_ok = self.fs.write_file("config.cfg", text.as_bytes());
        if self.last_config_write_ok {
            self.config_writes += 1;
        }
    }
    fn write_packet_bytes(&mut self) {
        self.write_packet_calls += 1;
        if self.netchan.is_some() {
            let mut chan = self.netchan.take().expect("checked is_some");
            let now = self.realtime_now();
            chan.transmit(&mut self.transport, &[], now);
            self.netchan = Some(chan);
        } else if !self.staged_bytes.is_empty() {
            if let Some(adr) = self.remote_adr {
                let data = std::mem::take(&mut self.staged_bytes);
                self.transport
                    .send_packet(w2_b055::NetSrc::Client, &netaddr_to_w055(adr), &data);
                self.sent_packets += 1;
            }
        }
    }

    // -- cvar queries -----------------------------------------------------------
    fn cvar_int(&self, name: &str) -> i32 {
        self.cvars.variable_integer(name)
    }
    fn cvar_float(&self, name: &str) -> f32 {
        self.cvars.variable_value(name)
    }
    fn cvar_string(&self, name: &str) -> String {
        self.cvars.variable_string(name).to_string()
    }
    fn cvar_has_userinfo(&self, name: &str) -> bool {
        self.cvars
            .find(name)
            .map(|c| c.flags & w2_b043::CVAR_USERINFO != 0)
            .unwrap_or(false)
    }
    fn set_cvar_userinfo(&mut self, name: &str, on: bool) {
        if self.cvars.find(name).is_none() {
            return;
        }
        if on {
            self.cvars.or_flags(name, w2_b043::CVAR_USERINFO);
        } else {
            let (s, f) = {
                let c = self.cvars.find(name).expect("checked");
                (c.string.clone(), c.flags)
            };
            let mut shim = CvarCmdShim { cmds: &mut self.cmds, messages: &mut self.messages };
            self.cvars.full_set(&mut shim, name, &s, f & !w2_b043::CVAR_USERINFO);
        }
    }
    fn set_cvar_read_only(&mut self, name: &str, value: &str, readonly: bool) {
        let cur = self.cvars.find(name).map(|c| c.flags).unwrap_or(0);
        let flags = if readonly {
            cur | w2_b043::CVAR_READ_ONLY
        } else {
            cur & !w2_b043::CVAR_READ_ONLY
        };
        let mut shim = CvarCmdShim { cmds: &mut self.cmds, messages: &mut self.messages };
        self.cvars.full_set(&mut shim, name, value, flags);
    }
    fn set_userinfo_modified(&mut self, v: bool) {
        self.userinfo_modified = v;
    }
    fn userinfo_string(&self) -> String {
        self.cvars.info_string(w2_b043::CVAR_USERINFO)
    }
    fn game_folder(&self) -> String {
        self.game_folder_name.clone()
    }
    fn app_version(&self) -> String {
        self.app_version_string.clone()
    }
    fn build_num(&self) -> i32 {
        self.build_number
    }
    fn build_os(&self) -> String {
        self.build_os_string.clone()
    }
    fn build_arch(&self) -> String {
        self.build_arch_string.clone()
    }
    fn id_md5(&self) -> String {
        self.id_md5_string.clone()
    }
    fn update_backup(&self) -> i32 {
        self.update_backup_value
    }
    fn precache_spawn_count(&self) -> i32 {
        self.spawn_count_for_precache
    }

    // -- address / net ------------------------------------------------------------
    fn parse_address(&self, s: &str) -> Option<NetAddr> {
        parse_net_address(s)
    }
    fn parse_address_nb(&self, s: &str) -> (i32, NetAddr) {
        match parse_net_address(s) {
            Some(a) => (1, a),
            None => (0, NetAddr::default()),
        }
    }
    fn net_config(&mut self, allow_remote: bool, _nat: bool) {
        // Recording only, plus broadcast enabled for LAN scans/sends.
        let _ = allow_remote;
        let _ = self.transport.socket.set_broadcast(true);
    }
    fn send_out_of_band(&mut self, adr: NetAddr, text: &str) {
        let playback = self.own_cls.demoplayback;
        w2_b055::netchan_out_of_band_print(
            &mut self.transport,
            w2_b055::NetSrc::Client,
            &netaddr_to_w055(adr),
            text,
            playback,
        );
        self.sent_packets += 1;
    }
    fn send_packet_bytes(&mut self, adr: NetAddr, data: &[u8]) {
        // NET_SendPacket: raw datagram, no NetChan sequencing/prefix.
        self.transport
            .send_packet(w2_b055::NetSrc::Client, &netaddr_to_w055(adr), data);
        self.sent_packets += 1;
    }
    fn send_rcon_payload(&mut self, payload: &[u8]) {
        if let Some(adr) = self.remote_adr {
            self.send_packet_bytes(adr, payload);
        }
    }
    fn send_to_masters(&mut self, data: &[u8]) -> bool {
        self.masters_attempts += 1;
        match self.master_adr {
            Some(adr) => {
                self.send_packet_bytes(adr, data);
                true
            }
            None => false,
        }
    }
    fn send_connect_packet_engine(&mut self) {
        let mut cls = std::mem::take(&mut self.own_cls);
        cl_send_connect_packet_state(self, &mut cls);
        self.own_cls = cls;
    }
    fn check_for_resend_engine(&mut self) {
        let mut cls = std::mem::take(&mut self.own_cls);
        cl_check_for_resend(self, &mut cls);
        self.own_cls = cls;
    }
    fn read_packets_engine(&mut self) {
        let cls = std::mem::take(&mut self.own_cls);
        let mut cl = std::mem::take(&mut self.own_cl);
        let backup = self.update_backup_value;
        cl_read_packets_state(self, &cls, &mut cl, backup);
        self.own_cls = cls;
        self.own_cl = cl;
    }

    // -- engine / misc seams ---------------------------------------------------------
    fn server_running(&self) -> bool {
        self.server_running_flag
    }
    fn shutdown_local_server(&mut self) {
        self.server_running_flag = false;
    }
    fn disconnect_engine(&mut self) {
        self.disconnect_engine_calls += 1;
        self.netchan = None;
        self.remote_adr = None;
    }
    fn http_clear(&mut self) {
        self.http_clear_calls += 1;
    }
    fn stop_all_sounds(&mut self) {
        self.stop_all_sounds_calls += 1;
    }
    fn clear_netchan_engine(&mut self) {
        self.clear_netchan_calls += 1;
        if let Some(chan) = &mut self.netchan {
            chan.message.clear();
            chan.clear();
        }
        self.staged_bytes.clear();
    }
    fn write_stringcmd_engine(&mut self, s: &str) {
        self.stringcmd_log.push(s.to_string());
        if let Some(chan) = &mut self.netchan {
            // BF_WriteByte(clc_stringcmd) + BF_WriteString into netchan.message.
            chan.message.write_byte(CLC_STRINGCMD);
            chan.message.write_string(s);
        } else {
            self.staged_bytes.push(CLC_STRINGCMD);
            self.staged_bytes.extend_from_slice(s.as_bytes());
            self.staged_bytes.push(0);
        }
    }
    fn startup_demo_header(&mut self) {
        self.startup_demo_calls += 1;
    }
    fn next_movie(&mut self) {
        self.next_movie_calls += 1;
    }
    fn predict_movement(&mut self) {
        self.predict_calls += 1;
    }
    fn set_cheat_state_engine(&mut self, on: bool) {
        let mut shim = CvarCmdShim { cmds: &mut self.cmds, messages: &mut self.messages };
        self.cvars.set_cheat_state(&mut shim, on);
    }
    fn third_person_engine(&mut self) {
        self.third_person_calls += 1;
    }
    fn menu_frame_engine(&mut self, _realtime: f64, _frametime: f64, _demoplayback: bool, _demorecording: bool) {
        self.menu_frame_calls += 1;
    }
    fn vgui_run_frame(&mut self) {
        self.vgui_calls += 1;
    }
    fn game_frame_engine(&mut self, _frametime: f64) {
        self.game_frame_calls += 1;
    }
    fn vid_check_changes(&mut self) {
        self.vid_check_calls += 1;
        // VID_CheckChanges по сути C: текущий режим против сохранённого.
        // Окно/контекст здесь НЕ пересоздаём — это шов владельца окна;
        // смена только фиксируется счётчиком + сообщением в лог хоста.
        let mode = self.current_vid_mode();
        match self.stored_vid_mode {
            None => self.stored_vid_mode = Some(mode),
            Some(prev) if prev != mode => {
                self.vid_mode_changes += 1;
                self.stored_vid_mode = Some(mode);
                self.messages.push(format!(
                    "VID_CheckChanges: video mode {}x{} fullscreen={} vsync={} changed (window recreation is the window-owner seam)\n",
                    mode.width, mode.height, mode.fullscreen, mode.vsync
                ));
            }
            Some(_) => {}
        }
    }
    fn update_screen_engine(&mut self) {
        self.screen_update_calls += 1;
        // Headless-контракт: без инициализации или без текущего внешнего
        // GL-контекста (gl_enabled ставит владелец окна) — ни одного GL-вызова.
        // STATE SYNC FIX: gate смотрит own_cls — внешний host обязан
        // синкать его через `sync_external_cls` после cl_init / каждый кадр
        // до update (иначе cl_init на external cls не виден здесь никогда).
        // Причина пропуска фиксируется в `render_skip_reason`; приоритет —
        // not_initialized (проверяется первым).
        if !self.own_cls.initialized {
            self.render_skip_reason = Some("not_initialized");
            return;
        }
        if !self.gl_enabled {
            self.render_skip_reason = Some("gl_disabled");
            return;
        }
        self.render_skip_reason = None;
        // MAIN MENU: построение при первом кадре; ESC/ключи обрабатывает
        // инпут-шов хоста (keys_down) в step_menu ниже. При активном меню
        // физика игрока на паузе (как C: игра не шагает под меню).
        self.ensure_main_menu();
        self.step_menu_input();
        if !self.menu_active {
            // PLAYER PHYSICS: шаг перед кадром (инпут из pump_sdl хоста).
            self.step_player();
        }
        self.draw_gl_frame();
    }
    fn render_audio_engine(&mut self) {
        self.audio_render_calls += 1;
        // SOUND: lazy init один раз. По умолчанию NullSink (тихо, без
        // устройства) — реальный SDL-аудио только по явному env-флагу
        // XASH_RUST_SDL_SOUND=1 (иначе сюрпризы в колонках на тестах).
        if !self.sound_init_done {
            self.sound_init_done = true;
            if std::env::var_os("XASH_RUST_SDL_SOUND").is_some() {
                let mut e: w3_b030::SoundEngine<w3_b030::RealSoundBackend> =
                    w3_b030::SoundEngine::new(w3_b030::SoundBackendCore::<w3_b030::SdlSink>::with_sdl());
                let _ = e.init();
                self.sound_sdl = Some(e);
            } else {
                let mut e = w3_b030::SoundEngine::new(w3_b030::SoundBackendCore::<w3_b030::NullSink>::with_null());
                let _ = e.init();
                self.sound = Some(e);
            }
        }
        let fd = w3_b030::ViewParams {
            vieworg: self.view_state.origin,
            viewangles: self.view_state.angles,
            simvel: self.view_state.velocity,
            frametime: self.frametime() as f32,
            waterlevel: 0,
            paused: self.menu_active,
            viewentity: 0,
        };
        if let Some(e) = self.sound.as_mut() {
            e.render_frame(Some(&fd));
        }
        if let Some(e) = self.sound_sdl.as_mut() {
            e.render_frame(Some(&fd));
        }
    }
    fn decay_lights_engine(&mut self) {
        self.decay_lights_calls += 1;
    }
    fn run_cinematic_engine(&mut self) {
        self.cinematic_calls += 1;
    }
    fn run_console_engine(&mut self) {
        self.console_calls += 1;
        self.cmds.cbuf_execute();
    }
    fn write_gl_video_config_engine(&mut self) {
        self.gl_video_config_calls += 1;
    }
}

// ===========================================================================
// RUNTIME WORLD MODEL: w2_b054::BrushModel -> w3_b020::Model
// ===========================================================================
//
// Мост между загрузчиком BSP (model.c, w2_b054) и рендером поверхностей
// (gl_rsurf.c, w3_b020). Конверсия явная, поле-в-поле, без transmute:
// копируются только поля с одинаковой семантикой по обе стороны;
// отсутствующие на целевой стороне поля пропуск/zero-fill задокументированы
// ниже по каждому типу и в SUMMARY (таблица "RUNTIME WORLD MODEL").
//
// Ключевые решения по полям без прямого аналога:
// - `Surface::polys` пуста: вершинных texcoords в BrushModel нет в принципе —
//   их строит ленивый prep хоста (w3_b020 gl_build_polygon_from_surface /
//   gl_subdivide_surface) из texinfo.vecs + texturemins + геометрии рёбер.
// - `Surface::samples_offset`: `light_sample_ofs` verbatim при Some;
//   None -> sentinel `lightdata.len()` (не 0!), чтобы
//   `Model::surface_samples` вернул пустой срез, а не чужие сэмплы.
// - `Surface::light_s/light_t/lightmaptexturenum/cached_light/dlight*`:
//   runtime-состояние w3_b020 (аллокатор световых карт заполняет при
//   построении), на загрузке нули. `Model::extras` — параллельный default
//   на каждую поверхность (surf_info_mut всё равно достроит).
// - `Model::firstmodelsurface/nummodelsurfaces`: из submodel_views[0]
//   (фолбэк submodels[0]); -1/отрицательные клампятся в 0.
// - Текстуры: `gl_texturenum u32 -> i32` bit-preserving cast (GLuint->GLint);
//   `fb/nm u16` — saturating сужение (значения >u16::MAX обрежутся в MAX).
// - `MTexInfo::mipadjust` — пропущен: в w3_b020 поля нет (mip-смещение
//   загрузчика, rsurf его не потребляет). `TextureInfo` без `dt_*` на
//   стороне w2_b054: `dt_texturenum=0`.
// Model-level skip целиком (нет полей-мишеней): version, world (WorldInfo:
//   lm_sample_size/block_size в prep хоста идут дефолтами SubdivideCtx),
//   visdata/pas_data (PVS/PHS — в w3_b020 нет), entities, hulls/clipnodes
//   (коллизия), numclipnodes/numframes/numleafs, flags, wadlist,
//   max_surfaces, submodels/submodel_views сверх пары first/num выше,
//   MEdge::cached_edge_offset, MLeaf::compressed_vis_ofs/
//   compressed_pas_ofs/ambient_sound_level (нет полей-мишеней;
//   marksurfaces листа резолвится из firstmarksurface/nummarksurfaces).

/// `maps/<map>.bsp`: ведущий `maps/` не дублируется, `.bsp` дописывается,
/// слэши нормализуются. Пустое имя / голый `*submodel` -> None.
fn world_map_path(map_name: &str) -> Option<String> {
    let trimmed = map_name.trim().replace('\\', "/");
    let p = trimmed.trim_start_matches('/');
    if p.is_empty() || p.starts_with('*') {
        return None;
    }
    let with_dir = if p == "maps" || p.starts_with("maps/") {
        p.to_string()
    } else {
        format!("maps/{p}")
    };
    if with_dir.to_ascii_lowercase().ends_with(".bsp") {
        Some(with_dir)
    } else {
        Some(format!("{with_dir}.bsp"))
    }
}

fn brush_plane_to_rsurf(p: &w2_b054::MPlane) -> w3_b020::Plane {
    w3_b020::Plane {
        normal: p.normal,
        dist: p.dist,
        ty: p.typ,
        signbits: p.signbits,
    }
}

/// MAIN MENU: бэкенд меню поверх cvar/команд/FS хоста (W2-B019 shim).
/// PIC-вызовы рисует сам бэкенд через w3_b003 RealGl (орто ставит кадр).
struct MenuBackendShim<'a> {
    host: &'a mut RealClientHost,
}
impl<'a> w3_b127::FontBackend for MenuBackendShim<'a> {}
impl<'a> w3_b127::UiBackend for MenuBackendShim<'a> {
    fn screen_width(&self) -> f32 { self.host.effective_vid_size().0 as f32 }
    fn screen_height(&self) -> f32 { self.host.effective_vid_size().1 as f32 }
    fn time(&self) -> f64 { self.host.realtime_now() }
    fn fill_rgba(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, g: i32, b: i32, a: i32) {
        use w3_b003::GlBackend as _;
        self.host.gl.color4f(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0);
        self.host.gl.begin(w3_b003::GL_QUADS);
        self.host.gl.vertex2f(x as f32, y as f32);
        self.host.gl.vertex2f((x + w) as f32, y as f32);
        self.host.gl.vertex2f((x + w) as f32, (y + h) as f32);
        self.host.gl.vertex2f(x as f32, (y + h) as f32);
        self.host.gl.end();
    }
    fn pic_load(&mut self, name: &str) -> i32 {
        // Декод делает MenuPicBackend снаружи; здесь только честный промах
        // (inner pic_load B127 не зовём — id принадлежит MenuPicBackend).
        let _ = name;
        0
    }
    fn pic_set(&mut self, h: i32, r: i32, g: i32, b: i32, a: i32) {
        use w3_b003::GlBackend as _;
        self.host.menu_pic_current = h;
        if let Some(&tex) = self.host.menu_gl_textures.get(&h) {
            // Прямой GL-bind: у w3_b003 RealGl bind_texture идёт через
            // trait-метод с другим именем; здесь — локальный FFI.
            #[link(name = "GL")]
            extern "C" {
                fn glBindTexture(target: u32, texture: u32);
            }
            unsafe { glBindTexture(0x0DE1, tex) };
        }
        self.host.gl.color4f(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0);
    }
    fn pic_draw(&mut self, x: i32, y: i32, w: i32, h: i32) {
        // Текстура текущего pic_set уже забиндена в host.gl (upload_menu_pics
        // + bind в pic_set обёртке ниже через gl_textures[current]).
        use w3_b003::GlBackend as _;
        let tex = self.host.menu_gl_textures.get(&self.host.menu_pic_current).copied();
        let (tu0, tv0, tu1, tv1) = match tex {
            Some(_) => (0.0, 0.0, 1.0, 1.0),
            None => (0.0, 0.0, 0.0, 0.0),
        };
        if tex.is_none() {
            // Фолбэк-блок как раньше (файлов pic в CS16 нет — честный мисс).
            self.host.gl.color4f(0.75, 0.78, 0.85, 1.0);
        }
        self.host.gl.begin(w3_b003::GL_QUADS);
        self.host.gl.tex_coord2f(tu0, tv0);
        self.host.gl.vertex2f(x as f32, y as f32);
        self.host.gl.tex_coord2f(tu1, tv0);
        self.host.gl.vertex2f((x + w) as f32, y as f32);
        self.host.gl.tex_coord2f(tu1, tv1);
        self.host.gl.vertex2f((x + w) as f32, (y + h) as f32);
        self.host.gl.tex_coord2f(tu0, tv1);
        self.host.gl.vertex2f(x as f32, (y + h) as f32);
        self.host.gl.end();
    }
    fn client_cmd(&mut self, cmd: &str) {
        self.host.cmds.cbuf_add_text(cmd);
    }
    fn print_msg(&mut self, msg: &str) {
        self.host.messages.push(msg.to_string());
    }
}
impl<'a> w3_b127::main_menu::MainMenuBackend for MenuBackendShim<'a> {
    fn cl_active_live(&self) -> bool { self.host.own_cls.initialized }
    fn localize(&self, s: &str) -> String { s.to_string() }
    fn get_cvar_float_named(&self, name: &str) -> f32 { self.host.cvars.variable_value(name) }
    fn cvar_set_value(&mut self, name: &str, v: f32) {
        let mut shim = CvarCmdShim { cmds: &mut self.host.cmds, messages: &mut self.host.messages };
        let _ = self.host.cvars.set_float(&mut shim, name, v);
    }
    fn host_end_game(&mut self, _reason: &str) {}
    fn play_background_track_stop(&mut self) {}
    fn check_game_dll(&self) -> bool { false }
    fn shell_execute_url(&mut self, _url: &str) {}
    fn preview_url(&self) -> String { String::new() }
    fn close_menu(&mut self) { self.host.menu_active = false; }
    fn set_active_menu(&mut self, on: bool) { self.host.menu_active = on; }
    fn key_set_dest_menu(&mut self, _dest: i32) {}
    fn show_menu(&mut self, name: &str) {
        self.host.messages.push(format!("menu:{name}"));
    }
}

/// ENTITY TEST: аплоад RGBA текстуры на w3_b023::RealStudioGl напрямую
/// (трейтовый load_texture ест только TGA). Локальный FFI-поднабор.
#[allow(clippy::too_many_arguments)]
fn upload_rgba_texture(gl: &mut w3_b023::RealStudioGl, w: i32, h: i32, rgba: &[u8]) -> i32 {
    if w <= 0 || h <= 0 || rgba.is_empty() {
        return 0;
    }
    #[link(name = "GL")]
    extern "C" {
        fn glGenTextures(n: i32, textures: *mut u32);
        fn glBindTexture(target: u32, texture: u32);
        fn glTexParameteri(target: u32, pname: u32, param: i32);
        fn glTexImage2D(
            target: u32,
            level: i32,
            internal_format: i32,
            width: i32,
            height: i32,
            border: i32,
            format: u32,
            ty: u32,
            pixels: *const std::ffi::c_void,
        );
    }
    unsafe {
        let mut id: u32 = 0;
        glGenTextures(1, &mut id);
        if id == 0 {
            return 0;
        }
        glBindTexture(0x0DE1, id);
        glTexParameteri(0x0DE1, 0x2802, 0x2901); // WRAP_S REPEAT
        glTexParameteri(0x0DE1, 0x2803, 0x2901);
        glTexParameteri(0x0DE1, 0x2800, 0x2601); // MAG LINEAR
        glTexParameteri(0x0DE1, 0x2801, 0x2601);
        glTexImage2D(0x0DE1, 0, 0x1908, w, h, 0, 0x1908, 0x1401, rgba.as_ptr().cast());
        let _ = gl;
        id as i32
    }
}

/// MAIN MENU PIC: поднять в GL декодированные картинки MenuPicBackend,
/// которых ещё нет в текущей сессии (по id). Id MapPicBackend ведём сами
/// в host.menu_gl_textures через shim.gl_textures (акцессор ниже).
trait PicInnerGl {
    fn as_gl_textures(&self) -> &std::collections::HashMap<i32, u32>;
    fn as_gl_textures_mut(&mut self) -> &mut std::collections::HashMap<i32, u32>;
}
impl<'a> PicInnerGl for MenuBackendShim<'a> {
    fn as_gl_textures(&self) -> &std::collections::HashMap<i32, u32> {
        &self.host.menu_gl_textures
    }
    fn as_gl_textures_mut(&mut self) -> &mut std::collections::HashMap<i32, u32> {
        &mut self.host.menu_gl_textures
    }
}
fn upload_menu_pics<B: w3_b127::UiBackend + PicInnerGl, S: w3_b127::PicSource>(
    pic: &mut w3_b127::MenuPicBackend<B, S>,
) {
    // Декодированные картинки лежат в pic.decoded (id -> DecodedImage).
    let pending: Vec<i32> = pic.decoded.keys().copied().collect();
    for id in pending {
        if pic.inner.as_gl_textures().contains_key(&id) {
            continue;
        }
        let Some(img) = pic.decoded.get(&id).cloned() else { continue };
        let tex = {
            #[link(name = "GL")]
            extern "C" {
                fn glGenTextures(n: i32, textures: *mut u32);
                fn glBindTexture(target: u32, texture: u32);
                fn glTexParameteri(target: u32, pname: u32, param: i32);
                fn glTexImage2D(
                    target: u32,
                    level: i32,
                    internal_format: i32,
                    width: i32,
                    height: i32,
                    border: i32,
                    format: u32,
                    ty: u32,
                    pixels: *const std::ffi::c_void,
                );
            }
            unsafe {
                let mut t: u32 = 0;
                glGenTextures(1, &mut t);
                if t == 0 {
                    continue;
                }
                glBindTexture(0x0DE1, t);
                glTexParameteri(0x0DE1, 0x2802, 0x812F); // WRAP_S CLAMP_TO_EDGE
                glTexParameteri(0x0DE1, 0x2803, 0x812F);
                glTexParameteri(0x0DE1, 0x2800, 0x2601);
                glTexParameteri(0x0DE1, 0x2801, 0x2601);
                glTexImage2D(
                    0x0DE1,
                    0,
                    0x1908,
                    img.w,
                    img.h,
                    0,
                    0x1908,
                    0x1401,
                    img.rgba.as_ptr().cast(),
                );
                t
            }
        };
        if tex != 0 {
            pic.inner.as_gl_textures_mut().insert(id, tex);
        }
    }
}

fn brush_color_to_rsurf(c: &w2_b054::Color24) -> w3_b020::Color24 {
    w3_b020::Color24 { r: c.r, g: c.g, b: c.b }
}

/// WORLD VIEW: (origin, angles) первого спавна игрока из entity-лампа.
/// Ищет блоки `{...}` с `info_player_start` (предпочтение), иначе
/// `info_player_deathmatch`; ключи `"origin"` (3 числа) и `"angles"`
/// (pitch yaw roll) либо `"angle"` (yaw). Нет спавна — None (камера
/// остаётся дефолтной). Парсинг строковый, без аллокаций на блок.
pub fn player_start_from_entities(entities: &[u8]) -> Option<([f32; 3], [f32; 3])> {
    let text = String::from_utf8_lossy(entities);
    let get3 = |block: &str, key: &str| -> Option<[f32; 3]> {
        let pat = format!("\"{key}\"");
        let at = block.find(&pat)? + pat.len();
        let rest = block[at..].trim_start();
        let rest = rest.strip_prefix('"')?;
        let end = rest.find('"')?;
        let mut nums = rest[..end].split_whitespace().filter_map(|s| s.parse::<f32>().ok());
        Some([nums.next()?, nums.next()?, nums.next().unwrap_or(0.0)])
    };
    let get1 = |block: &str, key: &str| -> Option<f32> {
        let pat = format!("\"{key}\"");
        let at = block.find(&pat)? + pat.len();
        let rest = block[at..].trim_start();
        let rest = rest.strip_prefix('"')?;
        let end = rest.find('"')?;
        rest[..end].trim().parse::<f32>().ok()
    };
    let mut deathmatch: Option<([f32; 3], [f32; 3])> = None;
    for block in text.split('{').skip(1) {
        let block = match block.split('}').next() {
            Some(b) => b,
            None => continue,
        };
        let is_start = block.contains("\"info_player_start\"");
        let is_dm = block.contains("\"info_player_deathmatch\"");
        if !is_start && !is_dm {
            continue;
        }
        let org = match get3(block, "origin") {
            Some(o) => o,
            None => continue,
        };
        let ang = if let Some(a) = get3(block, "angles") {
            a
        } else if let Some(yaw) = get1(block, "angle") {
            [0.0, yaw, 0.0]
        } else {
            [0.0, 0.0, 0.0]
        };
        if is_start {
            return Some((org, ang));
        }
        if deathmatch.is_none() {
            deathmatch = Some((org, ang));
        }
    }
    deathmatch
}

// ===========================================================================
// WORLD VIS FIX: видимость (mark-all) + плейсхолдер-текстуры
// ===========================================================================

/// WORLD VIS FIX (A): пометить ВСЕ узлы и листья модели текущим
/// `framecount` (= `WorldWalkCtx.visframecount` в `draw_world_frame_with`).
/// Это fallback-семантика C `R_MarkLeaves` при отсутствии валидного PVS
/// (novis / нет visdata / нет viewleaf — ветка `MarkedAll` в
/// `w3_b020::apply_mark_leaves` делает ровно то же, кроме пропуска
/// solid-листа `leafs[0]`: здесь помечаются и он — вреда нет, walk и так
/// отбраковывает solid-листья по contents раньше проверки visframe).
/// Поверхности не трогаются: `recursive_inner` сама ставит
/// `surface.visframe = framecount` по marksurfaces посещённых листьев.
/// Без этой маркировки конвертированный BSP (visframe=0 везде) не проходит
/// гейт `visframe != visframecount` — корень серого экрана.
/// SKYBOX: значение ключа из первого entity-блока (worldspawn — первый
/// блок лампа), строки через `"key" "value"`. None при отсутствии.
pub fn entity_key_value(entities: &[u8], key: &str) -> Option<String> {
    let text = String::from_utf8_lossy(entities);
    let block = text.split('{').nth(1)?;
    let block = block.split('}').next()?;
    let pat = format!("\"{key}\"");
    let at = block.find(&pat)? + pat.len();
    let rest = block[at..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// SKYBOX: хук w3_b020, который только собирает индексы sky-поверхностей;
/// вершины коллектору скармливает уже интегратор после walk (хук модель
/// не получает — как в C макете R_AddSkyBoxSurface по цепочке).
struct SkyHook {
    sky_surfaces: Vec<usize>,
}
impl SkyHook {
    fn new() -> Self {
        Self { sky_surfaces: Vec::new() }
    }
}
impl w3_b020::SurfaceHooks for SkyHook {
    fn add_sky_box_surface(&mut self, surf_idx: usize) {
        self.sky_surfaces.push(surf_idx);
    }
}

/// SKYBOX: newtype-обёртка над w3_b020::GlBackend под w3_b025::Sky020Gl
/// (orphan rule: оба трейта чужие, обёртка локальна).
struct SkyWrap<'a, G: w3_b020::GlBackend>(&'a mut G);
impl<G: w3_b020::GlBackend> w3_b025::Sky020Gl for SkyWrap<'_, G> {
    fn bind_texture(&mut self, tmu: i32, texnum: i32) { self.0.bind_texture(tmu, texnum); }
    fn disable(&mut self, cap: &str) { self.0.disable(cap); }
    fn enable(&mut self, cap: &str) { self.0.enable(cap); }
    fn tex_env_mode(&mut self, mode: &str) { self.0.tex_env_mode(mode); }
    fn begin_polygon(&mut self) { self.0.begin_polygon(); }
    fn end_polygon(&mut self) { self.0.end_polygon(); }
    fn tex_coord2f(&mut self, s: f32, t: f32) { self.0.tex_coord2f(s, t); }
    fn vertex3fv(&mut self, v: [f32; 3]) { self.0.vertex3fv(v); }
    fn depth_func(&mut self, func: &str) { self.0.depth_func(func); }
    fn depth_mask(&mut self, on: bool) { self.0.depth_mask(on); }
}

pub fn mark_all_visible(model: &mut w3_b020::Model, framecount: i32) {
    for node in model.nodes.iter_mut() {
        node.visframe = framecount;
    }
    for leaf in model.leafs.iter_mut() {
        leaf.visframe = framecount;
    }
}

/// WORLD VIS FIX (B): RGBA-буфер серой шахматки 8px для плейсхолдера.
/// Размер — `tex.width x tex.height`, кламп 1..256 по каждой оси (пустой
/// размер текстуры в BSP -> 1; гигантские — режем, это временная заглушка,
/// а не финальный miptex-путь). Возвращает (ширина, высота, пиксели RGBA).
pub fn placeholder_texture_rgba(width: u32, height: u32) -> (i32, i32, Vec<u8>) {
    let w = width.clamp(1, 256);
    let h = height.clamp(1, 256);
    let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
    for y in 0..h {
        for x in 0..w {
            let light = ((x / 8) + (y / 8)) % 2 == 0;
            let v: u8 = if light { 200 } else { 120 };
            pixels.extend_from_slice(&[v, v, v, 255]);
        }
    }
    (w as i32, h as i32, pixels)
}

/// WORLD VIS FIX (B): для каждой текстуры модели с `gl_texturenum == 0`
/// (NoTextureLoader при парсе BSP оставляет 0; реального miptex-декодера
/// на этом пути нет — пиксели w2_b054 не сохраняет) загрузить плейсхолдер
/// через `GlBackend::load_texture_internal` переданного бэкенда (у
/// `w3_b020::RealGl` это настоящий glGenTextures/glTexImage2D) и записать
/// вернувшийся GL-номер обратно в `TextureDef`. Bind текстуры 0 без
/// аплоада = incomplete texture = чёрные фрагменты, плейсхолдер это
/// чинит минимально; настоящие пиксели — отдельный декодер-проход.
/// Возвращает число успешно загруженных текстур; бэкенд, вернувший 0
/// (нет контекста / RecordingGl::default на первом вызове), оставляет
/// номер нулевым — следующий кадр повторит попытку.
pub fn upload_missing_world_textures<G: w3_b020::GlBackend>(
    gl: &mut G,
    model: &mut w3_b020::Model,
) -> usize {
    let mut uploaded = 0usize;
    for slot in model.textures.iter_mut() {
        let Some(tex) = slot.as_mut() else { continue };
        if tex.gl_texturenum != 0 {
            continue;
        }
        let (w, h, pixels) = placeholder_texture_rgba(tex.width, tex.height);
        let name = tex.name.clone();
        let texnum = gl.load_texture_internal(&name, w, h, &pixels);
        if texnum != 0 {
            tex.gl_texturenum = texnum;
            uploaded += 1;
        }
    }
    uploaded
}

/// Конверсия загруженного BSP (w2_b054::BrushModel) в рендер-модель
/// gl_rsurf (w3_b020::Model). Битые индексы (plane/texinfo/texture вне
/// диапазону) не паникуют: plane -> default, texinfo -> default
/// (texture None), texture-индекс вне textures -> None.
pub fn brush_to_render_model(brush: &w2_b054::BrushModel) -> w3_b020::Model {
    let plane_at = |idx: usize| -> w3_b020::Plane {
        brush
            .planes
            .get(idx)
            .map(brush_plane_to_rsurf)
            .unwrap_or_default()
    };

    let textures: Vec<Option<w3_b020::TextureDef>> = brush
        .textures
        .iter()
        .map(|t| {
            Some(w3_b020::TextureDef {
                name: t.name.clone(),
                width: t.width,
                height: t.height,
                gl_texturenum: t.gl_texturenum as i32,
                anim_total: t.anim_total,
                anim_min: t.anim_min,
                anim_max: t.anim_max,
                anim_next: t.anim_next,
                alternate_anims: t.alternate_anims,
                fb_texturenum: u16::try_from(t.fb_texturenum).unwrap_or(u16::MAX),
                dt_texturenum: 0, // в w2_b054 поля нет — zero-fill
                nm_texturenum: u16::try_from(t.nm_texturenum).unwrap_or(u16::MAX),
                xscale: 1.0, // в w2_b054 поля нет — TextureDef::default
                yscale: 1.0,
            })
        })
        .collect();

    let lightdata_len = brush.lightdata.len();
    let surfaces: Vec<w3_b020::Surface> = brush
        .surfaces
        .iter()
        .map(|s| {
            let texinfo = match brush.texinfo.get(s.texinfo) {
                Some(ti) => w3_b020::TexInfoDef {
                    vecs: ti.vecs,
                    texture: if ti.texture < brush.textures.len() {
                        Some(ti.texture)
                    } else {
                        None // висячий индекс — как «нет текстуры» в w3_b020
                    },
                    flags: ti.flags,
                },
                None => w3_b020::TexInfoDef::default(),
            };
            w3_b020::Surface {
                visframe: s.visframe,
                plane: plane_at(s.plane),
                flags: s.flags as u32, // bit-preserving: SURF_REFLECT (1<<31) целый
                firstedge: s.firstedge,
                numedges: s.numedges,
                texturemins: s.texturemins,
                extents: s.extents,
                light_s: 0, // runtime w3_b020 (lightmap alloc)
                light_t: 0,
                polys: Vec::new(), // построит ленивый prep хоста
                texinfo,
                dlightframe: 0,
                dlightbits: 0,
                lightmaptexturenum: 0,
                styles: s.styles,
                cached_light: [0; w3_b020::MAXLIGHTMAPS],
                samples_offset: s.light_sample_ofs.unwrap_or(lightdata_len),
                has_decals: false,
            }
        })
        .collect();

    let nodes: Vec<w3_b020::BspNode> = brush
        .nodes
        .iter()
        .map(|n| w3_b020::BspNode {
            contents: n.contents,
            visframe: n.visframe,
            minmaxs: n.minmaxs,
            parent: n.parent,
            plane: plane_at(n.plane),
            children: [
                match n.children[0] {
                    w2_b054::TreeRef::Node(i) => w3_b020::NodeRef::Node(i),
                    w2_b054::TreeRef::Leaf(i) => w3_b020::NodeRef::Leaf(i),
                },
                match n.children[1] {
                    w2_b054::TreeRef::Node(i) => w3_b020::NodeRef::Node(i),
                    w2_b054::TreeRef::Leaf(i) => w3_b020::NodeRef::Leaf(i),
                },
            ],
            firstsurface: n.firstsurface as usize,
            numsurfaces: n.numsurfaces as usize,
        })
        .collect();

    let leafs: Vec<w3_b020::BspLeaf> = brush
        .leafs
        .iter()
        .map(|l| {
            let num = l.nummarksurfaces.max(0) as usize;
            let marksurfaces = (0..num)
                .filter_map(|j| brush.marksurfaces.get(l.firstmarksurface + j))
                .map(|&si| si as usize)
                .collect();
            w3_b020::BspLeaf {
                contents: l.contents,
                visframe: l.visframe,
                minmaxs: l.minmaxs,
                parent: l.parent,
                marksurfaces,
                has_efrags: false, // runtime w3_b020
            }
        })
        .collect();

    let (firstmodelsurface, nummodelsurfaces) = if let Some(v) = brush.submodel_views.first() {
        (
            v.firstmodelsurface.max(0) as usize,
            v.nummodelsurfaces.max(0) as usize,
        )
    } else if let Some(sm) = brush.submodels.first() {
        (sm.firstface.max(0) as usize, sm.numfaces.max(0) as usize)
    } else {
        (0, 0)
    };

    w3_b020::Model {
        name: brush.name.clone(),
        is_brush: true,
        is_submodel: brush.name.starts_with('*'),
        mins: brush.mins,
        maxs: brush.maxs,
        radius: brush.radius,
        extras: vec![w3_b020::ExtraSurf::default(); surfaces.len()],
        surfaces,
        textures,
        vertexes: brush.vertexes.iter().map(|v| v.position).collect(),
        edges: brush.edges.iter().map(|e| w3_b020::EdgeDef { v: e.v }).collect(),
        surfedges: brush.surfedges.clone(),
        nodes,
        leafs,
        lightdata: brush.lightdata.iter().map(brush_color_to_rsurf).collect(),
        deluxedata: if brush.deluxedata.is_empty() {
            None
        } else {
            Some(brush.deluxedata.iter().map(brush_color_to_rsurf).collect())
        },
        has_lightdata: !brush.lightdata.is_empty(),
        firstmodelsurface,
        nummodelsurfaces,
    }
}

// ============================== LIVE CLIENT DLL BODIES ==============================
// Тела слотов `cl_enginefunc_t` поверх RealClientHost (mirror серверных
// spawn_bodies в W2-B069): thread-local указатель на хост, install патчит
// host-таблицу ClGame И приватную копию в DLL (org: символ `gEngfuncs`;
// хак-обёртка client_amd64: `g_eng` хранит указатель на нашу таблицу —
// патч host-таблицы её покрывает). Вариадические слоты (Con_Printf) —
// пока plain-тела: хвостовые аргументы игнорируются (SysV caller сам
// держит стек), naked-подстановка значений — следующим чанком.

mod pm_bodies {
    use super::*;
    use std::ffi::{c_char, c_int, c_void};

    fn host() -> &'static mut RealClientHost {
        let p = CLIENT_HOST_RAW.with(|c| c.get());
        debug_assert!(!p.is_null(), "pm body called before install");
        unsafe { &mut *p }
    }
    fn read_vec(p: *const f32) -> [f32; 3] {
        if p.is_null() {
            [0.0; 3]
        } else {
            unsafe { [*p, *p.add(1), *p.add(2)] }
        }
    }
    static EMPTY_CSTR: [u8; 1] = [0];

    /// `PM_Info_ValueForKey(s, key)`: поиск ключа в инфо-строке.
    extern "C" fn pm_info_value_for_key(s: *const c_char, key: *const c_char) -> *const c_char {
        // s — инфо-строка (\key\value\key\value...). Ищем пару без аллокаций:
        // возвращаем указатель внутрь s (как C Info_ValueForKey).
        if s.is_null() || key.is_null() {
            return EMPTY_CSTR.as_ptr() as *const c_char;
        }
        let info = unsafe { std::ffi::CStr::from_ptr(s) }.to_bytes();
        let k = unsafe { std::ffi::CStr::from_ptr(key) }.to_bytes();
        let mut i = 0usize;
        while i + 1 < info.len() {
            if info[i] != b'\\' {
                i += 1;
                continue;
            }
            let kstart = i + 1;
            let mut kend = kstart;
            while kend < info.len() && info[kend] != b'\\' {
                kend += 1;
            }
            if &info[kstart..kend] == k {
                return unsafe { s.add(kend + 1) };
            }
            i = kend;
        }
        EMPTY_CSTR.as_ptr() as *const c_char
    }
    extern "C" fn pm_particle(_origin: *const f32, _color: c_int, _life: f32, _zpos: c_int) {}
    extern "C" fn pm_test_player_position(pos: *const f32, ptrace: *mut w2_b018::PmtraceFfi) -> c_int {
        let h = host();
        let pt = read_vec(pos);
        let uh = h
            .cl_game
            .client_pmove
            .as_ref()
            .map(|p| p.usehull)
            .unwrap_or(0);

        let contents = match hull_for_usehull(h, uh) {
            Some(w1) => {
                use w2_b074::PlayerHullWorld as _;
                w1.player_hull_contents(pt)
            }
            None => w2_b018::CONTENTS_EMPTY,
        };
        let solid = contents == w2_b074::CONTENTS_SOLID;
        if !ptrace.is_null() {
            unsafe {
                *ptrace = w2_b018::PmtraceFfi {
                    allsolid: solid as i32,
                    startsolid: solid as i32,
                    inopen: 1,
                    inwater: 0,
                    fraction: if solid { 0.0 } else { 1.0 },
                    endpos: pt,
                    plane_normal: [0.0, 0.0, 1.0],
                    plane_dist: pt[2],
                    ent: if solid { 0 } else { -1 },
                    ..Default::default()
                };
            }
        }

        // C PM_TestPlayerPosition (engine/common/pm_trace.c:633-646):
        // CONTENTS_SOLID -> индекс physent (мир = 0), свободно -> -1.
        // PM_CheckStuck в DLL: `result == -1` = не застрял.
        if solid {
            0
        } else {
            -1
        }
    }
    extern "C" fn pm_stuck_touch(_hitent: c_int, _ptraceresult: *mut c_void) {}
    extern "C" fn pm_point_contents(p: *const f32, truecontents: *mut c_int) -> c_int {
        let h = host();
        let pt = read_vec(p);
        let c = match h.client_hull0.as_ref() {
            Some(w) => {
                use w2_b074::PlayerHullWorld as _;
                w.player_hull_contents(pt)
            }
            None => w2_b018::CONTENTS_EMPTY,
        };
        if !truecontents.is_null() {
            unsafe { *truecontents = c };
        }
        c
    }
    extern "C" fn pm_true_point_contents(p: *const f32) -> c_int {
        let h = host();
        match h.client_hull0.as_ref() {
            Some(w) => {
                use w2_b074::PlayerHullWorld as _;
                w.player_hull_contents(read_vec(p))
            }
            None => w2_b018::CONTENTS_EMPTY,
        }
    }
    extern "C" fn pm_hull_point_contents(
        _hull: *mut c_void,
        _num: c_int,
        p: *const f32,
    ) -> c_int {
        pm_true_point_contents(p)
    }
    fn hull_for_usehull(h: &RealClientHost, usehull: i32) -> Option<&w2_b074::BspHullWorld> {
        // PM_HullForBsp (engine/common/pm_trace.c:121-135); usehull — C pmove-
        // семантика (pm_shared/pm_defs.h:122): 1=присед->hulls[3], 2=точка->
        // hulls[0], 3=большой->hulls[2], default(0=стоя)->hulls[1]. Host хранит
        // только hull0(точка)/hull1(стоя-бокс): точка — лишь для usehull 2.
        match usehull {
            2 => h.client_hull0.as_ref().or(h.client_hull1.as_ref()),
            _ => h.client_hull1.as_ref().or(h.client_hull0.as_ref()),
        }
    }

    extern "C" fn pm_player_trace(
        retvalue: *mut w2_b018::PmtraceFfi,
        start: *const f32,
        end: *const f32,
        _trace_flags: c_int,
        _ignore_pe: c_int,
    ) -> *mut w2_b018::PmtraceFfi {
        // sret ABI (pmtrace_t >16B): RDI=retvalue, RSI=start, RDX=end,
        // RCX=flags, R8=ignore_pe. Возвращаем retvalue (как C _w32).
        let h = host();
        let (s, e) = (read_vec(start), read_vec(end));
        let uh = h
            .cl_game
            .client_pmove
            .as_ref()
            .map(|p| p.usehull)
            .unwrap_or(0);

        let tr = match hull_for_usehull(h, uh) {
            Some(w) => {
                use w2_b074::PlayerHullWorld as _;
                w.player_hull_trace(s, e)
            }
            None => w2_b074::Trace { fraction: 1.0, endpos: e, plane_normal: [0.0, 0.0, 1.0], allsolid: false, startsolid: false, ent: None },
        };
        if !retvalue.is_null() {
            unsafe {
                let mut out = w2_b018::PmtraceFfi::default();
                client_bodies_fill(&mut out, &tr);
                *retvalue = out;
            }
        }
        retvalue
    }
    fn client_bodies_fill(out: &mut w2_b018::PmtraceFfi, tr: &w2_b074::Trace) {
        *out = w2_b018::PmtraceFfi {
            allsolid: tr.allsolid as i32,
            startsolid: tr.startsolid as i32,
            inopen: 1,
            inwater: 0,
            fraction: tr.fraction,
            endpos: tr.endpos,
            plane_normal: tr.plane_normal,
            plane_dist: tr.plane_normal[0] * tr.endpos[0]
                + tr.plane_normal[1] * tr.endpos[1]
                + tr.plane_normal[2] * tr.endpos[2],
            ent: tr.ent.map(|e| e as i32 + 1).unwrap_or(0),
            ..Default::default()
        };
    }
    extern "C" fn pm_trace_line(
        start: *const f32,
        end: *const f32,
        flags: c_int,
        usehull: c_int,
        ignore_pe: c_int,
    ) -> *mut w2_b018::PmtraceFfi {
        let h = host();
        let (s, e) = (read_vec(start), read_vec(end));
        let world = hull_for_usehull(h, usehull);
        let tr = match world {
            Some(w) => {
                use w2_b074::PlayerHullWorld as _;
                w.player_hull_trace(s, e)
            }
            None => w2_b074::Trace { fraction: 1.0, endpos: e, plane_normal: [0.0, 0.0, 1.0], allsolid: false, startsolid: false, ent: None },
        };
        client_bodies_fill(&mut h.client_pm_trace_scratch, &tr);
        let _ = (flags, ignore_pe);
        &mut h.client_pm_trace_scratch as *mut w2_b018::PmtraceFfi
    }
    extern "C" fn pm_random_long(low: i64, high: i64) -> i64 {
        let h = host();
        h.client_rng_state = h
            .client_rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let span = (high - low).max(0) as u64;
        low + ((h.client_rng_state >> 32) % (span + 1)) as i64
    }
    extern "C" fn pm_random_float(low: f32, high: f32) -> f32 {
        let h = host();
        h.client_rng_state = h
            .client_rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let frac = ((h.client_rng_state >> 32) as f32) / (u32::MAX as f32);
        low + frac * (high - low)
    }
    extern "C" fn pm_get_model_type(_mod: *mut c_void) -> c_int {
        1 // mod_brush = 1 (BSP-мир)
    }
    static ZERO_CSTR: [u8; 1] = [0];
    extern "C" fn pm_get_model_bounds(
        _mod: *mut c_void,
        mins: *mut f32,
        maxs: *mut f32,
    ) {
        for (dst, v) in [(mins, [-16.0, -16.0, -36.0]), (maxs, [16.0, 16.0, 36.0])] {
            if !dst.is_null() {
                unsafe {
                    *dst = v[0];
                    *dst.add(1) = v[1];
                    *dst.add(2) = v[2];
                }
            }
        }
    }
    extern "C" fn pm_trace_model(
        _pent: *mut c_void,
        _start: *const f32,
        _end: *const f32,
        _trace: *mut c_void,
    ) -> f32 {
        1.0
    }
    extern "C" fn pm_com_file_size(name: *const c_char) -> c_int {
        let h = host();
        let n = if name.is_null() {
            String::new()
        } else {
            unsafe { std::ffi::CStr::from_ptr(name) }.to_string_lossy().into_owned()
        };
        h.fs.load_file(&n, false).map(|v| v.len() as c_int).unwrap_or(-1)
    }
    extern "C" fn pm_com_load_file(
        path: *const c_char,
        _usehunk: c_int,
        plength: *mut c_int,
    ) -> *mut u8 {
        let h = host();
        let n = if path.is_null() {
            String::new()
        } else {
            unsafe { std::ffi::CStr::from_ptr(path) }.to_string_lossy().into_owned()
        };
        match h.fs.load_file(&n, false) {
            Some(mut v) => {
                if !plength.is_null() {
                    unsafe { *plength = v.len() as c_int };
                }
                v.push(0);
                Box::leak(v.into_boxed_slice()).as_mut_ptr()
            }
            None => {
                if !plength.is_null() {
                    unsafe { *plength = 0 };
                }
                std::ptr::null_mut()
            }
        }
    }
    extern "C" fn pm_memfgets(
        mem_file: *mut u8,
        file_size: c_int,
        file_pos: *mut c_int,
        buffer: *mut c_char,
        buffer_size: c_int,
    ) -> *mut c_char {
        if mem_file.is_null() || file_pos.is_null() || buffer.is_null() {
            return std::ptr::null_mut();
        }
        let pos = unsafe { *file_pos };
        if pos < 0 || pos >= file_size {
            return std::ptr::null_mut();
        }
        let data =
            unsafe { std::slice::from_raw_parts(mem_file, file_size as usize) };
        let mut end = pos as usize;
        while end < data.len() && data[end] != b'\n' {
            end += 1;
        }
        if end < data.len() {
            end += 1; // включить '\n'
        }
        let n = ((end - pos as usize) as c_int).min(buffer_size - 1).max(0) as usize;
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr().add(pos as usize), buffer as *mut u8, n);
            *buffer.add(n) = 0;
            *file_pos = end as c_int;
        }
        buffer
    }
    extern "C" fn pm_play_sound(
        _channel: c_int,
        _sample: *const c_char,
        _volume: f32,
        _attenuation: f32,
        _flags: c_int,
        _pitch: c_int,
    ) {
    }
    extern "C" fn pm_trace_texture(_ground: c_int, _vstart: *const f32, _vend: *const f32) -> *const c_char {
        EMPTY_CSTR.as_ptr() as *const c_char
    }
    extern "C" fn pm_playback_event_full(
        _flags: c_int,
        _clientindex: c_int,
        _eventindex: u16,
        _delay: f32,
        _origin: *const f32,
        _angles: *const f32,
        _fparam1: f32,
        _fparam2: f32,
        _iparam1: c_int,
        _iparam2: c_int,
        _bparam1: c_int,
        _bparam2: c_int,
    ) {
    }
    extern "C" fn pm_get_model_bounds_unused() {
        let _ = ZERO_CSTR;
    }

    /// Заполнить callback-поля playermove-зеркала телами pm_bodies.
    pub fn install_callbacks(pm: &mut w2_b018::PlayermoveFfi) {
        pm.pm_info_value_for_key = pm_info_value_for_key as usize;
        pm.pm_particle = pm_particle as usize;
        pm.pm_test_player_position = pm_test_player_position as usize;
        pm.con_nprintf = con_printf_plain as usize;
        pm.con_dprintf = con_printf_plain as usize;
        pm.con_printf = con_printf_plain as usize;
        pm.sys_float_time = sys_float_time as usize;
        pm.pm_stuck_touch = pm_stuck_touch as usize;
        pm.pm_point_contents = pm_point_contents as usize;
        pm.pm_true_point_contents = pm_true_point_contents as usize;
        pm.pm_hull_point_contents = pm_hull_point_contents as usize;
        pm.pm_player_trace = pm_player_trace as usize;
        pm.pm_trace_line = pm_trace_line as usize;
        pm.random_long = pm_random_long as usize;
        pm.random_float = pm_random_float as usize;
        pm.pm_get_model_type = pm_get_model_type as usize;
        pm.pm_get_model_bounds = pm_get_model_bounds as usize;
        pm.pm_hull_for_bsp = pm_hull_for_bsp as usize;
        pm.pm_trace_model = pm_trace_model as usize;
        pm.com_file_size = pm_com_file_size as usize;
        pm.com_load_file = pm_com_load_file as usize;
        pm.com_free_file = com_free_file_plain as usize;
        pm.memfgets = pm_memfgets as usize;
        pm.pm_play_sound = pm_play_sound as usize;
        pm.pm_trace_texture = pm_trace_texture as usize;
        pm.pm_playback_event_full = pm_playback_event_full as usize;
        pm.pm_player_trace_ex = pm_player_trace as usize;
        pm.pm_test_player_position_ex = pm_test_player_position as usize;
        pm.pm_trace_line_ex = pm_trace_line as usize;
        pm.pm_trace_surface = pm_trace_surface_null as usize;
    }
    extern "C" fn con_printf_plain(_fmt: *const c_char) {}
    extern "C" fn sys_float_time() -> f64 {
        host().cl_game.realtime
    }
    extern "C" fn com_free_file_plain(_buffer: *mut c_void) {}
    extern "C" fn pm_hull_for_bsp(_pe: *mut c_void, offset: *mut f32) -> *mut c_void {
        if !offset.is_null() {
            unsafe {
                *offset = 0.0;
                *offset.add(1) = 0.0;
                *offset.add(2) = 0.0;
            }
        }
        let h = host();
        let uh = h
            .cl_game
            .client_pmove
            .as_ref()
            .map(|p| p.usehull)
            .unwrap_or(0);
        match hull_for_usehull(h, uh) {
            Some(w) => {
                let off = w.offset();
                if !offset.is_null() {
                    unsafe {
                        *offset = off[0];
                        *offset.add(1) = off[1];
                        *offset.add(2) = off[2];
                    }
                }
                // hull_t* — наш BspHullData-зеркал нет; отдаём указатель
                // на сам мир (клиент использует его как непрозрачный hull*).
                w as *const w2_b074::BspHullWorld as *mut c_void
            }
            None => std::ptr::null_mut(),
        }
    }
    extern "C" fn pm_trace_surface_null(_ground: c_int, _vstart: *const f32, _vend: *const f32) -> *mut c_void {
        std::ptr::null_mut()
    }
}

/// Зеркало `cvar_t` (common/cvardef.h:29-36) для pfnRegisterVariable/
/// pfnGetCvarPointer: клиент хранит указатель и читает name/string/value.
#[repr(C)]
#[derive(Debug)]
pub struct ClientCvarMirror {
    pub name: *const std::ffi::c_char,
    pub string: *mut std::ffi::c_char,
    pub flags: i32,
    pub value: f32,
    pub next: *mut ClientCvarMirror,
}
/// Один клиентский cvar: живые строки (Box<CString> — адреса стабильны) +
/// зеркало, которое видит DLL.
#[derive(Debug)]
pub struct ClientCvarSlot {
    pub name: Box<std::ffi::CString>,
    pub string: Box<std::ffi::CString>,
    pub mirror: Box<ClientCvarMirror>,
}

thread_local! {
    static CLIENT_HOST_RAW: std::cell::Cell<*mut RealClientHost> =
        const { std::cell::Cell::new(std::ptr::null_mut()) };
}

mod client_bodies {
    use super::*;
    use std::ffi::{c_char, c_int, c_void, CStr};

    fn host() -> &'static mut RealClientHost {
        let p = CLIENT_HOST_RAW.with(|c| c.get());
        debug_assert!(!p.is_null(), "client body called before install");
        unsafe { &mut *p }
    }
    fn cstr(p: *const c_char) -> String {
        if p.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
        }
    }
    fn host_dyn(h: &mut RealClientHost) -> *mut dyn w2_b043::ConsoleHost {
        // SAFETY: тот же объект; register/set зовут только host.msg(),
        // который cvars не трогает (зеркало серверного паттерна).
        h as *mut RealClientHost as *mut dyn w2_b043::ConsoleHost
    }
    fn sync_cvar(h: &mut RealClientHost, name: &str) {
        let Some(c) = h.cvars.find(name) else { return };
        let (s, v, f) = (c.string.clone(), c.value, c.flags);
        let slot = h
            .client_cvar_slots
            .iter_mut()
            .find(|s| s.name.to_string_lossy() == name);
        let slot = match slot {
            Some(s) => s,
            None => {
                let nm = Box::new(std::ffi::CString::new(name).unwrap_or_default());
                let st = Box::new(std::ffi::CString::new(s.as_str()).unwrap_or_default());
                let mut m = Box::new(ClientCvarMirror {
                    next: std::ptr::null_mut(),
                    name: std::ptr::null(),
                    string: std::ptr::null_mut(),
                    flags: 0,
                    value: 0.0,
                });
                m.name = nm.as_ptr();
                m.string = st.as_ptr() as *mut c_char;
                h.client_cvar_slots.push(ClientCvarSlot { name: nm, string: st, mirror: m });
                h.client_cvar_slots.iter_mut().find(|s| s.name.to_string_lossy() == name).expect("just pushed")
            }
        };
        if slot.string.to_string_lossy() != s {
            *slot.string = std::ffi::CString::new(s.as_str()).unwrap_or_default();
            slot.mirror.string = slot.string.as_ptr() as *mut c_char;
        }
        slot.mirror.value = v;
        slot.mirror.flags = f;
    }
    fn mirror_ptr(h: &mut RealClientHost, name: &str) -> *mut c_void {
        sync_cvar(h, name);
        match h.client_cvar_slots.iter_mut().find(|s| s.name.to_string_lossy() == name) {
            Some(s) => &mut *s.mirror as *mut ClientCvarMirror as *mut c_void,
            None => std::ptr::null_mut(),
        }
    }

    extern "C" fn spr_load(name: *const c_char) -> i32 {
        let h = host();
        let n = cstr(name);
        let Some(buf) = h.fs.load_file(&n, false) else { return 0 };
        match w3_b021::parse_dsprite_header(&buf) {
            Ok(hdr) => {
                h.client_spr_handles.push((hdr.numframes.max(0), hdr.bounds[0], hdr.bounds[1]));
                h.client_spr_handles.len() as i32
            }
            Err(_) => 0,
        }
    }
    extern "C" fn spr_frames(hspr: i32) -> i32 {
        let h = host();
        h.client_spr_handles.get((hspr - 1).max(0) as usize).filter(|_| hspr > 0).map(|s| s.0).unwrap_or(0)
    }
    extern "C" fn spr_height(hspr: i32, _frame: i32) -> i32 {
        let h = host();
        h.client_spr_handles.get((hspr - 1).max(0) as usize).filter(|_| hspr > 0).map(|s| s.2).unwrap_or(0)
    }
    extern "C" fn spr_width(hspr: i32, _frame: i32) -> i32 {
        let h = host();
        h.client_spr_handles.get((hspr - 1).max(0) as usize).filter(|_| hspr > 0).map(|s| s.1).unwrap_or(0)
    }
    extern "C" fn get_screen_info(pscrinfo: *mut w2_b018::SCREENINFO) -> i32 {
        let h = host();
        if !pscrinfo.is_null() {
            let mut info = w2_b018::SCREENINFO::default();
            info.iSize = std::mem::size_of::<w2_b018::SCREENINFO>() as i32;
            info.iWidth = if h.vid_width > 0 { h.vid_width } else { 800 };
            info.iHeight = if h.vid_height > 0 { h.vid_height } else { 600 };
            info.iFlags = h.cl_game.scr_info.iFlags;
            unsafe { std::ptr::write(pscrinfo, info) };
        }
        1
    }
    extern "C" fn register_variable(name: *const c_char, value: *const c_char, flags: c_int) -> *mut c_void {
        let h = host();
        let n = cstr(name);
        let v = cstr(value);
        let var = w2_b043::Cvar::new(&n, &v, flags, None);
        let hd = host_dyn(h);
        // SAFETY: указатель на тот же хост; вызов нематериализован,
        // борроу не живёт через register_variable.
        unsafe { h.cvars.register_variable(&mut *hd, var) };
        mirror_ptr(h, &n)
    }
    extern "C" fn get_cvar_float(name: *const c_char) -> f32 {
        let h = host();
        h.cvars.variable_value(&cstr(name))
    }
    static EMPTY_CSTR: [u8; 1] = [0];
    extern "C" fn get_cvar_string(name: *const c_char) -> *const c_char {
        let h = host();
        let n = cstr(name);
        if h.cvars.find(&n).is_none() {
            return EMPTY_CSTR.as_ptr() as *const c_char;
        }
        let p = mirror_ptr(h, &n) as *const ClientCvarMirror;
        if p.is_null() {
            EMPTY_CSTR.as_ptr() as *const c_char
        } else {
            unsafe { (*p).string as *const c_char }
        }
    }
    extern "C" fn get_cvar_pointer(name: *const c_char) -> *mut c_void {
        let h = host();
        let n = cstr(name);
        if h.cvars.find(&n).is_none() {
            return std::ptr::null_mut();
        }
        mirror_ptr(h, &n)
    }
    extern "C" fn cvar_set_value(name: *const c_char, value: f32) {
        let h = host();
        let n = cstr(name);
        let v = value.to_string();
        let hd = host_dyn(h);
        unsafe { h.cvars.set(&mut *hd, &n, &v) };
        sync_cvar(h, &n);
    }
    extern "C" fn cvar_set(name: *const c_char, value: *const c_char) {
        let h = host();
        let n = cstr(name);
        let v = cstr(value);
        let hd = host_dyn(h);
        unsafe { h.cvars.set(&mut *hd, &n, &v) };
        sync_cvar(h, &n);
    }
    extern "C" fn add_command(name: *const c_char, func: *mut c_void) -> c_int {
        let h = host();
        let n = cstr(name);
        h.client_commands.push((n.clone(), func as usize));
        let _ = h.cmds.add_command(&n, |_css: &mut w2_b039::CmdSystem| {}, "");
        1
    }
    extern "C" fn hook_user_msg(name: *const c_char, func: *mut c_void) -> c_int {
        let h = host();
        h.client_user_msgs.push((cstr(name), func as usize));
        1
    }
    extern "C" fn hook_event(name: *const c_char, func: *mut c_void) {
        let h = host();
        h.client_events.push((cstr(name), func as usize));
    }
    extern "C" fn server_cmd(cmd: *const c_char) -> c_int {
        let h = host();
        h.client_cmd_log.push(format!("server:{}", cstr(cmd)));
        1
    }
    extern "C" fn client_cmd(cmd: *const c_char) -> c_int {
        let h = host();
        h.client_cmd_log.push(format!("client:{}", cstr(cmd)));
        1
    }
    extern "C" fn angle_vectors(angles: *const f32, forward: *mut f32, right: *mut f32, up: *mut f32) {
        if angles.is_null() {
            return;
        }
        let a = unsafe { [*angles, *angles.add(1), *angles.add(2)] };
        let (f, r, u) = w3_b021::angle_vectors(a);
        for (dst, src) in [(forward, f), (right, r), (up, u)] {
            if !dst.is_null() {
                unsafe {
                    *dst = src[0];
                    *dst.add(1) = src[1];
                    *dst.add(2) = src[2];
                }
            }
        }
    }
    extern "C" fn get_window_center_x() -> c_int {
        host().cl_game.window_center_x
    }
    extern "C" fn get_window_center_y() -> c_int {
        host().cl_game.window_center_y
    }
    extern "C" fn get_max_clients() -> c_int {
        host().cl_game.maxclients
    }
    extern "C" fn cmd_argc() -> c_int {
        0
    }
    extern "C" fn cmd_argv(_arg: c_int) -> *const c_char {
        EMPTY_CSTR.as_ptr() as *const c_char
    }
    /// Plain-тело Con_Printf: пишет сырой fmt в host.messages (значения
    /// аргументов теряются; naked-вариант — следующим чанком). SysV:
    /// вызывающий сам балансирует стек, лишние регистры игнорируем.
    extern "C" fn con_printf(fmt: *const c_char) {
        let h = host();
        let m = cstr(fmt);
        h.messages.push(m);
    }
    extern "C" fn get_client_maxspeed() -> f32 {
        host().cl_game.frame_maxspeed
    }
    extern "C" fn check_parm(_parm: *const c_char, ppnext: *mut *const c_char) -> c_int {
        if !ppnext.is_null() {
            unsafe { *ppnext = std::ptr::null() };
        }
        0
    }
    extern "C" fn is_no_clipping() -> c_int {
        0
    }
    extern "C" fn get_client_time() -> f32 {
        host().cl_game.time
    }
    extern "C" fn get_client_old_time() -> f32 {
        host().cl_game.oldtime
    }
    extern "C" fn get_gravity() -> f32 {
        host().cl_game.movevars_gravity
    }
    extern "C" fn random_float(min: f32, max: f32) -> f32 {
        let h = host();
        h.client_rng_state = h
            .client_rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let frac = ((h.client_rng_state >> 32) as f32) / (u32::MAX as f32);
        min + frac * (max - min)
    }
    extern "C" fn get_game_directory() -> *const c_char {
        let h = host();
        h.client_game_dir_cstr =
            std::ffi::CString::new(h.game_folder_name.as_str()).unwrap_or_default();
        h.client_game_dir_cstr.as_ptr()
    }
    extern "C" fn get_level_name() -> *const c_char {
        let h = host();
        h.client_level_cstr =
            std::ffi::CString::new(h.cl_game.mapname.as_str()).unwrap_or_default();
        h.client_level_cstr.as_ptr()
    }
    // Копия на каждый LoadFile: ParseFile возвращает указатель СНУТРИ
    // буфера, а клиент зовёт LoadFile повторно в цикле с тем же путём
    // (ParseOverviewFile) — отдавать тот же буфер нельзя (цикл на месте).
    extern "C" fn com_load_file(
        path: *const c_char,
        _usehunk: c_int,
        plength: *mut c_int,
    ) -> *mut u8 {
        let h = host();
        let n = cstr(path);
        match h.fs.load_file(&n, false) {
            Some(mut v) => {
                if !plength.is_null() {
                    unsafe { *plength = v.len() as c_int };
                }
                v.push(0);
                Box::leak(v.into_boxed_slice()).as_mut_ptr()
            }
            None => {
                if !plength.is_null() {
                    unsafe { *plength = 0 };
                }
                std::ptr::null_mut()
            }
        }
    }
    extern "C" fn com_parse_file(data: *mut u8, token: *mut u8) -> *mut u8 {
        unsafe { w2_b018::com_parse_file(data, token) }
    }
    extern "C" fn com_free_file(_buffer: *mut c_void) {
        // Буферы COM_LoadFile текут на процесс (как usehunk в C) — free no-op.
    }

    fn read_vec(p: *const f32) -> [f32; 3] {
        if p.is_null() {
            [0.0; 3]
        } else {
            unsafe { [*p, *p.add(1), *p.add(2)] }
        }
    }
    fn hull_for_usehull(h: &RealClientHost, usehull: i32) -> Option<&w2_b074::BspHullWorld> {
        // Как pm_bodies::hull_for_usehull: PM_HullForBsp (pm_trace.c:121-135)
        // по C usehull (pm_defs.h:122) — точка только для 2, остальное бокс.
        match usehull {
            2 => h.client_hull0.as_ref().or(h.client_hull1.as_ref()),
            _ => h.client_hull1.as_ref().or(h.client_hull0.as_ref()),
        }
    }
    fn fill_pm_trace(out: &mut w2_b018::PmtraceFfi, tr: &w2_b074::Trace) {
        *out = w2_b018::PmtraceFfi {
            allsolid: tr.allsolid as i32,
            startsolid: tr.startsolid as i32,
            inopen: 1,
            inwater: 0,
            fraction: tr.fraction,
            endpos: tr.endpos,
            plane_normal: tr.plane_normal,
            plane_dist: tr.plane_normal[0] * tr.endpos[0]
                + tr.plane_normal[1] * tr.endpos[1]
                + tr.plane_normal[2] * tr.endpos[2],
            ent: tr.ent.map(|e| e as i32 + 1).unwrap_or(0),
            ..Default::default()
        };
    }

    /// `pfnPM_PointContents(p, truecontents)`: содержимое точки по hull0.
    extern "C" fn pm_point_contents(p: *const f32, truecontents: *mut c_int) -> c_int {
        let h = host();
        let pt = read_vec(p);
        let c = match h.client_hull0.as_ref() {
            Some(w) => {
                use w2_b074::PlayerHullWorld as _;
                w.player_hull_contents(pt)
            }
            None => w2_b018::CONTENTS_EMPTY,
        };
        if !truecontents.is_null() {
            unsafe { *truecontents = c };
        }
        c
    }

    /// `pfnPM_TraceLine(start, end, flags, usehull, ignore_pe)`:
    /// трейс по hull_for_usehull(usehull) в C pmove-семантике (движок на
    /// время трейса кладёт параметр в pmove->usehull, cl_pmove.c:605-606).
    extern "C" fn pm_trace_line(
        start: *const f32,
        end: *const f32,
        _flags: c_int,
        usehull: c_int,
        _ignore_pe: c_int,
    ) -> *mut w2_b018::PmtraceFfi {
        let h = host();
        let (s, e) = (read_vec(start), read_vec(end));
        let world = hull_for_usehull(h, usehull);
        let tr = match world {
            Some(w) => {
                use w2_b074::PlayerHullWorld as _;
                w.player_hull_trace(s, e)
            }
            None => w2_b074::Trace { fraction: 1.0, endpos: e, plane_normal: [0.0, 0.0, 1.0], allsolid: false, startsolid: false, ent: None },
        };
        fill_pm_trace(&mut h.client_pm_trace_scratch, &tr);
        &mut h.client_pm_trace_scratch as *mut w2_b018::PmtraceFfi
    }

    /// Снимок таблицы с живыми телами (для патча копий в DLL).
    pub fn snapshot_table(t: &[usize; w2_b018::CL_ENGFUNC_WORDS]) -> [usize; w2_b018::CL_ENGFUNC_WORDS] {
        let mut out = *t;
        install(&mut out[..]);
        out
    }

    /// Патч слотов живого набора в таблице (первых 134 слов).
    pub fn install(t: &mut [usize]) {
        let set = |t: &mut [usize], i: usize, f: *const ()| {
            if i < t.len() {
                t[i] = f as usize;
            }
        };
        set(t, 0, spr_load as *const () as *const ());
        set(t, 1, spr_frames as *const () as *const ());
        set(t, 2, spr_height as *const () as *const ());
        set(t, 3, spr_width as *const () as *const ());
        set(t, 12, get_screen_info as *const () as *const ());
        set(t, 14, register_variable as *const () as *const ());
        set(t, 15, get_cvar_float as *const () as *const ());
        set(t, 16, get_cvar_string as *const () as *const ());
        set(t, 17, add_command as *const () as *const ());
        set(t, 18, hook_user_msg as *const () as *const ());
        set(t, 19, server_cmd as *const () as *const ());
        set(t, 20, client_cmd as *const () as *const ());
        set(t, 24, angle_vectors as *const () as *const ());
        set(t, 32, get_window_center_x as *const () as *const ());
        set(t, 33, get_window_center_y as *const () as *const ());
        set(t, 36, get_max_clients as *const () as *const ());
        set(t, 37, cvar_set_value as *const () as *const ());
        set(t, 38, cmd_argc as *const () as *const ());
        set(t, 39, cmd_argv as *const () as *const ());
        set(t, 40, con_printf as *const () as *const ());
        set(t, 41, con_printf as *const () as *const ());
        set(t, 46, get_client_maxspeed as *const () as *const ());
        set(t, 47, check_parm as *const () as *const ());
        set(t, 50, is_no_clipping as *const () as *const ());
        set(t, 54, get_client_time as *const () as *const ());
        set(t, 67, random_float as *const () as *const ());
        set(t, 69, hook_event as *const () as *const ());
        set(t, 71, get_game_directory as *const () as *const ());
        set(t, 72, get_cvar_pointer as *const () as *const ());
        set(t, 74, get_level_name as *const () as *const ());
        set(t, 79, com_load_file as *const () as *const ());
        set(t, 80, com_parse_file as *const () as *const ());
        set(t, 81, com_free_file as *const () as *const ());
        set(t, 105, get_client_old_time as *const () as *const ());
        set(t, 106, get_gravity as *const () as *const ());
        set(t, 121, cvar_set as *const () as *const ());
        // PM_TraceLine (59) / PM_PointContents (57) поверх BSP-халлов.
        set(t, 57, pm_point_contents as *const () as *const ());
        set(t, 59, pm_trace_line as *const () as *const ());
    }
}

impl RealClientHost {
    /// Установить живые тела слотов `cl_enginefunc_t` (W2-B018 таблица +
    /// приватная копия в DLL). Порядок важен: таблица должна быть патчена
    /// ДО `handshake_client_dll()` — org `Initialize` уже зовёт HookEvent
    /// на стабах, а хак-обёртка внутри своего Initialize резолвит и дёргает
    /// дерево HUD_Init на нашей таблице. Патч копии в DLL делается здесь
    /// же повторно после Initialize (копия — memcpy таблицы в Initialize).
    pub fn install_live_client_engfuncs(&mut self) {
        CLIENT_HOST_RAW.with(|c| c.set(self as *mut Self));
        self.client_game_dir_cstr =
            std::ffi::CString::new(self.game_folder_name.as_str()).unwrap_or_default();
        if self.cl_game.client_engfuncs.is_none() {
            self.cl_game.client_engfuncs = Some(w2_b018::build_client_engfuncs_stub_table());
        }
        if let Some(table) = self.cl_game.client_engfuncs.as_mut() {
            client_bodies::install(&mut table[..]);
        }
        // Патч приватных копий в DLL (org: `gEngfuncs`; обёртка: `g_eng` —
        // указатель на host-таблицу). ВАЖНО: Initialize org зовёт
        // Game_HookEvents на СТАБАХ своей копии — патчить надо ДО
        // handshake (копия ещё пустая, memcpy в Initialize скопирует уже
        // живые тела) и ПОСЛЕ (на случай, если DLL пересоздала копию).
        if let Some(table) = self.cl_game.client_engfuncs.as_ref() {
            let bodies = client_bodies::snapshot_table(table);
            self.cl_game.patch_dll_copies(&bodies);
        }
    }

    /// Хендшейк клиентской DLL в правильном порядке: таблица патчена
    /// телами ДО вызова `Initialize` (см. коммент у
    /// [`Self::install_live_client_engfuncs`]), копия в DLL — повторно.
    pub fn install_live_client_engfuncs_then_handshake(&mut self) -> Result<bool, String> {
        self.install_live_client_engfuncs();
        self.cl_game.handshake_client_dll()?;
        self.install_live_client_engfuncs();
        Ok(true)
    }

    /// Патч копий таблиц в загруженных DLL ТЕКУЩИМИ телами. Звать после
    /// любого Initialize: org-DLL memcpy'ит таблицу в свою копию при
    /// Initialize, поэтому патч «до» стирается этой копией — тела должны
    /// жить в копии к моменту HUD_Init.
    pub fn patch_client_dll_copies_now(&mut self) {
        if let Some(table) = self.cl_game.client_engfuncs.as_ref() {
            let bodies = client_bodies::snapshot_table(table);
            self.cl_game.patch_dll_copies(&bodies);
        }
        // org-модуль, загруженный хак-обёрткой отдельным dlopen, имеет
        // СВОЮ копию gEngfuncs. dlopen того же org-пути в этом процессе
        // возвращает тот же модуль (refcount++), и dlsym по нему находит
        // копию — патчим её напрямую.
        let org_path = self
            .cl_game
            .client_dll_probe
            .as_ref()
            .map(|p| {
                let d = std::path::Path::new(&p.path)
                    .parent()
                    .map(|x| x.to_string_lossy().into_owned())
                    .unwrap_or_default();
                format!("{}/client_org_amd64.so", d.trim_end_matches('/'))
            })
            .unwrap_or_default();
        if !org_path.is_empty() && std::path::Path::new(&org_path).is_file() {
            let oh = w3_b081::dlopen_native(&org_path);
            if oh != 0 {
                if let Some(table) = self.cl_game.client_engfuncs.as_ref() {
                    let bodies = client_bodies::snapshot_table(table);
                    let g = w3_b081::dlsym_native(oh, "gEngfuncs");
                    if g != 0 {
                        let copy = unsafe {
                            std::slice::from_raw_parts_mut(
                                g as *mut usize,
                                w2_b018::CL_ENGFUNC_WORDS,
                            )
                        };
                        copy.copy_from_slice(&bodies);
                    }
                }
                w3_b081::dlclose_native(oh);
            }
        }
    }

    /// Подготовить playermove-зеркало: movevars по умолчанию C-движка,
    /// player_mins/maxs из HUD_GetHullBounds (или дефолт HL), callback-поля.
    pub fn setup_client_pmove(&mut self) {
        if self.cl_game.client_pmove.is_none() {
            let mut mv = Box::new(w2_b018::MovevarsFfi::default());
            mv.gravity = self.cvars.variable_value("sv_gravity").max(0.0);
            if mv.gravity == 0.0 {
                mv.gravity = 800.0;
            }
            mv.friction = self.cvars.variable_value("sv_friction");
            if mv.friction == 0.0 {
                mv.friction = 4.0;
            }
            mv.stopspeed = self.cvars.variable_value("sv_stopspeed");
            if mv.stopspeed == 0.0 {
                mv.stopspeed = 75.0;
            }
            mv.maxspeed = self.cvars.variable_value("sv_maxvelocity");
            if mv.maxspeed == 0.0 {
                mv.maxspeed = 270.0;
            }
            self.cl_game.client_movevars = Some(mv);
            let mut pm = w2_b018::PlayermoveFfi::new_zeroed();
            pm.movevars = self
                .cl_game
                .client_movevars
                .as_ref()
                .map(|b| b.as_ref() as *const w2_b018::MovevarsFfi)
                .unwrap_or(std::ptr::null());
            pm_bodies::install_callbacks(&mut pm);
            // Дефолтные халлы движка (Mod_SetupHulls, engine/common/model.c:
            // 50-65), индекс = C pmove usehull (pm_defs.h:122):
            // [0] стоя, [1] присед, [2] точка (нули), [3] большой.
            pm.player_mins[0] = [-16.0, -16.0, -36.0];
            pm.player_maxs[0] = [16.0, 16.0, 36.0];
            pm.player_mins[1] = [-16.0, -16.0, -18.0];
            pm.player_maxs[1] = [16.0, 16.0, 18.0];
            pm.player_mins[3] = [-32.0, -32.0, -32.0];
            pm.player_maxs[3] = [32.0, 32.0, 32.0];
            pm.usehull = 0; // C standing
            self.cl_game.client_pmove = Some(pm);
        }
        // Актуализировать player_mins/maxs из ClGame (HUD_GetHullBounds — ниже).
        let (mins, maxs) = (
            self.cl_game.player_mins,
            self.cl_game.player_maxs,
        );
        // CL_SetSolidEntities (engine/client/cl_pmove.c:852-866): мир всегда
        // physents[0]/visents[0], numphysent=numvisent=1. PM-код DLL ходит по
        // physents[trace.ent] (PM_TouchTriggers) и ждёт индекс мира 0.
        let world_model = self
            .client_hull1
            .as_ref()
            .or(self.client_hull0.as_ref())
            .map(|w| w as *const w2_b074::BspHullWorld as *mut std::ffi::c_void)
            .unwrap_or(std::ptr::null_mut());
        if let Some(pm) = self.cl_game.client_pmove.as_mut() {
            for i in 0..4 {
                if mins[i] != [0.0; 3] || maxs[i] != [0.0; 3] {
                    pm.player_mins[i] = mins[i];
                    pm.player_maxs[i] = maxs[i];
                }
            }
            let mut world = w2_b018::PhysentFfi::default();
            world.name[..5].copy_from_slice(b"world");
            world.model = world_model;
            world.solid = w2_b018::SOLID_BSP;
            world.takedamage = 2; // DAMAGE_YES: CL_CopyEntityToPhysEnt, не-player
            pm.physents[0] = world;
            pm.visents[0] = world;
            pm.numphysent = 1;
            pm.numvisent = 1;
            pm.nummoveent = 0;
        }
    }

    /// Синхронизировать состояние клиента (origin/velocity/view_ofs/flags)
    /// В playermove-зеркало перед HUD_PlayerMove (CL_SetupPMove минимум).
    pub fn sync_client_pmove_in(&mut self, time_ms: f32, frametime: f32, usercmd: &w2_b018::UsercmdFfi) {
        self.setup_client_pmove();
        let pm = self.cl_game.client_pmove.as_mut().expect("setup done");
        pm.time = time_ms;
        pm.frametime = frametime;
        pm.origin = self.player_state.origin;
        pm.angles = usercmd.viewangles;
        pm.oldangles = usercmd.viewangles;
        pm.velocity = self.player_state.velocity;
        pm.basevelocity = self.player_state.basevelocity;
        pm.view_ofs = self.player_state.view_ofs;
        pm.movedir = [0.0; 3];
        pm.cmd = *usercmd;
        // FL_* по const.h: FL_ONGROUND=(1<<9), FL_DUCKING=(1<<14).
        const FL_ONGROUND: i32 = 1 << 9;
        const FL_DUCKING: i32 = 1 << 14;
        pm.flags = if self.player_state.onground { FL_ONGROUND } else { 0 };
        if self.player_state.ducked {
            pm.flags |= FL_DUCKING;
        }
        // Перевод usehull PlayerState (W2-B074 player_step: 1=стоя hull1,
        // 3=присед hull3, 0=точка hull0, 2=большой hull2) -> C pmove usehull
        // (pm_shared/pm_defs.h:122: 0=стоя, 1=присед, 2=точка; CL_SetupPMove
        // cl_pmove.c:896 копирует ps->usehull напрямую в той же семантике).
        pm.usehull = match self.player_state.usehull {
            3 => 1,
            0 => 2,
            2 => 3,
            _ => 0,
        };
        pm.onground = if self.player_state.onground { 0 } else { -1 };
        // movetype держим WALK (3) как в серверном playerstate; если DLL
        // сама выставила другой на прошлом шаге — не трогаем.
        if pm.movetype == 0 {
            pm.movetype = 3; // MOVETYPE_WALK
        }
        pm.maxspeed = self.cl_game.frame_maxspeed;
        if pm.maxspeed <= 0.0 {
            pm.maxspeed = 270.0;
        }
        pm.clientmaxspeed = pm.maxspeed;
        pm.gravity = self
            .cl_game
            .client_movevars
            .as_ref()
            .map(|m| m.gravity)
            .unwrap_or(800.0);
        pm.friction = self
            .cl_game
            .client_movevars
            .as_ref()
            .map(|m| m.friction)
            .unwrap_or(4.0);
    }

    /// Синхронизировать результат PM обратно в клиентское состояние.
    pub fn sync_client_pmove_out(&mut self) {
        let Some(pm) = self.cl_game.client_pmove.as_ref() else { return };
        const FL_ONGROUND: i32 = 1 << 9;
        const FL_DUCKING: i32 = 1 << 14;
        self.player_state.origin = pm.origin;
        self.player_state.velocity = pm.velocity;
        self.player_state.basevelocity = pm.basevelocity;
        self.player_state.view_ofs = pm.view_ofs;
        // onground в pmove — индекс entity (0=мир), -1=в воздухе.
        self.player_state.onground = pm.onground >= 0;
        let _ = FL_ONGROUND;
        self.player_state.ducked = pm.flags & FL_DUCKING != 0;
        // Обратный перевод C pmove usehull -> PlayerState (см. sync-in;
        // CL_FinishPMove cl_pmove.c:965 пишет pmove->usehull в ps напрямую).
        self.player_state.usehull = match pm.usehull {
            1 => 3,
            2 => 0,
            3 => 2,
            _ => 1,
        };
        self.cl_game.refdef_viewangles = pm.angles;
    }

    /// Один живой `HUD_PlayerMove(pmove, server=false)` шаг:
    /// sync-in → DLL → sync-out. Предусловия: handshake + setup.
    pub fn client_player_move(&mut self, server: bool) -> i32 {
        let addr = self
            .cl_game
            .client_dll_probe
            .as_ref()
            .and_then(|p| p.export_addrs.get("HUD_PlayerMove"))
            .copied()
            .unwrap_or(0);
        if addr == 0 {
            return -1;
        }
        self.patch_client_dll_copies_now();
        let pm_ptr = self
            .cl_game
            .client_pmove
            .as_ref()
            .map(|b| b.as_ref() as *const w2_b018::PlayermoveFfi as *mut std::ffi::c_void)
            .unwrap_or(std::ptr::null_mut());
        if pm_ptr.is_null() {
            return -1;
        }
        let f: unsafe extern "C" fn(*mut std::ffi::c_void, i32) =
            unsafe { std::mem::transmute(addr) };
        // SAFETY: addr — живой dlopen; pm в Box внутри ClGame.
        unsafe { f(pm_ptr, server as i32) };
        self.client_pm_steps += 1;
        self.sync_client_pmove_out();
        0
    }

    /// `CL_CreateMove` + `HUD_PlayerMove` один шаг (как CL_ProcessIMove):
    /// клиент заполняет usercmd из кнопок аргументом, движок готовит
    /// pmove и зовёт HUD_PlayerMove. Кнопки — из `buttons` (IN_ATTACK edge
    /// считает клиент сам); msec из frametime.
    pub fn client_create_move_and_step(
        &mut self,
        button_bits: u16,
        frametime: f32,
        viewangles: [f32; 3],
    ) -> Result<w2_b018::UsercmdFfi, String> {
        if !self.cl_game.client_dll_initialized {
            return Err("client_create_move: dll not initialized".to_string());
        }
        self.patch_client_dll_copies_now();
        let mut cmd = w2_b018::UsercmdFfi::default();
        cmd.msec = (frametime * 1000.0).round().clamp(0.0, 255.0) as u8;
        cmd.viewangles = viewangles;
        cmd.buttons = button_bits;
        // CL_CreateMove: клиент достраивает usercmd (velocity из кнопок).
        self.cl_game.dll_create_move(frametime, &mut cmd, true);
        if cmd.msec == 0 {
            cmd.msec = (frametime * 1000.0).round().clamp(1.0, 255.0) as u8;
        }
        let time_ms = self.cl_game.time * 1000.0;
        self.sync_client_pmove_in(time_ms, cmd.msec as f32 / 1000.0, &cmd);
        let r = self.client_player_move(false);
        if r != 0 {
            return Err("client_create_move: HUD_PlayerMove export missing".to_string());
        }
        self.cl_game.client_prev_usercmd_buttons = cmd.buttons;
        Ok(cmd)
    }

    /// `CL_LoadProgs` финал (cl_game.c:4109-4122): живые тела слотов →
    /// `R_InitRenderAPI` → `HUD_Init`. Предусловие: handshake сделан.
    /// `Initialize` org-DLL зовёт `Game_HookEvents` на СТАБАХ (копия ещё
    /// не патчена) — поэтому после патча зовём экспорт повторно, чтобы
    /// ивенты доехали до движка (C зовёт один раз, но там слоты живые с
    /// самого начала; здесь это компенсация порядка).
    pub fn client_hud_init(&mut self) -> bool {
        if !self.cl_game.client_dll_initialized {
            return false;
        }
        self.patch_client_dll_copies_now();
        let handle = self
            .cl_game
            .client_dll_probe
            .as_ref()
            .map(|p| p.handle)
            .unwrap_or(0);
        if handle != 0 {
            let ghe = w3_b081::dlsym_native(handle, "_Z15Game_HookEventsv");
            if ghe != 0 {
                let f: unsafe extern "C" fn() = unsafe { std::mem::transmute(ghe) };
                // SAFETY: addr — живой dlopen; тела слотов уже патчены.
                unsafe { f() };
            }
        }
        let _ = self.cl_game.get_render_interface();
        self.cl_game.dll_hud_init()
    }
}
