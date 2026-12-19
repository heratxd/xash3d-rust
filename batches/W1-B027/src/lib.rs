//! Порт `xash3d/common/ref_params.h` (90 строк) в standalone-крейт.
//!
//! Портированы обе структуры 1-в-1: `#[repr(C)]`, исходный порядок,
//! имена и типы полей, `viewport: [i32; 4]`.
//! Include guard не портируется. Функций/макросов в исходнике нет.
//!
//! Зависимые типы (DEDUP wave1D, canonical re-export из `xtypes`):
//! - `vec3_t`/`Vec3` из `xash3d_types.h`/`mathlib.h` — canonical
//!   `Vec3 { x, y, z: f32 }` + алиас `vec3_t`.
//! - `qboolean` из `xash3d_types.h` — canonical `#[repr(C)]` enum
//!   `False = 0 / True = 1` (4 байта, как C `enum { false, true }`;
//!   C++-вариант `int` дал бы тот же размер).
//! - `struct usercmd_s` / `struct movevars_s` — в этом заголовке только
//!   за указателями (неполные типы), здесь opaque-заглушки.

#![allow(non_camel_case_types, non_snake_case)]

// ---- Vec3 / qboolean (DEDUP wave1D: canonical xtypes) ----
// DEDUP wave1D: canonical `Vec3{x,y,z:f32}` repr(C) + `vec3_t = Vec3` +
// `qboolean` из xtypes — идентичны локальным (та же форма полей/`new`;
// тот же 4-байтный `#[repr(C)]` enum `False=0`/`True=1`, `Default=False`,
// те же `From<bool>`/`From<qboolean> for bool`). Локальные определения и
// impl'ы удалены, лишних inherent-impl сверх канона нет. `FALSE`/`TRUE` —
// канонические `QFALSE`/`QTRUE` под исходными именами этого заголовка.
pub use xtypes::{Vec3, vec3_t, qboolean, QFALSE as FALSE, QTRUE as TRUE};

// ---- opaque pointer-only stubs (integrator: dedup) ----
/// integrator: dedup — C: `struct usercmd_s`, в `ref_params.h` только за указателем.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct usercmd_s {
    pub _private: [u8; 0],
}

/// integrator: dedup — C: `struct movevars_s`, в `ref_params.h` только за указателем.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct movevars_s {
    pub _private: [u8; 0],
}

// ---- ref_params_s ----

/// C: `struct ref_params_s` / `typedef ... ref_params_t;`
/// 35 полей в исходном порядке. На 64-bit: size 248, align 8
/// (`cmd`/`movevars` — указатели, на offset 200/208 без padding).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ref_params_s {
    // output
    pub vieworg: vec3_t,
    pub viewangles: vec3_t,
    pub forward: vec3_t,
    pub right: vec3_t,
    pub up: vec3_t,
    // Client frametime;
    pub frametime: f32,
    // Client time
    pub time: f32,
    // Misc
    pub intermission: i32,
    pub paused: i32,
    pub spectator: i32,
    pub onground: i32,
    pub waterlevel: i32,
    pub simvel: vec3_t,
    pub simorg: vec3_t,
    pub viewheight: vec3_t,
    pub idealpitch: f32,
    pub cl_viewangles: vec3_t,
    pub health: i32,
    pub crosshairangle: vec3_t,
    pub viewsize: f32,
    pub punchangle: vec3_t,
    pub maxclients: i32,
    pub viewentity: i32,
    pub playernum: i32,
    pub max_entities: i32,
    pub demoplayback: i32,
    pub hardware: i32,
    pub smoothing: i32,
    // Last issued usercmd
    pub cmd: *mut usercmd_s,
    // Movevars
    pub movevars: *mut movevars_s,
    /// the viewport coordinates x, y, width, height
    pub viewport: [i32; 4],
    /// the renderer calls ClientDLL_CalcRefdef() and Renderview
    /// so long in cycles until this value is 0 (multiple views)
    pub nextView: i32,
    /// if !=0 nothing is drawn by the engine except clientDraw functions
    pub onlyClientDraw: i32,
    // Xash3D extension
    /// actual fov can be overriden on nextView
    pub fov_x: f32,
    pub fov_y: f32,
}

/// C: `typedef struct ref_params_s ref_params_t;`
pub type ref_params_t = ref_params_s;

