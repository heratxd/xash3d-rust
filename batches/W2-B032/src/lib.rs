//! Порт `xash3d/engine/client/sound.h` (350 строк) — sndlib: микшер,
//! каналы, listener, затухание музыки/звука, DMA-буфер.
//!
//! Перенесено точно:
//! - все `#define`-константы sound.h (rates, gain/db, fixed-point, размеры
//!   paintbuffer'ов, лимиты каналов) и function-like макросы
//!   `FIX_*`/`CLIP`/`AVG`/`AVG4`/`SWAP`/`SNDLVL_TO_DIST_MULT`/
//!   `DIST_MULT_TO_SNDLVL` (как `const fn`, кроме `SWAP` и двух последних —
//!   см. док-комментарии; глобальных `s_refdb`/`s_refdist` в этом заголовке нет,
//!   поэтому их значения передаются параметрами);
//! - все struct'ы в исходном порядке полей, `#[repr(C)]`:
//!   `portable_samplepair_t`, `paintbuffer_t`, `sfx_t`, `soundfade_t`,
//!   `musicfade_t`, `snd_format_t`, `dma_t`, `mixer_t`, `channel_s`
//!   (алиас `channel_t`), `listener_t`, `bg_track_t`;
//! - интерфейс: `extern "C"`-объявления всех 61 функции и глобальных
//!   переменных заголовка (DMA, `S_*`, `MIX_*`, `DSP_*`, `VOX_*`, mouth/stream).
//!   Реализаций здесь нет — это только декларации под C-линковку движка.
//!
//! Зависимые типы, вложенные по значению или нужные размерам (DEDUP wave1G:
//! базовые типы — реэкспорт канона `xtypes`, остальное локально):
//! - `common/xash3d_types.h`: `byte`, `uint`, `word`, `vec_t`, `vec3_t`/`Vec3`,
//!   `qboolean` (C `enum {false,true}` — 4 байта, repr(C) enum, не `bool`) —
//!   из `xtypes`; `sound_t` оставлен локально (семантический diff, см. ниже);
//! - `common/common.h`: `MAX_STRING`/`string`, `fs_offset_t` (`off_t`),
//!   `wavdata_t`, `soundlist_t`;
//! - `common/crtlib.h`: `convar_t`;
//! - `common/com_model.h`: `NUM_AMBIENTS`;
//! - `client/vox.h` (`#include "vox.h"` в sound.h): `CVOXWORDMAX`, `voxword_t`
//!   (нужен размеру `channel_s.words`);
//! - `common/soundlib/soundlib.h`: `stream_t` — только opaque forward
//!   (полная `stream_s` тянет `file_t`/`streamfmt_t`/`OUTBUF_SIZE`).
//!
//! Указатели в struct'ах nullable (`NULL` в C → `null_mut()` через `Default`).
//! SAFETY для вызывающих: разыменование — только валидных указателей на живые
//! объекты (`wavdata_t`/`sfx_t`/`mixer_t`/`stream_t` и т.п.).

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::ffi::{c_char, c_void};

// ---- dep: xash3d_types.h / common.h / crtlib.h / com_model.h / vox.h ----
// DEDUP wave1G:identical local defs removed -> canon `xtypes` re-export.
// `byte=u8`, `uint=u32`, `word=u16`, `vec_t=f32`,
// `Vec3{x,y,z:f32}` repr(C) (`new` in canon; canon also adds
// `ZERO`/`From`/`Index` — superset, no local call sites break),
// `vec3_t = Vec3`, `qboolean` repr(C) enum False=0/True=1, 4B
// (`From<bool>`/`From<qboolean> for bool` in canon).
// `FALSE`/`TRUE` — canon `QFALSE`/`QTRUE` under the original C names.
pub use xtypes::{
    byte, qboolean, uint, vec_t, word, Vec3, vec3_t, QFALSE as FALSE, QTRUE as TRUE,
};

/// C: `typedef int sound_t;` — KEPT local (DEDUP wave1G): canon
/// `sound_t = u8` differs in width/signedness (i32 here, used for
/// `ambient_sfx: [sound_t; NUM_AMBIENTS]`); do not dedup.
pub type sound_t = i32;

/// C: `#define MAX_STRING 256` (common.h)
pub const MAX_STRING: usize = 256;
/// C: `typedef char string[MAX_STRING];` (common.h)
pub type string = [c_char; MAX_STRING];

/// C: `typedef off_t fs_offset_t;` (Linux x86_64: `i64`)
pub type fs_offset_t = i64;

/// C: `#define NUM_AMBIENTS 4` (com_model.h)
pub const NUM_AMBIENTS: usize = 4;

/// C: `#define CVOXWORDMAX 64` (vox.h)
pub const CVOXWORDMAX: usize = 64;

/// C: `typedef struct { word rate; byte width; byte channels; int loopStart;
/// int samples; uint type; uint flags; byte *buffer; size_t size; } wavdata_t;`
/// (common.h) integrator: dedup.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct wavdata_t {
    pub rate: word,
    pub width: byte,
    pub channels: byte,
    pub loopStart: i32,
    pub samples: i32,
    pub r#type: uint,
    pub flags: uint,
    pub buffer: *mut byte,
    pub size: usize,
}

/// C: `typedef struct { char name[64]; short entnum; vec3_t origin;
/// float volume; float attenuation; qboolean looping; byte channel;
/// byte pitch; byte wordIndex; double samplePos; double forcedEnd; }
/// soundlist_t;` (common.h) integrator: dedup.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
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
        Self {
            name: [0; 64],
            entnum: 0,
            origin: Vec3::default(),
            volume: 0.0,
            attenuation: 0.0,
            looping: qboolean::False,
            channel: 0,
            pitch: 0,
            wordIndex: 0,
            samplePos: 0.0,
            forcedEnd: 0.0,
        }
    }
}

/// C: `struct convar_s { char *name; char *string; int flags; float value;
/// struct convar_s *next; int integer; qboolean modified;
/// char *reset_string; char *latched_string; char *description; } convar_t;`
/// (crtlib.h) integrator: dedup.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct convar_s {
    pub name: *mut c_char,
    pub string: *mut c_char,
    pub flags: i32,
    pub value: f32,
    pub next: *mut convar_s,
    pub integer: i32,
    pub modified: qboolean,
    pub reset_string: *mut c_char,
    pub latched_string: *mut c_char,
    pub description: *mut c_char,
}

