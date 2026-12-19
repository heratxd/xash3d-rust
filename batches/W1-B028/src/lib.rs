//! Порт `xash3d/common/render_api.h` (262 строки) — интерфейс рендера Xash3D.
//!
//! Оригинал: версия интерфейса 35, константы `PARM_*`, enum'ы skybox /
//! текстур / флагов текстур, структуры [`modelstate_t`] и [`decallist_t`],
//! таблица экспортов движка [`render_api_t`] (55 function-pointer полей)
//! и таблица колбэков клиента [`render_interface_t`] (версия + 9 полей).
//! Порядок полей в обеих таблицах — точно как в C (важно для ABI):
//! новые функции в C можно добавлять только в конец (версия заморожена на 35).
//!
//! Соответствие C → Rust:
//! - `int`/`long`/`size_t`/`unsigned int`/`float` →
//!   [`c_int`]/[`c_long`]/[`usize`]/[`c_uint`]/[`c_float`],
//!   `const char *` → `*const c_char`, `char *` → `*mut c_char`;
//! - каждый function-pointer → `Option<unsafe extern "C" fn(..)>`:
//!   в C указатель может быть `NULL`, а `Option<fn>` занимает ровно
//!   один указатель (`None` == `NULL`), размер/выравнивание не меняются;
//! - единственный variadic в файле, `Host_Error(const char *, ...)`,
//!   портирован как `unsafe extern "C" fn(*const c_char, ...)`.
//!
//! # SAFETY
//! Все поля-колбэки — `unsafe extern "C" fn`. Вызывающий обязан:
//! - проверять `Some(..)` перед вызовом (в C — проверка на `NULL`);
//! - передавать валидные (non-null, выровненные, живые на время вызова)
//!   C-строки и указатели аргументов; для буферов — объём не меньше
//!   заявленного `size`/`width*height` и т.д.;
//! - вызываемая сторона обязана соблюдать C ABI; `Host_Error` —
//!   variadic: аргументы после формата должны соответствовать
//!   форматной строке точно как в C (`va_list`-контракт).
//!
//! Dep-типы из соседних заголовков инлайнены локально минимально и
//! помечены `integrator: dedup` (полные определения — у владельцев):
//! `byte`/`vec3_t`/`qboolean`/`color24`/`lightstyle_t`/`dlight_t`.
//! Типы, нужные в этом файле только за указателями, — opaque-заглушки
//! (см. ниже); их полные определения живут в владельческих заголовках.
//!
//! Не портированы function-like макросы `SURF_INFO`/`INFO_SURF`:
//! они требуют полных `mextrasurf_t`/`model_s` (поля `cache.data`,
//! `surfaces`) из `com_model.h`, которых в этом заголовке нет.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_float, c_int, c_long, c_uint, c_void};

// ---- dep-типы соседних заголовков (integrator: dedup) ----

// DEDUP wave1E: канон xtypes (идентично локальному `byte = u8`).
pub use xtypes::byte;

/// C (`xash3d_types.h`): `typedef vec_t vec3_t[3];` где `vec_t = float`.
/// DEDUP wave1E: kept-local — C-массив `[f32; 3]` против канонического
/// struct `Vec3{x,y,z}` в xtypes (код/тесты используют `[0.0; 3]`-литералы).
pub type vec3_t = [f32; 3];

// DEDUP wave1E: канон xtypes — тот же 4-байтный `#[repr(C)]`-enum
// `False=0`/`True=1`, `Default=False`, `From<bool>`↔`From<qboolean> for bool`;
// `FALSE`/`TRUE` сохранены как алиасы канонических `QFALSE`/`QTRUE`.
pub use xtypes::qboolean;
pub use xtypes::{QFALSE as FALSE, QTRUE as TRUE};

/// C (`const.h`): `typedef struct { byte r, g, b; } color24;`
/// DEDUP wave1E: kept-local — именованная struct `{r,g,b}` против
/// плоского алиаса `[u8; 3]` канона xtypes.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct color24 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// C (`lightstyle.h`): `lightstyle_t`, полный, малым объёмом
/// (integrator: dedup).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct lightstyle_t {
    pub pattern: [c_char; 256],
    pub map: [f32; 256],
    pub length: c_int,
    pub value: f32,
    pub interp: qboolean, // allow to interpolate this lightstyle
    pub time: f32,
}

