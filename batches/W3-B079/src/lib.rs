//! Порт `xash3d/engine/platform/sdl/vid_sdl.c` (512 строк) — SDL-бэкенд
//! видеоподсистемы Xash3D: создание окна, полноэкранные режимы,
//! `R_ChangeDisplaySettings[Fast]`, `VID_SetMode` с откатом к безопасному
//! режиму.
//!
//! Что реально, а что стаб:
//! - РЕАЛЬНО: вся логика режимов — выбор разрешения в [`VidSdl::set_mode`]
//!   (auto `-1` / таблица `vid_mode` / `scr_width`×`scr_height`), ветвление
//!   `R_ChangeDisplaySettings` (нет окна -> create, fullscreen ->
//!   set-resolution, выход из fullscreen, resize), `...Fast` (cvar
//!   width/height, центр окна от СТАРЫХ размеров, widescreen-детект,
//!   `SCR_VidInit` только при изменении), рекурсивный повтор
//!   `VID_CreateWindow` при фейле с `gl_msaa`/`glw_state.safe`, откаты
//!   в `VID_SetMode`, обе ветки `VID_SetScreenResolution`
//!   (основная и `XASH_SDL_USE_FAKEWND`), путь иконки (.tga / Win32).
//! - РЕАЛЬНО (PLATFORM REALIZATION): [`RealSdlVideo`] — прямой SDL2 FFI
//!   без внешних крейтов (`extern "C"` + `#[link(name = "SDL2")]`, стиль
//!   W3-B076): окно, GL-контекст, дисплеи, fullscreen, иконка-TGA
//!   настоящие. Движковые колбэки (cvar/лог/гамма/`SCR_VidInit`/
//!   `R_SaveVideoMode`) — локальный стор в самом адаптере (интегратор
//!   зеркалит его в канонические cvar/engine-вызовы). Дефолты трейта
//!   [`SdlBackend`] для оконных/engine методов — нейтральные
//!   no-window/no-init (`false`/(0,0)/no-op, как NULL-окно в C);
//!   статлесс-методы (дисплеи, `SDL_GetError`, `fs_file_exists`) в
//!   дефолтах — реальный FFI. Полный список — в SUMMARY.md батча.
//! - РЕАЛЬНО (RUNTIME WINDOW): [`WindowGlContext`] — минимальный
//!   window+GL bring-up примитив для хоста (init/create/GL/make-current/
//!   swap interval 0 + `swap_buffers`/размер + RAII-`Drop`); движковый
//!   vid-слой подключит его позже, пока это только платформенный вызов.
//!
//! Компиляторные ветки C (`#ifdef`) смоделированы полями конфига
//! [`VidSdl`]: `use_fakewnd` (`XASH_SDL_USE_FAKEWND`),
//! `window_recreate_platform` (`XASH_SDL_WINDOW_RECREATE`, только Win32),
//! `disable_resize` (`XASH_SDL_DISABLE_RESIZE`), `nomodeswitch`
//! (`XASH_NOMODESWITCH`), `win32_icon_platform`
//! (`_WIN32 && !XASH_64BIT`), `default_mode`
//! (`DEFAULT_MODE_WIDTH/HEIGHT` определены на сборке).
//!
//! Локальные минимальные типы помечены `dedup` — при слиянии заменить
//! каноническими из общих modules (см. NEEDS в SUMMARY.md).

#![allow(dead_code)]

use std::collections::HashMap;

// --- dedup: минимальные dep-типы ---

/// integrator: dedup with types.rs — C `qboolean` (enum/int, 0/1).
/// В Rust-API ниже возвраты `qboolean` замаплены в `bool`; алиас оставлен
/// для интегратора FFI-сигнатур.
pub type qboolean = i32;
/// integrator: dedup with types.rs — C `false`.
pub const QFALSE: qboolean = 0;
/// integrator: dedup with types.rs — C `true`.
pub const QTRUE: qboolean = 1;

/// integrator: dedup with common.h (`#define MAX_STRING 256`).
pub const MAX_STRING: usize = 256;

/// integrator: dedup — `vidmode[]` из `gl_vidnt` (минимально: пара w×h).
pub type VidMode = (i32, i32);

/// `SDL_DisplayMode` (минимум полей, dedup со SDL-привязкой интегратора).
/// `format` — `Uint32` SDL-формат пикселя; `refresh_rate == 0` = don't care.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(C)]
pub struct DisplayMode {
    pub width: i32,
    pub height: i32,
    pub format: u32,
    pub refresh_rate: i32,
}

impl DisplayMode {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height, format: 0, refresh_rate: 0 }
    }
}

/// `SDL_BITSPERPIXEL(X)` = `((X >> 8) & 0xFF)` (SDL_pixels.h).
pub fn sdl_bits_per_pixel(format: u32) -> i32 {
    ((format >> 8) & 0xFF) as i32
}

/// `rserr_t` из vid_sdl.c:26-32 (значения как в C-enum).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub enum RsErr {
    /// `rserr_ok`
    Ok = 0,
    /// `rserr_invalid_fullscreen`
    InvalidFullscreen = 1,
    /// `rserr_invalid_mode`
    InvalidMode = 2,
    /// `rserr_unknown` (в этом файле нигде не возвращается)
    Unknown = 3,
}

/// Уровень `MsgDev(D_*)` (dedup: минимальный набор, встречающийся в файле).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgLevel {
    Error,
    Info,
    Note,
}

// --- dedup: SDL_WINDOW_* флаги (значения SDL2, SDL_video.h) ---

pub const SDL_WINDOW_FULLSCREEN: u32 = 0x0000_0001;
/// `SDL_WINDOW_FULLSCREEN_DESKTOP` = `FULLSCREEN | 0x1000` (SDL_video.h).
pub const SDL_WINDOW_FULLSCREEN_DESKTOP: u32 = SDL_WINDOW_FULLSCREEN | 0x0000_1000;
pub const SDL_WINDOW_OPENGL: u32 = 0x0000_0002;
pub const SDL_WINDOW_SHOWN: u32 = 0x0000_0004;
pub const SDL_WINDOW_BORDERLESS: u32 = 0x0000_0010;
pub const SDL_WINDOW_RESIZABLE: u32 = 0x0000_0020;
/// = `SDL_WINDOW_MOUSE_GRABBED` (алиас `SDL_WINDOW_INPUT_GRABBED`).
pub const SDL_WINDOW_INPUT_GRABBED: u32 = 0x0000_0100;
pub const SDL_WINDOW_MOUSE_FOCUS: u32 = 0x0000_0400;
pub const SDL_WINDOW_ALLOW_HIGHDPI: u32 = 0x0000_2000;
/// `SDL_WINDOWPOS_CENTERED` = `SDL_WINDOWPOS_UNDEFINED - 1` (0x2FFF0000).
pub const SDL_WINDOWPOS_CENTERED: i32 = 0x2FFF_0000u32 as i32;

/// `SDL_INIT_VIDEO` (`SDL_init.h`); подразумевает `SDL_INIT_EVENTS`.
pub const SDL_INIT_VIDEO: u32 = 0x0000_0020;

// --- SDL_GLattr (SDL_video.h, enum SDL_GLattr; только используемые) ---
pub const SDL_GL_RED_SIZE: i32 = 0;
pub const SDL_GL_GREEN_SIZE: i32 = 1;
pub const SDL_GL_BLUE_SIZE: i32 = 2;
pub const SDL_GL_ALPHA_SIZE: i32 = 3;
pub const SDL_GL_DOUBLEBUFFER: i32 = 5;
pub const SDL_GL_DEPTH_SIZE: i32 = 6;
pub const SDL_GL_STENCIL_SIZE: i32 = 7;
pub const SDL_GL_MULTISAMPLEBUFFERS: i32 = 13;
pub const SDL_GL_MULTISAMPLESAMPLES: i32 = 14;

/// Widescreen-детект как в C: НЕ 4:3 (`w*3 != h*4`) и НЕ 5:4 (`w*4 != h*5`).
/// В C это `int`-умножения; здесь `i64`, чтобы не ловить overflow-паннику
/// на мусорных размерах (для валидных режимов результат тот же).
pub fn is_widescreen(width: i32, height: i32) -> bool {
    let (w, h) = (i64::from(width), i64::from(height));
    w * 3 != h * 4 && w * 4 != h * 5
}

/// Обрезка заголовка окна под `string wndname` (`Q_strncpy(..., MAX_STRING)`:
/// максимум `MAX_STRING-1` символов + NUL; здесь — по символам, не байтам).
pub fn truncate_wndname(title: &str) -> String {
    title.chars().take(MAX_STRING - 1).collect()
}

/// Путь иконки как в C: `FS_StripExtension` + `FS_DefaultExtension(".tga")`
/// (после стрипа расширение всегда отсутствует, поэтому всегда дописывается).
/// Точка учитывается только после последнего `/` (как в FS_StripExtension).
pub fn icon_tga_path(iconpath: &str) -> String {
    let slash = iconpath.rfind('/').map(|i| i + 1).unwrap_or(0);
    let stem = match iconpath[slash..].find('.') {
        Some(rel) => &iconpath[..slash + rel],
        None => iconpath,
    };
    format!("{}.tga", stem)
}

