//! Порт `xash3d/engine/platform/android/android-main.h` (48 строк) —
//! android-specific main header: только объявления функций, без структур,
//! констант и тел.
//!
//! Реализации живут в `engine/platform/android/android_nosdl.c`
//! (mobility interface и android_nosdl-секции), т.е. символы существуют
//! только при сборке под Android. Поэтому здесь это `extern "C"`-декларации
//! с теми же (C) именами; на не-Android хосте линковать вызывающий код
//! нельзя, а само объявление безопасно. Тел нет и не должно быть.
//!
//! Маппинг типов (exact, `repr(C)`-совместимый ABI):
//! - `float` -> [`c_float`], `int` -> [`c_int`], `char` -> [`c_char`]
//!   (подписывать plain `char` в C implementation-defined; `c_char`
//!   следует платформенному C `char`, в т.ч. Android/ARM);
//! - `const char *` -> `*const c_char`, `char *`-параметры отсутствуют;
//! - `void *` -> `*mut c_void` (`Android_GetNativeObject`);
//! - `float *` / `int *` -> `*mut c_float` / `*mut c_int`;
//! - `qboolean` -> [`qboolean`] (локальный dedup-алиас, см. ниже).
//!
//! Пустые скобки в C (`Android_SwapBuffers()`, `Android_InitGL()`,
//! `Android_ShutdownGL()`) в C17 означают «аргументы не специфицированы»,
//! но определения в `android_nosdl.c` аргументов не принимают —
//! замаплены в `()`.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::os::raw::{c_char, c_float, c_int, c_void};

// --- dedup: локальный тип из `xash3d/common/xash3d_types.h` ---
// integrator: dedup with types.rs. В C: `typedef enum { false, true } qboolean;`
// (в C++ — `typedef int qboolean;`), т.е. по ABI это `int`, а НЕ 1-байтный
// Rust `bool`. Для extern "C"-сигнатур берём `c_int`, значения — только 0/1.
pub type qboolean = c_int;

/// integrator: dedup with types.rs — `false` из C-enum `qboolean`.
pub const QFALSE: qboolean = 0;
/// integrator: dedup with types.rs — `true` из C-enum `qboolean`.
pub const QTRUE: qboolean = 1;

extern "C" {
    // ---- mobility interface implementation (android-main.h:19-25) ----

    /// C: `void Android_Vibrate( float life, char flags );` (android-main.h:22)
    pub fn Android_Vibrate(life: c_float, flags: c_char);
    /// C: `void *Android_GetNativeObject( const char *obj );` (android-main.h:23)
    pub fn Android_GetNativeObject(obj: *const c_char) -> *mut c_void;
    /// C: `void Android_ShellExecute( const char *path, const char *parms );` (android-main.h:25)
    pub fn Android_ShellExecute(path: *const c_char, parms: *const c_char);

    // ---- android_nosdl.c (android-main.h:27-46) ----

    /// C: `void Android_SwapBuffers();` (android-main.h:30; C `()` -> `()`)
    pub fn Android_SwapBuffers();
    /// C: `void Android_GetScreenRes( int *width, int *height );` (android-main.h:31)
    pub fn Android_GetScreenRes(width: *mut c_int, height: *mut c_int);
    /// C: `void Android_Init( void );` (android-main.h:32)
    pub fn Android_Init();
    /// C: `void Android_EnableTextInput( qboolean enable, qboolean force );` (android-main.h:33)
    pub fn Android_EnableTextInput(enable: qboolean, force: qboolean);
    /// C: `void Android_RunEvents( void );` (android-main.h:34)
    pub fn Android_RunEvents();
    /// C: `void Android_MessageBox( const char *title, const char *text );` (android-main.h:35)
    pub fn Android_MessageBox(title: *const c_char, text: *const c_char);
    /// C: `void Android_SwapInterval( int interval );` (android-main.h:36)
    pub fn Android_SwapInterval(interval: c_int);
    /// C: `qboolean Android_InitGL();` (android-main.h:37; C `()` -> `()`)
    pub fn Android_InitGL() -> qboolean;
    /// C: `void Android_ShutdownGL();` (android-main.h:38; C `()` -> `()`)
    pub fn Android_ShutdownGL();
    /// C: `const char *Android_GetAndroidID( void );` (android-main.h:39)
    pub fn Android_GetAndroidID() -> *const c_char;
    /// C: `const char *Android_LoadID( void );` (android-main.h:40)
    pub fn Android_LoadID() -> *const c_char;
    /// C: `void Android_SaveID( const char *id );` (android-main.h:41)
    pub fn Android_SaveID(id: *const c_char);
    /// C: `void Android_SetTitle( const char *title );` (android-main.h:42)
    pub fn Android_SetTitle(title: *const c_char);
    /// C: `void Android_SetIcon( const char *path );` (android-main.h:43)
    pub fn Android_SetIcon(path: *const c_char);
    /// C: `void Android_MouseMove( float *x, float *y );` (android-main.h:44)
    pub fn Android_MouseMove(x: *mut c_float, y: *mut c_float);
    /// C: `void Android_ShowMouse( qboolean show );` (android-main.h:45)
    pub fn Android_ShowMouse(show: qboolean);
    /// C: `void Android_AddMove( float x, float y);` (android-main.h:46)
    pub fn Android_AddMove(x: c_float, y: c_float);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};

    // Ссылаться на сами Android-символы в тестах нельзя: реализаций вне
    // Android-сборки нет, линковка упадёт. Проверяем только локальные
    // типы/константы; сигнатуры extern-блок проверяет компилятор при сборке.

    #[test]
    fn qboolean_matches_c_int_abi() {
        // C: enum/int-sized, не Rust bool (1 байт).
        assert_eq!(size_of::<qboolean>(), size_of::<c_int>());
        assert_eq!(align_of::<qboolean>(), align_of::<c_int>());
        assert_eq!(size_of::<qboolean>(), 4);
    }

    #[test]
    fn qboolean_values_are_false_true() {
        assert_eq!(QFALSE, 0);
        assert_eq!(QTRUE, 1);
        assert_ne!(QFALSE, QTRUE);
    }

    #[test]
    fn c_scalar_types_match_c_header() {
        assert_eq!(size_of::<c_float>(), size_of::<f32>());
        assert_eq!(size_of::<c_int>(), size_of::<i32>());
    }
}
