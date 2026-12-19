//! Port of `xash3d/pm_shared/pm_defs.h` (221 lines), standalone crate.
//!
//! Inlined dep types (integrator: dedup):
//! - `pm_info.h`: only `MAX_PHYSINFO_STRING`.
//! - `pmtrace.h` (`xash3d/common/`): `pmplane_t`, `pmtrace_t`/`pmtrace_s`.
//! - `usercmd.h` (`xash3d/common/`): `usercmd_t`/`usercmd_s`.
//! - `xash3d/common/xash3d_types.h`: `byte`, `qboolean` (see below).
//! - Pointer-only opaque stubs: `model_s`, `movevars_s`, `hull_s`,
//!   `msurface_s`, `trace_t` — referenced only behind pointers / in
//!   `playermove_t` callback signatures, full definitions live in other
//!   headers (integrator: dedup / map to the real types, esp. `trace_t`
//!   from `common/const.h`).
//!
//! Vec3-like fields use the local [`Vec3`] + [`vec3_t`] alias per task
//! rules (integrator will map to the skeleton `Vec3`).
//!
//! `qboolean`: C build is `enum { false, true }` (4 bytes); ported as a
//! `#[repr(C)]` enum with the same size/values so C layout is preserved
//! exactly (unlike a `bool` alias, which would shrink the structs).
//! `char` is `i8` on x86 (Linux), `long` is `c_long`.

#![allow(non_camel_case_types, non_snake_case)]

use std::os::raw::{c_char, c_long, c_void};

// ---- constants from pm_defs.h ----
pub const MAX_PHYSENTS: usize = 600;
pub const MAX_MOVEENTS: usize = 64;
pub const MAX_CLIP_PLANES: usize = 5;

pub const PM_NORMAL: i32 = 0x0000_0000;
pub const PM_STUDIO_IGNORE: i32 = 0x0000_0001;
pub const PM_STUDIO_BOX: i32 = 0x0000_0002;
pub const PM_GLASS_IGNORE: i32 = 0x0000_0004;
pub const PM_WORLD_ONLY: i32 = 0x0000_0008;
pub const PM_CUSTOM_IGNORE: i32 = 0x0000_0010;

// Values for flags parameter of PM_TraceLine
pub const PM_TRACELINE_PHYSENTSONLY: i32 = 0;
pub const PM_TRACELINE_ANYVISIBLE: i32 = 1;

// ---- from pm_info.h (integrator: dedup) ----
pub const MAX_PHYSINFO_STRING: usize = 256;

// ---- from xash3d_types.h (DEDUP wave1: canonical `xtypes`) ----
// Identical shape: `byte=u8`; `qboolean` repr(C) enum False=0/True=1 (4B)
// with From<bool>/From<qboolean> for bool in xtypes; `Vec3{x,y,z:f32}`
// repr(C) + `vec3_t = Vec3`. Canonical names for the C enum variants are
// QFALSE/QTRUE; FALSE/TRUE kept below as aliases so public API is unchanged.
// Canonical Vec3 has no `new()`; internal/test references use literals.
pub use xtypes::{byte, qboolean, Vec3, vec3_t};

/// Original C enum variant: `false` (value 0).
pub const FALSE: qboolean = xtypes::QFALSE;
/// Original C enum variant: `true` (value 1).
pub const TRUE: qboolean = xtypes::QTRUE;

// ---- opaque pointer-only stubs (integrator: dedup) ----
macro_rules! opaque {
    ($name:ident) => {
        #[repr(C)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub struct $name {
            pub _private: [u8; 0],
        }
    };
}
opaque!(model_s);
opaque!(movevars_s);
opaque!(hull_s);
opaque!(msurface_s);
// `trace_t` is fully defined in `common/const.h`; only used behind a
// pointer in `PM_TraceModel` here, so kept opaque (integrator: dedup).
opaque!(trace_t);

// ---- from pmtrace.h (integrator: dedup) ----
/// Original C: anonymous struct `pmplane_t`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct pmplane_t {
    pub normal: vec3_t,
    pub dist: f32,
}

