//! Port of `xash3d/engine/client/cl_pmove.c` (1382 lines) — client-side
//! player-move glue: physent collection, PMove setup/finish, usercmd
//! splitting/running, prediction-error check and the `pfn*` callbacks
//! handed to the shared (game DLL) playermove code.
//!
//! Pure field copies / math / filters are implemented faithfully (f32).
//! Anything that needs the engine world (hull traces, model hulls, the
//! game-DLL `PlayerMove`/`PostRunCmd`, sound/event playback) goes through
//! the local [`PmoveEngine`] trait whose default impls are neutral
//! no-hit / identity implementations (empty world, no DLL side effects).
//! The big orchestrator `CL_PredictMovement` (which reads `cls`/`cl`/
//! `netchan`/`refdef`/`host` globals in C) is assembled here as
//! [`cl_predict_movement`] over an explicit [`PredictMovementState`]
//! (all former globals as plain fields — no global state), reusing the
//! ported sub-steps [`run_prediction_loop`], [`calc_prediction_t`],
//! [`interpolate_predicted`], [`update_predicted_onground`],
//! [`apply_correction_smoothing`] and [`cl_check_prediction_error`].
//! Engine-side hooks it needs at the C call points (`CL_SetSolidEntities`,
//! `CL_SetSolidPlayers`, `CL_SetIdealPitch`) are default no-op methods
//! on [`PmoveEngine`] for the integrator to override.
//!
//! Every locally-defined mirror of an engine type is tagged
//! `integrator: dedup`.

// ---------------------------------------------------------------- Vec3

/// DEDUP Vec3: canonical `xtypes::Vec3` (`vec3_t`, struct `{x,y,z}`).
/// Local tuple-struct + impls deleted; accesses rewritten to `.x/.y/.z`
/// or canon `Index`. Notes: `null()` -> `Vec3::ZERO` (0 call sites);
/// `lerp_to(frac, end)` -> canon `lerp(end, frac)`;
/// local `a.ma(s, b) = a + s*b` vs canon `x.ma(s, add) = add + x*s` —
/// call sites swapped receiver/add to preserve semantics (see SUMMARY).
pub use xtypes::{vec3_t, Vec3};

// ---------------------------------------------------------------- constants

pub const MAX_PHYSENTS: usize = 600; // pm_defs.h
pub const MAX_MOVEENTS: usize = 64;
pub const MAX_MAP_HULLS: usize = 4;
pub const MAX_PHYSINFO_STRING: usize = 256;
pub const CL_UPDATE_BACKUP: usize = 128; // netchan.h MULTIPLAYER_BACKUP
pub const CL_UPDATE_MASK: i32 = 127; // CL_UPDATE_BACKUP - 1

pub const PM_TRACELINE_PHYSENTSONLY: i32 = 0;
pub const PM_TRACELINE_ANYVISIBLE: i32 = 1;

pub const SOLID_NOT: i32 = 0;
pub const SOLID_TRIGGER: i32 = 1;
pub const SOLID_BBOX: i32 = 2;
pub const SOLID_SLIDEBOX: i32 = 3;
pub const SOLID_BSP: i32 = 4;
pub const SOLID_CUSTOM: i32 = 5;

pub const DAMAGE_NO: i32 = 0;
pub const DAMAGE_YES: i32 = 1;
pub const DAMAGE_AIM: i32 = 2;

pub const MOVETYPE_NONE: i32 = 0;
pub const EF_NODRAW: i32 = 128;

pub const FL_ONGROUND: i32 = 1 << 9;
pub const FL_BASEVELOCITY: i32 = 1 << 22;

pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;
pub const CONTENTS_WATER: i32 = -3;
pub const CONTENTS_SLIME: i32 = -4;
pub const CONTENTS_LAVA: i32 = -5;
pub const CONTENTS_SKY: i32 = -6;
pub const CONTENTS_CURRENT_0: i32 = -9;
pub const CONTENTS_CURRENT_90: i32 = -10;
pub const CONTENTS_CURRENT_180: i32 = -11;
pub const CONTENTS_CURRENT_270: i32 = -12;
pub const CONTENTS_CURRENT_UP: i32 = -13;
pub const CONTENTS_CURRENT_DOWN: i32 = -14;
pub const CONTENTS_TRANSLUCENT: i32 = -15;
pub const CONTENTS_NONE: i32 = CONTENTS_EMPTY;

pub const STUDIO_TRACE_HITBOX: u32 = 0x0200;
pub const MODEL_HAS_ORIGIN: u32 = 1 << 1;
pub const PT_STATIC: i32 = 0;

pub fn bound_f32(min: f32, val: f32, max: f32) -> f32 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}
pub fn bound_f64(min: f64, val: f64, max: f64) -> f64 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

/// `RankForContents` (engine/common/world.c) — contents priority.
pub fn rank_for_contents(contents: i32) -> i32 {
    match contents {
        CONTENTS_EMPTY => 0,
        CONTENTS_WATER => 1,
        CONTENTS_TRANSLUCENT => 2,
        CONTENTS_CURRENT_0 => 3,
        CONTENTS_CURRENT_90 => 4,
        CONTENTS_CURRENT_180 => 5,
        CONTENTS_CURRENT_270 => 6,
        CONTENTS_CURRENT_UP => 7,
        CONTENTS_CURRENT_DOWN => 8,
        CONTENTS_SLIME => 9,
        CONTENTS_LAVA => 10,
        CONTENTS_SKY => 11,
        CONTENTS_SOLID => 12,
        _ => 13,
    }
}

// ---------------------------------------------------------------- local types (integrator: dedup)

/// integrator: dedup — `model_t` fields touched by cl_pmove.c.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelKind {
    #[default]
    Other,
    Brush,
    Studio,
    Sprite,
}

/// integrator: dedup — `model_t` (name/type/flags only).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelInfo {
    pub name: String,
    pub kind: ModelKind,
    pub flags: u32,
}
impl ModelInfo {
    pub fn is_brush(&self) -> bool {
        self.kind == ModelKind::Brush
    }
    pub fn is_studio(&self) -> bool {
        self.kind == ModelKind::Studio
    }
    pub fn has_origin(&self) -> bool {
        self.flags & MODEL_HAS_ORIGIN != 0
    }
}

/// integrator: dedup — `hull_t` handle (firstclipnode + identity).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HullHandle {
    pub firstclipnode: i32,
    pub id: i32,
}

/// integrator: dedup — `struct msurface_s *` opaque handle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MsurfaceHandle {
    pub id: i32,
}

/// integrator: dedup — `pmplane_t`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PmPlane {
    pub normal: Vec3,
    pub dist: f32,
}

/// integrator: dedup — `pmtrace_t`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PmTrace {
    pub allsolid: bool,
    pub startsolid: bool,
    pub inopen: bool,
    pub inwater: bool,
    pub fraction: f32,
    pub endpos: Vec3,
    pub plane: PmPlane,
    pub ent: i32,
    pub deltavelocity: Vec3,
    pub hitgroup: i32,
}

/// integrator: dedup — `trace_t` subset filled by recursive hull check.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TraceResult {
    pub fraction: f32,
    pub endpos: Vec3,
    pub plane_normal: Vec3,
    pub plane_dist: f32,
    pub ent: Option<i32>,
}

/// integrator: dedup — `physent_t` (pm_defs.h).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhysEnt {
    pub name: String,
    pub player: i32,
    pub origin: Vec3,
    pub model: Option<ModelInfo>,
    pub studiomodel: Option<ModelInfo>,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub info: i32,
    pub angles: Vec3,
    pub solid: i32,
    pub skin: i32,
    pub rendermode: i32,
    pub frame: f32,
    pub sequence: i32,
    pub controller: [u8; 4],
    pub blending: [u8; 2],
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
    pub vuser1: Vec3,
    pub vuser2: Vec3,
    pub vuser3: Vec3,
    pub vuser4: Vec3,
}

/// integrator: dedup — `usercmd_t`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UserCmd {
    pub lerp_msec: i16,
    pub msec: u8,
    pub viewangles: Vec3,
    pub forwardmove: f32,
    pub sidemove: f32,
    pub upmove: f32,
    pub lightlevel: u8,
    pub buttons: u16,
    pub impulse: u8,
    pub weaponselect: u8,
    pub impact_index: i32,
    pub impact_position: Vec3,
}

/// integrator: dedup — `entity_state_t` (fields used by cl_pmove.c + network fields).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EntityState {
    pub entity_type: i32,
    pub number: i32,
    pub msg_time: f32,
    pub messagenum: i32,
    pub origin: Vec3,
    pub angles: Vec3,
    pub modelindex: i32,
    pub sequence: i32,
    pub frame: f32,
    pub colormap: i32,
    pub skin: i16,
    pub solid: i16,
    pub effects: i32,
    pub scale: f32,
    pub eflags: u8,
    pub rendermode: i32,
    pub renderamt: i32,
    pub rendercolor: [u8; 3],
    pub renderfx: i32,
    pub movetype: i32,
    pub animtime: f32,
    pub framerate: f32,
    pub body: i32,
    pub controller: [u8; 4],
    pub blending: [u8; 4],
    pub velocity: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub aiment: i32,
    pub owner: i32,
    pub friction: f32,
    pub gravity: f32,
    pub team: i32,
    pub playerclass: i32,
    pub health: i32,
    pub spectator: i32,
    pub weaponmodel: i32,
    pub gaitsequence: i32,
    pub basevelocity: Vec3,
    pub usehull: i32,
    pub oldbuttons: i32,
    pub onground: i32,
    pub istep_left: i32,
    pub fl_fall_velocity: f32,
    pub fov: f32,
    pub weaponanim: i32,
    pub startpos: Vec3,
    pub endpos: Vec3,
    pub impacttime: f32,
    pub starttime: f32,
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: Vec3,
    pub vuser2: Vec3,
    pub vuser3: Vec3,
    pub vuser4: Vec3,
}

