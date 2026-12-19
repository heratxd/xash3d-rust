//! Порт `engine/client/gl_beams.c` (2040+ строк логики лучей: сегменты,
//! диск, цилиндр/тор, кольцо, лазер/hose, beam-follow trail, пул лучей,
//! lifetime/flags, конструкторы CL_Beam*, парсинг TE_BEAM* и .lin файла).
//!
//! PASS 1: вся математика сегментов — реальная, отдаёт vertex data
//! (positions/uvs/colors/normals как `Vec<f32>`). Реальные GL-вызовы,
//! спрайтовые текстуры, PVS/frustum cull, world-to-screen и доступ к
//! сущностям вынесены за локальные trait/closure-зависимости (см. NEEDS
//! в SUMMARY.md). Типы движка, дублирующиеся в других батчах, помечены
//! `dedup` — при слиянии заменить на общие.

use std::collections::VecDeque;
use std::f32::consts::PI;

// ---------------------------------------------------------------- Vec3 (dedup: общий mathlib Vec3)
pub type Vec3 = [f32; 3];

pub fn v_add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn v_sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn v_scale(v: Vec3, s: f32) -> Vec3 {
    [v[0] * s, v[1] * s, v[2] * s]
}
pub fn v_dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn v_cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn vec_length(v: Vec3) -> f32 {
    v_dot(v, v).sqrt()
}
/// C `VectorNormalize`: нулевой вектор остаётся нулевым (ilength==0 -> *0).
pub fn vec_normalize(v: Vec3) -> Vec3 {
    let l = vec_length(v);
    if l != 0.0 {
        v_scale(v, 1.0 / l)
    } else {
        [0.0; 3]
    }
}
/// C `VectorNormalizeFast` (rsqrt). Отличие: в C у нуля получится NaN
/// (inf*0), здесь ноль остаётся нулём — иначе NaN расползётся по вершинам.
pub fn vec_normalize_fast(v: Vec3) -> Vec3 {
    let l2 = v_dot(v, v);
    if l2 != 0.0 {
        v_scale(v, 1.0 / l2.sqrt())
    } else {
        [0.0; 3]
    }
}
pub fn bound_f32(min: f32, v: f32, max: f32) -> f32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}
pub fn bound_i32(min: i32, v: i32, max: i32) -> i32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

// ---------------------------------------------------------------- константы (dedup: beamdef.h / const.h / customentity.h)
pub const NOISE_DIVISIONS: usize = 64;
pub type NoiseArray = [f32; NOISE_DIVISIONS + 1];
pub const BEAM_TRAILS: usize = 16;
pub const MAX_SERVERBEAMS: usize = 1024;

pub const FBEAM_STARTENTITY: u32 = 0x0000_0001;
pub const FBEAM_ENDENTITY: u32 = 0x0000_0002;
pub const FBEAM_FADEIN: u32 = 0x0000_0004;
pub const FBEAM_FADEOUT: u32 = 0x0000_0008;
pub const FBEAM_SINENOISE: u32 = 0x0000_0010;
pub const FBEAM_SOLID: u32 = 0x0000_0020;
pub const FBEAM_SHADEIN: u32 = 0x0000_0040;
pub const FBEAM_SHADEOUT: u32 = 0x0000_0080;
pub const FBEAM_STARTVISIBLE: u32 = 0x1000_0000;
pub const FBEAM_ENDVISIBLE: u32 = 0x2000_0000;
pub const FBEAM_ISACTIVE: u32 = 0x4000_0000;
pub const FBEAM_FOREVER: u32 = 0x8000_0000;

pub const TE_BEAMPOINTS: i32 = 0;
pub const TE_BEAMENTPOINT: i32 = 1;
pub const TE_LIGHTNING: i32 = 7;
pub const TE_BEAMENTS: i32 = 8;
pub const TE_BEAM: i32 = 16;
pub const TE_BEAMSPRITE: i32 = 18;
pub const TE_BEAMTORUS: i32 = 19;
pub const TE_BEAMDISK: i32 = 20;
pub const TE_BEAMCYLINDER: i32 = 21;
pub const TE_BEAMFOLLOW: i32 = 22;
pub const TE_BEAMRING: i32 = 24;
pub const TE_BEAMHOSE: i32 = 26;
pub const TE_KILLBEAM: i32 = 99;

pub const BEAM_POINTS: i32 = 0;
pub const BEAM_ENTPOINT: i32 = 1;
pub const BEAM_ENTS: i32 = 2;
pub const BEAM_HOSE: i32 = 3;

pub const KRENDER_NORMAL: i32 = 0;
pub const KRENDER_TRANSADD: i32 = 5;

pub const EF_NOREFLECT: u32 = 1 << 24;
pub const EF_REFLECTONLY: u32 = 1 << 25;
pub const RP_MIRRORVIEW: u32 = 1;

/// BEAMENT_ENTITY(x) = x & 0xFFF (customentity.h)
pub fn beament_entity(x: i32) -> i32 {
    x & 0xFFF
}
/// BEAMENT_ATTACHMENT(x) = ((x)>>12) & 0xF
pub fn beament_attachment(x: i32) -> i32 {
    (x >> 12) & 0xF
}
/// Индекс сущности из start/endEntity (отрицательное значение = user entity
/// в оригинале; здесь только распаковка индекса — NEEDS: pfnGetUserEntity).
pub fn beam_entity_index(index: i32) -> i32 {
    let v = if index < 0 {
        index.wrapping_neg()
    } else {
        index
    };
    beament_entity(v)
}

// ---------------------------------------------------------------- RI view (dedup)
#[derive(Clone, Copy, Debug, Default)]
pub struct ViewBasis {
    pub vieworg: Vec3,
    pub vforward: Vec3,
    pub vup: Vec3,
    pub vright: Vec3,
}

// ---------------------------------------------------------------- vertex data
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimitiveMode {
    TriangleStrip,
    Triangles,
}
impl Default for PrimitiveMode {
    fn default() -> Self {
        PrimitiveMode::TriangleStrip
    }
}