/// Original C: `struct pmtrace_s` / `typedef struct pmtrace_s pmtrace_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct pmtrace_t {
    pub allsolid: qboolean,
    pub startsolid: qboolean,
    pub inopen: qboolean,
    pub inwater: qboolean,
    pub fraction: f32,
    pub endpos: vec3_t,
    pub plane: pmplane_t,
    pub ent: i32,
    pub deltavelocity: vec3_t,
    pub hitgroup: i32,
}
pub type pmtrace_s = pmtrace_t;

// ---- from usercmd.h (integrator: dedup) ----
/// Original C: `typedef struct usercmd_s { ... } usercmd_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct usercmd_t {
    pub lerp_msec: i16,
    pub msec: byte,
    pub viewangles: vec3_t,
    pub forwardmove: f32,
    pub sidemove: f32,
    pub upmove: f32,
    pub lightlevel: byte,
    pub buttons: u16,
    pub impulse: byte,
    pub weaponselect: byte,
    pub impact_index: i32,
    pub impact_position: vec3_t,
}
pub type usercmd_s = usercmd_t;

// ---- from pm_defs.h ----
/// Original C: `typedef struct physent_s { ... } physent_t;`
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct physent_t {
    pub name: [i8; 32],
    pub player: i32,
    pub origin: vec3_t,
    pub model: *mut model_s,
    pub studiomodel: *mut model_s,
    pub mins: vec3_t,
    pub maxs: vec3_t,
    pub info: i32,
    pub angles: vec3_t,
    pub solid: i32,
    pub skin: i32,
    pub rendermode: i32,
    pub frame: f32,
    pub sequence: i32,
    pub controller: [byte; 4],
    pub blending: [byte; 2],
    pub movetype: i32,
    pub takedamage: i32,
    pub blooddecal: i32,
    pub team: i32,
    pub classnumber: i32,
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: vec3_t,
    pub vuser2: vec3_t,
    pub vuser3: vec3_t,
    pub vuser4: vec3_t,
}
pub type physent_s = physent_t;

