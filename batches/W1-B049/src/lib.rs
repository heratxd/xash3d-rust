//! Порт `sv_pmove.c` (Xash3D, серверная физика игрока) в автономный Rust-крейт.
//!
//! Оригинал — клей между движком, игровым DLL (`pfnPM_Move`) и `pm_trace.c`:
//! собирает `physents` из area-дерева, настраивает `playermove_t` из edict,
//! гоняет DLL-физику, копирует результат обратно, обрабатывает touch и
//! lag-компенсацию (unlag-интерполяцию чужих позиций).
//!
//! Всё, что в оригинале было чистыми вычислениями (копирование полей,
//! фильтры area-линков, математика unlag, матрица `pfnTraceModel`,
//! `PM_CheckMovingGround`, разбиение длинных команд), портировано реально.
//! Трейсы по BSP, игровая физика DLL, сеть и консоль — за трейтами
//! [`PmoveWorld`] / [`PmoveHost`] с нейтральными no-hit дефолтами
//! (см. SUMMARY.md).

// --- dedup: локальные типы, совпадающие с pm_defs.h / const.h / pmtrace.h ---

pub type Vec3 = [f32; 3];

pub const MAX_PHYSENTS: usize = 600;
pub const MAX_MOVEENTS: usize = 64;
pub const MAX_MAP_HULLS: usize = 4;
pub const MAX_PHYSINFO_STRING: usize = 256;

pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;

// solid (const.h)
pub const SOLID_NOT: i32 = 0;
pub const SOLID_TRIGGER: i32 = 1;
pub const SOLID_BBOX: i32 = 2;
pub const SOLID_SLIDEBOX: i32 = 3;
pub const SOLID_BSP: i32 = 4;
pub const SOLID_CUSTOM: i32 = 5;

// contents (const.h / world.h)
pub const CONTENTS_NONE: i32 = 0;
pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;
pub const CONTENTS_WATER: i32 = -3;
pub const CONTENTS_CURRENT_0: i32 = -9;
pub const CONTENTS_CURRENT_90: i32 = -10;
pub const CONTENTS_CURRENT_180: i32 = -11;
pub const CONTENTS_CURRENT_270: i32 = -12;
pub const CONTENTS_CURRENT_UP: i32 = -13;
pub const CONTENTS_CURRENT_DOWN: i32 = -14;

// edict flags (const.h), только используемые в sv_pmove.c
pub const FL_CLIENT: i32 = 1 << 3;
pub const FL_ONGROUND: i32 = 1 << 9;
pub const FL_FAKECLIENT: i32 = 1 << 13;
pub const FL_DUCKING: i32 = 1 << 14;
pub const FL_BASEVELOCITY: i32 = 1 << 22;
pub const FL_MONSTERCLIP: i32 = 1 << 23;

pub const DEAD_DEAD: i32 = 2;
pub const EF_NOINTERP: i32 = 32;
pub const STUDIO_TRACE_HITBOX: i32 = 0x0200;

// PM_TraceLine flags (pm_defs.h)
pub const PM_TRACELINE_PHYSENTSONLY: i32 = 0;
pub const PM_TRACELINE_ANYVISIBLE: i32 = 1;

// PM_PlayerTrace flags (pm_defs.h)
pub const PM_STUDIO_IGNORE: i32 = 0x0000_0001;
pub const PM_STUDIO_BOX: i32 = 0x0000_0002;
pub const PM_GLASS_IGNORE: i32 = 0x0000_0004;
pub const PM_WORLD_ONLY: i32 = 0x0000_0008;
pub const PM_CUSTOM_IGNORE: i32 = 0x0000_0010;

// server hostflags (server.h)
pub const SVF_PLAYERSONLY: i32 = 1 << 1;
// event flags (event_flags.h)
pub const FEV_NOTHOST: i32 = 1 << 0;
// protocol.h
pub const SVC_PARTICLE: u8 = 18;

// netchan.h: SV_UPDATE_BACKUP по умолчанию
pub const MULTIPLAYER_BACKUP: usize = 128;
pub const SINGLEPLAYER_BACKUP: usize = 16;

pub fn bound_f32(low: f32, num: f32, high: f32) -> f32 {
    // C: bound(low,num,high) = boundmin(boundmax(num,high),low)
    let num = if num > high { high } else { num };
    if num < low {
        low
    } else {
        num
    }
}

pub fn bound_i32(low: i32, num: i32, high: i32) -> i32 {
    let num = if num > high { high } else { num };
    if num < low {
        low
    } else {
        num
    }
}

pub fn vec_is_null(v: Vec3) -> bool {
    v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0
}

pub fn vec_compare(a: Vec3, b: Vec3) -> bool {
    a[0] == b[0] && a[1] == b[1] && a[2] == b[2]
}

pub fn vec_add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn vec_sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// VectorMA(out = a + scale*b)
pub fn vec_ma(a: Vec3, scale: f32, b: Vec3) -> Vec3 {
    [
        a[0] + scale * b[0],
        a[1] + scale * b[1],
        a[2] + scale * b[2],
    ]
}

/// VectorLerp: start + frac*(end-start) покомпонентно
pub fn vec_lerp(start: Vec3, frac: f32, end: Vec3) -> Vec3 {
    [
        start[0] + frac * (end[0] - start[0]),
        start[1] + frac * (end[1] - start[1]),
        start[2] + frac * (end[2] - start[2]),
    ]
}

/// mathlib.c BoundsIntersect
pub fn bounds_intersect(mins1: Vec3, maxs1: Vec3, mins2: Vec3, maxs2: Vec3) -> bool {
    if mins1[0] > maxs2[0] || mins1[1] > maxs2[1] || mins1[2] > maxs2[2] {
        return false;
    }
    if maxs1[0] < mins2[0] || maxs1[1] < mins2[1] || maxs1[2] < mins2[2] {
        return false;
    }
    true
}

/// Копия строки в фиксированный буфер как Q_strncpy (size-1 + NUL).
pub fn copy_name(dst: &mut [u8; 32], src: &str) {
    let bytes = src.as_bytes();
    let n = bytes.len().min(31);
    dst[..n].copy_from_slice(&bytes[..n]);
    for b in &mut dst[n..] {
        *b = 0;
    }
}

pub fn name_str(src: &[u8; 32]) -> String {
    let end = src.iter().position(|&b| b == 0).unwrap_or(32);
    String::from_utf8_lossy(&src[..end]).into_owned()
}