/// C: `convar_t`
pub type convar_t = convar_s;

/// C: `typedef struct stream_s stream_t;` (common.h; определение —
/// soundlib.h) — opaque forward, integrator: dedup.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct stream_s {
    _opaque: [u8; 0],
}

/// C: `stream_t`
pub type stream_t = stream_s;

// ---- local flags (never sending across the net) ----

/// C: `#define SND_LOCALSOUND (1U << 9)` — not paused, not looped, for internal use
pub const SND_LOCALSOUND: uint = 1 << 9;
/// C: `#define SND_STOP_LOOPING (1U << 10)` — stop all looping sounds on the entity.
pub const SND_STOP_LOOPING: uint = 1 << 10;

// ---- sound engine rate defines ----

/// C: `#define SOUND_11k 11025` — 11khz sample rate
pub const SOUND_11k: i32 = 11025;
/// C: `#define SOUND_16k 16000` — 16khz sample rate
pub const SOUND_16k: i32 = 16000;
/// C: `#define SOUND_22k 22050` — 22khz sample rate
pub const SOUND_22k: i32 = 22050;
/// C: `#define SOUND_32k 32000` — 32khz sample rate
pub const SOUND_32k: i32 = 32000;
/// C: `#define SOUND_44k 44100` — 44khz sample rate
pub const SOUND_44k: i32 = 44100;
/// C: `#define SOUND_DMA_SPEED SOUND_44k` — hardware playback rate
pub const SOUND_DMA_SPEED: i32 = SOUND_44k;

/// C: `#define SND_TRACE_UPDATE_MAX 2` — max of N channels may be checked for obscured source per frame
pub const SND_TRACE_UPDATE_MAX: i32 = 2;
/// C: `#define SND_RADIUS_MAX 240.0f` — max sound source radius
pub const SND_RADIUS_MAX: f32 = 240.0;
/// C: `#define SND_RADIUS_MIN 24.0f` — min sound source radius
pub const SND_RADIUS_MIN: f32 = 24.0;
/// C: `#define SND_OBSCURED_LOSS_DB -2.70f` — dB loss due to obscured sound source
pub const SND_OBSCURED_LOSS_DB: f32 = -2.70;

/// C: `#define SND_GAIN_COMP_EXP_MAX 2.5f`
pub const SND_GAIN_COMP_EXP_MAX: f32 = 2.5;
/// C: `#define SND_GAIN_FADE_TIME 0.25f` — xfade seconds between obscuring gain changes
pub const SND_GAIN_FADE_TIME: f32 = 0.25;
/// C: `#define SND_GAIN_COMP_EXP_MIN 0.8f`
pub const SND_GAIN_COMP_EXP_MIN: f32 = 0.8;
/// C: `#define SND_GAIN_COMP_THRESH 0.5f` — gain value above which gain curve is rounded to approach 1.0
pub const SND_GAIN_COMP_THRESH: f32 = 0.5;
/// C: `#define SND_DB_MAX 140.0f` — max db of any sound source
pub const SND_DB_MAX: f32 = 140.0;
/// C: `#define SND_DB_MED 90.0f` — db at which compression curve changes
pub const SND_DB_MED: f32 = 90.0;
/// C: `#define SND_DB_MIN 60.0f` — min db of any sound source
pub const SND_DB_MIN: f32 = 60.0;
/// C: `#define SND_GAIN_PLAYER_WEAPON_DB 2.0f` — increase player weapon gain by N dB
pub const SND_GAIN_PLAYER_WEAPON_DB: f32 = 2.0;

// ---- fixed point stuff for real-time resampling ----

/// C: `#define FIX_BITS 28`
pub const FIX_BITS: uint = 28;
/// C: `#define FIX_SCALE (1U << FIX_BITS)`
pub const FIX_SCALE: uint = 1 << FIX_BITS;
/// C: `#define FIX_MASK ((1U << FIX_BITS)-1)`
pub const FIX_MASK: uint = FIX_SCALE - 1;

/// C: `#define FIX_FLOAT(a) ((int)((a) * FIX_SCALE))`
pub const fn FIX_FLOAT(a: f32) -> i32 {
    (a * FIX_SCALE as f32) as i32
}
/// C: `#define FIX(a) (((uint)(a)) << FIX_BITS)`
pub const fn FIX(a: uint) -> uint {
    a << FIX_BITS
}
/// C: `#define FIX_INTPART(a) (((int)(a)) >> FIX_BITS)`
pub const fn FIX_INTPART(a: uint) -> i32 {
    (a as i32) >> FIX_BITS
}
/// C: `#define FIX_FRACTION(a,b) (FIX(a)/(b))`
pub const fn FIX_FRACTION(a: uint, b: uint) -> uint {
    FIX(a) / b
}
/// C: `#define FIX_FRACPART(a) ((a) & FIX_MASK)`
pub const fn FIX_FRACPART(a: uint) -> uint {
    a & FIX_MASK
}

/// C: `#define SNDLVL_TO_DIST_MULT(sndlvl) (sndlvl ? ((pow(10, s_refdb->value/20)
/// / pow(10, (float)sndlvl/20)) / s_refdist->value) : 0)`
///
/// Глобалы `s_refdb`/`s_refdist` в sound.h не объявлены (живут в s_main.c),
/// поэтому их `value` передаются параметрами `refdb`/`refdist`.
pub fn SNDLVL_TO_DIST_MULT(sndlvl: i32, refdb: f32, refdist: f32) -> f32 {
    if sndlvl != 0 {
        (10f64.powf(refdb as f64 / 20.0) / 10f64.powf(sndlvl as f64 / 20.0) / refdist as f64) as f32
    } else {
        0.0
    }
}

/// C: `#define DIST_MULT_TO_SNDLVL(dist_mult) (int)(dist_mult ?
/// (20 * log10(pow(10, s_refdb->value/20)/(dist_mult * s_refdist->value))) : 0)`
///
/// Глобалы `s_refdb`/`s_refdist` см. [`SNDLVL_TO_DIST_MULT`].
pub fn DIST_MULT_TO_SNDLVL(dist_mult: f32, refdb: f32, refdist: f32) -> i32 {
    if dist_mult != 0.0 {
        (20.0 * (10f64.powf(refdb as f64 / 20.0) / (dist_mult as f64 * refdist as f64)).log10()) as i32
    } else {
        0
    }
}