impl Default for lightstyle_t {
    fn default() -> Self {
        // массивы >32 не реализуют Default через derive
        lightstyle_t {
            pattern: [0; 256],
            map: [0.0; 256],
            length: 0,
            value: 0.0,
            interp: qboolean::False,
            time: 0.0,
        }
    }
}

/// C (`dlight.h`): `dlight_t`, полный, малым объёмом (integrator: dedup).
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct dlight_t {
    pub origin: vec3_t,
    pub radius: f32,
    pub color: color24,
    pub die: f32,      // stop lighting after this time
    pub decay: f32,    // drop this each second
    pub minlight: f32, // don't add when contributing less
    pub key: c_int,
    pub dark: qboolean, // subtracts light instead of adding
}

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

/// C: `typedef struct beam_s BEAM;` — в этом файле только за указателями.
pub type BEAM = beam_s;
opaque!(beam_s, "struct beam_s");
/// C: `typedef struct particle_s particle_t;`.
pub type particle_t = particle_s;
opaque!(particle_s, "struct particle_s");
opaque!(cl_entity_s, "struct cl_entity_s");
opaque!(model_s, "struct model_s");
opaque!(efrag_s, "struct efrag_s");
opaque!(decal_s, "struct decal_s");
opaque!(msurface_s, "struct msurface_s");
opaque!(mstudiotex_s, "struct mstudiotex_s");
opaque!(ref_overview_s, "struct ref_overview_s");
opaque!(ref_params_s, "struct ref_params_s");

// ---- константы файла ----

/// C: `#define CL_RENDER_INTERFACE_VERSION 35`
pub const CL_RENDER_INTERFACE_VERSION: c_int = 35;
/// C: `#define MAX_STUDIO_DECALS 4096` (+ unused space of BSP decals)
pub const MAX_STUDIO_DECALS: c_int = 4096;

// render info parms (C comment: all parms with prefix 'TEX_' receive
// arg as texnum; otherwise arg is not used)
// reserved: 15

/// C: `PARM_TEX_WIDTH`
pub const PARM_TEX_WIDTH: c_int = 1;
/// C: `PARM_TEX_HEIGHT`
pub const PARM_TEX_HEIGHT: c_int = 2;
/// C: `PARM_TEX_SRC_WIDTH`
pub const PARM_TEX_SRC_WIDTH: c_int = 3;
/// C: `PARM_TEX_SRC_HEIGHT`
pub const PARM_TEX_SRC_HEIGHT: c_int = 4;
/// C: `PARM_TEX_SKYBOX` (second arg as skybox ordering num)
pub const PARM_TEX_SKYBOX: c_int = 5;
/// C: `PARM_TEX_SKYTEXNUM` (skytexturenum for quake sky)
pub const PARM_TEX_SKYTEXNUM: c_int = 6;
/// C: `PARM_TEX_LIGHTMAP` (second arg as number 0 - 128)
pub const PARM_TEX_LIGHTMAP: c_int = 7;
/// C: `PARM_TEX_TARGET`
pub const PARM_TEX_TARGET: c_int = 8;
/// C: `PARM_TEX_TEXNUM`
pub const PARM_TEX_TEXNUM: c_int = 9;
/// C: `PARM_TEX_FLAGS`
pub const PARM_TEX_FLAGS: c_int = 10;
/// C: `PARM_TEX_TYPE`
pub const PARM_TEX_TYPE: c_int = 11;
/// C: `PARM_TEX_CACHEFRAME` (compare with worldmodel->needload)
pub const PARM_TEX_CACHEFRAME: c_int = 12;
/// C: `PARM_TEX_GLFORMAT` (get a texture GL-format)
pub const PARM_TEX_GLFORMAT: c_int = 13;
/// C: `PARM_TEX_ENCODE` (custom encoding for DXT image)
pub const PARM_TEX_ENCODE: c_int = 14;
/// C: `PARM_WORLD_VERSION` (return the version of bsp)
pub const PARM_WORLD_VERSION: c_int = 16;
/// C: `PARM_SKY_SPHERE` (sky is quake sphere?)
pub const PARM_SKY_SPHERE: c_int = 17;
/// C: `PARM_MAP_HAS_MIRRORS` (current map has mirorrs)
pub const PARM_MAP_HAS_MIRRORS: c_int = 18;
/// C: `PARM_MAP_HAS_DELUXE` (map has deluxedata)
pub const PARM_MAP_HAS_DELUXE: c_int = 19;
/// C: `PARM_MAX_ENTITIES`
pub const PARM_MAX_ENTITIES: c_int = 20;
/// C: `PARM_WIDESCREEN`
pub const PARM_WIDESCREEN: c_int = 21;
/// C: `PARM_FULLSCREEN`
pub const PARM_FULLSCREEN: c_int = 22;
/// C: `PARM_SCREEN_WIDTH`
pub const PARM_SCREEN_WIDTH: c_int = 23;
/// C: `PARM_SCREEN_HEIGHT`
pub const PARM_SCREEN_HEIGHT: c_int = 24;
/// C: `PARM_CLIENT_INGAME`
pub const PARM_CLIENT_INGAME: c_int = 25;
/// C: `PARM_FEATURES` (same as movevars->features)
pub const PARM_FEATURES: c_int = 26;
/// C: `PARM_ACTIVE_TMU` (for debug)
pub const PARM_ACTIVE_TMU: c_int = 27;
/// C: `PARM_CACHEFRAME`
pub const PARM_CACHEFRAME: c_int = 28;
/// C: `PARM_MAX_IMAGE_UNITS`
pub const PARM_MAX_IMAGE_UNITS: c_int = 29;
/// C: `PARM_CLIENT_ACTIVE`
pub const PARM_CLIENT_ACTIVE: c_int = 30;
/// C: `PARM_REBUILD_GAMMA` (if true lightmaps rebuilding for gamma change)
pub const PARM_REBUILD_GAMMA: c_int = 31;