#[derive(Clone, Debug, Default)]
pub struct VertexData {
    pub mode: PrimitiveMode,
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub colors: Vec<f32>, // RGBA на вершину
}
impl VertexData {
    pub fn new(mode: PrimitiveMode) -> Self {
        VertexData {
            mode,
            ..Default::default()
        }
    }
    pub fn vertex_count(&self) -> usize {
        self.positions.len() / 3
    }
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }
    pub fn push_vertex(
        &mut self,
        pos: Vec3,
        uv: [f32; 2],
        color: [f32; 4],
        normal: Option<Vec3>,
    ) {
        self.positions.extend_from_slice(&pos);
        self.uvs.extend_from_slice(&uv);
        self.colors.extend_from_slice(&color);
        if let Some(n) = normal {
            self.normals.extend_from_slice(&n);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BeamSeg {
    pos: Vec3,
    color: Vec3,
    texcoord: f32,
    width: f32,
    alpha: f32,
}

fn push_pair(
    data: &mut VertexData,
    center: Vec3,
    width: f32,
    normal: Vec3,
    color: [f32; 4],
    texcoord: f32,
) {
    let hw = width * 0.5;
    let p1 = v_add(center, v_scale(normal, hw));
    let p2 = v_add(center, v_scale(normal, -hw));
    data.push_vertex(p1, [0.0, texcoord], color, Some(normal));
    data.push_vertex(p2, [1.0, texcoord], color, Some(normal));
}

fn noise_at(noise: &[f32], noise_index: i32) -> f32 {
    let i = noise_index >> 16;
    if i >= 0 && (i as usize) < noise.len() {
        noise[i as usize]
    } else {
        0.0
    }
}

// ---------------------------------------------------------------- beam / particle (dedup: struct beam_s / particle_s subset)
#[derive(Clone, Copy, Debug, Default)]
pub struct Particle {
    pub org: Vec3,
    pub vel: Vec3,
    pub die: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Beam {
    pub typ: i32,
    pub flags: u32,
    pub source: Vec3,
    pub target: Vec3,
    pub delta: Vec3,
    pub t: f32,
    pub freq: f32,
    pub die: f32,
    pub width: f32,
    pub amplitude: f32,
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub brightness: f32,
    pub speed: f32,
    pub frame_rate: f32,
    pub frame: f32,
    pub segments: i32,
    pub start_entity: i32,
    pub end_entity: i32,
    pub model_index: i32,
    pub frame_count: i32,
    // dedup/NEEDS: pFollowModel (struct model_s*) опущен; particles —
    // собственный Vec вместо общего пула particle_t (см. BeamPool::free_trails).
    pub particles: Vec<Particle>,
}

pub fn segments_for_amplitude(delta_len: f32, amplitude: f32) -> i32 {
    if amplitude >= 0.50 {
        (delta_len * 0.25 + 3.0) as i32 // one per 4 pixels
    } else {
        (delta_len * 0.075 + 3.0) as i32 // one per 16 pixels
    }
}

/// BeamNormalizeColor. Отличие от C: при max==0 оригинал падает в
/// scale=255/0=inf и даёт inf-компоненты; здесь возвращается «белый» (255,255,255).
pub fn beam_normalize_color(beam: &mut Beam, r: f32, g: f32, b: f32, brightness: f32) {
    let max = r.max(g).max(b);
    let bright = if brightness > 1.0 {
        brightness
    } else {
        brightness * 255.0
    };
    if max == 0.0 {
        beam.r = 255.0;
        beam.g = 255.0;
        beam.b = 255.0;
        beam.brightness = bright;
        return;
    }
    let scale = 255.0 / max;
    beam.r = r * scale;
    beam.g = g * scale;
    beam.b = b * scale;
    beam.brightness = bright;
}

// ---------------------------------------------------------------- шум
fn frac_noise_range(
    noise: &mut [f32],
    base: usize,
    divs: usize,
    scale: f32,
    random: &mut dyn FnMut(f32, f32) -> f32,
) {
    let div2 = divs >> 1;
    if divs < 2 {
        return;
    }
    noise[base + div2] =
        (noise[base] + noise[base + divs]) * 0.5 + scale * random(-1.0, 1.0);
    if div2 > 1 {
        frac_noise_range(noise, base + div2, div2, scale * 0.5, random);
        frac_noise_range(noise, base, div2, scale * 0.5, random);
    }
}

/// FracNoise: фрактальный шум, wavelength — степень двойки.
/// `random(min,max)` = Com_RandomFloat (NEEDS: заменить на движковый RNG).
pub fn frac_noise(
    noise: &mut [f32],
    divs: usize,
    scale: f32,
    random: &mut dyn FnMut(f32, f32) -> f32,
) {
    frac_noise_range(noise, 0, divs, scale, random);
}

/// SineNoise
pub fn sine_noise(noise: &mut [f32], divs: usize) {
    let mut freq = 0.0f32;
    let step = PI / divs as f32;
    for n in noise.iter_mut().take(divs) {
        *n = freq.sin();
        freq += step;
    }
}

// ---------------------------------------------------------------- перпендикуляр / нормаль
pub fn compute_beam_perpendicular(delta: Vec3, vforward: Vec3) -> Vec3 {
    let center = vec_normalize(delta); // VectorNormalize2
    vec_normalize(v_cross(vforward, center))
}

pub fn compute_normal(start: Vec3, next: Vec3, vieworg: Vec3) -> Vec3 {
    let tangent = v_sub(start, next);
    let dir_to_beam = v_sub(start, vieworg);
    vec_normalize_fast(v_cross(tangent, dir_to_beam))
}

// ---------------------------------------------------------------- render mode (GL — за trait)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CullMode {
    None,
    Front,
}

#[derive(Clone, Copy, Debug)]
pub struct BeamRenderState {
    pub blend_enabled: bool,
    pub alpha_test_enabled: bool,
    pub texture_env_modulate: bool,
}
/// SetBeamRenderMode: только kRenderTransAdd включает бленд SRC_ALPHA,ONE.
pub fn beam_render_state(rendermode: i32) -> BeamRenderState {
    BeamRenderState {
        blend_enabled: rendermode == KRENDER_TRANSADD,
        alpha_test_enabled: false,
        texture_env_modulate: true,
    }
}

/// Локальный_sink GL-вызовов. Реальная реализация — у оркестратора/движи;
/// здесь только интерфейс (см. NEEDS: pgl*, GL_Bind/R_GetSpriteTexture).
pub trait BeamGlSink {
    fn set_render_mode(&mut self, rendermode: i32);
    fn bind_sprite(&mut self, model_index: i32, frame: i32) -> bool;
    fn set_cull(&mut self, cull: CullMode);
    fn begin(&mut self, mode: PrimitiveMode);
    fn color4f(&mut self, r: f32, g: f32, b: f32, a: f32);
    fn tex_coord2f(&mut self, u: f32, v: f32);
    fn normal3f(&mut self, x: f32, y: f32, z: f32);
    fn vertex3f(&mut self, x: f32, y: f32, z: f32);
    fn end(&mut self);
    fn shade_model(&mut self, smooth: bool);
}

/// Подача готовой геометрии в sink. Порядок вызовов: shade smooth ->
/// (cull none для цилиндра) -> render mode -> bind -> begin/strip ->
/// вершины (color, uv, [normal], vertex) -> end -> cull front -> shade flat.
pub fn submit_beam_geometry(
    sink: &mut dyn BeamGlSink,
    model_index: i32,
    frame: i32,
    rendermode: i32,
    data: &VertexData,
    cull_none_first: bool,
) -> bool {
    if data.is_empty() {
        return false;
    }
    sink.shade_model(true);
    if cull_none_first {
        sink.set_cull(CullMode::None);
    }
    sink.set_render_mode(rendermode);
    if !sink.bind_sprite(model_index, frame) {
        if cull_none_first {
            sink.set_cull(CullMode::Front);
        }
        sink.shade_model(false);
        return false;
    }
    sink.begin(data.mode);
    let has_normals =
        !data.normals.is_empty() && data.normals.len() == data.positions.len();
    for i in 0..data.vertex_count() {
        let c = [
            data.colors[i * 4],
            data.colors[i * 4 + 1],
            data.colors[i * 4 + 2],
            data.colors[i * 4 + 3],
        ];
        sink.color4f(c[0], c[1], c[2], c[3]);
        sink.tex_coord2f(data.uvs[i * 2], data.uvs[i * 2 + 1]);
        if has_normals {
            sink.normal3f(
                data.normals[i * 3],
                data.normals[i * 3 + 1],
                data.normals[i * 3 + 2],
            );
        }
        sink.vertex3f(
            data.positions[i * 3],
            data.positions[i * 3 + 1],
            data.positions[i * 3 + 2],
        );
    }
    sink.end();
    if cull_none_first {
        sink.set_cull(CullMode::Front);
    }
    sink.shade_model(false);
    true
}

// ---------------------------------------------------------------- CL_DrawSegs -> strip
/// Геометрия CL_DrawSegs. `sprite_valid` в C проверяется отдельно
/// (R_GetSpriteTexture); здесь это забота вызывающего/submit.
pub fn generate_segs(
    source: Vec3,
    delta: Vec3,
    width: f32,
    scale_in: f32,
    freq: f32,
    speed: f32,
    segments_in: i32,
    flags: u32,
    color: Vec3,
    noise: &[f32],
    view: &ViewBasis,
) -> VertexData {
    let mut data = VertexData::new(PrimitiveMode::TriangleStrip);
    let mut segments = segments_in;
    if segments < 2 {
        return data;
    }
    let mut length = vec_length(delta);
    let fl_max_width = width * 0.5;
    let mut div = 1.0f32 / (segments - 1) as f32;

    if length * div < fl_max_width * 1.414 {
        segments = (length / (fl_max_width * 1.414)) as i32 + 1;
        if segments < 2 {
            segments = 2;
        }
    }
    if segments > NOISE_DIVISIONS as i32 {
        segments = NOISE_DIVISIONS as i32;
    }
    div = 1.0f32 / (segments - 1) as f32;
    length *= 0.01;
    let v_step = length * div;
    let mut v_last = (freq * speed) % 1.0; // fmod

    let mut scale = scale_in;
    if flags & FBEAM_SINENOISE != 0 {
        if segments < 16 {
            segments = 16;
            div = 1.0f32 / (segments - 1) as f32;
        }
        scale *= 10.0;
        length = segments as f32 * (1.0f32 / 10.0);
    } else {
        scale *= length;
    }

    let noise_step = (((NOISE_DIVISIONS - 1) as f32) * div * 65536.0) as i32;
    let mut noise_index: i32 = 0;

    let mut brightness = 1.0f32;
    if flags & FBEAM_SHADEIN != 0 {
        brightness = 0.0;
    }

    let perp1 = compute_beam_perpendicular(delta, view.vforward);
    let total_segs = segments;
    let mut segs_drawn: i32 = 0;
    let mut cur_seg = BeamSeg::default();
    let mut last_normal: Vec3 = [0.0; 3];

    for i in 0..segments {
        let fraction = i as f32 * div;
        if flags & FBEAM_SHADEIN != 0 && flags & FBEAM_SHADEOUT != 0 {
            brightness = if fraction < 0.5 {
                2.0 * fraction
            } else {
                2.0 * (1.0 - fraction)
            };
        } else if flags & FBEAM_SHADEIN != 0 {
            brightness = fraction;
        } else if flags & FBEAM_SHADEOUT != 0 {
            brightness = 1.0 - fraction;
        }
        brightness = bound_f32(0.0, brightness, 1.0);

        let mut next = BeamSeg {
            alpha: 1.0,
            color: v_scale(color, brightness),
            pos: v_add(source, v_scale(delta, fraction)),
            ..Default::default()
        };

        if scale != 0.0 {
            let factor = noise_at(noise, noise_index) * scale;
            if flags & FBEAM_SINENOISE != 0 {
                let (s, c) = (fraction * PI * length + freq).sin_cos();
                next.pos = v_add(next.pos, v_scale(view.vup, factor * s));
                next.pos = v_add(next.pos, v_scale(view.vright, factor * c));
            } else {
                next.pos = v_add(next.pos, v_scale(perp1, factor));
            }
        }

        next.width = width * 2.0;
        next.texcoord = v_last;

        if segs_drawn > 0 {
            let v_normal = compute_normal(cur_seg.pos, next.pos, view.vieworg);
            let ave_normal = if segs_drawn > 1 {
                vec_normalize_fast(v_scale(v_add(v_normal, last_normal), 0.5))
            } else {
                v_normal
            };
            last_normal = v_normal;
            push_pair(
                &mut data,
                cur_seg.pos,
                cur_seg.width,
                ave_normal,
                [
                    cur_seg.color[0],
                    cur_seg.color[1],
                    cur_seg.color[2],
                    cur_seg.alpha,
                ],
                cur_seg.texcoord,
            );
        }

        cur_seg = next;
        segs_drawn += 1;

        if segs_drawn == total_segs {
            push_pair(
                &mut data,
                cur_seg.pos,
                cur_seg.width,
                last_normal,
                [
                    cur_seg.color[0],
                    cur_seg.color[1],
                    cur_seg.color[2],
                    cur_seg.alpha,
                ],
                cur_seg.texcoord,
            );
        }

        v_last += v_step;
        noise_index += noise_step;
    }
    data
}

// ---------------------------------------------------------------- CL_DrawDisk
/// Геометрия CL_DrawDisk. `width` в оригинале не используется (как в C);
/// нормали не эмиттятся.
pub fn generate_disk(
    source: Vec3,
    delta: Vec3,
    _width: f32,
    scale_in: f32,
    freq: f32,
    speed: f32,
    segments_in: i32,
    color: Vec3,
) -> VertexData {
    let mut data = VertexData::new(PrimitiveMode::TriangleStrip);
    let mut segments = segments_in;
    if segments < 2 {
        return data;
    }
    if segments > NOISE_DIVISIONS as i32 {
        segments = NOISE_DIVISIONS as i32;
    }
    let mut length = vec_length(delta) * 0.01;
    if length < 0.5 {
        length = 0.5;
    }
    let div = 1.0f32 / (segments - 1) as f32;
    let v_step = length * div;
    let mut v_last = (freq * speed) % 1.0;
    let _scale = scale_in * length; // в C вычисляется и не используется
    let w = freq * delta[2];
    let col = [color[0], color[1], color[2], 1.0];

    for i in 0..segments {
        let fraction = i as f32 * div;
        data.push_vertex(source, [1.0, v_last], col, None);
        let (s, c) = (fraction * 2.0 * PI).sin_cos();
        let point = [s * w + source[0], c * w + source[1], source[2]];
        data.push_vertex(point, [0.0, v_last], col, None);
        v_last += v_step;
    }
    data
}

// ---------------------------------------------------------------- CL_DrawCylinder (тор/цилиндр)
/// Геометрия CL_DrawCylinder. Первая вершина пары — чёрная (0,0,0,1) uv(1),
/// вторая — цвет луча uv(0); в C scale вычисляется и мёртв.
pub fn generate_cylinder(
    source: Vec3,
    delta: Vec3,
    width: f32,
    scale_in: f32,
    freq: f32,
    speed: f32,
    segments_in: i32,
    color: Vec3,
) -> VertexData {
    let mut data = VertexData::new(PrimitiveMode::TriangleStrip);
    let mut segments = segments_in;
    if segments < 2 {
        return data;
    }
    if segments > NOISE_DIVISIONS as i32 {
        segments = NOISE_DIVISIONS as i32;
    }
    let mut length = vec_length(delta) * 0.01;
    if length < 0.5 {
        length = 0.5;
    }
    let div = 1.0f32 / (segments - 1) as f32;
    let v_step = length * div;
    let mut v_last = (freq * speed) % 1.0;
    let _scale = scale_in * length;
    let col = [color[0], color[1], color[2], 1.0];
    let black = [0.0, 0.0, 0.0, 1.0];

    for i in 0..segments {
        let fraction = i as f32 * div;
        let (s, c) = (fraction * 2.0 * PI).sin_cos();

        let p1 = [
            s * freq * delta[2] + source[0],
            c * freq * delta[2] + source[1],
            source[2] + width,
        ];
        data.push_vertex(p1, [1.0, v_last], black, None);

        let p2 = [
            s * freq * (delta[2] + width) + source[0],
            c * freq * (delta[2] + width) + source[1],
            source[2] - width,
        ];
        data.push_vertex(p2, [0.0, v_last], col, None);

        v_last += v_step;
    }
    data
}

// ---------------------------------------------------------------- CL_DrawRing
fn screen_normal(screen: Vec3, screen_last: Vec3, view: &ViewBasis) -> Vec3 {
    let mut tmp = v_sub(screen, screen_last);
    tmp[2] = 0.0;
    let t = vec_normalize(tmp);
    v_add(v_scale(view.vup, t[0]), v_scale(view.vright, t[1]))
}

/// Геометрия CL_DrawRing. Box-visibility (Mod_BoxVisible/R_CullBox) приходит
/// флагом `box_visible`; TriWorldToScreen — замыканием `world_to_screen`;
/// перегенерация FracNoise каждые segments/8 шагов — через `random`.
pub fn generate_ring(
    source: Vec3,
    delta: Vec3,
    width: f32,
    amplitude: f32,
    freq: f32,
    speed: f32,
    segments_in: i32,
    color: Vec3,
    noise: &mut [f32],
    view: &ViewBasis,
    box_visible: bool,
    world_to_screen: &dyn Fn(Vec3) -> Vec3,
    random: &mut dyn FnMut(f32, f32) -> f32,
) -> VertexData {
    let mut data = VertexData::new(PrimitiveMode::TriangleStrip);
    if segments_in < 2 {
        return data;
    }
    let d_full = delta;
    let mut segments = (segments_in as f32 * PI) as i32;
    if segments > (NOISE_DIVISIONS * 8) as i32 {
        segments = (NOISE_DIVISIONS * 8) as i32;
    }
    if segments < 2 {
        return data;
    }
    let mut length = vec_length(d_full) * 0.01 * PI;
    if length < 0.5 {
        length = 0.5;
    }
    let div = (1.0f64 / (segments - 1) as f64) as f32;
    let v_step = length * div / 8.0;
    let mut v_last = (freq * speed) % 1.0;
    let scale = amplitude * length / 8.0;
    let noise_step = (((NOISE_DIVISIONS - 1) as f32) * div * 65536.0) as i32 * 8;
    let mut noise_index: i32 = 0;

    let d = v_scale(d_full, 0.5);
    let center = v_add(source, d);
    let xaxis = d;
    let radius = vec_length(xaxis);

    // cull box: center +/- (radius, radius, scale)
    let last1_box = [radius, radius, scale];
    let box_max = v_add(center, last1_box);
    let box_min = v_sub(center, last1_box);
    let _ = (box_min, box_max); // геометрия бокса — для вызывающего cull
    if !box_visible {
        return data;
    }

    let yaxis = v_scale(vec_normalize([xaxis[1], -xaxis[0], 0.0]), radius);
    let mut j: i32 = segments / 8;
    let col = [color[0], color[1], color[2], 1.0];
    let mut screen_last: Vec3 = [0.0; 3];

    for i in 0..=segments {
        let fraction = i as f32 * div;
        let (x, y) = (fraction * 2.0 * PI).sin_cos();
        let mut point = v_add(center, v_add(v_scale(xaxis, x), v_scale(yaxis, y)));

        let idx = ((noise_index >> 16) & (NOISE_DIVISIONS as i32 - 1)) as usize;
        let nval = if idx < noise.len() { noise[idx] } else { 0.0 };
        point = v_add(point, v_scale(view.vup, nval * scale));
        let factor2 = nval * scale * (fraction * PI * 24.0 + freq).cos();
        point = v_add(point, v_scale(view.vright, factor2));

        let screen = world_to_screen(point);

        if i != 0 {
            let normal = screen_normal(screen, screen_last, view);
            let last1 = v_add(point, v_scale(normal, width));
            let last2 = v_add(point, v_scale(normal, -width));
            v_last += v_step;
            data.push_vertex(last2, [1.0, v_last], col, None);
            data.push_vertex(last1, [0.0, v_last], col, None);
        }

        screen_last = screen;
        noise_index += noise_step;
        j -= 1;
        if j == 0 && amplitude != 0.0 {
            j = segments / 8;
            frac_noise(noise, NOISE_DIVISIONS, 1.0, random);
        }
    }
    data
}

// ---------------------------------------------------------------- CL_DrawLaser (hose helper)
/// Fade луча по положению игрока; None = луч не рисуем (как ранний return в C).
pub fn laser_fade(source: Vec3, target: Vec3, view: &ViewBasis) -> Option<f32> {
    let beam_dir = vec_normalize(v_sub(target, source));
    let fl_dot = v_dot(beam_dir, view.vforward);
    if fl_dot > 0.0 {
        return None;
    }
    let mut fl_fade = fl_dot.powi(10);
    let local_dir = v_sub(view.vieworg, source);
    let proj = v_scale(beam_dir, v_dot(beam_dir, local_dir));
    let tmp = v_sub(local_dir, proj);
    let mut fl_distance = vec_length(tmp);
    if fl_distance > 30.0 {
        fl_distance = 1.0 - ((fl_distance - 30.0) / 64.0);
        if fl_distance <= 0.0 {
            fl_fade = 0.0;
        } else {
            fl_fade *= fl_distance.powi(3);
        }
    }
    if fl_fade < (1.0f32 / 255.0) {
        return None;
    }
    Some(fl_fade)
}

pub fn generate_laser(
    source: Vec3,
    delta: Vec3,
    width: f32,
    amplitude: f32,
    freq: f32,
    speed: f32,
    segments: i32,
    flags: u32,
    color: Vec3,
    noise: &[f32],
    view: &ViewBasis,
) -> Option<VertexData> {
    let fade = laser_fade(source, v_add(source, delta), view)?;
    let c2 = v_scale(color, fade);
    Some(generate_segs(
        source, delta, width, amplitude, freq, speed, segments, flags, c2, noise, view,
    ))
}

// ---------------------------------------------------------------- DrawBeamFollow (trail strip)
fn scaled_byte_color(color: Vec3, fraction: f32) -> [u8; 3] {
    let mut out = [0u8; 3];
    for i in 0..3 {
        let v = (color[i] * fraction * 255.0) as i32;
        out[i] = bound_i32(0, v, 255) as u8;
    }
    out
}
fn byte_color4(c: [u8; 3]) -> [f32; 4] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        1.0,
    ]
}

