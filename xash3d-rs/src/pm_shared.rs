//! Player-movement shared structs — TYPED STUBS (wave 1 implements logic).
//!
//! Sources: `xash3d/pm_shared/pm_defs.h` (`physent_t`, `playermove_t`),
//! `xash3d/pm_shared/pm_movevars.h` (`movevars_t`),
//! `xash3d/pm_shared/pm_shared.h` (`PM_Init`/`PM_Move`/`PM_FindTextureType`,
//! `OBS_*`), `xash3d/common/usercmd.h` (`usercmd_t`),
//! `xash3d/common/pmtrace.h` (`pmtrace_t`, `pmplane_t`),
//! `xash3d/pm_shared/pm_info.h` (`MAX_PHYSINFO_STRING`).
//!
//! Structs are `#[repr(C)]` with C field order/names in snake_case and
//! `Default` where feasible. Known skeleton deviations (wave 1 decides):
//! - C `char name[32]` etc. are `[u8; N]` (bytes, not text).
//! - C `struct model_s *` pointers are `*mut c_void` placeholders.
//! - `playermove_t`'s ~30 C callback function pointers (`PM_Particle`,
//!   `Con_Printf`, `Sys_FloatTime`, trace callbacks, ...) are omitted;
//!   wave 1 will design Rust callbacks/closures instead.
//! - `qboolean` fields are `bool` (see `types.rs`), so C layout equality
//!   is not guaranteed at an FFI boundary.
//! - `PlayerMove` is huge (~the C struct, incl. `[Physent; 600]` arrays):
//!   do not put it on the stack, allocate boxed. The smoke tests below
//!   intentionally do not instantiate it.

use crate::mathlib::Vec3;
use crate::types::qboolean;
use std::ffi::c_void;

/// C (`pm_defs.h`): `MAX_PHYSENTS`
pub const MAX_PHYSENTS: usize = 600;
/// C (`pm_defs.h`): `MAX_MOVEENTS`
pub const MAX_MOVEENTS: usize = 64;
/// C (`pm_defs.h`): `MAX_CLIP_PLANES`
pub const MAX_CLIP_PLANES: usize = 5;
/// C (`pm_info.h`): `MAX_PHYSINFO_STRING`
pub const MAX_PHYSINFO_STRING: usize = 256;

/// C (`pm_defs.h`): `PM_NORMAL`
pub const PM_NORMAL: i32 = 0x0000_0000;
/// C: `PM_STUDIO_IGNORE`
pub const PM_STUDIO_IGNORE: i32 = 0x0000_0001;
/// C: `PM_STUDIO_BOX`
pub const PM_STUDIO_BOX: i32 = 0x0000_0002;
/// C: `PM_GLASS_IGNORE`
pub const PM_GLASS_IGNORE: i32 = 0x0000_0004;
/// C: `PM_WORLD_ONLY`
pub const PM_WORLD_ONLY: i32 = 0x0000_0008;
/// C: `PM_CUSTOM_IGNORE`
pub const PM_CUSTOM_IGNORE: i32 = 0x0000_0010;

/// C (`pm_shared.h`): spectator mode `OBS_NONE`
pub const OBS_NONE: i32 = 0;
/// C: `OBS_CHASE_LOCKED`
pub const OBS_CHASE_LOCKED: i32 = 1;
/// C: `OBS_CHASE_FREE`
pub const OBS_CHASE_FREE: i32 = 2;
/// C: `OBS_ROAMING`
pub const OBS_ROAMING: i32 = 3;
/// C: `OBS_IN_EYE`
pub const OBS_IN_EYE: i32 = 4;
/// C: `OBS_MAP_FREE`
pub const OBS_MAP_FREE: i32 = 5;
/// C: `OBS_MAP_CHASE`
pub const OBS_MAP_CHASE: i32 = 6;

