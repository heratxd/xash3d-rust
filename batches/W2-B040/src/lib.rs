//! Порт `xash3d/engine/common/common.c` (611 строк) + `common.h` (1118 строк).
//!
//! `common.h` — ядерный заголовок движка: портированы ВСЕ константы, enum
//! и struct'ы, определённые в нём самом, в repr(C), в исходном порядке.
//! Функции из `common.c`: чистые хелперы реализованы по-настоящему
//! (COM_ParseFile, COM_FixSlashes, COM_MemFgets, pfnGetModelType/Bounds,
//! career/tutor-стабы, которые в C и есть пустые/нулевые), остальные
//! завязаны на FS/хост/cvar-подсистему: логика тел — реальная (как в C,
//! байт-в-байт по гвардам/форматам/копированиям), внешние вызовы идут
//! через узкий trait-шлюз [`CommonEngine`] (дефолтная реализация —
//! пустой движок с C-семантикой отсутствия подсистемы; интегратор
//! регистрирует настоящий движок через [`set_common_engine`], тесты —
//! через `*_with(&dyn CommonEngine, ...)`-варианты). Декларации функций чужих модулей из заголовка
//! (filesystem.c, network.c, imagelib, host.c и т.д.) сюда не портированы:
//! это API других батчей, см. SUMMARY.md (NEEDS).
//!
//! Зависимые типы, на которые ссылается заголовок, включены локально под
//! теми же именами и помечены `dedup` (интегратору смержить с главными):
//! byte/word/vec3_t/rgba_t/qboolean (xash3d_types.h), PATH_MAX (glibc),
//! netadr_t/netadrtype_t (netadr.h), rectf_t (wrect.h), convar_t/cvar_t/
//! xcommand_t (crtlib.h/cvardef.h), cache_user_t и ЧАСТИЧНЫЙ model_t с
//! modtype_t (com_model.h — только поля, нужные common.c: type/mins/maxs),
//! HINSTANCE/HANDLE (port.h), jmp_buf (glibc, размер оценочный — NEEDS),
//! непрозрачные file_t/wfile_t/stream_t/decallist_s.
//!
//! qboolean в C (не C++) — `enum { false, true }`, 4 байта; портирован
//! repr(C)-enum'ом, а не bool-алиасом, чтобы не сдвинуть оффсеты.

#![allow(non_camel_case_types, non_snake_case, dead_code, non_upper_case_globals)]

use std::os::raw::{c_char, c_int, c_uchar, c_void};

// ===================== dedup: базовые типы =====================

/// dedup: `typedef unsigned char byte;` (xash3d_types.h)
pub type byte = u8;
/// dedup: `typedef unsigned short word;` (const.h)
pub type word = u16;
/// dedup: `typedef int sound_t;` — в common.h не используется, не вводится.
pub type vec_t = f32;
/// dedup: `typedef vec_t vec3_t[3];`
pub type vec3_t = [f32; 3];
/// dedup: `typedef byte rgba_t[4];`
pub type rgba_t = [byte; 4];

/// Original C: `typedef unsigned int dword;`
pub type dword = u32;
/// Original C: `typedef unsigned int uint;`
pub type uint = u32;

/// dedup: `typedef enum { false, true } qboolean;` (4 байта в C).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}
/// C-вариант `false`.
pub const FALSE: qboolean = qboolean::False;
/// C-вариант `true`.
pub const TRUE: qboolean = qboolean::True;
impl From<bool> for qboolean {
    fn from(b: bool) -> Self { if b { qboolean::True } else { qboolean::False } }
}
impl From<qboolean> for bool {
    fn from(q: qboolean) -> Self { q == qboolean::True }
}

/// dedup: `typedef off_t fs_offset_t;` — на 64-битном Linux off_t = i64.
pub type fs_offset_t = i64;

/// dedup: `typedef void* HANDLE;` (port.h)
pub type HANDLE = *mut c_void;
/// dedup: `typedef void* HINSTANCE;` (port.h)
pub type HINSTANCE = *mut c_void;

/// dedup (glibc): `jmp_buf`. Размер платформенный (x86_64 glibc — 200 байт);
/// здесь `[u64; 25]`, помечено NEEDS: сверить с целевой платформой.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct jmp_buf {
    pub _opaque: [u64; 25],
}
impl Default for jmp_buf {
    fn default() -> Self { jmp_buf { _opaque: [0; 25] } }
}

/// dedup: непрозрачный `struct file_s` (полная форма — в filesystem-батче).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct file_s { pub _opaque: [u8; 0] }
/// Original C: `typedef struct file_s file_t;`
pub type file_t = file_s;
/// dedup: непрозрачный `struct wfile_s` (wad file).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct wfile_s { pub _opaque: [u8; 0] }
/// Original C: `typedef struct wfile_s wfile_t;`
pub type wfile_t = wfile_s;
/// dedup: непрозрачный `struct stream_s` (sound stream).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct stream_s { pub _opaque: [u8; 0] }
/// Original C: `typedef struct stream_s stream_t;`
pub type stream_t = stream_s;
/// dedup: непрозрачный `struct decallist_s` (полная форма — в com_model/hadecal).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct decallist_s { pub _opaque: [u8; 0] }

// ===================== константы common.h =====================

/// `MAX_STRING 256`
pub const MAX_STRING: usize = 256;
/// `MAX_INFO_STRING 256`
pub const MAX_INFO_STRING: usize = 256;
/// dedup: PATH_MAX — glibc/Linux 4096 (в MSVC-ветке common.h тоже 4096).
pub const PATH_MAX: usize = 4096;
/// `MAX_SYSPATH PATH_MAX`
pub const MAX_SYSPATH: usize = PATH_MAX;
/// `MAX_MODS 512`
pub const MAX_MODS: usize = 512;
/// `#define BIT(n) (1U << (n))`
pub const fn BIT(n: u32) -> u32 { 1u32 << n }

/// Original C: `typedef char string[MAX_STRING];`
pub type string = [c_char; MAX_STRING];

/// `XASH_VERSION "0.19.3"`
pub const XASH_VERSION: &str = "0.19.3";
/// `BASED_VERSION 0.98f`
pub const BASED_VERSION: f32 = 0.98;
/// `XASH_UPDATE_PAGE ...`
pub const XASH_UPDATE_PAGE: &str = "https://github.com/FWGS/xash3d/releases/latest";

/// `MIN_FPS 15.0`
pub const MIN_FPS: f64 = 15.0;
/// `MAX_FPS 500.0`
pub const MAX_FPS: f64 = 500.0;
/// `MAX_FRAMETIME 0.1`
pub const MAX_FRAMETIME: f64 = 0.1;
/// `MIN_FRAMETIME 0.000001`
pub const MIN_FRAMETIME: f64 = 0.000001;
/// `MAX_CMD_TOKENS 80`
pub const MAX_CMD_TOKENS: usize = 80;
/// `MAX_ENTNUMBER 99999`
pub const MAX_ENTNUMBER: i32 = 99999;
/// `MAX_HEARTBEAT -99999`
pub const MAX_HEARTBEAT: i32 = -99999;
/// `QCHAR_WIDTH 16`
pub const QCHAR_WIDTH: usize = 16;
/// `CIN_MAIN 0`
pub const CIN_MAIN: i32 = 0;
/// `CIN_LOGO 1`
pub const CIN_LOGO: i32 = 1;
/// `MAX_NUM_ARGVS 128`
pub const MAX_NUM_ARGVS: usize = 128;
/// `CS_SIZE 64`
pub const CS_SIZE: usize = 64;
/// `CS_TIME 16`
pub const CS_TIME: usize = 16;
/// `MAX_DECALS 512`
pub const MAX_DECALS: usize = 512;
/// `MAX_STATIC_ENTITIES 512`
pub const MAX_STATIC_ENTITIES: usize = 512;
/// `FORCE_DRAW_VERSION_TIME 5.0f`
pub const FORCE_DRAW_VERSION_TIME: f32 = 5.0;
/// `MAX_GAMMA 7.0f`
pub const MAX_GAMMA: f32 = 7.0;
/// `MIN_GAMMA 1.8f`
pub const MIN_GAMMA: f32 = 1.8;

/// `GAME_NORMAL 0`
pub const GAME_NORMAL: i32 = 0;
/// `GAME_SINGLEPLAYER_ONLY 1`
pub const GAME_SINGLEPLAYER_ONLY: i32 = 1;
/// `GAME_MULTIPLAYER_ONLY 2`
pub const GAME_MULTIPLAYER_ONLY: i32 = 2;

// dedup-константы, только упомянутые в этом заголовке:
/// dedup: `MAX_MAP_HULLS 4` (bspfile.h)
pub const MAX_MAP_HULLS: usize = 4;
/// dedup: `NUM_AMBIENTS 4` (com_model.h)
pub const NUM_AMBIENTS: usize = 4;
/// dedup: `ENGINE_DISABLE_HDTEXTURES (1<<6)` (engine_features.h) — нужен макросу Mod_AllowMaterials.
pub const ENGINE_DISABLE_HDTEXTURES: u32 = 1 << 6;
/// dedup: `CVAR_CLIENTDLL = BIT(4)` (crtlib.h) — `pfnCvar_RegisterVariable` добавляет его к флагам.
pub const CVAR_CLIENTDLL: c_int = 1 << 4;
/// dedup: `FS_NOWRITE_PATH (1U<<1)` (fs_int.h) — флаг `COM_AddAppDirectoryToSearchPath`.
pub const FS_NOWRITE_PATH: c_int = 1 << 1;
/// dedup: `FS_CUSTOM_PATH (1U<<3)` (fs_int.h) — флаг `COM_AddAppDirectoryToSearchPath`.
pub const FS_CUSTOM_PATH: c_int = 1 << 3;

/// D_* уровни developer-логов (анонимный enum в common.h).
pub const D_INFO: i32 = 1;
pub const D_WARN: i32 = 2;
pub const D_ERROR: i32 = 3;
pub const D_AICONSOLE: i32 = 4;
pub const D_NOTE: i32 = 5;

/// `DXT_ENCODE_DEFAULT 0`
pub const DXT_ENCODE_DEFAULT: i32 = 0;
pub const DXT_ENCODE_COLOR_YCoCg: i32 = 0x1A01;
pub const DXT_ENCODE_ALPHA_1BIT: i32 = 0x1A02;
pub const DXT_ENCODE_ALPHA_8BIT: i32 = 0x1A03;
pub const DXT_ENCODE_ALPHA_SDF: i32 = 0x1A04;
pub const DXT_ENCODE_NORMAL_AG_ORTHO: i32 = 0x1A05;
pub const DXT_ENCODE_NORMAL_AG_STEREO: i32 = 0x1A06;
pub const DXT_ENCODE_NORMAL_AG_PARABOLOID: i32 = 0x1A07;
pub const DXT_ENCODE_NORMAL_AG_QUARTIC: i32 = 0x1A08;
pub const DXT_ENCODE_NORMAL_AG_AZIMUTHAL: i32 = 0x1A09;

