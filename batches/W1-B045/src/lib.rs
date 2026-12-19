//! Порт `xash3d/engine/common/pm_local.h` (40 строк), standalone crate.
//!
//! В заголовке ровно 1 typedef и 9 объявлений функций, собственных
//! struct/констант/макросов нет:
//! - typedef `pfnIgnore` (`int (*)(physent_t *)`, custom trace filter);
//! - секции `pm_trace.c` (6 функций) и `pm_surface.c` (3 функции).
//!
//! Тел функций в заголовке нет — портированы сигнатурами с нейтральными
//! телами (safe defaults, см. REALIZATION в SUMMARY.md); имена сохранены
//! как в C (см. `non_snake_case` ниже). Реальные тела живут в
//! `pm_trace.c`/`pm_surface.c` (порты W1-B047/W1-B046), но их API не
//! совпадает с этими C-указательными сигнатурами — форвардинг невозможен
//! без dedup типов, поэтому здесь только нейтральные дефолты.
//!
//! Соответствие типов C → Rust:
//! - `int` → `c_int` (`i32` на Linux x86_64), `float` → `c_float`,
//!   `const char *` → `*const c_char`;
//! - все указатели — сырые `*mut T` (в C могут быть `NULL`, без привязки
//!   к lifetime); сами функции объявлены обычными `pub fn`, разыменование
//!   в будущей реализации — ответственность вызывающего, как в C;
//! - `vec3_t` в параметрах: в C массив при передаче распадается в указатель,
//!   здесь — `vec3_t` (`[f32; 3]`, `Copy`) по значению (для `const vec3_t p`
//!   в `PM_HullPointContents` — так же по значению); семантика для
//!   нейтральных тел эквивалентна, вызывающий код не пишет через параметр;
//! - `pfnIgnore` → `Option<unsafe extern "C" fn(*mut physent_t) -> c_int>`:
//!   `Option` даёт `None` вместо NULL и сохраняет размер одного указателя.
//!
//! Зависимости (только реально referenced типы, все помечены
//! `integrator: dedup`):
//! - `pm_defs.h` (`#include` в C): `physent_t`, `playermove_t` — полные
//!   определения живут там (и в крейте W0-B020 для `playermove_t`), здесь
//!   opaque placeholder'ы того же имени (только за указателями).
//! - `pmtrace.h`: `pmplane_t` и `pmtrace_t` — возвращаются/принимаются
//!   по значению/указателю в `PM_PlayerTraceExt`/`PM_TestPlayerPosition`,
//!   поэтому перенесены целиком, поля 1-в-1, `#[repr(C)]`.
//! - `com_model.h`: `hull_t`, `msurface_t`, `model_t`, `mnode_t` —
//!   только за указателями, opaque placeholder'ы (алиасы `*_s` даны рядом).
//! - `xash3d_types.h`/`mathlib.h`: базовые `vec_t`/`vec3_t`/`qboolean`.
//! - Контекст `pm_trace.c`/`pm_surface.c` при портировании не использовался,
//!   перенесён только заголовок.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_float, c_int};

// =====================================================================
// Базовые типы: xash3d_types.h / mathlib.h (integrator: dedup)
// =====================================================================

/// integrator: dedup — C: `typedef float vec_t;`
pub type vec_t = c_float;

/// integrator: dedup — C: `typedef vec_t vec3_t[3];`
pub type vec3_t = [vec_t; 3];

/// integrator: dedup — C: `typedef enum { false, true } qboolean;`
/// (C++-сборка: `typedef int qboolean;` — тоже 4 байта).
///
/// Портирован как `#[repr(C)]`-enum размера 4 байта, а НЕ как `bool`
/// (1 байт): иначе layout `pmtrace_t` разошёлся бы с C.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}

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

// =====================================================================
// Opaque placeholder'ы — только за указателями (integrator: dedup)
// Полные определения: pm_defs.h (physent/playermove), com_model.h (остальные).
// =====================================================================

macro_rules! opaque {
    ($name:ident, $tag:literal) => {
        #[doc = concat!(
            "integrator: dedup — C: `struct ", $tag, ", ..._t;` (полное определение в другом заголовке, здесь только за указателями)."
        )]
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}

opaque!(physent_t, "physent_s");
/// integrator: dedup — C tag: `struct physent_s` (алиас на тот же тип).
pub type physent_s = physent_t;

opaque!(playermove_t, "playermove_s");
/// integrator: dedup — C tag: `struct playermove_s` (алиас на тот же тип).
pub type playermove_s = playermove_t;

opaque!(hull_t, "hull_s");
/// integrator: dedup — C tag: `struct hull_s` (алиас на тот же тип).
pub type hull_s = hull_t;

