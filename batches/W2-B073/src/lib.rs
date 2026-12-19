//! Порт `xash3d/engine/server/sv_move.c` (564 строки) — серверные помощники
//! движения монстров: проверка опоры (`SV_CheckBottom`), вода/утопление
//! (`SV_WaterMove`), шаг с подъёмом по ступеньке (`SV_MoveStep`/`SV_MoveTest`),
//! направления (`SV_StepDirection`/`SV_FlyDirection`/`SV_NewChaseDir`/
//! `SV_MoveToOrigin`) и `SV_VecToYaw`.
//!
//! Вся stepping-математика настоящая и работает против локального трейта
//! [`SvWorld`] (hull-trace / point-contents / groupmask / stepsize / время /
//! RNG / link / звук) — единственной точки интеграции с движком. Минимальные
//! типы (`Vec3`, `Trace`, `Edict`, `EnemyRef`, константы) помечены `dedup`:
//! это копии из `const.h`/`progdefs.h`/`mathlib.h`, при интеграции подлежат
//! замене едиными определениями проекта (см. NEEDS в `SUMMARY.md`).
//!
//! Имена функций — snake_case аналоги C-имён (`sv_move_step` ≡ `SV_MoveStep`);
//! C-возврат `qboolean` (0/1) на границе API — Rust `bool`.

// ---------------------------------------------------------------------------
// dedup: минимальные типы из соседних заголовков
// ---------------------------------------------------------------------------

/// `dedup`: `vec3_t` из `mathlib.h`/`const.h`.
pub type Vec3 = [f32; 3];
/// `dedup`: `vec3_origin` из `mathlib.c`.
pub const VEC3_ORIGIN: Vec3 = [0.0, 0.0, 0.0];
/// `dedup`: C `qboolean` (0/1) на границе API.
pub type qboolean = bool;

/// `dedup`: ручка сущности вместо `edict_t*` (индекс в массиве edict'ов,
/// 0 = worldspawn, как в GoldSrc).
pub type EntId = u32;

/// `dedup`: `trace_t` из `common/const.h` (поля и семантика как в C;
/// `ent: edict_t*` → `Option<EntId>`, остальное 1-в-1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trace {
    pub allsolid: bool,
    pub startsolid: bool,
    pub inopen: bool,
    pub inwater: bool,
    /// 1.0 = ни во что не попали.
    pub fraction: f32,
    pub endpos: Vec3,
    pub plane_normal: Vec3,
    pub plane_dist: f32,
    pub ent: Option<EntId>,
    pub hitgroup: i32,
}

impl Default for Trace {
    /// Удобство для моков трейта: «промах» (в C `trace_t` неинициализирован).
    fn default() -> Self {
        Self {
            allsolid: false,
            startsolid: false,
            inopen: false,
            inwater: false,
            fraction: 1.0,
            endpos: VEC3_ORIGIN,
            plane_normal: VEC3_ORIGIN,
            plane_dist: 0.0,
            ent: None,
            hitgroup: 0,
        }
    }
}

impl Trace {
    /// «Промах до `end`»: `fraction = 1.0`, `endpos = end` (как настоящий
    /// незаблокированный трейс).
    pub fn miss(end: &Vec3) -> Self {
        Self { endpos: *end, ..Self::default() }
    }
}

/// `dedup`: снапшот указателя `ent->v.enemy` (`edict_t*`).
/// `valid` ≡ макрос `SV_IsValidEdict(e)` = `e && !e->free` из `server.h`;
/// `origin` копируется на момент вызова шага (в C читается каждый раз, но
/// за время одного трейса цель не двигается).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyRef {
    pub id: EntId,
    pub origin: Vec3,
    pub valid: bool,
}

/// `SV_IsValidEdict`: `Some(enemy) && enemy.valid`.
pub fn sv_is_valid_edict(enemy: Option<&EnemyRef>) -> bool {
    matches!(enemy, Some(e) if e.valid)
}

/// `dedup`: минимальное подмножество `entvars_t` (`progdefs.h`), нужное
/// `sv_move.c` (`ent->v.*`); `enemy`/`groundentity` — ручки вместо указателей.
#[derive(Debug, Clone, PartialEq)]
pub struct Edict {
    pub id: EntId,
    pub origin: Vec3,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub velocity: Vec3,
    /// `FL_*` (`common/const.h`).
    pub flags: u32,
    pub movetype: i32,
    pub health: f32,
    pub deadflag: i32,
    pub waterlevel: i32,
    pub watertype: i32,
    pub air_finished: f32,
    pub pain_finished: f32,
    pub dmg: f32,
    pub dmgtime: f32,
    pub radsuit_finished: f32,
    pub groupinfo: i32,
    pub ideal_yaw: f32,
    /// `NULL` ≡ `enemy == None`.
    pub enemy: Option<EnemyRef>,
    pub groundentity: Option<EntId>,
}