/// C: `#define CLIP(x) ((x) > 32760 ? 32760 : ((x) < -32760 ? -32760 : (x)))`
/// — clipped sound at 32760 to avoid overload. Портирован для `i32`
/// (типа сэмплов `portable_samplepair_t`).
pub const fn CLIP(x: i32) -> i32 {
    if x > 32760 {
        32760
    } else if x < -32760 {
        -32760
    } else {
        x
    }
}

/// C: `#define SWAP(a, b, t) {(t) = (a); (a) = (b); (b) = (t);}` —
/// макрос-стейтмент; здесь общий `mem::swap` через `&mut`.
pub fn SWAP<T>(a: &mut T, b: &mut T) {
    std::mem::swap(a, b);
}

/// C: `#define AVG(a, b) (((a) + (b)) >> 1)`
pub const fn AVG(a: i32, b: i32) -> i32 {
    a.wrapping_add(b) >> 1
}
/// C: `#define AVG4(a, b, c, d) (((a) + (b) + (c) + (d)) >> 2)`
pub const fn AVG4(a: i32, b: i32, c: i32, d: i32) -> i32 {
    a.wrapping_add(b).wrapping_add(c).wrapping_add(d) >> 2
}

// ---- paintbuffer sizes ----

/// C: `#define PAINTBUFFER_SIZE 1024` — 44k: was 512.
/// (`#define PAINTBUFFER (g_curpaintbuffer)` — extern глобаль ниже.)
pub const PAINTBUFFER_SIZE: usize = 1024;
/// C: `#define CPAINTBUFFERS 3`
pub const CPAINTBUFFERS: usize = 3;
/// C: `#define CPAINTFILTERMEM 3`
pub const CPAINTFILTERMEM: usize = 3;
/// C: `#define CPAINTFILTERS 4` — maximum number of consecutive upsample passes per paintbuffer
pub const CPAINTFILTERS: usize = 4;

/// C: `typedef struct { int left; int right; } portable_samplepair_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct portable_samplepair_t {
    pub left: i32,
    pub right: i32,
}

/// C: `typedef struct { qboolean factive; portable_samplepair_t *pbuf;
/// int ifilter; portable_samplepair_t fltmem[CPAINTFILTERS][CPAINTFILTERMEM]; }
/// paintbuffer_t;` — sound mixing buffer.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct paintbuffer_t {
    pub factive: qboolean,
    pub pbuf: *mut portable_samplepair_t,
    pub ifilter: i32,
    pub fltmem: [[portable_samplepair_t; CPAINTFILTERMEM]; CPAINTFILTERS],
}

/// C: `typedef struct sfx_s { string name; wavdata_t *cache; int touchFrame;
/// uint hashValue; struct sfx_s *hashNext; } sfx_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct sfx_s {
    pub name: string,
    pub cache: *mut wavdata_t,
    pub touchFrame: i32,
    pub hashValue: uint,
    pub hashNext: *mut sfx_s,
}

impl Default for sfx_s {
    fn default() -> Self {
        Self {
            name: [0; MAX_STRING],
            cache: std::ptr::null_mut(),
            touchFrame: 0,
            hashValue: 0,
            hashNext: std::ptr::null_mut(),
        }
    }
}

/// C: `sfx_t`
pub type sfx_t = sfx_s;

/// C: `typedef struct { float initial_percent; float percent; float starttime;
/// float fadeouttime; float holdtime; float fadeintime; } soundfade_t;`
/// — структура затухания громкости клиентского звука.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct soundfade_t {
    pub initial_percent: f32,
    pub percent: f32,
    pub starttime: f32,
    pub fadeouttime: f32,
    pub holdtime: f32,
    pub fadeintime: f32,
}

/// C: `typedef struct { float percent; } musicfade_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct musicfade_t {
    pub percent: f32,
}

/// C: `typedef struct snd_format_s { unsigned int speed; unsigned int width;
/// unsigned int channels; } snd_format_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct snd_format_s {
    pub speed: uint,
    pub width: uint,
    pub channels: uint,
}

/// C: `snd_format_t`
pub type snd_format_t = snd_format_s;

/// C: `typedef struct { int samples; int samplepos; int sampleframes;
/// byte *buffer; qboolean initialized; snd_format_t format; } dma_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct dma_t {
    pub samples: i32,
    pub samplepos: i32,
    pub sampleframes: i32,
    pub buffer: *mut byte,
    pub initialized: qboolean,
    pub format: snd_format_t,
}

// ---- dep: voxword_t (vox.h, подключается `#include "vox.h"`) ----
// integrator: dedup — нужен размеру channel_s.words[CVOXWORDMAX].

/// C: `typedef struct voxword_s { int volume; int pitch; int start; int end;
/// int cbtrim; int fKeepCached; int samplefrac; int timecompress;
/// sfx_t *sfx; } voxword_t;` (vox.h)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct voxword_s {
    pub volume: i32,
    pub pitch: i32,
    pub start: i32,
    pub end: i32,
    pub cbtrim: i32,
    pub fKeepCached: i32,
    pub samplefrac: i32,
    pub timecompress: i32,
    pub sfx: *mut sfx_s,
}

/// C: `voxword_t`
pub type voxword_t = voxword_s;

/// C: `typedef struct { double sample; double forcedEndSample;
/// wavdata_t *pData; qboolean finished; } mixer_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct mixer_t {
    pub sample: f64,
    pub forcedEndSample: f64,
    pub pData: *mut wavdata_t,
    pub finished: qboolean,
}

/// C: `struct channel_s { ... };` — порядок полей сохранён дословно
/// (voice/channel struct). `typedef struct channel_s channel_t` — в client.h/vox.h.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct channel_s {
    pub name: [c_char; 16],
    pub sfx: *mut sfx_t,

    pub leftvol: i32,
    pub rightvol: i32,

    pub entnum: i32,
    pub entchannel: i32,
    pub origin: vec3_t,
    pub dist_mult: f32,
    pub master_vol: i32,
    pub isSentence: qboolean,
    pub basePitch: i32,
    pub pitch: f32,
    pub use_loop: qboolean,
    pub staticsound: qboolean,
    pub localsound: qboolean,
    pub pMixer: mixer_t,

    // sound culling
    pub bfirstpass: qboolean,
    pub ob_gain: f32,
    pub ob_gain_target: f32,
    pub ob_gain_inc: f32,
    pub bTraced: qboolean,
    pub radius: f32,

    // sentence mixer
    pub wordIndex: i32,
    pub currentWord: *mut mixer_t,
    pub words: [voxword_t; CVOXWORDMAX],
}

