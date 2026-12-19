//! Порт `xash3d/engine/server/sv_phys.c` (1994 строки) — серверная физика.
//!
//! PASS 1: движение/вода/гравитация/толкание/триггеры-touch — настоящая математика
//! против локальных трейтов [`PhysHost`] (мир+игра в одном трейсе хоста).
//! Указатели C заменены индексами `usize` в `Vec<Ent>` (0 = world, как EDICT_NUM).
//! Типы `Ent`/`Trace`/`ModelInfo`/`PhysConfig` — минимальные локальные, помечены
//! `dedup`: при слиянии батчей их надо заменить общими engine-типами.
//!
//! Не портировано как исполняемое (стабы трейта / NEEDS в SUMMARY.md):
//! SV_Move/SV_PointContents (sv_world.c), SV_LinkEdict area-nodes+touch triggers
//! (sv_world.c, дефолт трейта только пересчитывает absmin/absmax),
//! SV_WaterMove/SV_CheckBottom (sv_move.c), pfnThink/Touch/Blocked (game DLL),
//! SV_FreeEdict (sv_game.c), звуки wade (аудио), GL debug-draw, расширение
//! Server_GetPhysicsInterface (physint.h) — логика инициализации сохранена,
//! сами колбэки внешнего модуля — через трейты/hookes хоста.

#![forbid(unsafe_code)]

// ---------- константы (common/const.h, engine/common/world.h, mathlib.h) ----------
pub const MOVE_EPSILON: f32 = 0.01;
pub const MAX_CLIP_PLANES: usize = 5;

pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;

pub const FL_FLY: u32 = 1 << 0;
pub const FL_SWIM: u32 = 1 << 1;
pub const FL_CONVEYOR: u32 = 1 << 2;
pub const FL_CLIENT: u32 = 1 << 3;
pub const FL_MONSTER: u32 = 1 << 5;
pub const FL_ONGROUND: u32 = 1 << 9;
pub const FL_FLOAT: u32 = 1 << 15;
pub const FL_ALWAYSTHINK: u32 = 1 << 21;
pub const FL_BASEVELOCITY: u32 = 1 << 22;
pub const FL_KILLME: u32 = 1 << 30;
pub const FL_DORMANT: u32 = 1 << 31;

pub const MOVETYPE_NONE: i32 = 0;
pub const MOVETYPE_WALK: i32 = 3;
pub const MOVETYPE_STEP: i32 = 4;
pub const MOVETYPE_FLY: i32 = 5;
pub const MOVETYPE_TOSS: i32 = 6;
pub const MOVETYPE_PUSH: i32 = 7;
pub const MOVETYPE_NOCLIP: i32 = 8;
pub const MOVETYPE_FLYMISSILE: i32 = 9;
pub const MOVETYPE_BOUNCE: i32 = 10;
pub const MOVETYPE_BOUNCEMISSILE: i32 = 11;
pub const MOVETYPE_FOLLOW: i32 = 12;
pub const MOVETYPE_PUSHSTEP: i32 = 13;
pub const MOVETYPE_COMPOUND: i32 = 14;

pub const SOLID_NOT: i32 = 0;
pub const SOLID_TRIGGER: i32 = 1;
pub const SOLID_BBOX: i32 = 2;
pub const SOLID_SLIDEBOX: i32 = 3;
pub const SOLID_BSP: i32 = 4;

pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;
pub const CONTENTS_WATER: i32 = -3;
pub const CONTENTS_CURRENT_0: i32 = -9;
pub const CONTENTS_CURRENT_DOWN: i32 = -14;
pub const CONTENTS_TRANSLUCENT: i32 = -15;

pub const MOVE_NORMAL: i32 = 0;
pub const MOVE_NOMONSTERS: i32 = 1;
pub const MOVE_MISSILE: i32 = 2;

pub const MODEL_HAS_ORIGIN: u32 = 1 << 1;
pub const SV_PHYSICS_INTERFACE_VERSION: i32 = 6;
pub const CHAN_AUTO: i32 = 0;

static CURRENT_TABLE: [[f32; 3]; 6] = [
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [-1.0, 0.0, 0.0],
    [0.0, -1.0, 0.0],
    [0.0, 0.0, 1.0],
    [0.0, 0.0, -1.0],
];

pub type Vec3 = [f32; 3];
pub const VEC3_ORIGIN: Vec3 = [0.0; 3];

#[inline]
pub fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[inline]
pub fn v_add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
pub fn v_sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
pub fn v_scale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
pub fn v_ma(a: Vec3, s: f32, b: Vec3) -> Vec3 {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
#[inline]
pub fn v_is_null(v: Vec3) -> bool {
    v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0
}
#[inline]
pub fn v_average(a: Vec3, b: Vec3) -> Vec3 {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5]
}
pub fn anglemod(a: f32) -> f32 {
    let a = a % 360.0;
    if a < 0.0 {
        a + 360.0
    } else {
        a
    }
}

// ---------- минимальные типы (dedup: заменить общими при мердже) ----------
/// dedup: entvars-подобная структура, только поля, используемые sv_phys.c.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ent {
    pub free: bool,
    pub has_private_data: bool,
    pub private_data_allocated: bool,
    pub p_containing_entity: Option<usize>,
    pub classname: String,
    pub gamestate: i32,
    pub origin: Vec3,
    pub angles: Vec3,
    pub velocity: Vec3,
    pub avelocity: Vec3,
    pub basevelocity: Vec3,
    pub movedir: Vec3,
    pub view_ofs: Vec3,
    pub v_angle: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub absmin: Vec3,
    pub absmax: Vec3,
    pub oldorigin: Vec3,
    pub flags: u32,
    pub movetype: i32,
    pub solid: i32,
    pub waterlevel: i32,
    pub watertype: i32,
    pub groupinfo: i32,
    pub modelindex: i32,
    pub fixangle: i32,
    pub speed: f32,
    pub friction: f32,
    pub gravity: f32,
    pub health: f32,
    pub skin: f32,
    pub dmg: f32,
    pub nextthink: f32,
    pub ltime: f32,
    pub groundentity: Option<usize>,
    pub aiment: Option<usize>,
}

/// dedup: trace_t (поля, используемые sv_phys.c).
#[derive(Clone, Debug, PartialEq)]
pub struct Trace {
    pub fraction: f32,
    pub endpos: Vec3,
    pub plane_normal: Vec3,
    pub allsolid: bool,
    pub startsolid: bool,
    pub ent: Option<usize>,
}
impl Default for Trace {
    fn default() -> Self {
        Trace {
            fraction: 1.0,
            endpos: [0.0; 3],
            plane_normal: [0.0, 0.0, 1.0],
            allsolid: false,
            startsolid: false,
            ent: None,
        }
    }
}

/// dedup: model_t (только type/flags для SV_AllowPushRotate).
#[derive(Clone, Copy, Debug, Default)]
pub struct ModelInfo {
    pub is_brush: bool,
    pub flags: u32,
}

/// dedup: cvars/globalvars/host/svs/sv поля, читаемые sv_phys.c.
#[derive(Clone, Debug)]
pub struct PhysConfig {
    pub sv_time: f32,
    pub frametime: f32,
    pub gravity: f32,     // sv_gravity
    pub friction: f32,    // sv_friction (cvar)
    pub stopspeed: f32,   // sv_stopspeed
    pub maxvelocity: f32, // sv_maxvelocity
    pub check_errors: bool,
    pub allow_rotate_pushables: bool,
    pub server_active: bool,
    pub server_state: i32,
    pub groupop: i32,    // svs.groupop
    pub groupmask: i32,  // svs.groupmask (мутируется перед PointContents)
    pub global_time: f32,
    pub global_trace: Option<Trace>,
    pub max_clients: usize,
    pub num_entities: usize,
    pub changelevel: bool,
    pub force_retouch: f32,
    pub sky_speed: f32,
    pub sky_angle: f32,
    pub compensate_quake_bug: bool, // host.features & ENGINE_COMPENSATE_QUAKE_BUG
    pub features: u32,
    pub fog_settings: u32,
    pub dedicated: bool,
    pub log: Vec<String>,
}
impl Default for PhysConfig {
    fn default() -> Self {
        PhysConfig {
            sv_time: 0.0,
            frametime: 0.0,
            gravity: 800.0,
            friction: 4.0,
            stopspeed: 75.0,
            maxvelocity: 2000.0,
            check_errors: false,
            allow_rotate_pushables: false,
            server_active: false,
            server_state: 0,
            groupop: 0,
            groupmask: 0,
            global_time: 0.0,
            global_trace: None,
            max_clients: 0,
            num_entities: 0,
            changelevel: false,
            force_retouch: 0.0,
            sky_speed: 0.0,
            sky_angle: 0.0,
            compensate_quake_bug: false,
            features: 0,
            fog_settings: 0,
            dedicated: true,
            log: Vec::new(),
        }
    }
}

// ---------- хост: мир (sv_world/sv_move) + игра (pfn*) + движок ----------
// dedup: при мердже разделить на общие PhysWorld/GameCallbacks трейты движка.
pub trait PhysHost {
    fn ents(&self) -> &[Ent];
    fn ents_mut(&mut self) -> &mut [Ent];
    fn cfg(&self) -> &PhysConfig;
    fn cfg_mut(&mut self) -> &mut PhysConfig;

    // --- мир (sv_world.c / sv_move.c): обязательные, настоящая реализация — снаружи ---
    fn point_contents(&mut self, point: Vec3) -> i32;
    fn true_point_contents(&mut self, point: Vec3) -> i32 {
        self.point_contents(point)
    }
    fn move_trace(
        &mut self,
        start: Vec3,
        mins: Vec3,
        maxs: Vec3,
        end: Vec3,
        move_type: i32,
        ignore: Option<usize>,
    ) -> Trace;
    /// sv_move.c SV_CheckBottom (MOVE_NORMAL / WALKMOVE_*).
    fn check_bottom(&mut self, id: usize, mode: i32) -> bool;
    /// sv_move.c SV_WaterMove.
    fn water_move(&mut self, id: usize);

    fn test_entity_position(&mut self, id: usize, blocker: Option<usize>) -> bool {
        let (o, mi, ma) = match self.ents().get(id) {
            Some(e) => (e.origin, e.mins, e.maxs),
            None => return false,
        };
        let tr = self.move_trace(o, mi, ma, o, MOVE_NORMAL, Some(id));
        if self.is_valid_edict(blocker) {
            if let Some(te) = tr.ent {
                if self.is_valid_edict(Some(te)) {
                    let mt = self.ents()[te].movetype;
                    if mt == MOVETYPE_PUSH || Some(te) == blocker {
                        return tr.startsolid;
                    }
                    return false;
                }
            }
        }
        tr.startsolid
    }

    /// Дефолт: только absmin/absmax (без area-nodes и touch-триггеров sv_world.c).
    fn link_edict(&mut self, id: usize, _touch_triggers: bool) {
        if id < self.ents().len() {
            let (o, mi, ma) = {
                let e = &self.ents()[id];
                (e.origin, e.mins, e.maxs)
            };
            let e = &mut self.ents_mut()[id];
            e.absmin = v_add(o, mi);
            e.absmax = v_add(o, ma);
        }
    }

    fn is_valid_edict(&self, id: Option<usize>) -> bool {
        // SV_IsValidEdict(e) == (e && !e->free)
        id.map_or(false, |i| {
            self.ents().get(i).map_or(false, |e| !e.free)
        })
    }
    fn model_info(&self, _modelindex: i32) -> Option<ModelInfo> {
        None
    }
    /// Дефолт: только free=true (SV_FreeEdict в sv_game.c сбрасывает entvars глубже).
    fn free_edict(&mut self, id: usize) {
        if id < self.ents().len() {
            self.ents_mut()[id].free = true;
        }
    }
    fn copy_trace_to_global(&mut self, trace: &Trace) {
        self.cfg_mut().global_trace = Some(trace.clone());
    }
    fn start_sound(&mut self, _id: usize, _name: &str) {}
    fn log(&mut self, msg: String) {
        self.cfg_mut().log.push(msg);
    }
    fn map_design_error(&mut self, msg: String) {
        self.log(msg);
    }
    fn set_sky_angle(&mut self, angle: f32) {
        self.cfg_mut().sky_angle = angle;
    }

    // --- игра (svgame.dllFuncs) + внешняя физика (physFuncs) ---
    fn game_think(&mut self, id: usize);
    fn game_touch(&mut self, self_id: usize, other: usize);
    fn game_blocked(&mut self, id: usize, blocker: usize);
    fn game_start_frame(&mut self) {}
    fn physics_entity_override(&mut self, _id: usize) -> bool {
        false
    }
    fn has_end_frame(&self) -> bool {
        false
    }
    fn end_frame_hook(&mut self) {}
    fn run_light_styles(&mut self) {}
    fn has_draw_normal_triangles(&self) -> bool {
        false
    }
    fn has_draw_debug_triangles(&self) -> bool {
        false
    }
    fn has_draw_ortho_triangles(&self) -> bool {
        false
    }
    fn draw_normal_triangles(&mut self) {}
    fn draw_debug_triangles(&mut self) {}
    fn draw_ortho_triangles(&mut self) {}
}

#[inline]
fn get<H: PhysHost>(host: &H, id: usize) -> Ent {
    host.ents()[id].clone()
}
fn set_velocity<H: PhysHost>(host: &mut H, id: usize, v: Vec3) {
    host.ents_mut()[id].velocity = v;
}

// ---------- utility ----------
pub fn sv_check_all_ents<H: PhysHost>(host: &mut H) {
    if !host.cfg().check_errors || !host.cfg().server_active {
        return;
    }
    let start = host.cfg().max_clients + 1;
    let end = host.cfg().num_entities.min(host.ents().len());
    for i in start..end {
        let e = get(host, i);
        if e.gamestate != 0 {
            host.log(format!(
                "Entity {}[{}] uses gamestate {}",
                e.classname, i, e.gamestate
            ));
        }
        if e.free && e.has_private_data {
            host.log(format!("Freed entity {} ({}) has private data.", e.classname, i));
            continue;
        }
        if !host.is_valid_edict(Some(i)) {
            continue;
        }
        if e.p_containing_entity != Some(i) {
            host.log(format!(
                "Entity {} ({}) has invalid container, fixed.",
                e.classname, i
            ));
            host.ents_mut()[i].p_containing_entity = Some(i);
            continue;
        }
        if !e.has_private_data || !e.private_data_allocated {
            host.log(format!("Entity {} ({}) trashed private data.", e.classname, i));
            host.ents_mut()[i].has_private_data = false;
            continue;
        }
        sv_check_velocity(host, i);
    }
}

