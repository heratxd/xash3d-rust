//! Порт `xash3d/engine/client/client.h` (945 строк) — состояние клиента:
//! `client_t`, `client_static_t`, `clgame_static_t`, `menu_static_t`, кадры
//! (`frame_t`/`runcmd_t`), предсказание, enum'ы состояния соединения/экрана,
//! draw-структуры, remap/net-request, плюс все `#define`-константы заголовка.
//!
//! Перенесено точно: `#[repr(C)]`, исходные имена/порядок/типы полей,
//! значения констант и enum. Размеры — под 64-битный Linux x86_64 (`union`
//! нет; указатели — 8 байт), как в соседних батчах, сверявших размеры с C.
//!
//! Зависимые типы (только реально referenced; все помечены
//! `integrator: dedup`, интегратору — смержить с определениями из основных
//! батчей):
//! - точные копии по значению: `entity_state_t` (340), `clientdata_t` (476),
//!   `weapon_data_t` (88), `local_state_t` (6448) — `entity_state.h`
//!   (как W1-B011); `usercmd_t` (52), `client_data_t` (32), `SCREENINFO`,
//!   `player_info_t` (600, с `resource_t`/`customization_t` из `custom.h`),
//!   `ref_params_t`, `ref_overview_t`, `event_state_t` (+`event_args_t`),
//!   `lightstyle_t`, `movevars_t` (160), `screenfade_t` (24), `netadr_t` (20),
//!   `sizebuf_t`, `cl_entity_t` (3016, как W1-B004), `GAMEINFO` (980),
//!   `UI_FUNCTIONS` (16 fn-указателей), `render_interface_t`
//!   (версия + 9 fn-указателей), `net_response_t`, `convar_t`;
//! - sized-placeholder'ы (размер C сохранён, поля НЕ зеркалятся, нужен
//!   dedup на полноценные определения): `model_t` (544, W1-B005),
//!   `netchan_t` (641_776, W1-B044), `cldll_func_t` (384 = 48 указателей, W1-B035);
//! - opaque-заглушки только за указателями (0 байт): `mstudiotex_s`,
//!   `mleaf_s`, `mnode_s`, `modelstate_t`, `decallist_t`, `playermove_t`,
//!   `client_textmessage_t`, `ui_globalvars_t`, `file_t`, `channel_t`.
//!
//! Крупные структуры (`client_t` ~3.4 МБ из-за `frames[128]` и precache-массивов,
//! `clgame_static_t` из-за `sprites[256]`, `client_static_t` из-за
//! `netchan_t`+`datagram_buf`) зеркалят поля/порядок полностью, но на стеке
//! их создавать нельзя — только `Box` (для них `Default` — ручной `zeroed`,
//! все поля POD, нулевые биты валидны). В тестах они проверяются только через
//! `size_of`/`offset_of` (+ один `Box`-smoke).
//!
//! Function-указатели: каждый C fn-указатель → `Option<unsafe extern "C" fn(..)>`
//! (nullable в C; `Option` сохраняет размер указателя, отсутствие — `None`).
//! Прототипы функций движка (строки 601–943 оригинала) НЕ портированы —
//! см. NEEDS в `SUMMARY.md`; портирован только inline `CL_EDICT_NUM`
//! (без `Host_Error`, возвращает null — см. [`cl_edict_num`]).
//!
//! Глобалы C (`cl`, `cls`, `clgame`, `menu`, `downloadcount`, указатели
//! `convar_t*`, `g_color_table`) объявлены `extern "C" static` —
//! линковаться будут только в собирающем крейде, где есть определения.
//! Исключение — `CL_UPDATE_BACKUP`: в C это `extern int`,
//! определение в `cl_parse.c` = `SINGLEPLAYER_BACKUP`, поэтому здесь
//! `static mut` со значением по умолчанию (10.12.26 не меняется рантаймом
//! без `CL_GameInit`).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::os::raw::{c_char, c_int, c_uint, c_void};

// =====================================================================
// Базовые типы: xash3d_types.h / mathlib.h / common.h (integrator: dedup)
// =====================================================================

/// integrator: dedup — C: `typedef unsigned char byte;`
pub type byte = u8;
/// integrator: dedup — C: `typedef unsigned short word;` (`const.h`)
pub type word = u16;
/// integrator: dedup — C: `typedef unsigned int uint;`
pub type uint = c_uint;
/// integrator: dedup — C: `typedef float vec_t;`
pub type vec_t = f32;
/// integrator: dedup — C: `typedef vec_t vec3_t[3];`
pub type vec3_t = [vec_t; 3];
/// integrator: dedup — удобный алиас того же layout, что [`vec3_t`].
pub type Vec3 = vec3_t;

/// integrator: dedup — C: `typedef enum { false, true } qboolean;` (4 байта,
/// НЕ `bool`: иначе «поедут» оффсеты во всех структурах).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}
/// C enum variant: `false` (значение 0).
pub const FALSE: qboolean = qboolean::False;
/// C enum variant: `true` (значение 1).
pub const TRUE: qboolean = qboolean::True;

impl From<bool> for qboolean {
    fn from(b: bool) -> Self {
        if b { qboolean::True } else { qboolean::False }
    }
}
impl From<qboolean> for bool {
    fn from(q: qboolean) -> Self {
        q == qboolean::True
    }
}

/// integrator: dedup — C (`common.h`): `#define MAX_STRING 256`
pub const MAX_STRING: usize = 256;
/// integrator: dedup — C: `typedef char string[MAX_STRING];`
pub type string = [c_char; MAX_STRING];
/// integrator: dedup — C (`common.h`): `#define MAX_INFO_STRING 256`
pub const MAX_INFO_STRING: usize = 256;
/// integrator: dedup — C (`common.h`): `#define CS_SIZE 64`
pub const CS_SIZE: usize = 64;
/// integrator: dedup — C (`common.h`): `#define MAX_DECALS 512`
pub const MAX_DECALS: usize = 512;
/// integrator: dedup — C (`common.h`): `#define MAX_MODS 512`
pub const MAX_MODS: usize = 512;
/// integrator: dedup — C (`protocol.h`): `#define MAX_CLIENT_BITS 5`
pub const MAX_CLIENT_BITS: usize = 5;
/// integrator: dedup — C: `#define MAX_CLIENTS (1<<5)` = 32
pub const MAX_CLIENTS: usize = 1 << MAX_CLIENT_BITS;
/// integrator: dedup — C: `#define MAX_EVENT_BITS 10`
pub const MAX_EVENT_BITS: usize = 10;
/// integrator: dedup — C: `#define MAX_EVENTS (1<<10)` = 1024
pub const MAX_EVENTS: usize = 1 << MAX_EVENT_BITS;
/// integrator: dedup — C: `#define MAX_MODEL_BITS 11`
pub const MAX_MODEL_BITS: usize = 11;
/// integrator: dedup — C: `#define MAX_MODELS (1<<11)` = 2048
pub const MAX_MODELS: usize = 1 << MAX_MODEL_BITS;
/// integrator: dedup — C: `#define MAX_SOUND_BITS 11`
pub const MAX_SOUND_BITS: usize = 11;
/// integrator: dedup — C: `#define MAX_SOUNDS (1<<11)` = 2048
pub const MAX_SOUNDS: usize = 1 << MAX_SOUND_BITS;
/// integrator: dedup — C: `#define MAX_LIGHTSTYLES 256`
pub const MAX_LIGHTSTYLES: usize = 256;
/// integrator: dedup — C: `#define MAX_USER_MESSAGES 191`
pub const MAX_USER_MESSAGES: usize = 191;
/// integrator: dedup — C (`netchan.h`): `#define NET_MAX_PAYLOAD 80000`
pub const NET_MAX_PAYLOAD: usize = 80000;
/// integrator: dedup — C: `#define MULTIPLAYER_BACKUP 128`
pub const MULTIPLAYER_BACKUP: usize = 128;
/// integrator: dedup — C: `#define SINGLEPLAYER_BACKUP 16`
pub const SINGLEPLAYER_BACKUP: c_int = 16;
/// integrator: dedup — C (`bspfile.h`): `#define MAX_MAP_HULLS 4`
pub const MAX_MAP_HULLS: usize = 4;
/// integrator: dedup — C (`qfont.h`): `#define NUM_GLYPHS 256`
pub const NUM_GLYPHS: usize = 256;
/// integrator: dedup — C (`com_model.h`): `#define MAX_SCOREBOARDNAME 32`
pub const MAX_SCOREBOARDNAME: usize = 32;
/// integrator: dedup — C (`world.h`): `#define MAX_EVENT_QUEUE 64`
pub const MAX_EVENT_QUEUE: usize = 64;
/// integrator: dedup — C (`pm_info.h`): `#define MAX_PHYSINFO_STRING 256`
pub const MAX_PHYSINFO_STRING: usize = 256;

/// integrator: dedup — C: `typedef int HSPRITE;` (`cdll_int.h`)
pub type HSPRITE = c_int;
/// integrator: dedup — C: `typedef int HIMAGE;` (`menu_int.h`)
pub type HIMAGE = c_int;
/// integrator: dedup — C: `typedef int sound_t;` (`xash3d_types.h`)
pub type sound_t = c_int;
/// integrator: dedup — C: `typedef byte rgba_t[4];`
pub type rgba_t = [byte; 4];
/// integrator: dedup — C: `typedef byte rgb_t[3];`
pub type rgb_t = [byte; 3];

