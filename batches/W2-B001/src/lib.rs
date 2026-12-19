//! Порт `xash3d/engine/custom.h` (93 строки) — типы кастомизации
//! (ресурсы для `pfnPlayerCustomization`, автоматическая загрузка).
//!
//! Перенесено точно: `#[repr(C)]`-структуры с исходными именами полей
//! (поле `type` пишется как `r#type` — ключевое слово Rust), порядок и
//! размеры полей, значения enum и `#define`-констант. Функций и
//! function-like макросов в заголовке нет.
//!
//! Зависимые типы (integrator: dedup): `qboolean` из
//! `xash3d/common/xash3d_types.h` (включается через `const.h`).
//! В C это `enum { false, true }` — 4 байта; портирован как
//! `#[repr(C)]`-enum того же размера/значений (не `bool`-алиас —
//! ширина поля в C равна 4 байтам). Интегратору нужно будет
//! смержить этот вариант с принятым в главном крейте.
//!
//! `Vec3`: в заголовке не упоминается — локально не вводится.
//!
//! Указатели (`pNext`/`pPrev`/`pInfo`/`pBuffer`): nullable, в C могут
//! быть `NULL` (здесь — `null_mut()` через `Default`). SAFETY для
//! вызывающих: разыменование/освобождение допустимо только для
//! валидных указателей на живые структуры, принадлежащие цепочке
//! соответственно `resource_t`/`customization_t`/владелец буфера.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_void};

// ---- dep: qboolean (integrator: dedup, из xash3d_types.h) ----

/// Original C: `typedef enum { false, true } qboolean;` (4 bytes in C).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum qboolean {
    #[default]
    False = 0,
    True = 1,
}

/// Original C enum variant: `false` (value 0).
pub const FALSE: qboolean = qboolean::False;
/// Original C enum variant: `true` (value 1).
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

// ---- resourcetype_t ----

/// C: `typedef enum { t_sound = 0, t_skin, t_model, t_decal, t_generic,
/// t_eventscript, t_world } resourcetype_t;` (`t_world` — фейковый тип
/// мира, на деле `t_model`).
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
    /// Fake type for world, is really t_model.
    t_world = 6,
}

// ---- _resourceinfo_t / resourceinfo_t ----

/// C: `typedef struct { int size; } _resourceinfo_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct _resourceinfo_t {
    pub size: i32,
}

/// C: `typedef struct resourceinfo_s { _resourceinfo_t info[8]; } resourceinfo_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct resourceinfo_s {
    pub info: [_resourceinfo_t; 8],
}

/// C: `resourceinfo_t`
pub type resourceinfo_t = resourceinfo_s;

// ---- RES_* flags ----

/// C: `RES_FATALIFMISSING (1U << 0)` — Disconnect if we can't get this file.
pub const RES_FATALIFMISSING: u32 = 1 << 0;
/// C: `RES_WASMISSING (1U << 1)` — Do we have the file locally, did we get it ok?
pub const RES_WASMISSING: u32 = 1 << 1;
/// C: `RES_CUSTOM (1U << 2)` — ресурс соответствует кастомизации другого
/// игрока или является стартовым ресурсом сервера.
pub const RES_CUSTOM: u32 = 1 << 2;
/// C: `RES_REQUESTED (1U << 3)` — Already requested a download of this one.
pub const RES_REQUESTED: u32 = 1 << 3;
/// C: `RES_PRECACHED (1U << 4)` — Already precached.
pub const RES_PRECACHED: u32 = 1 << 4;
/// C: `RES_ALWAYS (1U << 5)` — Download always even if available on client.
pub const RES_ALWAYS: u32 = 1 << 5;
/// C: `RES_CHECKFILE (1U << 7)` — Check file on client. (Бит 6 в оригинале не определён.)
pub const RES_CHECKFILE: u32 = 1 << 7;

// ---- resource_t ----

/// C: `typedef struct resource_s { ... } resource_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct resource_s {
    /// File name to download/precache.
    pub szFileName: [c_char; 64],
    /// t_sound, t_skin, t_model, t_decal, ...
    pub r#type: resourcetype_t,
    /// For t_decals.
    pub nIndex: i32,
    /// Size in Bytes if this must be downloaded.
    pub nDownloadSize: i32,
    pub ucFlags: u8,
    /// To determine if we already have it.
    pub rgucMD5_hash: [u8; 16],
    /// Which player index this resource is associated with,
    /// if it's a custom resource.
    pub playernum: u8,
    /// For future expansion.
    pub rguc_reserved: [u8; 32],
    /// Next in chain (nullable).
    pub pNext: *mut resource_s,
    /// Previous in chain (nullable).
    pub pPrev: *mut resource_s,
}

/// C: `resource_t`
pub type resource_t = resource_s;

// Вручную: `derive(Default)` не работает для `[c_char; 64]` (> 32 элементов).
impl Default for resource_s {
    fn default() -> Self {
        resource_s {
            szFileName: [0; 64],
            r#type: resourcetype_t::default(),
            nIndex: 0,
            nDownloadSize: 0,
            ucFlags: 0,
            rgucMD5_hash: [0; 16],
            playernum: 0,
            rguc_reserved: [0; 32],
            pNext: std::ptr::null_mut(),
            pPrev: std::ptr::null_mut(),
        }
    }
}

// ---- customization_t ----