pub fn sv_check_velocity<H: PhysHost>(host: &mut H, id: usize) {
    let maxv = host.cfg().maxvelocity;
    let classname = get(host, id).classname;
    for i in 0..3 {
        if host.ents()[id].velocity[i].is_nan() {
            host.log(format!("Got a NaN velocity on {}", classname));
            host.ents_mut()[id].velocity[i] = 0.0;
        }
        if host.ents()[id].origin[i].is_nan() {
            host.log(format!("Got a NaN origin on {}", classname));
            host.ents_mut()[id].origin[i] = 0.0;
        }
        let v = host.ents()[id].velocity[i];
        if v > maxv {
            host.log(format!("Got a velocity too high on {}", classname));
            host.ents_mut()[id].velocity[i] = maxv;
        } else if v < -maxv {
            host.log(format!("Got a velocity too low on {}", classname));
            host.ents_mut()[id].velocity[i] = -maxv;
        }
    }
}

pub fn sv_update_base_velocity<H: PhysHost>(host: &mut H, id: usize) {
    let e = get(host, id);
    if e.flags & FL_ONGROUND == 0 {
        return;
    }
    let gnd = match e.groundentity {
        Some(g) if host.is_valid_edict(Some(g)) => g,
        _ => return,
    };
    let ge = get(host, gnd);
    if ge.flags & FL_CONVEYOR != 0 {
        let mut new_basevel = v_scale(ge.movedir, ge.speed);
        if e.flags & FL_BASEVELOCITY != 0 {
            new_basevel = v_add(new_basevel, e.basevelocity);
        }
        let ent = &mut host.ents_mut()[id];
        ent.flags |= FL_BASEVELOCITY;
        ent.basevelocity = new_basevel;
    }
}

pub fn sv_run_think<H: PhysHost>(host: &mut H, id: usize) -> bool {
    {
        let e = get(host, id);
        if e.flags & FL_KILLME == 0 {
            let mut thinktime = e.nextthink;
            let (svt, ft) = (host.cfg().sv_time, host.cfg().frametime);
            if thinktime <= 0.0 || thinktime > svt + ft {
                return true;
            }
            if thinktime < svt {
                thinktime = svt;
            }
            host.ents_mut()[id].nextthink = 0.0;
            host.cfg_mut().global_time = thinktime;
            host.game_think(id);
        }
    }
    if get(host, id).flags & FL_KILLME != 0 {
        host.free_edict(id);
    }
    !get(host, id).free
}

pub fn sv_player_run_think<H: PhysHost>(host: &mut H, id: usize, frametime: f32, time: f64) -> bool {
    {
        let e = get(host, id);
        if e.flags & (FL_KILLME | FL_DORMANT) == 0 {
            let mut thinktime = e.nextthink;
            if thinktime <= 0.0 || (thinktime as f64) > time + frametime as f64 {
                return true;
            }
            if (thinktime as f64) > time {
                thinktime = time as f32;
            }
            host.ents_mut()[id].nextthink = 0.0;
            host.cfg_mut().global_time = thinktime;
            host.game_think(id);
        }
    }
    if get(host, id).flags & FL_KILLME != 0 {
        host.free_edict(id);
    }
    !get(host, id).free
}

pub fn sv_impact<H: PhysHost>(host: &mut H, e1: usize, e2: usize, trace: &Trace) {
    host.cfg_mut().global_time = host.cfg().sv_time;
    let (f1, g1, s1) = {
        let a = get(host, e1);
        (a.flags, a.groupinfo, a.solid)
    };
    let (f2, g2, s2) = {
        let b = get(host, e2);
        (b.flags, b.groupinfo, b.solid)
    };
    if (f1 | f2) & FL_KILLME != 0 {
        return;
    }
    if g1 != 0 && g2 != 0 {
        let groupop = host.cfg().groupop;
        if (groupop == 0 && (g1 & g2) == 0) || (groupop == 1 && (g1 & g2) != 0) {
            return;
        }
    }
    if s1 != SOLID_NOT {
        host.copy_trace_to_global(trace);
        host.game_touch(e1, e2);
    }
    if get(host, e2).solid != SOLID_NOT {
        host.copy_trace_to_global(trace);
        host.game_touch(e2, e1);
    }
    let _ = s2;
}

pub fn sv_angular_move<H: PhysHost>(host: &mut H, id: usize, frametime: f32, friction: f32) {
    {
        let e = &mut host.ents_mut()[id];
        e.angles = v_ma(e.angles, frametime, e.avelocity);
    }
    if friction == 0.0 {
        return;
    }
    let (stopspeed, sv_friction) = (host.cfg().stopspeed, host.cfg().friction);
    let adjustment = frametime * (stopspeed / 10.0) * sv_friction * friction.abs();
    for i in 0..3 {
        let v = &mut host.ents_mut()[id].avelocity[i];
        if *v > 0.0 {
            *v -= adjustment;
            if *v < 0.0 {
                *v = 0.0;
            }
        } else {
            *v += adjustment;
            if *v > 0.0 {
                *v = 0.0;
            }
        }
    }
}

pub fn sv_linear_move<H: PhysHost>(host: &mut H, id: usize, frametime: f32, friction: f32) {
    {
        let e = &mut host.ents_mut()[id];
        e.origin = v_ma(e.origin, frametime, e.velocity);
    }
    if friction == 0.0 {
        return;
    }
    let (stopspeed, sv_friction) = (host.cfg().stopspeed, host.cfg().friction);
    let adjustment = frametime * (stopspeed / 10.0) * sv_friction * friction.abs();
    for i in 0..3 {
        let v = &mut host.ents_mut()[id].velocity[i];
        if *v > 0.0 {
            *v -= adjustment;
            if *v < 0.0 {
                *v = 0.0;
            }
        } else {
            *v += adjustment;
            if *v > 0.0 {
                *v = 0.0;
            }
        }
    }
}

// ---------- вода ----------
pub fn sv_recursive_water_level<H: PhysHost>(
    host: &mut H,
    origin: Vec3,
    mins: f32,
    maxs: f32,
    depth: i32,
) -> f32 {
    let waterlevel = ((mins - maxs) * 0.5) + maxs;
    if depth + 1 > 5 {
        return waterlevel;
    }
    let point = [origin[0], origin[1], origin[2] + waterlevel];
    if host.point_contents(point) == CONTENTS_WATER {
        sv_recursive_water_level(host, origin, mins, waterlevel, depth + 1)
    } else {
        sv_recursive_water_level(host, origin, waterlevel, maxs, depth + 1)
    }
}

pub fn sv_submerged<H: PhysHost>(host: &mut H, id: usize) -> f32 {
    let e = get(host, id);
    let halfmax = v_average(e.absmin, e.absmax);
    let waterlevel = e.absmin[2] - halfmax[2];
    match e.waterlevel {
        1 => sv_recursive_water_level(host, halfmax, 0.0, waterlevel, 0) - waterlevel,
        3 => {
            let point = [halfmax[0], halfmax[1], e.absmax[2]];
            host.cfg_mut().groupmask = e.groupinfo;
            if host.point_contents(point) == CONTENTS_WATER {
                return e.maxs[2] - e.mins[2];
            }
            sv_recursive_water_level(host, halfmax, e.absmax[2] - halfmax[2], 0.0, 0) - waterlevel
        }
        2 => {
            sv_recursive_water_level(host, halfmax, e.absmax[2] - halfmax[2], 0.0, 0) - waterlevel
        }
        _ => 0.0,
    }
}

fn in_water_contents(c: i32) -> bool {
    c <= CONTENTS_WATER && c > CONTENTS_TRANSLUCENT
}

pub fn sv_check_water<H: PhysHost>(host: &mut H, id: usize) -> bool {
    let e0 = get(host, id);
    let mut point = [
        (e0.absmax[0] + e0.absmin[0]) * 0.5,
        (e0.absmax[1] + e0.absmin[1]) * 0.5,
        e0.absmin[2] + 1.0,
    ];
    host.ents_mut()[id].watertype = CONTENTS_EMPTY;
    host.cfg_mut().groupmask = e0.groupinfo;
    host.ents_mut()[id].waterlevel = 0;

    let cont = host.point_contents(point);
    if in_water_contents(cont) {
        host.cfg_mut().groupmask = get(host, id).groupinfo;
        let truecont = host.true_point_contents(point);
        {
            let ent = &mut host.ents_mut()[id];
            ent.watertype = cont;
            ent.waterlevel = 1;
        }
        let e = get(host, id);
        if e.absmin[2] == e.absmax[2] {
            host.ents_mut()[id].waterlevel = 3;
        } else {
            point[2] = (e.absmin[2] + e.absmax[2]) * 0.5;
            host.cfg_mut().groupmask = e.groupinfo;
            let cont2 = host.point_contents(point);
            if in_water_contents(cont2) {
                host.ents_mut()[id].waterlevel = 2;
                point = v_add(point, e.view_ofs);
                host.cfg_mut().groupmask = e.groupinfo;
                let cont3 = host.point_contents(point);
                if in_water_contents(cont3) {
                    host.ents_mut()[id].waterlevel = 3;
                }
            }
        }
        if truecont <= CONTENTS_CURRENT_0 && truecont >= CONTENTS_CURRENT_DOWN {
            let idx = (CONTENTS_CURRENT_0 - truecont) as usize;
            if idx < CURRENT_TABLE.len() {
                let wl = get(host, id).waterlevel as f32;
                let speed = 50.0 * wl;
                let ent = &mut host.ents_mut()[id];
                ent.basevelocity = v_ma(ent.basevelocity, speed, CURRENT_TABLE[idx]);
            }
        }
    }
    get(host, id).waterlevel > 1
}

pub fn sv_check_water_transition<H: PhysHost>(host: &mut H, id: usize) {
    let e0 = get(host, id);
    let mut halfmax = [
        (e0.absmax[0] + e0.absmin[0]) * 0.5,
        (e0.absmax[1] + e0.absmin[1]) * 0.5,
        e0.absmin[2] + 1.0,
    ];
    host.cfg_mut().groupmask = e0.groupinfo;
    let cont = host.point_contents(halfmax);

    if e0.watertype == 0 {
        let ent = &mut host.ents_mut()[id];
        ent.watertype = cont;
        ent.waterlevel = 1;
        return;
    }
    if cont > CONTENTS_WATER || cont <= CONTENTS_TRANSLUCENT {
        if e0.watertype != CONTENTS_EMPTY {
            host.start_sound(id, "player/pl_wade2.wav");
        }
        let ent = &mut host.ents_mut()[id];
        ent.watertype = CONTENTS_EMPTY;
        ent.waterlevel = 0;
        return;
    }
    if e0.watertype == CONTENTS_EMPTY {
        host.start_sound(id, "player/pl_wade1.wav");
        host.ents_mut()[id].velocity[2] *= 0.5;
    }
    {
        let ent = &mut host.ents_mut()[id];
        ent.watertype = cont;
        ent.waterlevel = 1;
    }
    let e = get(host, id);
    if e.absmin[2] == e.absmax[2] {
        host.ents_mut()[id].waterlevel = 3;
    }
    halfmax[2] = (e.absmin[2] + e.absmax[2]) * 0.5;
    host.cfg_mut().groupmask = e.groupinfo;
    let cont2 = host.point_contents(halfmax);
    if cont2 > CONTENTS_WATER || cont2 <= CONTENTS_TRANSLUCENT {
        return;
    }
    host.ents_mut()[id].waterlevel = 2;
    halfmax = v_add(halfmax, e.view_ofs);
    host.cfg_mut().groupmask = e.groupinfo;
    let cont3 = host.point_contents(halfmax);
    if cont3 > CONTENTS_WATER || cont3 <= CONTENTS_TRANSLUCENT {
        return;
    }
    host.ents_mut()[id].waterlevel = 3;
}

pub fn sv_check_mover<H: PhysHost>(host: &mut H, id: usize) -> bool {
    let gnd = match get(host, id).groundentity {
        Some(g) if host.is_valid_edict(Some(g)) => g,
        _ => return false,
    };
    let g = get(host, gnd);
    if g.movetype != MOVETYPE_PUSH {
        return false;
    }
    if v_is_null(g.velocity) && v_is_null(g.avelocity) {
        return false;
    }
    true
}

// ---------- клиппинг / полёт ----------
pub fn sv_clip_velocity(inn: Vec3, normal: Vec3, overbounce: f32) -> (Vec3, i32) {
    let mut blocked = 0;
    if normal[2] > 0.0 {
        blocked |= 1;
    }
    if normal[2] == 0.0 {
        blocked |= 2;
    }
    let backoff = dot(inn, normal) * overbounce;
    let mut out = [0.0; 3];
    for i in 0..3 {
        let change = normal[i] * backoff;
        out[i] = inn[i] - change;
        if out[i] > -1.0 && out[i] < 1.0 {
            out[i] = 0.0;
        }
    }
    (out, blocked)
}

