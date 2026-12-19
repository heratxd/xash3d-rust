//! Порт `xash3d/engine/common/mod_local.h` (147 строк) — внутренние
//! структуры загрузчика моделей: список WAD, список листьев для box-
//! россыпи, статическое состояние мира ([`world_static_t`]), константы
//! epsilon/hue/model flags, `extern`-глобалы и сигнатуры функций
//! `model.c` (32 шт.) и `mod_studio.c` (8 шт.).
//!
//! Соответствие C → Rust:
//! - структуры → `#[repr(C)]` struct, порядок/имена/типы полей как в C
//!   (64-бит: `wadlist_s` = 8196, `leaflist_s` = 56,
//!   `world_static_t` = 2240 байт; см. тесты на offset'ы);
//! - `int` → [`c_int`], `short` → [`c_short`], `unsigned int`/`uint` →
//!   [`c_uint`], `size_t` → `usize`, `char` → [`c_char`], `void *` →
//!   `*mut c_void`, `const char *` → `*const c_char`;
//! - параметр C-вида `vec3_t p` (массив затухает в указатель) →
//!   `*const vec_t`/`*mut vec_t`; параметр `vec3_t arr[MAX_MAP_HULLS]` →
//!   `*mut vec3_t`;
//! - свободные функции и глобалы заголовка — `extern "C"` блок внизу
//!   (реализации живут в `model.c`/`mod_studio.c`, не в этом крейте).
//!
//! Dep-типы из включённых заголовков — локальные минимальные, помечены
//! `integrator: dedup`: базовые алиасы и `qboolean`/`color24`/`uint`/
//! `MAX_MAP_HULLS` портированы точно (маленькие), а типы, встречающиеся
//! здесь только за указателями (`model_s`, `mleaf_s`, `mnode_s`,
//! `msurface_s`, `mextrasurf_s`, `hull_s`, `edict_s`, `convar_s`), —
//! opaque-заглушки нулевого размера (полные определения — в
//! `common/com_model.h`, `engine/edict.h`, `engine/common/crtlib.h`).
//! Исключения: `cache_user_s` (одно поле `void *data`) и `modtype_t`
//! портированы целиком — они тоже малы и возвращаются/принимаются
//! сигнатурами по значению либо нужны для `Mod_CacheCheck`.
//!
//! Макросы C:
//! - `LM_SAMPLE_SIZE` — [`LM_SAMPLE_SIZE`](crate::LM_SAMPLE_SIZE)
//!   (доступ к `world.lm_sample_size` через extern-глобалку);
//! - `SURF_INFO(surf, mod)` / `INFO_SURF(surf, mod)` НЕ портированы как
//!   Rust-макросы: им нужны реальные поля `model_t::cache.data` и
//!   `model_t::surfaces` плюс настоящий размер `mextrasurf_t`, а здесь
//!   `model_t`/`mextrasurf_t` — opaque dedup-заглушки. Формулы оригинала:
//!   `SURF_INFO = (mextrasurf_t *)mod->cache.data + (surf - mod->surfaces)`,
//!   `INFO_SURF = mod->surfaces + (surf - (mextrasurf_t *)mod->cache.data)`.
//!   Интегратор: добавить после dedup `model_t` из `com_model.h` (см. NEEDS).
//!
//! Include guard `MOD_LOCAL_H` не перенесён.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::os::raw::{c_char, c_int, c_short, c_uint, c_void};

// =====================================================================
// Базовые типы (integrator: dedup)
// =====================================================================

/// integrator: dedup — C (`common/xash3d_types.h`): `typedef unsigned char byte;`
pub type byte = u8;
/// integrator: dedup — C: `typedef float vec_t;`
pub type vec_t = f32;
/// integrator: dedup — C: `typedef vec_t vec3_t[3];`
pub type vec3_t = [vec_t; 3];

/// integrator: dedup — C: `typedef enum { false, true } qboolean;`
/// (C++-сборка: `typedef int qboolean;` — тоже 4 байта).
/// `#[repr(C)]`-enum размера 4 байта, НЕ `bool` (1 байт): иначе
/// `overflowed`/`loading`/… и все последующие offset'ы разошлись бы с C.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}