impl Default for ref_params_s {
    fn default() -> Self {
        Self {
            vieworg: Vec3::default(),
            viewangles: Vec3::default(),
            forward: Vec3::default(),
            right: Vec3::default(),
            up: Vec3::default(),
            frametime: 0.0,
            time: 0.0,
            intermission: 0,
            paused: 0,
            spectator: 0,
            onground: 0,
            waterlevel: 0,
            simvel: Vec3::default(),
            simorg: Vec3::default(),
            viewheight: Vec3::default(),
            idealpitch: 0.0,
            cl_viewangles: Vec3::default(),
            health: 0,
            crosshairangle: Vec3::default(),
            viewsize: 0.0,
            punchangle: Vec3::default(),
            maxclients: 0,
            viewentity: 0,
            playernum: 0,
            max_entities: 0,
            demoplayback: 0,
            hardware: 0,
            smoothing: 0,
            cmd: std::ptr::null_mut(),
            movevars: std::ptr::null_mut(),
            viewport: [0; 4],
            nextView: 0,
            onlyClientDraw: 0,
            fov_x: 0.0,
            fov_y: 0.0,
        }
    }
}

// ---- ref_overview_s ----

/// C: `struct ref_overview_s` / `typedef ... ref_overview_t;`
/// (same as ref_params but for overview mode). 9 полей.
/// На 64-bit: size 44, align 4 (указателей нет).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ref_overview_s {
    pub origin: vec3_t,
    pub rotated: qboolean,
    pub xLeft: f32,
    pub xRight: f32,
    pub xTop: f32,
    pub xBottom: f32,
    pub zFar: f32,
    pub zNear: f32,
    pub flZoom: f32,
}

/// C: `typedef struct ref_overview_s ref_overview_t;`
pub type ref_overview_t = ref_overview_s;

