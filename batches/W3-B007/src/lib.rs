//! Порт `engine/client/gl_draw.c` — ортогональные (2D) примитивы рисования.
//!
//! PASS 1: вся квад-геометрия и pic-rect математика — РЕАЛЬНАЯ (возвращает
//! данные вершин в порядке `GL_QUADS` оригинала: левый-верх, правый-верх,
//! правый-низ, левый-низ). Вызовы GL/текстур вынесены в локальные трейты
//! [`GlBackend`]/[`TextureProvider`]/[`SpriteProvider`] — это dedup-поверхность
//! (минимальные типы помечены `DEDUP`), настоящий GL здесь не дёргается.
//!
//! Отклонения от C (безопасность, задокументированы у мест):
//! отсутствующая текстура — `None`/`Err` вместо разыменования `NULL`;
//! превышение `max_2d_texture_size` — [`DrawError`] вместо `Host_Error`.

/// Номер текстуры (в C — `int texnum` / `GLuint` из `gltexture_t.texnum`).
pub type TexNum = i32;

/// Юнит `XASH_TEXTURE0` (биндинг в `R_DrawStretchPic`/`R_DrawTileClear`/`R_DrawStretchRaw`).
pub const TEXTURE0_UNIT: i32 = 0;
/// Сентинел `GL_KEEP_UNIT` (`R_UploadStretchRaw`: не менять активный юнит).
pub const KEEP_UNIT: i32 = -1;
/// Внутренний формат `GL_RGBA` в `pglTexImage2D` при ресайзе `R_DrawStretchRaw`.
pub const RGBA_FORMAT: i32 = 0x1908;

/// DEDUP: минимальное подмножество `gltexture_t` (`gl_local.h`), нужное этому файлу:
/// `srcWidth/srcHeight` (исходный размер), `width/height` (размер загрузки), `format`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextureInfo {
    pub src_width: i32,
    pub src_height: i32,
    pub width: i32,
    pub height: i32,
    pub format: i32,
}

/// DEDUP: минимальное подмножество `model_t` + `mspriteframe_t` для спрайтов:
/// только `type == mod_sprite`, `numframes`, наличие `cache.data` и кадр
/// (`width/height/gl_texturenum`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteModelInfo {
    pub is_sprite: bool,
    pub num_frames: i32,
    pub has_cache_data: bool,
}

/// DEDUP: кадр спрайта.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpriteFrameInfo {
    pub width: i32,
    pub height: i32,
    pub gl_texture_num: TexNum,
}

/// DEDUP: доступ к текстурам (`R_GetTexture`). `None` = нет такой текстуры.
pub trait TextureProvider {
    fn texture(&self, texnum: TexNum) -> Option<TextureInfo>;
}

/// DEDUP: кадры спрайтов (`R_GetSpriteFrame` при фиксированном времени 0.0).
pub trait SpriteProvider {
    fn sprite_frame(&self, sprite: &SpriteModelInfo, current_frame: i32) -> Option<SpriteFrameInfo>;
}

/// DEDUP: все GL-вызовы файла (bind, immediate-mode quad эмиттент не моделируется —
/// квад возвращает вызывающий код, бэкенд только получает сайд-эффекты и загрузку).
pub trait GlBackend {
    fn bind_texture(&self, unit: i32, texnum: TexNum);
    fn set_render_mode_normal(&self);
    fn color4f(&self, r: f32, g: f32, b: f32, a: f32);
    fn support_arb_texture_npot(&self) -> bool;
    fn max_2d_texture_size(&self) -> i32;
    fn resample_texture(&self, data: &[u8], cols: i32, rows: i32, width: i32, height: i32) -> Vec<u8>;
    fn tex_sub_image_2d(&self, cols: i32, rows: i32, data: &[u8]);
    fn tex_image_2d(&self, format: i32, cols: i32, rows: i32, data: &[u8]);
    fn tex_filter(&self, tex: &TextureInfo, mip: bool);
    fn disable_blend(&self);
    fn disable_alpha_test(&self);
    fn tex_env_replace(&self);
    fn viewport(&self, x: i32, y: i32, w: i32, h: i32);
    fn matrix_mode_projection(&self);
    fn matrix_mode_modelview(&self);
    fn load_identity(&self);
    fn ortho(&self, params: OrthoParams);
    fn cull_enabled(&self, enabled: bool);
    fn depth_mask(&self, enabled: bool);
    fn depth_test_enabled(&self, enabled: bool);
    fn clear_current_entity_and_model(&self);
    fn load_projection_matrix(&self);
    fn load_worldview_matrix(&self);
}

