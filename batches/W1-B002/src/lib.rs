//! Порт `xash3d/common/beamdef.h` в standalone-крейт.
//!
//! Все константы, структура и порядок/типы полей из C сохранены точно
//! (`#[repr(C)]`). Include guard не портируется. Функций и макросов-
//! функций в исходнике нет.
//!
//! integrator: dedup — локальные типы ниже (`Vec3`/`vec3_t`, `BEAM`,
//! opaque `model_s`/`particle_s`) при интеграции заменить общими из
//! основного крейта.

#![allow(non_camel_case_types, non_snake_case)]

// DEDUP wave1: canonical `Vec3{x,y,z:f32}` repr(C) + `vec3_t = Vec3` из xtypes
// (identical shape). Canonical Vec3 has no `new()`; test references use literals.
pub use xtypes::{Vec3, vec3_t};

/// integrator: dedup — C: `struct model_s`, в `beamdef.h` только за указателем (неполный тип).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct model_s {
    pub _private: [u8; 0],
}

/// integrator: dedup — C: `struct particle_s`, в `beamdef.h` только за указателем (неполный тип).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct particle_s {
    pub _private: [u8; 0],
}

// ---- FBEAM_* флаги ----
// Hex-значения сохранены точно; тип u32, т.к. 0x80000000 не влезает в i32.
// Поле `beam_s.flags` в C — int (i32), сочетать через `flags as u32`.

/// C: `FBEAM_STARTENTITY`
pub const FBEAM_STARTENTITY: u32 = 0x00000001;
/// C: `FBEAM_ENDENTITY`
pub const FBEAM_ENDENTITY: u32 = 0x00000002;
/// C: `FBEAM_FADEIN`
pub const FBEAM_FADEIN: u32 = 0x00000004;
/// C: `FBEAM_FADEOUT`
pub const FBEAM_FADEOUT: u32 = 0x00000008;
/// C: `FBEAM_SINENOISE`
pub const FBEAM_SINENOISE: u32 = 0x00000010;
/// C: `FBEAM_SOLID`
pub const FBEAM_SOLID: u32 = 0x00000020;
/// C: `FBEAM_SHADEIN`
pub const FBEAM_SHADEIN: u32 = 0x00000040;
/// C: `FBEAM_SHADEOUT`
pub const FBEAM_SHADEOUT: u32 = 0x00000080;
/// C: `FBEAM_STARTVISIBLE` — Has this client actually seen this beam's start entity yet?
pub const FBEAM_STARTVISIBLE: u32 = 0x10000000;
/// C: `FBEAM_ENDVISIBLE` — Has this client actually seen this beam's end entity yet?
pub const FBEAM_ENDVISIBLE: u32 = 0x20000000;
/// C: `FBEAM_ISACTIVE`
pub const FBEAM_ISACTIVE: u32 = 0x40000000;
/// C: `FBEAM_FOREVER`
pub const FBEAM_FOREVER: u32 = 0x80000000;

// ---- beam_s ----

/// C: `struct beam_s` (typedef `BEAM` объявлен в `common/render_api.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct beam_s {
    pub next: *mut beam_s,
    pub r#type: i32,
    pub flags: i32,
    pub source: Vec3,
    pub target: Vec3,
    pub delta: Vec3,
    /// 0 .. 1 over lifetime of beam
    pub t: f32,
    pub freq: f32,
    pub die: f32,
    pub width: f32,
    pub amplitude: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub brightness: f32,
    pub speed: f32,
    pub frameRate: f32,
    pub frame: f32,
    pub segments: i32,
    pub startEntity: i32,
    pub endEntity: i32,
    pub modelIndex: i32,
    pub frameCount: i32,
    pub pFollowModel: *mut model_s,
    pub particles: *mut particle_s,
}

/// integrator: dedup — C: `typedef struct beam_s BEAM;` (из `common/render_api.h`).
pub type BEAM = beam_s;