/// Геометрия DrawBeamFollow (GL_TRIANGLES). `initial_point` — точка, с которой
/// строится стартовая пара (в C параметр называется delta), `initial_screen`
/// и `initial_screen_last` — экранные координаты второй/первой точек пары.
pub fn generate_beam_follow(
    particles: &[Particle],
    initial_point: Vec3,
    initial_screen: Vec3,
    initial_screen_last: Vec3,
    die: f32,
    time: f32,
    width: f32,
    amplitude: f32,
    color: Vec3,
    view: &ViewBasis,
    world_to_screen: &dyn Fn(Vec3) -> Vec3,
) -> VertexData {
    let mut data = VertexData::new(PrimitiveMode::Triangles);
    if particles.is_empty() {
        return data;
    }
    let normal0 = screen_normal(initial_screen, initial_screen_last, view);
    let mut last1 = v_add(initial_point, v_scale(normal0, width));
    let mut last2 = v_add(initial_point, v_scale(normal0, -width));

    // В C при amplitude==0 было div=1/0=inf; здесь 0 (NEEDS: сверить с follow-лучами жизни 0).
    let div = if amplitude != 0.0 { 1.0 / amplitude } else { 0.0 };
    let fraction0 = (die - time) * div;
    let mut n_color = scaled_byte_color(color, fraction0);
    let mut screen_last = initial_screen_last;

    for (idx, p) in particles.iter().enumerate() {
        data.push_vertex(last2, [1.0, 1.0], byte_color4(n_color), None);
        data.push_vertex(last1, [0.0, 1.0], byte_color4(n_color), None);
        let saved_last2 = last2;
        let saved_color = n_color;

        let screen = world_to_screen(p.org);
        let normal = screen_normal(screen, screen_last, view);
        last1 = v_add(p.org, v_scale(normal, width));
        last2 = v_add(p.org, v_scale(normal, -width));

        if idx + 1 < particles.len() {
            let fr = (p.die - time) * div;
            n_color = scaled_byte_color(color, fr);
        } else {
            n_color = [0; 3];
        }

        data.push_vertex(last1, [0.0, 0.0], byte_color4(n_color), None);
        data.push_vertex(saved_last2, [1.0, 1.0], byte_color4(saved_color), None);
        data.push_vertex(last1, [0.0, 0.0], byte_color4(n_color), None);
        data.push_vertex(last2, [1.0, 0.0], byte_color4(n_color), None);

        screen_last = screen;
    }
    data
}

// ---------------------------------------------------------------- entity endpoints
#[derive(Clone, Debug, Default)]
pub struct BeamEntitySnapshot {
    pub index: i32,
    pub origin: Vec3,
    pub attachments: Vec<Vec3>,
}

/// ComputeBeamEntPosition по снапшоту сущности (viewmodel-подмена при
/// виде от первого лица — через `viewent_origin` вызывающего).
pub fn compute_beam_ent_position(
    beam_ent: i32,
    ent: &BeamEntitySnapshot,
    playernum: i32,
    thirdperson: bool,
    viewent_origin: Vec3,
) -> Option<Vec3> {
    let n_attachment = if beam_ent < 0 {
        beament_attachment(beam_ent.wrapping_neg())
    } else {
        beament_attachment(beam_ent)
    };
    if n_attachment > 0 {
        ent.attachments.get((n_attachment - 1) as usize).copied()
    } else if (ent.index - 1) == playernum && !thirdperson {
        Some(viewent_origin)
    } else {
        Some(ent.origin)
    }
}

