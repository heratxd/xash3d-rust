//! Порт `xash3d/engine/client/cl_frame.c` (1377 строк) в standalone crate.
//!
//! Перенесено: интерполяция/экстраполяция сущностей по кольцевой истории
//! позиций (`CL_UpdatePositions`/`CL_FindInterpolationUpdates`/`CL_PureOrigin`/
//! `CL_InterpolateModel`), параметрические ракеты, latched studio/bmodel
//! переменные, секвенирование разбора packet-entities
//! (`CL_DeltaEntity`/`CL_FlushEntityPacket`/`CL_ParsePacketEntities`),
//! `CL_SetIdealPitch`, добавление видимых сущностей по кадру, пространственная
//! локализация звука. Чистая тайминговая/математическая логика — настоящая;
//! движковые вызовы (рендер, модели, трейсы, game DLL, сеть) вынесены в
//! трейты [`FrameHooks`] / [`PacketSource`] (dedup: локальные минимальные
//! типы вместо `cl_entity_t`/`entity_state_t`/`model_t`/`sizebuf_t` из
//! движка). Трейты имеют нейтральные дефолты (см. [`FrameHooks`] /
//! [`PacketSource`]): движок переопределяет только нужное, а пустые
//! реализации [`TodoHooks`] / [`TodoPacketSource`] (алиасы
//! [`NeutralHooks`] / [`NeutralPacketSource`]) годятся как заглушки
//! без движка — вся кадровая логика этого crate работает на них целиком.
//!
//! Сохранены и квирки C-оригинала (помечены в коде): stale `newnum` в
//! хвостовом цикле `CL_ParsePacketEntities`, `prevcontroller` из `newstate`
//! в shuffle-блоке `CL_UpdateStudioVars`, ранний `return true` для
//! `ET_BEAM` в `CL_AddVisibleEntity` до присвоения `entityType`/эффектов.

#![forbid(unsafe_code)]

// ---------------------------------------------------------------------------
// Константы (dedup: значения из заголовков движка)
// ---------------------------------------------------------------------------

/// C: `#define MAX_FORWARD 6` (cl_frame.c)
pub const MAX_FORWARD: usize = 6;
/// C: `#define HISTORY_MAX 64` (common/cl_entity.h), степень двойки.
pub const HISTORY_MAX: usize = 64;
/// C: `#define HISTORY_MASK (HISTORY_MAX - 1)`
pub const HISTORY_MASK: i32 = (HISTORY_MAX as i32) - 1;
/// C: `#define SINGLEPLAYER_BACKUP 16` (common/netchan.h)
pub const SINGLEPLAYER_BACKUP: i32 = 16;
/// C: `#define MULTIPLAYER_BACKUP 128`
pub const MULTIPLAYER_BACKUP: i32 = 128;
/// C: `#define ON_EPSILON 0.1f` (engine/common/mathlib.h)
pub const ON_EPSILON: f32 = 0.1;
/// C: `#define MAX_ENTNUMBER 99999` (engine/common/common.h)
pub const MAX_ENTNUMBER: i32 = 99999;
/// Порог телепорта в `CL_EntityTeleported`: `> 128.0f` по любой оси.
pub const TELEPORT_DIST: f32 = 128.0;

// entityType / ET_* (dedup: common/entity_state.h, common/entity_types.h)
pub const ENTITY_NORMAL: i32 = 1 << 0;
pub const ENTITY_BEAM: i32 = 1 << 1;
pub const ET_NORMAL: i32 = 0;
pub const ET_PLAYER: i32 = 1;
pub const ET_TEMPENTITY: i32 = 2;
pub const ET_BEAM: i32 = 3;

// movetype (dedup: common/const.h)
pub const MOVETYPE_NONE: i32 = 0;
pub const MOVETYPE_WALK: i32 = 3;
pub const MOVETYPE_STEP: i32 = 4;
pub const MOVETYPE_FLY: i32 = 5;
pub const MOVETYPE_PUSH: i32 = 7;
pub const MOVETYPE_COMPOUND: i32 = 14;

// solid (dedup: common/const.h)
pub const SOLID_NOT: i32 = 0;
pub const SOLID_BSP: i32 = 4;

// effects/eflags/flags (dedup: common/const.h)
pub const EF_BRIGHTFIELD: i32 = 1;
pub const EF_MUZZLEFLASH: i32 = 2;
pub const EF_BRIGHTLIGHT: i32 = 4;
pub const EF_DIMLIGHT: i32 = 8;
pub const EF_NOINTERP: i32 = 32;
pub const EF_LIGHT: i32 = 64;
pub const EFLAG_SLERP: u8 = 1;
pub const FL_ONGROUND: u32 = 1 << 9;

// studio model flags (dedup: engine/studio.h)
pub const STUDIO_ROCKET: u32 = 0x0001;
pub const STUDIO_GRENADE: u32 = 0x0002;
pub const STUDIO_GIB: u32 = 0x0004;
pub const STUDIO_ROTATE: u32 = 0x0008;
pub const STUDIO_TRACER: u32 = 0x0010;
pub const STUDIO_ZOMGIB: u32 = 0x0020;
pub const STUDIO_TRACER2: u32 = 0x0040;
pub const STUDIO_TRACER3: u32 = 0x0080;

/// C: `PM_STUDIO_IGNORE` (pm_shared/pm_defs.h)
pub const PM_STUDIO_IGNORE: i32 = 0x0000_0001;
/// C: `kRenderNormal` — первое значение enum rendermode (common/const.h).
pub const RENDER_NORMAL: i32 = 0;

/// Индексы осей в `vec3_t` углов (C: PITCH/YAW/ROLL).
pub const PITCH: usize = 0;
pub const YAW: usize = 1;
pub const ROLL: usize = 2;

/// Локальный `vec3_t` (dedup: `[f32; 3]`, как в C).
pub type Vec3 = [f32; 3];

// ---------------------------------------------------------------------------
// Векторная/угловая математика (dedup: engine/common/mathlib.c — перенесена
// дословно по формулам, нужна как зависимости cl_frame.c)
// ---------------------------------------------------------------------------

/// C: `#define bound(low, num, high)` через boundmin/boundmax — включая
/// поведение на NaN (boundmax даёт `high`).
pub fn bound(low: f32, num: f32, high: f32) -> f32 {
    let m = if num < high { num } else { high };
    if m >= low { m } else { low }
}

/// C: `anglemod` — `(360/65536) * ((int)(a*(65536/360)) & 65535)`.
pub fn anglemod(a: f32) -> f32 {
    (360.0f32 / 65536.0f32) * (((a * (65536.0f32 / 360.0f32)) as i32 & 65535) as f32)
}

/// C: `VectorIsNull`.
pub fn vector_is_null(v: &Vec3) -> bool {
    v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0
}

/// C: `VectorCompare` (точное равенство).
pub fn vector_compare(a: &Vec3, b: &Vec3) -> bool {
    a == b
}

pub fn vector_add(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn vector_subtract(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// C: `VectorMA(v, scale, out) = v + scale * out` (в вызовах cl_frame —
/// `VectorMA(ph1->origin, frac, delta, pos)`).
pub fn vector_ma(v: &Vec3, scale: f32, delta: &Vec3) -> Vec3 {
    [
        v[0] + scale * delta[0],
        v[1] + scale * delta[1],
        v[2] + scale * delta[2],
    ]
}

/// C: `VectorLerp(start, lerp, end, out)`.
pub fn vector_lerp(start: &Vec3, lerp: f32, end: &Vec3) -> Vec3 {
    [
        start[0] + lerp * (end[0] - start[0]),
        start[1] + lerp * (end[1] - start[1]),
        start[2] + lerp * (end[2] - start[2]),
    ]
}

/// C: `VectorAverage(a, b, out)` = покомпонентное `(a+b)*0.5`.
pub fn vector_average(a: &Vec3, b: &Vec3) -> Vec3 {
    [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5]
}

/// C: `InterpolateAngles(start, end, out, frac)`:
/// `out = end + shortest(start-end) * frac` (frac=0 → end, frac=1 → start).
pub fn interpolate_angles(start: &Vec3, end: &Vec3, frac: f32) -> Vec3 {
    let mut out = [0.0f32; 3];
    for i in 0..3 {
        let mut d = start[i] - end[i];
        if d > 180.0 {
            d -= 360.0;
        } else if d < -180.0 {
            d += 360.0;
        }
        out[i] = end[i] + d * frac;
    }
    out
}

/// C: `VectorAngles(forward, angles)` → `[pitch, yaw, 0]`, с fast case
/// вертикального направления и нормализацией `<0 → +360` как в оригинале.
pub fn vector_angles(forward: &Vec3) -> Vec3 {
    let (mut yaw, mut pitch);
    if forward[1] == 0.0 && forward[0] == 0.0 {
        yaw = 0.0;
        pitch = if forward[2] > 0.0 { 90.0 } else { 270.0 };
    } else {
        yaw = forward[1].atan2(forward[0]) * 180.0 / std::f32::consts::PI;
        if yaw < 0.0 {
            yaw += 360.0;
        }
        let tmp = (forward[0] * forward[0] + forward[1] * forward[1]).sqrt();
        pitch = forward[2].atan2(tmp) * 180.0 / std::f32::consts::PI;
        if pitch < 0.0 {
            pitch += 360.0;
        }
    }
    [pitch, yaw, 0.0]
}

/// C: `RadiusFromBounds(mins, maxs)` — длина вектора
/// `max(|mins[i]|, |maxs[i]|)` по осям.
pub fn radius_from_bounds(mins: &Vec3, maxs: &Vec3) -> f32 {
    let mut corner = [0.0f32; 3];
    for i in 0..3 {
        corner[i] = if mins[i].abs() > maxs[i].abs() {
            mins[i].abs()
        } else {
            maxs[i].abs()
        };
    }
    (corner[0] * corner[0] + corner[1] * corner[1] + corner[2] * corner[2]).sqrt()
}

// ---------------------------------------------------------------------------
// Минимальные типы состояния (dedup: подмножества движковых структур,
// только поля, которые реально читает/пишет cl_frame.c)
// ---------------------------------------------------------------------------

/// C: `modtype_t` (common/com_model.h).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ModelType {
    Bad = -1,
    Brush = 0,
    Sprite = 1,
    Alias = 2,
    Studio = 3,
}

impl ModelType {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => ModelType::Brush,
            1 => ModelType::Sprite,
            2 => ModelType::Alias,
            3 => ModelType::Studio,
            _ => ModelType::Bad,
        }
    }
}

