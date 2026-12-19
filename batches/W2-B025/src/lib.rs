//! W2-B025 — порт `xash3d/engine/client/cl_tent.c` (+ `cl_tent.h`):
//! temp-entity эффекты, динамический свет, декали, efrags, lightstyles
//! и парсер `CL_ParseTempEntity` (TE_* сообщения).
//!
//! Чистая логика (пул тентов, пресеты эффектов, траекторная математика,
//! время жизни, выбор dlight, парсинг TE-сообщений) — реальная.
//! Engine/render/sound/particles/beams — за трейтом [`TentHost`]
//! (хуки spawn beam/sprite/particle/sound/decal), колбэки DLL
//! (`pfnTempEntUpdate`, tent hit/callback) — id-хуки хоста.
//! Типы `Vec3`/константы помечены `dedup` (слить с types/const при интеграции).

// ===================== типы (dedup) =====================

/// dedup: `vec3_t` из C (`float[3]`), при интеграции — `mathlib::Vec3`.
pub type Vec3 = [f32; 3];
/// dedup: `byte`.
pub type Byte = u8;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}
impl Rgb {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

// ===================== константы (dedup с const.h / r_efx.h) =====================

pub const SPARK_ELECTRIC_MINSPEED: f32 = 64.0;
pub const SPARK_ELECTRIC_MAXSPEED: f32 = 100.0;
pub const MAX_MUZZLEFLASH: usize = 4;
pub const SHARD_VOLUME: f32 = 12.0;
pub const SF_FUNNEL_REVERSE: i32 = 1;
pub const STYLE_LERPING_THRESHOLD: f32 = 3.0;
pub const FLASHLIGHT_DISTANCE: f32 = 2048.0;
pub const MAX_DLIGHTS: usize = 32;
pub const MAX_ELIGHTS: usize = 64;
pub const MAX_LIGHTSTYLES: usize = 256;
pub const MAX_DECALS: usize = 512;
pub const MAX_EFRAGS: usize = 4096;
/// Размер паттерна lightstyle в C (`char pattern[256]`, `float map[256]`).
pub const LIGHTSTYLE_PATTERN_MAX: usize = 256;

pub const TENTPRIORITY_LOW: i32 = 0;
pub const TENTPRIORITY_HIGH: i32 = 1;

pub const FTENT_NONE: u32 = 0x0000_0000;
pub const FTENT_SINEWAVE: u32 = 0x0000_0001;
pub const FTENT_GRAVITY: u32 = 0x0000_0002;
pub const FTENT_ROTATE: u32 = 0x0000_0004;
pub const FTENT_SLOWGRAVITY: u32 = 0x0000_0008;
pub const FTENT_SMOKETRAIL: u32 = 0x0000_0010;
pub const FTENT_COLLIDEWORLD: u32 = 0x0000_0020;
pub const FTENT_FLICKER: u32 = 0x0000_0040;
pub const FTENT_FADEOUT: u32 = 0x0000_0080;
pub const FTENT_SPRANIMATE: u32 = 0x0000_0100;
pub const FTENT_HITSOUND: u32 = 0x0000_0200;
pub const FTENT_SPIRAL: u32 = 0x0000_0400;
pub const FTENT_SPRCYCLE: u32 = 0x0000_0800;
pub const FTENT_COLLIDEALL: u32 = 0x0000_1000;
pub const FTENT_PERSIST: u32 = 0x0000_2000;
pub const FTENT_COLLIDEKILL: u32 = 0x0000_4000;
pub const FTENT_PLYRATTACHMENT: u32 = 0x0000_8000;
pub const FTENT_SPRANIMATELOOP: u32 = 0x0001_0000;
pub const FTENT_SPARKSHOWER: u32 = 0x0002_0000;
pub const FTENT_NOMODEL: u32 = 0x0004_0000;
pub const FTENT_CLIENTCUSTOM: u32 = 0x0008_0000;
pub const FTENT_SCALE: u32 = 0x0010_0000;

// rendermode (dedup: const.h enum kRender*)
pub const K_RENDER_NORMAL: i32 = 0;
pub const K_RENDER_TRANS_COLOR: i32 = 1;
pub const K_RENDER_TRANS_TEXTURE: i32 = 2;
pub const K_RENDER_GLOW: i32 = 3;
pub const K_RENDER_TRANS_ALPHA: i32 = 4;
pub const K_RENDER_TRANS_ADD: i32 = 5;
pub const K_RENDER_WORLD_GLOW: i32 = 6;
// renderfx (dedup: const.h enum kRenderFx*)
pub const K_RENDER_FX_NONE: i32 = 0;
pub const K_RENDER_FX_NO_DISSIPATION: i32 = 14;
pub const K_RENDER_FX_CLAMP_MIN_SCALE: i32 = 20;

pub const EF_REFLECTONLY: u32 = 1 << 25;

pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;

pub const CHAN_AUTO: i32 = 0;
pub const CHAN_BODY: i32 = 4;
pub const PITCH_NORM: i32 = 100;
pub const VOL_NORM: f32 = 1.0;
pub const ATTN_NORM: f32 = 0.8;

// BREAK_* / BOUNCE_* (dedup: const.h)
pub const BREAK_TYPEMASK: i32 = 0x4F;
pub const BREAK_GLASS: i32 = 0x01;
pub const BREAK_METAL: i32 = 0x02;
pub const BREAK_FLESH: i32 = 0x04;
pub const BREAK_WOOD: i32 = 0x08;
pub const BREAK_SMOKE: i32 = 0x10;
pub const BREAK_TRANS: i32 = 0x20;
pub const BREAK_CONCRETE: i32 = 0x40;
pub const BREAK_2: i32 = 0x80;
pub const BOUNCE_GLASS: i32 = BREAK_GLASS;
pub const BOUNCE_METAL: i32 = BREAK_METAL;
pub const BOUNCE_FLESH: i32 = BREAK_FLESH;
pub const BOUNCE_WOOD: i32 = BREAK_WOOD;
pub const BOUNCE_SHRAP: i32 = 0x10;
pub const BOUNCE_SHELL: i32 = 0x20;
pub const BOUNCE_CONCRETE: i32 = BREAK_CONCRETE;
pub const BOUNCE_SHOTSHELL: i32 = 0x80;
pub const TE_BOUNCE_NULL: i32 = 0;
pub const TE_BOUNCE_SHELL: i32 = 1;
pub const TE_BOUNCE_SHOTSHELL: i32 = 2;

// TE_EXPLFLAG_* (dedup: const.h)
pub const TE_EXPLFLAG_NONE: i32 = 0;
pub const TE_EXPLFLAG_NOADDITIVE: i32 = 1;
pub const TE_EXPLFLAG_NODLIGHTS: i32 = 2;
pub const TE_EXPLFLAG_NOSOUND: i32 = 4;
pub const TE_EXPLFLAG_NOPARTICLES: i32 = 8;
pub const TE_EXPLFLAG_DRAWALPHA: i32 = 16;
pub const TE_EXPLFLAG_ROTATE: i32 = 32;
// TEFIRE_FLAG_* (dedup)
pub const TEFIRE_FLAG_ALLFLOAT: i32 = 1;
pub const TEFIRE_FLAG_SOMEFLOAT: i32 = 2;
pub const TEFIRE_FLAG_LOOP: i32 = 4;
pub const TEFIRE_FLAG_ALPHA: i32 = 8;
pub const TEFIRE_FLAG_PLANAR: i32 = 16;
pub const TEFIRE_FLAG_ADDITIVE: i32 = 32;
// FDECAL_PERMANENT (dedup: engine decal flags)
pub const FDECAL_PERMANENT: i32 = 0x10;

// TE_* номера сообщений (dedup: const.h protocol)
pub const TE_BEAMPOINTS: i32 = 0;
pub const TE_BEAMENTPOINT: i32 = 1;
pub const TE_GUNSHOT: i32 = 2;
pub const TE_EXPLOSION: i32 = 3;
pub const TE_TAREXPLOSION: i32 = 4;
pub const TE_SMOKE: i32 = 5;
pub const TE_TRACER: i32 = 6;
pub const TE_LIGHTNING: i32 = 7;
pub const TE_BEAMENTS: i32 = 8;
pub const TE_SPARKS: i32 = 9;
pub const TE_LAVASPLASH: i32 = 10;
pub const TE_TELEPORT: i32 = 11;
pub const TE_EXPLOSION2: i32 = 12;
pub const TE_BSPDECAL: i32 = 13;
pub const TE_IMPLOSION: i32 = 14;
pub const TE_SPRITETRAIL: i32 = 15;
pub const TE_BEAM: i32 = 16;
pub const TE_SPRITE: i32 = 17;
pub const TE_BEAMSPRITE: i32 = 18;
pub const TE_BEAMTORUS: i32 = 19;
pub const TE_BEAMDISK: i32 = 20;
pub const TE_BEAMCYLINDER: i32 = 21;
pub const TE_BEAMFOLLOW: i32 = 22;
pub const TE_GLOWSPRITE: i32 = 23;
pub const TE_BEAMRING: i32 = 24;
pub const TE_STREAK_SPLASH: i32 = 25;
pub const TE_BEAMHOSE: i32 = 26;
pub const TE_DLIGHT: i32 = 27;
pub const TE_ELIGHT: i32 = 28;
pub const TE_TEXTMESSAGE: i32 = 29;
pub const TE_LINE: i32 = 30;
pub const TE_BOX: i32 = 31;
pub const TE_KILLBEAM: i32 = 99;
pub const TE_LARGEFUNNEL: i32 = 100;
pub const TE_BLOODSTREAM: i32 = 101;
pub const TE_SHOWLINE: i32 = 102;
pub const TE_BLOOD: i32 = 103;
pub const TE_DECAL: i32 = 104;
pub const TE_FIZZ: i32 = 105;
pub const TE_MODEL: i32 = 106;
pub const TE_EXPLODEMODEL: i32 = 107;
pub const TE_BREAKMODEL: i32 = 108;
pub const TE_GUNSHOTDECAL: i32 = 109;
pub const TE_SPRITE_SPRAY: i32 = 110;
pub const TE_ARMOR_RICOCHET: i32 = 111;
pub const TE_PLAYERDECAL: i32 = 112;
pub const TE_BUBBLES: i32 = 113;
pub const TE_BUBBLETRAIL: i32 = 114;
pub const TE_BLOODSPRITE: i32 = 115;
pub const TE_WORLDDECAL: i32 = 116;
pub const TE_WORLDDECALHIGH: i32 = 117;
pub const TE_DECALHIGH: i32 = 118;
pub const TE_PROJECTILE: i32 = 119;
pub const TE_SPRAY: i32 = 120;
pub const TE_PLAYERSPRITES: i32 = 121;
pub const TE_PARTICLEBURST: i32 = 122;
pub const TE_FIREFIELD: i32 = 123;
pub const TE_PLAYERATTACHMENT: i32 = 124;
pub const TE_KILLPLAYERATTACHMENTS: i32 = 125;
pub const TE_MULTIGUNSHOT: i32 = 126;
pub const TE_USERTRACER: i32 = 127;

// particle types (dedup: particledef.h ptype_t)
pub const PT_STATIC: i32 = 0;
pub const PT_GRAV: i32 = 1;

// ===================== vec3 math (dedup) =====================

pub fn vadd(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn vsub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn vscale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn vdot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn vcross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn vlen(a: Vec3) -> f32 {
    vdot(a, a).sqrt()
}
pub fn vis_null(a: Vec3) -> bool {
    a == [0.0, 0.0, 0.0]
}
/// `VectorNormalize`: ноль остаётся нулём.
pub fn vnormalize(a: Vec3) -> Vec3 {
    let l = vlen(a);
    if l == 0.0 {
        a
    } else {
        vscale(a, 1.0 / l)
    }
}
/// `VectorNormalizeLength`: (нормированное направление, исходная длина).
pub fn vnormalize_len(a: Vec3) -> (Vec3, f32) {
    let l = vlen(a);
    if l == 0.0 {
        (a, 0.0)
    } else {
        (vscale(a, 1.0 / l), l)
    }
}
/// `VectorLerp(start, dist, end)`.
pub fn vlerp(start: Vec3, dist: f32, end: Vec3) -> Vec3 {
    [
        start[0] + dist * (end[0] - start[0]),
        start[1] + dist * (end[1] - start[1]),
        start[2] + dist * (end[2] - start[2]),
    ]
}
/// `VectorMA(a, s, b) = a + s*b`.
pub fn vma(a: Vec3, s: f32, b: Vec3) -> Vec3 {
    [a[0] + s * b[0], a[1] + s * b[1], a[2] + s * b[2]]
}
/// `bound(min, val, max)`.
pub fn bound_f(min: f32, val: f32, max: f32) -> f32 {
    val.clamp(min, max)
}
pub fn bound_i(min: i32, val: i32, max: i32) -> i32 {
    val.clamp(min, max)
}
/// `VectorAngles` (mathlib): pitch=-atan2(z,hyp), yaw=atan2(y,x), roll=0.
pub fn vec_angles(forward: Vec3) -> Vec3 {
    if forward[0] == 0.0 && forward[1] == 0.0 {
        let pitch = if forward[2] > 0.0 { -90.0 } else { 90.0 };
        return [pitch, 0.0, 0.0];
    }
    let hyp = (forward[0] * forward[0] + forward[1] * forward[1]).sqrt();
    let yaw = forward[1].atan2(forward[0]) * 180.0 / core::f32::consts::PI;
    let pitch = -forward[2].atan2(hyp) * 180.0 / core::f32::consts::PI;
    [pitch, yaw, 0.0]
}
/// `AngleVectors` (mathlib), только forward.
pub fn angle_forward(angles: Vec3) -> Vec3 {
    let p = angles[0].to_radians();
    let y = angles[1].to_radians();
    let (sp, cp) = p.sin_cos();
    let (sy, cy) = y.sin_cos();
    [cp * cy, cp * sy, -sp]
}
/// `VectorVectors`: right/up по forward (HLSDK).
pub fn vector_vectors(forward: Vec3) -> (Vec3, Vec3) {
    let bias: Vec3 = if forward[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let right = vnormalize(vcross(forward, bias));
    let up = vnormalize(vcross(right, forward));
    (right, up)
}

// ===================== RNG =====================

/// `Com_RandomLong`/`Com_RandomFloat` движка.
pub trait EntRng {
    fn rand_long(&mut self, min: i32, max: i32) -> i32;
    fn rand_float(&mut self, min: f32, max: f32) -> f32;
}

/// Детерминированный LCG (для тестов/standalone).
pub struct LcgRng {
    state: u64,
}
impl LcgRng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed.max(1),
        }
    }
    fn next_u32(&mut self) -> u32 {
        // PCG-подобный LCG (Knuth MMIX константы)
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.state >> 32) as u32
    }
    fn next_unit(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }
}
impl EntRng for LcgRng {
    fn rand_long(&mut self, min: i32, max: i32) -> i32 {
        if max <= min {
            return min;
        }
        let span = (max - min + 1) as u32;
        min + (self.next_u32() % span) as i32
    }
    fn rand_float(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_unit()
    }
}

// ===================== модели / трасса (dedup) =====================