/// SDL/GL/engine-вызовы, нужные vid_sdl.c. Реальная реализация —
/// [`RealSdlVideo`] (все 36 методов). Дефолты оконных/engine методов —
/// нейтральные no-window/no-init: `false` там, где C ждёт NULL/-1,
/// (0, 0) для drawable-размера, no-op для сеттеров/колбэков (без
/// сохранённого окна/контекста и движкового стора, как `host.hWnd` в C);
/// статлесс-методы (дисплеи, `sdl_error`, `fs_file_exists`) в дефолтах —
/// реальный SDL2 FFI / `Path::exists`. Тесты переопределяют всё моком.
///
/// Возвраты-`bool` у сеттеров = «не -1» в C (`SDL_SetWindowDisplayMode` /
/// `SDL_SetWindowFullscreen`): в ветке установки C проверяет `== -1`,
/// в ветке выхода из fullscreen — `!= 0`; обе трактовки = «ошибка есть».
pub trait SdlBackend {
    /// `SDL_GetClosestDisplayMode(0, want, got)`; `want.format/refresh = 0`.
    fn closest_display_mode(&mut self, width: i32, height: i32) -> Option<DisplayMode> {
        sdl2_ffi::closest_display_mode(width, height)
    }
    /// `SDL_GetCurrentDisplayMode(0, &mode)` (в C результат не проверяется).
    fn current_display_mode(&mut self) -> DisplayMode {
        sdl2_ffi::current_display_mode()
    }
    /// `SDL_GetDesktopDisplayMode(0, &mode)`.
    fn desktop_display_mode(&mut self) -> DisplayMode {
        sdl2_ffi::desktop_display_mode()
    }
    /// `SDL_CreateWindow(title, x, y, w, h, flags)`; `false` = NULL.
    fn create_window(&mut self, title: &str, x: i32, y: i32, w: i32, h: i32, flags: u32) -> bool {
        let _ = (title, x, y, w, h, flags);
        false // без окна/контекста (RealSdlVideo переопределяет)
    }
    /// `SDL_DestroyWindow(host.hWnd)`
    fn destroy_window(&mut self) {
    }
    /// `SDL_DestroyWindow(fakewnd)`
    fn destroy_fake_window(&mut self) {
    }
    /// `SDL_SetWindowDisplayMode(host.hWnd, &mode)`; `false` = -1.
    fn set_window_display_mode(&mut self, mode: DisplayMode) -> bool {
        let _ = mode;
        false // без окна/контекста (RealSdlVideo переопределяет)
    }
    /// `SDL_SetWindowFullscreen(host.hWnd, FULLSCREEN|0)`; `false` = ошибка.
    fn set_window_fullscreen(&mut self, fullscreen: bool) -> bool {
        let _ = fullscreen;
        false // без окна/контекста (RealSdlVideo переопределяет)
    }
    /// `SDL_SetWindowBordered`
    fn set_window_bordered(&mut self, bordered: bool) {
        let _ = bordered;
    }
    /// `SDL_SetWindowGrab`
    fn set_window_grab(&mut self, grab: bool) {
        let _ = grab;
    }
    /// `SDL_SetWindowResizable`
    fn set_window_resizable(&mut self, resizable: bool) {
        let _ = resizable;
    }
    /// `SDL_SetWindowSize`
    fn set_window_size(&mut self, w: i32, h: i32) {
        let _ = (w, h);
    }
    /// `SDL_SetWindowPosition`
    fn set_window_position(&mut self, x: i32, y: i32) {
        let _ = (x, y);
    }
    /// `SDL_RestoreWindow`
    fn restore_window(&mut self) {
    }
    /// `SDL_MinimizeWindow`
    fn minimize_window(&mut self) {
    }
    /// `SDL_ShowWindow(host.hWnd)`
    fn show_window(&mut self) {
    }
    /// `SDL_HideWindow(host.hWnd)`
    fn hide_window(&mut self) {
    }
    /// `SDL_ShowWindow(fakewnd)`
    fn show_fake_window(&mut self) {
    }
    /// `SDL_HideWindow(fakewnd)`
    fn hide_fake_window(&mut self) {
    }
    /// `SDL_GL_GetDrawableSize(host.hWnd, &w, &h)`
    fn gl_get_drawable_size(&mut self) -> (i32, i32) {
        (0, 0) // без окна (RealSdlVideo переопределяет)
    }
    /// `SDL_GL_MakeCurrent(host.hWnd, glw_state.context)` (ветка RECREATE)
    fn gl_make_current(&mut self) {
    }
    /// `SDL_GetError()` (для сообщения о фейле создания окна)
    fn sdl_error(&mut self) -> String {
        sdl2_ffi::get_error()
    }
    /// `BuildGammaTable(gamma, texgamma)` (часть `VID_StartupGamma`)
    fn build_gamma_table(&mut self, gamma: f32, texgamma: f32) {
        let _ = (gamma, texgamma);
    }
    /// `GL_CreateContext()`
    fn gl_create_context(&mut self) -> bool {
        false // без окна/контекста (RealSdlVideo переопределяет)
    }
    /// `GL_UpdateContext()`
    fn gl_update_context(&mut self) -> bool {
        false // без окна/контекста (RealSdlVideo переопределяет)
    }
    /// `GL_DeleteContext()`
    fn gl_delete_context(&mut self) {
    }
    /// `GL_SetupAttributes()` (перевыбор GL-атрибутов при ретрае окна)
    fn gl_setup_attributes(&mut self) {
    }
    /// `SCR_VidInit()`
    fn scr_vid_init(&mut self) {
    }
    /// `R_SaveVideoMode(width, height)`
    fn save_video_mode(&mut self, w: i32, h: i32) {
        let _ = (w, h);
    }
    /// `Cvar_SetFloat(name, value)`
    fn set_cvar_float(&mut self, name: &str, value: f32) {
        let _ = (name, value);
    }
    /// `Cvar_Set(name, value)` (строковая форма; в файле — только `gl_msaa=0`)
    fn set_cvar_str(&mut self, name: &str, value: &str) {
        let _ = (name, value);
    }
    /// `MsgDev(level, ...)`
    fn msg(&mut self, level: MsgLevel, text: &str) {
        let _ = (level, text);
    }
    /// `Sys_Warn(...)`
    fn sys_warn(&mut self, text: &str) {
        let _ = text;
    }
    /// `FS_FileExists(path, true)` (только Win32-иконка)
    fn fs_file_exists(&mut self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }
    /// Иконка из .tga: `FS_LoadImage` + `SDL_CreateRGBSurfaceFrom` +
    /// `SDL_SetWindowIcon` + `FS_FreeImage`. `false` = картинка не загрузилась
    /// (в C это ветка `if (icon)`, в Win32-ветке ведёт к фолбэку на ресурс 101).
    fn load_and_set_tga_icon(&mut self, tga_path: &str) -> bool {
        let _ = tga_path;
        false // без окна/контекста (RealSdlVideo переопределяет)
    }
    /// Win32-иконка: `LoadImage(iconpath)` / фолбэк `LoadIcon(101)` +
    /// `WIN_SetWindowIcon` (`SetClassLong(GCL_HICON)`); статик-функция C не
    /// портирована отдельно, поглощена этим методом бэкенда.
    fn win32_set_window_icon(&mut self) {
    }
}

// --- РЕАЛЬНЫЙ SDL2 FFI (PLATFORM REALIZATION, без внешних крейтов) ---
// Подмножество C API из /usr/include/SDL2 (SDL 2.32), линк #[link(name="SDL2")],
// стиль зеркалит W3-B076 (sdl2_ffi + конкретный адаптер с usize-хэндлами).
mod sdl2_ffi {
    use super::*;
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_int, c_void};
    use std::ptr;

    /// Сырой `SDL_DisplayMode` SDL2 (`SDL_video.h`): порядок полей НЕ как
    /// у порт-[`DisplayMode`] (format первым, есть `driverdata`).
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RawDisplayMode {
        format: u32,
        w: i32,
        h: i32,
        refresh_rate: i32,
        driverdata: *mut c_void,
    }
    impl Default for RawDisplayMode {
        fn default() -> Self {
            Self { format: 0, w: 0, h: 0, refresh_rate: 0, driverdata: ptr::null_mut() }
        }
    }
    impl From<RawDisplayMode> for DisplayMode {
        fn from(r: RawDisplayMode) -> Self {
            Self { width: r.w, height: r.h, format: r.format, refresh_rate: r.refresh_rate }
        }
    }
    impl From<DisplayMode> for RawDisplayMode {
        fn from(m: DisplayMode) -> Self {
            Self { format: m.format, w: m.width, h: m.height, refresh_rate: m.refresh_rate, driverdata: ptr::null_mut() }
        }
    }

    #[link(name = "SDL2")]
    extern "C" {
        fn SDL_InitSubSystem(flags: u32) -> c_int;
        fn SDL_QuitSubSystem(flags: u32);
        fn SDL_WasInit(flags: u32) -> u32;
        fn SDL_GetError() -> *const c_char;
        fn SDL_GetCurrentVideoDriver() -> *const c_char;
        fn SDL_GetClosestDisplayMode(display_index: c_int, mode: *const RawDisplayMode, closest: *mut RawDisplayMode) -> *mut RawDisplayMode;
        fn SDL_GetCurrentDisplayMode(display_index: c_int, mode: *mut RawDisplayMode) -> c_int;
        fn SDL_GetDesktopDisplayMode(display_index: c_int, mode: *mut RawDisplayMode) -> c_int;
        fn SDL_CreateWindow(title: *const c_char, x: c_int, y: c_int, w: c_int, h: c_int, flags: u32) -> *mut c_void;
        fn SDL_DestroyWindow(window: *mut c_void);
        fn SDL_SetWindowDisplayMode(window: *mut c_void, mode: *const RawDisplayMode) -> c_int;
        fn SDL_SetWindowFullscreen(window: *mut c_void, flags: u32) -> c_int;
        fn SDL_SetWindowBordered(window: *mut c_void, bordered: c_int);
        fn SDL_SetWindowGrab(window: *mut c_void, grabbed: c_int);
        fn SDL_SetWindowResizable(window: *mut c_void, resizable: c_int);
        fn SDL_SetWindowSize(window: *mut c_void, w: c_int, h: c_int);
        fn SDL_SetWindowPosition(window: *mut c_void, x: c_int, y: c_int);
        fn SDL_RestoreWindow(window: *mut c_void);
        fn SDL_MinimizeWindow(window: *mut c_void);
        fn SDL_ShowWindow(window: *mut c_void);
        fn SDL_HideWindow(window: *mut c_void);
        fn SDL_GL_GetDrawableSize(window: *mut c_void, w: *mut c_int, h: *mut c_int);
        fn SDL_GL_CreateContext(window: *mut c_void) -> *mut c_void;
        fn SDL_GL_DeleteContext(context: *mut c_void);
        fn SDL_GL_MakeCurrent(window: *mut c_void, context: *mut c_void) -> c_int;
        fn SDL_GL_SetSwapInterval(interval: c_int) -> c_int;
        fn SDL_GL_SwapWindow(window: *mut c_void);
        fn SDL_GL_SetAttribute(attr: c_int, value: c_int) -> c_int;
        fn SDL_SetWindowIcon(window: *mut c_void, icon: *mut c_void);
        fn SDL_CreateRGBSurfaceFrom(pixels: *mut c_void, w: c_int, h: c_int, depth: c_int, pitch: c_int, rmask: u32, gmask: u32, bmask: u32, amask: u32) -> *mut c_void;
        fn SDL_FreeSurface(surface: *mut c_void);
    }

    unsafe fn to_string(ptr_: *const c_char) -> String {
        if ptr_.is_null() { String::new() } else { CStr::from_ptr(ptr_).to_string_lossy().into_owned() }
    }
    fn handle(id: usize) -> *mut c_void { id as *mut c_void }

    pub(super) fn init_subsystem_video() -> c_int { unsafe { SDL_InitSubSystem(SDL_INIT_VIDEO) } }
    pub(super) fn quit_subsystem_video() { unsafe { SDL_QuitSubSystem(SDL_INIT_VIDEO) } }
    pub(super) fn video_ready() -> bool { unsafe { SDL_WasInit(SDL_INIT_VIDEO) & SDL_INIT_VIDEO != 0 } }
    pub(super) fn get_error() -> String { unsafe { to_string(SDL_GetError()) } }
    pub(super) fn current_video_driver() -> String { unsafe { to_string(SDL_GetCurrentVideoDriver()) } }

    pub(super) fn closest_display_mode(width: i32, height: i32) -> Option<DisplayMode> {
        if !video_ready() { return None; }
        let want = RawDisplayMode { w: width, h: height, ..Default::default() };
        let mut got = RawDisplayMode::default();
        let p = unsafe { SDL_GetClosestDisplayMode(0, &want, &mut got) };
        if p.is_null() { None } else { Some(got.into()) }
    }
    pub(super) fn current_display_mode() -> DisplayMode {
        if !video_ready() { return DisplayMode::default(); }
        let mut m = RawDisplayMode::default();
        if unsafe { SDL_GetCurrentDisplayMode(0, &mut m) } != 0 { DisplayMode::default() } else { m.into() }
    }
    pub(super) fn desktop_display_mode() -> DisplayMode {
        if !video_ready() { return DisplayMode::default(); }
        let mut m = RawDisplayMode::default();
        if unsafe { SDL_GetDesktopDisplayMode(0, &mut m) } != 0 { DisplayMode::default() } else { m.into() }
    }
    pub(super) fn create_window(title: &str, x: i32, y: i32, w: i32, h: i32, flags: u32) -> usize {
        let title = title.split('\0').next().unwrap_or("");
        let c_title = match CString::new(title) { Ok(c) => c, Err(_) => return 0 };
        let p = unsafe { SDL_CreateWindow(c_title.as_ptr(), x, y, w, h, flags) };
        if p.is_null() { 0 } else { p as usize }
    }
    pub(super) fn destroy_window(window: usize) {
        if window != 0 { unsafe { SDL_DestroyWindow(handle(window)) } }
    }
    pub(super) fn set_window_display_mode(window: usize, mode: DisplayMode) -> bool {
        window != 0 && unsafe { SDL_SetWindowDisplayMode(handle(window), &RawDisplayMode::from(mode)) } == 0
    }
    pub(super) fn set_window_fullscreen(window: usize, fullscreen: bool) -> bool {
        window != 0 && unsafe { SDL_SetWindowFullscreen(handle(window), if fullscreen { SDL_WINDOW_FULLSCREEN } else { 0 }) } == 0
    }
    pub(super) fn set_window_bordered(window: usize, bordered: bool) {
        if window != 0 { unsafe { SDL_SetWindowBordered(handle(window), bordered as c_int) } }
    }
    pub(super) fn set_window_grab(window: usize, grab: bool) {
        if window != 0 { unsafe { SDL_SetWindowGrab(handle(window), grab as c_int) } }
    }
    pub(super) fn set_window_resizable(window: usize, resizable: bool) {
        if window != 0 { unsafe { SDL_SetWindowResizable(handle(window), resizable as c_int) } }
    }
    pub(super) fn set_window_size(window: usize, w: i32, h: i32) {
        if window != 0 { unsafe { SDL_SetWindowSize(handle(window), w, h) } }
    }
    pub(super) fn set_window_position(window: usize, x: i32, y: i32) {
        if window != 0 { unsafe { SDL_SetWindowPosition(handle(window), x, y) } }
    }
    pub(super) fn restore_window(window: usize) {
        if window != 0 { unsafe { SDL_RestoreWindow(handle(window)) } }
    }
    pub(super) fn minimize_window(window: usize) {
        if window != 0 { unsafe { SDL_MinimizeWindow(handle(window)) } }
    }
    pub(super) fn show_window(window: usize) {
        if window != 0 { unsafe { SDL_ShowWindow(handle(window)) } }
    }
    pub(super) fn hide_window(window: usize) {
        if window != 0 { unsafe { SDL_HideWindow(handle(window)) } }
    }
    pub(super) fn gl_get_drawable_size(window: usize) -> (i32, i32) {
        if window == 0 { return (0, 0); }
        let (mut w, mut h) = (0, 0);
        unsafe { SDL_GL_GetDrawableSize(handle(window), &mut w, &mut h) };
        (w, h)
    }
    pub(super) fn gl_create_context(window: usize) -> usize {
        if window == 0 { return 0; }
        let p = unsafe { SDL_GL_CreateContext(handle(window)) };
        if p.is_null() { 0 } else { p as usize }
    }
    pub(super) fn gl_delete_context(context: usize) {
        if context != 0 { unsafe { SDL_GL_DeleteContext(handle(context)) } }
    }
    pub(super) fn gl_make_current(window: usize, context: usize) -> bool {
        window != 0 && unsafe { SDL_GL_MakeCurrent(handle(window), handle(context)) } == 0
    }
    pub(super) fn gl_set_swap_interval(interval: i32) -> bool {
        (unsafe { SDL_GL_SetSwapInterval(interval) }) == 0
    }
    pub(super) fn gl_swap_window(window: usize) {
        if window != 0 { unsafe { SDL_GL_SwapWindow(handle(window)) } }
    }
    pub(super) fn gl_set_attribute(attr: i32, value: i32) {
        unsafe { SDL_GL_SetAttribute(attr, value); }
    }
    /// `SDL_CreateRGBSurfaceFrom` + `SDL_SetWindowIcon` + `SDL_FreeSurface`.
    /// Пиксели — RGBA-байты; маски как у `FS_LoadImage`-пути в C
    /// (R=0x000000ff, G=0x0000ff00, B=0x00ff0000, A=0xff000000 при LE-раскладке).
    pub(super) fn set_window_icon_rgba(window: usize, w: i32, h: i32, rgba: &[u8]) -> bool {
        if window == 0 || w <= 0 || h <= 0 || rgba.len() < (w as usize) * (h as usize) * 4 { return false; }
        let surf = unsafe {
            SDL_CreateRGBSurfaceFrom(rgba.as_ptr() as *mut c_void, w, h, 32, w * 4, 0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0xff00_0000)
        };
        if surf.is_null() { return false; }
        unsafe { SDL_SetWindowIcon(handle(window), surf); SDL_FreeSurface(surf); }
        true
    }
}

