//! Порт `xash3d/common/triangleapi.h` (62 строки) — triangle API.
//!
//! Оригинал: enum [`TRICULLSTYLE`] (2 значения), константа
//! `TRI_API_VERSION` (= 1), 8 кодов примитивов (`TRI_TRIANGLES` ..
//! `TRI_POINTS`) и одна структура `triangleapi_s` / [`triangleapi_t`] —
//! `version` + 19 указателей на C-функции.
//!
//! Соответствие C → Rust:
//! - `int` → [`c_int`], `float` → [`c_float`], `unsigned char` →
//!   [`c_uchar`], `float *` → `*mut c_float` (в C не `const`);
//!   `float flFogColor[3]` в типе указателя на функцию распадается
//!   в `float *`, поэтому `Fog` — `fn(*mut c_float, ..)`;
//! - каждый function-pointer → `Option<unsafe extern "C" fn(...)>`
//!   (в C nullable-указатель; `Option` сохраняет размер указателя
//!   и делает отсутствие колбэка явным `None`);
//! - `TRICULLSTYLE` — `#[repr(i32)]`-enum (C-enum на целевой платформе
//!   имеет представление `int`), с C-именами вариантов и плоскими
//!   константами [`TRI_FRONT`] / [`TRI_NONE`] для совместимости с C-кодом.
//!
//! # SAFETY
//! Все поля-колбэки — `unsafe extern "C" fn`. Вызывающий обязан:
//! - проверять `Some(...)` перед вызовом (в C — non-null проверка);
//! - передавать валидные указатели на время вызова: `float *`-аргументы
//!   (`Vertex3fv.worldPnt`, `WorldToScreen.world/screen`,
//!   `Fog.flFogColor` — массив из 3 `float`, `ScreenToWorld`,
//!   `GetMatrix.matrix` (out), `BoxInPVS.mins/maxs`,
//!   `LightAtPoint.pos/value` (out)) должны быть не-null и указывать
//!   на память достаточного размера (как правило — 3 `float`), если
//!   конкретный C-колбэк не допускает иное;
//! - в `CullFace` передавать только валидные [`TRICULLSTYLE`] варианты
//!   (произвольные `int` конвертировать через `TryFrom`, не transmute);
//! - живой `model_s` для `SpriteTexture` либо согласованный с C-стороной
//!   null, если реализация колбэка это допускает;
//! - вызываемая сторона соблюдает C ABI и не хранит переданные указатели
//!   дольше вызова, если C-сторона этого не делает.
//!
//! Dep-тип `model_s` нужен только за указателем, поэтому здесь —
//! локальная минимальная opaque-заглушка, помеченная
//! `integrator: dedup` (полное определение живёт в `com_model.h`).

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_float, c_int, c_uchar};

// ---- opaque pointer-only stub (integrator: dedup) ----

/// Opaque placeholder for C `struct model_s` (integrator: dedup;
/// полное определение — `model_t` в `xash3d/common/com_model.h`).
/// Используется только за указателем в `SpriteTexture`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct model_s {
    pub _private: [u8; 0],
}

/// C-typedef alias used by owning headers (integrator: dedup).
pub type model_t = model_s;

// ---- version & primitive codes ----

/// C: `#define TRI_API_VERSION 1`
pub const TRI_API_VERSION: c_int = 1;

/// C: `#define TRI_TRIANGLES 0`
pub const TRI_TRIANGLES: c_int = 0;
/// C: `#define TRI_TRIANGLE_FAN 1`
pub const TRI_TRIANGLE_FAN: c_int = 1;
/// C: `#define TRI_QUADS 2`
pub const TRI_QUADS: c_int = 2;
/// C: `#define TRI_POLYGON 3`
pub const TRI_POLYGON: c_int = 3;
/// C: `#define TRI_LINES 4`
pub const TRI_LINES: c_int = 4;
/// C: `#define TRI_TRIANGLE_STRIP 5`
pub const TRI_TRIANGLE_STRIP: c_int = 5;
/// C: `#define TRI_QUAD_STRIP 6`
pub const TRI_QUAD_STRIP: c_int = 6;
/// C: `#define TRI_POINTS 7` (Xash3D added)
pub const TRI_POINTS: c_int = 7;

// ---- cull style enum ----

/// C: `typedef enum { TRI_FRONT = 0, TRI_NONE = 1 } TRICULLSTYLE;`
///
/// `#[repr(i32)]`: C-enum имеет представление `int`, размер — 4 байта.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TRICULLSTYLE {
    /// C: `TRI_FRONT = 0`
    TRI_FRONT = 0,
    /// C: `TRI_NONE = 1`
    TRI_NONE = 1,
}

/// C: `TRI_FRONT` (плоская константа enum'а в C).
pub const TRI_FRONT: TRICULLSTYLE = TRICULLSTYLE::TRI_FRONT;
/// C: `TRI_NONE` (плоская константа enum'а в C).
pub const TRI_NONE: TRICULLSTYLE = TRICULLSTYLE::TRI_NONE;