/// integrator: dedup — C enum variant: `false` (значение 0).
pub const FALSE: qboolean = qboolean::False;
/// integrator: dedup — C enum variant: `true` (значение 1).
pub const TRUE: qboolean = qboolean::True;

impl From<bool> for qboolean {
    fn from(b: bool) -> Self {
        if b {
            qboolean::True
        } else {
            qboolean::False
        }
    }
}

impl From<qboolean> for bool {
    fn from(q: qboolean) -> Self {
        q == qboolean::True
    }
}

/// integrator: dedup — C (`engine/common/common.h`): `typedef unsigned int uint;`
pub type uint = c_uint;

/// integrator: dedup — C (`common/const.h`):
/// `typedef struct { byte r, g, b; } color24;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct color24 {
    pub r: byte,
    pub g: byte,
    pub b: byte,
}

/// integrator: dedup — C (`common/bspfile.h`): `#define MAX_MAP_HULLS 4`
pub const MAX_MAP_HULLS: usize = 4;

// =====================================================================
// Типы из com_model.h (integrator: dedup)
// =====================================================================

/// integrator: dedup — C: `typedef enum { mod_bad=-1, mod_brush, mod_sprite,
/// mod_alias, mod_studio } modtype_t;`
/// Портирован целиком: возвращается [`Mod_GetType`] по значению.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum modtype_t {
    #[default]
    mod_bad = -1,
    mod_brush,
    mod_sprite,
    mod_alias,
    mod_studio,
}

/// integrator: dedup — C (`common/com_model.h`):
/// `typedef struct cache_user_s { void *data; } cache_user_t;`
/// Портирован целиком (одно поле), нужен сигнатурам `Mod_CacheCheck` /
/// `Mod_LoadCacheFile` и формуле `SURF_INFO` (`mod->cache.data`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct cache_user_s {
    /// C: `void *data;` — extradata
    pub data: *mut c_void,
}

/// integrator: dedup — C-typedef alias: `typedef struct cache_user_s cache_user_t;`
pub type cache_user_t = cache_user_s;

// ---- opaque pointer-only stubs (integrator: dedup) ----

