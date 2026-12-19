//! Port of `xash3d/engine/client/gl_rpart.c` (1789 lines, PASS 1).
//!
//! Particle pool / update physics / spawners / tracer vertex math are REAL
//! and produce [`DrawPrim`] vertex data. OpenGL emission is behind the
//! local [`ParticleGlOps`] trait (neutral no-op default body); the concrete
//! [`RealParticleGl`] emits through libGL FFI (`#[link(name = "GL")]`, in the
//! current GL context owned by the integrator) and [`NoopParticleGl`] is a
//! neutral headless sink; screen-space projection + box culling are behind
//! [`ScreenOps`].
//! Sound / ricochet-sprite side effects are collected as [`SideEffect`]s.
//!
//! Types shared with the rest of the engine are local minimal copies,
//! marked `// dedup:` for central de-duplication later. The C intrusive
//! linked-list pool becomes an index-based (`usize`) intrusive list.

include!("anorms.rs"); // pub const AVERVTEXNORMALS, NUMVERTEXNORMALS (from engine/anorms.h)

pub const SPARK_COLORCOUNT: usize = 9;
pub const TRACER_WIDTH: f32 = 0.5;
pub const SIMSHIFT: i32 = 10;
pub const SPARK_ELECTRIC_MINSPEED: f32 = 64.0;
pub const SPARK_ELECTRIC_MAXSPEED: f32 = 100.0;

pub const RAMP1: [i16; 8] = [0x6f, 0x6d, 0x6b, 0x69, 0x67, 0x65, 0x63, 0x61];
pub const RAMP2: [i16; 8] = [0x6f, 0x6e, 0x6d, 0x6c, 0x6b, 0x6a, 0x68, 0x66];
pub const RAMP3: [i16; 6] = [0x6d, 0x6b, 6, 5, 4, 3];

pub const BOXPNT: [[usize; 4]; 6] = [
    [0, 4, 6, 2], // +X
    [0, 1, 5, 4], // +Y
    [0, 2, 3, 1], // +Z
    [7, 5, 1, 3], // -X
    [7, 3, 2, 6], // -Y
    [7, 6, 4, 5], // -Z
];

/// dedup: `rgb_t` from the engine (3 bytes).
pub type Rgb = [u8; 3];
/// dedup: 256-entry particle palette (`clgame.palette`).
pub type Palette = [[u8; 3]; 256];
/// dedup: `vec3_t`.
pub type Vec3 = [f32; 3];

pub const TRACER_COLORS_DEFAULT: [Rgb; 12] = [
    [255, 255, 255],
    [255, 0, 0],
    [0, 255, 0],
    [0, 0, 255],
    [0, 0, 0], // default, filled from cvars
    [255, 167, 17],
    [255, 130, 90],
    [55, 60, 144],
    [255, 130, 90],
    [255, 140, 90],
    [200, 130, 90],
    [255, 120, 70],
];

pub const SPARK_RAMP: [[u8; 3]; SPARK_COLORCOUNT] = [
    [255, 255, 255],
    [255, 247, 199],
    [255, 243, 147],
    [255, 243, 27],
    [239, 203, 31],
    [223, 171, 39],
    [207, 143, 43],
    [127, 59, 43],
    [35, 19, 7],
];

// ---------------------------------------------------------------------------
// dedup: minimal local copies of engine types
// ---------------------------------------------------------------------------

/// dedup: `ptype_t` from `common/particledef.h` (order preserved).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ParticleType {
    Static = 0,
    Grav,
    SlowGrav,
    Fire,
    Explode,
    Explode2,
    Blob,
    Blob2,
    VoxSlowGrav,
    VoxGrav,
    ClientCustom,
    Tracer,
}

/// dedup: `deathfunc` (`void (*)(particle_t*)`).
pub type DeathFn = fn(&mut Particle);
/// dedup: `callback` (`void (*)(particle_t*, float)`), extended with the
/// frame context and returning the produced draw primitive (in C the
/// built-in callbacks draw directly; user callbacks typically return None
/// after mutating the particle).
pub type CallbackFn = fn(&mut Particle, f32, &FrameCtx<'_>) -> Option<DrawPrim>;

/// dedup: `struct particle_s` from `common/particledef.h`.
/// `next` is an index into the pool instead of a pointer.
#[derive(Debug, Clone)]
pub struct Particle {
    pub org: Vec3,
    pub color: i16,
    pub packed_color: i16,
    pub next: Option<usize>,
    pub vel: Vec3,
    pub ramp: f32,
    pub die: f32,
    pub ptype: ParticleType,
    pub deathfunc: Option<DeathFn>,
    pub callback: Option<CallbackFn>,
    pub context: u8,
}

impl Particle {
    pub fn new() -> Self {
        Self {
            org: [0.0; 3],
            color: 0,
            packed_color: 0,
            next: None,
            vel: [0.0; 3],
            ramp: 0.0,
            die: 0.0,
            ptype: ParticleType::Static,
            deathfunc: None,
            callback: None,
            context: 0,
        }
    }
}
impl Default for Particle {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// vec3 helpers (dedup: VectorAdd/Scale/MA/Normalize/CrossProduct...)
// ---------------------------------------------------------------------------

pub fn v_add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn v_sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn v_scale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
/// `VectorMA(out, scale, a, b)` = `b + a*scale`.
pub fn v_ma(a: Vec3, scale: f32, b: Vec3) -> Vec3 {
    [b[0] + a[0] * scale, b[1] + a[1] * scale, b[2] + a[2] * scale]
}
pub fn v_len(a: Vec3) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
/// `VectorNormalizeLength`: normalizes in place (no-op on zero), returns length.
pub fn v_normalize_len(a: &mut Vec3) -> f32 {
    let len = v_len(*a);
    if len > 0.0 {
        let s = 1.0 / len;
        a[0] *= s;
        a[1] *= s;
        a[2] *= s;
    }
    len
}
/// `VectorNormalize`.
pub fn v_normalize(a: &mut Vec3) {
    v_normalize_len(a);
}
pub fn v_cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn bound<T: PartialOrd + Copy>(min: T, v: T, max: T) -> T {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

// ---------------------------------------------------------------------------
// Color lookup (CL_LookupColor / CL_GetPackedColor)
// ---------------------------------------------------------------------------

/// `COL_SUM(pal, clr)` from the C file.
fn col_sum(pal: i32, clr: i32) -> i32 {
    (pal - clr) * (pal - clr)
}

/// Nearest palette color with the C weights 30/59/11. Returns `best & 255`.
pub fn lookup_color(palette: &Palette, r: u8, g: u8, b: u8) -> i16 {
    let (r, g, b) = (r as i32, g as i32, b as i32);
    let mut best_color: i32 = 0;
    let mut f_min: i32 = 1_000_000;
    for (i, pal) in palette.iter().enumerate() {
        let fi = 30 * col_sum(pal[0] as i32, r)
            + 59 * col_sum(pal[1] as i32, g)
            + 11 * col_sum(pal[2] as i32, b);
        if fi < f_min {
            best_color = i as i32;
            f_min = fi;
        }
    }
    ((best_color & 255) as u16) as i16
}

/// Hardware mode does nothing but zero the packed color.
pub fn get_packed_color(packed: Option<&mut i16>, _color: i16) {
    if let Some(p) = packed {
        *p = 0;
    }
}

// ---------------------------------------------------------------------------
// Draw primitives + GL/screen traits (real GL FFI + neutral sinks)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawPrim {
    pub verts: [Vec3; 4],
    pub texcoords: [[f32; 2]; 4],
    pub color: [u8; 4],
    /// true = `cls.oldParticleImage`, false = `cls.particleImage`.
    pub old_texture: bool,
}

/// GL emission sink (`GL_SetRenderMode`/`GL_Bind`/`pglBegin`..`pglEnd`).
/// The default body is a neutral no-op, so headless/test integrators can
/// implement the trait with an empty body; [`RealParticleGl`] overrides it
/// with real calls into the current GL context.
pub trait ParticleGlOps {
    fn quad(&mut self, _prim: &DrawPrim) {}
}

// ---- real libGL FFI subset (style of batches/W3-B003 `RealGl`) ----
//
// Only the GL 1.x calls `CL_UpdateParticle`/`CL_DrawTracer` make through
// `pgl*`/`GL_Bind`/`GL_SetRenderMode`, declared by hand and linked against
// the system libGL (`#[link(name = "GL")]`); no external crates. This crate
// creates no GL context: the integrator owns the current context (like the
// `pgl*` function pointers in `gl_dynamic.h`) and sets the texture handles
// below from `cls.particleImage`/`cls.oldParticleImage`.
pub const GL_QUADS: u32 = 0x0007;
pub const GL_TEXTURE: u32 = 0x1702;
pub const GL_TEXTURE_ENV: u32 = 0x2300;
pub const GL_TEXTURE_ENV_MODE: u32 = 0x2200;
pub const GL_MODULATE: i32 = 0x2100;
pub const GL_BLEND: u32 = 0x0BE2;
pub const GL_ALPHA_TEST: u32 = 0x0BC0;
pub const GL_SRC_ALPHA: u32 = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;

#[link(name = "GL")]
extern "C" {
    fn glTexEnvi(target: u32, pname: u32, param: i32);
    fn glEnable(cap: u32);
    fn glDisable(cap: u32);
    fn glBlendFunc(src: u32, dst: u32);
    fn glBindTexture(target: u32, texture: u32);
    fn glColor4ub(r: u8, g: u8, b: u8, a: u8);
    fn glBegin(mode: u32);
    fn glTexCoord2f(s: f32, t: f32);
    fn glVertex3fv(v: *const f32);
    fn glEnd();
    fn glGetError() -> u32;
}

/// Real GL emission: per quad, the `kRenderTransTexture` state subset of
/// `GL_SetRenderMode` (`gl_backend.c`: tex-env MODULATE, blend on with
/// `SRC_ALPHA/ONE_MINUS_SRC_ALPHA`, alpha test off), then `glColor4ub`,
/// `glBindTexture` with the particle (or old-particle) texture selected by
/// [`DrawPrim::old_texture`], and one `GL_QUADS` begin/end with the prim's
/// texcoords/verts — mirroring `gl_rpart.c` `CL_UpdateParticle` (:505-525).
/// Requires a current GL context; `0` texture handles mean "unbound".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RealParticleGl {
    /// `cls.particleImage` texnum (`r_oldparticles != 1`, tracers).
    pub particle_texture: u32,
    /// `cls.oldParticleImage` texnum (`r_oldparticles == 1`).
    pub old_particle_texture: u32,
}

impl RealParticleGl {
    pub fn new(particle_texture: u32, old_particle_texture: u32) -> Self {
        Self {
            particle_texture,
            old_particle_texture,
        }
    }

    /// Texture `quad` binds for `prim` (pure; no GL call).
    pub fn texture_for(&self, prim: &DrawPrim) -> u32 {
        if prim.old_texture {
            self.old_particle_texture
        } else {
            self.particle_texture
        }
    }

    /// `glGetError()` of the current context (0 = `GL_NO_ERROR`).
    pub fn get_error(&self) -> u32 {
        unsafe { glGetError() }
    }
}

impl Default for RealParticleGl {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl ParticleGlOps for RealParticleGl {
    fn quad(&mut self, prim: &DrawPrim) {
        unsafe {
            glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE);
            glEnable(GL_BLEND);
            glDisable(GL_ALPHA_TEST);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glColor4ub(prim.color[0], prim.color[1], prim.color[2], prim.color[3]);
            glBindTexture(GL_TEXTURE, self.texture_for(prim));
            glBegin(GL_QUADS);
            for i in 0..4 {
                glTexCoord2f(prim.texcoords[i][0], prim.texcoords[i][1]);
                glVertex3fv(prim.verts[i].as_ptr());
            }
            glEnd();
        }
    }
}

/// Neutral headless sink: accepts quads and discards them (trait default).
pub struct NoopParticleGl;
impl ParticleGlOps for NoopParticleGl {}

/// Legacy name kept for API compatibility; delegates to a default
/// [`RealParticleGl`] (texture handles 0/unbound). Prefer
/// [`RealParticleGl::new`] with the integrator's particle textures.
pub struct TodoParticleGl;
impl ParticleGlOps for TodoParticleGl {
    fn quad(&mut self, prim: &DrawPrim) {
        RealParticleGl::default().quad(prim)
    }
}

pub fn emit_prims<G: ParticleGlOps>(prims: &[DrawPrim], gl: &mut G) {
    for p in prims {
        gl.quad(p);
    }
}

/// Screen projection + box culling (`TriWorldToScreen`, `R_CullBox`).
pub trait ScreenOps {
    fn world_to_screen(&self, p: Vec3) -> Vec3;
    /// true = culled (outside frustum).
    fn cull_box(&self, mins: Vec3, maxs: Vec3, clip_flags: u32) -> bool;
}

/// Placeholder projection (identity, never culls) — NOT the real camera;
/// production code must inject the renderer's screen ops via [`FrameCtx`].
pub struct IdentityScreenOps;
impl ScreenOps for IdentityScreenOps {
    fn world_to_screen(&self, p: Vec3) -> Vec3 {
        p
    }
    fn cull_box(&self, _mins: Vec3, _maxs: Vec3, _clip_flags: u32) -> bool {
        false
    }
}

/// Per-frame context replacing the C globals (`cl.time`, `RI.*`,
/// `clgame.palette`, `movevars.gravity`, tracer cvars).
pub struct FrameCtx<'a> {
    pub time: f32,
    pub gravity: f32,
    pub palette: &'a Palette,
    pub view_org: Vec3,
    pub vright: Vec3,
    pub vup: Vec3,
    pub clip_flags: u32,
    pub tracer_alpha: f32,
    pub tracer_speed: f32,
    pub screen: &'a dyn ScreenOps,
}