// skybox ordering (anonymous C enum -> consts)
/// C: `SKYBOX_RIGHT = 0`
pub const SKYBOX_RIGHT: c_int = 0;
/// C: `SKYBOX_BACK`
pub const SKYBOX_BACK: c_int = 1;
/// C: `SKYBOX_LEFT`
pub const SKYBOX_LEFT: c_int = 2;
/// C: `SKYBOX_FORWARD`
pub const SKYBOX_FORWARD: c_int = 3;
/// C: `SKYBOX_UP`
pub const SKYBOX_UP: c_int = 4;
/// C: `SKYBOX_DOWN`
pub const SKYBOX_DOWN: c_int = 5;

/// C: `typedef enum texType_t` (exclusive values 0..=14).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum texType_t {
    /// C: `TEX_INVALID` (free slot)
    #[default]
    TEX_INVALID = 0,
    /// C: `TEX_SYSTEM` (generated by engine)
    TEX_SYSTEM = 1,
    /// C: `TEX_NOMIP` (hud pics, menu etc)
    TEX_NOMIP = 2,
    /// C: `TEX_BRUSH` (a map texture)
    TEX_BRUSH = 3,
    /// C: `TEX_SPRITE` (sprite frames)
    TEX_SPRITE = 4,
    /// C: `TEX_STUDIO` (studio skins)
    TEX_STUDIO = 5,
    /// C: `TEX_LIGHTMAP` (lightmap textures)
    TEX_LIGHTMAP = 6,
    /// C: `TEX_DECAL` (decals)
    TEX_DECAL = 7,
    /// C: `TEX_VGUI` (vgui fonts or images)
    TEX_VGUI = 8,
    /// C: `TEX_CUBEMAP` (cubemap textures (sky))
    TEX_CUBEMAP = 9,
    /// C: `TEX_DETAIL` (detail textures)
    TEX_DETAIL = 10,
    /// C: `TEX_REMAP` (local copy of remap texture)
    TEX_REMAP = 11,
    /// C: `TEX_SCREENCOPY` (keep screen copy e.g. for mirror)
    TEX_SCREENCOPY = 12,
    /// C: `TEX_CUSTOM` (user created texture)
    TEX_CUSTOM = 13,
    /// C: `TEX_DEPTHMAP` (shadowmap texture)
    TEX_DEPTHMAP = 14,
}

/// C: `typedef enum texFlags_t` — в C используется как битмаска
/// (комбинации флагов одним enum-variant не представимы), поэтому
/// портирован как `c_int`-алиас + константы `TF_*` с теми же битами.
/// Бит 24 в C пропущен; `TF_ALPHACONTRAST` начинается с `1 << 25`.
pub type texFlags_t = c_int;

