//! Порт `xash3d/engine/client/cl_parse.c` (1840 строк) — парсинг серверных
//! сообщений клиента, standalone crate (zero deps).
//!
//! Что портировано реально (pure decode, без глобального состояния движка):
//! - таблица `svc_strings[64]` и `CL_MsgInfo` (engine + user registry поиск);
//! - локальный MSG-ридер (см. ниже) и все pure-парсеры пакетов:
//!   sound/restore-sound, particle, static entity, bsp/studio decal,
//!   soundfade, serverdata-header, lightstyle, set/add/crosshair angle,
//!   register-usermessage, updateuserinfo (+`Info_ValueForKey`/`Q_atoi`),
//!   precache model/sound/event, updatepings, serverinfo, resourcelist,
//!   director, screenshake/screenfade (user-msg колбэки), cvar-value запросы
//!   (+ построение ответов), user-message payload, stufftext-прогресс;
//! - заголовки clientdata/baseline (тело — delta-кодек из net_encode.c, см. NEEDS);
//! - `CL_ParseServerMessage`: dispatch-цикл по `svc_*`, возвращает
//!   [`ParsedMessage`] шейпы; после внешнего (delta/temp/event/packetentities)
//!   сообщения цикл останавливается — resync без их кодеков невозможен честно;
//! - история последних 32 команд (`CL_Parse_RecordCommand`/`WriteMessageHistory`
//!   расчётная часть), `CL_UserMsgStub`, layout `buffer.dat` для error-dump.
//!
//! Применение эффектов/сущностей (звук, частицы, статики, скачивание ресурсов,
//! player-массив, HUD-колбэки и т.п.) — трейт [`ClientEffects`] с нейтральными
//! дефолтами + свободные `apply_*` поверх него (apply-слой в конце файла).
//! Парсинг от применения отделён намеренно.
//!
//! integrator: dedup — [`MsgReader`]/[`MsgRead`] это локальная минимальная копия
//! семантики `engine/common/net_buffer.c` (`BF_Read*`): LSB-first битовый поток,
//! sticky overflow, `ReadUBitLong(8)` на хвосте <8 бит возвращает 0 молча,
//! `ReadSBitLong` = двухкомплементное отображение. При появлении общего
//! net_buffer-крейта заменить этот ридер, сохранив overflow-поведение 1-в-1.

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// Константы (protocol.h / const.h / common.h / client.h, значения как в C)
// ---------------------------------------------------------------------------

pub const PROTOCOL_VERSION: i32 = 48;
pub const SVC_LASTMSG: i32 = 64;
pub const MAX_USER_MESSAGES: i32 = 191;
pub const MAX_CLIENT_BITS: u32 = 5;
pub const MAX_CLIENTS: i32 = 1 << 5;
pub const MAX_WEAPON_BITS: u32 = 5;
pub const MAX_EVENT_BITS: u32 = 10;
pub const MAX_EVENTS: i32 = 1 << 10;
pub const MAX_MODEL_BITS: u32 = 11;
pub const MAX_MODELS: i32 = 1 << 11;
pub const MAX_SOUND_BITS: u32 = 11;
pub const MAX_SOUNDS: i32 = 1 << 11;
pub const MAX_STATIC_ENTITIES: i32 = 512;
pub const MAX_STRING: usize = 256;
pub const CS_SIZE: usize = 64;
/// C: `MAX_SYSPATH == PATH_MAX` (4096 на Linux); лимит `BF_ReadStringExt`.
pub const MAX_SYSPATH: usize = 4096;
pub const MAX_CDTRACKS: i32 = 32;
pub const VOL_NORM: f32 = 1.0;
pub const ATTN_NONE: f32 = 0.0;
pub const PITCH_NORM: i32 = 100;
pub const K_RENDER_NORMAL: i32 = 0;
/// `PRINT_CHAT` = 3 (enum messagelevel_t в common.h: LOW/MEDIUM/HIGH/CHAT).
pub const PRINT_CHAT: i32 = 3;
pub const SINGLEPLAYER_BACKUP: i32 = 16;
/// `ENGINE_WRITE_LARGE_COORD` (engine_features.h, бит 0).
pub const ENGINE_WRITE_LARGE_COORD: u32 = 1 << 0;
/// `t_sound` (custom.h resourcetype_t) — resourcelist: префикс `sound/`.
pub const T_SOUND: i32 = 0;
pub const MSG_COUNT: usize = 32;
pub const MSG_MASK: i32 = (MSG_COUNT as i32) - 1;
pub const CLC_STRINGCMD: i32 = 3;
pub const CLC_REQUESTCVARVALUE: u8 = 9;
pub const CLC_REQUESTCVARVALUE2: u8 = 10;

// sound flags (protocol.h)
pub const SND_VOLUME: i32 = 1 << 0;
pub const SND_ATTENUATION: i32 = 1 << 1;
pub const SND_LARGE_INDEX: i32 = 1 << 2;
pub const SND_PITCH: i32 = 1 << 3;
pub const SND_SENTENCE: i32 = 1 << 4;
pub const SND_STOP: i32 = 1 << 5;
pub const SND_CHANGE_VOL: i32 = 1 << 6;
pub const SND_CHANGE_PITCH: i32 = 1 << 7;
pub const SND_SPAWNING: i32 = 1 << 8;

// screenfade flags (shake.h)
pub const FFADE_IN: i32 = 0x0000;
pub const FFADE_OUT: i32 = 0x0001;
pub const FFADE_MODULATE: i32 = 0x0002;
pub const FFADE_STAYOUT: i32 = 0x0004;
pub const FFADE_LONGFADE: i32 = 0x0008;

// svc_* коды (protocol.h). Полный список имён — SVC_STRINGS ниже.
pub const SVC_BAD: i32 = 0;
pub const SVC_NOP: i32 = 1;
pub const SVC_DISCONNECT: i32 = 2;
pub const SVC_CHANGING: i32 = 3;
pub const SVC_VERSION: i32 = 4;
pub const SVC_SETVIEW: i32 = 5;
pub const SVC_SOUND: i32 = 6;
pub const SVC_TIME: i32 = 7;
pub const SVC_PRINT: i32 = 8;
pub const SVC_STUFFTEXT: i32 = 9;
pub const SVC_SETANGLE: i32 = 10;
pub const SVC_SERVERDATA: i32 = 11;
pub const SVC_LIGHTSTYLE: i32 = 12;
pub const SVC_UPDATEUSERINFO: i32 = 13;
pub const SVC_DELTATABLE: i32 = 14;
pub const SVC_CLIENTDATA: i32 = 15;
pub const SVC_STOPSND: i32 = 16;
pub const SVC_UPDATEPINGS: i32 = 17;
pub const SVC_PARTICLE: i32 = 18;
pub const SVC_RESTORESOUND: i32 = 19;
pub const SVC_SPAWNSTATIC: i32 = 20;
pub const SVC_EVENT_RELIABLE: i32 = 21;
pub const SVC_SPAWNBASELINE: i32 = 22;
pub const SVC_TEMP_ENTITY: i32 = 23;
pub const SVC_SETPAUSE: i32 = 24;
pub const SVC_SIGNONNUM: i32 = 25;
pub const SVC_CENTERPRINT: i32 = 26;
pub const SVC_EVENT: i32 = 27;
pub const SVC_SOUNDINDEX: i32 = 28;
pub const SVC_AMBIENTSOUND: i32 = 29;
pub const SVC_INTERMISSION: i32 = 30;
pub const SVC_MODELINDEX: i32 = 31;
pub const SVC_CDTRACK: i32 = 32;
pub const SVC_SERVERINFO: i32 = 33;
pub const SVC_EVENTINDEX: i32 = 34;
pub const SVC_WEAPONANIM: i32 = 35;
pub const SVC_BSPDECAL: i32 = 36;
pub const SVC_ROOMTYPE: i32 = 37;
pub const SVC_ADDANGLE: i32 = 38;
pub const SVC_USERMESSAGE: i32 = 39;
pub const SVC_PACKETENTITIES: i32 = 40;
pub const SVC_DELTAPACKETENTITIES: i32 = 41;
pub const SVC_CHOKECOUNT: i32 = 42;
pub const SVC_RESOURCELIST: i32 = 43;
pub const SVC_DELTA_MOVE_VARS: i32 = 44;
pub const SVC_CUSTOMIZATION: i32 = 45;
pub const SVC_CROSSHAIRANGLE: i32 = 47;
pub const SVC_SOUNDFADE: i32 = 48;
pub const SVC_DIRECTOR: i32 = 51;
pub const SVC_STUDIODECAL: i32 = 52;
pub const SVC_QUERYCVARVALUE: i32 = 57;
pub const SVC_QUERYCVARVALUE2: i32 = 58;

/// C: `svc_strings[256]` в cl_parse.c инициализированы только первые 64.
pub const SVC_STRINGS: [&str; 64] = [
    "svc_bad", "svc_nop", "svc_disconnect", "svc_changing", "svc_version",
    "svc_setview", "svc_sound", "svc_time", "svc_print", "svc_stufftext",
    "svc_setangle", "svc_serverdata", "svc_lightstyle", "svc_updateuserinfo",
    "svc_deltatable", "svc_clientdata", "svc_stopsound", "svc_updatepings",
    "svc_particle", "svc_restoresound", "svc_spawnstatic", "svc_event_reliable",
    "svc_spawnbaseline", "svc_temp_entity", "svc_setpause", "svc_signonnum",
    "svc_centerprint", "svc_event", "svc_soundindex", "svc_ambientsound",
    "svc_intermission", "svc_modelindex", "svc_cdtrack", "svc_serverinfo",
    "svc_eventindex", "svc_weaponanim", "svc_bspdecal", "svc_roomtype",
    "svc_addangle", "svc_usermessage", "svc_packetentities",
    "svc_deltapacketentities", "svc_chokecount", "svc_resourcelist",
    "svc_deltamovevars", "svc_customization", "svc_unused46",
    "svc_crosshairangle", "svc_soundfade", "svc_unused49", "svc_unused50",
    "svc_director", "svc_studiodecal", "svc_unused53", "svc_unused54",
    "svc_unused55", "svc_unused56", "svc_querycvarvalue", "svc_querycvarvalue2",
    "svc_unused59", "svc_unused60", "svc_unused61", "svc_unused62",
    "svc_unused63",
];

/// C: `int CL_UPDATE_BACKUP = SINGLEPLAYER_BACKUP;` (mutable global).
pub static CL_UPDATE_BACKUP: std::sync::atomic::AtomicI32 =
    std::sync::atomic::AtomicI32::new(SINGLEPLAYER_BACKUP);