// --- dedup: model ---
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ModelKind {
    #[default]
    Other,
    Brush,
    Studio,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ModelInfo {
    pub kind: ModelKind,
    pub flags: i32,
}

// --- dedup: entvars (progdefs.h), только поля, читаемые sv_pmove.c ---
#[derive(Clone, Copy, Debug, Default)]
#[allow(non_snake_case)] // имена полей как в progdefs.h
pub struct EntVars {
    pub classname: i32, // string_t в оригинале; резолвится хостом в имя
    pub origin: Vec3,
    pub velocity: Vec3,
    pub basevelocity: Vec3,
    pub clbasevelocity: Vec3,
    pub movedir: Vec3,
    pub angles: Vec3,
    pub punchangle: Vec3,
    pub v_angle: Vec3,
    pub fixangle: i32,
    pub modelindex: i32,
    pub absmin: Vec3,
    pub absmax: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub size: Vec3,
    pub movetype: i32,
    pub solid: i32,
    pub skin: i32,
    pub effects: i32,
    pub gravity: f32,
    pub friction: f32,
    pub sequence: i32,
    pub frame: f32,
    pub controller: [u8; 4],
    pub blending: [u8; 2],
    pub rendermode: i32,
    pub health: f32,
    pub takedamage: f32,
    pub deadflag: i32,
    pub flags: i32,
    pub team: i32,
    pub playerclass: i32,
    pub maxspeed: f32,
    pub button: i32,
    pub impulse: i32,
    // player fields (типы как в progdefs.h)
    pub teleport_time: f32,
    pub view_ofs: Vec3,
    pub waterlevel: i32,
    pub watertype: i32,
    pub bInDuck: i32,
    pub flTimeStepSound: i32,
    pub flSwimTime: i32,
    pub flDuckTime: i32,
    pub iStepLeft: i32,
    pub flFallVelocity: f32,
    pub oldbuttons: i32,
    pub groupinfo: i32,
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

/// edict_t lite: vars + индекс владельца/земли (указатели в C), free.
#[derive(Clone, Debug, Default)]
pub struct Edict {
    pub v: EntVars,
    /// Результат STRING(ed->v.classname) из C (dedup: строка пула).
    pub classname_str: String,
    pub free: bool,
    pub owner: Option<usize>,
    pub groundentity: Option<usize>,
}

impl Edict {
    pub fn new(v: EntVars) -> Self {
        Edict {
            v,
            classname_str: String::new(),
            free: false,
            owner: None,
            groundentity: None,
        }
    }
    pub fn is_valid(&self) -> bool {
        !self.free
    }
}

// --- dedup: physent_t (pm_defs.h) ---
#[derive(Clone, Debug, Default)]
pub struct PhysEnt {
    pub name: [u8; 32],
    pub player: i32,
    pub origin: Vec3,
    pub model: Option<ModelInfo>,
    pub studiomodel: Option<ModelInfo>,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub info: i32, // NUM_FOR_EDICT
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

// --- dedup: pmtrace_t (pmtrace.h) / trace_t (const.h) ---
#[derive(Clone, Copy, Debug, Default)]
pub struct PmPlane {
    pub normal: Vec3,
    pub dist: f32,
}

#[derive(Clone, Copy, Debug, Default)]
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

#[derive(Clone, Copy, Debug, Default)]
pub struct Trace {
    pub allsolid: bool,
    pub startsolid: bool,
    pub inopen: bool,
    pub inwater: bool,
    pub fraction: f32,
    pub endpos: Vec3,
    pub plane: PmPlane,
    pub ent: Option<usize>, // edict index; None == NULL
    pub hitgroup: i32,
}

/// SV_ConvertPMTrace: в C memcpy первых 48 байт (все поля до ent включительно
/// с qboolean=int) + hitgroup + ent-параметр. deltavelocity в trace_t нет.
pub fn sv_convert_pm_trace(input: &PmTrace, ent: Option<usize>) -> Trace {
    Trace {
        allsolid: input.allsolid,
        startsolid: input.startsolid,
        inopen: input.inopen,
        inwater: input.inwater,
        fraction: input.fraction,
        endpos: input.endpos,
        plane: input.plane,
        ent,
        hitgroup: input.hitgroup,
    }
}

// --- dedup: usercmd_t (usercmd.h) ---
#[derive(Clone, Copy, Debug, Default)]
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

// --- dedup: playermove_t (pm_defs.h), поля, используемые sv_pmove.c ---
#[derive(Clone, Debug)]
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
    pub i_step_left: i32,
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
    pub numphysent: usize,
    pub physents: Vec<PhysEnt>,
    pub nummoveent: usize,
    pub moveents: Vec<PhysEnt>,
    pub numvisent: usize,
    pub visents: Vec<PhysEnt>,
    pub cmd: UserCmd,
    pub numtouch: usize,
    pub touchindex: Vec<PmTrace>,
    pub physinfo: String,
    pub player_mins: [Vec3; MAX_MAP_HULLS],
    pub player_maxs: [Vec3; MAX_MAP_HULLS],
    pub runfuncs: bool,
    /// позиция pfnTraceLine в C — function-static pmtrace_t tr.
    pub traceline_cache: PmTrace,
}

impl Default for PlayerMove {
    fn default() -> Self {
        PlayerMove {
            player_index: 0,
            server: false,
            multiplayer: false,
            time: 0.0,
            frametime: 0.0,
            forward: [0.0; 3],
            right: [0.0; 3],
            up: [0.0; 3],
            origin: [0.0; 3],
            angles: [0.0; 3],
            oldangles: [0.0; 3],
            velocity: [0.0; 3],
            movedir: [0.0; 3],
            basevelocity: [0.0; 3],
            view_ofs: [0.0; 3],
            fl_duck_time: 0.0,
            b_in_duck: false,
            fl_time_step_sound: 0,
            i_step_left: 0,
            fl_fall_velocity: 0.0,
            punchangle: [0.0; 3],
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
            onground: -1,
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
            vuser1: [0.0; 3],
            vuser2: [0.0; 3],
            vuser3: [0.0; 3],
            vuser4: [0.0; 3],
            numphysent: 0,
            physents: vec![PhysEnt::default(); MAX_PHYSENTS],
            nummoveent: 0,
            moveents: vec![PhysEnt::default(); MAX_MOVEENTS],
            numvisent: 0,
            visents: vec![PhysEnt::default(); MAX_PHYSENTS],
            cmd: UserCmd::default(),
            numtouch: 0,
            touchindex: vec![PmTrace::default(); MAX_PHYSENTS],
            physinfo: String::new(),
            player_mins: [[0.0; 3]; MAX_MAP_HULLS],
            player_maxs: [[0.0; 3]; MAX_MAP_HULLS],
            runfuncs: false,
            traceline_cache: PmTrace::default(),
        }
    }
}

impl PlayerMove {
    pub fn clear_phys_ents(&mut self) {
        // SV_ClearPhysEnts
        self.numtouch = 0;
        self.numvisent = 0;
        self.nummoveent = 0;
        self.numphysent = 0;
    }
}

// --- dedup: sv_client_t / client_frame_t / entity_state_t / sv_interp_t ---
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ClientState {
    #[default]
    Free,
    Zombie,
    Connected,
    Spawned,
}

#[derive(Clone, Debug, Default)]
pub struct Client {
    pub state: ClientState,
    pub name: String,
    pub physinfo: String,
    pub local_weapons: bool,
    pub lag_compensation: bool,
    pub fakeclient: bool,
    pub edict: usize,
    pub timebase: f64,
    pub last_movetime: f64,
    pub next_movetime: f64,
    pub latency: f32,
    pub cl_updaterate: f64,
    pub lastcmd: UserCmd,
    pub outgoing_sequence: i32,
    pub frames: Vec<ClientFrame>, // размер SV_UPDATE_BACKUP
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ClientFrame {
    pub senttime: f64,
    pub num_entities: i32,
    pub first_entity: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EntityState {
    pub number: i32,
    pub origin: Vec3,
    pub health: f32,
    pub effects: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Interp {
    pub active: bool,
    pub moving: bool,
    pub firstframe: bool,
    pub nointerp: bool,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub curpos: Vec3,
    pub oldpos: Vec3,
    pub newpos: Vec3,
    pub finalpos: Vec3,
}

/// areanode_t lite: индексы edict вместо линкованных списков.
#[derive(Clone, Debug, Default)]
pub struct AreaNode {
    pub axis: i32, // -1 лист
    pub dist: f32,
    pub solid_edicts: Vec<usize>,
    pub water_edicts: Vec<usize>,
    pub children: [Option<Box<AreaNode>>; 2],
}

impl AreaNode {
    pub fn leaf(solid: Vec<usize>, water: Vec<usize>) -> Self {
        AreaNode {
            axis: -1,
            dist: 0.0,
            solid_edicts: solid,
            water_edicts: water,
            children: [None, None],
        }
    }
}

#[derive(Clone, Debug)]
pub struct SvConfig {
    pub maxclients: i32,
    pub unlag: i32,     // sv_unlag->integer
    pub maxunlag: f32,  // sv_maxunlag->value
    pub unlagpush: f32, // sv_unlagpush->value
    pub corpse_solid: i32,
    pub movevars_maxspeed: f32,
}

impl Default for SvConfig {
    fn default() -> Self {
        SvConfig {
            maxclients: 1,
            unlag: 0,
            maxunlag: 0.0,
            unlagpush: 0.0,
            corpse_solid: 0,
            movevars_maxspeed: 320.0,
        }
    }
}

// --- трейты движка/мира ---

/// Запросы к миру/BSP из pm_trace.c и pm_surface.c. Реализация живёт в
/// движковых файлах; здесь контракт с нейтральными no-hit дефолтами:
/// трейс без попадания (`fraction == 1.0`, `endpos == end`, `ent == -1`),
/// пустые contents, `None` для модели/текстуры/поверхности. Реальный
/// мир переопределяет методы на BSP-трейсы.
pub trait PmoveWorld {
    fn model_info(&self, _modelindex: i32) -> Option<ModelInfo> {
        None
    }
    fn true_point_contents(&self, _p: Vec3) -> i32 {
        CONTENTS_EMPTY
    }
    fn hull_point_contents(&self, _hull: i32, _num: i32, _p: Vec3) -> i32 {
        CONTENTS_EMPTY
    }
    #[allow(clippy::too_many_arguments)]
    fn player_trace_ext(
        &self,
        _pm: &PlayerMove,
        _start: Vec3,
        _end: Vec3,
        _flags: i32,
        _ents: &[PhysEnt],
        _ignore_pe: i32,
        _filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        PmTrace {
            fraction: 1.0,
            endpos: _end,
            inopen: true,
            ent: -1,
            ..Default::default()
        }
    }
    fn test_player_position(
        &self,
        _pm: &PlayerMove,
        _pos: Vec3,
        _filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> (i32, PmTrace) {
        // -1 == свободно (как PM_TestPlayerPosition при пустой точке)
        (
            -1,
            PmTrace {
                fraction: 1.0,
                endpos: _pos,
                inopen: true,
                ent: -1,
                ..Default::default()
            },
        )
    }
    /// `PM_TraceLine`/`PM_TraceLineEx` (pm_defs.h): трейс с явным
    /// `usehull` вместо `pm.usehull` (в C — save/set/restore поля на
    /// время вызова) и выбором physents/visents по `flags`
    /// (`PM_TRACELINE_PHYSENTSONLY`/`PM_TRACELINE_ANYVISIBLE`).
    /// Дефолт делегирует в `player_trace_ext` на клоне pm с подменённым
    /// usehull. Отклонение от C: неизвестный `flags` в C оставляет
    /// static-cache без изменений (см. `SvPmove::pfn_trace_line`, там
    /// квирк сохранён); здесь неизвестный flags трактуется как
    /// physents-only.
    #[allow(clippy::too_many_arguments)]
    fn trace_line(
        &self,
        pm: &PlayerMove,
        start: Vec3,
        end: Vec3,
        flags: i32,
        usehull: i32,
        ignore_pe: i32,
        filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        let mut pm2 = pm.clone();
        pm2.usehull = usehull;
        let n = if flags == PM_TRACELINE_ANYVISIBLE {
            pm.numvisent.min(pm.visents.len())
        } else {
            pm.numphysent.min(pm.physents.len())
        };
        let ents: &[PhysEnt] = if flags == PM_TRACELINE_ANYVISIBLE {
            &pm2.visents[..n]
        } else {
            &pm2.physents[..n]
        };
        self.player_trace_ext(&pm2, start, end, 0, ents, ignore_pe, filter)
    }
    /// (hull_id, offset) — PM_HullForBsp. usehull читается из pmove в C.
    /// Дефолт: точечный hull 0 с offset = origin энтити.
    fn hull_for_bsp(&self, pe: &PhysEnt, _usehull: i32) -> (i32, Vec3) {
        (0, pe.origin)
    }
    fn recursive_hull_check(&self, _hull: i32, _start: Vec3, _end: Vec3) -> Trace {
        Trace {
            fraction: 1.0,
            endpos: _end,
            inopen: true,
            ..Default::default()
        }
    }
    fn trace_texture(&self, _pe: &PhysEnt, _start: Vec3, _end: Vec3) -> Option<String> {
        None
    }
    fn trace_surface(&self, _pe: &PhysEnt, _start: Vec3, _end: Vec3) -> Option<i32> {
        None
    }
    /// Кастомный свип physFuncs.ClipPMoveToEntity; None = функции нет.
    fn clip_pmove_to_entity(
        &self,
        _pe: &PhysEnt,
        _start: Vec3,
        _mins: Vec3,
        _maxs: Vec3,
        _end: Vec3,
    ) -> Option<PmTrace> {
        None
    }
    fn get_model_type(&self, _modelindex: i32) -> i32 {
        0
    }
    fn get_model_bounds(&self, _modelindex: i32) -> (Vec3, Vec3) {
        ([0.0; 3], [0.0; 3])
    }
}

/// Игровой DLL + движковые сервисы, нужные sv_pmove.c вне трейсов.
/// Дефолты нейтральны: все колбэки — no-op, гейты выключены
/// (`allow_lag_compensation == false`, `is_dedicated == false`),
/// `setup_hulls` не трогает массивы. Реальный хост переопределяет нужное.
pub trait PmoveHost {
    fn pm_init(&mut self, _pm: &mut PlayerMove) {}
    /// DLL `pfnPM_Move(pmove, server)`. Дефолт — нейтральный identity
    /// (bare-хост без физики, как раньше); реальный шаг дают
    /// [`PlayerStepHost`]/[`WorldStepHost`] (pm_move поверх
    /// [`pm_move_step`]) или переопределение `pm_move_with_world`.
    fn pm_move(&mut self, _pm: &mut PlayerMove, _server: bool) {}
    /// Шов для `SV_RunCmd`: движок передаёт свой мир сюда. Дефолт
    /// делегирует в [`PmoveHost::pm_move`] (хосты, владеющие миром
    /// внутри себя, и старые DLL-stand-ins не ломаются); хост, которому
    /// нужен именно мир движка, переопределяет метод и зовёт
    /// [`pm_move_step`].
    fn pm_move_with_world(&mut self, pm: &mut PlayerMove, server: bool, _world: &dyn PmHullTrace) {
        self.pm_move(pm, server);
    }
    fn cmd_start(&mut self, _ent: usize, _ucmd: &UserCmd, _seed: i32) {}
    fn cmd_end(&mut self, _ent: usize) {}
    fn player_pre_think(&mut self, _ent: usize) {}
    fn player_post_think(&mut self, _ent: usize) {}
    fn player_run_think(&mut self, _ent: usize, _frametime: f64, _time: f64) {}
    /// physFuncs.SV_UpdatePlayerBaseVelocity; true = обработано кастомно.
    fn sv_update_player_base_velocity(&mut self, _ent: usize) -> bool {
        false
    }
    fn update_base_velocity(&mut self, _ent: usize) {}
    fn link_edict(&mut self, _ent: usize, _touch_triggers: bool) {}
    fn impact(&mut self, _touch: usize, _clent: usize, _trace: &Trace) {}
    fn set_min_max_size(&mut self, _ent: usize, _mins: Vec3, _maxs: Vec3) {}
    #[allow(clippy::too_many_arguments)]
    fn start_sound_ex(
        &mut self,
        _ent: usize,
        _channel: i32,
        _sample: &str,
        _volume: f32,
        _attenuation: f32,
        _flags: i32,
        _pitch: i32,
        _exclude: bool,
    ) {
    }
    #[allow(clippy::too_many_arguments)]
    fn playback_event_full(
        &mut self,
        _flags: i32,
        _ent: usize,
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
    fn refresh_userinfo(&mut self) {}
    fn allow_lag_compensation(&self) -> bool {
        false
    }
    fn is_dedicated(&self) -> bool {
        false
    }
    fn particle(&mut self, _origin: Vec3, _color: i32, _life: f32, _zpos: i32, _zvel: i32) {}
    fn cvar_set_float(&mut self, _name: &str, _value: f32) {}
    fn setup_hulls(
        &mut self,
        _mins: &mut [Vec3; MAX_MAP_HULLS],
        _maxs: &mut [Vec3; MAX_MAP_HULLS],
    ) {
    }
    /// dllFuncs.pfnGetHullBounds(i,...) -> Some((mins,maxs)) если DLL задала.
    fn get_hull_bounds(&self, _i: usize) -> Option<(Vec3, Vec3)> {
        None
    }
    fn dev_error(&mut self, msg: &str) {
        eprintln!("{}", msg);
    }
}

// --- PM RUN: реальный шаг игрока (локальная адаптация W2-B074 player_step) ---
//
// Сама `PM_Move` в C живёт в game DLL (pm_shared) и в `sv_pmove.c` видна
// только как `svgame.dllFuncs.pfnPM_Move(svgame.pmove, true)` между
// SV_SetupPMove и SV_FinishPMove. Здесь — локальная реализация той же
// семантики поверх типов этого батча (без зависимости от w2_b074):
// gravity -> ground friction -> accelerate (земля/воздух) -> jump ->
// moving-ground импульс -> bump-move по hull-трейсу мира -> ground probe.
// Константы — cvar-дефолты sv_main.c (sv_gravity=800, sv_friction=4,
// sv_stopspeed=100, sv_maxspeed=320, sv_accelerate/sv_airaccelerate=10,
// sv_maxvelocity=2000); jump 270 — HL SDK PM_JumpVelocity (как в W2-B074).

pub const PLAYER_GRAVITY: f32 = 800.0; // Cvar_Get("sv_gravity","800") sv_main.c
pub const PLAYER_FRICTION: f32 = 4.0; // Cvar_Get("sv_friction","4")
pub const PLAYER_STOPSPEED: f32 = 100.0; // Cvar_Get("sv_stopspeed","100")
pub const PLAYER_MAXSPEED: f32 = 320.0; // Cvar_Get("sv_maxspeed","320")
pub const PLAYER_ACCELERATE: f32 = 10.0; // Cvar_Get("sv_accelerate","10")
pub const PLAYER_AIRACCELERATE: f32 = 10.0; // Cvar_Get("sv_airaccelerate","10")
pub const PLAYER_MAXVELOCITY: f32 = 2000.0; // Cvar_Get("sv_maxvelocity","2000")
pub const PLAYER_STEPSIZE: f32 = 18.0; // Cvar_Get("sv_stepsize","18"); step-up не портирован
pub const PLAYER_JUMP_VELOCITY: f32 = 270.0; // HL SDK PM_JumpVelocity; в engine C нет

pub const IN_JUMP: u16 = 1 << 1;
pub const IN_DUCK: u16 = 1 << 2;

pub const PLAYER_HULL1_MINS: Vec3 = [-16.0, -16.0, -36.0]; // GI client_mins[1]
pub const PLAYER_HULL1_MAXS: Vec3 = [16.0, 16.0, 36.0]; // GI client_maxs[1]
pub const PLAYER_VIEW_OFS: Vec3 = [0.0, 0.0, 28.0]; // standing eye
pub const PLAYER_DUCK_VIEW_OFS: Vec3 = [0.0, 0.0, 12.0]; // duck eye (как W2-B074)

pub const PM_DIST_EPSILON: f32 = 1.0 / 32.0; // mod_local.h DIST_EPSILON

/// Конфиг шага [`pm_move_step`]; Default = cvar-дефолты sv_main.c.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PmStepConfig {
    pub gravity: f32,
    pub friction: f32,
    pub stopspeed: f32,
    pub maxspeed: f32,
    pub accelerate: f32,
    pub airaccelerate: f32,
    pub maxvelocity: f32,
    pub jump_velocity: f32,
    pub ent_gravity: f32,
    pub view_ofs: Vec3,
    pub duck_view_ofs: Vec3,
}
impl Default for PmStepConfig {
    fn default() -> Self {
        PmStepConfig {
            gravity: PLAYER_GRAVITY,
            friction: PLAYER_FRICTION,
            stopspeed: PLAYER_STOPSPEED,
            maxspeed: PLAYER_MAXSPEED,
            accelerate: PLAYER_ACCELERATE,
            airaccelerate: PLAYER_AIRACCELERATE,
            maxvelocity: PLAYER_MAXVELOCITY,
            jump_velocity: PLAYER_JUMP_VELOCITY,
            ent_gravity: 1.0,
            view_ofs: PLAYER_VIEW_OFS,
            duck_view_ofs: PLAYER_DUCK_VIEW_OFS,
        }
    }
}

/// Шов hull-трейса для [`pm_move_step`]: трейс халла игрока от `start`
/// до `end` в world-координатах центра. Бланкетно реализован для любого
/// [`PmoveWorld`] поверх `player_trace_ext` (реальный мир/BSP
/// переопределяет именно его, как `PM_PlayerTraceExt` в C).
pub trait PmHullTrace {
    fn pm_hull_trace(&self, pm: &PlayerMove, start: Vec3, end: Vec3) -> PmTrace;
}

impl<W: PmoveWorld> PmHullTrace for W {
    fn pm_hull_trace(&self, pm: &PlayerMove, start: Vec3, end: Vec3) -> PmTrace {
        let n = pm.numphysent.min(pm.physents.len());
        self.player_trace_ext(pm, start, end, 0, &pm.physents[..n], -1, None)
    }
}

/// Синтетический плоский пол для тестов и fallback (аналог
/// `FlatHullWorld` из W2-B074, типы этого батча): твёрдая
/// полуплоскость ниже `floor_z` в p-space (`p = pos + player_mins`,
/// как hull1 при `clip_mins == player_mins`); центр игрока встаёт на
/// `floor_z - player_mins.z` (hull1: пол 0 -> центр 36). Опциональная
/// стена `wall_x` — в centre-space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlatPmWorld {
    pub floor_z: f32,
    pub wall_x: Option<f32>,
    pub player_mins: Vec3,
}

impl FlatPmWorld {
    pub fn new(floor_z: f32) -> Self {
        FlatPmWorld {
            floor_z,
            wall_x: None,
            player_mins: PLAYER_HULL1_MINS,
        }
    }
    pub fn with_wall_x(floor_z: f32, wall_x: f32) -> Self {
        FlatPmWorld {
            floor_z,
            wall_x: Some(wall_x),
            player_mins: PLAYER_HULL1_MINS,
        }
    }
    fn seg_hit(a: f32, b: f32, level: f32) -> Option<f32> {
        if b < level && a >= level {
            let span = a - b;
            if span > 0.0 {
                return Some((a - level) / span);
            }
        }
        None
    }
    fn contents_at(&self, pos: Vec3) -> i32 {
        let off = [
            -self.player_mins[0],
            -self.player_mins[1],
            -self.player_mins[2],
        ];
        let p = vec_sub(pos, off);
        if p[2] < self.floor_z || self.wall_x.map_or(false, |wx| p[0] > wx - off[0]) {
            CONTENTS_SOLID
        } else {
            CONTENTS_EMPTY
        }
    }
}

impl PmoveWorld for FlatPmWorld {
    fn player_trace_ext(
        &self,
        _pm: &PlayerMove,
        start: Vec3,
        end: Vec3,
        _flags: i32,
        _ents: &[PhysEnt],
        _ignore_pe: i32,
        _filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        let off = [
            -self.player_mins[0],
            -self.player_mins[1],
            -self.player_mins[2],
        ];
        let p1 = vec_sub(start, off);
        let p2 = vec_sub(end, off);
        let mut fraction = 1.0f32;
        let mut normal: Vec3 = [0.0, 0.0, 1.0];
        if let Some(f) = Self::seg_hit(p1[2], p2[2], self.floor_z) {
            if f < fraction {
                fraction = f;
                normal = [0.0, 0.0, 1.0];
            }
        }
        if let Some(wx) = self.wall_x {
            let level = wx - off[0];
            if let Some(f) = Self::seg_hit(p2[0], p1[0], level) {
                if f < fraction {
                    fraction = f;
                    normal = [-1.0, 0.0, 0.0];
                }
            }
        }
        let startsolid =
            p1[2] < self.floor_z || self.wall_x.map_or(false, |wx| p1[0] > wx - off[0]);
        if startsolid {
            return PmTrace {
                fraction: 0.0,
                endpos: start,
                plane: PmPlane { normal, dist: 0.0 },
                startsolid: true,
                ..Default::default()
            };
        }
        PmTrace {
            fraction,
            endpos: vec_ma(start, fraction, vec_sub(end, start)),
            plane: PmPlane { normal, dist: 0.0 },
            inopen: fraction >= 1.0,
            ..Default::default()
        }
    }
    fn true_point_contents(&self, p: Vec3) -> i32 {
        self.contents_at(p)
    }
    fn hull_point_contents(&self, _hull: i32, _num: i32, p: Vec3) -> i32 {
        self.contents_at(p)
    }
}

// --- PM WORLD: адаптер PmoveWorld поверх w2_b074::BspHullWorld ---
//
// Реальный BSP hull-трейс мира: порт PM_RecursiveHullCheck +
// PM_HullPointContents (pm_trace.c) живёт в W2-B074 как
// `BspHullWorld`/`PlayerHullWorld`. Этот адаптер закрывает колбэки
// playermove_t (pm_defs.h), которые в C являются тонкими обёртками
// sv_pmove.c над PM_PlayerTraceExt / PM_TestPlayerPosition /
// PM_HullForBsp / PM_HullPointContents, только для мировой BSP-geометрии
// (physent[0], как в SV_AddLinksToPmove):
//   - player_trace_ext   <- PM_PlayerTraceExt(world only)
//   - test_player_position <- PM_TestPlayerPosition(world only)
//   - trace_line         <- PM_TraceLine[Ex] (usehull, hull0 при 2)
//   - hull_point_contents <- PM_HullPointContents (локальные координаты)
//   - true_point_contents <- SV_TruePointContents (нужен hull0)
//   - hull_for_bsp       <- PM_HullForBsp (world hull1 offset)
//   - recursive_hull_check <- SV_RecursiveHullCheck (локальные координаты,
//     для pfn_trace_model)
// НЕ закрыто (остаются дефолты трейта, см. SUMMARY "PM WORLD"):
// studio/bbox/custom physents, TraceTexture/Surface (faces+texinfo),
// GetModelType/Bounds (model_t), clip_pmove_to_entity (physFuncs),
// particle/sound/event (PmoveHost: BF-сеть / SV_StartSoundEx /
// SV_PlaybackEventFull — не мир).

use w2_b074::PlayerHullWorld as _;

/// [`PmoveWorld`] поверх [`w2_b074::BspHullWorld`]: главный халл —
/// player hull мира (hull1 при usehull по умолчанию), опциональный
/// `hull0` — точечный халл мира для `usehull == 2` (PM_TraceLine с
/// точечным халлом и PM_TraceModel). Интегратор собирает халлы из
/// `w2_b054::BrushModel` (planes/clipnodes/clip_mins/clip_maxs) и
/// обязан передать в `BspHullWorld::new` для каждого халла
/// `player_mins = pmove.player_mins[usehull]` этого халла (offset
/// считается внутри, как PM_HullForBsp).
#[derive(Clone, Debug)]
pub struct BspPmoveWorld {
    pub hull: w2_b074::BspHullWorld,
    pub hull0: Option<w2_b074::BspHullWorld>,
}

impl BspPmoveWorld {
    pub fn new(hull: w2_b074::BspHullWorld) -> Self {
        BspPmoveWorld { hull, hull0: None }
    }
    pub fn with_hull0(mut self, hull0: w2_b074::BspHullWorld) -> Self {
        self.hull0 = Some(hull0);
        self
    }
    /// Халл по usehull как в PM_HullForBsp: 2 -> hull0 (если задан,
    /// иначе главный), остальное -> главный.
    fn selected(&self, usehull: i32) -> &w2_b074::BspHullWorld {
        if usehull == 2 {
            self.hull0.as_ref().unwrap_or(&self.hull)
        } else {
            &self.hull
        }
    }
    fn selected_by_id(&self, hull_id: i32) -> &w2_b074::BspHullWorld {
        if hull_id == 0 {
            self.hull0.as_ref().unwrap_or(&self.hull)
        } else {
            &self.hull
        }
    }
    fn no_hit(end: Vec3) -> PmTrace {
        // trace_total из PM_PlayerTraceExt при пустом наборе энтити
        PmTrace {
            fraction: 1.0,
            endpos: end,
            inopen: true,
            ent: -1,
            ..Default::default()
        }
    }
    /// w2_b074::Trace -> PmTrace. plane.dist как в C для
    /// неповёрнутых энтити: DotProduct(endpos, normal).
    /// Отклонение: inwater всегда false, inopen выводится из
    /// fraction>=1 (у W2-B074 Trace нет inopen/inwater полей;
    /// contents листьев контракта — только EMPTY/SOLID).
    fn convert(tr: &w2_b074::Trace, ent: i32) -> PmTrace {
        let hit = tr.startsolid || tr.fraction < 1.0;
        PmTrace {
            allsolid: tr.allsolid,
            startsolid: tr.startsolid,
            inopen: tr.fraction >= 1.0 && !tr.startsolid,
            inwater: false,
            fraction: tr.fraction,
            endpos: tr.endpos,
            plane: PmPlane {
                normal: tr.plane_normal,
                dist: pm_dot(tr.endpos, tr.plane_normal),
            },
            ent: if hit { ent } else { -1 },
            deltavelocity: [0.0; 3],
            hitgroup: 0,
        }
    }
    /// Мир пропущен фильтром/ignore_pe == 0 (мировая physent[0])?
    fn world_skipped(
        ents: &[PhysEnt],
        ignore_pe: i32,
        filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> bool {
        if ignore_pe == 0 {
            return true;
        }
        match (filter, ents.first()) {
            (Some(f), Some(pe0)) => f(pe0),
            _ => false,
        }
    }
    fn world_trace(&self, usehull: i32, start: Vec3, end: Vec3, skip: bool) -> PmTrace {
        if skip {
            return Self::no_hit(end);
        }
        let tr = self.selected(usehull).player_hull_trace(start, end);
        // мир — physents[0] (SV_AddLinksToPmove)
        Self::convert(&tr, 0)
    }
}

impl PmoveWorld for BspPmoveWorld {
    /// PM_PlayerTraceEx только по мировой геометрии. Отклонения от
    /// PM_PlayerTraceExt: энтити кроме physents[0] не трейсятся
    /// (studio/bbox/custom/rotated-BSP physents — вне адаптера),
    /// флаги PM_STUDIO_*/PM_GLASS_IGNORE/PM_CUSTOM_IGNORE
    /// игнорируются, PM_WORLD_ONLY не нужен (и так только мир).
    fn player_trace_ext(
        &self,
        pm: &PlayerMove,
        start: Vec3,
        end: Vec3,
        _flags: i32,
        ents: &[PhysEnt],
        ignore_pe: i32,
        filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        let skip = Self::world_skipped(ents, ignore_pe, filter);
        self.world_trace(pm.usehull, start, end, skip)
    }

    /// PM_TraceLine[Ex]: явный usehull; usehull=2 -> hull0 (точечный
    /// трейс), flags выбирает physents/visents для filter/ignore.
    #[allow(clippy::too_many_arguments)]
    fn trace_line(
        &self,
        pm: &PlayerMove,
        start: Vec3,
        end: Vec3,
        flags: i32,
        usehull: i32,
        ignore_pe: i32,
        filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        let n = if flags == PM_TRACELINE_ANYVISIBLE {
            pm.numvisent.min(pm.visents.len())
        } else {
            pm.numphysent.min(pm.physents.len())
        };
        let ents: &[PhysEnt] = if flags == PM_TRACELINE_ANYVISIBLE {
            &pm.visents[..n]
        } else {
            &pm.physents[..n]
        };
        let skip = Self::world_skipped(ents, ignore_pe, filter);
        self.world_trace(usehull, start, end, skip)
    }

    /// PM_TestPlayerPosition (только мир): contents загруженного
    /// халла в точке `pos` (центр игрока); SOLID -> индекс мировой
    /// physent (0), иначе -1 (свободно) — дословно как C
    /// (`return i` / `return -1 // didn't hit anything`).
    /// ptrace заполняется нулевым трейсом ОТ pm.origin (квирк C:
    /// PM_PlayerTraceExt(pmove, pmove->origin, pmove->origin, ...),
    /// а не от `pos`).
    fn test_player_position(
        &self,
        pm: &PlayerMove,
        pos: Vec3,
        filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> (i32, PmTrace) {
        let n = pm.numphysent.min(pm.physents.len());
        let ptrace =
            self.player_trace_ext(pm, pm.origin, pm.origin, 0, &pm.physents[..n], -1, filter);
        if Self::world_skipped(&pm.physents[..n], -1, filter) {
            return (-1, ptrace);
        }
        let cont = self.selected(pm.usehull).player_hull_contents(pos);
        if cont == CONTENTS_SOLID {
            (0, ptrace)
        } else {
            (-1, ptrace)
        }
    }

    /// SV_TruePointContents: точечные (без расширения) contents точки
    /// по мировому hull0. Без заданного hull0 — честный дефолт
    /// CONTENTS_EMPTY (главный халл здесь не годится: он расширен
    /// player_mins и отвечает на другой вопрос).
    fn true_point_contents(&self, p: Vec3) -> i32 {
        match &self.hull0 {
            Some(h0) => h0.player_hull_contents(p),
            None => CONTENTS_EMPTY,
        }
    }

    /// PM_HullPointContents: `p` — уже локальные координаты халла
    /// (вызывающий вычел offset, как в C). hull_id 0 -> hull0.
    fn hull_point_contents(&self, hull: i32, num: i32, p: Vec3) -> i32 {
        self.selected_by_id(hull).hull_point_contents_local(num, p)
    }

    /// PM_HullForBsp для мирового халла: hull_id по свитчу C
    /// (usehull 1->3, 2->0, 3->2, иначе 1), offset =
    /// clip_mins(selected) - player_mins[usehull] + pe.origin, где
    /// player_mins[usehull] — сохранённый в BspHullWorld (см. new).
    /// Отклонение: duck-hull (id 3) и hull2 (id 2) не хранятся —
    /// offset/clip_mins берутся от главного халла, hull_id при этом
    /// возвращается по C-таблице.
    fn hull_for_bsp(&self, pe: &PhysEnt, usehull: i32) -> (i32, Vec3) {
        let hull_id = match usehull {
            1 => 3,
            2 => 0,
            3 => 2,
            _ => 1,
        };
        let w = self.selected_by_id(hull_id);
        // offset() = clip_mins - player_mins + origin(сохранённый);
        // C хочет pe.origin вместо сохранённого origin мира.
        let offset = vec_add(vec_sub(w.offset(), w.origin), pe.origin);
        (hull_id, offset)
    }

    /// SV_RecursiveHullCheck в локальных координатах халла (точку
    /// входа уже сместил pfn_trace_model: start-offset или матрицей).
    /// BspHullWorld трейсит в мировых координатах центра и сам вычитает
    /// offset — поэтому сдвигаемся обратно на offset, трейсим, а
    /// endpos/dist пересчитываем в локальные. ent всегда None
    /// (pfnTraceModel в C тоже ставит trace->ent = NULL).
    fn recursive_hull_check(&self, hull: i32, start: Vec3, end: Vec3) -> Trace {
        let w = self.selected_by_id(hull);
        let off = w.offset();
        let tr = w.player_hull_trace(vec_add(start, off), vec_add(end, off));
        let local_end = vec_lerp(start, tr.fraction, end);
        Trace {
            allsolid: tr.allsolid,
            startsolid: tr.startsolid,
            inopen: tr.fraction >= 1.0 && !tr.startsolid,
            inwater: false,
            fraction: tr.fraction,
            endpos: local_end,
            plane: PmPlane {
                normal: tr.plane_normal,
                dist: pm_dot(local_end, tr.plane_normal),
            },
            ent: None,
            hitgroup: 0,
        }
    }
    // Остальное — дефолты трейта (честно, см. SUMMARY "PM WORLD"):
    // model_info/get_model_type/get_model_bounds (нет model_t),
    // trace_texture/trace_surface (нет faces/texinfo),
    // clip_pmove_to_entity (custom physFuncs нет).
}

fn pm_fin(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

fn pm_fin3(v: Vec3) -> Vec3 {
    [pm_fin(v[0]), pm_fin(v[1]), pm_fin(v[2])]
}

fn pm_dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `SV_ClipVelocity` (overbounce=1.0 в [`pm_move_step`]): скорость
/// минус проекция на нормаль, компоненты (-1,1) зануляются.
pub fn pm_clip_velocity(vel: Vec3, normal: Vec3, overbounce: f32) -> Vec3 {
    let backoff = pm_dot(vel, normal) * overbounce;
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        out[i] = vel[i] - normal[i] * backoff;
        if out[i] > -1.0 && out[i] < 1.0 {
            out[i] = 0.0;
        }
    }
    out
}

fn pm_clamp_velocity(v: Vec3, maxv: f32) -> Vec3 {
    let m = if maxv.is_finite() && maxv > 0.0 {
        maxv
    } else {
        PLAYER_MAXVELOCITY
    };
    [v[0].clamp(-m, m), v[1].clamp(-m, m), v[2].clamp(-m, m)]
}

/// Трение земли (`SV_Physics_Step`): `newspeed = speed -
/// dt*max(speed,stopspeed)*friction`, масштаб только XY.
fn pm_ground_friction(vel: &mut Vec3, dt: f32, cfg: &PmStepConfig) {
    let speed = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
    if speed <= 0.0 || !speed.is_finite() {
        return;
    }
    let control = if speed < cfg.stopspeed {
        cfg.stopspeed
    } else {
        speed
    };
    let mut newspeed = speed - dt * control * cfg.friction;
    if newspeed < 0.0 {
        newspeed = 0.0;
    }
    let scale = newspeed / speed;
    vel[0] *= scale;
    vel[1] *= scale;
}

/// `PM_Accelerate`: рост скорости к wishspeed вдоль wishdir не
/// быстрее, чем `accel*wishspeed*dt`.
fn pm_accelerate(vel: &mut Vec3, wishdir: Vec3, wishspeed: f32, accel: f32, dt: f32) {
    let wishspeed = if wishspeed.is_finite() && wishspeed > 0.0 {
        wishspeed
    } else {
        0.0
    };
    if wishspeed <= 0.0 {
        return;
    }
    let len = (wishdir[0] * wishdir[0] + wishdir[1] * wishdir[1] + wishdir[2] * wishdir[2]).sqrt();
    if len <= 0.0 || !len.is_finite() {
        return;
    }
    let dir = [wishdir[0] / len, wishdir[1] / len, wishdir[2] / len];
    let current = pm_dot(*vel, dir);
    let add = wishspeed - current;
    if add <= 0.0 {
        return;
    }
    let accel_speed = accel * wishspeed * dt;
    let f = if accel_speed < add { accel_speed } else { add };
    *vel = vec_ma(*vel, f, dir);
}

/// Один реальный шаг игрока по `PlayerMove` этого батча — тело
/// серверного `pfnPM_Move`. Семантика 1-в-1 с `w2_b074::player_step`
/// (gravity/friction/accelerate/jump/bump/probe), типы локальные:
/// origin — центр халла; `onground` на выходе — индекс physent земли
/// (мир после setup всегда `physents[0]`, поэтому 0) или -1 в воздухе,
/// что `finish_pmove` превращает в FL_ONGROUND/groundentity; duck даёт
/// `usehull=1`/`view_ofs` z=12, стойка — `0`/28 (индексы массивов
/// этого батча, не HL hull-номера 1/3 из W2-B074). Эффективный конфиг:
/// `pm.gravity>0` перебивает ent_gravity, `pm.friction>0` — friction,
/// `pm.maxspeed>0` — maxspeed с клампом `clientmaxspeed>0`. dt:
/// `pm.frametime`, если >0, иначе `cmd.msec/1000` (SV_SetupPMove в C
/// frametime не ставит — только globals; setup_pmove здесь теперь
/// ставит). Нет water/swim, step-up и лестниц (deviations как в
/// W2-B074); `dead`/`spectator`/`movetype` игнорируются.
pub fn pm_move_step(pm: &mut PlayerMove, world: &dyn PmHullTrace, cfg_in: &PmStepConfig) {
    let mut cfg = *cfg_in;
    if pm.gravity.is_finite() && pm.gravity > 0.0 {
        cfg.ent_gravity = pm.gravity;
    }
    if pm.friction.is_finite() && pm.friction > 0.0 {
        cfg.friction = pm.friction;
    }
    if pm.maxspeed.is_finite() && pm.maxspeed > 0.0 {
        cfg.maxspeed = pm.maxspeed;
    }
    if pm.clientmaxspeed.is_finite() && pm.clientmaxspeed > 0.0 {
        cfg.maxspeed = cfg.maxspeed.min(pm.clientmaxspeed);
    }
    let dt_raw = if pm.frametime.is_finite() && pm.frametime > 0.0 {
        pm.frametime
    } else {
        pm.cmd.msec as f32 * 0.001
    };
    let dt = if dt_raw.is_finite() && dt_raw > 0.0 {
        dt_raw
    } else {
        0.0
    };
    let mut origin = pm_fin3(pm.origin);
    let mut vel = pm_fin3(pm.velocity);
    let mut basevel = pm_fin3(pm.basevelocity);
    let ducked = pm.cmd.buttons & IN_DUCK != 0;
    let usehull: i32 = if ducked { 1 } else { 0 };
    let view_ofs = if ducked {
        cfg.duck_view_ofs
    } else {
        cfg.view_ofs
    };
    let was_onground = pm.onground >= 0 || pm.flags & FL_ONGROUND != 0;
    let mut ground_ent: i32 = 0;

    if dt > 0.0 {
        // gravity (SV_AddGravity) + basevelocity-z fold
        vel[2] -= cfg.ent_gravity * cfg.gravity * dt;
        vel[2] += basevel[2] * dt;
        basevel[2] = 0.0;
        vel = pm_clamp_velocity(vel, cfg.maxvelocity);
        // ground friction только если был на земле
        if was_onground {
            pm_ground_friction(&mut vel, dt, &cfg);
        }
        // accelerate по wishdir (yaw-only базис, pitch игнорируется —
        // то же отклонение, что в W2-B074)
        let yaw = pm_fin(pm.cmd.viewangles[YAW]).to_radians();
        let (sy, cy) = yaw.sin_cos();
        let forward = [cy, sy, 0.0];
        let right = [-sy, cy, 0.0];
        let fmove = pm_fin(pm.cmd.forwardmove);
        let smove = pm_fin(pm.cmd.sidemove);
        let wish = [
            forward[0] * fmove + right[0] * smove,
            forward[1] * fmove + right[1] * smove,
            0.0,
        ];
        let wishspeed = (wish[0] * wish[0] + wish[1] * wish[1]).sqrt();
        if wishspeed > 0.0 {
            let accel = if was_onground {
                cfg.accelerate
            } else {
                cfg.airaccelerate
            };
            let cap = if was_onground {
                cfg.maxspeed
            } else {
                cfg.maxspeed.min(30.0)
            };
            pm_accelerate(&mut vel, wish, wishspeed.min(cap), accel, dt);
        }
        // jump только с земли
        if was_onground && pm.cmd.buttons & IN_JUMP != 0 {
            vel[2] = cfg.jump_velocity;
        }
        vel = pm_clamp_velocity(vel, cfg.maxvelocity);
        // moving-ground импульс
        if !(basevel[0] == 0.0 && basevel[1] == 0.0 && basevel[2] == 0.0) {
            vel = vec_ma(vel, 1.0 + dt * 0.5, basevel);
        }
        // bump-move до 4 попыток
        let mut time_left = dt;
        let mut bump = 0;
        while bump < 4 && time_left > 0.0 {
            bump += 1;
            let end = vec_ma(origin, time_left, vel);
            let trace = world.pm_hull_trace(pm, origin, end);
            if trace.allsolid {
                vel = [0.0; 3];
                break;
            }
            let descent = end[2] < origin[2];
            origin = trace.endpos;
            if trace.fraction >= 1.0 {
                break;
            }
            if trace.plane.normal[2] > 0.7 && trace.ent >= 0 {
                ground_ent = trace.ent;
            }
            time_left -= time_left * trace.fraction;
            let n = trace.plane.normal;
            vel = pm_clip_velocity(vel, n, 1.0);
            if n[2] > 0.7 && vel[2] < cfg.gravity * dt && descent {
                vel[2] = 0.0;
            }
            if vec_is_null(vel) {
                break;
            }
        }
        origin = pm_fin3(origin);
        vel = pm_fin3(vel);
        pm.oldbuttons = pm.cmd.buttons as i32;
    }

    // ground probe на 2*DIST_EPSILON вниз
    let mut onground = false;
    if dt > 0.0 {
        let under = [origin[0], origin[1], origin[2] - PM_DIST_EPSILON * 2.0];
        let probe = world.pm_hull_trace(pm, origin, under);
        if probe.fraction < 1.0 || probe.startsolid {
            onground = true;
            if probe.ent >= 0 {
                ground_ent = probe.ent;
            }
        }
        if onground && vel[2] < 0.0 {
            vel[2] = 0.0;
        }
    } else if was_onground {
        onground = true;
    }

    pm.origin = origin;
    pm.velocity = pm_fin3(vel);
    pm.basevelocity = basevel;
    pm.view_ofs = view_ofs;
    pm.usehull = usehull;
    pm.b_in_duck = ducked;
    pm.onground = if onground { ground_ent } else { -1 };
    if ducked {
        pm.flags |= FL_DUCKING;
    } else {
        pm.flags &= !FL_DUCKING;
    }
    if onground {
        pm.flags |= FL_ONGROUND;
    } else {
        pm.flags &= !FL_ONGROUND;
    }
}

/// Реальный хост шага с синтетическим плоским полом: `pm_move` зовёт
/// [`pm_move_step`] по своему [`FlatPmWorld`]. Для `SvPmove` пол хоста
/// должен совпадать с геометрией мира (для FlatPmWorld — тот же
/// floor_z); для реального BSP-мира — [`WorldStepHost`] либо
/// переопределение `pm_move_with_world`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerStepHost {
    pub world: FlatPmWorld,
    pub cfg: PmStepConfig,
}

impl PlayerStepHost {
    pub fn new(floor_z: f32) -> Self {
        PlayerStepHost {
            world: FlatPmWorld::new(floor_z),
            cfg: PmStepConfig::default(),
        }
    }
    pub fn with_config(world: FlatPmWorld, cfg: PmStepConfig) -> Self {
        PlayerStepHost { world, cfg }
    }
}

impl PmoveHost for PlayerStepHost {
    fn pm_move(&mut self, pm: &mut PlayerMove, _server: bool) {
        pm_move_step(pm, &self.world, &self.cfg);
    }
}

/// Реальный хост шага поверх собственного мира (клон мира движка у
/// интегратора): `pm_move` зовёт [`pm_move_step`] по хранимому миру.
#[derive(Clone, Debug)]
pub struct WorldStepHost<W: PmoveWorld> {
    pub world: W,
    pub cfg: PmStepConfig,
}

impl<W: PmoveWorld> WorldStepHost<W> {
    pub fn new(world: W) -> Self {
        WorldStepHost {
            world,
            cfg: PmStepConfig::default(),
        }
    }
}

impl<W: PmoveWorld> PmoveHost for WorldStepHost<W> {
    fn pm_move(&mut self, pm: &mut PlayerMove, _server: bool) {
        pm_move_step(pm, &self.world, &self.cfg);
    }
}

// --- чистые хелперы ---

/// pfnPointContents: currents схлопываются в CONTENTS_WATER.
pub fn point_contents_map(cont: i32) -> i32 {
    if cont <= CONTENTS_CURRENT_0 && cont >= CONTENTS_CURRENT_DOWN {
        CONTENTS_WATER
    } else {
        cont
    }
}

/// pfnParticle: байт z-скорости и жизни (BF_WriteChar/BF_WriteByte строки).
pub fn particle_zvel_byte(zpos: i32, zvel: i32) -> i32 {
    bound_i32(-128, ((zpos * zvel) as f32 * 16.0) as i32, 127)
}
pub fn particle_life_byte(life: f32) -> i32 {
    bound_i32(0, (life * 8.0) as i32, 255)
}

/// SV_UnlagCheckTeleport: >128 по любой оси.
pub fn unlag_check_teleport(old_pos: Vec3, new_pos: Vec3) -> bool {
    for i in 0..3 {
        if (old_pos[i] - new_pos[i]).abs() > 128.0 {
            return true;
        }
    }
    false
}

/// SV_ShouldUnlagForPlayer
pub fn should_unlag_for_player(config: &SvConfig, cl: &Client) -> bool {
    if config.unlag == 0 {
        return false;
    }
    if config.maxclients <= 1 {
        return false;
    }
    if cl.state != ClientState::Spawned {
        return false;
    }
    if !cl.local_weapons || !cl.lag_compensation {
        return false;
    }
    true
}

/// SV_FindEntInPack
pub fn find_ent_in_pack<'a>(
    packet_entities: &'a [EntityState],
    num_client_entities: usize,
    index: i32,
    frame: &ClientFrame,
) -> Option<&'a EntityState> {
    if num_client_entities == 0 || packet_entities.is_empty() {
        return None;
    }
    for j in 0..frame.num_entities {
        let idx = ((frame.first_entity + j) as usize) % num_client_entities;
        let state = &packet_entities[idx % packet_entities.len()];
        if state.number == index {
            return Some(state);
        }
    }
    None
}

// --- матрица для pfnTraceModel (matrixlib.c, scale=1) ---
pub type Mat4 = [[f32; 4]; 4];

const M_PI2: f32 = 6.28318530717958647693;

pub fn matrix_create_from_entity(angles: Vec3, origin: Vec3, scale: f32) -> Mat4 {
    let mut out = [[0.0f32; 4]; 4];
    let sin_cos = |deg: f32| -> (f32, f32) {
        let a = deg * (M_PI2 / 360.0);
        (a.sin(), a.cos())
    };
    if angles[ROLL] != 0.0 {
        let (sy, cy) = sin_cos(angles[YAW]);
        let (sp, cp) = sin_cos(angles[PITCH]);
        let (sr, cr) = sin_cos(angles[ROLL]);
        out[0] = [
            (cp * cy) * scale,
            (sr * sp * cy + cr * -sy) * scale,
            (cr * sp * cy + -sr * -sy) * scale,
            origin[0],
        ];
        out[1] = [
            (cp * sy) * scale,
            (sr * sp * sy + cr * cy) * scale,
            (cr * sp * sy + -sr * cy) * scale,
            origin[1],
        ];
        out[2] = [
            (-sp) * scale,
            (sr * cp) * scale,
            (cr * cp) * scale,
            origin[2],
        ];
    } else if angles[PITCH] != 0.0 {
        let (sy, cy) = sin_cos(angles[YAW]);
        let (sp, cp) = sin_cos(angles[PITCH]);
        out[0] = [
            (cp * cy) * scale,
            (-sy) * scale,
            (sp * cy) * scale,
            origin[0],
        ];
        out[1] = [(cp * sy) * scale, cy * scale, (sp * sy) * scale, origin[1]];
        out[2] = [(-sp) * scale, 0.0, cp * scale, origin[2]];
    } else if angles[YAW] != 0.0 {
        let (sy, cy) = sin_cos(angles[YAW]);
        out[0] = [cy * scale, (-sy) * scale, 0.0, origin[0]];
        out[1] = [sy * scale, cy * scale, 0.0, origin[1]];
        out[2] = [0.0, 0.0, scale, origin[2]];
    } else {
        out[0] = [scale, 0.0, 0.0, origin[0]];
        out[1] = [0.0, scale, 0.0, origin[1]];
        out[2] = [0.0, 0.0, scale, origin[2]];
    }
    out[3] = [0.0, 0.0, 0.0, 1.0];
    out
}

pub fn matrix_vector_i_transform(m: &Mat4, v: Vec3) -> Vec3 {
    let dir = [v[0] - m[0][3], v[1] - m[1][3], v[2] - m[2][3]];
    [
        dir[0] * m[0][0] + dir[1] * m[1][0] + dir[2] * m[2][0],
        dir[0] * m[0][1] + dir[1] * m[1][1] + dir[2] * m[2][1],
        dir[0] * m[0][2] + dir[1] * m[1][2] + dir[2] * m[2][2],
    ]
}

pub fn matrix_transform_positive_plane(m: &Mat4, normal: Vec3, d: f32) -> (Vec3, f32) {
    let scale = (m[0][0] * m[0][0] + m[0][1] * m[0][1] + m[0][2] * m[0][2]).sqrt();
    let iscale = 1.0 / scale;
    let out = [
        (normal[0] * m[0][0] + normal[1] * m[0][1] + normal[2] * m[0][2]) * iscale,
        (normal[0] * m[1][0] + normal[1] * m[1][1] + normal[2] * m[1][2]) * iscale,
        (normal[0] * m[2][0] + normal[1] * m[2][1] + normal[2] * m[2][2]) * iscale,
    ];
    let dist = d * scale + (out[0] * m[0][3] + out[1] * m[1][3] + out[2] * m[2][3]);
    (out, dist)
}

// --- pfnStuckTouch (чистая часть) ---
/// Возвращает true, если touch добавлен. В C дубликат по ent — ранний return,
/// переполнение — только MsgDev.
pub fn stuck_touch(pm: &mut PlayerMove, hitent: i32, tr: &PmTrace) -> bool {
    for i in 0..pm.numtouch {
        if pm.touchindex[i].ent == hitent {
            return false;
        }
    }
    if pm.numtouch >= MAX_PHYSENTS {
        return false;
    }
    let mut copy = *tr;
    copy.deltavelocity = pm.velocity;
    copy.ent = hitent;
    pm.touchindex[pm.numtouch] = copy;
    pm.numtouch += 1;
    true
}

// --- движок sv_pmove ---
pub struct SvPmove<W: PmoveWorld, H: PmoveHost> {
    pub world: W,
    pub host: H,
    pub pmove: PlayerMove,
    pub edicts: Vec<Edict>,
    pub clients: Vec<Client>,
    pub interp: Vec<Interp>,
    pub has_update: bool,
    pub config: SvConfig,
    pub packet_entities: Vec<EntityState>,
    pub num_client_entities: usize,
    pub realtime: f64,
    pub global_time: f64,
    pub global_frametime: f32,
    pub hostflags: i32,
    pub current_player: Option<usize>, // индекс клиента (svs.currentPlayer)
    pub groupop: i32,                  // svs.groupop
    pub update_backup: usize,          // SV_UPDATE_BACKUP
    pub game_player_mins: [Vec3; MAX_MAP_HULLS],
    pub game_player_maxs: [Vec3; MAX_MAP_HULLS],
}

impl<W: PmoveWorld, H: PmoveHost> SvPmove<W, H> {
    pub fn new(world: W, host: H, maxclients: usize) -> Self {
        let mut s = SvPmove {
            world,
            host,
            pmove: PlayerMove::default(),
            edicts: Vec::new(),
            clients: Vec::new(),
            interp: vec![Interp::default(); maxclients.max(1)],
            has_update: false,
            config: SvConfig {
                maxclients: maxclients as i32,
                ..SvConfig::default()
            },
            packet_entities: Vec::new(),
            num_client_entities: 0,
            realtime: 0.0,
            global_time: 0.0,
            global_frametime: 0.0,
            hostflags: 0,
            current_player: None,
            groupop: 0,
            update_backup: MULTIPLAYER_BACKUP,
            game_player_mins: [[0.0; 3]; MAX_MAP_HULLS],
            game_player_maxs: [[0.0; 3]; MAX_MAP_HULLS],
        };
        s.clients = (0..maxclients)
            .map(|_| Client {
                frames: vec![ClientFrame::default(); s.update_backup],
                ..Client::default()
            })
            .collect();
        s
    }

    pub fn edict_valid(&self, idx: usize) -> bool {
        self.edicts.get(idx).map(|e| e.is_valid()).unwrap_or(false)
    }

    // SV_GetTrueOrigin / SV_GetTrueMinMax
    pub fn true_origin(&self, cl_idx: usize, edictnum: usize, origin: &mut Vec3) {
        let cl = &self.clients[cl_idx];
        if !should_unlag_for_player(&self.config, cl) {
            return;
        }
        if let Some(it) = self.interp.get(edictnum) {
            if it.active && it.moving {
                *origin = it.oldpos;
            }
        }
    }

    pub fn true_minmax(&self, cl_idx: usize, edictnum: usize, mins: &mut Vec3, maxs: &mut Vec3) {
        let cl = &self.clients[cl_idx];
        if !should_unlag_for_player(&self.config, cl) {
            return;
        }
        if let Some(it) = self.interp.get(edictnum) {
            if it.active && it.moving {
                *mins = it.mins;
                *maxs = it.maxs;
            }
        }
    }

    /// SV_CopyEdictToPhysEnt. classname резолвится через self.edict_classname.
    pub fn copy_edict_to_phys_ent(
        &self,
        pe: &mut PhysEnt,
        ed_num: usize,
        ed: &Edict,
        classname: &str,
    ) -> bool {
        let model = match self.world.model_info(ed.v.modelindex) {
            Some(m) => m,
            None => return false,
        };
        pe.player = 0;
        pe.info = ed_num as i32;
        pe.origin = ed.v.origin;
        pe.angles = ed.v.angles;

        // client or bot
        if pe.info > 0 && pe.info <= self.config.maxclients {
            if let Some(cur) = self.current_player {
                let mut org = pe.origin;
                self.true_origin(cur, (pe.info - 1) as usize, &mut org);
                pe.origin = org;
            }
            if ed.v.flags & FL_CLIENT != 0 {
                copy_name(&mut pe.name, "player");
            } else if ed.v.flags & FL_FAKECLIENT != 0 {
                copy_name(&mut pe.name, "bot");
            }
            pe.player = pe.info;
        } else {
            copy_name(&mut pe.name, classname);
        }

        pe.model = None;
        pe.studiomodel = None;
        match ed.v.solid {
            SOLID_NOT | SOLID_BSP => {
                pe.model = Some(model);
                pe.mins = [0.0; 3];
                pe.maxs = [0.0; 3];
            }
            SOLID_BBOX => {
                if model.kind == ModelKind::Studio && model.flags & STUDIO_TRACE_HITBOX != 0 {
                    pe.studiomodel = Some(model);
                }
                pe.mins = ed.v.mins;
                pe.maxs = ed.v.maxs;
            }
            SOLID_CUSTOM => {
                pe.model = if model.kind == ModelKind::Brush {
                    Some(model)
                } else {
                    None
                };
                pe.studiomodel = if model.kind == ModelKind::Studio {
                    Some(model)
                } else {
                    None
                };
                pe.mins = ed.v.mins;
                pe.maxs = ed.v.maxs;
            }
            _ => {
                pe.studiomodel = if model.kind == ModelKind::Studio {
                    Some(model)
                } else {
                    None
                };
                pe.mins = ed.v.mins;
                pe.maxs = ed.v.maxs;
            }
        }

        pe.solid = ed.v.solid;
        pe.rendermode = ed.v.rendermode;
        pe.skin = ed.v.skin;
        pe.frame = ed.v.frame;
        pe.sequence = ed.v.sequence;
        pe.controller = ed.v.controller;
        pe.blending = ed.v.blending;
        pe.movetype = ed.v.movetype;
        pe.takedamage = ed.v.takedamage as i32; // C: float -> int в physent_t
        pe.team = ed.v.team;
        pe.classnumber = ed.v.playerclass;
        pe.blooddecal = 0;
        pe.iuser1 = ed.v.iuser1;
        pe.iuser2 = ed.v.iuser2;
        pe.iuser3 = ed.v.iuser3;
        pe.iuser4 = ed.v.iuser4;
        pe.fuser1 = ed.v.fuser1;
        pe.fuser2 = ed.v.fuser2;
        pe.fuser3 = ed.v.fuser3;
        pe.fuser4 = ed.v.fuser4;
        pe.vuser1 = ed.v.vuser1;
        pe.vuser2 = ed.v.vuser2;
        pe.vuser3 = ed.v.vuser3;
        pe.vuser4 = ed.v.vuser4;
        true
    }

    fn classname_of(&self, ed: &Edict) -> String {
        ed.classname_str.clone()
    }

    /// SV_AddLinksToPmove (рекурсивно по area-дереву).
    pub fn add_links_to_pmove(&mut self, node: &AreaNode, pmove_mins: Vec3, pmove_maxs: Vec3) {
        let pl_idx = (self.pmove.player_index + 1) as usize;
        if !self.edict_valid(pl_idx) {
            let msg = "SV_AddLinksToPmove: you have broken clients!".to_string();
            self.host.dev_error(&msg);
            return;
        }
        let pl_groupinfo = self.edicts[pl_idx].v.groupinfo;
        let pl_owner_id = pl_idx;

        // сначала собираем кандидатов (индексы), чтобы не держать borrow
        let members: Vec<usize> = node.solid_edicts.clone();
        for check_idx in members {
            if !self.edict_valid(check_idx) || check_idx >= self.edicts.len() {
                continue;
            }
            let check_group = self.edicts[check_idx].v.groupinfo;
            if check_group != 0 {
                let overlap = check_group & pl_groupinfo;
                if (self.groupop == 0 && overlap == 0) || (self.groupop == 1 && overlap != 0) {
                    continue;
                }
            }
            let owner = self.edicts[check_idx].owner;
            if (owner.is_some() && owner == Some(pl_owner_id))
                || self.edicts[check_idx].v.solid == SOLID_TRIGGER
            {
                continue;
            }

            // visent
            if self.pmove.numvisent < MAX_PHYSENTS {
                let slot = self.pmove.numvisent;
                let mut pe = PhysEnt::default();
                let ed = self.edicts[check_idx].clone();
                let classname = self.classname_of(&ed);
                if self.copy_edict_to_phys_ent(&mut pe, check_idx, &ed, &classname) {
                    self.pmove.visents[slot] = pe;
                    self.pmove.numvisent += 1;
                }
            }

            let v = self.edicts[check_idx].v;
            if v.solid == SOLID_NOT && (v.skin == CONTENTS_NONE || v.modelindex == 0) {
                continue;
            }
            if v.flags & FL_MONSTERCLIP != 0 && v.solid == SOLID_BSP {
                continue;
            }
            if check_idx == pl_idx {
                continue;
            }
            if self.config.corpse_solid == 0
                && ((v.flags & FL_CLIENT != 0 && v.health <= 0.0) || v.deadflag == DEAD_DEAD)
            {
                continue;
            }
            if vec_is_null(v.size) {
                continue;
            }

            let mut mins = v.absmin;
            let mut maxs = v.absmax;
            if v.flags & FL_CLIENT != 0 {
                if let Some(cur) = self.current_player {
                    self.true_minmax(cur, check_idx - 1, &mut mins, &mut maxs);
                }
            }
            if !bounds_intersect(pmove_mins, pmove_maxs, mins, maxs) {
                continue;
            }
            if self.pmove.numphysent < MAX_PHYSENTS {
                let slot = self.pmove.numphysent;
                let mut pe = PhysEnt::default();
                let ed = self.edicts[check_idx].clone();
                let classname = self.classname_of(&ed);
                if self.copy_edict_to_phys_ent(&mut pe, check_idx, &ed, &classname) {
                    self.pmove.physents[slot] = pe;
                    self.pmove.numphysent += 1;
                }
            }
        }

        if node.axis == -1 {
            return;
        }
        let axis = node.axis as usize;
        if pmove_maxs[axis] > node.dist {
            if let Some(child) = &node.children[0] {
                self.add_links_to_pmove(child, pmove_mins, pmove_maxs);
            }
        }
        if pmove_mins[axis] < node.dist {
            if let Some(child) = &node.children[1] {
                self.add_links_to_pmove(child, pmove_mins, pmove_maxs);
            }
        }
    }

    /// SV_AddLaddersToPmove
    pub fn add_ladders_to_pmove(&mut self, node: &AreaNode, pmove_mins: Vec3, pmove_maxs: Vec3) {
        let members: Vec<usize> = node.water_edicts.clone();
        for check_idx in members {
            if check_idx >= self.edicts.len() || !self.edict_valid(check_idx) {
                continue;
            }
            let v = self.edicts[check_idx].v;
            if v.solid != SOLID_NOT {
                continue;
            }
            let is_brush = match self.world.model_info(v.modelindex) {
                Some(m) => m.kind == ModelKind::Brush,
                None => false,
            };
            if !is_brush {
                continue;
            }
            if !bounds_intersect(pmove_mins, pmove_maxs, v.absmin, v.absmax) {
                continue;
            }
            if self.pmove.nummoveent >= MAX_MOVEENTS {
                return; // C: return из всей функции, включая рекурсию
            }
            let slot = self.pmove.nummoveent;
            let mut pe = PhysEnt::default();
            let ed = self.edicts[check_idx].clone();
            let classname = self.classname_of(&ed);
            if self.copy_edict_to_phys_ent(&mut pe, check_idx, &ed, &classname) {
                self.pmove.moveents[slot] = pe;
                self.pmove.nummoveent += 1;
            }
        }
        if node.axis == -1 {
            return;
        }
        let axis = node.axis as usize;
        if pmove_maxs[axis] > node.dist {
            if let Some(child) = &node.children[0] {
                self.add_ladders_to_pmove(child, pmove_mins, pmove_maxs);
            }
        }
        if pmove_mins[axis] < node.dist {
            if let Some(child) = &node.children[1] {
                self.add_ladders_to_pmove(child, pmove_mins, pmove_maxs);
            }
        }
    }

    /// SV_ClipPMoveToEntity
    pub fn clip_pmove_to_entity(
        &self,
        pe: &PhysEnt,
        start: Vec3,
        mins: Vec3,
        maxs: Vec3,
        end: Vec3,
        tr: &mut PmTrace,
    ) {
        match self.world.clip_pmove_to_entity(pe, start, mins, maxs, end) {
            Some(custom) => *tr = custom,
            None => tr.allsolid = false,
        }
    }

    /// pfnParticle (origin=None <=> NULL)
    pub fn pfn_particle(
        &mut self,
        origin: Option<Vec3>,
        color: i32,
        life: f32,
        zpos: i32,
        zvel: i32,
    ) {
        match origin {
            None => {
                let msg = "SV_StartParticle: NULL origin. Ignored".to_string();
                self.host.dev_error(&msg);
            }
            Some(o) => self.host.particle(o, color, life, zpos, zvel),
        }
    }

    pub fn pfn_test_player_position(
        &self,
        pos: Vec3,
        filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> (i32, PmTrace) {
        self.world.test_player_position(&self.pmove, pos, filter)
    }

    pub fn pfn_point_contents(&self, p: Vec3) -> (i32, i32) {
        let truecont = self.world.true_point_contents(p);
        (point_contents_map(truecont), truecont)
    }

    pub fn pfn_true_point_contents(&self, p: Vec3) -> i32 {
        self.world.true_point_contents(p)
    }

    pub fn pfn_hull_point_contents(&self, hull: i32, num: i32, p: Vec3) -> i32 {
        self.world.hull_point_contents(hull, num, p)
    }

    pub fn pfn_player_trace(
        &self,
        start: Vec3,
        end: Vec3,
        flags: i32,
        ignore_pe: i32,
        filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        let n = self.pmove.numphysent;
        self.world.player_trace_ext(
            &self.pmove,
            start,
            end,
            flags,
            &self.pmove.physents[..n],
            ignore_pe,
            filter,
        )
    }

    pub fn pfn_player_trace_ex(
        &self,
        start: Vec3,
        end: Vec3,
        flags: i32,
        filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        self.pfn_player_trace(start, end, flags, -1, filter)
    }

    fn trace_line_flags(
        &mut self,
        tr_flags: i32,
        start: Vec3,
        end: Vec3,
        usehull: i32,
        ignore_pe: i32,
        filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        let old_usehull = self.pmove.usehull;
        self.pmove.usehull = usehull;
        match tr_flags {
            PM_TRACELINE_PHYSENTSONLY => {
                let n = self.pmove.numphysent;
                let r = self.world.player_trace_ext(
                    &self.pmove,
                    start,
                    end,
                    0,
                    &self.pmove.physents[..n],
                    ignore_pe,
                    filter,
                );
                self.pmove.traceline_cache = r;
            }
            PM_TRACELINE_ANYVISIBLE => {
                let n = self.pmove.numvisent;
                let r = self.world.player_trace_ext(
                    &self.pmove,
                    start,
                    end,
                    0,
                    &self.pmove.visents[..n],
                    ignore_pe,
                    filter,
                );
                self.pmove.traceline_cache = r;
            }
            _ => {
                // C: switch без default, static tr сохраняет предыдущее значение
            }
        }
        let result = self.pmove.traceline_cache;
        self.pmove.usehull = old_usehull;
        result
    }

    pub fn pfn_trace_line(
        &mut self,
        start: Vec3,
        end: Vec3,
        flags: i32,
        usehull: i32,
        ignore_pe: i32,
    ) -> PmTrace {
        self.trace_line_flags(flags, start, end, usehull, ignore_pe, None)
    }

    pub fn pfn_trace_line_ex(
        &mut self,
        start: Vec3,
        end: Vec3,
        flags: i32,
        usehull: i32,
        filter: Option<&dyn Fn(&PhysEnt) -> bool>,
    ) -> PmTrace {
        self.trace_line_flags(flags, start, end, usehull, -1, filter)
    }

    pub fn pfn_hull_for_bsp(&self, pe: &PhysEnt) -> (i32, Vec3) {
        self.world.hull_for_bsp(pe, self.pmove.usehull)
    }

    /// pfnTraceModel: usehull:=2 на время PM_HullForBsp, матричный поворот
    /// для SOLID_BSP с углами, иначе просто вычитание offset.
    pub fn pfn_trace_model(&mut self, pe: &PhysEnt, start: Vec3, end: Vec3) -> (f32, Trace) {
        let old_usehull = self.pmove.usehull;
        self.pmove.usehull = 2;
        let (hull, offset) = self.world.hull_for_bsp(pe, self.pmove.usehull);
        self.pmove.usehull = old_usehull;

        let rotated = pe.solid == SOLID_BSP && !vec_is_null(pe.angles);
        let (start_l, end_l, matrix) = if rotated {
            let m = matrix_create_from_entity(pe.angles, offset, 1.0);
            (
                matrix_vector_i_transform(&m, start),
                matrix_vector_i_transform(&m, end),
                Some(m),
            )
        } else {
            (vec_sub(start, offset), vec_sub(end, offset), None)
        };

        let mut trace = self.world.recursive_hull_check(hull, start_l, end_l);
        trace.ent = None;
        if let Some(m) = matrix {
            let (n, d) = matrix_transform_positive_plane(&m, trace.plane.normal, trace.plane.dist);
            trace.plane.normal = n;
            trace.plane.dist = d;
        }
        trace.endpos = vec_lerp(start, trace.fraction, end);
        (trace.fraction, trace)
    }

    pub fn pfn_trace_texture(&self, ground: i32, vstart: Vec3, vend: Vec3) -> Option<String> {
        if ground < 0 || ground as usize >= self.pmove.numphysent {
            return None;
        }
        self.world
            .trace_texture(&self.pmove.physents[ground as usize], vstart, vend)
    }

    pub fn pfn_trace_surface(&self, ground: i32, vstart: Vec3, vend: Vec3) -> Option<i32> {
        if ground < 0 || ground as usize >= self.pmove.numphysent {
            return None;
        }
        self.world
            .trace_surface(&self.pmove.physents[ground as usize], vstart, vend)
    }

    pub fn pfn_play_sound(
        &mut self,
        channel: i32,
        sample: &str,
        volume: f32,
        attenuation: f32,
        flags: i32,
        pitch: i32,
    ) {
        let pidx = self.pmove.player_index;
        if pidx < 0 {
            return;
        }
        let ent_idx = (pidx + 1) as usize;
        if !self.edict_valid(ent_idx) {
            return;
        }
        let exclude = self
            .clients
            .get(pidx as usize)
            .map(|c| c.local_weapons)
            .unwrap_or(false);
        self.host.start_sound_ex(
            ent_idx,
            channel,
            sample,
            volume,
            attenuation,
            flags,
            pitch,
            exclude,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn pfn_playback_event_full(
        &mut self,
        mut flags: i32,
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
        let ent_idx = (clientindex + 1) as usize;
        if clientindex < 0 || !self.edict_valid(ent_idx) {
            return;
        }
        if self.host.is_dedicated() {
            flags |= FEV_NOTHOST;
        }
        self.host.playback_event_full(
            flags, ent_idx, eventindex, delay, origin, angles, fparam1, fparam2, iparam1, iparam2,
            bparam1, bparam2,
        );
    }

    /// SV_InitClientMove: в C выставляет таблицу function-pointer'ов в
    /// playermove_t; здесь те же pfn_* — методы этого типа, плюс hulls и PM_Init.
    pub fn init_client_move(&mut self) {
        // Pmove_Init(): playermove уже Default; серверный режим:
        self.pmove.server = true;
        self.pmove.runfuncs = false;

        self.host
            .setup_hulls(&mut self.game_player_mins, &mut self.game_player_maxs);
        // enumerate client hulls
        for i in 0..MAX_MAP_HULLS {
            if let Some((mins, maxs)) = self.host.get_hull_bounds(i) {
                self.game_player_mins[i] = mins;
                self.game_player_maxs[i] = maxs;
            }
        }
        self.pmove.player_mins = self.game_player_mins;
        self.pmove.player_maxs = self.game_player_maxs;
        self.host.pm_init(&mut self.pmove);
    }

    /// PM_CheckMovingGround
    pub fn check_moving_ground(&mut self, ent: usize, frametime: f64) {
        if !self.host.sv_update_player_base_velocity(ent) {
            self.host.update_base_velocity(ent);
        }
        if self.edicts[ent].v.flags & FL_BASEVELOCITY == 0 {
            let v = self.edicts[ent].v;
            let scale = 1.0 + (frametime as f32 * 0.5);
            self.edicts[ent].v.velocity = vec_ma(v.velocity, scale, v.basevelocity);
            self.edicts[ent].v.basevelocity = [0.0; 3];
        }
        self.edicts[ent].v.flags &= !FL_BASEVELOCITY;
    }

    /// SV_SetupPMove
    pub fn setup_pmove(&mut self, cl_idx: usize, ucmd: &UserCmd, physinfo: &str, area: &AreaNode) {
        let clent_idx = self.clients[cl_idx].edict;
        let cl = self.clients[cl_idx].clone();
        let v = self.edicts[clent_idx].v;

        self.global_frametime = ucmd.msec as f32 * 0.001;

        let pm = &mut self.pmove;
        // В C SV_SetupPMove ставит только globals->frametime (см. выше),
        // pmove->frametime не трогает; портированный setup ставит его из
        // msec (как клиентский CL_SetupPMove), чтобы локальный pm_move_step
        // видел то же значение: pm_move_step предпочитает frametime>0,
        // иначе cmd.msec/1000.
        pm.frametime = self.global_frametime;
        pm.player_index = clent_idx as i32 - 1;
        pm.multiplayer = self.config.maxclients > 1;
        pm.time = (cl.timebase * 1000.0) as f32;
        pm.origin = v.origin;
        pm.angles = v.v_angle;
        pm.oldangles = v.v_angle;
        pm.velocity = v.velocity;
        pm.basevelocity = v.basevelocity;
        pm.view_ofs = v.view_ofs;
        pm.movedir = v.movedir;
        pm.fl_duck_time = v.flDuckTime as f32;
        pm.b_in_duck = v.bInDuck != 0;
        pm.usehull = if v.flags & FL_DUCKING != 0 { 1 } else { 0 };
        pm.fl_time_step_sound = v.flTimeStepSound;
        pm.i_step_left = v.iStepLeft;
        pm.fl_fall_velocity = v.flFallVelocity;
        pm.fl_swim_time = v.flSwimTime as f32;
        pm.punchangle = v.punchangle;
        pm.fl_next_primary_attack = 0.0;
        pm.effects = v.effects;
        pm.flags = v.flags;
        pm.gravity = v.gravity;
        pm.friction = v.friction;
        pm.oldbuttons = v.oldbuttons;
        pm.waterjumptime = v.teleport_time;
        pm.dead = v.health <= 0.0;
        pm.deadflag = v.deadflag;
        pm.spectator = 0;
        pm.movetype = v.movetype;
        if pm.multiplayer {
            pm.onground = -1;
        }
        pm.waterlevel = v.waterlevel;
        pm.watertype = v.watertype;
        pm.maxspeed = self.config.movevars_maxspeed;
        pm.clientmaxspeed = v.maxspeed;
        pm.iuser1 = v.iuser1;
        pm.iuser2 = v.iuser2;
        pm.iuser3 = v.iuser3;
        pm.iuser4 = v.iuser4;
        pm.fuser1 = v.fuser1;
        pm.fuser2 = v.fuser2;
        pm.fuser3 = v.fuser3;
        pm.fuser4 = v.fuser4;
        pm.vuser1 = v.vuser1;
        pm.vuser2 = v.vuser2;
        pm.vuser3 = v.vuser3;
        pm.vuser4 = v.vuser4;
        pm.cmd = *ucmd;
        pm.runfuncs = true;
        pm.physinfo = physinfo.chars().take(MAX_PHYSINFO_STRING - 1).collect();

        let mut absmin = [0.0f32; 3];
        let mut absmax = [0.0f32; 3];
        for i in 0..3 {
            absmin[i] = v.origin[i] - 256.0;
            absmax[i] = v.origin[i] + 256.0;
        }

        // world всегда physents[0]/visents[0]
        let world_ed = self.edicts[0].clone();
        let mut pe = PhysEnt::default();
        let classname = self.classname_of(&world_ed);
        let _ = self.copy_edict_to_phys_ent(&mut pe, 0, &world_ed, &classname);
        self.pmove.physents[0] = pe.clone();
        self.pmove.visents[0] = pe;
        self.pmove.numphysent = 1;
        self.pmove.numvisent = 1;
        self.pmove.nummoveent = 0;

        self.add_links_to_pmove(area, absmin, absmax);
        self.add_ladders_to_pmove(area, absmin, absmax);
    }

    /// SV_FinishPMove
    pub fn finish_pmove(&mut self, cl_idx: usize) {
        let clent_idx = self.clients[cl_idx].edict;
        let pm = self.pmove.clone_lite();
        let e = &mut self.edicts[clent_idx].v;
        e.teleport_time = pm.waterjumptime;
        e.origin = pm.origin;
        e.view_ofs = pm.view_ofs;
        e.velocity = pm.velocity;
        e.basevelocity = pm.basevelocity;
        e.punchangle = pm.punchangle;
        e.movedir = pm.movedir;
        e.flTimeStepSound = pm.fl_time_step_sound;
        e.flFallVelocity = pm.fl_fall_velocity;
        e.oldbuttons = pm.oldbuttons;
        e.waterlevel = pm.waterlevel;
        e.watertype = pm.watertype;
        e.maxspeed = pm.clientmaxspeed;
        e.flDuckTime = pm.fl_duck_time as i32;
        e.flSwimTime = pm.fl_swim_time as i32;
        e.iStepLeft = pm.i_step_left;
        e.movetype = pm.movetype;
        e.friction = pm.friction;
        e.deadflag = pm.deadflag;
        e.effects = pm.effects;
        e.bInDuck = if pm.b_in_duck { 1 } else { 0 };
        e.flags = pm.flags;
        e.iuser1 = pm.iuser1;
        e.iuser2 = pm.iuser2;
        e.iuser3 = pm.iuser3;
        e.iuser4 = pm.iuser4;
        e.fuser1 = pm.fuser1;
        e.fuser2 = pm.fuser2;
        e.fuser3 = pm.fuser3;
        e.fuser4 = pm.fuser4;
        e.vuser1 = pm.vuser1;
        e.vuser2 = pm.vuser2;
        e.vuser3 = pm.vuser3;
        e.vuser4 = pm.vuser4;

        if pm.onground == -1 {
            self.edicts[clent_idx].v.flags &= !FL_ONGROUND;
        } else if pm.onground >= 0 && (pm.onground as usize) < pm.num_physent_at_finish {
            self.edicts[clent_idx].v.flags |= FL_ONGROUND;
            let info = self.pmove.physents[pm.onground as usize].info;
            self.edicts[clent_idx].groundentity =
                if info >= 0 { Some(info as usize) } else { None };
        }

        if self.edicts[clent_idx].v.fixangle == 0 {
            let va = pm.angles;
            let e = &mut self.edicts[clent_idx].v;
            e.v_angle = va;
            e.angles[PITCH] = -(va[PITCH] / 3.0);
            e.angles[ROLL] = va[ROLL];
            e.angles[YAW] = va[YAW];
        }

        let usehull = pm.usehull as usize;
        let mins = self.pmove.player_mins[usehull];
        let maxs = self.pmove.player_maxs[usehull];
        self.host.set_min_max_size(clent_idx, mins, maxs);
        self.pmove.runfuncs = false;
    }

    /// SV_SetupMoveInterpolant
    pub fn setup_move_interpolant(&mut self, cl_idx: usize) {
        let maxclients = self.config.maxclients.max(0) as usize;
        self.interp = vec![Interp::default(); maxclients.max(1)];
        self.has_update = false;

        if !self.host.allow_lag_compensation() {
            return;
        }
        if !should_unlag_for_player(&self.config, &self.clients[cl_idx]) {
            return;
        }
        self.has_update = true;

        for i in 0..maxclients {
            if self.clients[i].state != ClientState::Spawned || i == cl_idx {
                continue;
            }
            let eidx = self.clients[i].edict;
            let v = self.edicts[eidx].v;
            let lerp = &mut self.interp[i];
            lerp.oldpos = v.origin;
            lerp.mins = v.absmin;
            lerp.maxs = v.absmax;
            lerp.active = true;
        }

        let mut latency = self.clients[cl_idx].latency.min(1.5);
        if self.config.maxunlag != 0.0 {
            if self.config.maxunlag < 0.0 {
                self.host.cvar_set_float("sv_maxunlag", 0.0);
                self.config.maxunlag = 0.0;
            }
            latency = latency.min(self.config.maxunlag);
        }

        let mut lerp_msec = self.clients[cl_idx].lastcmd.lerp_msec as f32 * 0.001;
        if lerp_msec > 0.1 {
            lerp_msec = 0.1;
        }
        let upd = self.clients[cl_idx].cl_updaterate as f32;
        if lerp_msec < upd {
            lerp_msec = upd;
        }

        let mut finalpush = self.realtime as f32 - latency - lerp_msec + self.config.unlagpush;
        if finalpush > self.realtime as f32 {
            finalpush = self.realtime as f32;
        }
        let finalpush = finalpush as f64;

        let backup = self.update_backup;
        if backup == 0 {
            self.interp = vec![Interp::default(); maxclients.max(1)];
            self.has_update = false;
            return;
        }
        let mask = (backup - 1) as i32;
        let outgoing = self.clients[cl_idx].outgoing_sequence;

        let mut frame: Option<ClientFrame> = None;
        let mut frame2: Option<ClientFrame> = None;
        let mut exhausted = true;

        for i in 0..backup {
            frame2 = frame;
            let idx = ((outgoing - (i as i32 + 1)) & mask) as usize;
            let fr = self.clients[cl_idx].frames[idx];
            frame = Some(fr);

            for j in 0..fr.num_entities {
                if self.num_client_entities == 0 {
                    break;
                }
                let sidx = ((fr.first_entity + j) as usize) % self.num_client_entities;
                if sidx >= self.packet_entities.len() {
                    continue;
                }
                let state = self.packet_entities[sidx];
                if state.number <= 0 || state.number > maxclients as i32 {
                    continue;
                }
                let li = (state.number - 1) as usize;
                if self.interp[li].nointerp {
                    continue;
                }
                if state.health <= 0.0 || state.effects & EF_NOINTERP != 0 {
                    self.interp[li].nointerp = true;
                }
                if self.interp[li].firstframe {
                    if unlag_check_teleport(state.origin, self.interp[li].finalpos) {
                        self.interp[li].nointerp = true;
                    }
                } else {
                    self.interp[li].firstframe = true;
                }
                self.interp[li].finalpos = state.origin;
            }

            if finalpush > fr.senttime {
                exhausted = false;
                break;
            }
        }

        let frame = match frame {
            Some(f) => f,
            None => return,
        };
        if exhausted || finalpush - frame.senttime > 1.0 {
            self.interp = vec![Interp::default(); maxclients.max(1)];
            self.has_update = false;
            return;
        }

        let (frame2v, lerp_frac) = match frame2 {
            None => (frame, 0.0f32),
            Some(f2) => {
                if f2.senttime - frame.senttime == 0.0 {
                    (f2, 0.0)
                } else {
                    let frac =
                        ((finalpush - frame.senttime) / (f2.senttime - frame.senttime)) as f32;
                    (f2, bound_f32(0.0, frac, 1.0))
                }
            }
        };

        for j in 0..frame.num_entities {
            if self.num_client_entities == 0 {
                break;
            }
            let sidx = ((frame.first_entity + j) as usize) % self.num_client_entities;
            if sidx >= self.packet_entities.len() {
                continue;
            }
            let state = self.packet_entities[sidx];
            if state.number <= 0 || state.number > maxclients as i32 {
                continue;
            }
            let clientnum = (state.number - 1) as usize;
            if self.clients[clientnum].state != ClientState::Spawned || clientnum == cl_idx {
                continue;
            }
            if self.interp[clientnum].nointerp {
                continue;
            }
            if !self.interp[clientnum].active {
                let name = self.clients[clientnum].name.clone();
                let msg = format!(
                    "SV_SetupMoveInterpolate: tried to store off position of bogus player {}/{}",
                    j, name
                );
                self.host.dev_error(&msg);
                continue;
            }
            let lerpstate_origin = find_ent_in_pack(
                &self.packet_entities,
                self.num_client_entities,
                state.number,
                &frame2v,
            )
            .map(|s| s.origin);
            let curpos = match lerpstate_origin {
                None => state.origin,
                Some(o) => vec_ma(state.origin, lerp_frac, vec_sub(o, state.origin)),
            };
            self.interp[clientnum].curpos = curpos;
            self.interp[clientnum].newpos = curpos;

            let eidx = self.clients[clientnum].edict;
            if !vec_compare(curpos, self.edicts[eidx].v.origin) {
                self.edicts[eidx].v.origin = curpos;
                self.host.link_edict(eidx, false);
                self.interp[clientnum].moving = true;
            }
        }
    }

    /// SV_RestoreMoveInterpolant
    pub fn restore_move_interpolant(&mut self, cl_idx: usize) {
        if !self.has_update {
            self.has_update = true;
            return;
        }
        if !self.host.allow_lag_compensation() {
            return;
        }
        if !should_unlag_for_player(&self.config, &self.clients[cl_idx]) {
            return;
        }
        let maxclients = self.config.maxclients.max(0) as usize;
        for i in 0..maxclients {
            if self.clients[i].state != ClientState::Spawned || i == cl_idx {
                continue;
            }
            if i >= self.interp.len() {
                continue;
            }
            let old = self.interp[i];
            if vec_compare(old.oldpos, old.newpos) || !old.moving {
                continue;
            }
            if !old.active {
                let name = self.clients[i].name.clone();
                let msg = format!(
                    "SV_RestoreMoveInterpolant: tried to restore 'inactive' player {}/{}",
                    i, name
                );
                self.host.dev_error(&msg);
                continue;
            }
            let eidx = self.clients[i].edict;
            if vec_compare(old.curpos, self.edicts[eidx].v.origin) {
                self.edicts[eidx].v.origin = old.oldpos;
                self.host.link_edict(eidx, false);
            }
        }
    }

    /// SV_RunCmd с пустым area-листом (mirror C-дёргания глобального дерева
    /// нет — вызывающий код с реальным BSP-деревом использует run_cmd_area).
    pub fn run_cmd(&mut self, cl_idx: usize, ucmd: &UserCmd, seed: i32) {
        let area = AreaNode::leaf(vec![], vec![]);
        self.run_cmd_area(cl_idx, ucmd, seed, &area);
    }

    /// SV_RunCmd: полная последовательность с явным area-деревом.
    /// Реальный вызывающий код (SV_ClientThink) передаёт sv_areanodes.
    pub fn run_cmd_area(&mut self, cl_idx: usize, ucmd: &UserCmd, seed: i32, area: &AreaNode) {
        // Та же последовательность, но setup_pmove получает area.
        // Реализация дублирует run_cmd осознанно: setup_pmove принимает
        // &AreaNode, а run_cmd не хранит дерево в состоянии.
        if self.clients[cl_idx].next_movetime > self.realtime {
            self.clients[cl_idx].last_movetime += ucmd.msec as f64 * 0.001;
            return;
        }
        let clent_idx = self.clients[cl_idx].edict;
        self.clients[cl_idx].next_movetime = 0.0;
        if ucmd.msec > 50 {
            let half = (ucmd.msec as i32 / 2) as u8;
            let mut a = *ucmd;
            a.msec = half;
            self.run_cmd_area(cl_idx, &a, seed, area);
            let mut b = a;
            b.impulse = 0;
            self.run_cmd_area(cl_idx, &b, seed, area);
            return;
        }
        if !self.clients[cl_idx].fakeclient {
            self.setup_move_interpolant(cl_idx);
        }
        self.host.cmd_start(clent_idx, ucmd, seed);
        let frametime = ucmd.msec as f64 * 0.001;
        self.clients[cl_idx].timebase += frametime;
        self.clients[cl_idx].last_movetime += frametime;
        let timebase = self.clients[cl_idx].timebase;
        self.check_moving_ground(clent_idx, frametime);
        self.pmove.oldangles = self.edicts[clent_idx].v.v_angle;
        if self.edicts[clent_idx].v.fixangle == 0 {
            self.edicts[clent_idx].v.v_angle = ucmd.viewangles;
        }
        self.edicts[clent_idx].v.clbasevelocity = [0.0; 3];
        self.edicts[clent_idx].v.button = ucmd.buttons as i32;
        if ucmd.impulse != 0 {
            self.edicts[clent_idx].v.impulse = ucmd.impulse as i32;
            if ucmd.impulse == 204 {
                self.host.refresh_userinfo();
            }
        }
        self.global_time = timebase;
        self.host.player_pre_think(clent_idx);
        self.host.player_run_think(clent_idx, frametime, timebase);
        if !vec_is_null(self.edicts[clent_idx].v.basevelocity) {
            self.edicts[clent_idx].v.clbasevelocity = self.edicts[clent_idx].v.basevelocity;
        }
        let physinfo = self.clients[cl_idx].physinfo.clone();
        self.setup_pmove(cl_idx, ucmd, &physinfo, area);
        // PM RUN: мир движка передаётся шагу; дефолт метода делегирует в
        // pm_move (Fake-хосты/stand-ins целы), PlayerStepHost/WorldStepHost
        // дают реальный шаг.
        self.host
            .pm_move_with_world(&mut self.pmove, true, &self.world);
        self.finish_pmove(cl_idx);
        self.host.link_edict(clent_idx, true);
        let oldvel = self.edicts[clent_idx].v.velocity;
        let numtouch = self.pmove.numtouch;
        for i in 0..numtouch {
            if i == MAX_PHYSENTS || self.hostflags & SVF_PLAYERSONLY != 0 {
                break;
            }
            let pmtrace = self.pmove.touchindex[i];
            let touch = self.pmove.physents[pmtrace.ent as usize].info as usize;
            if touch == clent_idx {
                continue;
            }
            self.edicts[clent_idx].v.velocity = pmtrace.deltavelocity;
            let trace = sv_convert_pm_trace(&pmtrace, Some(touch));
            self.host.impact(touch, clent_idx, &trace);
        }
        self.edicts[clent_idx].v.velocity = oldvel;
        self.pmove.numtouch = 0;
        self.global_time = timebase;
        self.global_frametime = frametime as f32;
        self.host.player_post_think(clent_idx);
        self.host.cmd_end(clent_idx);
        if !self.clients[cl_idx].fakeclient {
            self.restore_move_interpolant(cl_idx);
        }
    }
}

/// Лёгкая копия полей PlayerMove, нужных finish_pmove (чтобы не держать
/// borrow self.pmove при записи в edicts).
#[derive(Clone, Copy)]
struct PmLite {
    waterjumptime: f32,
    origin: Vec3,
    view_ofs: Vec3,
    velocity: Vec3,
    basevelocity: Vec3,
    punchangle: Vec3,
    movedir: Vec3,
    fl_time_step_sound: i32,
    fl_fall_velocity: f32,
    oldbuttons: i32,
    waterlevel: i32,
    watertype: i32,
    clientmaxspeed: f32,
    fl_duck_time: f32,
    fl_swim_time: f32,
    i_step_left: i32,
    movetype: i32,
    friction: f32,
    deadflag: i32,
    effects: i32,
    b_in_duck: bool,
    flags: i32,
    iuser1: i32,
    iuser2: i32,
    iuser3: i32,
    iuser4: i32,
    fuser1: f32,
    fuser2: f32,
    fuser3: f32,
    fuser4: f32,
    vuser1: Vec3,
    vuser2: Vec3,
    vuser3: Vec3,
    vuser4: Vec3,
    onground: i32,
    num_physent_at_finish: usize,
    usehull: i32,
    angles: Vec3,
}

impl PlayerMove {
    fn clone_lite(&self) -> PmLite {
        PmLite {
            waterjumptime: self.waterjumptime,
            origin: self.origin,
            view_ofs: self.view_ofs,
            velocity: self.velocity,
            basevelocity: self.basevelocity,
            punchangle: self.punchangle,
            movedir: self.movedir,
            fl_time_step_sound: self.fl_time_step_sound,
            fl_fall_velocity: self.fl_fall_velocity,
            oldbuttons: self.oldbuttons,
            waterlevel: self.waterlevel,
            watertype: self.watertype,
            clientmaxspeed: self.clientmaxspeed,
            fl_duck_time: self.fl_duck_time,
            fl_swim_time: self.fl_swim_time,
            i_step_left: self.i_step_left,
            movetype: self.movetype,
            friction: self.friction,
            deadflag: self.deadflag,
            effects: self.effects,
            b_in_duck: self.b_in_duck,
            flags: self.flags,
            iuser1: self.iuser1,
            iuser2: self.iuser2,
            iuser3: self.iuser3,
            iuser4: self.iuser4,
            fuser1: self.fuser1,
            fuser2: self.fuser2,
            fuser3: self.fuser3,
            fuser4: self.fuser4,
            vuser1: self.vuser1,
            vuser2: self.vuser2,
            vuser3: self.vuser3,
            vuser4: self.vuser4,
            onground: self.onground,
            num_physent_at_finish: self.numphysent,
            usehull: self.usehull,
            angles: self.angles,
        }
    }
}