/// integrator: dedup — C (`const.h`): `typedef struct { byte r, g, b; } color24;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct color24 {
    pub r: byte,
    pub g: byte,
    pub b: byte,
}
/// integrator: dedup — C: `typedef struct { unsigned r, g, b, a; } colorVec;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct colorVec {
    pub r: c_uint,
    pub g: c_uint,
    pub b: c_uint,
    pub a: c_uint,
}
/// integrator: dedup — C (`wrect.h`): `typedef struct wrect_s { int left, top, right, bottom; } wrect_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct wrect_t {
    pub left: c_int,
    pub top: c_int,
    pub right: c_int,
    pub bottom: c_int,
}
/// integrator: dedup — C-тег `struct wrect_s`.
pub type wrect_s = wrect_t;

// =====================================================================
// Opaque / sized placeholder'ы (integrator: dedup, см. модуль-док)
// =====================================================================

macro_rules! opaque {
    ($name:ident) => {
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}
macro_rules! sized_opaque {
    ($name:ident, $size:expr) => {
        #[repr(C, align(8))]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub struct $name {
            pub _private: [u8; $size],
        }
        impl Default for $name {
            fn default() -> Self {
                // SAFETY: `[u8; $size]` — нулевые биты валидны.
                unsafe { core::mem::zeroed() }
            }
        }
    };
}

/// opaque (только за указателем) — `struct mstudiotex_s` (`studio.h`).
opaque!(mstudiotex_s);
/// opaque — `struct mleaf_s`.
opaque!(mleaf_s);
/// opaque — `struct mnode_s`.
opaque!(mnode_s);
/// opaque — `modelstate_t` (нужен только в сигнатуре `render_interface_t`).
opaque!(modelstate_t);
/// opaque — `decallist_t` (нужен только в сигнатуре `render_interface_t`).
opaque!(decallist_t);
/// opaque — `struct playermove_s` / `playermove_t` (`pmmove` в `clgame_static_t`).
opaque!(playermove_s);
/// C-тег: `typedef struct playermove_s playermove_t;`
pub type playermove_t = playermove_s;
/// opaque — `client_textmessage_t` (`titles` в `clgame_static_t`).
opaque!(client_textmessage_s);
/// C: `typedef struct client_textmessage_s client_textmessage_t;`
pub type client_textmessage_t = client_textmessage_s;
/// opaque — `ui_globalvars_t` (`globals` в `menu_static_t`).
opaque!(ui_globalvars_s);
/// C: `typedef struct ui_globalvars_s ui_globalvars_t;`
pub type ui_globalvars_t = ui_globalvars_s;
/// opaque — `file_t` (`demofile`/`demoheader` в `client_static_t`).
opaque!(file_s);
/// C: `typedef struct file_s file_t;`
pub type file_t = file_s;
/// opaque — `struct channel_s` (`typedef struct channel_s channel_t;`, client.h:799).
opaque!(channel_s);
/// C: `channel_t`
pub type channel_t = channel_s;

/// sized-placeholder (64-бит, 544 байта): полное определение `model_s`/`model_t`
/// — `com_model.h`, батч W1-B005. integrator: dedup — заменить этим типом.
sized_opaque!(model_s, 544);
/// C: `typedef struct model_s model_t;`
pub type model_t = model_s;
/// sized-placeholder (64-бит, 641_776 байт): `netchan_s`/`netchan_t` — `netchan.h`,
/// батч W1-B044. integrator: dedup.
sized_opaque!(netchan_s, 641_776);
/// C: `typedef struct netchan_s netchan_t;`
pub type netchan_t = netchan_s;
/// sized-placeholder (64-бит, 384 байта = 48 fn-указателей): `cldll_func_s`,
/// батч W1-B035. integrator: dedup (там точные fn-типы).
sized_opaque!(cldll_func_s, 384);
/// C: `typedef struct cldll_func_s cldll_func_t;`
pub type cldll_func_t = cldll_func_s;

// =====================================================================
// Dep: entity_state.h / weaponinfo.h / usercmd.h (integrator: dedup)
// =====================================================================

/// C (`entity_state.h`): `#define ENTITY_NORMAL (1<<0)`
pub const ENTITY_NORMAL: c_int = 1 << 0;
/// C: `#define ENTITY_BEAM (1<<1)`
pub const ENTITY_BEAM: c_int = 1 << 1;

/// integrator: dedup — C: `struct entity_state_s` целиком (340 байт, W1-B011).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct entity_state_s {
    pub entityType: c_int,
    pub number: c_int,
    pub msg_time: f32,
    pub messagenum: c_int,
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub modelindex: c_int,
    pub sequence: c_int,
    pub frame: f32,
    pub colormap: c_int,
    pub skin: i16,
    pub solid: i16,
    pub effects: c_int,
    pub scale: f32,
    pub eflags: byte,
    pub rendermode: c_int,
    pub renderamt: c_int,
    pub rendercolor: color24,
    pub renderfx: c_int,
    pub movetype: c_int,
    pub animtime: f32,
    pub framerate: f32,
    pub body: c_int,
    pub controller: [byte; 4],
    pub blending: [byte; 4],
    pub velocity: vec3_t,
    pub mins: vec3_t,
    pub maxs: vec3_t,
    pub aiment: c_int,
    pub owner: c_int,
    pub friction: f32,
    pub gravity: f32,
    pub team: c_int,
    pub playerclass: c_int,
    pub health: c_int,
    pub spectator: qboolean,
    pub weaponmodel: c_int,
    pub gaitsequence: c_int,
    pub basevelocity: vec3_t,
    pub usehull: c_int,
    pub oldbuttons: c_int,
    pub onground: c_int,
    pub iStepLeft: c_int,
    pub flFallVelocity: f32,
    pub fov: f32,
    pub weaponanim: c_int,
    pub startpos: vec3_t,
    pub endpos: vec3_t,
    pub impacttime: f32,
    pub starttime: f32,
    pub iuser1: c_int,
    pub iuser2: c_int,
    pub iuser3: c_int,
    pub iuser4: c_int,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: vec3_t,
    pub vuser2: vec3_t,
    pub vuser3: vec3_t,
    pub vuser4: vec3_t,
}
/// C: `typedef struct entity_state_s entity_state_t;`
pub type entity_state_t = entity_state_s;

/// integrator: dedup — C: `struct clientdata_s` / `clientdata_t` (476 байт).
/// ВНИМАНИЕ: не путать с `client_data_t` из `cdll_int.h` (32 байта, ниже).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct clientdata_s {
    pub origin: vec3_t,
    pub velocity: vec3_t,
    pub viewmodel: c_int,
    pub punchangle: vec3_t,
    pub flags: c_int,
    pub waterlevel: c_int,
    pub watertype: c_int,
    pub view_ofs: vec3_t,
    pub health: f32,
    pub bInDuck: c_int,
    pub weapons: c_int,
    pub flTimeStepSound: c_int,
    pub flDuckTime: c_int,
    pub flSwimTime: c_int,
    pub waterjumptime: c_int,
    pub maxspeed: f32,
    pub fov: f32,
    pub weaponanim: c_int,
    pub m_iId: c_int,
    pub ammo_shells: c_int,
    pub ammo_nails: c_int,
    pub ammo_cells: c_int,
    pub ammo_rockets: c_int,
    pub m_flNextAttack: f32,
    pub tfstate: c_int,
    pub pushmsec: c_int,
    pub deadflag: c_int,
    pub physinfo: [c_char; MAX_PHYSINFO_STRING],
    pub iuser1: c_int,
    pub iuser2: c_int,
    pub iuser3: c_int,
    pub iuser4: c_int,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: vec3_t,
    pub vuser2: vec3_t,
    pub vuser3: vec3_t,
    pub vuser4: vec3_t,
}

impl Default for clientdata_s {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}
/// C: `typedef struct clientdata_s clientdata_t;`
pub type clientdata_t = clientdata_s;

/// integrator: dedup — C (`weaponinfo.h`): `struct weapon_data_s` (88 байт).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct weapon_data_s {
    pub m_iId: c_int,
    pub m_iClip: c_int,
    pub m_flNextPrimaryAttack: f32,
    pub m_flNextSecondaryAttack: f32,
    pub m_flTimeWeaponIdle: f32,
    pub m_fInReload: c_int,
    pub m_fInSpecialReload: c_int,
    pub m_flNextReload: f32,
    pub m_flPumpTime: f32,
    pub m_fReloadTime: f32,
    pub m_fAimedDamage: f32,
    pub m_fNextAimBonus: f32,
    pub m_fInZoom: c_int,
    pub m_iWeaponState: c_int,
    pub iuser1: c_int,
    pub iuser2: c_int,
    pub iuser3: c_int,
    pub iuser4: c_int,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
}
/// C: `typedef struct weapon_data_s weapon_data_t;`
pub type weapon_data_t = weapon_data_s;

/// integrator: dedup — C: `struct local_state_s` (6448 байт):
/// `entity_state_t + clientdata_t + weapon_data_t[64]`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct local_state_s {
    pub playerstate: entity_state_t,
    pub client: clientdata_t,
    pub weapondata: [weapon_data_t; 64],
}

impl Default for local_state_s {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}
/// C: `typedef struct local_state_s local_state_t;`
pub type local_state_t = local_state_s;

/// integrator: dedup — C (`usercmd.h`): `struct usercmd_s` (52 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct usercmd_s {
    pub lerp_msec: i16,
    pub msec: byte,
    pub viewangles: vec3_t,
    pub forwardmove: f32,
    pub sidemove: f32,
    pub upmove: f32,
    pub lightlevel: byte,
    pub buttons: u16,
    pub impulse: byte,
    pub weaponselect: byte,
    pub impact_index: c_int,
    pub impact_position: vec3_t,
}
/// C: `typedef struct usercmd_s usercmd_t;`
pub type usercmd_t = usercmd_s;