/// C (`usercmd.h`): `usercmd_t`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct UserCmd {
    /// C: `short lerp_msec`
    pub lerp_msec: i16,
    /// C: `byte msec`
    pub msec: u8,
    /// C: `vec3_t viewangles`
    pub viewangles: Vec3,
    /// C: `float forwardmove`
    pub forwardmove: f32,
    /// C: `float sidemove`
    pub sidemove: f32,
    /// C: `float upmove`
    pub upmove: f32,
    /// C: `byte lightlevel`
    pub lightlevel: u8,
    /// C: `unsigned short buttons`
    pub buttons: u16,
    /// C: `byte impulse`
    pub impulse: u8,
    /// C: `byte weaponselect`
    pub weaponselect: u8,
    /// C: `int impact_index`
    pub impact_index: i32,
    /// C: `vec3_t impact_position`
    pub impact_position: Vec3,
}

/// C (`pmtrace.h`): `pmplane_t`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PmPlane {
    /// C: `vec3_t normal`
    pub normal: Vec3,
    /// C: `float dist`
    pub dist: f32,
}

/// C (`pmtrace.h`): `pmtrace_t`
#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PmTrace {
    /// C: `qboolean allsolid`
    pub allsolid: qboolean,
    /// C: `qboolean startsolid`
    pub startsolid: qboolean,
    /// C: `qboolean inopen`
    pub inopen: qboolean,
    /// C: `qboolean inwater`
    pub inwater: qboolean,
    /// C: `float fraction`
    pub fraction: f32,
    /// C: `vec3_t endpos`
    pub endpos: Vec3,
    /// C: `pmplane_t plane`
    pub plane: PmPlane,
    /// C: `int ent`
    pub ent: i32,
    /// C: `vec3_t deltavelocity`
    pub deltavelocity: Vec3,
    /// C: `int hitgroup`
    pub hitgroup: i32,
}

/// C (`pm_movevars.h`): `movevars_t`
#[repr(C)]
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MoveVars {
    /// C: `float gravity`
    pub gravity: f32,
    /// C: `float stopspeed`
    pub stopspeed: f32,
    /// C: `float maxspeed`
    pub maxspeed: f32,
    /// C: `float spectatormaxspeed`
    pub spectatormaxspeed: f32,
    /// C: `float accelerate`
    pub accelerate: f32,
    /// C: `float airaccelerate`
    pub airaccelerate: f32,
    /// C: `float wateraccelerate`
    pub wateraccelerate: f32,
    /// C: `float friction`
    pub friction: f32,
    /// C: `float edgefriction`
    pub edgefriction: f32,
    /// C: `float waterfriction`
    pub waterfriction: f32,
    /// C: `float entgravity`
    pub entgravity: f32,
    /// C: `float bounce`
    pub bounce: f32,
    /// C: `float stepsize`
    pub stepsize: f32,
    /// C: `float maxvelocity`
    pub maxvelocity: f32,
    /// C: `float zmax`
    pub zmax: f32,
    /// C: `float waveHeight`
    pub wave_height: f32,
    /// C: `qboolean footsteps`
    pub footsteps: qboolean,
    /// C: `char skyName[32]`
    pub sky_name: [u8; 32],
    /// C: `float rollangle`
    pub rollangle: f32,
    /// C: `float rollspeed`
    pub rollspeed: f32,
    /// C: `float skycolor_r`
    pub skycolor_r: f32,
    /// C: `float skycolor_g`
    pub skycolor_g: f32,
    /// C: `float skycolor_b`
    pub skycolor_b: f32,
    /// C: `float skyvec_x`
    pub skyvec_x: f32,
    /// C: `float skyvec_y`
    pub skyvec_y: f32,
    /// C: `float skyvec_z`
    pub skyvec_z: f32,
    /// C: `int features`
    pub features: i32,
    /// C: `int fog_settings`
    pub fog_settings: i32,
    /// C: `float wateralpha`
    pub wateralpha: f32,
    /// C: `float skydir_x`
    pub skydir_x: f32,
    /// C: `float skydir_y`
    pub skydir_y: f32,
    /// C: `float skydir_z`
    pub skydir_z: f32,
    /// C: `float skyangle`
    pub skyangle: f32,
}