/// Гамма-таблица как `BuildGammaTable`: `255 * (i/255)^gamma`, кламп в `0..=255`.
pub fn gamma_table_for(gamma: f32) -> [u8; 256] {
    let mut t = [0u8; 256];
    for (i, v) in t.iter_mut().enumerate() {
        *v = ((i as f32 / 255.0).powf(gamma) * 255.0).clamp(0.0, 255.0) as u8;
    }
    t
}

/// Минимальный декодер TGA -> RGBA (замена `FS_LoadImage` пути иконки;
/// SDL2 сам TGA не грузит, а `SDL_image` здесь не линкуем — стиль B076).
/// Поддерживает: type 2 (raw truecolor), 10 (RLE truecolor), 3/11 (gray),
/// глубина 24/32/8, origin top/right по дескриптору. Colormapped (1/9)
/// и 15/16 бит -> `None`. Возврат: `(w, h, rgba)` top-down RGBA.
pub fn decode_tga_to_rgba(data: &[u8]) -> Option<(i32, i32, Vec<u8>)> {
    if data.len() < 18 { return None; }
    let id_len = data[0] as usize;
    let image_type = data[2];
    let w = u16::from_le_bytes([data[12], data[13]]) as i32;
    let h = u16::from_le_bytes([data[14], data[15]]) as i32;
    let depth = data[16];
    let descriptor = data[17];
    if w <= 0 || h <= 0 || !matches!(image_type, 2 | 3 | 10 | 11) { return None; }
    let bpp = match depth { 24 => 3, 32 => 4, 8 => 1, _ => return None };
    if matches!(image_type, 2 | 10) && depth == 8 { return None; }
    let mut off = 18usize.checked_add(id_len)?;
    let (wu, hu) = (w as usize, h as usize);
    let count = wu.checked_mul(hu)?;
    let mut rgba = vec![0u8; count.checked_mul(4)?];
    let top = descriptor & 0x20 != 0;
    let right = descriptor & 0x10 != 0;
    let put = |rgba: &mut [u8], idx: usize, px: &[u8]| {
        let (sx, sy) = (idx % wu, idx / wu);
        let dx = if right { wu - 1 - sx } else { sx };
        let dy = if top { sy } else { hu - 1 - sy };
        let d = (dy * wu + dx) * 4;
        let (r, g, b, a) = if bpp == 1 { (px[0], px[0], px[0], 255) } else { (px[2], px[1], px[0], if bpp == 4 { px[3] } else { 255 }) };
        rgba[d..d + 4].copy_from_slice(&[r, g, b, a]);
    };
    if matches!(image_type, 2 | 3) {
        for i in 0..count {
            let px = data.get(off..off + bpp)?;
            put(&mut rgba, i, px);
            off += bpp;
        }
    } else {
        let mut i = 0usize;
        while i < count {
            let header = *data.get(off)?;
            off += 1;
            let n = (header & 0x7f) as usize + 1;
            if i + n > count { return None; }
            if header & 0x80 != 0 {
                let px = data.get(off..off + bpp)?.to_vec();
                off += bpp;
                for _ in 0..n { put(&mut rgba, i, &px); i += 1; }
            } else {
                for _ in 0..n {
                    let px = data.get(off..off + bpp)?;
                    put(&mut rgba, i, px);
                    off += bpp;
                    i += 1;
                }
            }
        }
    }
    Some((w, h, rgba))
}

/// Реальный SDL2-адаптер [`SdlBackend`]: все 36 методов поверх libSDL2
/// (+ локальный движковый стор: cvar/лог/гамма/счётчики). Хэндлы —
/// `SDL_Window*`/`SDL_GLContext` как `usize` (0 = нет), как в W3-B076.
/// Окно `title == "fakewnd"` кладётся в fake-слот (`SDL_CreateWindow`
/// ветки `XASH_SDL_USE_FAKEWND`), остальные — в основной (в C это
/// `host.hWnd` против статик-`fakewnd`). `Drop` не чинит SDL:
/// вызывайте [`RealSdlVideo::shutdown_video`] / трейт-`destroy_*`
/// явно — иначе `SDL_QuitSubSystem` закрыл бы подсистему, поднятую
/// приложением-интегратором снаружи.
#[derive(Debug)]
pub struct RealSdlVideo {
    window: usize,
    fake_window: usize,
    gl_context: usize,
    /// Желаемый swap-интервал (`SDL_GL_SetSwapInterval` при создании/
    /// обновлении контекста); применяется в [`SdlBackend::gl_create_context`].
    pub swap_interval: i32,
    /// MSAA-сэмплы для [`SdlBackend::gl_setup_attributes`]; синкается из
    /// cvar `gl_msaa` в `set_cvar_float`/`set_cvar_str` (как `gl_msaa->integer`).
    pub msaa_samples: i32,
    gamma_table: [u8; 256],
    tex_gamma_table: [u8; 256],
    cvars_f: HashMap<String, f32>,
    cvars_s: HashMap<String, String>,
    logs: Vec<(MsgLevel, String)>,
    warnings: Vec<String>,
    saved_video_mode: Option<(i32, i32)>,
    scr_vid_init_count: u32,
}

/// Алиас удобного имени для интегратора (стиль W3-B076).
pub type Sdl2Video = RealSdlVideo;

impl Default for RealSdlVideo {
    fn default() -> Self { Self::new() }
}

impl RealSdlVideo {
    pub fn new() -> Self {
        Self {
            window: 0,
            fake_window: 0,
            gl_context: 0,
            swap_interval: 1,
            msaa_samples: 0,
            gamma_table: gamma_table_for(1.0),
            tex_gamma_table: gamma_table_for(1.0),
            cvars_f: HashMap::new(),
            cvars_s: HashMap::new(),
            logs: Vec::new(),
            warnings: Vec::new(),
            saved_video_mode: None,
            scr_vid_init_count: 0,
        }
    }
    /// С окном, созданным снаружи (`SDL_Window*` как `usize`).
    pub fn with_window(window: usize) -> Self {
        Self { window, ..Self::new() }
    }
    /// `SDL_InitSubSystem(SDL_INIT_VIDEO)`; `Err(SDL_GetError())` при фейле
    /// (headless без драйвера — штатный путь, не паника).
    pub fn init_video(&mut self) -> Result<(), String> {
        if sdl2_ffi::init_subsystem_video() != 0 {
            Err(sdl2_ffi::get_error())
        } else {
            Ok(())
        }
    }
    /// Удалить контекст и окна, затем `SDL_QuitSubSystem(SDL_INIT_VIDEO)`.
    pub fn shutdown_video(&mut self) {
        self.gl_delete_context();
        self.destroy_window();
        self.destroy_fake_window();
        if sdl2_ffi::video_ready() { sdl2_ffi::quit_subsystem_video(); }
    }
    /// Поднята ли видео-подсистема (`SDL_WasInit(SDL_INIT_VIDEO)`).
    pub fn video_ready(&self) -> bool { sdl2_ffi::video_ready() }
    /// `SDL_GetCurrentVideoDriver()` (`""` до иницита).
    pub fn video_driver_name(&self) -> String { sdl2_ffi::current_video_driver() }
    pub fn window_ptr(&self) -> usize { self.window }
    pub fn fake_window_ptr(&self) -> usize { self.fake_window }
    pub fn gl_context_ptr(&self) -> usize { self.gl_context }
    pub fn gamma_table(&self) -> &[u8; 256] { &self.gamma_table }
    pub fn tex_gamma_table(&self) -> &[u8; 256] { &self.tex_gamma_table }
    pub fn cvar_float(&self, name: &str) -> Option<f32> { self.cvars_f.get(name).copied() }
    pub fn cvar_str(&self, name: &str) -> Option<&str> { self.cvars_s.get(name).map(String::as_str) }
    pub fn logs(&self) -> &[(MsgLevel, String)] { &self.logs }
    pub fn warnings(&self) -> &[String] { &self.warnings }
    pub fn saved_video_mode(&self) -> Option<(i32, i32)> { self.saved_video_mode }
    pub fn scr_vid_init_count(&self) -> u32 { self.scr_vid_init_count }