/// `modtype_t` (dedup: com_model.h).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum ModelKind {
    Bad = -1,
    Brush = 0,
    Sprite = 1,
    Alias = 2,
    Studio = 3,
}
impl ModelKind {
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => ModelKind::Brush,
            1 => ModelKind::Sprite,
            2 => ModelKind::Alias,
            3 => ModelKind::Studio,
            _ => ModelKind::Bad,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TraceResult {
    pub fraction: f32,
    pub endpos: Vec3,
    pub ent: i32,
    /// trace.ent валиден в pmove physents.
    pub ent_valid: bool,
    /// physent solid==SOLID_BSP || movetype==MOVETYPE_PUSHSTEP.
    pub ent_solid: bool,
    /// physent.info (индекс сущности для декали).
    pub ent_info: i32,
}

/// Параметры спавна луча (dedup: beamdef.h BEAM).
#[derive(Clone, Copy, Debug, Default)]
pub struct BeamSpawn {
    pub kind: i32, // TE_* тип луча
    pub start_ent: i32,
    pub end_ent: i32,
    pub start: Vec3,
    pub end: Vec3,
    pub model_index: i32,
    pub life: f32,
    pub width: f32,
    pub amplitude: f32,
    pub brightness: f32,
    pub speed: f32,
    pub start_frame: i32,
    pub framerate: f32,
    pub rgb: Rgb,
}

// ===================== TentHost — engine/render/sound хуки =====================

/// Engine-зависимости `cl_tent.c`. Реализация — движок (модели, частицы,
/// лучи, звук, pmove-трассы, декальные текстуры); в тестах — мок.
/// Методы по умолчанию — no-op/нулевые, переопределяет владелец модуля.
pub trait TentHost {
    // --- модели/сущности/мир ---
    fn model_type(&self, _model_index: i32) -> ModelKind {
        ModelKind::Bad
    }
    fn model_frame_count(&self, _model_index: i32) -> i32 {
        0
    }
    fn model_bounds(&self, _model_index: i32) -> (Vec3, Vec3) {
        ([0.0; 3], [0.0; 3])
    }
    fn find_model_index(&self, _name: &str) -> i32 {
        0
    }
    fn load_sprite(&mut self, _name: &str) -> i32 {
        0
    }
    fn palette_color(&self, _idx: i32) -> [u8; 3] {
        [255, 255, 255]
    }
    fn max_clients(&self) -> i32 {
        1
    }
    fn entity_exists(&self, _idx: i32) -> bool {
        false
    }
    fn entity_origin(&self, _idx: i32) -> Vec3 {
        [0.0; 3]
    }
    fn entity_angles(&self, _idx: i32) -> Vec3 {
        [0.0; 3]
    }
    fn entity_modelindex(&self, _idx: i32) -> i32 {
        0
    }
    fn entity_is_player(&self, _idx: i32) -> bool {
        false
    }
    /// `pent->curstate.rendercolor` (нужен fizz-скорости).
    fn entity_rendercolor(&self, _idx: i32) -> Rgb {
        Rgb::default()
    }
    fn point_contents(&self, _pos: Vec3) -> i32 {
        CONTENTS_EMPTY
    }
    fn trace_line(&self, _a: Vec3, _b: Vec3) -> TraceResult {
        TraceResult {
            fraction: 1.0,
            ..Default::default()
        }
    }
    /// Локальный клиент + mirror-pass (для EF_REFLECTONLY у muzzleflash).
    fn local_client_mirror_only(&self) -> bool {
        false
    }
    fn add_visible_entity(&mut self, _slot: usize) -> i32 {
        0
    }
    // --- звук ---
    fn play_sound(&mut self, _pos: Vec3, _name: &str, _volume: f32, _pitch: i32, _channel: i32) {}
    fn play_tent_sound(
        &mut self,
        _slot: usize,
        _pos: Vec3,
        _name: &str,
        _volume: f32,
        _pitch: i32,
    ) {
    }
    // --- частицы (пресеты живут в particles-модуле движка) ---
    fn alloc_particle(&mut self) -> bool {
        false
    }
    fn spawn_particle(&mut self, _org: Vec3, _vel: Vec3, _color: i32, _die_extra: f32, _ptype: i32) {}
    fn draw_tracer(&mut self, _start: Vec3, _delta: Vec3, _width: f32, _color: Rgb, _alpha: i32, _start_v: f32, _end_v: f32) {}
    fn particle_explosion(&mut self, _org: Vec3) {}
    fn particle_explosion2(&mut self, _org: Vec3, _color_start: i32, _color_length: i32) {}
    fn implosion(&mut self, _end: Vec3, _radius: f32, _count: i32, _life: f32) {}
    fn blood(&mut self, _org: Vec3, _dir: Vec3, _pcolor: i32, _speed: i32, _stream: bool) {}
    fn blob_explosion(&mut self, _org: Vec3) {}
    fn entity_particles(&mut self, _ent: i32) {}
    fn flicker_particles(&mut self, _org: Vec3) {}
    fn run_particle_effect(&mut self, _org: Vec3, _dir: Vec3, _color: i32, _count: i32) {}
    fn particle_burst(&mut self, _org: Vec3, _size: i32, _color: i32, _life: f32) {}
    fn lava_splash(&mut self, _org: Vec3) {}
    fn teleport_splash(&mut self, _org: Vec3) {}
    fn rocket_trail(&mut self, _start: Vec3, _end: Vec3, _type: i32) {}
    fn lookup_color(&mut self, _r: u8, _g: u8, _b: u8) -> i16 {
        0
    }
    fn get_packed_color(&mut self, _color: i16) -> i16 {
        0
    }
    fn sparkle_tracer(&mut self, _pos: Vec3, _dir: Vec3, _vel: f32) {}
    fn streak_tracer(&mut self, _pos: Vec3, _velocity: Vec3, _color_index: i32) {}
    fn tracer_effect(&mut self, _start: Vec3, _end: Vec3) {}
    fn user_tracer_particle(&mut self, _org: Vec3, _vel: Vec3, _life: f32, _color_index: i32, _length: f32, _death_context: u8, _death_func_id: u32) {}
    fn tracer_particles(&mut self, _org: Vec3, _vel: Vec3, _life: f32) -> usize {
        usize::MAX
    }
    fn particle_line(&mut self, _start: Vec3, _end: Vec3, _rgb: Rgb, _life: f32) {}
    fn particle_box(&mut self, _mins: Vec3, _maxs: Vec3, _rgb: Rgb, _life: f32) {}
    fn show_line(&mut self, _start: Vec3, _end: Vec3) {}
    fn bullet_impact_particles(&mut self, _pos: Vec3) {}
    fn spark_shower(&mut self, _org: Vec3) {}
    fn debug_particle(&mut self, _pos: Vec3, _rgb: Rgb) {}
    fn clear_particles(&mut self) {}
    // --- лучи (beams-модуль движка) ---
    fn beam_spawn(&mut self, _b: &BeamSpawn) -> i32 {
        0
    }
    fn beam_kill(&mut self, _dead_entity: i32) {}
    fn clear_beams(&mut self) {}
    fn beam_lightning(&mut self, start: Vec3, end: Vec3, model_index: i32, life: f32, width: f32, amplitude: f32, brightness: f32, speed: f32) -> i32 {
        self.beam_spawn(&BeamSpawn {
            kind: TE_LIGHTNING,
            start,
            end,
            model_index,
            life,
            width,
            amplitude,
            brightness,
            speed,
            ..Default::default()
        })
    }
    fn beam_ents(&mut self, start_ent: i32, end_ent: i32, model_index: i32, life: f32, width: f32, amplitude: f32, brightness: f32, speed: f32, start_frame: i32, framerate: f32, rgb: Rgb) -> i32 {
        self.beam_spawn(&BeamSpawn {
            kind: TE_BEAMENTS,
            start_ent,
            end_ent,
            model_index,
            life,
            width,
            amplitude,
            brightness,
            speed,
            start_frame,
            framerate,
            rgb,
            ..Default::default()
        })
    }
    fn beam_points(&mut self, start: Vec3, end: Vec3, model_index: i32, life: f32, width: f32, amplitude: f32, brightness: f32, speed: f32, start_frame: i32, framerate: f32, rgb: Rgb) -> i32 {
        self.beam_spawn(&BeamSpawn {
            kind: TE_BEAMPOINTS,
            start,
            end,
            model_index,
            life,
            width,
            amplitude,
            brightness,
            speed,
            start_frame,
            framerate,
            rgb,
            ..Default::default()
        })
    }
    fn beam_circle_points(&mut self, type_: i32, start: Vec3, end: Vec3, model_index: i32, life: f32, width: f32, amplitude: f32, brightness: f32, speed: f32, start_frame: i32, framerate: f32, rgb: Rgb) -> i32 {
        self.beam_spawn(&BeamSpawn {
            kind: type_,
            start,
            end,
            model_index,
            life,
            width,
            amplitude,
            brightness,
            speed,
            start_frame,
            framerate,
            rgb,
            ..Default::default()
        })
    }
    fn beam_ent_point(&mut self, start_ent: i32, end: Vec3, model_index: i32, life: f32, width: f32, amplitude: f32, brightness: f32, speed: f32, start_frame: i32, framerate: f32, rgb: Rgb) -> i32 {
        self.beam_spawn(&BeamSpawn {
            kind: TE_BEAMENTPOINT,
            start_ent,
            end,
            model_index,
            life,
            width,
            amplitude,
            brightness,
            speed,
            start_frame,
            framerate,
            rgb,
            ..Default::default()
        })
    }
    fn beam_ring(&mut self, start_ent: i32, end_ent: i32, model_index: i32, life: f32, width: f32, amplitude: f32, brightness: f32, speed: f32, start_frame: i32, framerate: f32, rgb: Rgb) -> i32 {
        self.beam_spawn(&BeamSpawn {
            kind: TE_BEAMRING,
            start_ent,
            end_ent,
            model_index,
            life,
            width,
            amplitude,
            brightness,
            speed,
            start_frame,
            framerate,
            rgb,
            ..Default::default()
        })
    }
    fn beam_follow(&mut self, start_ent: i32, model_index: i32, life: f32, width: f32, rgb: Rgb, brightness: f32) -> i32 {
        self.beam_spawn(&BeamSpawn {
            kind: TE_BEAMFOLLOW,
            start_ent,
            model_index,
            life,
            width,
            brightness,
            rgb,
            ..Default::default()
        })
    }
    // --- декали ---
    fn decal_shoot(&mut self, _texture_index: i32, _entity_index: i32, _model_index: i32, _pos: Vec3, _flags: i32, _scale: f32) {}
    fn decal_remove_all(&mut self, _texture_index: i32) {}
    /// Загрузка/lookup GL-текстуры декали по глобальному id (C: `GL_LoadTexture`/`materials/...`).
    fn decal_texture(&mut self, _id: i32) -> i32 {
        0
    }
    fn decal_names(&self) -> Vec<String> {
        Vec::new()
    }
    // --- DLL-обновление тентов (`pfnTempEntUpdate`) и парсер лучевых TE ---
    /// Возвращает true, если обновление выполнил game DLL-хук хоста.
    fn temp_ent_update(&mut self, _dt: f32, _time: f32, _gravity: f32, _world: &mut TempEntWorld) -> bool {
        false
    }
    fn parse_view_beam(&mut self, _te_type: i32, _data: &[u8]) {}
    fn parse_text_message(&mut self, _data: &[u8]) {}
    // --- TriAPI (triangleapi.h, рендер) ---
    fn tri_vertex3fv(&mut self, _v: Vec3) {}
    fn tri_normal3fv(&mut self, _v: Vec3) {}
    fn tri_color4f(&mut self, _r: f32, _g: f32, _b: f32, _a: f32) {}
    fn tri_sprite_texture(&mut self, _model: i32, _frame: i32) -> i32 {
        0
    }
    fn tri_world_to_screen(&mut self, _world: Vec3) -> ([f32; 2], i32) {
        ([0.0, 0.0], 0)
    }
}

// ===================== сущности тента =====================

/// Подмножество `cl_entity_t`/`entity_state_t`, нужное тентам (dedup).
#[derive(Clone, Copy, Debug, Default)]
pub struct EntState {
    pub origin: Vec3,
    pub angles: Vec3,
    /// baseline.origin — в тентах это ВЕЛОСИТИ (см. r_efx.h).
    pub velocity: Vec3,
    /// baseline.angles — угловая скорость.
    pub angle_velocity: Vec3,
    pub modelindex: i32,
    pub rendermode: i32,
    pub renderfx: i32,
    pub rendercolor: Rgb,
    pub renderamt: i32,
    pub baseline_renderamt: i32,
    pub scale: f32,
    pub frame: i32,
    pub framerate: f32,
    pub body: i32,
    pub skin: i32,
    pub effects: u32,
}
impl EntState {
    pub fn set_renderamt_both(&mut self, amt: i32) {
        self.renderamt = amt;
        self.baseline_renderamt = amt;
    }
}

/// `TEMPENTITY` (dedup: r_efx.h). Колбэки — id (0 = нет), хозяин — DLL/клиент.
#[derive(Clone, Copy, Debug, Default)]
pub struct TempEnt {
    pub flags: u32,
    pub die: f32,
    pub frame_max: f32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub fade_speed: f32,
    pub bounce_factor: f32,
    pub hit_sound: i32,
    pub hit_callback_id: u32,
    pub callback_id: u32,
    pub priority: i32,
    pub client_index: i16,
    pub tent_offset: Vec3,
    pub entity: EntState,
}

/// `dlight_t` (dedup: dlight.h).
#[derive(Clone, Copy, Debug, Default)]
pub struct Dlight {
    pub key: i32,
    pub origin: Vec3,
    pub radius: f32,
    pub color: Rgb,
    pub die: f32,
    pub decay: f32,
    pub minlight: f32,
    pub pitch: f32,
    pub flags: i32,
}
impl Dlight {
    pub fn reset(&mut self, key: i32) {
        *self = Dlight {
            key,
            ..Default::default()
        };
    }
}

/// `lightstyle_t` (dedup: lightstyle.h).
#[derive(Clone, Debug, Default)]
pub struct LightStyle {
    pub pattern: String,
    pub map: Vec<f32>,
    pub length: usize,
    pub value: f32,
    pub interp: bool,
    pub time: f32,
}

// ===================== чистые хелперы эффектов =====================

/// Параметры muzzleflash из `type`: (индекс 0..3, масштаб).
/// C: `index=bound(0,type%5,3); scale=(type/10)*0.1; if(scale==0)scale=0.5`.
pub fn muzzleflash_params(type_: i32) -> (usize, f32) {
    let index = bound_i(0, type_ % 5, (MAX_MUZZLEFLASH - 1) as i32) as usize;
    let mut scale = (type_ / 10) as f32 * 0.1;
    if scale == 0.0 {
        scale = 0.5;
    }
    (index, scale)
}

/// `CL_BreakModel`: count==0 → по поверхности бокса; сверху лимит 100.
pub fn breakmodel_count(size: Vec3, count_in: i32) -> i32 {
    let mut count = count_in;
    if count == 0 {
        count = ((size[0] * size[1] + size[1] * size[2] + size[2] * size[0])
            / (3.0 * SHARD_VOLUME * SHARD_VOLUME)) as i32;
    }
    if count > 100 {
        count = 100;
    }
    count
}

/// Время смерти пузыря: `now + (height-(oz-minsz))/zspeed - 0.1` (CL_Bubbles).
pub fn bubble_die_time(now: f32, height: f32, origin_z: f32, mins_z: f32, zspeed: f32) -> f32 {
    now + ((height - (origin_z - mins_z)) / zspeed) - 0.1
}

/// Время смерти пузыря в трейле (CL_BubbleTrail).
pub fn bubbletrail_die_time(now: f32, water_z: f32, origin_z: f32, start_z: f32, zspeed: f32) -> f32 {
    now + ((water_z - (origin_z - start_z)) / zspeed) - 0.1
}

/// Позиция спрайта в `CL_Sprite_Trail`: i==0 → start, иначе линейно.
pub fn sprite_trail_position(start: Vec3, end: Vec3, i: i32, count: i32) -> Vec3 {
    if i == 0 || count <= 1 {
        return start;
    }
    let delta = vsub(end, start);
    vma(start, i as f32 / (count - 1) as f32, delta)
}

/// Круговое гауссово распределение для `CL_MultiGunshot` (rejection z<=1).
pub fn gaussian_spread(rng: &mut dyn EntRng) -> (f32, f32) {
    loop {
        let x = rng.rand_float(-0.5, 0.5) + rng.rand_float(-0.5, 0.5);
        let y = rng.rand_float(-0.5, 0.5) + rng.rand_float(-0.5, 0.5);
        let z = x * x + y * y;
        if z <= 1.0 {
            return (x, y);
        }
    }
}

/// Скорость упаковки цвета fizz: `(r<<8|g)`, знак из b; 0 → 100 (CL_FizzEffect).
pub fn fizz_speed(color: Rgb) -> f32 {
    let mut speed = (((color.r as i32) << 8) | color.g as i32) as f32;
    if color.b != 0 {
        speed = -speed;
    }
    if speed == 0.0 {
        speed = 100.0;
    }
    speed
}

/// Звук отскока: (префикс, max-вариант, is_shellcasing). None — тишина.
pub fn bounce_sound(hit_sound: i32) -> Option<(&'static str, i32, bool)> {
    match hit_sound {
        BOUNCE_GLASS => Some(("debris/glass", 4, false)),
        BOUNCE_METAL => Some(("debris/metal", 6, false)),
        BOUNCE_FLESH => Some(("debris/flesh", 7, false)),
        BOUNCE_WOOD => Some(("debris/wood", 4, false)),
        BOUNCE_SHRAP => Some(("weapons/ric", 5, false)),
        BOUNCE_SHOTSHELL => Some(("weapons/sshell", 3, true)),
        BOUNCE_SHELL => Some(("player/pl_shell", 3, true)),
        BOUNCE_CONCRETE => Some(("debris/concrete", 3, false)),
        _ => None,
    }
}

/// Интерполяция lightstyle: false при length<=1 или скачке > порога.
pub fn lightstyle_interp(map: &[f32]) -> bool {
    if map.len() <= 1 {
        return false;
    }
    for k in 0..(map.len() - 1) {
        let v1 = map[k % map.len()];
        let v2 = map[(k + 1) % map.len()];
        if (v1 - v2).abs() > STYLE_LERPING_THRESHOLD {
            return false;
        }
    }
    true
}

/// Falloff фонаря (CL_UpdateFlashlight): квадрат после нормировки.
pub fn flashlight_falloff(fraction: f32) -> f32 {
    let falloff = fraction * FLASHLIGHT_DISTANCE;
    let mut f = if falloff < 250.0 {
        1.0
    } else {
        250.0 / falloff
    };
    f *= f;
    let _ = &mut f;
    f
}
pub fn flashlight_color_byte(falloff: f32) -> u8 {
    bound_f(0.0, 255.0 * falloff, 255.0) as u8
}

/// Выбор слота dlight/elight (CL_AllocDlight): точный ключ → мёртвый без
/// ключа → слот 0.
pub fn alloc_light_index(lights: &[Dlight], key: i32, time: f32) -> usize {
    if key != 0 {
        for (i, dl) in lights.iter().enumerate() {
            if dl.key == key {
                return i;
            }
        }
    }
    for (i, dl) in lights.iter().enumerate() {
        if dl.die < time && dl.key == 0 {
            return i;
        }
    }
    0
}

/// Затухание одного дилайта за dt: radius -= dt*decay, кламп в 0.
pub fn decay_radius(radius: f32, decay: f32, dt: f32) -> f32 {
    let r = radius - dt * decay;
    if r < 0.0 {
        0.0
    } else {
        r
    }
}

/// Параметры двух вспышек взрыва (CL_Explosion, без NOPARTICLES/NOSOUND).
pub fn explosion_lights(pos: Vec3, now: f32) -> [Dlight; 2] {
    [
        Dlight {
            origin: pos,
            radius: 200.0,
            color: Rgb::new(250, 250, 150),
            die: now + 0.25,
            decay: 800.0,
            ..Default::default()
        },
        Dlight {
            origin: pos,
            radius: 150.0,
            color: Rgb::new(255, 190, 40),
            die: now + 1.0,
            decay: 200.0,
            ..Default::default()
        },
    ]
}

/// Слот тест-лайтов (CL_TestLights): (origin, color).
pub fn test_light_params(i: i32, vieworg: Vec3, forward: Vec3, right: Vec3) -> (Vec3, Rgb) {
    let r = 64.0 * ((i % 4) as f32 - 1.5);
    let f = 64.0 * (i / 4) as f32 + 128.0;
    let origin = [
        vieworg[0] + forward[0] * f + right[0] * r,
        vieworg[1] + forward[1] * f + right[1] * r,
        vieworg[2] + forward[2] * f + right[2] * r,
    ];
    let v = (i % 6) + 1;
    let color = Rgb::new(
        (((v & 1) >> 0) * 255) as u8,
        (((v & 2) >> 1) * 255) as u8,
        (((v & 4) >> 2) * 255) as u8,
    );
    (origin, color)
}

/// Поиск декали по имени (CL_DecalIndexFromName): скан host.draw_decals[i+1],
/// регистронезависимо; 0 — не найдено.
pub fn decal_index_from_name(names: &[String], name: &str) -> i32 {
    if name.is_empty() {
        return 0;
    }
    let mut i = 0usize;
    while i + 1 < MAX_DECALS - 1 {
        match names.get(i + 1) {
            Some(n) if !n.is_empty() => {
                if n.eq_ignore_ascii_case(name) {
                    return (i + 1) as i32;
                }
            }
            _ => break,
        }
        i += 1;
    }
    0
}

// ===================== мир тентов =====================

pub struct TempEntWorld {
    /// Пул (`cl_tempents`), пустой до `init_tempents`.
    pub tents: Vec<TempEnt>,
    /// Свободные индексы (стек; C — связный список cl_free_tents).
    pub free: Vec<usize>,
    /// Активные индексы, голова списка = начало (как в C).
    pub active: Vec<usize>,
    pub muzzleflash: [i32; MAX_MUZZLEFLASH],
    /// `cl.time`.
    pub time: f32,
    pub dlights: Vec<Dlight>,
    pub elights: Vec<Dlight>,
    pub lightstyles: Vec<LightStyle>,
    /// Цепочка efrags: next[i], -1 конец; голова free-списка.
    pub efrag_next: Vec<i32>,
    pub efrag_free_head: i32,
    pub decal_index_cache: Vec<i32>,
    pub chrome_sprite: i32,
}
impl Default for TempEntWorld {
    fn default() -> Self {
        Self {
            tents: Vec::new(),
            free: Vec::new(),
            active: Vec::new(),
            muzzleflash: [0; MAX_MUZZLEFLASH],
            time: 0.0,
            dlights: vec![Dlight::default(); MAX_DLIGHTS],
            elights: vec![Dlight::default(); MAX_ELIGHTS],
            lightstyles: vec![LightStyle::default(); MAX_LIGHTSTYLES],
            efrag_next: Vec::new(),
            efrag_free_head: -1,
            decal_index_cache: vec![0; MAX_DECALS],
            chrome_sprite: 0,
        }
    }
}

impl TempEntWorld {
    pub fn new() -> Self {
        Self::default()
    }

