//! Порт `xash3d/common/r_efx.h` (195 строк) — efx API (temporary entities / particles / beams).
//!
//! Соответствие C → Rust:
//! - все структуры — `#[repr(C)]`, порядок/типы полей как в C;
//!   `int` → [`c_int`], `float` → [`c_float`], `short` → [`c_short`],
//!   `char` → [`c_char`], `unsigned char` → [`c_uchar`],
//!   `float *` → `*mut c_float` (в C не `const`), `char *` → `*mut c_char`;
//! - каждый function-pointer → `Option<unsafe extern "C" fn(...)>`
//!   (в C nullable-указатель; `Option` сохраняет размер указателя и
//!   делает отсутствие колбэка явным `None`). Nested-колбэки-параметры
//!   (`R_AllocParticle`, `R_Projectile`, `R_UserTracerParticle`,
//!   `CL_TentEntAllocCustom`) — тоже `Option<...>` (в C могут быть NULL);
//! - typedef-колбэков в заголовке нет, отдельные alias'ы для сигнатур
//!   не вводятся — сигнатуры пишутся inline в полях, как в C.
//!
//! # SAFETY
//! Все поля-колбэки ([`efx_api_t`], [`TEMPENTITY::hitcallback`],
//! [`TEMPENTITY::callback`]) — `unsafe extern "C" fn`. Вызывающий обязан:
//! - проверять `Some(...)` перед вызовом (в C — non-null проверка);
//! - передавать валидные указатели на время вызова: небазовые
//!   `*mut c_float` векторы (минимум 3 `float` там, где C ждёт `vec3_t`),
//!   живые `TEMPENTITY`/`particle_s`/`cl_entity_s`/`model_s`/`BEAM`/`dlight_t`,
//!   валидную NUL-терминированную строку для `Draw_DecalIndexFromName`;
//! - вызываемая сторона обязана соблюдать C ABI и не хранить
//!   переданные указатели дольше вызова, если C-сторона этого не делает.
//!
//! Закомментированный в C блок `gTracerColors[]` (reference only,
//! строки 39–57 оригинала) не портируется: в C это комментарий, не код.
//! Include guard `R_EFX_H` не портируется.
//!
//! Dep-типы (`particle_s`, `beam_s`, `dlight_s`, `cl_entity_s`,
//! `model_s`, `pmtrace_s`) нужны в основном только за указателями,
//! поэтому здесь — локальные минимальные opaque-заглушки, помеченные
//! `dedup` (полные определения живут в их владельческих заголовках:
//! `particledef.h`, `beamdef.h`, `dlight.h`, `cl_entity.h`).
//! Исключение — `cl_entity_t entity` в [`TEMPENTITY`] идёт по значению:
//! из-за zero-size заглушки размер `TEMPENTITY` меньше C-оригинала
//! (offsets всех полей до `entity` включительно совпадают; см. NEEDS).

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_float, c_int, c_short, c_uchar};

// ---- vec3_t (mathlib.h / xash3d_types.h) — DEDUP wave1D: canonical xtypes ----
// DEDUP wave1D: canonical `Vec3{x,y,z:f32}` repr(C) + `vec3_t = Vec3` из
// xtypes — идентичны локальным (та же форма полей/`new`; локальные
// `From<[f32;3]>`/`From<Vec3> for [f32;3]` 1-в-1 повторяли канон через
// `from_array`/`to_array`). Локальные определение и impl'ы удалены,
// лишних inherent-impl сверх канона нет.
pub use xtypes::{Vec3, vec3_t};

// ---- opaque pointer-only stubs (integrator: dedup) ----