// ---------------------------------------------------------------------------
// Вершинные данные (реальная геометрия)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex2 {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TexCoord {
    pub s: f32,
    pub t: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuadVertex {
    pub pos: Vertex2,
    pub uv: TexCoord,
}

/// Квад в порядке `GL_QUADS` оригинала: (x,y), (x+w,y), (x+w,y+h), (x,y+h).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub vertices: [QuadVertex; 4],
}

/// Индексы триангуляции квада для современного GL (в C — immediate `GL_QUADS`).
pub const QUAD_INDICES: [u16; 6] = [0, 1, 2, 0, 2, 3];

impl Quad {
    /// Развёртка в 6 вершин двумя треугольниками `0,1,2` и `0,2,3`.
    pub fn to_triangles(&self) -> [QuadVertex; 6] {
        let v = &self.vertices;
        [v[0], v[1], v[2], v[0], v[2], v[3]]
    }
}

fn quad(x: f32, y: f32, w: f32, h: f32, s1: f32, t1: f32, s2: f32, t2: f32) -> Quad {
    Quad {
        vertices: [
            QuadVertex { pos: Vertex2 { x, y }, uv: TexCoord { s: s1, t: t1 } },
            QuadVertex { pos: Vertex2 { x: x + w, y }, uv: TexCoord { s: s2, t: t1 } },
            QuadVertex { pos: Vertex2 { x: x + w, y: y + h }, uv: TexCoord { s: s2, t: t2 } },
            QuadVertex { pos: Vertex2 { x, y: y + h }, uv: TexCoord { s: s1, t: t2 } },
        ],
    }
}

/// `R_DrawStretchPic`: квад с заданным подпрямоугольником UV `(s1,t1)-(s2,t2)`.
pub fn stretch_pic_quad(x: f32, y: f32, w: f32, h: f32, s1: f32, t1: f32, s2: f32, t2: f32) -> Quad {
    quad(x, y, w, h, s1, t1, s2, t2)
}

/// `R_DrawTileClear`: тайловая UV-математика — `uv = pixel / src_size`
/// (в C деление int на float `tw/th`, т.е. вещественное; UV может быть > 1, повтор тайла).
pub fn tile_clear_quad(x: i32, y: i32, w: i32, h: i32, src_width: i32, src_height: i32) -> Quad {
    let tw = src_width as f32;
    let th = src_height as f32;
    quad(
        x as f32, y as f32, w as f32, h as f32,
        x as f32 / tw, y as f32 / th,
        (x + w) as f32 / tw, (y + h) as f32 / th,
    )
}

/// `R_DrawStretchRaw`/`R_UploadStretchRaw` геометрия: UV на всю текстуру `(0,0)-(1,1)`.
pub fn stretch_raw_quad(x: f32, y: f32, w: f32, h: f32) -> Quad {
    quad(x, y, w, h, 0.0, 0.0, 1.0, 1.0)
}

// ---------------------------------------------------------------------------
// Целочисленная математика размеров (нужна файлу; портирована из mathlib.c)
// ---------------------------------------------------------------------------

/// `NearestPOW` из `mathlib.c`: ближайшая степень двойки, `round_down` — вниз.
/// `value <= 0` → 1. (В C сдвиг `int` переполнялся на огромных значениях; здесь i64.)
pub fn nearest_pow(value: i32, round_down: bool) -> i32 {
    if value <= 0 {
        return 1;
    }
    let mut n: i64 = 1;
    while n < value as i64 {
        n <<= 1;
    }
    if round_down && n > value as i64 {
        n >>= 1;
    }
    n as i32
}

/// `bound(min, val, max)` — кламп.
pub fn bound(min: i32, value: i32, max: i32) -> i32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawError {
    /// `Host_Error("... size %i exceeds hardware limits")` в оригинале.
    ExceedsMax2dTextureSize { size: i32, max: i32 },
    /// Текстуры нет у провайдера (в C было бы разыменование `NULL`).
    TextureNotFound(TexNum),
}

impl core::fmt::Display for DrawError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DrawError::ExceedsMax2dTextureSize { size, max } => {
                write!(f, "size {size} exceeds hardware limits (max {max})")
            }
            DrawError::TextureNotFound(n) => write!(f, "texture {n} not found"),
        }
    }
}
impl std::error::Error for DrawError {}