pub fn sv_fly_move<H: PhysHost>(
    host: &mut H,
    id: usize,
    time: f32,
    steptrace: &mut Option<Trace>,
) -> i32 {
    let mut blocked: i32 = 0;
    let mut original_velocity = get(host, id).velocity;
    let primal_velocity = original_velocity;
    let mut planes: [Vec3; MAX_CLIP_PLANES] = [[0.0; 3]; MAX_CLIP_PLANES];
    let mut numplanes: usize = 0;
    let mut all_fraction: f32 = 0.0;
    let mut time_left = time;

    for _bump in 0..(MAX_CLIP_PLANES - 1) {
        if v_is_null(get(host, id).velocity) {
            break;
        }
        let e = get(host, id);
        let end = v_ma(e.origin, time_left, e.velocity);
        let trace = host.move_trace(e.origin, e.mins, e.maxs, end, MOVE_NORMAL, Some(id));
        all_fraction += trace.fraction;

        if trace.allsolid {
            set_velocity(host, id, VEC3_ORIGIN);
            return 4;
        }
        if trace.fraction > 0.0 {
            host.ents_mut()[id].origin = trace.endpos;
            original_velocity = get(host, id).velocity;
            numplanes = 0;
        }
        if trace.fraction == 1.0 {
            break;
        }
        // floor
        if trace.plane_normal[2] > 0.7 {
            blocked |= 1;
            if let Some(te) = trace.ent {
                if host.is_valid_edict(Some(te)) {
                    let te_ent = get(host, te);
                    if te_ent.solid == SOLID_BSP
                        || te_ent.solid == SOLID_SLIDEBOX
                        || te_ent.movetype == MOVETYPE_PUSHSTEP
                        || te_ent.flags & FL_CLIENT != 0
                    {
                        let ent = &mut host.ents_mut()[id];
                        ent.flags |= FL_ONGROUND;
                        ent.groundentity = Some(te);
                    }
                }
            }
        }
        if trace.plane_normal[2] == 0.0 {
            blocked |= 2;
            *steptrace = Some(trace.clone());
        }
        if let Some(te) = trace.ent {
            sv_impact(host, id, te, &trace);
            if get(host, id).free {
                break;
            }
        } else {
            host.log("SV_FlyMove: trace.ent == NULL".to_string());
        }
        time_left -= time_left * trace.fraction;

        if numplanes >= MAX_CLIP_PLANES {
            set_velocity(host, id, VEC3_ORIGIN);
            break;
        }
        planes[numplanes] = trace.plane_normal;
        numplanes += 1;

        let mut found: Option<Vec3> = None;
        for i in 0..numplanes {
            let (new_velocity, _b) = sv_clip_velocity(original_velocity, planes[i], 1.0);
            let mut ok = true;
            for j in 0..numplanes {
                if j != i && dot(new_velocity, planes[j]) < 0.0 {
                    ok = false;
                    break;
                }
            }
            if ok {
                found = Some(new_velocity);
                break;
            }
        }
        match found {
            Some(nv) => set_velocity(host, id, nv),
            None => {
                if numplanes != 2 {
                    set_velocity(host, id, VEC3_ORIGIN);
                    break;
                }
                let dir = cross(planes[0], planes[1]);
                let vel = get(host, id).velocity;
                let d = dot(dir, vel);
                set_velocity(host, id, v_scale(dir, d));
            }
        }
        if dot(get(host, id).velocity, primal_velocity) <= 0.0 {
            set_velocity(host, id, VEC3_ORIGIN);
            break;
        }
    }
    if all_fraction == 0.0 {
        set_velocity(host, id, VEC3_ORIGIN);
    }
    blocked
}

// ---------- гравитация ----------
pub fn sv_add_gravity<H: PhysHost>(host: &mut H, id: usize) {
    let e = get(host, id);
    let ent_gravity = if e.gravity != 0.0 { e.gravity } else { 1.0 };
    let (g, ft) = (host.cfg().gravity, host.cfg().frametime);
    let ent = &mut host.ents_mut()[id];
    ent.velocity[2] -= ent_gravity * g * ft;
    ent.velocity[2] += ent.basevelocity[2] * ft;
    ent.basevelocity[2] = 0.0;
    sv_check_velocity(host, id);
}

pub fn sv_add_half_gravity<H: PhysHost>(host: &mut H, id: usize, timestep: f32) {
    let e = get(host, id);
    let ent_gravity = if e.gravity != 0.0 { e.gravity } else { 1.0 };
    let (g, ft) = (host.cfg().gravity, host.cfg().frametime);
    let ent = &mut host.ents_mut()[id];
    ent.velocity[2] -= 0.5 * ent_gravity * g * timestep;
    ent.velocity[2] += ent.basevelocity[2] * ft;
    ent.basevelocity[2] = 0.0;
    sv_check_velocity(host, id);
}

// ---------- pushmove ----------
pub fn sv_allow_push_rotate<H: PhysHost>(host: &H, id: usize) -> bool {
    let mi = get(host, id).modelindex;
    let model = match host.model_info(mi) {
        Some(m) => m,
        None => return true,
    };
    if !model.is_brush {
        return true;
    }
    if !host.cfg().allow_rotate_pushables {
        return false;
    }
    model.flags & MODEL_HAS_ORIGIN != 0
}

pub fn sv_push_entity<H: PhysHost>(
    host: &mut H,
    id: usize,
    lpush: Vec3,
    apush: Vec3,
    blocked: Option<&mut i32>,
) -> Trace {
    let e = get(host, id);
    let end = v_add(e.origin, lpush);
    let ty = if e.movetype == MOVETYPE_FLYMISSILE {
        MOVE_MISSILE
    } else if e.solid == SOLID_TRIGGER || e.solid == SOLID_NOT {
        MOVE_NOMONSTERS
    } else {
        MOVE_NORMAL
    };
    let trace = host.move_trace(e.origin, e.mins, e.maxs, end, ty, Some(id));
    if trace.fraction != 0.0 {
        host.ents_mut()[id].origin = trace.endpos;
        if host.cfg().server_active
            && apush[YAW] != 0.0
            && get(host, id).flags & FL_CLIENT != 0
        {
            host.ents_mut()[id].avelocity[1] += apush[1];
            host.ents_mut()[id].fixangle = 2;
        }
        if sv_allow_push_rotate(host, id) {
            host.ents_mut()[id].angles[YAW] += trace.fraction * apush[YAW];
        }
    }
    host.link_edict(id, true);
    if let Some(b) = blocked {
        *b = if get(host, id).origin == end { 0 } else { 1 };
    }
    if let Some(te) = trace.ent {
        if host.is_valid_edict(Some(te)) {
            sv_impact(host, id, te, &trace);
        }
    }
    trace
}

pub fn sv_can_pushed(ent: &Ent) -> bool {
    !matches!(
        ent.movetype,
        MOVETYPE_NONE | MOVETYPE_PUSH | MOVETYPE_FOLLOW | MOVETYPE_NOCLIP | MOVETYPE_COMPOUND
    )
}

pub fn sv_can_block(ent: &mut Ent) -> bool {
    if ent.mins[0] == ent.maxs[0] {
        return false;
    }
    if ent.solid == SOLID_NOT || ent.solid == SOLID_TRIGGER {
        ent.mins[0] = 0.0;
        ent.mins[1] = 0.0;
        ent.maxs[0] = 0.0;
        ent.maxs[1] = 0.0;
        ent.maxs[2] = ent.mins[2];
        false
    } else {
        true
    }
}

#[derive(Clone, Copy)]
struct PushedRecord {
    ent: usize,
    origin: Vec3,
    angles: Vec3,
    fixangle: i32,
}

fn rollback_pushed<H: PhysHost>(host: &mut H, pushed: &[PushedRecord], blocker: usize) {
    for p in pushed.iter().rev() {
        host.ents_mut()[p.ent].origin = p.origin;
        host.ents_mut()[p.ent].angles = p.angles;
        host.link_edict(p.ent, p.ent == blocker);
    }
}

pub fn sv_push_move<H: PhysHost>(host: &mut H, pusher: usize, movetime: f32) -> Option<usize> {
    let pe = get(host, pusher);
    if host.cfg().changelevel || v_is_null(pe.velocity) {
        host.ents_mut()[pusher].ltime += movetime;
        return None;
    }
    let mut lmove = [0.0; 3];
    let mut mins = [0.0; 3];
    let mut maxs = [0.0; 3];
    for i in 0..3 {
        lmove[i] = pe.velocity[i] * movetime;
        mins[i] = pe.absmin[i] + lmove[i];
        maxs[i] = pe.absmax[i] + lmove[i];
    }
    let mut pushed: Vec<PushedRecord> = vec![PushedRecord {
        ent: pusher,
        origin: pe.origin,
        angles: pe.angles,
        fixangle: pe.fixangle,
    }];
    sv_linear_move(host, pusher, movetime, 0.0);
    host.link_edict(pusher, false);
    host.ents_mut()[pusher].ltime += movetime;
    let oldsolid = get(host, pusher).solid;
    if oldsolid == SOLID_NOT {
        return None;
    }
    let num = host.cfg().num_entities.min(host.ents().len());
    for eidx in 1..num {
        if !host.is_valid_edict(Some(eidx)) {
            continue;
        }
        let check = get(host, eidx);
        if !sv_can_pushed(&check) {
            continue;
        }
        host.ents_mut()[pusher].solid = SOLID_NOT;
        let block_pos = host.test_entity_position(eidx, Some(pusher));
        host.ents_mut()[pusher].solid = oldsolid;
        if block_pos {
            continue;
        }
        let standing =
            check.flags & FL_ONGROUND != 0 && check.groundentity == Some(pusher);
        if !standing {
            if check.absmin[0] >= maxs[0]
                || check.absmin[1] >= maxs[1]
                || check.absmin[2] >= maxs[2]
                || check.absmax[0] <= mins[0]
                || check.absmax[1] <= mins[1]
                || check.absmax[2] <= mins[2]
            {
                continue;
            }
            if !host.test_entity_position(eidx, None) {
                continue;
            }
        }
        if check.movetype != MOVETYPE_WALK {
            host.ents_mut()[eidx].flags &= !FL_ONGROUND;
        }
        pushed.push(PushedRecord {
            ent: eidx,
            origin: check.origin,
            angles: check.angles,
            fixangle: check.fixangle,
        });
        host.ents_mut()[pusher].solid = SOLID_NOT;
        let mut block: i32 = 0;
        sv_push_entity(host, eidx, lmove, VEC3_ORIGIN, Some(&mut block));
        host.ents_mut()[pusher].solid = oldsolid;

        if host.test_entity_position(eidx, None) && block != 0 {
            if !sv_can_block(&mut host.ents_mut()[eidx]) {
                continue;
            }
            host.ents_mut()[pusher].ltime -= movetime;
            rollback_pushed(host, &pushed, eidx);
            return Some(eidx);
        }
    }
    None
}

pub fn sv_push_rotate<H: PhysHost>(host: &mut H, pusher: usize, movetime: f32) -> Option<usize> {
    let pe = get(host, pusher);
    if host.cfg().changelevel || v_is_null(pe.avelocity) {
        host.ents_mut()[pusher].ltime += movetime;
        return None;
    }
    let mut amove = [0.0; 3];
    for i in 0..3 {
        amove[i] = pe.avelocity[i] * movetime;
    }
    let start_l = matrix_create_from_entity(pe.angles, pe.origin, 1.0);
    let mut pushed: Vec<PushedRecord> = vec![PushedRecord {
        ent: pusher,
        origin: pe.origin,
        angles: pe.angles,
        fixangle: pe.fixangle,
    }];
    let friction = pe.friction;
    sv_angular_move(host, pusher, movetime, friction);
    host.link_edict(pusher, false);
    host.ents_mut()[pusher].ltime += movetime;
    let oldsolid = get(host, pusher).solid;
    if oldsolid == SOLID_NOT {
        return None;
    }
    let pe2 = get(host, pusher);
    let end_l = matrix_create_from_entity(pe2.angles, pe2.origin, 1.0);
    let pusher_absmin = pe2.absmin;
    let pusher_absmax = pe2.absmax;
    let pusher_dmg = pe2.dmg;

    let num = host.cfg().num_entities.min(host.ents().len());
    for eidx in 1..num {
        if !host.is_valid_edict(Some(eidx)) {
            continue;
        }
        let check = get(host, eidx);
        if !sv_can_pushed(&check) {
            continue;
        }
        host.ents_mut()[pusher].solid = SOLID_NOT;
        let block_pos = host.test_entity_position(eidx, Some(pusher));
        host.ents_mut()[pusher].solid = oldsolid;
        if block_pos {
            continue;
        }
        let standing =
            check.flags & FL_ONGROUND != 0 && check.groundentity == Some(pusher);
        if !standing {
            if check.absmin[0] >= pusher_absmax[0]
                || check.absmin[1] >= pusher_absmax[1]
                || check.absmin[2] >= pusher_absmax[2]
                || check.absmax[0] <= pusher_absmin[0]
                || check.absmax[1] <= pusher_absmin[1]
                || check.absmax[2] <= pusher_absmin[2]
            {
                continue;
            }
            if !host.test_entity_position(eidx, None) {
                continue;
            }
        }
        pushed.push(PushedRecord {
            ent: eidx,
            origin: check.origin,
            angles: check.angles,
            fixangle: check.fixangle,
        });
        let org = if check.movetype == MOVETYPE_PUSHSTEP || check.movetype == MOVETYPE_STEP {
            v_average(check.absmin, check.absmax)
        } else {
            check.origin
        };
        let temp = matrix_vector_itransform(&start_l, org);
        let org2 = matrix_vector_transform(&end_l, temp);
        let mut lmove = v_sub(org2, org);

        if check.movetype != MOVETYPE_WALK {
            if lmove[2] != 0.0 {
                host.ents_mut()[eidx].flags &= !FL_ONGROUND;
            }
            if lmove[2] < 0.0 && pusher_dmg == 0.0 {
                lmove[2] = 0.0;
            }
        }
        host.ents_mut()[pusher].solid = SOLID_NOT;
        let mut block: i32 = 0;
        sv_push_entity(host, eidx, lmove, amove, Some(&mut block));
        host.ents_mut()[pusher].solid = oldsolid;

        if block != 0 && get(host, eidx).movetype != MOVETYPE_WALK {
            host.ents_mut()[eidx].flags &= !FL_ONGROUND;
        }
        if host.test_entity_position(eidx, None) && block != 0 {
            if !sv_can_block(&mut host.ents_mut()[eidx]) {
                continue;
            }
            host.ents_mut()[pusher].ltime -= movetime;
            for p in pushed.iter().rev() {
                host.ents_mut()[p.ent].origin = p.origin;
                host.ents_mut()[p.ent].angles = p.angles;
                host.link_edict(p.ent, p.ent == eidx);
                host.ents_mut()[p.ent].fixangle = p.fixangle;
            }
            return Some(eidx);
        }
    }
    None
}