/// C: `struct model_s` (dedup: только используемые поля).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelInfo {
    pub ty: ModelType,
    pub name: String,
    pub flags: u32,
    pub radius: f32,
    pub mins: Vec3,
    pub maxs: Vec3,
}

impl Default for ModelInfo {
    fn default() -> Self {
        ModelInfo {
            ty: ModelType::Bad,
            name: String::new(),
            flags: 0,
            radius: 0.0,
            mins: [0.0; 3],
            maxs: [0.0; 3],
        }
    }
}

/// C: `entity_state_t` (dedup: только поля, трогаемые cl_frame.c).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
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
    pub effects: i32,
    pub eflags: u8,
    pub rendermode: i32,
    pub renderamt: i32,
    pub movetype: i32,
    pub animtime: f32,
    pub framerate: f32,
    pub body: i32,
    pub controller: [u8; 4],
    pub blending: [u8; 4],
    pub scale: f32,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub startpos: Vec3,
    pub endpos: Vec3,
    pub starttime: f32,
    pub impacttime: f32,
}

/// C: `latchedvars_t` (common/cl_entity.h) — целиком.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LatchedVars {
    pub prevanimtime: f32,
    pub sequencetime: f32,
    pub prevseqblending: [u8; 2],
    pub prevorigin: Vec3,
    pub prevangles: Vec3,
    pub prevsequence: i32,
    pub prevframe: f32,
    pub prevcontroller: [u8; 4],
    pub prevblending: [u8; 2],
}

/// C: `position_history_t` — целиком.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PositionHistory {
    pub animtime: f32,
    pub origin: Vec3,
    pub angles: Vec3,
}

/// C: `cl_entity_t` (dedup: только поля cl_frame.c; без efrag/topnode/model*).
#[derive(Debug, Clone, PartialEq)]
pub struct ClientEntity {
    pub index: i32,
    pub player: bool,
    pub baseline: EntityState,
    pub prevstate: EntityState,
    pub curstate: EntityState,
    pub current_position: i32,
    pub ph: [PositionHistory; HISTORY_MAX],
    pub latched: LatchedVars,
    pub origin: Vec3,
    pub angles: Vec3,
    pub attachment: [Vec3; 4],
    pub model: Option<ModelInfo>,
}

impl ClientEntity {
    pub fn new(index: i32) -> Self {
        ClientEntity {
            index,
            player: false,
            baseline: EntityState::default(),
            prevstate: EntityState::default(),
            curstate: EntityState::default(),
            current_position: 0,
            ph: std::array::from_fn(|_| PositionHistory::default()),
            latched: LatchedVars::default(),
            origin: [0.0; 3],
            angles: [0.0; 3],
            attachment: [[0.0; 3]; 4],
            model: None,
        }
    }
}

/// C: `physent_t` (dedup: только поля `CL_PushMoveFilter`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PhysEnt {
    pub solid: i32,
    pub movetype: i32,
    pub info: i32,
}

/// C: `clientdata_t` (dedup: только поля, передаваемые в TXfer/читаемые
/// cl_frame.c — `flags` для `FL_ONGROUND`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ClientData {
    pub flags: i32,
    pub origin: Vec3,
}

/// C: `frame_t` (dedup: без graphdata/wedapondata — в cl_frame не нужны).
#[derive(Debug, Clone, PartialEq)]
pub struct PacketFrame {
    pub first_entity: i32,
    pub num_entities: i32,
    pub valid: bool,
    pub playerstate: Vec<EntityState>,
    pub client: ClientData,
}

impl PacketFrame {
    pub fn new(maxclients: i32) -> Self {
        PacketFrame {
            first_entity: 0,
            num_entities: 0,
            valid: false,
            playerstate: vec![EntityState::default(); maxclients.max(0) as usize],
            client: ClientData::default(),
        }
    }
}

/// C: `channel_t` звука (dedup: только поля `CL_GetEntitySpatialization`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SoundChannel {
    pub entnum: i32,
    pub origin: Vec3,
    pub radius: f32,
    pub staticsound: bool,
}

/// Итог `CL_TraceLine` (dedup: только `allsolid`/`fraction`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TraceResult {
    pub allsolid: bool,
    pub fraction: f32,
}

/// Снапшот платформы под ногами для SLERP STEP-ветки
/// `CL_UpdateEntityFields` (результат `CL_PlayerTraceExt` +
/// `CL_GetEntityByIndex` в движке).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundPlatform {
    pub movetype: i32,
    pub cur_origin: Vec3,
    pub cur_angles: Vec3,
    pub prev_origin: Vec3,
    pub prev_angles: Vec3,
}

/// Параметры созданного света (dedup: `dlight_t`/`elight` из cl_tent/dlight;
/// значения вычисляет cl_frame.c, аллокацию делает движок через хук).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightSpec {
    pub origin: Vec3,
    pub die: f32,
    pub color: [u8; 3],
    pub radius: i32,
    /// true = CL_AllocElight(0), false = CL_AllocDlight(key).
    pub elight: bool,
    pub key: i32,
}

/// Уровни `MsgDev` (dedup: D_NOTE/D_WARN/D_ERROR).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DevLevel {
    Note,
    Warn,
    Error,
}

// ---------------------------------------------------------------------------
// Снапшот скаляров клиента и агрегат состояния (dedup: cl_t/cls_t/game)
// ---------------------------------------------------------------------------

/// Копия скалярных полей `cl`/`cls`/cvar на момент вызова — передаётся в
/// функции, работающие с одним `cl_entity_t` (C читал глобалы).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameView {
    pub maxclients: i32,
    pub playernum: i32,
    pub local_player_index: Option<i32>,
    pub time: f32,
    pub interp: f32,
    pub predict_enabled: bool,
    pub frame_valid: bool,
    pub background: bool,
    pub timedemo: bool,
    pub is_local_client: bool,
    pub is_local_address: bool,
    pub update_backup: i32,
    pub outgoing_sequence: i32,
    pub incoming_acknowledged: i32,
    pub delta_sequence: i32,
    pub r_bmodelinterp: bool,
    pub ui_renderworld: bool,
    pub thirdperson: bool,
    pub viewentity: i32,
    pub key_menu: bool,
    pub allow_mirrors: bool,
    pub has_mirrors: bool,
    pub compute_studio_lerp: bool,
    pub predicted_origin: Vec3,
    pub predicted_moving: bool,
    pub predicted_onground: i32,
}