/// C: `TF_NEAREST = (1<<0)` (disable texfilter)
pub const TF_NEAREST: texFlags_t = 1 << 0;
/// C: `TF_KEEP_RGBDATA = (1<<1)` (some images keep source)
pub const TF_KEEP_RGBDATA: texFlags_t = 1 << 1;
/// C: `TF_NOFLIP_TGA = (1<<2)` (Steam background completely ignore tga attribute 0x20)
pub const TF_NOFLIP_TGA: texFlags_t = 1 << 2;
/// C: `TF_KEEP_8BIT = (1<<3)` (keep original 8-bit image (if present))
pub const TF_KEEP_8BIT: texFlags_t = 1 << 3;
/// C: `TF_NOPICMIP = (1<<4)` (ignore r_picmip resample rules)
pub const TF_NOPICMIP: texFlags_t = 1 << 4;
/// C: `TF_UNCOMPRESSED = (1<<5)` (don't compress texture in video memory)
pub const TF_UNCOMPRESSED: texFlags_t = 1 << 5;
/// C: `TF_CUBEMAP = (1<<6)` (it's cubemap texture)
pub const TF_CUBEMAP: texFlags_t = 1 << 6;
/// C: `TF_DEPTHMAP = (1<<7)` (custom texture filter used)
pub const TF_DEPTHMAP: texFlags_t = 1 << 7;
/// C: `TF_INTENSITY = (1<<8)` (monochrome intensity image)
pub const TF_INTENSITY: texFlags_t = 1 << 8;
/// C: `TF_LUMINANCE = (1<<9)` (force image to grayscale)
pub const TF_LUMINANCE: texFlags_t = 1 << 9;
/// C: `TF_SKYSIDE = (1<<10)` (this is a part of skybox)
pub const TF_SKYSIDE: texFlags_t = 1 << 10;
/// C: `TF_CLAMP = (1<<11)` (clamp texcoords to [0..1] range)
pub const TF_CLAMP: texFlags_t = 1 << 11;
/// C: `TF_NOMIPMAP = (1<<12)` (don't build mips for this image)
pub const TF_NOMIPMAP: texFlags_t = 1 << 12;
/// C: `TF_HAS_LUMA = (1<<13)` (sets by GL_UploadTexture)
pub const TF_HAS_LUMA: texFlags_t = 1 << 13;
/// C: `TF_MAKELUMA = (1<<14)` (create luma from quake texture (only q1 textures contain luma-pixels))
pub const TF_MAKELUMA: texFlags_t = 1 << 14;
/// C: `TF_NORMALMAP = (1<<15)` (is a normalmap)
pub const TF_NORMALMAP: texFlags_t = 1 << 15;
/// C: `TF_HAS_ALPHA = (1<<16)` (image has alpha (used only for GL_CreateTexture))
pub const TF_HAS_ALPHA: texFlags_t = 1 << 16;
/// C: `TF_FORCE_COLOR = (1<<17)` (force upload monochrome textures as RGB (detail textures))
pub const TF_FORCE_COLOR: texFlags_t = 1 << 17;
/// C: `TF_TEXTURE_1D = (1<<18)` (this is GL_TEXTURE_1D)
pub const TF_TEXTURE_1D: texFlags_t = 1 << 18;
/// C: `TF_BORDER = (1<<19)` (zero clamp for projected textures)
pub const TF_BORDER: texFlags_t = 1 << 19;
/// C: `TF_TEXTURE_3D = (1<<20)` (this is GL_TEXTURE_3D)
pub const TF_TEXTURE_3D: texFlags_t = 1 << 20;
/// C: `TF_STATIC = (1<<21)` (a marker for purge mechanism (not used by engine))
pub const TF_STATIC: texFlags_t = 1 << 21;
/// C: `TF_TEXTURE_RECTANGLE = (1<<22)` (this is GL_TEXTURE_RECTANGLE)
pub const TF_TEXTURE_RECTANGLE: texFlags_t = 1 << 22;
/// C: `TF_ALPHA_BORDER = (1<<23)` (clamp to (0,0,0,255) (probably no difference))
pub const TF_ALPHA_BORDER: texFlags_t = 1 << 23;
/// C: `TF_ALPHACONTRAST = (1<<25)` (special texture flags for internal usage; bit 24 пропущен)
pub const TF_ALPHACONTRAST: texFlags_t = 1 << 25;
/// C: `TF_FLOAT = (1<<26)` (float textures)
pub const TF_FLOAT: texFlags_t = 1 << 26;
/// C: `TF_NOCOMPARE = (1<<27)` (disable comparing for depth textures)
pub const TF_NOCOMPARE: texFlags_t = 1 << 27;
/// C: `TF_FLOATDATA = (1<<28)`
pub const TF_FLOATDATA: texFlags_t = 1 << 28;