impl Default for Edict {
    fn default() -> Self {
        Self {
            id: 0,
            origin: VEC3_ORIGIN,
            mins: VEC3_ORIGIN,
            maxs: VEC3_ORIGIN,
            velocity: VEC3_ORIGIN,
            flags: 0,
            movetype: 0,
            health: 0.0,
            deadflag: DEAD_NO,
            waterlevel: 0,
            watertype: CONTENTS_EMPTY,
            air_finished: 0.0,
            pain_finished: 0.0,
            dmg: 0.0,
            dmgtime: 0.0,
            radsuit_finished: 0.0,
            groupinfo: 0,
            ideal_yaw: 0.0,
            enemy: None,
            groundentity: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Константы (значения 1-в-1 из const.h / sv_move.c)
// ---------------------------------------------------------------------------

/// `MOVE_NORMAL 0` — движение в направлении взгляда (локальный `#define` sv_move.c).
pub const MOVE_NORMAL: i32 = 0;
/// `MOVE_STRAFE 1` — движение к указанной точке, неважно куда смотрит (sv_move.c).
pub const MOVE_STRAFE: i32 = 1;

/// `WALKMOVE_NORMAL 0` (`const.h`).
pub const WALKMOVE_NORMAL: i32 = 0;
/// `WALKMOVE_WORLDONLY 1` — трейсы не бьют сущности (`SV_MoveNoEnts`).
pub const WALKMOVE_WORLDONLY: i32 = 1;
/// `WALKMOVE_CHECKONLY 2` — в sv_move.c не обрабатывается отдельно (идёт в else-ветку).
pub const WALKMOVE_CHECKONLY: i32 = 2;

pub const FL_FLY: u32 = 1 << 0;
pub const FL_SWIM: u32 = 1 << 1;
pub const FL_INWATER: u32 = 1 << 4;
pub const FL_MONSTER: u32 = 1 << 5;
pub const FL_GODMODE: u32 = 1 << 6;
pub const FL_ONGROUND: u32 = 1 << 9;
pub const FL_PARTIALGROUND: u32 = 1 << 10;
pub const FL_WATERJUMP: u32 = 1 << 11;
pub const FL_IMMUNE_WATER: u32 = 1 << 17;
pub const FL_IMMUNE_SLIME: u32 = 1 << 18;
pub const FL_IMMUNE_LAVA: u32 = 1 << 19;

/// `MOVETYPE_NOCLIP 8` (`const.h`).
pub const MOVETYPE_NOCLIP: i32 = 8;
/// `DEAD_NO 0` — жив (`const.h`).
pub const DEAD_NO: i32 = 0;

pub const CONTENTS_EMPTY: i32 = -1;
pub const CONTENTS_SOLID: i32 = -2;
pub const CONTENTS_WATER: i32 = -3;
pub const CONTENTS_SLIME: i32 = -4;
pub const CONTENTS_LAVA: i32 = -5;
pub const CONTENTS_SKY: i32 = -6;

/// `CHAN_BODY 4` (`const.h`).
pub const CHAN_BODY: i32 = 4;
/// `ATTN_NORM (float)0.8` (`const.h`).
pub const ATTN_NORM: f32 = 0.8;

/// Звуки выхода/входа в воду из `SV_WaterMove` (индекс = `Com_RandomLong(0,3)`).
pub const WADE_SOUNDS: [&str; 4] = [
    "player/pl_wade1.wav",
    "player/pl_wade2.wav",
    "player/pl_wade3.wav",
    "player/pl_wade4.wav",
];

// ---------------------------------------------------------------------------
// mathlib-хелперы (dedup, макросы из mathlib.h / mathlib.c)
// ---------------------------------------------------------------------------

fn vec_add(a: &Vec3, b: &Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// `VectorMA(a, scale, b, c)`: `c = a + scale * b` (макрос допускает aliasing).
fn vector_ma(a: &Vec3, scale: f32, b: &Vec3) -> Vec3 {
    [a[0] + scale * b[0], a[1] + scale * b[1], a[2] + scale * b[2]]
}

/// `VectorNormalize(v)` макрос: нулевой вектор остаётся нулевым
/// (ilength = 0, умножение на 0).
fn vector_normalize(v: &mut Vec3) {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let ilength = if len != 0.0 { 1.0 / len } else { 0.0 };
    v[0] *= ilength;
    v[1] *= ilength;
    v[2] *= ilength;
}

/// `dedup`: `anglemod` из `mathlib.c` — `(360/65536) * ((int)(a*65536/360) & 65535)`.
pub fn anglemod(a: f32) -> f32 {
    (360.0f32 / 65536.0) * (((a * (65536.0f32 / 360.0)) as i32 & 65535) as f32)
}

// ---------------------------------------------------------------------------
// SvWorld: локальная точка интеграции с миром (hull trace + point contents)
// ---------------------------------------------------------------------------

/// Зависимости `sv_move.c` от движка.
///
/// Обязателен только [`SvWorld::trace_move`] (hull-трейс); остальные методы —
/// с дефолтами-эквивалентами («пустой мир»): `point_contents = EMPTY`,
/// `stepsize = 18` (дефолт cvar `sv_stepsize` из `sv_main.c`),
/// время/фреймтайм = 0, RNG возвращает минимум диапазона, link/звук/groupmask —
/// no-op. Реальный мир переопределяет нужное.
pub trait SvWorld {
    /// Единственный обязательный примитив: hull-трейс от `start` до `end` с
    /// полуразмерами `mins`/`maxs`. `include_ents = true` ≡ `SV_Move`
    /// (бьёт сущности), `false` ≡ `SV_MoveNoEnts` (только мир).
    /// `ent` — сущность, для которой трейсят (в C это `edict_t* passent`).
    fn trace_move(
        &mut self,
        start: &Vec3,
        mins: &Vec3,
        maxs: &Vec3,
        end: &Vec3,
        move_type: i32,
        ent: Option<EntId>,
        include_ents: bool,
    ) -> Trace;

    /// `SV_Move` — трейс с сущностями.
    fn sv_move(
        &mut self,
        start: &Vec3,
        mins: &Vec3,
        maxs: &Vec3,
        end: &Vec3,
        move_type: i32,
        ent: Option<EntId>,
    ) -> Trace {
        self.trace_move(start, mins, maxs, end, move_type, ent, true)
    }

    /// `SV_MoveNoEnts` — трейс только по миру.
    fn sv_move_no_ents(
        &mut self,
        start: &Vec3,
        mins: &Vec3,
        maxs: &Vec3,
        end: &Vec3,
        move_type: i32,
        ent: Option<EntId>,
    ) -> Trace {
        self.trace_move(start, mins, maxs, end, move_type, ent, false)
    }

    /// `SV_PointContents(p)` — содержимое точки мира (`CONTENTS_*`).
    fn point_contents(&self, _p: &Vec3) -> i32 {
        CONTENTS_EMPTY
    }

    /// `svs.groupmask = mask` перед проверками `point_contents`.
    fn set_groupmask(&mut self, _mask: i32) {}

    /// `svgame.movevars.stepsize` (cvar `sv_stepsize`, дефолт `"18"`).
    fn stepsize(&self) -> f32 {
        18.0
    }

    /// `sv.time` (double в `server.h`; здесь f32, как поля entvars).
    fn time(&self) -> f32 {
        0.0
    }

    /// `host.frametime`.
    fn frametime(&self) -> f32 {
        0.0
    }

    /// `Com_RandomLong(min, max)` включительно.
    fn random_long(&mut self, min: i32, _max: i32) -> i32 {
        min
    }

    /// `SV_LinkEdict(ent, touch_triggers)` — перелинковка сущности в дереве мира.
    fn link_edict(&mut self, _ent: EntId, _touch_triggers: bool) {}

    /// `SV_StartSound(ent, chan, sample, vol, attn, flags, pitch)`.
    fn start_sound(
        &mut self,
        _ent: EntId,
        _chan: i32,
        _sample: &str,
        _vol: f32,
        _attn: f32,
        _flags: i32,
        _pitch: i32,
    ) {
    }
}

// ---------------------------------------------------------------------------
// SV_CheckBottom
// ---------------------------------------------------------------------------

/// `SV_CheckBottom(ent, iMode)`: `false`, если какая-то часть низа сущности
/// висит над краем, который не является ступенькой (`stepsize`).
///
/// Быстрый путь: все 4 нижние угловые точки в `CONTENTS_SOLID` → `true`.
/// Реальный путь: вертикальный трейс в центре (от `mins.z + stepsize` вниз
/// на `2*stepsize`); промах (`fraction == 1`) → `false`. Затем трейсы в углах:
/// угол не должен быть выше середины и не глубже `stepsize` под середину.
/// `mode == WALKMOVE_WORLDONLY` → `SV_MoveNoEnts`, иначе `SV_Move`.
pub fn sv_check_bottom<W: SvWorld>(world: &mut W, ent: &Edict, mode: i32) -> bool {
    let mins = vec_add(&ent.origin, &ent.mins);
    let maxs = vec_add(&ent.origin, &ent.maxs);

    let mut start: Vec3 = [0.0, 0.0, mins[2] - 1.0];

    // Если все точки под углами — solid world, не заморачиваемся.
    let mut easy = true;
    'corners: for x in 0..=1 {
        for y in 0..=1 {
            start[0] = if x != 0 { maxs[0] } else { mins[0] };
            start[1] = if y != 0 { maxs[1] } else { mins[1] };
            world.set_groupmask(ent.groupinfo);
            if world.point_contents(&start) != CONTENTS_SOLID {
                easy = false;
                break 'corners;
            }
        }
    }
    if easy {
        return true;
    }

    // Проверка по-настоящему...
    let stepsize = world.stepsize();
    start[2] = mins[2] + stepsize;

    // Середина должна быть не выше чем на stepsize от низа.
    let mut stop: Vec3 = [
        (mins[0] + maxs[0]) * 0.5,
        (mins[1] + maxs[1]) * 0.5,
        start[2] - 2.0 * stepsize,
    ];
    start[0] = stop[0];
    start[1] = stop[1];

    let mut trace = if mode == WALKMOVE_WORLDONLY {
        world.sv_move_no_ents(&start, &VEC3_ORIGIN, &VEC3_ORIGIN, &stop, MOVE_NORMAL, Some(ent.id))
    } else {
        world.sv_move(&start, &VEC3_ORIGIN, &VEC3_ORIGIN, &stop, MOVE_NORMAL, Some(ent.id))
    };

    if trace.fraction == 1.0 {
        return false;
    }

    let mid = trace.endpos[2];
    let mut bottom = mid;

    // Углы должны быть не выше середины больше чем на stepsize.
    for x in 0..=1 {
        for y in 0..=1 {
            start[0] = if x != 0 { maxs[0] } else { mins[0] };
            start[1] = if y != 0 { maxs[1] } else { mins[1] };
            stop[0] = start[0];
            stop[1] = start[1];

            trace = if mode == WALKMOVE_WORLDONLY {
                world.sv_move_no_ents(&start, &VEC3_ORIGIN, &VEC3_ORIGIN, &stop, MOVE_NORMAL, Some(ent.id))
            } else {
                world.sv_move(&start, &VEC3_ORIGIN, &VEC3_ORIGIN, &stop, MOVE_NORMAL, Some(ent.id))
            };

            if trace.fraction != 1.0 && trace.endpos[2] > bottom {
                bottom = trace.endpos[2];
            }
            if trace.fraction == 1.0 || mid - trace.endpos[2] > stepsize {
                return false;
            }
        }
    }
    let _ = bottom; // в C вычисляется, но после цикла не используется
    true
}

// ---------------------------------------------------------------------------
// SV_WaterMove
// ---------------------------------------------------------------------------

fn wade_sound<W: SvWorld>(world: &mut W, ent_id: EntId) {
    let sample = match world.random_long(0, 3) {
        0 => WADE_SOUNDS[0],
        1 => WADE_SOUNDS[1],
        2 => WADE_SOUNDS[2],
        3 => WADE_SOUNDS[3],
        _ => return,
    };
    world.start_sound(ent_id, CHAN_BODY, sample, 1.0, ATTN_NORM, 0, 100);
}

/// `SV_WaterMove(ent)`: утопление, лава/слизь (только взводит `dmgtime` —
/// урон наносит физика), звуки входа/выхода из воды, гашение скорости в воде.
///
/// Квирки оригинала сохранены: `flags`/`waterlevel`/`watertype` кэшируются в
/// начале и все проверки/записи флагов идут от кэша; условие утопления
/// `((FL_SWIM && waterlevel > drownlevel) || waterlevel <= drownlevel)` —
/// как в C, даже если выглядит странно.
pub fn sv_water_move<W: SvWorld>(world: &mut W, ent: &mut Edict) {
    if ent.movetype == MOVETYPE_NOCLIP {
        let time = world.time();
        ent.air_finished = time + 12.0;
        return;
    }

    // Вода не для монстров, кроме толкаемых (pushables обрабатываются там же).
    if ent.flags & FL_MONSTER != 0 && ent.health <= 0.0 {
        return;
    }

    let drownlevel = if ent.deadflag == DEAD_NO { 3.0 } else { 1.0 };
    let waterlevel = ent.waterlevel;
    let watertype = ent.watertype;
    let flags = ent.flags;
    let time = world.time();

    if flags & (FL_IMMUNE_WATER | FL_GODMODE) == 0 {
        if (flags & FL_SWIM != 0 && (waterlevel as f32) > drownlevel)
            || (waterlevel as f32) <= drownlevel
        {
            if ent.air_finished > time && ent.pain_finished > time {
                ent.dmg += 2.0;
                if ent.dmg < 15.0 {
                    ent.dmg = 10.0; // quake1 original code
                }
                ent.pain_finished = time + 1.0;
            }
        } else {
            ent.air_finished = time + 12.0;
            ent.dmg = 2.0;
        }
    }

    if waterlevel == 0 {
        if flags & FL_INWATER != 0 {
            // Выходим из воды.
            wade_sound(world, ent.id);
            ent.flags = flags & !FL_INWATER;
        }
        ent.air_finished = world.time() + 12.0;
        return;
    }

    if watertype == CONTENTS_LAVA {
        if flags & (FL_IMMUNE_LAVA | FL_GODMODE) == 0 && ent.dmgtime < time {
            ent.dmgtime = if ent.radsuit_finished < time {
                time + 0.2
            } else {
                time + 1.0
            };
        }
    } else if watertype == CONTENTS_SLIME {
        if flags & (FL_IMMUNE_SLIME | FL_GODMODE) == 0 && ent.dmgtime < time
            && ent.radsuit_finished < time
        {
            ent.dmgtime = time + 1.0;
            // Иначе radsuit полностью защищает от слизи.
        }
    }

    if flags & FL_INWATER == 0 {
        if watertype == CONTENTS_WATER {
            // Входим в воду.
            wade_sound(world, ent.id);
        }
        ent.flags = flags | FL_INWATER;
        ent.dmgtime = 0.0;
    }

    if flags & FL_WATERJUMP == 0 {
        let frametime = world.frametime();
        ent.velocity = vector_ma(
            &ent.velocity,
            (waterlevel as f32) * -0.8 * frametime,
            &ent.velocity,
        );
    }
}

// ---------------------------------------------------------------------------
// SV_VecToYaw
// ---------------------------------------------------------------------------

/// `SV_VecToYaw(src)`: направление → yaw в градусах [0, 360).
/// Как в C: `(int)(atan2(y, x) * 180 / M_PI)` с усечением к нулю, затем +360.
pub fn sv_vec_to_yaw(src: &Vec3) -> f32 {
    if src[1] == 0.0 && src[0] == 0.0 {
        0.0
    } else {
        let mut yaw = (src[1].atan2(src[0]) * 180.0 / std::f32::consts::PI) as i32 as f32;
        if yaw < 0.0 {
            yaw += 360.0;
        }
        yaw
    }
}

// ---------------------------------------------------------------------------
// SV_MoveStep / SV_MoveTest
// ---------------------------------------------------------------------------

fn ground_trace<W: SvWorld>(
    world: &mut W,
    ent: &Edict,
    from: &Vec3,
    to: &Vec3,
    no_ents: bool,
) -> Trace {
    if no_ents {
        world.sv_move_no_ents(from, &ent.mins, &ent.maxs, to, MOVE_NORMAL, Some(ent.id))
    } else {
        world.sv_move(from, &ent.mins, &ent.maxs, to, MOVE_NORMAL, Some(ent.id))
    }
}

/// Общий наземный путь `SV_MoveStep`/`SV_MoveTest` (трейс поднявшись на
/// `stepsize` и опустившись на `2*stepsize`), отличается только
/// `world_only`: `SV_Move` + `WALKMOVE_NORMAL` против
/// `SV_MoveNoEnts` + `WALKMOVE_WORLDONLY`.
fn move_step_ground<W: SvWorld>(
    world: &mut W,
    ent: &mut Edict,
    mv: &Vec3,
    relink: bool,
    world_only: bool,
    oldorg: &Vec3,
) -> bool {
    let dz = world.stepsize();
    let mut neworg = vec_add(&ent.origin, mv);
    neworg[2] += dz;
    let mut end = neworg;
    end[2] -= dz * 2.0;

    let mut trace = ground_trace(world, ent, &neworg, &end, world_only);
    if trace.allsolid {
        return false;
    }

    if trace.startsolid {
        neworg[2] -= dz;
        trace = ground_trace(world, ent, &neworg, &end, world_only);
        if trace.allsolid || trace.startsolid {
            return false;
        }
    }

    if trace.fraction == 1.0 {
        // Дошли, не встретив земли: годится только при FL_PARTIALGROUND,
        // и тогда origin = origin + move (не trace.endpos!), ONGROUND сбит.
        if ent.flags & FL_PARTIALGROUND != 0 {
            ent.origin = vec_add(&ent.origin, mv);
            if relink {
                world.link_edict(ent.id, true);
            }
            ent.flags &= !FL_ONGROUND;
            return true;
        }
        return false;
    }

    ent.origin = trace.endpos;

    let bottom_ok = sv_check_bottom(
        world,
        ent,
        if world_only { WALKMOVE_WORLDONLY } else { WALKMOVE_NORMAL },
    );
    if !bottom_ok {
        if ent.flags & FL_PARTIALGROUND != 0 {
            if relink {
                world.link_edict(ent.id, true);
            }
            return true;
        }
        ent.origin = *oldorg;
        return false;
    }

    ent.flags &= !FL_PARTIALGROUND;
    ent.groundentity = trace.ent;
    if relink {
        world.link_edict(ent.id, true);
    }
    true
}

/// `SV_MoveStep(ent, move, relink)`: один шаг монстра.
///
/// Летающие/плавающие (`FL_FLY|FL_SWIM`): один прямой трейс, на первой
/// попытке с подстройкой высоты к врагу (dz > 40 → −8, dz < 30 → +8);
/// плавающий не должен выплыть в пустоту (`CONTENTS_EMPTY` → отказ).
/// Наземные: подъём на `stepsize`, опускание, проверка низа.
pub fn sv_move_step<W: SvWorld>(
    world: &mut W,
    ent: &mut Edict,
    mv: &Vec3,
    relink: bool,
) -> bool {
    let oldorg = ent.origin;

    if ent.flags & (FL_SWIM | FL_FLY) != 0 {
        for i in 0..2 {
            let mut neworg = vec_add(&ent.origin, mv);

            let enemy = ent.enemy.clone();
            if i == 0 {
                if let Some(e) = &enemy {
                    let dz = ent.origin[2] - e.origin[2];
                    if dz > 40.0 {
                        neworg[2] -= 8.0;
                    } else if dz < 30.0 {
                        neworg[2] += 8.0;
                    }
                }
            }

            let trace = world.sv_move(
                &ent.origin.clone(),
                &ent.mins.clone(),
                &ent.maxs.clone(),
                &neworg,
                MOVE_NORMAL,
                Some(ent.id),
            );

            if trace.fraction == 1.0 {
                world.set_groupmask(ent.groupinfo);

                // Ход выводит из воды: вообще-то в solid/lava/sky лететь можно :)
                if ent.flags & FL_SWIM != 0
                    && world.point_contents(&trace.endpos) == CONTENTS_EMPTY
                {
                    return false;
                }

                ent.origin = trace.endpos;
                if relink {
                    world.link_edict(ent.id, true);
                }
                return true;
            } else if !sv_is_valid_edict(enemy.as_ref()) {
                break;
            }
        }
        return false;
    }

    move_step_ground(world, ent, mv, relink, false, &oldorg)
}

/// `SV_MoveTest(ent, move, relink)`: как наземная ветка `SV_MoveStep`, но
/// трейсы только по миру (`SV_MoveNoEnts`) и проверка низа `WALKMOVE_WORLDONLY`.
/// Летающей ветки нет — даже `FL_FLY`-сущность идёт наземным путём.
pub fn sv_move_test<W: SvWorld>(
    world: &mut W,
    ent: &mut Edict,
    mv: &Vec3,
    relink: bool,
) -> bool {
    let oldorg = ent.origin;
    move_step_ground(world, ent, mv, relink, true, &oldorg)
}

// ---------------------------------------------------------------------------
// SV_StepDirection / SV_FlyDirection / SV_NewChaseDir / SV_MoveToOrigin
// ---------------------------------------------------------------------------

/// `SV_StepDirection(ent, yaw, dist)`: шаг в направлении `yaw` (градусы) на
/// `dist`; после попытки всегда `SV_LinkEdict(ent, true)`.
pub fn sv_step_direction<W: SvWorld>(
    world: &mut W,
    ent: &mut Edict,
    yaw_deg: f32,
    dist: f32,
) -> bool {
    let yaw = yaw_deg * std::f32::consts::TAU / 360.0; // M_PI2 в C
    let (sin, cos) = yaw.sin_cos();
    let mv: Vec3 = [cos * dist, sin * dist, 0.0];

    let ret = sv_move_step(world, ent, &mv, false);
    world.link_edict(ent.id, true);
    ret
}

/// `SV_FlyDirection(ent, move)`: шаг по вектору `move`; линковка всегда.
pub fn sv_fly_direction<W: SvWorld>(world: &mut W, ent: &mut Edict, mv: &Vec3) -> bool {
    let ret = sv_move_step(world, ent, mv, false);
    world.link_edict(ent.id, true);
    ret
}

/// `SV_NewChaseDir(actor, destination, dist)`: выбрать направление погони —
/// сначала диагональ к цели, потом оси (порядок — монетка `Com_RandomLong(0,1)`
/// или большее |дельта|), потом старое направление, потом перебор по 45°,
/// в конце разворот. Не получилось никуда — `ideal_yaw = olddir`, а если и
/// стоять негде (`SV_CheckBottom == false`) — взвести `FL_PARTIALGROUND`.
///
/// Сохранено как в C: диагональ для (−x, −y) — `215.0`, не 225.0.
pub fn sv_new_chase_dir<W: SvWorld>(
    world: &mut W,
    actor: &mut Edict,
    destination: &Vec3,
    dist: f32,
) {
    let olddir = anglemod(((actor.ideal_yaw / 45.0) as i32 as f32) * 45.0);
    let turnaround = anglemod(olddir - 180.0);

    let deltax = destination[0] - actor.origin[0];
    let deltay = destination[1] - actor.origin[1];

    // d[1] — направление по X, d[2] — по Y (имена из C; -1 = «не нужно»).
    let mut d1: f32 = if deltax > 10.0 {
        0.0
    } else if deltax < -10.0 {
        180.0
    } else {
        -1.0
    };
    let mut d2: f32 = if deltay < -10.0 {
        270.0
    } else if deltay > 10.0 {
        90.0
    } else {
        -1.0
    };

    // Прямой маршрут (диагональ).
    if d1 != -1.0 && d2 != -1.0 {
        let tempdir = if d1 == 0.0 {
            if d2 == 90.0 { 45.0 } else { 315.0 }
        } else if d2 == 90.0 {
            135.0
        } else {
            215.0 // как в оригинале: 215, не 225
        };

        if tempdir != turnaround && sv_step_direction(world, actor, tempdir, dist) {
            return;
        }
    }

    // Другие направления: первым — по монетке или по большей дельте.
    if world.random_long(0, 1) != 0 || deltay.abs() > deltax.abs() {
        std::mem::swap(&mut d1, &mut d2);
    }

    if d1 != -1.0 && d1 != turnaround && sv_step_direction(world, actor, d1, dist) {
        return;
    }
    if d2 != -1.0 && d2 != turnaround && sv_step_direction(world, actor, d2, dist) {
        return;
    }

    // Прямого пути к цели нет — другое направление.
    if olddir != -1.0 && sv_step_direction(world, actor, olddir, dist) {
        return;
    }

    // Ладно, бежим куда-нибудь.
    if world.random_long(0, 1) != 1 {
        let mut tempdir = 0.0f32;
        while tempdir <= 315.0 {
            if tempdir != turnaround && sv_step_direction(world, actor, tempdir, dist) {
                return;
            }
            tempdir += 45.0;
        }
    } else {
        let mut tempdir = 315.0f32;
        while tempdir >= 0.0 {
            if tempdir != turnaround && sv_step_direction(world, actor, tempdir, dist) {
                return;
            }
            tempdir -= 45.0;
        }
    }

    // Мы пытались. Бежим назад — должно сработать...
    if turnaround != -1.0 && sv_step_direction(world, actor, turnaround, dist) {
        return;
    }

    // Ну, мы как-то застряли.
    actor.ideal_yaw = olddir;

    // Если мост убрали из-под монстра, у него может не быть валидной точки стояния.
    if !sv_check_bottom(world, actor, WALKMOVE_NORMAL) {
        actor.flags |= FL_PARTIALGROUND;
    }
}

/// `SV_MoveToOrigin(ent, goal, dist, iMoveType)`: `MOVE_NORMAL` — шаг по
/// `ideal_yaw`, при неудаче `SV_NewChaseDir`; иначе (`MOVE_STRAFE`) — прямой
/// вектор к цели (z только для летающих/плавающих), нормированный × dist,
/// через `SV_FlyDirection`. Работает только для `FL_FLY|FL_SWIM|FL_ONGROUND`.
pub fn sv_move_to_origin<W: SvWorld>(
    world: &mut W,
    ent: &mut Edict,
    goal: &Vec3,
    dist: f32,
    move_type: i32,
) {
    if ent.flags & (FL_FLY | FL_SWIM | FL_ONGROUND) == 0 {
        return;
    }

    if move_type == MOVE_NORMAL {
        let ideal_yaw = ent.ideal_yaw;
        if !sv_step_direction(world, ent, ideal_yaw, dist) {
            let goal_copy = *goal;
            sv_new_chase_dir(world, ent, &goal_copy, dist);
        }
    } else {
        let mut vec_dist = *goal;
        vec_dist[0] -= ent.origin[0];
        vec_dist[1] -= ent.origin[1];
        if ent.flags & (FL_FLY | FL_SWIM) != 0 {
            vec_dist[2] -= ent.origin[2];
        } else {
            vec_dist[2] = 0.0;
        }

        vector_normalize(&mut vec_dist);
        let scaled: Vec3 = [vec_dist[0] * dist, vec_dist[1] * dist, vec_dist[2] * dist];
        sv_fly_direction(world, ent, &scaled);
    }
}

// ---------------------------------------------------------------------------
// Тесты: stepping-математика против мока SvWorld (очередь трейсов + запись)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Debug, Clone)]
    struct Call {
        start: Vec3,
        end: Vec3,
        include_ents: bool,
        ent: Option<EntId>,
    }

    #[derive(Default)]
    struct MockWorld {
        traces: VecDeque<Trace>,
        calls: Vec<Call>,
        point: i32,
        points: Vec<Vec3>,
        groupmask_sets: Vec<i32>,
        stepsize: f32,
        time: f32,
        frametime: f32,
        randoms: VecDeque<i32>,
        links: Vec<(EntId, bool)>,
        sounds: Vec<(EntId, i32, String, f32, f32, i32, i32)>,
    }

    impl MockWorld {
        fn new(point: i32) -> Self {
            Self { point, stepsize: 18.0, ..Self::default() }
        }
        fn hit(endpos: Vec3, ent: Option<EntId>) -> Trace {
            Trace { fraction: 0.5, endpos, ent, ..Trace::default() }
        }
    }

    impl SvWorld for MockWorld {
        fn trace_move(
            &mut self,
            start: &Vec3,
            _mins: &Vec3,
            _maxs: &Vec3,
            end: &Vec3,
            _move_type: i32,
            ent: Option<EntId>,
            include_ents: bool,
        ) -> Trace {
            self.calls.push(Call {
                start: *start,
                end: *end,
                include_ents,
                ent,
            });
            self.traces.pop_front().unwrap_or_else(|| Trace::miss(end))
        }
        fn point_contents(&self, p: &Vec3) -> i32 {
            // points пишется только через &self-трюк? Нет: ведём лог в тестах
            // через groupmask_sets/вызовы трейсов; здесь просто значение.
            let _ = p;
            self.point
        }
        fn set_groupmask(&mut self, mask: i32) {
            self.groupmask_sets.push(mask);
        }
        fn stepsize(&self) -> f32 {
            self.stepsize
        }
        fn time(&self) -> f32 {
            self.time
        }
        fn frametime(&self) -> f32 {
            self.frametime
        }
        fn random_long(&mut self, min: i32, _max: i32) -> i32 {
            self.randoms.pop_front().unwrap_or(min)
        }
        fn link_edict(&mut self, ent: EntId, touch: bool) {
            self.links.push((ent, touch));
        }
        fn start_sound(
            &mut self,
            ent: EntId,
            chan: i32,
            sample: &str,
            vol: f32,
            attn: f32,
            flags: i32,
            pitch: i32,
        ) {
            self.sounds
                .push((ent, chan, sample.to_string(), vol, attn, flags, pitch));
        }
    }

    fn ent_at(origin: Vec3) -> Edict {
        Edict {
            id: 7,
            origin,
            mins: [-16.0, -16.0, -16.0],
            maxs: [16.0, 16.0, 16.0],
            ..Edict::default()
        }
    }

    #[test]
    fn constants_match_c() {
        assert_eq!((MOVE_NORMAL, MOVE_STRAFE), (0, 1));
        assert_eq!(
            (WALKMOVE_NORMAL, WALKMOVE_WORLDONLY, WALKMOVE_CHECKONLY),
            (0, 1, 2)
        );
        assert_eq!(FL_FLY, 1 << 0);
        assert_eq!(FL_SWIM, 1 << 1);
        assert_eq!(FL_INWATER, 1 << 4);
        assert_eq!(FL_MONSTER, 1 << 5);
        assert_eq!(FL_GODMODE, 1 << 6);
        assert_eq!(FL_ONGROUND, 1 << 9);
        assert_eq!(FL_PARTIALGROUND, 1 << 10);
        assert_eq!(FL_WATERJUMP, 1 << 11);
        assert_eq!(FL_IMMUNE_WATER, 1 << 17);
        assert_eq!(FL_IMMUNE_SLIME, 1 << 18);
        assert_eq!(FL_IMMUNE_LAVA, 1 << 19);
        assert_eq!(MOVETYPE_NOCLIP, 8);
        assert_eq!(DEAD_NO, 0);
        assert_eq!(
            (CONTENTS_EMPTY, CONTENTS_SOLID, CONTENTS_WATER, CONTENTS_SLIME, CONTENTS_LAVA),
            (-1, -2, -3, -4, -5)
        );
        assert_eq!(CHAN_BODY, 4);
        assert!((ATTN_NORM - 0.8).abs() < 1e-6);
    }

    #[test]
    fn vec_to_yaw_truncates_like_c_int_cast() {
        assert_eq!(sv_vec_to_yaw(&[0.0, 0.0, 5.0]), 0.0);
        assert_eq!(sv_vec_to_yaw(&[1.0, 0.0, 0.0]), 0.0);
        assert_eq!(sv_vec_to_yaw(&[0.0, 1.0, 0.0]), 90.0);
        assert_eq!(sv_vec_to_yaw(&[-1.0, 0.0, 0.0]), 180.0);
        assert_eq!(sv_vec_to_yaw(&[0.0, -1.0, 0.0]), 270.0);
        // atan2(1,2) = 26.565° → (int) → 26, не округление.
        assert_eq!(sv_vec_to_yaw(&[2.0, 1.0, 0.0]), 26.0);
        // atan2(-1,2) = -26.565° → (int) -26 → +360 = 334.
        assert_eq!(sv_vec_to_yaw(&[2.0, -1.0, 0.0]), 334.0);
        assert_eq!(sv_vec_to_yaw(&[1.0, 1.0, 0.0]), 45.0);
    }

    #[test]
    fn anglemod_wraps_like_c() {
        assert_eq!(anglemod(0.0), 0.0);
        assert_eq!(anglemod(45.0), 45.0);
        assert_eq!(anglemod(360.0), 0.0);
        assert_eq!(anglemod(-90.0), 270.0);
        // По C (mathlib.c:46): (int)(725.3*65536/360)=132036, &65535=964,
        // 964*360/65536=5.29541015625 (725.3-720=5.3, не 5.0).
        assert!((anglemod(725.3) - 5.29541015625).abs() < 1e-6);
        assert_eq!(anglemod(725.3), anglemod(5.3));
    }

    #[test]
    fn check_bottom_easy_when_all_corners_solid() {
        let ent = ent_at([100.0, 100.0, 10.0]);
        let mut w = MockWorld::new(CONTENTS_SOLID);
        assert!(sv_check_bottom(&mut w, &ent, WALKMOVE_NORMAL));
        assert!(w.calls.is_empty(), "лёгкий путь без трейсов");
        assert_eq!(w.groupmask_sets.len(), 4);
    }

    #[test]
    fn check_bottom_mid_miss_is_false() {
        let ent = ent_at([0.0, 0.0, 0.0]);
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(Trace::miss(&[0.0, 0.0, -34.0])); // fraction == 1
        assert!(!sv_check_bottom(&mut w, &ent, WALKMOVE_NORMAL));
        assert_eq!(w.calls.len(), 1);
        // центр: МИП x/y, старт z = mins.z + stepsize = -16 + 18 = 2, стоп z = 2 - 36 = -34
        assert_eq!(w.calls[0].start, [0.0, 0.0, 2.0]);
        assert_eq!(w.calls[0].end, [0.0, 0.0, -34.0]);
    }

    #[test]
    fn check_bottom_corners_within_stepsize_true_corner_miss_false() {
        let ent = ent_at([0.0, 0.0, 0.0]);
        // Середина на z=-16, углы на z=-16 → true (WORLDONLY → include_ents=false).
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(MockWorld::hit([0.0, 0.0, -16.0], None));
        for _ in 0..4 {
            w.traces.push_back(MockWorld::hit([0.0, 0.0, -16.0], None));
        }
        assert!(sv_check_bottom(&mut w, &ent, WALKMOVE_WORLDONLY));
        assert!(w.calls.iter().all(|c| !c.include_ents));

        // Один угол — промах (fraction == 1) → false.
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(MockWorld::hit([0.0, 0.0, -16.0], None));
        w.traces.push_back(Trace::default()); // fraction 1
        assert!(!sv_check_bottom(&mut w, &ent, WALKMOVE_WORLDONLY));

        // Угол глубже чем на stepsize под середину → false.
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(MockWorld::hit([0.0, 0.0, -16.0], None));
        w.traces.push_back(MockWorld::hit([0.0, 0.0, -40.0], None)); // mid-(-40)=24 > 18
        assert!(!sv_check_bottom(&mut w, &ent, WALKMOVE_NORMAL));
        assert!(w.calls.iter().all(|c| c.include_ents));
    }

    fn ground_success_world() -> MockWorld {
        // 1) поднятый трейс шага: попал на z=-16 (цель [10,0,-16])
        // 2..6) SV_CheckBottom: середина + 4 угла на z=-16
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(MockWorld::hit([10.0, 0.0, -16.0], Some(42)));
        for _ in 0..5 {
            w.traces.push_back(MockWorld::hit([0.0, 0.0, -16.0], Some(42)));
        }
        w
    }

    #[test]
    fn move_step_ground_success_sets_groundentity() {
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_PARTIALGROUND | FL_ONGROUND;
        let mut w = ground_success_world();
        assert!(sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], true));
        assert_eq!(ent.origin, [10.0, 0.0, -16.0]);
        assert_eq!(ent.groundentity, Some(42));
        assert_eq!(ent.flags & FL_PARTIALGROUND, 0);
        assert_eq!(w.links, vec![(7, true)]);
        // Поднятый старт трейса шага: [10, 0, 0+18], конец z = 18-36 = -18.
        assert_eq!(w.calls[0].start, [10.0, 0.0, 18.0]);
        assert_eq!(w.calls[0].end, [10.0, 0.0, -18.0]);
        assert!(w.calls[0].include_ents);
    }