impl Default for channel_s {
    fn default() -> Self {
        Self {
            name: [0; 16],
            sfx: std::ptr::null_mut(),
            leftvol: 0,
            rightvol: 0,
            entnum: 0,
            entchannel: 0,
            origin: Vec3::default(),
            dist_mult: 0.0,
            master_vol: 0,
            isSentence: qboolean::False,
            basePitch: 0,
            pitch: 0.0,
            use_loop: qboolean::False,
            staticsound: qboolean::False,
            localsound: qboolean::False,
            pMixer: mixer_t::default(),
            bfirstpass: qboolean::False,
            ob_gain: 0.0,
            ob_gain_target: 0.0,
            ob_gain_inc: 0.0,
            bTraced: qboolean::False,
            radius: 0.0,
            wordIndex: 0,
            currentWord: std::ptr::null_mut(),
            words: [voxword_t::default(); CVOXWORDMAX],
        }
    }
}

/// C: `channel_t` (`typedef struct channel_s channel_t;`)
pub type channel_t = channel_s;

/// C: `typedef struct { vec3_t origin; vec3_t velocity; vec3_t forward;
/// vec3_t right; vec3_t up; int entnum; int waterlevel; float frametime;
/// qboolean active; qboolean inmenu; qboolean paused; qboolean streaming;
/// qboolean lerping; qboolean stream_paused; } listener_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct listener_t {
    pub origin: vec3_t,
    pub velocity: vec3_t,
    pub forward: vec3_t,
    pub right: vec3_t,
    pub up: vec3_t,

    pub entnum: i32,
    pub waterlevel: i32,
    pub frametime: f32,
    pub active: qboolean,
    pub inmenu: qboolean,
    pub paused: qboolean,
    pub streaming: qboolean,
    pub lerping: qboolean,
    pub stream_paused: qboolean,
}

/// C: `typedef struct { string current; string loopName; stream_t *stream;
/// int source; } bg_track_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct bg_track_t {
    pub current: string,
    pub loopName: string,
    pub stream: *mut stream_t,
    pub source: i32,
}

impl Default for bg_track_t {
    fn default() -> Self {
        Self {
            current: [0; MAX_STRING],
            loopName: [0; MAX_STRING],
            stream: std::ptr::null_mut(),
            source: 0,
        }
    }
}

// ---- channel limits ----

/// C: `#define MAX_DYNAMIC_CHANNELS (28 + NUM_AMBIENTS)`
pub const MAX_DYNAMIC_CHANNELS: usize = 28 + NUM_AMBIENTS;
/// C: `#define MAX_CHANNELS (128 + MAX_DYNAMIC_CHANNELS)`
/// — Scourge Of Armagon has too many static sounds on hip2m4.bsp
pub const MAX_CHANNELS: usize = 128 + MAX_DYNAMIC_CHANNELS;
/// C: `#define MAX_RAW_SAMPLES 8192`
pub const MAX_RAW_SAMPLES: usize = 8192;

// ---- extern interface (SYSTEM SPECIFIC FUNCTIONS + globals + S_*/MIX_*/DSP_*/VOX_*) ----
// Реализаций в standalone-крейте нет: декларации для линковки с C-движком.
// Неполные C-массивы (`extern T arr[];`) здесь — `[T; 0]` (размер задаёт
// определение в s_main.c/s_mix.c); адресов не брать в тестах — символов нет.