/// Non-GL side effects of spawners (sound / sprite), collected for the caller.
#[derive(Debug, Clone, PartialEq)]
pub enum SideEffect {
    /// `S_RegisterSound("weapons/explode3.wav")` + `S_StartSound(org, CHAN_AUTO, VOL_NORM, ATTN_NORM, PITCH_NORM, 0)`
    ExplosionSound(Vec3),
    /// `CL_RicochetSprite(pos, model, 0.0, life)`
    RicochetSprite { pos: Vec3, life: f32, model: &'static str },
}

/// Tracer cvars (`tracerred`..`traceroffset`) with defaults from CL_InitParticles.
#[derive(Debug, Clone, Copy)]
pub struct TracerCvars {
    pub red: f32,
    pub green: f32,
    pub blue: f32,
    pub alpha: f32,
    pub speed: f32,
    pub length: f32,
    pub offset: f32,
    pub red_modified: bool,
    pub green_modified: bool,
    pub blue_modified: bool,
}
impl Default for TracerCvars {
    fn default() -> Self {
        Self {
            red: 0.8,
            green: 0.8,
            blue: 0.4,
            alpha: 0.5,
            speed: 6000.0,
            length: 0.8,
            offset: 30.0,
            red_modified: false,
            green_modified: false,
            blue_modified: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Particle system (pool + lists + spawners)
// ---------------------------------------------------------------------------

pub struct ParticleSystem {
    pub particles: Vec<Particle>,
    pub free_head: Option<usize>,
    pub active_head: Option<usize>,
    /// `cl.time` / `cl.oldtime`.
    pub time: f32,
    pub oldtime: f32,
    /// `cl_draw_particles` cvar.
    pub draw_enabled: bool,
    /// `CL_IsInGame()`.
    pub in_game: bool,
    /// `r_oldparticles` cvar (texture choice + bullet impact branch).
    pub old_particles: bool,
    /// `r_stats.c_particle_count` (per draw_particles call).
    pub particle_count: u64,
    /// Number of times the free list ran dry (`MsgDev "Overflow %d particles"`).
    pub overflow_count: u64,
    /// `static int framecount` in CL_DrawParticles -> now a field.
    last_framecount: i32,
    has_framecount: bool,
    /// `static int tracercount` in CL_RocketTrail -> now a field.
    pub tracercount: i32,
    pub avelocities: Vec<Vec3>,
    pub tracer_colors: [Rgb; 12],
    pub tracer_cvars: TracerCvars,
    pub side_effects: Vec<SideEffect>,
    /// `RI.vieworg/vforward/vright/vup/clipFlags` (set by draw_particles_external).
    pub view_org: Vec3,
    pub vforward: Vec3,
    pub vright: Vec3,
    pub vup: Vec3,
    pub clip_flags: u32,
    /// Gravity from `clgame.movevars.gravity` used by draw_particles.
    pub gravity: f32,
    rng_state: u64,
}

impl ParticleSystem {
    /// `CL_InitParticles` (pool alloc + clear + avelocities + tracer cvars;
    /// the `Cvar_Get`/`Mem_Alloc` sides are plain values here).
    pub fn new(max_particles: usize, rng_seed: u64) -> Self {
        let mut sys = Self {
            particles: vec![Particle::new(); max_particles],
            free_head: None,
            active_head: None,
            time: 0.0,
            oldtime: 0.0,
            draw_enabled: true,
            in_game: true,
            old_particles: false,
            particle_count: 0,
            overflow_count: 0,
            last_framecount: -1,
            has_framecount: false,
            tracercount: 0,
            avelocities: vec![[0.0; 3]; NUMVERTEXNORMALS],
            tracer_colors: TRACER_COLORS_DEFAULT,
            tracer_cvars: TracerCvars::default(),
            side_effects: Vec::new(),
            view_org: [0.0; 3],
            vforward: [1.0, 0.0, 0.0],
            vright: [0.0, 1.0, 0.0],
            vup: [0.0, 0.0, 1.0],
            clip_flags: 0,
            gravity: 800.0,
            rng_state: if rng_seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { rng_seed },
        };
        sys.clear_particles();
        for i in 0..NUMVERTEXNORMALS {
            for j in 0..3 {
                let v = sys.rand_long(0, 255) as f32 * 0.01f32;
                sys.avelocities[i][j] = v;
            }
        }
        sys
    }

    /// `CL_ClearParticles`.
    pub fn clear_particles(&mut self) {
        if self.particles.is_empty() {
            self.free_head = None;
            self.active_head = None;
            return;
        }
        self.free_head = Some(0);
        self.active_head = None;
        let n = self.particles.len();
        for i in 0..n - 1 {
            self.particles[i].next = Some(i + 1);
        }
        self.particles[n - 1].next = None;
    }

    /// `CL_FreeParticles` (drops the pool; system unusable until re-newed).
    pub fn free_particles(&mut self) {
        self.particles.clear();
        self.free_head = None;
        self.active_head = None;
    }

    pub fn max_particles(&self) -> usize {
        self.particles.len()
    }

    pub fn active_count(&self) -> usize {
        let mut n = 0;
        let mut cur = self.active_head;
        while let Some(i) = cur {
            n += 1;
            cur = self.particles[i].next;
        }
        n
    }

    pub fn free_count(&self) -> usize {
        let mut n = 0;
        let mut cur = self.free_head;
        while let Some(i) = cur {
            n += 1;
            cur = self.particles[i].next;
        }
        n
    }

    /// `CL_FreeParticle` combined with the unlink its only C call sites do.
    ///
    /// In C, `CL_FreeParticle` itself only runs `deathfunc` and pushes onto
    /// the free list; the two call sites in `CL_DrawParticles` first unlink
    /// the particle from the active list (`cl_active_particles = kill->next`
    /// for the head, `p->next = kill->next` otherwise). The combined effect
    /// is a move active -> free. This public Rust entry point performs that
    /// whole move (unlink search is a no-op if the caller already unlinked,
    /// as the draw sweep does via [`Self::free_particle_after_unlink`]).
    /// Without the unlink, a direct free corrupts the shared intrusive
    /// `next` chain: `active_count` double-counts and the next alloc of the
    /// freed slot creates an active-list cycle.
    pub fn free_particle(&mut self, idx: usize) {
        self.unlink_from_active(idx);
        self.free_particle_after_unlink(idx);
    }

    /// Splice `idx` out of the active list if present (bounded walk, so a
    /// pre-corrupted cycle cannot hang the search).
    fn unlink_from_active(&mut self, idx: usize) {
        let mut prev: Option<usize> = None;
        let mut cur = self.active_head;
        let mut remaining = self.particles.len() + 1;
        while let Some(c) = cur {
            if remaining == 0 {
                break;
            }
            remaining -= 1;
            let next = self.particles[c].next;
            if c == idx {
                match prev {
                    Some(p) => self.particles[p].next = next,
                    None => self.active_head = next,
                }
                return;
            }
            prev = Some(c);
            cur = next;
        }
    }

    /// `CL_FreeParticle` proper: deathfunc runs first, then push to free list.
    /// Callers must have already unlinked the particle from the active list.
    fn free_particle_after_unlink(&mut self, idx: usize) {
        if let Some(df) = self.particles[idx].deathfunc {
            df(&mut self.particles[idx]);
        }
        self.particles[idx].next = self.free_head;
        self.free_head = Some(idx);
    }

    /// Pop from the free list onto the active list head (no gates).
    fn take_free(&mut self) -> Option<usize> {
        let p = self.free_head?;
        self.free_head = self.particles[p].next;
        self.particles[p].next = self.active_head;
        self.active_head = Some(p);
        Some(p)
    }

    /// `CL_AllocParticle`. NOTE divergence: C leaves stale fields (color,
    /// context, deathfunc, callback when NULL) on reused slots; Rust fully
    /// resets the particle for safety/determinism.
    pub fn alloc_particle(&mut self, callback: Option<CallbackFn>) -> Option<usize> {
        if !self.draw_enabled {
            return None;
        }
        if !self.in_game {
            return None;
        }
        let p = match self.take_free() {
            Some(p) => p,
            None => {
                self.overflow_count += 1;
                return None;
            }
        };
        let pt = self.particles[p].clone_reset(callback);
        let _ = pt;
        let time = self.time;
        let part = &mut self.particles[p];
        part.org = [0.0; 3];
        part.vel = [0.0; 3];
        part.color = 0;
        part.packed_color = 0;
        part.ramp = 0.0;
        part.die = time;
        part.context = 0;
        part.deathfunc = None;
        part.callback = callback;
        part.ptype = if callback.is_some() {
            ParticleType::ClientCustom
        } else {
            ParticleType::Static
        };
        Some(p)
    }

    pub fn particle(&self, idx: usize) -> &Particle {
        &self.particles[idx]
    }
    pub fn particle_mut(&mut self, idx: usize) -> &mut Particle {
        &mut self.particles[idx]
    }

    // -- RNG: owned xorshift64*, replacing libc rand()/Com_Random* calls ---
    fn next_rand_u32(&mut self) -> u32 {
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    fn rand_unit(&mut self) -> f32 {
        ((self.next_rand_u32() >> 8) as f32) / 16_777_216.0
    }
    /// libc `rand() % n` analogue.
    pub fn rand_mod(&mut self, n: i32) -> i32 {
        if n <= 0 {
            return 0;
        }
        (self.next_rand_u32() % n as u32) as i32
    }
    /// `rand() & mask` analogue (returns masked bits).
    pub fn rand_bitmask(&mut self, mask: u32) -> u32 {
        self.next_rand_u32() & mask
    }
    /// `Com_RandomLong(min, max)` (inclusive both ends).
    pub fn rand_long(&mut self, min: i64, max: i64) -> i64 {
        if max <= min {
            return min;
        }
        let span = (max - min + 1) as f32;
        let v = min + (self.rand_unit() * span) as i64;
        v.min(max)
    }
    /// `Com_RandomFloat(min, max)`.
    pub fn rand_float(&mut self, min: f32, max: f32) -> f32 {
        min + self.rand_unit() * (max - min)
    }

    fn explosion_sound(&mut self, org: Vec3) {
        self.side_effects.push(SideEffect::ExplosionSound(org));
    }

    pub fn take_side_effects(&mut self) -> Vec<SideEffect> {
        std::mem::take(&mut self.side_effects)
    }

    // -----------------------------------------------------------------------
    // Spawners (all REAL; indices instead of pointers)
    // -----------------------------------------------------------------------

    /// `CL_EntityParticles` — EF_BRIGHTFIELD shell around `ent->origin`.
    pub fn entity_particles(&mut self, origin: Vec3) {
        for i in 0..NUMVERTEXNORMALS {
            let Some(p) = self.alloc_particle(None) else { return };
            let (sy, cy) = sin_cos(self.time * self.avelocities[i][0]);
            let (sp, cp) = sin_cos(self.time * self.avelocities[i][1]);
            let (_sr, _cr) = sin_cos(self.time * self.avelocities[i][2]);
            let forward = [cp * cy, cp * sy, -sp];
            let part = &mut self.particles[p];
            part.die += 0.01;
            part.color = 111;
            part.ptype = ParticleType::Explode;
            for j in 0..3 {
                part.org[j] = origin[j] + AVERVTEXNORMALS[i][j] * 64.0 + forward[j] * 16.0;
            }
        }
    }

    /// `CL_ParticleExplosion`.
    pub fn particle_explosion(&mut self, org: Vec3) {
        self.explosion_sound(org);
        for i in 0..1024 {
            let Some(p) = self.alloc_particle(None) else { return };
            let ramp = self.rand_bitmask(3) as f32;
            let part = &mut self.particles[p];
            part.die += 5.0;
            part.color = RAMP1[0];
            part.ramp = ramp;
            part.ptype = if i & 1 != 0 {
                ParticleType::Explode
            } else {
                ParticleType::Explode2
            };
            // C duplicates the org/vel loop per branch; values are identical.
            drop(part);
            self.fill_explosion_org_vel(p, org);
        }
    }

    fn fill_explosion_org_vel(&mut self, p: usize, org: Vec3) {
        let mut o = [0.0f32; 3];
        let mut v = [0.0f32; 3];
        for j in 0..3 {
            o[j] = org[j] + (self.rand_mod(32) - 16) as f32;
            v[j] = (self.rand_mod(512) - 256) as f32;
        }
        self.particles[p].org = o;
        self.particles[p].vel = v;
    }

    /// `CL_ParticleExplosion2`. Divergence: `color_length == 0` would be a
    /// C divide-by-zero; Rust falls back to `color_start`.
    pub fn particle_explosion2(&mut self, org: Vec3, color_start: i16, color_length: i16) {
        self.explosion_sound(org);
        let mut color_mod: i32 = 0;
        for _ in 0..512 {
            let Some(p) = self.alloc_particle(None) else { return };
            let color = if color_length != 0 {
                color_start as i32 + (color_mod % color_length as i32)
            } else {
                color_start as i32
            };
            color_mod += 1;
            self.particles[p].die += 0.3;
            self.particles[p].color = color as i16;
            self.particles[p].ptype = ParticleType::Blob;
            self.fill_explosion_org_vel(p, org);
        }
    }

    /// `CL_BlobExplosion`.
    pub fn blob_explosion(&mut self, org: Vec3) {
        self.explosion_sound(org);
        for i in 0..1024 {
            let Some(p) = self.alloc_particle(None) else { return };
            let life_extra = (self.rand_bitmask(8) as f32) * 0.05;
            let (ptype, base) = if i & 1 != 0 {
                (ParticleType::Explode, 66)
            } else {
                (ParticleType::Explode2, 150)
            };
            let color = (base + self.rand_mod(6)) as i16;
            let part = &mut self.particles[p];
            part.die += 1.0 + life_extra;
            part.ptype = ptype;
            part.color = color;
            drop(part);
            self.fill_explosion_org_vel(p, org);
        }
    }

    /// `CL_RunParticleEffect` (count == 1024 is the rocket-explode hack).
    pub fn run_particle_effect(&mut self, org: Vec3, dir: Vec3, color: i32, count: i32) {
        if count == 1024 {
            self.particle_explosion(org);
            return;
        }
        for _ in 0..count.max(0) {
            let Some(p) = self.alloc_particle(None) else { return };
            let die_inc = 0.1 * (self.rand_mod(5) as f32);
            let col = (color & !7) + (self.rand_bitmask(7) as i32);
            let mut o = [0.0f32; 3];
            for j in 0..3 {
                o[j] = org[j] + (self.rand_bitmask(15) as f32 - 8.0);
            }
            let part = &mut self.particles[p];
            part.die += die_inc;
            part.color = col as i16;
            part.ptype = ParticleType::SlowGrav;
            part.org = o;
            part.vel = v_scale(dir, 15.0);
        }
    }

    /// `CL_Blood`.
    pub fn blood(&mut self, org: Vec3, dir: Vec3, pcolor: i16, speed: i32) {
        for _ in 0..(speed * 20).max(0) {
            let Some(p) = self.alloc_particle(None) else { return };
            let die_inc = self.rand_float(0.1, 0.5);
            let mut o = [0.0f32; 3];
            for j in 0..3 {
                o[j] = org[j] + self.rand_float(-8.0, 8.0);
            }
            let part = &mut self.particles[p];
            part.die += die_inc;
            part.ptype = ParticleType::SlowGrav;
            part.color = pcolor;
            part.org = o;
            part.vel = v_scale(dir, speed as f32);
        }
    }

    /// `CL_BloodStream` (including the speedCopy mutation quirks).
    pub fn blood_stream(&mut self, org: Vec3, dir: Vec3, pcolor: i16, speed: i32) {
        let mut arc = 0.05f32;
        let mut speed_copy: i32 = speed;
        for _ in 0..100 {
            let Some(p) = self.alloc_particle(None) else { return };
            let color = pcolor + self.rand_long(0, 9) as i16;
            let mut dc = dir;
            dc[2] -= arc;
            let time = self.time;
            let part = &mut self.particles[p];
            part.die = time + 2.0;
            part.color = color;
            part.ptype = ParticleType::VoxGrav;
            part.org = org;
            part.vel = v_scale(dc, speed_copy as f32);
            arc -= 0.005;
        }
        arc = 0.075;
        let mut count = 0;
        while count < speed / 5 {
            let Some(p) = self.alloc_particle(None) else { return };
            let color = pcolor + self.rand_long(0, 9) as i16;
            let time = self.time;
            {
                let part = &mut self.particles[p];
                part.die = time + 3.0;
                part.color = color;
                part.ptype = ParticleType::VoxSlowGrav;
                part.org = org;
            }
            let mut dc = dir;
            dc[2] -= arc;
            arc -= 0.005;
            let mut num = self.rand_float(0.0, 1.0);
            speed_copy = (speed as f32 * num) as i32;
            num *= 1.7;
            dc = v_scale(dc, num);
            self.particles[p].vel = v_scale(dc, speed_copy as f32);
            for _ in 0..2 {
                let Some(p2) = self.alloc_particle(None) else { return };
                let color2 = pcolor + self.rand_long(0, 9) as i16;
                let mut o = [0.0f32; 3];
                for j in 0..3 {
                    o[j] = org[j] + self.rand_float(-1.0, 1.0);
                }
                let mut dc2 = dir;
                dc2[2] -= arc;
                let dc2 = v_scale(dc2, num);
                let time2 = self.time;
                let part = &mut self.particles[p2];
                part.die = time2 + 3.0;
                part.color = color2;
                part.ptype = ParticleType::VoxSlowGrav;
                part.org = o;
                part.vel = v_scale(dc2, speed_copy as f32);
            }
            count += 1;
        }
    }

    fn splash_grid(&mut self, org: Vec3, range: i32, step: i32, color_base: i32, color_mask: u32, life_base: f32, extra_z_step: Option<(i32, i32)>) {
        // Shared core of CL_LavaSplash / CL_ParticleBurst / CL_TeleportSplash.
        let mut i = -range;
        while i < range {
            let mut j = -range;
            while j < range {
                let ks: Vec<i32> = match extra_z_step {
                    Some((k0, k1)) => (k0..k1).step_by(step.max(1) as usize).collect(),
                    None => vec![0],
                };
                for &k in &ks {
                    let Some(p) = self.alloc_particle(None) else { return };
                    let die_inc = life_base + (self.rand_bitmask(31) as f32) * 0.02;
                    let color = (color_base + self.rand_bitmask(color_mask) as i32) as i16;
                    let (dir_raw, org_off) = if let Some(_) = extra_z_step {
                        (
                            [j as f32 * 8.0, i as f32 * 8.0, k as f32 * 8.0],
                            [i as f32 + self.rand_bitmask(3) as f32, j as f32 + self.rand_bitmask(3) as f32, k as f32 + self.rand_bitmask(3) as f32],
                        )
                    } else {
                        (
                            [j as f32 * 8.0 + self.rand_bitmask(7) as f32, i as f32 * 8.0 + self.rand_bitmask(7) as f32, 256.0],
                            [j as f32 * 8.0 + self.rand_bitmask(7) as f32, i as f32 * 8.0 + self.rand_bitmask(7) as f32, self.rand_bitmask(63) as f32],
                        )
                    };
                    let _ = die_inc;
                    let mut dir = dir_raw;
                    v_normalize(&mut dir);
                    let vel_mag = 50.0 + self.rand_bitmask(63) as f32;
                    let part = &mut self.particles[p];
                    // die/color were drawn from rng above in C order-ish; org differs per caller (see wrappers)
                    part.ptype = ParticleType::SlowGrav;
                    part.color = color;
                    part.org = v_add(org, org_off);
                    part.vel = v_scale(dir, vel_mag);
                    // die += drawn below via stored value
                    part.die += die_inc;
                }
                j += step;
            }
            i += step;
        }
    }

    /// `CL_LavaSplash`.
    pub fn lava_splash(&mut self, org: Vec3) {
        self.splash_grid(org, 16, 1, 224, 7, 2.0, None);
    }

    /// `CL_ParticleBurst` (color is fixed, no rand mask on color).
    pub fn particle_burst(&mut self, org: Vec3, size: i32, color: i16, life: f32) {
        // Faithful separate loop (C particle_burst fixes p->color = color).
        for i in -size..size {
            for j in -size..size {
                let Some(p) = self.alloc_particle(None) else { return };
                let die_inc = life + (self.rand_bitmask(31) as f32) * 0.02;
                let mut o = [0.0f32; 3];
                let mut dir = [0.0f32; 3];
                dir[0] = j as f32 * 8.0 + self.rand_bitmask(7) as f32;
                dir[1] = i as f32 * 8.0 + self.rand_bitmask(7) as f32;
                dir[2] = 256.0;
                o[0] = org[0] + dir[0];
                o[1] = org[1] + dir[1];
                o[2] = org[2] + self.rand_bitmask(63) as f32;
                v_normalize(&mut dir);
                let vel_mag = 50.0 + self.rand_bitmask(63) as f32;
                let part = &mut self.particles[p];
                part.die += die_inc;
                part.color = color;
                part.ptype = ParticleType::SlowGrav;
                part.org = o;
                part.vel = v_scale(dir, vel_mag);
            }
        }
    }

    /// `CL_TeleportSplash` (grid step 4 in all axes).
    pub fn teleport_splash(&mut self, org: Vec3) {
        let mut i = -16;
        while i < 16 {
            let mut j = -16;
            while j < 16 {
                let mut k = -24;
                while k < 32 {
                    let Some(p) = self.alloc_particle(None) else { return };
                    let die_inc = 0.2 + (self.rand_bitmask(7) as f32) * 0.02;
                    let color = (7 + self.rand_bitmask(7)) as i16;
                    let mut dir = [j as f32 * 8.0, i as f32 * 8.0, k as f32 * 8.0];
                    let mut o = [0.0f32; 3];
                    o[0] = org[0] + i as f32 + self.rand_bitmask(3) as f32;
                    o[1] = org[1] + j as f32 + self.rand_bitmask(3) as f32;
                    o[2] = org[2] + k as f32 + self.rand_bitmask(3) as f32;
                    v_normalize(&mut dir);
                    let vel_mag = 50.0 + self.rand_bitmask(63) as f32;
                    let part = &mut self.particles[p];
                    part.die += die_inc;
                    part.color = color;
                    part.ptype = ParticleType::SlowGrav;
                    part.org = o;
                    part.vel = v_scale(dir, vel_mag);
                    k += 4;
                }
                j += 4;
            }
            i += 4;
        }
    }

    /// `CL_RocketTrail`; `start` is advanced along the (normalized) direction
    /// exactly like the C `vec3_t start` by-pointer parameter.
    pub fn rocket_trail(&mut self, start: &mut Vec3, end: Vec3, trail_type_in: i32) {
        let mut vec = v_sub(end, *start);
        let mut len = v_normalize_len(&mut vec);
        let (dec, mut trail_type) = if trail_type_in < 128 {
            (3.0f32, trail_type_in)
        } else {
            (1.0f32, trail_type_in - 128)
        };
        while len > 0.0 {
            len -= dec;
            let Some(p) = self.alloc_particle(None) else { return };
            self.particles[p].die += 2.0;
            match trail_type {
                0 => {
                    let ramp = self.rand_bitmask(3) as f32;
                    let color = RAMP3[ramp as usize];
                    let o = self.jitter_org(*start, 6, 3);
                    let part = &mut self.particles[p];
                    part.ramp = ramp;
                    part.color = color;
                    part.ptype = ParticleType::Fire;
                    part.org = o;
                }
                1 => {
                    let ramp = (self.rand_bitmask(3) + 2) as f32;
                    let color = RAMP3[ramp as usize];
                    let o = self.jitter_org(*start, 6, 3);
                    let part = &mut self.particles[p];
                    part.ramp = ramp;
                    part.color = color;
                    part.ptype = ParticleType::Fire;
                    part.org = o;
                }
                2 => {
                    let color = (67 + self.rand_bitmask(3)) as i16;
                    let o = self.jitter_org(*start, 6, 3);
                    let part = &mut self.particles[p];
                    part.ptype = ParticleType::Grav;
                    part.color = color;
                    part.org = o;
                }
                3 | 5 => {
                    self.particles[p].die += 0.5;
                    self.particles[p].ptype = ParticleType::Static;
                    let tc = self.tracercount;
                    self.particles[p].color = if trail_type == 3 {
                        (52 + ((tc & 4) << 1)) as i16
                    } else {
                        (230 + ((tc & 4) << 1)) as i16
                    };
                    self.tracercount += 1;
                    let tc = self.tracercount;
                    let part = &mut self.particles[p];
                    part.org = *start;
                    if tc & 1 != 0 {
                        part.vel[0] = 30.0 * vec[1];
                        part.vel[1] = 30.0 * -vec[0];
                    } else {
                        part.vel[0] = 30.0 * -vec[1];
                        part.vel[1] = 30.0 * vec[0];
                    }
                }
                4 => {
                    let color = (67 + self.rand_bitmask(3)) as i16;
                    let o = self.jitter_org(*start, 6, 3);
                    let part = &mut self.particles[p];
                    part.ptype = ParticleType::Grav;
                    part.color = color;
                    part.org = o;
                    len -= 3.0;
                }
                6 => {
                    let color = (9 * 16 + 8 + self.rand_bitmask(3)) as i16;
                    let mut o = [0.0f32; 3];
                    for j in 0..3 {
                        o[j] = start[j] + (self.rand_bitmask(15) as f32 - 8.0);
                    }
                    let part = &mut self.particles[p];
                    part.color = color;
                    part.ptype = ParticleType::Static;
                    part.die += 0.3;
                    part.org = o;
                }
                _ => {}
            }
            *start = v_add(*start, vec);
        }
        let _ = &mut trail_type;
    }

    fn jitter_org(&mut self, start: Vec3, modulo: i32, minus: i32) -> Vec3 {
        let mut o = [0.0f32; 3];
        for j in 0..3 {
            o[j] = start[j] + (self.rand_mod(modulo) - minus) as f32;
        }
        o
    }

    /// `CL_DrawLine` (internal in C).
    pub fn draw_line(&mut self, start: Vec3, end: Vec3, pcolor: i16, life: f32, gap: f32) {
        let mut diff = v_sub(end, start);
        let len = v_normalize_len(&mut diff);
        let mut curdist = 0.0f32;
        while curdist <= len {
            let Some(p) = self.alloc_particle(None) else { return };
            let part = &mut self.particles[p];
            for i in 0..3 {
                part.org[i] = start[i] + curdist * diff[i];
            }
            part.color = pcolor;
            part.ptype = ParticleType::Static;
            part.die += life;
            curdist += gap;
        }
    }

    /// `CL_DrawRectangle` (not exported in C header use here, ports as-is).
    pub fn draw_rectangle(&mut self, tl: Vec3, bl: Vec3, tr: Vec3, br: Vec3, pcolor: i16, life: f32) {
        self.draw_line(tl, bl, pcolor, life, 2.0);
        self.draw_line(bl, br, pcolor, life, 2.0);
        self.draw_line(br, tr, pcolor, life, 2.0);
        self.draw_line(tr, tl, pcolor, life, 2.0);
    }

    /// `CL_ParticleLine`.
    pub fn particle_line(&mut self, start: Vec3, end: Vec3, r: u8, g: u8, b: u8, life: f32, palette: &Palette) {
        let pcolor = lookup_color(palette, r, g, b);
        self.draw_line(start, end, pcolor, life, 2.0);
    }

    /// `CL_ParticleBox` (corner table `BOXPNT`, C argument order preserved).
    pub fn particle_box(&mut self, mins: Vec3, maxs: Vec3, r: u8, g: u8, b: u8, life: f32, palette: &Palette) {
        let col = lookup_color(palette, r, g, b);
        let mut p = [[0.0f32; 3]; 8];
        for i in 0..8 {
            p[i][0] = if i & 1 != 0 { mins[0] } else { maxs[0] };
            p[i][1] = if i & 2 != 0 { mins[1] } else { maxs[1] };
            p[i][2] = if i & 4 != 0 { mins[2] } else { maxs[2] };
        }
        for i in 0..6 {
            let b = BOXPNT[i];
            self.draw_rectangle(p[b[1]], p[b[0]], p[b[2]], p[b[3]], col, life);
        }
    }

    /// `CL_ShowLine`.
    pub fn show_line(&mut self, start: Vec3, end: Vec3, palette: &Palette) {
        let pcolor = lookup_color(palette, 192, 0, 0);
        self.draw_line(start, end, pcolor, 30.0, 5.0);
    }

    /// `CL_SparkleTracer` (allocates with the spark-tracer callback).
    pub fn sparkle_tracer(&mut self, pos: Vec3, dir: Vec3, vel: f32, palette: &Palette) {
        let Some(p) = self.alloc_particle(Some(spark_tracer_draw)) else { return };
        let die_inc = self.rand_float(0.45, 0.7);
        let ramp = self.rand_float(0.07, 0.08);
        let c = self.tracer_colors[5];
        let color = lookup_color(palette, c[0], c[1], c[2]);
        let part = &mut self.particles[p];
        part.org = pos;
        part.die += die_inc;
        part.color = color;
        part.ramp = ramp;
        part.ptype = ParticleType::Tracer;
        part.vel = v_scale(dir, vel);
    }

    /// `CL_BulletImpactParticles`.
    pub fn bullet_impact_particles(&mut self, org: Vec3, palette: &Palette) {
        let mut pos = [0.0f32; 3];
        for j in 0..3 {
            pos[j] = org[j] + self.rand_float(-2.0, 2.0);
        }
        for _ in 0..8 {
            let mut dir = [0.0f32; 3];
            for j in 0..3 {
                dir[j] = self.rand_float(-1.0, 1.0);
            }
            let vel = self.rand_float(SPARK_ELECTRIC_MINSPEED, SPARK_ELECTRIC_MAXSPEED);
            self.sparkle_tracer(pos, dir, vel, palette);
        }
        for _ in 0..12 {
            let Some(p) = self.alloc_particle(None) else { return };
            let color = if self.old_particles {
                let grey = ((self.rand_mod(3) + 1) * 32) as u8;
                lookup_color(palette, grey, grey, grey)
            } else {
                0
            };
            let mut o = [0.0f32; 3];
            let mut v = [0.0f32; 3];
            for j in 0..3 {
                o[j] = org[j] + self.rand_float(-2.0, 3.0);
                v[j] = self.rand_float(-70.0, 70.0);
            }
            let part = &mut self.particles[p];
            part.die += 1.0;
            part.color = color;
            part.ptype = ParticleType::Grav;
            part.org = o;
            part.vel = v;
        }
    }

    /// `CL_FlickerParticles`.
    pub fn flicker_particles(&mut self, org: Vec3) {
        for _ in 0..16 {
            let Some(p) = self.alloc_particle(None) else { return };
            let die_inc = self.rand_float(0.5, 2.0);
            let mut o = [0.0f32; 3];
            for j in 0..3 {
                o[j] = org[j] + self.rand_float(-32.0, 32.0);
            }
            let vz = self.rand_float(64.0, 100.0);
            let part = &mut self.particles[p];
            part.die += die_inc;
            part.ptype = ParticleType::Blob;
            part.org = o;
            part.vel[2] = vz;
        }
    }

    /// `CL_DebugParticle`.
    pub fn debug_particle(&mut self, pos: Vec3, r: u8, g: u8, b: u8, palette: &Palette) {
        let Some(p) = self.alloc_particle(None) else { return };
        let part = &mut self.particles[p];
        part.org = pos;
        part.die += 10.0;
        part.color = lookup_color(palette, r, g, b);
    }

    /// `CL_StreakTracer`. C compares `colorIndex > 12` (count, not count-1);
    /// index 12 would read out of bounds in C — Rust treats any out-of-range
    /// index as raw clamped color (noted divergence).
    pub fn streak_tracer(&mut self, pos: Vec3, velocity: Vec3, color_index: i32, palette: &Palette) {
        let Some(p) = self.alloc_particle(Some(spark_tracer_draw)) else { return };
        let color = self.tracer_color_or_raw(color_index, palette);
        let die_inc = self.rand_float(0.5, 1.0);
        let ramp = self.rand_float(0.05, 0.08);
        let part = &mut self.particles[p];
        part.color = color;
        part.die += die_inc;
        part.vel = velocity;
        part.org = pos;
        part.ramp = ramp;
        part.ptype = ParticleType::Tracer;
    }

    fn tracer_color_or_raw(&self, color_index: i32, palette: &Palette) -> i16 {
        if color_index > self.tracer_colors.len() as i32 {
            bound(0, color_index, 255) as i16
        } else if (0..self.tracer_colors.len() as i32).contains(&color_index) {
            let c = self.tracer_colors[color_index as usize];
            lookup_color(palette, c[0], c[1], c[2])
        } else {
            bound(0, color_index, 255) as i16
        }
    }

    /// `CL_TracerEffect`. Faithful quirk: allocation happens before the
    /// minimum-distance check, so a dropped tracer briefly consumes a slot
    /// (freed on the next draw sweep when time advances).
    pub fn tracer_effect(&mut self, start: Vec3, end: Vec3, palette: &Palette) {
        let Some(p) = self.alloc_particle(Some(bullet_tracer_draw)) else { return };
        let dir = v_sub(end, start);
        self.particles[p].vel = dir;
        let mut nd = dir;
        let dist = v_normalize_len(&mut nd);
        if dist <= self.tracer_cvars.offset {
            return;
        }
        let ramp = self.rand_float(200.0, 256.0) * self.tracer_cvars.length;
        let c = self.tracer_colors[4];
        let color = lookup_color(palette, c[0], c[1], c[2]);
        let life = (dist + ramp) / self.tracer_cvars.speed.max(1.0);
        let part = &mut self.particles[p];
        part.ramp = ramp;
        part.color = color;
        part.org = start;
        part.ptype = ParticleType::Tracer;
        part.die += life;
    }

    /// `CL_UserTracerParticle`.
    pub fn user_tracer_particle(
        &mut self,
        org: Vec3,
        vel: Vec3,
        life: f32,
        color_index: i32,
        length: f32,
        deathcontext: u8,
        deathfunc: Option<DeathFn>,
        palette: &Palette,
    ) {
        let Some(p) = self.alloc_particle(Some(bullet_tracer_draw)) else { return };
        let color = self.tracer_color_or_raw(color_index, palette);
        let part = &mut self.particles[p];
        part.color = color;
        part.org = org;
        part.vel = vel;
        part.ramp = length;
        part.context = deathcontext;
        part.deathfunc = deathfunc;
        part.ptype = ParticleType::Tracer;
        part.die += life;
    }

    /// `CL_TracerParticles` — returns the particle index for customization.
    pub fn tracer_particles(&mut self, org: Vec3, vel: Vec3, life: f32, palette: &Palette) -> Option<usize> {
        let p = self.alloc_particle(Some(bullet_tracer_draw))?;
        let ramp = self.rand_float(200.0, 256.0) * self.tracer_cvars.length;
        let c = self.tracer_colors[4];
        let color = lookup_color(palette, c[0], c[1], c[2]);
        let part = &mut self.particles[p];
        part.ramp = ramp;
        part.color = color;
        part.org = org;
        part.vel = vel;
        part.ptype = ParticleType::Tracer;
        part.die += life;
        Some(p)
    }

    /// `CL_SparkShower` (ricochet sprite becomes a [`SideEffect`]).
    pub fn spark_shower(&mut self, org: Vec3, palette: &Palette) {
        let mut pos = [0.0f32; 3];
        for j in 0..3 {
            pos[j] = org[j] + self.rand_float(-2.0, 2.0);
        }
        let life = self.rand_float(0.4, 0.6);
        self.side_effects.push(SideEffect::RicochetSprite { pos, life, model: "sprites/richo1.spr" });
        for _ in 0..8 {
            let mut dir = [0.0f32; 3];
            for j in 0..3 {
                dir[j] = self.rand_float(-1.0, 1.0);
            }
            let vel = self.rand_float(SPARK_ELECTRIC_MINSPEED, SPARK_ELECTRIC_MAXSPEED);
            self.sparkle_tracer(pos, dir, vel, palette);
        }
    }

    /// `CL_Implosion`.
    pub fn implosion(&mut self, end: Vec3, radius: f32, count: i32, life: f32, palette: &Palette) {
        let c5 = self.tracer_colors[5];
        let color_index = lookup_color(palette, c5[0], c5[1], c5[2]);
        for _ in 0..count.max(0) {
            let Some(p) = self.alloc_particle(Some(tracer_implosion_draw)) else { return };
            let mut dir = [0.0f32; 3];
            for j in 0..3 {
                dir[j] = self.rand_float(-1.0, 1.0);
            }
            let radius2 = self.rand_float(radius * 0.9, radius * 1.1);
            v_normalize(&mut dir);
            let mpos = v_ma(dir, -radius2, end);
            let vel = if life != 0.0 {
                radius2 / life
            } else {
                self.rand_float(radius2 * 0.5, radius2 * 1.5)
            };
            let ramp = bound(0.1f32, (vel / radius2) * 0.1, 1.0);
            let die_inc = if life != 0.0 { life } else { radius2 / vel };
            let part = &mut self.particles[p];
            part.org = mpos;
            part.color = color_index;
            part.ramp = ramp;
            part.ptype = ParticleType::Tracer;
            part.vel = v_scale(dir, vel);
            part.die += die_inc;
        }
    }

    /// `CL_ReadPointFile_f` core: `file_content` is the would-be
    /// `FS_LoadFile` result (`None` = couldn't open).
    pub fn read_point_file(&mut self, mapname: &str, file_content: Option<&str>) -> PointFileOutcome {
        let filename = format!("maps/{}.pts", mapname);
        let Some(content) = file_content else {
            return PointFileOutcome {
                filename,
                messages: vec!["couldn't open\n".to_string()],
                count: 0,
            };
        };
        let mut messages = vec![format!("Reading {}...\n", filename)];
        let mut tokens = content.split_whitespace().map(|t| t.trim_matches('"').to_string());
        let mut count: i32 = 0;
        loop {
            let Some(t0) = tokens.next() else { break };
            let x: f32 = t0.parse().unwrap_or(0.0);
            let Some(t1) = tokens.next() else { break };
            let y: f32 = t1.parse().unwrap_or(0.0);
            let Some(t2) = tokens.next() else { break };
            let z: f32 = t2.parse().unwrap_or(0.0);
            count += 1;
            // NOTE: can't use alloc gates (running from console) — C takes
            // straight from the free list.
            let Some(p) = self.take_free() else {
                messages.push("CL_ReadPointFile: not enough free particles!\n".to_string());
                break;
            };
            let part = &mut self.particles[p];
            part.ramp = 0.0;
            part.die = 99999.0;
            part.color = ((-count) & 15) as i16;
            part.ptype = ParticleType::Static;
            part.vel = [0.0; 3];
            part.org = [x, y, z];
        }
        if count != 0 {
            messages.push(format!("{} points read\n", count));
        } else {
            messages.push(format!("map {} has no leaks!\n", mapname));
        }
        PointFileOutcome { filename, messages, count }
    }

    // -----------------------------------------------------------------------
    // Update / draw
    // -----------------------------------------------------------------------

    /// `CL_UpdateParticle`: type physics REAL, returns the textured quad the
    /// C code emits (or the callback's primitive for tracer/custom types).
    pub fn update_particle(&mut self, idx: usize, ft: f32, ctx: &FrameCtx<'_>) -> Option<DrawPrim> {
        self.particle_count += 1;
        let time3 = 15.0 * ft;
        let time2 = 10.0 * ft;
        let time1 = 5.0 * ft;
        let dvel = 4.0 * ft;
        let grav = ft * ctx.gravity * 0.05;
        let size = 1.5f32;
        let mut alpha: i32 = 255;

        let ptype = self.particles[idx].ptype;
        match ptype {
            ParticleType::Static => {}
            ParticleType::Tracer | ParticleType::ClientCustom => {
                let cb = self.particles[idx].callback;
                let prim = cb.and_then(|f| f(&mut self.particles[idx], ft, ctx));
                if ptype == ParticleType::Tracer {
                    return prim; // already "drawed"
                }
                if prim.is_some() {
                    // clientcustom with a drawing callback: C still falls
                    // through to the generic quad. The generic quad below
                    // replaces it (C emits both if callback draws!). We keep
                    // the generic-quad behaviour only.
                }
            }
            ParticleType::Fire => {
                let part = &mut self.particles[idx];
                part.ramp += time1;
                if part.ramp >= 6.0 {
                    part.die = -1.0;
                } else {
                    part.color = RAMP3[part.ramp as usize];
                }
                part.vel[2] += grav;
            }
            ParticleType::Explode => {
                let part = &mut self.particles[idx];
                part.ramp += time2;
                if part.ramp >= 8.0 {
                    part.die = -1.0;
                } else {
                    part.color = RAMP1[part.ramp as usize];
                }
                for i in 0..3 {
                    part.vel[i] += part.vel[i] * dvel;
                }
                part.vel[2] -= grav;
            }
            ParticleType::Explode2 => {
                let part = &mut self.particles[idx];
                part.ramp += time3;
                if part.ramp >= 8.0 {
                    part.die = -1.0;
                } else {
                    part.color = RAMP2[part.ramp as usize];
                }
                for i in 0..3 {
                    part.vel[i] -= part.vel[i] * ft;
                }
                part.vel[2] -= grav;
            }
            ParticleType::Blob | ParticleType::Blob2 => {
                let part = &mut self.particles[idx];
                part.ramp += time2;
                let mut iramp = (part.ramp as i32) >> SIMSHIFT;
                if iramp >= SPARK_COLORCOUNT as i32 {
                    part.ramp = 0.0;
                    iramp = 0;
                }
                let c = SPARK_RAMP[iramp as usize];
                // lookup while holding &mut part is fine (palette via ctx)
                part.color = lookup_color(ctx.palette, c[0], c[1], c[2]);
                for i in 0..2 {
                    part.vel[i] -= part.vel[i] * 0.5 * ft;
                }
                part.vel[2] -= grav * 5.0;
                drop(part);
                if self.rand_long(0, 3) != 0 {
                    self.particles[idx].ptype = ParticleType::Blob;
                    alpha = 0;
                } else {
                    self.particles[idx].ptype = ParticleType::Blob2;
                    alpha = 255;
                }
            }
            ParticleType::Grav => {
                self.particles[idx].vel[2] -= grav * 20.0;
            }
            ParticleType::SlowGrav => {
                self.particles[idx].vel[2] -= grav;
            }
            ParticleType::VoxGrav => {
                self.particles[idx].vel[2] -= grav * 8.0;
            }
            ParticleType::VoxSlowGrav => {
                self.particles[idx].vel[2] -= grav * 4.0;
            }
        }

        let right = v_scale(ctx.vright, size);
        let up = v_scale(ctx.vup, size);
        let part = &mut self.particles[idx];
        part.color = bound(0, part.color, 255);
        let pal = ctx.palette[part.color as usize];
        let org = part.org;
        let prim = DrawPrim {
            verts: [
                v_sub(v_add(org, up), right),
                v_add(v_add(org, up), right),
                v_sub(v_add(org, right), up),
                v_sub(v_sub(org, right), up),
            ],
            texcoords: [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            color: [pal[0], pal[1], pal[2], bound(0, alpha, 255) as u8],
            old_texture: self.old_particles,
        };
        if part.ptype != ParticleType::ClientCustom {
            part.org = v_ma(part.vel, ft, part.org);
        }
        Some(prim)
    }

    fn frame_ctx<'a>(&self, palette: &'a Palette, screen: &'a dyn ScreenOps) -> FrameCtx<'a> {
        FrameCtx {
            time: self.time,
            gravity: self.gravity,
            palette,
            view_org: self.view_org,
            vright: self.vright,
            vup: self.vup,
            clip_flags: self.clip_flags,
            tracer_alpha: self.tracer_cvars.alpha,
            tracer_speed: self.tracer_cvars.speed,
            screen,
        }
    }

    /// `CL_DrawParticles`: frametime gating by real framecount, tracer cvar
    /// sync, expiry sweep, then per-particle update. Returns the primitives
    /// the C code would emit this frame (GL emission is separate).
    pub fn draw_particles(&mut self, palette: &Palette, screen: &dyn ScreenOps, real_framecount: i32) -> Vec<DrawPrim> {
        let mut out = Vec::new();
        if !self.draw_enabled {
            return out;
        }
        let frametime = if !self.has_framecount || self.last_framecount != real_framecount {
            let ft = self.time - self.oldtime;
            self.last_framecount = real_framecount;
            self.has_framecount = true;
            ft
        } else {
            0.0
        };

        if self.tracer_cvars.red_modified || self.tracer_cvars.green_modified || self.tracer_cvars.blue_modified {
            let c = self.tracer_cvars;
            self.tracer_colors[4] = [
                bound(0.0f32, c.red * 255.0, 255.0) as u8,
                bound(0.0f32, c.green * 255.0, 255.0) as u8,
                bound(0.0f32, c.blue * 255.0, 255.0) as u8,
            ];
            self.tracer_cvars.red_modified = false;
            self.tracer_cvars.green_modified = false;
            self.tracer_cvars.blue_modified = false;
        }

        // Free time-expired particles (head run, then per-node successor run,
        // exactly like the C loops).
        loop {
            match self.active_head {
                Some(kill) if self.particles[kill].die < self.time => {
                    self.active_head = self.particles[kill].next;
                    self.free_particle_after_unlink(kill);
                }
                _ => break,
            }
        }

        let ctx = self.frame_ctx(palette, screen);
        let mut p = self.active_head;
        while let Some(cur) = p {
            loop {
                let kill = self.particles[cur].next;
                match kill {
                    Some(k) if self.particles[k].die < self.time => {
                        let nk = self.particles[k].next;
                        self.particles[cur].next = nk;
                        self.free_particle_after_unlink(k);
                    }
                    _ => break,
                }
            }
            let next = self.particles[cur].next;
            if let Some(prim) = self.update_particle(cur, frametime, &ctx) {
                out.push(prim);
            }
            p = next;
        }
        out
    }

    /// `CL_DrawParticlesExternal`: optionally replaces the view basis, then draws.
    pub fn draw_particles_external(
        &mut self,
        vieworg: Option<Vec3>,
        forward: Option<Vec3>,
        right: Option<Vec3>,
        up: Option<Vec3>,
        clip_flags: u32,
        palette: &Palette,
        screen: &dyn ScreenOps,
        real_framecount: i32,
    ) -> Vec<DrawPrim> {
        if let Some(v) = vieworg {
            self.view_org = v;
        }
        if let Some(v) = forward {
            self.vforward = v;
        }
        if let Some(v) = right {
            self.vright = v;
        }
        if let Some(v) = up {
            self.vup = v;
        }
        self.clip_flags = clip_flags;
        self.draw_particles(palette, screen, real_framecount)
    }
}

impl Particle {
    fn clone_reset(&self, callback: Option<CallbackFn>) -> Particle {
        let mut p = self.clone();
        p.callback = callback;
        p
    }
}

/// Outcome of `CL_ReadPointFile_f` (messages + point count).
#[derive(Debug, Clone)]
pub struct PointFileOutcome {
    pub filename: String,
    pub messages: Vec<String>,
    pub count: i32,
}

pub fn sin_cos(angle: f32) -> (f32, f32) {
    (angle.sin(), angle.cos())
}

// ---------------------------------------------------------------------------
// Tracer drawing (vertex math REAL; GL emission behind ParticleGlOps)
// ---------------------------------------------------------------------------

/// `CL_CullTracer`: bbox of start..end (zero-sized bumped by 1), then clip test.
pub fn cull_tracer(start: Vec3, end: Vec3, ctx: &FrameCtx<'_>) -> bool {
    let mut mins = [0.0f32; 3];
    let mut maxs = [0.0f32; 3];
    for i in 0..3 {
        if start[i] < end[i] {
            mins[i] = start[i];
            maxs[i] = end[i];
        } else {
            mins[i] = end[i];
            maxs[i] = start[i];
        }
        if mins[i] == maxs[i] {
            maxs[i] += 1.0;
        }
    }
    ctx.screen.cull_box(mins, maxs, ctx.clip_flags)
}

/// `CL_TracerComputeVerts`: screen-space normal widened by `width`.
/// Returns None when culled.
pub fn tracer_compute_verts(start: Vec3, delta: Vec3, width: f32, ctx: &FrameCtx<'_>) -> Option<[Vec3; 4]> {
    let end = v_add(start, delta);
    if cull_tracer(start, end, ctx) {
        return None;
    }
    let screen_start = ctx.screen.world_to_screen(start);
    let screen_end = ctx.screen.world_to_screen(end);
    let mut tmp = v_sub(screen_start, screen_end);
    tmp[2] = 0.0;
    v_normalize(&mut tmp);
    // normal = vup*tmp.x - vright*tmp.y  (C: VectorScale(vup,tmp[0]); VectorScale(vright,-tmp[1],tmp2); normal -= tmp2)
    let normal = v_sub(v_scale(ctx.vup, tmp[0]), v_scale(ctx.vright, -tmp[1]));
    let w = v_scale(normal, width);
    Some([
        v_sub(start, w),
        v_add(start, w),
        v_add(v_sub(start, w), delta),
        v_add(v_add(start, w), delta),
    ])
}

/// `CL_DrawTracer` primitive (startV/endV texture rows, verts[2,3,1,0] order).
pub fn draw_tracer_prim(start: Vec3, delta: Vec3, width: f32, color: [u8; 4], start_v: f32, end_v: f32, ctx: &FrameCtx<'_>) -> Option<DrawPrim> {
    let verts = tracer_compute_verts(start, delta, width, ctx)?;
    Some(DrawPrim {
        verts: [verts[2], verts[3], verts[1], verts[0]],
        texcoords: [[0.0, end_v], [1.0, end_v], [1.0, start_v], [0.0, start_v]],
        color,
        old_texture: false,
    })
}

/// Callback `CL_SparkTracerDraw`: vox gravity, org advances, tracer quad.
pub fn spark_tracer_draw(p: &mut Particle, ft: f32, ctx: &FrameCtx<'_>) -> Option<DrawPrim> {
    let life_perc = p.die - ctx.time;
    let grav = ft * ctx.gravity * 0.05;
    let delta = v_scale(p.vel, p.ramp);
    let length = v_len(delta);
    let width = length.min(TRACER_WIDTH);
    let alpha: i32 = if life_perc < 0.5 { (life_perc * 2.0 * 255.0) as i32 } else { 255 };
    let pal = ctx.palette[bound(0, p.color, 255) as usize];
    let prim = draw_tracer_prim(p.org, delta, width, [pal[0], pal[1], pal[2], bound(0, alpha, 255) as u8], 0.0, 0.8, ctx);
    p.vel[2] -= grav * 8.0;
    p.org = v_ma(p.vel, ft, p.org);
    prim
}

/// Callback `CL_TracerImplosion`: no gravity, fixed width 1.5.
pub fn tracer_implosion_draw(p: &mut Particle, ft: f32, ctx: &FrameCtx<'_>) -> Option<DrawPrim> {
    let life_perc = p.die - ctx.time;
    let delta = v_scale(p.vel, p.ramp);
    let alpha: i32 = if life_perc < 0.5 { (life_perc * 2.0 * 255.0) as i32 } else { 255 };
    let pal = ctx.palette[bound(0, p.color, 255) as usize];
    let prim = draw_tracer_prim(p.org, delta, 1.5, [pal[0], pal[1], pal[2], bound(0, alpha, 255) as u8], 0.0, 0.8, ctx);
    p.org = v_ma(p.vel, ft, p.org);
    prim
}

/// Callback `CL_BulletTracerDraw`: moving streak along the (unnormalized
/// storage) velocity direction; ramp is the streak length. Direct quad in C
/// (no screen-space compute/cull); vertices reproduced exactly.
pub fn bullet_tracer_draw(p: &mut Particle, ft: f32, ctx: &FrameCtx<'_>) -> Option<DrawPrim> {
    let mut vec_dir = p.vel;
    let total_dist = v_normalize_len(&mut vec_dir);
    let length = p.ramp;
    let life = (total_dist + length) / ctx.tracer_speed.max(1.0);
    let frac = life - (p.die - ctx.time) + ft;
    let mut s_distance = ctx.tracer_speed * frac;
    let mut e_distance = s_distance - length;
    s_distance = s_distance.max(0.0);
    e_distance = e_distance.max(0.0);
    if s_distance == 0.0 && e_distance == 0.0 {
        return None;
    }
    if total_dist != 0.0 {
        s_distance = s_distance.min(total_dist);
        e_distance = e_distance.min(total_dist);
    }
    let d_distance = (s_distance - e_distance).abs();
    let d_total = if length != 0.0 { length } else { 0.01 };
    let f_offset = d_distance / d_total;
    let vec_end = v_ma(vec_dir, s_distance, p.org);
    let vec_start = v_ma(vec_dir, e_distance, p.org);
    let line_dir = v_sub(vec_end, vec_start);
    let view_dir = v_sub(vec_end, ctx.view_org);
    let mut cross = v_cross(line_dir, view_dir);
    v_normalize(&mut cross);
    let width = 3.0f32;
    let alpha = bound(0, (ctx.tracer_alpha * 255.0) as i32, 255) as u8;
    let pal = ctx.palette[bound(0, p.color, 255) as usize];
    Some(DrawPrim {
        verts: [
            v_ma(cross, -width, vec_start),
            v_ma(cross, width, vec_start),
            v_ma(cross, width, vec_end),
            v_ma(cross, -width, vec_end),
        ],
        texcoords: [[1.0, 0.0], [0.0, 0.0], [0.0, f_offset], [1.0, f_offset]],
        color: [pal[0], pal[1], pal[2], alpha],
        old_texture: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette_identity() -> Palette {
        let mut pal = [[0u8; 3]; 256];
        for (i, c) in pal.iter_mut().enumerate() {
            *c = [i as u8, (255 - i) as u8, (i * 7 % 256) as u8];
        }
        pal
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn lookup_color_weights() {
        let pal = palette_identity();
        // exact entry 10 = [10,245,70] must win with distance 0
        assert_eq!(lookup_color(&pal, 10, 245, 70), 10);
        let black = [[0u8; 3]; 256];
        assert_eq!(lookup_color(&black, 200, 200, 200), 0);
    }

    #[test]
    fn get_packed_zeroes() {
        let mut v: i16 = 42;
        get_packed_color(Some(&mut v), 7);
        assert_eq!(v, 0);
        get_packed_color(None, 7);
    }

    #[test]
    fn pool_alloc_free_clear() {
        let mut s = ParticleSystem::new(4, 1);
        assert_eq!(s.free_count(), 4);
        let a = s.alloc_particle(None).unwrap();
        let b = s.alloc_particle(None).unwrap();
        assert_eq!(s.active_count(), 2);
        assert_eq!(s.particle(a).ptype, ParticleType::Static);
        s.free_particle(a);
        assert_eq!(s.active_count(), 1);
        assert_eq!(s.free_count(), 3);
        // reuse freed slot
        let c = s.alloc_particle(None).unwrap();
        assert_eq!(c, a);
        // no active-list cycle after free+realloc of the same slot
        assert_eq!(s.active_count(), 2);
        assert_eq!(s.free_count(), 2);
        s.clear_particles();
        assert_eq!(s.active_count(), 0);
        assert_eq!(s.free_count(), 4);
        assert_eq!(s.particle(3).next, None);
        let _ = b;
    }

    #[test]
    fn alloc_gates_and_overflow() {
        let mut s = ParticleSystem::new(2, 1);
        s.draw_enabled = false;
        assert!(s.alloc_particle(None).is_none());
        s.draw_enabled = true;
        s.in_game = false;
        assert!(s.alloc_particle(None).is_none());
        s.in_game = true;
        assert!(s.alloc_particle(None).is_some());
        assert!(s.alloc_particle(None).is_some());
        assert!(s.alloc_particle(None).is_none());
        assert_eq!(s.overflow_count, 1);
    }

    #[test]
    fn deathfunc_called_on_free() {
        static CALLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        fn df(_p: &mut Particle) {
            CALLED.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        let mut s = ParticleSystem::new(4, 1);
        let p = s.alloc_particle(None).unwrap();
        s.particles[p].deathfunc = Some(df);
        s.free_particle(p);
        assert!(CALLED.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn update_fire_and_slowgrav_physics() {
        let pal = palette_identity();
        let scr = IdentityScreenOps;
        let mut s = ParticleSystem::new(8, 1);
        s.time = 10.0;
        s.gravity = 800.0;
        let p = s.alloc_particle(None).unwrap();
        {
            let part = &mut s.particles[p];
            part.ptype = ParticleType::Fire;
            part.ramp = 5.9;
            part.vel = [0.0, 0.0, 0.0];
            part.org = [100.0, 0.0, 0.0];
        }
        let ctx = s.frame_ctx(&pal, &scr);
        let prim = s.update_particle(p, 0.1, &ctx).unwrap();
        // ramp 5.9+0.5=6.4 >= 6 -> die=-1; vel z += 0.1*800*0.05=4; org += vel*ft
        assert_eq!(s.particles[p].die, -1.0);
        assert!(approx(s.particles[p].vel[2], 4.0));
        assert!(approx(s.particles[p].org[0], 100.0));
        assert!(approx(s.particles[p].org[2], 0.4));
        assert_eq!(prim.texcoords[0], [0.0, 1.0]);
        // size 1.5 * vright(0,1,0): vert0 = org - right + up ... org before move = (100,0,0), up=(0,0,1.5)
        assert!(approx(prim.verts[0][0], 100.0) && approx(prim.verts[0][1], -1.5) && approx(prim.verts[0][2], 1.5));
    }

    #[test]
    fn update_explode_grows_velocity_and_blob_flickers() {
        let pal = palette_identity();
        let scr = IdentityScreenOps;
        let mut s = ParticleSystem::new(8, 7);
        s.time = 0.0;
        let p = s.alloc_particle(None).unwrap();
        s.particles[p].ptype = ParticleType::Explode;
        s.particles[p].vel = [10.0, -20.0, 30.0];
        let ctx = s.frame_ctx(&pal, &scr);
        let _ = s.update_particle(p, 0.1, &ctx);
        // vel_i += vel_i * 4*0.1 -> *1.4 ; z -= grav(4) after growth: 42-4=38
        assert!(approx(s.particles[p].vel[0], 14.0));
        assert!(approx(s.particles[p].vel[1], -28.0));
        assert!(approx(s.particles[p].vel[2], 38.0));

        let q = s.alloc_particle(None).unwrap();
        s.particles[q].ptype = ParticleType::Blob;
        s.particles[q].vel = [10.0, 10.0, 0.0];
        let prim = s.update_particle(q, 0.1, &ctx).unwrap();
        assert!(matches!(s.particles[q].ptype, ParticleType::Blob | ParticleType::Blob2));
        // blob alpha: 0 for Blob, 255 for Blob2 (via rng)
        let expect_alpha = if s.particles[q].ptype == ParticleType::Blob { 0 } else { 255 };
        assert_eq!(prim.color[3], expect_alpha);
        assert!(approx(s.particles[q].vel[0], 9.5));
        assert!(approx(s.particles[q].vel[2], -20.0)); // grav*ft*800*0.05=4, *5
    }

    #[test]
    fn explosion_spawners_counts() {
        let mut s = ParticleSystem::new(4096, 3);
        s.time = 5.0;
        s.side_effects.clear();
        s.particle_explosion([0.0, 0.0, 0.0]);
        assert_eq!(s.active_count(), 1024);
        assert_eq!(s.side_effects.len(), 1);
        s.clear_particles();
        s.particle_explosion2([0.0, 0.0, 0.0], 100, 16);
        assert_eq!(s.active_count(), 512);
    }

    #[test]
    fn blood_stream_count() {
        let mut s = ParticleSystem::new(1024, 5);
        s.time = 1.0;
        s.blood_stream([0.0; 3], [1.0, 0.0, 0.0], 60, 50);
        // 100 + (50/5)*(1+2) = 130
        assert_eq!(s.active_count(), 130);
    }

    #[test]
    fn rocket_trail_steps() {
        let mut s = ParticleSystem::new(256, 9);
        s.time = 0.0;
        let mut start = [0.0, 0.0, 0.0];
        s.rocket_trail(&mut start, [30.0, 0.0, 0.0], 0);
        // C CL_RocketTrail: len=VectorNormalizeLength(vec) makes vec a unit
        // vector; dec=3 only decrements the loop counter (30,27,...,3 ->
        // exactly 10 particles), and each iteration does
        // VectorAdd(start, vec, start) -- a 1-unit step, not 3 and not len.
        // So the mutated start ends at 10.0, not at end (30.0).
        assert_eq!(s.active_count(), 10);
        assert!(approx(start[0], 10.0));
    }

    #[test]
    fn draw_particles_expires_and_gates_frametime() {
        let pal = palette_identity();
        let scr = IdentityScreenOps;
        let mut s = ParticleSystem::new(16, 1);
        s.time = 1.0;
        s.oldtime = 0.9;
        let p = s.alloc_particle(None).unwrap();
        s.particles[p].die = 1.05;
        s.particles[p].org = [0.0; 3];
        let out1 = s.draw_particles(&pal, &scr, 42);
        assert_eq!(out1.len(), 1); // frametime 0.1 applied
        let out2 = s.draw_particles(&pal, &scr, 42);
        assert_eq!(out2.len(), 1); // same framecount: ft=0, still drawn
        s.time = 2.0;
        let out3 = s.draw_particles(&pal, &scr, 43);
        assert_eq!(out3.len(), 0);
        assert_eq!(s.active_count(), 0);
    }

    #[test]
    fn tracer_effect_too_close_consumes_slot_then_expires() {
        let pal = palette_identity();
        let scr = IdentityScreenOps;
        let mut s = ParticleSystem::new(16, 1);
        s.time = 1.0;
        s.oldtime = 1.0;
        s.tracer_effect([0.0; 3], [10.0, 0.0, 0.0], &pal); // dist 10 <= offset 30
        assert_eq!(s.active_count(), 1); // faithful C allocation-first quirk
        s.time = 2.0;
        let _ = s.draw_particles(&pal, &scr, 1);
        assert_eq!(s.active_count(), 0);
    }

    #[test]
    fn spark_tracer_gravity_and_alpha() {
        let pal = palette_identity();
        let scr = IdentityScreenOps;
        let mut s = ParticleSystem::new(16, 1);
        s.time = 10.0;
        s.gravity = 800.0;
        s.view_org = [0.0; 3];
        let p = s.alloc_particle(Some(spark_tracer_draw)).unwrap();
        {
            let part = &mut s.particles[p];
            part.ptype = ParticleType::Tracer;
            part.org = [0.0; 3];
            part.vel = [100.0, 0.0, 0.0];
            part.ramp = 0.1; // delta len 10 -> width clamped 0.5
            part.die = 10.25; // lifePerc 0.25 < 0.5 -> alpha 127
            part.color = 200;
        }
        let ctx = s.frame_ctx(&pal, &scr);
        let prim = s.update_particle(p, 0.1, &ctx).expect("tracer prim");
        assert_eq!(prim.color[3], 127);
        assert_eq!(prim.color[0], pal[200][0]);
        // vel z -= ft*800*0.05*8 = -32 ; org advanced by UPDATED vel*ft (C order)
        assert!(approx(s.particles[p].vel[2], -32.0));
        assert!(approx(s.particles[p].org[0], 10.0));
        assert!(approx(s.particles[p].org[2], -3.2));
    }

    #[test]
    fn bullet_tracer_quad_math() {
        let pal = palette_identity();
        let scr = IdentityScreenOps;
        let mut s = ParticleSystem::new(16, 1);
        s.time = 0.0;
        s.gravity = 800.0;
        s.view_org = [0.0, 100.0, 0.0];
        s.tracer_cvars.alpha = 0.5;
        s.tracer_cvars.speed = 6000.0;
        let p = s.alloc_particle(Some(bullet_tracer_draw)).unwrap();
        {
            let die0 = s.particles[p].die;
            let part = &mut s.particles[p];
            part.ptype = ParticleType::Tracer;
            part.org = [0.0; 3];
            part.vel = [1000.0, 0.0, 0.0];
            part.ramp = 100.0;
            part.die = die0; // = time(0) -> life computed below
            // make die = life so frac = ft: life=(1000+100)/6000=0.18333
            part.die = (1000.0 + 100.0) / 6000.0;
            part.color = 100;
        }
        let ctx = s.frame_ctx(&pal, &scr);
        // frac=0 -> s=0, e=-100 clamped to 0 -> both zero -> None (C early return)
        assert!(bullet_tracer_draw(&mut s.particles[p], 0.0, &ctx).is_none());
        let prim = bullet_tracer_draw(&mut s.particles[p], 0.01, &ctx).expect("quad after ft");
        assert_eq!(prim.color[3], 127); // 0.5*255 trunc
        // s = 6000*0.01=60, e=-40->0; end=(60,0,0) start=(0,0,0); cross(lineDir, viewDir) dir = +z-ish
        assert!(approx(prim.verts[2][0], 60.0));
        assert!(approx(prim.verts[0][2], 3.0) || approx(prim.verts[0][2], -3.0));
        assert!(approx(prim.texcoords[2][1], 0.6)); // fOffset = 60/100
        let _ = prim;
    }

    #[test]
    fn tracer_compute_verts_screen_normal() {
        let pal = palette_identity();
        let scr = IdentityScreenOps;
        let mut s = ParticleSystem::new(4, 1);
        s.vright = [1.0, 0.0, 0.0];
        s.vup = [0.0, 1.0, 0.0];
        let ctx = s.frame_ctx(&pal, &scr);
        // start(0,0,0)->end(10,0,0): screen tmp = start-end=(-10,0,0) normalized (-1,0,0)
        // normal = vup*(-1) - vright*0 = (0,-1,0); width 2 -> offset (0,-2,0)
        let verts = tracer_compute_verts([0.0; 3], [10.0, 0.0, 0.0], 2.0, &ctx).unwrap();
        assert!(approx(verts[0][1], 2.0) && approx(verts[1][1], -2.0));
        assert!(approx(verts[2][0], 10.0) && approx(verts[3][0], 10.0));
    }

    #[test]
    fn cull_tracer_bumps_zero_bbox() {
        struct CullAll;
        impl ScreenOps for CullAll {
            fn world_to_screen(&self, p: Vec3) -> Vec3 { p }
            fn cull_box(&self, mins: Vec3, maxs: Vec3, _f: u32) -> bool {
                // verify bump: degenerate point (5,5,5) -> maxs 6
                assert_eq!(maxs, [6.0, 6.0, 6.0]);
                assert_eq!(mins, [5.0, 5.0, 5.0]);
                true
            }
        }
        let pal = palette_identity();
        let s = ParticleSystem::new(4, 1);
        let ctx = s.frame_ctx(&pal, &CullAll);
        assert!(cull_tracer([5.0; 3], [5.0; 3], &ctx));
        assert!(tracer_compute_verts([5.0; 3], [1.0, 0.0, 0.0], 1.0, &ctx).is_none());
    }

    #[test]
    fn particle_line_and_box_counts() {
        let pal = palette_identity();
        let mut s = ParticleSystem::new(8192, 1);
        s.time = 0.0;
        s.particle_line([0.0; 3], [10.0, 0.0, 0.0], 255, 0, 0, 1.0, &pal);
        // curdist 0,2,4,6,8,10 -> 6
        assert_eq!(s.active_count(), 6);
        s.clear_particles();
        s.particle_box([0.0; 3], [10.0, 10.0, 10.0], 0, 255, 0, 1.0, &pal);
        // 6 faces * 4 edges * 6 points (len 10 / gap 2, inclusive) = 144 (duplicates at corners counted)
        assert_eq!(s.active_count(), 144);
    }

    #[test]
    fn read_point_file_parsing() {
        let mut s = ParticleSystem::new(16, 1);
        let out = s.read_point_file("test", Some("1 2 3\n4 5 6\n7 8"));
        assert_eq!(out.filename, "maps/test.pts");
        assert_eq!(out.count, 2);
        assert_eq!(s.active_count(), 2);
        // first particle allocated is index 0 but shares list head order; check colors via orgs
        let mut orgs: Vec<(Vec3, i16)> = Vec::new();
        let mut cur = s.active_head;
        while let Some(i) = cur {
            orgs.push((s.particles[i].org, s.particles[i].color));
            cur = s.particles[i].next;
        }
        orgs.sort_by(|a, b| a.0[0].partial_cmp(&b.0[0]).unwrap());
        assert_eq!(orgs[0], ([1.0, 2.0, 3.0], 15)); // (-1)&15
        assert_eq!(orgs[1], ([4.0, 5.0, 6.0], 14)); // (-2)&15
        assert!(out.messages.iter().any(|m| m == "2 points read\n"));

        let out2 = s.read_point_file("nope", None);
        assert_eq!(out2.count, 0);
        assert!(out2.messages[0].contains("couldn't open"));

        let out3 = s.read_point_file("empty", Some(""));
        assert!(out3.messages.iter().any(|m| m.contains("has no leaks")));
    }

    #[test]
    fn entity_particles_shell() {
        let mut s = ParticleSystem::new(512, 11);
        s.time = 2.5;
        s.entity_particles([100.0, 0.0, 0.0]);
        assert_eq!(s.active_count(), NUMVERTEXNORMALS);
        let p0 = s.particle(s.active_head.unwrap());
        assert_eq!(p0.ptype, ParticleType::Explode);
        assert_eq!(p0.color, 111);
    }

    #[test]
    fn tracer_cvar_sync_in_draw() {
        let pal = palette_identity();
        let scr = IdentityScreenOps;
        let mut s = ParticleSystem::new(4, 1);
        s.tracer_cvars.red = 1.0;
        s.tracer_cvars.green = 0.0;
        s.tracer_cvars.blue = 0.5;
        s.tracer_cvars.red_modified = true;
        let _ = s.draw_particles(&pal, &scr, 1);
        assert_eq!(s.tracer_colors[4], [255, 0, 127]);
        assert!(!s.tracer_cvars.red_modified);
    }

    #[test]
    fn implosion_and_bullet_impact() {
        let pal = palette_identity();
        let mut s = ParticleSystem::new(1024, 13);
        s.time = 0.0;
        s.implosion([0.0; 3], 100.0, 20, 1.0, &pal);
        assert_eq!(s.active_count(), 20);
        s.clear_particles();
        s.bullet_impact_particles([0.0; 3], &pal);
        assert_eq!(s.active_count(), 8 + 12);
    }

    #[test]
    fn rng_ranges() {
        let mut s = ParticleSystem::new(4, 42);
        for _ in 0..1000 {
            let v = s.rand_long(0, 3);
            assert!((0..=3).contains(&v));
            let f = s.rand_float(-1.0, 1.0);
            assert!((-1.0..=1.0).contains(&f));
        }
    }

    #[test]
    fn noop_gl_default_is_neutral() {
        // Trait default body and explicit sink: no GL context, no panic.
        struct BareGl;
        impl ParticleGlOps for BareGl {}
        let prim = DrawPrim {
            verts: [[0.0; 3]; 4],
            texcoords: [[0.0, 0.0]; 4],
            color: [1, 2, 3, 4],
            old_texture: false,
        };
        let mut bare = BareGl;
        bare.quad(&prim);
        let mut noop = NoopParticleGl;
        emit_prims(&[prim], &mut noop);
    }

    #[test]
    fn real_gl_texture_selection_and_symbols() {
        let gl = RealParticleGl::new(11, 22);
        let mut prim = DrawPrim {
            verts: [[0.0; 3]; 4],
            texcoords: [[0.0, 0.0]; 4],
            color: [1, 2, 3, 4],
            old_texture: false,
        };
        assert_eq!(gl.texture_for(&prim), 11);
        prim.old_texture = true;
        assert_eq!(gl.texture_for(&prim), 22);
        assert_eq!(RealParticleGl::default(), RealParticleGl::new(0, 0));
        // FFI subset resolved at link time (addresses only; no GL call
        // without a context), same style as W3-B003's RealGl tests.
        assert_ne!(glBegin as *const std::ffi::c_void, std::ptr::null());
        assert_ne!(glVertex3fv as *const std::ffi::c_void, std::ptr::null());
        assert_ne!(glColor4ub as *const std::ffi::c_void, std::ptr::null());
        assert_ne!(glBindTexture as *const std::ffi::c_void, std::ptr::null());
        assert_ne!(glEnd as *const std::ffi::c_void, std::ptr::null());
        // Legacy type name still constructs (quad itself needs a context).
        let _legacy = TodoParticleGl;
    }
}