/// integrator: dedup — `clientdata_t` (fields used by cl_pmove.c).
#[derive(Clone, Debug, PartialEq)]
pub struct ClientData {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub viewmodel: i32,
    pub punchangle: Vec3,
    pub flags: i32,
    pub waterlevel: i32,
    pub watertype: i32,
    pub view_ofs: Vec3,
    pub health: f32,
    pub b_in_duck: i32,
    pub weapons: i32,
    pub fl_time_step_sound: i32,
    pub fl_duck_time: i32,
    pub fl_swim_time: i32,
    pub waterjumptime: i32,
    pub maxspeed: f32,
    pub fov: f32,
    pub weaponanim: i32,
    pub m_i_id: i32,
    pub ammo_shells: i32,
    pub ammo_nails: i32,
    pub ammo_cells: i32,
    pub ammo_rockets: i32,
    pub m_fl_next_attack: f32,
    pub tfstate: i32,
    pub pushmsec: i32,
    pub deadflag: i32,
    pub physinfo: [u8; MAX_PHYSINFO_STRING],
    pub iuser1: i32,
    pub iuser2: i32,
    pub iuser3: i32,
    pub iuser4: i32,
    pub fuser1: f32,
    pub fuser2: f32,
    pub fuser3: f32,
    pub fuser4: f32,
    pub vuser1: Vec3,
    pub vuser2: Vec3,
    pub vuser3: Vec3,
    pub vuser4: Vec3,
}
impl Default for ClientData {
    fn default() -> Self {
        ClientData {
            origin: Vec3::ZERO,
            velocity: Vec3::ZERO,
            viewmodel: 0,
            punchangle: Vec3::ZERO,
            flags: 0,
            waterlevel: 0,
            watertype: 0,
            view_ofs: Vec3::ZERO,
            health: 0.0,
            b_in_duck: 0,
            weapons: 0,
            fl_time_step_sound: 0,
            fl_duck_time: 0,
            fl_swim_time: 0,
            waterjumptime: 0,
            maxspeed: 0.0,
            fov: 0.0,
            weaponanim: 0,
            m_i_id: 0,
            ammo_shells: 0,
            ammo_nails: 0,
            ammo_cells: 0,
            ammo_rockets: 0,
            m_fl_next_attack: 0.0,
            tfstate: 0,
            pushmsec: 0,
            deadflag: 0,
            physinfo: [0; MAX_PHYSINFO_STRING],
            iuser1: 0,
            iuser2: 0,
            iuser3: 0,
            iuser4: 0,
            fuser1: 0.0,
            fuser2: 0.0,
            fuser3: 0.0,
            fuser4: 0.0,
            vuser1: Vec3::ZERO,
            vuser2: Vec3::ZERO,
            vuser3: Vec3::ZERO,
            vuser4: Vec3::ZERO,
        }
    }
}

/// integrator: dedup — `weapon_data_t` opaque placeholder (64 per local_state).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeaponData {
    pub id: i32,
}

/// integrator: dedup — `local_state_t`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocalState {
    pub playerstate: EntityState,
    pub client: ClientData,
    pub weapondata: Vec<WeaponData>,
}

/// integrator: dedup — `movevars_t` subset (`maxspeed`/`maxvelocity` in this file).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveVars {
    pub maxspeed: f32,
    pub maxvelocity: f32,
}

/// integrator: dedup — `cl_entity_t` fields touched here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClEntity {
    pub curstate: EntityState,
    pub prevstate: EntityState,
    pub player: bool,
    /// Index into the client entities array (`ent - clgame.entities`).
    pub index: i32,
}

/// integrator: dedup — `runcmd_t` subset used by the prediction loop.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RunCmd {
    pub cmd: UserCmd,
    pub processedfuncs: bool,
    pub senttime: f64,
}

/// integrator: dedup — `cl_predicted_data_t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PredictedState {
    pub origin: Vec3,
    pub viewofs: Vec3,
    pub velocity: Vec3,
    pub punchangle: Vec3,
    pub origins: [Vec3; CL_UPDATE_BACKUP],
    pub error: Vec3,
    pub lastorigin: Vec3,
    pub correction_time: f64,
    pub viewmodel: i32,
    pub onground: i32,
    pub waterlevel: i32,
    pub usehull: i32,
    pub moving: i32,
    pub lastground: i32,
}
impl Default for PredictedState {
    fn default() -> Self {
        PredictedState {
            origin: Vec3::ZERO,
            viewofs: Vec3::ZERO,
            velocity: Vec3::ZERO,
            punchangle: Vec3::ZERO,
            origins: [Vec3::ZERO; CL_UPDATE_BACKUP],
            error: Vec3::ZERO,
            lastorigin: Vec3::ZERO,
            correction_time: 0.0,
            viewmodel: 0,
            onground: 0,
            waterlevel: 0,
            usehull: 0,
            moving: 0,
            lastground: 0,
        }
    }
}

/// integrator: dedup — `particle_t` subset written by `pfnParticle`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Particle {
    pub org: Vec3,
    pub vel: Vec3,
    pub color: i16,
    pub packed_color: i16,
    pub die: f32,
    pub ptype: i32,
}

/// integrator: dedup — `playermove_t` (pm_defs.h). Entity lists are `Vec`s;
/// `numphysent`/`numvisent`/`nummoveent`/`numtouch` in C are their lengths.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerMove {
    pub player_index: i32,
    pub server: bool,
    pub multiplayer: bool,
    pub time: f32,
    pub frametime: f32,
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub origin: Vec3,
    pub angles: Vec3,
    pub oldangles: Vec3,
    pub velocity: Vec3,
    pub movedir: Vec3,
    pub basevelocity: Vec3,
    pub view_ofs: Vec3,
    pub fl_duck_time: f32,
    pub b_in_duck: bool,
    pub fl_time_step_sound: i32,
    pub istep_left: i32,
    pub fl_fall_velocity: f32,
    pub punchangle: Vec3,
    pub fl_swim_time: f32,
    pub fl_next_primary_attack: f32,
    pub effects: i32,
    pub flags: i32,
    pub usehull: i32,
    pub gravity: f32,
    pub friction: f32,
    pub oldbuttons: i32,
    pub waterjumptime: f32,
    pub dead: bool,
    pub deadflag: i32,
    pub spectator: i32,
    pub movetype: i32,
    pub onground: i32,
    pub waterlevel: i32,
    pub watertype: i32,
    pub oldwaterlevel: i32,
    pub sztexturename: [u8; 256],
    pub chtexturetype: u8,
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
    pub vuser1: Vec3,
    pub vuser2: Vec3,
    pub vuser3: Vec3,
    pub vuser4: Vec3,
    pub physents: Vec<PhysEnt>,
    pub moveents: Vec<PhysEnt>,
    pub visents: Vec<PhysEnt>,
    pub cmd: UserCmd,
    pub touchindex: Vec<PmTrace>,
    pub physinfo: [u8; MAX_PHYSINFO_STRING],
    pub movevars: Option<MoveVars>,
    pub player_mins: [Vec3; 4],
    pub player_maxs: [Vec3; 4],
    pub runfuncs: bool,
}
impl Default for PlayerMove {
    fn default() -> Self {
        PlayerMove {
            player_index: 0,
            server: false,
            multiplayer: false,
            time: 0.0,
            frametime: 0.0,
            forward: Vec3::ZERO,
            right: Vec3::ZERO,
            up: Vec3::ZERO,
            origin: Vec3::ZERO,
            angles: Vec3::ZERO,
            oldangles: Vec3::ZERO,
            velocity: Vec3::ZERO,
            movedir: Vec3::ZERO,
            basevelocity: Vec3::ZERO,
            view_ofs: Vec3::ZERO,
            fl_duck_time: 0.0,
            b_in_duck: false,
            fl_time_step_sound: 0,
            istep_left: 0,
            fl_fall_velocity: 0.0,
            punchangle: Vec3::ZERO,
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
            vuser1: Vec3::ZERO,
            vuser2: Vec3::ZERO,
            vuser3: Vec3::ZERO,
            vuser4: Vec3::ZERO,
            physents: Vec::new(),
            moveents: Vec::new(),
            visents: Vec::new(),
            cmd: UserCmd::default(),
            touchindex: Vec::new(),
            physinfo: [0; MAX_PHYSINFO_STRING],
            movevars: None,
            player_mins: [Vec3::ZERO; 4],
            player_maxs: [Vec3::ZERO; 4],
            runfuncs: false,
        }
    }
}
impl PlayerMove {
    pub fn num_physent(&self) -> i32 {
        self.physents.len() as i32
    }
    pub fn num_visent(&self) -> i32 {
        self.visents.len() as i32
    }
    pub fn num_moveent(&self) -> i32 {
        self.moveents.len() as i32
    }
    pub fn num_touch(&self) -> i32 {
        self.touchindex.len() as i32
    }
}

/// Glue params of `CL_SetupPMove` read from engine globals in C
/// (`cl.maxclients`, `clgame.movevars.maxspeed`).
/// integrator: dedup — local glue, not an engine struct.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SetupParams {
    pub maxclients: i32,
    pub maxspeed: f32,
}

// ---------------------------------------------------------------- matrix helpers (matrixlib.c, pure)

/// integrator: dedup — `matrix4x4`.
/// DEDUP wave1E: kept-local — вложенный `[[f32; 4]; 4]` (индексация по строкам
/// в matrix-хелперах) против плоского канонического `matrix4x4 = [f32; 16]`.
/// DEDUP wave1F: перепроверено — kept-local по той же причине.
/// DEDUP Vec3: kept-local — canon is flat `matrix4x4 = [f32; 16]`, this
/// nested `[[f32; 4]; 4]` row indexing stays (see SUMMARY).
pub type Mat4 = [[f32; 4]; 4];

const PITCH: usize = 0;
const YAW: usize = 1;
const ROLL: usize = 2;

/// `Matrix4x4_CreateFromEntity` with scale=1 (all call sites in this file).
pub fn matrix_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    let deg = std::f32::consts::TAU / 360.0f32; // M_PI2 / 360
    if angles[ROLL] != 0.0 {
        let (sy, cy) = (angles[YAW] * deg).sin_cos();
        let (sp, cp) = (angles[PITCH] * deg).sin_cos();
        let (sr, cr) = (angles[ROLL] * deg).sin_cos();
        out[0] = [
            (cp * cy) * scale,
            (sr * sp * cy + cr * -sy) * scale,
            (cr * sp * cy + -sr * -sy) * scale,
            origin.x,
        ];
        out[1] = [
            (cp * sy) * scale,
            (sr * sp * sy + cr * cy) * scale,
            (cr * sp * sy + -sr * cy) * scale,
            origin.y,
        ];
        out[2] = [
            (-sp) * scale,
            (sr * cp) * scale,
            (cr * cp) * scale,
            origin.z,
        ];
    } else if angles[PITCH] != 0.0 {
        let (sy, cy) = (angles[YAW] * deg).sin_cos();
        let (sp, cp) = (angles[PITCH] * deg).sin_cos();
        out[0] = [
            (cp * cy) * scale,
            (-sy) * scale,
            (sp * cy) * scale,
            origin.x,
        ];
        out[1] = [(cp * sy) * scale, cy * scale, (sp * sy) * scale, origin.y];
        out[2] = [(-sp) * scale, 0.0, cp * scale, origin.z];
    } else if angles[YAW] != 0.0 {
        let (sy, cy) = (angles[YAW] * deg).sin_cos();
        out[0] = [cy * scale, (-sy) * scale, 0.0, origin.x];
        out[1] = [sy * scale, cy * scale, 0.0, origin.y];
        out[2] = [0.0, 0.0, scale, origin.z];
    } else {
        out[0] = [scale, 0.0, 0.0, origin.x];
        out[1] = [0.0, scale, 0.0, origin.y];
        out[2] = [0.0, 0.0, scale, origin.z];
    }
    out[3] = [0.0, 0.0, 0.0, 1.0];
    out
}

