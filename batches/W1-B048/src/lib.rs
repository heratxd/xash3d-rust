//! Port of `xash3d/engine/common/protocol.h` (communications protocols).
//!
//! Every `#define` value is reproduced exactly, including gaps in the
//! `svc_*` numbering (46, 49, 50, 53..=56 are unassigned in the original).
//! The reserved decal flag bits `0x08`/`0x10` are comments in the original
//! and intentionally have no constants here.

#![allow(non_upper_case_globals)]

/// Dep alias (local, dedup): `CS_SIZE` originally from `engine/common/common.h`
/// (`#define CS_SIZE 64`), used by `resourcelist_t.resnames`.
pub const CS_SIZE: usize = 64;

pub const PROTOCOL_VERSION: u8 = 48;

// ---------------------------------------------------------------------------
// server to client (`svc_*`)
// ---------------------------------------------------------------------------

pub const svc_bad: u8 = 0; // immediately crash client when received
pub const svc_nop: u8 = 1; // does nothing
pub const svc_disconnect: u8 = 2; // kick client from server
pub const svc_changing: u8 = 3; // changelevel by server request
pub const svc_version: u8 = 4; // [long] server version
pub const svc_setview: u8 = 5; // [short] entity number
pub const svc_sound: u8 = 6; // <see code>
pub const svc_time: u8 = 7; // [float] server time
pub const svc_print: u8 = 8; // [byte] id [string] null terminated string
pub const svc_stufftext: u8 = 9; // [string] stuffed into client's console buffer
pub const svc_setangle: u8 = 10; // [angle angle angle]
pub const svc_serverdata: u8 = 11; // [long] protocol ...
pub const svc_lightstyle: u8 = 12; // [index][pattern][float]
pub const svc_updateuserinfo: u8 = 13; // [byte] playernum, [string] userinfo
pub const svc_deltatable: u8 = 14; // [table header][...]
pub const svc_clientdata: u8 = 15; // [...]
pub const svc_stopsound: u8 = 16; // <see code>
pub const svc_updatepings: u8 = 17; // [bit][idx][ping][packet_loss]
pub const svc_particle: u8 = 18; // [float*3][char*3][byte][byte]
pub const svc_restoresound: u8 = 19; // <see code>
pub const svc_spawnstatic: u8 = 20; // creates a static client entity
pub const svc_event_reliable: u8 = 21; // playback event directly from message, not queue
pub const svc_spawnbaseline: u8 = 22; // <see code>
pub const svc_temp_entity: u8 = 23; // <variable sized>
pub const svc_setpause: u8 = 24; // [byte] 0 = unpaused, 1 = paused
pub const svc_signonnum: u8 = 25; // [byte] used for the signon sequence
pub const svc_centerprint: u8 = 26; // [string] to put in center of the screen
pub const svc_event: u8 = 27; // playback event queue
pub const svc_soundindex: u8 = 28; // [index][soundpath]
pub const svc_ambientsound: u8 = 29; // <see code>
pub const svc_intermission: u8 = 30; // empty message (event)
pub const svc_modelindex: u8 = 31; // [index][modelpath]
pub const svc_cdtrack: u8 = 32; // [string] trackname
pub const svc_serverinfo: u8 = 33; // [string] key [string] value
pub const svc_eventindex: u8 = 34; // [index][eventname]
pub const svc_weaponanim: u8 = 35; // [byte]iAnim [byte]body
pub const svc_bspdecal: u8 = 36; // [float*3][short][short][short]
pub const svc_roomtype: u8 = 37; // [short] room type
pub const svc_addangle: u8 = 38; // [angle] add angles when client turn on mover
pub const svc_usermessage: u8 = 39; // [byte][byte][string] REG_USER_MSG stuff
pub const svc_packetentities: u8 = 40; // [short][...]
pub const svc_deltapacketentities: u8 = 41; // [short][byte][...]
// 46 is unassigned in the original.
pub const svc_chokecount: u8 = 42; // [byte]
pub const svc_resourcelist: u8 = 43; // [short][...]
pub const svc_deltamovevars: u8 = 44; // [movevars_t]
pub const svc_customization: u8 = 45; // <see code>
pub const svc_crosshairangle: u8 = 47; // [byte][byte]
pub const svc_soundfade: u8 = 48; // [float*4] sound fade parms
// 49, 50 are unassigned in the original.
pub const svc_director: u8 = 51; // <variable sized>
pub const svc_studiodecal: u8 = 52; // [float*3][float*3][short][short][byte]
// 53..=56 are unassigned in the original.
pub const svc_querycvarvalue: u8 = 57; // [string]
pub const svc_querycvarvalue2: u8 = 58; // [string][long] (context)
pub const svc_lastmsg: u8 = 64; // start user messages at this point