macro_rules! opaque {
    ($name:ident, $c:literal) => {
        #[doc = concat!("Opaque placeholder for C `", $c, "` (integrator: dedup).")]
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}

opaque!(particle_s, "struct particle_s");
opaque!(beam_s, "struct beam_s");
opaque!(dlight_s, "struct dlight_s");
opaque!(cl_entity_s, "struct cl_entity_s");
opaque!(model_s, "struct model_s");
opaque!(pmtrace_s, "struct pmtrace_s");

/// C: `typedef struct particle_s particle_t;` (dedup).
pub type particle_t = particle_s;
/// C: `typedef struct beam_s BEAM;` (dedup).
pub type BEAM = beam_s;
/// C: `typedef struct dlight_s dlight_t;` (dedup).
pub type dlight_t = dlight_s;
/// C: `typedef struct cl_entity_s cl_entity_t;` (dedup).
pub type cl_entity_t = cl_entity_s;

// ---- consts ----

/// C: `#define TENTPRIORITY_LOW 0`
pub const TENTPRIORITY_LOW: c_int = 0;
/// C: `#define TENTPRIORITY_HIGH 1`
pub const TENTPRIORITY_HIGH: c_int = 1;

/// C: `#define FTENT_NONE 0x00000000` (TEMPENTITY flags)
pub const FTENT_NONE: c_int = 0x0000_0000;
/// C: `#define FTENT_SINEWAVE 0x00000001`
pub const FTENT_SINEWAVE: c_int = 0x0000_0001;
/// C: `#define FTENT_GRAVITY 0x00000002`
pub const FTENT_GRAVITY: c_int = 0x0000_0002;
/// C: `#define FTENT_ROTATE 0x00000004`
pub const FTENT_ROTATE: c_int = 0x0000_0004;
/// C: `#define FTENT_SLOWGRAVITY 0x00000008`
pub const FTENT_SLOWGRAVITY: c_int = 0x0000_0008;
/// C: `#define FTENT_SMOKETRAIL 0x00000010`
pub const FTENT_SMOKETRAIL: c_int = 0x0000_0010;
/// C: `#define FTENT_COLLIDEWORLD 0x00000020`
pub const FTENT_COLLIDEWORLD: c_int = 0x0000_0020;
/// C: `#define FTENT_FLICKER 0x00000040`
pub const FTENT_FLICKER: c_int = 0x0000_0040;
/// C: `#define FTENT_FADEOUT 0x00000080`
pub const FTENT_FADEOUT: c_int = 0x0000_0080;
/// C: `#define FTENT_SPRANIMATE 0x00000100`
pub const FTENT_SPRANIMATE: c_int = 0x0000_0100;
/// C: `#define FTENT_HITSOUND 0x00000200`
pub const FTENT_HITSOUND: c_int = 0x0000_0200;
/// C: `#define FTENT_SPIRAL 0x00000400`
pub const FTENT_SPIRAL: c_int = 0x0000_0400;
/// C: `#define FTENT_SPRCYCLE 0x00000800`
pub const FTENT_SPRCYCLE: c_int = 0x0000_0800;
/// C: `#define FTENT_COLLIDEALL 0x00001000` — will collide with world and slideboxes
pub const FTENT_COLLIDEALL: c_int = 0x0000_1000;
/// C: `#define FTENT_PERSIST 0x00002000` — tent is not removed when unable to draw
pub const FTENT_PERSIST: c_int = 0x0000_2000;
/// C: `#define FTENT_COLLIDEKILL 0x00004000` — tent is removed upon collision with anything
pub const FTENT_COLLIDEKILL: c_int = 0x0000_4000;
/// C: `#define FTENT_PLYRATTACHMENT 0x00008000` — tent is attached to a player (owner)
pub const FTENT_PLYRATTACHMENT: c_int = 0x0000_8000;
/// C: `#define FTENT_SPRANIMATELOOP 0x00010000` — animating sprite doesn't die when last frame is displayed
pub const FTENT_SPRANIMATELOOP: c_int = 0x0001_0000;
/// C: `#define FTENT_SPARKSHOWER 0x00020000`
pub const FTENT_SPARKSHOWER: c_int = 0x0002_0000;
/// C: `#define FTENT_NOMODEL 0x00040000` — Doesn't have a model, never try to draw (it just triggers other things)
pub const FTENT_NOMODEL: c_int = 0x0004_0000;
/// C: `#define FTENT_CLIENTCUSTOM 0x00080000` — Must specify callback. Callback function is responsible for killing tempent and updating fields (unless other flags specify how to do things)
pub const FTENT_CLIENTCUSTOM: c_int = 0x0008_0000;
/// C: `#define FTENT_SCALE 0x00100000` — An experiment
pub const FTENT_SCALE: c_int = 0x0010_0000;

// ---- TEMPENTITY ----

/// C: `typedef struct tempent_s TEMPENTITY;` — 16 полей, порядок как в C.
///
/// В C также комментарий по полям `entity`: `baseline.origin` — velocity,
/// `baseline.renderamt` — starting fadeout intensity,
/// `baseline.angles` — angle velocity (самих полей в `TEMPENTITY` нет,
/// это семантика полей вложенного `cl_entity_t`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct TEMPENTITY {
    /// C: `int flags` (биты `FTENT_*`)
    pub flags: c_int,
    /// C: `float die`
    pub die: c_float,
    /// C: `float frameMax`
    pub frameMax: c_float,
    /// C: `float x`
    pub x: c_float,
    /// C: `float y`
    pub y: c_float,
    /// C: `float z`
    pub z: c_float,
    /// C: `float fadeSpeed`
    pub fadeSpeed: c_float,
    /// C: `float bounceFactor`
    pub bounceFactor: c_float,
    /// C: `int hitSound`
    pub hitSound: c_int,
    /// C: `void (*hitcallback)(struct tempent_s *ent, struct pmtrace_s *ptr)`
    pub hitcallback: Option<unsafe extern "C" fn(*mut TEMPENTITY, *mut pmtrace_s)>,
    /// C: `void (*callback)(struct tempent_s *ent, float frametime, float currenttime)`
    pub callback:
        Option<unsafe extern "C" fn(*mut TEMPENTITY, c_float, c_float)>,
    /// C: `TEMPENTITY *next`
    pub next: *mut TEMPENTITY,
    /// C: `int priority` (`TENTPRIORITY_*`)
    pub priority: c_int,
    /// C: `short clientIndex` — if attached, index of the client to stick to;
    /// if COLLIDEALL, index of the client to ignore.
    /// TENTS with FTENT_PLYRATTACHMENT MUST set the clientindex!
    pub clientIndex: c_short,
    /// C: `vec3_t tentOffset` — if attached, client origin + tentOffset = tent origin.
    pub tentOffset: vec3_t,
    /// C: `cl_entity_t entity` (dedup: opaque-заглушка, размер C не повторяет)
    pub entity: cl_entity_t,
}