    #[test]
    fn move_step_ground_bottom_fail_restores_origin() {
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(MockWorld::hit([10.0, 0.0, -16.0], None));
        w.traces.push_back(Trace::miss(&[0.0, 0.0, 0.0])); // середина CheckBottom: fraction 1 → false
        assert!(!sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], false));
        assert_eq!(ent.origin, [0.0, 0.0, 0.0], "origin восстановлен в oldorg");
    }

    #[test]
    fn move_step_fraction1_partialground_moves_by_move_vector() {
        let mut ent = ent_at([1.0, 2.0, 3.0]);
        ent.flags |= FL_PARTIALGROUND | FL_ONGROUND;
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(Trace::miss(&[999.0, 999.0, 999.0])); // endpos игнорируется
        assert!(sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], true));
        assert_eq!(ent.origin, [11.0, 2.0, 3.0], "origin + move, не trace.endpos");
        assert_eq!(ent.flags & FL_ONGROUND, 0);
        assert_eq!(w.links.len(), 1);
        assert_eq!(w.calls.len(), 1);
    }

    #[test]
    fn move_step_fraction1_without_partialground_fails() {
        let mut ent = ent_at([1.0, 2.0, 3.0]);
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(Trace::miss(&[11.0, 2.0, 3.0]));
        assert!(!sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], false));
        assert_eq!(ent.origin, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn move_step_allsolid_and_startsolid_retry() {
        // allsolid на поднятом трейсе → false сразу, origin цел.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(Trace { allsolid: true, ..Trace::default() });
        assert!(!sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], false));
        assert_eq!(ent.origin, [0.0, 0.0, 0.0]);
        assert_eq!(w.calls.len(), 1);

        // startsolid на поднятом → повтор с опущенным стартом (z цели), успех как в ground_success.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_PARTIALGROUND;
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(Trace { startsolid: true, fraction: 0.5, ..Trace::default() });
        w.traces.push_back(MockWorld::hit([10.0, 0.0, -16.0], Some(3)));
        for _ in 0..5 {
            w.traces.push_back(MockWorld::hit([0.0, 0.0, -16.0], Some(3)));
        }
        assert!(sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], false));
        assert_eq!(w.calls[1].start, [10.0, 0.0, 0.0], "второй старт без +stepsize");
        assert_eq!(ent.origin, [10.0, 0.0, -16.0]);
    }

    #[test]
    fn move_step_fly_enemy_height_adjust_and_swim_exit() {
        // FL_FLY, враг на 100 ниже (dz=100 > 40) → цель на первой попытке z-8.
        let mut ent = ent_at([0.0, 0.0, 100.0]);
        ent.flags |= FL_FLY;
        ent.enemy = Some(EnemyRef { id: 9, origin: [0.0, 0.0, 0.0], valid: true });
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(Trace::miss(&[10.0, 0.0, 92.0]));
        assert!(sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], false));
        assert_eq!(w.calls[0].end, [10.0, 0.0, 92.0]);
        assert_eq!(ent.origin, [10.0, 0.0, 92.0]);

        // Враг рядом по высоте (dz=35, между 30 и 40) → без подстройки.
        let mut ent = ent_at([0.0, 0.0, 35.0]);
        ent.flags |= FL_FLY;
        ent.enemy = Some(EnemyRef { id: 9, origin: [0.0, 0.0, 0.0], valid: true });
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        assert!(sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], false));
        assert_eq!(w.calls[0].end, [10.0, 0.0, 35.0]);

        // FL_SWIM: долетел до EMPTY → отказ, origin не тронут.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_SWIM;
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        assert!(!sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], false));
        assert_eq!(ent.origin, [0.0, 0.0, 0.0]);

        // FL_SWIM в WATER точке → успех.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_SWIM;
        let mut w = MockWorld::new(CONTENTS_WATER);
        assert!(sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], true));
        assert_eq!(ent.origin, [10.0, 0.0, 0.0]);
        assert_eq!(w.groupmask_sets, vec![ent.groupinfo]);
    }

    #[test]
    fn move_step_fly_blocked_retries_once_only_with_valid_enemy() {
        // Враг валиден: вторая попытка без подстройки высоты.
        let mut ent = ent_at([0.0, 0.0, 100.0]);
        ent.flags |= FL_FLY;
        ent.enemy = Some(EnemyRef { id: 9, origin: [0.0, 0.0, 0.0], valid: true });
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(MockWorld::hit([0.0, 0.0, 0.0], None));
        w.traces.push_back(Trace::miss(&[10.0, 0.0, 100.0]));
        assert!(sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], false));
        assert_eq!(w.calls.len(), 2);
        assert_eq!(w.calls[0].end[2], 92.0);
        assert_eq!(w.calls[1].end[2], 100.0);

        // Врага нет: после блокa break → одна попытка.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_FLY;
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(MockWorld::hit([0.0, 0.0, 0.0], None));
        assert!(!sv_move_step(&mut w, &mut ent, &[10.0, 0.0, 0.0], false));
        assert_eq!(w.calls.len(), 1);
    }

    #[test]
    fn move_test_uses_world_only_traces() {
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_PARTIALGROUND;
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(MockWorld::hit([10.0, 0.0, -16.0], None));
        for _ in 0..5 {
            w.traces.push_back(MockWorld::hit([0.0, 0.0, -16.0], None));
        }
        assert!(sv_move_test(&mut w, &mut ent, &[10.0, 0.0, 0.0], false));
        assert!(w.calls.iter().all(|c| !c.include_ents), "все трейсы MoveNoEnts");
        assert_eq!(ent.origin, [10.0, 0.0, -16.0]);
    }

    #[test]
    fn step_direction_and_fly_direction_always_link() {
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_FLY;
        let mut w = MockWorld::new(CONTENTS_WATER);
        assert!(sv_step_direction(&mut w, &mut ent, 0.0, 10.0));
        assert_eq!(ent.origin, [10.0, 0.0, 0.0]);
        assert_eq!(w.links, vec![(7, true)]);

        // yaw 90 → +Y.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_FLY;
        let mut w = MockWorld::new(CONTENTS_WATER);
        assert!(sv_step_direction(&mut w, &mut ent, 90.0, 10.0));
        assert!(ent.origin[1] > 9.99 && ent.origin[0].abs() < 0.01, "{:?}", ent.origin);

        // Неудача: линковка всё равно происходит.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_FLY;
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.traces.push_back(MockWorld::hit([0.0, 0.0, 0.0], None));
        assert!(!sv_fly_direction(&mut w, &mut ent, &[5.0, 0.0, 0.0]));
        assert_eq!(w.links, vec![(7, true)]);
    }

    #[test]
    fn new_chase_dir_direct_diagonal() {
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_FLY;
        ent.ideal_yaw = 180.0; // turnaround = 0, диагональ 45 допустима
        let mut w = MockWorld::new(CONTENTS_WATER);
        sv_new_chase_dir(&mut w, &mut ent, &[100.0, 100.0, 0.0], 10.0);
        // tempdir 45: move = [cos45*10, sin45*10, 0]
        let d = 10.0 * (std::f32::consts::PI / 4.0).cos();
        assert!((ent.origin[0] - d).abs() < 0.01, "{:?}", ent.origin);
        assert!((ent.origin[1] - d).abs() < 0.01, "{:?}", ent.origin);
        assert_eq!(w.calls.len(), 1, "прямой маршрут с первого шага");
    }

    #[test]
    fn new_chase_dir_stuck_sets_partialground() {
        // Цель строго +X: d2=-1, прямой маршрут пропущен.
        // Шаг по d1=0: allsolid → false. olddir=0: allsolid → false.
        // RNG (дефолт min=0): swap нет, цикл по возрастанию 0,45,...,315 — все
        // allsolid (0 уже пробовали шагом d1, но в цикле tempdir=0 != turnaround=180,
        // поэтому пробуется ещё раз), turnaround-шаг: allsolid.
        // Итого трейсов шага: 1 (d1) + 1 (olddir) + 8 (цикл) + 1 (turnaround) = 11,
        // затем CheckBottom: середина fraction==1 → false → FL_PARTIALGROUND.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.ideal_yaw = 0.0;
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        for _ in 0..11 {
            w.traces.push_back(Trace { allsolid: true, fraction: 0.0, ..Trace::default() });
        }
        w.traces.push_back(Trace::miss(&[0.0, 0.0, 0.0])); // середина CheckBottom
        sv_new_chase_dir(&mut w, &mut ent, &[100.0, 0.0, 0.0], 10.0);
        assert_eq!(w.calls.len(), 12, "11 шагов + 1 середина CheckBottom");
        assert_eq!(ent.origin, [0.0, 0.0, 0.0]);
        assert_eq!(ent.ideal_yaw, 0.0, "ideal_yaw = olddir");
        assert_ne!(ent.flags & FL_PARTIALGROUND, 0);
    }

    #[test]
    fn move_to_origin_normal_and_strafe() {
        // MOVE_NORMAL, FL_FLY, ideal_yaw=0: шаг на +X.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_FLY;
        let mut w = MockWorld::new(CONTENTS_WATER);
        sv_move_to_origin(&mut w, &mut ent, &[100.0, 0.0, 0.0], 10.0, MOVE_NORMAL);
        assert_eq!(ent.origin, [10.0, 0.0, 0.0]);
        assert_eq!(w.calls.len(), 1);

        // MOVE_STRAFE, наземный (FL_ONGROUND): вектор к цели без z, нормирован.
        let mut ent = ent_at([0.0, 0.0, 50.0]);
        ent.flags |= FL_ONGROUND;
        let mut w = MockWorld::new(CONTENTS_WATER);
        // FlyDirection→MoveStep: сущность наземная → наземный путь;
        // трейс fraction 1 + PARTIALGROUND, чтобы шаг прошёл.
        ent.flags |= FL_PARTIALGROUND;
        w.traces.push_back(Trace::miss(&[0.0, 0.0, 0.0]));
        sv_move_to_origin(&mut w, &mut ent, &[30.0, 40.0, 999.0], 10.0, MOVE_STRAFE);
        // Нормировка [30,40,0] → [0.6,0.8,0] × 10 = [6,8,0]; origin = old + move.
        assert!((ent.origin[0] - 6.0).abs() < 0.01, "{:?}", ent.origin);
        assert!((ent.origin[1] - 8.0).abs() < 0.01, "{:?}", ent.origin);
        assert_eq!(ent.origin[2], 50.0);

        // Без FL_FLY|FL_SWIM|FL_ONGROUND — ничего.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        let mut w = MockWorld::new(CONTENTS_WATER);
        sv_move_to_origin(&mut w, &mut ent, &[100.0, 0.0, 0.0], 10.0, MOVE_NORMAL);
        assert!(w.calls.is_empty());
    }

    #[test]
    fn water_move_noclip_and_dead_monster_early_outs() {
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.movetype = MOVETYPE_NOCLIP;
        ent.air_finished = 0.0;
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.time = 5.0;
        sv_water_move(&mut w, &mut ent);
        assert_eq!(ent.air_finished, 17.0);
        assert_eq!(ent.dmg, 0.0);

        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_MONSTER;
        ent.health = 0.0;
        ent.waterlevel = 3;
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.time = 5.0;
        sv_water_move(&mut w, &mut ent);
        assert_eq!(ent.air_finished, 0.0, "мёртвый монстр — ранний return");
    }

    #[test]
    fn water_move_drowning_and_breathing() {
        // Утопление: air & pain ещё в будущем, waterlevel(3) <= drownlevel(3).
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.waterlevel = 3;
        ent.watertype = CONTENTS_WATER;
        ent.flags |= FL_INWATER;
        ent.air_finished = 10.0;
        ent.pain_finished = 10.0;
        ent.dmg = 0.0;
        let mut w = MockWorld::new(CONTENTS_WATER);
        w.time = 5.0;
        sv_water_move(&mut w, &mut ent);
        assert_eq!(ent.dmg, 10.0, "dmg += 2, затем < 15 → 10 (quake1)");
        assert_eq!(ent.pain_finished, 6.0);

        // Квирк C (sv_move.c:125): условие утопления —
        // `(FL_SWIM && waterlevel > drownlevel) || waterlevel <= drownlevel`.
        // Мёртв (drownlevel=1), FL_SWIM, waterlevel=3 > 1 → drown-ветка, не else:
        // air_finished=0 не > time, поэтому ни урона, ни пополнения воздуха.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_SWIM | FL_INWATER;
        ent.deadflag = 2; // DEAD_DEAD
        ent.waterlevel = 3;
        ent.watertype = CONTENTS_WATER;
        let mut w = MockWorld::new(CONTENTS_WATER);
        w.time = 5.0;
        sv_water_move(&mut w, &mut ent);
        assert_eq!(ent.air_finished, 0.0, "FL_SWIM глубже drownlevel — всё ещё drown-ветка по C");
        assert_eq!(ent.dmg, 0.0);

        // Дыхание (else-ветка C): только !FL_SWIM && waterlevel > drownlevel.
        // Тот же мёртвый (drownlevel=1), waterlevel=3, но без FL_SWIM.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_INWATER;
        ent.deadflag = 2; // DEAD_DEAD
        ent.waterlevel = 3;
        ent.watertype = CONTENTS_WATER;
        let mut w = MockWorld::new(CONTENTS_WATER);
        w.time = 5.0;
        sv_water_move(&mut w, &mut ent);
        assert_eq!(ent.air_finished, 17.0);
        assert_eq!(ent.dmg, 2.0);

        // Godmode пропускает блок утопления целиком.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_GODMODE | FL_INWATER;
        ent.waterlevel = 3;
        ent.watertype = CONTENTS_WATER;
        ent.air_finished = 10.0;
        ent.pain_finished = 10.0;
        let mut w = MockWorld::new(CONTENTS_WATER);
        w.time = 5.0;
        sv_water_move(&mut w, &mut ent);
        assert_eq!(ent.dmg, 0.0);
        assert_eq!(ent.air_finished, 10.0);
    }

    #[test]
    fn water_move_leave_water_sound_and_flag() {
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_INWATER;
        ent.waterlevel = 0;
        ent.air_finished = 0.0; // иначе сработает утопление до выхода
        let mut w = MockWorld::new(CONTENTS_EMPTY);
        w.time = 5.0;
        w.randoms.push_back(2);
        sv_water_move(&mut w, &mut ent);
        assert_eq!(ent.flags & FL_INWATER, 0);
        assert_eq!(ent.air_finished, 17.0);
        assert_eq!(w.sounds.len(), 1);
        assert_eq!(w.sounds[0].2, "player/pl_wade3.wav");
        assert_eq!(w.sounds[0].1, CHAN_BODY);
        assert!((w.sounds[0].3 - 1.0).abs() < 1e-6);
        assert!((w.sounds[0].4 - ATTN_NORM).abs() < 1e-6);
    }

    #[test]
    fn water_move_lava_slime_enter_and_velocity_damp() {
        // Лава, уже в воде (FL_INWATER), без radsuit: dmgtime = time + 0.2.
        // Скорость: vel += vel * (1 * -0.8 * 0.1) → x: 10 → 9.2.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_INWATER;
        ent.waterlevel = 1;
        ent.watertype = CONTENTS_LAVA;
        ent.velocity = [10.0, 0.0, 0.0];
        ent.air_finished = 0.0;
        ent.dmgtime = 0.0;
        ent.radsuit_finished = 0.0;
        let mut w = MockWorld::new(CONTENTS_LAVA);
        w.time = 5.0;
        w.frametime = 0.1;
        sv_water_move(&mut w, &mut ent);
        assert!((ent.dmgtime - 5.2).abs() < 1e-6, "{}", ent.dmgtime);
        assert!((ent.velocity[0] - 9.2).abs() < 1e-5, "{:?}", ent.velocity);

        // Слизь с radsuit: dmgtime не трогается.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.flags |= FL_INWATER;
        ent.waterlevel = 1;
        ent.watertype = CONTENTS_SLIME;
        ent.dmgtime = 0.0;
        ent.radsuit_finished = 100.0;
        let mut w = MockWorld::new(CONTENTS_SLIME);
        w.time = 5.0;
        sv_water_move(&mut w, &mut ent);
        assert_eq!(ent.dmgtime, 0.0);

        // Вход в воду: взводится FL_INWATER, dmgtime сброшен в 0 (квирк порядка),
        // звук wade по RNG.
        let mut ent = ent_at([0.0, 0.0, 0.0]);
        ent.waterlevel = 1;
        ent.watertype = CONTENTS_WATER;
        ent.dmgtime = 42.0;
        ent.flags |= FL_WATERJUMP; // чтобы скорость не гасилась
        let mut w = MockWorld::new(CONTENTS_WATER);
        w.time = 5.0;
        w.randoms.push_back(0);
        sv_water_move(&mut w, &mut ent);
        assert_ne!(ent.flags & FL_INWATER, 0);
        assert_eq!(ent.dmgtime, 0.0);
        assert_eq!(w.sounds[0].2, "player/pl_wade1.wav");
    }

    #[test]
    fn valid_edict_helper() {
        assert!(!sv_is_valid_edict(None));
        assert!(sv_is_valid_edict(Some(&EnemyRef { id: 1, origin: VEC3_ORIGIN, valid: true })));
        assert!(!sv_is_valid_edict(Some(&EnemyRef { id: 1, origin: VEC3_ORIGIN, valid: false })));
    }
}