opaque!(msurface_t, "msurface_s");
/// integrator: dedup — C tag: `struct msurface_s` (алиас на тот же тип).
pub type msurface_s = msurface_t;

opaque!(model_t, "model_s");
/// integrator: dedup — C tag: `struct model_s` (алиас на тот же тип).
pub type model_s = model_t;

opaque!(mnode_t, "mnode_s");
/// integrator: dedup — C tag: `struct mnode_s` (алиас на тот же тип).
pub type mnode_s = mnode_t;

// =====================================================================
// pmtrace.h — перенесён целиком (integrator: dedup)
// =====================================================================

/// integrator: dedup — C (`pmtrace.h`): `typedef struct { vec3_t normal; float dist; } pmplane_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct pmplane_t {
    pub normal: vec3_t,
    pub dist: c_float,
}

/// integrator: dedup — C (`pmtrace.h`): `typedef struct pmtrace_s pmtrace_t;`
/// + `struct pmtrace_s { ... }` — поля 1-в-1, в исходном порядке.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct pmtrace_t {
    /// if true, plane is not valid
    pub allsolid: qboolean,
    /// if true, the initial point was in a solid area
    pub startsolid: qboolean,
    /// End point is in empty space or in water
    pub inopen: qboolean,
    /// End point is in empty space or in water
    pub inwater: qboolean,
    /// time completed, 1.0 = didn't hit anything
    pub fraction: c_float,
    /// final position
    pub endpos: vec3_t,
    /// surface normal at impact
    pub plane: pmplane_t,
    /// entity at impact
    pub ent: c_int,
    /// Change in player's velocity caused by impact. Only run on server.
    pub deltavelocity: vec3_t,
    pub hitgroup: c_int,
}

/// integrator: dedup — C tag: `struct pmtrace_s` (алиас на тот же тип).
pub type pmtrace_s = pmtrace_t;

// =====================================================================
// pm_local.h — typedef
// =====================================================================

/// C: `typedef int (*pfnIgnore)( physent_t *pe );` // custom trace filter
///
/// `Option<...>` вместо голой функции: `None` ≡ NULL в C, размер — один
/// указатель; вызывающий обязан проверять `Some` перед вызовом (как в C).
pub type pfnIgnore = Option<unsafe extern "C" fn(*mut physent_t) -> c_int>;

// =====================================================================
// pm_local.h — pm_trace.c: объявления функций (REALIZATION: neutral bodies)
// =====================================================================

/// C: `void Pmove_Init( void );`
///
/// REALIZATION (neutral): no-op. Тело в заголовке отсутствует; реальная
/// реализация — `engine/common/pm_trace.c` (порт W1-B047 `pmove_init`
/// возвращает owned `Hull`, а не инициализирует статики, и принимает/
/// возвращает несовместимые с C-сигнатурой типы — см. SUMMARY NEEDS).
/// Ничего не трогает, не паникует.
pub fn Pmove_Init() {}

/// C: `void PM_InitBoxHull( void );`
///
/// REALIZATION (neutral): no-op, по той же причине, что [`Pmove_Init`]
/// (W1-B047 `init_box_hull() -> Hull` мутирует owned-значение, а не C-статики).
pub fn PM_InitBoxHull() {}

/// C: `hull_t *PM_HullForBsp( physent_t *pe, playermove_t *pmove, float *offset );`
///
/// REALIZATION (neutral): NULL. Реализация — `pm_trace.c` (W1-B047
/// `hull_for_bsp(&PhysEnt, &PlayerMove) -> (&Hull, Vec3)` работает с owned
/// типами и не пишет через `offset`-указатель — форвардинг невозможен).
/// `offset` не разыменовывается и не пишется.
/// (`offset` в C — `float *`, не `*mut vec3_t`.)
pub fn PM_HullForBsp(
    _pe: *mut physent_t,
    _pmove: *mut playermove_t,
    _offset: *mut c_float,
) -> *mut hull_t {
    std::ptr::null_mut()
}

/// C: `pmtrace_t PM_PlayerTraceExt( playermove_t *pm, vec3_t p1, vec3_t p2, int flags, int numents, physent_t *ents, int ignore_pe, pfnIgnore pmFilter );`
///
/// REALIZATION (neutral): no-hit trace — `fraction = 1.0` («ничего не
/// задето»), `endpos = p2`, `ent = -1`, остальные поля — `Default`.
/// Реализация — `pm_trace.c` (W1-B047 `player_trace_ext<W: PmWorld>(
/// &W, &PlayerMove, Vec3, Vec3, i32, &[PhysEnt], i32,
/// Option<&dyn Fn(&PhysEnt) -> bool>) -> PmTrace` несовместим: нужен
/// `PmWorld` + owned-типы + трейтовый фильтр вместо сырого `pfnIgnore`).
#[allow(clippy::too_many_arguments)]
pub fn PM_PlayerTraceExt(
    _pm: *mut playermove_t,
    _p1: vec3_t,
    _p2: vec3_t,
    _flags: c_int,
    _numents: c_int,
    _ents: *mut physent_t,
    _ignore_pe: c_int,
    _pmFilter: pfnIgnore,
) -> pmtrace_t {
    pmtrace_t {
        fraction: 1.0,
        endpos: _p2,
        ent: -1,
        ..pmtrace_t::default()
    }
}