/// `INPUT_DEVICE_MOUSE (1<<0)` и далее.
pub const INPUT_DEVICE_MOUSE: u32 = 1 << 0;
pub const INPUT_DEVICE_TOUCH: u32 = 1 << 1;
pub const INPUT_DEVICE_JOYSTICK: u32 = 1 << 2;
pub const INPUT_DEVICE_VR: u32 = 1 << 3;

// ===================== dedup: netadr_t =====================

/// dedup: `netadrtype_t` (netadr.h)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum netadrtype_t {
    #[default]
    NA_UNUSED = 0,
    NA_LOOPBACK,
    NA_BROADCAST,
    NA_IP,
    NA_IPX,
    NA_BROADCAST_IPX,
}
/// dedup: `netadr_t` (netadr.h) — полная форма, поля совпадают.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct netadr_s {
    pub r#type: netadrtype_t,
    pub ip: [c_uchar; 4],
    pub ipx: [c_uchar; 10],
    pub port: u16,
}
/// Original: `typedef struct netadr_s netadr_t;`
pub type netadr_t = netadr_s;

// ===================== dedup: rectf_t =====================

/// dedup: `rectf_t` (wrect.h) — полная форма.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct rectf_s {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
/// Original: `typedef struct rectf_s rectf_t;`
pub type rectf_t = rectf_s;

// ===================== dedup: cvar/convar =====================

/// dedup: `cvar_t` (cvardef.h) — полная форма.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct cvar_s {
    pub name: *mut c_char,
    pub string: *mut c_char,
    pub flags: c_int,
    pub value: f32,
    pub next: *mut cvar_s,
}
impl Default for cvar_s {
    fn default() -> Self {
        cvar_s { name: std::ptr::null_mut(), string: std::ptr::null_mut(), flags: 0, value: 0.0, next: std::ptr::null_mut() }
    }
}
/// Original: `typedef struct cvar_s cvar_t;`
pub type cvar_t = cvar_s;

/// dedup: `convar_t` (crtlib.h) — полная форма.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct convar_s {
    pub name: *mut c_char,
    pub string: *mut c_char,
    pub flags: c_int,
    pub value: f32,
    pub next: *mut convar_s,
    pub integer: c_int,
    pub modified: qboolean,
    pub reset_string: *mut c_char,
    pub latched_string: *mut c_char,
    pub description: *mut c_char,
}
impl Default for convar_s {
    fn default() -> Self {
        convar_s {
            name: std::ptr::null_mut(), string: std::ptr::null_mut(), flags: 0, value: 0.0,
            next: std::ptr::null_mut(), integer: 0, modified: qboolean::False,
            reset_string: std::ptr::null_mut(), latched_string: std::ptr::null_mut(),
            description: std::ptr::null_mut(),
        }
    }
}
/// Original: `typedef struct convar_s convar_t;`
pub type convar_t = convar_s;

/// dedup: `typedef void (*xcommand_t)(void);` (crtlib.h)
pub type xcommand_t = Option<unsafe extern "C" fn()>;

// ===================== dedup: cache_user_t / model_t (частичный) =====================

/// dedup: `cache_user_t` (com_model.h) — полная форма: только data.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct cache_user_s {
    pub data: *mut c_void,
}
impl Default for cache_user_s {
    fn default() -> Self { cache_user_s { data: std::ptr::null_mut() } }
}
/// Original: `typedef struct cache_user_s cache_user_t;`
pub type cache_user_t = cache_user_s;

/// dedup: `modtype_t` (com_model.h) — полная форма enum'а.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum modtype_t {
    mod_brush = 0,
    mod_sprite = 1,
    mod_alias = 2,
    mod_studio = 3,
    #[default]
    mod_bad = -1,
}

/// dedup ЧАСТИЧНЫЙ: `model_t` (com_model.h). Включены ТОЛЬКО поля, нужные
/// common.c (`type`, `mins`, `maxs`); layout НЕ совпадает с полным C
/// `model_t`. Интегратору заменить полной формой. Порядок полей здесь —
/// подмножество исходного порядка (name/needload пропущены осознанно).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct model_s {
    pub r#type: modtype_t,
    pub mins: vec3_t,
    pub maxs: vec3_t,
}
impl Default for model_s {
    fn default() -> Self { model_s { r#type: modtype_t::mod_bad, mins: [0.0; 3], maxs: [0.0; 3] } }
}
/// Original: `typedef struct model_s model_t;`
pub type model_t = model_s;

// ===================== enum'ы common.h =====================

/// Original: `instance_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum instance_t {
    #[default]
    HOST_UNKNOWN = 0,
    HOST_NORMAL,
    HOST_DEDICATED,
}

/// Original: `host_state`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum host_state {
    #[default]
    HOST_INIT = 0,
    HOST_FRAME,
    HOST_SHUTDOWN,
    HOST_ERR_FATAL,
    HOST_SLEEP,
    HOST_NOFOCUS,
    HOST_RESTART,
    HOST_CRASHED,
}

/// Original: `keydest_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum keydest_t {
    #[default]
    key_console = 0,
    key_game,
    key_menu,
    key_message,
}

/// Original: `rdtype_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum rdtype_t {
    #[default]
    RD_NONE = 0,
    RD_CLIENT,
    RD_PACKET,
}

/// Original: `messagelevel_t` (PRINT_LOW — первый, 0)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum messagelevel_t {
    #[default]
    PRINT_LOW = 0,
    PRINT_MEDIUM,
    PRINT_HIGH,
    PRINT_CHAT,
}

/// Original: `netsrc_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum netsrc_t {
    #[default]
    NS_CLIENT = 0,
    NS_SERVER,
    NS_COUNT,
}

/// Original: `pixformat_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum pixformat_t {
    #[default]
    PF_UNKNOWN = 0,
    PF_INDEXED_24,
    PF_INDEXED_32,
    PF_RGBA_32,
    PF_BGRA_32,
    PF_RGB_24,
    PF_BGR_24,
    PF_DXT1,
    PF_DXT3,
    PF_DXT5,
    PF_TOTALCOUNT,
}

/// Original: `ilFlags_t` (enum-флаги, значения — BIT(n))
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ilFlags_t {
    IL_USE_LERPING = 1 << 0,
    IL_KEEP_8BIT = 1 << 1,
    IL_ALLOW_OVERWRITE = 1 << 2,
    IL_DONTFLIP_TGA = 1 << 3,
    IL_DDS_HARDWARE = 1 << 4,
}
/// Original: `imgFlags_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(clippy::identity_op)]
pub enum imgFlags_t {
    IMAGE_CUBEMAP = 1 << 0,
    IMAGE_HAS_ALPHA = 1 << 1,
    IMAGE_HAS_COLOR = 1 << 2,
    IMAGE_COLORINDEX = 1 << 3,
    IMAGE_HAS_LUMA = 1 << 4,
    IMAGE_SKYBOX = 1 << 5,
    IMAGE_QUAKESKY = 1 << 6,
    IMAGE_DDS_FORMAT = 1 << 7,
    IMAGE_FLIP_X = 1 << 16,
    IMAGE_FLIP_Y = 1 << 17,
    IMAGE_ROT_90 = 1 << 18,
    IMAGE_ROT180 = (1 << 16) | (1 << 17),
    IMAGE_ROT270 = (1 << 16) | (1 << 17) | (1 << 18),
    IMAGE_ROUND = 1 << 19,
    IMAGE_RESAMPLE = 1 << 20,
    IMAGE_PALTO24 = 1 << 21,
    IMAGE_ROUNDFILLER = 1 << 22,
    IMAGE_FORCE_RGBA = 1 << 23,
    IMAGE_MAKE_LUMA = 1 << 24,
    IMAGE_QUANTIZE = 1 << 25,
    IMAGE_LIGHTGAMMA = 1 << 26,
    IMAGE_REMAP = 1 << 27,
}

/// Original: `pixfilter_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum pixfilter_t {
    #[default]
    BLUR_FILTER = 0,
    BLUR_FILTER2,
    EDGE_FILTER,
    EMBOSS_FILTER,
    NUM_FILTERS,
}

/// Original: `flFlags_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum flFlags_t {
    FILTER_GRAYSCALE = 1 << 0,
}

/// Original: `sndformat_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum sndformat_t {
    #[default]
    WF_UNKNOWN = 0,
    WF_PCMDATA,
    WF_MPGDATA,
    WF_TOTALCOUNT,
}

/// Original: `slFlags_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum slFlags_t {
    SL_USE_LERPING = 1 << 0,
    SL_KEEP_8BIT = 1 << 1,
    SL_ALLOW_OVERWRITE = 1 << 2,
}

/// Original: `sndFlags_t`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum sndFlags_t {
    SOUND_LOOPED = 1 << 0,
    SOUND_STREAM = 1 << 1,
    SOUND_RESAMPLE = 1 << 12,
    SOUND_CONVERT16BIT = 1 << 13,
}

// ===================== struct'ы common.h (порядок полей — как в C) =====================

/// Original: `gameinfo_t` (struct gameinfo_s)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct gameinfo_s {
    pub gamefolder: [c_char; 64],
    pub basedir: [c_char; 64],
    pub falldir: [c_char; 64],
    pub startmap: [c_char; 64],
    pub trainmap: [c_char; 64],
    pub title: [c_char; 64],
    pub version: f32,
    pub dll_path: [c_char; 64],
    pub game_dll: [c_char; 64],
    pub game_dll_linux: [c_char; 64],
    pub game_dll_osx: [c_char; 64],
    pub client_lib: [c_char; 64],
    pub iconpath: [c_char; 64],
    pub game_url: string,
    pub update_url: string,
    pub r#type: [c_char; 64],
    pub date: [c_char; 64],
    pub size: usize,
    pub gamemode: c_int,
    pub secure: qboolean,
    pub nomodels: qboolean,
    pub sp_entity: [c_char; 32],
    pub mp_entity: [c_char; 32],
    pub client_mins: [[f32; 3]; MAX_MAP_HULLS],
    pub client_maxs: [[f32; 3]; MAX_MAP_HULLS],
    pub ambientsound: [[c_char; 64]; NUM_AMBIENTS],
    pub soundclip_dist: c_int,
    pub max_edicts: c_int,
    pub max_tents: c_int,
    pub max_beams: c_int,
    pub max_particles: c_int,
    pub added: qboolean,
}
impl Default for gameinfo_s {
    fn default() -> Self {
        gameinfo_s {
            gamefolder: [0; 64], basedir: [0; 64], falldir: [0; 64], startmap: [0; 64],
            trainmap: [0; 64], title: [0; 64], version: 0.0, dll_path: [0; 64],
            game_dll: [0; 64], game_dll_linux: [0; 64], game_dll_osx: [0; 64],
            client_lib: [0; 64], iconpath: [0; 64], game_url: [0; 256], update_url: [0; 256],
            r#type: [0; 64], date: [0; 64], size: 0, gamemode: 0, secure: qboolean::False,
            nomodels: qboolean::False, sp_entity: [0; 32], mp_entity: [0; 32],
            client_mins: [[0.0; 3]; 4], client_maxs: [[0.0; 3]; 4],
            ambientsound: [[0; 64]; 4], soundclip_dist: 0, max_edicts: 0, max_tents: 0,
            max_beams: 0, max_particles: 0, added: qboolean::False,
        }
    }
}
/// Original: `typedef struct gameinfo_s gameinfo_t;`
pub type gameinfo_t = gameinfo_s;