/// Агрегат клиентского состояния (dedup: `cl`, `cls`, `clgame` в минимальном
/// объёме, нужном cl_frame.c).
#[derive(Debug, Clone, PartialEq)]
pub struct ClientState {
    pub update_backup: i32,
    pub maxclients: i32,
    pub max_entities: i32,
    pub num_client_entities: i32,
    pub next_client_entities: i32,
    pub entities: Vec<ClientEntity>,
    pub packet_entities: Vec<EntityState>,
    pub frames: Vec<PacketFrame>,
    /// C: `cl.frame` — копия текущего `frames[parsecountmod]`.
    pub frame: PacketFrame,
    pub parsecount: i32,
    pub parsecountmod: i32,
    pub validsequence: i32,
    pub time: f32,
    pub interp: f32,
    /// C: `cl.mtime[0]`.
    pub mtime0: f32,
    pub playernum: i32,
    pub predict_enabled: bool,
    pub background: bool,
    pub timedemo: bool,
    pub initialized: bool,
    pub ignore_input: bool,
    pub outgoing_sequence: i32,
    pub incoming_acknowledged: i32,
    pub incoming_sequence: i32,
    pub delta_sequence: i32,
    pub force_send_usercmd: bool,
    pub force_refdef: bool,
    pub weaponstarttime: f32,
    pub weaponseq: i32,
    /// C: `cls.state == ca_active`.
    pub active: bool,
    pub changelevel: bool,
    pub changedemo: bool,
    pub demorecording: bool,
    pub demowaiting: bool,
    pub demoplayback: bool,
    pub video_prepped: bool,
    pub servercount: i32,
    pub disable_servercount: i32,
    pub thirdperson: bool,
    pub viewentity: i32,
    pub predicted_origin: Vec3,
    pub predicted_viewofs: Vec3,
    pub predicted_moving: bool,
    pub predicted_onground: i32,
    /// C: `cl.frame.client.flags`.
    pub frame_client_flags: i32,
    pub idealpitch: f32,
    pub idealpitch_scale: f32,
    /// Yaw локального playerstate для `CL_SetIdealPitch`.
    pub local_player_yaw: f32,
    /// C: `RI.vieworg`.
    pub vieworg: Vec3,
    pub r_bmodelinterp: bool,
    pub ui_renderworld: bool,
    pub key_menu: bool,
    pub allow_mirrors: bool,
    pub has_mirrors: bool,
    pub compute_studio_lerp: bool,
    pub is_local_client: bool,
    pub is_local_address: bool,
    pub num_custombeams: i32,
}

impl ClientState {
    pub fn new(update_backup: i32, maxclients: i32, max_entities: i32, num_client_entities: i32) -> Self {
        let entities = (0..max_entities.max(0)).map(|i| ClientEntity::new(i)).collect();
        ClientState {
            update_backup,
            maxclients,
            max_entities,
            num_client_entities,
            next_client_entities: 0,
            entities,
            packet_entities: vec![EntityState::default(); num_client_entities.max(0) as usize],
            frames: (0..update_backup.max(0))
                .map(|_| PacketFrame::new(maxclients))
                .collect(),
            frame: PacketFrame::new(maxclients),
            parsecount: 0,
            parsecountmod: 0,
            validsequence: 0,
            time: 0.0,
            interp: 0.0,
            mtime0: 0.0,
            playernum: 0,
            predict_enabled: false,
            background: false,
            timedemo: false,
            initialized: false,
            ignore_input: false,
            outgoing_sequence: 0,
            incoming_acknowledged: 0,
            incoming_sequence: 0,
            delta_sequence: 0,
            force_send_usercmd: false,
            force_refdef: false,
            weaponstarttime: 0.0,
            weaponseq: 0,
            active: false,
            changelevel: false,
            changedemo: false,
            demorecording: false,
            demowaiting: false,
            demoplayback: false,
            video_prepped: false,
            servercount: 0,
            disable_servercount: 0,
            thirdperson: false,
            viewentity: 0,
            predicted_origin: [0.0; 3],
            predicted_viewofs: [0.0; 3],
            predicted_moving: false,
            predicted_onground: 0,
            frame_client_flags: 0,
            idealpitch: 0.0,
            idealpitch_scale: 1.0,
            local_player_yaw: 0.0,
            vieworg: [0.0; 3],
            r_bmodelinterp: false,
            ui_renderworld: false,
            key_menu: false,
            allow_mirrors: false,
            has_mirrors: false,
            compute_studio_lerp: false,
            is_local_client: false,
            is_local_address: false,
            num_custombeams: 0,
        }
    }

    /// C: `CL_UPDATE_MASK` = `CL_UPDATE_BACKUP - 1` (степень двойки).
    pub fn update_mask(&self) -> i32 {
        self.update_backup - 1
    }

    /// C: `cl.parsecountmod = cl.parsecount & CL_UPDATE_MASK` (cl_parse.c).
    pub fn sync_parsecount_mod(&mut self) {
        self.parsecountmod = self.parsecount & self.update_mask();
    }

    /// C: `CL_GetLocalPlayer()` — `&cl_entities[playernum + 1]` при наличии.
    pub fn local_player_index(&self) -> Option<i32> {
        let idx = self.playernum + 1;
        if idx > 0 && (idx as usize) < self.entities.len() {
            Some(idx)
        } else {
            None
        }
    }

    pub fn frame_view(&self) -> FrameView {
        FrameView {
            maxclients: self.maxclients,
            playernum: self.playernum,
            local_player_index: self.local_player_index(),
            time: self.time,
            interp: self.interp,
            predict_enabled: self.predict_enabled,
            frame_valid: self.frame.valid,
            background: self.background,
            timedemo: self.timedemo,
            is_local_client: self.is_local_client,
            is_local_address: self.is_local_address,
            update_backup: self.update_backup,
            outgoing_sequence: self.outgoing_sequence,
            incoming_acknowledged: self.incoming_acknowledged,
            delta_sequence: self.delta_sequence,
            r_bmodelinterp: self.r_bmodelinterp,
            ui_renderworld: self.ui_renderworld,
            thirdperson: self.thirdperson,
            viewentity: self.viewentity,
            key_menu: self.key_menu,
            allow_mirrors: self.allow_mirrors,
            has_mirrors: self.has_mirrors,
            compute_studio_lerp: self.compute_studio_lerp,
            predicted_origin: self.predicted_origin,
            predicted_moving: self.predicted_moving,
            predicted_onground: self.predicted_onground,
        }
    }
}

// ---------------------------------------------------------------------------
// Трейты движковых зависимостей (engine-bound вызовы; дефолты нейтральны)
// ---------------------------------------------------------------------------

/// Источник packet-entities из сети (`sizebuf_t` + `MSG_ReadDeltaEntity`).
/// Реализацию поставляет движок; дефолты — пустой поток (нулевой источник),
/// на котором вся секвенирующая логика cl_frame.c работает целиком.
///
/// C-соответствие: `read_word` = `BF_ReadWord`, `read_byte` = `BF_ReadByte`,
/// `check_overflow` = `BF_CheckOverflow`, `bytes_read` = `BF_GetNumBytesRead`,
/// `read_delta_entity` = `MSG_ReadDeltaEntity` (возвращает `(result, state)` —
/// в C state писался в переданный `to`).
pub trait PacketSource {
    /// Пустой поток: `0` — терминатор списка сущностей в C-циклах.
    fn read_word(&mut self) -> i32 {
        0
    }
    fn read_byte(&mut self) -> i32 {
        0
    }
    fn check_overflow(&self) -> bool {
        false
    }
    fn bytes_read(&self) -> usize {
        0
    }
    /// C-пролог `MSG_ReadDeltaEntity`: `*to = *from; to->number = number;`
    /// без remove-битов (put/unchanged-путь); пустая дельта = прежнее состояние.
    fn read_delta_entity(
        &mut self,
        old: Option<&EntityState>,
        newnum: i32,
        _is_player: bool,
        _mtime: f32,
    ) -> (bool, EntityState) {
        let mut state = old.copied().unwrap_or_default();
        state.number = newnum;
        (true, state)
    }
}

/// Пустой источник пакетов: все дефолты трейта [`PacketSource`].
pub struct TodoPacketSource;

/// Алиас [`TodoPacketSource`] под нейтральным именем.
pub type NeutralPacketSource = TodoPacketSource;

impl PacketSource for TodoPacketSource {}

