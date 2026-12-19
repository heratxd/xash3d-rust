//! Порт `xash3d/engine/mobility_int.h` (90 строк) в standalone crate.
//!
//! Интерфейс engine <-> client для мобильных платформ: таблица
//! `mobile_engfuncs_t` (вибрация, сенсорные кнопки, текстовый ввод,
//! масштабируемый шрифт, native-объекты), которую движок передаёт
//! в экспортированную клиентом [`pfnMobilityInterface`]
//! (`HUD_MobilityInterface`, [`MOBILITY_CLIENT_EXPORT`]).
//!
//! Точный порт: `#[repr(C)]`, порядок/имена/типы полей как в C.
//! Размеры сверены с gcc (`-std=c11`, x86_64, оригинал как есть):
//! `mobile_engfuncs_t` = 104 байта, align 8; `version` @ 0,
//! fn-указатели @ 8..104 шагом по 8 (см. тесты на offset'ы).
//! На 32-битных платформах размер закономерно меньше (указатели уже).
//!
//! SAFETY / ABI:
//! - Поля-функции оформлены как `Option<unsafe extern "C" fn(..)>`:
//!   в C указатель может быть `NULL`, а `Option<fn>` занимает ровно
//!   один указатель (`None` == `NULL`). Вызывающий обязан проверять
//!   `Some(..)` перед вызовом; `unsafe` — ответственность вызывающего
//!   за валидность аргументов (C-строки должны быть NUL-терминированы
//!   и живы на время вызова, `color` — валидный буфер как минимум
//!   на 3 байта, если реализация его читает).
//! - `pfnSys_Warn` — variadic (`const char *format, ...`), в Rust:
//!   `unsafe extern "C" fn(*const c_char, ...)`.
//! - Типов-зависимостей из других заголовков нет: только базовые
//!   C-типы (`int`/`char`/`unsigned char`/`void*` из `std::os::raw`),
//!   локальных placeholder'ов и integrator:dedup типов не требуется.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_int, c_uchar, c_void};

// =====================================================================
// Константы
// =====================================================================

/// C: `#define MOBILITY_API_VERSION 2`
/// (`version` таблицы engfuncs; меняется при изменении существующих функций).
pub const MOBILITY_API_VERSION: c_int = 2;

/// C: `#define MOBILITY_CLIENT_EXPORT "HUD_MobilityInterface"`
/// (имя экспортируемой клиентом функции `pfnMobilityInterface`).
pub const MOBILITY_CLIENT_EXPORT: &str = "HUD_MobilityInterface";

/// C: `#define VIBRATE_NORMAL (1U << 0)` — просто вибрировать заданное "life".
pub const VIBRATE_NORMAL: u32 = 1 << 0;

/// C: `#define TOUCH_FL_HIDE (1U << 0)`
pub const TOUCH_FL_HIDE: u32 = 1 << 0;
/// C: `#define TOUCH_FL_NOEDIT (1U << 1)`
pub const TOUCH_FL_NOEDIT: u32 = 1 << 1;
/// C: `#define TOUCH_FL_CLIENT (1U << 2)`
pub const TOUCH_FL_CLIENT: u32 = 1 << 2;
/// C: `#define TOUCH_FL_MP (1U << 3)`
pub const TOUCH_FL_MP: u32 = 1 << 3;
/// C: `#define TOUCH_FL_SP (1U << 4)`
pub const TOUCH_FL_SP: u32 = 1 << 4;
/// C: `#define TOUCH_FL_DEF_SHOW (1U << 5)`
pub const TOUCH_FL_DEF_SHOW: u32 = 1 << 5;
/// C: `#define TOUCH_FL_DEF_HIDE (1U << 6)`
pub const TOUCH_FL_DEF_HIDE: u32 = 1 << 6;
/// C: `#define TOUCH_FL_DRAW_ADDITIVE (1U << 7)`
pub const TOUCH_FL_DRAW_ADDITIVE: u32 = 1 << 7;
/// C: `#define TOUCH_FL_STROKE (1U << 8)`
pub const TOUCH_FL_STROKE: u32 = 1 << 8;
/// C: `#define TOUCH_FL_PRECISION (1U << 9)`
pub const TOUCH_FL_PRECISION: u32 = 1 << 9;

// =====================================================================
// mobile_engfuncs_t — таблица, передаваемая движком клиенту
// =====================================================================