/// Original: `sysinfo_t` (struct sysinfo_s)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct sysinfo_s {
    pub ModuleName: string,
    pub GameInfo: *mut gameinfo_t,
    pub games: [*mut gameinfo_t; MAX_MODS],
    pub numgames: c_int,
    pub gamedll: [c_char; 256],
    pub clientlib: [c_char; 256],
}
impl Default for sysinfo_s {
    fn default() -> Self {
        sysinfo_s {
            ModuleName: [0; 256], GameInfo: std::ptr::null_mut(),
            games: [std::ptr::null_mut(); MAX_MODS], numgames: 0,
            gamedll: [0; 256], clientlib: [0; 256],
        }
    }
}
/// Original: `typedef struct sysinfo_s sysinfo_t;`
pub type sysinfo_t = sysinfo_s;

/// Original: `MD5Context_t` (анонимный struct)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MD5Context_t {
    pub buf: [uint; 4],
    pub bits: [uint; 2],
    pub r#in: [byte; 64],
}
impl Default for MD5Context_t {
    fn default() -> Self { MD5Context_t { buf: [0; 4], bits: [0; 2], r#in: [0; 64] } }
}

/// Original: `host_redirect_t` (struct host_redirect_s)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct host_redirect_s {
    pub target: rdtype_t,
    pub buffer: *mut c_char,
    pub buffersize: c_int,
    pub address: netadr_t,
    pub flush: Option<unsafe extern "C" fn(netadr_t, rdtype_t, *mut c_char)>,
    pub lines: c_int,
}
impl Default for host_redirect_s {
    fn default() -> Self {
        host_redirect_s {
            target: rdtype_t::RD_NONE, buffer: std::ptr::null_mut(), buffersize: 0,
            address: netadr_t::default(), flush: None, lines: 0,
        }
    }
}
/// Original: `typedef struct host_redirect_s host_redirect_t;`
pub type host_redirect_t = host_redirect_s;

/// Original: `soundlist_t` (анонимный struct)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct soundlist_t {
    pub name: [c_char; 64],
    pub entnum: i16,
    pub origin: vec3_t,
    pub volume: f32,
    pub attenuation: f32,
    pub looping: qboolean,
    pub channel: byte,
    pub pitch: byte,
    pub wordIndex: byte,
    pub samplePos: f64,
    pub forcedEnd: f64,
}
impl Default for soundlist_t {
    fn default() -> Self {
        soundlist_t {
            name: [0; 64], entnum: 0, origin: [0.0; 3], volume: 0.0, attenuation: 0.0,
            looping: qboolean::False, channel: 0, pitch: 0, wordIndex: 0,
            samplePos: 0.0, forcedEnd: 0.0,
        }
    }
}

/// Original: `host_parm_t` (struct host_parm_s). Ветка `XASH_SDL` (SDL_Window*)
/// не портирована: hWnd — `void*`, как в не-SDL ветке заголовка.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct host_parm_s {
    pub hInst: HINSTANCE,
    pub hMutex: HANDLE,
    pub state: host_state,
    pub r#type: instance_t,
    pub abortframe: jmp_buf,
    pub errorframe: dword,
    pub mempool: *mut byte,
    pub finalmsg: string,
    pub rd: host_redirect_t,
    pub argc: c_int,
    pub argv: *mut *const c_char,
    pub realtime: f64,
    pub frametime: f64,
    pub realframetime: f64,
    pub framecount: uint,
    pub draw_decals: [[i8; CS_SIZE]; MAX_DECALS],
    pub hWnd: *mut c_void,
    pub developer: c_int,
    pub old_developer: c_int,
    pub key_overstrike: qboolean,
    pub stuffcmdsrun: qboolean,
    pub con_showalways: qboolean,
    pub change_game: qboolean,
    pub mouse_visible: qboolean,
    pub shutdown_issued: qboolean,
    pub decal_loading: qboolean,
    pub overview_loading: qboolean,
    pub force_draw_version: qboolean,
    pub write_to_clipboard: qboolean,
    pub crashed: qboolean,
    pub skip_configs: qboolean,
    pub force_draw_version_time: f64,
    pub rodir: [c_char; 256],
    pub rootdir: [c_char; 256],
    pub gamefolder: [c_char; 64],
    pub imagepool: *mut byte,
    pub soundpool: *mut byte,
    pub features: uint,
    pub window_center_x: c_int,
    pub window_center_y: c_int,
    pub decalList: *mut decallist_s,
    pub numdecals: c_int,
    pub soundList: *mut soundlist_t,
    pub numsounds: c_int,
    pub enabledll: qboolean,
    pub textmode: qboolean,
    pub daemonized: qboolean,
}
impl Default for host_parm_s {
    fn default() -> Self {
        host_parm_s {
            hInst: std::ptr::null_mut(), hMutex: std::ptr::null_mut(),
            state: host_state::HOST_INIT, r#type: instance_t::HOST_UNKNOWN,
            abortframe: jmp_buf::default(), errorframe: 0,
            mempool: std::ptr::null_mut(), finalmsg: [0; 256], rd: host_redirect_t::default(),
            argc: 0, argv: std::ptr::null_mut(), realtime: 0.0, frametime: 0.0,
            realframetime: 0.0, framecount: 0, draw_decals: [[0; CS_SIZE]; MAX_DECALS],
            hWnd: std::ptr::null_mut(), developer: 0, old_developer: 0,
            key_overstrike: qboolean::False, stuffcmdsrun: qboolean::False,
            con_showalways: qboolean::False, change_game: qboolean::False,
            mouse_visible: qboolean::False, shutdown_issued: qboolean::False,
            decal_loading: qboolean::False, overview_loading: qboolean::False,
            force_draw_version: qboolean::False, write_to_clipboard: qboolean::False,
            crashed: qboolean::False, skip_configs: qboolean::False,
            force_draw_version_time: 0.0, rodir: [0; 256], rootdir: [0; 256],
            gamefolder: [0; 64], imagepool: std::ptr::null_mut(), soundpool: std::ptr::null_mut(),
            features: 0, window_center_x: 0, window_center_y: 0,
            decalList: std::ptr::null_mut(), numdecals: 0, soundList: std::ptr::null_mut(),
            numsounds: 0, enabledll: qboolean::False, textmode: qboolean::False,
            daemonized: qboolean::False,
        }
    }
}
/// Original: `typedef struct host_parm_s host_parm_t;`
pub type host_parm_t = host_parm_s;

/// Original: `bpc_desc_t` (struct bpc_desc_s)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct bpc_desc_s {
    pub format: c_int,
    pub name: [c_char; 16],
    pub glFormat: uint,
    pub bpp: c_int,
}
/// Original: `typedef struct bpc_desc_s bpc_desc_t;`
pub type bpc_desc_t = bpc_desc_s;

/// Original: `rgbdata_t` (struct rgbdata_s)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct rgbdata_s {
    pub width: word,
    pub height: word,
    pub depth: word,
    pub r#type: uint,
    pub flags: uint,
    pub encode: word,
    pub numMips: byte,
    pub palette: *mut byte,
    pub buffer: *mut byte,
    pub fogParams: rgba_t,
    pub size: usize,
}
impl Default for rgbdata_s {
    fn default() -> Self {
        rgbdata_s {
            width: 0, height: 0, depth: 0, r#type: 0, flags: 0, encode: 0, numMips: 0,
            palette: std::ptr::null_mut(), buffer: std::ptr::null_mut(),
            fogParams: [0; 4], size: 0,
        }
    }
}
/// Original: `typedef struct rgbdata_s rgbdata_t;`
pub type rgbdata_t = rgbdata_s;

/// Original: `imgfilter_t` (struct imgfilter_s)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct imgfilter_s {
    pub filter: c_int,
    pub factor: f32,
    pub bias: f32,
    pub flags: flFlags_t,
    pub blendFunc: uint,
}
impl Default for imgfilter_s {
    fn default() -> Self {
        imgfilter_s { filter: 0, factor: 0.0, bias: 0.0, flags: flFlags_t::FILTER_GRAYSCALE, blendFunc: 0 }
    }
}
/// Original: `typedef struct imgfilter_s imgfilter_t;`
pub type imgfilter_t = imgfilter_s;

/// Original: `wavdata_t` (анонимный struct)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct wavdata_t {
    pub rate: word,
    pub width: byte,
    pub channels: byte,
    pub loopStart: c_int,
    pub samples: c_int,
    pub r#type: uint,
    pub flags: uint,
    pub buffer: *mut byte,
    pub size: usize,
}
impl Default for wavdata_t {
    fn default() -> Self {
        wavdata_t {
            rate: 0, width: 0, channels: 0, loopStart: 0, samples: 0, r#type: 0,
            flags: 0, buffer: std::ptr::null_mut(), size: 0,
        }
    }
}

/// Original: `autocomplete_list_t` (struct autocomplete_list_s)
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct autocomplete_list_s {
    pub name: *const c_char,
    pub func: Option<unsafe extern "C" fn(*const c_char, *mut c_char, c_int) -> qboolean>,
}
impl Default for autocomplete_list_s {
    fn default() -> Self { autocomplete_list_s { name: std::ptr::null(), func: None } }
}
/// Original: `typedef struct autocomplete_list_s autocomplete_list_t;`
pub type autocomplete_list_t = autocomplete_list_s;

/// Original: `field_t` (анонимный struct)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct field_t {
    pub buffer: string,
    pub cursor: c_int,
    pub scroll: c_int,
    pub widthInChars: c_int,
}
impl Default for field_t {
    fn default() -> Self { field_t { buffer: [0; 256], cursor: 0, scroll: 0, widthInChars: 0 } }
}

// ===================== глобалы common.h =====================

/// Original: `extern host_parm_t host;` — BSS в C; здесь MaybeUninit:
/// инициализировать через `host.write(host_parm_t::default())` до использования.
pub static mut host: std::mem::MaybeUninit<host_parm_t> = std::mem::MaybeUninit::uninit();
/// Original: `extern sysinfo_t SI;` (см. выше про host).
pub static mut SI: std::mem::MaybeUninit<sysinfo_t> = std::mem::MaybeUninit::uninit();

/// Original: `extern convar_t *scr_width;` и др. — все NULL до регистрации.
pub static mut scr_width: *mut convar_t = std::ptr::null_mut();
pub static mut scr_height: *mut convar_t = std::ptr::null_mut();
pub static mut scr_loading: *mut convar_t = std::ptr::null_mut();
pub static mut scr_download: *mut convar_t = std::ptr::null_mut();
pub static mut cl_allow_levelshots: *mut convar_t = std::ptr::null_mut();
pub static mut mod_allow_materials: *mut convar_t = std::ptr::null_mut();
pub static mut host_limitlocal: *mut convar_t = std::ptr::null_mut();
pub static mut host_maxfps: *mut convar_t = std::ptr::null_mut();
pub static mut net_qport: *mut convar_t = std::ptr::null_mut();
pub static mut download_types: *mut convar_t = std::ptr::null_mut();
pub static mut host_xashds_hacks: *mut convar_t = std::ptr::null_mut();