pub fn recompute_beam_endpoints(
    beam: &mut Beam,
    time: f32,
    entity_position: &dyn Fn(i32) -> Option<Vec3>,
) -> bool {
    if beam.flags & FBEAM_STARTENTITY != 0 {
        if let Some(p) = entity_position(beam.start_entity) {
            beam.source = p;
            beam.flags |= FBEAM_STARTVISIBLE;
        } else if beam.flags & FBEAM_FOREVER == 0 {
            beam.flags &= !FBEAM_STARTENTITY;
        }
        if beam.flags & FBEAM_STARTVISIBLE == 0 {
            return false;
        }
    }
    if beam.flags & FBEAM_ENDENTITY != 0 {
        if let Some(p) = entity_position(beam.end_entity) {
            beam.target = p;
            beam.flags |= FBEAM_ENDVISIBLE;
        } else if beam.flags & FBEAM_FOREVER == 0 {
            beam.flags &= !FBEAM_ENDENTITY;
            beam.die = time;
            return false;
        } else {
            return false;
        }
        if beam.flags & FBEAM_ENDVISIBLE == 0 {
            return false;
        }
    }
    true
}

pub fn beam_attempt_to_die(beam: &Beam, time: f32) -> bool {
    if beam.flags & FBEAM_FOREVER != 0 {
        return false;
    }
    if beam.typ == TE_BEAMFOLLOW && !beam.particles.is_empty() {
        return false;
    }
    beam.die <= time
}

// ---------------------------------------------------------------- cull
pub struct CullBeamContext<'a> {
    pub current_beam_effects: Option<u32>,
    pub mirror_view: bool,
    pub box_visible: &'a dyn Fn(Vec3, Vec3) -> bool,
    pub cull_box: &'a dyn Fn(Vec3, Vec3) -> bool,
}

pub fn cull_beam(start: Vec3, end: Vec3, pvs_only: bool, ctx: &CullBeamContext) -> bool {
    if let Some(effects) = ctx.current_beam_effects {
        if effects & EF_NOREFLECT != 0 && ctx.mirror_view {
            return true;
        }
        if effects & EF_REFLECTONLY != 0 && !ctx.mirror_view {
            return true;
        }
    }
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
    if (ctx.box_visible)(mins, maxs) && (pvs_only || !(ctx.cull_box)(mins, maxs)) {
        return false;
    }
    true
}

// ---------------------------------------------------------------- update
pub struct BeamUpdateContext<'a> {
    pub time: f32,
    pub in_game: bool,
    pub paused: bool,
    pub model_is_bad: bool, // Mod_GetType == mod_bad
    pub noise: &'a mut NoiseArray,
    pub random: &'a mut dyn FnMut(f32, f32) -> f32,
    pub entity_position: &'a dyn Fn(i32) -> Option<Vec3>,
    pub cull: &'a dyn Fn(&Beam) -> bool,
}

pub fn update_beam(beam: &mut Beam, frametime: f32, ctx: &mut BeamUpdateContext) {
    let time = ctx.time;
    beam.flags |= FBEAM_ISACTIVE;
    if ctx.model_is_bad {
        beam.flags &= !FBEAM_ISACTIVE;
        beam.die = time;
        return;
    }
    beam.freq += frametime;

    if ctx.in_game && !ctx.paused {
        ctx.noise[0] = 0.0;
        ctx.noise[NOISE_DIVISIONS] = 0.0;
    }
    if beam.amplitude != 0.0 && ctx.in_game && !ctx.paused {
        if beam.flags & FBEAM_SINENOISE != 0 {
            sine_noise(ctx.noise, NOISE_DIVISIONS);
        } else {
            frac_noise(ctx.noise, NOISE_DIVISIONS, 1.0, &mut *ctx.random);
        }
    }

    if beam.flags & (FBEAM_STARTENTITY | FBEAM_ENDENTITY) != 0 {
        if !recompute_beam_endpoints(beam, time, ctx.entity_position) {
            beam.flags &= !FBEAM_ISACTIVE;
            return;
        }
        beam.delta = v_sub(beam.target, beam.source);
        beam.segments = segments_for_amplitude(vec_length(beam.delta), beam.amplitude);
    }

    if beam.typ == TE_BEAMPOINTS && (ctx.cull)(beam) {
        beam.flags &= !FBEAM_ISACTIVE;
        return;
    }

    if beam.flags & (FBEAM_FADEIN | FBEAM_FADEOUT) != 0 {
        let mut t = beam.freq + (beam.die - time);
        if t != 0.0 {
            t = 1.0 - beam.freq / t;
        }
        beam.t = t;
    }
}

// ---------------------------------------------------------------- draw dispatch
#[derive(Clone, Copy, Debug, Default)]
pub struct DrawBeamOptions {
    pub model_is_bad: bool,
    pub follow_brightness: Option<f32>, // HACKHACK из CL_DrawBeam для TE_BEAMFOLLOW
    pub sprite_valid: bool,
    pub ring_visible: bool,
}

#[derive(Clone, Debug)]
pub struct BeamDrawResult {
    pub data: VertexData,
    pub frame: i32,
    pub rendermode: i32,
    pub color: Vec3,
    pub cull_both_sides: bool,
}

/// CL_DrawBeam без GL: возвращает геометрию+frame/rendermode/color.
/// TE_BEAMFOLLOW здесь None — у него свой путь (BeamPool::draw_beam_follow_geometry,
/// которому нужно мутировать пул частиц).
#[allow(clippy::too_many_arguments)]
pub fn draw_beam_geometry(
    beam: &mut Beam,
    time: f32,
    view: &ViewBasis,
    noise: &mut NoiseArray,
    random: &mut dyn FnMut(f32, f32) -> f32,
    world_to_screen: &dyn Fn(Vec3) -> Vec3,
    opts: &DrawBeamOptions,
) -> Option<BeamDrawResult> {
    if beam.flags & FBEAM_ISACTIVE == 0 || vec_length(beam.delta) < 0.1 {
        return None;
    }
    if opts.model_is_bad {
        beam.die = time;
        return None;
    }
    if beam.frame_count <= 0 {
        return None; // в C — деление по модулю на 0 (UB)
    }
    if !opts.sprite_valid {
        return None;
    }
    let frame = ((beam.frame + time * beam.frame_rate) as i32) % beam.frame_count;
    let rendermode = if beam.flags & FBEAM_SOLID != 0 {
        KRENDER_NORMAL
    } else {
        KRENDER_TRANSADD
    };

    let src_color = [beam.r, beam.g, beam.b];
    let mut color = if beam.flags & FBEAM_FADEIN != 0 {
        v_scale(src_color, beam.t)
    } else if beam.flags & FBEAM_FADEOUT != 0 {
        v_scale(src_color, 1.0 - beam.t)
    } else {
        src_color
    };
    if beam.typ == TE_BEAMFOLLOW {
        if let Some(b) = opts.follow_brightness {
            beam.brightness = b;
        }
    }
    color = v_scale(color, beam.brightness / 255.0);
    color = v_scale(color, 1.0 / 255.0);

    let mut cull_both = false;
    let data = match beam.typ {
        TE_BEAMDISK => generate_disk(
            beam.source,
            beam.delta,
            beam.width,
            beam.amplitude,
            beam.freq,
            beam.speed,
            beam.segments,
            color,
        ),
        TE_BEAMTORUS | TE_BEAMCYLINDER => {
            cull_both = true;
            generate_cylinder(
                beam.source,
                beam.delta,
                beam.width,
                beam.amplitude,
                beam.freq,
                beam.speed,
                beam.segments,
                color,
            )
        }
        TE_BEAMPOINTS => generate_segs(
            beam.source,
            beam.delta,
            beam.width,
            beam.amplitude,
            beam.freq,
            beam.speed,
            beam.segments,
            beam.flags,
            color,
            noise,
            view,
        ),
        TE_BEAMRING => generate_ring(
            beam.source,
            beam.delta,
            beam.width,
            beam.amplitude,
            beam.freq,
            beam.speed,
            beam.segments,
            color,
            noise,
            view,
            opts.ring_visible,
            world_to_screen,
            random,
        ),
        TE_BEAMHOSE => generate_laser(
            beam.source,
            beam.delta,
            beam.width,
            beam.amplitude,
            beam.freq,
            beam.speed,
            beam.segments,
            beam.flags,
            color,
            noise,
            view,
        )?,
        TE_BEAMFOLLOW => return None,
        _ => return None,
    };
    Some(BeamDrawResult {
        data,
        frame,
        rendermode,
        color,
        cull_both_sides: cull_both,
    })
}

// ---------------------------------------------------------------- custom (server) beams
#[derive(Clone, Debug, Default)]
pub struct CustomBeamEntity {
    pub model_is_sprite: bool,
    pub modelindex: i32,
    pub rendermode: i32,
    pub frame: f32,
    pub framerate: f32,
    pub animtime: f32, // -> speed
    pub origin: Vec3,
    pub angles: Vec3, // -> target
    pub sequence: i32, // -> startEntity
    pub skin: i32, // -> endEntity
    pub scale: f32, // -> width
    pub body: i32,
    pub renderamt: f32,
    pub rendercolor: [f32; 3],
    pub frame_count: i32,
}

/// CL_DrawCustomBeam: сборка временного BEAM из curstate (без update/draw).
pub fn beam_from_custom_entity(ent: &CustomBeamEntity, time: f32) -> Option<Beam> {
    if !ent.model_is_sprite {
        return None;
    }
    let beam_type = ent.rendermode & 0x0F;
    let beam_flags = ent.rendermode & 0xF0;
    let mut beam = Beam {
        model_index: ent.modelindex,
        frame: ent.frame,
        frame_rate: ent.framerate,
        speed: ent.animtime,
        frame_count: ent.frame_count,
        source: ent.origin,
        target: ent.angles,
        freq: time * ent.animtime,
        start_entity: ent.sequence,
        end_entity: ent.skin,
        width: ent.scale,
        amplitude: ent.body as f32 * 0.1,
        brightness: ent.renderamt,
        r: ent.rendercolor[0],
        g: ent.rendercolor[1],
        b: ent.rendercolor[2],
        ..Default::default()
    };
    beam.delta = v_sub(beam.target, beam.source);
    beam.segments = segments_for_amplitude(vec_length(beam.delta), beam.amplitude);

    match beam_type {
        BEAM_ENTS => {
            beam.typ = TE_BEAMPOINTS;
            beam.flags = FBEAM_STARTENTITY | FBEAM_ENDENTITY;
        }
        BEAM_HOSE => {
            beam.typ = TE_BEAMHOSE;
            beam.flags = FBEAM_STARTENTITY | FBEAM_ENDENTITY;
        }
        BEAM_ENTPOINT => {
            beam.typ = TE_BEAMPOINTS;
            if beam.start_entity != 0 {
                beam.flags |= FBEAM_STARTENTITY;
            }
            if beam.end_entity != 0 {
                beam.flags |= FBEAM_ENDENTITY;
            }
        }
        _ => {} // BEAM_POINTS: уже заполнено, type=0
    }
    beam.flags |= (beam_flags as u32) & (FBEAM_SINENOISE | FBEAM_SOLID | FBEAM_SHADEIN | FBEAM_SHADEOUT);
    Some(beam)
}