/// Typed form of the `svc_*` message ids above.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SvcMessage {
    Bad = svc_bad,
    Nop = svc_nop,
    Disconnect = svc_disconnect,
    Changing = svc_changing,
    Version = svc_version,
    Setview = svc_setview,
    Sound = svc_sound,
    Time = svc_time,
    Print = svc_print,
    Stufftext = svc_stufftext,
    Setangle = svc_setangle,
    Serverdata = svc_serverdata,
    Lightstyle = svc_lightstyle,
    Updateuserinfo = svc_updateuserinfo,
    Deltatable = svc_deltatable,
    Clientdata = svc_clientdata,
    Stopsound = svc_stopsound,
    Updatepings = svc_updatepings,
    Particle = svc_particle,
    Restoresound = svc_restoresound,
    Spawnstatic = svc_spawnstatic,
    EventReliable = svc_event_reliable,
    Spawnbaseline = svc_spawnbaseline,
    TempEntity = svc_temp_entity,
    Setpause = svc_setpause,
    Signonnum = svc_signonnum,
    Centerprint = svc_centerprint,
    Event = svc_event,
    Soundindex = svc_soundindex,
    Ambientsound = svc_ambientsound,
    Intermission = svc_intermission,
    Modelindex = svc_modelindex,
    Cdtrack = svc_cdtrack,
    Serverinfo = svc_serverinfo,
    Eventindex = svc_eventindex,
    Weaponanim = svc_weaponanim,
    Bspdecal = svc_bspdecal,
    Roomtype = svc_roomtype,
    Addangle = svc_addangle,
    Usermessage = svc_usermessage,
    Packetentities = svc_packetentities,
    Deltapacketentities = svc_deltapacketentities,
    Chokecount = svc_chokecount,
    Resourcelist = svc_resourcelist,
    Deltamovevars = svc_deltamovevars,
    Customization = svc_customization,
    Crosshairangle = svc_crosshairangle,
    Soundfade = svc_soundfade,
    Director = svc_director,
    Studiodecal = svc_studiodecal,
    Querycvarvalue = svc_querycvarvalue,
    Querycvarvalue2 = svc_querycvarvalue2,
    Lastmsg = svc_lastmsg,
}

impl SvcMessage {
    /// Every assigned `svc_*` id, in ascending order (gaps skipped).
    pub const ALL: [SvcMessage; 53] = [
        SvcMessage::Bad,
        SvcMessage::Nop,
        SvcMessage::Disconnect,
        SvcMessage::Changing,
        SvcMessage::Version,
        SvcMessage::Setview,
        SvcMessage::Sound,
        SvcMessage::Time,
        SvcMessage::Print,
        SvcMessage::Stufftext,
        SvcMessage::Setangle,
        SvcMessage::Serverdata,
        SvcMessage::Lightstyle,
        SvcMessage::Updateuserinfo,
        SvcMessage::Deltatable,
        SvcMessage::Clientdata,
        SvcMessage::Stopsound,
        SvcMessage::Updatepings,
        SvcMessage::Particle,
        SvcMessage::Restoresound,
        SvcMessage::Spawnstatic,
        SvcMessage::EventReliable,
        SvcMessage::Spawnbaseline,
        SvcMessage::TempEntity,
        SvcMessage::Setpause,
        SvcMessage::Signonnum,
        SvcMessage::Centerprint,
        SvcMessage::Event,
        SvcMessage::Soundindex,
        SvcMessage::Ambientsound,
        SvcMessage::Intermission,
        SvcMessage::Modelindex,
        SvcMessage::Cdtrack,
        SvcMessage::Serverinfo,
        SvcMessage::Eventindex,
        SvcMessage::Weaponanim,
        SvcMessage::Bspdecal,
        SvcMessage::Roomtype,
        SvcMessage::Addangle,
        SvcMessage::Usermessage,
        SvcMessage::Packetentities,
        SvcMessage::Deltapacketentities,
        SvcMessage::Chokecount,
        SvcMessage::Resourcelist,
        SvcMessage::Deltamovevars,
        SvcMessage::Customization,
        SvcMessage::Crosshairangle,
        SvcMessage::Soundfade,
        SvcMessage::Director,
        SvcMessage::Studiodecal,
        SvcMessage::Querycvarvalue,
        SvcMessage::Querycvarvalue2,
        SvcMessage::Lastmsg,
    ];

