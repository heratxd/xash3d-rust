//! Порт `xash3d/common/backends.h` — backend macro definitions.
//!
//! Оригинал содержит только object-like `#define`-константы выбора
//! бэкендов (video / sound / crashhandler / input / timer); структур,
//! enum'ов и функций в нём нет. Каждая C-константа перенесена как
//! `pub const NAME: i32` с точным значением и C-именем в doc-комментарии.

#![forbid(unsafe_code)]

// --- video backends (XASH_VIDEO) ---

/// C: `VIDEO_NULL`
pub const VIDEO_NULL: i32 = 0;
/// C: `VIDEO_SDL`
pub const VIDEO_SDL: i32 = 1;
/// C: `VIDEO_ANDROID`
pub const VIDEO_ANDROID: i32 = 2;

// --- audio backends (XASH_SOUND) ---

/// C: `SOUND_NULL`
pub const SOUND_NULL: i32 = 0;
/// C: `SOUND_SDL`
pub const SOUND_SDL: i32 = 1;
/// C: `SOUND_OPENSLES`
pub const SOUND_OPENSLES: i32 = 2;

// --- crash handler (XASH_CRASHHANDLER) ---

/// C: `CRASHHANDLER_NULL`
pub const CRASHHANDLER_NULL: i32 = 0;
/// C: `CRASHHANDLER_UCONTEXT`
pub const CRASHHANDLER_UCONTEXT: i32 = 1;
/// C: `CRASHHANDLER_DBGHELP`
pub const CRASHHANDLER_DBGHELP: i32 = 2;
/// C: `CRASHHANDLER_WIN32`
pub const CRASHHANDLER_WIN32: i32 = 3;

// --- input (XASH_INPUT) ---

/// C: `INPUT_NULL`
pub const INPUT_NULL: i32 = 0;
/// C: `INPUT_SDL`
pub const INPUT_SDL: i32 = 1;
/// C: `INPUT_ANDROID`
pub const INPUT_ANDROID: i32 = 2;

// --- timer (XASH_TIMER) ---

/// C: `TIMER_NULL` (not used)
pub const TIMER_NULL: i32 = 0;
/// C: `TIMER_SDL`
pub const TIMER_SDL: i32 = 1;
/// C: `TIMER_LINUX`
pub const TIMER_LINUX: i32 = 2;
/// C: `TIMER_WIN32`
pub const TIMER_WIN32: i32 = 3;