    // ---- CL_InitTempEnts / Clear / Free ----
    /// `CL_InitTempEnts`: пул из `max_tents`, все свободны.
    pub fn init_tempents(&mut self, max_tents: usize) {
        self.tents = vec![TempEnt::default(); max_tents];
        self.clear_tempents();
    }
    /// `CL_ClearTempEnts`: свободный список = весь пул, активных нет.
    pub fn clear_tempents(&mut self) {
        if self.tents.is_empty() {
            return;
        }
        self.free = (0..self.tents.len()).rev().collect();
        self.active.clear();
    }
    /// `CL_FreeTempEnts`: пул освобождается.
    pub fn free_tempents(&mut self) {
        self.tents.clear();
        self.free.clear();
        self.active.clear();
    }
    /// `CL_RegisterMuzzleFlashes`.
    pub fn register_muzzle_flashes(&mut self, host: &mut dyn TentHost) {
        self.muzzleflash[0] = host.find_model_index("sprites/muzzleflash1.spr");
        self.muzzleflash[1] = host.find_model_index("sprites/muzzleflash2.spr");
        self.muzzleflash[2] = host.find_model_index("sprites/muzzleflash3.spr");
        self.muzzleflash[3] = host.find_model_index("sprites/muzzleflash.spr");
        self.chrome_sprite = host.load_sprite("sprites/shellchrome.spr");
    }

    // ---- CL_PrepareTEnt ----
    /// Дефолты тента. `has_model=false` → FTENT_NOMODEL.
    pub fn prepare_tent(&mut self, idx: usize, model_index: i32, frame_count: i32, has_model: bool) {
        let time = self.time;
        let t = &mut self.tents[idx];
        *t = TempEnt::default();
        if !has_model {
            t.flags |= FTENT_NOMODEL;
        }
        t.die = time + 0.75;
        let e = &mut t.entity;
        e.modelindex = if has_model { model_index } else { 0 };
        e.rendermode = K_RENDER_NORMAL;
        e.renderfx = K_RENDER_FX_NONE;
        e.rendercolor = Rgb::new(255, 255, 255);
        t.frame_max = (frame_count - 1).max(0) as f32;
        e.renderamt = 255;
        e.baseline_renderamt = 255;
        e.body = 0;
        e.skin = 0;
        t.fade_speed = 0.5;
        t.hit_sound = 0;
        t.client_index = 0;
        t.bounce_factor = 1.0;
        e.scale = 1.0;
    }

    // ---- CL_FreeLowPriorityTempEnt + аллокаторы ----
    /// Освобождает первый (по active-списку) low-priority тент.
    pub fn free_low_priority_temp_ent(&mut self) -> bool {
        for pos in 0..self.active.len() {
            let idx = self.active[pos];
            if self.tents[idx].priority == TENTPRIORITY_LOW {
                self.active.remove(pos);
                self.free.push(idx);
                return true;
            }
        }
        false
    }

    fn alloc_internal(
        &mut self,
        host: &dyn TentHost,
        org: Option<Vec3>,
        model_index: i32,
        has_model: bool,
        priority: i32,
    ) -> Option<usize> {
        let idx = self.free.pop()?;
        let fc = if has_model {
            host.model_frame_count(model_index)
        } else {
            0
        };
        self.prepare_tent(idx, model_index, fc, has_model);
        let t = &mut self.tents[idx];
        t.priority = priority;
        if let Some(o) = org {
            t.entity.origin = o;
        }
        self.active.insert(0, idx);
        Some(idx)
    }
    /// `CL_TempEntAlloc` (low priority).
    pub fn temp_ent_alloc(&mut self, host: &dyn TentHost, org: Vec3, model_index: i32) -> Option<usize> {
        if self.free.is_empty() {
            return None;
        }
        self.alloc_internal(host, Some(org), model_index, true, TENTPRIORITY_LOW)
    }
    /// `CL_TempEntAllocHigh`: при нехватке вытесняет low-priority.
    pub fn temp_ent_alloc_high(&mut self, host: &dyn TentHost, org: Vec3, model_index: i32) -> Option<usize> {
        if self.free.is_empty() {
            self.free_low_priority_temp_ent();
        }
        if self.free.is_empty() {
            return None;
        }
        self.alloc_internal(host, Some(org), model_index, true, TENTPRIORITY_HIGH)
    }
    /// `CL_TempEntAllocNoModel`.
    pub fn temp_ent_alloc_no_model(&mut self, host: &dyn TentHost, org: Vec3) -> Option<usize> {
        if self.free.is_empty() {
            return None;
        }
        self.alloc_internal(host, Some(org), 0, false, TENTPRIORITY_LOW)
    }
    /// `CL_TempEntAllocCustom` (callback_id вместо fn-указателя).
    pub fn temp_ent_alloc_custom(
        &mut self,
        host: &dyn TentHost,
        org: Vec3,
        model_index: i32,
        high: bool,
        callback_id: u32,
    ) -> Option<usize> {
        let idx = if high {
            self.temp_ent_alloc_high(host, org, model_index)
        } else {
            self.temp_ent_alloc(host, org, model_index)
        }?;
        if callback_id != 0 {
            self.tents[idx].flags |= FTENT_CLIENTCUSTOM;
            self.tents[idx].callback_id = callback_id;
        }
        Some(idx)
    }

    /// `CL_TEntAddEntity`: счётчик + visible-хук рендера.
    pub fn t_ent_add_entity(&mut self, host: &mut dyn TentHost, idx: usize) -> i32 {
        host.add_visible_entity(idx)
    }

    /// `CL_TEntPlaySound` — звук столкновения тента (порядок RNG как в C).
    pub fn t_ent_play_sound(&mut self, host: &mut dyn TentHost, rng: &mut dyn EntRng, idx: usize, damp: f32) {
        let (hit_sound, zabs, origin) = {
            let t = &self.tents[idx];
            (
                t.hit_sound,
                t.entity.velocity[2].abs(),
                t.entity.origin,
            )
        };
        let (prefix, max_var, is_shell) = match bounce_sound(hit_sound) {
            Some(v) => v,
            None => return,
        };
        let variant = rng.rand_long(1, max_var);
        let name = format!("{prefix}{variant}.wav");
        let zvel = zabs as i32;
        if is_shell {
            if zvel < 200 && rng.rand_long(0, 3) != 0 {
                return;
            }
        } else if rng.rand_long(0, 5) != 0 {
            return;
        }
        if damp > 0.0 {
            let mut fvol = 1.0f32;
            if is_shell {
                fvol *= ((zvel as f32) / 350.0).min(1.0);
            } else {
                fvol *= ((zvel as f32) / 450.0).min(1.0);
            }
            let pitch = if rng.rand_long(0, 3) == 0 && !is_shell {
                rng.rand_long(95, 105)
            } else {
                PITCH_NORM
            };
            host.play_tent_sound(idx, origin, &name, fvol, pitch);
        }
    }

    /// `CL_AddTempEnts`: делегирует DLL-хуку; фолбэк — базовый шаг+свип.
    pub fn add_temp_ents(&mut self, host: &mut dyn TentHost, dt: f32, gravity: f32) {
        if host.temp_ent_update(dt, self.time, gravity, self) {
            return;
        }
        self.step_tents_basic(dt, gravity);
    }
    /// Базовая интеграция (НЕ DLL `pfnTempEntUpdate`): скорость+гравитация,
    /// угловая скорость при ROTATE, свип мёртвых (die<time) в free.
    /// Sinewave/SPRANIMATE/FADEOUT/collisions — у DLL, здесь нет (NEEDS).
    pub fn step_tents_basic(&mut self, dt: f32, gravity: f32) {
        let time = self.time;
        let mut i = 0usize;
        while i < self.active.len() {
            let idx = self.active[i];
            let dead = self.tents[idx].die < time;
            if dead {
                self.active.remove(i);
                self.free.push(idx);
                continue;
            }
            let t = &mut self.tents[idx];
            if t.flags & FTENT_GRAVITY != 0 {
                t.entity.velocity[2] -= gravity * dt;
            }
            t.entity.origin = vma(t.entity.origin, dt, t.entity.velocity);
            if t.flags & FTENT_ROTATE != 0 {
                t.entity.angles = vadd(t.entity.angles, vscale(t.entity.angle_velocity, dt));
            }
            i += 1;
        }
    }
    pub fn active_count(&self) -> usize {
        self.active.len()
    }
    pub fn tent(&self, idx: usize) -> &TempEnt {
        &self.tents[idx]
    }
    pub fn tent_mut(&mut self, idx: usize) -> &mut TempEnt {
        &mut self.tents[idx]
    }

    // ---- CL_FizzEffect ----
    pub fn fizz_effect(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, ent: i32, model_index: i32, density: i32) {
        if !host.entity_exists(ent) || host.model_type(model_index) == ModelKind::Bad {
            return;
        }
        let pent_model = host.entity_modelindex(ent);
        if pent_model <= 0 {
            return;
        }
        let count = density + 1;
        let _density2 = count * 3 + 6; // C вычисляет и не использует
        let (mins, maxs) = host.model_bounds(pent_model);
        let max_height = maxs[2] - mins[2];
        let width = (maxs[0] - mins[0]) as i32;
        let depth = (maxs[1] - mins[1]) as i32;
        let speed = fizz_speed(host.entity_rendercolor(ent));
        let yaw = host.entity_angles(ent)[1];
        let (xspeed, yspeed) = if yaw != 0.0 {
            let a = yaw * core::f32::consts::PI / 180.0;
            (a.cos() * speed, a.sin() * speed)
        } else {
            (0.0, 0.0)
        };
        let frame_count = host.model_frame_count(model_index);
        for _ in 0..count {
            let origin = [
                mins[0] + rng.rand_long(0, (width - 1).max(0)) as f32,
                mins[1] + rng.rand_long(0, (depth - 1).max(0)) as f32,
                mins[2],
            ];
            let idx = match self.temp_ent_alloc(host, origin, model_index) {
                Some(v) => v,
                None => return,
            };
            let zspeed = rng.rand_long(80, 140) as f32;
            let t = &mut self.tents[idx];
            t.flags |= FTENT_SINEWAVE;
            t.x = origin[0];
            t.y = origin[1];
            t.entity.velocity = [xspeed, yspeed, zspeed];
            t.die = self.time + (max_height / zspeed) - 0.1;
            t.entity.frame = rng.rand_long(0, frame_count - 1);
            t.entity.scale = 1.0 / rng.rand_float(2.0, 5.0);
            t.entity.rendermode = K_RENDER_TRANS_ALPHA;
            t.entity.set_renderamt_both(255);
        }
    }

    // ---- CL_Bubbles / CL_BubbleTrail ----
    pub fn bubbles(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, mins: Vec3, maxs: Vec3, height: f32, model_index: i32, count: i32, speed: f32) {
        if host.model_type(model_index) == ModelKind::Bad {
            return;
        }
        let frame_count = host.model_frame_count(model_index);
        for _ in 0..count {
            let origin = [
                rng.rand_long(mins[0] as i32, maxs[0] as i32) as f32,
                rng.rand_long(mins[1] as i32, maxs[1] as i32) as f32,
                rng.rand_long(mins[2] as i32, maxs[2] as i32) as f32,
            ];
            let idx = match self.temp_ent_alloc(host, origin, model_index) {
                Some(v) => v,
                None => return,
            };
            let angle = rng.rand_float(-core::f32::consts::PI, core::f32::consts::PI);
            let zspeed = rng.rand_long(80, 140) as f32;
            let t = &mut self.tents[idx];
            t.flags |= FTENT_SINEWAVE;
            t.x = origin[0];
            t.y = origin[1];
            t.entity.velocity = [speed * angle.cos(), speed * angle.sin(), zspeed];
            t.die = bubble_die_time(self.time, height, origin[2], mins[2], zspeed);
            t.entity.frame = rng.rand_long(0, frame_count - 1);
            t.entity.scale = 1.0 / rng.rand_float(4.0, 16.0);
            t.entity.rendermode = K_RENDER_TRANS_ALPHA;
            t.entity.set_renderamt_both(192);
        }
    }
    pub fn bubble_trail(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, start: Vec3, end: Vec3, water_z: f32, model_index: i32, count: i32, speed: f32) {
        if host.model_type(model_index) == ModelKind::Bad {
            return;
        }
        let frame_count = host.model_frame_count(model_index);
        for _ in 0..count {
            let dist = rng.rand_float(0.0, 1.0);
            let origin = vlerp(start, dist, end);
            let idx = match self.temp_ent_alloc(host, origin, model_index) {
                Some(v) => v,
                None => return,
            };
            let angle = rng.rand_float(-core::f32::consts::PI, core::f32::consts::PI);
            let zspeed = rng.rand_long(80, 140) as f32;
            let t = &mut self.tents[idx];
            t.flags |= FTENT_SINEWAVE;
            t.x = origin[0];
            t.y = origin[1];
            t.entity.velocity = [speed * angle.cos(), speed * angle.sin(), zspeed];
            t.die = bubbletrail_die_time(self.time, water_z, origin[2], start[2], zspeed);
            t.entity.frame = rng.rand_long(0, frame_count - 1);
            t.entity.scale = 1.0 / rng.rand_float(4.0, 8.0);
            t.entity.rendermode = K_RENDER_TRANS_ALPHA;
            t.entity.set_renderamt_both(192);
        }
    }

    // ---- CL_AttachTentToPlayer / CL_KillAttachedTents ----
    pub fn attach_tent_to_player(&mut self, host: &dyn TentHost, client: i32, model_index: i32, zoffset: f32, life: f32) -> bool {
        if client <= 0 || client > host.max_clients() {
            return false;
        }
        if !host.entity_exists(client) {
            return false;
        }
        if host.model_type(model_index) == ModelKind::Bad {
            return false;
        }
        let mut position = host.entity_origin(client);
        position[2] += zoffset;
        let idx = match self.temp_ent_alloc_high(host, position, model_index) {
            Some(v) => v,
            None => return false,
        };
        let is_sprite = host.model_type(self.tents[idx].entity.modelindex) == ModelKind::Sprite;
        let t = &mut self.tents[idx];
        t.entity.rendermode = K_RENDER_NORMAL;
        t.entity.set_renderamt_both(192);
        t.entity.renderfx = K_RENDER_FX_NO_DISSIPATION;
        t.client_index = client as i16;
        t.tent_offset = [0.0, 0.0, zoffset];
        t.die = self.time + life;
        t.flags |= FTENT_PLYRATTACHMENT | FTENT_PERSIST;
        if is_sprite {
            t.flags |= FTENT_SPRANIMATE | FTENT_SPRANIMATELOOP;
            t.entity.framerate = 10.0;
        } else {
            t.frame_max = 0.0;
        }
        t.entity.frame = 0;
        true
    }
    /// Возвращает число помеченных на смерть (C — void).
    pub fn kill_attached_tents(&mut self, host: &dyn TentHost, client: i32) -> i32 {
        if client <= 0 || client > host.max_clients() {
            return 0;
        }
        let mut killed = 0;
        for t in self.tents.iter_mut() {
            if t.flags & FTENT_PLYRATTACHMENT != 0 && t.client_index == client as i16 {
                t.die = self.time;
                killed += 1;
            }
        }
        killed
    }