/// Фильтр fTrans из CL_DrawBeams для custom beams.
pub fn custom_beam_visible(rendermode: i32, f_trans: bool) -> bool {
    let solid = (rendermode & 0xF0) as u32 & FBEAM_SOLID != 0;
    if f_trans && solid {
        return false;
    }
    if !f_trans && !solid {
        return false;
    }
    true
}

#[derive(Default)]
pub struct CustomBeamList {
    pub ids: Vec<i32>,
}
impl CustomBeamList {
    /// CL_AddCustomBeam: false при переполнении (>= MAX_SERVERBEAMS) или None.
    pub fn add(&mut self, id: Option<i32>) -> bool {
        if self.ids.len() >= MAX_SERVERBEAMS {
            return false;
        }
        match id {
            Some(v) => {
                self.ids.push(v);
                true
            }
            None => false,
        }
    }
}

// ---------------------------------------------------------------- pool (VIEWBEAMS MANAGEMENT)
#[derive(Clone, Copy, Debug, Default)]
pub struct ModelInfo {
    pub is_sprite: bool,
    pub frame_count: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct BeamSpriteOutcome {
    pub beam: Option<usize>,
    pub sprite_position: Vec3,
    pub sprite_index: i32,
    pub sprite_scale: f32, // CL_DefaultSprite(end, spriteIndex, 1.0)
}

pub struct BeamPool {
    pub beams: Vec<Beam>,
    pub free_beams: VecDeque<usize>,
    pub active: Vec<usize>,
    pub free_trails: Vec<Particle>,
}

impl BeamPool {
    /// CL_InitViewBeams + CL_ClearViewBeams.
    pub fn new(max_beams: usize) -> Self {
        BeamPool {
            beams: vec![Beam::default(); max_beams],
            free_beams: (0..max_beams).collect(),
            active: Vec::new(),
            free_trails: vec![Particle::default(); max_beams * BEAM_TRAILS],
        }
    }

    pub fn clear_beams(&mut self) {
        if self.beams.is_empty() {
            return;
        }
        for b in &mut self.beams {
            *b = Beam::default();
        }
        let n = self.beams.len();
        self.free_beams = (0..n).collect();
        self.active.clear();
        self.free_trails = vec![Particle::default(); n * BEAM_TRAILS];
    }

    /// CL_AllocBeam: die = cl.time, луч в голову active list.
    pub fn alloc_beam(&mut self, time: f32) -> Option<usize> {
        let id = self.free_beams.pop_front()?;
        self.beams[id] = Beam::default();
        self.beams[id].die = time;
        self.active.insert(0, id);
        Some(id)
    }

    /// CL_FreeDeadTrails для одного луча (die < time — в free list пула).
    pub fn free_dead_trails(&mut self, beam_id: usize, time: f32) -> usize {
        if beam_id >= self.beams.len() {
            return 0;
        }
        let old = std::mem::take(&mut self.beams[beam_id].particles);
        let mut kept = Vec::with_capacity(old.len());
        let mut freed = 0usize;
        for p in old {
            if p.die < time {
                self.free_trails.push(p);
                freed += 1;
            } else {
                kept.push(p);
            }
        }
        self.beams[beam_id].particles = kept;
        freed
    }

    /// CL_FreeBeam.
    pub fn free_beam(&mut self, id: usize, time: f32) {
        self.free_dead_trails(id, time);
        self.active.retain(|&x| x != id);
        if id < self.beams.len() && !self.free_beams.contains(&id) {
            self.free_beams.push_front(id);
        }
    }

    /// CL_KillDeadBeams. `lookup(startEntity) -> ключ сущности`;
    /// kept-лучи переставляются в голову нового списка (как в C).
    pub fn kill_dead_beams(
        &mut self,
        dead_key: u32,
        time: f32,
        lookup: &dyn Fn(i32) -> Option<u32>,
    ) {
        let snapshot = self.active.clone();
        let mut new_active: Vec<usize> = Vec::new();
        for id in snapshot {
            let mut keep = true;
            let mut should_free = false;
            if id < self.beams.len() {
                let b = &mut self.beams[id];
                if lookup(b.start_entity) == Some(dead_key) {
                    b.flags &= !(FBEAM_STARTENTITY | FBEAM_ENDENTITY);
                    if b.typ != TE_BEAMFOLLOW {
                        b.die = time - 0.1;
                        for p in &mut b.particles {
                            p.die = time - 0.1;
                        }
                        keep = false;
                        should_free = true;
                    }
                }
            }
            if keep {
                new_active.insert(0, id);
            } else if should_free {
                self.free_beam(id, time);
            }
        }
        self.active = new_active;
    }

    /// CL_BeamKill.
    pub fn beam_kill(
        &mut self,
        dead_ent: i32,
        time: f32,
        lookup: &dyn Fn(i32) -> Option<u32>,
    ) {
        if let Some(key) = lookup(dead_ent) {
            self.kill_dead_beams(key, time, lookup);
        }
    }

    /// Цикл CL_DrawBeams по временным лучам: solid-фильтр по fTrans,
    /// retire мёртвых, update-хук, сбор отрисовываемых id.
    /// Отличие: Vec-удаление не теряет solid-пропущенные лучи, как
    /// pPrev-баг в C (там pPrev не двигался при continue).
    pub fn process_active_beams(
        &mut self,
        f_trans: bool,
        time: f32,
        update: &mut dyn FnMut(&mut BeamPool, usize),
    ) -> Vec<usize> {
        let snapshot = self.active.clone();
        let mut drawn = Vec::new();
        for id in snapshot {
            if !self.active.contains(&id) {
                continue;
            }
            let solid = self
                .beams
                .get(id)
                .map(|b| b.flags & FBEAM_SOLID != 0)
                .unwrap_or(false);
            if f_trans && solid {
                continue;
            }
            if !f_trans && !solid {
                continue;
            }
            let dead = self
                .beams
                .get(id)
                .map(|b| beam_attempt_to_die(b, time))
                .unwrap_or(false);
            if dead {
                self.free_beam(id, time);
                continue;
            }
            update(self, id);
            drawn.push(id);
        }
        drawn
    }

    /// CL_DrawBeamFollow: free dead trails, spawn частицы при движении
    /// >= 32 units (или первой), генерация ленты, дрейф по vel.
    pub fn draw_beam_follow_geometry(
        &mut self,
        id: usize,
        time: f32,
        frametime: f32,
        color: Vec3,
        view: &ViewBasis,
        world_to_screen: &dyn Fn(Vec3) -> Vec3,
    ) -> Option<VertexData> {
        if id >= self.beams.len() {
            return None;
        }
        self.free_dead_trails(id, time);
        let mut div = 0.0f32;
        let mut spawned = false;
        {
            let beam = &mut self.beams[id];
            if beam.flags & FBEAM_STARTENTITY != 0 {
                if !beam.particles.is_empty() {
                    let delta = v_sub(beam.particles[0].org, beam.source);
                    div = vec_length(delta);
                    if div >= 32.0 {
                        if let Some(mut p) = self.free_trails.pop() {
                            p.org = beam.source;
                            p.die = time + beam.amplitude;
                            p.vel = [0.0; 3];
                            beam.particles.insert(0, p);
                            spawned = true;
                        }
                    }
                } else if let Some(mut p) = self.free_trails.pop() {
                    p.org = beam.source;
                    p.die = time + beam.amplitude;
                    p.vel = [0.0; 3];
                    beam.particles.insert(0, p);
                    spawned = true;
                    div = 0.0;
                }
            }
        }
        if self.beams[id].particles.is_empty() {
            return None;
        }
        let (initial_point, initial_screen, initial_screen_last) =
            if !spawned && div != 0.0 {
                let b = &self.beams[id];
                (
                    b.source,
                    world_to_screen(b.particles[0].org),
                    world_to_screen(b.source),
                )
            } else if self.beams[id].particles.len() >= 2 {
                let b = &self.beams[id];
                (
                    b.particles[0].org,
                    world_to_screen(b.particles[1].org),
                    world_to_screen(b.particles[0].org),
                )
            } else {
                return None;
            };
        let (die, width, amplitude) = {
            let b = &self.beams[id];
            (b.die, b.width, b.amplitude)
        };
        let data = generate_beam_follow(
            &self.beams[id].particles,
            initial_point,
            initial_screen,
            initial_screen_last,
            die,
            time,
            width,
            amplitude,
            color,
            view,
            world_to_screen,
        );
        for p in &mut self.beams[id].particles {
            p.org = v_add(p.org, v_scale(p.vel, frametime));
        }
        Some(data)
    }