// =====================================================================
// Dep: cdll_int.h / ref_params.h / pm_movevars.h / screenfade.h (dedup)
// =====================================================================

/// integrator: dedup — C (`cdll_int.h`): `struct client_data_s` (32 байта).
/// НЕ `clientdata_t` выше: здесь `data` в `client_t`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct client_data_s {
    pub origin: vec3_t,
    pub viewangles: vec3_t,
    pub iWeaponBits: c_int,
    pub fov: f32,
}
/// C: `typedef struct client_data_s client_data_t;`
pub type client_data_t = client_data_s;

/// integrator: dedup — C (`cdll_int.h`): `struct SCREENINFO_s` (532 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SCREENINFO_s {
    pub iSize: c_int,
    pub iWidth: c_int,
    pub iHeight: c_int,
    pub iFlags: c_int,
    pub iCharHeight: c_int,
    pub charWidths: [i16; 256],
}

impl Default for SCREENINFO_s {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}
/// C: `typedef struct SCREENINFO_s SCREENINFO;`
pub type SCREENINFO = SCREENINFO_s;

/// integrator: dedup — C (`ref_params.h`): `struct ref_params_s` (248 байт, 64-бит).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ref_params_s {
    pub vieworg: vec3_t,
    pub viewangles: vec3_t,
    pub forward: vec3_t,
    pub right: vec3_t,
    pub up: vec3_t,
    pub frametime: f32,
    pub time: f32,
    pub intermission: c_int,
    pub paused: c_int,
    pub spectator: c_int,
    pub onground: c_int,
    pub waterlevel: c_int,
    pub simvel: vec3_t,
    pub simorg: vec3_t,
    pub viewheight: vec3_t,
    pub idealpitch: f32,
    pub cl_viewangles: vec3_t,
    pub health: c_int,
    pub crosshairangle: vec3_t,
    pub viewsize: f32,
    pub punchangle: vec3_t,
    pub maxclients: c_int,
    pub viewentity: c_int,
    pub playernum: c_int,
    pub max_entities: c_int,
    pub demoplayback: c_int,
    pub hardware: c_int,
    pub smoothing: c_int,
    pub cmd: *mut usercmd_s,
    pub movevars: *mut movevars_s,
    pub viewport: [c_int; 4],
    pub nextView: c_int,
    pub onlyClientDraw: c_int,
    pub fov_x: f32,
    pub fov_y: f32,
}
/// C: `typedef struct ref_params_s ref_params_t;`
pub type ref_params_t = ref_params_s;

/// integrator: dedup — C (`ref_params.h`): `struct ref_overview_s` (44 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ref_overview_s {
    pub origin: vec3_t,
    pub rotated: qboolean,
    pub xLeft: f32,
    pub xRight: f32,
    pub xTop: f32,
    pub xBottom: f32,
    pub zFar: f32,
    pub zNear: f32,
    pub flZoom: f32,
}
/// C: `typedef struct ref_overview_s ref_overview_t;`
pub type ref_overview_t = ref_overview_s;

/// integrator: dedup — C (`pm_movevars.h`): `struct movevars_s` (160 байт).
/// Полный список полей — в pm_movevars.h; здесь зеркально, для `movevars_t`
/// в `clgame_static_t` и указателя в `ref_params_t`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct movevars_s {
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
    pub footsteps: qboolean,
    pub skyName: [c_char; 32],
    pub rollangle: f32,
    pub rollspeed: f32,
    pub skycolor_r: f32,
    pub skycolor_g: f32,
    pub skycolor_b: f32,
    pub skyvec_x: f32,
    pub skyvec_y: f32,
    pub skyvec_z: f32,
    pub features: c_int,
    pub fog_settings: c_int,
    pub wateralpha: f32,
    pub skydir_x: f32,
    pub skydir_y: f32,
    pub skydir_z: f32,
    pub skyangle: f32,
}
/// C: `typedef struct movevars_s movevars_t;`
pub type movevars_t = movevars_s;

/// integrator: dedup — C (`screenfade.h`): `struct screenfade_s` (24 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct screenfade_s {
    pub fadeSpeed: f32,
    pub fadeEnd: f32,
    pub fadeTotalEnd: f32,
    pub fadeReset: f32,
    pub fader: byte,
    pub fadeg: byte,
    pub fadeb: byte,
    pub fadealpha: byte,
    pub fadeFlags: c_int,
}
/// C: `typedef struct screenfade_s screenfade_t;`
pub type screenfade_t = screenfade_s;

// =====================================================================
// Dep: custom.h (resource_t/customization_t) + com_model.h player_info_t
// =====================================================================

/// integrator: dedup — C (`custom.h`): `resourcetype_t`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum resourcetype_t {
    #[default]
    t_sound = 0,
    t_skin = 1,
    t_model = 2,
    t_decal = 3,
    t_generic = 4,
    t_eventscript = 5,
    /// C: `t_world` — фейковый тип мира, на деле `t_model`.
    t_world = 6,
}

/// integrator: dedup — C (`custom.h`): `struct resource_s` (144 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct resource_s {
    pub szFileName: [c_char; 64],
    pub r#type: resourcetype_t,
    pub nIndex: c_int,
    pub nDownloadSize: c_int,
    pub ucFlags: byte,
    pub rgucMD5_hash: [byte; 16],
    pub playernum: byte,
    pub rguc_reserved: [byte; 32],
    pub pNext: *mut resource_s,
    pub pPrev: *mut resource_s,
}

impl Default for resource_s {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}
/// C: `typedef struct resource_s resource_t;`
pub type resource_t = resource_s;

/// integrator: dedup — C (`custom.h`): `struct customization_s` (192 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct customization_s {
    pub bInUse: qboolean,
    pub resource: resource_t,
    pub bTranslated: qboolean,
    pub nUserData1: c_int,
    pub nUserData2: c_int,
    pub pInfo: *mut c_void,
    pub pBuffer: *mut c_void,
    pub pNext: *mut customization_s,
}
/// C: `typedef struct customization_s customization_t;`
pub type customization_t = customization_s;

/// integrator: dedup — C (`com_model.h`): `struct player_info_s` (600 байт).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct player_info_s {
    pub userid: c_int,
    pub userinfo: [c_char; MAX_INFO_STRING],
    pub name: [c_char; MAX_SCOREBOARDNAME],
    pub spectator: c_int,
    pub ping: c_int,
    pub packet_loss: c_int,
    pub model: [c_char; 64],
    pub topcolor: c_int,
    pub bottomcolor: c_int,
    pub renderframe: c_int,
    pub gaitsequence: c_int,
    pub gaitframe: f32,
    pub gaityaw: f32,
    pub prevgaitorigin: vec3_t,
    pub customdata: customization_t,
}

impl Default for player_info_s {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}
/// C: `typedef struct player_info_s player_info_t;`
pub type player_info_t = player_info_s;

// =====================================================================
// Dep: event_args.h / world.h (event_info_t, event_state_t) + lightstyle.h
// =====================================================================

/// integrator: dedup — C (`event_args.h`): `struct event_args_s` (72 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct event_args_s {
    pub flags: c_int,
    pub entindex: c_int,
    pub origin: [f32; 3],
    pub angles: [f32; 3],
    pub velocity: [f32; 3],
    pub ducking: c_int,
    pub fparam1: f32,
    pub fparam2: f32,
    pub iparam1: c_int,
    pub iparam2: c_int,
    pub bparam1: c_int,
    pub bparam2: c_int,
}
/// C: `typedef struct event_args_s event_args_t;`
pub type event_args_t = event_args_s;

/// integrator: dedup — C (`world.h`): `struct event_info_s` (88 байт).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct event_info_s {
    pub index: word,
    pub packet_index: i16,
    pub entity_index: i16,
    pub fire_time: f32,
    pub args: event_args_t,
    pub flags: c_int,
}
/// C: `typedef struct event_info_s event_info_t;`
pub type event_info_t = event_info_s;

/// integrator: dedup — C (`world.h`): `struct event_state_s` = `ei[64]` (5632 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct event_state_s {
    pub ei: [event_info_t; MAX_EVENT_QUEUE],
}

impl Default for event_state_s {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}
/// C: `typedef struct event_state_s event_state_t;`
pub type event_state_t = event_state_s;

/// integrator: dedup — C (`lightstyle.h`): анонимная структура `lightstyle_t` (1296 байт).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct lightstyle_t {
    pub pattern: [c_char; 256],
    pub map: [f32; 256],
    pub length: c_int,
    pub value: f32,
    pub interp: qboolean,
    pub time: f32,
}

impl Default for lightstyle_t {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}

// =====================================================================
// Dep: cl_entity.h целиком (нужен по значению: viewent/playermodel)
// =====================================================================

/// integrator: dedup — C (`cl_entity.h`): `struct efrag_s` (32 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct efrag_s {
    pub leaf: *mut mleaf_s,
    pub leafnext: *mut efrag_s,
    pub entity: *mut cl_entity_s,
    pub entnext: *mut efrag_s,
}
/// C: `typedef struct efrag_s efrag_t;`
pub type efrag_t = efrag_s;