    // ---- CL_RicochetSprite / RocketFlare / MuzzleFlash ----
    pub fn ricochet_sprite(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, model_index: i32, duration: f32, scale: f32) -> Option<usize> {
        let idx = self.temp_ent_alloc(host, pos, model_index)?;
        let t = &mut self.tents[idx];
        t.entity.rendermode = K_RENDER_GLOW;
        t.entity.set_renderamt_both(200);
        t.entity.renderfx = K_RENDER_FX_NO_DISSIPATION;
        t.entity.scale = scale;
        t.die = self.time + duration;
        t.flags = FTENT_FADEOUT;
        t.fade_speed = 8.0;
        t.entity.frame = 0;
        t.entity.angles[2] = (45 * rng.rand_long(0, 7)) as f32;
        Some(idx)
    }
    pub fn rocket_flare(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, pos: Vec3) -> Option<usize> {
        let model_index = host.find_model_index("sprites/animglow01.spr");
        if model_index <= 0 {
            return None;
        }
        let frame_count = host.model_frame_count(model_index);
        let idx = self.temp_ent_alloc(host, pos, model_index)?;
        let t = &mut self.tents[idx];
        t.frame_max = (frame_count - 1) as f32;
        t.entity.rendermode = K_RENDER_GLOW;
        t.entity.renderfx = K_RENDER_FX_NO_DISSIPATION;
        t.entity.renderamt = 200;
        t.entity.framerate = 1.0;
        t.entity.frame = rng.rand_long(0, frame_count - 1);
        t.entity.scale = 1.0;
        t.die = self.time + 0.01;
        t.flags |= FTENT_SPRANIMATE;
        Some(idx)
    }
    pub fn muzzle_flash(&mut self, host: &mut dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, type_: i32) -> Option<usize> {
        let (index, scale) = muzzleflash_params(type_);
        let model_index = self.muzzleflash[index];
        if model_index == 0 {
            return None;
        }
        let frame_count = host.model_frame_count(model_index);
        let idx = self.temp_ent_alloc_high(host, pos, model_index)?;
        {
            let t = &mut self.tents[idx];
            t.entity.rendermode = K_RENDER_TRANS_ADD;
            t.entity.renderamt = 255;
            t.entity.framerate = 10.0;
            t.entity.renderfx = 0;
            t.die = self.time + 0.01;
            t.entity.frame = rng.rand_long(0, frame_count - 1);
            t.flags |= FTENT_SPRANIMATE | FTENT_SPRANIMATELOOP;
            t.frame_max = (frame_count - 1) as f32;
            if index == 0 {
                t.entity.scale = scale * rng.rand_float(0.5, 0.6);
                t.entity.angles[2] = (90 * rng.rand_long(0, 3)) as f32;
            } else {
                t.entity.scale = scale;
                t.entity.angles[2] = rng.rand_long(0, 359) as f32;
            }
            if host.local_client_mirror_only() {
                t.entity.effects |= EF_REFLECTONLY;
            }
        }
        self.t_ent_add_entity(host, idx);
        Some(idx)
    }

    // ---- CL_BloodSprite ----
    pub fn blood_sprite(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, org: Vec3, color_index_in: i32, model_index: i32, model_index2: i32, size: f32) {
        if host.model_type(model_index) == ModelKind::Bad {
            return;
        }
        let idx = match self.temp_ent_alloc_high(host, org, model_index) {
            Some(v) => v,
            None => return,
        };
        let color_index = bound_i(0, color_index_in, 256);
        let pal = host.palette_color(color_index);
        let pcolor = Rgb::new(pal[0], pal[1], pal[2]);
        let drips = size as i32 + rng.rand_long(1, 16);
        let frame_count = host.model_frame_count(model_index);
        {
            let t = &mut self.tents[idx];
            t.entity.rendermode = K_RENDER_TRANS_TEXTURE;
            t.entity.renderfx = K_RENDER_FX_CLAMP_MIN_SCALE;
            t.entity.scale = rng.rand_float(size / 25.0, size / 35.0);
            t.flags = FTENT_SPRANIMATE;
            t.entity.rendercolor = pcolor;
            t.entity.framerate = (frame_count * 4) as f32;
            t.die = self.time + (frame_count as f32 / t.entity.framerate);
            t.entity.angles[2] = rng.rand_long(0, 360) as f32;
            t.bounce_factor = 0.0;
        }
        let frame_count2 = host.model_frame_count(model_index2);
        for _ in 0..drips {
            let d = match self.temp_ent_alloc(host, org, model_index2) {
                Some(v) => v,
                None => return,
            };
            let t = &mut self.tents[d];
            t.flags = FTENT_COLLIDEWORLD | FTENT_SLOWGRAVITY | FTENT_ROTATE;
            t.entity.rendermode = K_RENDER_TRANS_TEXTURE;
            t.entity.renderfx = K_RENDER_FX_CLAMP_MIN_SCALE;
            t.entity.scale = rng.rand_float(size / 25.0, size / 15.0);
            t.entity.rendercolor = pcolor;
            t.entity.frame = rng.rand_long(0, frame_count2 - 1);
            t.die = self.time + rng.rand_float(1.0, 2.0);
            t.entity.velocity = [
                rng.rand_float(-96.0, 95.0),
                rng.rand_float(-96.0, 95.0),
                rng.rand_float(-32.0, 95.0),
            ];
            t.entity.angle_velocity = [
                rng.rand_float(-256.0, -255.0),
                rng.rand_float(-256.0, -255.0),
                rng.rand_float(-256.0, -255.0),
            ];
            t.entity.angles[2] = rng.rand_long(0, 360) as f32;
            t.bounce_factor = 0.0;
        }
    }

    // ---- CL_BreakModel ----
    pub fn break_model(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, size: Vec3, direction: Vec3, random_in: f32, life: f32, count_in: i32, model_index: i32, flags: i32) {
        if model_index == 0 || host.model_type(model_index) == ModelKind::Bad {
            return;
        }
        let type_ = flags & BREAK_TYPEMASK;
        let frame_count = host.model_frame_count(model_index);
        let count = breakmodel_count(size, count_in);
        let mut random = random_in;
        if vis_null(direction) {
            random *= 10.0;
        }
        let kind = host.model_type(model_index);
        for _ in 0..count {
            let mut dir = direction;
            if vis_null(direction) {
                dir = vnormalize([
                    rng.rand_float(-1.0, 1.0),
                    rng.rand_float(-1.0, 1.0),
                    rng.rand_float(-1.0, 1.0),
                ]);
            }
            let mut numtries = 0;
            let mut spot: Vec3;
            loop {
                spot = [
                    pos[0] + rng.rand_float(-0.5, 0.5) * size[0],
                    pos[1] + rng.rand_float(-0.5, 0.5) * size[1],
                    pos[2] + rng.rand_float(-0.5, 0.5) * size[2],
                ];
                if host.point_contents(spot) != CONTENTS_SOLID {
                    break;
                }
                numtries += 1;
                if numtries >= 32 {
                    break;
                }
            }
            if numtries >= 32 && host.point_contents(spot) == CONTENTS_SOLID {
                continue;
            }
            let idx = match self.temp_ent_alloc(host, spot, model_index) {
                Some(v) => v,
                None => return,
            };
            let t = &mut self.tents[idx];
            t.hit_sound = type_;
            if kind == ModelKind::Sprite {
                t.entity.frame = rng.rand_long(0, frame_count - 1);
            } else if kind == ModelKind::Studio {
                t.entity.body = rng.rand_long(0, frame_count - 1);
            }
            t.flags |= FTENT_COLLIDEWORLD | FTENT_FADEOUT | FTENT_SLOWGRAVITY;
            if rng.rand_long(0, 255) < 200 {
                t.flags |= FTENT_ROTATE;
                t.entity.angle_velocity = [
                    rng.rand_float(-256.0, 255.0),
                    rng.rand_float(-256.0, 255.0),
                    rng.rand_float(-256.0, 255.0),
                ];
            }
            if rng.rand_long(0, 255) < 100 && (flags & BREAK_SMOKE) != 0 {
                t.flags |= FTENT_SMOKETRAIL;
            }
            if type_ == BREAK_GLASS || (flags & BREAK_TRANS) != 0 {
                t.entity.rendermode = K_RENDER_TRANS_TEXTURE;
                t.entity.set_renderamt_both(128);
            } else {
                t.entity.rendermode = K_RENDER_NORMAL;
                t.entity.set_renderamt_both(255);
            }
            t.entity.velocity = [
                dir[0] + rng.rand_float(-random, random),
                dir[1] + rng.rand_float(-random, random),
                dir[2] + rng.rand_float(0.0, random),
            ];
            t.die = self.time + life + rng.rand_float(0.0, 1.0);
        }
    }

    // ---- CL_TempModel / DefaultSprite / TempSprite ----
    pub fn temp_model(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, dir: Vec3, angles: Vec3, life: f32, model_index: i32, soundtype: i32) -> Option<usize> {
        let idx = self.temp_ent_alloc(host, pos, model_index)?;
        let t = &mut self.tents[idx];
        match soundtype {
            TE_BOUNCE_SHELL => t.hit_sound = BOUNCE_SHELL,
            TE_BOUNCE_SHOTSHELL => t.hit_sound = BOUNCE_SHOTSHELL,
            _ => {}
        }
        t.entity.origin = pos;
        t.entity.angles = angles;
        t.entity.velocity = dir;
        t.entity.body = 0;
        t.flags = FTENT_COLLIDEWORLD | FTENT_GRAVITY | FTENT_ROTATE;
        t.entity.angle_velocity = [
            rng.rand_float(-255.0, 255.0),
            rng.rand_float(-255.0, 255.0),
            rng.rand_float(-255.0, 255.0),
        ];
        t.entity.rendermode = K_RENDER_NORMAL;
        t.entity.baseline_renderamt = 255;
        t.die = self.time + life;
        Some(idx)
    }
    pub fn default_sprite(&mut self, host: &dyn TentHost, pos: Vec3, sprite_index: i32, framerate_in: f32) -> Option<usize> {
        if sprite_index == 0 || host.model_type(sprite_index) != ModelKind::Sprite {
            return None;
        }
        let frame_count = host.model_frame_count(sprite_index);
        let idx = self.temp_ent_alloc(host, pos, sprite_index)?;
        let framerate = if framerate_in == 0.0 { 10.0 } else { framerate_in };
        let t = &mut self.tents[idx];
        t.frame_max = (frame_count - 1) as f32;
        t.entity.scale = 1.0;
        t.flags |= FTENT_SPRANIMATE;
        t.entity.framerate = framerate;
        t.die = self.time + (frame_count as f32 / framerate);
        t.entity.frame = 0;
        Some(idx)
    }
    pub fn temp_sprite(&mut self, host: &dyn TentHost, pos: Vec3, dir: Vec3, scale: f32, model_index: i32, rendermode: i32, renderfx: i32, a: f32, life: f32, flags: u32) -> Option<usize> {
        if model_index == 0 || host.model_type(model_index) == ModelKind::Bad {
            return None;
        }
        let frame_count = host.model_frame_count(model_index);
        let idx = self.temp_ent_alloc(host, pos, model_index)?;
        let t = &mut self.tents[idx];
        t.frame_max = (frame_count - 1) as f32;
        t.entity.framerate = 10.0;
        t.entity.rendermode = rendermode;
        t.entity.renderfx = renderfx;
        t.entity.scale = scale;
        t.entity.set_renderamt_both((a * 255.0) as i32);
        t.flags |= flags;
        t.entity.origin = pos;
        t.entity.velocity = dir;
        t.die = if life != 0.0 {
            self.time + life
        } else {
            self.time + (frame_count as f32 * 0.1) + 1.0
        };
        t.entity.frame = 0;
        Some(idx)
    }

    // ---- CL_Sprite_Explode / Smoke / WallPuff ----
    pub fn sprite_explode(&mut self, rng: &mut dyn EntRng, idx: usize, scale: f32, flags: i32) {
        let t = &mut self.tents[idx];
        if (flags & TE_EXPLFLAG_NOADDITIVE) != 0 {
            t.entity.rendermode = K_RENDER_NORMAL;
            t.entity.renderamt = 255;
        } else if (flags & TE_EXPLFLAG_DRAWALPHA) != 0 {
            t.entity.rendermode = K_RENDER_TRANS_ALPHA;
            t.entity.renderamt = 180;
        } else {
            t.entity.rendermode = K_RENDER_TRANS_ADD;
            t.entity.renderamt = 120;
        }
        if (flags & TE_EXPLFLAG_ROTATE) != 0 {
            t.entity.angles[2] = rng.rand_long(0, 360) as f32;
        }
        t.entity.renderfx = K_RENDER_FX_NONE;
        t.entity.velocity[2] = 8.0;
        t.entity.origin[2] += 10.0;
        t.entity.scale = scale;
    }
    pub fn sprite_smoke(&mut self, rng: &mut dyn EntRng, idx: usize, scale: f32) {
        let c = rng.rand_long(20, 35) as u8;
        let t = &mut self.tents[idx];
        t.entity.rendermode = K_RENDER_TRANS_ALPHA;
        t.entity.renderfx = K_RENDER_FX_NONE;
        t.entity.velocity[2] = 30.0;
        t.entity.rendercolor = Rgb::new(c, c, c);
        t.entity.origin[2] += 20.0;
        t.entity.scale = scale;
    }
    pub fn sprite_wall_puff(&mut self, rng: &mut dyn EntRng, idx: usize, scale: f32) {
        let t = &mut self.tents[idx];
        t.entity.renderamt = 255;
        t.entity.rendermode = K_RENDER_TRANS_ALPHA;
        t.entity.angles[2] = rng.rand_long(0, 359) as f32;
        t.entity.scale = scale;
        t.die = self.time + 0.01;
    }

    // ---- CL_Spray / Sprite_Spray ----
    pub fn spray(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, dir: Vec3, model_index: i32, count: i32, speed: i32, i_rand: i32, render_mode: i32) {
        let noise = i_rand as f32 / 100.0;
        let mut znoise = noise * 1.5;
        if znoise > 1.0 {
            znoise = 1.0;
        }
        if host.model_type(model_index) == ModelKind::Bad {
            return;
        }
        let frame_count = host.model_frame_count(model_index);
        for _ in 0..count {
            let idx = match self.temp_ent_alloc(host, pos, model_index) {
                Some(v) => v,
                None => return,
            };
            let velocity = [
                dir[0] + rng.rand_float(-noise, noise),
                dir[1] + rng.rand_float(-noise, noise),
                dir[2] + rng.rand_float(0.0, znoise),
            ];
            let vsc = rng.rand_float(speed as f32 * 0.8, speed as f32 * 1.2);
            let t = &mut self.tents[idx];
            t.entity.rendermode = render_mode;
            t.entity.renderfx = K_RENDER_FX_NO_DISSIPATION;
            t.entity.scale = 0.5;
            t.entity.baseline_renderamt = 255;
            t.flags |= FTENT_FADEOUT | FTENT_SLOWGRAVITY;
            t.fade_speed = 2.0;
            t.entity.velocity = vscale(velocity, vsc);
            t.die = self.time + 0.35;
            t.entity.frame = rng.rand_long(0, frame_count - 1);
        }
    }
    pub fn sprite_spray(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, dir: Vec3, model_index: i32, count: i32, speed: i32, i_rand: i32) {
        self.spray(host, rng, pos, dir, model_index, count, speed, i_rand, K_RENDER_TRANS_ALPHA);
    }

    // ---- CL_Sprite_Trail ----
    pub fn sprite_trail(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, _type_: i32, start: Vec3, end: Vec3, model_index: i32, count: i32, life: f32, size: f32, amplitude_in: f32, renderamt: i32, speed: f32) {
        if host.model_type(model_index) == ModelKind::Bad {
            return;
        }
        let frame_count = host.model_frame_count(model_index);
        let delta = vsub(end, start);
        let (dir, _len) = vnormalize_len(delta);
        let amplitude = amplitude_in / 256.0;
        for i in 0..count {
            let vec_pos = sprite_trail_position(start, end, i, count);
            let idx = match self.temp_ent_alloc(host, vec_pos, model_index) {
                Some(v) => v,
                None => return,
            };
            let mut vel = vscale(dir, speed);
            vel[0] += rng.rand_float(-127.0, 128.0) * amplitude;
            vel[1] += rng.rand_float(-127.0, 128.0) * amplitude;
            vel[2] += rng.rand_float(-127.0, 128.0) * amplitude;
            let t = &mut self.tents[idx];
            t.flags = FTENT_COLLIDEWORLD | FTENT_SPRCYCLE | FTENT_FADEOUT | FTENT_SLOWGRAVITY;
            t.entity.velocity = vel;
            t.entity.origin = vec_pos;
            t.entity.scale = size;
            t.entity.rendermode = K_RENDER_GLOW;
            t.entity.renderfx = K_RENDER_FX_NO_DISSIPATION;
            t.entity.set_renderamt_both(renderamt);
            t.entity.frame = rng.rand_long(0, frame_count - 1);
            t.frame_max = (frame_count - 1) as f32;
            t.die = self.time + life + rng.rand_float(0.0, 4.0);
        }
    }

    // ---- CL_FunnelSprite / Large_Funnel ----
    pub fn large_funnel(&mut self, host: &mut dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, flags: i32) {
        self.funnel_sprite(host, rng, pos, 0, flags);
    }
    pub fn funnel_sprite(&mut self, host: &mut dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, sprite_index: i32, flags: i32) {
        let color_index = host.lookup_color(0, 255, 0) as i32;
        let mut prev_part = false;
        let mut i = -256;
        while i <= 256 {
            let mut j = -256;
            while j <= 256 {
                let (m_vec_pos, dir_raw, mut vel);
                if (flags & SF_FUNNEL_REVERSE) != 0 {
                    m_vec_pos = pos;
                    let dest = [
                        pos[0] + i as f32,
                        pos[1] + j as f32,
                        pos[2] + rng.rand_float(100.0, 800.0),
                    ];
                    dir_raw = vsub(dest, m_vec_pos);
                    vel = dest[2] / 8.0;
                } else {
                    m_vec_pos = [
                        pos[0] + i as f32,
                        pos[1] + j as f32,
                        pos[2] + rng.rand_float(100.0, 800.0),
                    ];
                    dir_raw = vsub(pos, m_vec_pos);
                    vel = m_vec_pos[2] / 8.0;
                }
                let mut temp_idx: Option<usize> = None;
                let mut use_part = false;
                if prev_part && sprite_index != 0 && host.point_contents(m_vec_pos) == CONTENTS_EMPTY {
                    temp_idx = self.temp_ent_alloc(host, pos, sprite_index);
                    use_part = false;
                    prev_part = false;
                } else {
                    use_part = host.alloc_particle();
                    prev_part = use_part;
                }
                if temp_idx.is_some() || use_part {
                    let (dir, fl_dist) = vnormalize_len(dir_raw);
                    if vel < 64.0 {
                        vel = 64.0;
                    }
                    vel += rng.rand_float(64.0, 128.0);
                    let life = fl_dist / vel;
                    let vel_vec = vscale(dir, vel);
                    if let Some(idx) = temp_idx {
                        let die_off = rng.rand_float(0.5, 0.6);
                        let t = &mut self.tents[idx];
                        t.entity.origin = m_vec_pos;
                        t.entity.velocity = vel_vec;
                        t.entity.rendermode = K_RENDER_TRANS_ADD;
                        t.flags |= FTENT_FADEOUT;
                        t.fade_speed = 3.0;
                        t.die = self.time + life - die_off;
                        t.entity.set_renderamt_both(255);
                        t.entity.scale = 0.75;
                    }
                    if use_part {
                        host.spawn_particle(m_vec_pos, vel_vec, color_index, life, PT_STATIC);
                    }
                }
                j += 32;
            }
            i += 32;
        }
    }