/// Движковые/рендерные вызовы, которые C-код cl_frame.c делает напрямую.
/// Дефолтные реализации нейтральны и соответствуют C-вызывающим: модель
/// не найдена = `None`, неизвестный тип = [`ModelType::Bad`], не меню,
/// сущность не viewent, add-хуки = успешно добавлена (`true`, чтобы
/// `CL_AddVisibleEntity` шёл по success-пути), void-хуки = no-op,
/// `random_long` = детерминированная нижняя граница диапазона.
/// Исключение — `host_error` = panic, как `Host_Error`.
/// Конкретный движок/мок переопределяет нужное.
pub trait FrameHooks {
    // --- модели (Mod_Handle / Mod_ForName / Mod_GetType) ---
    fn mod_handle(&self, _modelindex: i32) -> Option<ModelInfo> {
        None
    }
    fn mod_for_name(&self, _name: &str, _precache: bool) -> Option<ModelInfo> {
        None
    }
    fn mod_get_type(&self, _modelindex: i32) -> ModelType {
        ModelType::Bad
    }
    // --- рендер/меню/game DLL ---
    fn is_in_menu(&self) -> bool {
        false
    }
    fn is_viewent(&self, _ent: &ClientEntity) -> bool {
        false
    }
    fn game_add_entity(&self, _entity_type: i32, _ent: &ClientEntity, _model_name: &str) -> bool {
        true
    }
    fn r_add_entity(&self, _entity_type: i32, _ent: &ClientEntity) -> bool {
        true
    }
    fn add_custom_beam(&self, _ent: &ClientEntity) {}
    fn entity_particles(&self, _ent: &ClientEntity) {}
    fn spawn_light(&self, _spec: &LightSpec) {}
    fn rocket_flare(&self, _origin: Vec3) {}
    fn update_flashlight(&self, _ent: &ClientEntity) {}
    fn rocket_trail(&self, _from: Vec3, _to: Vec3, _trail_type: i32) {}
    fn random_long(&self, min: i32, max: i32) -> i32 {
        min.min(max)
    }
    fn kill_dead_beams(&self, _ent_index: i32) {}
    // --- трейсы (pmove) ---
    /// Промах трейса: не allsolid, полная fraction (C: no-hit = 1.0;
    /// вызывающие трактуют это как «обрыв»/«нет платформы» и не трогают стейт).
    fn trace_line(&self, _top: Vec3, _bottom: Vec3, _flags: i32) -> TraceResult {
        TraceResult {
            allsolid: false,
            fraction: 1.0,
        }
    }
    fn trace_ground_for_slerp(&self, _ent: &ClientEntity) -> Option<GroundPlatform> {
        None
    }
    // --- консоль/ошибки ---
    fn msg_dev(&self, _level: DevLevel, _msg: &str) {}
    fn con_nprintf(&self, _line: i32, _msg: &str) {}
    fn host_error(&self, msg: &str) -> ! {
        panic!("Host_Error: {msg}");
    }
    // --- финализация парсинга/активации ---
    fn write_demo_jump_time(&self) {}
    fn txfer_local_overrides(&self, _ent: &mut ClientEntity, _client: &mut ClientData) {}
    fn process_player_state(&self, _playerstate: &mut EntityState, _ent: &mut ClientEntity) {}
    fn make_level_shot(&self) {}
    fn set_cvar_float(&self, _name: &str, _value: f32) {}
    fn netchan_report_flow(&self) {}
    fn end_loading_plaque(&self) {}
    fn check_prediction_error(&self) {}
    // --- секвенирование кадра / ввод-звук ---
    fn cam_think(&self) {}
    fn create_entities(&self) {}
    fn fire_events(&self) {}
    fn add_temp_ents(&self) {}
    fn test_lights(&self) {}
    fn in_accumulate(&self) {}
    fn s_extra_update(&self) {}
}

/// Нейтральные движковые хуки: пустая impl трейта [`FrameHooks`]
/// (все дефолты нейтральны, см. док трейта).
pub struct TodoHooks;

/// Алиас [`TodoHooks`] под нейтральным именем.
pub type NeutralHooks = TodoHooks;

impl FrameHooks for TodoHooks {}

// ---------------------------------------------------------------------------
// Чистая логика кадра (C-функции cl_frame.c)
// ---------------------------------------------------------------------------

/// C: `CL_IsPlayerIndex`.
pub fn is_player_index(idx: i32, maxclients: i32) -> bool {
    idx > 0 && idx <= maxclients
}

/// C: `CL_IsPredicted` (Host_IsLocalClient — снапшот в FrameView).
pub fn is_predicted(view: &FrameView) -> bool {
    if !view.predict_enabled || !view.frame_valid || view.background || view.is_local_client {
        return false;
    }
    if (view.outgoing_sequence - view.incoming_acknowledged) >= (view.update_backup - 1) {
        return false;
    }
    true
}

/// C: `CL_PushMoveFilter` — 1 = пропустить (не BSP-push или world `info==0`).
pub fn push_move_filter(pe: Option<&PhysEnt>) -> i32 {
    match pe {
        None => 1,
        Some(pe) => {
            if pe.solid != SOLID_BSP || pe.movetype != MOVETYPE_PUSH {
                return 1;
            }
            if pe.info == 0 {
                return 1;
            }
            0
        }
    }
}

/// C: `CL_ResetPositions`: `current_position = 0`, вся история занулена.
pub fn reset_positions(ent: &mut ClientEntity) {
    ent.current_position = 0;
    ent.ph = std::array::from_fn(|_| PositionHistory::default());
}

/// C: `CL_UpdatePositions`: следующий слот кольца += curstate.
pub fn update_positions(ent: &mut ClientEntity) {
    ent.current_position = (ent.current_position + 1) & HISTORY_MASK;
    let idx = (ent.current_position & HISTORY_MASK) as usize;
    ent.ph[idx].origin = ent.curstate.origin;
    ent.ph[idx].angles = ent.curstate.angles;
    ent.ph[idx].animtime = ent.curstate.msg_time;
}

/// C: `CL_FindInterpolationUpdates` → `(extrapolate, ph0_idx, ph1_idx)`;
/// ph0 — более новый образец, ph1 — предыдущий. В C указатели `ph0/ph1`
/// могли быть NULL; здесь индексы всегда валидны (исторический NULL-чек в
/// `CL_PureOrigin` недостижим при не-NULL out-параметрах).
pub fn find_interpolation_updates(ent: &ClientEntity, targettime: f32) -> (bool, usize, usize) {
    let mut extrapolate = true;
    let mut i0 = (ent.current_position & HISTORY_MASK) as usize;
    let mut i1 = ((ent.current_position - 1) & HISTORY_MASK) as usize;
    let imod = ent.current_position;

    for i in 1..((HISTORY_MAX as i32) - 1) {
        let at = ent.ph[((imod - i) & HISTORY_MASK) as usize].animtime;
        if at == 0.0 {
            break;
        }
        if at < targettime {
            i0 = (((imod - i) + 1) & HISTORY_MASK) as usize;
            i1 = ((imod - i) & HISTORY_MASK) as usize;
            extrapolate = false;
            break;
        }
    }
    (extrapolate, i0, i1)
}

/// C: `CL_EntityTeleported` — сдвиг curstate vs prevstate `> 128` по оси.
pub fn entity_teleported(ent: &ClientEntity) -> bool {
    (ent.curstate.origin[0] - ent.prevstate.origin[0]).abs() > TELEPORT_DIST
        || (ent.curstate.origin[1] - ent.prevstate.origin[1]).abs() > TELEPORT_DIST
        || (ent.curstate.origin[2] - ent.prevstate.origin[2]).abs() > TELEPORT_DIST
}

/// C: `CL_PureOrigin` → `(origin, angles)` на время `t`;
/// frac зажат в `[0, 1.2]` (игрокам разрешена экстраполяция).
pub fn pure_origin(ent: &ClientEntity, t: f32) -> (Vec3, Vec3) {
    let (_, i0, i1) = find_interpolation_updates(ent, t);
    let ph0 = ent.ph[i0];
    let ph1 = ent.ph[i1];
    let (t0, t1) = (ph0.animtime, ph1.animtime);
    if t0 != 0.0 {
        let delta = vector_subtract(&ph0.origin, &ph1.origin);
        let frac = if t0 != t1 {
            bound(0.0, (t - t1) / (t0 - t1), 1.2)
        } else {
            1.0
        };
        (
            vector_ma(&ph1.origin, frac, &delta),
            interpolate_angles(&ph0.angles, &ph1.angles, frac),
        )
    } else {
        (ph1.origin, ph1.angles)
    }
}

/// C: `CL_ComputePlayerOrigin`. Локальный игрок (`index == playernum+1`)
/// берёт predicted origin; телепортнувшийся — curstate + сброс истории;
/// остальные интерполируются на `time - interp`.
pub fn compute_player_origin(ent: &mut ClientEntity, view: &FrameView) {
    if ent.index == view.playernum + 1 {
        ent.origin = view.predicted_origin;
        ent.angles = ent.curstate.angles;
        return;
    } else {
        ent.origin = ent.curstate.origin;
        ent.angles = ent.curstate.angles;
    }

    if entity_teleported(ent) {
        ent.origin = ent.curstate.origin;
        ent.angles = ent.curstate.angles;
        reset_positions(ent);
        return;
    }

    let t = view.time - view.interp;
    let (origin, angles) = pure_origin(ent, t);
    ent.origin = origin;
    ent.angles = angles;
}