/// Original: `extern rectf_t con_rect;`
pub static mut con_rect: rectf_t = rectf_t { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
/// Original: `extern const char *svc_strings[256];`
pub static mut svc_strings: [*const c_char; 256] = [std::ptr::null(); 256];
// Отсутствуют (NEEDS): `extern autocomplete_list_t cmd_list[];` — таблица
// автодополнения живёт в console.c, пустой плейсхолдер не вводим.

// ===================== чистые макросы/хелперы из common.h =====================

/// `#define ColorIndex(c) (((c) - '0') & 7)` — чистая функция.
pub fn ColorIndex(c: c_char) -> c_int { ((c as c_int) - ('0' as c_int)) & 7 }

/// `#define IsColorString(p) (p && *p == '^' && *(p+1) && '0' <= *(p+1) <= '9')`.
/// C принимает `char*` (NULL допустим); здесь — срез байтов строки.
pub fn IsColorString(p: &[u8]) -> bool {
    p.len() >= 2 && p[0] == b'^' && p[1] != 0 && (b'0'..=b'9').contains(&p[1])
}

/// `#define ImageDXT(type) (type == PF_DXT1 || type == PF_DXT3 || type == PF_DXT5)`
pub fn ImageDXT(r#type: pixformat_t) -> bool {
    matches!(r#type, pixformat_t::PF_DXT1 | pixformat_t::PF_DXT3 | pixformat_t::PF_DXT5)
}

/// Макрос на little-endian — тождество; на big-endian — обмен байт
/// (как LittleLong/LittleShort/LittleFloat в ветке XASH_BIG_ENDIAN).
pub fn LittleLong(x: c_int) -> c_int {
    #[cfg(target_endian = "little")]
    { x }
    #[cfg(target_endian = "big")]
    { x.swap_bytes() }
}
/// См. LittleLong.
pub fn LittleShort(x: i16) -> i16 {
    #[cfg(target_endian = "little")]
    { x }
    #[cfg(target_endian = "big")]
    { x.swap_bytes() }
}
/// См. LittleLong.
pub fn LittleFloat(x: f32) -> f32 {
    #[cfg(target_endian = "little")]
    { x }
    #[cfg(target_endian = "big")]
    { f32::from_bits(x.to_bits().swap_bytes()) }
}
/// `#define LittleLongSW(x) (x = LittleLong(x))` (на LE — пустой макрос).
pub fn LittleLongSW(x: &mut c_int) { *x = LittleLong(*x); }
/// `#define LittleShortSW(x) (x = LittleShort(x))`
pub fn LittleShortSW(x: &mut i16) { *x = LittleShort(*x); }

/// Чистое ядро макроса `Mod_AllowMaterials()`: глобалы (mod_allow_materials,
/// host.features) переданы параметрами; сам оригинал читает глобальное
/// состояние движка. `has_cvar` соответствует `mod_allow_materials != NULL`.
pub fn mod_allow_materials_logic(has_cvar: bool, integer: c_int, features: uint) -> bool {
    has_cvar && integer != 0 && (features & ENGINE_DISABLE_HDTEXTURES) == 0
}

// ===================== common.c: РЕАЛЬНЫЕ функции =====================

fn is_delim(c: u8) -> bool { matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',') }

/// Порт `COM_ParseFile(char *data, char *token)` \u2192 \u043e\u0441\u0442\u0430\u0442\u043e\u043a \u0434\u0430\u043d\u043d\u044b\u0445.
/// \u0412\u043e\u0437\u0432\u0440\u0430\u0449\u0430\u0435\u0442 \u043e\u0441\u0442\u0430\u0442\u043e\u043a \u043f\u043e\u0441\u043b\u0435 \u0442\u043e\u043a\u0435\u043d\u0430;
/// `None` \u2014 \u043a\u043e\u043d\u0435\u0446 \u0434\u0430\u043d\u043d\u044b\u0445 \u043f\u0440\u0438 \u043f\u0440\u043e\u043f\u0443\u0441\u043a\u0435 \u043f\u0440\u043e\u0431\u0435\u043b\u043e\u0432
/// (C: NULL). \u0422\u043e\u043a\u0435\u043d \u043f\u0438\u0448\u0435\u0442\u0441\u044f \u0432 `token` \u0441 \u0437\u0430\u0432\u0435\u0440\u0448\u0430\u044e\u0449\u0438\u043c NUL, \u0435\u0441\u043b\u0438
/// \u0445\u0432\u0430\u0442\u0430\u0435\u0442 \u043c\u0435\u0441\u0442\u0430; \u043f\u0440\u0438 \u043d\u0435\u0445\u0432\u0430\u0442\u043a\u0435 \u0431\u0443\u0444\u0435\u0440\u0430 \u0442\u043e\u043a\u0435\u043d \u043e\u0431\u0440\u0435\u0437\u0430\u0435\u0442\u0441\u044f
/// (\u0432 C \u043f\u0435\u0440\u0435\u043f\u043e\u043b\u043d\u0438\u043b\u0441\u044f \u0431\u044b \u2014 \u0440\u0430\u0441\u0445\u043e\u0436\u0434\u0435\u043d\u0438\u0435 NEEDS).
pub fn COM_ParseFile<'a>(data: &'a [u8], token: &mut [u8]) -> Option<&'a [u8]> {
    if token.is_empty() { return None; }
    token[0] = 0;
    let mut len: usize = 0;
    let term = |token: &mut [u8], len: usize| {
        let idx = len.min(token.len() - 1);
        token[idx] = 0;
    };
    let mut pos: usize = 0;
    // skip whitespace + // comments (goto skipwhite \u0432 \u043e\u0440\u0438\u0433\u0438\u043d\u0430\u043b\u0435)
    let c: u8 = loop {
        let ch = loop {
            if pos >= data.len() { return None; } // *data == 0 \u2192 NULL
            let ch = data[pos];
            if ch > b' ' { break ch; }
            pos += 1;
        };
        if ch == b'/' && pos + 1 < data.len() && data[pos + 1] == b'/' {
            while pos < data.len() && data[pos] != b'\n' { pos += 1; }
            continue;
        }
        break ch;
    };
    let push = |token: &mut [u8], len: &mut usize, b: u8| {
        if *len + 1 < token.len() { token[*len] = b; }
        *len += 1;
    };
    // handle quoted strings specially
    if c == b'"' {
        pos += 1;
        loop {
            if pos >= data.len() {
                term(token, len);
                return Some(&data[pos..]);
            }
            let mut ch = data[pos];
            pos += 1;
            if ch == b'\\' && pos < data.len() && data[pos] == b'"' {
                ch = data[pos];
                pos += 1;
                push(token, &mut len, ch);
                continue;
            }
            if ch == b'"' {
                term(token, len);
                return Some(&data[pos..]);
            }
            push(token, &mut len, ch);
        }
    }
    // parse single characters
    if is_delim(c) {
        push(token, &mut len, c);
        term(token, len);
        return Some(&data[(pos + 1).min(data.len())..]);
    }
    // parse a regular word: do { token[len++]=c; data++; c=*data;
    //   if (delim) break; } while (c > 32)
    let mut cur = c;
    loop {
        push(token, &mut len, cur);
        pos += 1;
        if pos >= data.len() {
            term(token, len);
            return Some(&data[pos..]);
        }
        cur = data[pos];
        if is_delim(cur) || cur <= b' ' {
            term(token, len);
            return Some(&data[pos..]);
        }
    }
}

/// Порт `COM_FixSlashes(char *pname)`: заменяет '\\' на '/' по месту.
/// (Комментарий в C говорит наоборот, код делает именно так.)
pub fn COM_FixSlashes(pname: &mut [u8]) {
    for p in pname.iter_mut() {
        if *p == b'\\' { *p = b'/'; }
    }
}

/// Порт `COM_MemFgets(byte *pMemFile, int fileSize, int *filePos, char *pBuffer, int bufferSize)`.
/// Возвращает число записанных байт (без NUL) или None (C: NULL при
/// пустом/исчерпанном вводе). `buffer_size` 0 трактуется как «нечего читать»
/// (в C это даст last < filePos и NULL тем же путём).
pub fn COM_MemFgets(
    p_mem_file: &[u8],
    file_pos: &mut c_int,
    p_buffer: &mut [u8],
) -> Option<usize> {
    let file_size = p_mem_file.len() as i64;
    let pos = *file_pos as i64;
    if pos >= file_size || p_buffer.is_empty() || pos < 0 { return None; }
    let buffer_size = p_buffer.len() as i64;
    let mut last = file_size;
    if last - pos > buffer_size - 1 { last = pos + (buffer_size - 1); }
    let mut i = pos;
    let mut stop = false;
    while i < last && !stop {
        if p_mem_file[i as usize] == b'\n' { stop = true; }
        i += 1;
    }
    if i != pos {
        let size = (i - pos) as usize;
        p_buffer[..size].copy_from_slice(&p_mem_file[pos as usize..i as usize]);
        if (size as i64) < buffer_size { p_buffer[size] = 0; }
        *file_pos = i as c_int;
        Some(size)
    } else {
        None
    }
}