    // ---- CL_SparkEffect / StreakSplash / SparkStreaks / RicochetSound ----
    pub fn spark_effect(&mut self, host: &mut dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, count: i32, velocity_min: i32, velocity_max: i32) {
        let model_index = host.find_model_index("sprites/richo1.spr");
        let scale = rng.rand_float(0.4, 0.6);
        self.ricochet_sprite(host, rng, pos, model_index, 0.0, scale);
        let n = rng.rand_long(1, count);
        for _ in 0..n {
            let d = [
                rng.rand_float(velocity_min as f32, velocity_max as f32),
                rng.rand_float(velocity_min as f32, velocity_max as f32),
                rng.rand_float(velocity_min as f32, velocity_max as f32),
            ];
            let (nd, vel) = vnormalize_len(d);
            host.sparkle_tracer(pos, nd, vel);
        }
    }
    pub fn streak_splash(&mut self, host: &mut dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, dir: Vec3, color: i32, count: i32, speed: f32, vel_min: i32, vel_max: i32) {
        for _ in 0..count {
            let vel = [
                dir[0] * speed + rng.rand_float(vel_min as f32, vel_max as f32),
                dir[1] * speed + rng.rand_float(vel_min as f32, vel_max as f32),
                dir[2] * speed + rng.rand_float(vel_min as f32, vel_max as f32),
            ];
            host.streak_tracer(pos, vel, color);
        }
    }
    pub fn spark_streaks(&mut self, host: &mut dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, count: i32, velocity_min: i32, velocity_max: i32) {
        for _ in 0..count {
            let d = [
                rng.rand_float(velocity_min as f32, velocity_max as f32),
                rng.rand_float(velocity_min as f32, velocity_max as f32),
                rng.rand_float(velocity_min as f32, velocity_max as f32),
            ];
            let (nd, vel) = vnormalize_len(d);
            host.sparkle_tracer(pos, nd, vel);
        }
        for _ in 0..12 {
            if !host.alloc_particle() {
                return;
            }
            let org = [
                pos[0] + rng.rand_float(-2.0, 3.0),
                pos[1] + rng.rand_float(-2.0, 3.0),
                pos[2] + rng.rand_float(-2.0, 3.0),
            ];
            let vel = [
                rng.rand_float(velocity_min as f32, velocity_max as f32),
                rng.rand_float(velocity_min as f32, velocity_max as f32),
                rng.rand_float(velocity_min as f32, velocity_max as f32),
            ];
            host.spawn_particle(org, vel, 0, 1.0, PT_GRAV);
        }
    }
    pub fn ricochet_sound(&mut self, host: &mut dyn TentHost, rng: &mut dyn EntRng, pos: Vec3) {
        let pitch = rng.rand_long(90, 105);
        let vol = rng.rand_float(0.7, 0.9);
        let name = format!("weapons/ric{}.wav", rng.rand_long(1, 5));
        host.play_sound(pos, &name, vol, pitch, CHAN_AUTO);
    }

    // ---- CL_Projectile / TempSphereModel ----
    pub fn projectile(&mut self, host: &dyn TentHost, origin: Vec3, velocity: Vec3, model_index: i32, life: i32, owner: i32, hit_callback_id: u32) -> Option<usize> {
        let idx = self.temp_ent_alloc(host, origin, model_index)?;
        let t = &mut self.tents[idx];
        t.entity.angles = vec_angles(velocity);
        t.entity.velocity = velocity;
        t.entity.body = 0;
        t.flags = FTENT_COLLIDEALL | FTENT_COLLIDEKILL;
        t.entity.rendermode = K_RENDER_NORMAL;
        t.entity.baseline_renderamt = 255;
        t.hit_callback_id = hit_callback_id;
        t.die = self.time + life as f32;
        t.client_index = owner as i16;
        Some(idx)
    }
    pub fn temp_sphere_model(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, _speed: f32, life: f32, count: i32, model_index: i32) {
        // C: параметр speed не используется (масштаб 30..40 захардкожен).
        let forward: Vec3 = [0.0, 0.0, -1.0];
        for _ in 0..count {
            let idx = match self.temp_ent_alloc(host, pos, model_index) {
                Some(v) => v,
                None => return,
            };
            let dir = [
                forward[0] + rng.rand_float(-0.3, 0.3),
                forward[1] + rng.rand_float(-0.3, 0.3),
                forward[2] + rng.rand_float(-0.3, 0.3),
            ];
            let scale = rng.rand_float(30.0, 40.0);
            let t = &mut self.tents[idx];
            t.entity.velocity = vscale(dir, scale);
            t.entity.body = 0;
            t.flags = FTENT_COLLIDEWORLD | FTENT_SMOKETRAIL | FTENT_FLICKER | FTENT_GRAVITY | FTENT_ROTATE;
            t.entity.angle_velocity = [
                rng.rand_float(-255.0, 255.0),
                rng.rand_float(-255.0, 255.0),
                rng.rand_float(-255.0, 255.0),
            ];
            t.entity.rendermode = K_RENDER_NORMAL;
            t.entity.baseline_renderamt = 255;
            t.die = self.time + life;
        }
    }

    // ---- CL_Explosion ----
    pub fn explosion(&mut self, host: &mut dyn TentHost, rng: &mut dyn EntRng, pos: Vec3, model: i32, scale: f32, framerate: f32, flags: i32) {
        if scale != 0.0 {
            if let Some(idx) = self.default_sprite(host, pos, model, framerate) {
                self.sprite_explode(rng, idx, scale, flags);
            }
            if (flags & TE_EXPLFLAG_NODLIGHTS) == 0 {
                for dl in explosion_lights(pos, self.time) {
                    let di = self.alloc_dlight(0);
                    self.dlights[di] = dl;
                }
            }
        }
        if (flags & TE_EXPLFLAG_NOPARTICLES) == 0 {
            host.flicker_particles(pos);
        }
        if (flags & TE_EXPLFLAG_NOSOUND) != 0 {
            return;
        }
        let name = format!("weapons/explode{}.wav", rng.rand_long(3, 5));
        host.play_sound(pos, &name, VOL_NORM, PITCH_NORM, CHAN_AUTO);
    }

    // ---- CL_PlayerSprites / FireField ----
    pub fn player_sprites(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, client: i32, model_index: i32, count: i32, size: i32) {
        if !host.entity_exists(client) || !host.entity_is_player(client) {
            return;
        }
        let vel = 128.0f32;
        let org = host.entity_origin(client);
        for _ in 0..count {
            let idx = match self.default_sprite(host, org, model_index, 15.0) {
                Some(v) => v,
                None => return,
            };
            let t = &mut self.tents[idx];
            t.entity.rendermode = K_RENDER_TRANS_ALPHA;
            t.entity.renderfx = K_RENDER_FX_NONE;
            t.entity.velocity = [
                rng.rand_float(-1.0, 1.0) * vel,
                rng.rand_float(-1.0, 1.0) * vel,
                rng.rand_float(0.0, 1.0) * vel,
            ];
            t.entity.rendercolor = Rgb::new(192, 192, 192);
            t.entity.renderamt = 64;
            t.entity.scale = size as f32;
        }
    }
    pub fn fire_field(&mut self, host: &dyn TentHost, rng: &mut dyn EntRng, org: Vec3, radius: i32, model_index: i32, count: i32, flags: i32, life: f32) {
        for _ in 0..count {
            let mut dir = [
                rng.rand_float(-1.0, 1.0),
                rng.rand_float(-1.0, 1.0),
                if (flags & TEFIRE_FLAG_PLANAR) != 0 {
                    0.0
                } else {
                    rng.rand_float(-1.0, 1.0)
                },
            ];
            dir = vnormalize(dir);
            let radius2 = rng.rand_float(0.0, radius as f32);
            let m_vec_pos = vma(org, -radius2, dir);
            let idx = match self.default_sprite(host, m_vec_pos, model_index, 0.0) {
                Some(v) => v,
                None => return,
            };
            let t = &mut self.tents[idx];
            if (flags & TEFIRE_FLAG_ALLFLOAT) != 0 {
                t.entity.velocity[2] = 30.0;
            } else if (flags & TEFIRE_FLAG_SOMEFLOAT) != 0 && rng.rand_long(0, 1) != 0 {
                t.entity.velocity[2] = 30.0;
            }
            if (flags & TEFIRE_FLAG_LOOP) != 0 {
                t.entity.framerate = 15.0;
                t.flags |= FTENT_SPRANIMATELOOP;
            }
            if (flags & TEFIRE_FLAG_ALPHA) != 0 {
                t.entity.rendermode = K_RENDER_TRANS_TEXTURE;
                t.entity.renderamt = 128;
            } else if (flags & TEFIRE_FLAG_ADDITIVE) != 0 {
                t.entity.rendermode = K_RENDER_TRANS_ADD;
                t.entity.renderamt = 80;
            }
            t.die += life;
        }
    }

    // ---- CL_MultiGunshot ----
    /// ВНИМАНИЕ: в C есть баг — `vecDir[j] = dir[i] + ...` (i — номер пули).
    /// Чтение за пределами vec3 — UB; здесь корректно `dir[j]` (см. SUMMARY).
    pub fn multi_gunshot(&mut self, host: &mut dyn TentHost, rng: &mut dyn EntRng, org: Vec3, dir: Vec3, noise: Vec3, count: i32, decal_count: i32, decal_indices: &[i32]) {
        let (right, up) = vector_vectors(dir);
        for _i in 1..=count {
            let (x, y) = gaussian_spread(rng);
            let mut vec_dir = [0.0f32; 3];
            let mut vec_end = [0.0f32; 3];
            for j in 0..3 {
                vec_dir[j] = dir[j] + x * noise[0] * right[j] + y * noise[1] * up[j];
                vec_end[j] = org[j] + 2048.0 * vec_dir[j];
            }
            let trace = host.trace_line(org, vec_end);
            if trace.fraction != 1.0 && trace.ent_valid && trace.ent_solid {
                if decal_count > 0 && !decal_indices.is_empty() {
                    let pick = rng.rand_long(0, decal_count - 1) as usize;
                    let decal_id = decal_indices[pick.min(decal_indices.len() - 1)];
                    let tex = self.decal_index(host, decal_id);
                    host.decal_shoot(tex, trace.ent_info, 0, trace.endpos, 0, 1.0);
                }
            }
        }
    }

    // ---- lightstyles ----
    pub fn clear_lightstyles(&mut self) {
        self.lightstyles = vec![LightStyle::default(); MAX_LIGHTSTYLES];
    }
    /// `CL_SetLightstyle`. Возвращает false при стиле вне диапазона.
    pub fn set_lightstyle(&mut self, style: i32, s: &str, time: f32) -> bool {
        if style < 0 || style >= MAX_LIGHTSTYLES as i32 {
            return false;
        }
        let pattern: String = s.chars().take(LIGHTSTYLE_PATTERN_MAX - 1).collect();
        let map: Vec<f32> = pattern.bytes().map(|b| (b as i32 - 'a' as i32) as f32).collect();
        let interp = lightstyle_interp(&map);
        let ls = &mut self.lightstyles[style as usize];
        ls.pattern = pattern;
        ls.length = map.len();
        ls.map = map;
        ls.time = time;
        ls.value = 0.0;
        ls.interp = interp;
        true
    }

    // ---- dlights ----
    pub fn clear_dlights(&mut self) {
        self.dlights = vec![Dlight::default(); MAX_DLIGHTS];
        self.elights = vec![Dlight::default(); MAX_ELIGHTS];
    }
    /// `CL_AllocDlight` → индекс слота.
    pub fn alloc_dlight(&mut self, key: i32) -> usize {
        let time = self.time;
        let idx = alloc_light_index(&self.dlights, key, time);
        self.dlights[idx].reset(key);
        idx
    }
    /// `CL_AllocElight` → индекс слота.
    pub fn alloc_elight(&mut self, key: i32) -> usize {
        let time = self.time;
        let idx = alloc_light_index(&self.elights, key, time);
        self.elights[idx].reset(key);
        idx
    }
    /// `CL_DecayLights` (dt = time-oldtime у вызывающего).
    pub fn decay_lights(&mut self, dt: f32) {
        let time = self.time;
        for dl in self.dlights.iter_mut().chain(self.elights.iter_mut()) {
            if dl.radius == 0.0 {
                continue;
            }
            dl.radius = decay_radius(dl.radius, dl.decay, dt);
            if dl.die < time || dl.radius == 0.0 {
                *dl = Dlight::default();
            }
        }
    }

    // ---- CL_UpdateFlashlight ----
    /// `ent_angles` — углы сущности; `local_viewangles` — только для локального.
    pub fn update_flashlight(
        &mut self,
        host: &dyn TentHost,
        ent_index: i32,
        ent_origin: Vec3,
        ent_angles: Vec3,
        is_local: bool,
        local_viewangles: Vec3,
        viewheight: Vec3,
        playernum: i32,
    ) {
        let forward = if is_local {
            angle_forward(local_viewangles)
        } else {
            angle_forward([-ent_angles[0] * 3.0, ent_angles[1], 0.0])
        };
        let view_ofs = if is_local { viewheight } else { [0.0; 3] };
        let src = vadd(ent_origin, view_ofs);
        let end = vma(src, FLASHLIGHT_DISTANCE, forward);
        let trace = host.trace_line(src, end);
        let falloff = flashlight_falloff(trace.fraction);
        let key = if host.max_clients() == 1 {
            playernum + 1
        } else {
            ent_index
        };
        let di = self.alloc_dlight(key);
        let c = flashlight_color_byte(falloff);
        let dl = &mut self.dlights[di];
        dl.origin = trace.endpos;
        dl.die = self.time + 0.01;
        dl.color = Rgb::new(c, c, c);
        dl.radius = 72.0;
    }

    // ---- CL_TestLights ----
    /// Возвращает число установленных огней (0 — cvar выключен у вызывающего).
    pub fn test_lights(&mut self, count_in: i32, frametime: f32, vieworg: Vec3, forward: Vec3, right: Vec3) -> i32 {
        let count = bound_i(1, count_in, MAX_DLIGHTS as i32);
        for i in 0..count {
            let (origin, color) = test_light_params(i, vieworg, forward, right);
            let dl = &mut self.dlights[i as usize];
            dl.origin = origin;
            dl.color = color;
            dl.die = self.time + frametime;
            dl.radius = 200.0;
        }
        count
    }

    // ---- декали ----
    /// `CL_DecalShoot`.
    pub fn decal_shoot(&mut self, host: &mut dyn TentHost, texture_index: i32, entity_index: i32, model_index: i32, pos: Vec3, flags: i32) {
        let _ = self;
        host.decal_shoot(texture_index, entity_index, model_index, pos, flags, 1.0);
    }
    /// `CL_FireCustomDecal`.
    pub fn fire_custom_decal(&mut self, host: &mut dyn TentHost, texture_index: i32, entity_index: i32, model_index: i32, pos: Vec3, flags: i32, scale: f32) {
        let _ = self;
        host.decal_shoot(texture_index, entity_index, model_index, pos, flags, scale);
    }
    /// `CL_PlayerDecal`.
    pub fn player_decal(&mut self, host: &mut dyn TentHost, texture_index: i32, entity_index: i32, pos: Vec3) {
        let _ = self;
        host.decal_shoot(texture_index, entity_index, 0, pos, 0, 1.0);
    }
    /// `CL_DecalIndexFromName` (имена — host.draw_decals).
    pub fn decal_index_from_name(&self, host: &dyn TentHost, name: &str) -> i32 {
        decal_index_from_name(&host.decal_names(), name)
    }
    /// `CL_DecalIndex`: кэш + загрузка через хост при промахе.
    pub fn decal_index(&mut self, host: &mut dyn TentHost, id: i32) -> i32 {
        let id = bound_i(0, id, (MAX_DECALS - 1) as i32) as usize;
        if self.decal_index_cache[id] == 0 {
            let tex = host.decal_texture(id as i32);
            self.decal_index_cache[id] = tex;
        }
        self.decal_index_cache[id]
    }
    /// `CL_DecalRemoveAll`.
    pub fn decal_remove_all(&mut self, host: &mut dyn TentHost, texture_index: i32) {
        let id = bound_i(0, texture_index, (MAX_DECALS - 1) as i32) as usize;
        let tex = self.decal_index_cache[id];
        host.decal_remove_all(tex);
    }

    // ---- efrags / ClearEffects ----
    /// `CL_ClearEfrags`: цепочка свободного списка 0→1→…→MAX-1→NULL.
    pub fn clear_efrags(&mut self) {
        self.efrag_next = (0..MAX_EFRAGS).map(|i| if i + 1 < MAX_EFRAGS { (i + 1) as i32 } else { -1 }).collect();
        self.efrag_free_head = 0;
    }
    /// Выделение efrag из свободного списка (рендер; C — в clgame).
    pub fn alloc_efrag(&mut self) -> Option<i32> {
        if self.efrag_free_head < 0 {
            return None;
        }
        let head = self.efrag_free_head;
        self.efrag_free_head = self.efrag_next[head as usize];
        Some(head)
    }
    /// `CL_ClearEffects` (+ ClearViewBeams/ClearParticles через хост).
    pub fn clear_effects(&mut self, host: &mut dyn TentHost) {
        self.clear_efrags();
        self.clear_dlights();
        self.clear_tempents();
        host.clear_beams();
        host.clear_particles();
        self.clear_lightstyles();
    }
}

// ===================== парсер TE-сообщений =====================

/// Чтение из sizebuf (`BF_Read*`): coord = short*(1/8) (или 1/2 при
/// ENGINE_WRITE_LARGE_COORD), angle = byte*(360/256).
pub struct MsgReader<'a> {
    pub buf: &'a [u8],
    pub pos: usize,
    pub large_coord: bool,
    pub overflow: bool,
}
impl<'a> MsgReader<'a> {
    pub fn new(buf: &'a [u8], large_coord: bool) -> Self {
        Self {
            buf,
            pos: 0,
            large_coord,
            overflow: false,
        }
    }
    pub fn remaining(&self) -> &[u8] {
        if self.pos >= self.buf.len() {
            &[]
        } else {
            &self.buf[self.pos..]
        }
    }
    pub fn read_byte(&mut self) -> i32 {
        if self.pos >= self.buf.len() {
            self.overflow = true;
            return 0;
        }
        let v = self.buf[self.pos] as i32;
        self.pos += 1;
        v
    }
    pub fn read_short(&mut self) -> i32 {
        let lo = self.read_byte();
        let hi = self.read_byte();
        ((hi << 8) | lo) as i16 as i32
    }
    pub fn read_coord(&mut self) -> f32 {
        let s = self.read_short() as f32;
        if self.large_coord {
            s * 0.5
        } else {
            s * 0.125
        }
    }
    pub fn read_angle(&mut self) -> f32 {
        self.read_byte() as f32 * (360.0 / 256.0)
    }
    pub fn read_vec3(&mut self) -> Vec3 {
        [self.read_coord(), self.read_coord(), self.read_coord()]
    }
    /// `BF_CheckOverflow`: чтение за предел буфера.
    pub fn check_overflow(&self) -> bool {
        self.overflow || self.pos > self.buf.len()
    }
}