/// C: `typedef struct customization_s { ... } customization_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct customization_s {
    /// Is this customization in use.
    pub bInUse: qboolean,
    /// The resource_t for this customization.
    pub resource: resource_t,
    /// Has the raw data been translated into a useable format?
    /// (e.g., raw decal .wad make into texture_t *)
    pub bTranslated: qboolean,
    /// Customization specific data.
    pub nUserData1: i32,
    /// Customization specific data.
    pub nUserData2: i32,
    /// Buffer that holds the data structure that references the data
    /// (e.g., the cachewad_t). Nullable, opaque `void *`.
    pub pInfo: *mut c_void,
    /// Buffer that holds the data for the customization
    /// (the raw .wad data). Nullable, opaque `void *`.
    pub pBuffer: *mut c_void,
    /// Next in chain (nullable).
    pub pNext: *mut customization_s,
}

/// C: `customization_t`
pub type customization_t = customization_s;

// ---- FCUST_* flags ----

/// C: `FCUST_FROMHPAK (1U << 0)`
pub const FCUST_FROMHPAK: u32 = 1 << 0;
/// C: `FCUST_WIPEDATA (1U << 1)`
pub const FCUST_WIPEDATA: u32 = 1 << 1;
/// C: `FCUST_IGNOREINIT (1U << 2)`
pub const FCUST_IGNOREINIT: u32 = 1 << 2;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn sizes_match_c() {
        // Сверено с C-компиляцией оригинала (gcc, x86_64 Linux).
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(align_of::<qboolean>(), 4);
        assert_eq!(size_of::<resourcetype_t>(), 4);
        assert_eq!(size_of::<_resourceinfo_t>(), 4);
        assert_eq!(size_of::<resourceinfo_t>(), 32);
        assert_eq!(size_of::<resource_t>(), 144);
        assert_eq!(align_of::<resource_t>(), 8);
        assert_eq!(size_of::<customization_t>(), 192);
        assert_eq!(align_of::<customization_t>(), 8);
    }

    #[test]
    fn offsets_match_c() {
        assert_eq!(offset_of!(resource_t, r#type), 64);
        assert_eq!(offset_of!(resource_t, nIndex), 68);
        assert_eq!(offset_of!(resource_t, nDownloadSize), 72);
        assert_eq!(offset_of!(resource_t, ucFlags), 76);
        assert_eq!(offset_of!(resource_t, rgucMD5_hash), 77);
        assert_eq!(offset_of!(resource_t, playernum), 93);
        assert_eq!(offset_of!(resource_t, rguc_reserved), 94);
        assert_eq!(offset_of!(resource_t, pNext), 128);
        assert_eq!(offset_of!(resource_t, pPrev), 136);

        assert_eq!(offset_of!(customization_t, bInUse), 0);
        assert_eq!(offset_of!(customization_t, resource), 8);
        assert_eq!(offset_of!(customization_t, bTranslated), 152);
        assert_eq!(offset_of!(customization_t, nUserData1), 156);
        assert_eq!(offset_of!(customization_t, nUserData2), 160);
        assert_eq!(offset_of!(customization_t, pInfo), 168);
        assert_eq!(offset_of!(customization_t, pBuffer), 176);
        assert_eq!(offset_of!(customization_t, pNext), 184);
    }

    #[test]
    fn defaults_are_zeroed() {
        let r = resource_t::default();
        assert_eq!(r.r#type, resourcetype_t::t_sound);
        assert_eq!(r.nIndex, 0);
        assert_eq!(r.nDownloadSize, 0);
        assert_eq!(r.ucFlags, 0);
        assert!(r.szFileName.iter().all(|&c| c == 0));
        assert!(r.rgucMD5_hash.iter().all(|&b| b == 0));
        assert!(r.pNext.is_null() && r.pPrev.is_null());

        let c = customization_t::default();
        assert_eq!(c.bInUse, qboolean::False);
        assert_eq!(c.bTranslated, qboolean::False);
        assert_eq!(c.nUserData1, 0);
        assert_eq!(c.nUserData2, 0);
        assert!(c.pInfo.is_null() && c.pBuffer.is_null() && c.pNext.is_null());
        assert_eq!(bool::from(c.bInUse), false);
        assert_eq!(bool::from(TRUE), true);
    }

    #[test]
    fn consts_match_c() {
        assert_eq!(RES_FATALIFMISSING, 1 << 0);
        assert_eq!(RES_WASMISSING, 1 << 1);
        assert_eq!(RES_CUSTOM, 1 << 2);
        assert_eq!(RES_REQUESTED, 1 << 3);
        assert_eq!(RES_PRECACHED, 1 << 4);
        assert_eq!(RES_ALWAYS, 1 << 5);
        assert_eq!(RES_CHECKFILE, 1 << 7);
        assert_eq!(FCUST_FROMHPAK, 1 << 0);
        assert_eq!(FCUST_WIPEDATA, 1 << 1);
        assert_eq!(FCUST_IGNOREINIT, 1 << 2);
        assert_eq!(resourcetype_t::t_sound as i32, 0);
        assert_eq!(resourcetype_t::t_world as i32, 6);
        assert_eq!(qboolean::False as i32, 0);
        assert_eq!(qboolean::True as i32, 1);
        assert_eq!(FALSE, qboolean::False);
        assert_eq!(TRUE, qboolean::True);
    }
}