/// Original C: `typedef struct playermove_s { ... } playermove_t;`
/// Function-pointer fields are `Option<unsafe extern "C" fn(..)>`
/// (nullable in C, same pointer size); variadic callbacks keep `...`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct playermove_t {
    pub player_index: i32,
    pub server: qboolean,
    pub multiplayer: qboolean,
    pub time: f32,
    pub frametime: f32,
    pub forward: vec3_t,
    pub right: vec3_t,
    pub up: vec3_t,
    pub origin: vec3_t,
    pub angles: vec3_t,
    pub oldangles: vec3_t,
    pub velocity: vec3_t,
    pub movedir: vec3_t,
    pub basevelocity: vec3_t,
    pub view_ofs: vec3_t,
    pub flDuckTime: f32,
    pub bInDuck: qboolean,
    pub flTimeStepSound: i32,
    pub iStepLeft: i32,
    pub flFallVelocity: f32,
    pub punchangle: vec3_t,
    pub flSwimTime: f32,
    pub flNextPrimaryAttack: f32,
    pub effects: i32,
    pub flags: i32,
    pub usehull: i32,
    pub gravity: f32,
    pub friction: f32,
    pub oldbuttons: i32,
    pub waterjumptime: f32,
    pub dead: qboolean,
    pub deadflag: i32,
    pub spectator: i32,
    pub movetype: i32,
    pub onground: i32,
    pub waterlevel: i32,
    pub watertype: i32,
    pub oldwaterlevel: i32,
    pub sztexturename: [i8; 256],
    pub chtexturetype: i8,
    pub maxspeed: f32,
    pub clientmaxspeed: f32,
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: vec3_t,
    pub vuser2: vec3_t,
    pub vuser3: vec3_t,
    pub vuser4: vec3_t,
    pub numphysent: i32,
    pub physents: [physent_t; MAX_PHYSENTS],
    pub nummoveent: i32,
    pub moveents: [physent_t; MAX_MOVEENTS],
    pub numvisent: i32,
    pub visents: [physent_t; MAX_PHYSENTS],
    pub cmd: usercmd_t,
    pub numtouch: i32,
    pub touchindex: [pmtrace_t; MAX_PHYSENTS],
    pub physinfo: [i8; MAX_PHYSINFO_STRING],
    pub movevars: *mut movevars_s,
    pub player_mins: [vec3_t; 4],
    pub player_maxs: [vec3_t; 4],
    pub PM_Info_ValueForKey:
        Option<unsafe extern "C" fn(*const c_char, *const c_char) -> *const c_char>,
    pub PM_Particle: Option<unsafe extern "C" fn(*mut f32, i32, f32, i32, i32)>,
    pub PM_TestPlayerPosition:
        Option<unsafe extern "C" fn(*mut f32, *mut pmtrace_t) -> i32>,
    pub Con_NPrintf: Option<unsafe extern "C" fn(i32, *mut c_char, ...)>,
    pub Con_DPrintf: Option<unsafe extern "C" fn(*mut c_char, ...)>,
    pub Con_Printf: Option<unsafe extern "C" fn(*mut c_char, ...)>,
    pub Sys_FloatTime: Option<unsafe extern "C" fn() -> f64>,
    pub PM_StuckTouch: Option<unsafe extern "C" fn(i32, *mut pmtrace_t)>,
    pub PM_PointContents: Option<unsafe extern "C" fn(*mut f32, *mut i32) -> i32>,
    pub PM_TruePointContents: Option<unsafe extern "C" fn(*mut f32) -> i32>,
    pub PM_HullPointContents:
        Option<unsafe extern "C" fn(*mut hull_s, i32, *mut f32) -> i32>,
    pub PM_PlayerTrace:
        Option<unsafe extern "C" fn(*mut f32, *mut f32, i32, i32) -> pmtrace_t>,
    pub PM_TraceLine: Option<
        unsafe extern "C" fn(*mut f32, *mut f32, i32, i32, i32) -> *mut pmtrace_s,
    >,
    pub RandomLong: Option<unsafe extern "C" fn(c_long, c_long) -> c_long>,
    pub RandomFloat: Option<unsafe extern "C" fn(f32, f32) -> f32>,
    pub PM_GetModelType: Option<unsafe extern "C" fn(*mut model_s) -> i32>,
    pub PM_GetModelBounds:
        Option<unsafe extern "C" fn(*mut model_s, *mut f32, *mut f32)>,
    pub PM_HullForBsp:
        Option<unsafe extern "C" fn(*mut physent_t, *mut f32) -> *mut c_void>,
    pub PM_TraceModel: Option<
        unsafe extern "C" fn(*mut physent_t, *mut f32, *mut f32, *mut trace_t) -> f32,
    >,
    pub COM_FileSize: Option<unsafe extern "C" fn(*mut c_char) -> i32>,
    pub COM_LoadFile:
        Option<unsafe extern "C" fn(*mut c_char, i32, *mut i32) -> *mut byte>,
    pub COM_FreeFile: Option<unsafe extern "C" fn(*mut c_void)>,
    pub memfgets: Option<
        unsafe extern "C" fn(*mut byte, i32, *mut i32, *mut c_char, i32) -> *mut c_char,
    >,
    pub runfuncs: qboolean,
    pub PM_PlaySound: Option<
        unsafe extern "C" fn(i32, *const c_char, f32, f32, i32, i32),
    >,
    pub PM_TraceTexture:
        Option<unsafe extern "C" fn(i32, *mut f32, *mut f32) -> *const c_char>,
    pub PM_PlaybackEventFull: Option<
        unsafe extern "C" fn(
            i32,
            i32,
            u16,
            f32,
            *mut f32,
            *mut f32,
            f32,
            f32,
            i32,
            i32,
            i32,
            i32,
        ),
    >,
    pub PM_PlayerTraceEx: Option<
        unsafe extern "C" fn(
            *mut f32,
            *mut f32,
            i32,
            Option<unsafe extern "C" fn(*mut physent_t) -> i32>,
        ) -> pmtrace_t,
    >,
    pub PM_TestPlayerPositionEx: Option<
        unsafe extern "C" fn(
            *mut f32,
            *mut pmtrace_t,
            Option<unsafe extern "C" fn(*mut physent_t) -> i32>,
        ) -> i32,
    >,
    pub PM_TraceLineEx: Option<
        unsafe extern "C" fn(
            *mut f32,
            *mut f32,
            i32,
            i32,
            Option<unsafe extern "C" fn(*mut physent_t) -> i32>,
        ) -> *mut pmtrace_s,
    >,
    pub PM_TraceSurface:
        Option<unsafe extern "C" fn(i32, *mut f32, *mut f32) -> *mut msurface_s>,
}
// Manual Default: std only implements Default for arrays up to 32 elements.
impl Default for playermove_t {
    fn default() -> Self {
        Self {
            player_index: Default::default(),
            server: Default::default(),
            multiplayer: Default::default(),
            time: Default::default(),
            frametime: Default::default(),
            forward: Default::default(),
            right: Default::default(),
            up: Default::default(),
            origin: Default::default(),
            angles: Default::default(),
            oldangles: Default::default(),
            velocity: Default::default(),
            movedir: Default::default(),
            basevelocity: Default::default(),
            view_ofs: Default::default(),
            flDuckTime: Default::default(),
            bInDuck: Default::default(),
            flTimeStepSound: Default::default(),
            iStepLeft: Default::default(),
            flFallVelocity: Default::default(),
            punchangle: Default::default(),
            flSwimTime: Default::default(),
            flNextPrimaryAttack: Default::default(),
            effects: Default::default(),
            flags: Default::default(),
            usehull: Default::default(),
            gravity: Default::default(),
            friction: Default::default(),
            oldbuttons: Default::default(),
            waterjumptime: Default::default(),
            dead: Default::default(),
            deadflag: Default::default(),
            spectator: Default::default(),
            movetype: Default::default(),
            onground: Default::default(),
            waterlevel: Default::default(),
            watertype: Default::default(),
            oldwaterlevel: Default::default(),
            sztexturename: [0; 256],
            chtexturetype: Default::default(),
            maxspeed: Default::default(),
            clientmaxspeed: Default::default(),
            iuser1: Default::default(),
            iuser2: Default::default(),
            iuser3: Default::default(),
            iuser4: Default::default(),
            fuser1: Default::default(),
            fuser2: Default::default(),
            fuser3: Default::default(),
            fuser4: Default::default(),
            vuser1: Default::default(),
            vuser2: Default::default(),
            vuser3: Default::default(),
            vuser4: Default::default(),
            numphysent: Default::default(),
            physents: std::array::from_fn(|_| physent_t::default()),
            nummoveent: Default::default(),
            moveents: std::array::from_fn(|_| physent_t::default()),
            numvisent: Default::default(),
            visents: std::array::from_fn(|_| physent_t::default()),
            cmd: Default::default(),
            numtouch: Default::default(),
            touchindex: std::array::from_fn(|_| pmtrace_t::default()),
            physinfo: [0; MAX_PHYSINFO_STRING],
            movevars: Default::default(),
            player_mins: Default::default(),
            player_maxs: Default::default(),
            PM_Info_ValueForKey: None,
            PM_Particle: None,
            PM_TestPlayerPosition: None,
            Con_NPrintf: None,
            Con_DPrintf: None,
            Con_Printf: None,
            Sys_FloatTime: None,
            PM_StuckTouch: None,
            PM_PointContents: None,
            PM_TruePointContents: None,
            PM_HullPointContents: None,
            PM_PlayerTrace: None,
            PM_TraceLine: None,
            RandomLong: None,
            RandomFloat: None,
            PM_GetModelType: None,
            PM_GetModelBounds: None,
            PM_HullForBsp: None,
            PM_TraceModel: None,
            COM_FileSize: None,
            COM_LoadFile: None,
            COM_FreeFile: None,
            memfgets: None,
            runfuncs: Default::default(),
            PM_PlaySound: None,
            PM_TraceTexture: None,
            PM_PlaybackEventFull: None,
            PM_PlayerTraceEx: None,
            PM_TestPlayerPositionEx: None,
            PM_TraceLineEx: None,
            PM_TraceSurface: None,
        }
    }
}