/// `Matrix4x4_VectorITransform`.
pub fn matrix_vector_i_transform(m: &Mat4, v: Vec3) -> Vec3 {
    let dir = [v.x - m[0][3], v.y - m[1][3], v.z - m[2][3]];
    Vec3::new(
        dir[0] * m[0][0] + dir[1] * m[1][0] + dir[2] * m[2][0],
        dir[0] * m[0][1] + dir[1] * m[1][1] + dir[2] * m[2][1],
        dir[0] * m[0][2] + dir[1] * m[1][2] + dir[2] * m[2][2],
    )
}

/// `Matrix4x4_TransformPositivePlane`.
pub fn matrix_transform_positive_plane(m: &Mat4, normal: Vec3, d: f32) -> (Vec3, f32) {
    let scale = (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]).sqrt();
    let iscale = 1.0f32 / scale;
    let out = Vec3::new(
        (normal.x * m[0][0] + normal.y * m[0][1] + normal.z * m[0][2]) * iscale,
        (normal.x * m[1][0] + normal.y * m[1][1] + normal.z * m[1][2]) * iscale,
        (normal.x * m[2][0] + normal.y * m[2][1] + normal.z * m[2][2]) * iscale,
    );
    (
        out,
        d * scale + (out.x * m[0][3] + out.y * m[1][3] + out.z * m[2][3]),
    )
}

// ---------------------------------------------------------------- engine trait

/// Callbacks the C file wires into `playermove_t` / calls on `clgame` /
/// engine world routines (`PM_PlayerTraceExt`, `PM_TestPlayerPosition`,
/// `SV_RecursiveHullCheck`, game-DLL `pfnPlayerMove`, ...).
/// integrator: dedup — implement over the real engine. Defaults are
/// neutral no-hit / identity implementations matching the C callers in
/// this file, so a bare implementor gets a coherent empty world (no
/// geometry, no sound/event/DLL side effects) instead of trapping;
/// real engine/DLL behaviour is plugged in by overriding them.
pub trait PmoveEngine {
    /// No-hit clip: not allsolid/startsolid, fraction 1 at `end`
    /// (all other trace fields left as the caller preset them, as in
    /// the no-DLL branch of `CL_ClipPMoveToEntity`).
    fn clip_move_to_entity(
        &self,
        _pe: &PhysEnt,
        _start: Vec3,
        _mins: Vec3,
        _maxs: Vec3,
        end: Vec3,
        tr: &mut PmTrace,
    ) {
        tr.allsolid = false;
        tr.startsolid = false;
        tr.fraction = 1.0;
        tr.endpos = end;
    }
    /// C `trace_total` init in `PM_PlayerTraceExt`: fraction 1,
    /// endpos = end, ent = -1, everything else zeroed.
    fn player_trace_ext(
        &self,
        _pmove: &PlayerMove,
        _start: Vec3,
        end: Vec3,
        _flags: i32,
        _ents: &[PhysEnt],
        _ignore_pe: i32,
        _filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        PmTrace {
            fraction: 1.0,
            endpos: end,
            ent: -1,
            ..Default::default()
        }
    }
    /// C writes the (no-hit) trace to `*ptrace` and returns -1
    /// ("didn't hit anything") when no physent contains `pos`.
    fn test_player_position(
        &self,
        _pmove: &PlayerMove,
        pos: Vec3,
        ptrace: &mut PmTrace,
        _filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> i32 {
        *ptrace = PmTrace {
            fraction: 1.0,
            endpos: pos,
            ent: -1,
            ..Default::default()
        };
        -1
    }
    /// C returns `CONTENTS_NONE` for a missing hull; `CONTENTS_NONE`
    /// is `CONTENTS_EMPTY` here, which the moveent callers treat as
    /// "not inside" and skip.
    fn hull_point_contents(&self, _hull: &HullHandle, _num: i32, _p: Vec3) -> i32 {
        CONTENTS_EMPTY
    }
    /// Default hull with identity offset: callers transform test
    /// points by `p - offset`, so a zero offset leaves them unchanged.
    fn hull_for_bsp(&self, _pe: &PhysEnt, _pmove: &PlayerMove) -> (HullHandle, Vec3) {
        (HullHandle::default(), Vec3::ZERO)
    }
    /// World contents: `PM_HullPointContents(&cl.worldmodel->hulls[0], 0, p)`;
    /// an empty world reports `CONTENTS_EMPTY` everywhere.
    fn world_point_contents(&self, _p: Vec3) -> i32 {
        CONTENTS_EMPTY
    }
    /// No-hit hull check: fraction 1 at `end` (plane/ent left untouched;
    /// `pfn_trace_model` recomputes endpos from the fraction anyway).
    fn recursive_hull_check(
        &self,
        _hull: &HullHandle,
        _num: i32,
        _plane_node: i32,
        _plane_side: i32,
        _start: Vec3,
        end: Vec3,
        trace: &mut TraceResult,
    ) {
        trace.fraction = 1.0;
        trace.endpos = end;
    }
    /// C returns NULL when there is no brush surface to name.
    fn trace_texture(&self, _pe: &PhysEnt, _vstart: Vec3, _vend: Vec3) -> Option<String> {
        None
    }
    /// C returns NULL when there is no brush surface.
    fn trace_surface(&self, _pe: &PhysEnt, _vstart: Vec3, _vend: Vec3) -> Option<MsurfaceHandle> {
        None
    }
    /// Silent: no audio backend wired.
    fn play_sound(
        &self,
        _pmove: &PlayerMove,
        _channel: i32,
        _sample: &str,
        _volume: f32,
        _attenuation: f32,
        _flags: i32,
        _pitch: i32,
    ) {
    }
    /// No event backend wired.
    fn playback_event_full(
        &self,
        _flags: i32,
        _clientindex: i32,
        _ent: &ClEntity,
        _eventindex: u16,
        _delay: f32,
        _origin: Vec3,
        _angles: Vec3,
        _fparam1: f32,
        _fparam2: f32,
        _iparam1: i32,
        _iparam2: i32,
        _bparam1: i32,
        _bparam2: i32,
    ) {
    }
    /// Game DLL `pfnPlayerMove`: identity — `pmove` is left exactly as
    /// `cl_setup_pmove` filled it, so `cl_finish_pmove` yields the
    /// pre-move state.
    fn player_move(&self, _pmove: &mut PlayerMove, _server: bool) {}
    /// Game DLL `pfnPostRunCmd`: identity — callers pre-seed `*to`
    /// (finish result / copy of `from`), left untouched here.
    fn post_run_cmd(
        &self,
        _from: &LocalState,
        _to: &mut LocalState,
        _cmd: &UserCmd,
        _runfuncs: bool,
        _time: f64,
        _random_seed: u32,
    ) {
    }
    /// Game DLL `pfnPlayerMoveInit`: no state to initialise.
    fn player_move_init(&self, _pmove: &mut PlayerMove) {}
    /// `CL_SetSolidEntities()` call point of `CL_PredictMovement`:
    /// integrator wraps [`cl_set_solid_entities`] with its entity data.
    fn set_solid_entities(&self, _pmove: &mut PlayerMove) {}
    /// `CL_SetSolidPlayers(cl.playernum)` call point: integrator wraps
    /// [`cl_set_solid_players`] with its entity/state data.
    fn set_solid_players(&self, _pmove: &mut PlayerMove, _playernum: i32) {}
    /// `CL_SetIdealPitch()` call point at the end of the predicted
    /// branch: no client view state in this port, no-op default.
    fn set_ideal_pitch(&self) {}
    /// `Pmove_Init()` (shared pmove init, unported module): no-op default.
    fn pmove_init(&self, _pmove: &mut PlayerMove) {}
    /// `Mod_SetupHulls(player_mins, player_maxs)`: no-op default.
    fn setup_hulls(&self, _mins: &mut [Vec3; 4], _maxs: &mut [Vec3; 4]) {}
    /// `pfnGetHullBounds(i, mins, maxs)`: `Some` = DLL returned true.
    fn get_hull_bounds(&self, _i: i32) -> Option<(Vec3, Vec3)> {
        None
    }
}

// ---------------------------------------------------------------- CL_ClearPhysEnts / Push / Pop

/// `CL_ClearPhysEnts`.
pub fn cl_clear_phys_ents(pmove: &mut PlayerMove) {
    pmove.touchindex.clear();
    pmove.visents.clear();
    pmove.moveents.clear();
    pmove.physents.clear();
}

/// State of `CL_PushPMStates`/`CL_PopPMStates` (`clgame.pushed` etc.).
/// integrator: dedup — slice of `clgame_t` fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PmovePushState {
    pub pushed: bool,
    pub old_phys_count: usize,
    pub old_vis_count: usize,
}
impl PmovePushState {
    /// `CL_PushPMStates`; returns false when it only warned (already pushed).
    pub fn push(&mut self, pmove: &PlayerMove) -> bool {
        if self.pushed {
            return false; // MsgDev(D_WARN, "CL_PushPMStates called with pushed stack\n")
        }
        self.old_phys_count = pmove.physents.len();
        self.old_vis_count = pmove.visents.len();
        self.pushed = true;
        true
    }
    /// `CL_PopPMStates`; returns false when it only warned (not pushed).
    /// Vec truncation stands in for restoring the C counts.
    pub fn pop(&mut self, pmove: &mut PlayerMove) -> bool {
        if !self.pushed {
            return false; // MsgDev(D_WARN, "CL_PopPMStates called without stack\n")
        }
        pmove.physents.truncate(self.old_phys_count);
        pmove.visents.truncate(self.old_vis_count);
        self.pushed = false;
        true
    }
}

/// `CL_PushPMStates` free-function form over a push-state.
pub fn cl_push_pm_states(state: &mut PmovePushState, pmove: &PlayerMove) -> bool {
    state.push(pmove)
}
/// `CL_PopPMStates` free-function form over a push-state.
pub fn cl_pop_pm_states(state: &mut PmovePushState, pmove: &mut PlayerMove) -> bool {
    state.pop(pmove)
}

/// `CL_SetUpPlayerPrediction`: entire body is `#if 0` in C — faithful no-op.
pub fn cl_set_up_player_prediction(_dopred: i32, _include_local: i32) {}