/// C: `int PM_TestPlayerPosition( playermove_t *pmove, vec3_t pos, pmtrace_t *ptrace, pfnIgnore pmFilter );`
///
/// REALIZATION (neutral): `-1` — ни одна сущность не содержит точку
/// (сентинэл «нет» в C/W1-B047); `*ptrace` не пишется.
/// Реализация — `pm_trace.c` (W1-B047 `test_player_position<W: PmWorld>`
/// требует `&W`/`&PlayerMove`/owned-фильтр — несовместим).
/// Не путать с одноимённым полем-колбэком `playermove_t.PM_TestPlayerPosition`
/// из `pm_defs.h` (другая сигнатура, без фильтра).
pub fn PM_TestPlayerPosition(
    _pmove: *mut playermove_t,
    _pos: vec3_t,
    _ptrace: *mut pmtrace_t,
    _pmFilter: pfnIgnore,
) -> c_int {
    -1
}

/// C: `int PM_HullPointContents( hull_t *hull, int num, const vec3_t p );`
///
/// REALIZATION (neutral): `0` (`CONTENTS_NONE` в W1-B047).
/// Реализация — `pm_trace.c` (W1-B047 `hull_point_contents(Option<&Hull>,
/// i32, Vec3)` использует owned `Hull`/`Vec3{x,y,z}`, несовместим с
/// `*mut hull_t`/`[f32; 3]`).
/// (`const vec3_t p` в C распадается в указатель; здесь — значение `[f32; 3]`.)
pub fn PM_HullPointContents(_hull: *mut hull_t, _num: c_int, _p: vec3_t) -> c_int {
    0
}

// =====================================================================
// pm_local.h — pm_surface.c: объявления функций (REALIZATION: neutral bodies)
// =====================================================================

/// C: `const char *PM_TraceTexture( physent_t *pe, vec3_t vstart, vec3_t vend );`
///
/// REALIZATION (neutral): NULL. Реализация — `pm_surface.c` (W1-B046
/// `PM_TraceTexture(&PhysEnt, ...) -> Option<&str>` работает с owned
/// ареной модели и возвращает срез заимствованный из `&pe` — из сырого
/// `*mut physent_t` его не получить без выдуманного времени жизни).
/// Не путать с полем `playermove_t.PM_TraceTexture` из `pm_defs.h`
/// (сигнатура `(int ground, float *vstart, float *vend)`).
pub fn PM_TraceTexture(_pe: *mut physent_t, _vstart: vec3_t, _vend: vec3_t) -> *const c_char {
    std::ptr::null()
}

/// C: `msurface_t *PM_RecursiveSurfCheck( model_t *model, mnode_t *node, vec3_t p1, vec3_t p2 );`
///
/// REALIZATION (neutral): NULL. Реализация — `pm_surface.c` (W1-B046
/// `PM_RecursiveSurfCheck(&Model, node: usize, ...) -> Option<usize>`
/// индексирует owned-арены `model.nodes/surfaces`; C-указатель на ноду
/// нельзя честно развернуть в индекс без базы арены, а индекс — в
/// `*mut msurface_t` без владения ареной).
pub fn PM_RecursiveSurfCheck(
    _model: *mut model_t,
    _node: *mut mnode_t,
    _p1: vec3_t,
    _p2: vec3_t,
) -> *mut msurface_t {
    std::ptr::null_mut()
}

/// C: `msurface_t *PM_TraceSurface( physent_t *pe, vec3_t start, vec3_t end );`
///
/// REALIZATION (neutral): NULL. Реализация — `pm_surface.c` (W1-B046
/// `PM_TraceSurface(&PhysEnt, ...) -> Option<usize>` возвращает индекс
/// в owned-арене `pe.model.surfaces`, а не указатель; см. [`PM_RecursiveSurfCheck`]).
/// Не путать с полем `playermove_t.PM_TraceSurface` из `pm_defs.h`
/// (сигнатура `(int ground, float *vstart, float *vend)`).
pub fn PM_TraceSurface(
    _pe: *mut physent_t,
    _start: vec3_t,
    _end: vec3_t,
) -> *mut msurface_t {
    std::ptr::null_mut()
}