/// C: `CL_InterpolateModel` → bool (false = сущность скрывается/пропускается
/// в этом кадре вызывающим). Начинается с копирования curstate.
pub fn interpolate_model(ent: &mut ClientEntity, view: &FrameView) -> bool {
    ent.origin = ent.curstate.origin;
    ent.angles = ent.curstate.angles;

    if view.timedemo || view.is_local_address {
        return true;
    }
    if ent.curstate.movetype == MOVETYPE_NONE {
        return true;
    }
    let (model_ty, model_star) = match &ent.model {
        None => return true,
        Some(m) => (m.ty, m.name.starts_with('*')),
    };
    if (model_ty == ModelType::Brush || model_star) && !view.r_bmodelinterp {
        return true;
    }
    if view.predicted_moving && view.predicted_onground == ent.index {
        return true;
    }
    if view.delta_sequence < 1 {
        return true;
    }

    let t = view.time - view.interp;
    let (extrapolate, i0, i1) = find_interpolation_updates(ent, t);
    let ph0 = ent.ph[i0];
    let ph1 = ent.ph[i1];
    let t1 = ph1.animtime;
    let t2 = ph0.animtime;

    if t < t1 {
        return false;
    }
    if extrapolate {
        if model_ty == ModelType::Brush {
            return true; // keep curstate
        }
        if ent.curstate.animtime == 0.0 {
            return false; // hide new non-interpolated entity
        }
    }
    if t1 == 0.0 || (vector_is_null(&ph1.origin) && !vector_is_null(&ph0.origin)) {
        ent.origin = ph0.origin;
        ent.angles = ph0.angles;
        return false;
    }
    if t2 == t1 {
        ent.origin = ph0.origin;
        ent.angles = ph0.angles;
        return true;
    }

    let delta = vector_subtract(&ph0.origin, &ph1.origin);
    let mut frac = (t - t1) / (t2 - t1);
    if frac < 0.0 {
        return false;
    }
    if frac > 1.0 {
        frac = 1.0;
    }
    ent.origin = vector_ma(&ph1.origin, frac, &delta);
    ent.angles = interpolate_angles(&ph0.angles, &ph1.angles, frac);
    true
}

/// C: `CL_IsParametricEntity`.
pub fn is_parametric_entity(ent: &ClientEntity) -> bool {
    ent.curstate.starttime != 0.0 && ent.curstate.impacttime != 0.0
}

/// C: `CL_ParametricMove`: lerp startpos→endpos по clamped времени, углы —
/// по направлению полёта.
pub fn parametric_move(ent: &mut ClientEntity, time: f32) {
    let lerp_raw =
        (time - ent.curstate.starttime) / (ent.curstate.impacttime - ent.curstate.starttime);
    let lerp = bound(0.0, lerp_raw, 1.0);
    let origin = vector_lerp(&ent.curstate.startpos, lerp, &ent.curstate.endpos);
    let dir = vector_subtract(&ent.curstate.endpos, &ent.curstate.startpos);
    ent.curstate.origin = origin;
    ent.curstate.angles = vector_angles(&dir);
}

/// C: `CL_EntityCustomLerp`.
pub fn entity_custom_lerp(ent: &ClientEntity) -> bool {
    match ent.curstate.movetype {
        MOVETYPE_NONE | MOVETYPE_STEP | MOVETYPE_WALK | MOVETYPE_FLY | MOVETYPE_COMPOUND => false,
        _ => true,
    }
}

/// C: макрос `RP_LOCALCLIENT(e)` — локальный игрок уже известен снапшотом
/// (CL_GetLocalPlayer() != NULL && index совпал && entityType == ET_PLAYER).
pub fn is_local_client_ent(view: &FrameView, ent: &ClientEntity) -> bool {
    view.local_player_index.is_some_and(|li| li == ent.index)
        && ent.curstate.entity_type == ET_PLAYER
}

/// Общий множитель brush/SLERP-лерпа из C: `f = (time-animtime) /
/// (animtime-prevanimtime) - 1` при условиях `time < animtime+1` и
/// `animtime != prevanimtime`, иначе `0 - 1`.
fn latched_lerp_f(time: f32, animtime: f32, prevanimtime: f32) -> f32 {
    let mut f = 0.0f32;
    if time < animtime + 1.0 && animtime != prevanimtime {
        f = (time - animtime) / (animtime - prevanimtime);
    }
    f - 1.0
}

/// C: `CL_UpdateEntityFields` → false = пропустить сущность в этом кадре.
/// Ветки parametric/player/custom-lerp/STEP/копия, pitch-фикс локального
/// игрока (`angles[PITCH] /= -3`, баг Half-Life), brush-lerp и SLERP
/// (включая платформу STEP через хук трейса и `ENGINE_COMPUTE_STUDIO_LERP`).
pub fn update_entity_fields(ent: &mut ClientEntity, view: &FrameView, hooks: &dyn FrameHooks) -> bool {
    ent.model = hooks.mod_handle(ent.curstate.modelindex);

    if is_parametric_entity(ent) {
        parametric_move(ent, view.time);
        ent.origin = ent.curstate.origin;
        ent.angles = ent.curstate.angles;
    } else if ent.player {
        if ent.curstate.modelindex != 0 && ent.model.is_none() {
            ent.model = hooks.mod_for_name("models/player.mdl", false);
        }
        compute_player_origin(ent, view);
    } else if entity_custom_lerp(ent) {
        if !interpolate_model(ent, view)
            && ent.curstate.entity_type != ENTITY_BEAM
            && ent.model.is_some()
            && ent.model.as_ref().unwrap().ty != ModelType::Brush
        {
            return false;
        }
    } else if ent.curstate.movetype == MOVETYPE_STEP && !view.is_local_address {
        if !interpolate_model(ent, view) {
            return false;
        }
    } else {
        ent.origin = ent.curstate.origin;
        ent.angles = ent.curstate.angles;
    }

    if ent.player && is_local_client_ent(view, ent) {
        ent.angles[PITCH] = -ent.angles[PITCH] / 3.0;
    }

    let is_brush = ent.model.as_ref().is_some_and(|m| m.ty == ModelType::Brush);
    if is_brush && ent.curstate.animtime != 0.0 {
        let f = latched_lerp_f(view.time, ent.curstate.animtime, ent.latched.prevanimtime);
        for i in 0..3 {
            ent.origin[i] += (ent.origin[i] - ent.latched.prevorigin[i]) * f;
        }
        ent.angles = interpolate_angles(&ent.angles.clone(), &ent.latched.prevangles, f);
    } else if ent.curstate.eflags & EFLAG_SLERP != 0 {
        let f = latched_lerp_f(view.time, ent.curstate.animtime, ent.latched.prevanimtime);
        if ent.curstate.movetype == MOVETYPE_FLY {
            let d = vector_subtract(&ent.curstate.origin, &ent.latched.prevorigin);
            for i in 0..3 {
                ent.origin[i] += d[i] * f;
            }
            ent.angles = interpolate_angles(&ent.angles.clone(), &ent.latched.prevangles, f);
        } else if ent.curstate.movetype == MOVETYPE_STEP {
            let ground = if ent.model.is_some() {
                hooks.trace_ground_for_slerp(ent)
            } else {
                None
            };
            if let Some(g) = ground.filter(|g| g.movetype == MOVETYPE_PUSH) {
                let apply_vel = !vector_compare(&g.cur_origin, &g.prev_origin);
                let apply_avel = !vector_compare(&g.cur_angles, &g.prev_angles);
                if apply_vel || apply_avel {
                    ent.origin[0] += (g.cur_origin[0] - g.prev_origin[0]) * -1.0;
                    ent.origin[1] += (g.cur_origin[1] - g.prev_origin[1]) * -1.0;
                    // [2] в C закомментирован; вместо этого latched.prevorigin[2]:
                    ent.latched.prevorigin[2] = ent.origin[2];
                }
                if apply_avel {
                    ent.angles = interpolate_angles(&g.cur_angles, &g.prev_angles, -1.0);
                }
            }
            if view.compute_studio_lerp {
                let d = vector_subtract(&ent.curstate.origin, &ent.latched.prevorigin);
                for i in 0..3 {
                    ent.origin[i] += d[i] * f;
                }
                ent.angles = interpolate_angles(&ent.angles.clone(), &ent.latched.prevangles, f);
            }
        }
    }

    true
}