    /// `SDL_GL_SetSwapInterval(interval)` (в трейте такого метода нет —
    /// аддитивный хелпер, как в W3-B076). Запоминает желаемое значение
    /// всегда; в SDL уходит только если есть живой контекст (без него
    /// SDL требует current context и вернёт ошибку) — `false`.
    pub fn set_swap_interval(&mut self, interval: i32) -> bool {
        self.swap_interval = interval;
        if self.gl_context == 0 { return false; }
        sdl2_ffi::gl_set_swap_interval(interval)
    }
    fn apply_swap_interval(&mut self) -> bool {
        if self.gl_context == 0 { return false; }
        sdl2_ffi::gl_set_swap_interval(self.swap_interval)
    }
}

impl SdlBackend for RealSdlVideo {
    fn closest_display_mode(&mut self, w: i32, h: i32) -> Option<DisplayMode> {
        sdl2_ffi::closest_display_mode(w, h)
    }
    fn current_display_mode(&mut self) -> DisplayMode { sdl2_ffi::current_display_mode() }
    fn desktop_display_mode(&mut self) -> DisplayMode { sdl2_ffi::desktop_display_mode() }

    fn create_window(&mut self, title: &str, x: i32, y: i32, w: i32, h: i32, flags: u32) -> bool {
        if !self.video_ready() && self.init_video().is_err() {
            return false; // headless без драйвера: graceful false, как NULL в C
        }
        let slot = if title == "fakewnd" { &mut self.fake_window } else { &mut self.window };
        // Не теряем предыдущее окно слота (RECREATE-ветка C зовёт destroy сама).
        let old = std::mem::replace(slot, 0);
        if old != 0 { sdl2_ffi::destroy_window(old); }
        let created = sdl2_ffi::create_window(title, x, y, w, h, flags);
        *slot = created;
        created != 0
    }
    fn destroy_window(&mut self) {
        sdl2_ffi::destroy_window(self.window);
        self.window = 0;
        // SDL уничтожает GL-контекст вместе с окном: забываем хэндл, НЕ
        // зовём SDL_GL_DeleteContext (был бы double-free); обычный путь
        // VidSdl::destroy_window зовёт gl_delete_context() заранее.
        self.gl_context = 0;
    }
    fn destroy_fake_window(&mut self) {
        sdl2_ffi::destroy_window(self.fake_window);
        self.fake_window = 0;
    }
    fn set_window_display_mode(&mut self, mode: DisplayMode) -> bool {
        sdl2_ffi::set_window_display_mode(self.window, mode)
    }
    fn set_window_fullscreen(&mut self, fullscreen: bool) -> bool {
        sdl2_ffi::set_window_fullscreen(self.window, fullscreen)
    }
    fn set_window_bordered(&mut self, bordered: bool) { sdl2_ffi::set_window_bordered(self.window, bordered) }
    fn set_window_grab(&mut self, grab: bool) { sdl2_ffi::set_window_grab(self.window, grab) }
    fn set_window_resizable(&mut self, resizable: bool) { sdl2_ffi::set_window_resizable(self.window, resizable) }
    fn set_window_size(&mut self, w: i32, h: i32) { sdl2_ffi::set_window_size(self.window, w, h) }
    fn set_window_position(&mut self, x: i32, y: i32) { sdl2_ffi::set_window_position(self.window, x, y) }
    fn restore_window(&mut self) { sdl2_ffi::restore_window(self.window) }
    fn minimize_window(&mut self) { sdl2_ffi::minimize_window(self.window) }
    fn show_window(&mut self) { sdl2_ffi::show_window(self.window) }
    fn hide_window(&mut self) { sdl2_ffi::hide_window(self.window) }
    fn show_fake_window(&mut self) { sdl2_ffi::show_window(self.fake_window) }
    fn hide_fake_window(&mut self) { sdl2_ffi::hide_window(self.fake_window) }
    fn gl_get_drawable_size(&mut self) -> (i32, i32) { sdl2_ffi::gl_get_drawable_size(self.window) }
    fn gl_make_current(&mut self) {
        // RECREATE-ветка: окно новое, контекст — сохранённый хэндл (может
        // быть 0 после destroy — SDL тогда просто отвязывает контекст).
        let _ = sdl2_ffi::gl_make_current(self.window, self.gl_context);
    }
    fn sdl_error(&mut self) -> String { sdl2_ffi::get_error() }

    fn build_gamma_table(&mut self, gamma: f32, texgamma: f32) {
        self.gamma_table = gamma_table_for(gamma);
        self.tex_gamma_table = gamma_table_for(texgamma);
    }
    fn gl_create_context(&mut self) -> bool {
        if self.window == 0 { return false; }
        if self.gl_context != 0 {
            return sdl2_ffi::gl_make_current(self.window, self.gl_context) && self.apply_swap_interval();
        }
        let ctx = sdl2_ffi::gl_create_context(self.window);
        if ctx == 0 { return false; }
        self.gl_context = ctx;
        sdl2_ffi::gl_make_current(self.window, ctx) && self.apply_swap_interval()
    }
    fn gl_update_context(&mut self) -> bool {
        if self.window == 0 { return false; }
        if self.gl_context == 0 { return self.gl_create_context(); }
        sdl2_ffi::gl_make_current(self.window, self.gl_context) && self.apply_swap_interval()
    }
    fn gl_delete_context(&mut self) {
        sdl2_ffi::gl_delete_context(self.gl_context);
        self.gl_context = 0;
    }
    fn gl_setup_attributes(&mut self) {
        // До SDL_Init/Video SDL_GL_SetAttribute трогать нельзя — no-op
        // (путь ретрая в VidSdl зовёт это уже после попытки CreateWindow).
        if !self.video_ready() { return; }
        // Дефолты адаптера (интегратор крутит поля/константы под движок):
        // RGBA8, depth 24, stencil 8, doublebuffer вкл, MSAA — из поля.
        sdl2_ffi::gl_set_attribute(SDL_GL_RED_SIZE, 8);
        sdl2_ffi::gl_set_attribute(SDL_GL_GREEN_SIZE, 8);
        sdl2_ffi::gl_set_attribute(SDL_GL_BLUE_SIZE, 8);
        sdl2_ffi::gl_set_attribute(SDL_GL_ALPHA_SIZE, 8);
        sdl2_ffi::gl_set_attribute(SDL_GL_DEPTH_SIZE, 24);
        sdl2_ffi::gl_set_attribute(SDL_GL_STENCIL_SIZE, 8);
        sdl2_ffi::gl_set_attribute(SDL_GL_DOUBLEBUFFER, 1);
        sdl2_ffi::gl_set_attribute(SDL_GL_MULTISAMPLEBUFFERS, if self.msaa_samples > 0 { 1 } else { 0 });
        sdl2_ffi::gl_set_attribute(SDL_GL_MULTISAMPLESAMPLES, self.msaa_samples.max(0));
    }
    fn scr_vid_init(&mut self) { self.scr_vid_init_count += 1; }
    fn save_video_mode(&mut self, w: i32, h: i32) { self.saved_video_mode = Some((w, h)); }
    fn set_cvar_float(&mut self, name: &str, value: f32) {
        if name == "gl_msaa" { self.msaa_samples = value as i32; }
        self.cvars_f.insert(name.to_string(), value);
    }
    fn set_cvar_str(&mut self, name: &str, value: &str) {
        if name == "gl_msaa" {
            if let Ok(v) = value.parse::<i32>() { self.msaa_samples = v; }
        }
        self.cvars_s.insert(name.to_string(), value.to_string());
    }
    fn msg(&mut self, level: MsgLevel, text: &str) {
        self.logs.push((level, text.to_string()));
    }
    fn sys_warn(&mut self, text: &str) {
        self.warnings.push(text.to_string());
    }
    fn fs_file_exists(&mut self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }
    fn load_and_set_tga_icon(&mut self, tga_path: &str) -> bool {
        if self.window == 0 { return false; }
        let data = match std::fs::read(tga_path) { Ok(d) => d, Err(_) => return false };
        let (w, h, rgba) = match decode_tga_to_rgba(&data) { Some(v) => v, None => return false };
        sdl2_ffi::set_window_icon_rgba(self.window, w, h, &rgba)
    }
    fn win32_set_window_icon(&mut self) {
        // Только ветка `_WIN32 && !XASH_64BIT` в C; на этой платформе
        // вызова нет (VidSdl ставит флаг сам), здесь — честный no-op.
        #[cfg(windows)]
        {
            // Ресурс 101 / LoadImage через Win32 в этом standalone-порте
            // не воспроизводится (нет winapi-крейтов по условию) —
            // интегратор на Windows подставляет свою реализацию.
        }
    }
}

/// Минимальный реальный window+GL bring-up примитив для хоста (RUNTIME
/// WINDOW): владелец [`RealSdlVideo`], внутри которого живут
/// `SDL_Window*` и `SDL_GLContext` как `usize` (0 = нет, стиль этого
/// батча). Одного вызова [`WindowGlContext::create_window_gl`] хватает,
/// чтобы получить показанное окно с текущим GL-контекстом и без vsync;
/// движковый vid-слой (`VidSdl`) этот примитив пока не зовёт — батч
/// даёт только платформенную точку входа.
///
/// Нюансы: `title == "fakewnd"` не использовать (у `RealSdlVideo` это
/// fake-слот `XASH_SDL_USE_FAKEWND`, а не главное окно). `Drop`
/// намеренно НЕ зовёт `SDL_QuitSubSystem` — так же, как у
/// `RealSdlVideo`: видео-подсистему мог поднять хост снаружи, и
/// её refcount — его.
pub struct WindowGlContext {
    backend: RealSdlVideo,
}