/// Порт `pfnGetModelType(model_t *mod)`: NULL → mod_bad (-1), иначе mod->type.
pub fn pfnGetModelType(r#mod: *const model_t) -> c_int {
    if r#mod.is_null() { return modtype_t::mod_bad as c_int; }
    // SAFETY: вызывающий гарантирует валидный указатель или NULL (как в C API).
    unsafe { (*r#mod).r#type as c_int }
}

/// Порт `pfnGetModelBounds(model_t *mod, float *mins, float *maxs)`:
/// NULL-модель → оба вектора очищаются в нули (лог MsgDev опущен как побочка).
/// Пустые Option — как NULL-указатели в C.
pub fn pfnGetModelBounds(
    r#mod: *const model_t,
    mins: Option<&mut vec3_t>,
    maxs: Option<&mut vec3_t>,
) {
    if !r#mod.is_null() {
        // SAFETY: валидный или NULL указатель — контракт C API.
        let m = unsafe { &*r#mod };
        if let Some(mins) = mins { *mins = m.mins; }
        if let Some(maxs) = maxs { *maxs = m.maxs; }
    } else {
        if let Some(mins) = mins { *mins = [0.0; 3]; }
        if let Some(maxs) = maxs { *maxs = [0.0; 3]; }
    }
}

/// Порт `pfnIsCareerMatch` — в C это заглушка, возвращающая 0.
pub fn pfnIsCareerMatch() -> c_int { 0 }
/// Порт `pfnRegisterTutorMessageShown` — в C пустая функция (PS2-only API).
pub fn pfnRegisterTutorMessageShown(_mid: c_int) {}
/// Порт `pfnGetTimesTutorMessageShown` — в C возвращает 0.
pub fn pfnGetTimesTutorMessageShown(_mid: c_int) -> c_int { 0 }
/// Порт `pfnProcessTutorMessageDecayBuffer` — в C пустая функция.
pub fn pfnProcessTutorMessageDecayBuffer(_buffer: *mut c_int, _buffer_length: c_int) {}
/// Порт `pfnConstructTutorMessageDecayBuffer` — в C пустая функция.
pub fn pfnConstructTutorMessageDecayBuffer(_buffer: *mut c_int, _buffer_length: c_int) {}
/// Порт `pfnResetTutorMessageDecayData` — в C пустая функция.
pub fn pfnResetTutorMessageDecayData() {}

// ===================== common.c: engine/FS-bound функции (trait-шлюз) =====================
// Тела — реальные, 1-в-1 с C (гварды, форматы сообщений, копирования,
// malloc/free-дубль FS_LoadFile-буфера). Внешние подсистемы (FS_*,
// Cvar_*, Cmd_*, Mem_*, Sequence_*, Sys_Print/Msg/MsgDev, host.developer/
// rootdir, GI) — через узкий trait CommonEngine: интегратор регистрирует
// настоящий движок (set_common_engine), тесты и точечные вызовы — через
// *_with(engine, ...)-варианты. Сигнатуры исходных C-/FFI-функций сохранены.
// SAFETY-контракт всех *_with/legacy с сырыми указателями — как в C API:
// указатель либо NULL, либо валиден на время вызова.

extern "C" {
    // libc, как в C: COM_LoadFile делает malloc(iLength+1), COM_FreeFile — free().
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

/// Размер статического буфера `Con_Printf`/`Con_DPrintf` в C (`char buffer[16384]`).
pub const CON_PRINTF_BUFFER_SIZE: usize = 16384;

/// Узкий шлюз common.c к внешним подсистемам движка.
///
/// Дефолты — C-семантика «подсистема отсутствует / файл не найден»:
/// `FS_FileSize` без файла возвращает 0 (инициализатор `length`), `FS_FileTime`
/// — -1, `FS_GetDiskPath`/`FS_LoadFile`/`Cvar_*`/`Sequence_*` — NULL,
/// `Mem_IsAllocatedExt` — false, `host.developer` — 0 (BSS до инициализации),
/// печати — молча отбрасываются. Никаких паник в дефолтах нет.
pub trait CommonEngine {
    /// `FS_FileSize(filename, false)`; None — NULL-указатель вызывающего.
    fn fs_file_size(&self, _filename: Option<&[u8]>) -> fs_offset_t { 0 }
    /// `FS_AddGameDirectory(dir, flags)`; dir — без завершающего NUL.
    fn fs_add_game_directory(&self, _dir: &[u8], _flags: c_int) {}
    /// `FS_GetDiskPath(filename, false)`: Some — относительный диск-путь, None — NULL.
    fn fs_get_disk_path(&self, _filename: Option<&[u8]>) -> Option<Vec<u8>> { None }
    /// `FS_LoadFile(filename, &len, false)`: Some((ptr,len)) — буфер на len байт,
    /// право собственности переходит вызывающему (тот делает Mem_Free через
    /// [`mem_free`](CommonEngine::mem_free)); None — NULL из C, длина 0
    /// (в C при провале FS_LoadFile пишет *filesizeptr из W_LoadFile, там 0).
    fn fs_load_file(&self, _filename: &[u8]) -> Option<(*mut byte, fs_offset_t)> { None }
    /// `FS_FileTime(filename, false)`; -1 — файла нет.
    fn fs_file_time(&self, _filename: Option<&[u8]>) -> fs_offset_t { -1 }
    /// `Mem_IsAllocatedExt(mempool, data)` (zone.c: пул NULL — поиск по всем пулам).
    fn mem_is_allocated_ext(&self, _mempool: *mut byte, _data: *mut c_void) -> bool { false }
    /// `Mem_Free(data)` для буфера из `fs_load_file` (НЕ libc free: у Mem_Alloc есть заголовок).
    fn mem_free(&self, _data: *mut c_void) {}
    /// `Cvar_Get(name, value, flags, description)`.
    fn cvar_get(
        &self,
        _name: Option<&[u8]>,
        _value: Option<&[u8]>,
        _flags: c_int,
        _description: &[u8],
    ) -> *mut cvar_t {
        std::ptr::null_mut()
    }
    /// `Cvar_FindVar(name)`.
    fn cvar_find_var(&self, _name: Option<&[u8]>) -> *mut cvar_t { std::ptr::null_mut() }
    /// `Cmd_AddClientCommand(cmd_name, func)`.
    fn cmd_add_client_command(&self, _cmd_name: &[u8], _func: xcommand_t) {}
    /// `Sys_Print(msg)`.
    fn sys_print(&self, _msg: &[u8]) {}
    /// `Msg(msg)` (отформатированный текст целиком).
    fn msg(&self, _msg: &[u8]) {}
    /// `MsgDev(level, msg)`.
    fn msg_dev(&self, _level: c_int, _msg: &[u8]) {}
    /// `Sys_Break(msg)` — что делает настоящий движок (fatal-state и т.п.), решает реализация.
    fn sys_break(&self, _msg: &[u8]) {}
    /// `host.developer` (гейты Con_Printf/Con_DPrintf).
    fn developer(&self) -> c_int { 0 }
    /// `host.rootdir` (префикс в COM_ExpandFilename), без завершающего NUL.
    fn root_dir(&self) -> Vec<u8> { Vec::new() }
    /// `GI->gamefolder` (SI.GameInfo); None — GI недоступен (в C это был бы крэш).
    fn game_folder(&self) -> Option<Vec<u8>> { None }
    /// `Sequence_Get(fileName, entryName)`.
    fn sequence_get(
        &self,
        _file_name: Option<&[u8]>,
        _entry_name: Option<&[u8]>,
    ) -> *mut c_void {
        std::ptr::null_mut()
    }
    /// `Sequence_PickSentence(groupName, pickMethod, picked)`.
    fn sequence_pick_sentence(
        &self,
        _group_name: Option<&[u8]>,
        _pick_method: c_int,
        _picked: *mut c_int,
    ) -> *mut c_void {
        std::ptr::null_mut()
    }
}

/// Дефолтная (пустая) реализация шлюза — см. документацию [`CommonEngine`].
pub struct NoopCommonEngine;
impl CommonEngine for NoopCommonEngine {}

static NOOP_COMMON_ENGINE: NoopCommonEngine = NoopCommonEngine;
static mut COMMON_ENGINE: Option<&'static dyn CommonEngine> = None;

/// Зарегистрировать движок для legacy-`pub fn` без `*_with` (один раз при старте,
/// как C-глобалы; вызывать до параллельного использования).
pub fn set_common_engine(engine: &'static dyn CommonEngine) {
    // SAFETY: контракт — установка до использования, как инициализация C-глобалов.
    unsafe { COMMON_ENGINE = Some(engine); }
}

/// Снять зарегистрированный движок (вернуться к пустой реализации).
pub fn clear_common_engine() {
    unsafe { COMMON_ENGINE = None; }
}

/// Текущий движок: зарегистрированный или пустой дефолт.
pub fn common_engine() -> &'static dyn CommonEngine {
    // SAFETY: чтение статика по контракту set_common_engine (до использования).
    match unsafe { &*std::ptr::addr_of!(COMMON_ENGINE) } {
        Some(e) => *e,
        None => &NOOP_COMMON_ENGINE,
    }
}

/// C-строка как байты без NUL; None — NULL-указатель. SAFETY: p валиден или NULL.
unsafe fn cstr_slice<'a>(p: *const c_char) -> Option<&'a [u8]> {
    if p.is_null() {
        return None;
    }
    let mut len = 0usize;
    while unsafe { *p.add(len) } != 0 {
        len += 1;
    }
    Some(unsafe { std::slice::from_raw_parts(p as *const u8, len) })
}

/// `Q_strncpy(dst, src, dst.len())`: до dst.len()-1 байт + завершающий NUL.
fn copy_q_strncpy(dst: &mut [u8], src: &[u8]) {
    if dst.is_empty() {
        return;
    }
    let n = src.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&src[..n]);
    dst[n] = 0;
}

/// Байты C-строки для `%s` в сообщениях: NULL печатается glibc как `(null)`.
fn msg_arg(p: *const c_char) -> Vec<u8> {
    match unsafe { cstr_slice(p) } {
        Some(b) => b.to_vec(),
        None => b"(null)".to_vec(),
    }
}

/// Порт `COM_FileSize`: `return FS_FileSize(filename, false);` (возврат сужается до int, как в C).
pub fn COM_FileSize_with(engine: &dyn CommonEngine, filename: *const c_char) -> c_int {
    engine.fs_file_size(unsafe { cstr_slice(filename) }) as c_int
}
/// См. [`COM_FileSize_with`] с зарегистрированным движком.
pub fn COM_FileSize(filename: *const c_char) -> c_int {
    COM_FileSize_with(common_engine(), filename)
}

/// Порт `COM_AddAppDirectoryToSearchPath`: NULL base/app → MsgDev(D_ERROR, ...);
/// иначе `string dir; Q_snprintf(dir, sizeof(dir), "%s/", pszBaseDir);`
/// и `FS_AddGameDirectory(dir, FS_CUSTOM_PATH | FS_NOWRITE_PATH)` (appName не используется).
pub fn COM_AddAppDirectoryToSearchPath_with(
    engine: &dyn CommonEngine,
    psz_base_dir: *const c_char,
    app_name: *const c_char,
) {
    let base = unsafe { cstr_slice(psz_base_dir) };
    let app = unsafe { cstr_slice(app_name) };
    if base.is_none() || app.is_none() {
        engine.msg_dev(D_ERROR, b"COM_AddDirectorySearchPath: bad directory or appname\n");
        return;
    }
    let base = base.unwrap();
    let mut dir_text = Vec::with_capacity(base.len() + 1);
    dir_text.extend_from_slice(base);
    dir_text.push(b'/');
    let mut dir: string = [0; MAX_STRING];
    // string — [c_char; 256], c_char на целевой платформе — i8: тот же layout байтов.
    let dir_bytes =
        unsafe { std::slice::from_raw_parts_mut(dir.as_mut_ptr() as *mut u8, MAX_STRING) };
    copy_q_strncpy(dir_bytes, &dir_text);
    let dir_len = dir_bytes.iter().position(|&b| b == 0).unwrap_or(MAX_STRING);
    engine.fs_add_game_directory(
        &dir_bytes[..dir_len],
        FS_CUSTOM_PATH | FS_NOWRITE_PATH,
    );
}
/// См. [`COM_AddAppDirectoryToSearchPath_with`] с зарегистрированным движком.
pub fn COM_AddAppDirectoryToSearchPath(psz_base_dir: *const c_char, app_name: *const c_char) {
    COM_AddAppDirectoryToSearchPath_with(common_engine(), psz_base_dir, app_name)
}

/// Порт `COM_ExpandFilename`: гварды `!fileName || !*fileName || !nameOutBuffer ||
/// size <= 0` → 0; `path = FS_GetDiskPath(fileName, false)`, нет пути → 0;
/// `result = host.rootdir/path` (здесь rootdir — из шлюза);
/// `if (Q_strlen(result) > nameOutBufferSize) return 0;` — ровно `>`, как в C
/// (при длине == size Q_strncpy обрежет последний символ: квирк оригинала сохранён);
/// `Q_strncpy(out, result, size)`, return 1.
/// В C `result` — `char[MAX_SYSPATH]` и Q_sprintf без проверок длины; здесь
/// результат усекается до MAX_SYSPATH-1 (безопасно только там, где C — UB).
pub fn COM_ExpandFilename_with(
    engine: &dyn CommonEngine,
    file_name: *const c_char,
    name_out_buffer: *mut c_char,
    name_out_buffer_size: c_int,
) -> c_int {
    let name = match unsafe { cstr_slice(file_name) } {
        Some(b) if !b.is_empty() => b,
        _ => return 0,
    };
    if name_out_buffer.is_null() || name_out_buffer_size <= 0 {
        return 0;
    }
    let path = match engine.fs_get_disk_path(Some(name)) {
        Some(p) => p,
        None => return 0,
    };
    let mut result = engine.root_dir();
    result.push(b'/');
    result.extend_from_slice(&path);
    if result.len() > MAX_SYSPATH - 1 {
        result.truncate(MAX_SYSPATH - 1);
    }
    if result.len() as i64 > name_out_buffer_size as i64 {
        return 0;
    }
    let out = unsafe {
        std::slice::from_raw_parts_mut(
            name_out_buffer as *mut u8,
            name_out_buffer_size as usize,
        )
    };
    copy_q_strncpy(out, &result);
    1
}
/// См. [`COM_ExpandFilename_with`] с зарегистрированным движком.
pub fn COM_ExpandFilename(
    file_name: *const c_char,
    name_out_buffer: *mut c_char,
    name_out_buffer_size: c_int,
) -> c_int {
    COM_ExpandFilename_with(common_engine(), file_name, name_out_buffer, name_out_buffer_size)
}

/// Порт `Cache_Check`: `!c->data` → NULL; `!Mem_IsAllocatedExt(mempool, c->data)` → NULL;
/// иначе `c->data`. NULL `c` в C крашится — здесь NULL (безопасный гвард).
pub fn Cache_Check_with(
    engine: &dyn CommonEngine,
    mempool: *mut byte,
    c: *mut cache_user_t,
) -> *mut c_void {
    if c.is_null() {
        return std::ptr::null_mut();
    }
    let data = unsafe { (*c).data };
    if data.is_null() {
        return std::ptr::null_mut();
    }
    if !engine.mem_is_allocated_ext(mempool, data) {
        return std::ptr::null_mut();
    }
    data
}
/// См. [`Cache_Check_with`] с зарегистрированным движком.
pub fn Cache_Check(mempool: *mut byte, c: *mut cache_user_t) -> *mut c_void {
    Cache_Check_with(common_engine(), mempool, c)
}

/// Общее тело `COM_LoadFileForMe`/`COM_LoadFile` (в C тексты идентичны):
/// пустое имя → `*pLength = 0` (если дан), NULL; `Q_strncpy` в `string`,
/// `COM_FixSlashes`, `FS_LoadFile(name, &iLength, false)`, `*pLength = iLength`;
/// если буфер есть: `malloc(iLength+1)`, memcpy, `file[iLength] = 0`, `Mem_Free(pfile)` (шлюз).
/// Отрицательная длина / проваленный malloc в C — UB/крэш; здесь NULL.
fn com_load_file_impl(
    engine: &dyn CommonEngine,
    filename: *const c_char,
    p_length: *mut c_int,
) -> *mut byte {
    let name = match unsafe { cstr_slice(filename) } {
        Some(b) if !b.is_empty() => b,
        _ => {
            if !p_length.is_null() {
                unsafe { *p_length = 0; }
            }
            return std::ptr::null_mut();
        }
    };
    let mut name_buf: string = [0; MAX_STRING];
    let name_bytes =
        unsafe { std::slice::from_raw_parts_mut(name_buf.as_mut_ptr() as *mut u8, MAX_STRING) };
    copy_q_strncpy(name_bytes, name);
    COM_FixSlashes(name_bytes);
    let name_len = name_bytes.iter().position(|&b| b == 0).unwrap_or(MAX_STRING);
    let (pfile, i_length) = match engine.fs_load_file(&name_bytes[..name_len]) {
        Some((p, l)) => (p, l),
        None => (std::ptr::null_mut(), 0),
    };
    if !p_length.is_null() {
        unsafe { *p_length = i_length as c_int; }
    }
    if pfile.is_null() {
        return std::ptr::null_mut();
    }
    if i_length < 0 {
        engine.mem_free(pfile as *mut c_void);
        return std::ptr::null_mut();
    }
    let file = unsafe { malloc(i_length as usize + 1) } as *mut byte;
    if file.is_null() {
        engine.mem_free(pfile as *mut c_void);
        return std::ptr::null_mut();
    }
    unsafe {
        std::ptr::copy_nonoverlapping(pfile, file, i_length as usize);
        *file.add(i_length as usize) = 0;
    }
    engine.mem_free(pfile as *mut c_void);
    file
}

/// Порт `COM_LoadFileForMe` — см. тело в `com_load_file_impl` (комментарий там).
pub fn COM_LoadFileForMe_with(
    engine: &dyn CommonEngine,
    filename: *const c_char,
    p_length: *mut c_int,
) -> *mut byte {
    com_load_file_impl(engine, filename, p_length)
}
/// См. [`COM_LoadFileForMe_with`] с зарегистрированным движком.
pub fn COM_LoadFileForMe(filename: *const c_char, p_length: *mut c_int) -> *mut byte {
    COM_LoadFileForMe_with(common_engine(), filename, p_length)
}

/// Порт `COM_LoadFile`: как COM_LoadFileForMe плюс `ASSERT(usehunk == 5)` —
/// при нарушении шлюз получает `Sys_Break("assert failed at ...")`, ход продолжается
/// (дальнейшее делает реализация движка; в C Sys_Break уводит в fatal-состояние).
pub fn COM_LoadFile_with(
    engine: &dyn CommonEngine,
    filename: *const c_char,
    usehunk: c_int,
    p_length: *mut c_int,
) -> *mut byte {
    if usehunk != 5 {
        engine.sys_break(b"assert failed at engine/common/common.c:320\n");
    }
    com_load_file_impl(engine, filename, p_length)
}
/// См. [`COM_LoadFile_with`] с зарегистрированным движком.
pub fn COM_LoadFile(
    filename: *const c_char,
    usehunk: c_int,
    p_length: *mut c_int,
) -> *mut byte {
    COM_LoadFile_with(common_engine(), filename, usehunk, p_length)
}

/// Порт `COM_FreeFile`: `free(buffer);` — настоящий libc free, как в C
/// (NULL — no-op). Принимает только malloc-совместимые указатели
/// (результат COM_LoadFile/COM_LoadFileForMe — именно такой).
pub fn COM_FreeFile(buffer: *mut c_void) {
    unsafe { free(buffer) }
}

/// Порт `pfnCvar_RegisterVariable`: `Cvar_Get(szName, szValue, flags|CVAR_CLIENTDLL, "client cvar")`.
pub fn pfnCvar_RegisterVariable_with(
    engine: &dyn CommonEngine,
    sz_name: *const c_char,
    sz_value: *const c_char,
    flags: c_int,
) -> *mut cvar_t {
    engine.cvar_get(
        unsafe { cstr_slice(sz_name) },
        unsafe { cstr_slice(sz_value) },
        flags | CVAR_CLIENTDLL,
        b"client cvar",
    )
}
/// См. [`pfnCvar_RegisterVariable_with`] с зарегистрированным движком.
pub fn pfnCvar_RegisterVariable(
    sz_name: *const c_char,
    sz_value: *const c_char,
    flags: c_int,
) -> *mut cvar_t {
    pfnCvar_RegisterVariable_with(common_engine(), sz_name, sz_value, flags)
}

/// Порт `pfnCVarGetPointer`: `return (cvar_t *)Cvar_FindVar(szVarName);`
pub fn pfnCVarGetPointer_with(
    engine: &dyn CommonEngine,
    sz_var_name: *const c_char,
) -> *mut cvar_t {
    engine.cvar_find_var(unsafe { cstr_slice(sz_var_name) })
}
/// См. [`pfnCVarGetPointer_with`] с зарегистрированным движком.
pub fn pfnCVarGetPointer(sz_var_name: *const c_char) -> *mut cvar_t {
    pfnCVarGetPointer_with(common_engine(), sz_var_name)
}

/// Порт `pfnAddClientCommand`: `!cmd_name || !*cmd_name` → 0; иначе
/// `Cmd_AddClientCommand(cmd_name, func)` (func NULL — команда уходит серверу, NOTE из C), return 1.
pub fn pfnAddClientCommand_with(
    engine: &dyn CommonEngine,
    cmd_name: *const c_char,
    func: xcommand_t,
) -> c_int {
    match unsafe { cstr_slice(cmd_name) } {
        Some(b) if !b.is_empty() => engine.cmd_add_client_command(b, func),
        _ => return 0,
    }
    1
}
/// См. [`pfnAddClientCommand_with`] с зарегистрированным движком.
pub fn pfnAddClientCommand(cmd_name: *const c_char, func: xcommand_t) -> c_int {
    pfnAddClientCommand_with(common_engine(), cmd_name, func)
}

/// Общее тело Con_Printf/Con_DPrintf после гейта: `Q_vsnprintf(buffer[16384], szFmt, args)`
/// обрезает до 16383 байт + NUL, `Sys_Print(buffer)`. Сохранённая сигнатура без
/// varargs: формат — сам текст (раскрытия `%`-спецификаций нет, va_list негде взять).
fn con_print_impl(engine: &dyn CommonEngine, sz_fmt: *const c_char) {
    let fmt = unsafe { cstr_slice(sz_fmt) }.unwrap_or(&[]);
    let n = fmt.len().min(CON_PRINTF_BUFFER_SIZE - 1);
    engine.sys_print(&fmt[..n]);
}

/// Порт `Con_Printf`: `if (host.developer <= 0) return;` затем vsnprintf + Sys_Print.
pub fn Con_Printf_with(engine: &dyn CommonEngine, sz_fmt: *const c_char) {
    if engine.developer() <= 0 {
        return;
    }
    con_print_impl(engine, sz_fmt)
}
/// См. [`Con_Printf_with`] с зарегистрированным движком.
pub fn Con_Printf(sz_fmt: *const c_char) {
    Con_Printf_with(common_engine(), sz_fmt)
}

/// Порт `Con_DPrintf`: `if (host.developer < D_INFO) return;` затем vsnprintf + Sys_Print.
pub fn Con_DPrintf_with(engine: &dyn CommonEngine, sz_fmt: *const c_char) {
    if engine.developer() < D_INFO {
        return;
    }
    con_print_impl(engine, sz_fmt)
}
/// См. [`Con_DPrintf_with`] с зарегистрированным движком.
pub fn Con_DPrintf(sz_fmt: *const c_char) {
    Con_DPrintf_with(common_engine(), sz_fmt)
}

/// Порт `Host_CompareFileTime` (host.c): ft1<ft2 → -1, ft1>ft2 → 1, иначе 0.
pub fn host_compare_file_time(ft1: c_int, ft2: c_int) -> c_int {
    if ft1 < ft2 {
        -1
    } else if ft1 > ft2 {
        1
    } else {
        0
    }
}

/// Порт `COM_CompareFileTime`: `*iCompare = 0;` первым (NULL iCompare в C крашится —
/// здесь запись пропускается); оба имени не-NULL → `FS_FileTime(..., false)` ×2,
/// любой -1 → return 0 (iCompare остаётся 0); иначе `*iCompare =
/// Host_CompareFileTime(ft1, ft2)`, return 1. Значения времени сужаются до int, как в C.
pub fn COM_CompareFileTime_with(
    engine: &dyn CommonEngine,
    filename1: *const c_char,
    filename2: *const c_char,
    i_compare: *mut c_int,
) -> c_int {
    if !i_compare.is_null() {
        unsafe { *i_compare = 0; }
    }
    let n1 = unsafe { cstr_slice(filename1) };
    let n2 = unsafe { cstr_slice(filename2) };
    if n1.is_some() && n2.is_some() {
        let ft1 = engine.fs_file_time(n1) as c_int;
        let ft2 = engine.fs_file_time(n2) as c_int;
        if ft1 == -1 || ft2 == -1 {
            return 0;
        }
        if !i_compare.is_null() {
            unsafe { *i_compare = host_compare_file_time(ft1, ft2); }
        }
        return 1;
    }
    0
}
/// См. [`COM_CompareFileTime_with`] с зарегистрированным движком.
pub fn COM_CompareFileTime(
    filename1: *const c_char,
    filename2: *const c_char,
    i_compare: *mut c_int,
) -> c_int {
    COM_CompareFileTime_with(common_engine(), filename1, filename2, i_compare)
}

/// Порт `pfnGetGameDir`: `!szGetGameDir` → return; `Q_strcpy(szGetGameDir, GI->gamefolder)`.
/// GI->gamefolder берётся из шлюза (None — не трогаем буфер; в C при NULL GI — крэш).
pub fn pfnGetGameDir_with(engine: &dyn CommonEngine, sz_get_game_dir: *mut c_char) {
    if sz_get_game_dir.is_null() {
        return;
    }
    if let Some(folder) = engine.game_folder() {
        unsafe {
            std::ptr::copy_nonoverlapping(
                folder.as_ptr(),
                sz_get_game_dir as *mut u8,
                folder.len(),
            );
            *sz_get_game_dir.add(folder.len()) = 0;
        }
    }
}
/// См. [`pfnGetGameDir_with`] с зарегистрированным движком.
pub fn pfnGetGameDir(sz_get_game_dir: *mut c_char) {
    pfnGetGameDir_with(common_engine(), sz_get_game_dir)
}

/// Порт `pfnSequenceGet`: `Msg("Sequence_Get: file %s, entry %s\n", ...)` затем
/// `Sequence_Get(fileName, entryName)` (NULL в %s — glibc `(null)`).
pub fn pfnSequenceGet_with(
    engine: &dyn CommonEngine,
    file_name: *const c_char,
    entry_name: *const c_char,
) -> *mut c_void {
    let mut m = Vec::new();
    m.extend_from_slice(b"Sequence_Get: file ");
    m.extend_from_slice(&msg_arg(file_name));
    m.extend_from_slice(b", entry ");
    m.extend_from_slice(&msg_arg(entry_name));
    m.push(b'\n');
    engine.msg(&m);
    engine.sequence_get(
        unsafe { cstr_slice(file_name) },
        unsafe { cstr_slice(entry_name) },
    )
}
/// См. [`pfnSequenceGet_with`] с зарегистрированным движком.
pub fn pfnSequenceGet(file_name: *const c_char, entry_name: *const c_char) -> *mut c_void {
    pfnSequenceGet_with(common_engine(), file_name, entry_name)
}

/// Порт `pfnSequencePickSentence`: `Msg("Sequence_PickSentence: group %s, pickMethod %i\n", ...)`
/// затем `Sequence_PickSentence(groupName, pickMethod, picked)` (picked пробрасывается как есть).
pub fn pfnSequencePickSentence_with(
    engine: &dyn CommonEngine,
    group_name: *const c_char,
    pick_method: c_int,
    picked: *mut c_int,
) -> *mut c_void {
    let mut m = Vec::new();
    m.extend_from_slice(b"Sequence_PickSentence: group ");
    m.extend_from_slice(&msg_arg(group_name));
    m.extend_from_slice(b", pickMethod ");
    m.extend_from_slice(pick_method.to_string().as_bytes());
    m.push(b'\n');
    engine.msg(&m);
    engine.sequence_pick_sentence(
        unsafe { cstr_slice(group_name) },
        pick_method,
        picked,
    )
}
/// См. [`pfnSequencePickSentence_with`] с зарегистрированным движком.
pub fn pfnSequencePickSentence(
    group_name: *const c_char,
    pick_method: c_int,
    picked: *mut c_int,
) -> *mut c_void {
    pfnSequencePickSentence_with(common_engine(), group_name, pick_method, picked)
}

// ===================== RUNTIME: RealCommonEngine =====================
//
// Конкретная реализация [`CommonEngine`], делегирующая настоящим
// сиблинг-крейтам (см. SUMMARY.md, секция RUNTIME):
// cvar — W2-B043 `CvarSystem`, команды — W2-B039 `CmdSystem`,
// файлы — W2-B045 `Filesystem`, sequence — W2-B057 `SequenceState`.
// Трейт работает через `&self`, сиблинги — через `&mut self`, поэтому
// каждый владелец за `Mutex` (lock-poison не паникует: берётся inner).
// W2-B062 (zone) НЕ подключён: его API — `Offset`/`BlockId`, а не сырые
// указатели трейта, а указатели в его арене (`Vec`) нестабильны при росте;
// `mem_is_allocated_ext`/`mem_free` здесь обслуживает собственный реестр
// буферов `fs_load_file`. W2-B038 (cfgscript) не нужен: ни один метод
// трейта на него не маппится (`COM_ParseFile` уже реален в этом крейте).

use std::collections::HashMap;
use std::io::Write as _;
use std::sync::{Mutex, MutexGuard};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn bytes_str(b: &[u8]) -> Option<&str> {
    std::str::from_utf8(b).ok()
}

fn bytes_string(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Утёкший NUL-терминированный буфер для полей `cvar_t` синдикации
/// (обрезка на первом NUL — как C-строка). Никогда не освобождается:
/// указатели в `cvar_t` обязаны жить дольше любого чтения вызывающим.
fn leak_cstr(s: &str) -> *mut c_char {
    let end = s.as_bytes().iter().position(|&b| b == 0).unwrap_or(s.len());
    let mut v = s.as_bytes()[..end].to_vec();
    v.push(0);
    Box::leak(v.into_boxed_slice()).as_mut_ptr() as *mut c_char
}

/// Хост для `CvarSystem::get` (W2-B043): `cmd_exists`/`add_command`
/// ходят в W2-B039 `CmdSystem` через `try_lock` (без блокировки на
/// время удержания локa cvar-реестра), `msg` — в stderr.
struct RealCvarHost<'a> {
    cmds: &'a Mutex<w2_b039::CmdSystem>,
}

impl w2_b043::ConsoleHost for RealCvarHost<'_> {
    fn cmd_exists(&self, name: &str) -> bool {
        match self.cmds.try_lock() {
            Ok(g) => g.cmd_exists(name),
            Err(_) => false,
        }
    }
    fn msg(&mut self, text: &str) {
        let _ = std::io::stderr().write_all(text.as_bytes());
    }
    fn add_command(&mut self, name: &str, desc: &str) {
        if let Ok(mut g) = self.cmds.try_lock() {
            let _ = g.add_command(name, |_| {}, desc);
        }
    }
}