    // ------------------------------------------------------------ конструкторы CL_Beam*
    #[allow(clippy::too_many_arguments)]
    pub fn beam_ents(
        &mut self,
        start_ent: i32,
        end_ent: i32,
        model_index: i32,
        life: f32,
        width: f32,
        amplitude: f32,
        brightness: f32,
        speed: f32,
        start_frame: i32,
        framerate: f32,
        r: f32,
        g: f32,
        b: f32,
        model: ModelInfo,
        time: f32,
        ents_valid: bool,
    ) -> Option<usize> {
        if !model.is_sprite {
            return None;
        }
        if life != 0.0 && !ents_valid {
            return None;
        }
        let id = self.alloc_beam(time)?;
        self.beams[id].die += life;
        {
            let beam = &mut self.beams[id];
            beam.typ = TE_BEAMPOINTS;
            beam.model_index = model_index;
            beam.start_entity = start_ent;
            beam.end_entity = end_ent;
            beam.frame = start_frame as f32;
            beam.frame_rate = framerate;
            beam.frame_count = model.frame_count;
            beam.freq = time * speed;
            beam.flags = FBEAM_STARTENTITY | FBEAM_ENDENTITY;
            if life == 0.0 {
                beam.flags |= FBEAM_FOREVER;
            }
            beam.width = width;
            beam.amplitude = amplitude * 10.0;
            beam.speed = speed;
            beam_normalize_color(beam, r, g, b, brightness);
        }
        Some(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn beam_points(
        &mut self,
        start: Vec3,
        end: Vec3,
        model_index: i32,
        life: f32,
        width: f32,
        amplitude: f32,
        brightness: f32,
        speed: f32,
        start_frame: i32,
        framerate: f32,
        r: f32,
        g: f32,
        b: f32,
        model: ModelInfo,
        time: f32,
        culled_pvs: bool,
    ) -> Option<usize> {
        if !model.is_sprite {
            return None;
        }
        if life != 0.0 && culled_pvs {
            return None;
        }
        let id = self.alloc_beam(time)?;
        self.beams[id].die += life;
        {
            let beam = &mut self.beams[id];
            beam.typ = TE_BEAMPOINTS;
            beam.model_index = model_index;
            beam.source = start;
            beam.target = end;
            beam.frame = start_frame as f32;
            beam.frame_rate = framerate;
            beam.frame_count = model.frame_count;
            beam.freq = time * speed;
            if life == 0.0 {
                beam.flags |= FBEAM_FOREVER;
            }
            beam.width = width;
            beam.amplitude = amplitude;
            beam.speed = speed;
            beam_normalize_color(beam, r, g, b, brightness);
            beam.delta = v_sub(beam.target, beam.source);
            beam.segments = segments_for_amplitude(vec_length(beam.delta), beam.amplitude);
        }
        Some(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn beam_lightning(
        &mut self,
        start: Vec3,
        end: Vec3,
        model_index: i32,
        life: f32,
        width: f32,
        amplitude: f32,
        brightness: f32,
        speed: f32,
        model: ModelInfo,
        time: f32,
        culled_pvs: bool,
    ) -> Option<usize> {
        self.beam_points(
            start, end, model_index, life, width, amplitude, brightness, speed, 0, 1.0, 255.0,
            255.0, 255.0, model, time, culled_pvs,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn beam_circle_points(
        &mut self,
        beam_type: i32,
        start: Vec3,
        end: Vec3,
        model_index: i32,
        life: f32,
        width: f32,
        amplitude: f32,
        brightness: f32,
        speed: f32,
        start_frame: i32,
        framerate: f32,
        r: f32,
        g: f32,
        b: f32,
        model: ModelInfo,
        time: f32,
    ) -> Option<usize> {
        if !model.is_sprite {
            return None;
        }
        let id = self.alloc_beam(time)?;
        self.beams[id].die += life;
        {
            let beam = &mut self.beams[id];
            beam.typ = beam_type;
            beam.model_index = model_index;
            beam.source = start;
            beam.target = end;
            beam.frame = start_frame as f32;
            beam.frame_rate = framerate;
            beam.frame_count = model.frame_count;
            beam.freq = time * speed;
            if life == 0.0 {
                beam.flags |= FBEAM_FOREVER;
            }
            beam.width = width;
            beam.amplitude = amplitude;
            beam.speed = speed;
            beam_normalize_color(beam, r, g, b, brightness);
            beam.delta = v_sub(beam.target, beam.source);
            beam.segments = segments_for_amplitude(vec_length(beam.delta), beam.amplitude);
        }
        Some(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn beam_ent_point(
        &mut self,
        start_ent: i32,
        end: Vec3,
        model_index: i32,
        life: f32,
        width: f32,
        amplitude: f32,
        brightness: f32,
        speed: f32,
        start_frame: i32,
        framerate: f32,
        r: f32,
        g: f32,
        b: f32,
        model: ModelInfo,
        time: f32,
        ents_valid: bool,
    ) -> Option<usize> {
        if !model.is_sprite {
            return None;
        }
        if life != 0.0 && !ents_valid {
            return None;
        }
        let id = self.alloc_beam(time)?;
        self.beams[id].die += life;
        {
            let beam = &mut self.beams[id];
            beam.typ = TE_BEAMPOINTS;
            beam.flags = FBEAM_STARTENTITY;
            beam.model_index = model_index;
            beam.start_entity = start_ent;
            beam.target = end;
            beam.frame = start_frame as f32;
            beam.frame_rate = framerate;
            beam.frame_count = model.frame_count;
            beam.freq = time * speed;
            if life == 0.0 {
                beam.flags |= FBEAM_FOREVER;
            }
            beam.width = width;
            beam.amplitude = amplitude * 10.0;
            beam.speed = speed;
            beam_normalize_color(beam, r, g, b, brightness);
            beam.delta = v_sub(beam.target, beam.source);
            beam.segments = segments_for_amplitude(vec_length(beam.delta), beam.amplitude);
        }
        Some(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn beam_ring(
        &mut self,
        start_ent: i32,
        end_ent: i32,
        model_index: i32,
        life: f32,
        width: f32,
        amplitude: f32,
        brightness: f32,
        speed: f32,
        start_frame: i32,
        framerate: f32,
        r: f32,
        g: f32,
        b: f32,
        model: ModelInfo,
        time: f32,
        ents_valid: bool,
    ) -> Option<usize> {
        if !model.is_sprite {
            return None;
        }
        if life != 0.0 && !ents_valid {
            return None;
        }
        let id = self.alloc_beam(time)?;
        self.beams[id].die += life;
        {
            let beam = &mut self.beams[id];
            beam.typ = TE_BEAMRING;
            beam.model_index = model_index;
            beam.start_entity = start_ent;
            beam.end_entity = end_ent;
            beam.frame = start_frame as f32;
            beam.frame_rate = framerate;
            beam.frame_count = model.frame_count;
            beam.freq = time * speed;
            beam.flags = FBEAM_STARTENTITY | FBEAM_ENDENTITY;
            if life == 0.0 {
                beam.flags |= FBEAM_FOREVER;
            }
            beam.width = width;
            beam.amplitude = amplitude;
            beam.speed = speed;
            beam_normalize_color(beam, r, g, b, brightness);
        }
        Some(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn beam_follow(
        &mut self,
        start_ent: i32,
        model_index: i32,
        life: f32,
        width: f32,
        r: f32,
        g: f32,
        b: f32,
        bright: f32,
        model: ModelInfo,
        time: f32,
        ents_valid: bool,
    ) -> Option<usize> {
        if !model.is_sprite {
            return None;
        }
        if life != 0.0 && !ents_valid {
            return None;
        }
        let id = self.alloc_beam(time)?;
        self.beams[id].die += life;
        {
            let beam = &mut self.beams[id];
            beam.typ = TE_BEAMFOLLOW;
            beam.flags = FBEAM_STARTENTITY;
            beam.model_index = model_index;
            beam.start_entity = start_ent;
            beam.frame = 0.0;
            beam.frame_rate = 1.0;
            beam.frame_count = model.frame_count;
            if life == 0.0 {
                beam.flags |= FBEAM_FOREVER;
            }
            beam.freq = time;
            beam.width = width;
            beam.amplitude = life; // particle lifetime
            beam.speed = 1.0;
            beam_normalize_color(beam, r, g, b, bright);
        }
        Some(id)
    }

    /// CL_BeamSprite: луч + запрос спрайта в конце (CL_DefaultSprite — NEEDS).
    pub fn beam_sprite(
        &mut self,
        start: Vec3,
        end: Vec3,
        beam_index: i32,
        sprite_index: i32,
        model: ModelInfo,
        time: f32,
        culled_pvs: bool,
    ) -> BeamSpriteOutcome {
        let beam = self.beam_lightning(start, end, beam_index, 0.1, 1.0, 0.0, 255.0, 1.0, model, time, culled_pvs);
        BeamSpriteOutcome {
            beam,
            sprite_position: end,
            sprite_index,
            sprite_scale: 1.0,
        }
    }
}

/// CL_FreeDeadTrails на произвольном списке частиц.
pub fn free_dead_trails_in(particles: &mut Vec<Particle>, time: f32, free: &mut Vec<Particle>) -> usize {
    let old = std::mem::take(particles);
    let mut freed = 0usize;
    for p in old {
        if p.die < time {
            free.push(p);
            freed += 1;
        } else {
            particles.push(p);
        }
    }
    freed
}

// ---------------------------------------------------------------- CL_ParseViewBeam
pub trait BeamMessageReader {
    fn read_coord(&mut self) -> f32;
    fn read_short(&mut self) -> i32;
    fn read_byte(&mut self) -> i32;
}

#[derive(Clone, Copy, Debug)]
pub struct ParseBeamContext {
    pub time: f32,
    pub model: ModelInfo,
    pub ents_valid: bool,
    pub culled_pvs: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum ParseBeamOutcome {
    Created(usize),
    NotCreated,
    Sprite(BeamSpriteOutcome),
    Killed(i32),
    Obsolete,
    Unknown,
}

fn created(id: Option<usize>) -> ParseBeamOutcome {
    match id {
        Some(i) => ParseBeamOutcome::Created(i),
        None => ParseBeamOutcome::NotCreated,
    }
}

fn read_vec3(reader: &mut dyn BeamMessageReader) -> Vec3 {
    let a = reader.read_coord();
    let b = reader.read_coord();
    let c = reader.read_coord();
    [a, b, c]
}

/// CL_ParseViewBeam: порядок чтения и масштабы байтов — как в C
/// (внимательно: у TE_BEAMPOINTS noise и frameRate без 0.01/0.1,
/// у TE_BEAMENTS frameRate*0.1, у TORUS/DISK/CYLINDER width без 0.1).
pub fn parse_view_beam(
    reader: &mut dyn BeamMessageReader,
    beam_type: i32,
    pool: &mut BeamPool,
    ctx: &ParseBeamContext,
) -> ParseBeamOutcome {
    match beam_type {
        TE_BEAMPOINTS => {
            let start = read_vec3(reader);
            let end = read_vec3(reader);
            let model_index = reader.read_short();
            let start_frame = reader.read_byte();
            let frame_rate = reader.read_byte() as f32;
            let life = reader.read_byte() as f32 * 0.1;
            let width = reader.read_byte() as f32 * 0.1;
            let noise = reader.read_byte() as f32 * 0.1;
            let r = reader.read_byte() as f32;
            let g = reader.read_byte() as f32;
            let b = reader.read_byte() as f32;
            let brightness = reader.read_byte() as f32;
            let speed = reader.read_byte() as f32 * 0.1;
            created(pool.beam_points(start, end, model_index, life, width, noise, brightness, speed, start_frame, frame_rate, r, g, b, ctx.model, ctx.time, ctx.culled_pvs))
        }
        TE_BEAMENTPOINT => {
            let start_ent = reader.read_short();
            let end = read_vec3(reader);
            let model_index = reader.read_short();
            let start_frame = reader.read_byte();
            let frame_rate = reader.read_byte() as f32;
            let life = reader.read_byte() as f32 * 0.1;
            let width = reader.read_byte() as f32 * 0.1;
            let noise = reader.read_byte() as f32 * 0.01;
            let r = reader.read_byte() as f32;
            let g = reader.read_byte() as f32;
            let b = reader.read_byte() as f32;
            let brightness = reader.read_byte() as f32;
            let speed = reader.read_byte() as f32 * 0.1;
            created(pool.beam_ent_point(start_ent, end, model_index, life, width, noise, brightness, speed, start_frame, frame_rate, r, g, b, ctx.model, ctx.time, ctx.ents_valid))
        }
        TE_LIGHTNING => {
            let start = read_vec3(reader);
            let end = read_vec3(reader);
            let life = reader.read_byte() as f32 * 0.1;
            let width = reader.read_byte() as f32 * 0.1;
            let noise = reader.read_byte() as f32 * 0.1;
            let model_index = reader.read_short();
            created(pool.beam_lightning(start, end, model_index, life, width, noise, 255.0, 1.0, ctx.model, ctx.time, ctx.culled_pvs))
        }
        TE_BEAMENTS => {
            let start_ent = reader.read_short();
            let end_ent = reader.read_short();
            let model_index = reader.read_short();
            let start_frame = reader.read_byte();
            let frame_rate = reader.read_byte() as f32 * 0.1;
            let life = reader.read_byte() as f32 * 0.1;
            let width = reader.read_byte() as f32 * 0.1;
            let noise = reader.read_byte() as f32 * 0.01;
            let r = reader.read_byte() as f32;
            let g = reader.read_byte() as f32;
            let b = reader.read_byte() as f32;
            let brightness = reader.read_byte() as f32;
            let speed = reader.read_byte() as f32 * 0.1;
            created(pool.beam_ents(start_ent, end_ent, model_index, life, width, noise, brightness, speed, start_frame, frame_rate, r, g, b, ctx.model, ctx.time, ctx.ents_valid))
        }
        TE_BEAM | TE_BEAMHOSE => ParseBeamOutcome::Obsolete,
        TE_BEAMSPRITE => {
            let start = read_vec3(reader);
            let end = read_vec3(reader);
            let model_index = reader.read_short();
            let sprite_index = reader.read_short();
            ParseBeamOutcome::Sprite(pool.beam_sprite(start, end, model_index, sprite_index, ctx.model, ctx.time, ctx.culled_pvs))
        }
        TE_BEAMTORUS | TE_BEAMDISK | TE_BEAMCYLINDER => {
            let start = read_vec3(reader);
            let end = read_vec3(reader);
            let model_index = reader.read_short();
            let start_frame = reader.read_byte();
            let frame_rate = reader.read_byte() as f32 * 0.1;
            let life = reader.read_byte() as f32 * 0.1;
            let width = reader.read_byte() as f32;
            let noise = reader.read_byte() as f32 * 0.1;
            let r = reader.read_byte() as f32;
            let g = reader.read_byte() as f32;
            let b = reader.read_byte() as f32;
            let brightness = reader.read_byte() as f32;
            let speed = reader.read_byte() as f32 * 0.1;
            created(pool.beam_circle_points(beam_type, start, end, model_index, life, width, noise, brightness, speed, start_frame, frame_rate, r, g, b, ctx.model, ctx.time))
        }
        TE_BEAMFOLLOW => {
            let start_ent = reader.read_short();
            let model_index = reader.read_short();
            let life = reader.read_byte() as f32 * 0.1;
            let width = reader.read_byte() as f32;
            let r = reader.read_byte() as f32;
            let g = reader.read_byte() as f32;
            let b = reader.read_byte() as f32;
            let brightness = reader.read_byte() as f32;
            created(pool.beam_follow(start_ent, model_index, life, width, r, g, b, brightness, ctx.model, ctx.time, ctx.ents_valid))
        }
        TE_BEAMRING => {
            let start_ent = reader.read_short();
            let end_ent = reader.read_short();
            let model_index = reader.read_short();
            let start_frame = reader.read_byte();
            let frame_rate = reader.read_byte() as f32;
            let life = reader.read_byte() as f32 * 0.1;
            let width = reader.read_byte() as f32 * 0.1;
            let noise = reader.read_byte() as f32 * 0.1;
            let r = reader.read_byte() as f32;
            let g = reader.read_byte() as f32;
            let b = reader.read_byte() as f32;
            let brightness = reader.read_byte() as f32;
            let speed = reader.read_byte() as f32 * 0.1;
            created(pool.beam_ring(start_ent, end_ent, model_index, life, width, noise, brightness, speed, start_frame, frame_rate, r, g, b, ctx.model, ctx.time, ctx.ents_valid))
        }
        TE_KILLBEAM => {
            let start_ent = reader.read_short();
            ParseBeamOutcome::Killed(start_ent)
        }
        _ => ParseBeamOutcome::Unknown,
    }
}

// ---------------------------------------------------------------- CL_ReadLineFile_f
pub fn line_file_name(mapname: &str) -> String {
    // C: char filename[64]; snprintf("maps/%s.lin") — обрезка до 63 символов.
    format!("maps/{mapname}.lin").chars().take(63).collect()
}

#[derive(Clone, Debug, Default)]
pub struct LineFileParse {
    pub lines: Vec<(Vec3, Vec3)>,
    pub corrupted: bool,
}

fn next_float(tokens: &[&str], idx: &mut usize) -> Option<f32> {
    let t = tokens.get(*idx)?;
    *idx += 1;
    Some(t.parse::<f32>().unwrap_or(0.0))
}

/// Разбор содержимого .lin (COM_ParseFile по whitespace ≈ split_whitespace):
/// тройка координат, токен '-' , тройка координат. Битый сепаратор —
/// corrupted=true и стоп, как MsgDev в C.
pub fn parse_line_file(text: &str) -> LineFileParse {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut idx = 0usize;
    let mut out = LineFileParse::default();
    loop {
        let x = match next_float(&tokens, &mut idx) {
            Some(v) => v,
            None => break,
        };
        let y = match next_float(&tokens, &mut idx) {
            Some(v) => v,
            None => break,
        };
        let z = match next_float(&tokens, &mut idx) {
            Some(v) => v,
            None => break,
        };
        let sep = match tokens.get(idx) {
            Some(t) => *t,
            None => break,
        };
        idx += 1;
        if !sep.starts_with('-') {
            out.corrupted = true;
            break;
        }
        let x2 = match next_float(&tokens, &mut idx) {
            Some(v) => v,
            None => break,
        };
        let y2 = match next_float(&tokens, &mut idx) {
            Some(v) => v,
            None => break,
        };
        let z2 = match next_float(&tokens, &mut idx) {
            Some(v) => v,
            None => break,
        };
        out.lines.push(([x, y, z], [x2, y2, z2]));
    }
    out
}

/// Создание лучей из .lin: life=99999 width=2 amp=0 bright=255 speed=0
/// frame=0 rate=0 rgb(255,0,0); стоп при первом неуспехе alloc.
pub fn add_line_file_beams(
    pool: &mut BeamPool,
    lines: &[(Vec3, Vec3)],
    model_index: i32,
    model: ModelInfo,
    time: f32,
) -> usize {
    let mut count = 0usize;
    for (p1, p2) in lines {
        match pool.beam_points(
            *p1, *p2, model_index, 99999.0, 2.0, 0.0, 255.0, 0.0, 0, 0.0, 255.0, 0.0, 0.0, model,
            time, false,
        ) {
            Some(_) => count += 1,
            None => break,
        }
    }
    count
}

// ---------------------------------------------------------------- tests
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn test_view() -> ViewBasis {
        ViewBasis {
            vieworg: [0.0, 10.0, 0.0],
            vforward: [0.0, 1.0, 0.0],
            vup: [0.0, 0.0, 1.0],
            vright: [1.0, 0.0, 0.0],
        }
    }

    #[test]
    fn segs_straight_strip() {
        let noise = [0.0f32; 65];
        let data = generate_segs(
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            10.0,
            0.0,
            0.0,
            0.0,
            3,
            0,
            [1.0, 0.5, 0.0],
            &noise,
            &test_view(),
        );
        assert_eq!(data.vertex_count(), 6);
        // normal = +Z, half width = width(2*10)*0.5*... пара первого сегмента: +-10/2*2? width seg=20, hw=10
        assert_eq!(&data.positions[0..3], &[0.0, 0.0, 10.0]);
        assert_eq!(&data.positions[3..6], &[0.0, 0.0, -10.0]);
        assert_eq!(&data.uvs[0..4], &[0.0, 0.0, 1.0, 0.0]);
        // v второй пары: vStep = 100*0.01 * 0.5 = 0.5
        assert_eq!(data.uvs[5], 0.5);
        assert_eq!(&data.colors[0..4], &[1.0, 0.5, 0.0, 1.0]);
    }

    #[test]
    fn segs_shadein_only_first_black() {
        let noise = [0.0f32; 65];
        let data = generate_segs(
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            4.0,
            0.0,
            0.0,
            0.0,
            3,
            FBEAM_SHADEIN,
            [1.0, 1.0, 1.0],
            &noise,
            &test_view(),
        );
        // сегмент 0 brightness 0, сегмент 1 brightness 0.5
        assert_eq!(data.colors[0], 0.0);
        assert_eq!(data.colors[8], 0.5);
    }

    #[test]
    fn disk_center_then_rim() {
        let d = generate_disk([1.0, 2.0, 3.0], [0.0, 0.0, 10.0], 5.0, 0.0, 2.0, 0.0, 2, [1.0, 0.0, 0.0]);
        assert_eq!(d.vertex_count(), 4);
        assert_eq!(&d.positions[0..3], &[1.0, 2.0, 3.0]);
        // fraction 0: s=0,c=1,w=freq*dz=20 -> [1,22,3], uv (0, v)
        assert_eq!(&d.positions[3..6], &[1.0, 22.0, 3.0]);
        assert_eq!(&d.uvs[2..4], &[0.0, 0.0]);
    }

    #[test]
    fn cylinder_black_then_colored() {
        let d = generate_cylinder([0.0, 0.0, 0.0], [0.0, 0.0, 10.0], 3.0, 0.0, 2.0, 0.0, 2, [0.0, 1.0, 0.0]);
        assert_eq!(d.vertex_count(), 4);
        assert_eq!(&d.colors[0..4], &[0.0, 0.0, 0.0, 1.0]);
        assert_eq!(&d.positions[0..3], &[0.0, 20.0, 3.0]);
        assert_eq!(&d.colors[4..8], &[0.0, 1.0, 0.0, 1.0]);
        assert_eq!(&d.positions[3..6], &[0.0, 26.0, -3.0]);
    }

    #[test]
    fn ring_pairs_count() {
        let mut noise = [0.0f32; 65];
        let mut rng = |_a: f32, _b: f32| 0.0f32;
        let view = ViewBasis {
            vieworg: [0.0; 3],
            vforward: [0.0, 0.0, 1.0],
            vup: [0.0, 1.0, 0.0],
            vright: [1.0, 0.0, 0.0],
        };
        let d = generate_ring(
            [0.0, 0.0, 0.0],
            [20.0, 0.0, 0.0],
            5.0,
            0.0,
            0.0,
            0.0,
            2,
            [1.0, 1.0, 1.0],
            &mut noise,
            &view,
            true,
            &|p| p,
            &mut rng,
        );
        // segments 2*pi=6, i=0..=6, пары при i!=0 -> 6*2 вершин
        assert_eq!(d.vertex_count(), 12);
    }

    #[test]
    fn laser_fade_cases() {
        let view = ViewBasis {
            vieworg: [0.0, 50.0, 0.0],
            vforward: [-1.0, 0.0, 0.0],
            vup: [0.0, 0.0, 1.0],
            vright: [0.0, 1.0, 0.0],
        };
        assert!(laser_fade([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], &view).is_some());
        let view2 = ViewBasis {
            vforward: [1.0, 0.0, 0.0],
            ..view
        };
        // смотрим вдоль луча от источника -> abort
        assert!(laser_fade([0.0, 0.0, 0.0], [10.0, 0.0, 0.0], &view2).is_none());
    }

    #[test]
    fn normalize_color_cases() {
        let mut b = Beam::default();
        beam_normalize_color(&mut b, 0.0, 0.0, 0.0, 2.0);
        assert_eq!((b.r, b.g, b.b, b.brightness), (255.0, 255.0, 255.0, 2.0));
        beam_normalize_color(&mut b, 128.0, 64.0, 0.0, 0.5);
        assert!((b.r - 255.0).abs() < 1e-4);
        assert!((b.g - 127.5).abs() < 1e-4);
        assert!((b.brightness - 127.5).abs() < 1e-4);
    }

    #[test]
    fn frac_noise_midpoint() {
        let mut noise = [0.0f32; 65];
        let mut rng = |_a: f32, _b: f32| 0.5f32;
        frac_noise(&mut noise, 64, 1.0, &mut rng);
        assert_eq!(noise[32], 0.5);
        assert_eq!(noise[0], 0.0);
        assert_eq!(noise[64], 0.0);
    }

    #[test]
    fn pool_alloc_die_and_reuse() {
        let mut pool = BeamPool::new(2);
        let id = pool.alloc_beam(10.0).unwrap();
        assert_eq!(pool.beams[id].die, 10.0);
        assert!(beam_attempt_to_die(&pool.beams[id], 10.0));
        pool.beams[id].flags |= FBEAM_FOREVER;
        assert!(!beam_attempt_to_die(&pool.beams[id], 100.0));
        pool.free_beam(id, 10.0);
        assert!(pool.active.is_empty());
        let id2 = pool.alloc_beam(11.0).unwrap();
        assert_eq!(id2, id);
    }

    #[test]
    fn custom_beam_mapping() {
        let ent = CustomBeamEntity {
            model_is_sprite: true,
            modelindex: 7,
            rendermode: BEAM_ENTS | 0x10 | 0x20,
            origin: [0.0, 0.0, 0.0],
            angles: [10.0, 0.0, 0.0],
            body: 5,
            frame_count: 3,
            ..Default::default()
        };
        let beam = beam_from_custom_entity(&ent, 2.0).unwrap();
        assert_eq!(beam.typ, TE_BEAMPOINTS);
        assert_ne!(beam.flags & FBEAM_STARTENTITY, 0);
        assert_ne!(beam.flags & FBEAM_SINENOISE, 0);
        assert_ne!(beam.flags & FBEAM_SOLID, 0);
        assert!((beam.amplitude - 0.5).abs() < 1e-6);
        assert_eq!(beam.segments, 5);
    }

    struct FakeReader {
        coords: VecDeque<f32>,
        shorts: VecDeque<i32>,
        bytes: VecDeque<i32>,
    }
    impl BeamMessageReader for FakeReader {
        fn read_coord(&mut self) -> f32 {
            self.coords.pop_front().unwrap_or(0.0)
        }
        fn read_short(&mut self) -> i32 {
            self.shorts.pop_front().unwrap_or(0)
        }
        fn read_byte(&mut self) -> i32 {
            self.bytes.pop_front().unwrap_or(0)
        }
    }

    #[test]
    fn parse_beam_points_scales() {
        let mut pool = BeamPool::new(4);
        let mut reader = FakeReader {
            coords: VecDeque::from(vec![0.0, 0.0, 0.0, 10.0, 0.0, 0.0]),
            shorts: VecDeque::from(vec![3]),
            bytes: VecDeque::from(vec![1, 2, 10, 4, 5, 255, 0, 0, 200, 10]),
        };
        let ctx = ParseBeamContext {
            time: 5.0,
            model: ModelInfo {
                is_sprite: true,
                frame_count: 4,
            },
            ents_valid: true,
            culled_pvs: false,
        };
        match parse_view_beam(&mut reader, TE_BEAMPOINTS, &mut pool, &ctx) {
            ParseBeamOutcome::Created(id) => {
                let b = &pool.beams[id];
                assert_eq!(b.model_index, 3);
                assert_eq!(b.frame, 1.0);
                assert_eq!(b.frame_rate, 2.0);
                assert!((b.die - 6.0).abs() < 1e-5);
                assert!((b.width - 0.4).abs() < 1e-5);
                assert!((b.amplitude - 0.5).abs() < 1e-5);
                assert!((b.speed - 1.0).abs() < 1e-5);
                assert_eq!(b.frame_count, 4);
            }
            other => panic!("expected Created, got {:?}", other),
        }
    }

    #[test]
    fn line_file_parse() {
        let ok = parse_line_file("0 0 0 - 10 0 0\n5 5 5 - 6 6 6\n");
        assert_eq!(ok.lines.len(), 2);
        assert!(!ok.corrupted);
        let bad = parse_line_file("0 0 0 x 10 0 0\n");
        assert!(bad.corrupted);
        assert!(bad.lines.is_empty());
        assert_eq!(line_file_name("de_dust"), "maps/de_dust.lin");
    }

    #[test]
    fn update_beam_fade_and_freq() {
        let mut beam = Beam {
            typ: TE_BEAMPOINTS,
            freq: 0.0,
            die: 3.0,
            flags: FBEAM_FADEIN,
            ..Default::default()
        };
        let mut noise = [0.0f32; 65];
        let mut rng = |_a: f32, _b: f32| 0.0f32;
        let ent = |_i: i32| -> Option<Vec3> { None };
        let cull = |_b: &Beam| false;
        let mut ctx = BeamUpdateContext {
            time: 1.0,
            in_game: false,
            paused: false,
            model_is_bad: false,
            noise: &mut noise,
            random: &mut rng,
            entity_position: &ent,
            cull: &cull,
        };
        update_beam(&mut beam, 0.5, &mut ctx);
        assert_ne!(beam.flags & FBEAM_ISACTIVE, 0);
        assert!((beam.freq - 0.5).abs() < 1e-6);
        // t = 1 - freq/(freq + die - time) = 1 - 0.5/2.5 = 0.8
        assert!((beam.t - 0.8).abs() < 1e-6);
    }

    #[test]
    fn follow_spawn_and_triangles() {
        let mut pool = BeamPool::new(2);
        let model = ModelInfo {
            is_sprite: true,
            frame_count: 1,
        };
        let id = pool
            .beam_follow(1, 3, 2.0, 2.0, 255.0, 0.0, 0.0, 255.0, model, 0.0, true)
            .unwrap();
        pool.beams[id].source = [0.0, 0.0, 0.0];
        let view = ViewBasis {
            vieworg: [0.0; 3],
            vforward: [0.0, 0.0, 1.0],
            vup: [0.0, 1.0, 0.0],
            vright: [1.0, 0.0, 0.0],
        };
        // первый вызов: спавн одного трейла, рисовать нечего
        let first = pool.draw_beam_follow_geometry(id, 0.0, 0.1, [1.0, 0.0, 0.0], &view, &|p| p);
        assert!(first.is_none());
        assert_eq!(pool.beams[id].particles.len(), 1);
        // двигаем голову далеко — второй спавн (>=32), лента из 2 частиц = 12 вершин
        pool.beams[id].particles[0].org = [100.0, 0.0, 0.0];
        let second = pool
            .draw_beam_follow_geometry(id, 0.1, 0.1, [1.0, 0.0, 0.0], &view, &|p| p)
            .unwrap();
        assert_eq!(second.mode, PrimitiveMode::Triangles);
        assert_eq!(second.vertex_count(), 12);
    }

    #[test]
    fn compute_ent_position_attachment() {
        let ent = BeamEntitySnapshot {
            index: 5,
            origin: [1.0, 2.0, 3.0],
            attachments: vec![[9.0, 9.0, 9.0], [7.0, 7.0, 7.0]],
        };
        // attachment 2 закодирован в битах 12..16
        let beam_ent = (2 << 12) | 5;
        assert_eq!(
            compute_beam_ent_position(beam_ent, &ent, 0, false, [0.0; 3]),
            Some([7.0, 7.0, 7.0])
        );
        assert_eq!(
            compute_beam_ent_position(5, &ent, 0, false, [0.0; 3]),
            Some([1.0, 2.0, 3.0])
        );
        assert_eq!(beam_entity_index(beam_ent), 5);
    }

    #[derive(Default)]
    struct RecSink {
        verts: Vec<f32>,
        begun: usize,
        ended: usize,
        bound_ok: bool,
    }
    impl BeamGlSink for RecSink {
        fn set_render_mode(&mut self, _rendermode: i32) {}
        fn bind_sprite(&mut self, _model_index: i32, _frame: i32) -> bool {
            self.bound_ok = true;
            true
        }
        fn set_cull(&mut self, _cull: CullMode) {}
        fn begin(&mut self, _mode: PrimitiveMode) {
            self.begun += 1;
        }
        fn color4f(&mut self, _r: f32, _g: f32, _b: f32, _a: f32) {}
        fn tex_coord2f(&mut self, _u: f32, _v: f32) {}
        fn normal3f(&mut self, _x: f32, _y: f32, _z: f32) {}
        fn vertex3f(&mut self, x: f32, y: f32, z: f32) {
            self.verts.extend_from_slice(&[x, y, z]);
        }
        fn end(&mut self) {
            self.ended += 1;
        }
        fn shade_model(&mut self, _smooth: bool) {}
    }

    #[test]
    fn submit_goes_through_sink() {
        let noise = [0.0f32; 65];
        let data = generate_segs(
            [0.0, 0.0, 0.0],
            [100.0, 0.0, 0.0],
            10.0,
            0.0,
            0.0,
            0.0,
            3,
            0,
            [1.0, 1.0, 1.0],
            &noise,
            &test_view(),
        );
        let mut sink = RecSink::default();
        assert!(submit_beam_geometry(&mut sink, 3, 0, KRENDER_TRANSADD, &data, false));
        assert_eq!(sink.begun, 1);
        assert_eq!(sink.ended, 1);
        assert!(sink.bound_ok);
        assert_eq!(sink.verts.len(), 18);
    }
}