/// C (`pm_defs.h`): `physent_t`
#[repr(C)]
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Physent {
    /// C: `char name[32]`
    pub name: [u8; 32],
    /// C: `int player`
    pub player: i32,
    /// C: `vec3_t origin`
    pub origin: Vec3,
    /// C: `struct model_s *model` (placeholder pointer, see module docs)
    pub model: *mut c_void,
    /// C: `struct model_s *studiomodel` (placeholder pointer)
    pub studio_model: *mut c_void,
    /// C: `vec3_t mins`
    pub mins: Vec3,
    /// C: `vec3_t maxs`
    pub maxs: Vec3,
    /// C: `int info`
    pub info: i32,
    /// C: `vec3_t angles`
    pub angles: Vec3,
    /// C: `int solid`
    pub solid: i32,
    /// C: `int skin`
    pub skin: i32,
    /// C: `int rendermode`
    pub rendermode: i32,
    /// C: `float frame`
    pub frame: f32,
    /// C: `int sequence`
    pub sequence: i32,
    /// C: `byte controller[4]`
    pub controller: [u8; 4],
    /// C: `byte blending[2]`
    pub blending: [u8; 2],
    /// C: `int movetype`
    pub movetype: i32,
    /// C: `int takedamage`
    pub takedamage: i32,
    /// C: `int blooddecal`
    pub blooddecal: i32,
    /// C: `int team`
    pub team: i32,
    /// C: `int classnumber`
    pub classnumber: i32,
    /// C: `int iuser1`
    pub iuser1: i32,
    /// C: `int iuser2`
    pub iuser2: i32,
    /// C: `int iuser3`
    pub iuser3: i32,
    /// C: `int iuser4`
    pub iuser4: i32,
    /// C: `float fuser1`
    pub fuser1: f32,
    /// C: `float fuser2`
    pub fuser2: f32,
    /// C: `float fuser3`
    pub fuser3: f32,
    /// C: `float fuser4`
    pub fuser4: f32,
    /// C: `vec3_t vuser1`
    pub vuser1: Vec3,
    /// C: `vec3_t vuser2`
    pub vuser2: Vec3,
    /// C: `vec3_t vuser3`
    pub vuser3: Vec3,
    /// C: `vec3_t vuser4`
    pub vuser4: Vec3,
}