/// C: `CL_AddVisibleEntity`. Эффекты/света/трейлы вычисляются здесь из
/// чистых данных (die/radius/color — как в C), аллокация — через хук
/// `spawn_light`. Сохранён ранний `return true` для `ET_BEAM` (до
/// присвоения `curstate.entityType` и эффектов).
pub fn add_visible_entity(
    ent: &mut ClientEntity,
    entity_type: i32,
    view: &FrameView,
    hooks: &dyn FrameHooks,
) -> bool {
    let model = match &ent.model {
        None => return false,
        Some(m) => m.clone(),
    };

    if entity_type == ET_TEMPENTITY {
        ent.curstate.origin = ent.origin;
        ent.curstate.angles = ent.angles;
    }

    if hooks.is_in_menu() && ((!view.ui_renderworld && !view.background) || ent.player) {
        if !hooks.r_add_entity(entity_type, ent) {
            return false;
        }
    } else {
        if !hooks.game_add_entity(entity_type, ent, &model.name) {
            return false;
        }

        if is_local_client_ent(view, ent)
            && !view.thirdperson
            && !view.key_menu
            && view.viewentity == view.playernum + 1
        {
            if view.allow_mirrors && view.has_mirrors && !hooks.r_add_entity(entity_type, ent) {
                return false;
            }
        } else if entity_type == ET_BEAM {
            hooks.add_custom_beam(ent);
            return true;
        } else if !hooks.r_add_entity(entity_type, ent) {
            return false;
        }
    }

    ent.curstate.entity_type = entity_type;

    if ent.curstate.effects & EF_BRIGHTFIELD != 0 {
        hooks.entity_particles(ent);
    }

    if ent.curstate.effects & EF_MUZZLEFLASH != 0 {
        if hooks.is_viewent(ent) {
            ent.curstate.effects &= !EF_MUZZLEFLASH;
        }
        hooks.spawn_light(&LightSpec {
            origin: ent.attachment[0],
            die: view.time + 0.05,
            color: [255, 180, 64],
            radius: 100,
            elight: true,
            key: 0,
        });
    }

    if ent.curstate.effects & EF_LIGHT != 0 {
        hooks.spawn_light(&LightSpec {
            origin: ent.origin,
            die: view.time,
            color: [100, 100, 100],
            radius: 200,
            elight: false,
            key: ent.curstate.number,
        });
        hooks.rocket_flare(ent.origin);
    }

    if ent.curstate.effects & EF_DIMLIGHT != 0 {
        if entity_type == ET_PLAYER {
            hooks.update_flashlight(ent);
        } else {
            hooks.spawn_light(&LightSpec {
                origin: ent.origin,
                die: view.time,
                color: [255, 255, 255],
                radius: hooks.random_long(200, 230),
                elight: false,
                key: ent.curstate.number,
            });
        }
    }

    if ent.curstate.effects & EF_BRIGHTLIGHT != 0 {
        let mut origin = ent.origin;
        origin[2] += 16.0;
        hooks.spawn_light(&LightSpec {
            origin,
            die: view.time + 0.001,
            color: [255, 255, 255],
            radius: if entity_type == ET_PLAYER {
                430
            } else {
                hooks.random_long(400, 430)
            },
            elight: false,
            key: 0,
        });
    }

    if model.ty == ModelType::Studio {
        if model.flags & STUDIO_ROTATE != 0 {
            ent.angles[YAW] = anglemod(100.0 * view.time);
        }
        let (from, to) = (ent.prevstate.origin, ent.curstate.origin);
        if model.flags & STUDIO_GIB != 0 {
            hooks.rocket_trail(from, to, 2);
        } else if model.flags & STUDIO_ZOMGIB != 0 {
            hooks.rocket_trail(from, to, 4);
        } else if model.flags & STUDIO_TRACER != 0 {
            hooks.rocket_trail(from, to, 3);
        } else if model.flags & STUDIO_TRACER2 != 0 {
            hooks.rocket_trail(from, to, 5);
        } else if model.flags & STUDIO_ROCKET != 0 {
            let radius = if ent.curstate.rendermode != RENDER_NORMAL {
                (ent.curstate.renderamt - 55).max(0)
            } else {
                200
            };
            hooks.spawn_light(&LightSpec {
                origin: ent.origin,
                die: view.time + 0.01,
                color: [255, 255, 255],
                radius,
                elight: false,
                key: ent.curstate.number,
            });
            hooks.rocket_trail(from, to, 0);
        } else if model.flags & STUDIO_GRENADE != 0 {
            hooks.rocket_trail(from, to, 1);
        } else if model.flags & STUDIO_TRACER3 != 0 {
            hooks.rocket_trail(from, to, 6);
        }
    }

    true
}

/// C: `CL_WeaponAnim` (GAME_EXPORT). `time` — `cl.time`; starttime/seq —
/// `cl.weaponstarttime`/`cl.weaponseq` вызывающего.
pub fn weapon_anim(
    view: &mut ClientEntity,
    time: f32,
    weaponstarttime: &mut f32,
    weaponseq: &mut i32,
    i_anim: i32,
    body: i32,
) {
    *weaponstarttime = 0.0;
    *weaponseq = i_anim;

    if i_anim != view.curstate.sequence {
        for i in 0..2 {
            view.latched.prevseqblending[i] = view.curstate.blending[i];
        }
        view.latched.prevsequence = view.curstate.sequence;
        view.latched.prevanimtime = view.curstate.animtime;
        view.latched.sequencetime = 0.0;
    }

    view.curstate.animtime = time;
    view.curstate.framerate = 1.0;
    view.curstate.sequence = i_anim;
    view.latched.prevframe = 0.0;
    view.curstate.scale = 1.0;
    view.curstate.frame = 0.0;
    view.curstate.body = body;
}

/// C: `CL_UpdateStudioVars`. `maxclients` нужен для проверки
/// `0 < index <= maxclients` (sequencetime +0.01 игрокам, +0.1 остальным).
/// Квирк оригинала сохранён: в animtime-shuffle блоке `prevcontroller`
/// копируется из `newstate`, а не из `curstate` (строка 781 C).
pub fn update_studio_vars(ent: &mut ClientEntity, newstate: &EntityState, no_interp: bool, maxclients: i32) {
    if newstate.effects & EF_NOINTERP != 0 || no_interp {
        ent.latched.sequencetime = 0.0;
        ent.latched.prevsequence = newstate.sequence;
        ent.latched.prevanimtime = newstate.animtime;
        ent.latched.prevorigin = newstate.origin;
        ent.latched.prevangles = newstate.angles;
        ent.latched.prevcontroller = newstate.controller;
        for i in 0..2 {
            ent.latched.prevblending[i] = newstate.blending[i];
        }
        return;
    }

    if newstate.sequence != ent.curstate.sequence {
        if ent.index > 0 && ent.index <= maxclients {
            ent.latched.sequencetime = ent.curstate.animtime + 0.01;
        } else {
            ent.latched.sequencetime = ent.curstate.animtime + 0.1;
        }
        for i in 0..2 {
            ent.latched.prevseqblending[i] = ent.curstate.blending[i];
        }
        ent.latched.prevsequence = ent.curstate.sequence;
    }

    if newstate.animtime != ent.curstate.animtime {
        ent.latched.prevanimtime = ent.curstate.animtime;
        ent.latched.prevorigin = ent.curstate.origin;
        ent.latched.prevangles = ent.curstate.angles;
        // квирк C: именно newstate->controller
        ent.latched.prevcontroller = newstate.controller;
    }

    for i in 0..4 {
        if ent.curstate.controller[i] != newstate.controller[i] {
            ent.latched.prevcontroller[i] = ent.curstate.controller[i];
        }
    }
    for i in 0..2 {
        ent.latched.prevblending[i] = ent.curstate.blending[i];
    }
}

/// C: `CL_UpdateBmodelVars`. Квирки: в animtime-шаффле `prevorigin`/
/// `prevangles` берутся из `newstate`, затем условно перезаписываются из
/// `curstate`, если значения изменились.
pub fn update_bmodel_vars(ent: &mut ClientEntity, newstate: &EntityState, no_interp: bool) {
    if newstate.effects & EF_NOINTERP != 0 || no_interp {
        ent.latched.prevanimtime = newstate.animtime;
        ent.latched.prevorigin = newstate.origin;
        ent.latched.prevangles = newstate.angles;
        return;
    }

    if newstate.animtime != ent.curstate.animtime {
        ent.latched.prevanimtime = ent.curstate.animtime;
        ent.latched.prevorigin = newstate.origin;
        ent.latched.prevangles = newstate.angles;
    }

    if !vector_compare(&newstate.origin, &ent.curstate.origin) {
        ent.latched.prevorigin = ent.curstate.origin;
    }
    if !vector_compare(&newstate.angles, &ent.curstate.angles) {
        ent.latched.prevangles = ent.curstate.angles;
    }
}

// ---------------------------------------------------------------------------
// Разбор packet entities (CL_DeltaEntity / Flush / Parse)
// ---------------------------------------------------------------------------

/// C: `subtracted = ((incoming_sequence & 0xFF) - oldpacket) & 0xFF`.
pub fn delta_packet_age(incoming_sequence: i32, oldpacket: i32) -> i32 {
    ((incoming_sequence & 0xFF) - oldpacket) & 0xFF
}

fn ring_slot(cl: &ClientState) -> usize {
    // В C num_client_entities > 0 всегда; guard — только от паники в тестах.
    if cl.num_client_entities <= 0 {
        return 0;
    }
    (cl.next_client_entities % cl.num_client_entities) as usize
}