impl TRICULLSTYLE {
    /// Все варианты, в C-порядке дискриминантов.
    pub const ALL: [Self; 2] = [Self::TRI_FRONT, Self::TRI_NONE];

    /// C-дискриминант (`0` или `1`).
    pub const fn as_c_int(self) -> c_int {
        self as c_int
    }
}

impl Default for TRICULLSTYLE {
    fn default() -> Self {
        Self::TRI_FRONT
    }
}

impl From<TRICULLSTYLE> for c_int {
    fn from(v: TRICULLSTYLE) -> Self {
        v.as_c_int()
    }
}

impl TryFrom<c_int> for TRICULLSTYLE {
    type Error = ();
    fn try_from(v: c_int) -> Result<Self, Self::Error> {
        match v {
            0 => Ok(Self::TRI_FRONT),
            1 => Ok(Self::TRI_NONE),
            _ => Err(()),
        }
    }
}

// ---- triangle API table ----

/// Original C: `typedef struct triangleapi_s { ... } triangleapi_t;`
///
/// Порядок, типы и const-ness полей сохранены точно как в C.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct triangleapi_t {
    pub version: c_int,

    /// C: `void (*RenderMode)( int mode );`
    pub RenderMode: Option<unsafe extern "C" fn(c_int)>,
    /// C: `void (*Begin)( int primitiveCode );`
    pub Begin: Option<unsafe extern "C" fn(c_int)>,
    /// C: `void (*End)( void );`
    pub End: Option<unsafe extern "C" fn()>,

    /// C: `void (*Color4f)( float r, float g, float b, float a );`
    pub Color4f:
        Option<unsafe extern "C" fn(c_float, c_float, c_float, c_float)>,
    /// C: `void (*Color4ub)( unsigned char r, unsigned char g, unsigned char b, unsigned char a );`
    pub Color4ub: Option<
        unsafe extern "C" fn(c_uchar, c_uchar, c_uchar, c_uchar),
    >,
    /// C: `void (*TexCoord2f)( float u, float v );`
    pub TexCoord2f: Option<unsafe extern "C" fn(c_float, c_float)>,
    /// C: `void (*Vertex3fv)( float *worldPnt );`
    pub Vertex3fv: Option<unsafe extern "C" fn(*mut c_float)>,
    /// C: `void (*Vertex3f)( float x, float y, float z );`
    pub Vertex3f:
        Option<unsafe extern "C" fn(c_float, c_float, c_float)>,
    /// C: `void (*Brightness)( float brightness );`
    pub Brightness: Option<unsafe extern "C" fn(c_float)>,
    /// C: `void (*CullFace)( TRICULLSTYLE style );`
    pub CullFace: Option<unsafe extern "C" fn(TRICULLSTYLE)>,
    /// C: `int (*SpriteTexture)( struct model_s *pSpriteModel, int frame );`
    pub SpriteTexture:
        Option<unsafe extern "C" fn(*mut model_s, c_int) -> c_int>,
    /// C: `int (*WorldToScreen)( float *world, float *screen );`
    /// Returns 1 if it's z clipped.
    pub WorldToScreen:
        Option<unsafe extern "C" fn(*mut c_float, *mut c_float) -> c_int>,
    /// C: `void (*Fog)( float flFogColor[3], float flStart, float flEnd, int bOn );`
    /// Works just like GL_FOG, flFogColor is r/g/b; массив распадается в `float *`.
    pub Fog: Option<
        unsafe extern "C" fn(*mut c_float, c_float, c_float, c_int),
    >,
    /// C: `void (*ScreenToWorld)( float *screen, float *world );`
    pub ScreenToWorld:
        Option<unsafe extern "C" fn(*mut c_float, *mut c_float)>,
    /// C: `void (*GetMatrix)( const int pname, float *matrix );`
    pub GetMatrix:
        Option<unsafe extern "C" fn(c_int, *mut c_float)>,
    /// C: `int (*BoxInPVS)( float *mins, float *maxs );`
    pub BoxInPVS:
        Option<unsafe extern "C" fn(*mut c_float, *mut c_float) -> c_int>,
    /// C: `void (*LightAtPoint)( float *pos, float *value );`
    pub LightAtPoint:
        Option<unsafe extern "C" fn(*mut c_float, *mut c_float)>,
    /// C: `void (*Color4fRendermode)( float r, float g, float b, float a, int rendermode );`
    pub Color4fRendermode: Option<
        unsafe extern "C" fn(c_float, c_float, c_float, c_float, c_int),
    >,
    /// C: `void (*FogParams)( float flDensity, int iFogSkybox );`
    pub FogParams: Option<unsafe extern "C" fn(c_float, c_int)>,
}

/// C: `struct triangleapi_s` — tag-name alias of [`triangleapi_t`].
pub type triangleapi_s = triangleapi_t;