/// integrator: dedup — C: `mouth_t` (8 байт).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct mouth_t {
    pub mouthopen: byte,
    pub sndcount: byte,
    pub sndavg: c_int,
}
/// integrator: dedup — C: `latchedvars_t`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct latchedvars_t {
    pub prevanimtime: f32,
    pub sequencetime: f32,
    pub prevseqblending: [byte; 2],
    pub prevorigin: vec3_t,
    pub prevangles: vec3_t,
    pub prevsequence: c_int,
    pub prevframe: f32,
    pub prevcontroller: [byte; 4],
    pub prevblending: [byte; 2],
}
/// integrator: dedup — C: `position_history_t` (28 байт).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct position_history_t {
    pub animtime: f32,
    pub origin: vec3_t,
    pub angles: vec3_t,
}
/// integrator: dedup — C (`cl_entity.h`): `#define HISTORY_MAX 64`
pub const HISTORY_MAX: usize = 64;
/// integrator: dedup — C: `#define HISTORY_MASK (HISTORY_MAX - 1)`
pub const HISTORY_MASK: usize = HISTORY_MAX - 1;

/// integrator: dedup — C (`cl_entity.h`): `struct cl_entity_s` целиком (3016 байт).
/// Полное определение — W1-B004; здесь зеркально то же (нужно по значению
/// в `clgame_static_t.viewent` и `menu_static_t.playermodel`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct cl_entity_s {
    pub index: c_int,
    pub player: qboolean,
    pub baseline: entity_state_t,
    pub prevstate: entity_state_t,
    pub curstate: entity_state_t,
    pub current_position: c_int,
    pub ph: [position_history_t; HISTORY_MAX],
    pub mouth: mouth_t,
    pub latched: latchedvars_t,
    pub lastmove: f32,
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub attachment: [vec3_t; 4],
    pub trivial_accept: c_int,
    pub model: *mut model_s,
    pub efrag: *mut efrag_s,
    pub topnode: *mut mnode_s,
    pub syncbase: f32,
    pub visframe: c_int,
    pub cvFloorColor: colorVec,
}
/// C: `typedef struct cl_entity_s cl_entity_t;`
pub type cl_entity_t = cl_entity_s;

impl Default for cl_entity_s {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (указатели — null).
        unsafe { core::mem::zeroed() }
    }
}

// =====================================================================
// Dep: netadr.h / net_buffer.h / net_api.h (integrator: dedup)
// =====================================================================

/// integrator: dedup — C (`netadr.h`): `netadrtype_t`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum netadrtype_t {
    #[default]
    NA_UNUSED = 0,
    NA_LOOPBACK = 1,
    NA_BROADCAST = 2,
    NA_IP = 3,
    NA_IPX = 4,
    NA_BROADCAST_IPX = 5,
}
/// integrator: dedup — C: `struct netadr_s` (20 байт).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct netadr_s {
    pub r#type: netadrtype_t,
    pub ip: [byte; 4],
    pub ipx: [byte; 10],
    pub port: u16,
}
/// C: `typedef struct netadr_s netadr_t;`
pub type netadr_t = netadr_s;

/// integrator: dedup — C (`net_buffer.h`): `struct sizebuf_s` (32 байта).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct sizebuf_s {
    pub bOverflow: qboolean,
    pub pDebugName: *const c_char,
    pub pData: *mut byte,
    pub iCurBit: c_int,
    pub nDataBits: c_int,
}
/// C: `typedef struct sizebuf_s sizebuf_t;`
pub type sizebuf_t = sizebuf_s;

/// integrator: dedup — C (`net_api.h`): `struct net_response_s`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct net_response_s {
    pub error: c_int,
    pub context: c_int,
    pub r#type: c_int,
    pub remote_address: netadr_t,
    pub ping: f64,
    pub response: *mut c_void,
}
/// C: `typedef struct net_response_s net_response_t;`
pub type net_response_t = net_response_s;

/// integrator: dedup — C: `typedef void (*net_api_response_func_t)( struct net_response_s *response );`
///
/// SAFETY: вызывающий гарантирует живой `net_response_s` на время вызова.
pub type net_api_response_func_t = unsafe extern "C" fn(*mut net_response_s);

// =====================================================================
// Dep: gameinfo.h GAMEINFO + menu_int.h UI_FUNCTIONS + render_api.h
//      render_interface_t + convar_t (integrator: dedup)
// =====================================================================

/// integrator: dedup — C (`gameinfo.h`): `typedef struct { ... } GAMEINFO;` (980 байт).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GAMEINFO {
    pub gamefolder: [c_char; 64],
    pub startmap: [c_char; 64],
    pub trainmap: [c_char; 64],
    pub title: [c_char; 64],
    pub version: [c_char; 14],
    pub flags: i16,
    pub game_url: [c_char; 256],
    pub update_url: [c_char; 256],
    pub r#type: [c_char; 64],
    pub date: [c_char; 64],
    pub size: [c_char; 64],
    pub gamemode: c_int,
}
impl Default for GAMEINFO {
    fn default() -> Self {
        // SAFETY: все поля — POD-массивы/числа, нулевые биты валидны.
        unsafe { core::mem::zeroed() }
    }
}

/// integrator: dedup — C (`menu_int.h`): анонимная `UI_FUNCTIONS` (16 fn-указателей, 128 байт).
///
/// SAFETY: каждое поле — nullable C-колбэк; вызывать только `Some(..)` и
/// соблюдать контракты указателей из C (строки — NUL-терминированы).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UI_FUNCTIONS {
    pub pfnVidInit: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnInit: Option<unsafe extern "C" fn()>,
    pub pfnShutdown: Option<unsafe extern "C" fn()>,
    pub pfnRedraw: Option<unsafe extern "C" fn(f32)>,
    pub pfnKeyEvent: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub pfnMouseMove: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub pfnSetActiveMenu: Option<unsafe extern "C" fn(c_int)>,
    pub pfnAddServerToList: Option<unsafe extern "C" fn(netadr_t, *const c_char)>,
    pub pfnGetCursorPos: Option<unsafe extern "C" fn(*mut c_int, *mut c_int)>,
    pub pfnSetCursorPos: Option<unsafe extern "C" fn(c_int, c_int)>,
    pub pfnShowCursor: Option<unsafe extern "C" fn(c_int)>,
    pub pfnCharEvent: Option<unsafe extern "C" fn(c_int)>,
    pub pfnMouseInRect: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnIsVisible: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnCreditsActive: Option<unsafe extern "C" fn() -> c_int>,
    pub pfnFinalCredits: Option<unsafe extern "C" fn()>,
}

/// integrator: dedup — C (`render_api.h`): `struct render_interface_s`
/// (версия + 9 fn-указателей, 80 байт).
///
/// SAFETY: поля — nullable C-колбэки; вызывать только `Some(..)`,
/// указатели (`ref_params_s` и др.) — валидны на время вызова.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct render_interface_s {
    pub version: c_int,
    pub GL_RenderFrame: Option<unsafe extern "C" fn(*const ref_params_s, qboolean) -> c_int>,
    pub GL_BuildLightmaps: Option<unsafe extern "C" fn()>,
    pub GL_OrthoBounds: Option<unsafe extern "C" fn(*const f32, *const f32)>,
    pub R_StudioDecalShoot: Option<
        unsafe extern "C" fn(c_int, *mut cl_entity_s, *const f32, *const f32, c_int, *mut modelstate_t),
    >,
    pub R_CreateStudioDecalList: Option<unsafe extern "C" fn(*mut decallist_t, c_int, qboolean) -> c_int>,
    pub R_ClearStudioDecals: Option<unsafe extern "C" fn()>,
    pub R_SpeedsMessage: Option<unsafe extern "C" fn(*mut c_char, usize) -> qboolean>,
    pub R_DrawCubemapView: Option<unsafe extern "C" fn(*const f32, *const f32, c_int) -> qboolean>,
    pub Mod_ProcessUserData: Option<unsafe extern "C" fn(*mut model_s, qboolean, *const byte)>,
}
/// C: `typedef struct render_interface_s render_interface_t;`
pub type render_interface_t = render_interface_s;

/// integrator: dedup — C (`common.h`): минимальная `convar_t` (32 байта,
/// как `cvar_t` в W2-B005). Указатели `convar_t*` в этом заголовке — ниже,
/// в `extern`-блоке глобалов.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct convar_s {
    pub name: *mut c_char,
    pub string: *mut c_char,
    pub flags: c_int,
    pub value: f32,
    pub next: *mut convar_s,
}
/// C: `typedef struct convar_s convar_t;` (имя из `client.h`).
pub type convar_t = convar_s;
/// Удобный алиас того же типа.
pub type cvar_t = convar_s;

/// `keydest` из `common.h` — integrator: dedup (тип поля `key_dest`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum keydest_t {
    #[default]
    key_console = 0,
    key_game = 1,
    key_menu = 2,
    key_message = 3,
}

// =====================================================================
// client.h — собственные константы
// =====================================================================

/// C: `#define MAX_DEMOS 32`
pub const MAX_DEMOS: usize = 32;
/// C: `#define MAX_MOVIES 8`
pub const MAX_MOVIES: usize = 8;
/// C: `#define MAX_CDTRACKS 32`
pub const MAX_CDTRACKS: usize = 32;
/// C: `#define MAX_IMAGES 256` // SpriteTextures
pub const MAX_IMAGES: usize = 256;
/// C: `#define MAX_EFRAGS 4096`
pub const MAX_EFRAGS: usize = 4096;
/// C: `#define MAX_REQUESTS 32`
pub const MAX_REQUESTS: usize = 32;

/// C: `VID_SCREENSHOT 0`
pub const VID_SCREENSHOT: c_int = 0;
/// C: `VID_LEVELSHOT 1`
pub const VID_LEVELSHOT: c_int = 1;
/// C: `VID_MINISHOT 2`
pub const VID_MINISHOT: c_int = 2;
/// C: `VID_MAPSHOT 3` // special case for overview layer
pub const VID_MAPSHOT: c_int = 3;
/// C: `VID_SNAPSHOT 4` // save screenshot into root dir and no gamma correction
pub const VID_SNAPSHOT: c_int = 4;