// ---- структуры файла ----

/// C: `typedef struct modelstate_s { ... } modelstate_t;` — 12 байт в C.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct modelstate_t {
    pub sequence: i16,
    pub frame: i16, // 10 bits multiple by 4, should be enough
    pub blending: [u8; 2],
    pub controller: [u8; 4],
    pub body: u8,
    pub skin: u8,
}
/// C: `modelstate_s` — tag-имя той же структуры.
pub type modelstate_s = modelstate_t;

/// C: `typedef struct decallist_s { ... } decallist_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct decallist_t {
    pub position: vec3_t,
    pub name: [c_char; 64],
    pub entityIndex: i16,
    pub depth: u8,
    pub flags: u8,
    pub scale: f32,
    /// surface plane that we hit (move decals across transitions)
    pub impactPlaneNormal: vec3_t,
    pub studio_state: modelstate_t, // studio decals only
}

impl Default for decallist_t {
    fn default() -> Self {
        // массив [c_char; 64] не реализует Default через derive
        decallist_t {
            position: [0.0; 3],
            name: [0; 64],
            entityIndex: 0,
            depth: 0,
            flags: 0,
            scale: 0.0,
            impactPlaneNormal: [0.0; 3],
            studio_state: modelstate_t::default(),
        }
    }
}
/// C: `decallist_s` — tag-имя той же структуры.
pub type decallist_s = decallist_t;