// ---------------------------------------------------------------- clip / copy / add-links

/// `CL_ClipPMoveToEntity`: DLL callback if present, else `allsolid=false`.
pub fn cl_clip_pmove_to_entity(
    engine: Option<&dyn PmoveEngine>,
    pe: &PhysEnt,
    start: Vec3,
    mins: Vec3,
    maxs: Vec3,
    end: Vec3,
    tr: &mut PmTrace,
) {
    match engine {
        Some(e) => e.clip_move_to_entity(pe, start, mins, maxs, end, tr),
        None => tr.allsolid = false,
    }
}

fn trunc_name(name: &str) -> String {
    // Q_strncpy(dst, src, 32): at most 31 chars + NUL.
    name.chars().take(31).collect()
}

/// `CL_CopyEntityToPhysEnt` (`mod` already resolved via `Mod_Handle`).
/// `None` result == C `false` (no model).
pub fn cl_copy_entity_to_phys_ent(ent: &ClEntity, model: Option<&ModelInfo>) -> Option<PhysEnt> {
    let model = model?;
    let cs = &ent.curstate;
    let mut pe = PhysEnt::default();
    pe.player = 0;
    if ent.player {
        pe.name = "player".to_string();
        pe.player = ent.index;
    } else {
        pe.name = trunc_name(&model.name);
    }
    pe.model = None;
    pe.studiomodel = None;
    match cs.solid as i32 {
        SOLID_NOT | SOLID_BSP => {
            pe.model = Some(model.clone());
            pe.mins = Vec3::ZERO;
            pe.maxs = Vec3::ZERO;
        }
        SOLID_BBOX => {
            if pe.player == 0 && model.is_studio() && model.flags & STUDIO_TRACE_HITBOX != 0 {
                pe.studiomodel = Some(model.clone());
            }
            pe.mins = cs.mins;
            pe.maxs = cs.maxs;
        }
        SOLID_CUSTOM => {
            pe.model = if model.is_brush() {
                Some(model.clone())
            } else {
                None
            };
            pe.studiomodel = if model.is_studio() {
                Some(model.clone())
            } else {
                None
            };
            pe.mins = cs.mins;
            pe.maxs = cs.maxs;
        }
        _ => {
            pe.studiomodel = if model.is_studio() {
                Some(model.clone())
            } else {
                None
            };
            pe.mins = cs.mins;
            pe.maxs = cs.maxs;
        }
    }
    pe.info = ent.index;
    pe.origin = cs.origin;
    pe.angles = cs.angles;
    pe.solid = cs.solid as i32;
    pe.rendermode = cs.rendermode;
    pe.skin = cs.skin as i32;
    pe.frame = cs.frame;
    pe.sequence = cs.sequence;
    pe.controller = cs.controller;
    pe.blending = [cs.blending[0], cs.blending[1]];
    pe.movetype = cs.movetype;
    pe.takedamage = if pe.player != 0 {
        DAMAGE_AIM
    } else {
        DAMAGE_YES
    };
    pe.team = cs.team;
    pe.classnumber = cs.playerclass;
    pe.blooddecal = 0;
    pe.iuser1 = cs.iuser1;
    pe.iuser2 = cs.iuser2;
    pe.iuser3 = cs.iuser3;
    pe.iuser4 = cs.iuser4;
    pe.fuser1 = cs.fuser1;
    pe.fuser2 = cs.fuser2;
    pe.fuser3 = cs.fuser3;
    pe.fuser4 = cs.fuser4;
    pe.vuser1 = cs.vuser1;
    pe.vuser2 = cs.vuser2;
    pe.vuser3 = cs.vuser3;
    pe.vuser4 = cs.vuser4;
    Some(pe)
}

/// Whether `CL_AddLinksToPmove` admits this entity (minus capacity checks).
/// Pure filter half of the loop, factored for tests.
pub fn add_links_admits(ent: &ClEntity, playernum: i32) -> bool {
    if ent.index == 0 {
        return false; // world
    }
    let cs = &ent.curstate;
    if cs.solid as i32 == SOLID_TRIGGER {
        return false;
    }
    if cs.owner > 0 && playernum == cs.owner - 1 {
        return false;
    }
    if ent.player {
        return false; // players added later
    }
    if cs.mins.is_null() && cs.maxs.is_null() {
        return false; // zeroed hull
    }
    if cs.solid as i32 == SOLID_NOT && (cs.skin as i32 == CONTENTS_NONE || cs.modelindex == 0) {
        return false;
    }
    true
}

/// `CL_AddLinksToPmove`. `entity_numbers` are the packet entity numbers in
/// frame order; `get_entity`/`model_of` stand in for `CL_GetEntityByIndex`
/// and `Mod_Handle`.
pub fn cl_add_links_to_pmove<F>(
    pmove: &mut PlayerMove,
    entity_numbers: &[i32],
    get_entity: &dyn Fn(i32) -> Option<ClEntity>,
    model_of: F,
    playernum: i32,
    maxclients: i32,
) where
    F: Fn(&ClEntity) -> Option<ModelInfo>,
{
    for &idx in entity_numbers {
        let Some(check) = get_entity(idx) else {
            continue;
        };
        if !add_links_admits(&check, playernum) {
            continue;
        }
        let solid = check.curstate.solid as i32;
        if pmove.visents.len() < MAX_PHYSENTS {
            if let Some(pe) = cl_copy_entity_to_phys_ent(&check, model_of(&check).as_ref()) {
                pmove.visents.push(pe);
            }
        }
        if solid == SOLID_BSP
            || solid == SOLID_BBOX
            || solid == SOLID_SLIDEBOX
            || solid == SOLID_CUSTOM
        {
            if (pmove.physents.len() as i32) < (MAX_PHYSENTS as i32 - maxclients) {
                if let Some(pe) = cl_copy_entity_to_phys_ent(&check, model_of(&check).as_ref()) {
                    pmove.physents.push(pe);
                }
            }
        } else if solid == SOLID_NOT && check.curstate.skin as i32 != CONTENTS_NONE {
            if pmove.moveents.len() < MAX_MOVEENTS {
                if let Some(pe) = cl_copy_entity_to_phys_ent(&check, model_of(&check).as_ref()) {
                    pmove.moveents.push(pe);
                }
            }
        }
    }
}

/// `CL_SetSolidPlayers`. `get_entity(j+1)` / `playerstate(j)` stand in for
/// `CL_GetEntityByIndex` / `cl.frames[...].playerstate[j]`.
/// Safety deviation: C writes `physents[numphysent]` unchecked (callers
/// reserve `maxclients` slots via `CL_AddLinksToPmove`); we skip when full.
pub fn cl_set_solid_players<F, G>(
    pmove: &mut PlayerMove,
    playernum: i32,
    solid_players_enabled: bool,
    maxclients: i32,
    parsecount: i32,
    get_entity: &dyn Fn(i32) -> Option<ClEntity>,
    playerstate: G,
    model_of: F,
) where
    F: Fn(&ClEntity) -> Option<ModelInfo>,
    G: Fn(i32) -> EntityState,
{
    if !solid_players_enabled {
        return;
    }
    for j in 0..maxclients {
        if j == playernum {
            continue;
        }
        let Some(ent) = get_entity(j + 1) else {
            continue;
        };
        if !ent.player {
            continue;
        }
        let state = playerstate(j);
        if ent.curstate.messagenum != parsecount {
            continue;
        }
        if ent.curstate.movetype == MOVETYPE_NONE {
            continue;
        }
        if state.effects & EF_NODRAW != 0 {
            continue;
        }
        if state.solid == 0 {
            continue;
        }
        if pmove.physents.len() >= MAX_PHYSENTS {
            continue;
        }
        if let Some(pe) = cl_copy_entity_to_phys_ent(&ent, model_of(&ent).as_ref()) {
            pmove.physents.push(pe);
        }
    }
}

// ---------------------------------------------------------------- true-point-contents / water

/// Test point for a moveent in `CL_TruePointContents`/`CL_WaterEntity`:
/// `p - offset`, or inverse matrix transform for origin-bearing rotated models.
fn moveent_test_point(engine: &dyn PmoveEngine, pe: &PhysEnt, offset: Vec3, p: Vec3) -> Vec3 {
    let rotated =
        pe.model.as_ref().map(|m| m.has_origin()).unwrap_or(false) && !pe.angles.is_null();
    if rotated {
        let m = matrix_from_entity(pe.angles, offset, 1.0);
        matrix_vector_i_transform(&m, p)
    } else {
        let _ = engine;
        p - offset
    }
}

/// `CL_TruePointContents`.
pub fn cl_true_point_contents(engine: &dyn PmoveEngine, pmove: &mut PlayerMove, p: Vec3) -> i32 {
    let oldhull = pmove.usehull;
    let mut contents = engine.world_point_contents(p);
    for i in 0..pmove.moveents.len() {
        let pe = pmove.moveents[i].clone();
        if pe.solid != SOLID_NOT {
            continue;
        }
        let Some(model) = pe.model.clone() else {
            continue;
        };
        if !model.is_brush() {
            continue;
        }
        pmove.usehull = 2;
        let (hull, offset) = engine.hull_for_bsp(&pe, pmove);
        pmove.usehull = oldhull;
        let test = moveent_test_point(engine, &pe, offset, p);
        if engine.hull_point_contents(&hull, hull.firstclipnode, test) == CONTENTS_EMPTY {
            continue;
        }
        if rank_for_contents(pe.skin) > rank_for_contents(contents) {
            contents = pe.skin;
        }
    }
    contents
}

/// `pfnTruePointContents`.
pub fn pfn_true_point_contents(engine: &dyn PmoveEngine, pmove: &mut PlayerMove, p: Vec3) -> i32 {
    cl_true_point_contents(engine, pmove, p)
}

/// `pfnPointContents`: current-contents normalized to CONTENTS_WATER,
/// raw value optionally written to `*truecontents`.
pub fn pfn_point_contents(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    p: Vec3,
    truecontents: Option<&mut i32>,
) -> i32 {
    let mut cont = cl_true_point_contents(engine, pmove, p);
    let truecont = cont;
    if let Some(t) = truecontents {
        *t = truecont;
    }
    if cont <= CONTENTS_CURRENT_0 && cont >= CONTENTS_CURRENT_DOWN {
        cont = CONTENTS_WATER;
    }
    cont
}