/// C: `#define CMD_BACKUP MULTIPLAYER_BACKUP`
pub const CMD_BACKUP: usize = MULTIPLAYER_BACKUP;
/// C: `#define CMD_MASK (CMD_BACKUP - 1)`
pub const CMD_MASK: usize = CMD_BACKUP - 1;

/// C: `extern int CL_UPDATE_BACKUP;` — определение в `cl_parse.c`
/// (`= SINGLEPLAYER_BACKUP`), пересчитывается в `CL_GameInit`
/// (`cl.maxclients == 1 ? 16 : 128`, `cl_game.c:1128`).
pub static mut CL_UPDATE_BACKUP: c_int = SINGLEPLAYER_BACKUP;

/// C: `#define CL_UPDATE_MASK (CL_UPDATE_BACKUP - 1)` — рантайм-выражение
/// над мутабельным глобалом, поэтому не `const`, а функция. Чтение
/// `static mut` — `unsafe`-блок вызывающего (edition 2021).
///
/// # Safety
/// Вызывающий обязан синхронизировать доступ к [`CL_UPDATE_BACKUP`]
/// (в C это делается однопоточно при инициализации игры).
#[inline]
pub unsafe fn cl_update_mask() -> c_int {
    CL_UPDATE_BACKUP - 1
}

/// C: `#define INVALID_HANDLE 0xFFFF` // for XashXT cache system
pub const INVALID_HANDLE: u16 = 0xFFFF;

// =====================================================================
// client.h — netbandwidthgraph_t / frame_t / runcmd_t / predicted
// =====================================================================

/// C: `typedef struct netbandwithgraph_s { ... } netbandwidthgraph_t;`
/// (тег в оригинале пишется без второй `d` — сохранён как есть).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct netbandwithgraph_s {
    pub client: u16,
    pub players: u16,
    pub entities: u16,
    pub tentities: u16,
    pub sound: u16,
    pub event: u16,
    pub usr: u16,
    pub msgbytes: u16,
}
/// C: `typedef struct netbandwithgraph_s {...} netbandwidthgraph_t;`
pub type netbandwidthgraph_t = netbandwithgraph_s;
/// Удобный алиас с «правильным» написанием.
pub type netbandwidth_graph_t = netbandwithgraph_s;

/// C: `typedef struct frame_s { ... } frame_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct frame_s {
    pub receivedtime: f64,
    pub latency: f64,
    pub time: f64,
    pub client: clientdata_t,
    pub playerstate: [entity_state_t; MAX_CLIENTS],
    pub weapondata: [weapon_data_t; 64],
    pub num_entities: c_int,
    pub first_entity: c_int,
    pub valid: qboolean,
    pub graphdata: netbandwidthgraph_t,
}

impl Default for frame_s {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}
/// C: `typedef struct frame_s {...} frame_t;`
pub type frame_t = frame_s;

/// C: `typedef struct runcmd_s { ... } runcmd_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct runcmd_s {
    pub senttime: f64,
    pub receivedtime: f64,
    pub frame_lerp: f32,
    pub cmd: usercmd_t,
    pub processedfuncs: qboolean,
    pub heldback: qboolean,
    pub sendsize: c_int,
}
/// C: `typedef struct runcmd_s {...} runcmd_t;`
pub type runcmd_t = runcmd_s;

/// C: `typedef struct { ... } cl_predicted_data_t;` // data we got from prediction system
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct cl_predicted_data_t {
    pub origin: vec3_t,
    pub viewofs: vec3_t,
    pub velocity: vec3_t,
    pub punchangle: vec3_t,
    pub origins: [vec3_t; CMD_BACKUP],
    pub error: vec3_t,
    pub lastorigin: vec3_t,
    pub correction_time: f64,
    pub viewmodel: c_int,
    pub onground: c_int,
    pub waterlevel: c_int,
    pub usehull: c_int,
    pub moving: c_int,
    pub lastground: c_int,
}

impl Default for cl_predicted_data_t {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}

// =====================================================================
// client.h — client_t (поля 1-в-1; НЕ создавать на стеке, только Box)
// =====================================================================

/// C: анонимная структура `client_t` — «the client_t structure is wiped
/// completely at every server map change».
/// Поля/порядок — точно как в оригинале. Массивы моделей/сущностей здесь —
/// только указатели (`world`/`worldmodel`/`playermodels[32]`), precache —
/// char-массивы; `frames[128]`/`predict[128]` — по значению (точные dep-типы).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct client_t {
    pub timeoutcount: c_int,
    pub servercount: c_int,
    pub validsequence: c_int,
    pub parsecount: c_int,
    pub parsecountmod: c_int,
    pub video_prepped: qboolean,
    pub audio_prepped: qboolean,
    pub force_refdef: qboolean,
    pub delta_sequence: c_int,
    pub mtime: [f64; 2],
    pub last_command_ack: c_int,
    pub last_incoming_sequence: c_int,
    pub force_send_usercmd: qboolean,
    pub thirdperson: qboolean,
    pub background: qboolean,
    pub checksum: uint,
    pub data: client_data_t,
    pub frame: frame_t,
    pub frames: [frame_t; MULTIPLAYER_BACKUP],
    pub commands: [runcmd_t; MULTIPLAYER_BACKUP],
    pub predict: [local_state_t; MULTIPLAYER_BACKUP],
    pub time: f64,
    pub oldtime: f64,
    pub lerpFrac: f32,
    pub lerpBack: f32,
    pub refdef: ref_params_t,
    pub serverinfo: [c_char; MAX_INFO_STRING],
    pub players: [player_info_t; MAX_CLIENTS],
    pub events: event_state_t,
    pub predicted: cl_predicted_data_t,
    pub playernum: c_int,
    pub maxclients: c_int,
    pub movemessages: c_int,
    pub num_custombeams: c_int,
    pub model_precache: [[c_char; CS_SIZE]; MAX_MODELS],
    pub sound_precache: [[c_char; CS_SIZE]; MAX_SOUNDS],
    pub event_precache: [[c_char; CS_SIZE]; MAX_EVENTS],
    pub lightstyles: [lightstyle_t; MAX_LIGHTSTYLES],
    pub sound_index: [c_int; MAX_SOUNDS],
    pub decal_index: [c_int; MAX_DECALS],
    pub world: *mut cl_entity_t,
    pub worldmodel: *mut model_t,
    pub weaponstarttime: f32,
    pub weaponseq: c_int,
    pub scr_fov: c_int,
    pub playermodels: [*mut model_t; 32],
    pub lostpackets: c_int,
}

impl Default for client_t {
    fn default() -> Self {
        // SAFETY: все поля — POD (числа, массивы, указатели, enum с
        // вариантом 0); нулевые биты валидны везде. Экземпляр — ~3.4 МБ:
        // создавать только через `Box::<client_t>::default()`.
        unsafe { core::mem::zeroed() }
    }
}

// =====================================================================
// client.h — enum'ы connstate_t / scrshot_t / scrstate_t
// =====================================================================

/// C: `typedef enum { ... } connstate_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum connstate_t {
    #[default]
    ca_uninitialized = 0,
    ca_disconnected = 1,
    ca_connecting = 2,
    ca_connected = 3,
    ca_active = 4,
    ca_cinematic = 5,
}

/// C: `typedef enum { ... } scrshot_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum scrshot_t {
    #[default]
    scrshot_inactive = 0,
    scrshot_normal = 1,
    scrshot_snapshot = 2,
    scrshot_plaque = 3,
    scrshot_savegame = 4,
    scrshot_demoshot = 5,
    scrshot_envshot = 6,
    scrshot_skyshot = 7,
    scrshot_mapshot = 8,
}

/// C: `typedef enum { CL_LOADING = 1, ... } scrstate_t;`
/// ВНИМАНИЕ: в C нет варианта 0 — `Default` здесь `CL_LOADING` (1).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum scrstate_t {
    CL_LOADING = 1,
    CL_ACTIVE = 2,
    CL_PAUSED = 3,
    CL_CHANGELEVEL = 4,
}
impl Default for scrstate_t {
    fn default() -> Self {
        scrstate_t::CL_LOADING
    }
}

// =====================================================================
// client.h — cl_user_message_t / cl_user_event_t / pfnEventHook
// =====================================================================

/// C: `typedef int (*pfnUserMsgHook)( const char *pszName, int iSize, void *pbuf );`
/// (из `cdll_int.h`, integrator: dedup).
///
/// SAFETY: `pszName` — NUL-терминированная строка, `pbuf` — валиден на
/// время вызова размером не менее `iSize`.
pub type pfnUserMsgHook =
    unsafe extern "C" fn(*const c_char, c_int, *mut c_void) -> c_int;

/// C: `typedef void (*pfnEventHook)( event_args_t *args );`
///
/// SAFETY: `args` — живой `event_args_t` на время вызова.
pub type pfnEventHook = unsafe extern "C" fn(*mut event_args_t);

/// C: `typedef struct { char name[32]; int number; int size; pfnUserMsgHook func; } cl_user_message_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct cl_user_message_t {
    pub name: [c_char; 32],
    pub number: c_int,
    pub size: c_int,
    pub func: Option<pfnUserMsgHook>,
}

/// C: `typedef struct { char name[CS_SIZE]; word index; pfnEventHook func; } cl_user_event_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct cl_user_event_t {
    pub name: [c_char; CS_SIZE],
    pub index: word,
    pub func: Option<pfnEventHook>,
}

