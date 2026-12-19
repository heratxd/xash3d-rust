//! Порт `xash3d/common/usercmd.h` в standalone-крейт.
//!
//! Структура `usercmd_t` сохранена точно: `#[repr(C)]`, порядок и типы
//! полей как в C (`short`=`i16`, `byte`=`u8`, `unsigned short`=`u16`,
//! `int`=`i32`, `float`=`f32`, `vec3_t`=`float[3]`). Include guard не
//! портируется. Функций, констант и макросов в исходнике нет.
//!
//! integrator: dedup — локальный [`Vec3`] при интеграции заменить общим
//! типом из основного крейта.

#![allow(non_camel_case_types, non_snake_case)]

// DEDUP wave1E: канон xtypes — тот же `#[repr(C)] Vec3{x,y,z: f32}` (12 B,
// `const fn new`, `Default`); `vec3_t = Vec3` как локальный алиас.
pub use xtypes::{Vec3, vec3_t};

/// C: `struct usercmd_s` (typedef `usercmd_t`).
///
/// `Default` — нулевая семантика: все поля равны нулю, `viewangles` и
/// `impact_position` — [`Vec3::default()`].
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct usercmd_s {
    /// Interpolation time on client
    pub lerp_msec: i16,
    /// Duration in ms of command
    pub msec: u8,
    /// Command view angles
    pub viewangles: Vec3,

    // intended velocities
    /// Forward velocity
    pub forwardmove: f32,
    /// Sideways velocity
    pub sidemove: f32,
    /// Upward velocity
    pub upmove: f32,
    /// Light level at spot where we are standing.
    pub lightlevel: u8,
    /// Attack and move buttons
    pub buttons: u16,
    /// Impulse command issued
    pub impulse: u8,
    /// Current weapon id
    pub weaponselect: u8,

    // Experimental player impact stuff.
    pub impact_index: i32,
    pub impact_position: Vec3,
}

/// C: `typedef struct usercmd_s usercmd_t;`
pub type usercmd_t = usercmd_s;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    // Раскладка C (x86/x86_64, без указателей — одинакова для 32/64 бит):
    // i16@0, u8@2, pad@3, Vec3@4..16, f32@16/20/24, u8@28, pad@29,
    // u16@30, u8@32, u8@33, pad@34..36, i32@36, Vec3@40..52; size=52, align=4.
    #[test]
    fn usercmd_layout_exact() {
        assert_eq!(size_of::<usercmd_t>(), 52);
        assert_eq!(align_of::<usercmd_t>(), 4);
        assert_eq!(size_of::<Vec3>(), 12);
        assert_eq!(align_of::<Vec3>(), 4);

        assert_eq!(offset_of!(usercmd_s, lerp_msec), 0);
        assert_eq!(offset_of!(usercmd_s, msec), 2);
        assert_eq!(offset_of!(usercmd_s, viewangles), 4);
        assert_eq!(offset_of!(usercmd_s, forwardmove), 16);
        assert_eq!(offset_of!(usercmd_s, sidemove), 20);
        assert_eq!(offset_of!(usercmd_s, upmove), 24);
        assert_eq!(offset_of!(usercmd_s, lightlevel), 28);
        assert_eq!(offset_of!(usercmd_s, buttons), 30);
        assert_eq!(offset_of!(usercmd_s, impulse), 32);
        assert_eq!(offset_of!(usercmd_s, weaponselect), 33);
        assert_eq!(offset_of!(usercmd_s, impact_index), 36);
        assert_eq!(offset_of!(usercmd_s, impact_position), 40);
    }

    #[test]
    fn usercmd_default_is_zero() {
        let c = usercmd_t::default();
        assert_eq!(c.lerp_msec, 0);
        assert_eq!(c.msec, 0);
        assert_eq!(c.viewangles, Vec3::new(0.0, 0.0, 0.0));
        assert_eq!((c.forwardmove, c.sidemove, c.upmove), (0.0, 0.0, 0.0));
        assert_eq!(c.lightlevel, 0);
        assert_eq!(c.buttons, 0);
        assert_eq!((c.impulse, c.weaponselect), (0, 0));
        assert_eq!(c.impact_index, 0);
        assert_eq!(c.impact_position, Vec3::default());
    }

    #[test]
    fn usercmd_fields_roundtrip() {
        let mut c = usercmd_t::default();
        c.lerp_msec = -5;
        c.msec = 16;
        c.viewangles = Vec3::new(1.0, 2.0, 3.0);
        c.forwardmove = 100.0;
        c.sidemove = -50.0;
        c.upmove = 25.0;
        c.lightlevel = 128;
        c.buttons = 0x8001;
        c.impulse = 10;
        c.weaponselect = 3;
        c.impact_index = -42;
        c.impact_position = Vec3::new(-1.0, -2.0, -3.0);

        assert_eq!(c.lerp_msec, -5);
        assert_eq!(c.msec, 16);
        assert_eq!((c.viewangles.x, c.viewangles.y, c.viewangles.z), (1.0, 2.0, 3.0));
        assert_eq!((c.forwardmove, c.sidemove, c.upmove), (100.0, -50.0, 25.0));
        assert_eq!(c.lightlevel, 128);
        assert_eq!(c.buttons, 0x8001);
        assert_eq!((c.impulse, c.weaponselect), (10, 3));
        assert_eq!(c.impact_index, -42);
        assert_eq!(
            (c.impact_position.x, c.impact_position.y, c.impact_position.z),
            (-1.0, -2.0, -3.0)
        );

        let v: vec3_t = Vec3::new(1.5, -2.5, 3.5);
        assert_eq!((v.x, v.y, v.z), (1.5, -2.5, 3.5));
    }
}