macro_rules! opaque {
    ($name:ident) => {
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}

/// integrator: dedup — C (`com_model.h`): `struct model_s` / `model_t`
/// (opaque, только за указателями; полное определение — там же).
opaque!(model_s);
/// integrator: dedup — C-typedef alias: `typedef struct model_s model_t;`
pub type model_t = model_s;

/// integrator: dedup — C (`com_model.h`): `struct mleaf_s` / `mleaf_t` (opaque).
opaque!(mleaf_s);
/// integrator: dedup — C-typedef alias: `typedef struct mleaf_s mleaf_t;`
pub type mleaf_t = mleaf_s;

/// integrator: dedup — C (`com_model.h`): `struct mnode_s` / `mnode_t` (opaque).
opaque!(mnode_s);
/// integrator: dedup — C-typedef alias: `typedef struct mnode_s mnode_t;`
pub type mnode_t = mnode_s;

/// integrator: dedup — C (`com_model.h`): `struct msurface_s` / `msurface_t` (opaque).
opaque!(msurface_s);
/// integrator: dedup — C-typedef alias: `typedef struct msurface_s msurface_t;`
pub type msurface_t = msurface_s;

/// integrator: dedup — C (`com_model.h`): `struct mextrasurf_s` / `mextrasurf_t` (opaque).
opaque!(mextrasurf_s);
/// integrator: dedup — C-typedef alias: `typedef struct mextrasurf_s mextrasurf_t;`
pub type mextrasurf_t = mextrasurf_s;

/// integrator: dedup — C (`com_model.h`): `struct hull_s` / `hull_t` (opaque).
opaque!(hull_s);
/// integrator: dedup — C-typedef alias: `typedef struct hull_s hull_t;`
pub type hull_t = hull_s;

/// integrator: dedup — C (`engine/edict.h`): `struct edict_s` / `edict_t` (opaque).
opaque!(edict_s);
/// integrator: dedup — C-typedef alias: `typedef struct edict_s edict_t;`
pub type edict_t = edict_s;

/// integrator: dedup — C (`engine/common/crtlib.h`): `struct convar_s` /
/// `convar_t` (opaque; extern `mod_studiocache` — только указатель).
opaque!(convar_s);
/// integrator: dedup — C-typedef alias: `typedef struct convar_s convar_t;`
pub type convar_t = convar_s;

// =====================================================================
// Константы mod_local.h
// =====================================================================

/// C: `#define DIST_EPSILON (1.0f / 32.0f)` — 1/32 epsilon to keep floating point happy
pub const DIST_EPSILON: f32 = 1.0 / 32.0;
/// C: `#define FRAC_EPSILON (1.0f / 1024.0f)`
pub const FRAC_EPSILON: f32 = 1.0 / 1024.0;
/// C: `#define BACKFACE_EPSILON 0.01f`
pub const BACKFACE_EPSILON: f32 = 0.01;
/// C: `#define MAX_BOX_LEAFS 256`
pub const MAX_BOX_LEAFS: c_int = 256;
/// C: `#define DVIS_PVS 0`
pub const DVIS_PVS: c_int = 0;
/// C: `#define DVIS_PHS 1`
pub const DVIS_PHS: c_int = 1;
/// C: `#define ANIM_CYCLE 2`
pub const ANIM_CYCLE: c_int = 2;

/// C: `#define SUIT_HUE_START 192` — remapping info
pub const SUIT_HUE_START: c_int = 192;
/// C: `#define SUIT_HUE_END 223`
pub const SUIT_HUE_END: c_int = 223;
/// C: `#define PLATE_HUE_START 160`
pub const PLATE_HUE_START: c_int = 160;
/// C: `#define PLATE_HUE_END 191`
pub const PLATE_HUE_END: c_int = 191;

/// C: `#define MODEL_CONVEYOR BIT(0)` — model flags (stored in `model_t->flags`),
/// `BIT(n)` = `1U << n` (`common.h`).
pub const MODEL_CONVEYOR: c_uint = 1 << 0;
/// C: `#define MODEL_HAS_ORIGIN BIT(1)`
pub const MODEL_HAS_ORIGIN: c_uint = 1 << 1;
/// C: `#define MODEL_LIQUID BIT(2)` — model has only point hull
pub const MODEL_LIQUID: c_uint = 1 << 2;

/// C: `#define LM_SAMPLE_SIZE world.lm_sample_size` — lightmap resolution.
/// В C это не константа, а доступ к полю глобалки [`world`]; здесь —
/// `macro_rules!` с тем же телом (расширение требует `unsafe`-контекста
/// из-за `static mut`).
#[macro_export]
macro_rules! LM_SAMPLE_SIZE {
    () => {
        unsafe { $crate::world.lm_sample_size }
    };
}

// =====================================================================
// Внутренние структуры загрузчика моделей (полные определения из mod_local.h)
// =====================================================================

/// C: `typedef struct wadlist_s { char wadnames[256][32]; int count; } wadlist_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct wadlist_s {
    /// C: `char wadnames[256][32];`
    pub wadnames: [[c_char; 32]; 256],
    /// C: `int count;`
    pub count: c_int,
}

/// C-typedef alias: `typedef struct wadlist_s wadlist_t;`
pub type wadlist_t = wadlist_s;

impl Default for wadlist_s {
    fn default() -> Self {
        // Вручную: большой массив не покрыт derive(Default) на старых компиляторах.
        wadlist_s {
            wadnames: [[0; 32]; 256],
            count: 0,
        }
    }
}

/// C: `typedef struct leaflist_s { ... } leaflist_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct leaflist_s {
    /// C: `int count;`
    pub count: c_int,
    /// C: `int maxcount;`
    pub maxcount: c_int,
    /// C: `qboolean overflowed;`
    pub overflowed: qboolean,
    /// C: `short *list;`
    pub list: *mut c_short,
    /// C: `vec3_t mins, maxs;`
    pub mins: vec3_t,
    pub maxs: vec3_t,
    /// C: `int topnode;` — for overflows where each leaf can't be stored individually
    pub topnode: c_int,
}