/// C: `typedef struct render_api_s { ... } render_api_t;` — 55 полей-functions,
/// порядок и сигнатуры точно как в C.
///
/// SAFETY: вызывающий обязан проверить `Some(..)` перед вызовом каждого
/// поля и соблюсти контракты указателей из C (см. module-level SAFETY).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct render_api_s {
    // Get renderer info (doesn't changes engine state at all)
    /// C: `int (*RenderGetParm)( int parm, int arg );`
    pub RenderGetParm: Option<unsafe extern "C" fn(c_int, c_int) -> c_int>,
    /// C: `void (*GetDetailScaleForTexture)( int texture, float *xScale, float *yScale );`
    pub GetDetailScaleForTexture:
        Option<unsafe extern "C" fn(c_int, *mut c_float, *mut c_float)>,
    /// C: `void (*GetExtraParmsForTexture)( int texture, byte *red, byte *green, byte *blue, byte *alpha );`
    pub GetExtraParmsForTexture: Option<
        unsafe extern "C" fn(c_int, *mut u8, *mut u8, *mut u8, *mut u8),
    >,
    /// C: `lightstyle_t* (*GetLightStyle)( int number );`
    pub GetLightStyle: Option<unsafe extern "C" fn(c_int) -> *mut lightstyle_t>,
    /// C: `dlight_t* (*GetDynamicLight)( int number );`
    pub GetDynamicLight: Option<unsafe extern "C" fn(c_int) -> *mut dlight_t>,
    /// C: `dlight_t* (*GetEntityLight)( int number );`
    pub GetEntityLight: Option<unsafe extern "C" fn(c_int) -> *mut dlight_t>,
    /// C: `byte (*TextureToTexGamma)( byte color );` (software gamma support)
    pub TextureToTexGamma: Option<unsafe extern "C" fn(u8) -> u8>,
    /// C: `void (*GetBeamChains)( BEAM ***active_beams, BEAM ***free_beams, particle_t ***free_trails );`
    pub GetBeamChains: Option<
        unsafe extern "C" fn(*mut *mut *mut BEAM, *mut *mut *mut BEAM, *mut *mut *mut particle_t),
    >,

    // Set renderer info (tell engine about changes)
    /// C: `void (*R_SetCurrentEntity)( struct cl_entity_s *ent );`
    pub R_SetCurrentEntity: Option<unsafe extern "C" fn(*mut cl_entity_s)>,
    /// C: `void (*R_SetCurrentModel)( struct model_s *mod );`
    pub R_SetCurrentModel: Option<unsafe extern "C" fn(*mut model_s)>,
    /// C: `void (*GL_SetWorldviewProjectionMatrix)( const float *glmatrix );`
    pub GL_SetWorldviewProjectionMatrix:
        Option<unsafe extern "C" fn(*const c_float)>,
    /// C: `void (*R_StoreEfrags)( struct efrag_s **ppefrag, int framecount );`
    pub R_StoreEfrags: Option<unsafe extern "C" fn(*mut *mut efrag_s, c_int)>,

    // Texture tools
    /// C: `int (*GL_FindTexture)( const char *name );`
    pub GL_FindTexture: Option<unsafe extern "C" fn(*const c_char) -> c_int>,
    /// C: `const char* (*GL_TextureName)( unsigned int texnum );`
    pub GL_TextureName: Option<unsafe extern "C" fn(c_uint) -> *const c_char>,
    /// C: `const byte* (*GL_TextureData)( unsigned int texnum );` (may be NULL)
    pub GL_TextureData: Option<unsafe extern "C" fn(c_uint) -> *const u8>,
    /// C: `int (*GL_LoadTexture)( const char *name, const byte *buf, size_t size, int flags );`
    pub GL_LoadTexture: Option<
        unsafe extern "C" fn(*const c_char, *const u8, usize, c_int) -> c_int,
    >,
    /// C: `int (*GL_CreateTexture)( const char *name, int width, int height, const void *buffer, int flags );`
    pub GL_CreateTexture: Option<
        unsafe extern "C" fn(*const c_char, c_int, c_int, *const c_void, c_int) -> c_int,
    >,
    /// C: `void (*GL_SetTextureType)( unsigned int texnum, unsigned int type );`
    pub GL_SetTextureType: Option<unsafe extern "C" fn(c_uint, c_uint)>,
    /// C: `void (*GL_TextureCacheFrame)( unsigned int texnum );`
    pub GL_TextureCacheFrame: Option<unsafe extern "C" fn(c_uint)>,
    /// C: `void (*GL_FreeTexture)( unsigned int texnum );`
    pub GL_FreeTexture: Option<unsafe extern "C" fn(c_uint)>,

    // Decals manipulating (draw & remove)
    /// C: `void (*DrawSingleDecal)( struct decal_s *pDecal, struct msurface_s *fa );`
    pub DrawSingleDecal: Option<unsafe extern "C" fn(*mut decal_s, *mut msurface_s)>,
    /// C: `float* (*R_DecalSetupVerts)( struct decal_s *pDecal, struct msurface_s *surf, int texture, int *outCount );`
    pub R_DecalSetupVerts: Option<
        unsafe extern "C" fn(*mut decal_s, *mut msurface_s, c_int, *mut c_int) -> *mut c_float,
    >,
    /// C: `void (*R_EntityRemoveDecals)( struct model_s *mod );` (BSP only)
    pub R_EntityRemoveDecals: Option<unsafe extern "C" fn(*mut model_s)>,

    // AVIkit support
    /// C: `void* (*AVI_LoadVideo)( const char *filename, int ignore_hwgamma );`
    pub AVI_LoadVideo:
        Option<unsafe extern "C" fn(*const c_char, c_int) -> *mut c_void>,
    /// C: `int (*AVI_GetVideoInfo)( void *Avi, long *xres, long *yres, float *duration );`
    pub AVI_GetVideoInfo: Option<
        unsafe extern "C" fn(*mut c_void, *mut c_long, *mut c_long, *mut c_float) -> c_int,
    >,
    /// C: `int (*AVI_GetVideoFrameNumber)( void *Avi, float time );`
    pub AVI_GetVideoFrameNumber:
        Option<unsafe extern "C" fn(*mut c_void, c_float) -> c_int>,
    /// C: `byte* (*AVI_GetVideoFrame)( void *Avi, long frame );`
    pub AVI_GetVideoFrame: Option<unsafe extern "C" fn(*mut c_void, c_long) -> *mut u8>,
    /// C: `void (*AVI_UploadRawFrame)( int texture, int cols, int rows, int width, int height, const byte *data );`
    pub AVI_UploadRawFrame:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, *const u8)>,
    /// C: `void (*AVI_FreeVideo)( void *Avi );`
    pub AVI_FreeVideo: Option<unsafe extern "C" fn(*mut c_void)>,
    /// C: `int (*AVI_IsActive)( void *Avi );`
    pub AVI_IsActive: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,

    // glState related calls
    /// C: `void (*GL_Bind)( int tmu, unsigned int texnum );`
    pub GL_Bind: Option<unsafe extern "C" fn(c_int, c_uint)>,
    /// C: `void (*GL_SelectTexture)( int tmu );`
    pub GL_SelectTexture: Option<unsafe extern "C" fn(c_int)>,
    /// C: `void (*GL_LoadTextureMatrix)( const float *glmatrix );`
    pub GL_LoadTextureMatrix: Option<unsafe extern "C" fn(*const c_float)>,
    /// C: `void (*GL_TexMatrixIdentity)( void );`
    pub GL_TexMatrixIdentity: Option<unsafe extern "C" fn()>,
    /// C: `void (*GL_CleanUpTextureUnits)( int last );` (pass 0 for clear all)
    pub GL_CleanUpTextureUnits: Option<unsafe extern "C" fn(c_int)>,
    /// C: `void (*GL_TexGen)( unsigned int coord, unsigned int mode );`
    pub GL_TexGen: Option<unsafe extern "C" fn(c_uint, c_uint)>,
    /// C: `void (*GL_TextureTarget)( unsigned int target );`
    pub GL_TextureTarget: Option<unsafe extern "C" fn(c_uint)>,
    /// C: `void (*GL_TexCoordArrayMode)( unsigned int texmode );`
    pub GL_TexCoordArrayMode: Option<unsafe extern "C" fn(c_uint)>,
    /// C: `void (*GL_Reserved0)( void );` (expansion without breaking compat)
    pub GL_Reserved0: Option<unsafe extern "C" fn()>,
    /// C: `void (*GL_Reserved1)( void );`
    pub GL_Reserved1: Option<unsafe extern "C" fn()>,
    /// C: `void (*GL_Reserved2)( void );`
    pub GL_Reserved2: Option<unsafe extern "C" fn()>,
    /// C: `void (*GL_Reserved3)( void );`
    pub GL_Reserved3: Option<unsafe extern "C" fn()> ,

    // Misc renderer functions
    /// C: `void (*GL_DrawParticles)( const float *vieworg, const float *fwd, const float *rt, const float *up, unsigned int clipFlags );`
    pub GL_DrawParticles: Option<
        unsafe extern "C" fn(*const c_float, *const c_float, *const c_float, *const c_float, c_uint),
    >,
    /// C: `void (*EnvShot)( const float *vieworg, const char *name, qboolean skyshot, int shotsize );`
    pub EnvShot: Option<
        unsafe extern "C" fn(*const c_float, *const c_char, qboolean, c_int),
    >,
    /// C: `int (*COM_CompareFileTime)( const char *filename1, const char *filename2, int *iCompare );`
    pub COM_CompareFileTime: Option<
        unsafe extern "C" fn(*const c_char, *const c_char, *mut c_int) -> c_int,
    >,
    /// C: `void (*Host_Error)( const char *error, ... );` — variadic (cause Host Error).
    ///
    /// SAFETY: после формата вызывающий обязан передать аргументы
    /// точно по форматной строке (C `va_list`-контракт).
    pub Host_Error: Option<unsafe extern "C" fn(*const c_char, ...)>,
    /// C: `int (*SPR_LoadExt)( const char *szPicName, unsigned int texFlags );`
    pub SPR_LoadExt: Option<unsafe extern "C" fn(*const c_char, c_uint) -> c_int>,
    /// C: `void (*TessPolygon)( struct msurface_s *surf, struct model_s *mod, float tessSize );`
    pub TessPolygon:
        Option<unsafe extern "C" fn(*mut msurface_s, *mut model_s, c_float)>,
    /// C: `struct mstudiotex_s* (*StudioGetTexture)( struct cl_entity_s *e );`
    pub StudioGetTexture:
        Option<unsafe extern "C" fn(*mut cl_entity_s) -> *mut mstudiotex_s>,
    /// C: `const struct ref_overview_s* (*GetOverviewParms)( void );`
    pub GetOverviewParms: Option<unsafe extern "C" fn() -> *const ref_overview_s>,
    /// C: `void (*S_FadeMusicVolume)( float fadePercent );` (0-100 percents)
    pub S_FadeMusicVolume: Option<unsafe extern "C" fn(c_float)>,
    /// C: `void (*SetRandomSeed)( long lSeed );`
    pub SetRandomSeed: Option<unsafe extern "C" fn(c_long)>,
    // static allocations
    /// C: `void* (*pfnMemAlloc)( size_t cb, const char *filename, const int fileline );`
    pub pfnMemAlloc:
        Option<unsafe extern "C" fn(usize, *const c_char, c_int) -> *mut c_void>,
    /// C: `void (*pfnMemFree)( void *mem, const char *filename, const int fileline );`
    pub pfnMemFree: Option<unsafe extern "C" fn(*mut c_void, *const c_char, c_int)>,
    // find in files
    /// C: `char** (*pfnGetFilesList)( const char *pattern, int *numFiles, int gamedironly );`
    pub pfnGetFilesList: Option<
        unsafe extern "C" fn(*const c_char, *mut c_int, c_int) -> *mut *mut c_char,
    >,
    // ONLY ADD NEW FUNCTIONS TO THE END OF THIS STRUCT. INTERFACE VERSION IS FROZEN AT 35
}
/// C: `render_api_t` — typedef-алиас на `render_api_s`.
pub type render_api_t = render_api_s;