pub type playermove_s = playermove_t;

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    // C sizes verified with cc (gnu17, x86_64 Linux) against the real
    // headers: physent 232, playermove 335320, pmtrace 68, pmplane 16,
    // usercmd 52, qboolean 4.

    #[test]
    fn sizes_match_c() {
        assert_eq!(size_of::<byte>(), 1);
        assert_eq!(size_of::<qboolean>(), 4);
        assert_eq!(size_of::<Vec3>(), 12);
        assert_eq!(size_of::<vec3_t>(), 12);
        assert_eq!(size_of::<pmplane_t>(), 16);
        assert_eq!(size_of::<pmtrace_t>(), 68);
        assert_eq!(size_of::<usercmd_t>(), 52);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn sizes_with_pointers_match_c64() {
        assert_eq!(size_of::<physent_t>(), 232);
        assert_eq!(size_of::<playermove_t>(), 335_320);
        assert_eq!(size_of::<*mut model_s>(), 8);
        assert_eq!(size_of::<Option<unsafe extern "C" fn()>>(), 8);
    }

    #[test]
    fn pmtrace_offsets_match_c() {
        assert_eq!(offset_of!(pmtrace_t, allsolid), 0);
        assert_eq!(offset_of!(pmtrace_t, startsolid), 4);
        assert_eq!(offset_of!(pmtrace_t, inopen), 8);
        assert_eq!(offset_of!(pmtrace_t, inwater), 12);
        assert_eq!(offset_of!(pmtrace_t, fraction), 16);
        assert_eq!(offset_of!(pmtrace_t, endpos), 20);
        assert_eq!(offset_of!(pmtrace_t, plane), 32);
        assert_eq!(offset_of!(pmtrace_t, ent), 48);
        assert_eq!(offset_of!(pmtrace_t, deltavelocity), 52);
        assert_eq!(offset_of!(pmtrace_t, hitgroup), 64);
    }

    #[test]
    fn usercmd_offsets_match_c() {
        assert_eq!(offset_of!(usercmd_t, lerp_msec), 0);
        assert_eq!(offset_of!(usercmd_t, msec), 2);
        assert_eq!(offset_of!(usercmd_t, viewangles), 4);
        assert_eq!(offset_of!(usercmd_t, forwardmove), 16);
        assert_eq!(offset_of!(usercmd_t, lightlevel), 28);
        assert_eq!(offset_of!(usercmd_t, buttons), 30);
        assert_eq!(offset_of!(usercmd_t, impact_index), 36);
        assert_eq!(offset_of!(usercmd_t, impact_position), 40);
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn physent_and_playermove_offsets_match_c64() {
        assert_eq!(offset_of!(physent_t, name), 0);
        assert_eq!(offset_of!(physent_t, player), 32);
        assert_eq!(offset_of!(physent_t, origin), 36);
        assert_eq!(offset_of!(physent_t, model), 48);
        assert_eq!(offset_of!(physent_t, mins), 64);
        assert_eq!(offset_of!(physent_t, info), 88);
        assert_eq!(offset_of!(physent_t, angles), 92);
        assert_eq!(offset_of!(physent_t, frame), 116);
        assert_eq!(offset_of!(physent_t, sequence), 120);
        assert_eq!(offset_of!(physent_t, controller), 124);
        assert_eq!(offset_of!(physent_t, blending), 128);
        assert_eq!(offset_of!(physent_t, movetype), 132);
        assert_eq!(offset_of!(physent_t, fuser1), 168);
        assert_eq!(offset_of!(physent_t, vuser1), 184);

        assert_eq!(offset_of!(playermove_t, server), 4);
        assert_eq!(offset_of!(playermove_t, forward), 20);
        assert_eq!(offset_of!(playermove_t, origin), 56);
        assert_eq!(offset_of!(playermove_t, bInDuck), 144);
        assert_eq!(offset_of!(playermove_t, sztexturename), 240);
        assert_eq!(offset_of!(playermove_t, chtexturetype), 496);
        assert_eq!(offset_of!(playermove_t, maxspeed), 500);
        assert_eq!(offset_of!(playermove_t, numphysent), 588);
        assert_eq!(offset_of!(playermove_t, physents), 592);
        assert_eq!(offset_of!(playermove_t, nummoveent), 139_792);
        assert_eq!(offset_of!(playermove_t, moveents), 139_800);
        assert_eq!(offset_of!(playermove_t, numvisent), 154_648);
        assert_eq!(offset_of!(playermove_t, visents), 154_656);
        assert_eq!(offset_of!(playermove_t, cmd), 293_856);
        assert_eq!(offset_of!(playermove_t, numtouch), 293_908);
        assert_eq!(offset_of!(playermove_t, touchindex), 293_912);
        assert_eq!(offset_of!(playermove_t, physinfo), 334_712);
        assert_eq!(offset_of!(playermove_t, movevars), 334_968);
        assert_eq!(offset_of!(playermove_t, player_mins), 334_976);
        assert_eq!(offset_of!(playermove_t, PM_Info_ValueForKey), 335_072);
        assert_eq!(offset_of!(playermove_t, runfuncs), 335_256);
        assert_eq!(offset_of!(playermove_t, PM_PlaySound), 335_264);
        assert_eq!(offset_of!(playermove_t, PM_TraceSurface), 335_312);
    }

    #[test]
    fn constants_match_c() {
        assert_eq!(MAX_PHYSENTS, 600);
        assert_eq!(MAX_MOVEENTS, 64);
        assert_eq!(MAX_CLIP_PLANES, 5);
        assert_eq!(MAX_PHYSINFO_STRING, 256);
        assert_eq!(PM_NORMAL, 0);
        assert_eq!(PM_STUDIO_IGNORE, 1);
        assert_eq!(PM_STUDIO_BOX, 2);
        assert_eq!(PM_GLASS_IGNORE, 4);
        assert_eq!(PM_WORLD_ONLY, 8);
        assert_eq!(PM_CUSTOM_IGNORE, 0x10);
        assert_eq!(PM_TRACELINE_PHYSENTSONLY, 0);
        assert_eq!(PM_TRACELINE_ANYVISIBLE, 1);
    }

    #[test]
    fn qboolean_values_match_c_enum() {
        assert_eq!(qboolean::False as i32, 0);
        assert_eq!(qboolean::True as i32, 1);
        assert_eq!(FALSE, qboolean::False);
        assert_eq!(TRUE, qboolean::True);
        assert_eq!(bool::from(TRUE), true);
        assert_eq!(qboolean::from(false), FALSE);
    }

    #[test]
    fn default_smoke() {
        let pe = physent_t::default();
        assert_eq!(pe.player, 0);
        assert!(pe.model.is_null() && pe.studiomodel.is_null());
        assert_eq!(pe.origin, Vec3::default());
        assert_eq!(pe.controller, [0u8; 4]);

        let tr = pmtrace_t::default();
        assert_eq!(tr.allsolid, FALSE);
        assert_eq!(tr.fraction, 0.0);
        assert_eq!(tr.ent, 0);

        let cmd = usercmd_t::default();
        assert_eq!(cmd.buttons, 0);
        assert_eq!(cmd.viewangles, Vec3 { x: 0.0, y: 0.0, z: 0.0 });

        let mut pm_box: Box<playermove_t> = Box::default();
        assert_eq!(pm_box.server, FALSE);
        assert_eq!(pm_box.numphysent, 0);
        assert!(pm_box.PM_TraceSurface.is_none());
        assert!(pm_box.movevars.is_null());
        pm_box.numphysent = 1;
        pm_box.physents[0].player = 3;
        assert_eq!(pm_box.physents[0].player, 3);
    }

    #[test]
    fn vec3_alias() {
        let v: vec3_t = Vec3 { x: 1.0, y: 2.0, z: 3.0 };
        assert_eq!((v.x, v.y, v.z), (1.0, 2.0, 3.0));
        let pl = pmplane_t {
            normal: v,
            dist: 4.0,
        };
        assert_eq!(pl.normal.z + pl.dist, 7.0);
    }
}