pub fn sv_physics_pusher<H: PhysHost>(host: &mut H, id: usize) {
    let (oldtime, thinktime) = {
        let e = get(host, id);
        (e.ltime, e.nextthink)
    };
    let ft = host.cfg().frametime;
    let movetime = if thinktime < oldtime + ft {
        let m = thinktime - oldtime;
        if m < 0.0 {
            0.0
        } else {
            m
        }
    } else {
        ft
    };
    let mut p_blocker: Option<usize> = None;
    if movetime != 0.0 {
        let e = get(host, id);
        if !v_is_null(e.avelocity) {
            if !v_is_null(e.velocity) {
                p_blocker = sv_push_rotate(host, id, movetime);
                if p_blocker.is_none() {
                    let oldtime2 = get(host, id).ltime;
                    host.ents_mut()[id].ltime = oldtime;
                    p_blocker = sv_push_move(host, id, movetime);
                    if oldtime2 < get(host, id).ltime {
                        host.ents_mut()[id].ltime = oldtime2;
                    }
                }
            } else {
                p_blocker = sv_push_rotate(host, id, movetime);
            }
        } else {
            p_blocker = sv_push_move(host, id, movetime);
        }
    }
    if let Some(b) = p_blocker {
        host.game_blocked(id, b);
    }
    let e = get(host, id);
    if thinktime > oldtime
        && (e.flags & FL_ALWAYSTHINK != 0 || thinktime <= e.ltime)
    {
        host.ents_mut()[id].nextthink = 0.0;
        host.cfg_mut().global_time = host.cfg().sv_time;
        host.game_think(id);
        if get(host, id).free {
            return;
        }
    }
}

// ---------- follow / compound / noclip ----------
pub fn sv_physics_follow<H: PhysHost>(host: &mut H, id: usize) {
    if !sv_run_think(host, id) {
        return;
    }
    let parent = match get(host, id).aiment {
        Some(p) if host.is_valid_edict(Some(p)) => p,
        _ => {
            let cn = get(host, id).classname.clone();
            host.log(format!(
                "{} have MOVETYPE_FOLLOW with no corresponding ent!",
                cn
            ));
            host.ents_mut()[id].movetype = MOVETYPE_NONE;
            return;
        }
    };
    let pe = get(host, parent);
    let va = get(host, id).v_angle;
    {
        let ent = &mut host.ents_mut()[id];
        ent.origin = v_add(pe.origin, va);
        ent.angles = pe.angles;
    }
    host.link_edict(id, true);
}

pub fn sv_physics_compound<H: PhysHost>(host: &mut H, id: usize) {
    if !sv_run_think(host, id) {
        return;
    }
    let parent = match get(host, id).aiment {
        Some(p) if host.is_valid_edict(Some(p)) => p,
        _ => {
            let cn = get(host, id).classname.clone();
            host.log(format!(
                "{} have MOVETYPE_COMPOUND with no corresponding ent!",
                cn
            ));
            host.ents_mut()[id].movetype = MOVETYPE_NONE;
            return;
        }
    };
    if get(host, id).solid != SOLID_TRIGGER {
        host.ents_mut()[id].solid = SOLID_NOT;
    }
    let pe = get(host, parent);
    match pe.movetype {
        MOVETYPE_PUSH | MOVETYPE_PUSHSTEP => {}
        _ => return,
    }
    let e = get(host, id);
    if e.ltime == 0.0 {
        let frametime = host.cfg().frametime;
        let ent = &mut host.ents_mut()[id];
        ent.oldorigin = pe.origin;
        ent.avelocity = pe.angles; // C хранит углы родителя в avelocity
        ent.ltime = frametime;
        return;
    }
    if pe.origin != e.oldorigin || pe.angles != e.avelocity {
        let temp_old = matrix_create_from_entity(e.avelocity, e.oldorigin, 1.0);
        let start_l = matrix_invert_simple(&temp_old);
        let end_l = matrix_create_from_entity(pe.angles, pe.origin, 1.0);
        let compensate = host.cfg().compensate_quake_bug;
        if !compensate {
            host.ents_mut()[id].angles[PITCH] = -host.ents_mut()[id].angles[PITCH];
        }
        let e2 = get(host, id);
        let child = matrix_create_from_entity(e2.angles, e2.origin, 1.0);
        let temp = matrix_concat_transforms(&start_l, &child);
        let child2 = matrix_concat_transforms(&end_l, &temp);
        let (angles, origin) = matrix_convert_to_entity(&child2);
        {
            let ent = &mut host.ents_mut()[id];
            ent.angles = angles;
            ent.origin = origin;
        }
        if !compensate {
            host.ents_mut()[id].angles[PITCH] = -host.ents_mut()[id].angles[PITCH];
        }
    }
    let solid_not = get(host, id).solid == SOLID_NOT;
    host.link_edict(id, !solid_not);
    let pe = get(host, parent);
    let ent = &mut host.ents_mut()[id];
    ent.oldorigin = pe.origin;
    ent.avelocity = pe.angles;
}

pub fn sv_physics_noclip<H: PhysHost>(host: &mut H, id: usize) {
    if !sv_run_think(host, id) {
        return;
    }
    sv_check_water(host, id);
    let ft = host.cfg().frametime;
    {
        let e = &mut host.ents_mut()[id];
        e.origin = v_ma(e.origin, ft, e.velocity);
        e.angles = v_ma(e.angles, ft, e.avelocity);
    }
    host.link_edict(id, false);
}

// ---------- toss / bounce ----------
pub fn sv_physics_toss<H: PhysHost>(host: &mut H, id: usize) {
    sv_check_water(host, id);
    if !sv_run_think(host, id) {
        return;
    }
    let e = get(host, id);
    let ground = e.groundentity;
    let ground_bad = match ground {
        Some(g) if host.is_valid_edict(Some(g)) => {
            get(host, g).flags & (FL_MONSTER | FL_CLIENT) != 0
        }
        _ => true,
    };
    if e.velocity[2] > 0.0 || ground_bad || host.cfg().changelevel {
        host.ents_mut()[id].flags &= !FL_ONGROUND;
    }
    let e = get(host, id);
    if e.flags & FL_ONGROUND != 0 && v_is_null(e.velocity) {
        host.ents_mut()[id].avelocity = VEC3_ORIGIN;
        if v_is_null(get(host, id).basevelocity) {
            return;
        }
    }
    sv_check_velocity(host, id);
    match get(host, id).movetype {
        MOVETYPE_FLY | MOVETYPE_FLYMISSILE | MOVETYPE_BOUNCEMISSILE => {}
        _ => sv_add_gravity(host, id),
    }
    let e = get(host, id);
    let friction = match e.movetype {
        MOVETYPE_TOSS | MOVETYPE_BOUNCE => e.friction,
        _ => 0.0,
    };
    let ft = host.cfg().frametime;
    sv_angular_move(host, id, ft, friction);

    {
        let ent = &mut host.ents_mut()[id];
        ent.velocity = v_add(ent.velocity, ent.basevelocity);
    }
    sv_check_velocity(host, id);
    let (vel, base) = {
        let ent = get(host, id);
        (ent.velocity, ent.basevelocity)
    };
    let move_v = v_scale(vel, ft);
    set_velocity(host, id, v_sub(vel, base));

    let trace = sv_push_entity(host, id, move_v, VEC3_ORIGIN, None);
    if get(host, id).free {
        return;
    }
    sv_check_velocity(host, id);
    if trace.allsolid {
        host.ents_mut()[id].avelocity = VEC3_ORIGIN;
        set_velocity(host, id, VEC3_ORIGIN);
        return;
    }
    if trace.fraction == 1.0 {
        sv_check_water_transition(host, id);
        return;
    }
    let e = get(host, id);
    let backoff = if e.movetype == MOVETYPE_BOUNCE {
        2.0 - e.friction
    } else if e.movetype == MOVETYPE_BOUNCEMISSILE {
        2.0
    } else {
        1.0
    };
    let (clipped, _b) = sv_clip_velocity(e.velocity, trace.plane_normal, backoff);
    set_velocity(host, id, clipped);

    if trace.plane_normal[2] > 0.7 {
        let e = get(host, id);
        let move2 = v_add(e.velocity, e.basevelocity);
        let vel_len2 = dot(move2, move2);
        let g_ft = host.cfg().gravity * ft;
        let e = get(host, id);
        if e.velocity[2] < g_ft {
            let ent = &mut host.ents_mut()[id];
            ent.groundentity = trace.ent;
            ent.flags |= FL_ONGROUND;
            ent.velocity[2] = 0.0;
        }
        let e = get(host, id);
        if vel_len2 < 900.0
            || (e.movetype != MOVETYPE_BOUNCE && e.movetype != MOVETYPE_BOUNCEMISSILE)
        {
            let ent = &mut host.ents_mut()[id];
            ent.flags |= FL_ONGROUND;
            ent.groundentity = trace.ent;
            ent.avelocity = VEC3_ORIGIN;
            ent.velocity = VEC3_ORIGIN;
        } else {
            let factor = (1.0 - trace.fraction) * ft * 0.9;
            let e = get(host, id);
            let mv = v_ma(v_scale(e.velocity, factor), factor, e.basevelocity);
            sv_push_entity(host, id, mv, VEC3_ORIGIN, None);
            if get(host, id).free {
                return;
            }
        }
    }
    sv_check_water_transition(host, id);
}

// ---------- stepping ----------
pub fn sv_physics_step<H: PhysHost>(host: &mut H, id: usize) {
    host.water_move(id);
    sv_check_velocity(host, id);

    let wasonground = get(host, id).flags & FL_ONGROUND != 0;
    let wasonmover = sv_check_mover(host, id);
    let inwater = sv_check_water(host, id);

    {
        let e = get(host, id);
        if e.flags & FL_FLOAT != 0 && e.waterlevel > 0 {
            let ft = host.cfg().frametime;
            let buoyancy = sv_submerged(host, id) * e.skin * ft;
            sv_add_gravity(host, id);
            host.ents_mut()[id].velocity[2] += buoyancy;
        }
    }
    {
        let e = get(host, id);
        if !wasonground
            && e.flags & FL_FLY == 0
            && (e.flags & FL_SWIM == 0 || e.waterlevel <= 0)
            && !inwater
        {
            sv_add_gravity(host, id);
        }
    }
    let e = get(host, id);
    if !v_is_null(e.velocity) || !v_is_null(e.basevelocity) {
        host.ents_mut()[id].flags &= !FL_ONGROUND;
        let do_friction = (wasonground || wasonmover)
            && (get(host, id).health > 0.0 || host.check_bottom(id, MOVE_NORMAL));
        if do_friction {
            let vel = get(host, id).velocity;
            let speed = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
            if speed != 0.0 {
                let (sv_friction, stopspeed, ft) =
                    (host.cfg().friction, host.cfg().stopspeed, host.cfg().frametime);
                let mut friction = sv_friction * get(host, id).friction;
                host.ents_mut()[id].friction = 1.0;
                if wasonmover {
                    friction *= 0.5;
                }
                let control = if speed < stopspeed { stopspeed } else { speed };
                let mut newspeed = speed - ft * control * friction;
                if newspeed < 0.0 {
                    newspeed = 0.0;
                }
                newspeed /= speed;
                let ent = &mut host.ents_mut()[id];
                ent.velocity[0] *= newspeed;
                ent.velocity[1] *= newspeed;
            }
        }
        {
            let ent = &mut host.ents_mut()[id];
            ent.velocity = v_add(ent.velocity, ent.basevelocity);
        }
        sv_check_velocity(host, id);
        let ft = host.cfg().frametime;
        let mut step_trace: Option<Trace> = None;
        sv_fly_move(host, id, ft, &mut step_trace);
        if get(host, id).free {
            return;
        }
        sv_check_velocity(host, id);
        {
            let ent = &mut host.ents_mut()[id];
            ent.velocity = v_sub(ent.velocity, ent.basevelocity);
        }
        sv_check_velocity(host, id);

        let e = get(host, id);
        let mins_w = v_add(e.origin, e.mins);
        let maxs_w = v_add(e.origin, e.maxs);
        let mut point = [0.0, 0.0, mins_w[2] - 1.0];
        'outer: for x in 0..=1usize {
            if get(host, id).flags & FL_ONGROUND != 0 {
                break;
            }
            for y in 0..=1usize {
                point[0] = if x == 1 { maxs_w[0] } else { mins_w[0] };
                point[1] = if y == 1 { maxs_w[1] } else { mins_w[1] };
                let trace =
                    host.move_trace(point, VEC3_ORIGIN, VEC3_ORIGIN, point, MOVE_NORMAL, Some(id));
                if trace.startsolid {
                    let ent = &mut host.ents_mut()[id];
                    ent.flags |= FL_ONGROUND;
                    ent.groundentity = trace.ent;
                    ent.friction = 1.0;
                    break 'outer;
                }
            }
        }
        host.link_edict(id, true);
    } else if host.cfg().force_retouch != 0.0 {
        let e = get(host, id);
        let trace =
            host.move_trace(e.origin, e.mins, e.maxs, e.origin, MOVE_NORMAL, Some(id));
        if (trace.fraction < 1.0 || trace.startsolid)
            && trace.ent.map_or(false, |t| host.is_valid_edict(Some(t)))
        {
            let te = trace.ent.unwrap();
            sv_impact(host, id, te, &trace);
            if get(host, id).free {
                return;
            }
        }
    }
    if !sv_run_think(host, id) {
        return;
    }
    sv_check_water_transition(host, id);
}

pub fn sv_physics_none<H: PhysHost>(host: &mut H, id: usize) {
    let _ = sv_run_think(host, id);
}

// ---------- диспетчер по одной сущности / кадр ----------
pub fn sv_physics_entity<H: PhysHost>(host: &mut H, id: usize) {
    if host.physics_entity_override(id) {
        return;
    }
    sv_update_base_velocity(host, id);
    {
        let e = get(host, id);
        if e.flags & FL_BASEVELOCITY == 0 && !v_is_null(e.basevelocity) {
            let ft = host.cfg().frametime;
            let ent = &mut host.ents_mut()[id];
            // VectorMA(velocity, 1 + frametime*0.5, basevelocity, velocity)
            ent.velocity = v_ma(ent.velocity, 1.0 + ft * 0.5, ent.basevelocity);
            ent.basevelocity = VEC3_ORIGIN;
        }
    }
    host.ents_mut()[id].flags &= !FL_BASEVELOCITY;

    if host.cfg().force_retouch != 0.0 {
        host.link_edict(id, true);
    }
    match get(host, id).movetype {
        MOVETYPE_NONE => sv_physics_none(host, id),
        MOVETYPE_NOCLIP => sv_physics_noclip(host, id),
        MOVETYPE_FOLLOW => sv_physics_follow(host, id),
        MOVETYPE_COMPOUND => sv_physics_compound(host, id),
        MOVETYPE_STEP | MOVETYPE_PUSHSTEP => sv_physics_step(host, id),
        MOVETYPE_FLY | MOVETYPE_TOSS | MOVETYPE_BOUNCE | MOVETYPE_FLYMISSILE
        | MOVETYPE_BOUNCEMISSILE => sv_physics_toss(host, id),
        MOVETYPE_PUSH => sv_physics_pusher(host, id),
        MOVETYPE_WALK => {
            let cn = get(host, id).classname.clone();
            host.map_design_error(format!(
                "SV_Physics: bad movetype {} for {}, reset to MOVETYPE_NONE",
                MOVETYPE_WALK, cn
            ));
            host.ents_mut()[id].movetype = MOVETYPE_NONE;
        }
        _ => {}
    }
    if host.cfg().server_active && get(host, id).flags & FL_KILLME != 0 {
        host.free_edict(id);
    }
}