/// C: `typedef struct render_interface_s { ... } render_interface_t;`
/// — render callbacks клиента (версия + 9 полей).
///
/// SAFETY: вызывающий обязан проверить `Some(..)` перед вызовом каждого
/// поля и соблюсти контракты указателей из C (см. module-level SAFETY).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct render_interface_s {
    /// C: `int version;`
    pub version: c_int,
    /// C: `int (*GL_RenderFrame)( const struct ref_params_s *pparams, qboolean drawWorld );`
    /// (0 - use engine renderer, 1 - use custom client renderer)
    pub GL_RenderFrame:
        Option<unsafe extern "C" fn(*const ref_params_s, qboolean) -> c_int>,
    /// C: `void (*GL_BuildLightmaps)( void );`
    /// (build all the lightmaps on new level or when gamma is changed)
    pub GL_BuildLightmaps: Option<unsafe extern "C" fn()>,
    /// C: `void (*GL_OrthoBounds)( const float *mins, const float *maxs );`
    /// (setup map bounds for ortho-projection in dev_overview mode)
    pub GL_OrthoBounds: Option<unsafe extern "C" fn(*const c_float, *const c_float)>,
    /// C: `void (*R_StudioDecalShoot)( int decalTexture, struct cl_entity_s *ent, const float *start, const float *pos, int flags, modelstate_t *state );`
    pub R_StudioDecalShoot: Option<
        unsafe extern "C" fn(
            c_int,
            *mut cl_entity_s,
            *const c_float,
            *const c_float,
            c_int,
            *mut modelstate_t,
        ),
    >,
    /// C: `int (*R_CreateStudioDecalList)( decallist_t *pList, int count, qboolean changelevel );`
    pub R_CreateStudioDecalList: Option<
        unsafe extern "C" fn(*mut decallist_t, c_int, qboolean) -> c_int,
    >,
    /// C: `void (*R_ClearStudioDecals)( void );`
    /// (clear decals by engine request)
    pub R_ClearStudioDecals: Option<unsafe extern "C" fn()>,
    /// C: `qboolean (*R_SpeedsMessage)( char *out, size_t size );`
    pub R_SpeedsMessage: Option<unsafe extern "C" fn(*mut c_char, usize) -> qboolean>,
    /// C: `qboolean (*R_DrawCubemapView)( const float *origin, const float *angles, int size );`
    pub R_DrawCubemapView: Option<
        unsafe extern "C" fn(*const c_float, *const c_float, c_int) -> qboolean,
    >,
    /// C: `void (*Mod_ProcessUserData)( struct model_s *mod, qboolean create, const byte *buffer );`
    pub Mod_ProcessUserData:
        Option<unsafe extern "C" fn(*mut model_s, qboolean, *const u8)>,
}
/// C: `render_interface_t` — typedef-алиас на `render_interface_s`.
pub type render_interface_t = render_interface_s;