/// `CL_WaterEntity`: `pe.info` of first matching moveent brush, else -1.
pub fn cl_water_entity(engine: &dyn PmoveEngine, pmove: &mut PlayerMove, pos: Option<Vec3>) -> i32 {
    let Some(p) = pos else { return -1 };
    let oldhull = pmove.usehull;
    for i in 0..pmove.moveents.len() {
        let pe = pmove.moveents[i].clone();
        if pe.solid != SOLID_NOT {
            continue;
        }
        let Some(model) = pe.model.clone() else {
            continue;
        };
        if !model.is_brush() {
            continue;
        }
        pmove.usehull = 2;
        let (hull, offset) = engine.hull_for_bsp(&pe, pmove);
        pmove.usehull = oldhull;
        let test = moveent_test_point(engine, &pe, offset, p);
        if engine.hull_point_contents(&hull, hull.firstclipnode, test) == CONTENTS_EMPTY {
            continue;
        }
        return pe.info;
    }
    -1
}

/// `CL_GetWaterEntity`: entity for `CL_WaterEntity`, `None` for world/none.
pub fn cl_get_water_entity<'a>(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    pos: Vec3,
    entities: &'a [ClEntity],
) -> Option<&'a ClEntity> {
    let entnum = cl_water_entity(engine, pmove, Some(pos));
    if entnum <= 0 {
        return None;
    }
    entities.get(entnum as usize)
}

// ---------------------------------------------------------------- traced wrappers (pfn*)

/// `CL_TraceLine`: point-hull (usehull=2) trace over physents, hull restored.
pub fn cl_trace_line(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    start: Vec3,
    end: Vec3,
    flags: i32,
) -> PmTrace {
    let old_usehull = pmove.usehull;
    pmove.usehull = 2;
    let tr = engine.player_trace_ext(pmove, start, end, flags, &pmove.physents.clone(), -1, None);
    pmove.usehull = old_usehull;
    tr
}

/// `pfnTestPlayerPosition`.
pub fn pfn_test_player_position(
    engine: &dyn PmoveEngine,
    pmove: &PlayerMove,
    pos: Vec3,
    ptrace: &mut PmTrace,
) -> i32 {
    engine.test_player_position(pmove, pos, ptrace, None)
}

/// `pfnTestPlayerPositionEx`.
pub fn pfn_test_player_position_ex(
    engine: &dyn PmoveEngine,
    pmove: &PlayerMove,
    pos: Vec3,
    ptrace: &mut PmTrace,
    filter: Option<&dyn Fn(&PhysEnt) -> bool>,
) -> i32 {
    engine.test_player_position(pmove, pos, ptrace, filter)
}

/// `pfnPlayerTrace` (over physents).
pub fn pfn_player_trace(
    engine: &dyn PmoveEngine,
    pmove: &PlayerMove,
    start: Vec3,
    end: Vec3,
    trace_flags: i32,
    ignore_pe: i32,
) -> PmTrace {
    engine.player_trace_ext(
        pmove,
        start,
        end,
        trace_flags,
        &pmove.physents,
        ignore_pe,
        None,
    )
}

/// `pfnPlayerTraceEx` (over physents, with ignore filter).
pub fn pfn_player_trace_ex(
    engine: &dyn PmoveEngine,
    pmove: &PlayerMove,
    start: Vec3,
    end: Vec3,
    trace_flags: i32,
    filter: Option<&dyn Fn(&PhysEnt) -> bool>,
) -> PmTrace {
    engine.player_trace_ext(pmove, start, end, trace_flags, &pmove.physents, -1, filter)
}

/// `pfnTraceLine`: dispatches on flags to physents/visents with `usehull`
/// temporarily set. Deviation: C returns a stale `static pmtrace_t` for
/// unmatched flags; we return a default trace.
pub fn pfn_trace_line(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    start: Vec3,
    end: Vec3,
    flags: i32,
    usehull: i32,
    ignore_pe: i32,
) -> PmTrace {
    let old_usehull = pmove.usehull;
    pmove.usehull = usehull;
    let tr = match flags {
        PM_TRACELINE_PHYSENTSONLY => engine.player_trace_ext(
            pmove,
            start,
            end,
            0,
            &pmove.physents.clone(),
            ignore_pe,
            None,
        ),
        PM_TRACELINE_ANYVISIBLE => engine.player_trace_ext(
            pmove,
            start,
            end,
            0,
            &pmove.visents.clone(),
            ignore_pe,
            None,
        ),
        _ => PmTrace::default(),
    };
    pmove.usehull = old_usehull;
    tr
}

/// `pfnTraceLineEx`: like [`pfn_trace_line`] but ignore_pe=-1 and a filter.
pub fn pfn_trace_line_ex(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    start: Vec3,
    end: Vec3,
    flags: i32,
    usehull: i32,
    filter: Option<&dyn Fn(&PhysEnt) -> bool>,
) -> PmTrace {
    let old_usehull = pmove.usehull;
    pmove.usehull = usehull;
    let tr = match flags {
        PM_TRACELINE_PHYSENTSONLY => {
            engine.player_trace_ext(pmove, start, end, 0, &pmove.physents.clone(), -1, filter)
        }
        PM_TRACELINE_ANYVISIBLE => {
            engine.player_trace_ext(pmove, start, end, 0, &pmove.visents.clone(), -1, filter)
        }
        _ => PmTrace::default(),
    };
    pmove.usehull = old_usehull;
    tr
}

/// `pfnHullPointContents`.
pub fn pfn_hull_point_contents(
    engine: &dyn PmoveEngine,
    hull: &HullHandle,
    num: i32,
    p: Vec3,
) -> i32 {
    engine.hull_point_contents(hull, num, p)
}

/// `pfnHullForBsp`.
pub fn pfn_hull_for_bsp(
    engine: &dyn PmoveEngine,
    pmove: &PlayerMove,
    pe: &PhysEnt,
) -> (HullHandle, Vec3) {
    engine.hull_for_bsp(pe, pmove)
}

/// `pfnTraceModel`: transforms start/end into model space (matrix when the
/// BSP ent is rotated), recursive hull check, plane back-transform,
/// `endpos = lerp(start, fraction, end)`. Returns the filled trace
/// (C returns `trace->fraction` and fills `*trace`).
pub fn pfn_trace_model(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    pe: &PhysEnt,
    start: Vec3,
    end: Vec3,
) -> TraceResult {
    let old_usehull = pmove.usehull;
    pmove.usehull = 2;
    let (hull, offset) = engine.hull_for_bsp(pe, pmove);
    pmove.usehull = old_usehull;

    let rotated = pe.solid == SOLID_BSP && !pe.angles.is_null();
    let (start_l, end_l, matrix) = if rotated {
        let m = matrix_from_entity(pe.angles, offset, 1.0);
        (
            matrix_vector_i_transform(&m, start),
            matrix_vector_i_transform(&m, end),
            Some(m),
        )
    } else {
        (start - offset, end - offset, None)
    };

    let mut trace = TraceResult::default();
    engine.recursive_hull_check(&hull, hull.firstclipnode, 0, 1, start_l, end_l, &mut trace);
    trace.ent = None;

    if let Some(m) = &matrix {
        let (n, d) = matrix_transform_positive_plane(m, trace.plane_normal, trace.plane_dist);
        trace.plane_normal = n;
        trace.plane_dist = d;
    }
    trace.endpos = start.lerp(end, trace.fraction);
    trace
}

/// `pfnTraceTexture`: bounds-checked ground index.
pub fn pfn_trace_texture(
    engine: &dyn PmoveEngine,
    pmove: &PlayerMove,
    ground: i32,
    vstart: Vec3,
    vend: Vec3,
) -> Option<String> {
    if ground < 0 || ground as usize >= pmove.physents.len() {
        return None;
    }
    engine.trace_texture(&pmove.physents[ground as usize], vstart, vend)
}

/// `pfnTraceSurface`: bounds-checked ground index.
pub fn pfn_trace_surface(
    engine: &dyn PmoveEngine,
    pmove: &PlayerMove,
    ground: i32,
    vstart: Vec3,
    vend: Vec3,
) -> Option<MsurfaceHandle> {
    if ground < 0 || ground as usize >= pmove.physents.len() {
        return None;
    }
    engine.trace_surface(&pmove.physents[ground as usize], vstart, vend)
}

/// `pfnPlaySound`: silent unless `runfuncs`.
pub fn pfn_play_sound(
    engine: &dyn PmoveEngine,
    pmove: &PlayerMove,
    channel: i32,
    sample: &str,
    volume: f32,
    attenuation: f32,
    flags: i32,
    pitch: i32,
) {
    if !pmove.runfuncs {
        return;
    }
    engine.play_sound(pmove, channel, sample, volume, attenuation, flags, pitch);
}

/// `pfnPlaybackEventFull`: no-op if the client entity does not exist.
pub fn pfn_playback_event_full(
    engine: &dyn PmoveEngine,
    get_entity: &dyn Fn(i32) -> Option<ClEntity>,
    flags: i32,
    clientindex: i32,
    eventindex: u16,
    delay: f32,
    origin: Vec3,
    angles: Vec3,
    fparam1: f32,
    fparam2: f32,
    iparam1: i32,
    iparam2: i32,
    bparam1: i32,
    bparam2: i32,
) {
    let Some(ent) = get_entity(clientindex + 1) else {
        return;
    };
    engine.playback_event_full(
        flags,
        clientindex,
        &ent,
        eventindex,
        delay,
        origin,
        angles,
        fparam1,
        fparam2,
        iparam1,
        iparam2,
        bparam1,
        bparam2,
    );
}

// ---------------------------------------------------------------- particle / stuck-touch

/// `pfnParticle` field logic applied to an allocated particle
/// (`die += life`, static type, `vel = (0, 0, zpos*zvel)` with i32 product).
pub fn apply_static_particle(
    p: &mut Particle,
    origin: Vec3,
    color: i16,
    life: f32,
    zpos: i32,
    zvel: i32,
) {
    p.die += life;
    p.color = color;
    p.ptype = PT_STATIC;
    p.org = origin;
    p.vel = Vec3::new(0.0, 0.0, zpos.wrapping_mul(zvel) as f32);
}

/// `pfnParticle` with allocator closure (`CL_AllocParticle`).
/// `None` origin is rejected before allocating, as in C.
pub fn pfn_particle<A>(
    alloc: A,
    origin: Option<Vec3>,
    color: i16,
    life: f32,
    zpos: i32,
    zvel: i32,
) -> Option<Particle>
where
    A: FnOnce() -> Option<Particle>,
{
    let origin = origin?;
    let mut p = alloc()?;
    apply_static_particle(&mut p, origin, color, life, zpos, zvel);
    Some(p)
}

/// `pfnStuckTouch`: append `*tr` (with velocity copied in) unless the ent
/// already touched or the touch list is full.
pub fn pfn_stuck_touch(pmove: &mut PlayerMove, hitent: i32, tr: &mut PmTrace) {
    for t in &pmove.touchindex {
        if t.ent == hitent {
            return;
        }
    }
    if pmove.touchindex.len() >= MAX_PHYSENTS {
        return; // MsgDev(D_ERROR, "PM_StuckTouch: MAX_TOUCHENTS limit exceeded\n")
    }
    tr.deltavelocity = pmove.velocity;
    tr.ent = hitent;
    pmove.touchindex.push(*tr);
}