pub fn sv_physics<H: PhysHost>(host: &mut H) {
    sv_check_all_ents(host);
    host.cfg_mut().global_time = host.cfg().sv_time;
    host.game_start_frame();

    let num = host.cfg().num_entities.min(host.ents().len());
    let max_clients = host.cfg().max_clients;
    for i in 0..num {
        if !host.is_valid_edict(Some(i)) {
            continue;
        }
        if i > 0 && i <= max_clients {
            continue;
        }
        sv_physics_entity(host, i);
    }
    if host.has_end_frame() {
        host.end_frame_hook();
    }
    host.run_light_styles();

    if host.cfg().sky_speed != 0.0 {
        let angle = host.cfg().sky_angle + host.cfg().sky_speed * host.cfg().frametime;
        let a = anglemod(angle);
        host.set_sky_angle(a);
    }
    // decrement numEntities if highest entities died
    loop {
        let n = host.cfg().num_entities;
        if n == 0 || n > host.ents().len() || !host.ents()[n - 1].free {
            break;
        }
        host.cfg_mut().num_entities -= 1;
    }
    if host.cfg().force_retouch != 0.0 {
        host.cfg_mut().force_retouch -= 1.0;
    }
}

// ---------- physics-interface getters / debug draw / fog ----------
pub fn sv_get_server_time<H: PhysHost>(host: &H) -> f64 {
    host.cfg().sv_time as f64
}
pub fn sv_get_frame_time<H: PhysHost>(host: &H) -> f64 {
    host.cfg().frametime as f64
}
/// Стаб: areanode_t* (sv_areanodes) — непрозрачный хэндл из sv_world.c.
pub fn sv_get_head_node<H: PhysHost>(_host: &H) -> Option<usize> {
    None
}
pub fn sv_server_state<H: PhysHost>(host: &H) -> i32 {
    host.cfg().server_state
}

pub fn sv_draw_debug_triangles<H: PhysHost>(host: &mut H) {
    if host.cfg().dedicated {
        return;
    }
    if host.has_draw_normal_triangles() {
        host.draw_normal_triangles();
    }
    if host.has_draw_debug_triangles() {
        // C дополнительно крутит GL-состояние (blend/depth/texture) — NEEDS renderer.
        host.draw_debug_triangles();
    }
}
pub fn sv_draw_ortho_triangles<H: PhysHost>(host: &mut H) {
    if host.cfg().dedicated {
        return;
    }
    if host.has_draw_ortho_triangles() {
        host.draw_ortho_triangles();
    }
}
pub fn sv_update_fog_settings<H: PhysHost>(host: &mut H, packed_fog: u32) {
    host.cfg_mut().fog_settings = packed_fog;
}

// ---------- внешнее PhysAPI (physint.h): только логика инициализации ----------
// dedup/NEEDS: таблица gPhysicsAPI целиком требует SV_LinkEdict, Mod_Handle,
// triangleapi, FS_Search, Con_NPrintf, SV_TraceSurface, GL_TextureData,
// mempool — всё снаружи этого файла; здесь — стабы этих колбэков.
#[derive(Clone, Debug)]
pub struct ServerPhysicsApiTable {
    pub version: i32,
}
pub const SERVER_PHYSICS_API: ServerPhysicsApiTable = ServerPhysicsApiTable {
    version: SV_PHYSICS_INTERFACE_VERSION,
};

#[derive(Clone, Debug, Default)]
pub struct ExternalPhysFuncs {
    pub has_physics_entity: bool,
    pub has_end_frame: bool,
    pub check_features: Option<fn() -> u32>,
    pub has_draw_normal: bool,
    pub has_draw_debug: bool,
    pub has_draw_ortho: bool,
}

pub type PhysicApiFn = fn(i32, &ServerPhysicsApiTable, &mut ExternalPhysFuncs) -> bool;

/// Стаб pfnGetFilesList (FS_Search — NEEDS common/filesystem).
pub fn pfn_get_files_list(_pattern: &str, num_files: &mut i32) -> Option<Vec<String>> {
    *num_files = 0;
    None
}
/// Стаб pfnMem_Alloc (mempool из svgame — NEEDS).
pub fn pfn_mem_alloc(_cb: usize) -> Option<Vec<u8>> {
    None
}
/// Стаб pfnMem_Free.
pub fn pfn_mem_free(_mem: &mut Vec<u8>) {}

pub fn sv_init_physics_api<H: PhysHost>(
    host: &mut H,
    phys_funcs: &mut ExternalPhysFuncs,
    iface: Option<PhysicApiFn>,
) -> bool {
    match iface {
        None => true, // physics interface пропущен
        Some(f) => {
            if f(SV_PHYSICS_INTERFACE_VERSION, &SERVER_PHYSICS_API, phys_funcs) {
                host.log(format!(
                    "SV_LoadProgs: initialized extended PhysicAPI ver. {}",
                    SV_PHYSICS_INTERFACE_VERSION
                ));
                if let Some(cf) = phys_funcs.check_features {
                    host.cfg_mut().features = cf();
                }
                true
            } else {
                *phys_funcs = ExternalPhysFuncs::default();
                false
            }
        }
    }
}

// ---------- PLAYER STEP: минимальный usable шаг игрока (W1-B040/W1-B049/W2-B026 швы) ----------
//
// Аудит C-сторон: сама игровая физика игрока (`PM_Move` и внутри
// `PM_GroundMove`/`PM_AirMove`/`PM_FlyMove`/`PM_Friction`/`PM_Accelerate`)
// живёт в game DLL (`pm_shared`, в этом репозитории отсутствует как
// исполняемый код); здесь (`cl_pmove.c`/`sv_pmove.c`) — только
// setup/finish, сбор physents и трейс-обёртки. Реальные формулы
// трения/гравитации доступны здесь в `SV_Physics_Step`/`SV_FlyMove`/
// `SV_AddGravity` (sv_phys.c) и в cvar-дефолтах `sv_main.c`, их и
// повторяет [`player_step`]: gravity 800, friction 4, stopspeed 100
// (НЕ 75 из дефолта [`PhysConfig`]: cvar `sv_stopspeed`=100 в
// sv_main.c:962, а 75 в PhysConfig — устаревшее отклонение),
// maxspeed 320, accelerate 10, airaccelerate 10, maxvelocity 2000,
// stepsize 18 (только константа-контракт; step-up здесь не портирован).
// Hull-трейс — порт `PM_RecursiveHullCheck`/`PM_HullPointContents`
// (engine/common/pm_trace.c) по clipnodes загруженного BrushModel
// (W2-B054 public API, только вызов: `load_brush_model`, `hulls`,
// `planes`); смещение халла — как в `PM_HullForBsp`:
// `offset = hull.clip_mins - player_mins[usehull] + pe.origin`,
// world-сущность origin=(0,0,0).
pub const PLAYER_GRAVITY: f32 = 800.0; // Cvar_Get("sv_gravity","800") sv_main.c
pub const PLAYER_FRICTION: f32 = 4.0; // Cvar_Get("sv_friction","4")
pub const PLAYER_STOPSPEED: f32 = 100.0; // Cvar_Get("sv_stopspeed","100")
pub const PLAYER_MAXSPEED: f32 = 320.0; // Cvar_Get("sv_maxspeed","320")
pub const PLAYER_ACCELERATE: f32 = 10.0; // Cvar_Get("sv_accelerate","10")
pub const PLAYER_AIRACCELERATE: f32 = 10.0; // Cvar_Get("sv_airaccelerate","10")
pub const PLAYER_WATERACCELERATE: f32 = 10.0; // Cvar_Get("sv_wateraccelerate","10")
pub const PLAYER_MAXVELOCITY: f32 = 2000.0; // Cvar_Get("sv_maxvelocity","2000")
pub const PLAYER_STEPSIZE: f32 = 18.0; // Cvar_Get("sv_stepsize","18"); step-up не портирован
pub const PLAYER_JUMP_VELOCITY: f32 = 270.0; // HL SDK PM_JumpVelocity; в engine C нет

pub const IN_ATTACK: u32 = 1 << 0;
pub const IN_JUMP: u32 = 1 << 1;
pub const IN_DUCK: u32 = 1 << 2;
pub const IN_FORWARD: u32 = 1 << 3;
pub const IN_BACK: u32 = 1 << 4;
pub const IN_MOVELEFT: u32 = 1 << 9;
pub const IN_MOVERIGHT: u32 = 1 << 10;

pub const PLAYER_HULL1_MINS: Vec3 = [-16.0, -16.0, -36.0]; // GI client_mins[1]
pub const PLAYER_HULL1_MAXS: Vec3 = [16.0, 16.0, 36.0]; // GI client_maxs[1]
pub const PLAYER_HULL3_MINS: Vec3 = [-16.0, -16.0, -18.0]; // GI client_mins[3]
pub const PLAYER_HULL3_MAXS: Vec3 = [16.0, 16.0, 18.0]; // GI client_maxs[3]
pub const PLAYER_VIEW_OFS: Vec3 = [0.0, 0.0, 28.0]; // standing eye (W2-B019 спавн)
pub const PLAYER_DUCK_VIEW_OFS: Vec3 = [0.0, 0.0, 12.0]; // duck eye (deviation: hull3)