impl WindowGlContext {
    /// Поднять видео-подсистему (если хост её ещё не поднял), создать
    /// окно `SDL_WINDOW_OPENGL|SDL_WINDOW_SHOWN` (+`FULLSCREEN_DESKTOP`
    /// при `fullscreen`) по центру, GL-контекст, сделать его current и
    /// выставить swap interval 0 (без vsync). Все шаги — настоящие
    /// вызовы `RealSdlVideo`/`SdlBackend` (`init_video` ->
    /// `gl_setup_attributes` -> `create_window` -> `gl_create_context`,
    /// внутри которого make-current + применение swap-интервала,
    /// затем явные `gl_make_current` + `set_swap_interval(0)`).
    ///
    /// Ошибки — `Err(String)` с текстом `SDL_GetError()` (`sdl_error`)
    /// после `": "`; headless (init/окно/GL недоступны) — штатный
    /// `Err`-путь, не паника, `Self` не строится. Частично поднятое
    /// при фейле чистится здесь же (контекст перед окном, как в
    /// `VidSdl::destroy_window`); подсистему гасит (`shutdown_video`)
    /// только если поднял её этот вызов, иначе refcount хоста цел.
    pub fn create_window_gl(
        title: &str,
        w: i32,
        h: i32,
        fullscreen: bool,
    ) -> Result<Self, String> {
        let mut backend = RealSdlVideo::new();
        backend.swap_interval = 0; // применится внутри gl_create_context
        let mut initted_here = false;
        if !backend.video_ready() {
            backend
                .init_video()
                .map_err(|e| format!("SDL_InitSubSystem(SDL_INIT_VIDEO): {e}"))?;
            initted_here = true;
        }
        backend.gl_setup_attributes();
        let mut flags = SDL_WINDOW_OPENGL | SDL_WINDOW_SHOWN;
        if fullscreen {
            flags |= SDL_WINDOW_FULLSCREEN_DESKTOP;
        }
        if !backend.create_window(
            title,
            SDL_WINDOWPOS_CENTERED,
            SDL_WINDOWPOS_CENTERED,
            w,
            h,
            flags,
        ) {
            let err = backend.sdl_error();
            if initted_here {
                backend.shutdown_video();
            }
            return Err(format!("SDL_CreateWindow: {err}"));
        }
        if !backend.gl_create_context() {
            let err = backend.sdl_error();
            backend.gl_delete_context();
            backend.destroy_window();
            if initted_here {
                backend.shutdown_video();
            }
            return Err(format!("SDL_GL_CreateContext: {err}"));
        }
        backend.gl_make_current();
        if !backend.set_swap_interval(0) {
            let err = backend.sdl_error();
            backend.gl_delete_context();
            backend.destroy_window();
            if initted_here {
                backend.shutdown_video();
            }
            return Err(format!("SDL_GL_SetSwapInterval(0): {err}"));
        }
        Ok(Self { backend })
    }

    /// `SDL_GL_SwapWindow(window)` (реальный FFI, null-guard по хэндлу).
    pub fn swap_buffers(&self) {
        sdl2_ffi::gl_swap_window(self.backend.window_ptr());
    }

    /// Drawable-размер окна (`SDL_GL_GetDrawableSize`, HiDPI-aware;
    /// напрямую через тот же `sdl2_ffi`-вызов, что у
    /// `RealSdlVideo::gl_get_drawable_size`, т.к. трейт-метод — `&mut`).
    pub fn size(&self) -> (i32, i32) {
        sdl2_ffi::gl_get_drawable_size(self.backend.window_ptr())
    }

    /// Сырой `SDL_Window*` как `usize` (ненулевой после успешного
    /// `create_window_gl`).
    pub fn window_ptr(&self) -> usize {
        self.backend.window_ptr()
    }

    /// Сырой `SDL_GLContext` как `usize` (ненулевой после успешного
    /// `create_window_gl`).
    pub fn gl_context_ptr(&self) -> usize {
        self.backend.gl_context_ptr()
    }
}

impl Drop for WindowGlContext {
    // Порядок как в VidSdl::destroy_window: сначала контекст, потом
    // окно (destroy_window трейт-метод контекст сам только «забывает»).
    // Null-safe: обе ffi-обёртки пропускают хэндл 0. Без QuitSubSystem.
    fn drop(&mut self) {
        self.backend.gl_delete_context();
        self.backend.destroy_window();
    }
}

/// Состояние SDL-видео (+ минимальные зеркала полей движка, dedup).
///
/// Поля зеркалят cvar/host/glState/glConfig, которые читает/пишет vid_sdl.c;
/// сеттеры cvar дополнительно зовут бэкенд, а зеркала в этом модуле
/// обновляются вручную там, где C читает их обратно (см. каждое место).
pub struct VidSdl<B: SdlBackend> {
    pub backend: B,
    // --- конфиг сборки (C #ifdef) ---
    /// `XASH_SDL_USE_FAKEWND`
    pub use_fakewnd: bool,
    /// `XASH_SDL_WINDOW_RECREATE` (только Win32-сборки)
    pub window_recreate_platform: bool,
    /// `XASH_SDL_DISABLE_RESIZE`
    pub disable_resize: bool,
    /// `XASH_NOMODESWITCH`
    pub nomodeswitch: bool,
    /// `_WIN32 && !XASH_64BIT`
    pub win32_icon_platform: bool,
    /// `DEFAULT_MODE_WIDTH/HEIGHT` определены на сборке (`None` = нет)
    pub default_mode: Option<(i32, i32)>,
    /// `DEFAULT_FULLSCREEN` (значение cvar `fullscreen` при auto-режиме)
    pub default_fullscreen: f32,
    // --- GI / cvars (зеркала) ---
    /// `GI->title` (обрезается в `wndname` при создании окна, как в C)
    pub title: String,
    /// `GI->gamefolder`, `GI->iconpath`
    pub gamefolder: String,
    pub iconpath: String,
    /// `vid_highdpi->integer`
    pub highdpi: bool,
    /// `r_xpos->integer`, `r_ypos->integer`
    pub xpos: i32,
    pub ypos: i32,
    /// cvar `fullscreen` (целое значение); `Cvar_VariableInteger("fullscreen")`
    pub fullscreen_cvar: i32,
    /// `vid_fullscreen->modified`
    pub vid_fullscreen_modified: bool,
    /// `vid_mode->integer` (`-1` = auto)
    pub vid_mode: i32,
    /// `vid_mode->modified`
    pub vid_mode_modified: bool,
    /// `num_vidmodes`
    pub num_vidmodes: i32,
    /// `vidmode[]` (dedup)
    pub vidmodes: Vec<VidMode>,
    /// `scr_width->integer`, `scr_height->integer`
    pub scr_width: i32,
    pub scr_height: i32,
    /// `vid_gamma->value`, `vid_texgamma->value`
    pub vid_gamma: f32,
    pub vid_texgamma: f32,
    /// `gl_msaa->integer`
    pub gl_msaa: i32,
    /// `gl_swapInterval->modified` (в `VID_SetMode` ставится всегда)
    pub swap_interval_modified: bool,
    // --- host / glw_state (зеркала) ---
    /// `host.hWnd != NULL`
    pub window_exists: bool,
    /// `fakewnd != NULL` (ветка FAKEWND)
    pub fakewnd_exists: bool,
    /// `static qboolean recreate` (ветка RECREATE; ставится в restore)
    pub recreate: bool,
    /// `host.window_center_x/y`
    pub window_center_x: i32,
    pub window_center_y: i32,
    /// `glw_state.initialized`
    pub gl_initialized: bool,
    /// `glw_state.safe`
    pub gl_safe: i32,
    /// `glw_state.desktopBitsPixel`
    pub desktop_bits_pixel: i32,
    /// `glw_state.desktopWidth/Height`
    pub desktop_width: i32,
    pub desktop_height: i32,
    // --- glState (зеркало, минимум полей) ---
    pub gl_width: i32,
    pub gl_height: i32,
    pub gl_fullscreen: bool,
    pub gl_widescreen: bool,
    // --- glConfig (зеркало, минимум полей) ---
    pub prev_width: i32,
    pub prev_height: i32,
    /// `glConfig.prev_mode` (значение cvar `vid_mode` для отката)
    pub prev_mode: i32,
}

impl<B: SdlBackend> VidSdl<B> {
    pub fn new(backend: B, title: impl Into<String>) -> Self {
        Self {
            backend,
            use_fakewnd: false,
            window_recreate_platform: false,
            disable_resize: false,
            nomodeswitch: false,
            win32_icon_platform: false,
            default_mode: None,
            default_fullscreen: 1.0,
            title: title.into(),
            gamefolder: String::new(),
            iconpath: String::new(),
            highdpi: false,
            xpos: 0,
            ypos: 0,
            fullscreen_cvar: 0,
            vid_fullscreen_modified: false,
            vid_mode: -1,
            vid_mode_modified: false,
            num_vidmodes: 0,
            vidmodes: Vec::new(),
            scr_width: 0,
            scr_height: 0,
            vid_gamma: 1.0,
            vid_texgamma: 1.0,
            gl_msaa: 0,
            swap_interval_modified: false,
            window_exists: false,
            fakewnd_exists: false,
            recreate: false,
            window_center_x: 0,
            window_center_y: 0,
            gl_initialized: false,
            gl_safe: -1,
            desktop_bits_pixel: 0,
            desktop_width: 0,
            desktop_height: 0,
            gl_width: 0,
            gl_height: 0,
            gl_fullscreen: false,
            gl_widescreen: false,
            prev_width: 0,
            prev_height: 0,
            prev_mode: 0,
        }
    }

    /// `VID_StartupGamma`: построить гамма-таблицу + лог.
    pub fn startup_gamma(&mut self) {
        self.backend.build_gamma_table(self.vid_gamma, self.vid_texgamma);
        self.backend.msg(MsgLevel::Note, "VID_StartupGamma: software gamma initialized\n");
    }

    fn base_flags(&self) -> u32 {
        let mut flags = SDL_WINDOW_OPENGL;
        if self.highdpi {
            flags |= SDL_WINDOW_ALLOW_HIGHDPI;
        }
        flags
    }

    /// `VID_SetScreenResolution` (основная ветка). `qboolean` -> `bool`.
    fn set_screen_resolution_main(&mut self, width: i32, height: i32) -> bool {
        let got = match self.backend.closest_display_mode(width, height) {
            Some(m) => m,
            None => return false,
        };
        self.backend.msg(
            MsgLevel::Note,
            &format!("Got closest display mode: {}x{}@{}\n", got.width, got.height, got.refresh_rate),
        );
        if self.window_recreate_platform && self.recreate {
            // XASH_SDL_WINDOW_RECREATE: пересоздать окно (C результат не проверяет)
            self.backend.destroy_window();
            let title = truncate_wndname(&self.title);
            let flags = self.base_flags()
                | SDL_WINDOW_SHOWN
                | SDL_WINDOW_BORDERLESS
                | SDL_WINDOW_INPUT_GRABBED;
            self.window_exists =
                self.backend.create_window(&title, 0, 0, width, height, flags);
            self.backend.gl_make_current();
            self.recreate = false;
        }
        if !self.backend.set_window_display_mode(got) {
            return false;
        }
        if !self.backend.set_window_fullscreen(true) {
            return false;
        }
        self.backend.set_window_bordered(false);
        self.backend.set_window_grab(true);
        self.backend.set_window_size(got.width, got.height);
        let (w, h) = self.backend.gl_get_drawable_size();
        self.change_display_settings_fast(w, h);
        true
    }