/// C: `CL_DeltaEntity`. `old` — снимок состояния из старого кадра (None =
/// baseline/newent); кадр-приёмник — `cl.frames[cl.parsecountmod]`
/// (в C это был параметр `frame_t *frame`). Копирование `*state = *old`
/// при `unchanged` и все ветки удаления/присутствия — как в оригинале.
pub fn delta_entity(
    cl: &mut ClientState,
    source: &mut dyn PacketSource,
    hooks: &dyn FrameHooks,
    newnum: i32,
    old: Option<EntityState>,
    unchanged: bool,
) {
    let newent = old.is_none();
    let maxclients = cl.maxclients;
    let mtime0 = cl.mtime0;
    let slot = ring_slot(cl);
    let in_range = newnum >= 0
        && newnum < cl.max_entities
        && (newnum as usize) < cl.entities.len()
        && slot < cl.packet_entities.len();

    if !in_range {
        if !unchanged {
            let (_result, state) = source.read_delta_entity(old.as_ref(), newnum, is_player_index(newnum, maxclients), mtime0);
            if slot < cl.packet_entities.len() {
                cl.packet_entities[slot] = state;
            }
        }
        return;
    }

    let ent_idx = newnum as usize;
    cl.entities[ent_idx].index = newnum;
    let old_eff = match old {
        Some(o) => o,
        None => cl.entities[ent_idx].baseline,
    };

    let (result, mut state) = if unchanged {
        (true, old_eff)
    } else {
        source.read_delta_entity(Some(&old_eff), newnum, is_player_index(newnum, maxclients), mtime0)
    };
    if slot < cl.packet_entities.len() {
        cl.packet_entities[slot] = state;
    }

    if !result {
        if newent {
            hooks.msg_dev(DevLevel::Warn, "Cl_DeltaEntity: tried to release new entity");
            if state.number == -1 {
                let ent = &mut cl.entities[ent_idx];
                ent.curstate.messagenum = 0;
                ent.baseline.number = 0;
                hooks.msg_dev(DevLevel::Note, &format!("Entity {newnum} was removed from server"));
            } else {
                hooks.msg_dev(DevLevel::Note, &format!("Entity {newnum} was removed from delta-message"));
            }
            return;
        }
        hooks.kill_dead_beams(newnum);
        if state.number == -1 {
            let ent = &mut cl.entities[ent_idx];
            ent.curstate.messagenum = 0;
            ent.baseline.number = 0;
        }
        return;
    }

    state.messagenum = cl.parsecount;
    state.msg_time = cl.mtime0;
    if slot < cl.packet_entities.len() {
        cl.packet_entities[slot] = state;
    }
    cl.next_client_entities += 1;
    let fmod = cl.parsecountmod as usize;
    if fmod < cl.frames.len() {
        cl.frames[fmod].num_entities += 1;
    }

    let ent = &mut cl.entities[ent_idx];
    ent.player = is_player_index(ent.index, maxclients);

    if state.effects & EF_NOINTERP != 0 || newent {
        ent.prevstate = state;
        if newent {
            reset_positions(ent);
        }
    } else {
        if ent.player && ent.curstate.movetype != MOVETYPE_NONE && ent.prevstate.movetype == MOVETYPE_NONE {
            reset_positions(ent);
        }
        ent.prevstate = ent.curstate;
    }

    match hooks.mod_get_type(state.modelindex) {
        ModelType::Studio => update_studio_vars(ent, &state, newent, maxclients),
        ModelType::Brush => update_bmodel_vars(ent, &state, newent),
        _ => {}
    }

    ent.curstate = state;
    update_positions(ent);
}

/// C: `CL_FlushEntityPacket` — прочитать и выбросить весь пакет сущностей,
/// текущий кадр пометить невалидным, `validsequence = 0`.
pub fn flush_entity_packet(cl: &mut ClientState, source: &mut dyn PacketSource, hooks: &dyn FrameHooks) {
    let from = EntityState::default();
    let fmod = cl.parsecountmod as usize;
    if fmod < cl.frames.len() {
        cl.frames[fmod].valid = false;
    }
    cl.validsequence = 0;
    let maxclients = cl.maxclients;
    let mtime0 = cl.mtime0;
    loop {
        let newnum = source.read_word();
        if newnum == 0 {
            break;
        }
        if source.check_overflow() {
            hooks.host_error("CL_FlushEntityPacket: read overflow\n");
        }
        let _ = source.read_delta_entity(Some(&from), newnum, is_player_index(newnum, maxclients), mtime0);
    }
}

fn old_ent_at(cl: &ClientState, old_mod: Option<usize>, oldindex: i32) -> (Option<EntityState>, i32) {
    if let Some(m) = old_mod {
        if m < cl.frames.len() && oldindex >= 0 && oldindex < cl.frames[m].num_entities && cl.num_client_entities > 0 {
            let idx = ((cl.frames[m].first_entity + oldindex) % cl.num_client_entities) as usize;
            if idx < cl.packet_entities.len() {
                let s = cl.packet_entities[idx];
                return (Some(s), s.number);
            }
        }
    }
    (None, MAX_ENTNUMBER)
}

/// C: `CL_ParsePacketEntities` → `playerbytes`. Полный алгоритм слияния
/// delta-кадра со старым: проверки возраста кадра (subtracted==0,
/// `>= CL_UPDATE_MASK`, переполнение кольца — все ведут к flush и 0),
/// unchanged-копии, delta от baseline, финальные TXfer/ProcessPlayerState
/// и переход в `ca_active`. Сохранён stale-`newnum` баг хвостового цикла
/// (строка 1123 C): `playerbytes` там начисляется по последнему
/// прочитанному `newnum`, а не по `oldnum`.
pub fn parse_packet_entities(
    cl: &mut ClientState,
    source: &mut dyn PacketSource,
    hooks: &dyn FrameHooks,
    delta: bool,
) -> i32 {
    if cl.changelevel && !delta && cl.demorecording {
        hooks.write_demo_jump_time();
    }

    let count = source.read_word();
    let fmod = cl.parsecountmod as usize;
    if fmod >= cl.frames.len() {
        hooks.host_error("CL_ParsePacketEntities: parsecountmod out of range");
    }
    cl.frames[fmod].first_entity = cl.next_client_entities;
    cl.frames[fmod].num_entities = 0;
    cl.frames[fmod].valid = true;

    let mut old_mod: Option<usize> = None;
    if delta {
        let oldpacket = source.read_byte();
        let subtracted = delta_packet_age(cl.incoming_sequence, oldpacket);
        let mask = cl.update_mask();
        if subtracted == 0 {
            hooks.msg_dev(DevLevel::Note, "CL_DeltaPacketEntities: update too old (flush)");
            hooks.con_nprintf(2, "^3Warning:^1 update too old\n^7\n");
            flush_entity_packet(cl, source, hooks);
            return 0;
        }
        if subtracted >= mask {
            hooks.msg_dev(DevLevel::Note, "CL_ParsePacketEntities: delta frame is too old: overflow (flush)");
            hooks.con_nprintf(2, "^3Warning:^1 delta frame is too old: overflow^7\n");
            flush_entity_packet(cl, source, hooks);
            return 0;
        }
        let om = (oldpacket & mask) as usize;
        old_mod = Some(om);
        let old_first = if om < cl.frames.len() {
            cl.frames[om].first_entity
        } else {
            0
        };
        if (cl.next_client_entities - old_first) > (cl.num_client_entities - 128) {
            hooks.msg_dev(DevLevel::Note, "CL_ParsePacketEntities: delta frame is too old (flush)");
            hooks.con_nprintf(2, "^3Warning:^1 delta frame is too old^7\n");
            flush_entity_packet(cl, source, hooks);
            return 0;
        }
    } else {
        cl.force_send_usercmd = true;
        cl.demowaiting = false;
    }

    cl.validsequence = cl.incoming_sequence;

    let mut playerbytes: i32 = 0;
    let mut oldindex: i32 = 0;
    let (mut oldent, mut oldnum) = old_ent_at(cl, old_mod, 0);

    let mut newnum: i32 = 0;
    loop {
        newnum = source.read_word();
        if newnum == 0 {
            break;
        }
        if source.check_overflow() {
            hooks.host_error("CL_ParsePacketEntities: read overflow\n");
        }

        while oldnum < newnum {
            let bufstart = source.bytes_read();
            delta_entity(cl, source, hooks, oldnum, oldent, true);
            if is_player_index(oldnum, cl.maxclients) {
                playerbytes += (source.bytes_read() - bufstart) as i32;
            }
            oldindex += 1;
            let next = old_ent_at(cl, old_mod, oldindex);
            oldent = next.0;
            oldnum = next.1;
        }

        if oldnum == newnum {
            let bufstart = source.bytes_read();
            delta_entity(cl, source, hooks, newnum, oldent, false);
            if is_player_index(newnum, cl.maxclients) {
                playerbytes += (source.bytes_read() - bufstart) as i32;
            }
            oldindex += 1;
            let next = old_ent_at(cl, old_mod, oldindex);
            oldent = next.0;
            oldnum = next.1;
            continue;
        }

        if oldnum > newnum {
            let bufstart = source.bytes_read();
            delta_entity(cl, source, hooks, newnum, None, false);
            if is_player_index(newnum, cl.maxclients) {
                playerbytes += (source.bytes_read() - bufstart) as i32;
            }
            continue;
        }
    }

    while oldnum != MAX_ENTNUMBER {
        let bufstart = source.bytes_read();
        delta_entity(cl, source, hooks, oldnum, oldent, true);
        // квирк C (строка 1123): проверка по stale `newnum`, не по oldnum.
        if is_player_index(newnum, cl.maxclients) {
            playerbytes += (source.bytes_read() - bufstart) as i32;
        }
        oldindex += 1;
        let next = old_ent_at(cl, old_mod, oldindex);
        oldent = next.0;
        oldnum = next.1;
    }

    if cl.frames[fmod].num_entities != count {
        hooks.msg_dev(
            DevLevel::Error,
            &format!(
                "CL_Parse{}PacketEntities: ({} should be {})",
                if delta { "Delta" } else { "" },
                cl.frames[fmod].num_entities,
                count
            ),
        );
    }

    cl.frame = cl.frames[fmod].clone();
    if !cl.frame.valid {
        return 0;
    }

    if let Some(li) = cl.local_player_index() {
        let client = &mut cl.frames[fmod].client;
        let ent = &mut cl.entities[li as usize];
        hooks.txfer_local_overrides(ent, client);
    }

    let maxclients = cl.maxclients;
    if (cl.frames[fmod].playerstate.len() as i32) < maxclients {
        cl.frames[fmod].playerstate.resize(maxclients.max(0) as usize, EntityState::default());
    }
    for i in 0..maxclients {
        let idx = i + 1;
        if idx <= 0 || (idx as usize) >= cl.entities.len() {
            continue;
        }
        let ent_index = cl.entities[idx as usize].index;
        hooks.process_player_state(
            &mut cl.frames[fmod].playerstate[i as usize],
            &mut cl.entities[idx as usize],
        );
        cl.frames[fmod].playerstate[i as usize].number = ent_index;
    }

    cl.frame = cl.frames[fmod].clone();

    if !cl.active {
        cl.active = true;
        cl.force_refdef = true;
        cl.changelevel = false;
        cl.changedemo = false;
        hooks.make_level_shot();
        hooks.set_cvar_float("scr_loading", 0.0);
        hooks.netchan_report_flow();
        if (cl.demoplayback || cl.disable_servercount != cl.servercount) && cl.video_prepped {
            hooks.end_loading_plaque();
        }
    } else {
        hooks.check_prediction_error();
    }

    playerbytes
}