/// C: `bound(min, v, max)` — кламп в [min, max].
pub fn bound<T: Ord>(min: T, v: T, max: T) -> T {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// C: `Q_strncpy(dst, src, MAX_STRING)` — не более `size-1` символов + NUL.
fn trunc_cstr(s: &str, size: usize) -> String {
    s.chars().take(size.saturating_sub(1)).collect()
}

// ---------------------------------------------------------------------------
// MSG-ридер (dedup: локальная копия net_buffer.c, см. шапку файла)
// ---------------------------------------------------------------------------

/// Минимальный трейт ридера: примитивы net_buffer + производные через default.
pub trait MsgRead {
    /// C: `BF_ReadOneBit` — 1 бит, LSB-first; при overflow возвращает 0.
    fn read_one_bit(&mut self) -> i32;
    /// C: `BF_ReadUBitLong(numbits)`, numbits в 0..=32 для всех вызовов в C.
    fn read_ubit_long(&mut self, numbits: u32) -> u32;
    fn bits_left(&self) -> i64;
    /// C: `BF_GetNumBytesRead` = iCurBit >> 3.
    fn bytes_read(&self) -> usize;
    /// C: `BF_CheckOverflow` (sticky: однажды взведён — всегда true).
    fn check_overflow(&mut self) -> bool;
    /// C: `host.features & ENGINE_WRITE_LARGE_COORD` для `BF_ReadCoord`.
    fn large_coord(&self) -> bool;

    fn read_sbit_long(&mut self, numbits: u32) -> i32 {
        if numbits == 0 {
            return 0;
        }
        let r = self.read_ubit_long(numbits - 1) as i64;
        let sign = self.read_one_bit();
        if sign != 0 {
            (-((1i64 << (numbits - 1)) - r)) as i32
        } else {
            r as i32
        }
    }
    fn read_char(&mut self) -> i32 {
        self.read_sbit_long(8)
    }
    fn read_byte(&mut self) -> i32 {
        self.read_ubit_long(8) as i32
    }
    fn read_short(&mut self) -> i32 {
        self.read_sbit_long(16)
    }
    fn read_word(&mut self) -> i32 {
        self.read_ubit_long(16) as i32
    }
    fn read_long(&mut self) -> i32 {
        self.read_sbit_long(32)
    }
    fn read_float(&mut self) -> f32 {
        // BF_ReadBits(32) + LittleFloat: wire little-endian, bits = float bits.
        f32::from_bits(self.read_ubit_long(32))
    }
    fn read_bit_angle(&mut self, numbits: u32) -> f32 {
        let shift = (1u32 << numbits) as f32;
        let i = self.read_ubit_long(numbits) as f32;
        let mut f = i * (360.0f32 / shift);
        if f < -180.0 {
            f += 360.0;
        } else if f > 180.0 {
            f -= 360.0;
        }
        f
    }
    /// C macro: `BF_ReadAngle = ReadChar * (360/256)`.
    fn read_angle(&mut self) -> f32 {
        self.read_char() as f32 * (360.0f32 / 256.0f32)
    }
    fn read_coord(&mut self) -> f32 {
        if self.large_coord() {
            self.read_short() as f32 * (1.0f32 / 2.0f32)
        } else {
            self.read_short() as f32 * (1.0f32 / 8.0f32)
        }
    }
    fn read_vec3_coord(&mut self) -> [f32; 3] {
        [self.read_coord(), self.read_coord(), self.read_coord()]
    }
    /// C: `BF_ReadBytes` через `BF_ReadBits` (побайтно `ReadUBitLong(8)`).
    fn read_bytes(&mut self, n: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(self.read_byte() as u8);
        }
        out
    }
    fn read_string_ext(&mut self, line: bool) -> String {
        let mut out: Vec<u8> = Vec::new();
        loop {
            let c = self.read_byte();
            if c == 0 {
                break;
            }
            if line && c == b'\n' as i32 {
                break;
            }
            out.push(if c == b'%' as i32 { b'.' } else { c as u8 });
            if out.len() >= MAX_SYSPATH - 1 {
                break;
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }
    fn read_string(&mut self) -> String {
        self.read_string_ext(false)
    }
    fn read_string_line(&mut self) -> String {
        self.read_string_ext(true)
    }
}

/// Конкретный ридер поверх `&[u8]`; `n_data_bits` может быть < data.len()*8
/// (user-messages: `sizebuf_t { .., 0, iSize * 8 }`).
#[derive(Debug, Clone)]
pub struct MsgReader<'a> {
    data: &'a [u8],
    cur_bit: usize,
    n_data_bits: usize,
    overflow: bool,
    large_coord: bool,
}

impl<'a> MsgReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            cur_bit: 0,
            n_data_bits: data.len() * 8,
            overflow: false,
            large_coord: false,
        }
    }
    pub fn with_bit_len(data: &'a [u8], n_bits: usize) -> Self {
        let mut r = Self::new(data);
        r.n_data_bits = n_bits.min(data.len() * 8);
        r
    }
    pub fn with_large_coord(mut self, large: bool) -> Self {
        self.large_coord = large;
        self
    }
    pub fn set_large_coord(&mut self, v: bool) {
        self.large_coord = v;
    }
    pub fn overflow_flag(&self) -> bool {
        self.overflow
    }
    /// C: `BF_SeekToBit`.
    pub fn seek_to_bit(&mut self, bit: usize) {
        self.cur_bit = bit;
    }
    fn overflow_for(&mut self, n: usize) -> bool {
        if self.cur_bit + n > self.n_data_bits {
            self.overflow = true;
        }
        self.overflow
    }
}

impl MsgRead for MsgReader<'_> {
    fn read_one_bit(&mut self) -> i32 {
        if !self.overflow_for(1) {
            let v = (self.data[self.cur_bit >> 3] >> (self.cur_bit & 7)) & 1;
            self.cur_bit += 1;
            (v != 0) as i32
        } else {
            0
        }
    }
    fn read_ubit_long(&mut self, numbits: u32) -> u32 {
        if numbits == 8 {
            let left = self.bits_left();
            if (0..8).contains(&left) {
                return 0; // C: end of message, без взведения overflow
            }
        }
        let n = numbits as usize;
        if self.cur_bit + n > self.n_data_bits {
            self.overflow = true;
            self.cur_bit = self.n_data_bits;
            return 0;
        }
        // LSB-first битовый поток = семантика dword-чтения net_buffer на LE.
        let mut ret: u64 = 0;
        for j in 0..n.min(32) {
            let p = self.cur_bit + j;
            if (self.data[p >> 3] >> (p & 7)) & 1 != 0 {
                ret |= 1u64 << j;
            }
        }
        self.cur_bit += n;
        ret as u32
    }
    fn bits_left(&self) -> i64 {
        self.n_data_bits as i64 - self.cur_bit as i64
    }
    fn bytes_read(&self) -> usize {
        self.cur_bit >> 3
    }
    fn check_overflow(&mut self) -> bool {
        self.overflow_for(0)
    }
    fn large_coord(&self) -> bool {
        self.large_coord
    }
}

// ---------------------------------------------------------------------------
// Ошибки (C: Host_Error abort-ы парсинга)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    Overflow,
    SvcBad,
    InvalidProtocol { got: i32, want: i32 },
    SlotOutOfRange { slot: i32 },
    ModelIndexOutOfRange { index: i32 },
    SoundIndexOutOfRange { index: i32 },
    EventIndexOutOfRange { index: i32 },
    BaselineOutOfRange { newnum: i32, max_entities: i32 },
    UserMessageOutOfRange { svc_num: i32 },
    UserMessageUnregistered { svc_num: i32 },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}
impl std::error::Error for ParseError {}

// ---------------------------------------------------------------------------
// Pure-парсеры пакетов
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct SoundPacket {
    pub flags: i32,
    pub sound: i32,
    pub chan: i32,
    pub volume: f32,
    pub attn: f32,
    pub pitch: i32,
    pub entnum: i32,
    pub pos: [f32; 3],
}