/// Итог резолюции размеров сырого изображения (общий для StretchRaw/UploadStretchRaw).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRawSize {
    /// Эффективные `cols` после возможного ресемпла.
    pub cols: i32,
    pub rows: i32,
    /// Целевые размеры ресемпла (`width/height` в C).
    pub target_width: i32,
    pub target_height: i32,
    pub needs_resample: bool,
}

/// Логика `R_DrawStretchRaw` до загрузки: без NPOT — `NearestPOW(cols,true)`/
/// `NearestPOW(rows,false)`; ресемпл нужен при несовпадении; затем проверка лимита.
pub fn plan_stretch_raw(cols: i32, rows: i32, support_npot: bool, max_size: i32) -> Result<ResolvedRawSize, DrawError> {
    let (target_width, target_height) = if !support_npot {
        (nearest_pow(cols, true), nearest_pow(rows, false))
    } else {
        (cols, rows)
    };
    finish_plan(cols, rows, target_width, target_height, max_size)
}

/// Логика `R_UploadStretchRaw` до загрузки: без NPOT — `NearestPOW(width,true)`/
/// `NearestPOW(height,false)` по **запрошенным** width/height; с NPOT —
/// `bound(128, size, max)`. Ресемпл при `cols/rows != target`; затем проверка лимита
/// (в C размер после bound может всё равно превысить max только через несовпадение —
/// проверка сохранена как в оригинале).
pub fn plan_upload_stretch_raw(
    cols: i32, rows: i32, width: i32, height: i32, support_npot: bool, max_size: i32,
) -> Result<ResolvedRawSize, DrawError> {
    let (target_width, target_height) = if !support_npot {
        (nearest_pow(width, true), nearest_pow(height, false))
    } else {
        (bound(128, width, max_size), bound(128, height, max_size))
    };
    finish_plan(cols, rows, target_width, target_height, max_size)
}

fn finish_plan(cols: i32, rows: i32, target_width: i32, target_height: i32, max_size: i32) -> Result<ResolvedRawSize, DrawError> {
    let needs_resample = cols != target_width || rows != target_height;
    let (out_cols, out_rows) = if needs_resample {
        (target_width, target_height)
    } else {
        (cols, rows)
    };
    if out_cols > max_size {
        return Err(DrawError::ExceedsMax2dTextureSize { size: out_cols, max: max_size });
    }
    if out_rows > max_size {
        return Err(DrawError::ExceedsMax2dTextureSize { size: out_rows, max: max_size });
    }
    Ok(ResolvedRawSize { cols: out_cols, rows: out_rows, target_width, target_height, needs_resample })
}

// ---------------------------------------------------------------------------
// R_GetTextureParms / R_GetSpriteParms / R_GetSpriteTexture
// ---------------------------------------------------------------------------

/// `R_GetTextureParms`: пишет `srcWidth/srcHeight` только в переданные `Option`-выходы.
/// Отсутствующая текстура — выходы не трогаются (в C — краш).
pub fn r_get_texture_parms<P: TextureProvider>(
    textures: &P, texnum: TexNum, w: Option<&mut i32>, h: Option<&mut i32>,
) {
    if let Some(tex) = textures.texture(texnum) {
        if let Some(w) = w {
            *w = tex.src_width;
        }
        if let Some(h) = h {
            *h = tex.src_height;
        }
    }
}

/// `R_GetSpriteParms`: нет модели или не спрайт — ранний выход без записей.
/// `cache.data` здесь, в отличие от `R_GetSpriteTexture`, НЕ проверяется (как в C).
pub fn r_get_sprite_parms<P: SpriteProvider>(
    sprites: &P,
    sprite: Option<&SpriteModelInfo>,
    current_frame: i32,
    frame_width: Option<&mut i32>,
    frame_height: Option<&mut i32>,
    num_frames: Option<&mut i32>,
) {
    let Some(sprite) = sprite else { return };
    if !sprite.is_sprite {
        return;
    }
    let Some(frame) = sprites.sprite_frame(sprite, current_frame) else { return };
    if let Some(v) = frame_width {
        *v = frame.width;
    }
    if let Some(v) = frame_height {
        *v = frame.height;
    }
    if let Some(v) = num_frames {
        *v = sprite.num_frames;
    }
}