extern "C" {
    /// C: `extern byte *sndpool;`
    pub static mut sndpool: *mut byte;

    /// C: `extern portable_samplepair_t drybuffer[];`
    pub static drybuffer: [portable_samplepair_t; 0];
    /// C: `extern portable_samplepair_t paintbuffer[];`
    pub static paintbuffer: [portable_samplepair_t; 0];
    /// C: `extern portable_samplepair_t roombuffer[];`
    pub static roombuffer: [portable_samplepair_t; 0];
    /// C: `extern portable_samplepair_t temppaintbuffer[];`
    pub static temppaintbuffer: [portable_samplepair_t; 0];
    /// C: `extern portable_samplepair_t *g_curpaintbuffer;` (`#define PAINTBUFFER`)
    pub static mut g_curpaintbuffer: *mut portable_samplepair_t;
    /// C: `extern paintbuffer_t paintbuffers[];`
    pub static paintbuffers: [paintbuffer_t; 0];

    // SYSTEM SPECIFIC FUNCTIONS
    /// C: `qboolean SNDDMA_Init(void *hInst);`
    pub fn SNDDMA_Init(hInst: *mut c_void) -> qboolean;
    /// C: `int SNDDMA_GetSoundtime(void);`
    pub fn SNDDMA_GetSoundtime() -> i32;
    /// C: `void SNDDMA_Shutdown(void);`
    pub fn SNDDMA_Shutdown();
    /// C: `void SNDDMA_BeginPainting(void);`
    pub fn SNDDMA_BeginPainting();
    /// C: `void SNDDMA_Submit(void);`
    pub fn SNDDMA_Submit();

    /// C: `extern sound_t ambient_sfx[NUM_AMBIENTS];`
    pub static ambient_sfx: [sound_t; NUM_AMBIENTS];
    /// C: `extern qboolean snd_ambient;`
    pub static mut snd_ambient: qboolean;
    /// C: `extern channel_t channels[MAX_CHANNELS];`
    pub static mut channels: [channel_t; MAX_CHANNELS];
    /// C: `extern int total_channels;`
    pub static mut total_channels: i32;
    /// C: `extern int paintedtime;`
    pub static mut paintedtime: i32;
    /// C: `extern int s_rawend;`
    pub static mut s_rawend: i32;
    /// C: `extern int soundtime;`
    pub static mut soundtime: i32;
    /// C: `extern dma_t dma;`
    pub static mut dma: dma_t;
    /// C: `extern listener_t s_listener;`
    pub static mut s_listener: listener_t;
    /// C: `extern int idsp_room;`
    pub static mut idsp_room: i32;

    /// C: `extern convar_t *s_volume;`
    pub static mut s_volume: *mut convar_t;
    /// C: `extern convar_t *s_musicvolume;`
    pub static mut s_musicvolume: *mut convar_t;
    /// C: `extern convar_t *s_show;`
    pub static mut s_show: *mut convar_t;
    /// C: `extern convar_t *s_mixahead;`
    pub static mut s_mixahead: *mut convar_t;
    /// C: `extern convar_t *s_lerping;`
    pub static mut s_lerping: *mut convar_t;
    /// C: `extern convar_t *dsp_off;`
    pub static mut dsp_off: *mut convar_t;
    /// C: `extern convar_t *s_test;`
    pub static mut s_test: *mut convar_t;
    /// C: `extern convar_t *s_phs;`
    pub static mut s_phs: *mut convar_t;
    /// C: `extern convar_t *s_reverse_channels;`
    pub static mut s_reverse_channels: *mut convar_t;
    /// C: `extern convar_t *dsp_room;`
    pub static mut dsp_room: *mut convar_t;
    /// C: `extern convar_t *s_samplecount;`
    pub static mut s_samplecount: *mut convar_t;
    /// C: `extern portable_samplepair_t s_rawsamples[MAX_RAW_SAMPLES];`
    pub static s_rawsamples: [portable_samplepair_t; MAX_RAW_SAMPLES];

    /// C: `void S_InitScaletable(void);`
    pub fn S_InitScaletable();
    /// C: `wavdata_t *S_LoadSound(sfx_t *sfx);`
    pub fn S_LoadSound(sfx: *mut sfx_t) -> *mut wavdata_t;
    /// C: `float S_GetMasterVolume(void);`
    pub fn S_GetMasterVolume() -> f32;
    /// C: `float S_GetMusicVolume(void);`
    pub fn S_GetMusicVolume() -> f32;
    /// C: `void S_PrintDeviceName(void);`
    pub fn S_PrintDeviceName();
    /// C: `void S_Activate(qboolean active);`
    pub fn S_Activate(active: qboolean);

    // s_main.c
    /// C: `void S_FreeChannel(channel_t *ch);`
    pub fn S_FreeChannel(ch: *mut channel_t);

    // s_mix.c
    /// C: `int S_MixDataToDevice(channel_t *pChannel, int sampleCount, int outputRate, int outputOffset);`
    pub fn S_MixDataToDevice(pChannel: *mut channel_t, sampleCount: i32, outputRate: i32, outputOffset: i32) -> i32;
    /// C: `void MIX_ClearAllPaintBuffers(int SampleCount, qboolean clearFilters);`
    pub fn MIX_ClearAllPaintBuffers(SampleCount: i32, clearFilters: qboolean);
    /// C: `void MIX_InitAllPaintbuffers(void);`
    pub fn MIX_InitAllPaintbuffers();
    /// C: `void MIX_FreeAllPaintbuffers(void);`
    pub fn MIX_FreeAllPaintbuffers();
    /// C: `void MIX_PaintChannels(int endtime);`
    pub fn MIX_PaintChannels(endtime: i32);

    // s_load.c
    /// C: `qboolean S_TestSoundChar(const char *pch, char c);`
    pub fn S_TestSoundChar(pch: *const c_char, c: c_char) -> qboolean;
    /// C: `char *S_SkipSoundChar(const char *pch);`
    pub fn S_SkipSoundChar(pch: *const c_char) -> *mut c_char;
    /// C: `sfx_t *S_FindName(const char *name, int *pfInCache);`
    pub fn S_FindName(name: *const c_char, pfInCache: *mut i32) -> *mut sfx_t;
    /// C: `sound_t S_RegisterSound(const char *name);`
    pub fn S_RegisterSound(name: *const c_char) -> sound_t;
    /// C: `void S_FreeSound(sfx_t *sfx);`
    pub fn S_FreeSound(sfx: *mut sfx_t);

    // s_dsp.c
    /// C: `qboolean AllocDsps(void);`
    pub fn AllocDsps() -> qboolean;
    /// C: `void FreeDsps(void);`
    pub fn FreeDsps();
    /// C: `void CheckNewDspPresets(void);`
    pub fn CheckNewDspPresets();
    /// C: `void DSP_Process(int idsp, portable_samplepair_t *pbfront, int sampleCount);`
    pub fn DSP_Process(idsp: i32, pbfront: *mut portable_samplepair_t, sampleCount: i32);
    /// C: `void DSP_ClearState(void);`
    pub fn DSP_ClearState();

    /// C: `qboolean S_Init(void);`
    pub fn S_Init() -> qboolean;
    /// C: `void S_Shutdown(void);`
    pub fn S_Shutdown();
    /// C: `void S_SoundList_f(void);`
    pub fn S_SoundList_f();
    /// C: `void S_SoundInfo_f(void);`
    pub fn S_SoundInfo_f();

    /// C: `channel_t *SND_PickDynamicChannel(int entnum, int channel, sfx_t *sfx, qboolean *ignore);`
    pub fn SND_PickDynamicChannel(entnum: i32, channel: i32, sfx: *mut sfx_t, ignore: *mut qboolean) -> *mut channel_t;
    /// C: `channel_t *SND_PickStaticChannel(const vec3_t pos, sfx_t *sfx);`
    /// (`vec3_t` — массив, в C распадается в указатель.)
    pub fn SND_PickStaticChannel(pos: *const vec3_t, sfx: *mut sfx_t) -> *mut channel_t;
    /// C: `int S_GetCurrentStaticSounds(soundlist_t *pout, int size);`
    pub fn S_GetCurrentStaticSounds(pout: *mut soundlist_t, size: i32) -> i32;
    /// C: `int S_GetCurrentDynamicSounds(soundlist_t *pout, int size);`
    pub fn S_GetCurrentDynamicSounds(pout: *mut soundlist_t, size: i32) -> i32;
    /// C: `sfx_t *S_GetSfxByHandle(sound_t handle);`
    pub fn S_GetSfxByHandle(handle: sound_t) -> *mut sfx_t;
    /// C: `void S_StopSound(int entnum, int channel, const char *soundname);`
    pub fn S_StopSound(entnum: i32, channel: i32, soundname: *const c_char);
    /// C: `void S_StopAllSounds(void);`
    pub fn S_StopAllSounds();
    /// C: `void S_FreeSounds(void);`
    pub fn S_FreeSounds();

    // s_mouth.c
    /// C: `void SND_InitMouth(int entnum, int entchannel);`
    pub fn SND_InitMouth(entnum: i32, entchannel: i32);
    /// C: `void SND_MoveMouth8(channel_t *ch, wavdata_t *pSource, int count);`
    pub fn SND_MoveMouth8(ch: *mut channel_t, pSource: *mut wavdata_t, count: i32);
    /// C: `void SND_MoveMouth16(channel_t *ch, wavdata_t *pSource, int count);`
    pub fn SND_MoveMouth16(ch: *mut channel_t, pSource: *mut wavdata_t, count: i32);
    /// C: `void SND_CloseMouth(channel_t *ch);`
    pub fn SND_CloseMouth(ch: *mut channel_t);

    // s_stream.c
    /// C: `void S_StreamSoundTrack(void);`
    pub fn S_StreamSoundTrack();
    /// C: `void S_StreamBackgroundTrack(void);`
    pub fn S_StreamBackgroundTrack();
    /// C: `qboolean S_StreamGetCurrentState(char *currentTrack, char *loopTrack, fs_offset_t *position);`
    pub fn S_StreamGetCurrentState(currentTrack: *mut c_char, loopTrack: *mut c_char, position: *mut fs_offset_t) -> qboolean;
    /// C: `void S_StopBackgroundTrack(void);`
    pub fn S_StopBackgroundTrack();
    /// C: `void S_PrintBackgroundTrackState(void);`
    pub fn S_PrintBackgroundTrackState();
    /// C: `void S_FadeMusicVolume(float fadePercent);`
    pub fn S_FadeMusicVolume(fadePercent: f32);

    // s_utils.c
    /// C: `int S_ZeroCrossingAfter(wavdata_t *pWaveData, int sample);`
    pub fn S_ZeroCrossingAfter(pWaveData: *mut wavdata_t, sample: i32) -> i32;
    /// C: `int S_ZeroCrossingBefore(wavdata_t *pWaveData, int sample);`
    pub fn S_ZeroCrossingBefore(pWaveData: *mut wavdata_t, sample: i32) -> i32;
    /// C: `int S_GetOutputData(wavdata_t *pSource, void **pData, int samplePosition, int sampleCount, qboolean use_loop);`
    pub fn S_GetOutputData(pSource: *mut wavdata_t, pData: *mut *mut c_void, samplePosition: i32, sampleCount: i32, use_loop: qboolean) -> i32;
    /// C: `void S_SetSampleStart(channel_t *pChan, wavdata_t *pSource, int newPosition);`
    pub fn S_SetSampleStart(pChan: *mut channel_t, pSource: *mut wavdata_t, newPosition: i32);
    /// C: `void S_SetSampleEnd(channel_t *pChan, wavdata_t *pSource, int newEndPosition);`
    pub fn S_SetSampleEnd(pChan: *mut channel_t, pSource: *mut wavdata_t, newEndPosition: i32);
    /// C: `float S_SimpleSpline(float value);`
    pub fn S_SimpleSpline(value: f32) -> f32;

    // s_vox.c
    /// C: `void VOX_Init(void);`
    pub fn VOX_Init();
    /// C: `void VOX_Shutdown(void);`
    pub fn VOX_Shutdown();
    /// C: `void VOX_SetChanVol(channel_t *ch);`
    pub fn VOX_SetChanVol(ch: *mut channel_t);
    /// C: `void VOX_LoadSound(channel_t *pchan, const char *psz);`
    pub fn VOX_LoadSound(pchan: *mut channel_t, psz: *const c_char);
    /// C: `float VOX_ModifyPitch(channel_t *ch, float pitch);`
    pub fn VOX_ModifyPitch(ch: *mut channel_t, pitch: f32) -> f32;
    /// C: `int VOX_MixDataToDevice(channel_t *pChannel, int sampleCount, int outputRate, int outputOffset);`
    pub fn VOX_MixDataToDevice(pChannel: *mut channel_t, sampleCount: i32, outputRate: i32, outputOffset: i32) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    // Абсолютные размеры/оффсеты — x86_64 Linux (указатель 8 байт), как C gcc.
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn sizes_match_c64() {
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(align_of::<qboolean>(), 4);
        assert_eq!(size_of::<Vec3>(), 12);
        assert_eq!(size_of::<string>(), 256);
        assert_eq!(size_of::<wavdata_t>(), 40);
        assert_eq!(size_of::<soundlist_t>(), 112);
        assert_eq!(size_of::<convar_t>(), 64);
        assert_eq!(size_of::<portable_samplepair_t>(), 8);
        assert_eq!(size_of::<paintbuffer_t>(), 120);
        assert_eq!(align_of::<paintbuffer_t>(), 8);
        assert_eq!(size_of::<sfx_t>(), 280);
        assert_eq!(size_of::<soundfade_t>(), 24);
        assert_eq!(size_of::<musicfade_t>(), 4);
        assert_eq!(size_of::<snd_format_t>(), 12);
        assert_eq!(size_of::<dma_t>(), 40);
        assert_eq!(size_of::<mixer_t>(), 32);
        assert_eq!(size_of::<voxword_t>(), 40);
        // channel: words[64] * 40 = 2560 в хвосте
        assert_eq!(size_of::<channel_t>(), 2720);
        assert_eq!(align_of::<channel_t>(), 8);
        assert_eq!(size_of::<listener_t>(), 96);
        assert_eq!(size_of::<bg_track_t>(), 528);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn offsets_match_c64() {
        // paintbuffer_t
        assert_eq!(offset_of!(paintbuffer_t, factive), 0);
        assert_eq!(offset_of!(paintbuffer_t, pbuf), 8);
        assert_eq!(offset_of!(paintbuffer_t, ifilter), 16);
        assert_eq!(offset_of!(paintbuffer_t, fltmem), 20);
        // sfx_t
        assert_eq!(offset_of!(sfx_t, name), 0);
        assert_eq!(offset_of!(sfx_t, cache), 256);
        assert_eq!(offset_of!(sfx_t, touchFrame), 264);
        assert_eq!(offset_of!(sfx_t, hashValue), 268);
        assert_eq!(offset_of!(sfx_t, hashNext), 272);
        // dma_t / mixer_t
        assert_eq!(offset_of!(dma_t, buffer), 16);
        assert_eq!(offset_of!(dma_t, initialized), 24);
        assert_eq!(offset_of!(dma_t, format), 28);
        assert_eq!(offset_of!(mixer_t, sample), 0);
        assert_eq!(offset_of!(mixer_t, forcedEndSample), 8);
        assert_eq!(offset_of!(mixer_t, pData), 16);
        assert_eq!(offset_of!(mixer_t, finished), 24);
        // voxword_t
        assert_eq!(offset_of!(voxword_t, timecompress), 28);
        assert_eq!(offset_of!(voxword_t, sfx), 32);
        // channel_s — порядок полей как в C
        assert_eq!(offset_of!(channel_s, name), 0);
        assert_eq!(offset_of!(channel_s, sfx), 16);
        assert_eq!(offset_of!(channel_s, leftvol), 24);
        assert_eq!(offset_of!(channel_s, rightvol), 28);
        assert_eq!(offset_of!(channel_s, entnum), 32);
        assert_eq!(offset_of!(channel_s, entchannel), 36);
        assert_eq!(offset_of!(channel_s, origin), 40);
        assert_eq!(offset_of!(channel_s, dist_mult), 52);
        assert_eq!(offset_of!(channel_s, master_vol), 56);
        assert_eq!(offset_of!(channel_s, isSentence), 60);
        assert_eq!(offset_of!(channel_s, basePitch), 64);
        assert_eq!(offset_of!(channel_s, pitch), 68);
        assert_eq!(offset_of!(channel_s, use_loop), 72);
        assert_eq!(offset_of!(channel_s, staticsound), 76);
        assert_eq!(offset_of!(channel_s, localsound), 80);
        assert_eq!(offset_of!(channel_s, pMixer), 88);
        assert_eq!(offset_of!(channel_s, bfirstpass), 120);
        assert_eq!(offset_of!(channel_s, ob_gain), 124);
        assert_eq!(offset_of!(channel_s, ob_gain_target), 128);
        assert_eq!(offset_of!(channel_s, ob_gain_inc), 132);
        assert_eq!(offset_of!(channel_s, bTraced), 136);
        assert_eq!(offset_of!(channel_s, radius), 140);
        assert_eq!(offset_of!(channel_s, wordIndex), 144);
        assert_eq!(offset_of!(channel_s, currentWord), 152);
        assert_eq!(offset_of!(channel_s, words), 160);
        assert_eq!(offset_of!(channel_s, words) + 64 * size_of::<voxword_t>(), size_of::<channel_s>());
        // listener_t / bg_track_t
        assert_eq!(offset_of!(listener_t, up), 48);
        assert_eq!(offset_of!(listener_t, entnum), 60);
        assert_eq!(offset_of!(listener_t, waterlevel), 64);
        assert_eq!(offset_of!(listener_t, frametime), 68);
        assert_eq!(offset_of!(listener_t, active), 72);
        assert_eq!(offset_of!(listener_t, stream_paused), 92);
        assert_eq!(offset_of!(bg_track_t, loopName), 256);
        assert_eq!(offset_of!(bg_track_t, stream), 512);
        assert_eq!(offset_of!(bg_track_t, source), 520);
        // dep: wavdata_t / soundlist_t / convar_t
        assert_eq!(offset_of!(wavdata_t, loopStart), 4);
        assert_eq!(offset_of!(wavdata_t, buffer), 24);
        assert_eq!(offset_of!(wavdata_t, size), 32);
        assert_eq!(offset_of!(soundlist_t, entnum), 64);
        assert_eq!(offset_of!(soundlist_t, origin), 68);
        assert_eq!(offset_of!(soundlist_t, looping), 88);
        assert_eq!(offset_of!(soundlist_t, samplePos), 96);
        assert_eq!(offset_of!(convar_t, value), 20);
        assert_eq!(offset_of!(convar_t, next), 24);
        assert_eq!(offset_of!(convar_t, modified), 36);
        assert_eq!(offset_of!(convar_t, description), 56);
    }

    #[test]
    fn defaults_are_zero() {
        let p = paintbuffer_t::default();
        assert_eq!(p.factive, qboolean::False);
        assert!(p.pbuf.is_null());
        assert_eq!(p.ifilter, 0);
        assert_eq!(p.fltmem[3][2], portable_samplepair_t::default());

        let s = sfx_t::default();
        assert!(s.name.iter().all(|&c| c == 0));
        assert!(s.cache.is_null() && s.hashNext.is_null());
        assert_eq!((s.touchFrame, s.hashValue), (0, 0));

        let d = dma_t::default();
        assert_eq!((d.samples, d.samplepos, d.sampleframes), (0, 0, 0));
        assert!(d.buffer.is_null());
        assert_eq!(d.initialized, qboolean::False);
        assert_eq!(d.format, snd_format_t::default());

        let m = mixer_t::default();
        assert_eq!((m.sample, m.forcedEndSample), (0.0, 0.0));
        assert!(m.pData.is_null() && m.finished == qboolean::False);

        let ch = channel_t::default();
        assert!(ch.name.iter().all(|&c| c == 0));
        assert!(ch.sfx.is_null() && ch.currentWord.is_null());
        assert_eq!((ch.leftvol, ch.rightvol, ch.entnum, ch.entchannel), (0, 0, 0, 0));
        assert_eq!(ch.origin, Vec3::default());
        assert_eq!((ch.dist_mult, ch.master_vol, ch.basePitch, ch.pitch), (0.0, 0, 0, 0.0));
        assert_eq!(ch.isSentence, qboolean::False);
        assert_eq!(ch.radius, 0.0);
        assert_eq!(ch.wordIndex, 0);
        assert_eq!(ch.words.len(), CVOXWORDMAX);
        assert_eq!(ch.words[63], voxword_t::default());
        assert!(ch.words[0].sfx.is_null());

        let l = listener_t::default();
        assert_eq!(l.origin, Vec3::default());
        assert_eq!(l.up, Vec3::default());
        assert_eq!((l.entnum, l.waterlevel, l.frametime), (0, 0, 0.0));
        assert_eq!(l.active, qboolean::False);
        assert_eq!(l.stream_paused, qboolean::False);

        let bg = bg_track_t::default();
        assert!(bg.current.iter().all(|&c| c == 0));
        assert!(bg.stream.is_null());
        assert_eq!(bg.source, 0);

        let f = soundfade_t::default();
        assert_eq!(
            (f.initial_percent, f.percent, f.starttime, f.fadeouttime, f.holdtime, f.fadeintime),
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        );
        assert_eq!(musicfade_t::default().percent, 0.0);
        assert_eq!(qboolean::default(), qboolean::False);
    }

    #[test]
    fn channel_fields_roundtrip() {
        let mut ch = channel_t::default();
        ch.leftvol = 200;
        ch.rightvol = 100;
        ch.entnum = 42;
        ch.entchannel = 3;
        ch.origin = Vec3::new(1.5, -2.5, 3.5);
        ch.dist_mult = 0.25;
        ch.master_vol = 255;
        ch.isSentence = qboolean::True;
        ch.basePitch = 110;
        ch.pitch = 1.1;
        ch.use_loop = qboolean::True;
        ch.pMixer.sample = 123.5;
        ch.ob_gain = 0.5;
        ch.radius = SND_RADIUS_MAX;
        ch.wordIndex = 7;
        ch.words[7].volume = 125;
        ch.words[7].pitch = 90;

        assert_eq!((ch.leftvol, ch.rightvol), (200, 100));
        assert_eq!((ch.origin.x, ch.origin.y, ch.origin.z), (1.5, -2.5, 3.5));
        assert_eq!(ch.isSentence, qboolean::True);
        assert_eq!(bool::from(ch.use_loop), true);
        assert_eq!(ch.pMixer.sample, 123.5);
        assert_eq!(ch.radius, 240.0);
        assert_eq!((ch.words[7].volume, ch.words[7].pitch), (125, 90));
    }

    #[test]
    fn consts_match_c() {
        assert_eq!(SND_LOCALSOUND, 1 << 9);
        assert_eq!(SND_STOP_LOOPING, 1 << 10);
        assert_eq!((SOUND_11k, SOUND_16k, SOUND_22k, SOUND_32k, SOUND_44k), (11025, 16000, 22050, 32000, 44100));
        assert_eq!(SOUND_DMA_SPEED, SOUND_44k);
        assert_eq!(SND_TRACE_UPDATE_MAX, 2);
        assert_eq!(SND_RADIUS_MAX, 240.0);
        assert_eq!(SND_RADIUS_MIN, 24.0);
        assert_eq!(SND_OBSCURED_LOSS_DB, -2.70);
        assert_eq!(SND_GAIN_COMP_EXP_MAX, 2.5);
        assert_eq!(SND_GAIN_FADE_TIME, 0.25);
        assert_eq!(SND_GAIN_COMP_EXP_MIN, 0.8);
        assert_eq!(SND_GAIN_COMP_THRESH, 0.5);
        assert_eq!((SND_DB_MAX, SND_DB_MED, SND_DB_MIN), (140.0, 90.0, 60.0));
        assert_eq!(SND_GAIN_PLAYER_WEAPON_DB, 2.0);
        assert_eq!(FIX_BITS, 28);
        assert_eq!(FIX_SCALE, 1 << 28);
        assert_eq!(FIX_MASK, (1u32 << 28) - 1);
        assert_eq!(PAINTBUFFER_SIZE, 1024);
        assert_eq!((CPAINTBUFFERS, CPAINTFILTERMEM, CPAINTFILTERS), (3, 3, 4));
        assert_eq!(NUM_AMBIENTS, 4);
        assert_eq!(MAX_DYNAMIC_CHANNELS, 28 + NUM_AMBIENTS);
        assert_eq!(MAX_CHANNELS, 128 + MAX_DYNAMIC_CHANNELS);
        assert_eq!(MAX_CHANNELS, 160);
        assert_eq!(MAX_RAW_SAMPLES, 8192);
        assert_eq!(CVOXWORDMAX, 64);
        assert_eq!(MAX_STRING, 256);
        assert_eq!(qboolean::False as i32, 0);
        assert_eq!(qboolean::True as i32, 1);
        assert_eq!(FALSE, qboolean::False);
        assert_eq!(TRUE, qboolean::True);
    }

    #[test]
    fn macro_helpers_match_c() {
        // FIX_*
        assert_eq!(FIX_FLOAT(1.0), FIX_SCALE as i32);
        assert_eq!(FIX_FLOAT(0.5), (FIX_SCALE / 2) as i32);
        assert_eq!(FIX(1), 1 << 28);
        assert_eq!(FIX(0), 0);
        assert_eq!(FIX_INTPART(FIX(3)), 3);
        assert_eq!(FIX_FRACTION(1, 2), (1 << 28) / 2);
        assert_eq!(FIX_FRACPART(FIX(2) | 0x123), 0x123);
        // CLIP: note clipped at 32760 to avoid overload
        assert_eq!(CLIP(40000), 32760);
        assert_eq!(CLIP(-40000), -32760);
        assert_eq!(CLIP(32760), 32760);
        assert_eq!(CLIP(-32760), -32760);
        assert_eq!(CLIP(123), 123);
        // AVG / AVG4
        assert_eq!(AVG(10, 20), 15);
        assert_eq!(AVG(-3, 3), 0);
        assert_eq!(AVG4(4, 8, 12, 16), 10);
        // SWAP
        let (mut a, mut b) = (1i32, 2i32);
        SWAP(&mut a, &mut b);
        assert_eq!((a, b), (2, 1));
        // SNDLVL <-> DIST_MULT (s_refdb/s_refdist параметрами)
        assert_eq!(SNDLVL_TO_DIST_MULT(0, 90.0, 100.0), 0.0);
        let d = SNDLVL_TO_DIST_MULT(90, 90.0, 100.0);
        assert!((d - 0.01).abs() < 1e-6, "d={d}");
        assert_eq!(DIST_MULT_TO_SNDLVL(0.0, 90.0, 1.0), 0);
        let lvl = DIST_MULT_TO_SNDLVL(1.0, 90.0, 1.0);
        assert!((89..=90).contains(&lvl), "lvl={lvl}");
        assert_eq!(SND_DB_MED, 90.0);
    }

    #[test]
    fn extern_array_lengths_are_as_declared() {
        // Только типы/длины известных массивов; сами extern-символы не трогаем
        // (в standalone-крейте реализаций нет — линковать нечего).
        assert_eq!(size_of::<[sound_t; NUM_AMBIENTS]>(), 4 * 4);
        assert_eq!(size_of::<[portable_samplepair_t; MAX_RAW_SAMPLES]>(), 8192 * 8);
    }
}