// ---------------------------------------------------------------- init / solid entities

/// `CL_InitClientMove` (callback-table assignments in C become trait impls
/// in Rust). Returns the D_NOTE log lines for enumerated hulls.
pub fn cl_init_client_move(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    game_player_mins: &mut [Vec3; 4],
    game_player_maxs: &mut [Vec3; 4],
    movevars: &MoveVars,
) -> Vec<String> {
    let mut logs = Vec::new();
    engine.pmove_init(pmove);
    pmove.server = false;
    pmove.movevars = Some(*movevars);
    pmove.runfuncs = false;
    engine.setup_hulls(game_player_mins, game_player_maxs);
    for i in 0..MAX_MAP_HULLS as i32 {
        if let Some((mins, maxs)) = engine.get_hull_bounds(i) {
            game_player_mins[i as usize] = mins;
            game_player_maxs[i as usize] = maxs;
            logs.push(format!(
                "CL: hull{}, player_mins: {} {} {}, player_maxs: {} {} {}",
                i, mins.x, mins.y, mins.z, maxs.x, maxs.y, maxs.z
            ));
        }
    }
    pmove.player_mins = *game_player_mins;
    pmove.player_maxs = *game_player_maxs;
    engine.player_move_init(pmove);
    logs
}

/// `CL_SetSolidEntities`: world physent/visent first, then (when the
/// connection is active and the frame is valid) `CL_AddLinksToPmove`
/// supplied by the caller as `add_links`.
/// Deviation: if copying the world fails, C still counts 1 slot; we count 0.
pub fn cl_set_solid_entities<F>(
    pmove: &mut PlayerMove,
    entities_initialized: bool,
    world: Option<&ClEntity>,
    world_model: Option<&ModelInfo>,
    active: bool,
    frame_valid: bool,
    add_links: F,
) where
    F: FnOnce(&mut PlayerMove),
{
    if !entities_initialized {
        return;
    }
    pmove.visents.clear();
    pmove.physents.clear();
    pmove.moveents.clear();
    if let (Some(w), Some(m)) = (world, world_model) {
        if let Some(pe) = cl_copy_entity_to_phys_ent(w, Some(m)) {
            pmove.visents.push(pe.clone());
            pmove.physents.push(pe);
        }
    }
    if active && frame_valid {
        add_links(pmove);
    }
}

// ---------------------------------------------------------------- moving ground / setup / finish

/// `PM_CheckMovingGround` (static in C): fold basevelocity into velocity
/// once (`1 + frametime*0.5` factor), clear it, clear the flag.
pub fn pm_check_moving_ground(cd: &mut ClientData, state: &mut EntityState, frametime: f32) {
    if cd.flags & FL_BASEVELOCITY == 0 {
        let k = 1.0f32 + frametime * 0.5f32;
        // local `velocity.ma(k, base)` = velocity + k*base; canon ma is
        // `add + self*scale`, so receiver/add are swapped here.
        cd.velocity = state.basevelocity.ma(k, cd.velocity);
        state.basevelocity = Vec3::ZERO;
    }
    cd.flags &= !FL_BASEVELOCITY;
}

fn copy_info_string(dst: &mut [u8; MAX_PHYSINFO_STRING], src: &[u8; MAX_PHYSINFO_STRING]) {
    // Q_strncpy(dst, src, MAX_PHYSINFO_STRING): zero-padded, NUL-terminated.
    dst.iter_mut().for_each(|b| *b = 0);
    let mut n = 0;
    while n < src.len() && src[n] != 0 {
        n += 1;
    }
    let n = n.min(MAX_PHYSINFO_STRING - 1);
    dst[..n].copy_from_slice(&src[..n]);
}

/// `CL_SetupPMove`.
pub fn cl_setup_pmove(
    pmove: &mut PlayerMove,
    from: &LocalState,
    ucmd: &UserCmd,
    runfuncs: bool,
    time: f64,
    params: SetupParams,
) {
    let ps = &from.playerstate;
    let cd = &from.client;
    pmove.player_index = ps.number - 1;
    pmove.multiplayer = params.maxclients > 1;
    pmove.runfuncs = runfuncs;
    pmove.time = (time * 1000.0) as f32;
    pmove.frametime = ucmd.msec as f32 / 1000.0f32;
    pmove.origin = ps.origin;
    pmove.angles = ps.angles;
    pmove.oldangles = ps.angles;
    pmove.velocity = cd.velocity;
    pmove.basevelocity = ps.basevelocity;
    pmove.view_ofs = cd.view_ofs;
    pmove.movedir = Vec3::ZERO;
    pmove.fl_duck_time = cd.fl_duck_time as f32;
    pmove.b_in_duck = cd.b_in_duck != 0;
    pmove.usehull = ps.usehull;
    pmove.fl_time_step_sound = cd.fl_time_step_sound;
    pmove.istep_left = ps.istep_left;
    pmove.fl_fall_velocity = ps.fl_fall_velocity;
    pmove.fl_swim_time = cd.fl_swim_time as f32;
    pmove.punchangle = cd.punchangle;
    // (C assigns flSwimTime a second time — same value, collapsed here.)
    pmove.fl_next_primary_attack = 0.0;
    pmove.effects = ps.effects;
    pmove.flags = cd.flags;
    pmove.gravity = ps.gravity;
    pmove.friction = ps.friction;
    pmove.oldbuttons = ps.oldbuttons;
    pmove.waterjumptime = cd.waterjumptime as f32;
    pmove.dead = cd.health <= 0.0;
    pmove.deadflag = cd.deadflag;
    pmove.spectator = if ps.spectator != 0 { 1 } else { 0 };
    pmove.movetype = ps.movetype;
    pmove.onground = ps.onground;
    pmove.waterlevel = cd.waterlevel;
    pmove.watertype = cd.watertype;
    pmove.maxspeed = params.maxspeed;
    pmove.clientmaxspeed = cd.maxspeed;
    pmove.iuser1 = cd.iuser1;
    pmove.iuser2 = cd.iuser2;
    pmove.iuser3 = cd.iuser3;
    pmove.iuser4 = cd.iuser4;
    pmove.fuser1 = cd.fuser1;
    pmove.fuser2 = cd.fuser2;
    pmove.fuser3 = cd.fuser3;
    pmove.fuser4 = cd.fuser4;
    pmove.vuser1 = cd.vuser1;
    pmove.vuser2 = cd.vuser2;
    pmove.vuser3 = cd.vuser3;
    pmove.vuser4 = cd.vuser4;
    pmove.cmd = *ucmd;
    copy_info_string(&mut pmove.physinfo, &cd.physinfo);
}

/// `CL_FinishPMove`.
pub fn cl_finish_pmove(pmove: &PlayerMove, to: &mut LocalState) {
    let ps = &mut to.playerstate;
    let cd = &mut to.client;
    cd.flags = pmove.flags;
    cd.b_in_duck = if pmove.b_in_duck { 1 } else { 0 };
    cd.fl_time_step_sound = pmove.fl_time_step_sound;
    cd.fl_duck_time = pmove.fl_duck_time as i32;
    cd.fl_swim_time = pmove.fl_swim_time as i32;
    cd.waterjumptime = pmove.waterjumptime as i32;
    cd.watertype = pmove.watertype;
    cd.waterlevel = pmove.waterlevel;
    cd.maxspeed = pmove.clientmaxspeed;
    cd.deadflag = pmove.deadflag;
    cd.velocity = pmove.velocity;
    cd.view_ofs = pmove.view_ofs;
    ps.origin = pmove.origin;
    ps.angles = pmove.angles;
    ps.basevelocity = pmove.basevelocity;
    cd.punchangle = pmove.punchangle;
    ps.oldbuttons = pmove.oldbuttons;
    ps.friction = pmove.friction;
    ps.movetype = pmove.movetype;
    ps.onground = pmove.onground;
    ps.effects = pmove.effects;
    ps.usehull = pmove.usehull;
    ps.istep_left = pmove.istep_left;
    ps.fl_fall_velocity = pmove.fl_fall_velocity;
    cd.iuser1 = pmove.iuser1;
    cd.iuser2 = pmove.iuser2;
    cd.iuser3 = pmove.iuser3;
    cd.iuser4 = pmove.iuser4;
    cd.fuser1 = pmove.fuser1;
    cd.fuser2 = pmove.fuser2;
    cd.fuser3 = pmove.fuser3;
    cd.fuser4 = pmove.fuser4;
    cd.vuser1 = pmove.vuser1;
    cd.vuser2 = pmove.vuser2;
    cd.vuser3 = pmove.vuser3;
    cd.vuser4 = pmove.vuser4;
}

// ---------------------------------------------------------------- run usercmd / fake usercmd

/// `CL_RunUsercmd`: splits `msec > 50` commands in half (recursively in C;
/// iterative owned-state loop here, same call order), then
/// setup → DLL `PlayerMove` → finish → `PostRunCmd`, advancing `*time`.
pub fn cl_run_usercmd(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    predicted_lastground: &mut i32,
    from: &LocalState,
    to: &mut LocalState,
    u: &UserCmd,
    runfuncs: bool,
    time: &mut f64,
    random_seed: u32,
    params: SetupParams,
) {
    let mut cur_from = from.clone();
    let mut cur_u = *u;
    while cur_u.msec > 50 {
        let mut split = cur_u;
        split.msec /= 2;
        let mut temp = LocalState::default();
        cl_run_usercmd(
            engine,
            pmove,
            predicted_lastground,
            &cur_from,
            &mut temp,
            &split,
            runfuncs,
            time,
            random_seed,
            params,
        );
        cur_from = temp;
        cur_u = split;
    }
    *to = cur_from.clone();
    cl_setup_pmove(pmove, &cur_from, &cur_u, runfuncs, *time, params);
    engine.player_move(pmove, false);
    cl_finish_pmove(pmove, to);

    *predicted_lastground = pmove.onground;
    if *predicted_lastground > 0 && (*predicted_lastground as usize) < pmove.physents.len() {
        *predicted_lastground = pmove.physents[*predicted_lastground as usize].info;
    }
    engine.post_run_cmd(&cur_from, to, &cur_u, runfuncs, *time, random_seed);
    *time += cur_u.msec as f64 / 1000.0;
}