/// `R_GetSpriteTexture`: `0` при отсутствии модели/не-спрайта/без `cache.data`, иначе `gl_texturenum` кадра.
pub fn r_get_sprite_texture<P: SpriteProvider>(
    sprites: &P, sprite: Option<&SpriteModelInfo>, frame: i32,
) -> TexNum {
    let Some(sprite) = sprite else { return 0 };
    if !sprite.is_sprite || !sprite.has_cache_data {
        return 0;
    }
    sprites.sprite_frame(sprite, frame).map(|f| f.gl_texture_num).unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Рисование (тонкие обёртки: бэкенд-сайд-эффекты + реальный квад)
// ---------------------------------------------------------------------------

/// `R_DrawStretchPic`: биндит текстуру на `TEXTURE0_UNIT`, возвращает квад.
pub fn r_draw_stretch_pic<B: GlBackend>(
    backend: &B, x: f32, y: f32, w: f32, h: f32, s1: f32, t1: f32, s2: f32, t2: f32, texnum: TexNum,
) -> Quad {
    backend.bind_texture(TEXTURE0_UNIT, texnum);
    stretch_pic_quad(x, y, w, h, s1, t1, s2, t2)
}

/// `R_DrawTileClear`: `GL_SetRenderMode(kRenderNormal)`, белый цвет, бинд тайла,
/// квад с UV по `srcWidth/srcHeight` тайловой текстуры `cls.tileImage`.
pub fn r_draw_tile_clear<B: GlBackend, P: TextureProvider>(
    backend: &B, textures: &P, tile_texnum: TexNum, x: i32, y: i32, w: i32, h: i32,
) -> Option<Quad> {
    backend.set_render_mode_normal();
    backend.color4f(1.0, 1.0, 1.0, 1.0);
    backend.bind_texture(TEXTURE0_UNIT, tile_texnum);
    let tex = textures.texture(tile_texnum)?;
    Some(tile_clear_quad(x, y, w, h, tex.src_width, tex.src_height))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StretchRawOutcome {
    pub quad: Quad,
    /// Эффективные размеры текстуры после резолюции (в C мутируют `tex->width/height`
    /// и локальные cols/rows; здесь — в исходе, глобальная текстура не трогается).
    pub cols: i32,
    pub rows: i32,
    pub resampled: bool,
    pub uploaded: bool,
    pub uploaded_via_sub_image: bool,
}

/// `R_DrawStretchRaw`: план размеров → (при необходимости) ресемпл → отключение
/// blend/alpha-test, `GL_REPLACE` → cinematic-текстура: совпал размер —
/// `TexSubImage2D` (только если `dirty`), иначе `TexImage2D(GL_RGBA)` (только если `dirty`;
/// размеры текстуры обновляются в C независимо от `dirty`).
pub fn r_draw_stretch_raw<B: GlBackend, P: TextureProvider>(
    backend: &B,
    textures: &P,
    cin_texnum: TexNum,
    x: f32, y: f32, w: f32, h: f32,
    cols: i32, rows: i32, data: &[u8], dirty: bool,
) -> Result<StretchRawOutcome, DrawError> {
    let plan = plan_stretch_raw(cols, rows, backend.support_arb_texture_npot(), backend.max_2d_texture_size())?;

    let mut owned: Vec<u8> = Vec::new();
    if plan.needs_resample {
        owned = backend.resample_texture(data, cols, rows, plan.target_width, plan.target_height);
    }
    let raw: &[u8] = if plan.needs_resample { &owned } else { data };

    backend.disable_blend();
    backend.disable_alpha_test();
    backend.tex_env_replace();

    let tex = textures.texture(cin_texnum).ok_or(DrawError::TextureNotFound(cin_texnum))?;
    backend.bind_texture(TEXTURE0_UNIT, cin_texnum);

    let mut uploaded = false;
    let mut via_sub = false;
    if plan.cols == tex.width && plan.rows == tex.height {
        if dirty {
            backend.tex_sub_image_2d(plan.cols, plan.rows, raw);
            uploaded = true;
            via_sub = true;
        }
    } else if dirty {
        backend.tex_image_2d(RGBA_FORMAT, plan.cols, plan.rows, raw);
        uploaded = true;
    }

    Ok(StretchRawOutcome {
        quad: stretch_raw_quad(x, y, w, h),
        cols: plan.cols,
        rows: plan.rows,
        resampled: plan.needs_resample,
        uploaded,
        uploaded_via_sub_image: via_sub,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UploadStretchRawOutcome {
    pub cols: i32,
    pub rows: i32,
    pub resampled: bool,
}

/// `R_UploadStretchRaw`: план по запрошенным width/height → ресемпл при несовпадении →
/// бинд (`KEEP_UNIT`), `TexImage2D(tex.format, BGRA)` (исходный формат — деталь бэкенда),
/// `GL_TexFilter(tex, false)`; `tex->width/height` в C обновляются до фильтрации.
pub fn r_upload_stretch_raw<B: GlBackend, P: TextureProvider>(
    backend: &B,
    textures: &P,
    texnum: TexNum,
    cols: i32, rows: i32, width: i32, height: i32, data: &[u8],
) -> Result<UploadStretchRawOutcome, DrawError> {
    let plan = plan_upload_stretch_raw(cols, rows, width, height, backend.support_arb_texture_npot(), backend.max_2d_texture_size())?;

    let mut owned: Vec<u8> = Vec::new();
    if plan.needs_resample {
        owned = backend.resample_texture(data, cols, rows, plan.target_width, plan.target_height);
    }
    let raw: &[u8] = if plan.needs_resample { &owned } else { data };

    let tex = textures.texture(texnum).ok_or(DrawError::TextureNotFound(texnum))?;
    backend.bind_texture(KEEP_UNIT, texnum);
    backend.tex_image_2d(tex.format, plan.cols, plan.rows, raw);

    let updated = TextureInfo { width: plan.cols, height: plan.rows, ..tex };
    backend.tex_filter(&updated, false);

    Ok(UploadStretchRawOutcome { cols: plan.cols, rows: plan.rows, resampled: plan.needs_resample })
}

// ---------------------------------------------------------------------------
// R_Set2DMode
// ---------------------------------------------------------------------------

/// Параметры `pglOrtho` 2D-режима: `(0, width, height, 0, -99999, 99999)` — Y инвертирован.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrthoParams {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub top: f32,
    pub near: f32,
    pub far: f32,
}

pub fn ortho_for_screen(width: i32, height: i32) -> OrthoParams {
    OrthoParams {
        left: 0.0,
        right: width as f32,
        bottom: height as f32,
        top: 0.0,
        near: -99999.0,
        far: 99999.0,
    }
}

/// DEDUP: подмножество `glState` (`in2DMode`, `width`, `height`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlState2D {
    pub in_2d_mode: bool,
    pub width: i32,
    pub height: i32,
}

impl GlState2D {
    pub fn new(width: i32, height: i32) -> Self {
        GlState2D { in_2d_mode: false, width, height }
    }
}

/// `R_Set2DMode`: enable — no-op, если уже в 2D; viewport на весь экран, ortho-проекция,
/// identity modelview, cull off, depth off+без маски, белый цвет, сброс текущих
/// entity/model. disable — depth обратно, загрузка 3D-матриц из `RI` (бэкенд);
/// выполняется всегда, даже если уже не в 2D (как в C).
pub fn r_set_2d_mode<B: GlBackend>(state: &mut GlState2D, backend: &B, enable: bool) {
    if enable {
        if state.in_2d_mode {
            return;
        }
        backend.viewport(0, 0, state.width, state.height);
        backend.matrix_mode_projection();
        backend.load_identity();
        backend.ortho(ortho_for_screen(state.width, state.height));
        backend.matrix_mode_modelview();
        backend.load_identity();
        backend.cull_enabled(false);
        backend.depth_mask(false);
        backend.depth_test_enabled(false);
        backend.color4f(1.0, 1.0, 1.0, 1.0);
        state.in_2d_mode = true;
        backend.clear_current_entity_and_model();
    } else {
        backend.depth_mask(true);
        backend.depth_test_enabled(true);
        state.in_2d_mode = false;
        backend.matrix_mode_projection();
        backend.load_projection_matrix();
        backend.matrix_mode_modelview();
        backend.load_worldview_matrix();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct FakeBackend {
        calls: RefCell<Vec<String>>,
        npot: bool,
        max_size: i32,
    }
    impl FakeBackend {
        fn new(npot: bool, max_size: i32) -> Self {
            FakeBackend { calls: RefCell::new(Vec::new()), npot, max_size }
        }
        fn log(&self, s: String) {
            self.calls.borrow_mut().push(s);
        }
        fn has(&self, prefix: &str) -> bool {
            self.calls.borrow().iter().any(|c| c.starts_with(prefix))
        }
        fn count(&self) -> usize {
            self.calls.borrow().len()
        }
    }
    impl GlBackend for FakeBackend {
        fn bind_texture(&self, unit: i32, texnum: TexNum) { self.log(format!("bind:{unit}:{texnum}")); }
        fn set_render_mode_normal(&self) { self.log("render_normal".into()); }
        fn color4f(&self, r: f32, g: f32, b: f32, a: f32) { self.log(format!("color:{r},{g},{b},{a}")); }
        fn support_arb_texture_npot(&self) -> bool { self.npot }
        fn max_2d_texture_size(&self) -> i32 { self.max_size }
        fn resample_texture(&self, data: &[u8], cols: i32, rows: i32, width: i32, height: i32) -> Vec<u8> {
            self.log(format!("resample:{cols}x{rows}->{width}x{height}:{}", data.len()));
            vec![0xABu8; (width.max(0) * height.max(0) * 4) as usize]
        }
        fn tex_sub_image_2d(&self, cols: i32, rows: i32, data: &[u8]) { self.log(format!("sub:{cols}x{rows}:{}", data.len())); }
        fn tex_image_2d(&self, format: i32, cols: i32, rows: i32, data: &[u8]) { self.log(format!("image:{format}:{cols}x{rows}:{}", data.len())); }
        fn tex_filter(&self, tex: &TextureInfo, mip: bool) { self.log(format!("filter:{}x{}:{}", tex.width, tex.height, mip)); }
        fn disable_blend(&self) { self.log("no_blend".into()); }
        fn disable_alpha_test(&self) { self.log("no_alpha".into()); }
        fn tex_env_replace(&self) { self.log("env_replace".into()); }
        fn viewport(&self, x: i32, y: i32, w: i32, h: i32) { self.log(format!("viewport:{x},{y},{w},{h}")); }
        fn matrix_mode_projection(&self) { self.log("proj".into()); }
        fn matrix_mode_modelview(&self) { self.log("modelview".into()); }
        fn load_identity(&self) { self.log("identity".into()); }
        fn ortho(&self, p: OrthoParams) { self.log(format!("ortho:{} {} {} {} {} {}", p.left, p.right, p.bottom, p.top, p.near, p.far)); }
        fn cull_enabled(&self, e: bool) { self.log(format!("cull:{e}")); }
        fn depth_mask(&self, e: bool) { self.log(format!("depth_mask:{e}")); }
        fn depth_test_enabled(&self, e: bool) { self.log(format!("depth_test:{e}")); }
        fn clear_current_entity_and_model(&self) { self.log("clear_current".into()); }
        fn load_projection_matrix(&self) { self.log("load_proj".into()); }
        fn load_worldview_matrix(&self) { self.log("load_worldview".into()); }
    }

    struct FakeTextures;
    impl TextureProvider for FakeTextures {
        fn texture(&self, texnum: TexNum) -> Option<TextureInfo> {
            match texnum {
                7 => Some(TextureInfo { src_width: 64, src_height: 32, width: 64, height: 32, format: 111 }),
                9 => Some(TextureInfo { src_width: 32, src_height: 16, width: 32, height: 16, format: 222 }),
                _ => None,
            }
        }
    }
    struct FakeSprites;
    impl SpriteProvider for FakeSprites {
        fn sprite_frame(&self, sprite: &SpriteModelInfo, _frame: i32) -> Option<SpriteFrameInfo> {
            if sprite.is_sprite {
                Some(SpriteFrameInfo { width: 48, height: 32, gl_texture_num: 42 })
            } else {
                None
            }
        }
    }

    #[test]
    fn stretch_pic_quad_order_and_uv() {
        let q = stretch_pic_quad(10.0, 20.0, 100.0, 50.0, 0.25, 0.5, 0.75, 1.0);
        assert_eq!(q.vertices[0], QuadVertex { pos: Vertex2 { x: 10.0, y: 20.0 }, uv: TexCoord { s: 0.25, t: 0.5 } });
        assert_eq!(q.vertices[1], QuadVertex { pos: Vertex2 { x: 110.0, y: 20.0 }, uv: TexCoord { s: 0.75, t: 0.5 } });
        assert_eq!(q.vertices[2], QuadVertex { pos: Vertex2 { x: 110.0, y: 70.0 }, uv: TexCoord { s: 0.75, t: 1.0 } });
        assert_eq!(q.vertices[3], QuadVertex { pos: Vertex2 { x: 10.0, y: 70.0 }, uv: TexCoord { s: 0.25, t: 1.0 } });
        let tris = q.to_triangles();
        assert_eq!(tris[3], q.vertices[0]);
        assert_eq!(tris[4], q.vertices[2]);
        assert_eq!(QUAD_INDICES, [0, 1, 2, 0, 2, 3]);
    }

    #[test]
    fn tile_clear_quad_uv_math() {
        // src 64x64: (32,16)-(96,48) px -> uv (0.5,0.25)-(1.5,0.75), тайл повторяется.
        let q = tile_clear_quad(32, 16, 64, 32, 64, 64);
        assert_eq!(q.vertices[0].uv, TexCoord { s: 0.5, t: 0.25 });
        assert_eq!(q.vertices[2].uv, TexCoord { s: 1.5, t: 0.75 });
        assert_eq!(q.vertices[2].pos, Vertex2 { x: 96.0, y: 48.0 });
    }

    #[test]
    fn stretch_raw_quad_full_uv() {
        let q = stretch_raw_quad(1.0, 2.0, 3.0, 4.0);
        assert_eq!(q.vertices[0].uv, TexCoord { s: 0.0, t: 0.0 });
        assert_eq!(q.vertices[2].uv, TexCoord { s: 1.0, t: 1.0 });
        assert_eq!(q.vertices[3].pos, Vertex2 { x: 1.0, y: 6.0 });
    }

    #[test]
    fn nearest_pow_and_bound() {
        assert_eq!(nearest_pow(0, true), 1);
        assert_eq!(nearest_pow(-5, false), 1);
        assert_eq!(nearest_pow(1, false), 1);
        assert_eq!(nearest_pow(5, true), 4);
        assert_eq!(nearest_pow(5, false), 8);
        assert_eq!(nearest_pow(64, true), 64);
        assert_eq!(nearest_pow(65, false), 128);
        assert_eq!(bound(128, 16, 512), 128);
        assert_eq!(bound(128, 1024, 512), 512);
        assert_eq!(bound(128, 200, 512), 200);
    }

    #[test]
    fn plan_stretch_raw_cases() {
        // Без NPOT: cols вниз (100->64), rows вверх (50->64), ресемпл.
        let p = plan_stretch_raw(100, 50, false, 1024).unwrap();
        assert_eq!((p.cols, p.rows, p.needs_resample), (64, 64, true));
        assert_eq!((p.target_width, p.target_height), (64, 64));
        // С NPOT — как есть.
        let p = plan_stretch_raw(100, 50, true, 1024).unwrap();
        assert_eq!((p.cols, p.rows, p.needs_resample), (100, 50, false));
        // Превышение лимита — ошибка (Host_Error в C).
        assert_eq!(
            plan_stretch_raw(2048, 16, true, 1024),
            Err(DrawError::ExceedsMax2dTextureSize { size: 2048, max: 1024 })
        );
    }

    #[test]
    fn plan_upload_stretch_raw_cases() {
        // NPOT: bound(128, size, max) по запрошенным width/height.
        let p = plan_upload_stretch_raw(16, 16, 16, 16, true, 512).unwrap();
        assert_eq!((p.cols, p.rows, p.needs_resample), (128, 128, true));
        let p = plan_upload_stretch_raw(512, 512, 1024, 256, true, 512).unwrap();
        assert_eq!((p.cols, p.rows), (512, 256));
        // Без NPOT: NearestPOW по width/height (не по cols/rows).
        let p = plan_upload_stretch_raw(100, 50, 100, 50, false, 1024).unwrap();
        assert_eq!((p.cols, p.rows, p.needs_resample), (64, 64, true));
    }

    #[test]
    fn get_texture_parms_writes_only_some_outs() {
        let mut w = -1;
        let mut h = -2;
        r_get_texture_parms(&FakeTextures, 7, Some(&mut w), Some(&mut h));
        assert_eq!((w, h), (64, 32));
        r_get_texture_parms(&FakeTextures, 404, Some(&mut w), None);
        assert_eq!(w, 64); // нет текстуры — не тронуто
    }

    #[test]
    fn sprite_parms_and_texture() {
        let spr = SpriteModelInfo { is_sprite: true, num_frames: 5, has_cache_data: true };
        let (mut fw, mut fh, mut nf) = (0, 0, 0);
        r_get_sprite_parms(&FakeSprites, Some(&spr), 2, Some(&mut fw), Some(&mut fh), Some(&mut nf));
        assert_eq!((fw, fh, nf), (48, 32, 5));
        assert_eq!(r_get_sprite_texture(&FakeSprites, Some(&spr), 2), 42);

        let not_sprite = SpriteModelInfo { is_sprite: false, num_frames: 5, has_cache_data: true };
        let mut fw = -9;
        r_get_sprite_parms(&FakeSprites, Some(&not_sprite), 0, Some(&mut fw), None, None);
        assert_eq!(fw, -9);
        assert_eq!(r_get_sprite_texture(&FakeSprites, Some(&not_sprite), 0), 0);
        assert_eq!(r_get_sprite_texture(&FakeSprites, None, 0), 0);

        let no_cache = SpriteModelInfo { has_cache_data: false, ..spr };
        assert_eq!(r_get_sprite_texture(&FakeSprites, Some(&no_cache), 0), 0);
    }

    #[test]
    fn draw_tile_clear_binds_and_returns_quad() {
        let be = FakeBackend::new(true, 1024);
        let q = r_draw_tile_clear(&be, &FakeTextures, 7, 0, 0, 128, 64).unwrap();
        assert_eq!(q.vertices[2].uv, TexCoord { s: 2.0, t: 2.0 }); // src 64x32
        assert!(be.has("render_normal"));
        assert!(be.has("bind:0:7"));
        assert!(r_draw_tile_clear(&be, &FakeTextures, 404, 0, 0, 10, 10).is_none());
    }

    #[test]
    fn draw_stretch_raw_same_size_subimage() {
        let be = FakeBackend::new(true, 1024);
        let data = vec![0u8; 32 * 16 * 4];
        let out = r_draw_stretch_raw(&be, &FakeTextures, 9, 0.0, 0.0, 320.0, 160.0, 32, 16, &data, true).unwrap();
        assert!(out.uploaded && out.uploaded_via_sub_image && !out.resampled);
        assert_eq!(out.quad.vertices[2].pos, Vertex2 { x: 320.0, y: 160.0 });
        assert!(be.has("sub:32x16"));
        assert!(be.has("no_blend") && be.has("env_replace") && be.has("bind:0:9"));
    }

    #[test]
    fn draw_stretch_raw_mismatch_not_dirty_no_upload() {
        let be = FakeBackend::new(true, 1024);
        let data = vec![0u8; 16 * 8 * 4];
        let out = r_draw_stretch_raw(&be, &FakeTextures, 9, 0.0, 0.0, 10.0, 10.0, 16, 8, &data, false).unwrap();
        assert!(!out.uploaded);
        assert_eq!((out.cols, out.rows), (16, 8)); // размер в C обновился бы и без dirty
        assert!(!be.has("image:") && !be.has("sub:"));
    }

    #[test]
    fn draw_stretch_raw_resamples_without_npot() {
        let be = FakeBackend::new(false, 1024);
        let data = vec![0u8; 100 * 50 * 4];
        let out = r_draw_stretch_raw(&be, &FakeTextures, 9, 0.0, 0.0, 10.0, 10.0, 100, 50, &data, true).unwrap();
        assert!(out.resampled && out.uploaded);
        assert_eq!((out.cols, out.rows), (64, 64));
        assert!(be.has("resample:100x50->64x64"));
        assert!(be.has("image:6408:64x64")); // 0x1908 = 6408 dec, GL_RGBA
    }

    #[test]
    fn upload_stretch_raw_filter_after_image() {
        let be = FakeBackend::new(true, 512);
        let data = vec![0u8; 16 * 16 * 4];
        let out = r_upload_stretch_raw(&be, &FakeTextures, 7, 16, 16, 16, 16, &data).unwrap();
        assert_eq!((out.cols, out.rows, out.resampled), (128, 128, true));
        assert!(be.has("bind:-1:7"));
        assert!(be.has("image:111:128x128")); // format текстуры 7
        assert!(be.has("filter:128x128:false"));
    }

    #[test]
    fn set_2d_mode_enable_idempotent_and_disable() {
        let be = FakeBackend::new(true, 1024);
        let mut st = GlState2D::new(800, 600);
        r_set_2d_mode(&mut st, &be, true);
        assert!(st.in_2d_mode);
        assert!(be.has("viewport:0,0,800,600"));
        assert!(be.has("ortho:0 800 600 0 -99999 99999"));
        assert!(be.has("clear_current"));
        let n = be.count();
        r_set_2d_mode(&mut st, &be, true); // уже в 2D — no-op
        assert_eq!(be.count(), n);

        r_set_2d_mode(&mut st, &be, false);
        assert!(!st.in_2d_mode);
        assert!(be.has("load_proj") && be.has("load_worldview"));
        assert!(be.has("depth_mask:true") && be.has("depth_test:true"));
    }

    #[test]
    fn ortho_for_screen_values() {
        let o = ortho_for_screen(640, 480);
        assert_eq!((o.left, o.right, o.bottom, o.top, o.near, o.far), (0.0, 640.0, 480.0, 0.0, -99999.0, 99999.0));
    }
}
