//! Порт `xash3d/common/particledef.h` (54 строки) в standalone-крейт.
//!
//! Всё точно как в C: `#[repr(C)]`, порядок/имена/типы полей и значения
//! enum сохранены. Include guard не портируется. Функций, констант и
//! макросов в исходнике нет — только `ptype_t` и `particle_s`.
//!
//! DEDUP wave1D: `Vec3`/`vec3_t` — canonical re-export из `xtypes`
//! (см. SUMMARY.md); алиас `particle_t` остаётся локальным (в каноне нет).
//! C `vec3_t` — `float[3]`; здесь те же 12 байт через [`Vec3`].
//!
//! Поле `type` в Rust — ключевое слово, поэтому `r#type`.
//! Callback-поля в C nullable (`void (*)()`) →
//! `Option<unsafe extern "C" fn(..)>` (тот же размер указателя).

#![allow(non_camel_case_types, non_snake_case)]

// DEDUP wave1D: canonical `Vec3{x,y,z:f32}` repr(C) + `vec3_t = Vec3`
// из xtypes — идентичны локальным (та же форма полей, `new`); локальные
// определение/struct-impl удалены, лишних inherent-impl сверх канона нет.
pub use xtypes::{Vec3, vec3_t};

/// C: `typedef enum { ... } ptype_t;` — значения 0..=11 в исходном порядке.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(non_camel_case_types)]
pub enum ptype_t {
    #[default]
    pt_static = 0,
    pt_grav = 1,
    pt_slowgrav = 2,
    pt_fire = 3,
    pt_explode = 4,
    pt_explode2 = 5,
    pt_blob = 6,
    pt_blob2 = 7,
    pt_vox_slowgrav = 8,
    pt_vox_grav = 9,
    /// Must have callback function specified.
    pt_clientcustom = 10,
    /// Always have callback.
    pt_tracer = 11,
}

/// C: `struct particle_s { ... }` (поля в исходном порядке).
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct particle_s {
    pub org: vec3_t,
    pub color: i16,
    pub packedColor: i16,
    pub next: *mut particle_s,
    pub vel: vec3_t,
    pub ramp: f32,
    pub die: f32,
    pub r#type: ptype_t,
    pub deathfunc: Option<unsafe extern "C" fn(*mut particle_s)>,
    /// For pt_clientcustom, called each frame.
    pub callback: Option<unsafe extern "C" fn(*mut particle_s, f32)>,
    pub context: u8,
}

/// integrator: dedup — C: `typedef struct particle_s particle_t;`
/// (объявлен не здесь, а в `common/render_api.h`).
pub type particle_t = particle_s;

#[cfg(test)]
mod tests {
    use super::*;

    // C-лейаут сверен компиляцией настоящего заголовка (cc gnu17):
    // x86_64: ptype_t=4, particle_s=72, org=0 color=12 packedColor=14
    //   next=16 vel=24 ramp=36 die=40 type=44 deathfunc=48 callback=56
    //   context=64; 32-bit: particle_s=56, vel=20 ramp=32 die=36
    //   type=40 deathfunc=44 callback=48 context=52.