/// C-typedef alias: `typedef struct leaflist_s leaflist_t;`
pub type leaflist_t = leaflist_s;

/// C: `typedef struct { ... } world_static_t;` (анонимная структура, тега нет).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct world_static_t {
    /// C: `int version;` — bsp version
    pub version: c_int,
    /// C: `int mapversion;` — map version (a key-value in worldspawn settings)
    pub mapversion: c_int,
    /// C: `uint checksum;` — current map checksum
    pub checksum: uint,
    /// C: `int load_sequence;` — increase each map change
    pub load_sequence: c_int,
    /// C: `vec3_t hull_sizes[MAX_MAP_HULLS];` — actual hull sizes
    pub hull_sizes: [vec3_t; MAX_MAP_HULLS],
    /// C: `msurface_t **draw_surfaces;` — used for sorting translucent surfaces
    pub draw_surfaces: *mut *mut msurface_t,
    /// C: `int max_surfaces;` — max surfaces per submodel (for all models)
    pub max_surfaces: c_int,
    /// C: `size_t visdatasize;` — actual size of the visdata
    pub visdatasize: usize,
    /// C: `size_t litdatasize;` — actual size of the lightdata
    pub litdatasize: usize,
    /// C: `size_t vecdatasize;` — actual size of the deluxdata
    pub vecdatasize: usize,
    /// C: `size_t entdatasize;` — actual size of the entity string
    pub entdatasize: usize,
    /// C: `size_t texdatasize;` — actual size of the textures lump
    pub texdatasize: usize,
    /// C: `qboolean loading;` — true if worldmodel is loading
    pub loading: qboolean,
    /// C: `qboolean sky_sphere;` — true when quake sky-sphere is used
    pub sky_sphere: qboolean,
    /// C: `qboolean has_mirrors;` — one or more brush models contain reflective textures
    pub has_mirrors: qboolean,
    /// C: `int lm_sample_size;` — defaulting to 16 (BSP31 uses 8)
    pub lm_sample_size: c_int,
    /// C: `int block_size;` — lightmap blocksize
    pub block_size: c_int,
    /// C: `color24 *deluxedata;` — deluxemap data pointer
    pub deluxedata: *mut color24,
    /// C: `char message[2048];` — just for debug
    pub message: [c_char; 2048],
    /// C: `vec3_t mins;` — real accuracy world bounds
    pub mins: vec3_t,
    /// C: `vec3_t maxs;`
    pub maxs: vec3_t,
    /// C: `vec3_t size;`
    pub size: vec3_t,
}

impl Default for world_static_t {
    fn default() -> Self {
        // Вручную: `message[2048]` не покрыт derive(Default) на старых компиляторах.
        world_static_t {
            version: 0,
            mapversion: 0,
            checksum: 0,
            load_sequence: 0,
            hull_sizes: [[0.0; 3]; MAX_MAP_HULLS],
            draw_surfaces: std::ptr::null_mut(),
            max_surfaces: 0,
            visdatasize: 0,
            litdatasize: 0,
            vecdatasize: 0,
            entdatasize: 0,
            texdatasize: 0,
            loading: qboolean::default(),
            sky_sphere: qboolean::default(),
            has_mirrors: qboolean::default(),
            lm_sample_size: 0,
            block_size: 0,
            deluxedata: std::ptr::null_mut(),
            message: [0; 2048],
            mins: [0.0; 3],
            maxs: [0.0; 3],
            size: [0.0; 3],
        }
    }
}

// =====================================================================
// Extern-глобалы и функции (model.c / mod_studio.c)
// =====================================================================