impl Default for ref_overview_s {
    fn default() -> Self {
        Self {
            origin: Vec3::default(),
            rotated: qboolean::False,
            xLeft: 0.0,
            xRight: 0.0,
            xTop: 0.0,
            xBottom: 0.0,
            zFar: 0.0,
            zNear: 0.0,
            flZoom: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vec3_and_qboolean() {
        let v: vec3_t = Vec3::new(1.5, -2.5, 3.5);
        assert_eq!((v.x, v.y, v.z), (1.5, -2.5, 3.5));
        assert_eq!(Vec3::default(), Vec3::new(0.0, 0.0, 0.0));

        assert_eq!(FALSE, qboolean::False);
        assert_eq!(TRUE, qboolean::True);
        assert_eq!(qboolean::False as i32, 0);
        assert_eq!(qboolean::True as i32, 1);
        assert_eq!(qboolean::default(), FALSE);
        assert_eq!(bool::from(TRUE), true);
        assert_eq!(bool::from(FALSE), false);
        assert_eq!(qboolean::from(true), TRUE);
        assert_eq!(qboolean::from(false), FALSE);
    }

    #[test]
    fn ref_params_default_is_zeroed_with_null_pointers() {
        let p = ref_params_s::default();
        assert_eq!(p.vieworg, Vec3::default());
        assert_eq!(p.viewangles, Vec3::default());
        assert_eq!(p.forward, Vec3::default());
        assert_eq!(p.right, Vec3::default());
        assert_eq!(p.up, Vec3::default());
        assert_eq!((p.frametime, p.time), (0.0, 0.0));
        assert_eq!(
            (p.intermission, p.paused, p.spectator, p.onground, p.waterlevel),
            (0, 0, 0, 0, 0)
        );
        assert_eq!(p.simvel, Vec3::default());
        assert_eq!(p.simorg, Vec3::default());
        assert_eq!(p.viewheight, Vec3::default());
        assert_eq!(p.idealpitch, 0.0);
        assert_eq!(p.cl_viewangles, Vec3::default());
        assert_eq!(p.health, 0);
        assert_eq!(p.crosshairangle, Vec3::default());
        assert_eq!(p.viewsize, 0.0);
        assert_eq!(p.punchangle, Vec3::default());
        assert_eq!(
            (
                p.maxclients,
                p.viewentity,
                p.playernum,
                p.max_entities,
                p.demoplayback,
                p.hardware,
                p.smoothing
            ),
            (0, 0, 0, 0, 0, 0, 0)
        );
        assert!(p.cmd.is_null());
        assert!(p.movevars.is_null());
        assert_eq!(p.viewport, [0; 4]);
        assert_eq!((p.nextView, p.onlyClientDraw), (0, 0));
        assert_eq!((p.fov_x, p.fov_y), (0.0, 0.0));

        // Алиас ref_params_t — тот же тип.
        let q: ref_params_t = ref_params_s::default();
        assert_eq!(q.health, 0);
        assert!(q.cmd.is_null());
    }

    #[test]
    fn ref_params_fields_roundtrip() {
        let mut cmd = usercmd_s::default();
        let mut mv = movevars_s::default();
        let mut p = ref_params_s::default();
        p.vieworg = Vec3::new(1.0, 2.0, 3.0);
        p.viewangles = Vec3::new(4.0, 5.0, 6.0);
        p.forward = Vec3::new(1.0, 0.0, 0.0);
        p.right = Vec3::new(0.0, 1.0, 0.0);
        p.up = Vec3::new(0.0, 0.0, 1.0);
        p.frametime = 0.016;
        p.time = 42.5;
        p.intermission = 1;
        p.paused = 1;
        p.spectator = 2;
        p.onground = 1;
        p.waterlevel = 3;
        p.simvel = Vec3::new(10.0, 20.0, 30.0);
        p.simorg = Vec3::new(-1.0, -2.0, -3.0);
        p.viewheight = Vec3::new(0.0, 0.0, 14.0);
        p.idealpitch = 7.5;
        p.cl_viewangles = Vec3::new(8.0, 9.0, 10.0);
        p.health = 100;
        p.crosshairangle = Vec3::new(11.0, 12.0, 13.0);
        p.viewsize = 120.0;
        p.punchangle = Vec3::new(0.5, -0.5, 0.25);
        p.maxclients = 32;
        p.viewentity = 5;
        p.playernum = 2;
        p.max_entities = 700;
        p.demoplayback = 1;
        p.hardware = 1;
        p.smoothing = 1;
        p.cmd = &mut cmd;
        p.movevars = &mut mv;
        p.viewport = [10, 20, 640, 480];
        p.nextView = 2;
        p.onlyClientDraw = 1;
        p.fov_x = 90.0;
        p.fov_y = 60.0;

        assert_eq!((p.vieworg.x, p.vieworg.y, p.vieworg.z), (1.0, 2.0, 3.0));
        assert_eq!(p.viewangles, Vec3::new(4.0, 5.0, 6.0));
        assert_eq!(p.forward, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(p.right, Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(p.up, Vec3::new(0.0, 0.0, 1.0));
        assert_eq!((p.frametime, p.time), (0.016, 42.5));
        assert_eq!(
            (p.intermission, p.paused, p.spectator, p.onground, p.waterlevel),
            (1, 1, 2, 1, 3)
        );
        assert_eq!(p.simvel, Vec3::new(10.0, 20.0, 30.0));
        assert_eq!(p.simorg, Vec3::new(-1.0, -2.0, -3.0));
        assert_eq!(p.viewheight.z, 14.0);
        assert_eq!(p.idealpitch, 7.5);
        assert_eq!(p.cl_viewangles, Vec3::new(8.0, 9.0, 10.0));
        assert_eq!(p.health, 100);
        assert_eq!(p.crosshairangle, Vec3::new(11.0, 12.0, 13.0));
        assert_eq!(p.viewsize, 120.0);
        assert_eq!(p.punchangle, Vec3::new(0.5, -0.5, 0.25));
        assert_eq!(
            (
                p.maxclients,
                p.viewentity,
                p.playernum,
                p.max_entities,
                p.demoplayback,
                p.hardware,
                p.smoothing
            ),
            (32, 5, 2, 700, 1, 1, 1)
        );
        assert_eq!(p.cmd, std::ptr::addr_of_mut!(cmd));
        assert_eq!(p.movevars, std::ptr::addr_of_mut!(mv));
        assert!(!p.cmd.is_null());
        assert!(!p.movevars.is_null());
        assert_eq!(p.viewport, [10, 20, 640, 480]);
        assert_eq!((p.nextView, p.onlyClientDraw), (2, 1));
        assert_eq!((p.fov_x, p.fov_y), (90.0, 60.0));
    }

    #[test]
    fn ref_overview_default_and_roundtrip() {
        let o = ref_overview_s::default();
        assert_eq!(o.origin, Vec3::default());
        assert_eq!(o.rotated, FALSE);
        assert_eq!(
            (o.xLeft, o.xRight, o.xTop, o.xBottom, o.zFar, o.zNear, o.flZoom),
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        );

        let mut o: ref_overview_t = ref_overview_s::default();
        o.origin = Vec3::new(100.0, 200.0, 300.0);
        o.rotated = TRUE;
        o.xLeft = -4000.0;
        o.xRight = 4000.0;
        o.xTop = 3000.0;
        o.xBottom = -3000.0;
        o.zFar = 10000.0;
        o.zNear = 4.0;
        o.flZoom = 2.5;

        assert_eq!(o.origin, Vec3::new(100.0, 200.0, 300.0));
        assert_eq!(o.rotated, qboolean::True);
        assert_eq!(bool::from(o.rotated), true);
        assert_eq!(
            (o.xLeft, o.xRight, o.xTop, o.xBottom, o.zFar, o.zNear, o.flZoom),
            (-4000.0, 4000.0, 3000.0, -3000.0, 10000.0, 4.0, 2.5)
        );
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn layout_64bit() {
        use std::mem::{offset_of, size_of};
        assert_eq!(size_of::<Vec3>(), 12);
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(size_of::<ref_params_s>(), 248);
        assert_eq!(offset_of!(ref_params_s, vieworg), 0);
        assert_eq!(offset_of!(ref_params_s, viewangles), 12);
        assert_eq!(offset_of!(ref_params_s, forward), 24);
        assert_eq!(offset_of!(ref_params_s, right), 36);
        assert_eq!(offset_of!(ref_params_s, up), 48);
        assert_eq!(offset_of!(ref_params_s, frametime), 60);
        assert_eq!(offset_of!(ref_params_s, time), 64);
        assert_eq!(offset_of!(ref_params_s, intermission), 68);
        assert_eq!(offset_of!(ref_params_s, waterlevel), 84);
        assert_eq!(offset_of!(ref_params_s, simvel), 88);
        assert_eq!(offset_of!(ref_params_s, simorg), 100);
        assert_eq!(offset_of!(ref_params_s, viewheight), 112);
        assert_eq!(offset_of!(ref_params_s, idealpitch), 124);
        assert_eq!(offset_of!(ref_params_s, cl_viewangles), 128);
        assert_eq!(offset_of!(ref_params_s, health), 140);
        assert_eq!(offset_of!(ref_params_s, crosshairangle), 144);
        assert_eq!(offset_of!(ref_params_s, viewsize), 156);
        assert_eq!(offset_of!(ref_params_s, punchangle), 160);
        assert_eq!(offset_of!(ref_params_s, maxclients), 172);
        assert_eq!(offset_of!(ref_params_s, smoothing), 196);
        assert_eq!(offset_of!(ref_params_s, cmd), 200);
        assert_eq!(offset_of!(ref_params_s, movevars), 208);
        assert_eq!(offset_of!(ref_params_s, viewport), 216);
        assert_eq!(offset_of!(ref_params_s, nextView), 232);
        assert_eq!(offset_of!(ref_params_s, onlyClientDraw), 236);
        assert_eq!(offset_of!(ref_params_s, fov_x), 240);
        assert_eq!(offset_of!(ref_params_s, fov_y), 244);

        assert_eq!(size_of::<ref_overview_s>(), 44);
        assert_eq!(offset_of!(ref_overview_s, origin), 0);
        assert_eq!(offset_of!(ref_overview_s, rotated), 12);
        assert_eq!(offset_of!(ref_overview_s, xLeft), 16);
        assert_eq!(offset_of!(ref_overview_s, xRight), 20);
        assert_eq!(offset_of!(ref_overview_s, xTop), 24);
        assert_eq!(offset_of!(ref_overview_s, xBottom), 28);
        assert_eq!(offset_of!(ref_overview_s, zFar), 32);
        assert_eq!(offset_of!(ref_overview_s, zNear), 36);
        assert_eq!(offset_of!(ref_overview_s, flZoom), 40);
    }
}
