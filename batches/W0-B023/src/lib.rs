//! Порт `xash3d/pm_shared/pm_movevars.h` (54 строки), standalone crate.
//!
//! Единственная сущность исходника — `struct movevars_s` / `movevars_t`
//! (физические переменные, шарируемые клиент/сервер по сети) и extern-глобалка
//! `movevars`. Порядок/типы полей сохранены 1-в-1, `#[repr(C)]`.
//!
//! Зависимости:
//! - `qboolean` из `xash3d/common/xash3d_types.h` — канонический
//!   `#[repr(C)]` enum из `xtypes` (dedup wave1C). В C-сборке это
//!   `enum { false, true }` = 4 байта; C++ — `int`. `bool`-алиас дал бы
//!   1 байт и неверный layout.
//! - `Vec3` не нужен: `skyvec_*`/`skydir_*` — отдельные `float x/y/z`,
//!   `vec3_t` в заголовке не встречается.

#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

use std::os::raw::c_char;

// ---- from xash3d_types.h (canonical — `xtypes`) ----
/// C: `typedef enum { false, true } qboolean;` (4 байта в C).
pub use xtypes::{qboolean, QFALSE, QTRUE};

/// C enum variant: `false` (0) — алиас `xtypes::QFALSE`.
pub const FALSE: qboolean = QFALSE;
/// C enum variant: `true` (1) — алиас `xtypes::QTRUE`.
pub const TRUE: qboolean = QTRUE;

// ---- from pm_movevars.h ----
/// C: `struct movevars_s` / `typedef struct movevars_s movevars_t;`
/// 33 поля, размер 160 байт, align 4 (padding нет — все поля 4-выровнены,
/// `skyName[32]` попадает на offset 68..100).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct movevars_t {
    pub gravity: f32,           // Gravity for map
    pub stopspeed: f32,         // Deceleration when not moving
    pub maxspeed: f32,          // Max allowed speed
    pub spectatormaxspeed: f32,
    pub accelerate: f32,        // Acceleration factor
    pub airaccelerate: f32,     // Same for when in open air
    pub wateraccelerate: f32,   // Same for when in water
    pub friction: f32,
    pub edgefriction: f32,      // Extra friction near dropofs
    pub waterfriction: f32,     // Less in water
    pub entgravity: f32,        // 1.0
    pub bounce: f32,            // Wall bounce value. 1.0
    pub stepsize: f32,          // sv_stepsize;
    pub maxvelocity: f32,       // maximum server velocity.
    pub zmax: f32,              // Max z-buffer range (for GL)
    pub waveHeight: f32,        // Water wave height (for GL)
    pub footsteps: qboolean,    // Play footstep sounds
    pub skyName: [c_char; 32],  // Name of the sky map
    pub rollangle: f32,
    pub rollspeed: f32,
    pub skycolor_r: f32,        // Sky color
    pub skycolor_g: f32,
    pub skycolor_b: f32,
    pub skyvec_x: f32,          // Sky vector
    pub skyvec_y: f32,
    pub skyvec_z: f32,
    pub features: i32,          // engine features that shared across network
    pub fog_settings: i32,      // Global fog settings (packed color+density)
    pub wateralpha: f32,        // World water alpha 1.0 - solid 0.0 - transparent
    pub skydir_x: f32,          // skybox rotate direction
    pub skydir_y: f32,
    pub skydir_z: f32,
    pub skyangle: f32,          // skybox rotate angle
}
pub type movevars_s = movevars_t;

