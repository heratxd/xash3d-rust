//! Порт `xash3d/common/event_args.h` (47 строк) — аргументы reliable-события.
//!
//! Точный порт: `#[repr(C)]`, C-имена/порядок/типы полей `event_args_t`
//! сохранены как в оригинале. Функций в заголовке нет (`create_event_args_t`
//! в файле отсутствует — проверено по исходнику).

#![allow(non_camel_case_types)]

/// C: `#define FEVENT_ORIGIN ( 1<<0 )` — событие invoked with stated origin.
pub const FEVENT_ORIGIN: i32 = 1 << 0;

/// C: `#define FEVENT_ANGLES ( 1<<1 )` — событие invoked with stated angles.
pub const FEVENT_ANGLES: i32 = 1 << 1;

/// C: `typedef struct event_args_s { ... } event_args_t;`
///
/// Порядок полей — точно как в C. `origin`/`angles`/`velocity` в C объявлены
/// как `float[3]`, поэтому сохранены как `[f32; 3]` (не `Vec3`: отдельного
/// типа в оригинале нет, layout тот же).
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct event_args_t {
    pub flags: i32,
    // Transmitted
    pub entindex: i32,
    pub origin: [f32; 3],
    pub angles: [f32; 3],
    pub velocity: [f32; 3],
    pub ducking: i32,
    pub fparam1: f32,
    pub fparam2: f32,
    pub iparam1: i32,
    pub iparam2: i32,
    pub bparam1: i32,
    pub bparam2: i32,
}

/// C: имя тега структуры `event_args_s` (typedef `event_args_t` — тот же тип).
pub type event_args_s = event_args_t;