/// Нейтральные хуки W2-B057 (дефолты трейта: файл не найден,
/// random_long = min, лог — тихий no-op).
struct SeqDefaultHooks;
impl w2_b057::SequenceEngineHooks for SeqDefaultHooks {}

/// Конкретный [`CommonEngine`] поверх сиблинг-крейтов.
///
/// - cvar register/get/find → W2-B043 `CvarSystem` (+ синдикация в
///   repr(C)-`cvar_t` этого крейта: указатель стабилен,
///   поля name/string/flags/value перечитываются из сиблинга при
///   каждом обращении; строки утёкнуты — см. `leak_cstr`).
/// - file size/time/disk-path/load/search-path → W2-B045 `Filesystem`
///   (gamedironly=false, как `FS_*(..., false)` в common.c).
///   `fs_load_file` отдаёт утёкший `Box<[u8]>`, его длину+адрес ведёт
///   реестр `allocs`; `mem_free` чужой указатель игнорирует (no-op).
/// - client command → W2-B039 `CmdSystem::add_client_command`
///   (`xcommand_t` заворачивается в замыкание; `None` — пустое тело,
///   команда всё равно регистрируется, как форвард серверу в C).
/// - sequence get/pick → W2-B057 `SequenceState` (возвращаемый
///   указатель — на запись внутри состояния: валиден до следующего
///   изменения списка последовательностей или сброса движка).
/// - остальное нейтрально поверх полей: `developer`/`root_dir`/
///   `game_folder` — конструкторные поля; `sys_print`/`msg` — stdout,
///   `msg_dev`/`sys_break` — stderr (гейт developer — в
///   `Con_Printf_with`/`Con_DPrintf_with`, как портировано);
///   `mem_is_allocated_ext` — реестр `fs_load_file`-буферов (см. выше
///   про W2-B062).
pub struct RealCommonEngine {
    cvars: Mutex<w2_b043::CvarSystem>,
    cvar_shadows: Mutex<HashMap<String, Box<cvar_t>>>,
    cmds: Mutex<w2_b039::CmdSystem>,
    fs: Mutex<w2_b045::Filesystem>,
    allocs: Mutex<HashMap<usize, usize>>,
    seq: Mutex<w2_b057::SequenceState>,
    developer: c_int,
    root_dir: Vec<u8>,
    game_folder: Option<Vec<u8>>,
}