    /// Numeric id (`svc_*` value).
    pub const fn id(self) -> u8 {
        self as u8
    }

    /// Map a numeric id back to a message; `None` for unassigned ids
    /// (46, 49, 50, 53..=56, 59..=63, >64).
    pub const fn from_id(id: u8) -> Option<SvcMessage> {
        let mut i = 0;
        while i < Self::ALL.len() {
            if Self::ALL[i] as u8 == id {
                return Some(Self::ALL[i]);
            }
            i += 1;
        }
        None
    }
}

// ---------------------------------------------------------------------------
// client to server (`clc_*`)
// ---------------------------------------------------------------------------

pub const clc_bad: u8 = 0; // immediately drop client when received
pub const clc_nop: u8 = 1;
pub const clc_move: u8 = 2; // [[usercmd_t]
pub const clc_stringcmd: u8 = 3; // [string] message
pub const clc_delta: u8 = 4; // [byte] sequence number
pub const clc_resourcelist: u8 = 5;
pub const clc_userinfo: u8 = 6; // [[userinfo string]
pub const clc_fileconsistency: u8 = 7;
pub const clc_voicedata: u8 = 8;
pub const clc_requestcvarvalue: u8 = 9;
pub const clc_requestcvarvalue2: u8 = 10;

/// Typed form of the `clc_*` message ids above.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClcMessage {
    Bad = clc_bad,
    Nop = clc_nop,
    Move = clc_move,
    Stringcmd = clc_stringcmd,
    Delta = clc_delta,
    Resourcelist = clc_resourcelist,
    Userinfo = clc_userinfo,
    Fileconsistency = clc_fileconsistency,
    Voicedata = clc_voicedata,
    Requestcvarvalue = clc_requestcvarvalue,
    Requestcvarvalue2 = clc_requestcvarvalue2,
}

impl ClcMessage {
    /// Every assigned `clc_*` id, in ascending order.
    pub const ALL: [ClcMessage; 11] = [
        ClcMessage::Bad,
        ClcMessage::Nop,
        ClcMessage::Move,
        ClcMessage::Stringcmd,
        ClcMessage::Delta,
        ClcMessage::Resourcelist,
        ClcMessage::Userinfo,
        ClcMessage::Fileconsistency,
        ClcMessage::Voicedata,
        ClcMessage::Requestcvarvalue,
        ClcMessage::Requestcvarvalue2,
    ];

    /// Numeric id (`clc_*` value).
    pub const fn id(self) -> u8 {
        self as u8
    }

    /// Map a numeric id back to a message; `None` for ids > 10.
    pub const fn from_id(id: u8) -> Option<ClcMessage> {
        let mut i = 0;
        while i < Self::ALL.len() {
            if Self::ALL[i] as u8 == id {
                return Some(Self::ALL[i]);
            }
            i += 1;
        }
        None
    }
}

// ---------------------------------------------------------------------------
// limits
// ---------------------------------------------------------------------------

pub const MAX_VISIBLE_PACKET: i32 = 512; // 512 visible entities per frame (hl1 has 256)

pub const MAX_CLIENT_BITS: i32 = 5;
pub const MAX_CLIENTS: i32 = 1 << MAX_CLIENT_BITS; // 5 bits == 32 clients