/// C (`pm_defs.h`): `playermove_t` — data fields only; C callback function
/// pointers are omitted in the skeleton (see module docs).
#[repr(C)]
#[derive(Debug)]
pub struct PlayerMove {
    /// C: `int player_index`
    pub player_index: i32,
    /// C: `qboolean server`
    pub server: qboolean,
    /// C: `qboolean multiplayer`
    pub multiplayer: qboolean,
    /// C: `float time`
    pub time: f32,
    /// C: `float frametime`
    pub frametime: f32,
    /// C: `vec3_t forward, right, up`
    pub forward: Vec3,
    /// C: `vec3_t right`
    pub right: Vec3,
    /// C: `vec3_t up`
    pub up: Vec3,
    /// C: `vec3_t origin`
    pub origin: Vec3,
    /// C: `vec3_t angles`
    pub angles: Vec3,
    /// C: `vec3_t oldangles`
    pub oldangles: Vec3,
    /// C: `vec3_t velocity`
    pub velocity: Vec3,
    /// C: `vec3_t movedir`
    pub movedir: Vec3,
    /// C: `vec3_t basevelocity`
    pub basevelocity: Vec3,
    /// C: `vec3_t view_ofs`
    pub view_ofs: Vec3,
    /// C: `float flDuckTime`
    pub fl_duck_time: f32,
    /// C: `qboolean bInDuck`
    pub b_in_duck: qboolean,
    /// C: `int flTimeStepSound`
    pub fl_time_step_sound: i32,
    /// C: `int iStepLeft`
    pub i_step_left: i32,
    /// C: `float flFallVelocity`
    pub fl_fall_velocity: f32,
    /// C: `vec3_t punchangle`
    pub punchangle: Vec3,
    /// C: `float flSwimTime`
    pub fl_swim_time: f32,
    /// C: `float flNextPrimaryAttack`
    pub fl_next_primary_attack: f32,
    /// C: `int effects`
    pub effects: i32,
    /// C: `int flags`
    pub flags: i32,
    /// C: `int usehull`
    pub usehull: i32,
    /// C: `float gravity`
    pub gravity: f32,
    /// C: `float friction`
    pub friction: f32,
    /// C: `int oldbuttons`
    pub oldbuttons: i32,
    /// C: `float waterjumptime`
    pub waterjumptime: f32,
    /// C: `qboolean dead`
    pub dead: qboolean,
    /// C: `int deadflag`
    pub deadflag: i32,
    /// C: `int spectator`
    pub spectator: i32,
    /// C: `int movetype`
    pub movetype: i32,
    /// C: `int onground`
    pub onground: i32,
    /// C: `int waterlevel`
    pub waterlevel: i32,
    /// C: `int watertype`
    pub watertype: i32,
    /// C: `int oldwaterlevel`
    pub oldwaterlevel: i32,
    /// C: `char sztexturename[256]`
    pub sztexturename: [u8; 256],
    /// C: `char chtexturetype`
    pub chtexturetype: u8,
    /// C: `float maxspeed`
    pub maxspeed: f32,
    /// C: `float clientmaxspeed`
    pub clientmaxspeed: f32,
    /// C: `int iuser1`
    pub iuser1: i32,
    /// C: `int iuser2`
    pub iuser2: i32,
    /// C: `int iuser3`
    pub iuser3: i32,
    /// C: `int iuser4`
    pub iuser4: i32,
    /// C: `float fuser1`
    pub fuser1: f32,
    /// C: `float fuser2`
    pub fuser2: f32,
    /// C: `float fuser3`
    pub fuser3: f32,
    /// C: `float fuser4`
    pub fuser4: f32,
    /// C: `vec3_t vuser1`
    pub vuser1: Vec3,
    /// C: `vec3_t vuser2`
    pub vuser2: Vec3,
    /// C: `vec3_t vuser3`
    pub vuser3: Vec3,
    /// C: `vec3_t vuser4`
    pub vuser4: Vec3,
    /// C: `int numphysent`
    pub numphysent: i32,
    /// C: `physent_t physents[MAX_PHYSENTS]`
    pub physents: [Physent; MAX_PHYSENTS],
    /// C: `int nummoveent`
    pub nummoveent: i32,
    /// C: `physent_t moveents[MAX_MOVEENTS]`
    pub moveents: [Physent; MAX_MOVEENTS],
    /// C: `int numvisent`
    pub numvisent: i32,
    /// C: `physent_t visents[MAX_PHYSENTS]`
    pub visents: [Physent; MAX_PHYSENTS],
    /// C: `usercmd_t cmd`
    pub cmd: UserCmd,
    /// C: `int numtouch`
    pub numtouch: i32,
    /// C: `pmtrace_t touchindex[MAX_PHYSENTS]`
    pub touchindex: [PmTrace; MAX_PHYSENTS],
    /// C: `char physinfo[MAX_PHYSINFO_STRING]`
    pub physinfo: [u8; MAX_PHYSINFO_STRING],
    /// C: `struct movevars_s *movevars`
    pub movevars: *mut MoveVars,
    /// C: `vec3_t player_mins[4]`
    pub player_mins: [Vec3; 4],
    /// C: `vec3_t player_maxs[4]`
    pub player_maxs: [Vec3; 4],
    /// C: `qboolean runfuncs`
    pub runfuncs: qboolean,
}