impl movevars_t {
    /// C zero-init (`= {0}` / memset 0): все float/int = 0, `footsteps = false`,
    /// `skyName` = нули. `Default` даёт то же самое (derived).
    pub const fn zeroed() -> Self {
        Self {
            gravity: 0.0,
            stopspeed: 0.0,
            maxspeed: 0.0,
            spectatormaxspeed: 0.0,
            accelerate: 0.0,
            airaccelerate: 0.0,
            wateraccelerate: 0.0,
            friction: 0.0,
            edgefriction: 0.0,
            waterfriction: 0.0,
            entgravity: 0.0,
            bounce: 0.0,
            stepsize: 0.0,
            maxvelocity: 0.0,
            zmax: 0.0,
            waveHeight: 0.0,
            footsteps: qboolean::False,
            skyName: [0; 32],
            rollangle: 0.0,
            rollspeed: 0.0,
            skycolor_r: 0.0,
            skycolor_g: 0.0,
            skycolor_b: 0.0,
            skyvec_x: 0.0,
            skyvec_y: 0.0,
            skyvec_z: 0.0,
            features: 0,
            fog_settings: 0,
            wateralpha: 0.0,
            skydir_x: 0.0,
            skydir_y: 0.0,
            skydir_z: 0.0,
            skyangle: 0.0,
        }
    }
}

/// C: `extern movevars_t movevars;` — глобальный zero-init экземпляр.
/// integrator: dedup/решить владение (в main-crate это может быть не static mut).
pub static mut movevars: movevars_t = movevars_t::zeroed();

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of, align_of};

    #[test]
    fn size_align_qboolean() {
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(qboolean::False as i32, 0);
        assert_eq!(qboolean::True as i32, 1);
        assert_eq!(size_of::<movevars_t>(), 160);
        assert_eq!(align_of::<movevars_t>(), 4);
        assert_eq!(size_of::<movevars_s>(), 160);
    }

    #[test]
    fn field_offsets() {
        assert_eq!(offset_of!(movevars_t, gravity), 0);
        assert_eq!(offset_of!(movevars_t, waveHeight), 60);
        assert_eq!(offset_of!(movevars_t, footsteps), 64);
        assert_eq!(offset_of!(movevars_t, skyName), 68);
        assert_eq!(offset_of!(movevars_t, rollangle), 100);
        assert_eq!(offset_of!(movevars_t, skycolor_r), 108);
        assert_eq!(offset_of!(movevars_t, skyvec_x), 120);
        assert_eq!(offset_of!(movevars_t, skyvec_z), 128);
        assert_eq!(offset_of!(movevars_t, features), 132);
        assert_eq!(offset_of!(movevars_t, fog_settings), 136);
        assert_eq!(offset_of!(movevars_t, wateralpha), 140);
        assert_eq!(offset_of!(movevars_t, skydir_x), 144);
        assert_eq!(offset_of!(movevars_t, skyangle), 156);
    }

    #[test]
    fn default_is_c_zero_init() {
        let m = movevars_t::default();
        assert_eq!(m, movevars_t::zeroed());
        assert_eq!(m.gravity, 0.0);
        assert_eq!(m.maxspeed, 0.0);
        assert_eq!(m.waveHeight, 0.0);
        assert_eq!(m.footsteps, qboolean::False);
        assert_eq!(m.footsteps, FALSE);
        assert_eq!(m.skyName, [0; 32]);
        assert_eq!(m.features, 0);
        assert_eq!(m.fog_settings, 0);
        assert_eq!(m.wateralpha, 0.0);
        assert_eq!(m.skyangle, 0.0);
    }

    #[test]
    fn fields_roundtrip() {
        let mut m = movevars_t::default();
        m.gravity = 800.0;
        m.maxspeed = 270.0;
        m.footsteps = TRUE;
        m.skyName[0] = b'd' as c_char;
        m.features = 0x10;
        m.skyvec_z = 1.0;
        m.skyangle = 45.0;
        assert_eq!(m.gravity, 800.0);
        assert_eq!(m.maxspeed, 270.0);
        assert!(bool::from(m.footsteps));
        assert_eq!(m.skyName[0], b'd' as c_char);
        assert_eq!(m.features, 0x10);
        assert_eq!(m.skyvec_z, 1.0);
        assert_eq!(m.skyangle, 45.0);
        // extern-глобалка стартует zero-init (gravity — первое поле, offset 0)
        let base = std::ptr::addr_of!(movevars).cast::<f32>();
        assert_eq!(unsafe { base.read() }, 0.0);
    }
}