pub const MAX_WEAPON_BITS: i32 = 5;
pub const MAX_WEAPONS: i32 = 1 << MAX_WEAPON_BITS; // 5 bits == 32 weapons

pub const MAX_EVENT_BITS: i32 = 10;
pub const MAX_EVENTS: i32 = 1 << MAX_EVENT_BITS; // 10 bits == 1024 events

pub const MAX_MODEL_BITS: i32 = 11;
pub const MAX_MODELS: i32 = 1 << MAX_MODEL_BITS; // 11 bits == 2048 models

pub const MAX_SOUND_BITS: i32 = 11;
pub const MAX_SOUNDS: i32 = 1 << MAX_SOUND_BITS; // 11 bits == 2048 sounds

pub const MAX_ENTITY_BITS: i32 = 12;
pub const MAX_EDICTS: i32 = 1 << MAX_ENTITY_BITS; // 12 bits = 4096 edicts

pub const MAX_CUSTOM: i32 = 1024; // max custom resources per level
pub const MAX_USER_MESSAGES: i32 = 191; // another 63 messages reserved for engine routines
pub const MAX_DLIGHTS: i32 = 32; // dynamic lights (rendered per one frame)
pub const MAX_ELIGHTS: i32 = 64; // entity only point lights
pub const MAX_LIGHTSTYLES: i32 = 256; // a byte limit, don't modify
pub const MAX_RENDER_DECALS: i32 = 4096; // max rendering decals per a level

/// Max number of history commands to send (2 by default) in case of dropped packets.
pub const NUM_BACKUP_COMMAND_BITS: i32 = 4;
pub const MAX_BACKUP_COMMANDS: i32 = 1 << NUM_BACKUP_COMMAND_BITS;

pub const MAX_RESOURCES: i32 = MAX_MODELS + MAX_SOUNDS + MAX_CUSTOM + MAX_EVENTS;

// ---------------------------------------------------------------------------
// sound flags
// ---------------------------------------------------------------------------

pub const SND_VOLUME: i32 = 1 << 0; // a scaled byte
pub const SND_ATTENUATION: i32 = 1 << 1; // a byte
pub const SND_LARGE_INDEX: i32 = 1 << 2; // send sound as short
pub const SND_PITCH: i32 = 1 << 3; // a byte
pub const SND_SENTENCE: i32 = 1 << 4; // set if sound num is actually a sentence num
pub const SND_STOP: i32 = 1 << 5; // stop the sound
pub const SND_CHANGE_VOL: i32 = 1 << 6; // change sound vol
pub const SND_CHANGE_PITCH: i32 = 1 << 7; // change sound pitch
pub const SND_SPAWNING: i32 = 1 << 8; // spawning (not sent across network)

// ---------------------------------------------------------------------------
// decal flags
// ---------------------------------------------------------------------------

pub const FDECAL_PERMANENT: i32 = 0x01; // should not be removed for new decals
pub const FDECAL_USE_LANDMARK: i32 = 0x02; // decal on bmodel without origin-brush
pub const FDECAL_DONTSAVE: i32 = 0x04; // loaded from adjacent level, don't save
// reserved 0x08, reserved 0x10 (comments in the original, no defines)
pub const FDECAL_USESAXIS: i32 = 0x20; // uses the s axis field (footprints)
pub const FDECAL_STUDIO: i32 = 0x40; // indicates a studio decal
pub const FDECAL_LOCAL_SPACE: i32 = 0x80; // decal is in local space

// ---------------------------------------------------------------------------
// resourcelist_t
// ---------------------------------------------------------------------------

/// `resourcelist_t` from the original header (`CS_SIZE` = 64, see dedup note).
#[derive(Debug, Clone)]
pub struct ResourceList {
    pub rescount: i32,
    pub restype: [i32; MAX_RESOURCES as usize],
    pub resnames: [[u8; CS_SIZE]; MAX_RESOURCES as usize],
}

/// Original C typedef name.
#[allow(non_camel_case_types)]
pub type resourcelist_t = ResourceList;
