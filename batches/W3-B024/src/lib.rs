//! Порт `xash3d/engine/client/gl_vidnt.h` (45 строк, Windows-видеозаголовок).
//!
//! Портируются типы и константы точно (`#[repr(C)]`); объявления
//! backend/common-функций сохранены как `extern "C"`-декларации —
//! их реализации живут в Windows-бэкенде (`gl_vidnt.c`) и на Linux
//! не собираются (там SDL-бэкенд с теми же именами). Win32 API
//! сам заголовок не использует, кроме константы
//! `DISP_CHANGE_BADDUALVIEW` (код возврата `ChangeDisplaySettings`).

#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_char, c_int, c_void};

// integrator: dedup — `qboolean` из `xash3d/common/xash3d_types.h`.
// В C (не C++) это `typedef enum { false, true } qboolean;` — 4 байта;
// здесь `#[repr(C)]`-enum тех же размеров + `FALSE`/`TRUE` и `From<bool>`.
/// C: `typedef enum { false, true } qboolean;` (4 байта в C).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum qboolean {
    False = 0,
    True = 1,
}

/// C: `false`
pub const FALSE: qboolean = qboolean::False;
/// C: `true`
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

// integrator: dedup — `dllfunc_t` из `xash3d/engine/common/system.h`
// (нужен только сигнатуре `GL_CheckExtension`).
/// C: `typedef struct dllfunc_s { const char *name; void **func; } dllfunc_t;`
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct dllfunc_s {
    pub name: *const c_char,
    pub func: *mut *mut c_void,
}

/// C: `typedef struct dllfunc_s dllfunc_t;` (алиас оригинала)
pub type dllfunc_t = dllfunc_s;

// ---- consts ----

/// C: `#define VID_NOMODE -2.0f`
pub const VID_NOMODE: f32 = -2.0;
/// C: `#define VID_AUTOMODE "-1"`
pub const VID_AUTOMODE: &str = "-1";
/// C: `#define VID_DEFAULTMODE 2.0f`
pub const VID_DEFAULTMODE: f32 = 2.0;
/// C: `#define DISP_CHANGE_BADDUALVIEW -6` (код Win32 `ChangeDisplaySettings`)
pub const DISP_CHANGE_BADDUALVIEW: c_int = -6;
/// C: `#define WINDOW_NAME "Xash Window" // Half-Life`
pub const WINDOW_NAME: &str = "Xash Window";

// ---- vidmode_t ----

/// C: `typedef struct vidmode_s { const char *desc; int width; int height; qboolean wideScreen; } vidmode_t;`
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct vidmode_s {
    pub desc: *const c_char,
    pub width: c_int,
    pub height: c_int,
    pub wideScreen: qboolean,
}

/// C: `typedef struct vidmode_s vidmode_t;` (алиас оригинала)
pub type vidmode_t = vidmode_s;

impl Default for vidmode_s {
    fn default() -> Self {
        vidmode_s {
            desc: std::ptr::null(),
            width: 0,
            height: 0,
            wideScreen: qboolean::False,
        }
    }
}

// ---- externs: переменные и backend/common-функции движка ----

extern "C" {
    /// C: `extern int num_vidmodes;`
    pub static mut num_vidmodes: c_int;
    /// C: `extern vidmode_t vidmode[];` (неполный массив — `[]; 0` по конвенции портов)
    pub static mut vidmode: [vidmode_t; 0];

    // backend functions (реализации — Windows-бэкенд `gl_vidnt.c`;
    // на Linux не собираются, сигнатуры сохранены для ABI-совместимости)
    /// C: `void GL_InitExtensions( void );`
    pub fn GL_InitExtensions();
    /// C: `qboolean GL_CreateContext( void );`
    pub fn GL_CreateContext() -> qboolean;
    /// C: `qboolean GL_UpdateContext( void );`
    pub fn GL_UpdateContext() -> qboolean;
    /// C: `void GL_SetupAttributes( void );`
    pub fn GL_SetupAttributes();
    /// C: `void R_Free_OpenGL( void );`
    pub fn R_Free_OpenGL();
    /// C: `qboolean R_Init_OpenGL( void );`
    pub fn R_Init_OpenGL() -> qboolean;
    /// C: `qboolean VID_SetMode( void );`
    pub fn VID_SetMode() -> qboolean;
    /// C: `qboolean VID_SetScreenResolution( int width, int height );`
    pub fn VID_SetScreenResolution(width: c_int, height: c_int) -> qboolean;
    /// C: `void VID_DestroyWindow( void );`
    pub fn VID_DestroyWindow();
    /// C: `void VID_RestoreScreenResolution( void );`
    pub fn VID_RestoreScreenResolution();

    /// C: `void GL_CheckExtension( const char *name, const dllfunc_t *funcs, const char *cvarname, int r_ext );`
    pub fn GL_CheckExtension(
        name: *const c_char,
        funcs: *const dllfunc_t,
        cvarname: *const c_char,
        r_ext: c_int,
    );

    /// C: `const char *VID_GetModeString( int vid_mode );`
    pub fn VID_GetModeString(vid_mode: c_int) -> *const c_char;

    // common functions
    /// C: `void R_SaveVideoMode( int w, int h );`
    pub fn R_SaveVideoMode(w: c_int, h: c_int);
    /// C: `void GL_SetExtension( int r_ext, int enable );`
    pub fn GL_SetExtension(r_ext: c_int, enable: c_int);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    #[test]
    fn consts_match_c() {
        assert_eq!(VID_NOMODE, -2.0f32);
        assert_eq!(VID_AUTOMODE, "-1");
        assert_eq!(VID_DEFAULTMODE, 2.0f32);
        assert_eq!(DISP_CHANGE_BADDUALVIEW, -6);
        assert_eq!(WINDOW_NAME, "Xash Window");
    }

    #[test]
    fn qboolean_layout() {
        // C enum { false, true } — 4 байта
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(qboolean::False as c_int, 0);
        assert_eq!(qboolean::True as c_int, 1);
        assert_eq!(FALSE, qboolean::False);
        assert_eq!(TRUE, qboolean::True);
        assert_eq!(bool::from(TRUE), true);
        assert_eq!(qboolean::from(false), FALSE);
    }

    #[test]
    fn dllfunc_layout_64bit() {
        // { const char *name; void **func; } — два указателя
        assert_eq!(size_of::<dllfunc_t>(), 2 * size_of::<*const c_char>());
        assert_eq!(offset_of!(dllfunc_s, func), size_of::<*const c_char>());
    }

    #[test]
    fn vidmode_layout_64bit() {
        // { const char *desc; int width; int height; qboolean wideScreen; }
        let p = size_of::<*const c_char>();
        assert_eq!(offset_of!(vidmode_t, width), p);
        assert_eq!(offset_of!(vidmode_t, height), p + 4);
        assert_eq!(offset_of!(vidmode_t, wideScreen), p + 8);
        assert_eq!(size_of::<vidmode_t>(), p + 16);
        assert_eq!(align_of::<vidmode_t>(), align_of::<*const c_char>());
    }

    #[test]
    fn vidmode_default_is_zeroed() {
        let m = vidmode_t::default();
        assert!(m.desc.is_null());
        assert_eq!(m.width, 0);
        assert_eq!(m.height, 0);
        assert_eq!(m.wideScreen, FALSE);
    }
}