    #[test]
    fn sizes_match_c() {
        assert_eq!(size_of::<Vec3>(), 12);
        assert_eq!(size_of::<vec3_t>(), 12);
        assert_eq!(size_of::<ptype_t>(), 4);
        assert_eq!(size_of::<particle_t>(), size_of::<particle_s>());
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn particle_size_64bit() {
        assert_eq!(size_of::<particle_s>(), 72);
        assert_eq!(size_of::<*mut particle_s>(), 8);
        assert_eq!(size_of::<Option<unsafe extern "C" fn(*mut particle_s)>>(), 8);
        assert_eq!(
            size_of::<Option<unsafe extern "C" fn(*mut particle_s, f32)>>(),
            8
        );
    }

    #[cfg(target_pointer_width = "32")]
    #[test]
    fn particle_size_32bit() {
        assert_eq!(size_of::<particle_s>(), 56);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn particle_offsets_64bit() {
        use std::mem::offset_of;
        assert_eq!(offset_of!(particle_s, org), 0);
        assert_eq!(offset_of!(particle_s, color), 12);
        assert_eq!(offset_of!(particle_s, packedColor), 14);
        assert_eq!(offset_of!(particle_s, next), 16);
        assert_eq!(offset_of!(particle_s, vel), 24);
        assert_eq!(offset_of!(particle_s, ramp), 36);
        assert_eq!(offset_of!(particle_s, die), 40);
        assert_eq!(offset_of!(particle_s, r#type), 44);
        assert_eq!(offset_of!(particle_s, deathfunc), 48);
        assert_eq!(offset_of!(particle_s, callback), 56);
        assert_eq!(offset_of!(particle_s, context), 64);
    }

    #[cfg(target_pointer_width = "32")]
    #[test]
    fn particle_offsets_32bit() {
        use std::mem::offset_of;
        assert_eq!(offset_of!(particle_s, org), 0);
        assert_eq!(offset_of!(particle_s, color), 12);
        assert_eq!(offset_of!(particle_s, packedColor), 14);
        assert_eq!(offset_of!(particle_s, next), 16);
        assert_eq!(offset_of!(particle_s, vel), 20);
        assert_eq!(offset_of!(particle_s, ramp), 32);
        assert_eq!(offset_of!(particle_s, die), 36);
        assert_eq!(offset_of!(particle_s, r#type), 40);
        assert_eq!(offset_of!(particle_s, deathfunc), 44);
        assert_eq!(offset_of!(particle_s, callback), 48);
        assert_eq!(offset_of!(particle_s, context), 52);
    }

    #[test]
    fn ptype_values_match_c() {
        let all = [
            (ptype_t::pt_static, 0),
            (ptype_t::pt_grav, 1),
            (ptype_t::pt_slowgrav, 2),
            (ptype_t::pt_fire, 3),
            (ptype_t::pt_explode, 4),
            (ptype_t::pt_explode2, 5),
            (ptype_t::pt_blob, 6),
            (ptype_t::pt_blob2, 7),
            (ptype_t::pt_vox_slowgrav, 8),
            (ptype_t::pt_vox_grav, 9),
            (ptype_t::pt_clientcustom, 10),
            (ptype_t::pt_tracer, 11),
        ];
        for (variant, value) in all {
            assert_eq!(variant as i32, value);
        }
        assert_eq!(ptype_t::default(), ptype_t::pt_static);
    }

    #[test]
    fn default_smoke() {
        let p = particle_s::default();
        assert_eq!(p.org, Vec3::new(0.0, 0.0, 0.0));
        assert_eq!(p.vel, Vec3::default());
        assert_eq!((p.color, p.packedColor), (0, 0));
        assert!(p.next.is_null());
        assert_eq!((p.ramp, p.die), (0.0, 0.0));
        assert_eq!(p.r#type, ptype_t::pt_static);
        assert!(p.deathfunc.is_none());
        assert!(p.callback.is_none());
        assert_eq!(p.context, 0);
    }

    unsafe extern "C" fn dummy_death(_particle: *mut particle_s) {}
    unsafe extern "C" fn dummy_callback(_particle: *mut particle_s, _frametime: f32) {}

    #[test]
    fn fields_and_callbacks_roundtrip() {
        let mut tail = Box::new(particle_s::default());
        tail.color = 7;
        tail.r#type = ptype_t::pt_tracer;

        let mut p = particle_s::default();
        p.org = Vec3::new(1.0, 2.0, 3.0);
        p.color = -5;
        p.packedColor = 1234;
        p.next = &mut *tail;
        p.vel = Vec3::new(-1.0, -2.0, -3.0);
        p.ramp = 0.5;
        p.die = 2.25;
        p.r#type = ptype_t::pt_clientcustom;
        p.deathfunc = Some(dummy_death);
        p.callback = Some(dummy_callback);
        p.context = 42;

        assert_eq!((p.org.x, p.org.y, p.org.z), (1.0, 2.0, 3.0));
        assert_eq!((p.color, p.packedColor), (-5, 1234));
        assert_eq!((p.vel.x, p.vel.y, p.vel.z), (-1.0, -2.0, -3.0));
        assert_eq!((p.ramp, p.die), (0.5, 2.25));
        assert_eq!(p.r#type, ptype_t::pt_clientcustom);
        assert!(p.deathfunc.is_some());
        assert!(p.callback.is_some());
        assert_eq!(p.context, 42);

        // Связный список через next.
        assert!(!p.next.is_null());
        assert_eq!(unsafe { (*p.next).color }, 7);
        assert_eq!(unsafe { (*p.next).r#type }, ptype_t::pt_tracer);
        assert!(unsafe { (*p.next).next.is_null() });

        // Колбэки реально вызываются с particle_s*.
        unsafe { (p.deathfunc.unwrap())(&mut p) };
        unsafe { (p.callback.unwrap())(&mut p, 0.016) };
    }

    #[test]
    fn vec3_alias() {
        let v: vec3_t = Vec3::new(1.5, -2.5, 3.5);
        assert_eq!((v.x, v.y, v.z), (1.5, -2.5, 3.5));
        assert_eq!(Vec3::default(), Vec3::new(0.0, 0.0, 0.0));
    }
}