/// Распарсенное TE-сообщение (поля заполняются по типу, как в C switch).
#[derive(Clone, Debug, Default)]
pub struct TeMsg {
    pub te: i32,
    pub pos: Vec3,
    pub pos2: Vec3,
    pub ang: Vec3,
    pub model_index: i32,
    pub entity_index: i32,
    pub decal_index: i32,
    pub color: i32,
    pub count: i32,
    pub flags: i32,
    pub scale: f32,
    pub life: f32,
    pub framerate: f32,
    pub vel: f32,
    pub random: f32,
    pub brightness: f32,
    pub radius: f32,
    pub decay: f32,
    pub rgb: Rgb,
    pub playernum: i32,
    pub decal_indices: Vec<i32>,
    /// Сырые байты для beam/textmessage (парсит beams-модуль хоста).
    pub raw: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParseTeError {
    /// `ParseTempEntity: illegible TE message %i`
    UnknownTe(i32),
}

pub struct ParseTeResult {
    pub msg: Option<TeMsg>,
    pub error: Option<ParseTeError>,
    pub overflow: bool,
}

/// `CL_ParseTempEntity` (без применения): читает тело после type-byte
/// ровно в порядке C-switch.
pub fn parse_temp_entity(data: &[u8], large_coord: bool) -> ParseTeResult {
    let mut r = MsgReader::new(data, large_coord);
    let te = r.read_byte();
    let mut m = TeMsg {
        te,
        ..Default::default()
    };
    let result = parse_te_body(&mut r, &mut m);
    let overflow = r.check_overflow();
    match result {
        Ok(()) => ParseTeResult {
            msg: Some(m),
            error: None,
            overflow,
        },
        Err(e) => ParseTeResult {
            msg: None,
            error: Some(e),
            overflow,
        },
    }
}

fn is_beam_te(te: i32) -> bool {
    matches!(
        te,
        TE_BEAMPOINTS
            | TE_BEAMENTPOINT
            | TE_LIGHTNING
            | TE_BEAMENTS
            | TE_BEAM
            | TE_BEAMSPRITE
            | TE_BEAMTORUS
            | TE_BEAMDISK
            | TE_BEAMCYLINDER
            | TE_BEAMFOLLOW
            | TE_BEAMRING
            | TE_BEAMHOSE
            | TE_KILLBEAM
    )
}

fn parse_te_body(r: &mut MsgReader, m: &mut TeMsg) -> Result<(), ParseTeError> {
    let te = m.te;
    if is_beam_te(te) {
        m.raw = r.remaining().to_vec();
        r.pos = r.buf.len();
        return Ok(());
    }
    match te {
        TE_GUNSHOT => {
            m.pos = r.read_vec3();
        }
        TE_EXPLOSION => {
            m.pos = r.read_vec3();
            m.model_index = r.read_short();
            m.scale = r.read_byte() as f32 * 0.1;
            m.framerate = r.read_byte() as f32;
            m.flags = r.read_byte();
        }
        TE_TAREXPLOSION => {
            m.pos = r.read_vec3();
        }
        TE_SMOKE => {
            m.pos = r.read_vec3();
            m.model_index = r.read_short();
            m.scale = r.read_byte() as f32 * 0.1;
            m.framerate = r.read_byte() as f32;
        }
        TE_TRACER => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
        }
        TE_SPARKS | TE_LAVASPLASH | TE_TELEPORT => {
            m.pos = r.read_vec3();
        }
        TE_EXPLOSION2 => {
            m.pos = r.read_vec3();
            m.color = r.read_byte();
            m.count = r.read_byte();
        }
        TE_BSPDECAL => {
            m.pos = r.read_vec3();
            m.decal_index = r.read_short();
            m.entity_index = r.read_short();
            if m.entity_index != 0 {
                m.model_index = r.read_short();
            }
        }
        TE_IMPLOSION => {
            m.pos = r.read_vec3();
            m.scale = r.read_byte() as f32;
            m.count = r.read_byte();
            m.life = r.read_byte() as f32 * 0.1;
        }
        TE_SPRITETRAIL => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.model_index = r.read_short();
            m.count = r.read_byte();
            m.life = r.read_byte() as f32 * 0.1;
            m.scale = r.read_byte() as f32 * 0.1;
            m.vel = r.read_byte() as f32;
            m.random = r.read_byte() as f32;
        }
        TE_SPRITE => {
            m.pos = r.read_vec3();
            m.model_index = r.read_short();
            m.scale = r.read_byte() as f32 * 0.1;
            m.brightness = r.read_byte() as f32;
        }
        TE_GLOWSPRITE => {
            m.pos = r.read_vec3();
            m.model_index = r.read_short();
            m.life = r.read_byte() as f32 * 0.1;
            m.scale = r.read_byte() as f32 * 0.1;
            m.brightness = r.read_byte() as f32;
        }
        TE_STREAK_SPLASH => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.color = r.read_byte();
            m.count = r.read_short();
            m.vel = r.read_short() as f32;
            m.random = r.read_short() as f32;
        }
        TE_DLIGHT => {
            m.pos = r.read_vec3();
            m.radius = r.read_byte() as f32 * 10.0;
            m.rgb.r = r.read_byte() as u8;
            m.rgb.g = r.read_byte() as u8;
            m.rgb.b = r.read_byte() as u8;
            m.life = r.read_byte() as f32 * 0.1;
            m.decay = r.read_byte() as f32 * 10.0;
        }
        TE_ELIGHT => {
            m.entity_index = r.read_short();
            m.pos = r.read_vec3();
            m.radius = r.read_coord();
            m.rgb.r = r.read_byte() as u8;
            m.rgb.g = r.read_byte() as u8;
            m.rgb.b = r.read_byte() as u8;
            m.life = r.read_byte() as f32 * 0.1;
            m.decay = r.read_coord();
        }
        TE_TEXTMESSAGE => {
            m.raw = r.remaining().to_vec();
            r.pos = r.buf.len();
        }
        TE_LINE | TE_BOX => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.life = r.read_short() as f32 * 0.1;
            m.rgb.r = r.read_byte() as u8;
            m.rgb.g = r.read_byte() as u8;
            m.rgb.b = r.read_byte() as u8;
        }
        TE_LARGEFUNNEL => {
            m.pos = r.read_vec3();
            m.model_index = r.read_short();
            m.flags = r.read_short();
        }
        TE_BLOODSTREAM | TE_BLOOD => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.color = r.read_byte();
            m.vel = r.read_byte() as f32;
        }
        TE_SHOWLINE => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
        }
        TE_DECAL | TE_DECALHIGH | TE_WORLDDECAL | TE_WORLDDECALHIGH => {
            m.pos = r.read_vec3();
            m.decal_index = r.read_byte();
            if te == TE_DECAL || te == TE_DECALHIGH {
                m.entity_index = r.read_short();
            } else {
                m.entity_index = 0;
            }
            if te == TE_DECALHIGH || te == TE_WORLDDECALHIGH {
                m.decal_index += 256;
            }
        }
        TE_FIZZ => {
            m.entity_index = r.read_short();
            m.model_index = r.read_short();
            m.scale = r.read_byte() as f32; // density
        }
        TE_MODEL => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.ang = [0.0, r.read_angle(), 0.0];
            m.model_index = r.read_short();
            m.flags = r.read_byte(); // sound flags
            m.life = r.read_byte() as f32 * 0.1;
        }
        TE_EXPLODEMODEL => {
            m.pos = r.read_vec3();
            m.vel = r.read_coord();
            m.model_index = r.read_short();
            m.count = r.read_short();
            m.life = r.read_byte() as f32 * 0.1;
        }
        TE_BREAKMODEL => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.ang = r.read_vec3();
            m.random = r.read_byte() as f32;
            m.model_index = r.read_short();
            m.count = r.read_byte();
            m.life = r.read_byte() as f32 * 0.1;
            m.flags = r.read_byte();
        }
        TE_GUNSHOTDECAL => {
            m.pos = r.read_vec3();
            m.entity_index = r.read_short();
            m.decal_index = r.read_byte();
        }
        TE_SPRAY | TE_SPRITE_SPRAY => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.model_index = r.read_short();
            m.count = r.read_byte();
            m.vel = r.read_byte() as f32;
            m.random = r.read_byte() as f32;
            if te == TE_SPRAY {
                m.flags = r.read_byte(); // rendermode
            }
        }
        TE_ARMOR_RICOCHET => {
            m.pos = r.read_vec3();
            m.scale = r.read_byte() as f32 * 0.1;
        }
        TE_PLAYERDECAL => {
            m.playernum = r.read_byte();
            m.pos = r.read_vec3();
            m.entity_index = r.read_short();
            m.decal_index = r.read_byte();
        }
        TE_BUBBLES | TE_BUBBLETRAIL => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.scale = r.read_coord(); // water height
            m.model_index = r.read_short();
            m.count = r.read_byte();
            m.vel = r.read_coord();
        }
        TE_BLOODSPRITE => {
            m.pos = r.read_vec3();
            m.model_index = r.read_short();
            m.decal_index = r.read_short(); // sprite #2
            m.color = r.read_byte();
            m.scale = r.read_byte() as f32;
        }
        TE_PROJECTILE => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.model_index = r.read_short();
            m.life = r.read_byte() as f32; // iLife (byte)
            m.color = r.read_byte(); // playernum/owner
        }
        TE_PLAYERSPRITES => {
            m.entity_index = r.read_short(); // entitynum (в C переменная color)
            m.model_index = r.read_short();
            m.count = r.read_byte();
            m.random = r.read_byte() as f32;
        }
        TE_PARTICLEBURST => {
            m.pos = r.read_vec3();
            m.scale = r.read_short() as f32;
            m.color = r.read_byte();
            m.life = r.read_byte() as f32 * 0.1;
        }
        TE_FIREFIELD => {
            m.pos = r.read_vec3();
            m.scale = r.read_short() as f32; // radius
            m.model_index = r.read_short();
            m.count = r.read_byte();
            m.flags = r.read_byte();
            m.life = r.read_byte() as f32 * 0.1;
        }
        TE_PLAYERATTACHMENT => {
            m.playernum = r.read_byte();
            m.scale = r.read_coord(); // height/zoffset
            m.model_index = r.read_short();
            m.life = r.read_short() as f32 * 0.1;
        }
        TE_KILLPLAYERATTACHMENTS => {
            m.playernum = r.read_byte();
        }
        TE_MULTIGUNSHOT => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.ang = [r.read_coord() * 0.01, r.read_coord() * 0.01, 0.0];
            m.count = r.read_byte();
            m.decal_indices = vec![r.read_byte()];
        }
        TE_USERTRACER => {
            m.pos = r.read_vec3();
            m.pos2 = r.read_vec3();
            m.life = r.read_byte() as f32 * 0.1;
            m.color = r.read_byte();
            m.scale = r.read_byte() as f32 * 0.1;
        }
        _ => return Err(ParseTeError::UnknownTe(te)),
    }
    Ok(())
}

/// Применение распарсенного TE-сообщения (вторая половина C-switch).
pub fn apply_temp_entity(world: &mut TempEntWorld, host: &mut dyn TentHost, rng: &mut dyn EntRng, m: &TeMsg) {
    let te = m.te;
    if is_beam_te(te) {
        host.parse_view_beam(te, &m.raw);
        return;
    }
    match te {
        TE_GUNSHOT => {
            world.ricochet_sound(host, rng, m.pos);
            host.run_particle_effect(m.pos, [0.0; 3], 0, 20);
        }
        TE_EXPLOSION => world.explosion(host, rng, m.pos, m.model_index, m.scale, m.framerate, m.flags),
        TE_TAREXPLOSION => host.blob_explosion(m.pos),
        TE_SMOKE => {
            if let Some(idx) = world.default_sprite(host, m.pos, m.model_index, m.framerate) {
                world.sprite_smoke(rng, idx, m.scale);
            }
        }
        TE_TRACER => host.tracer_effect(m.pos, m.pos2),
        TE_SPARKS => host.spark_shower(m.pos),
        TE_LAVASPLASH => host.lava_splash(m.pos),
        TE_TELEPORT => host.teleport_splash(m.pos),
        TE_EXPLOSION2 => host.particle_explosion2(m.pos, m.color, m.count),
        TE_BSPDECAL => {
            let tex = world.decal_index(host, m.decal_index);
            world.decal_shoot(host, tex, m.entity_index, m.model_index, m.pos, FDECAL_PERMANENT);
        }
        TE_IMPLOSION => host.implosion(m.pos, m.scale, m.count, m.life),
        TE_SPRITETRAIL => world.sprite_trail(
            host, rng, te, m.pos, m.pos2, m.model_index, m.count, m.life, m.scale, m.random, 255, m.vel,
        ),
        TE_SPRITE => {
            if let Some(idx) = world.default_sprite(host, m.pos, m.model_index, 0.0) {
                let t = &mut world.tents[idx];
                t.entity.scale = m.scale;
                t.entity.set_renderamt_both(m.brightness as i32);
                t.entity.rendermode = K_RENDER_TRANS_ADD;
            }
        }
        TE_GLOWSPRITE => {
            if let Some(idx) = world.default_sprite(host, m.pos, m.model_index, 0.0) {
                let t = &mut world.tents[idx];
                t.entity.scale = m.scale;
                t.entity.rendermode = K_RENDER_GLOW;
                t.entity.renderfx = K_RENDER_FX_NO_DISSIPATION;
                t.entity.set_renderamt_both(m.brightness as i32);
                t.flags = FTENT_FADEOUT;
                t.die = world.time + m.life;
            }
        }
        TE_STREAK_SPLASH => {
            let random = m.random as i32;
            world.streak_splash(host, rng, m.pos, m.pos2, m.color, m.count, m.vel, -random, random);
        }
        TE_DLIGHT => {
            let di = world.alloc_dlight(0);
            let dl = &mut world.dlights[di];
            dl.origin = m.pos;
            dl.radius = m.radius;
            dl.color = m.rgb;
            dl.die = world.time + m.life;
            dl.decay = m.decay;
        }
        TE_ELIGHT => {
            let di = world.alloc_elight(0);
            let dl = &mut world.elights[di];
            dl.origin = m.pos;
            dl.radius = m.radius;
            dl.color = m.rgb;
            dl.die = world.time + m.life;
            dl.decay = m.decay;
        }
        TE_TEXTMESSAGE => host.parse_text_message(&m.raw),
        TE_LINE => host.particle_line(m.pos, m.pos2, m.rgb, m.life),
        TE_BOX => host.particle_box(m.pos, m.pos2, m.rgb, m.life),
        TE_LARGEFUNNEL => world.funnel_sprite(host, rng, m.pos, m.model_index, m.flags),
        TE_BLOOD => host.blood(m.pos, m.pos2, m.color, m.vel as i32, false),
        TE_BLOODSTREAM => host.blood(m.pos, m.pos2, m.color, m.vel as i32, true),
        TE_SHOWLINE => host.show_line(m.pos, m.pos2),
        TE_DECAL | TE_DECALHIGH | TE_WORLDDECAL | TE_WORLDDECALHIGH => {
            let model_index = if host.entity_exists(m.entity_index) {
                host.entity_modelindex(m.entity_index)
            } else {
                0
            };
            let tex = world.decal_index(host, m.decal_index);
            world.decal_shoot(host, tex, m.entity_index, model_index, m.pos, 0);
        }
        TE_FIZZ => world.fizz_effect(host, rng, m.entity_index, m.model_index, m.scale as i32),
        TE_MODEL => {
            world.temp_model(host, rng, m.pos, m.pos2, m.ang, m.life, m.model_index, m.flags);
        }
        TE_EXPLODEMODEL => world.temp_sphere_model(host, rng, m.pos, m.vel, m.life, m.count, m.model_index),
        TE_BREAKMODEL => world.break_model(host, rng, m.pos, m.pos2, m.ang, m.random, m.life, m.count, m.model_index, m.flags),
        TE_GUNSHOTDECAL => {
            let tex = world.decal_index(host, m.decal_index);
            world.decal_shoot(host, tex, m.entity_index, 0, m.pos, 0);
            host.bullet_impact_particles(m.pos);
            world.ricochet_sound(host, rng, m.pos);
        }
        TE_SPRAY => world.spray(host, rng, m.pos, m.pos2, m.model_index, m.count, m.vel as i32, m.random as i32, m.flags),
        TE_SPRITE_SPRAY => world.sprite_spray(host, rng, m.pos, m.pos2, m.model_index, m.count, m.vel as i32, m.random as i32),
        TE_ARMOR_RICOCHET => {
            let model_index = host.find_model_index("sprites/richo1.spr");
            world.ricochet_sprite(host, rng, m.pos, model_index, 0.1, m.scale);
            world.ricochet_sound(host, rng, m.pos);
        }
        TE_PLAYERDECAL => {
            let tex = world.decal_index(host, m.decal_index);
            world.player_decal(host, tex, m.entity_index, m.pos);
        }
        TE_BUBBLES => world.bubbles(host, rng, m.pos, m.pos2, m.scale, m.model_index, m.count, m.vel),
        TE_BUBBLETRAIL => world.bubble_trail(host, rng, m.pos, m.pos2, m.scale, m.model_index, m.count, m.vel),
        TE_BLOODSPRITE => world.blood_sprite(host, rng, m.pos, m.color, m.model_index, m.decal_index, m.scale),
        TE_PROJECTILE => {
            world.projectile(host, m.pos, m.pos2, m.model_index, m.life as i32, m.color, 0);
        }
        TE_PLAYERSPRITES => world.player_sprites(host, rng, m.entity_index, m.model_index, m.count, m.random as i32),
        TE_PARTICLEBURST => host.particle_burst(m.pos, m.scale as i32, m.color, m.life),
        TE_FIREFIELD => world.fire_field(host, rng, m.pos, m.scale as i32, m.model_index, m.count, m.flags, m.life),
        TE_PLAYERATTACHMENT => {
            world.attach_tent_to_player(host, m.playernum, m.model_index, m.scale, m.life);
        }
        TE_KILLPLAYERATTACHMENTS => {
            world.kill_attached_tents(host, m.playernum);
        }
        TE_MULTIGUNSHOT => world.multi_gunshot(host, rng, m.pos, m.pos2, m.ang, m.count, 1, &m.decal_indices),
        TE_USERTRACER => host.user_tracer_particle(m.pos, m.pos2, m.life, m.color, m.scale, 0, 0),
        _ => {}
    }
}