    /// `VID_SetScreenResolution` (ветка `XASH_SDL_USE_FAKEWND`).
    fn set_screen_resolution_fakewnd(&mut self, width: i32, height: i32) -> bool {
        let got = match self.backend.closest_display_mode(width, height) {
            Some(m) => m,
            None => return false,
        };
        self.backend.msg(
            MsgLevel::Note,
            &format!("Got closest display mode: {}x{}@{}\n", got.width, got.height, got.refresh_rate),
        );
        if self.fakewnd_exists {
            self.backend.destroy_fake_window();
            self.fakewnd_exists = false;
        }
        // Как в C: SDL_CreateWindow("fakewnd", CENTERED, CENTERED, got.h, got.w, ...)
        // — ширина/высота демо-окна перепутаны в оригинале, сохранено.
        let flags = SDL_WINDOW_OPENGL
            | SDL_WINDOW_SHOWN
            | SDL_WINDOW_BORDERLESS
            | SDL_WINDOW_INPUT_GRABBED
            | SDL_WINDOW_FULLSCREEN;
        self.fakewnd_exists = self.backend.create_window(
            "fakewnd",
            SDL_WINDOWPOS_CENTERED,
            SDL_WINDOWPOS_CENTERED,
            got.height,
            got.width,
            flags,
        );
        if !self.fakewnd_exists {
            return false;
        }
        if !self.backend.set_window_display_mode(got) {
            return false;
        }
        if !self.backend.set_window_fullscreen(true) {
            return false;
        }
        self.backend.set_window_bordered(false);
        self.backend.set_window_position(0, 0);
        self.backend.set_window_grab(true);
        self.backend.hide_window();
        self.backend.show_window();
        self.backend.set_window_size(got.width, got.height);
        let (w, h) = self.backend.gl_get_drawable_size();
        self.change_display_settings_fast(w, h);
        self.backend.hide_fake_window();
        true
    }

    /// `VID_SetScreenResolution` (диспетч по `use_fakewnd`).
    pub fn set_screen_resolution(&mut self, width: i32, height: i32) -> bool {
        if self.use_fakewnd {
            self.set_screen_resolution_fakewnd(width, height)
        } else {
            self.set_screen_resolution_main(width, height)
        }
    }

    /// `VID_RestoreScreenResolution` (обе ветки по `use_fakewnd`).
    pub fn restore_screen_resolution(&mut self) {
        if self.use_fakewnd {
            if self.fakewnd_exists {
                self.backend.show_fake_window();
                self.backend.destroy_fake_window();
                self.fakewnd_exists = false;
            }
            if self.fullscreen_cvar == 0 {
                self.backend.set_window_bordered(true);
                self.backend.set_window_grab(false);
            } else {
                self.backend.minimize_window();
            }
        } else if self.fullscreen_cvar == 0 {
            self.backend.set_window_bordered(true);
            self.backend.set_window_grab(false);
        } else {
            self.backend.minimize_window();
            self.backend.set_window_fullscreen(false);
            self.recreate = true;
        }
    }

    /// Ветка иконки из .tga (общая часть `VID_CreateWindow`, else-блок C).
    fn set_icon_from_tga(&mut self) {
        let path = icon_tga_path(&self.iconpath.clone());
        let loaded = self.backend.load_and_set_tga_icon(&path);
        if self.win32_icon_platform && !loaded {
            // C: фолбэк WIN_SetWindowIcon(LoadIcon(..., 101)) при !icon
            self.backend.win32_set_window_icon();
        }
    }

    /// `VID_CreateWindow`. При фейле создания и (`gl_msaa != 0 || safe >= 0`)
    /// сбрасывает MSAA, инкрементит `safe`, перевыбирает атрибуты и
    /// рекурсивно повторяет — как в C (включая риск бесконечной рекурсии
    /// при `safe >= 0` от рождения; в движке `safe` стартует с -1).
    pub fn create_window(&mut self, width: i32, height: i32, fullscreen: bool) -> bool {
        let title = truncate_wndname(&self.title);
        let base = self.base_flags();
        let created = if !fullscreen {
            let mut flags = base | SDL_WINDOW_MOUSE_FOCUS;
            if !self.disable_resize {
                flags |= SDL_WINDOW_RESIZABLE;
            }
            self.backend.create_window(&title, self.xpos, self.ypos, width, height, flags)
        } else {
            let flags = base
                | SDL_WINDOW_FULLSCREEN
                | SDL_WINDOW_SHOWN
                | SDL_WINDOW_BORDERLESS
                | SDL_WINDOW_INPUT_GRABBED;
            self.backend.create_window(&title, 0, 0, width, height, flags)
        };
        self.window_exists = created;
        if !created {
            let err = self.backend.sdl_error();
            self.backend.msg(
                MsgLevel::Error,
                &format!("VID_CreateWindow: couldn't create '{}': {}\n", title, err),
            );
            if self.gl_msaa != 0 || self.gl_safe >= 0 {
                self.backend.set_cvar_str("gl_msaa", "0");
                self.gl_msaa = 0;
                self.gl_safe += 1;
                self.backend.gl_setup_attributes();
                return self.create_window(width, height, fullscreen);
            }
            return false;
        }
        if fullscreen {
            if !self.set_screen_resolution(width, height) {
                return false;
            }
        } else {
            self.restore_screen_resolution();
        }
        // Иконка окна (Win32-ico ветка только при win32_icon_platform)
        if self.win32_icon_platform && self.backend.fs_file_exists(&self.iconpath.clone()) {
            self.backend.win32_set_window_icon();
        } else {
            self.set_icon_from_tga();
        }
        self.backend.show_window();
        if !self.gl_initialized {
            if !self.backend.gl_create_context() {
                return false;
            }
            self.gl_initialized = true;
            self.startup_gamma();
        } else if !self.backend.gl_update_context() {
            return false;
        }
        let (w, h) = self.backend.gl_get_drawable_size();
        self.change_display_settings_fast(w, h);
        true
    }

    /// `VID_DestroyWindow`
    pub fn destroy_window(&mut self) {
        self.backend.gl_delete_context();
        self.gl_initialized = false;
        self.restore_screen_resolution();
        if self.window_exists {
            self.backend.destroy_window();
            self.window_exists = false;
        }
        if self.gl_fullscreen {
            self.gl_fullscreen = false;
        }
    }

    /// `R_ChangeDisplaySettingsFast`: cvar width/height всегда; центр окна
    /// считается от СТАРЫХ glState-размеров (порядок как в C); при изменении
    /// размера — новые w/h, widescreen и `SCR_VidInit`.
    pub fn change_display_settings_fast(&mut self, width: i32, height: i32) {
        self.backend.set_cvar_float("width", width as f32);
        self.backend.set_cvar_float("height", height as f32);
        self.window_center_x = self.gl_width / 2;
        self.window_center_y = self.gl_height / 2;
        if self.gl_width != width || self.gl_height != height {
            self.gl_width = width;
            self.gl_height = height;
            self.gl_widescreen = is_widescreen(width, height);
            self.backend.scr_vid_init();
        }
    }

    /// `R_ChangeDisplaySettings`
    pub fn change_display_settings(
        &mut self,
        mut width: i32,
        mut height: i32,
        mut fullscreen: bool,
    ) -> RsErr {
        let old_fullscreen = self.gl_fullscreen;
        let display_mode = self.backend.current_display_mode();
        if self.nomodeswitch {
            width = display_mode.width;
            height = display_mode.height;
            fullscreen = false;
        }
        self.backend.msg(
            MsgLevel::Info,
            &format!(
                "R_ChangeDisplaySettings: Setting video mode to {}x{} {}\n",
                width,
                height,
                if fullscreen { "fullscreen" } else { "windowed" }
            ),
        );
        self.backend.save_video_mode(width, height);
        self.desktop_bits_pixel = sdl_bits_per_pixel(display_mode.format);
        self.desktop_width = display_mode.width;
        self.desktop_height = display_mode.height;
        self.gl_fullscreen = fullscreen;
        self.gl_widescreen = is_widescreen(width, height);

        if !self.window_exists {
            if !self.create_window(width, height, fullscreen) {
                return RsErr::InvalidMode;
            }
        } else if self.nomodeswitch {
            // XASH_NOMODESWITCH: вся ветка mode-switch в C вырезана;
            // остаётся только создание окна выше.
        } else if fullscreen {
            if !self.set_screen_resolution(width, height) {
                return RsErr::InvalidFullscreen;
            }
        } else if old_fullscreen {
            self.restore_screen_resolution();
            if !self.backend.set_window_fullscreen(false) {
                return RsErr::InvalidFullscreen;
            }
            self.backend.restore_window();
            self.backend.set_window_resizable(true);
            self.backend.set_window_bordered(true);
            self.backend.set_window_size(width, height);
            let (w, h) = self.backend.gl_get_drawable_size();
            self.change_display_settings_fast(w, h);
        } else {
            self.backend.set_window_size(width, height);
            let (w, h) = self.backend.gl_get_drawable_size();
            self.change_display_settings_fast(w, h);
        }
        RsErr::Ok
    }

    /// Хвост `VID_SetMode`: откат к prev-режиму без fullscreen.
    fn revert_to_safe_mode(&mut self) -> bool {
        if self.change_display_settings(self.prev_width, self.prev_height, false) != RsErr::Ok {
            self.backend.msg(MsgLevel::Error, "VID_SetMode: could not revert to safe mode\n");
            self.backend.sys_warn("could not revert to safe mode!");
            false
        } else {
            true
        }
    }