/// C: `CL_ParseSoundPacket` (декод; `S_StartSound`/`S_AmbientSound` — apply).
pub fn parse_sound_packet<R: MsgRead>(r: &mut R) -> SoundPacket {
    let flags = r.read_word();
    let sound = if flags & SND_LARGE_INDEX != 0 {
        r.read_word()
    } else {
        r.read_byte()
    };
    let chan = r.read_byte();
    let volume = if flags & SND_VOLUME != 0 {
        r.read_byte() as f32 / 255.0
    } else {
        VOL_NORM
    };
    let attn = if flags & SND_ATTENUATION != 0 {
        r.read_byte() as f32 / 64.0
    } else {
        ATTN_NONE
    };
    let pitch = if flags & SND_PITCH != 0 {
        r.read_byte()
    } else {
        PITCH_NORM
    };
    let entnum = r.read_word();
    let pos = r.read_vec3_coord();
    SoundPacket { flags, sound, chan, volume, attn, pitch, entnum, pos }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestoreSoundPacket {
    pub base: SoundPacket,
    pub word_index: i32,
    pub sample_pos: f64,
    pub forced_end: f64,
}

/// C: `CL_ParseRestoreSoundPacket`. Порядок чтения в C: после pitch — lookup
/// sentence/sound_index (без wire-эффекта), затем entnum/pos, wordIndex,
/// 16 байт двумя double (`BF_ReadBytes` в LE-память).
pub fn parse_restore_sound_packet<R: MsgRead>(r: &mut R) -> RestoreSoundPacket {
    let flags = r.read_word();
    let sound = if flags & SND_LARGE_INDEX != 0 {
        r.read_word()
    } else {
        r.read_byte()
    };
    let chan = r.read_byte();
    let volume = if flags & SND_VOLUME != 0 {
        r.read_byte() as f32 / 255.0
    } else {
        VOL_NORM
    };
    let attn = if flags & SND_ATTENUATION != 0 {
        r.read_byte() as f32 / 64.0
    } else {
        ATTN_NONE
    };
    let pitch = if flags & SND_PITCH != 0 {
        r.read_byte()
    } else {
        PITCH_NORM
    };
    let entnum = r.read_word();
    let pos = r.read_vec3_coord();
    let word_index = r.read_byte();
    let sp = r.read_bytes(8);
    let fe = r.read_bytes(8);
    RestoreSoundPacket {
        base: SoundPacket { flags, sound, chan, volume, attn, pitch, entnum, pos },
        word_index,
        sample_pos: f64::from_le_bytes(sp.try_into().unwrap_or([0; 8])),
        forced_end: f64::from_le_bytes(fe.try_into().unwrap_or([0; 8])),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParticlePacket {
    pub org: [f32; 3],
    pub dir: [f32; 3],
    pub count: i32,
    pub color: i32,
    pub life: f32,
}

/// C: `CL_ParseParticles`. count==255 раскручивается в 1024; life = byte*0.125.
pub fn parse_particles<R: MsgRead>(r: &mut R) -> ParticlePacket {
    let org = r.read_vec3_coord();
    let mut dir = [0.0f32; 3];
    for i in 0..3 {
        dir[i] = r.read_char() as f32 * (1.0f32 / 16.0);
    }
    let mut count = r.read_byte();
    let color = r.read_byte();
    if count == 255 {
        count = 1024;
    }
    let life = r.read_byte() as f32 * 0.125;
    ParticlePacket { org, dir, count, color, life }
}

/// C-ветка: `life != 0 && count == 1` → одна `pt_static` частица, иначе эффект.
pub fn is_single_static_particle(p: &ParticlePacket) -> bool {
    p.life != 0.0 && p.count == 1
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticEntity {
    pub modelindex: i32, // BF_ReadShort
    pub sequence: i32,
    pub frame: i32,
    pub colormap: i32, // BF_ReadWord
    pub skin: i32,
    pub origin: [f32; 3],
    pub angles: [f32; 3],
    pub rendermode: i32,
    /// Читаются только при rendermode != kRenderNormal (C-условие).
    pub renderamt: Option<i32>,
    pub rendercolor: Option<[i32; 3]>,
    pub renderfx: Option<i32>,
}

/// C: `CL_ParseStaticEntity` (декод entity_state; аллокация/efrags — apply).
pub fn parse_static_entity<R: MsgRead>(r: &mut R) -> StaticEntity {
    let modelindex = r.read_short();
    let sequence = r.read_byte();
    let frame = r.read_byte();
    let colormap = r.read_word();
    let skin = r.read_byte();
    let mut origin = [0.0f32; 3];
    let mut angles = [0.0f32; 3];
    for i in 0..3 {
        origin[i] = r.read_coord();
        angles[i] = r.read_bit_angle(16);
    }
    let rendermode = r.read_byte();
    let (mut renderamt, mut rendercolor, mut renderfx) = (None, None, None);
    if rendermode != K_RENDER_NORMAL {
        renderamt = Some(r.read_byte());
        rendercolor = Some([r.read_byte(), r.read_byte(), r.read_byte()]);
        renderfx = Some(r.read_byte());
    }
    StaticEntity {
        modelindex, sequence, frame, colormap, skin, origin, angles,
        rendermode, renderamt, rendercolor, renderfx,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticDecal {
    pub origin: [f32; 3],
    pub decal_index: i32,  // BF_ReadWord
    pub entity_index: i32, // BF_ReadShort
    pub model_index: i32,  // BF_ReadWord только если entity_index > 0, иначе 0
    pub flags: i32,
    pub scale: f32, // BF_ReadWord / 4096
}

/// C: `CL_ParseStaticDecal`.
pub fn parse_static_decal<R: MsgRead>(r: &mut R) -> StaticDecal {
    let origin = r.read_vec3_coord();
    let decal_index = r.read_word();
    let entity_index = r.read_short();
    let model_index = if entity_index > 0 { r.read_word() } else { 0 };
    let flags = r.read_byte();
    let scale = r.read_word() as f32 / 4096.0;
    StaticDecal { origin, decal_index, entity_index, model_index, flags, scale }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StudioDecal {
    pub pos: [f32; 3],
    pub start: [f32; 3],
    pub decal_index: i32,
    pub entity_index: i32,
    pub flags: i32,
    pub sequence: i32, // BF_ReadShort (modelstate_t)
    pub frame: i32,    // BF_ReadShort
    pub blending: [i32; 2],
    pub controller: [i32; 4],
    pub model_index: i32,
    pub body: i32,
    pub skin: i32,
}

/// C: `CL_ParseStudioDecal` (порядок: pos, start, decal, entity, flags, state…).
pub fn parse_studio_decal<R: MsgRead>(r: &mut R) -> StudioDecal {
    let pos = r.read_vec3_coord();
    let start = r.read_vec3_coord();
    let decal_index = r.read_word();
    let entity_index = r.read_word();
    let flags = r.read_byte();
    let sequence = r.read_short();
    let frame = r.read_short();
    let blending = [r.read_byte(), r.read_byte()];
    let controller = [r.read_byte(), r.read_byte(), r.read_byte(), r.read_byte()];
    let model_index = r.read_word();
    let body = r.read_byte();
    let skin = r.read_byte();
    StudioDecal {
        pos, start, decal_index, entity_index, flags, sequence, frame,
        blending, controller, model_index, body, skin,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoundFade {
    pub fade_percent: f32, // raw byte как float (C не масштабирует)
    pub hold_time: f32,
    pub fade_out_seconds: f32,
    pub fade_in_seconds: f32,
}

/// C: `CL_ParseSoundFade`. Внимание: apply (`S_FadeClientVolume`) в C получает
/// аргументы в порядке (fadePercent, fadeOutSeconds, holdTime, fadeInSeconds).
pub fn parse_sound_fade<R: MsgRead>(r: &mut R) -> SoundFade {
    SoundFade {
        fade_percent: r.read_byte() as f32,
        hold_time: r.read_byte() as f32,
        fade_out_seconds: r.read_byte() as f32,
        fade_in_seconds: r.read_byte() as f32,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ServerData {
    pub protocol: i32,
    pub servercount: i32,
    pub checksum: i32,
    pub playernum: i32,
    pub maxclients: i32,
    pub max_entities: i32, // bound(600, word, 4096)
    pub mapname: String,
    pub maptitle: String,
    pub background: bool,
    pub gamefolder: String,
    pub features: u32, // (uint)BF_ReadLong
}

/// C: `CL_ParseServerData` — только wire-часть. При несовпадении протокола C
/// делает `Host_Error` сразу после чтения long (дальше поток не потребляется),
/// что здесь — [`ParseError::InvalidProtocol`].
pub fn parse_server_data<R: MsgRead>(r: &mut R) -> Result<ServerData, ParseError> {
    let protocol = r.read_long();
    if protocol != PROTOCOL_VERSION {
        return Err(ParseError::InvalidProtocol { got: protocol, want: PROTOCOL_VERSION });
    }
    let servercount = r.read_long();
    let checksum = r.read_long();
    let playernum = r.read_byte();
    let maxclients = r.read_byte();
    let max_entities = bound(600, r.read_word(), 4096);
    let mapname = trunc_cstr(&r.read_string(), MAX_STRING);
    let maptitle = trunc_cstr(&r.read_string(), MAX_STRING);
    let background = r.read_one_bit() != 0;
    let gamefolder = trunc_cstr(&r.read_string(), MAX_STRING);
    let features = r.read_long() as u32;
    Ok(ServerData {
        protocol, servercount, checksum, playernum, maxclients, max_entities,
        mapname, maptitle, background, gamefolder, features,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct LightStyle {
    pub style: i32,
    pub pattern: String,
    pub value: f32,
}

/// C: `CL_ParseLightStyle`.
pub fn parse_light_style<R: MsgRead>(r: &mut R) -> LightStyle {
    let style = r.read_byte();
    let pattern = r.read_string();
    let value = r.read_float();
    LightStyle { style, pattern, value }
}

/// C: `CL_ParseSetAngle` — три `BF_ReadBitAngle(16)`.
pub fn parse_set_angle<R: MsgRead>(r: &mut R) -> [f32; 3] {
    [r.read_bit_angle(16), r.read_bit_angle(16), r.read_bit_angle(16)]
}

/// C: `CL_ParseAddAngle` — один yaw.
pub fn parse_add_angle<R: MsgRead>(r: &mut R) -> f32 {
    r.read_bit_angle(16)
}

/// C: `CL_ParseCrosshairAngle` — `[char*0.2, char*0.2, 0.0]`.
pub fn parse_crosshair_angle<R: MsgRead>(r: &mut R) -> [f32; 3] {
    let x = r.read_char() as f32 * 0.2;
    let y = r.read_char() as f32 * 0.2;
    [x, y, 0.0]
}

#[derive(Debug, Clone, PartialEq)]
pub struct UserMessageRegistration {
    pub svc_num: i32, // bound(0, byte, 255)
    pub size: i32,    // 0xFF -> -1 (variable)
    pub name: String,
}

/// C: `CL_RegisterUserMessage` (декод; `CL_LinkUserMessage` — apply).
pub fn parse_register_user_message<R: MsgRead>(r: &mut R) -> UserMessageRegistration {
    let mut svc_num = r.read_byte();
    let mut size = r.read_byte();
    let name = r.read_string();
    if size == 0xFF {
        size = -1;
    }
    svc_num = bound(0, svc_num, 255);
    UserMessageRegistration { svc_num, size, name }
}

/// C: `Q_atoi` (crtlib.c): пробелы, знак, hex `0x`, char-литерал `'c`, decimal.
pub fn q_atoi(s: &str) -> i32 {
    let b: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < b.len() && b[i] == ' ' {
        i += 1;
    }
    if i >= b.len() {
        return 0;
    }
    let mut sign: i32 = 1;
    if b[i] == '-' {
        sign = -1;
        i += 1;
    }
    if i + 1 < b.len() && b[i] == '0' && (b[i + 1] == 'x' || b[i + 1] == 'X') {
        i += 2;
        let mut val: i32 = 0;
        while i < b.len() {
            let c = b[i];
            i += 1;
            let d = match c {
                '0'..='9' => c as i32 - '0' as i32,
                'a'..='f' => c as i32 - 'a' as i32 + 10,
                'A'..='F' => c as i32 - 'A' as i32 + 10,
                _ => return val.wrapping_mul(sign),
            };
            val = val.wrapping_shl(4).wrapping_add(d);
        }
        return val.wrapping_mul(sign);
    }
    if i < b.len() && b[i] == '\'' {
        let c = if i + 1 < b.len() { b[i + 1] as i32 } else { 0 };
        return sign.wrapping_mul(c);
    }
    let mut val: i32 = 0;
    while i < b.len() {
        let c = b[i];
        i += 1;
        if !c.is_ascii_digit() {
            return val.wrapping_mul(sign);
        }
        val = val.wrapping_mul(10).wrapping_add(c as i32 - '0' as i32);
    }
    val.wrapping_mul(sign)
}

/// C: `Info_ValueForKey` (infostring.c) — `\key\value\key\value…`, отсутствующий
/// ключ → пустая строка. `'\n'` в C обрывает и ключ, и значение (сдвиг дальше).
pub fn info_value_for_key(s: &str, key: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    if i < chars.len() && chars[i] == '\\' {
        i += 1;
    }
    loop {
        let mut pkey = String::new();
        loop {
            if i >= chars.len() {
                let _ = pkey;
                return String::new();
            }
            let c = chars[i];
            if c == '\\' || c == '\n' {
                break;
            }
            pkey.push(c);
            i += 1;
        }
        i += 1; // s++ в C (пропуск разделителя)
        let mut value = String::new();
        while i < chars.len() && chars[i] != '\\' && chars[i] != '\n' {
            value.push(chars[i]);
            i += 1;
        }
        if pkey == key {
            return value;
        }
        if i >= chars.len() {
            return String::new();
        }
        i += 1; // s++ в C
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UserInfoUpdate {
    pub slot: i32,
    pub active: bool,
    pub userinfo: String,
    pub name: String,
    pub model: String,
    pub topcolor: i32,
    pub bottomcolor: i32,
}

/// C: `CL_UpdateUserinfo`. Проверка `slot >= MAX_CLIENTS` в C недостижима
/// (5 бит максимум 31), но сохранена. При `active==false` строка не читается.
pub fn parse_update_userinfo<R: MsgRead>(r: &mut R) -> Result<UserInfoUpdate, ParseError> {
    let slot = r.read_ubit_long(MAX_CLIENT_BITS) as i32;
    if slot >= MAX_CLIENTS {
        return Err(ParseError::SlotOutOfRange { slot });
    }
    let active = r.read_one_bit() != 0;
    if !active {
        return Ok(UserInfoUpdate {
            slot, active,
            userinfo: String::new(), name: String::new(), model: String::new(),
            topcolor: 0, bottomcolor: 0,
        });
    }
    let userinfo = r.read_string();
    let name = info_value_for_key(&userinfo, "name");
    let model = info_value_for_key(&userinfo, "model");
    let topcolor = q_atoi(&info_value_for_key(&userinfo, "topcolor"));
    let bottomcolor = q_atoi(&info_value_for_key(&userinfo, "bottomcolor"));
    Ok(UserInfoUpdate { slot, active, userinfo, name, model, topcolor, bottomcolor })
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrecacheEntry {
    pub index: i32,
    pub path: String,
}

fn parse_precache<R: MsgRead>(
    r: &mut R,
    bits: u32,
    max: i32,
    err: impl Fn(i32) -> ParseError,
) -> Result<PrecacheEntry, ParseError> {
    let index = r.read_ubit_long(bits) as i32;
    // В C проверка до чтения строки (`Host_Error` обрывает поток раньше неё).
    // Для заданных bits недостижима (MAX_* = 1<<bits), сохранена для верности.
    if !(0..max).contains(&index) {
        return Err(err(index));
    }
    let path = r.read_string();
    Ok(PrecacheEntry { index, path })
}

/// C: `CL_PrecacheModel` (декод; `Mod_RegisterModel` — apply).
pub fn parse_precache_model<R: MsgRead>(r: &mut R) -> Result<PrecacheEntry, ParseError> {
    parse_precache(r, MAX_MODEL_BITS, MAX_MODELS, |index| ParseError::ModelIndexOutOfRange { index })
}
/// C: `CL_PrecacheSound` (декод; `S_RegisterSound` — apply).
pub fn parse_precache_sound<R: MsgRead>(r: &mut R) -> Result<PrecacheEntry, ParseError> {
    parse_precache(r, MAX_SOUND_BITS, MAX_SOUNDS, |index| ParseError::SoundIndexOutOfRange { index })
}
/// C: `CL_PrecacheEvent` (декод; `CL_SetEventIndex` — apply).
pub fn parse_precache_event<R: MsgRead>(r: &mut R) -> Result<PrecacheEntry, ParseError> {
    parse_precache(r, MAX_EVENT_BITS, MAX_EVENTS, |index| ParseError::EventIndexOutOfRange { index })
}

#[derive(Debug, Clone, PartialEq)]
pub struct PingEntry {
    pub slot: i32,
    pub ping: i32,        // ubit 12
    pub packet_loss: i32, // ubit 7
}

/// C: `CL_UpdateUserPings` — пары до нулевого one-bit (макс. MAX_CLIENTS итераций).
pub fn parse_update_pings<R: MsgRead>(r: &mut R) -> Result<Vec<PingEntry>, ParseError> {
    let mut out = Vec::new();
    for _ in 0..MAX_CLIENTS {
        if r.read_one_bit() == 0 {
            break;
        }
        let slot = r.read_ubit_long(MAX_CLIENT_BITS) as i32;
        if slot >= MAX_CLIENTS {
            return Err(ParseError::SlotOutOfRange { slot });
        }
        let ping = r.read_ubit_long(12) as i32;
        let packet_loss = r.read_ubit_long(7) as i32;
        out.push(PingEntry { slot, ping, packet_loss });
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ServerInfoEntry {
    pub key: String,
    pub value: String,
}

/// C: `CL_ServerInfo` (декод; `Info_SetValueForKey` по буферу — apply).
pub fn parse_server_info<R: MsgRead>(r: &mut R) -> ServerInfoEntry {
    let key = r.read_string();
    let value = r.read_string();
    ServerInfoEntry { key, value }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResourceEntry {
    pub restype: i32, // BF_ReadWord; t_sound == 0 (custom.h)
    pub name: String, // Q_strncpy(..., CS_SIZE)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResourceList {
    /// C: `reslist.rescount = BF_ReadWord(msg) - 1` (может быть -1 при word=0).
    pub rescount: i32,
    pub entries: Vec<ResourceEntry>,
}

/// C: `CL_ParseResourceList` (декод списка; скачивание — apply).
pub fn parse_resource_list<R: MsgRead>(r: &mut R) -> ResourceList {
    let rescount = r.read_word() - 1;
    let mut entries = Vec::new();
    for _ in 0..rescount.max(0) {
        let restype = r.read_word();
        let name = trunc_cstr(&r.read_string(), CS_SIZE);
        entries.push(ResourceEntry { restype, name });
    }
    ResourceList { rescount, entries }
}

/// C: `CL_ParseDirector` — byte-size + payload (`pfnDirectorMessage` — apply).
pub fn parse_director<R: MsgRead>(r: &mut R) -> Vec<u8> {
    let size = r.read_byte() as usize;
    r.read_bytes(size)
}

/// C: `CL_ParseBaseline` header (`BF_ReadWord`): `< 0` недостижимо (unsigned),
/// `>= maxEntities` → ошибка. Тело — `MSG_ReadDeltaEntity` (net_encode, NEEDS).
pub fn parse_baseline_header<R: MsgRead>(
    r: &mut R,
    max_entities: i32,
) -> Result<i32, ParseError> {
    let newnum = r.read_word();
    if newnum < 0 {
        return Err(ParseError::BaselineOutOfRange { newnum, max_entities });
    }
    if newnum >= max_entities {
        return Err(ParseError::BaselineOutOfRange { newnum, max_entities });
    }
    Ok(newnum)
}

/// C: префикс ветки `CL_ParseClientData`: `ReadOneBit` + опц. delta_sequence.
/// Дальше `MSG_ReadClientData` и цикл weapondata — внешний кодек (NEEDS).
pub fn parse_client_data_header<R: MsgRead>(r: &mut R) -> Option<u8> {
    if r.read_one_bit() != 0 {
        Some(r.read_byte() as u8)
    } else {
        None
    }
}

/// C: `CL_ParseClientData` — номера кадров, помечаемых dropped:
/// `for j = last+1 .. incoming` (без условия receivedtime>=0 — то внешнее состояние).
pub fn dropped_frame_numbers(last_incoming: i32, incoming: i32) -> Vec<i32> {
    ((last_incoming + 1)..incoming).collect()
}

/// C: дрейф latency в `CL_ParseClientData`: только при 0<=lat<=2;
/// быстрее текущего — сразу observed, иначе +0.001мс за шаг.
pub fn updated_latency(current: f32, observed: f32) -> Option<f32> {
    if !(0.0..=2.0).contains(&observed) {
        return None;
    }
    Some(if observed < current { observed } else { current + 0.001 })
}

/// C: `CL_ParseCustomization` — пустой TODO в оригинале: ничего не читает.
pub fn parse_customization<R: MsgRead>(_r: &mut R) {}

// ---------------------------------------------------------------------------
// User-messages
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct UserMessageDef {
    pub number: i32,
    pub name: String,
    /// -1 = variable size (первый byte payload — размер).
    pub size: i32,
    pub hooked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedUserMessage {
    pub index: usize,
    pub name: String,
    pub svc_num: i32,
    pub payload: Vec<u8>,
}

/// C: `CL_ParseUserMessage` (декод payload в буфер; вызов func — apply).
pub fn parse_user_message<R: MsgRead>(
    r: &mut R,
    svc_num: i32,
    registry: &[UserMessageDef],
) -> Result<ParsedUserMessage, ParseError> {
    if svc_num < SVC_LASTMSG || svc_num >= MAX_USER_MESSAGES + SVC_LASTMSG {
        return Err(ParseError::UserMessageOutOfRange { svc_num });
    }
    let idx = registry.iter().position(|m| m.number == svc_num);
    let idx = match idx {
        Some(i) => i,
        None => return Err(ParseError::UserMessageUnregistered { svc_num }),
    };
    let def = &registry[idx];
    let mut size = def.size;
    if size == -1 {
        size = r.read_byte();
    }
    let payload = r.read_bytes(size.max(0) as usize);
    Ok(ParsedUserMessage {
        index: idx,
        name: def.name.clone(),
        svc_num,
        payload,
    })
}

/// C: `CL_ParseUserMessage` HACKHACK — финальные титры Half-Life:
/// имя без регистра "HudText", игра "valve", payload как C-string == "END3".
pub fn is_hud_text_end(name: &str, gamefolder: &str, payload: &[u8]) -> bool {
    if !name.eq_ignore_ascii_case("HudText") {
        return false;
    }
    if !gamefolder.eq_ignore_ascii_case("valve") {
        return false;
    }
    payload == b"END3" || payload.starts_with(b"END3\0")
}

/// C: `CL_MsgInfo`: engine-имена 0..64, user — поиск по number в реестре.
pub fn msg_info(cmd: i32, registry: &[UserMessageDef]) -> String {
    if (0..SVC_LASTMSG).contains(&cmd) {
        return SVC_STRINGS[cmd as usize].to_string();
    }
    if (SVC_LASTMSG..SVC_LASTMSG + MAX_USER_MESSAGES).contains(&cmd) {
        for m in registry {
            if m.number == cmd {
                return m.name.clone();
            }
        }
    }
    "???".to_string()
}

/// C: `CL_DispatchUserMessage` поиск по имени (вызов func/stub-once — apply).
pub fn find_user_message_by_name<'a>(
    registry: &'a [UserMessageDef],
    name: &str,
) -> Option<&'a UserMessageDef> {
    if name.is_empty() {
        return None;
    }
    registry.iter().find(|m| m.name == name)
}

/// C: `CL_UserMsgStub` — дефолт для пропущенных колбэков, всегда 1.
pub fn user_msg_stub(_name: &str, _size: i32, _buf: &[u8]) -> i32 {
    1
}

// ---------------------------------------------------------------------------
// StuffText
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StuffTextStep {
    pub command: &'static str,
    pub description: &'static str,
    pub percent: f32,
    pub step: f32,
}

/// C: таблица `stufftexttable[]` в cl_parse.c.
pub const STUFFTEXT_TABLE: [StuffTextStep; 8] = [
    StuffTextStep { command: "getresourcelist", description: "Getting resource list", percent: 0.1, step: 0.1 },
    StuffTextStep { command: "modellist", description: "Getting model list", percent: 0.2, step: 0.1 },
    StuffTextStep { command: "soundlist", description: "Getting sound list", percent: 0.3, step: 0.1 },
    StuffTextStep { command: "eventlist", description: "Getting event list", percent: 0.4, step: 0.1 },
    StuffTextStep { command: "lightstyles", description: "Getting light styles", percent: 0.5, step: 0.1 },
    StuffTextStep { command: "usermsgs", description: "Getting user messages", percent: 0.6, step: 0.1 },
    StuffTextStep { command: "deltainfo", description: "Getting delta tables", percent: 0.7, step: 0.1 },
    StuffTextStep { command: "baselines", description: "Getting baselines", percent: 0.8, step: 0.2 },
];

/// C: `stufftextparser` — `last` в C это `char`, сюда кладётся int-индекс.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StuffTextParser {
    pub last: i32,
    pub counter: i32,
}

impl Default for StuffTextParser {
    fn default() -> Self {
        Self { last: 0, counter: 0 }
    }
}

impl StuffTextParser {
    /// C: ветка `cmd <token>` в `CL_ParseStuffText` (только калькуляция процента;
    /// `Cbuf_AddText("menu_connectionprogress …")` — apply).
    pub fn progress_for(&mut self, token: &str) -> Option<(f32, &'static str)> {
        let i = STUFFTEXT_TABLE.iter().position(|e| e.command == token)?;
        let entry = STUFFTEXT_TABLE[i];
        let mut percent = entry.percent;
        if i as i32 == self.last {
            self.counter += 1;
            percent += (1.0 - (-(self.counter as f32) * 2.0).exp()) * entry.step;
        } else {
            self.counter = 0;
        }
        self.last = i as i32;
        Some((percent, entry.description))
    }
}

/// Токены stufftext-строки: первый (`precache`/`cmd`) и второй для `cmd`.
/// Упрощение `COM_ParseFile` (без кавычек/комментариев) — см. NEEDS.
pub fn stufftext_tokens(s: &str) -> (Option<String>, Option<String>) {
    let mut it = s.split_whitespace();
    (it.next().map(|t| t.to_string()), it.next().map(|t| t.to_string()))
}

/// C: `CL_ParseStuffText` — чтение строки (`%`→`.` делает ридер) + токены.
/// Исполнение консолью (`Cbuf_AddFilterText`, меню-прогресс) — apply.
pub fn parse_stuff_text<R: MsgRead>(r: &mut R) -> String {
    r.read_string()
}

/// C: `CL_CheckingSoundResFile`: `filepath = "sound/%s"`.
pub fn sound_res_file_path(name: &str) -> String {
    format!("sound/{}", name)
}

// ---------------------------------------------------------------------------
// ScreenShake / ScreenFade (user-msg колбэки движка, чистая калькуляция)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct ScreenShake {
    pub amplitude: f32,
    pub duration: f32,
    pub frequency: f32,
    pub time: f32,
    pub next_shake: f32,
}

/// C: `CL_ParseScreenShake`: три BF_ReadShort как (word), амплитуда/длительность
/// *1/4096, частота *1/256; `time = now + max(duration, 0.01)`, next_shake=0.
pub fn parse_screen_shake<R: MsgRead>(r: &mut R, now: f32) -> ScreenShake {
    let amplitude = r.read_short() as u16 as f32 * (1.0f32 / 4096.0);
    let duration = r.read_short() as u16 as f32 * (1.0f32 / 4096.0);
    let frequency = r.read_short() as u16 as f32 * (1.0f32 / 256.0);
    ScreenShake {
        amplitude,
        duration,
        frequency,
        time: now + duration.max(0.01),
        next_shake: 0.0,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScreenFade {
    pub duration: f32,
    pub hold_time: f32,
    pub fade_flags: i32,
    pub fader: i32,
    pub fadeg: i32,
    pub fadeb: i32,
    pub fadealpha: i32,
    pub fade_speed: f32,
    pub fade_end: f32,
    pub fade_reset: f32,
}

/// C: `CL_ParseScreenFade` целиком, включая странный порядок ветки FFADE_IN
/// (`fadeReset += now; fadeEnd += fadeReset`) против FFADE_OUT.
pub fn parse_screen_fade<R: MsgRead>(r: &mut R, now: f32) -> ScreenFade {
    let mut duration = r.read_short() as u16 as f32;
    let mut hold_time = r.read_short() as u16 as f32;
    let fade_flags = r.read_short();
    let scale = if fade_flags & FFADE_LONGFADE != 0 {
        1.0f32 / 256.0
    } else {
        1.0f32 / 4096.0
    };
    duration *= scale;
    hold_time *= scale;
    let fader = r.read_byte();
    let fadeg = r.read_byte();
    let fadeb = r.read_byte();
    let fadealpha = r.read_byte();
    let mut fade_speed = 0.0f32;
    let mut fade_end = duration;
    let mut fade_reset = hold_time;
    if duration > 0.0 {
        if fade_flags & FFADE_OUT != 0 {
            if fade_end != 0.0 {
                fade_speed = -(fadealpha as f32) / fade_end;
            }
            fade_end += now;
            fade_reset += fade_end;
        } else {
            if fade_end != 0.0 {
                fade_speed = (fadealpha as f32) / fade_end;
            }
            fade_reset += now;
            fade_end += fade_reset;
        }
    }
    ScreenFade {
        duration, hold_time, fade_flags, fader, fadeg, fadeb, fadealpha,
        fade_speed, fade_end, fade_reset,
    }
}

// ---------------------------------------------------------------------------
// CvarValue запросы + минимальная запись ответа (byte-aligned, как netchan)
// ---------------------------------------------------------------------------

/// Минимальный writer под ответы `clc_requestcvarvalue{,2}`: предполагается
/// байтовая выровненность (в C это отдельная outgoing sizebuf).
#[derive(Debug, Default, Clone)]
pub struct ReplyWriter(pub Vec<u8>);

impl ReplyWriter {
    pub fn new() -> Self {
        Self(Vec::new())
    }
    pub fn write_byte(&mut self, v: u8) {
        self.0.push(v);
    }
    pub fn write_long(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub fn write_string(&mut self, s: &str) {
        self.0.extend_from_slice(s.as_bytes());
        self.0.push(0);
    }
}

/// C: `CL_ParseCvarValue` — декод имени + тело ответа (отправка — apply).
pub fn parse_cvar_value<R: MsgRead>(r: &mut R) -> String {
    r.read_string()
}

pub fn build_cvar_value_reply(value: Option<&str>) -> Vec<u8> {
    let mut w = ReplyWriter::new();
    w.write_byte(CLC_REQUESTCVARVALUE);
    w.write_string(value.unwrap_or("Not Found"));
    w.0
}

/// C: `CL_ParseCvarValue2`: requestID long, имя; ответ: byte,long,имя,значение.
pub fn parse_cvar_value2<R: MsgRead>(r: &mut R) -> (i32, String) {
    let request_id = r.read_long();
    let name = r.read_string();
    (request_id, name)
}

pub fn build_cvar_value2_reply(request_id: i32, name: &str, value: Option<&str>) -> Vec<u8> {
    let mut w = ReplyWriter::new();
    w.write_byte(CLC_REQUESTCVARVALUE2);
    w.write_long(request_id);
    w.write_string(name);
    w.write_string(value.unwrap_or("Not Found"));
    w.0
}

// ---------------------------------------------------------------------------
// История сообщений (msg_debug) и error-dump layout
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OldCmd {
    pub command: i32,
    pub starting_offset: i32,
    pub frame_number: i32,
}

/// C: `msg_debug_t` (`cls_message_debug`): кольцевой буфер последних 32 команд.
#[derive(Debug, Clone)]
pub struct MessageHistory {
    pub oldcmd: [OldCmd; MSG_COUNT],
    pub currentcmd: i32,
    pub parsing: bool,
}

impl Default for MessageHistory {
    fn default() -> Self {
        Self {
            oldcmd: [OldCmd { command: 0, starting_offset: 0, frame_number: 0 }; MSG_COUNT],
            currentcmd: 0,
            parsing: false,
        }
    }
}

impl MessageHistory {
    /// C: `CL_Parse_RecordCommand` — `svc_nop` не записывается и не сдвигает счётчик.
    pub fn record(&mut self, cmd: i32, start_offset: i32, frame_number: i32) {
        if cmd == SVC_NOP {
            return;
        }
        let slot = (self.currentcmd & MSG_MASK) as usize;
        self.currentcmd += 1;
        self.oldcmd[slot] = OldCmd { command: cmd, starting_offset: start_offset, frame_number };
    }

    /// C: `CL_WriteMessageHistory` — 31 предшествующих + отдельная failing-команда.
    /// Возвращает (история, failing). Имена — через [`msg_info`].
    pub fn history_entries(&self, registry: &[UserMessageDef]) -> (Vec<(i32, i32, String)>, OldCmd) {
        let mut thecmd = self.currentcmd - 1;
        thecmd -= (MSG_COUNT as i32) - 1;
        let mut out = Vec::new();
        for _ in 0..(MSG_COUNT as i32 - 1) {
            thecmd &= MSG_MASK;
            let old = self.oldcmd[thecmd as usize];
            out.push((old.frame_number, old.starting_offset, msg_info(old.command, registry)));
            thecmd += 1;
        }
        let fail = self.oldcmd[(thecmd & MSG_MASK) as usize];
        (out, fail)
    }
}

/// C: `CL_WriteErrorMessage` layout в `buffer.dat`: starting_count (int LE),
/// current_count (int LE), сырые байты сообщения. Запись файла —
/// [`apply_write_error_message_file`] (трейт `write_error_buffer`).
pub fn error_message_bytes(starting_count: i32, current_count: i32, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + data.len());
    out.extend_from_slice(&starting_count.to_le_bytes());
    out.extend_from_slice(&current_count.to_le_bytes());
    out.extend_from_slice(data);
    out
}

// ---------------------------------------------------------------------------
// Dispatch: CL_ParseServerMessage шейпы
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum ExternalHeader {
    None,
    ClientData { delta_sequence: Option<u8> },
    Baseline { newnum: i32 },
    PacketEntities { delta: bool },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParsedMessage {
    Nop,
    Disconnect,
    Changing { change: bool },
    SetView { entity: i32 },
    Sound(SoundPacket),
    AmbientSound(SoundPacket),
    Time { time: f32 },
    Print { level: i32, text: String },
    StuffText(String),
    LightStyle(LightStyle),
    SetAngle([f32; 3]),
    ServerData(ServerData),
    AddAngle(f32),
    Particle(ParticlePacket),
    RestoreSound(RestoreSoundPacket),
    SpawnStatic(StaticEntity),
    CrosshairAngle([f32; 3]),
    SetPause { paused: bool },
    Customization,
    CenterPrint(String),
    UpdatePings(Vec<PingEntry>),
    RegisterUserMessage(UserMessageRegistration),
    UpdateUserInfo(UserInfoUpdate),
    Intermission,
    ModelIndex(PrecacheEntry),
    SoundIndex(PrecacheEntry),
    EventIndex(PrecacheEntry),
    SoundFade(SoundFade),
    CdTrack { track: i32, loop_track: i32 },
    ServerInfo(ServerInfoEntry),
    WeaponAnim { anim: i32, body: i32 },
    BspDecal(StaticDecal),
    RoomType { room_type: i32 },
    ChokeCount { count: i32 },
    ResourceList(ResourceList),
    Director(Vec<u8>),
    StudioDecal(StudioDecal),
    QueryCvarValue { name: String },
    QueryCvarValue2 { request_id: i32, name: String },
    UserMessage(ParsedUserMessage),
    /// Сообщение, тело которого декодирует внешний кодек (delta/temp/event/
    /// packetentities/movevars/deltatable). Цикл после него останавливается.
    External { cmd: i32, header: ExternalHeader },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseServerOutput {
    pub messages: Vec<ParsedMessage>,
    /// C: `starting_count = BF_GetNumBytesRead(msg)` на входе.
    pub starting_count: usize,
}

/// C: `CL_ParseServerMessage` — dispatch-цикл. Граф-байты/применение эффектов
/// (graphdata.*, CL_Drop и т.п.) — apply-слой; здесь только шейпы и offsets
/// через `bytes_read()` ридера вызывающим. `svc_bad` → Err, `svc_disconnect`
/// останавливает цикл (в C — `Host_AbortCurrentFrame`), External — тоже стоп
/// (дальше поток декодирует не этот модуль, resync невозможен).
pub fn parse_server_message<R: MsgRead>(
    r: &mut R,
    registry: &[UserMessageDef],
    history: Option<&mut MessageHistory>,
    frame_number: i32,
    max_entities: i32,
) -> Result<ParseServerOutput, ParseError> {
    let starting_count = r.bytes_read();
    let mut history = history;
    let mut out: Vec<ParsedMessage> = Vec::new();
    if let Some(h) = history.as_deref_mut() {
        h.parsing = true;
    }
    let result = loop {
        if r.check_overflow() {
            break Err(ParseError::Overflow);
        }
        let buf_start = r.bytes_read() as i32;
        if r.bits_left() < 8 {
            break Ok(());
        }
        let cmd = r.read_byte();
        if let Some(h) = history.as_deref_mut() {
            h.record(cmd, buf_start, frame_number);
        }
        macro_rules! push {
            ($m:expr) => {
                out.push($m)
            };
        }
        match cmd {
            SVC_BAD => break Err(ParseError::SvcBad),
            SVC_NOP => push!(ParsedMessage::Nop),
            SVC_DISCONNECT => {
                push!(ParsedMessage::Disconnect);
                break Ok(());
            }
            SVC_CHANGING => {
                let change = r.read_one_bit() != 0;
                push!(ParsedMessage::Changing { change });
            }
            SVC_SETVIEW => {
                let entity = r.read_word();
                push!(ParsedMessage::SetView { entity });
            }
            SVC_SOUND => push!(ParsedMessage::Sound(parse_sound_packet(r))),
            SVC_AMBIENTSOUND => push!(ParsedMessage::AmbientSound(parse_sound_packet(r))),
            SVC_TIME => {
                let time = r.read_float();
                push!(ParsedMessage::Time { time });
            }
            SVC_PRINT => {
                let level = r.read_byte();
                let text = r.read_string();
                push!(ParsedMessage::Print { level, text });
            }
            SVC_STUFFTEXT => push!(ParsedMessage::StuffText(parse_stuff_text(r))),
            SVC_LIGHTSTYLE => push!(ParsedMessage::LightStyle(parse_light_style(r))),
            SVC_SETANGLE => push!(ParsedMessage::SetAngle(parse_set_angle(r))),
            SVC_SERVERDATA => match parse_server_data(r) {
                Ok(sd) => push!(ParsedMessage::ServerData(sd)),
                Err(e) => break Err(e),
            },
            SVC_ADDANGLE => push!(ParsedMessage::AddAngle(parse_add_angle(r))),
            SVC_PARTICLE => push!(ParsedMessage::Particle(parse_particles(r))),
            SVC_RESTORESOUND => {
                push!(ParsedMessage::RestoreSound(parse_restore_sound_packet(r)))
            }
            SVC_SPAWNSTATIC => push!(ParsedMessage::SpawnStatic(parse_static_entity(r))),
            SVC_CROSSHAIRANGLE => {
                push!(ParsedMessage::CrosshairAngle(parse_crosshair_angle(r)))
            }
            SVC_SETPAUSE => {
                let paused = r.read_one_bit() != 0;
                push!(ParsedMessage::SetPause { paused });
            }
            SVC_CUSTOMIZATION => {
                parse_customization(r);
                push!(ParsedMessage::Customization);
            }
            SVC_CENTERPRINT => {
                let s = r.read_string();
                push!(ParsedMessage::CenterPrint(s));
            }
            SVC_UPDATEPINGS => match parse_update_pings(r) {
                Ok(v) => push!(ParsedMessage::UpdatePings(v)),
                Err(e) => break Err(e),
            },
            SVC_USERMESSAGE => {
                push!(ParsedMessage::RegisterUserMessage(parse_register_user_message(r)))
            }
            SVC_UPDATEUSERINFO => match parse_update_userinfo(r) {
                Ok(u) => push!(ParsedMessage::UpdateUserInfo(u)),
                Err(e) => break Err(e),
            },
            SVC_INTERMISSION => push!(ParsedMessage::Intermission),
            SVC_MODELINDEX => match parse_precache_model(r) {
                Ok(v) => push!(ParsedMessage::ModelIndex(v)),
                Err(e) => break Err(e),
            },
            SVC_SOUNDINDEX => match parse_precache_sound(r) {
                Ok(v) => push!(ParsedMessage::SoundIndex(v)),
                Err(e) => break Err(e),
            },
            SVC_EVENTINDEX => match parse_precache_event(r) {
                Ok(v) => push!(ParsedMessage::EventIndex(v)),
                Err(e) => break Err(e),
            },
            SVC_SOUNDFADE => push!(ParsedMessage::SoundFade(parse_sound_fade(r))),
            SVC_CDTRACK => {
                let track = bound(1, r.read_byte(), MAX_CDTRACKS);
                let loop_track = bound(1, r.read_byte(), MAX_CDTRACKS);
                push!(ParsedMessage::CdTrack { track, loop_track });
            }
            SVC_SERVERINFO => push!(ParsedMessage::ServerInfo(parse_server_info(r))),
            SVC_WEAPONANIM => {
                let anim = r.read_byte();
                let body = r.read_byte();
                push!(ParsedMessage::WeaponAnim { anim, body });
            }
            SVC_BSPDECAL => push!(ParsedMessage::BspDecal(parse_static_decal(r))),
            SVC_ROOMTYPE => {
                let room_type = r.read_short();
                push!(ParsedMessage::RoomType { room_type });
            }
            SVC_CHOKECOUNT => {
                let count = r.read_byte();
                push!(ParsedMessage::ChokeCount { count });
            }
            SVC_RESOURCELIST => push!(ParsedMessage::ResourceList(parse_resource_list(r))),
            SVC_DIRECTOR => push!(ParsedMessage::Director(parse_director(r))),
            SVC_STUDIODECAL => push!(ParsedMessage::StudioDecal(parse_studio_decal(r))),
            SVC_QUERYCVARVALUE => {
                let name = parse_cvar_value(r);
                push!(ParsedMessage::QueryCvarValue { name });
            }
            SVC_QUERYCVARVALUE2 => {
                let (request_id, name) = parse_cvar_value2(r);
                push!(ParsedMessage::QueryCvarValue2 { request_id, name });
            }
            // Внешние кодексы: тело не декодируем, цикл стопорим на этом месте.
            SVC_CLIENTDATA => {
                let delta_sequence = parse_client_data_header(r);
                push!(ParsedMessage::External {
                    cmd,
                    header: ExternalHeader::ClientData { delta_sequence },
                });
                break Ok(());
            }
            SVC_SPAWNBASELINE => match parse_baseline_header(r, max_entities) {
                Ok(newnum) => {
                    push!(ParsedMessage::External {
                        cmd,
                        header: ExternalHeader::Baseline { newnum },
                    });
                    break Ok(());
                }
                Err(e) => break Err(e),
            },
            SVC_PACKETENTITIES => {
                push!(ParsedMessage::External {
                    cmd,
                    header: ExternalHeader::PacketEntities { delta: false },
                });
                break Ok(());
            }
            SVC_DELTAPACKETENTITIES => {
                push!(ParsedMessage::External {
                    cmd,
                    header: ExternalHeader::PacketEntities { delta: true },
                });
                break Ok(());
            }
            SVC_DELTATABLE | SVC_DELTA_MOVE_VARS | SVC_TEMP_ENTITY | SVC_EVENT
            | SVC_EVENT_RELIABLE => {
                push!(ParsedMessage::External { cmd, header: ExternalHeader::None });
                break Ok(());
            }
            _ => match parse_user_message(r, cmd, registry) {
                Ok(m) => push!(ParsedMessage::UserMessage(m)),
                Err(e) => break Err(e),
            },
        }
    };
    if let Some(h) = history.as_deref_mut() {
        h.parsing = false;
    }
    result?;
    Ok(ParseServerOutput { messages: out, starting_count })
}

// ---------------------------------------------------------------------------
// Apply-слой: эффекты движка за трейтом ClientEffects (нейтральные дефолты)
// ---------------------------------------------------------------------------
// Каждая C-функция cl_parse.c после pure-декода дёргает движок (звук, рендер,
// FS, netchan, game DLL, глобальное состояние cl/cls/clgame/host). Здесь эти
// вызовы сведены в трейт [`ClientEffects`] с нейтральными дефолтами: пустой
// impl = эффекты никуда не применяются (как NULL-хуки/отсутствие веток в C).
// Свободные `apply_*` — реальные тела поверх трейта: pure-логика, которой
// владеет этот модуль (sentence-имя, ветка static-частицы, лимит статиков,
// заголовки baseline/clientdata, choke-цикл, resfile-пути/подсчёт загрузок,
// stufftext-токены, stub-семантика user-message), считается здесь, а
// сайд-эффекты и внешние кодеки (net_encode/cl_entities/cl_tent/cl_events)
// уходят в методы трейта, которые боевой движок переопределяет под себя.
// MSG-ридер при этом остаётся трейтом [`MsgRead`] (см. шапку файла): общий
// net_buffer-крейт в батче отсутствует, API не совпадает — шов не трогаем.

/// Движковые эффекты после декода (C-вызовы вида `S_StartSound`,
/// `CL_RunParticleEffect`, `CL_LinkUserMessage`, `Netchan_Transmit`…).
/// Дефолты нейтральны и соответствуют C-вызывающим молчаливым путям:
/// void-хуки = no-op, add-хуки не сообщают об успехе (возвраты void в C),
/// `check_res_file` = `false` (файл как будто уже есть — C ранний `return`
/// при `FS_FileExists`, `downloadcount` не растёт), `parse_packet_entities`
/// = `0` байт players (graphdata-аддитивны нулями), `call_user_message`
/// = `1` (как [`user_msg_stub`]). Конкретный движок переопределяет нужное.
pub trait ClientEffects {
    /// C: `S_StartSound` / `S_AmbientSound` (`ambient` разделяет их как в C).
    /// `sentence` — `Some("!N")` при флаге `SND_SENTENCE`, иначе `None`
    /// (в C это `S_RegisterSound("!%i")` вместо `cl.sound_index[sound]`).
    fn start_sound(&mut self, _pkt: &SoundPacket, _ambient: bool, _sentence: Option<&str>) {}
    /// C: `S_RestoreSound`.
    fn restore_sound(&mut self, _pkt: &RestoreSoundPacket, _sentence: Option<&str>) {}
    /// C: `CL_AllocParticle(NULL)` + заполнение `pt_static` (ветка count==1).
    fn alloc_static_particle(&mut self, _pkt: &ParticlePacket) {}
    /// C: `CL_RunParticleEffect`.
    fn run_particle_effect(&mut self, _pkt: &ParticlePacket) {}
    /// C: аллокация в `clgame.static_entities[]` + `CL_UpdateEntityFields`
    /// + `R_AddEfrags` (лимит [`MAX_STATIC_ENTITIES`] проверяет вызывающий).
    fn add_static_entity(&mut self, _ent: &StaticEntity) {}
    /// C: `CL_DecalIndex(decal)` + `CL_FireCustomDecal(..)`.
    fn fire_custom_decal(&mut self, _d: &StaticDecal) {}
    /// C: `S_FadeClientVolume(fadePercent, fadeOutSeconds, holdTime, fadeInSeconds)`
    /// — поля [`SoundFade`] уже в wire-порядке, перестановку делает движок.
    fn fade_client_volume(&mut self, _f: &SoundFade) {}
    /// C: `CL_ClearState`/cvars/меню/`CL_InitEdicts`/levelshot/screenfade-title…
    /// в `CL_ParseServerData` после декода заголовка.
    fn server_data_received(&mut self, _sd: &ServerData) {}
    /// C: `CL_SetLightstyle`.
    fn set_light_style(&mut self, _l: &LightStyle) {}
    /// C: `MSG_ReadDeltaEntity` по baseline (net_encode.c, внешний кодек;
    /// дефолт поток не потребляет — resync без кодека невозможен честно).
    fn baseline_body<R: MsgRead>(&mut self, _r: &mut R, _newnum: i32) {}
    /// C: `MSG_ReadClientData` + цикл `MSG_ReadWeaponData` (net_encode.c).
    fn client_data_body<R: MsgRead>(&mut self, _r: &mut R, _delta_sequence: Option<u8>) {}
    /// C: `Delta_InitClient` + `MSG_ReadDeltaMovevars` + sky-update.
    fn movevars_body<R: MsgRead>(&mut self, _r: &mut R) {}
    /// C: `CL_LinkUserMessage` (реестр `clgame.msg[]` живёт у движка).
    fn link_user_message(&mut self, _reg: &UserMessageRegistration) {}
    /// C: запись в `cl.players[slot]` (+копия в menu.playerinfo для своего слота).
    fn update_userinfo(&mut self, _u: &UserInfoUpdate) {}
    /// C: `Mod_RegisterModel` (при `cl.video_prepped`).
    fn register_model(&mut self, _e: &PrecacheEntry) {}
    /// C: `S_RegisterSound` в `cl.sound_index[]` (при `cl.audio_prepped`).
    fn register_sound(&mut self, _e: &PrecacheEntry) {}
    /// C: `CL_SetEventIndex`.
    fn set_event_index(&mut self, _e: &PrecacheEntry) {}
    /// C: `player->ping/packet_loss` для одного слота.
    fn set_player_ping(&mut self, _e: &PingEntry) {}
    /// C: `Info_SetValueForKey(cl.serverinfo, ..)`.
    fn set_server_info(&mut self, _e: &ServerInfoEntry) {}
    /// C: `CL_CheckingResFile`: есть файл → `false` (ничего не качаем);
    /// нет → `true` (`downloadcount++` + fragment/HTTP-ветка решает движок).
    fn check_res_file(&mut self, _path: &str) -> bool {
        false
    }
    /// C: `continueloading` в netchan.message, когда скачиваний не осталось.
    fn send_continue_loading(&mut self) {}
    /// C: `clgame.dllFuncs.pfnDirectorMessage`.
    fn director_message(&mut self, _bytes: &[u8]) {}
    /// C: `R_StudioDecalShoot` (+ `Mod_Handle` модели энтити при необходимости).
    fn studio_decal_shoot(&mut self, _d: &StudioDecal) {}
    /// C: одна пометка `frames[seq & CL_UPDATE_MASK].receivedtime = -2`.
    fn mark_frame_choked(&mut self, _seq: i32) {}
    /// C: `CL_ParsePacketEntities` (cl_entities.c); возврат — playerbytes.
    fn parse_packet_entities(&mut self, _delta: bool) -> usize {
        0
    }
    /// C: `CL_ParseTempEntity` (cl_tent.c).
    fn parse_temp_entity(&mut self) {}
    /// C: `CL_ParseEvent` (cl_events.c).
    fn parse_event(&mut self) {}
    /// C: `CL_ParseReliableEvent` (cl_events.c).
    fn parse_reliable_event(&mut self) {}
    /// C: `Delta_ParseTableField` (net_encode.c).
    fn parse_delta_table(&mut self) {}
    /// C: `clgame.msg[i].func(name, size, buf)`; дефолт = [`user_msg_stub`] (1).
    fn call_user_message(&mut self, _m: &ParsedUserMessage) -> i32 {
        1
    }
    /// C: ветка «not hooked» — warn-once, движок ставит stub себе в реестр.
    fn user_message_not_hooked(&mut self, _m: &ParsedUserMessage) {}
    /// C: `Cbuf_AddFilterText(s)`.
    fn add_filter_text(&mut self, _s: &str) {}
    /// C: `Cbuf_AddText("menu_connectionprogress precache\n")`.
    fn connection_progress_precache(&mut self) {}
    /// C: `Cbuf_AddText(va("menu_connectionprogress stufftext %f \"%s\"\n", ..))`.
    /// Базовый percent — из таблицы; дрейф повторов считает
    /// [`StuffTextParser::progress_for`] у интегратора.
    fn connection_progress_stufftext(&mut self, _percent: f32, _description: &str) {}
    /// C: `Netchan_Transmit` готового ответа `clc_requestcvarvalue*`.
    fn transmit_reply(&mut self, _bytes: &[u8]) {}
    /// C: `FS_Open("buffer.dat","wb")` + запись [`error_message_bytes`].
    fn write_error_buffer(&mut self, _bytes: &[u8]) {}
}

/// Пустой потребитель эффектов: все дефолты [`ClientEffects`] нейтральны.
pub struct NoopClientEffects;

impl ClientEffects for NoopClientEffects {}

/// C: sentence-имя `Q_snprintf("!%i", sound)` при флаге [`SND_SENTENCE`].
pub fn sound_sentence_name(pkt: &SoundPacket) -> Option<String> {
    if pkt.flags & SND_SENTENCE != 0 {
        Some(format!("!{}", pkt.sound))
    } else {
        None
    }
}

/// C: `S_RegisterSound/sound_index` + `S_StartSound`/`S_AmbientSound`.
pub fn apply_sound_packet_with<E: ClientEffects>(fx: &mut E, pkt: &SoundPacket, ambient: bool) {
    let sentence = sound_sentence_name(pkt);
    fx.start_sound(pkt, ambient, sentence.as_deref());
}
pub fn apply_sound_packet(pkt: &SoundPacket, ambient: bool) {
    apply_sound_packet_with(&mut NoopClientEffects, pkt, ambient);
}

/// C: `S_RestoreSound`.
pub fn apply_restore_sound_packet_with<E: ClientEffects>(
    fx: &mut E,
    pkt: &RestoreSoundPacket,
) {
    let sentence = sound_sentence_name(&pkt.base);
    fx.restore_sound(pkt, sentence.as_deref());
}
pub fn apply_restore_sound_packet(pkt: &RestoreSoundPacket) {
    apply_restore_sound_packet_with(&mut NoopClientEffects, pkt);
}

/// C: `is_single_static_particle` → `CL_AllocParticle(pt_static)`,
/// иначе `CL_RunParticleEffect`.
pub fn apply_particle_effect_with<E: ClientEffects>(fx: &mut E, pkt: &ParticlePacket) {
    if is_single_static_particle(pkt) {
        fx.alloc_static_particle(pkt);
    } else {
        fx.run_particle_effect(pkt);
    }
}
pub fn apply_particle_effect(pkt: &ParticlePacket) {
    apply_particle_effect_with(&mut NoopClientEffects, pkt);
}

/// C: лимит [`MAX_STATIC_ENTITIES`] (`numStatics >= MAX` → error + return,
/// `false`), иначе аллокация/`CL_UpdateEntityFields`/`R_AddEfrags` (`true`).
pub fn apply_static_entity_with<E: ClientEffects>(
    fx: &mut E,
    ent: &StaticEntity,
    num_statics: i32,
) -> bool {
    if num_statics >= MAX_STATIC_ENTITIES {
        return false;
    }
    fx.add_static_entity(ent);
    true
}
pub fn apply_static_entity(ent: &StaticEntity, num_statics: i32) -> bool {
    apply_static_entity_with(&mut NoopClientEffects, ent, num_statics)
}

/// C: `CL_DecalIndex` + `CL_FireCustomDecal`.
pub fn apply_static_decal_with<E: ClientEffects>(fx: &mut E, d: &StaticDecal) {
    fx.fire_custom_decal(d);
}
pub fn apply_static_decal(d: &StaticDecal) {
    apply_static_decal_with(&mut NoopClientEffects, d);
}

/// C: `S_FadeClientVolume(fadePercent, fadeOutSeconds, holdTime, fadeInSeconds)`.
pub fn apply_sound_fade_with<E: ClientEffects>(fx: &mut E, f: &SoundFade) {
    fx.fade_client_volume(f);
}
pub fn apply_sound_fade(f: &SoundFade) {
    apply_sound_fade_with(&mut NoopClientEffects, f);
}

/// C: `cl.refdef.viewentity = cl.playernum + 1` в `CL_ParseServerData`.
pub fn server_data_view_entity(sd: &ServerData) -> i32 {
    sd.playernum + 1
}

/// C: `CL_ClearState`/cvars/меню/`CL_InitEdicts`… после декода ServerData.
/// Возвращает viewentity (`playernum+1`), как присваивает C.
pub fn apply_server_data_with<E: ClientEffects>(fx: &mut E, sd: &ServerData) -> i32 {
    fx.server_data_received(sd);
    server_data_view_entity(sd)
}
pub fn apply_server_data(sd: &ServerData) -> i32 {
    apply_server_data_with(&mut NoopClientEffects, sd)
}

/// C: `CL_SetLightstyle`.
pub fn apply_light_style_with<E: ClientEffects>(fx: &mut E, l: &LightStyle) {
    fx.set_light_style(l);
}
pub fn apply_light_style(l: &LightStyle) {
    apply_light_style_with(&mut NoopClientEffects, l);
}

/// C: заголовок `CL_ParseBaseline` (реально, через [`parse_baseline_header`]),
/// затем тело `MSG_ReadDeltaEntity` — внешний кодек за трейтом.
pub fn apply_baseline_with<E: ClientEffects, R: MsgRead>(
    fx: &mut E,
    r: &mut R,
    max_entities: i32,
) -> Result<i32, ParseError> {
    let newnum = parse_baseline_header(r, max_entities)?;
    fx.baseline_body(r, newnum);
    Ok(newnum)
}
pub fn apply_baseline<R: MsgRead>(r: &mut R, max_entities: i32) -> Result<i32, ParseError> {
    apply_baseline_with(&mut NoopClientEffects, r, max_entities)
}

/// C: префикс `CL_ParseClientData` (1 бит + опц. delta_sequence, через
/// [`parse_client_data_header`]), затем `MSG_ReadClientData`/weapondata —
/// внешний кодек за трейтом. Возвращает прочитанный delta_sequence.
pub fn apply_client_data_with<E: ClientEffects, R: MsgRead>(
    fx: &mut E,
    r: &mut R,
) -> Option<u8> {
    let delta_sequence = parse_client_data_header(r);
    fx.client_data_body(r, delta_sequence);
    delta_sequence
}
pub fn apply_client_data<R: MsgRead>(r: &mut R) -> Option<u8> {
    apply_client_data_with(&mut NoopClientEffects, r)
}

/// C: `Delta_InitClient` + `MSG_ReadDeltaMovevars` (+ sky update) — кодек
/// за трейтом; дефолт поток не потребляет.
pub fn apply_movevars_with<E: ClientEffects, R: MsgRead>(fx: &mut E, r: &mut R) {
    fx.movevars_body(r);
}
pub fn apply_movevars<R: MsgRead>(r: &mut R) {
    apply_movevars_with(&mut NoopClientEffects, r);
}

/// C: `CL_LinkUserMessage`.
pub fn apply_register_user_message_with<E: ClientEffects>(
    fx: &mut E,
    reg: &UserMessageRegistration,
) {
    fx.link_user_message(reg);
}
pub fn apply_register_user_message(reg: &UserMessageRegistration) {
    apply_register_user_message_with(&mut NoopClientEffects, reg);
}

/// C: `cl.players[slot]` (+menu.playerinfo при `slot == playernum` — решает
/// трейт по контексту движка). Возвращает `active` (неактивный в C зануляет
/// весь `player_info_t`).
pub fn apply_update_userinfo_with<E: ClientEffects>(fx: &mut E, u: &UserInfoUpdate) -> bool {
    fx.update_userinfo(u);
    u.active
}
pub fn apply_update_userinfo(u: &UserInfoUpdate) -> bool {
    apply_update_userinfo_with(&mut NoopClientEffects, u)
}

/// C: `Mod_RegisterModel`.
pub fn apply_precache_model_with<E: ClientEffects>(fx: &mut E, e: &PrecacheEntry) {
    fx.register_model(e);
}
pub fn apply_precache_model(e: &PrecacheEntry) {
    apply_precache_model_with(&mut NoopClientEffects, e);
}

/// C: `S_RegisterSound` в `cl.sound_index[]`.
pub fn apply_precache_sound_with<E: ClientEffects>(fx: &mut E, e: &PrecacheEntry) {
    fx.register_sound(e);
}
pub fn apply_precache_sound(e: &PrecacheEntry) {
    apply_precache_sound_with(&mut NoopClientEffects, e);
}

/// C: `CL_SetEventIndex`.
pub fn apply_precache_event_with<E: ClientEffects>(fx: &mut E, e: &PrecacheEntry) {
    fx.set_event_index(e);
}
pub fn apply_precache_event(e: &PrecacheEntry) {
    apply_precache_event_with(&mut NoopClientEffects, e);
}

/// C: `player->ping/packet_loss` для каждой записи (цикл — здесь).
pub fn apply_update_pings_with<E: ClientEffects>(fx: &mut E, entries: &[PingEntry]) {
    for e in entries {
        fx.set_player_ping(e);
    }
}
pub fn apply_update_pings(entries: &[PingEntry]) {
    apply_update_pings_with(&mut NoopClientEffects, entries);
}

/// C: `Info_SetValueForKey(cl.serverinfo, ..)`.
pub fn apply_server_info_with<E: ClientEffects>(fx: &mut E, e: &ServerInfoEntry) {
    fx.set_server_info(e);
}
pub fn apply_server_info(e: &ServerInfoEntry) {
    apply_server_info_with(&mut NoopClientEffects, e);
}

/// C: `CL_CheckingResFile` на один путь; `true` = засчитан в `downloadcount`.
pub fn apply_checking_res_file_with<E: ClientEffects>(fx: &mut E, path: &str) -> bool {
    fx.check_res_file(path)
}
pub fn apply_checking_res_file(path: &str) -> bool {
    apply_checking_res_file_with(&mut NoopClientEffects, path)
}

/// C: `CL_ParseResourceList` apply-часть: `downloadcount` с нуля, по записи
/// (`t_sound` → префикс `sound/` через [`sound_res_file_path`]), в конце —
/// `continueloading`, если ничего не засчитано. Возвращает downloadcount.
pub fn apply_resource_list_downloads_with<E: ClientEffects>(
    fx: &mut E,
    list: &ResourceList,
) -> usize {
    let mut downloads = 0usize;
    for e in &list.entries {
        let path = if e.restype == T_SOUND {
            sound_res_file_path(&e.name)
        } else {
            e.name.clone()
        };
        if fx.check_res_file(&path) {
            downloads += 1;
        }
    }
    if downloads == 0 {
        fx.send_continue_loading();
    }
    downloads
}
pub fn apply_resource_list_downloads(list: &ResourceList) -> usize {
    apply_resource_list_downloads_with(&mut NoopClientEffects, list)
}

/// C: `pfnDirectorMessage`.
pub fn apply_director_with<E: ClientEffects>(fx: &mut E, bytes: &[u8]) {
    fx.director_message(bytes);
}
pub fn apply_director(bytes: &[u8]) {
    apply_director_with(&mut NoopClientEffects, bytes);
}

/// C: `R_StudioDecalShoot` (+ `Mod_Handle` модели энтити при необходимости).
pub fn apply_studio_decal_with<E: ClientEffects>(fx: &mut E, d: &StudioDecal) {
    fx.studio_decal_shoot(d);
}
pub fn apply_studio_decal(d: &StudioDecal) {
    apply_studio_decal_with(&mut NoopClientEffects, d);
}

/// C: цикл `svc_chokecount` — последовательности кадров, помечаемых `-2`:
/// `j = ack-1`, пока `i > 0 && j > outgoing_sequence - CL_UPDATE_BACKUP`;
/// кадр с `receivedtime == -3.0` пропускается без уменьшения `i`
/// (предикат — у интегратора, состояние frames живёт вне этого модуля).
pub fn choke_marked_sequences_with<F: Fn(i32) -> bool>(
    count: i32,
    ack: i32,
    outgoing_sequence: i32,
    is_received_minus3: F,
) -> Vec<i32> {
    let backup = CL_UPDATE_BACKUP.load(std::sync::atomic::Ordering::Relaxed);
    let mut marked = Vec::new();
    let mut i = count;
    let mut j = ack - 1;
    while i > 0 && j > outgoing_sequence - backup {
        if !is_received_minus3(j) {
            marked.push(j);
            i -= 1;
        }
        j -= 1;
    }
    marked
}

/// [`choke_marked_sequences_with`] без предиката `-3` (ни один кадр не пропущен).
pub fn choke_marked_sequences(count: i32, ack: i32, outgoing_sequence: i32) -> Vec<i32> {
    choke_marked_sequences_with(count, ack, outgoing_sequence, |_| false)
}

/// C: `svc_chokecount` — пометки кадров `receivedtime=-2`; возвращает
/// помеченные последовательности (как считает цикл в C без `-3`-пропусков).
pub fn apply_choke_count_with<E: ClientEffects>(
    fx: &mut E,
    count: i32,
    ack: i32,
    outgoing_sequence: i32,
) -> Vec<i32> {
    let marked = choke_marked_sequences(count, ack, outgoing_sequence);
    for seq in &marked {
        fx.mark_frame_choked(*seq);
    }
    marked
}
pub fn apply_choke_count(count: i32, ack: i32, outgoing_sequence: i32) -> Vec<i32> {
    apply_choke_count_with(&mut NoopClientEffects, count, ack, outgoing_sequence)
}

/// C: `CL_ParsePacketEntities` (cl_entities.c); возврат — playerbytes
/// (нейтральный дефолт 0, как пустой результат парсера в C-пути без сущностей).
pub fn apply_packet_entities_with<E: ClientEffects>(fx: &mut E, delta: bool) -> usize {
    fx.parse_packet_entities(delta)
}
pub fn apply_packet_entities(delta: bool) -> usize {
    apply_packet_entities_with(&mut NoopClientEffects, delta)
}

/// C: `CL_ParseTempEntity` (cl_tent.c) — кодек за трейтом.
pub fn apply_temp_entity_with<E: ClientEffects>(fx: &mut E) {
    fx.parse_temp_entity();
}
pub fn apply_temp_entity() {
    apply_temp_entity_with(&mut NoopClientEffects);
}

/// C: `CL_ParseEvent` (cl_events.c) — кодек за трейтом.
pub fn apply_event_with<E: ClientEffects>(fx: &mut E) {
    fx.parse_event();
}
pub fn apply_event() {
    apply_event_with(&mut NoopClientEffects);
}

/// C: `CL_ParseReliableEvent` (cl_events.c) — кодек за трейтом.
pub fn apply_reliable_event_with<E: ClientEffects>(fx: &mut E) {
    fx.parse_reliable_event();
}
pub fn apply_reliable_event() {
    apply_reliable_event_with(&mut NoopClientEffects);
}

/// C: `Delta_ParseTableField` (net_encode.c) — кодек за трейтом.
pub fn apply_delta_table_with<E: ClientEffects>(fx: &mut E) {
    fx.parse_delta_table();
}
pub fn apply_delta_table() {
    apply_delta_table_with(&mut NoopClientEffects);
}

/// C: `CL_DispatchUserMessage`/`CL_ParseUserMessage` вызов:
/// пустое имя → `0` (в C `return false`); hooked → `func(..)` трейта;
/// не hooked → warn-once хуком трейта + [`user_msg_stub`] (1).
/// END3-credits проверяются чистым [`is_hud_text_end`] вызывающим
/// (gamefolder в сигнатуре нет).
pub fn invoke_user_message_with<E: ClientEffects>(
    fx: &mut E,
    m: &ParsedUserMessage,
    hooked: bool,
) -> i32 {
    if m.name.is_empty() {
        return 0;
    }
    if hooked {
        fx.call_user_message(m)
    } else {
        fx.user_message_not_hooked(m);
        user_msg_stub(&m.name, m.payload.len() as i32, &m.payload)
    }
}
pub fn invoke_user_message(m: &ParsedUserMessage, hooked: bool) -> i32 {
    invoke_user_message_with(&mut NoopClientEffects, m, hooked)
}

/// C: `CL_ParseStuffText` исполнение: progress-ветки по токенам
/// (`precache` / `cmd <шаг из таблицы>`, базовый percent; дрейф повторов —
/// [`StuffTextParser::progress_for`] у интегратора), затем безусловный
/// `Cbuf_AddFilterText(s)`.
pub fn apply_stuff_text_execution_with<E: ClientEffects>(fx: &mut E, s: &str) {
    let (first, second) = stufftext_tokens(s);
    match (first.as_deref(), second.as_deref()) {
        (Some("precache"), _) => fx.connection_progress_precache(),
        (Some("cmd"), Some(tok)) => {
            if let Some(step) = STUFFTEXT_TABLE.iter().find(|e| e.command == tok) {
                fx.connection_progress_stufftext(step.percent, step.description);
            }
        }
        _ => {}
    }
    fx.add_filter_text(s);
}
pub fn apply_stuff_text_execution(s: &str) {
    apply_stuff_text_execution_with(&mut NoopClientEffects, s);
}

/// C: отправка готового ответа (`cls.netchan.message` + Transmit).
/// Возвращает число байт, переданных трейту.
pub fn send_cvar_value_reply_with<E: ClientEffects>(fx: &mut E, bytes: &[u8]) -> usize {
    fx.transmit_reply(bytes);
    bytes.len()
}
pub fn send_cvar_value_reply(bytes: &[u8]) -> usize {
    send_cvar_value_reply_with(&mut NoopClientEffects, bytes)
}

/// C: `FS_Open("buffer.dat","wb")` + запись [`error_message_bytes`].
pub fn apply_write_error_message_file_with<E: ClientEffects>(fx: &mut E, bytes: &[u8]) {
    fx.write_error_buffer(bytes);
}
pub fn apply_write_error_message_file(bytes: &[u8]) {
    apply_write_error_message_file_with(&mut NoopClientEffects, bytes);
}