/// `CL_ParseTempEntity` целиком: parse + apply; возвращает overflow-флаг.
pub fn parse_and_apply_temp_entity(
    world: &mut TempEntWorld,
    host: &mut dyn TentHost,
    rng: &mut dyn EntRng,
    data: &[u8],
    large_coord: bool,
) -> ParseTeResult {
    let res = parse_temp_entity(data, large_coord);
    if let Some(m) = &res.msg {
        apply_temp_entity(world, host, rng, m);
    }
    res
}

// ===================== тесты =====================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Мок-хост: записывает вызовы, модели — все Sprite с 4 кадрами.
    struct MockHost {
        log: RefCell<Vec<String>>,
        contents_solid: bool,
        trace_fraction: f32,
        entities: Vec<(Vec3, i32, Vec3, bool)>, // idx-1: origin, modelindex, angles, is_player
        mirror: bool,
        sprites_loaded: Vec<String>,
    }
    impl MockHost {
        fn new() -> Self {
            Self {
                log: RefCell::new(Vec::new()),
                contents_solid: false,
                trace_fraction: 1.0,
                entities: vec![
                    ([10.0, 20.0, 30.0], 7, [0.0, 90.0, 0.0], true), // client 1
                    ([0.0, 0.0, 0.0], 0, [0.0; 3], false),
                ],
                mirror: false,
                sprites_loaded: Vec::new(),
            }
        }
        fn note(&self, s: String) {
            self.log.borrow_mut().push(s);
        }
        fn has(&self, sub: &str) -> bool {
            self.log.borrow().iter().any(|l| l.contains(sub))
        }
    }
    impl TentHost for MockHost {
        fn model_type(&self, idx: i32) -> ModelKind {
            if idx <= 0 {
                ModelKind::Bad
            } else {
                ModelKind::Sprite
            }
        }
        fn model_frame_count(&self, _idx: i32) -> i32 {
            4
        }
        fn model_bounds(&self, _idx: i32) -> (Vec3, Vec3) {
            ([-16.0, -16.0, 0.0], [16.0, 16.0, 32.0])
        }
        fn find_model_index(&self, name: &str) -> i32 {
            match name {
                "sprites/muzzleflash1.spr" => 11,
                "sprites/muzzleflash2.spr" => 12,
                "sprites/muzzleflash3.spr" => 13,
                "sprites/muzzleflash.spr" => 14,
                "sprites/animglow01.spr" => 21,
                "sprites/richo1.spr" => 22,
                _ => 9,
            }
        }
        fn load_sprite(&mut self, name: &str) -> i32 {
            self.sprites_loaded.push(name.to_string());
            77
        }
        fn palette_color(&self, idx: i32) -> [u8; 3] {
            [idx as u8, 100, 50]
        }
        fn max_clients(&self) -> i32 {
            2
        }
        fn entity_exists(&self, idx: i32) -> bool {
            idx >= 1 && (idx as usize) <= self.entities.len()
        }
        fn entity_origin(&self, idx: i32) -> Vec3 {
            self.entities[(idx - 1) as usize].0
        }
        fn entity_angles(&self, idx: i32) -> Vec3 {
            self.entities[(idx - 1) as usize].2
        }
        fn entity_modelindex(&self, idx: i32) -> i32 {
            self.entities[(idx - 1) as usize].1
        }
        fn entity_is_player(&self, idx: i32) -> bool {
            self.entities[(idx - 1) as usize].3
        }
        fn point_contents(&self, _pos: Vec3) -> i32 {
            if self.contents_solid {
                CONTENTS_SOLID
            } else {
                CONTENTS_EMPTY
            }
        }
        fn trace_line(&self, _a: Vec3, b: Vec3) -> TraceResult {
            TraceResult {
                fraction: self.trace_fraction,
                endpos: b,
                ent: 1,
                ent_valid: true,
                ent_solid: true,
                ent_info: 1,
            }
        }
        fn local_client_mirror_only(&self) -> bool {
            self.mirror
        }
        fn play_sound(&mut self, _pos: Vec3, name: &str, vol: f32, pitch: i32, _ch: i32) {
            self.note(format!("sound:{name}:{vol:.2}:{pitch}"));
        }
        fn play_tent_sound(&mut self, _slot: usize, _pos: Vec3, name: &str, vol: f32, pitch: i32) {
            self.note(format!("tentsound:{name}:{vol:.3}:{pitch}"));
        }
        fn alloc_particle(&mut self) -> bool {
            true
        }
        fn spawn_particle(&mut self, _org: Vec3, _vel: Vec3, color: i32, die: f32, pt: i32) {
            self.note(format!("particle:{color}:{die:.2}:{pt}"));
        }
        fn flicker_particles(&mut self, _o: Vec3) {
            self.note("flicker".into());
        }
        fn run_particle_effect(&mut self, _o: Vec3, _d: Vec3, c: i32, n: i32) {
            self.note(format!("runeffect:{c}:{n}"));
        }
        fn blob_explosion(&mut self, _o: Vec3) {
            self.note("blob".into());
        }
        fn sparkle_tracer(&mut self, _p: Vec3, _d: Vec3, v: f32) {
            self.note(format!("sparkle:{v:.1}"));
        }
        fn streak_tracer(&mut self, _p: Vec3, _v: Vec3, c: i32) {
            self.note(format!("streak:{c}"));
        }
        fn tracer_effect(&mut self, _a: Vec3, _b: Vec3) {
            self.note("tracer".into());
        }
        fn particle_line(&mut self, _a: Vec3, _b: Vec3, _rgb: Rgb, l: f32) {
            self.note(format!("pline:{l}"));
        }
        fn particle_box(&mut self, _a: Vec3, _b: Vec3, _rgb: Rgb, l: f32) {
            self.note(format!("pbox:{l}"));
        }
        fn show_line(&mut self, _a: Vec3, _b: Vec3) {
            self.note("showline".into());
        }
        fn bullet_impact_particles(&mut self, _p: Vec3) {
            self.note("bulletimpact".into());
        }
        fn spark_shower(&mut self, _o: Vec3) {
            self.note("sparkshower".into());
        }
        fn lava_splash(&mut self, _o: Vec3) {
            self.note("lava".into());
        }
        fn teleport_splash(&mut self, _o: Vec3) {
            self.note("teleport".into());
        }
        fn particle_explosion2(&mut self, _o: Vec3, c: i32, n: i32) {
            self.note(format!("pexpl2:{c}:{n}"));
        }
        fn implosion(&mut self, _e: Vec3, r: f32, n: i32, l: f32) {
            self.note(format!("implosion:{r}:{n}:{l}"));
        }
        fn blood(&mut self, _o: Vec3, _d: Vec3, c: i32, s: i32, stream: bool) {
            self.note(format!("blood:{c}:{s}:{stream}"));
        }
        fn particle_burst(&mut self, _o: Vec3, s: i32, c: i32, l: f32) {
            self.note(format!("burst:{s}:{c}:{l}"));
        }
        fn user_tracer_particle(&mut self, _o: Vec3, _v: Vec3, l: f32, c: i32, len: f32, _dc: u8, _df: u32) {
            self.note(format!("usertracer:{l}:{c}:{len}"));
        }
        fn lookup_color(&mut self, _r: u8, _g: u8, _b: u8) -> i16 {
            5
        }
        fn decal_shoot(&mut self, tex: i32, ent: i32, model: i32, _p: Vec3, flags: i32, scale: f32) {
            self.note(format!("decal:{tex}:{ent}:{model}:{flags}:{scale}"));
        }
        fn decal_remove_all(&mut self, tex: i32) {
            self.note(format!("decalrm:{tex}"));
        }
        fn decal_texture(&mut self, id: i32) -> i32 {
            1000 + id
        }
        fn decal_names(&self) -> Vec<String> {
            vec![
                "".into(),
                "{blood1".into(),
                "{blood2".into(),
                "scorch".into(),
            ]
        }
        fn parse_view_beam(&mut self, te: i32, data: &[u8]) {
            self.note(format!("beammsg:{te}:{}", data.len()));
        }
        fn parse_text_message(&mut self, _d: &[u8]) {
            self.note("textmsg".into());
        }
        fn beam_spawn(&mut self, b: &BeamSpawn) -> i32 {
            self.note(format!("beam:{}", b.kind));
            42
        }
        fn clear_beams(&mut self) {
            self.note("clearbeams".into());
        }
        fn clear_particles(&mut self) {
            self.note("clearparticles".into());
        }
    }

    fn world_with_tents(n: usize) -> TempEntWorld {
        let mut w = TempEntWorld::new();
        w.init_tempents(n);
        w.time = 10.0;
        w
    }

    #[test]
    fn pool_alloc_prepare_and_high_evicts_low() {
        let host = MockHost::new();
        let mut w = world_with_tents(2);
        let a = w.temp_ent_alloc(&host, [1.0, 2.0, 3.0], 9).unwrap();
        assert_eq!(w.tent(a).die, 10.75);
        assert_eq!(w.tent(a).entity.scale, 1.0);
        assert_eq!(w.tent(a).entity.renderamt, 255);
        assert_eq!(w.tent(a).frame_max, 3.0);
        assert_eq!(w.tent(a).priority, TENTPRIORITY_LOW);
        // второй low занимает последний слот; третий low — None
        let _b = w.temp_ent_alloc(&host, [0.0; 3], 9).unwrap();
        assert!(w.temp_ent_alloc(&host, [0.0; 3], 9).is_none());
        // high вытесняет low
        let h = w.temp_ent_alloc_high(&host, [5.0, 5.0, 5.0], 9).unwrap();
        assert_eq!(w.tent(h).priority, TENTPRIORITY_HIGH);
        assert_eq!(w.active_count(), 2);
        // no-model
        let mut w2 = world_with_tents(1);
        let nm = w2.temp_ent_alloc_no_model(&host, [0.0; 3]).unwrap();
        assert_ne!(w2.tent(nm).flags & FTENT_NOMODEL, 0);
        let cu = world_with_tents(1);
        let _ = cu;
        let mut w3 = world_with_tents(1);
        let c = w3.temp_ent_alloc_custom(&host, [0.0; 3], 9, false, 7).unwrap();
        assert_eq!(w3.tent(c).callback_id, 7);
        assert_ne!(w3.tent(c).flags & FTENT_CLIENTCUSTOM, 0);
    }

    #[test]
    fn lifetime_sweep_and_gravity_step() {
        let host = MockHost::new();
        let mut w = world_with_tents(2);
        let idx = w.temp_ent_alloc(&host, [0.0; 3], 9).unwrap();
        w.tent_mut(idx).flags |= FTENT_GRAVITY;
        w.tent_mut(idx).entity.velocity = [10.0, 0.0, 0.0];
        w.tent_mut(idx).die = 100.0;
        w.step_tents_basic(0.5, 800.0);
        assert_eq!(w.tent(idx).entity.velocity[2], -400.0);
        assert_eq!(w.tent(idx).entity.origin[0], 5.0);
        // мёртвый тент уходит в free
        w.tent_mut(idx).die = 5.0;
        w.step_tents_basic(0.1, 800.0);
        assert_eq!(w.active_count(), 0);
        assert!(w.temp_ent_alloc(&host, [0.0; 3], 9).is_some());
    }

    #[test]
    fn pure_helpers_trajectory_and_lifetime() {
        // muzzleflash: type%5, scale=(type/10)*0.1, 0→0.5
        assert_eq!(muzzleflash_params(0), (0, 0.5));
        assert_eq!(muzzleflash_params(7), (2, 0.5));
        assert_eq!(muzzleflash_params(25), (0, 0.2)); // C: (type/10)*0.1, целочисленное деление
        let (mi, ms) = muzzleflash_params(34);
        assert_eq!(mi, 3);
        assert!((ms - 0.3).abs() < 1e-6);
        // breakmodel count: surface formula / (3*12*12)=432
        assert_eq!(breakmodel_count([48.0, 48.0, 48.0], 0), 16); // 6912/432
        assert_eq!(breakmodel_count([1000.0; 3], 0), 100); // кламп
        assert_eq!(breakmodel_count([1.0; 3], 42), 42);
        // bubble die times
        assert!((bubble_die_time(10.0, 100.0, 20.0, 0.0, 100.0) - 10.7).abs() < 1e-4);
        assert!((bubbletrail_die_time(10.0, 100.0, 50.0, 10.0, 100.0) - 10.5).abs() < 1e-4);
        // sprite trail positions: i=0 start, середина, конец
        let s = [0.0, 0.0, 0.0];
        let e = [100.0, 200.0, 50.0];
        assert_eq!(sprite_trail_position(s, e, 0, 5), s);
        assert_eq!(sprite_trail_position(s, e, 2, 5), [50.0, 100.0, 25.0]);
        assert_eq!(sprite_trail_position(s, e, 4, 5), e);
        // fizz speed
        assert_eq!(fizz_speed(Rgb::new(0, 0, 0)), 100.0);
        assert_eq!(fizz_speed(Rgb::new(1, 2, 0)), 258.0);
        assert_eq!(fizz_speed(Rgb::new(1, 2, 3)), -258.0);
        // vec angles / forward
        let a = vec_angles([1.0, 0.0, 0.0]);
        assert!(a[0].abs() < 1e-4 && a[1].abs() < 1e-4);
        let a = vec_angles([0.0, 1.0, 0.0]);
        assert!((a[1] - 90.0).abs() < 1e-3);
        let f = angle_forward([0.0, 90.0, 0.0]);
        assert!(f[1].abs() > 0.999 && f[0].abs() < 1e-4);
        // gaussian spread внутри круга
        let mut rng = LcgRng::new(7);
        for _ in 0..50 {
            let (x, y) = gaussian_spread(&mut rng);
            assert!(x * x + y * y <= 1.0 + 1e-6);
        }
        // normalize_len ноль
        assert_eq!(vnormalize_len([0.0; 3]), ([0.0; 3], 0.0));
    }

    #[test]
    fn lightstyle_interp_and_flashlight() {
        assert!(lightstyle_interp(&[1.0, 2.0, 1.0]));
        assert!(!lightstyle_interp(&[0.0, 10.0])); // скачок > 3
        assert!(!lightstyle_interp(&[5.0])); // length<=1
        assert!(!lightstyle_interp(&[]));
        // flashlight: fraction 1 → falloff=1 → 250/2048 в квадрате
        let f = flashlight_falloff(1.0);
        assert!((f - (250.0f32 / 2048.0).powi(2)).abs() < 1e-9);
        assert_eq!(flashlight_falloff(0.0), 1.0); // falloff<250 → 1
        assert_eq!(flashlight_color_byte(1.0), 255);
        assert_eq!(flashlight_color_byte(0.0), 0);
        // decay radius
        assert_eq!(decay_radius(100.0, 50.0, 1.0), 50.0);
        assert_eq!(decay_radius(10.0, 50.0, 1.0), 0.0);
    }

    #[test]
    fn lightstyle_set_and_dlight_alloc_decay() {
        let mut w = TempEntWorld::new();
        w.time = 10.0;
        assert!(w.set_lightstyle(3, "mmm", 5.0));
        let ls = &w.lightstyles[3];
        assert_eq!(ls.length, 3);
        assert_eq!(ls.map, vec![12.0, 12.0, 12.0]); // C: s[i]-'a', 'm'-'a'=12
        assert!(ls.interp);
        assert!(w.set_lightstyle(3, "ak", 6.0)); // a=0,k=10 скачок
        assert!(!w.lightstyles[3].interp);
        assert!(!w.set_lightstyle(256, "a", 0.0));
        // dlight: exact key reuse
        let a = w.alloc_dlight(7);
        w.dlights[a].radius = 100.0;
        let b = w.alloc_dlight(7);
        assert_eq!(a, b);
        assert_eq!(w.dlights[b].radius, 0.0); // сброшен
        // decay: die в прошлом → очистка
        let c = w.alloc_dlight(0);
        w.dlights[c].radius = 100.0;
        w.dlights[c].decay = 10.0;
        w.dlights[c].die = 5.0;
        w.decay_lights(0.1);
        assert_eq!(w.dlights[c].radius, 0.0);
        assert_eq!(w.dlights[c].key, 0);
        // живого дилайта затухание уменьшает радиус
        let d = w.alloc_dlight(9);
        w.dlights[d].radius = 100.0;
        w.dlights[d].decay = 50.0;
        w.dlights[d].die = 100.0;
        w.decay_lights(1.0);
        assert_eq!(w.dlights[d].radius, 50.0);
    }

    #[test]
    fn flashlight_update_and_test_lights() {
        let mut host = MockHost::new();
        host.trace_fraction = 0.5;
        let mut w = TempEntWorld::new();
        w.time = 3.0;
        w.update_flashlight(&host, 1, [0.0; 3], [0.0; 3], true, [0.0, 0.0, 0.0], [0.0, 0.0, 10.0], 0);
        // key=ent_index=1 (maxclients==2 в моке), но alloc занимает первый
        // мёртвый без ключа слот (0) — ищем по радиусу фонаря.
        let dl = w.dlights.iter().find(|d| d.radius == 72.0).unwrap();
        assert_eq!(dl.radius, 72.0);
        assert!((dl.die - 3.01).abs() < 1e-6);
        // fraction .5 → dist 1024 → 250/1024 в квадрате → *255 ≈ 15.17 → 15
        assert_eq!(dl.color.r, 15);
        // test lights
        let n = w.test_lights(8, 0.016, [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(n, 8);
        assert_eq!(w.dlights[0].radius, 200.0);
        assert_eq!(w.dlights[0].origin, [128.0, -96.0, 0.0]); // f=128, r=-96: origin=vieworg+fwd*128+right*(-96)
    }

    #[test]
    fn bounce_sound_table_and_tent_sound_gate() {
        assert_eq!(bounce_sound(BOUNCE_GLASS), Some(("debris/glass", 4, false)));
        assert_eq!(bounce_sound(BOUNCE_SHELL), Some(("player/pl_shell", 3, true)));
        assert_eq!(bounce_sound(0), None);
        let mut host = MockHost::new();
        let mut w = world_with_tents(1);
        let idx = w.temp_ent_alloc(&host, [0.0; 3], 9).unwrap();
        w.tent_mut(idx).hit_sound = 0; // null sound → тишина всегда
        let mut rng = LcgRng::new(1);
        w.t_ent_play_sound(&mut host, &mut rng, idx, 1.0);
        assert!(!host.has("tentsound"));
        // metal: подавление 5/6 вызовов; при damp=0 звука нет никогда
        w.tent_mut(idx).hit_sound = BOUNCE_METAL;
        w.tent_mut(idx).entity.velocity[2] = 450.0;
        let mut played = 0;
        for seed in 0..30u64 {
            let before = host.log.borrow().len();
            let mut r = LcgRng::new(seed + 1);
            w.t_ent_play_sound(&mut host, &mut r, idx, 1.0);
            if host.log.borrow().len() > before {
                played += 1;
                assert!(host.has("debris/metal"));
            }
        }
        assert!(played < 30); // хотя бы часть подавлена гейтом rand_long(0,5)
        let before = host.log.borrow().len();
        let mut r = LcgRng::new(99);
        w.t_ent_play_sound(&mut host, &mut r, idx, 0.0);
        assert_eq!(host.log.borrow().len(), before);
    }

    #[test]
    fn presets_spawn_tents() {
        let mut host = MockHost::new();
        let mut w = world_with_tents(400);
        let mut rng = LcgRng::new(42);
        w.register_muzzle_flashes(&mut host);
        assert_eq!(w.muzzleflash, [11, 12, 13, 14]);
        assert_eq!(w.chrome_sprite, 77);
        // muzzle flash type 0 → rifle scale rand .5-.6 * .5
        let mf = w.muzzle_flash(&mut host, &mut rng, [1.0, 2.0, 3.0], 0).unwrap();
        assert_eq!(w.tent(mf).entity.modelindex, 11);
        assert!((0.24..=0.31).contains(&w.tent(mf).entity.scale));
        // ricochet sprite: flags перезаписываются FADEOUT, fade 8
        let rs = w.ricochet_sprite(&host, &mut rng, [0.0; 3], 22, 0.5, 1.5).unwrap();
        assert_eq!(w.tent(rs).flags, FTENT_FADEOUT);
        assert_eq!(w.tent(rs).fade_speed, 8.0);
        assert_eq!(w.tent(rs).entity.rendermode, K_RENDER_GLOW);
        // default sprite: die = time + frames/framerate (4/10)
        let ds = w.default_sprite(&host, [0.0; 3], 9, 0.0).unwrap();
        assert!((w.tent(ds).die - 10.4).abs() < 1e-4);
        assert!(w.default_sprite(&host, [0.0; 3], 0, 0.0).is_none());
        // temp model soundtype mapping
        let tm = w.temp_model(&host, &mut rng, [0.0; 3], [1.0, 0.0, 0.0], [0.0; 3], 2.0, 9, TE_BOUNCE_SHELL).unwrap();
        assert_eq!(w.tent(tm).hit_sound, BOUNCE_SHELL);
        assert_eq!(w.tent(tm).entity.velocity, [1.0, 0.0, 0.0]);
        // attach to player + kill
        assert!(w.attach_tent_to_player(&host, 1, 9, 12.0, 5.0));
        let at = w.active.iter().map(|&i| w.tent(i)).find(|t| t.flags & FTENT_PLYRATTACHMENT != 0).unwrap();
        assert_eq!(at.tent_offset, [0.0, 0.0, 12.0]);
        assert_eq!(at.client_index, 1);
        assert_eq!(at.entity.renderamt, 192);
        assert!(!w.attach_tent_to_player(&host, 99, 9, 0.0, 1.0)); // bad client
        assert_eq!(w.kill_attached_tents(&host, 1), 1);
        // projectile: angles from velocity, COLLIDEALL|KILL
        let pr = w.projectile(&host, [0.0; 3], [0.0, 5.0, 0.0], 9, 3, 1, 0).unwrap();
        assert_eq!(w.tent(pr).flags, FTENT_COLLIDEALL | FTENT_COLLIDEKILL);
        assert_eq!(w.tent(pr).hit_callback_id, 0);
        // explosion: звук + flicker + 2 dlights
        let before_beams = host.log.borrow().len();
        w.explosion(&mut host, &mut rng, [1.0, 1.0, 1.0], 9, 2.0, 10.0, 0);
        assert!(host.has("flicker"));
        assert!(host.has("weapons/explode"));
        assert!(host.log.borrow().len() > before_beams);
        let lit = w.dlights.iter().filter(|d| d.radius == 200.0 && d.decay == 800.0).count();
        assert_eq!(lit, 1);
        // sprite_explode/smoke/wallpuff мутации
        let se = w.temp_ent_alloc(&host, [0.0; 3], 9).unwrap();
        w.sprite_explode(&mut rng, se, 3.0, TE_EXPLFLAG_NOADDITIVE);
        assert_eq!(w.tent(se).entity.rendermode, K_RENDER_NORMAL);
        assert_eq!(w.tent(se).entity.velocity[2], 8.0);
        w.sprite_smoke(&mut rng, se, 2.0);
        assert_eq!(w.tent(se).entity.velocity[2], 30.0);
        assert_eq!(w.tent(se).entity.origin[2], 30.0);
        w.sprite_wall_puff(&mut rng, se, 1.0);
        assert!((w.tent(se).die - 10.01).abs() < 1e-4);
    }

    #[test]
    fn presets_spray_trail_firefield() {
        let mut host = MockHost::new();
        let mut w = world_with_tents(500);
        let mut rng = LcgRng::new(3);
        let n0 = w.active_count();
        w.spray(&host, &mut rng, [0.0; 3], [1.0, 0.0, 0.0], 9, 5, 100, 50, K_RENDER_TRANS_ALPHA);
        assert_eq!(w.active_count(), n0 + 5);
        let t = w.tent(w.active[0]);
        assert_eq!(t.fade_speed, 2.0);
        assert!((t.die - 10.35).abs() < 1e-4);
        w.sprite_trail(&host, &mut rng, TE_SPRITETRAIL, [0.0; 3], [100.0, 0.0, 0.0], 9, 4, 1.0, 2.0, 128.0, 200, 50.0);
        // 4-я позиция трейла = конец отрезка
        let ends: Vec<Vec3> = w.active.iter().map(|&i| w.tent(i).entity.origin).collect();
        assert!(ends.iter().any(|o| *o == [100.0, 0.0, 0.0]));
        w.fire_field(&host, &mut rng, [0.0; 3], 10, 9, 3, TEFIRE_FLAG_ALLFLOAT | TEFIRE_FLAG_ALPHA, 2.0);
        let ff = w.active.iter().map(|&i| w.tent(i)).find(|t| t.entity.velocity[2] == 30.0).unwrap();
        assert_eq!(ff.entity.rendermode, K_RENDER_TRANS_TEXTURE);
        // streak splash / spark streaks ходят в хост
        w.streak_splash(&mut host, &mut rng, [0.0; 3], [1.0, 0.0, 0.0], 7, 3, 100.0, -10, 10);
        assert_eq!(host.log.borrow().iter().filter(|l| l.starts_with("streak:")).count(), 3);
        w.spark_streaks(&mut host, &mut rng, [0.0; 3], 2, 10, 20);
        assert!(host.has("particle:0:")); // 12 грави-частиц color 0
        // bubbles: die по формуле, amt 192 TransAlpha
        w.bubbles(&host, &mut rng, [0.0; 3], [10.0; 3], 100.0, 9, 2, 10.0);
        let b = w.active.iter().map(|&i| w.tent(i)).find(|t| t.entity.renderamt == 192 && t.flags & FTENT_SINEWAVE != 0).unwrap();
        assert!(b.die > 10.0);
        // breakmodel glass → TransTexture/128, hitSound=GLASS
        w.break_model(&host, &mut rng, [0.0; 3], [10.0; 3], [1.0, 0.0, 0.0], 5.0, 1.0, 2, 9, BREAK_GLASS);
        let bm = w.active.iter().map(|&i| w.tent(i)).find(|t| t.hit_sound == BREAK_GLASS).unwrap();
        assert_eq!(bm.entity.rendermode, K_RENDER_TRANS_TEXTURE);
        assert_eq!(bm.entity.renderamt, 128);
    }

    #[test]
    fn multigunshot_decals_and_decal_index() {
        let mut host = MockHost::new();
        host.trace_fraction = 0.5;
        let mut w = world_with_tents(10);
        let mut rng = LcgRng::new(5);
        w.multi_gunshot(&mut host, &mut rng, [0.0; 3], [1.0, 0.0, 0.0], [0.01, 0.01, 0.0], 3, 1, &[104]);
        assert_eq!(host.log.borrow().iter().filter(|l| l.starts_with("decal:")).count(), 3);
        assert!(host.has("decal:1104:1:0:0:1")); // tex=decal_texture(104), ent_info=1
        // decal_index_from_name регистронезависимо, сдвигается на 1
        assert_eq!(w.decal_index_from_name(&host, "{BLOOD2"), 2);
        assert_eq!(w.decal_index_from_name(&host, "nope"), 0);
        assert_eq!(w.decal_index_from_name(&host, ""), 0);
        assert_eq!(w.decal_index(&mut host, 2), 1002); // заполняет кэш, как CL_DecalIndex в C
        w.decal_remove_all(&mut host, 2);
        assert!(host.has("decalrm:1002"));
        // player decal / custom decal scale
        w.player_decal(&mut host, 55, 1, [0.0; 3]);
        assert!(host.has("decal:55:1:0:0:1"));
        w.fire_custom_decal(&mut host, 56, 1, 0, [0.0; 3], 0, 2.5);
        assert!(host.has("decal:56:1:0:0:2.5"));
    }

    #[test]
    fn efrags_and_clear_effects() {
        let mut host = MockHost::new();
        let mut w = world_with_tents(4);
        w.clear_efrags();
        assert_eq!(w.efrag_free_head, 0);
        assert_eq!(w.alloc_efrag(), Some(0));
        assert_eq!(w.alloc_efrag(), Some(1));
        w.clear_effects(&mut host);
        assert!(host.has("clearbeams"));
        assert!(host.has("clearparticles"));
        assert_eq!(w.active_count(), 0);
        assert_eq!(w.efrag_free_head, 0); // пересобрана цепочка
    }

    fn coord(v: f32) -> [u8; 2] {
        let s = (v * 8.0) as i16;
        s.to_le_bytes()
    }
    fn vec3b(v: Vec3) -> Vec<u8> {
        let mut out = Vec::new();
        for c in v {
            out.extend_from_slice(&coord(c));
        }
        out
    }

    #[test]
    fn parse_explosion_and_gunshot() {
        let mut host = MockHost::new();
        let mut w = world_with_tents(50);
        let mut rng = LcgRng::new(11);
        // TE_EXPLOSION: pos, short model, byte scale*.1, byte framerate, byte flags
        let mut data = vec![TE_EXPLOSION as u8];
        data.extend(vec3b([8.0, 16.0, 24.0]));
        data.extend_from_slice(&9i16.to_le_bytes());
        data.push(20); // scale 2.0
        data.push(10); // framerate
        data.push(0); // flags
        let res = parse_and_apply_temp_entity(&mut w, &mut host, &mut rng, &data, false);
        assert!(res.error.is_none() && !res.overflow);
        let m = res.msg.unwrap();
        assert_eq!(m.pos, [8.0, 16.0, 24.0]);
        assert_eq!(m.model_index, 9);
        assert!((m.scale - 2.0).abs() < 1e-6);
        assert!(host.has("weapons/explode"));
        // TE_GUNSHOT → ricochet sound + run particle effect 20
        let mut data = vec![TE_GUNSHOT as u8];
        data.extend(vec3b([1.0, 2.0, 3.0]));
        let res = parse_and_apply_temp_entity(&mut w, &mut host, &mut rng, &data, false);
        assert!(res.error.is_none());
        assert!(host.has("runeffect:0:20"));
    }

    #[test]
    fn parse_decal_high_and_bubbles_and_breakmodel() {
        let mut host = MockHost::new();
        let mut w = world_with_tents(100);
        let mut rng = LcgRng::new(13);
        // TE_DECALHIGH: pos, byte decal(+256), short entity
        let mut data = vec![TE_DECALHIGH as u8];
        data.extend(vec3b([0.0; 3]));
        data.push(5);
        data.extend_from_slice(&1i16.to_le_bytes());
        let res = parse_and_apply_temp_entity(&mut w, &mut host, &mut rng, &data, false);
        let m = res.msg.unwrap();
        assert_eq!(m.decal_index, 261);
        assert_eq!(m.entity_index, 1);
        assert!(host.has("decal:1261:1:7:0:1")); // tex=1000+261, model=entity modelindex 7
        // TE_WORLDDECALHIGH: entity не читается (0)
        let mut data = vec![TE_WORLDDECALHIGH as u8];
        data.extend(vec3b([0.0; 3]));
        data.push(7);
        let res = parse_temp_entity(&data, false);
        let m = res.msg.unwrap();
        assert_eq!(m.decal_index, 263);
        assert_eq!(m.entity_index, 0);
        // TE_BUBBLES: pos,pos2,coord height,short model,byte count,coord vel
        let mut data = vec![TE_BUBBLES as u8];
        data.extend(vec3b([0.0; 3]));
        data.extend(vec3b([10.0; 3]));
        data.extend_from_slice(&coord(100.0));
        data.extend_from_slice(&9i16.to_le_bytes());
        data.push(3);
        data.extend_from_slice(&coord(10.0));
        let n0 = w.active_count();
        let res = parse_and_apply_temp_entity(&mut w, &mut host, &mut rng, &data, false);
        assert!(res.error.is_none());
        assert_eq!(w.active_count(), n0 + 3);
        // TE_BREAKMODEL порядок полей
        let mut data = vec![TE_BREAKMODEL as u8];
        data.extend(vec3b([0.0; 3]));
        data.extend(vec3b([10.0; 3]));
        data.extend(vec3b([1.0, 0.0, 0.0]));
        data.push(5); // random
        data.extend_from_slice(&9i16.to_le_bytes());
        data.push(2); // count
        data.push(10); // life*.1 = 1.0
        data.push(BREAK_GLASS as u8);
        let res = parse_and_apply_temp_entity(&mut w, &mut host, &mut rng, &data, false);
        let m = res.msg.unwrap();
        assert_eq!(m.ang, [1.0, 0.0, 0.0]);
        assert_eq!(m.flags, BREAK_GLASS);
        assert!(w.active.iter().map(|&i| w.tent(i)).any(|t| t.hit_sound == BREAK_GLASS));
    }

    #[test]
    fn parse_unknown_overflow_beam_and_dlight() {
        let mut host = MockHost::new();
        let mut w = world_with_tents(10);
        let mut rng = LcgRng::new(17);
        // неизвестный TE
        let res = parse_temp_entity(&[200u8], false);
        assert_eq!(res.error, Some(ParseTeError::UnknownTe(200)));
        // усечённое тело → overflow, но не паника
        let res = parse_temp_entity(&[TE_EXPLOSION as u8, 1, 2], false);
        assert!(res.overflow);
        // TE_BEAMPOINTS → сырые байты хосту beams-парсера
        let data = vec![TE_BEAMPOINTS as u8, 9, 9, 9, 9];
        let res = parse_and_apply_temp_entity(&mut w, &mut host, &mut rng, &data, false);
        assert!(res.error.is_none());
        assert_eq!(res.msg.unwrap().raw.len(), 4);
        assert!(host.has("beammsg:0:4"));
        // TE_DLIGHT: поля после pos
        let mut data = vec![TE_DLIGHT as u8];
        data.extend(vec3b([1.0, 2.0, 3.0]));
        data.push(10); // radius 100
        data.extend([200u8, 150, 100]);
        data.push(5); // life .5
        data.push(20); // decay 200
        let res = parse_and_apply_temp_entity(&mut w, &mut host, &mut rng, &data, false);
        assert!(res.error.is_none());
        let dl = w.dlights.iter().find(|d| d.radius == 100.0).unwrap();
        assert_eq!(dl.color, Rgb::new(200, 150, 100));
        assert_eq!(dl.decay, 200.0);
        // TE_MULTIGUNSHOT: noise coord*0.01, decal stub
        host.trace_fraction = 0.5;
        let mut data = vec![TE_MULTIGUNSHOT as u8];
        data.extend(vec3b([0.0; 3]));
        data.extend(vec3b([1.0, 0.0, 0.0]));
        data.extend_from_slice(&coord(1.0));
        data.extend_from_slice(&coord(2.0));
        data.push(2); // count
        data.push(104); // decal
        let res = parse_and_apply_temp_entity(&mut w, &mut host, &mut rng, &data, false);
        let m = res.msg.unwrap();
        assert_eq!(m.ang, [0.01 * 1.0, 0.01 * 2.0, 0.0]);
        assert_eq!(m.decal_indices, vec![104]);
        assert!(host.has("decal:1104:1:0:0:1"));
    }

    #[test]
    fn beam_hooks_forward_params() {
        struct BeamHost {
            got: Vec<BeamSpawn>,
        }
        impl TentHost for BeamHost {
            fn beam_spawn(&mut self, b: &BeamSpawn) -> i32 {
                self.got.push(*b);
                3
            }
        }
        let mut h = BeamHost { got: Vec::new() };
        let id = h.beam_lightning([0.0; 3], [1.0; 3], 9, 0.5, 2.0, 3.0, 200.0, 10.0);
        assert_eq!(id, 3);
        assert_eq!(h.got[0].kind, TE_LIGHTNING);
        assert_eq!(h.got[0].model_index, 9);
        let id = h.beam_follow(1, 9, 1.0, 2.0, Rgb::new(1, 2, 3), 128.0);
        assert_eq!(id, 3);
        assert_eq!(h.got[1].start_ent, 1);
        assert_eq!(h.got[1].rgb, Rgb::new(1, 2, 3));
    }
}