    /// `VID_SetMode`
    pub fn set_mode(&mut self) -> bool {
        let (screen_width, screen_height);
        if self.vid_mode == -1 {
            // auto: DEFAULT_MODE_* на сборке либо desktop mode
            match self.default_mode {
                Some((w, h)) => {
                    screen_width = w;
                    screen_height = h;
                }
                None => {
                    let mode = self.backend.desktop_display_mode();
                    screen_width = mode.width;
                    screen_height = mode.height;
                }
            }
            if !self.vid_fullscreen_modified {
                self.backend.set_cvar_float("fullscreen", self.default_fullscreen);
                self.fullscreen_cvar = self.default_fullscreen as i32;
            }
            self.vid_fullscreen_modified = false;
        } else if self.vid_mode_modified
            && self.vid_mode >= 0
            && self.vid_mode <= self.num_vidmodes
        {
            // C: vidmode[vid_mode->integer] (граница `<=` как в оригинале;
            // безопасный .get() вместо C-чтения за концом таблицы)
            match self.vidmodes.get(self.vid_mode as usize) {
                Some(&(w, h)) => {
                    screen_width = w;
                    screen_height = h;
                }
                None => {
                    screen_width = self.scr_width;
                    screen_height = self.scr_height;
                }
            }
        } else {
            screen_width = self.scr_width;
            screen_height = self.scr_height;
        }

        self.swap_interval_modified = true;
        let fullscreen = self.fullscreen_cvar != 0;

        match self.change_display_settings(screen_width, screen_height, fullscreen) {
            RsErr::Ok => {
                self.prev_width = screen_width;
                self.prev_height = screen_height;
                true
            }
            RsErr::InvalidFullscreen => {
                self.backend.set_cvar_float("fullscreen", 0.0);
                self.fullscreen_cvar = 0;
                self.backend.msg(
                    MsgLevel::Error,
                    "VID_SetMode: fullscreen unavailable in this mode\n",
                );
                self.backend.sys_warn("fullscreen unavailable in this mode!");
                if self.change_display_settings(screen_width, screen_height, false) == RsErr::Ok {
                    return true;
                }
                self.revert_to_safe_mode()
            }
            RsErr::InvalidMode => {
                self.backend.set_cvar_float("vid_mode", self.prev_mode as f32);
                self.vid_mode = self.prev_mode;
                self.backend.msg(MsgLevel::Error, "VID_SetMode: invalid mode\n");
                self.backend.sys_warn("invalid mode");
                self.revert_to_safe_mode()
            }
            RsErr::Unknown => self.revert_to_safe_mode(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Debug)]
    struct Mock {
        calls: Vec<String>,
        closest: Option<DisplayMode>,
        current: DisplayMode,
        desktop: DisplayMode,
        drawable: (i32, i32),
        create_results: VecDeque<bool>,
        set_display_mode_ok: bool,
        set_fullscreen_ok: bool,
        gl_create_ok: bool,
        gl_update_ok: bool,
        fs_exists: bool,
        tga_ok: bool,
    }

    impl Mock {
        fn new() -> Self {
            Self {
                calls: Vec::new(),
                closest: Some(DisplayMode::new(1920, 1080)),
                current: DisplayMode { width: 1920, height: 1080, format: 0x1646_2004, refresh_rate: 60 },
                desktop: DisplayMode::new(1920, 1080),
                drawable: (800, 600),
                create_results: VecDeque::new(),
                set_display_mode_ok: true,
                set_fullscreen_ok: true,
                gl_create_ok: true,
                gl_update_ok: true,
                fs_exists: false,
                tga_ok: true,
            }
        }
        fn has(&self, s: &str) -> bool {
            self.calls.iter().any(|c| c == s)
        }
        fn count(&self, s: &str) -> usize {
            self.calls.iter().filter(|c| *c == s).count()
        }
    }

    impl SdlBackend for Mock {
        fn closest_display_mode(&mut self, w: i32, h: i32) -> Option<DisplayMode> {
            self.calls.push(format!("closest:{}x{}", w, h));
            self.closest
        }
        fn current_display_mode(&mut self) -> DisplayMode {
            self.calls.push("current".into());
            self.current
        }
        fn desktop_display_mode(&mut self) -> DisplayMode {
            self.calls.push("desktop".into());
            self.desktop
        }
        fn create_window(&mut self, _t: &str, _x: i32, _y: i32, w: i32, h: i32, flags: u32) -> bool {
            self.calls.push(format!("create:{}x{}:flags={:#x}", w, h, flags));
            self.create_results.pop_front().unwrap_or(true)
        }
        fn destroy_window(&mut self) {
            self.calls.push("destroy".into());
        }
        fn destroy_fake_window(&mut self) {
            self.calls.push("destroy_fake".into());
        }
        fn set_window_display_mode(&mut self, m: DisplayMode) -> bool {
            self.calls.push(format!("set_display_mode:{}x{}", m.width, m.height));
            self.set_display_mode_ok
        }
        fn set_window_fullscreen(&mut self, fs: bool) -> bool {
            self.calls.push(format!("set_fullscreen:{}", fs));
            self.set_fullscreen_ok
        }
        fn set_window_bordered(&mut self, b: bool) {
            self.calls.push(format!("bordered:{}", b));
        }
        fn set_window_grab(&mut self, g: bool) {
            self.calls.push(format!("grab:{}", g));
        }
        fn set_window_resizable(&mut self, r: bool) {
            self.calls.push(format!("resizable:{}", r));
        }
        fn set_window_size(&mut self, w: i32, h: i32) {
            self.calls.push(format!("set_size:{}x{}", w, h));
        }
        fn set_window_position(&mut self, x: i32, y: i32) {
            self.calls.push(format!("set_pos:{}x{}", x, y));
        }
        fn restore_window(&mut self) {
            self.calls.push("restore_window".into());
        }
        fn minimize_window(&mut self) {
            self.calls.push("minimize".into());
        }
        fn show_window(&mut self) {
            self.calls.push("show".into());
        }
        fn hide_window(&mut self) {
            self.calls.push("hide".into());
        }
        fn show_fake_window(&mut self) {
            self.calls.push("show_fake".into());
        }
        fn hide_fake_window(&mut self) {
            self.calls.push("hide_fake".into());
        }
        fn gl_get_drawable_size(&mut self) -> (i32, i32) {
            self.calls.push("drawable".into());
            self.drawable
        }
        fn gl_make_current(&mut self) {
            self.calls.push("gl_make_current".into());
        }
        fn sdl_error(&mut self) -> String {
            "mock error".into()
        }
        fn build_gamma_table(&mut self, g: f32, tg: f32) {
            self.calls.push(format!("gamma:{}:{}", g, tg));
        }
        fn gl_create_context(&mut self) -> bool {
            self.calls.push("gl_create".into());
            self.gl_create_ok
        }
        fn gl_update_context(&mut self) -> bool {
            self.calls.push("gl_update".into());
            self.gl_update_ok
        }
        fn gl_delete_context(&mut self) {
            self.calls.push("gl_delete".into());
        }
        fn gl_setup_attributes(&mut self) {
            self.calls.push("gl_setup_attrs".into());
        }
        fn scr_vid_init(&mut self) {
            self.calls.push("scr_vid_init".into());
        }
        fn save_video_mode(&mut self, w: i32, h: i32) {
            self.calls.push(format!("save_mode:{}x{}", w, h));
        }
        fn set_cvar_float(&mut self, name: &str, v: f32) {
            self.calls.push(format!("cvar_float:{}={}", name, v));
        }
        fn set_cvar_str(&mut self, name: &str, v: &str) {
            self.calls.push(format!("cvar_str:{}={}", name, v));
        }
        fn msg(&mut self, level: MsgLevel, text: &str) {
            self.calls.push(format!("msg:{:?}:{}", level, text.trim_end()));
        }
        fn sys_warn(&mut self, text: &str) {
            self.calls.push(format!("warn:{}", text));
        }
        fn fs_file_exists(&mut self, path: &str) -> bool {
            self.calls.push(format!("fs_exists:{}", path));
            self.fs_exists
        }
        fn load_and_set_tga_icon(&mut self, path: &str) -> bool {
            self.calls.push(format!("tga_icon:{}", path));
            self.tga_ok
        }
        fn win32_set_window_icon(&mut self) {
            self.calls.push("win32_icon".into());
        }
    }

    fn vid(mock: Mock) -> VidSdl<Mock> {
        let mut v = VidSdl::new(mock, "Xash3D");
        v.gl_width = 800;
        v.gl_height = 600;
        v
    }

    #[test]
    fn widescreen_detect_like_c() {
        assert!(!is_widescreen(640, 480)); // 4:3
        assert!(!is_widescreen(1280, 1024)); // 5:4
        assert!(is_widescreen(1920, 1080));
        assert!(is_widescreen(1280, 720));
    }

    #[test]
    fn bits_per_pixel_macro() {
        // SDL_PIXELFORMAT_RGBA8888 = 0x16462004 -> ((x>>8)&0xFF) = 32
        assert_eq!(sdl_bits_per_pixel(0x1646_2004), 32);
        assert_eq!(sdl_bits_per_pixel(0), 0);
    }

    #[test]
    fn fast_no_resize_no_scr_init() {
        let mut v = vid(Mock::new());
        v.change_display_settings_fast(800, 600);
        assert!(v.backend.has("cvar_float:width=800"));
        assert!(v.backend.has("cvar_float:height=600"));
        assert_eq!(v.backend.count("scr_vid_init"), 0);
        assert_eq!((v.window_center_x, v.window_center_y), (400, 300));
    }

    #[test]
    fn fast_resize_center_from_old_size() {
        let mut v = vid(Mock::new());
        v.change_display_settings_fast(1024, 768);
        // центр от СТАРЫХ 800x600 (порядок в C), scr_vid_init один раз
        assert_eq!((v.window_center_x, v.window_center_y), (400, 300));
        assert_eq!((v.gl_width, v.gl_height), (1024, 768));
        assert!(!v.gl_widescreen);
        assert_eq!(v.backend.count("scr_vid_init"), 1);
    }

    #[test]
    fn change_settings_windowed_resize_existing_window() {
        let mut v = vid(Mock::new());
        v.window_exists = true;
        assert_eq!(v.change_display_settings(640, 480, false), RsErr::Ok);
        assert!(v.backend.has("save_mode:640x480"));
        assert!(v.backend.has("set_size:640x480"));
        assert_eq!(v.desktop_bits_pixel, 32);
        assert_eq!((v.desktop_width, v.desktop_height), (1920, 1080));
        assert!(v.backend.has("cvar_float:width=800")); // drawable мока
    }

    #[test]
    fn change_settings_creates_window_when_none() {
        let mut v = vid(Mock::new());
        assert_eq!(v.change_display_settings(800, 600, false), RsErr::Ok);
        assert!(v.window_exists);
        assert!(v.backend.has("gl_create"));
        assert!(v.backend.has("gamma:1:1"));
        assert!(v.backend.has("restore_window") || v.backend.has("bordered:true"));
    }

    #[test]
    fn change_settings_fullscreen_failure_maps_to_invalid_fullscreen() {
        let mut m = Mock::new();
        m.closest = None;
        let mut v = vid(m);
        v.window_exists = true;
        assert_eq!(v.change_display_settings(1024, 768, true), RsErr::InvalidFullscreen);
    }

    #[test]
    fn exit_fullscreen_branch_restores_window() {
        let mut v = vid(Mock::new());
        v.window_exists = true;
        v.gl_fullscreen = true;
        v.fullscreen_cvar = 0;
        assert_eq!(v.change_display_settings(800, 600, false), RsErr::Ok);
        assert!(v.backend.has("set_fullscreen:false"));
        assert!(v.backend.has("restore_window"));
        assert!(v.backend.has("resizable:true"));
        assert!(v.backend.has("bordered:true"));
        assert!(!v.gl_fullscreen);
    }

    #[test]
    fn create_window_retry_drops_msaa_and_increments_safe() {
        let mut m = Mock::new();
        m.create_results = VecDeque::from([false, true]);
        let mut v = vid(m);
        v.gl_msaa = 4;
        v.gl_safe = -1;
        v.iconpath = "gfx/icon.png".into();
        assert!(v.create_window(800, 600, false));
        assert!(v.backend.has("cvar_str:gl_msaa=0"));
        assert_eq!(v.gl_msaa, 0);
        assert_eq!(v.gl_safe, 0);
        assert!(v.backend.has("gl_setup_attrs"));
        assert!(v.backend.has("tga_icon:gfx/icon.tga"));
    }

    #[test]
    fn create_window_fail_without_msaa_or_safe_returns_false() {
        let mut m = Mock::new();
        m.create_results = VecDeque::from([false]);
        let mut v = vid(m);
        v.gl_msaa = 0;
        v.gl_safe = -1;
        assert!(!v.create_window(800, 600, false));
        assert_eq!(v.backend.count("gl_setup_attrs"), 0);
    }

    #[test]
    fn set_mode_auto_desktop_and_default_fullscreen() {
        let mut v = vid(Mock::new());
        v.window_exists = true;
        v.vid_mode = -1;
        v.vid_fullscreen_modified = false;
        v.default_fullscreen = 1.0;
        assert!(v.set_mode());
        assert!(v.backend.has("cvar_float:fullscreen=1"));
        assert!(!v.vid_fullscreen_modified);
        assert!(v.swap_interval_modified);
        assert_eq!((v.prev_width, v.prev_height), (1920, 1080));
    }

    #[test]
    fn set_mode_from_vidmode_table() {
        let mut v = vid(Mock::new());
        v.window_exists = true;
        v.vidmodes = vec![(640, 480), (1280, 720)];
        v.num_vidmodes = 2;
        v.vid_mode = 1;
        v.vid_mode_modified = true;
        v.scr_width = 320;
        v.scr_height = 240;
        assert!(v.set_mode());
        assert!(v.backend.has("save_mode:1280x720"));
        assert_eq!((v.prev_width, v.prev_height), (1280, 720));
    }

    #[test]
    fn set_mode_invalid_fullscreen_retries_windowed() {
        let mut m = Mock::new();
        m.closest = None; // fullscreen-ветка упадёт, windowed resize — ок
        let mut v = vid(m);
        v.window_exists = true;
        v.fullscreen_cvar = 1;
        v.vid_mode = 0; // не -1, не modified -> scr_width/height
        v.scr_width = 1024;
        v.scr_height = 768;
        assert!(v.set_mode());
        assert!(v.backend.has("cvar_float:fullscreen=0"));
        assert!(v.backend.has("warn:fullscreen unavailable in this mode!"));
        assert_eq!(v.fullscreen_cvar, 0);
    }

    #[test]
    fn set_mode_invalid_mode_reverts_to_prev() {
        let mut m = Mock::new();
        m.create_results = VecDeque::from([false, true]); // create фейл, revert create ок
        let mut v = vid(m);
        v.window_exists = false;
        v.gl_msaa = 0;
        v.gl_safe = -1;
        v.vid_mode = 0;
        v.scr_width = 1024;
        v.scr_height = 768;
        v.prev_width = 800;
        v.prev_height = 600;
        v.prev_mode = 3;
        assert!(v.set_mode()); // успешный откат в C тоже возвращает true
        assert!(v.backend.has("cvar_float:vid_mode=3"));
        assert!(v.backend.has("warn:invalid mode"));
    }

    #[test]
    fn fakewnd_resolution_swaps_w_h_like_c() {
        let mut v = vid(Mock::new());
        v.use_fakewnd = true;
        assert!(v.set_screen_resolution(1920, 1080));
        // C: SDL_CreateWindow("fakewnd", ..., got.h, got.w, ...) — мок видит 1080x1920
        assert!(v.backend.has("create:1080x1920:flags=0x117"));
        assert!(v.backend.has("hide_fake"));
    }

    #[test]
    fn recreate_path_recreates_window() {
        let mut v = vid(Mock::new());
        v.window_exists = true;
        v.window_recreate_platform = true;
        v.recreate = true;
        v.fullscreen_cvar = 1;
        v.restore_screen_resolution();
        assert!(v.recreate);
        assert!(v.set_screen_resolution(1920, 1080));
        assert!(v.backend.has("destroy"));
        assert!(v.backend.has("gl_make_current"));
        assert!(!v.recreate);
    }

    #[test]
    fn nomodeswitch_forces_desktop_windowed() {
        let mut v = vid(Mock::new());
        v.nomodeswitch = true;
        v.window_exists = true;
        assert_eq!(v.change_display_settings(640, 480, true), RsErr::Ok);
        assert!(v.backend.has("save_mode:1920x1080"));
        assert!(!v.gl_fullscreen);
        assert_eq!(v.backend.count("set_size:640x480"), 0);
    }

    #[test]
    fn icon_path_and_title_truncation() {
        assert_eq!(icon_tga_path("gfx/icon.png"), "gfx/icon.tga");
        assert_eq!(icon_tga_path("icon"), "icon.tga");
        assert_eq!(icon_tga_path("a.b/c"), "a.b/c.tga");
        assert_eq!(truncate_wndname(&"x".repeat(300)).len(), MAX_STRING - 1);
    }

    #[test]
    fn destroy_window_clears_state() {
        let mut v = vid(Mock::new());
        v.window_exists = true;
        v.gl_initialized = true;
        v.gl_fullscreen = true;
        v.destroy_window();
        assert!(v.backend.has("gl_delete"));
        assert!(v.backend.has("destroy"));
        assert!(!v.window_exists && !v.gl_initialized && !v.gl_fullscreen);
    }

    // --- RealSdlVideo (PLATFORM REALIZATION) ---

    #[test]
    fn real_no_window_guards_are_graceful() {
        // Без окна/контекста ни один вызов не ходит в SDL и не паникует;
        // детерминировано независимо от глобального SDL-состояния.
        let mut r = RealSdlVideo::new();
        assert!(!r.gl_create_context());
        assert!(!r.gl_update_context());
        assert_eq!(r.gl_get_drawable_size(), (0, 0));
        assert!(!r.set_window_fullscreen(true));
        assert!(!r.set_window_display_mode(DisplayMode::new(800, 600)));
        assert!(!r.load_and_set_tga_icon("gfx/icon.tga"));
        assert!(!r.set_swap_interval(0)); // нет контекста — false, значение запомнено
        assert_eq!(r.swap_interval, 0);
        r.gl_make_current(); // no-op без окна
        r.show_window();
        r.destroy_window();
        r.destroy_fake_window();
        let _ = r.sdl_error(); // строка (может быть пустой до иницита)
    }

    #[test]
    fn real_gamma_tables_formula() {
        let mut r = RealSdlVideo::new();
        r.build_gamma_table(1.0, 2.0);
        assert_eq!(r.gamma_table()[0], 0);
        assert_eq!(r.gamma_table()[255], 255);
        assert_eq!(r.gamma_table()[128], 128); // gamma=1 — тождество
        let v = r.tex_gamma_table()[128] as i32; // (128/255)^2*255 ≈ 64
        assert!((v - 64).abs() <= 1, "texgamma 2.0 @128 = {}", v);
        assert!(r.tex_gamma_table().windows(2).all(|w| w[0] <= w[1])); // монотонна
    }

    #[test]
    fn real_tga_decode_raw_and_rle() {
        // TGA type 2, 24bpp, bottom-up: 2x1, красн. и зелёный в BGR.
        let mut tga = vec![0u8; 18];
        tga[2] = 2;
        tga[12..14].copy_from_slice(&2u16.to_le_bytes());
        tga[14..16].copy_from_slice(&1u16.to_le_bytes());
        tga[16] = 24;
        tga.extend_from_slice(&[0, 0, 255, 0, 255, 0]); // BGR: red, green
        let (w, h, rgba) = decode_tga_to_rgba(&tga).expect("raw tga");
        assert_eq!((w, h), (2, 1));
        assert_eq!(&rgba, &[255, 0, 0, 255, 0, 255, 0, 255]);
        // TGA type 10 (RLE), 32bpp, top-down, run-пакет на 2 пикселя (синий).
        let mut rle = vec![0u8; 18];
        rle[2] = 10;
        rle[12..14].copy_from_slice(&2u16.to_le_bytes());
        rle[14..16].copy_from_slice(&1u16.to_le_bytes());
        rle[16] = 32;
        rle[17] = 0x20 | 8; // top origin + alpha bits
        rle.extend_from_slice(&[0x81, 255, 0, 0, 128]); // BGRA run x2
        let (_, _, rgba) = decode_tga_to_rgba(&rle).expect("rle tga");
        assert_eq!(&rgba, &[0, 0, 255, 128, 0, 0, 255, 128]);
        // Битый/короткий вход — None, не паника.
        assert!(decode_tga_to_rgba(&[1, 2, 3]).is_none());
        assert!(decode_tga_to_rgba(&tga[..20]).is_none());
    }

    #[test]
    fn real_cvar_store_logs_and_counters() {
        let mut r = RealSdlVideo::new();
        r.set_cvar_float("width", 800.0);
        assert_eq!(r.cvar_float("width"), Some(800.0));
        r.msaa_samples = 4;
        r.set_cvar_str("gl_msaa", "0"); // как ретрай в VidSdl::create_window
        assert_eq!(r.msaa_samples, 0);
        assert_eq!(r.cvar_str("gl_msaa"), Some("0"));
        r.set_cvar_float("gl_msaa", 2.0);
        assert_eq!(r.msaa_samples, 2);
        r.save_video_mode(1024, 768);
        assert_eq!(r.saved_video_mode(), Some((1024, 768)));
        r.scr_vid_init();
        r.scr_vid_init();
        assert_eq!(r.scr_vid_init_count(), 2);
        r.msg(MsgLevel::Error, "boom\n");
        r.sys_warn("careful");
        assert_eq!(r.logs(), &[(MsgLevel::Error, "boom\n".to_string())]);
        assert_eq!(r.warnings(), &["careful".to_string()]);
        assert!(r.fs_file_exists("Cargo.toml")); // cwd теста — корень крейта
        assert!(!r.fs_file_exists("no/such/file.tga"));
    }

    #[test]
    fn real_vidsdl_fastpath_uses_store() {
        // VidSdl<RealSdlVideo> без окна: fast-путь работает на сторе адаптера.
        let mut v = VidSdl::new(RealSdlVideo::new(), "Xash3D");
        v.gl_width = 800;
        v.gl_height = 600;
        v.change_display_settings_fast(1024, 768);
        assert_eq!(v.backend.cvar_float("width"), Some(1024.0));
        assert_eq!(v.backend.scr_vid_init_count(), 1);
        assert_eq!((v.gl_width, v.gl_height), (1024, 768));
    }

    #[test]
    fn real_dummy_video_init_smoke() {
        // Headless-smoke: SDL_VIDEODRIVER=dummy, ТОЛЬКО init подсистемы.
        // Окно НЕ создаём (dummy-GL контекста не даст). Если драйвер
        // недоступен — graceful Err-путь, тест не флапает.
        std::env::set_var("SDL_VIDEODRIVER", "dummy");
        let mut r = RealSdlVideo::new();
        match r.init_video() {
            Ok(()) => {
                assert!(r.video_ready());
                r.shutdown_video();
                assert!(!r.video_ready());
            }
            Err(e) => {
                assert!(!r.video_ready());
                let _ = e; // текст ошибки платформенный, проверяем только graceful Err
            }
        }
    }

    #[test]
    fn window_gl_context_null_handles_are_graceful() {
        // Белый ящик (тот же модуль): контекст без окна/GL — все
        // &self-вызовы и Drop null-safe, в SDL не ходят, паник нет.
        // Детерминировано независимо от глобального SDL-состояния.
        let ctx = WindowGlContext { backend: RealSdlVideo::new() };
        assert_eq!(ctx.window_ptr(), 0);
        assert_eq!(ctx.gl_context_ptr(), 0);
        assert_eq!(ctx.size(), (0, 0));
        ctx.swap_buffers();
        drop(ctx); // Drop: delete-context + destroy-window на нулях — no-op
    }

    #[test]
    #[ignore = "headed smoke: RUST_ENGINE_SDL_SMOKE=1 cargo test window_gl_context_headed_smoke -- --ignored"]
    fn window_gl_context_headed_smoke() {
        // Ручная headed-проверка (окно на экране): только при
        // RUST_ENGINE_SDL_SMOKE=1; --ignored без env — тихий no-op.
        if std::env::var("RUST_ENGINE_SDL_SMOKE").ok().as_deref() != Some("1") {
            return;
        }
        let ctx = WindowGlContext::create_window_gl("w3_b079 smoke", 64, 64, false)
            .expect("headed SDL window+GL context");
        assert_ne!(ctx.window_ptr(), 0);
        assert_ne!(ctx.gl_context_ptr(), 0);
        let (w, h) = ctx.size();
        assert!(w > 0 && h > 0, "drawable size = {w}x{h}");
        ctx.swap_buffers();
        // Здесь drop(ctx): контекст удалён, окно уничтожено.
    }

    #[test]
    fn rserr_discriminants_match_c_enum() {
        assert_eq!(RsErr::Ok as i32, 0);
        assert_eq!(RsErr::InvalidFullscreen as i32, 1);
        assert_eq!(RsErr::InvalidMode as i32, 2);
        assert_eq!(RsErr::Unknown as i32, 3);
    }
}