impl Default for cl_user_event_t {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}

// =====================================================================
// client.h — cl_font_t / draw / centerprint / shake / remap / net_request
// =====================================================================

/// C: `typedef struct { int hFontTexture; wrect_t fontRc[NUM_GLYPHS]; byte charWidths[NUM_GLYPHS]; int charHeight; qboolean valid; } cl_font_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct cl_font_t {
    pub hFontTexture: c_int,
    pub fontRc: [wrect_t; NUM_GLYPHS],
    pub charWidths: [byte; NUM_GLYPHS],
    pub charHeight: c_int,
    pub valid: qboolean,
}

impl Default for cl_font_t {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}

/// C: `typedef struct { const model_t *pSprite; ... } client_draw_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct client_draw_t {
    pub pSprite: *const model_t,
    pub scissor_x: c_int,
    pub scissor_y: c_int,
    pub scissor_width: c_int,
    pub scissor_height: c_int,
    pub scissor_test: qboolean,
    pub adjust_size: qboolean,
    pub cullMode: c_int,
    pub textColor: rgba_t,
    pub spriteColor: rgba_t,
    pub triColor: rgba_t,
    pub gammaTable: [byte; 256],
}

impl Default for client_draw_t {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}

/// C: `typedef struct { int gl_texturenum; ... } gameui_draw_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct gameui_draw_t {
    pub gl_texturenum: c_int,
    pub scissor_x: c_int,
    pub scissor_y: c_int,
    pub scissor_width: c_int,
    pub scissor_height: c_int,
    pub scissor_test: qboolean,
    pub textColor: rgba_t,
}

/// C: `typedef struct { float time; int y, lines; char message[2048]; int totalWidth, totalHeight; } center_print_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct center_print_t {
    pub time: f32,
    pub y: c_int,
    pub lines: c_int,
    pub message: [c_char; 2048],
    pub totalWidth: c_int,
    pub totalHeight: c_int,
}

impl Default for center_print_t {
    fn default() -> Self {
        // SAFETY: все поля — POD, нулевые биты валидны (массивы > 32 derive Default не умеет).
        unsafe { core::mem::zeroed() }
    }
}

/// C: `typedef struct { float time, duration, amplitude, frequency, next_shake; vec3_t offset; float angle; vec3_t applied_offset; float applied_angle; } screen_shake_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct screen_shake_t {
    pub time: f32,
    pub duration: f32,
    pub amplitude: f32,
    pub frequency: f32,
    pub next_shake: f32,
    pub offset: vec3_t,
    pub angle: f32,
    pub applied_offset: vec3_t,
    pub applied_angle: f32,
}

/// C: `typedef struct { struct mstudiotex_s *ptexture; short numtextures, topcolor, bottomcolor; model_t *model; } remap_info_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct remap_info_t {
    pub ptexture: *mut mstudiotex_s,
    pub numtextures: i16,
    pub topcolor: i16,
    pub bottomcolor: i16,
    pub model: *mut model_t,
}

/// C: `typedef struct { net_response_t resp; double timeout, timesend; net_api_response_func_t pfnFunc; int flags; } net_request_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct net_request_t {
    pub resp: net_response_t,
    pub timeout: f64,
    pub timesend: f64,
    pub pfnFunc: Option<net_api_response_func_t>,
    pub flags: c_int,
}

/// C: `typedef void (*CL_EXPORT_FUNCS)( void *pv );`
///
/// SAFETY: `pv` — указатель на таблицу экспортов клиентской DLL
/// вызывающей стороны на время вызова.
pub type CL_EXPORT_FUNCS = unsafe extern "C" fn(*mut c_void);

// =====================================================================
// client.h — clgame_static_t / menu_static_t / client_static_t
// =====================================================================

/// C: анонимная структура `clgame_static_t` — поля 1-в-1.
/// `sprites[MAX_IMAGES]` — массив `model_t` по значению: здесь sized-placeholder
/// `model_t` (544 байта), см. модуль-док (NEEDS dedup на W1-B005).
/// НЕ создавать на стеке (~170 КБ): только `Box`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct clgame_static_t {
    pub hInstance: *mut c_void,
    pub dllFuncs: cldll_func_t,
    pub drawFuncs: render_interface_t,
    pub mempool: *mut byte,
    pub mapname: string,
    pub maptitle: string,
    pub itemspath: string,
    pub entities: *mut cl_entity_t,
    pub static_entities: *mut cl_entity_t,
    pub remap_info: *mut *mut remap_info_t,
    pub maxEntities: c_int,
    pub maxRemapInfos: c_int,
    pub numStatics: c_int,
    pub movevars: movevars_t,
    pub oldmovevars: movevars_t,
    pub pmove: *mut playermove_t,
    pub pushed: qboolean,
    pub oldviscount: c_int,
    pub oldphyscount: c_int,
    pub player_mins: [vec3_t; MAX_MAP_HULLS],
    pub player_maxs: [vec3_t; MAX_MAP_HULLS],
    pub msg: [cl_user_message_t; MAX_USER_MESSAGES],
    pub events: [*mut cl_user_event_t; MAX_EVENTS],
    pub cdtracks: [string; MAX_CDTRACKS],
    pub sprites: [model_t; MAX_IMAGES],
    pub load_sequence: c_int,
    pub ds: client_draw_t,
    pub fade: screenfade_t,
    pub shake: screen_shake_t,
    pub centerPrint: center_print_t,
    pub scrInfo: SCREENINFO,
    pub overView: ref_overview_t,
    pub palette: [rgb_t; 256],
    pub titles: *mut client_textmessage_t,
    pub numTitles: c_int,
    pub net_requests: [net_request_t; MAX_REQUESTS],
    pub free_efrags: *mut efrag_t,
    pub viewent: cl_entity_t,
}

impl Default for clgame_static_t {
    fn default() -> Self {
        // SAFETY: все поля POD (fn-указатели — `Option`, нулевые биты = `None`);
        // создавать только через `Box`.
        unsafe { core::mem::zeroed() }
    }
}

/// C: анонимная структура `menu_static_t` — поля 1-в-1.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct menu_static_t {
    pub hInstance: *mut c_void,
    pub dllFuncs: UI_FUNCTIONS,
    pub mempool: *mut byte,
    pub playermodel: cl_entity_t,
    pub playerinfo: player_info_t,
    pub ds: gameui_draw_t,
    pub gameInfo: GAMEINFO,
    pub modsInfo: [*mut GAMEINFO; MAX_MODS],
    pub globals: *mut ui_globalvars_t,
    pub drawLogo: qboolean,
    pub logo_xres: c_int,
    pub logo_yres: c_int,
    pub logo_length: f32,
    pub use_text_api: qboolean,
}

impl Default for menu_static_t {
    fn default() -> Self {
        // SAFETY: все поля POD; нулевые биты валидны.
        unsafe { core::mem::zeroed() }
    }
}

/// C: структура `client_static_t` — «persistent through an arbitrary number
/// of server connections», поля 1-в-1. `netchan` — sized-placeholder
/// (641_776 байт, NEEDS dedup на W1-B044). НЕ создавать на стеке: только `Box`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct client_static_t {
    pub state: connstate_t,
    pub initialized: qboolean,
    pub changelevel: qboolean,
    pub changedemo: qboolean,
    pub disable_screen: f32,
    pub disable_servercount: c_int,
    pub draw_changelevel: qboolean,
    pub key_dest: keydest_t,
    pub mempool: *mut byte,
    pub framecount: c_int,
    pub quakePort: c_int,
    pub servername: string,
    pub serveradr: netadr_t,
    pub connect_time: f64,
    pub datagram: sizebuf_t,
    pub datagram_buf: [byte; NET_MAX_PAYLOAD],
    pub netchan: netchan_t,
    pub serverProtocol: c_int,
    pub challenge: c_int,
    pub packet_loss: f32,
    pub packet_loss_recalc_time: f64,
    pub nextcmdtime: f32,
    pub lastoutgoingcommand: c_int,
    pub oldParticleImage: c_int,
    pub fillImage: c_int,
    pub particleImage: c_int,
    pub pauseIcon: c_int,
    pub loadingBar: c_int,
    pub glowShell: c_int,
    pub tileImage: c_int,
    pub hChromeSprite: HSPRITE,
    pub creditsFont: cl_font_t,
    pub latency: f32,
    pub num_client_entities: c_int,
    pub next_client_entities: c_int,
    pub packet_entities: *mut entity_state_t,
    pub scrshot_request: scrshot_t,
    pub scrshot_action: scrshot_t,
    pub envshot_vieworg: *const f32,
    pub envshot_viewsize: c_int,
    pub envshot_disable_vis: qboolean,
    pub shotname: string,
    pub demonum: c_int,
    pub olddemonum: c_int,
    pub demos: [string; MAX_DEMOS],
    pub movienum: c_int,
    pub movies: [string; MAX_MOVIES],
    pub demorecording: qboolean,
    pub demoplayback: qboolean,
    pub demowaiting: qboolean,
    pub timedemo: qboolean,
    pub demoname: string,
    pub demotime: f64,
    pub demofile: *mut file_t,
    pub demoheader: *mut file_t,
    pub keybind_changed: qboolean,
    pub splitcompress: qboolean,
    pub need_save_config: qboolean,
    pub internetservers_wait: qboolean,
    pub internetservers_pending: qboolean,
}

impl Default for client_static_t {
    fn default() -> Self {
        // SAFETY: все поля POD, нулевые биты валидны; создавать только через `Box`.
        unsafe { core::mem::zeroed() }
    }
}