impl RealCommonEngine {
    /// Пустой движок: регистрация cvar/команд, FS без search-path'ов,
    /// `developer = 0` (гейты Con_* закрыты, как BSS до инициализации хоста).
    pub fn new() -> Self {
        RealCommonEngine {
            cvars: Mutex::new(w2_b043::CvarSystem::new()),
            cvar_shadows: Mutex::new(HashMap::new()),
            cmds: Mutex::new(w2_b039::CmdSystem::new()),
            fs: Mutex::new(w2_b045::Filesystem::new()),
            allocs: Mutex::new(HashMap::new()),
            seq: Mutex::new(w2_b057::SequenceState::new()),
            developer: 0,
            root_dir: Vec::new(),
            game_folder: None,
        }
    }

    /// Задать `host.developer` (гейты `Con_Printf*`).
    pub fn with_developer(mut self, developer: c_int) -> Self {
        self.developer = developer;
        self
    }

    /// Задать `host.rootdir` (префикс `COM_ExpandFilename`).
    pub fn with_root_dir(mut self, root_dir: Vec<u8>) -> Self {
        self.root_dir = root_dir;
        self
    }

    /// Задать `GI->gamefolder` (`pfnGetGameDir`).
    pub fn with_game_folder(mut self, game_folder: Option<Vec<u8>>) -> Self {
        self.game_folder = game_folder;
        self
    }