/// `CL_FakeUsercmd`: same splitting, only `PostRunCmd` (weapons prediction).
pub fn cl_fake_usercmd(
    engine: &dyn PmoveEngine,
    from: &LocalState,
    to: &mut LocalState,
    u: &UserCmd,
    runfuncs: bool,
    elapsed: &mut f64,
    random_seed: u32,
) {
    let mut cur_from = from.clone();
    let mut cur_u = *u;
    while cur_u.msec > 50 {
        let mut split = cur_u;
        split.msec /= 2;
        let mut temp = LocalState::default();
        cl_fake_usercmd(
            engine,
            &cur_from,
            &mut temp,
            &split,
            runfuncs,
            elapsed,
            random_seed,
        );
        cur_from = temp;
        cur_u = split;
    }
    *to = cur_from.clone();
    engine.post_run_cmd(&cur_from, to, &cur_u, runfuncs, *elapsed, random_seed);
    *elapsed += cur_u.msec as f64 / 1000.0;
}

/// `CL_PostRunCmd` (prediction off, local weapons on): runs
/// `pfnPostRunCmd` on frame state copies with `runfuncs=true`, `t=cl.time`.
pub fn cl_post_run_cmd(
    engine: &dyn PmoveEngine,
    frame_playerstate: EntityState,
    frame_client: ClientData,
    weapondata: Vec<WeaponData>,
    ucmd: &UserCmd,
    cl_time: f64,
    random_seed: u32,
) {
    let from = LocalState {
        playerstate: frame_playerstate,
        client: frame_client.clone(),
        weapondata: weapondata.clone(),
    };
    let mut to = from.clone();
    engine.post_run_cmd(&from, &mut to, ucmd, true, cl_time, random_seed);
}

// ---------------------------------------------------------------- prediction error

/// Outcome of `CL_CheckPredictionError`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PredictionError {
    NotPredicted,
    Teleport,
    Corrected { len: f32, logged: bool },
}

/// `CL_CheckPredictionError` core. `predicted_origins` is the
/// `cl.predicted.origins[CL_UPDATE_BACKUP]` ring. The returned `String`
/// is the `MsgDev(D_ERROR, ...)` line when `showerror && len > 0.5`.
#[allow(clippy::too_many_arguments)]
pub fn cl_check_prediction_error(
    is_predicted: bool,
    incoming_acknowledged: u32,
    server_origin: Vec3,
    predicted_origins: &mut [Vec3],
    error: &mut Vec3,
    correction_time: &mut f64,
    smoothtime: f64,
    maxclients: i32,
    showerror: bool,
    parsecount: i32,
    maxvelocity: f32,
    frametime: f32,
) -> (PredictionError, Option<String>) {
    if !is_predicted {
        return (PredictionError::NotPredicted, None);
    }
    let frame = ((incoming_acknowledged as i32) & CL_UPDATE_MASK) as usize;
    let Some(slot) = predicted_origins.get_mut(frame) else {
        return (PredictionError::NotPredicted, None);
    };
    let delta = server_origin - *slot;
    let _maxspd = maxvelocity * frametime; // computed in C, only used by commented-out branch
    let len = delta.length();
    if len > 64.0 {
        *error = Vec3::ZERO;
        (PredictionError::Teleport, None)
    } else {
        let logged = showerror && len > 0.5;
        let msg = if logged {
            Some(format!("prediction error on {}: {}\n", parsecount, len))
        } else {
            None
        };
        *slot = server_origin;
        *error = delta;
        if len > 0.25 && maxclients > 1 {
            *correction_time = smoothtime;
        }
        (PredictionError::Corrected { len, logged }, msg)
    }
}

// ---------------------------------------------------------------- predict-movement helpers

/// Interpolation factor of the predicted branch:
/// `t = bound(0, (realtime - t0)/(t1 - t0), 1)`, 0 when `t0 == t1`.
pub fn calc_prediction_t(t0: f32, t1: f32, realtime: f32) -> f32 {
    if t0 == t1 {
        0.0
    } else {
        bound_f32(0.0, (realtime - t0) / (t1 - t0), 1.0)
    }
}

/// Interpolation tail of `CL_PredictMovement`: >128 units/axis snap to
/// `to`, else lerp origin/velocity/punchangle (view_ofs only when the
/// hull is unchanged). Always copies waterlevel/viewmodel/usehull from `to`.
pub fn interpolate_predicted(
    from: &LocalState,
    to: &LocalState,
    predicted: &mut PredictedState,
    t: f32,
) {
    let d_origin = to.playerstate.origin - from.playerstate.origin;
    if d_origin.x.abs() > 128.0 || d_origin.y.abs() > 128.0 || d_origin.z.abs() > 128.0 {
        predicted.origin = to.playerstate.origin;
        predicted.velocity = to.client.velocity;
        predicted.punchangle = to.client.punchangle;
        predicted.viewofs = to.client.view_ofs;
    } else {
        let d_vel = to.client.velocity - from.client.velocity;
        let d_punch = to.client.punchangle - from.client.punchangle;
        // canon ma(x) = add + self*scale; swapped vs local ma to keep
        // `base + t*delta` semantics (see Vec3 re-export note).
        predicted.origin = d_origin.ma(t, from.playerstate.origin);
        predicted.velocity = d_vel.ma(t, from.client.velocity);
        predicted.punchangle = d_punch.ma(t, from.client.punchangle);
        if from.playerstate.usehull == to.playerstate.usehull {
            let d_view = to.client.view_ofs - from.client.view_ofs;
            predicted.viewofs = d_view.ma(t, from.client.view_ofs);
        } else {
            predicted.viewofs = to.client.view_ofs;
        }
    }
    predicted.waterlevel = to.client.waterlevel;
    predicted.viewmodel = to.client.viewmodel;
    predicted.usehull = to.playerstate.usehull;
}

/// onground/moving tail of `CL_PredictMovement`. `ground_origins` is
/// `(curstate.origin, prevstate.origin)` of the ground entity, if any.
/// Note the commented-out z-delta in C: only the 2D delta counts.
pub fn update_predicted_onground(
    predicted: &mut PredictedState,
    to: &LocalState,
    ground_origins: Option<(Vec3, Vec3)>,
) {
    if to.client.flags & FL_ONGROUND != 0 {
        predicted.onground = predicted.lastground;
        predicted.moving = 0;
        if let Some((cur, prev)) = ground_origins {
            let delta = cur - prev;
            if !delta.is_null2() {
                predicted.moving = 1;
                predicted.correction_time = 0.0;
            }
        }
    } else {
        predicted.onground = -1;
        predicted.moving = 0;
    }
}

/// Smoothing tail of `CL_PredictMovement`. Returns the effective
/// smoothtime (C writes cvar `cl_smoothtime=0.1` when it is `<= 0`
/// inside this branch, then re-reads it; reproduced as the return value).
pub fn apply_correction_smoothing(
    predicted: &mut PredictedState,
    frametime: f32,
    nosmooth: bool,
    smoothtime_value: f64,
) -> f64 {
    if predicted.correction_time > 0.0 && !nosmooth && smoothtime_value != 0.0 {
        let smoothtime = if smoothtime_value <= 0.0 {
            0.1
        } else {
            smoothtime_value
        };
        predicted.correction_time = bound_f64(
            0.0,
            predicted.correction_time - frametime as f64,
            smoothtime,
        );
        let d = (1.0 - predicted.correction_time / smoothtime) as f32;
        let delta = predicted.origin - predicted.lastorigin;
        predicted.origin = delta.ma(d, predicted.lastorigin);
        smoothtime
    } else {
        smoothtime_value
    }
}

/// Command loop shared by both branches of `CL_PredictMovement`
/// (fake `cl_lw` branch and predicted branch): runs acknowledged commands
/// from `predict[parsecountmod]` forward. `predict[from_slot]` must hold
/// the frame state on entry (C copies it in before the loop).
/// Returns `(prev_from_slot, last_to_slot)` of the final iteration, or
/// `None` when no command ran. Note: in C the post-loop `from` pointer
/// equals `to` (zero interpolation delta) — see SUMMARY.md.
#[allow(clippy::too_many_arguments)]
pub fn run_prediction_loop(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    predicted_lastground: &mut i32,
    predict: &mut [LocalState],
    commands: &mut [RunCmd],
    ack: i32,
    outgoing_command: i32,
    parsecountmod: i32,
    start_time: f64,
    predicted_origins: &mut [Vec3],
    params: SetupParams,
) -> Option<(usize, usize)> {
    let backup = predict.len().min(CL_UPDATE_BACKUP);
    let mask = CL_UPDATE_MASK;
    let mut frame: i32 = 1;
    let mut time = start_time;
    let mut from_idx = (parsecountmod & mask) as usize % backup.max(1);
    let mut result: Option<(usize, usize)> = None;
    loop {
        if frame >= mask {
            break;
        }
        let current_command = ack + frame;
        let current_command_mod = ((current_command & mask) as usize) % backup.max(1);
        if current_command >= outgoing_command {
            break;
        }
        let to_idx = (((parsecountmod + frame) & mask) as usize) % backup.max(1);
        let runfuncs = !commands[current_command_mod].processedfuncs;
        let ucmd = commands[current_command_mod].cmd;
        let from_state = predict[from_idx].clone();
        let mut to_state = LocalState::default();
        cl_run_usercmd(
            engine,
            pmove,
            predicted_lastground,
            &from_state,
            &mut to_state,
            &ucmd,
            runfuncs,
            &mut time,
            (ack + frame) as u32,
            params,
        );
        commands[current_command_mod].processedfuncs = true;
        if let Some(slot) = predicted_origins.get_mut(current_command_mod) {
            *slot = to_state.playerstate.origin;
        }
        predict[to_idx] = to_state;
        result = Some((from_idx, to_idx));
        from_idx = to_idx;
        frame += 1;
    }
    result
}