// =====================================================================
// client.h — inline CL_EDICT_NUM (без Host_Error)
// =====================================================================

/// C: `_inline cl_entity_t *CL_EDICT_NUM( int n )` — если `clgame.entities`
/// null или `n` вне `[0, clgame.maxEntities)`, C зовёт `Host_Error`
/// (не возвращается). Здесь вместо аборта — null (вызывающий проверяет).
///
/// # Safety
/// `entities` — либо null, либо указатель на живой массив из не менее
/// чем `max_entities` элементов `cl_entity_t` на время вызова; результат
/// валиден только при тех же условиях (как в C).
#[inline]
pub unsafe fn cl_edict_num(
    entities: *mut cl_entity_t,
    max_entities: c_int,
    n: c_int,
) -> *mut cl_entity_t {
    if entities.is_null() {
        return core::ptr::null_mut();
    }
    if n >= 0 && n < max_entities {
        entities.add(n as usize)
    } else {
        core::ptr::null_mut()
    }
}

// =====================================================================
// Глобалы C: extern static (определения — в собирающем крейте)
// =====================================================================

extern "C" {
    /// C: `extern client_t cl;` — текущее состояние клиента.
    pub static mut cl: client_t;
    /// C: `extern client_static_t cls;` — статическое состояние клиента.
    pub static mut cls: client_static_t;
    /// C: `extern clgame_static_t clgame;` — статика client-DLL.
    pub static mut clgame: clgame_static_t;
    /// C: `extern menu_static_t menu;` — статика меню.
    pub static mut menu: menu_static_t;
    /// C: `extern int downloadcount;`
    pub static mut downloadcount: c_int;
    /// C: `extern int downloadfileid;`
    pub static mut downloadfileid: c_int;
    /// C: `extern rgba_t g_color_table[8];`
    pub static mut g_color_table: [rgba_t; 8];

    /// C: `extern convar_t *r_oldparticles;`
    pub static mut r_oldparticles: *mut convar_t;
    /// C: `extern convar_t *cl_predict;`
    pub static mut cl_predict: *mut convar_t;
    /// C: `extern convar_t *cl_showfps;`
    pub static mut cl_showfps: *mut convar_t;
    /// C: `extern convar_t *cl_showpos;`
    pub static mut cl_showpos: *mut convar_t;
    /// C: `extern convar_t *cl_envshot_size;`
    pub static mut cl_envshot_size: *mut convar_t;
    /// C: `extern convar_t *cl_timeout;`
    pub static mut cl_timeout: *mut convar_t;
    /// C: `extern convar_t *cl_charset;`
    pub static mut cl_charset: *mut convar_t;
    /// C: `extern convar_t *cl_nodelta;`
    pub static mut cl_nodelta: *mut convar_t;
    /// C: `extern convar_t *cl_interp;`
    pub static mut cl_interp: *mut convar_t;
    /// C: `extern convar_t *cl_showerror;`
    pub static mut cl_showerror: *mut convar_t;
    /// C: `extern convar_t *cl_nosmooth;`
    pub static mut cl_nosmooth: *mut convar_t;
    /// C: `extern convar_t *cl_smoothtime;`
    pub static mut cl_smoothtime: *mut convar_t;
    /// C: `extern convar_t *cl_crosshair;`
    pub static mut cl_crosshair: *mut convar_t;
    /// C: `extern convar_t *cl_testlights;`
    pub static mut cl_testlights: *mut convar_t;
    /// C: `extern convar_t *cl_solid_players;`
    pub static mut cl_solid_players: *mut convar_t;
    /// C: `extern convar_t *cl_idealpitchscale;`
    pub static mut cl_idealpitchscale: *mut convar_t;
    /// C: `extern convar_t *cl_allow_levelshots;`
    pub static mut cl_allow_levelshots: *mut convar_t;
    /// C: `extern convar_t *cl_allow_fragment;`
    pub static mut cl_allow_fragment: *mut convar_t;
    /// C: `extern convar_t *cl_lightstyle_lerping;`
    pub static mut cl_lightstyle_lerping: *mut convar_t;
    /// C: `extern convar_t *cl_draw_particles;`
    pub static mut cl_draw_particles: *mut convar_t;
    /// C: `extern convar_t *cl_levelshot_name;`
    pub static mut cl_levelshot_name: *mut convar_t;
    /// C: `extern convar_t *cl_draw_beams;`
    pub static mut cl_draw_beams: *mut convar_t;
    /// C: `extern convar_t *cl_cmdrate;`
    pub static mut cl_cmdrate: *mut convar_t;
    /// C: `extern convar_t *cl_lw;`
    pub static mut cl_lw: *mut convar_t;
    /// C: `extern convar_t *cl_trace_events;`
    pub static mut cl_trace_events: *mut convar_t;
    /// C: `extern convar_t *cl_trace_stufftext;`
    pub static mut cl_trace_stufftext: *mut convar_t;
    /// C: `extern convar_t *cl_trace_messages;`
    pub static mut cl_trace_messages: *mut convar_t;
    /// C: `extern convar_t *cl_sprite_nearest;`
    pub static mut cl_sprite_nearest: *mut convar_t;
    /// C: `extern convar_t *cl_updaterate;`
    pub static mut cl_updaterate: *mut convar_t;
    /// C: `extern convar_t *r_bmodelinterp;`
    pub static mut r_bmodelinterp: *mut convar_t;
    /// C: `extern convar_t *hud_scale;`
    pub static mut hud_scale: *mut convar_t;
    /// C: `extern convar_t *scr_centertime;`
    pub static mut scr_centertime: *mut convar_t;
    /// C: `extern convar_t *scr_viewsize;`
    pub static mut scr_viewsize: *mut convar_t;
    /// C: `extern convar_t *scr_download;`
    pub static mut scr_download: *mut convar_t;
    /// C: `extern convar_t *scr_loading;`
    pub static mut scr_loading: *mut convar_t;
    /// C: `extern convar_t *scr_dark;` // start from dark
    pub static mut scr_dark: *mut convar_t;
    /// C: `extern convar_t *userinfo;`
    pub static mut userinfo: *mut convar_t;
    /// C: `extern convar_t *hltv;`
    pub static mut hltv: *mut convar_t;
    /// C: `extern convar_t *m_ignore;`
    pub static mut m_ignore: *mut convar_t;
    /// C: `extern convar_t *hud_utf8;`
    pub static mut hud_utf8: *mut convar_t;
    /// C: `extern convar_t *vgui_utf8;`
    pub static mut vgui_utf8: *mut convar_t;
    /// C: `extern convar_t *ui_renderworld;`
    pub static mut ui_renderworld: *mut convar_t;
    /// C: `extern convar_t *con_fontsize;`
    pub static mut con_fontsize: *mut convar_t;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn consts_match_c() {
        assert_eq!(MAX_DEMOS, 32);
        assert_eq!(MAX_MOVIES, 8);
        assert_eq!(MAX_CDTRACKS, 32);
        assert_eq!(MAX_IMAGES, 256);
        assert_eq!(MAX_EFRAGS, 4096);
        assert_eq!(MAX_REQUESTS, 32);
        assert_eq!(VID_SCREENSHOT, 0);
        assert_eq!(VID_LEVELSHOT, 1);
        assert_eq!(VID_MINISHOT, 2);
        assert_eq!(VID_MAPSHOT, 3);
        assert_eq!(VID_SNAPSHOT, 4);
        assert_eq!(CMD_BACKUP, MULTIPLAYER_BACKUP);
        assert_eq!(CMD_MASK, 127);
        assert_eq!(INVALID_HANDLE, 0xFFFF);
        // dep-константы (dedup)
        assert_eq!(MAX_CLIENTS, 32);
        assert_eq!(MAX_MODELS, 2048);
        assert_eq!(MAX_SOUNDS, 2048);
        assert_eq!(MAX_EVENTS, 1024);
        assert_eq!(MAX_LIGHTSTYLES, 256);
        assert_eq!(MAX_DECALS, 512);
        assert_eq!(MAX_INFO_STRING, 256);
        assert_eq!(CS_SIZE, 64);
        assert_eq!(MAX_USER_MESSAGES, 191);
        assert_eq!(MAX_MODS, 512);
        assert_eq!(NET_MAX_PAYLOAD, 80000);
        assert_eq!(MULTIPLAYER_BACKUP, 128);
        assert_eq!(SINGLEPLAYER_BACKUP, 16);
        assert_eq!(MAX_MAP_HULLS, 4);
        assert_eq!(NUM_GLYPHS, 256);
        assert_eq!(MAX_EVENT_QUEUE, 64);
    }

    #[test]
    fn cl_update_backup_default() {
        // SAFETY: тест однопоточен, никто не пишет CL_UPDATE_BACKUP.
        unsafe {
            assert_eq!(CL_UPDATE_BACKUP, SINGLEPLAYER_BACKUP);
            assert_eq!(cl_update_mask(), SINGLEPLAYER_BACKUP - 1);
        }
    }

    #[test]
    fn enums_match_c() {
        assert_eq!(size_of::<connstate_t>(), 4);
        assert_eq!(connstate_t::default(), connstate_t::ca_uninitialized);
        assert_eq!(connstate_t::ca_active as c_int, 4);
        assert_eq!(connstate_t::ca_cinematic as c_int, 5);
        assert_eq!(scrshot_t::scrshot_mapshot as c_int, 8);
        assert_eq!(scrshot_t::default(), scrshot_t::scrshot_inactive);
        assert_eq!(scrstate_t::CL_LOADING as c_int, 1);
        assert_eq!(scrstate_t::CL_CHANGELEVEL as c_int, 4);
        assert_eq!(scrstate_t::default(), scrstate_t::CL_LOADING);
        assert_eq!(keydest_t::key_message as c_int, 3);
    }

    #[test]
    fn dep_sizes_match_c() {
        // Сверено с батчами, верифицировавшими размеры по C (64-бит).
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(size_of::<vec3_t>(), 12);
        assert_eq!(size_of::<entity_state_t>(), 340);
        assert_eq!(size_of::<clientdata_t>(), 476);
        assert_eq!(size_of::<weapon_data_t>(), 88);
        assert_eq!(size_of::<local_state_t>(), 6448);
        assert_eq!(size_of::<usercmd_t>(), 52);
        assert_eq!(size_of::<client_data_t>(), 32);
        assert_eq!(size_of::<ref_params_t>(), 248);
        assert_eq!(size_of::<ref_overview_t>(), 44);
        assert_eq!(size_of::<movevars_t>(), 160);
        assert_eq!(size_of::<screenfade_t>(), 24);
        assert_eq!(size_of::<SCREENINFO>(), 532);
        assert_eq!(size_of::<player_info_t>(), 600);
        assert_eq!(size_of::<resource_t>(), 144);
        assert_eq!(size_of::<customization_t>(), 192);
        assert_eq!(size_of::<event_args_t>(), 72);
        assert_eq!(size_of::<event_info_t>(), 88);
        assert_eq!(size_of::<event_state_t>(), 5632);
        assert_eq!(size_of::<lightstyle_t>(), 1296);
        assert_eq!(size_of::<cl_entity_t>(), 3016);
        assert_eq!(size_of::<netadr_t>(), 20);
        assert_eq!(size_of::<sizebuf_t>(), 32);
        assert_eq!(size_of::<GAMEINFO>(), 980);
        assert_eq!(size_of::<UI_FUNCTIONS>(), 128);
        assert_eq!(size_of::<render_interface_t>(), 80);
        assert_eq!(size_of::<convar_t>(), 32);
        assert_eq!(size_of::<model_t>(), 544);
        assert_eq!(size_of::<netchan_t>(), 641_776);
        assert_eq!(size_of::<cldll_func_t>(), 384);
    }

    #[test]
    fn small_struct_sizes_and_offsets() {
        assert_eq!(size_of::<netbandwidthgraph_t>(), 16);
        assert_eq!(size_of::<runcmd_t>(), 88);
        assert_eq!(offset_of!(runcmd_t, cmd), 20);
        assert_eq!(offset_of!(runcmd_t, sendsize), 80);
        assert_eq!(size_of::<cl_user_message_t>(), 48);
        assert_eq!(offset_of!(cl_user_message_t, func), 40);
        assert_eq!(size_of::<cl_user_event_t>(), 80);
        assert_eq!(offset_of!(cl_user_event_t, index), 64);
        assert_eq!(offset_of!(cl_user_event_t, func), 72);
        assert_eq!(size_of::<remap_info_t>(), 24);
        assert_eq!(offset_of!(remap_info_t, model), 16);
        assert_eq!(size_of::<screen_shake_t>(), 52);
        assert_eq!(size_of::<gameui_draw_t>(), 28);
        // client_draw_t: pSprite(8) + 4*int(16) + 2*qbool(8) + cullMode(4) + 3*rgba(12) + gamma(256) = 304, align 8
        assert_eq!(size_of::<client_draw_t>(), 304);
        assert_eq!(align_of::<client_draw_t>(), 8);
        // center_print_t: f32 + 2*int + 2048 + 2*int = 2068
        assert_eq!(size_of::<center_print_t>(), 2068);
        // cl_font_t: 4 + 256*16 + 256 + 4 + 4 = 4364
        assert_eq!(size_of::<cl_font_t>(), 4364);
    }

    #[test]
    fn frame_and_predicted_layout() {
        // frame_t: 3*f64(24) + clientdata(476)=500, +32*340=11380, +64*88=17012,
        // +2*int+qbool(12) -> graphdata на 17024, size 17040 (align 8)
        assert_eq!(offset_of!(frame_t, client), 24);
        assert_eq!(offset_of!(frame_t, playerstate), 500);
        assert_eq!(offset_of!(frame_t, weapondata), 11380);
        assert_eq!(offset_of!(frame_t, num_entities), 17012);
        assert_eq!(offset_of!(frame_t, graphdata), 17024);
        assert_eq!(size_of::<frame_t>(), 17040);
        // cl_predicted_data_t: 4*vec3(48) + 128*vec3(1536)=1584, error/lastorigin(24)=1608,
        // correction_time (1608 уже кратен 8) -> 1608..1616, 6*int(24) -> 1640
        assert_eq!(offset_of!(cl_predicted_data_t, origins), 48);
        assert_eq!(offset_of!(cl_predicted_data_t, correction_time), 1608);
        assert_eq!(offset_of!(cl_predicted_data_t, lastground), 1636);
        assert_eq!(size_of::<cl_predicted_data_t>(), 1640);
    }

    #[test]
    fn large_struct_offsets_only() {
        // client_t: первые поля до `data`
        assert_eq!(offset_of!(client_t, mtime), 40);
        assert_eq!(offset_of!(client_t, checksum), 76);
        assert_eq!(offset_of!(client_t, data), 80);
        assert_eq!(offset_of!(client_t, frame), 112);
        // frame сразу за data (112 + 17040), frames[128] далее
        assert_eq!(offset_of!(client_t, frames), 112 + 17040);
        assert_eq!(
            offset_of!(client_t, commands),
            112 + 17040 + MULTIPLAYER_BACKUP * 17040
        );
        assert_eq!(
            offset_of!(client_t, predict),
            offset_of!(client_t, commands) + MULTIPLAYER_BACKUP * size_of::<runcmd_t>()
        );
        // `lostpackets` — последнее поле (int, client.h:212); align(client_t)=8,
        // поэтому size кратен 8: 4 байта хвостового паддинга после int, как в C.
        assert_eq!(offset_of!(client_t, lostpackets), 3_731_880);
        assert_eq!(size_of::<client_t>(), 3_731_888);
        assert_eq!(offset_of!(client_t, lostpackets) + 4 + 4, size_of::<client_t>());
        // client_static_t: netchan после datagram_buf
        assert_eq!(
            offset_of!(client_static_t, netchan),
            offset_of!(client_static_t, datagram_buf) + NET_MAX_PAYLOAD
        );
        assert_eq!(
            offset_of!(client_static_t, serverProtocol),
            offset_of!(client_static_t, netchan) + size_of::<netchan_t>()
        );
        // clgame_static_t: sprites после cdtracks, viewent — последнее поле
        assert_eq!(
            offset_of!(clgame_static_t, sprites),
            offset_of!(clgame_static_t, cdtracks) + MAX_CDTRACKS * size_of::<string>()
        );
        assert_eq!(
            offset_of!(clgame_static_t, viewent) + size_of::<cl_entity_t>(),
            size_of::<clgame_static_t>()
        );
        assert_eq!(
            offset_of!(menu_static_t, gameInfo) + size_of::<GAMEINFO>(),
            offset_of!(menu_static_t, modsInfo)
        );
    }

    #[test]
    fn small_defaults_zeroed() {
        let g = netbandwidthgraph_t::default();
        assert_eq!(g.client, 0);
        assert_eq!(g.msgbytes, 0);
        let r = runcmd_t::default();
        assert_eq!(r.senttime, 0.0);
        assert_eq!(r.cmd.buttons, 0);
        assert_eq!(r.processedfuncs, qboolean::False);
        let m = cl_user_message_t::default();
        assert!(m.func.is_none());
        assert!(m.name.iter().all(|&c| c == 0));
        let e = cl_user_event_t::default();
        assert_eq!(e.index, 0);
        assert!(e.func.is_none());
        let f = cl_font_t::default();
        assert_eq!(f.hFontTexture, 0);
        assert!(!bool::from(f.valid));
        let s = screen_shake_t::default();
        assert_eq!(s.time, 0.0);
        assert_eq!(s.offset, [0.0; 3]);
        let cp = center_print_t::default();
        assert_eq!(cp.lines, 0);
        assert!(cp.message.iter().all(|&c| c == 0));
    }

    #[test]
    fn large_sizes_only_no_stack_instantiation() {
        // client_t/client_static_t/clgame_static_t создаются только в куче
        // у интегратора; здесь — только compile-time размеры, без инстанциации
        // (stack-overflow при `Box::default()` в debug: временное значение на стеке).
        assert!(size_of::<client_t>() > 3_000_000);
        assert!(size_of::<client_static_t>() > 700_000);
        assert!(size_of::<clgame_static_t>() > 100_000);
        assert!(size_of::<menu_static_t>() > 5_000);
        assert_eq!(align_of::<client_t>(), 8);
        assert_eq!(align_of::<client_static_t>(), 8);
    }

    #[test]
    fn cl_edict_num_bounds() {
        // SAFETY: entities — null либо валидный массив на время вызова.
        unsafe {
            assert!(cl_edict_num(core::ptr::null_mut(), 4, 0).is_null());
            let mut arr = [cl_entity_t::default(), cl_entity_t::default()];
            let base = arr.as_mut_ptr();
            assert_eq!(cl_edict_num(base, 2, 0), base);
            assert_eq!(cl_edict_num(base, 2, 1), base.add(1));
            assert!(cl_edict_num(base, 2, 2).is_null());
            assert!(cl_edict_num(base, 2, -1).is_null());
            // лежит в середине массива, указатель не разыменовываем дальше
            arr[1].index = 42;
            assert_eq!((*cl_edict_num(base, 2, 1)).index, 42);
        }
    }
}