extern "C" {
    /// C: `extern world_static_t world;`
    pub static mut world: world_static_t;
    /// C: `extern byte *com_studiocache;`
    pub static mut com_studiocache: *mut byte;
    /// C: `extern model_t *loadmodel;`
    pub static mut loadmodel: *mut model_t;
    /// C: `extern convar_t *mod_studiocache;`
    pub static mut mod_studiocache: *mut convar_t;
    /// C: `extern int bmodel_version;` — only actual during loading
    pub static mut bmodel_version: c_int;

    // ---- model.c ----

    /// C: `void Mod_Init(void);`
    pub fn Mod_Init();
    /// C: `void Mod_ClearAll(qboolean keep_playermodel);`
    pub fn Mod_ClearAll(keep_playermodel: qboolean);
    /// C: `void Mod_Shutdown(void);`
    pub fn Mod_Shutdown();
    /// C: `void Mod_ClearUserData(void);`
    pub fn Mod_ClearUserData();
    /// C: `void Mod_PrintBSPFileSizes(void);`
    pub fn Mod_PrintBSPFileSizes();
    /// C: `void Mod_SetupHulls(vec3_t mins[MAX_MAP_HULLS], vec3_t maxs[MAX_MAP_HULLS]);`
    pub fn Mod_SetupHulls(mins: *mut vec3_t, maxs: *mut vec3_t);
    /// C: `void Mod_GetBounds(int handle, vec3_t mins, vec3_t maxs);`
    pub fn Mod_GetBounds(handle: c_int, mins: *mut vec_t, maxs: *mut vec_t);
    /// C: `void Mod_GetFrames(int handle, int *numFrames);`
    pub fn Mod_GetFrames(handle: c_int, numFrames: *mut c_int);
    /// C: `void Mod_LoadWorld(const char *name, uint *checksum, qboolean multiplayer);`
    pub fn Mod_LoadWorld(name: *const c_char, checksum: *mut uint, multiplayer: qboolean);
    /// C: `void Mod_FreeUnused(void);`
    pub fn Mod_FreeUnused();
    /// C: `void *Mod_Calloc(int number, size_t size);`
    pub fn Mod_Calloc(number: c_int, size: usize) -> *mut c_void;
    /// C: `void *Mod_CacheCheck(struct cache_user_s *c);`
    pub fn Mod_CacheCheck(c: *mut cache_user_s) -> *mut c_void;
    /// C: `void Mod_LoadCacheFile(const char *path, struct cache_user_s *cu);`
    pub fn Mod_LoadCacheFile(path: *const c_char, cu: *mut cache_user_s);
    /// C: `void *Mod_Extradata(model_t *mod);`
    pub fn Mod_Extradata(model: *mut model_t) -> *mut c_void;
    /// C: `model_t *Mod_FindName(const char *name, qboolean create);`
    pub fn Mod_FindName(name: *const c_char, create: qboolean) -> *mut model_t;
    /// C: `model_t *Mod_LoadModel(model_t *mod, qboolean world);`
    pub fn Mod_LoadModel(model: *mut model_t, is_world: qboolean) -> *mut model_t;
    /// C: `model_t *Mod_ForName(const char *name, qboolean world);`
    pub fn Mod_ForName(name: *const c_char, is_world: qboolean) -> *mut model_t;
    /// C: `qboolean Mod_RegisterModel(const char *name, int index);`
    pub fn Mod_RegisterModel(name: *const c_char, index: c_int) -> qboolean;
    /// C: `int Mod_PointLeafnum(const vec3_t p);`
    pub fn Mod_PointLeafnum(p: *const vec_t) -> c_int;
    /// C: `byte *Mod_LeafPVS(mleaf_t *leaf, model_t *model);`
    pub fn Mod_LeafPVS(leaf: *mut mleaf_t, model: *mut model_t) -> *mut byte;
    /// C: `byte *Mod_LeafPHS(mleaf_t *leaf, model_t *model);`
    pub fn Mod_LeafPHS(leaf: *mut mleaf_t, model: *mut model_t) -> *mut byte;
    /// C: `mleaf_t *Mod_PointInLeaf(const vec3_t p, mnode_t *node);`
    pub fn Mod_PointInLeaf(p: *const vec_t, node: *mut mnode_t) -> *mut mleaf_t;
    /// C: `void Mod_TesselatePolygon(msurface_t *surf, model_t *mod, float tessSize);`
    pub fn Mod_TesselatePolygon(surf: *mut msurface_t, model: *mut model_t, tessSize: f32);
    /// C: `int Mod_BoxLeafnums(const vec3_t mins, const vec3_t maxs, short *list, int listsize, int *lastleaf);`
    pub fn Mod_BoxLeafnums(
        mins: *const vec_t,
        maxs: *const vec_t,
        list: *mut c_short,
        listsize: c_int,
        lastleaf: *mut c_int,
    ) -> c_int;
    /// C: `qboolean Mod_BoxVisible(const vec3_t mins, const vec3_t maxs, const byte *visbits);`
    pub fn Mod_BoxVisible(mins: *const vec_t, maxs: *const vec_t, visbits: *const byte) -> qboolean;
    /// C: `void Mod_BuildSurfacePolygons(msurface_t *surf, mextrasurf_t *info);`
    pub fn Mod_BuildSurfacePolygons(surf: *mut msurface_t, info: *mut mextrasurf_t);
    /// C: `void Mod_AmbientLevels(const vec3_t p, byte *pvolumes);`
    pub fn Mod_AmbientLevels(p: *const vec_t, pvolumes: *mut byte);
    /// C: `byte *Mod_CompressVis(const byte *in, size_t *size);`
    pub fn Mod_CompressVis(input: *const byte, size: *mut usize) -> *mut byte;
    /// C: `byte *Mod_DecompressVis(const byte *in);`
    pub fn Mod_DecompressVis(input: *const byte) -> *mut byte;
    /// C: `modtype_t Mod_GetType(int handle);`
    pub fn Mod_GetType(handle: c_int) -> modtype_t;
    /// C: `model_t *Mod_Handle(int handle);`
    pub fn Mod_Handle(handle: c_int) -> *mut model_t;
    /// C: `struct wadlist_s *Mod_WadList(void);`
    pub fn Mod_WadList() -> *mut wadlist_s;

    // ---- mod_studio.c ----

    /// C: `void Mod_InitStudioAPI(void);`
    pub fn Mod_InitStudioAPI();
    /// C: `void Mod_InitStudioHull(void);`
    pub fn Mod_InitStudioHull();
    /// C: `void Mod_ResetStudioAPI(void);`
    pub fn Mod_ResetStudioAPI();
    /// C: `qboolean Mod_GetStudioBounds(const char *name, vec3_t mins, vec3_t maxs);`
    pub fn Mod_GetStudioBounds(name: *const c_char, mins: *mut vec_t, maxs: *mut vec_t) -> qboolean;
    /// C: `void Mod_StudioGetAttachment(const edict_t *e, int iAttachment, float *org, float *ang);`
    pub fn Mod_StudioGetAttachment(
        e: *const edict_t,
        iAttachment: c_int,
        org: *mut f32,
        ang: *mut f32,
    );
    /// C: `void Mod_GetBonePosition(const edict_t *e, int iBone, float *org, float *ang);`
    pub fn Mod_GetBonePosition(e: *const edict_t, iBone: c_int, org: *mut f32, ang: *mut f32);
    /// C: `hull_t *Mod_HullForStudio(model_t *m, float frame, int seq, vec3_t ang, vec3_t org, vec3_t size, byte *pcnt, byte *pbl, int *hitboxes, edict_t *ed);`
    pub fn Mod_HullForStudio(
        m: *mut model_t,
        frame: f32,
        seq: c_int,
        ang: *mut vec_t,
        org: *mut vec_t,
        size: *mut vec_t,
        pcnt: *mut byte,
        pbl: *mut byte,
        hitboxes: *mut c_int,
        ed: *mut edict_t,
    ) -> *mut hull_t;
    /// C: `int Mod_HitgroupForStudioHull(int index);`
    pub fn Mod_HitgroupForStudioHull(index: c_int) -> c_int;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn constants_match_c() {
        assert_eq!(DIST_EPSILON, 1.0 / 32.0);
        assert_eq!(FRAC_EPSILON, 1.0 / 1024.0);
        assert_eq!(BACKFACE_EPSILON, 0.01);
        assert_eq!(MAX_BOX_LEAFS, 256);
        assert_eq!(DVIS_PVS, 0);
        assert_eq!(DVIS_PHS, 1);
        assert_eq!(ANIM_CYCLE, 2);
        assert_eq!(SUIT_HUE_START, 192);
        assert_eq!(SUIT_HUE_END, 223);
        assert_eq!(PLATE_HUE_START, 160);
        assert_eq!(PLATE_HUE_END, 191);
        assert_eq!(MODEL_CONVEYOR, 1 << 0);
        assert_eq!(MODEL_HAS_ORIGIN, 1 << 1);
        assert_eq!(MODEL_LIQUID, 1 << 2);
        assert_eq!(MAX_MAP_HULLS, 4);
    }

    #[test]
    fn qboolean_is_4_bytes() {
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(qboolean::False as c_int, 0);
        assert_eq!(qboolean::True as c_int, 1);
        assert_eq!(bool::from(FALSE), false);
        assert_eq!(bool::from(TRUE), true);
    }

    #[test]
    fn modtype_values() {
        assert_eq!(modtype_t::mod_bad as c_int, -1);
        assert_eq!(modtype_t::mod_brush as c_int, 0);
        assert_eq!(modtype_t::mod_sprite as c_int, 1);
        assert_eq!(modtype_t::mod_alias as c_int, 2);
        assert_eq!(modtype_t::mod_studio as c_int, 3);
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn layouts_64bit() {
        // wadlist_s: 256*32 + int count
        assert_eq!(size_of::<wadlist_s>(), 8196);
        assert_eq!(offset_of!(wadlist_s, count), 8192);
        assert_eq!(align_of::<wadlist_s>(), 4);

        // leaflist_s: count, maxcount, overflowed(qboolean), pad, list, mins, maxs, topnode, pad
        assert_eq!(size_of::<leaflist_s>(), 56);
        assert_eq!(offset_of!(leaflist_s, list), 16);
        assert_eq!(offset_of!(leaflist_s, mins), 24);
        assert_eq!(offset_of!(leaflist_s, maxs), 36);
        assert_eq!(offset_of!(leaflist_s, topnode), 48);

        // world_static_t
        assert_eq!(size_of::<world_static_t>(), 2240);
        assert_eq!(align_of::<world_static_t>(), 8);
        assert_eq!(offset_of!(world_static_t, hull_sizes), 16);
        assert_eq!(offset_of!(world_static_t, draw_surfaces), 64);
        assert_eq!(offset_of!(world_static_t, visdatasize), 80);
        assert_eq!(offset_of!(world_static_t, loading), 120);
        assert_eq!(offset_of!(world_static_t, lm_sample_size), 132);
        assert_eq!(offset_of!(world_static_t, deluxedata), 144);
        assert_eq!(offset_of!(world_static_t, message), 152);
        assert_eq!(offset_of!(world_static_t, mins), 2200);
        assert_eq!(offset_of!(world_static_t, maxs), 2212);
        assert_eq!(offset_of!(world_static_t, size), 2224);

        // color24 / cache_user_s
        assert_eq!(size_of::<color24>(), 3);
        assert_eq!(size_of::<cache_user_s>(), 8);
    }

    #[test]
    fn defaults_are_zero() {
        let w = wadlist_s::default();
        assert_eq!(w.count, 0);
        assert_eq!(w.wadnames[255][31], 0);
        let l = leaflist_s::default();
        assert_eq!(l.overflowed, FALSE);
        assert!(l.list.is_null());
        let s = world_static_t::default();
        assert_eq!(s.version, 0);
        assert_eq!(s.checksum, 0);
        assert_eq!(s.hull_sizes.len(), MAX_MAP_HULLS);
        assert!(s.draw_surfaces.is_null());
        assert!(s.deluxedata.is_null());
        assert_eq!(s.message[2047], 0);
        assert_eq!(s.loading, FALSE);
    }
}