impl Default for beam_s {
    fn default() -> Self {
        Self {
            next: std::ptr::null_mut(),
            r#type: 0,
            flags: 0,
            source: Vec3::default(),
            target: Vec3::default(),
            delta: Vec3::default(),
            t: 0.0,
            freq: 0.0,
            die: 0.0,
            width: 0.0,
            amplitude: 0.0,
            r: 0.0,
            g: 0.0,
            b: 0.0,
            brightness: 0.0,
            speed: 0.0,
            frameRate: 0.0,
            frame: 0.0,
            segments: 0,
            startEntity: 0,
            endEntity: 0,
            modelIndex: 0,
            frameCount: 0,
            pFollowModel: std::ptr::null_mut(),
            particles: std::ptr::null_mut(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fbeam_const_values_exact() {
        assert_eq!(FBEAM_STARTENTITY, 0x00000001);
        assert_eq!(FBEAM_ENDENTITY, 0x00000002);
        assert_eq!(FBEAM_FADEIN, 0x00000004);
        assert_eq!(FBEAM_FADEOUT, 0x00000008);
        assert_eq!(FBEAM_SINENOISE, 0x00000010);
        assert_eq!(FBEAM_SOLID, 0x00000020);
        assert_eq!(FBEAM_SHADEIN, 0x00000040);
        assert_eq!(FBEAM_SHADEOUT, 0x00000080);
        assert_eq!(FBEAM_STARTVISIBLE, 0x10000000);
        assert_eq!(FBEAM_ENDVISIBLE, 0x20000000);
        assert_eq!(FBEAM_ISACTIVE, 0x40000000);
        assert_eq!(FBEAM_FOREVER, 0x80000000);
        // Каждая константа — отдельный бит, комбинации не пересекаются.
        assert_eq!(FBEAM_STARTENTITY.count_ones(), 1);
        assert_eq!(FBEAM_FOREVER.count_ones(), 1);
        assert_eq!(
            FBEAM_STARTENTITY | FBEAM_ENDENTITY | FBEAM_FOREVER,
            0x80000003
        );
        assert_eq!(FBEAM_SINENOISE & FBEAM_SOLID, 0);
    }

    #[test]
    fn beam_default_is_zeroed_with_null_pointers() {
        let b = beam_s::default();
        assert!(b.next.is_null());
        assert_eq!(b.r#type, 0);
        assert_eq!(b.flags, 0);
        assert_eq!(b.source, Vec3 { x: 0.0, y: 0.0, z: 0.0 });
        assert_eq!(b.target, Vec3 { x: 0.0, y: 0.0, z: 0.0 });
        assert_eq!(b.delta, Vec3 { x: 0.0, y: 0.0, z: 0.0 });
        assert_eq!(b.t, 0.0);
        assert_eq!(b.freq, 0.0);
        assert_eq!(b.die, 0.0);
        assert_eq!(b.width, 0.0);
        assert_eq!(b.amplitude, 0.0);
        assert_eq!((b.r, b.g, b.b), (0.0, 0.0, 0.0));
        assert_eq!(b.brightness, 0.0);
        assert_eq!(b.speed, 0.0);
        assert_eq!(b.frameRate, 0.0);
        assert_eq!(b.frame, 0.0);
        assert_eq!(b.segments, 0);
        assert_eq!((b.startEntity, b.endEntity, b.modelIndex, b.frameCount), (0, 0, 0, 0));
        assert!(b.pFollowModel.is_null());
        assert!(b.particles.is_null());
    }

    #[test]
    fn beam_fields_roundtrip_and_flags() {
        let mut b = beam_s::default();
        b.r#type = 6;
        b.flags = (FBEAM_STARTENTITY | FBEAM_ENDENTITY | FBEAM_FOREVER) as i32;
        b.source = Vec3 { x: 1.0, y: 2.0, z: 3.0 };
        b.target = Vec3 { x: -1.0, y: -2.0, z: -3.0 };
        b.delta = Vec3 { x: 2.0, y: 4.0, z: 6.0 };
        b.t = 0.5;
        b.freq = 10.0;
        b.die = 1.25;
        b.width = 4.0;
        b.amplitude = 8.0;
        b.r = 0.25;
        b.g = 0.5;
        b.b = 0.75;
        b.brightness = 200.0;
        b.speed = 3.0;
        b.frameRate = 12.0;
        b.frame = 7.0;
        b.segments = 16;
        b.startEntity = 11;
        b.endEntity = 22;
        b.modelIndex = 33;
        b.frameCount = 44;

        assert_eq!(b.r#type, 6);
        assert_eq!(b.flags as u32 & FBEAM_STARTENTITY, FBEAM_STARTENTITY);
        assert_eq!(b.flags as u32 & FBEAM_ENDENTITY, FBEAM_ENDENTITY);
        assert_eq!(b.flags as u32 & FBEAM_FOREVER, FBEAM_FOREVER);
        assert_eq!(b.flags as u32 & FBEAM_ISACTIVE, 0);
        assert_eq!((b.source.x, b.source.y, b.source.z), (1.0, 2.0, 3.0));
        assert_eq!((b.target.x, b.target.y, b.target.z), (-1.0, -2.0, -3.0));
        assert_eq!((b.delta.x, b.delta.y, b.delta.z), (2.0, 4.0, 6.0));
        assert_eq!(b.t, 0.5);
        assert_eq!(
            (b.freq, b.die, b.width, b.amplitude),
            (10.0, 1.25, 4.0, 8.0)
        );
        assert_eq!((b.r, b.g, b.b), (0.25, 0.5, 0.75));
        assert_eq!((b.brightness, b.speed, b.frameRate, b.frame), (200.0, 3.0, 12.0, 7.0));
        assert_eq!(
            (b.segments, b.startEntity, b.endEntity, b.modelIndex, b.frameCount),
            (16, 11, 22, 33, 44)
        );
    }

    #[test]
    fn vec3_and_aliases() {
        let v: vec3_t = Vec3 { x: 1.5, y: -2.5, z: 3.5 };
        assert_eq!((v.x, v.y, v.z), (1.5, -2.5, 3.5));
        let next: *mut BEAM = std::ptr::null_mut();
        assert!(next.is_null());
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn beam_layout_64bit() {
        use std::mem::{offset_of, size_of};
        assert_eq!(offset_of!(beam_s, next), 0);
        assert_eq!(offset_of!(beam_s, r#type), 8);
        assert_eq!(offset_of!(beam_s, flags), 12);
        assert_eq!(offset_of!(beam_s, source), 16);
        assert_eq!(offset_of!(beam_s, target), 28);
        assert_eq!(offset_of!(beam_s, delta), 40);
        assert_eq!(offset_of!(beam_s, t), 52);
        assert_eq!(offset_of!(beam_s, frame), 96);
        assert_eq!(offset_of!(beam_s, segments), 100);
        assert_eq!(offset_of!(beam_s, frameCount), 116);
        assert_eq!(offset_of!(beam_s, pFollowModel), 120);
        assert_eq!(offset_of!(beam_s, particles), 128);
        assert_eq!(size_of::<beam_s>(), 136);
        assert_eq!(size_of::<Vec3>(), 12);
    }
}