    /// Подставить заранее настроенный `Filesystem` (W2-B045) —
    /// например, с уже добавленными search-path'ами.
    pub fn with_filesystem(self, fs: w2_b045::Filesystem) -> Self {
        *lock(&self.fs) = fs;
        self
    }

    /// Подставить заранее распарсенное состояние W2-B057 (хост парсит
    /// `.seq` через хуки сиблинга поверх своего FS и передаёт сюда;
    /// сам движок файлы последовательностей не грузит).
    pub fn with_sequence_state(self, state: w2_b057::SequenceState) -> Self {
        *lock(&self.seq) = state;
        self
    }

    /// Значение cvar по имени из W2-B043 (`Cvar_VariableString`;
    /// "" если нет — как в C). Удобство для хоста/тестов поверх
    /// `cvar_t`-указателей трейта.
    pub fn cvar_variable_string(&self, name: &str) -> String {
        lock(&self.cvars).variable_string(name).to_owned()
    }

    /// Есть ли команда в W2-B039 `CmdSystem` (`Cmd_Exists`, точный strcmp).
    pub fn cmd_exists(&self, name: &str) -> bool {
        lock(&self.cmds).cmd_exists(name)
    }

    /// Синдикация записи W2-B043 в стабильный `cvar_t` этого крейта.
    /// Возвращаемый указатель живёт в `cvar_shadows` до сброса движка;
    /// повторные вызовы по тому же имени возвращают тот же указатель
    /// с перечитанными полями.
    fn sync_cvar_shadow(&self, cv: &w2_b043::Cvar) -> *mut cvar_t {
        let name_ptr = leak_cstr(&cv.name);
        let string_ptr = leak_cstr(&cv.string);
        let mut map = lock(&self.cvar_shadows);
        let entry = map
            .entry(cv.name.clone())
            .or_insert_with(|| Box::new(cvar_t::default()));
        entry.name = name_ptr;
        entry.string = string_ptr;
        entry.flags = cv.flags;
        entry.value = cv.value;
        entry.next = std::ptr::null_mut();
        &mut **entry as *mut cvar_t
    }
}

impl Default for RealCommonEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl CommonEngine for RealCommonEngine {
    fn fs_file_size(&self, filename: Option<&[u8]>) -> fs_offset_t {
        match filename {
            Some(b) => lock(&self.fs).file_size(&bytes_string(b), false),
            None => 0,
        }
    }

    fn fs_add_game_directory(&self, dir: &[u8], flags: c_int) {
        lock(&self.fs).add_game_directory(&bytes_string(dir), flags as u32);
    }

    fn fs_get_disk_path(&self, filename: Option<&[u8]>) -> Option<Vec<u8>> {
        let b = filename?;
        lock(&self.fs)
            .get_disk_path(&bytes_string(b), false)
            .map(String::into_bytes)
    }

    fn fs_load_file(&self, filename: &[u8]) -> Option<(*mut byte, fs_offset_t)> {
        let name = bytes_string(filename);
        // load_file_with_size возвращает (буфер с хвостовым 0, size без хвоста).
        let (data, size) = lock(&self.fs).load_file_with_size(&name, false)?;
        let slice_len = data.len();
        let ptr = Box::leak(data.into_boxed_slice()).as_mut_ptr();
        lock(&self.allocs).insert(ptr as usize, slice_len);
        Some((ptr, size))
    }

    fn fs_file_time(&self, filename: Option<&[u8]>) -> fs_offset_t {
        match filename {
            Some(b) => lock(&self.fs).file_time(&bytes_string(b), false),
            None => -1,
        }
    }

    fn mem_is_allocated_ext(&self, _mempool: *mut byte, data: *mut c_void) -> bool {
        if data.is_null() {
            return false;
        }
        lock(&self.allocs).contains_key(&(data as usize))
    }

    fn mem_free(&self, data: *mut c_void) {
        if data.is_null() {
            return;
        }
        let len = lock(&self.allocs).remove(&(data as usize));
        if let Some(len) = len {
            // SAFETY: ptr+len — из реестра fs_load_file; ещё не освобождён.
            let slice =
                unsafe { std::slice::from_raw_parts_mut(data as *mut u8, len) };
            drop(unsafe { Box::from_raw(slice) });
        }
        // чужой указатель: no-op (Mem_Free зоны сюда не пробрасываем).
    }

    fn cvar_get(
        &self,
        name: Option<&[u8]>,
        value: Option<&[u8]>,
        flags: c_int,
        description: &[u8],
    ) -> *mut cvar_t {
        let name_b = match name {
            Some(b) => b,
            None => return std::ptr::null_mut(),
        };
        let name_s = match bytes_str(name_b) {
            Some(s) if !s.is_empty() => s.to_owned(),
            _ => return std::ptr::null_mut(),
        };
        let value_owned = value.map(bytes_string);
        let desc_owned = bytes_string(description);
        let cloned = {
            let mut sys = lock(&self.cvars);
            let mut chost = RealCvarHost { cmds: &self.cmds };
            let ok = sys.get(
                &mut chost as &mut dyn w2_b043::ConsoleHost,
                &name_s,
                value_owned.as_deref(),
                flags,
                Some(&desc_owned),
            );
            if ok {
                sys.find(&name_s).cloned()
            } else {
                None
            }
        };
        match cloned {
            Some(cv) => self.sync_cvar_shadow(&cv),
            None => std::ptr::null_mut(),
        }
    }

    fn cvar_find_var(&self, name: Option<&[u8]>) -> *mut cvar_t {
        let name_b = match name {
            Some(b) => b,
            None => return std::ptr::null_mut(),
        };
        let name_s = match bytes_str(name_b) {
            Some(s) => s.to_owned(),
            None => return std::ptr::null_mut(),
        };
        let cloned = lock(&self.cvars).find(&name_s).cloned();
        match cloned {
            Some(cv) => self.sync_cvar_shadow(&cv),
            None => std::ptr::null_mut(),
        }
    }

    fn cmd_add_client_command(&self, cmd_name: &[u8], func: xcommand_t) {
        let name = match bytes_str(cmd_name) {
            Some(s) if !s.is_empty() => s.to_owned(),
            _ => return,
        };
        let mut cmds = lock(&self.cmds);
        match func {
            Some(f) => {
                let _ = cmds.add_client_command(&name, move |_: &mut w2_b039::CmdSystem| unsafe {
                    f()
                });
            }
            None => {
                let _ = cmds.add_client_command(&name, |_: &mut w2_b039::CmdSystem| {});
            }
        }
    }

    fn sys_print(&self, msg: &[u8]) {
        let _ = std::io::stdout().write_all(msg);
        let _ = std::io::stdout().flush();
    }

    fn msg(&self, msg: &[u8]) {
        let _ = std::io::stdout().write_all(msg);
        let _ = std::io::stdout().flush();
    }

    fn msg_dev(&self, _level: c_int, msg: &[u8]) {
        let _ = std::io::stderr().write_all(msg);
        let _ = std::io::stderr().flush();
    }

    fn sys_break(&self, msg: &[u8]) {
        let _ = std::io::stderr().write_all(msg);
        let _ = std::io::stderr().flush();
    }

    fn developer(&self) -> c_int {
        self.developer
    }

    fn root_dir(&self) -> Vec<u8> {
        self.root_dir.clone()
    }

    fn game_folder(&self) -> Option<Vec<u8>> {
        self.game_folder.clone()
    }

    fn sequence_get(
        &self,
        file_name: Option<&[u8]>,
        entry_name: Option<&[u8]>,
    ) -> *mut c_void {
        let entry_b = match entry_name {
            Some(b) => b,
            None => return std::ptr::null_mut(),
        };
        let entry_s = match bytes_str(entry_b) {
            Some(s) => s.to_owned(),
            None => return std::ptr::null_mut(),
        };
        let file_owned = file_name.map(bytes_string);
        let state = lock(&self.seq);
        match state.Sequence_Get(file_owned.as_deref(), &entry_s) {
            // SAFETY: запись живёт в Mutex<SequenceState> до следующего
            // изменения списка (контракт C-указателя Sequence_Get).
            Some(e) => e as *const w2_b057::sequenceEntry_s as *mut c_void,
            None => std::ptr::null_mut(),
        }
    }

    fn sequence_pick_sentence(
        &self,
        group_name: Option<&[u8]>,
        pick_method: c_int,
        picked: *mut c_int,
    ) -> *mut c_void {
        let group_b = match group_name {
            Some(b) => b,
            None => return std::ptr::null_mut(),
        };
        let group_s = match bytes_str(group_b) {
            Some(s) => s.to_owned(),
            None => return std::ptr::null_mut(),
        };
        let state = lock(&self.seq);
        let mut hooks = SeqDefaultHooks;
        let (entry, idx) = state.Sequence_PickSentence(&group_s, pick_method, &mut hooks);
        if !picked.is_null() {
            unsafe { *picked = idx as c_int; }
        }
        match entry {
            Some(e) => e as *const w2_b057::sentenceEntry_s as *mut c_void,
            None => std::ptr::null_mut(),
        }
    }
}

#[cfg(test)]
mod real_engine_tests {
    use super::*;

    #[test]
    fn real_sequence_pick_and_get_delegate() {
        let e = RealCommonEngine::new();
        {
            let mut st = lock(&e.seq);
            st.Sequence_AddSentenceToGroup("grp", "first");
            st.Sequence_AddSentenceToGroup("grp", "second");
            st.entries.push(w2_b057::sequenceEntry_s {
                fileName: "global.seq".to_string(),
                entryName: "entry1".to_string(),
                commands: Vec::new(),
                isGlobal: true,
            });
        }
        // Sequence_Get: запись найдена (file None — любой файл), указатель не NULL.
        let p = e.sequence_get(None, Some(b"entry1"));
        assert!(!p.is_null());
        let ent = unsafe { &*(p as *const w2_b057::sequenceEntry_s) };
        assert_eq!(ent.entryName, "entry1");
        assert!(e.sequence_get(Some(b"nope.seq"), Some(b"entry1")).is_null());
        assert!(e.sequence_get(None, None).is_null());
        // Sequence_PickSentence: нейтральный random_long = min -> первое, picked=0.
        let mut picked: c_int = -9;
        let p2 = e.sequence_pick_sentence(Some(b"grp"), 0, &mut picked);
        assert!(!p2.is_null());
        assert_eq!(picked, 0);
        let sent = unsafe { &*(p2 as *const w2_b057::sentenceEntry_s) };
        assert_eq!(sent.data, "first");
        // отсутствующая группа: NULL, picked сброшен в 0 (W2-B057-семантика).
        let mut picked2: c_int = -9;
        assert!(e
            .sequence_pick_sentence(Some(b"missing"), 0, &mut picked2)
            .is_null());
        assert_eq!(picked2, 0);
    }

    #[test]
    fn real_mem_registry_roundtrip() {
        // mem_free чужого/NULL указателя — no-op без паники и без UB.
        let e = RealCommonEngine::new();
        e.mem_free(std::ptr::null_mut());
        e.mem_free(0x1234usize as *mut c_void);
        assert!(!e.mem_is_allocated_ext(
            std::ptr::null_mut(),
            0x1234usize as *mut c_void
        ));
    }
}