/// C: `struct tempent_s` — tag-name alias of [`TEMPENTITY`].
pub type tempent_s = TEMPENTITY;

// ---- efx_api_t ----

/// C: `typedef struct efx_api_s efx_api_t;` — 74 function-pointer поля,
/// порядок и сигнатуры как в C (см. SAFETY в доке модуля).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct efx_api_t {
    pub R_AllocParticle: Option<
        unsafe extern "C" fn(
            Option<unsafe extern "C" fn(*mut particle_s, c_float)>,
        ) -> *mut particle_t,
    >,
    pub R_BlobExplosion: Option<unsafe extern "C" fn(*mut c_float)>,
    pub R_Blood: Option<
        unsafe extern "C" fn(*mut c_float, *mut c_float, c_int, c_int),
    >,
    pub R_BloodSprite: Option<
        unsafe extern "C" fn(*mut c_float, c_int, c_int, c_int, c_float),
    >,
    pub R_BloodStream: Option<
        unsafe extern "C" fn(*mut c_float, *mut c_float, c_int, c_int),
    >,
    pub R_BreakModel: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            *mut c_float,
            c_float,
            c_float,
            c_int,
            c_int,
            c_char,
        ),
    >,
    pub R_Bubbles: Option<
        unsafe extern "C" fn(*mut c_float, *mut c_float, c_float, c_int, c_int, c_float),
    >,
    pub R_BubbleTrail: Option<
        unsafe extern "C" fn(*mut c_float, *mut c_float, c_float, c_int, c_int, c_float),
    >,
    pub R_BulletImpactParticles: Option<unsafe extern "C" fn(*mut c_float)>,
    pub R_EntityParticles: Option<unsafe extern "C" fn(*mut cl_entity_s)>,
    pub R_Explosion: Option<
        unsafe extern "C" fn(*mut c_float, c_int, c_float, c_float, c_int),
    >,
    pub R_FizzEffect:
        Option<unsafe extern "C" fn(*mut cl_entity_s, c_int, c_int)>,
    pub R_FireField: Option<
        unsafe extern "C" fn(*mut c_float, c_int, c_int, c_int, c_int, c_float),
    >,
    pub R_FlickerParticles: Option<unsafe extern "C" fn(*mut c_float)>,
    pub R_FunnelSprite:
        Option<unsafe extern "C" fn(*mut c_float, c_int, c_int)>,
    pub R_Implosion: Option<
        unsafe extern "C" fn(*mut c_float, c_float, c_int, c_float),
    >,
    pub R_LargeFunnel: Option<unsafe extern "C" fn(*mut c_float, c_int)>,
    pub R_LavaSplash: Option<unsafe extern "C" fn(*mut c_float)>,
    pub R_MultiGunshot: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            *mut c_float,
            c_int,
            c_int,
            *mut c_int,
        ),
    >,
    pub R_MuzzleFlash: Option<unsafe extern "C" fn(*mut c_float, c_int)>,
    pub R_ParticleBox: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_uchar,
            c_uchar,
            c_uchar,
            c_float,
        ),
    >,
    pub R_ParticleBurst: Option<
        unsafe extern "C" fn(*mut c_float, c_int, c_int, c_float),
    >,
    pub R_ParticleExplosion: Option<unsafe extern "C" fn(*mut c_float)>,
    pub R_ParticleExplosion2:
        Option<unsafe extern "C" fn(*mut c_float, c_int, c_int)>,
    pub R_ParticleLine: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_uchar,
            c_uchar,
            c_uchar,
            c_float,
        ),
    >,
    pub R_PlayerSprites:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int)>,
    pub R_Projectile: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_int,
            c_int,
            c_int,
            Option<unsafe extern "C" fn(*mut TEMPENTITY, *mut pmtrace_s)>,
        ),
    >,
    pub R_RicochetSound: Option<unsafe extern "C" fn(*mut c_float)>,
    pub R_RicochetSprite: Option<
        unsafe extern "C" fn(*mut c_float, *mut model_s, c_float, c_float),
    >,
    pub R_RocketFlare: Option<unsafe extern "C" fn(*mut c_float)>,
    pub R_RocketTrail:
        Option<unsafe extern "C" fn(*mut c_float, *mut c_float, c_int)>,
    pub R_RunParticleEffect: Option<
        unsafe extern "C" fn(*mut c_float, *mut c_float, c_int, c_int),
    >,
    pub R_ShowLine:
        Option<unsafe extern "C" fn(*mut c_float, *mut c_float)>,
    pub R_SparkEffect: Option<
        unsafe extern "C" fn(*mut c_float, c_int, c_int, c_int),
    >,
    pub R_SparkShower: Option<unsafe extern "C" fn(*mut c_float)>,
    pub R_SparkStreaks: Option<
        unsafe extern "C" fn(*mut c_float, c_int, c_int, c_int),
    >,
    pub R_Spray: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_int,
            c_int,
            c_int,
            c_int,
            c_int,
        ),
    >,
    pub R_Sprite_Explode:
        Option<unsafe extern "C" fn(*mut TEMPENTITY, c_float, c_int)>,
    pub R_Sprite_Smoke:
        Option<unsafe extern "C" fn(*mut TEMPENTITY, c_float)>,
    pub R_Sprite_Spray: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_int,
            c_int,
            c_int,
            c_int,
        ),
    >,
    pub R_Sprite_Trail: Option<
        unsafe extern "C" fn(
            c_int,
            *mut c_float,
            *mut c_float,
            c_int,
            c_int,
            c_float,
            c_float,
            c_float,
            c_int,
            c_float,
        ),
    >,
    pub R_Sprite_WallPuff:
        Option<unsafe extern "C" fn(*mut TEMPENTITY, c_float)>,
    pub R_StreakSplash: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_int,
            c_int,
            c_float,
            c_int,
            c_int,
        ),
    >,
    pub R_TracerEffect:
        Option<unsafe extern "C" fn(*mut c_float, *mut c_float)>,
    pub R_UserTracerParticle: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_float,
            c_int,
            c_float,
            c_uchar,
            Option<unsafe extern "C" fn(*mut particle_s)>,
        ),
    >,
    pub R_TracerParticles: Option<
        unsafe extern "C" fn(*mut c_float, *mut c_float, c_float) -> *mut particle_t,
    >,
    pub R_TeleportSplash: Option<unsafe extern "C" fn(*mut c_float)>,
    pub R_TempSphereModel: Option<
        unsafe extern "C" fn(*mut c_float, c_float, c_float, c_int, c_int),
    >,
    pub R_TempModel: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            *mut c_float,
            c_float,
            c_int,
            c_int,
        ) -> *mut TEMPENTITY,
    >,
    pub R_DefaultSprite: Option<
        unsafe extern "C" fn(*mut c_float, c_int, c_float) -> *mut TEMPENTITY,
    >,
    pub R_TempSprite: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_float,
            c_int,
            c_int,
            c_int,
            c_float,
            c_float,
            c_int,
        ) -> *mut TEMPENTITY,
    >,
    pub Draw_DecalIndex: Option<unsafe extern "C" fn(c_int) -> c_int>,
    pub Draw_DecalIndexFromName:
        Option<unsafe extern "C" fn(*mut c_char) -> c_int>,
    pub R_DecalShoot: Option<
        unsafe extern "C" fn(c_int, c_int, c_int, *mut c_float, c_int),
    >,
    pub R_AttachTentToPlayer: Option<
        unsafe extern "C" fn(c_int, c_int, c_float, c_float),
    >,
    pub R_KillAttachedTents: Option<unsafe extern "C" fn(c_int)>,
    pub R_BeamCirclePoints: Option<
        unsafe extern "C" fn(
            c_int,
            *mut c_float,
            *mut c_float,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
            c_float,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
        ) -> *mut BEAM,
    >,
    pub R_BeamEntPoint: Option<
        unsafe extern "C" fn(
            c_int,
            *mut c_float,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
            c_float,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
        ) -> *mut BEAM,
    >,
    pub R_BeamEnts: Option<
        unsafe extern "C" fn(
            c_int,
            c_int,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
            c_float,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
        ) -> *mut BEAM,
    >,
    pub R_BeamFollow: Option<
        unsafe extern "C" fn(
            c_int,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
            c_float,
            c_float,
        ) -> *mut BEAM,
    >,
    pub R_BeamKill: Option<unsafe extern "C" fn(c_int)>,
    pub R_BeamLightning: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
            c_float,
        ) -> *mut BEAM,
    >,
    pub R_BeamPoints: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut c_float,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
            c_float,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
        ) -> *mut BEAM,
    >,
    pub R_BeamRing: Option<
        unsafe extern "C" fn(
            c_int,
            c_int,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
            c_float,
            c_int,
            c_float,
            c_float,
            c_float,
            c_float,
        ) -> *mut BEAM,
    >,
    pub CL_AllocDlight:
        Option<unsafe extern "C" fn(c_int) -> *mut dlight_t>,
    pub CL_AllocElight:
        Option<unsafe extern "C" fn(c_int) -> *mut dlight_t>,
    pub CL_TempEntAlloc: Option<
        unsafe extern "C" fn(*mut c_float, *mut model_s) -> *mut TEMPENTITY,
    >,
    pub CL_TempEntAllocNoModel: Option<
        unsafe extern "C" fn(*mut c_float) -> *mut TEMPENTITY,
    >,
    pub CL_TempEntAllocHigh: Option<
        unsafe extern "C" fn(*mut c_float, *mut model_s) -> *mut TEMPENTITY,
    >,
    pub CL_TentEntAllocCustom: Option<
        unsafe extern "C" fn(
            *mut c_float,
            *mut model_s,
            c_int,
            Option<unsafe extern "C" fn(*mut TEMPENTITY, c_float, c_float)>,
        ) -> *mut TEMPENTITY,
    >,
    pub R_GetPackedColor:
        Option<unsafe extern "C" fn(*mut c_short, c_short)>,
    pub R_LookupColor: Option<
        unsafe extern "C" fn(c_uchar, c_uchar, c_uchar) -> c_short,
    >,
    pub R_DecalRemoveAll: Option<unsafe extern "C" fn(c_int)>,
    pub R_FireCustomDecal: Option<
        unsafe extern "C" fn(c_int, c_int, c_int, *mut c_float, c_int, c_float),
    >,
}

/// C: `struct efx_api_s` — tag-name alias of [`efx_api_t`].
pub type efx_api_s = efx_api_t;