/// All client/host/netchan state `CL_PredictMovement` reads or mutates
/// in C (`cls`, `cl`, `netchan`, `refdef`, `host`, prediction cvars),
/// as plain data — the replacement for the globals. The integrator
/// fills it per frame (ack/outgoing from the netchan, `frame` from the
/// latest parsed server frame, `ground_entity_origins` from
/// `CL_GetEntityByIndex(cl.predicted.lastground)` cur/prev origins).
/// integrator: dedup — local glue struct, not an engine struct.
#[derive(Clone, Debug)]
pub struct PredictMovementState {
    /// `cls.state == ca_active`.
    pub active: bool,
    /// `cls.demoplayback`.
    pub demoplayback: bool,
    /// `refdef.cmd` (demo viewangles restore + unpredicted PostRunCmd).
    pub refdef_cmd: Option<UserCmd>,
    /// `refdef.cl_viewangles` (written by the demoplayback branch).
    pub cl_viewangles: Vec3,
    /// `cl_predict->integer`.
    pub predict_enabled: bool,
    /// `Host_IsLocalClient()`.
    pub local_client: bool,
    /// `cl_lw->integer`.
    pub local_weapons: bool,
    /// `CL_IsPredicted()`.
    pub is_predicted: bool,
    /// `cl.frame` snapshot (playerstate/client/weapondata seed).
    pub frame: LocalState,
    /// `cl.frame.time`.
    pub frame_time: f64,
    /// `cl.playernum`.
    pub playernum: i32,
    /// `cl.parsecountmod`.
    pub parsecountmod: i32,
    /// `cl.parsecount` (prediction-error log line).
    pub parsecount: i32,
    /// `netchan.incoming_acknowledged`.
    pub ack: i32,
    /// `netchan.outgoing_sequence`.
    pub outgoing_command: i32,
    /// `host.realtime`.
    pub realtime: f32,
    /// `host.frametime`.
    pub frametime: f32,
    /// `cl.time` (unpredicted PostRunCmd timestamp).
    pub cl_time: f64,
    /// `cls.lastoutgoingcommand` (unpredicted PostRunCmd seed).
    pub last_outgoing_command: u32,
    /// `cl.maxclients` (prediction-error correction gate).
    pub maxclients: i32,
    /// `movevars.maxvelocity` (see `cl_check_prediction_error`).
    pub maxvelocity: f32,
    /// `cl_nosmooth->value`.
    pub nosmooth: bool,
    /// `cl_smoothtime->value` (<=0 inside the smoothing branch means
    /// the C code writes the cvar to 0.1; the returned effective value
    /// is applied by `apply_correction_smoothing` internally and the
    /// integrator persists the cvar write).
    pub smoothtime: f64,
    /// `cl_showerror->integer`.
    pub showerror: bool,
    /// `(curstate.origin, prevstate.origin)` of
    /// `CL_GetEntityByIndex(cl.predicted.lastground)`, if it exists.
    pub ground_entity_origins: Option<(Vec3, Vec3)>,
    /// `cl.predict[CL_UPDATE_BACKUP]`.
    pub predict: Vec<LocalState>,
    /// `cl.commands[CL_UPDATE_BACKUP]`.
    pub commands: Vec<RunCmd>,
    /// `cl.predicted`.
    pub predicted: PredictedState,
    /// Outcome of the trailing `CL_CheckPredictionError` (predicted
    /// branch only; `None` in the fake/unpredicted branches).
    pub last_prediction_error: Option<PredictionError>,
    /// Its `MsgDev` line, if it logged one.
    pub last_prediction_error_msg: Option<String>,
}

impl Default for PredictMovementState {
    fn default() -> Self {
        PredictMovementState {
            active: false,
            demoplayback: false,
            refdef_cmd: None,
            cl_viewangles: Vec3::ZERO,
            predict_enabled: true,
            local_client: false,
            local_weapons: true,
            is_predicted: true,
            frame: LocalState::default(),
            frame_time: 0.0,
            playernum: 0,
            parsecountmod: 0,
            parsecount: 0,
            ack: 0,
            outgoing_command: 0,
            realtime: 0.0,
            frametime: 0.0,
            cl_time: 0.0,
            last_outgoing_command: 0,
            maxclients: 1,
            maxvelocity: 2000.0,
            nosmooth: false,
            smoothtime: 0.1,
            showerror: false,
            ground_entity_origins: None,
            predict: vec![LocalState::default(); CL_UPDATE_BACKUP],
            commands: vec![RunCmd::default(); CL_UPDATE_BACKUP],
            predicted: PredictedState::default(),
            last_prediction_error: None,
            last_prediction_error_msg: None,
        }
    }
}

/// `CL_PredictMovement`, assembled over [`PredictMovementState`]
/// (state as parameter instead of the `cls`/`cl`/`netchan`/`refdef`/
/// `host` globals). All three C branches:
///
/// 1. fake `cl_lw` branch (`!predict || local client) && cl_lw`):
///    seed + [`run_prediction_loop`], then predicted filled straight
///    from the frame client state (no interpolation);
/// 2. unpredicted branch (`!CL_IsPredicted()`): one `PostRunCmd` over
///    frame copies with `refdef.cmd`, predicted from its result;
/// 3. predicted branch: seed + loop, interpolation via
///    [`calc_prediction_t`]/[`interpolate_predicted`], onground tail,
///    correction smoothing, `lastorigin`, `CL_SetIdealPitch`, and the
///    trailing `CL_CheckPredictionError` (outcome stored in `state`).
///
/// Returns the loop slots `(prev_from, last_to)` when a command ran
/// (branches 1 and 3), else `None`. One deliberate deviation from C:
/// the interpolation `from` is the *previous* predict slot returned by
/// [`run_prediction_loop`], not C's post-loop `from == to` pointer
/// (zero-delta bug — see SUMMARY.md); the integrator picks behaviour
/// by using this assembly as-is.
pub fn cl_predict_movement(
    engine: &dyn PmoveEngine,
    pmove: &mut PlayerMove,
    state: &mut PredictMovementState,
    params: SetupParams,
) -> Option<(usize, usize)> {
    if !state.active {
        return None;
    }
    if state.demoplayback {
        if let Some(cmd) = state.refdef_cmd {
            state.cl_viewangles = cmd.viewangles;
        }
    }
    // CL_SetUpPlayerPrediction(false, false) — body is #if 0 in C.
    cl_set_up_player_prediction(0, 0);
    let mask = CL_UPDATE_MASK;
    let pcm = ((state.parsecountmod & mask) as usize).min(CL_UPDATE_BACKUP - 1);
    let seed_frame = |state: &mut PredictMovementState| {
        if let Some(slot) = state.predict.get_mut(pcm) {
            *slot = state.frame.clone();
        }
    };

    // --- ветка 1: fake cl_lw prediction ---
    if (!state.predict_enabled || state.local_client) && state.local_weapons {
        seed_frame(state);
        let start_time = state.frame_time;
        engine.set_solid_entities(pmove);
        engine.set_solid_players(pmove, state.playernum);
        let loop_result = run_prediction_loop(
            engine,
            pmove,
            &mut state.predicted.lastground,
            &mut state.predict,
            &mut state.commands,
            state.ack,
            state.outgoing_command,
            state.parsecountmod,
            start_time,
            &mut state.predicted.origins,
            params,
        );
        // хвост ветви: predicted напрямую из frame client (в C
        // usehull берётся из post-loop `from`, == последний `to`).
        let usehull_idx = loop_result.map(|(_, to)| to).unwrap_or(pcm);
        let usehull = state
            .predict
            .get(usehull_idx)
            .map(|s| s.playerstate.usehull)
            .unwrap_or(state.frame.playerstate.usehull);
        let fc = &state.frame.client;
        state.predicted.origin = fc.origin;
        state.predicted.velocity = fc.velocity;
        state.predicted.punchangle = fc.punchangle;
        state.predicted.viewofs = fc.view_ofs;
        state.predicted.viewmodel = fc.viewmodel;
        state.predicted.usehull = usehull;
        state.predicted.waterlevel = fc.waterlevel;
        state.predicted.correction_time = 0.0;
        state.predicted.moving = 0;
        state.predicted.onground = -1;
        return loop_result;
    }

    // --- ветка 2: unpredicted (только PostRunCmd по frame-копиям) ---
    if !state.is_predicted {
        let from = state.frame.clone();
        let mut to = from.clone();
        let cmd = state.refdef_cmd.unwrap_or_default();
        let runfuncs = !state.predict_enabled;
        engine.post_run_cmd(
            &from,
            &mut to,
            &cmd,
            runfuncs,
            state.cl_time,
            state.last_outgoing_command,
        );
        state.predicted.origin = to.client.origin;
        state.predicted.velocity = to.client.velocity;
        state.predicted.punchangle = to.client.punchangle;
        state.predicted.viewofs = to.client.view_ofs;
        state.predicted.viewmodel = to.client.viewmodel;
        state.predicted.usehull = to.playerstate.usehull;
        state.predicted.waterlevel = to.client.waterlevel;
        state.predicted.correction_time = 0.0;
        state.predicted.moving = 0;
        state.predicted.onground = -1;
        return None;
    }

    // --- ветка 3: predicted ---
    seed_frame(state);
    let start_time = state.frame_time;
    engine.set_solid_entities(pmove);
    engine.set_solid_players(pmove, state.playernum);
    let loop_result = run_prediction_loop(
        engine,
        pmove,
        &mut state.predicted.lastground,
        &mut state.predict,
        &mut state.commands,
        state.ack,
        state.outgoing_command,
        state.parsecountmod,
        start_time,
        &mut state.predicted.origins,
        params,
    );
    if let Some((prev_from, to_idx)) = loop_result {
        // C: t0/t1 из commands[(parsecountmod+frame-1)&mask] и
        // [(parsecountmod+frame)&mask], frame после цикла = k+1,
        // k — число выполненных команд (восстанавливаем по слотам).
        let k = (((to_idx as i32) - (state.parsecountmod & mask)) & mask).max(0);
        let t0idx = ((state.parsecountmod + k) & mask) as usize;
        let t1idx = ((state.parsecountmod + k + 1) & mask) as usize;
        let t0 = state
            .commands
            .get(t0idx)
            .map(|c| c.senttime as f32)
            .unwrap_or(0.0);
        let t1 = state
            .commands
            .get(t1idx)
            .map(|c| c.senttime as f32)
            .unwrap_or(0.0);
        let t = calc_prediction_t(t0, t1, state.realtime);
        let from_state = state.predict.get(prev_from).cloned().unwrap_or_default();
        let to_state = state.predict.get(to_idx).cloned().unwrap_or_default();
        interpolate_predicted(&from_state, &to_state, &mut state.predicted, t);
        let ground_origins = state.ground_entity_origins;
        update_predicted_onground(&mut state.predicted, &to_state, ground_origins);
        let _effective_smoothtime = apply_correction_smoothing(
            &mut state.predicted,
            state.frametime,
            state.nosmooth,
            state.smoothtime,
        );
        state.predicted.lastorigin = state.predicted.origin;
        engine.set_ideal_pitch();
    }
    // CL_CheckPredictionError() в C зовётся в конце predicted-ветки
    // безусловно (даже при пустом цикле).
    let server_origin = state.frame.playerstate.origin;
    let (outcome, msg) = cl_check_prediction_error(
        state.is_predicted,
        state.ack as u32,
        server_origin,
        &mut state.predicted.origins,
        &mut state.predicted.error,
        &mut state.predicted.correction_time,
        state.smoothtime,
        state.maxclients,
        state.showerror,
        state.parsecount,
        state.maxvelocity,
        state.frametime,
    );
    state.last_prediction_error = Some(outcome);
    state.last_prediction_error_msg = msg;
    loop_result
}