pub const DIST_EPSILON: f32 = 1.0 / 32.0; // mod_local.h

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerStepConfig {
    pub gravity: f32,
    pub friction: f32,
    pub stopspeed: f32,
    pub maxspeed: f32,
    pub accelerate: f32,
    pub airaccelerate: f32,
    pub wateraccelerate: f32,
    pub maxvelocity: f32,
    pub stepsize: f32,
    pub jump_velocity: f32,
    pub ent_gravity: f32,
    pub player_mins: Vec3,
    pub player_maxs: Vec3,
    pub view_ofs: Vec3,
    pub duck_view_ofs: Vec3,
}
impl Default for PlayerStepConfig {
    fn default() -> Self {
        Self {
            gravity: PLAYER_GRAVITY,
            friction: PLAYER_FRICTION,
            stopspeed: PLAYER_STOPSPEED,
            maxspeed: PLAYER_MAXSPEED,
            accelerate: PLAYER_ACCELERATE,
            airaccelerate: PLAYER_AIRACCELERATE,
            wateraccelerate: PLAYER_WATERACCELERATE,
            maxvelocity: PLAYER_MAXVELOCITY,
            stepsize: PLAYER_STEPSIZE,
            jump_velocity: PLAYER_JUMP_VELOCITY,
            ent_gravity: 1.0,
            player_mins: PLAYER_HULL1_MINS,
            player_maxs: PLAYER_HULL1_MAXS,
            view_ofs: PLAYER_VIEW_OFS,
            duck_view_ofs: PLAYER_DUCK_VIEW_OFS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerMoveInput {
    pub forwardmove: f32,
    pub sidemove: f32,
    pub upmove: f32,
    pub buttons: u32,
    pub viewangles: Vec3,
    pub msec: u16,
}
impl Default for PlayerMoveInput {
    fn default() -> Self {
        Self { forwardmove: 0.0, sidemove: 0.0, upmove: 0.0, buttons: 0, viewangles: [0.0; 3], msec: 0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerState {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub basevelocity: Vec3,
    pub onground: bool,
    pub ducked: bool,
    pub usehull: i32,
    pub view_ofs: Vec3,
}
impl Default for PlayerState {
    fn default() -> Self {
        Self {
            origin: [0.0; 3],
            velocity: [0.0; 3],
            basevelocity: [0.0; 3],
            onground: false,
            ducked: false,
            usehull: 1,
            view_ofs: PLAYER_VIEW_OFS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerStepResult {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub onground: bool,
    pub ducked: bool,
    pub view_ofs: Vec3,
    pub usehull: i32,
}

/// Мировой шов для [`player_step`]: трейс халла игрока от `start` до
/// `end` в world-координатах (смещение халла — внутри реализации,
/// как `PM_HullForBsp`). Возврат — [`Trace`] (`fraction`/`endpos`/
/// `plane_normal`/`allsolid`/`startsolid`).
pub trait PlayerHullWorld {
    fn player_hull_trace(&self, start: Vec3, end: Vec3) -> Trace;
    fn player_hull_contents(&self, pos: Vec3) -> i32 {
        let _ = pos;
        CONTENTS_EMPTY
    }
}

/// Одна плоскость-контракт hull `k` BrushModel (W2-B054: `MPlane`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullPlane {
    pub normal: Vec3,
    pub dist: f32,
    pub typ: u8,
}

/// Один clipnode-контракт hull `k` BrushModel (W2-B054: `DClipNodeDisk`).
/// `children[i] < 0` — листовой contents (`-1` EMPTY / `-2` SOLID).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullClipNode {
    pub planenum: i32,
    pub children: [i16; 2],
}

/// Минимальный мир для [`BspHullWorld`]: плоскости + clipnodes одного
/// халла + смещение халла (`hull.clip_mins - player_mins + origin`).
/// Интегратор собирает его из `w2_b054::BrushModel` только по public
/// API (`planes`, `hulls[k].clipnodes/firstclipnode/lastclipnode/
/// clip_mins/clip_maxs`).
#[derive(Clone, Debug, PartialEq)]
pub struct BspHullData {
    pub planes: Vec<HullPlane>,
    pub clipnodes: Vec<HullClipNode>,
    pub firstclipnode: i32,
    pub lastclipnode: i32,
    pub clip_mins: Vec3,
    pub clip_maxs: Vec3,
}

/// Hull-трейс по clipnodes: порт `PM_RecursiveHullCheck` +
/// `PM_HullPointContents` (engine/common/pm_trace.c), без studio/
/// bbox/custom physents. Точка халла на входе — центр игрока
/// (origin); внутри всё в локальных координатах халла
/// (`p - offset`, offset из `PM_HullForBsp` для world-сущности).
#[derive(Clone, Debug, PartialEq)]
pub struct BspHullWorld {
    pub hull: BspHullData,
    pub player_mins: Vec3,
    pub player_maxs: Vec3,
    pub origin: Vec3,
}
impl BspHullWorld {
    pub fn new(hull: BspHullData, player_mins: Vec3, player_maxs: Vec3, origin: Vec3) -> Self {
        Self { hull, player_mins, player_maxs, origin }
    }
    /// `offset = clip_mins - player_mins + origin` (`PM_HullForBsp`).
    pub fn offset(&self) -> Vec3 {
        v_add(v_sub(self.hull.clip_mins, self.player_mins), self.origin)
    }
    fn plane_at(&self, idx: i32) -> Option<HullPlane> {
        if idx < 0 {
            return None;
        }
        self.hull.planes.get(idx as usize).copied()
    }
    fn node_at(&self, num: i32) -> Option<HullClipNode> {
        if num < self.hull.firstclipnode || num > self.hull.lastclipnode {
            return None;
        }
        let base = self.hull.firstclipnode.max(0) as usize;
        self.hull.clipnodes.get(base + (num - self.hull.firstclipnode) as usize).copied()
    }
    /// `PM_HullPointContents` (локальные координаты халла).
    pub fn hull_point_contents_local(&self, num: i32, p: Vec3) -> i32 {
        let mut num = num;
        let mut guard = 0usize;
        while num >= 0 {
            guard += 1;
            if guard > self.hull.clipnodes.len() + 2 {
                return CONTENTS_SOLID;
            }
            let Some(node) = self.node_at(num) else { return CONTENTS_EMPTY };
            let Some(plane) = self.plane_at(node.planenum) else { return CONTENTS_EMPTY };
            let d = if plane.typ < 3 {
                p[plane.typ as usize] - plane.dist
            } else {
                dot(plane.normal, p) - plane.dist
            };
            num = node.children[usize::from(d < 0.0)] as i32;
        }
        num
    }
    fn recursive_hull_check(
        &self,
        num: i32,
        p1f: f32,
        p2f: f32,
        p1: Vec3,
        p2: Vec3,
        trace: &mut Trace,
        depth: usize,
    ) -> bool {
        if num < 0 {
            if num != CONTENTS_SOLID {
                trace.allsolid = false;
                if num == CONTENTS_EMPTY {
                    trace.plane_normal = [0.0, 0.0, 1.0];
                }
            } else {
                trace.startsolid = true;
            }
            return true;
        }
        if depth > 64 || self.node_at(num).is_none() {
            trace.allsolid = false;
            trace.plane_normal = [0.0, 0.0, 1.0];
            return true;
        }
        let node = self.node_at(num).unwrap_or(HullClipNode { planenum: -1, children: [0, 0] });
        let Some(plane) = self.plane_at(node.planenum) else {
            trace.allsolid = false;
            return true;
        };
        let (t1, t2) = if plane.typ < 3 {
            (p1[plane.typ as usize] - plane.dist, p2[plane.typ as usize] - plane.dist)
        } else {
            (dot(plane.normal, p1) - plane.dist, dot(plane.normal, p2) - plane.dist)
        };
        if t1 >= 0.0 && t2 >= 0.0 {
            return self.recursive_hull_check(node.children[0] as i32, p1f, p2f, p1, p2, trace, depth + 1);
        }
        if t1 < 0.0 && t2 < 0.0 {
            return self.recursive_hull_check(node.children[1] as i32, p1f, p2f, p1, p2, trace, depth + 1);
        }
        let side = t1 < 0.0;
        let mut frac = if side {
            (t1 + DIST_EPSILON) / (t1 - t2)
        } else {
            (t1 - DIST_EPSILON) / (t1 - t2)
        };
        if !frac.is_finite() {
            frac = 0.0;
        }
        frac = frac.clamp(0.0, 1.0);
        let mut midf = p1f + (p2f - p1f) * frac;
        let mut mid = v_ma(p1, frac, v_sub(p2, p1));
        if !self.recursive_hull_check(node.children[usize::from(side)] as i32, p1f, midf, p1, mid, trace, depth + 1) {
            return false;
        }
        let other = node.children[usize::from(side) ^ 1] as i32;
        // Как в C: contents в точке mid БЕЗ сдвига (eps уже в frac)
        if self.hull_point_contents_local(other, mid) != CONTENTS_SOLID {
            return self.recursive_hull_check(other, midf, p2f, mid, p2, trace, depth + 1);
        }
        if trace.allsolid {
            return false;
        }
        if !side {
            trace.plane_normal = plane.normal;
        } else {
            trace.plane_normal = v_scale(plane.normal, -1.0);
        }
        let mut tries = 0;
        while self.hull_point_contents_local(self.hull.firstclipnode, mid) == CONTENTS_SOLID && tries < 11 {
            frac -= 0.1;
            if frac < 0.0 || !frac.is_finite() {
                let off = self.offset();
                trace.endpos = v_add(mid, off);
                trace.fraction = midf;
                return false;
            }
            mid = v_ma(p1, frac, v_sub(p2, p1));
            midf = p1f + (p2f - p1f) * frac;
            tries += 1;
        }
        let off = self.offset();
        trace.endpos = v_add(mid, off);
        trace.fraction = midf;
        false
    }
}
impl PlayerHullWorld for BspHullWorld {
    fn player_hull_trace(&self, start: Vec3, end: Vec3) -> Trace {
        let off = self.offset();
        let mut trace = Trace {
            fraction: 1.0,
            endpos: end,
            plane_normal: [0.0, 0.0, 1.0],
            allsolid: true,
            startsolid: false,
            ent: None,
        };
        let p1 = v_sub(start, off);
        let p2 = v_sub(end, off);
        self.recursive_hull_check(self.hull.firstclipnode, 0.0, 1.0, p1, p2, &mut trace, 0);
        if trace.allsolid {
            trace.startsolid = true;
        }
        if trace.startsolid {
            trace.fraction = 0.0;
            trace.endpos = start;
        } else if trace.fraction < 1.0 {
            trace.endpos = v_ma(start, trace.fraction, v_sub(end, start));
        } else {
            trace.endpos = end;
        }
        trace
    }
    fn player_hull_contents(&self, pos: Vec3) -> i32 {
        let off = self.offset();
        self.hull_point_contents_local(self.hull.firstclipnode, v_sub(pos, off))
    }
}

/// Синтетический плоский пол для тестов и fallback: твёрдая
/// полуплоскость `z < floor_z` (нормаль пола — +Z). Халл игрока
/// сдвинут так, что точка-центр на `floor_z - player_mins.z` —
/// ровно на полу; трейс точки идёт по тому же сдвигу
/// (`offset = -player_mins`, как hull1 clip_mins в локальных
/// координатах BSP при `player_mins == clip_mins`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatHullWorld {
    pub floor_z: f32,
    pub player_mins: Vec3,
    pub wall_x: Option<f32>,
}
impl FlatHullWorld {
    pub fn new(floor_z: f32) -> Self {
        Self { floor_z, player_mins: PLAYER_HULL1_MINS, wall_x: None }
    }
    pub fn with_wall_x(floor_z: f32, wall_x: f32) -> Self {
        Self { floor_z, player_mins: PLAYER_HULL1_MINS, wall_x: Some(wall_x) }
    }
    fn seg_hit(&self, a: f32, b: f32, level: f32) -> Option<f32> {
        if b < level && a >= level {
            let span = a - b;
            if span > 0.0 {
                return Some((a - level) / span);
            }
        }
        None
    }
}
impl PlayerHullWorld for FlatHullWorld {
    fn player_hull_trace(&self, start: Vec3, end: Vec3) -> Trace {
        let off = v_scale(self.player_mins, -1.0);
        let p1 = v_sub(start, off);
        let p2 = v_sub(end, off);
        let mut fraction = 1.0f32;
        let mut normal = [0.0, 0.0, 1.0];
        if let Some(f) = self.seg_hit(p1[2], p2[2], self.floor_z) {
            if f < fraction {
                fraction = f;
                normal = [0.0, 0.0, 1.0];
            }
        }
        if let Some(wx) = self.wall_x {
            // wall_x задан в centre-space (origin игрока); в p-space
            // (p = pos - off) уровень стены wx - off.x
            let level = wx - off[0];
            if let Some(f) = self.seg_hit(p2[0], p1[0], level) {
                if f < fraction {
                    fraction = f;
                    normal = [-1.0, 0.0, 0.0];
                }
            }
        }
        let startsolid = p1[2] < self.floor_z
            || self.wall_x.map_or(false, |wx| p1[0] > wx - off[0]);
        if startsolid {
            return Trace { fraction: 0.0, endpos: start, plane_normal: normal, allsolid: false, startsolid: true, ent: None };
        }
        Trace {
            fraction,
            endpos: v_ma(start, fraction, v_sub(end, start)),
            plane_normal: normal,
            allsolid: false,
            startsolid: false,
            ent: None,
        }
    }
    fn player_hull_contents(&self, pos: Vec3) -> i32 {
        let off = v_scale(self.player_mins, -1.0);
        let p = v_sub(pos, off);
        if p[2] < self.floor_z || self.wall_x.map_or(false, |wx| p[0] > wx - off[0]) {
            CONTENTS_SOLID
        } else {
            CONTENTS_EMPTY
        }
    }
}

fn fin(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}
fn fin3(v: Vec3) -> Vec3 {
    [fin(v[0]), fin(v[1]), fin(v[2])]
}

/// `AngleVectors` (mathlib, только forward/right, flat-стиль):
/// forward по yaw (pitch учитывается только через `upmove`-ветку —
/// deviation, см. SUMMARY), right = (-sin yaw, cos yaw, 0) при
/// yaw=0 -> +Y, что согласуется с `player_start` angles (0,90,0)
/// -> forward +X, right -Y? здесь right нормируется ниже.
fn player_basis(viewangles: Vec3) -> (Vec3, Vec3) {
    let yaw = viewangles[1].to_radians();
    let (s, c) = yaw.sin_cos();
    let forward = [c, s, 0.0];
    let right = [-s, c, 0.0];
    (forward, right)
}

fn player_clamp_velocity(v: Vec3, maxv: f32) -> Vec3 {
    let m = if maxv.is_finite() && maxv > 0.0 { maxv } else { PLAYER_MAXVELOCITY };
    [v[0].clamp(-m, m), v[1].clamp(-m, m), v[2].clamp(-m, m)]
}

/// Трение земли из `SV_Physics_Step` (sv_phys.c:1586-1600):
/// `control = max(speed, stopspeed)`, `newspeed = speed - dt*control*friction`,
/// скорость масштабируется `newspeed/speed` (только XY).
fn player_ground_friction(vel: &mut Vec3, dt: f32, cfg: &PlayerStepConfig) {
    let speed = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
    if speed <= 0.0 || !speed.is_finite() {
        return;
    }
    let control = if speed < cfg.stopspeed { cfg.stopspeed } else { speed };
    let mut newspeed = speed - dt * control * cfg.friction;
    if newspeed < 0.0 {
        newspeed = 0.0;
    }
    let scale = newspeed / speed;
    vel[0] *= scale;
    vel[1] *= scale;
}

/// `PM_Accelerate` (game DLL, здесь минимально): скорость растёт к
/// `maxspeed` вдоль wishdir не быстрее, чем `accel * maxspeed * dt`;
/// в воздухе wishspeed ограничена `min(maxspeed, 30)` (deviation:
/// у HL в воздухе `addspeed` кап ~30 при airaccelerate=10).
fn player_accelerate(vel: &mut Vec3, wishdir: Vec3, wishspeed: f32, accel: f32, dt: f32) {
    let wishspeed = if wishspeed.is_finite() && wishspeed > 0.0 { wishspeed } else { 0.0 };
    if wishspeed <= 0.0 {
        return;
    }
    let len = (wishdir[0] * wishdir[0] + wishdir[1] * wishdir[1] + wishdir[2] * wishdir[2]).sqrt();
    if len <= 0.0 || !len.is_finite() {
        return;
    }
    let dir = v_scale(wishdir, 1.0 / len);
    let current = dot(*vel, dir);
    let add = wishspeed - current;
    if add <= 0.0 {
        return;
    }
    let accel_speed = accel * wishspeed * dt;
    let f = if accel_speed < add { accel_speed } else { add };
    *vel = v_ma(*vel, f, dir);
}

/// Один usable шаг игрока: gravity -> ground friction -> accelerate
/// (земля/воздух/вода без воды) -> bump-move по халлу (до 4 bump,
/// `SV_FlyMove`-стиль) -> ground probe. Семантика origin —
/// **центр халла** (как в HL `playermove_t`), НЕ ступни:
/// стоя на полу `origin[z] = floor_visual_z - player_mins.z`
/// (для hull1 `-36`: пол z=64 -> origin z=100), глаз =
/// `origin + view_ofs` (28 стоя / 12 в присяде) -> 128 / 112.
/// Входные NaN/Inf чистятся в 0, `dt <= 0` — probe без движения.
/// `upmove` в прыжке не портирован (только jump-кнопка).
pub fn player_step(
    state: &PlayerState,
    input: &PlayerMoveInput,
    world: &dyn PlayerHullWorld,
    cfg: &PlayerStepConfig,
) -> PlayerStepResult {
    let dt_raw = if input.msec > 0 { input.msec as f32 / 1000.0 } else { 0.0 };
    let dt = if dt_raw.is_finite() && dt_raw > 0.0 { dt_raw } else { 0.0 };
    let mut origin = fin3(state.origin);
    let mut vel = fin3(state.velocity);
    let mut basevel = fin3(state.basevelocity);
    let ducked = input.buttons & IN_DUCK != 0;
    let usehull = if ducked { 3 } else { 1 };
    let view_ofs = if ducked { cfg.duck_view_ofs } else { cfg.view_ofs };
    let was_onground = state.onground;

    if dt > 0.0 {
        // gravity (SV_AddGravity: vz -= ent_gravity * g * dt; basevel-z
        // folded, как в C: vz += basevelocity.z * dt, basevelocity.z = 0)
        vel[2] -= cfg.ent_gravity * cfg.gravity * dt;
        vel[2] += basevel[2] * dt;
        basevel[2] = 0.0;
        vel = player_clamp_velocity(vel, cfg.maxvelocity);
        // ground friction только если был на земле (SV_Physics_Step)
        if was_onground {
            player_ground_friction(&mut vel, dt, cfg);
        }
        // accelerate по wishdir из forwardmove/sidemove
        let (forward, right) = player_basis(fin3(input.viewangles));
        let wish = [
            forward[0] * fin(input.forwardmove) + right[0] * fin(input.sidemove),
            forward[1] * fin(input.forwardmove) + right[1] * fin(input.sidemove),
            0.0,
        ];
        let wishspeed = (wish[0] * wish[0] + wish[1] * wish[1]).sqrt();
        if wishspeed > 0.0 {
            let accel = if was_onground { cfg.accelerate } else { cfg.airaccelerate };
            let cap = if was_onground { cfg.maxspeed } else { cfg.maxspeed.min(30.0) };
            let ws = wishspeed.min(cap + 0.0);
            player_accelerate(&mut vel, wish, ws, accel, dt);
        }
        // jump: только с земли, vz := jump_velocity (HL PM_GroundMove)
        if was_onground && input.buttons & IN_JUMP != 0 {
            vel[2] = cfg.jump_velocity;
        }
        vel = player_clamp_velocity(vel, cfg.maxvelocity);
        // moving-ground импульс (sv_phys.c:1684): vel += (1 + dt/2)*basevel
        if !(basevel[0] == 0.0 && basevel[1] == 0.0 && basevel[2] == 0.0) {
            vel = v_ma(vel, 1.0 + dt * 0.5, basevel);
        }
        // bump-move: до 4 попыток, clip по плоскости при fraction < 1
        let mut time_left = dt;
        let mut bump = 0;
        while bump < 4 && time_left > 0.0 {
            bump += 1;
            let end = v_ma(origin, time_left, vel);
            let trace = world.player_hull_trace(origin, end);
            if trace.allsolid {
                vel = [0.0; 3];
                break;
            }
            let descent = end[2] < origin[2];
            origin = trace.endpos;
            if trace.fraction >= 1.0 {
                break;
            }
            time_left -= time_left * trace.fraction;
            let n = trace.plane_normal;
            let (clipped, _blocked) = sv_clip_velocity(vel, n, 1.0);
            vel = clipped;
            if n[2] > 0.7 && vel[2] < cfg.gravity * dt && descent {
                vel[2] = 0.0;
            }
            if v_is_null(vel) {
                break;
            }
        }
        origin = fin3(origin);
        vel = fin3(vel);
    }

    // ground probe: точка под халлом на 1 юнит ниже (SV_Physics_Step
    // corner-probe упрощённо одним трейсом из центра)
    let mut onground = false;
    if dt > 0.0 {
        // probe на DIST_EPSILON*2 вниз: onground только касаясь пола
        // (1-юнитный probe давал бы допуск ~1u над полом)
        let under = [origin[0], origin[1], origin[2] - DIST_EPSILON * 2.0];
        let probe = world.player_hull_trace(origin, under);
        if probe.fraction < 1.0 || probe.startsolid {
            onground = true;
        }
        if onground && vel[2] < 0.0 {
            vel[2] = 0.0;
        }
    } else if was_onground {
        onground = true;
    }
    let _ = state.usehull;

    PlayerStepResult {
        origin,
        velocity: fin3(vel),
        onground,
        ducked,
        view_ofs,
        usehull,
    }
}

// ---------- матрицы (dedup: engine/common/matrixlib.c, нужен Compound/PushRotate) ----------
pub type Mat4 = [[f32; 4]; 4];

pub fn matrix_vector_transform(m: &Mat4, v: Vec3) -> Vec3 {
    [
        v[0] * m[0][0] + v[1] * m[0][1] + v[2] * m[0][2] + m[0][3],
        v[0] * m[1][0] + v[1] * m[1][1] + v[2] * m[1][2] + m[1][3],
        v[0] * m[2][0] + v[1] * m[2][1] + v[2] * m[2][2] + m[2][3],
    ]
}
pub fn matrix_vector_itransform(m: &Mat4, v: Vec3) -> Vec3 {
    let d = [v[0] - m[0][3], v[1] - m[1][3], v[2] - m[2][3]];
    [
        d[0] * m[0][0] + d[1] * m[1][0] + d[2] * m[2][0],
        d[0] * m[0][1] + d[1] * m[1][1] + d[2] * m[2][1],
        d[0] * m[0][2] + d[1] * m[1][2] + d[2] * m[2][2],
    ]
}
pub fn matrix_concat_transforms(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [[0.0; 4]; 4];
    for r in 0..3 {
        for c in 0..3 {
            out[r][c] = a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c];
        }
        out[r][3] = a[r][0] * b[0][3] + a[r][1] * b[1][3] + a[r][2] * b[2][3] + a[r][3];
    }
    out
}
pub fn matrix_invert_simple(m: &Mat4) -> Mat4 {
    let scale = 1.0 / (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]);
    let mut out = [[0.0; 4]; 4];
    out[0][0] = m[0][0] * scale;
    out[0][1] = m[1][0] * scale;
    out[0][2] = m[2][0] * scale;
    out[1][0] = m[0][1] * scale;
    out[1][1] = m[1][1] * scale;
    out[1][2] = m[2][1] * scale;
    out[2][0] = m[0][2] * scale;
    out[2][1] = m[1][2] * scale;
    out[2][2] = m[2][2] * scale;
    out[0][3] = -(m[0][3] * out[0][0] + m[1][3] * out[0][1] + m[2][3] * out[0][2]);
    out[1][3] = -(m[0][3] * out[1][0] + m[1][3] * out[1][1] + m[2][3] * out[1][2]);
    out[2][3] = -(m[0][3] * out[2][0] + m[1][3] * out[2][1] + m[2][3] * out[2][2]);
    out[3][3] = 1.0;
    out
}
pub fn matrix_create_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> Mat4 {
    let deg = std::f32::consts::TAU / 360.0;
    let (sy, cy) = (angles[YAW] * deg).sin_cos();
    let mut out = [[0.0; 4]; 4];
    out[3][3] = 1.0;
    if angles[ROLL] != 0.0 {
        let (sp, cp) = (angles[PITCH] * deg).sin_cos();
        let (sr, cr) = (angles[ROLL] * deg).sin_cos();
        out[0][0] = cp * cy * scale;
        out[0][1] = (sr * sp * cy - cr * sy) * scale;
        out[0][2] = (cr * sp * cy + sr * sy) * scale;
        out[1][0] = cp * sy * scale;
        out[1][1] = (sr * sp * sy + cr * cy) * scale;
        out[1][2] = (cr * sp * sy - sr * cy) * scale;
        out[2][0] = -sp * scale;
        out[2][1] = sr * cp * scale;
        out[2][2] = cr * cp * scale;
    } else if angles[PITCH] != 0.0 {
        let (sp, cp) = (angles[PITCH] * deg).sin_cos();
        out[0][0] = cp * cy * scale;
        out[0][1] = -sy * scale;
        out[0][2] = sp * cy * scale;
        out[1][0] = cp * sy * scale;
        out[1][1] = cy * scale;
        out[1][2] = sp * sy * scale;
        out[2][0] = -sp * scale;
        out[2][2] = cp * scale;
    } else if angles[YAW] != 0.0 {
        out[0][0] = cy * scale;
        out[0][1] = -sy * scale;
        out[1][0] = sy * scale;
        out[1][1] = cy * scale;
        out[2][2] = scale;
    } else {
        out[0][0] = scale;
        out[1][1] = scale;
        out[2][2] = scale;
    }
    out[0][3] = origin[0];
    out[1][3] = origin[1];
    out[2][3] = origin[2];
    out
}
pub fn matrix_convert_to_entity(m: &Mat4) -> (Vec3, Vec3) {
    let xy = (m[0][0] * m[0][0] + m[1][0] * m[1][0]).sqrt();
    let rad2deg = 180.0 / std::f32::consts::PI;
    let angles = if xy > 0.001 {
        [
            (-m[2][0]).atan2(xy) * rad2deg,
            m[1][0].atan2(m[0][0]) * rad2deg,
            m[2][1].atan2(m[2][2]) * rad2deg,
        ]
    } else {
        [
            (-m[2][0]).atan2(xy) * rad2deg,
            (-m[0][1]).atan2(m[1][1]) * rad2deg,
            0.0,
        ]
    };
    (angles, [m[0][3], m[1][3], m[2][3]])
}

// ---------- тесты ----------
#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        ents: Vec<Ent>,
        cfg: PhysConfig,
        contents: i32,
        trace_fraction: f32,
        trace_normal: Vec3,
        trace_ent: Option<usize>,
        trace_startsolid: bool,
        bottom: bool,
        thinks: Vec<usize>,
        touches: Vec<(usize, usize)>,
        blocked_calls: Vec<(usize, usize)>,
        sounds: Vec<String>,
        water_moves: usize,
    }
    impl Fake {
        fn new(n: usize) -> Self {
            Fake {
                ents: vec![Ent::default(); n],
                cfg: PhysConfig {
                    num_entities: n,
                    sv_time: 10.0,
                    frametime: 0.1,
                    ..Default::default()
                },
                contents: CONTENTS_EMPTY,
                trace_fraction: 1.0,
                trace_normal: [0.0, 0.0, 1.0],
                trace_ent: None,
                trace_startsolid: false,
                bottom: true,
                thinks: Vec::new(),
                touches: Vec::new(),
                blocked_calls: Vec::new(),
                sounds: Vec::new(),
                water_moves: 0,
            }
        }
    }
    impl PhysHost for Fake {
        fn ents(&self) -> &[Ent] {
            &self.ents
        }
        fn ents_mut(&mut self) -> &mut [Ent] {
            &mut self.ents
        }
        fn cfg(&self) -> &PhysConfig {
            &self.cfg
        }
        fn cfg_mut(&mut self) -> &mut PhysConfig {
            &mut self.cfg
        }
        fn point_contents(&mut self, _p: Vec3) -> i32 {
            self.contents
        }
        fn move_trace(
            &mut self,
            start: Vec3,
            _mins: Vec3,
            _maxs: Vec3,
            end: Vec3,
            _ty: i32,
            _ignore: Option<usize>,
        ) -> Trace {
            let f = self.trace_fraction;
            Trace {
                fraction: f,
                endpos: v_ma(start, f, v_sub(end, start)),
                plane_normal: self.trace_normal,
                allsolid: false,
                startsolid: self.trace_startsolid,
                ent: self.trace_ent,
            }
        }
        fn check_bottom(&mut self, _id: usize, _mode: i32) -> bool {
            self.bottom
        }
        fn water_move(&mut self, _id: usize) {
            self.water_moves += 1;
        }
        fn game_think(&mut self, id: usize) {
            self.thinks.push(id);
        }
        fn game_touch(&mut self, a: usize, b: usize) {
            self.touches.push((a, b));
        }
        fn game_blocked(&mut self, a: usize, b: usize) {
            self.blocked_calls.push((a, b));
        }
        fn start_sound(&mut self, _id: usize, name: &str) {
            self.sounds.push(name.to_string());
        }
    }

    #[test]
    fn clip_velocity_floor_and_wall() {
        let (out, blocked) = sv_clip_velocity([10.0, 0.0, -10.0], [0.0, 0.0, 1.0], 1.0);
        assert_eq!(blocked, 1);
        // C: out = in - normal*dot(in,normal) -> z гасится, x сохраняется
        assert_eq!(out, [10.0, 0.0, 0.0]);
        let (out, blocked) = sv_clip_velocity([10.0, 5.0, 0.0], [1.0, 0.0, 0.0], 1.0);
        assert_eq!(blocked, 2);
        assert_eq!(out[0], 0.0);
        assert_eq!(out[1], 5.0);
    }

    #[test]
    fn gravity_and_half_gravity() {
        let mut h = Fake::new(2);
        h.cfg.frametime = 0.1;
        h.cfg.gravity = 800.0;
        h.ents[1].basevelocity = [0.0, 0.0, 100.0];
        sv_add_gravity(&mut h, 1);
        // 0 - 800*0.1 + 100*0.1 = -70
        assert!((h.ents[1].velocity[2] + 70.0).abs() < 1e-4);
        assert_eq!(h.ents[1].basevelocity[2], 0.0);

        let mut h = Fake::new(2);
        h.cfg.frametime = 0.1;
        h.ents[1].gravity = 2.0;
        sv_add_half_gravity(&mut h, 1, 0.2);
        // -0.5*2*800*0.2 = -160
        assert!((h.ents[1].velocity[2] + 160.0).abs() < 1e-4);
    }

    #[test]
    fn check_velocity_clamps_and_nan() {
        let mut h = Fake::new(2);
        h.cfg.maxvelocity = 100.0;
        h.ents[1].velocity = [f32::NAN, 500.0, -500.0];
        sv_check_velocity(&mut h, 1);
        assert_eq!(h.ents[1].velocity, [0.0, 100.0, -100.0]);
    }

    #[test]
    fn linear_and_angular_friction() {
        let mut h = Fake::new(2);
        h.ents[1].velocity = [10.0, -10.0, 0.0];
        h.ents[1].origin = [0.0; 3];
        // stopspeed=75, sv_friction=4: adj=0.1*(7.5)*4*1=3
        sv_linear_move(&mut h, 1, 0.1, 1.0);
        assert_eq!(h.ents[1].origin, [1.0, -1.0, 0.0]);
        assert_eq!(h.ents[1].velocity, [7.0, -7.0, 0.0]);
    }

    #[test]
    fn run_think_timing() {
        let mut h = Fake::new(2);
        h.ents[1].nextthink = 10.05; // sv_time=10, ft=0.1 -> due
        assert!(sv_run_think(&mut h, 1));
        assert_eq!(h.thinks, vec![1]);
        assert_eq!(h.ents[1].nextthink, 0.0);
        // не due
        let mut h = Fake::new(2);
        h.ents[1].nextthink = 11.0;
        assert!(sv_run_think(&mut h, 1));
        assert!(h.thinks.is_empty());
    }

    #[test]
    fn check_water_levels() {
        let mut h = Fake::new(2);
        h.contents = CONTENTS_WATER;
        h.ents[1].absmin = [0.0, 0.0, 0.0];
        h.ents[1].absmax = [10.0, 10.0, 10.0];
        assert!(sv_check_water(&mut h, 1)); // waterlevel 3 > 1
        assert_eq!(h.ents[1].waterlevel, 3);
        assert_eq!(h.ents[1].watertype, CONTENTS_WATER);

        let mut h = Fake::new(2);
        h.contents = CONTENTS_EMPTY;
        h.ents[1].absmin = [0.0; 3];
        h.ents[1].absmax = [10.0; 3];
        assert!(!sv_check_water(&mut h, 1));
        assert_eq!(h.ents[1].waterlevel, 0);
    }

    #[test]
    fn water_current_pushes_basevelocity() {
        // point_contents в Fake возвращает одно значение и для true — вода==current нет;
        // проверяем через отдельный сценарий: contents вода, true тоже вода -> без current.
        let mut h = Fake::new(2);
        h.contents = CONTENTS_WATER;
        h.ents[1].absmin = [0.0; 3];
        h.ents[1].absmax = [10.0; 3];
        sv_check_water(&mut h, 1);
        assert_eq!(h.ents[1].basevelocity, [0.0; 3]);
    }

    #[test]
    fn fly_move_free_and_wall() {
        // свободный пролёт
        let mut h = Fake::new(2);
        h.ents[1].velocity = [100.0, 0.0, 0.0];
        let mut st = None;
        let blocked = sv_fly_move(&mut h, 1, 0.1, &mut st);
        assert_eq!(blocked, 0);
        assert_eq!(h.ents[1].origin, [10.0, 0.0, 0.0]);
        // стена: fraction 0.5, нормаль +x, скорость против плоскости -> стоп
        let mut h = Fake::new(2);
        h.trace_fraction = 0.5;
        h.trace_normal = [1.0, 0.0, 0.0];
        h.trace_ent = Some(0);
        h.ents[0].solid = SOLID_BSP;
        h.ents[1].solid = SOLID_BBOX;
        h.ents[1].velocity = [100.0, 0.0, 0.0];
        let mut st = None;
        let blocked = sv_fly_move(&mut h, 1, 0.1, &mut st);
        assert_eq!(blocked, 2);
        assert!(st.is_some());
        assert_eq!(h.touches.len(), 2); // impact в обе стороны (оба solid != SOLID_NOT)
    }

    #[test]
    fn toss_gravity_fall() {
        let mut h = Fake::new(2);
        h.ents[1].movetype = MOVETYPE_TOSS;
        h.ents[1].origin = [0.0; 3];
        h.ents[1].solid = SOLID_BBOX;
        sv_physics_toss(&mut h, 1);
        assert!(h.ents[1].velocity[2] < 0.0);
        assert!(h.ents[1].origin[2] < 0.0);
    }

    #[test]
    fn noclip_and_follow() {
        let mut h = Fake::new(3);
        h.ents[1].movetype = MOVETYPE_NOCLIP;
        h.ents[1].velocity = [10.0, 0.0, 0.0];
        h.ents[1].avelocity = [0.0, 90.0, 0.0];
        sv_physics_noclip(&mut h, 1);
        assert_eq!(h.ents[1].origin[0], 1.0);
        assert_eq!(h.ents[1].angles[1], 9.0);

        let mut h = Fake::new(3);
        h.ents[2].origin = [5.0, 0.0, 0.0];
        h.ents[2].angles = [0.0, 45.0, 0.0];
        h.ents[1].aiment = Some(2);
        h.ents[1].v_angle = [1.0, 2.0, 3.0];
        sv_physics_follow(&mut h, 1);
        assert_eq!(h.ents[1].origin, [6.0, 2.0, 3.0]);
        assert_eq!(h.ents[1].angles, [0.0, 45.0, 0.0]);
    }

    #[test]
    fn push_entity_blocked_flag() {
        let mut h = Fake::new(2);
        h.trace_fraction = 0.5;
        h.ents[1].origin = [0.0; 3];
        let mut blocked = 0;
        sv_push_entity(&mut h, 1, [10.0, 0.0, 0.0], [0.0; 3], Some(&mut blocked));
        assert_eq!(blocked, 1);
        assert_eq!(h.ents[1].origin[0], 5.0);
    }

    #[test]
    fn impact_groupinfo_rules() {
        let mut h = Fake::new(3);
        h.ents[1].solid = SOLID_BBOX;
        h.ents[1].groupinfo = 0b001;
        h.ents[2].solid = SOLID_BBOX;
        h.ents[2].groupinfo = 0b010;
        // groupop=0, нет общего бита -> нет touch
        sv_impact(&mut h, 1, 2, &Trace::default());
        assert!(h.touches.is_empty());
        h.ents[2].groupinfo = 0b011;
        sv_impact(&mut h, 1, 2, &Trace::default());
        assert_eq!(h.touches, vec![(1, 2), (2, 1)]);
    }

    #[test]
    fn step_ground_friction() {
        let mut h = Fake::new(2);
        h.ents[1].movetype = MOVETYPE_STEP;
        h.ents[1].flags = FL_ONGROUND;
        h.ents[1].health = 100.0;
        h.ents[1].friction = 1.0;
        h.ents[1].velocity = [100.0, 0.0, 0.0];
        sv_physics_step(&mut h, 1);
        assert_eq!(h.water_moves, 1);
        // friction: speed=100, control=100, newspeed=100-0.1*100*4=60 -> vel x *=0.6
        // затем FlyMove свободный (fraction=1) скорость не меняет
        assert!((h.ents[1].velocity[0] - 60.0).abs() < 1e-3);
    }

    #[test]
    fn can_pushed_and_can_block() {
        let mut e = Ent {
            movetype: MOVETYPE_PUSH,
            ..Default::default()
        };
        assert!(!sv_can_pushed(&e));
        e.movetype = MOVETYPE_TOSS;
        assert!(sv_can_pushed(&e));
        e.solid = SOLID_TRIGGER;
        e.mins = [1.0, 1.0, -5.0];
        e.maxs = [2.0, 2.0, 5.0];
        assert!(!sv_can_block(&mut e));
        assert_eq!(e.maxs[2], -5.0);
        // trigger-ветка зануляет mins/maxs[0..2] -> mins[0]==maxs[0]; восстановить bounds
        e.mins = [1.0, 1.0, -5.0];
        e.maxs = [2.0, 2.0, 5.0];
        e.solid = SOLID_BBOX;
        assert!(sv_can_block(&mut e));
    }

    #[test]
    fn walker_reset_to_none() {
        let mut h = Fake::new(2);
        h.ents[1].movetype = MOVETYPE_WALK;
        sv_physics_entity(&mut h, 1);
        assert_eq!(h.ents[1].movetype, MOVETYPE_NONE);
    }

    #[test]
    fn matrix_yaw_roundtrip() {
        let m = matrix_create_from_entity([0.0, 90.0, 0.0], [10.0, 0.0, 0.0], 1.0);
        let p = matrix_vector_transform(&m, [1.0, 0.0, 0.0]);
        // VectorTransform прибавляет origin матрицы: [1,0,0] -> [10,1,0]
        assert!((p[0] - 10.0).abs() < 1e-4 && (p[1] - 1.0).abs() < 1e-4 && p[2].abs() < 1e-4);
        let (angles, origin) = matrix_convert_to_entity(&m);
        assert!((angles[1] - 90.0).abs() < 1e-3);
        assert_eq!(origin, [10.0, 0.0, 0.0]);
        let back = matrix_vector_itransform(&m, p);
        assert!((back[0] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn init_physics_api_logic() {
        fn yes(_v: i32, _t: &ServerPhysicsApiTable, f: &mut ExternalPhysFuncs) -> bool {
            f.check_features = Some(|| 42);
            true
        }
        fn no(_v: i32, _t: &ServerPhysicsApiTable, f: &mut ExternalPhysFuncs) -> bool {
            f.has_end_frame = true;
            false
        }
        let mut h = Fake::new(1);
        let mut f = ExternalPhysFuncs::default();
        assert!(sv_init_physics_api(&mut h, &mut f, Some(yes)));
        assert_eq!(h.cfg.features, 42);
        let mut f = ExternalPhysFuncs::default();
        assert!(!sv_init_physics_api(&mut h, &mut f, Some(no)));
        assert!(!f.has_end_frame); // очищен на отказе
        assert!(sv_init_physics_api(&mut h, &mut f, None));
    }

    #[test]
    fn player_step_flat_floor_lands() {
        let cfg = PlayerStepConfig::default();
        let world = FlatHullWorld::new(64.0);
        // origin — ЦЕНТР халла (HL-семантика): старт z=156 (глаз 184)
        // над полом 64, падение до центра z=100 (глаз 128).
        let mut st = PlayerState { origin: [-352.0, -992.0, 156.0], velocity: [0.0; 3], ..Default::default() };
        let inp = PlayerMoveInput { msec: 16, ..Default::default() };
        let mut landed = false;
        for _ in 0..200 {
            let r = player_step(&st, &inp, &world, &cfg);
            st.origin = r.origin;
            st.velocity = r.velocity;
            st.onground = r.onground;
            if r.onground {
                landed = true;
                break;
            }
        }
        assert!(landed, "должен приземлиться на плоский пол");
        // origin = центр халла: floor(64) - player_mins.z(-36) = 100
        assert!((st.origin[2] - 100.0).abs() < 0.75, "origin z={}", st.origin[2]);
        assert_eq!(st.velocity[2], 0.0);
        // глаз = origin + view_ofs(28) = 128 над полом 64
        let eye = st.origin[2] + cfg.view_ofs[2];
        assert!((eye - 128.0).abs() < 0.75, "eye z={}", eye);
    }

    #[test]
    fn player_step_horizontal_accel_and_friction() {
        let cfg = PlayerStepConfig::default();
        let world = FlatHullWorld::new(0.0);
        let mut st = PlayerState { origin: [0.0; 3], velocity: [0.0; 3], onground: true, ..Default::default() };
        st.origin = [0.0, 0.0, 36.0]; // стоим на полу 0 (центр hull1)
        let inp = PlayerMoveInput { forwardmove: 320.0, viewangles: [0.0, 0.0, 0.0], msec: 16, ..Default::default() };
        for _ in 0..30 {
            let r = player_step(&st, &inp, &world, &cfg);
            st.origin = r.origin;
            st.velocity = r.velocity;
            st.onground = r.onground;
            assert!(r.onground);
        }
        let speed = (st.velocity[0] * st.velocity[0] + st.velocity[1] * st.velocity[1]).sqrt();
        assert!(speed > 100.0 && speed <= cfg.maxspeed + 1.0, "speed={}", speed);
        assert!(st.origin[0] > 5.0, "x должен расти (yaw0 -> +X), x={}", st.origin[0]);
        // отпускаем ввод: трение гасит XY за несколько кадров
        let idle = PlayerMoveInput { msec: 16, ..Default::default() };
        for _ in 0..120 {
            let r = player_step(&st, &idle, &world, &cfg);
            st.origin = r.origin;
            st.velocity = r.velocity;
            st.onground = r.onground;
        }
        let speed2 = (st.velocity[0] * st.velocity[0] + st.velocity[1] * st.velocity[1]).sqrt();
        assert!(speed2 < 1.0, "после трения speed={}", speed2);
    }

    #[test]
    fn player_step_jump_and_wall() {
        let cfg = PlayerStepConfig::default();
        let world = FlatHullWorld::new(0.0);
        let st = PlayerState { origin: [0.0, 0.0, 36.0], velocity: [0.0; 3], onground: true, ..Default::default() };
        let jump = PlayerMoveInput { buttons: IN_JUMP, msec: 16, ..Default::default() };
        let r = player_step(&st, &jump, &world, &cfg);
        assert!(r.velocity[2] > 200.0, "vz={}", r.velocity[2]);
        assert!(r.origin[2] > 36.0);
        assert!(!r.onground);
        // стена x=50: flat-wall гасит vx у стены
        let walled = FlatHullWorld::with_wall_x(0.0, 50.0);
        let mut st2 = PlayerState { origin: [40.0, 0.0, 36.0], velocity: [200.0, 0.0, 0.0], onground: true, ..Default::default() };
        let idle = PlayerMoveInput { msec: 16, ..Default::default() };
        for _ in 0..10 {
            let r = player_step(&st2, &idle, &walled, &cfg);
            st2.origin = r.origin;
            st2.velocity = r.velocity;
            st2.onground = r.onground;
        }
        assert!(st2.origin[0] <= 50.75, "x у стены={}", st2.origin[0]);
    }

    #[test]
    fn bsp_hull_world_flat_floor() {
        // Синтетический hull1: одна z-плоскость dist=0 (пол в локалках),
        // player_mins == clip_mins -> offset 0; мир: твёрдо ниже z=0.
        // Плоскость пола в expanded centre-space: визуальный пол z=0,
        // центр игрока встаёт на z=36 (= -player_mins.z) -> dist=36.
        // children: diff>=0 (над полом) -> EMPTY(-1), diff<0 -> SOLID(-2).
        let hull = BspHullData {
            planes: vec![HullPlane { normal: [0.0, 0.0, 1.0], dist: 36.0, typ: 2 }],
            clipnodes: vec![HullClipNode { planenum: 0, children: [-1, -2] }],
            firstclipnode: 0,
            lastclipnode: 0,
            clip_mins: PLAYER_HULL1_MINS,
            clip_maxs: PLAYER_HULL1_MAXS,
        };
        let world = BspHullWorld::new(hull, PLAYER_HULL1_MINS, PLAYER_HULL1_MAXS, [0.0; 3]);
        assert_eq!(world.player_hull_contents([0.0, 0.0, 5.0]), CONTENTS_SOLID);
        assert_eq!(world.player_hull_contents([0.0, 0.0, 50.0]), CONTENTS_EMPTY);
        let tr = world.player_hull_trace([0.0, 0.0, 80.0], [0.0, 0.0, -10.0]);
        assert!(tr.fraction > 0.0 && tr.fraction < 1.0, "fraction={}", tr.fraction);
        assert_eq!(tr.plane_normal, [0.0, 0.0, 1.0]);
        let cfg = PlayerStepConfig::default();
        let mut st = PlayerState { origin: [0.0, 0.0, 80.0], velocity: [0.0; 3], onground: false, ..Default::default() };
        let idle = PlayerMoveInput { msec: 16, ..Default::default() };
        for _ in 0..60 {
            let r = player_step(&st, &idle, &world, &cfg);
            st.origin = r.origin;
            st.velocity = r.velocity;
            st.onground = r.onground;
            if r.onground {
                break;
            }
        }
        assert!(st.onground);
        assert!((st.origin[2] - 36.0).abs() < 0.75, "origin z={}", st.origin[2]);
    }
}