// ---------------------------------------------------------------------------
// Идеальный питч, добавление сущностей кадра, звук, экстра-апдейт
// ---------------------------------------------------------------------------

/// C: `CL_SetIdealPitch`. Только на земле (`FL_ONGROUND`): 6 вертикальных
/// трейсов вперёд (`+3..+8` шагов по 12), ранние выходы при стене
/// (`allsolid`) и обрыве (`fraction == 1`); согласованность наклона по
/// `ON_EPSILON`, `idealpitch = -dir * cl_idealpitchscale`.
pub fn set_ideal_pitch(cl: &mut ClientState, hooks: &dyn FrameHooks) {
    if cl.frame_client_flags & FL_ONGROUND as i32 == 0 {
        return;
    }
    let angleval = cl.local_player_yaw * (2.0 * std::f32::consts::PI) / 360.0;
    let (sinval, cosval) = angleval.sin_cos();
    let origin = cl.predicted_origin;
    let viewofs_z = cl.predicted_viewofs[2];

    let mut z = [0.0f32; MAX_FORWARD];
    let mut i = 0usize;
    while i < MAX_FORWARD {
        let d = (i as f32 + 3.0) * 12.0;
        let top: Vec3 = [
            origin[0] + cosval * d,
            origin[1] + sinval * d,
            origin[2] + viewofs_z,
        ];
        let bottom: Vec3 = [top[0], top[1], top[2] - 160.0];
        let tr = hooks.trace_line(top, bottom, PM_STUDIO_IGNORE);
        if tr.allsolid {
            return; // looking at a wall, leave ideal the way it was
        }
        if tr.fraction == 1.0 {
            return; // near a dropoff
        }
        z[i] = top[2] + tr.fraction * (bottom[2] - top[2]);
        i += 1;
    }

    let mut dir = 0.0f32;
    let mut steps = 0i32;
    for j in 1..i {
        let step = z[j] - z[j - 1];
        if step > -ON_EPSILON && step < ON_EPSILON {
            continue;
        }
        if dir != 0.0 && (step - dir > ON_EPSILON || step - dir < -ON_EPSILON) {
            return; // mixed changes
        }
        steps += 1;
        dir = step;
    }

    if dir == 0.0 {
        cl.idealpitch = 0.0;
        return;
    }
    if steps < 2 {
        return;
    }
    cl.idealpitch = -dir * cl.idealpitch_scale;
}

/// C: `CL_AddPacketEntities` по текущему `cl.frame`.
pub fn add_packet_entities(cl: &mut ClientState, hooks: &dyn FrameHooks) {
    if cl.local_player_index().is_none() {
        return;
    }
    let num = cl.frame.num_entities;
    let first = cl.frame.first_entity;
    let ring = cl.num_client_entities;
    if ring <= 0 || num <= 0 {
        return;
    }
    for i in 0..num {
        let slot = ((first + i) % ring) as usize;
        if slot >= cl.packet_entities.len() {
            continue;
        }
        let e = cl.packet_entities[slot].number;
        if e <= 0 || (e as usize) >= cl.entities.len() {
            continue; // !ent || ent == clgame.entities (world, index 0)
        }
        let view = cl.frame_view();
        let ent = &mut cl.entities[e as usize];
        if !update_entity_fields(ent, &view, hooks) {
            continue;
        }
        let entity_type = if ent.player {
            ET_PLAYER
        } else if ent.curstate.entity_type == ENTITY_BEAM {
            ET_BEAM
        } else {
            ET_NORMAL
        };
        add_visible_entity(ent, entity_type, &view, hooks);
    }
}

/// C: `CL_AddEntities` — порядок: сброс beams, ideal pitch, CAM_Think,
/// пакетные сущности, CreateEntities, FireEvents, TempEnts, TestLights.
pub fn add_entities(cl: &mut ClientState, hooks: &dyn FrameHooks) {
    if !cl.active {
        return;
    }
    cl.num_custombeams = 0;
    set_ideal_pitch(cl, hooks);
    hooks.cam_think();
    add_packet_entities(cl, hooks);
    hooks.create_entities();
    hooks.fire_events();
    hooks.add_temp_ents();
    hooks.test_lights();
}

/// C: `CL_GetEntitySpatialization`. `RadiusFromBounds`/`VectorAverage` —
/// локальные реализации из mathlib (см. выше).
pub fn get_entity_spatialization(cl: &ClientState, ch: &mut SoundChannel) -> bool {
    if ch.entnum == 0 {
        ch.staticsound = true;
        return true;
    }
    if (ch.entnum - 1) == cl.playernum {
        ch.origin = cl.vieworg;
        return true;
    }

    let valid_origin = !vector_is_null(&ch.origin);
    let ent_opt = if ch.entnum > 0 && (ch.entnum as usize) < cl.entities.len() {
        Some(&cl.entities[ch.entnum as usize])
    } else {
        None
    };
    let ent = match ent_opt {
        Some(e) if e.index != 0 && e.curstate.messagenum != 0 => e,
        _ => return valid_origin,
    };
    if ent.curstate.messagenum != cl.parsecount {
        return valid_origin;
    }

    ch.origin = vector_add(
        &vector_average(&ent.curstate.mins, &ent.curstate.maxs),
        &ent.curstate.origin,
    );
    ch.radius = match &ent.model {
        Some(m) if m.radius != 0.0 => m.radius,
        _ => radius_from_bounds(&ent.curstate.mins, &ent.curstate.maxs),
    };
    true
}

/// C: `CL_ExtraUpdate`.
pub fn extra_update(cl: &ClientState, hooks: &dyn FrameHooks) {
    if !cl.initialized {
        return;
    }
    if !cl.ignore_input {
        hooks.in_accumulate();
    }
    hooks.s_extra_update();
}