// Manual Default: std only implements Default for arrays up to length 32,
// but C uses [Physent; 600] / [u8; 256] here.
fn default_physents<const N: usize>() -> [Physent; N] {
    std::array::from_fn(|_| Physent::default())
}

impl Default for PlayerMove {
    fn default() -> PlayerMove {
        PlayerMove {
            player_index: 0,
            server: false,
            multiplayer: false,
            time: 0.0,
            frametime: 0.0,
            forward: Vec3::default(),
            right: Vec3::default(),
            up: Vec3::default(),
            origin: Vec3::default(),
            angles: Vec3::default(),
            oldangles: Vec3::default(),
            velocity: Vec3::default(),
            movedir: Vec3::default(),
            basevelocity: Vec3::default(),
            view_ofs: Vec3::default(),
            fl_duck_time: 0.0,
            b_in_duck: false,
            fl_time_step_sound: 0,
            i_step_left: 0,
            fl_fall_velocity: 0.0,
            punchangle: Vec3::default(),
            fl_swim_time: 0.0,
            fl_next_primary_attack: 0.0,
            effects: 0,
            flags: 0,
            usehull: 0,
            gravity: 0.0,
            friction: 0.0,
            oldbuttons: 0,
            waterjumptime: 0.0,
            dead: false,
            deadflag: 0,
            spectator: 0,
            movetype: 0,
            onground: 0,
            waterlevel: 0,
            watertype: 0,
            oldwaterlevel: 0,
            sztexturename: [0; 256],
            chtexturetype: 0,
            maxspeed: 0.0,
            clientmaxspeed: 0.0,
            iuser1: 0,
            iuser2: 0,
            iuser3: 0,
            iuser4: 0,
            fuser1: 0.0,
            fuser2: 0.0,
            fuser3: 0.0,
            fuser4: 0.0,
            vuser1: Vec3::default(),
            vuser2: Vec3::default(),
            vuser3: Vec3::default(),
            vuser4: Vec3::default(),
            numphysent: 0,
            physents: default_physents(),
            nummoveent: 0,
            moveents: default_physents(),
            numvisent: 0,
            visents: default_physents(),
            cmd: UserCmd::default(),
            numtouch: 0,
            touchindex: std::array::from_fn(|_| PmTrace::default()),
            physinfo: [0; MAX_PHYSINFO_STRING],
            movevars: std::ptr::null_mut(),
            player_mins: [Vec3::default(); 4],
            player_maxs: [Vec3::default(); 4],
            runfuncs: false,
        }
    }
}

/// C: `void PM_Init( struct playermove_s *ppmove )` (pm_shared.h)
pub fn pm_init(_pmove: &mut PlayerMove) {
    todo!()
}

/// C: `void PM_Move( struct playermove_s *ppmove, int server )` (pm_shared.h)
pub fn pm_move(_pmove: &mut PlayerMove, _server: i32) {
    todo!()
}

/// C: `char PM_FindTextureType( char *name )` (pm_shared.h)
pub fn pm_find_texture_type(_name: &[u8]) -> i8 {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movevars_default_smoke() {
        let mv = MoveVars::default();
        assert_eq!(mv.gravity, 0.0);
        assert_eq!(mv.footsteps, false);
        assert_eq!(mv.sky_name, [0; 32]);
        assert!(std::mem::size_of::<MoveVars>() > 0);
    }

    #[test]
    fn usercmd_and_trace_default_smoke() {
        let cmd = UserCmd::default();
        assert_eq!(cmd.buttons, 0);
        assert_eq!(cmd.viewangles, Vec3::default());

        let tr = PmTrace::default();
        assert_eq!(tr.fraction, 0.0);
        assert_eq!(tr.ent, 0);
    }

    #[test]
    fn physent_default_smoke() {
        let pe = Physent::default();
        assert_eq!(pe.player, 0);
        assert_eq!(pe.name, [0; 32]);
        assert!(pe.model.is_null());
    }
}