/// C: `typedef struct mobile_engfuncs_s { ... } mobile_engfuncs_t;`
///
/// SAFETY: вызывающий обязан проверить, что каждое поле-функция
/// `Some(..)`, прежде чем вызывать его; см. module-level SAFETY note.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct mobile_engfuncs_t {
    /// C: `int version;` — должно равняться [`MOBILITY_API_VERSION`].
    pub version: c_int,

    /// C: `void (*pfnVibrate)( float life, char flags );`
    /// `life` — время вибрации в мс; `flags` — напр. [`VIBRATE_NORMAL`]
    /// (в C это `char`, здесь `c_char`).
    pub pfnVibrate: Option<unsafe extern "C" fn(f32, c_char)>,

    /// C: `void (*pfnEnableTextInput)( int enable );`
    pub pfnEnableTextInput: Option<unsafe extern "C" fn(c_int)>,

    /// C: `void (*pfnTouchAddClientButton)( const char *name,
    ///   const char *texture, const char *command, float x1, float y1,
    ///   float x2, float y2, unsigned char *color, int round,
    ///   float aspect, int flags );`
    /// Добавить временную кнопку (редактирование отключено).
    pub pfnTouchAddClientButton: Option<
        unsafe extern "C" fn(
            *const c_char,
            *const c_char,
            *const c_char,
            f32,
            f32,
            f32,
            f32,
            *mut c_uchar,
            c_int,
            f32,
            c_int,
        ),
    >,

    /// C: `void (*pfnTouchAddDefaultButton)( const char *name,
    ///   const char *texturefile, const char *command, float x1,
    ///   float y1, float x2, float y2, unsigned char *color, int round,
    ///   float aspect, int flags );`
    /// Добавить кнопку в список по умолчанию (загрузится при генерации конфига).
    pub pfnTouchAddDefaultButton: Option<
        unsafe extern "C" fn(
            *const c_char,
            *const c_char,
            *const c_char,
            f32,
            f32,
            f32,
            f32,
            *mut c_uchar,
            c_int,
            f32,
            c_int,
        ),
    >,

    /// C: `void (*pfnTouchHideButtons)( const char *name, unsigned char hide );`
    /// Скрыть/показать кнопки по паттерну.
    pub pfnTouchHideButtons: Option<unsafe extern "C" fn(*const c_char, c_uchar)>,

    /// C: `void (*pfnTouchRemoveButton)( const char *name );`
    /// Удалить кнопку с заданным именем.
    pub pfnTouchRemoveButton: Option<unsafe extern "C" fn(*const c_char)>,

    /// C: `void (*pfnTouchSetClientOnly)( unsigned char state );`
    /// Если включено — показываются только клиентские кнопки.
    pub pfnTouchSetClientOnly: Option<unsafe extern "C" fn(c_uchar)>,

    /// C: `void (*pfnTouchResetDefaultButtons)( void );`
    /// Очистить список кнопок по умолчанию.
    pub pfnTouchResetDefaultButtons: Option<unsafe extern "C" fn()>,

    /// C: `int (*pfnDrawScaledCharacter)( int x, int y, int number,
    ///   int r, int g, int b, float scale );`
    /// Нарисовать масштабированный символ шрифта для клиента.
    pub pfnDrawScaledCharacter:
        Option<unsafe extern "C" fn(c_int, c_int, c_int, c_int, c_int, c_int, f32) -> c_int>,

    /// C: `void (*pfnSys_Warn)( const char *format, ... );`
    pub pfnSys_Warn: Option<unsafe extern "C" fn(*const c_char, ...)>,

    /// C: `void *(*pfnGetNativeObject)( const char *obj );`
    /// Получить нативный объект платформы; `NULL`-аргументом передать,
    /// чтобы получить массив доступных объектов (или `NULL`, если нет).
    pub pfnGetNativeObject: Option<unsafe extern "C" fn(*const c_char) -> *mut c_void>,

    /// C: `void (*pfnSetCustomClientID)( const char *id );`
    pub pfnSetCustomClientID: Option<unsafe extern "C" fn(*const c_char)>,
}

/// C tag: `struct mobile_engfuncs_s` (алиас на тот же тип).
pub type mobile_engfuncs_s = mobile_engfuncs_t;

/// C: `typedef int (*pfnMobilityInterface)( mobile_engfuncs_t *gMobileEngfuncs );`
/// Функция, экспортируемая клиентом под именем [`MOBILITY_CLIENT_EXPORT`];
/// возвращает 0 при отсутствии ошибки, иначе — код ошибки.
pub type pfnMobilityInterface = unsafe extern "C" fn(*mut mobile_engfuncs_t) -> c_int;
