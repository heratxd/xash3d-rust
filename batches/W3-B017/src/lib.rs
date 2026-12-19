//! Порт `xash3d/engine/client/gl_rmisc.c` (486 строк) — renderer misc:
//! detail-текстуры (built-in таблица + генерация/парсинг `<map>_detail.txt`),
//! tex-фильтры (`texfilters` конфиг), очистка статик-энтити и `R_NewMap`
//! (включая детект sky-текстуры 256x128). Файла с fog в этом .c нет:
//! `fogParams` живёт в `rgbdata_t` (imagelib), здесь только тот след, что есть.
//!
//! Чистая логика (таблица, исключения, токенизатор как в `COM_ParseFile`,
//! парсеры detail/фильтров, strip-extension, построение строк) — настоящая.
//! Зависимости от FS/GL/хоста — за трейтом [`RmiscServices`]; дефолтные
//! реализации трейта нейтральные (без паник, см. REALIZATION в SUMMARY.md),
//! конкретный бэкенд поверх `std::fs` + libGL — [`RealRmiscBackend`],
//! [`TodoRmiscBackend`] — нейтральный no-op бэкенд (легаси-имя сохранено).
//! Типы, канонические версии которых лежат в других файлах движка, помечены
//! `dedup` и продублированы минимально.

#![allow(dead_code)]

// ===========================================================================
// --- dedup: константы/типы из других файлов движка -------------------------
// ===========================================================================

/// `MAX_TEXTURES` (gl_local.h:36).
pub const MAX_TEXTURES: usize = 4096;

/// `pixfilter_t` (common/common.h:628-635). Порядок важен — как в C.
pub const BLUR_FILTER: i32 = 0;
pub const BLUR_FILTER2: i32 = 1;
pub const EDGE_FILTER: i32 = 2;
pub const EMBOSS_FILTER: i32 = 3;
pub const NUM_FILTERS: i32 = 4;

/// `flFlags_t::FILTER_GRAYSCALE` (common/common.h:655).
pub const FILTER_GRAYSCALE: i32 = 1 << 0;

/// GL blend modes (gl_export.h / glext): значения как в C-заголовках.
pub const GL_MODULATE: u32 = 0x2100;
pub const GL_DECAL: u32 = 0x2101;
pub const GL_REPLACE: u32 = 0x1E01;
pub const GL_ADD: u32 = 0x0104;
pub const GL_BLEND: u32 = 0x0BE2;
pub const GL_ADD_SIGNED: u32 = 0x8574;

/// `TF_FORCE_COLOR` (render_api.h:118).
pub const TF_FORCE_COLOR: u32 = 1 << 17;

/// `texType_t` (render_api.h:80-97), только нужные здесь значения — dedup.
pub type TexType = u32;
pub const TEX_INVALID: TexType = 0;
pub const TEX_SYSTEM: TexType = 1;
pub const TEX_NOMIP: TexType = 2;
pub const TEX_BRUSH: TexType = 3;
pub const TEX_SPRITE: TexType = 4;
pub const TEX_STUDIO: TexType = 5;
pub const TEX_LIGHTMAP: TexType = 6;
pub const TEX_DECAL: TexType = 7;
pub const TEX_VGUI: TexType = 8;
pub const TEX_CUBEMAP: TexType = 9;
pub const TEX_DETAIL: TexType = 10;
pub const TEX_REMAP: TexType = 11;
pub const TEX_SCREENCOPY: TexType = 12;
pub const TEX_CUSTOM: TexType = 13;
pub const TEX_DEPTHMAP: TexType = 14;

/// `imgfilter_t` (common/common.h:658-665) — dedup, минимальная версия.
/// В C `filter` — `pixfilter_t`, `flags` — `flFlags_t`, `blendFunc` — `uint`;
/// здесь все три скаляра, как в оригинальной структуре.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImgFilter {
    pub filter: i32,
    pub factor: f32,
    pub bias: f32,
    pub flags: i32,
    pub blend_func: u32,
}

/// `texture_t` (com_model.h:67-82) — dedup, только поля, которые трогает
/// gl_rmisc.c. `texturechain` (указатель на msurface) сведён к
/// `texture_chain_present`, `name[16]` — к строке (обрезка при создании
/// вызывающим, сам порт имя не режет).
#[derive(Clone, Debug, PartialEq)]
pub struct TextureMirror {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub gl_texturenum: i32,
    pub dt_texturenum: u16,
    pub texture_chain_present: bool,
}

/// Лист worldmodel — dedup минимально: gl_rmisc.c трогает только `efrags`
/// (указатель; NULL = false).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LeafMirror {
    pub efrags_present: bool,
}

/// Worldmodel — dedup минимально (поля, используемые этим файлом).
/// `textures[i] == NULL` в C = `None` здесь. Индекс листа 0 в C — dummy:
/// очищаются `leafs[1..=numleafs]`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldMirror {
    pub name: String,
    pub textures: Vec<Option<TextureMirror>>,
    pub leaves: Vec<LeafMirror>,
    pub numleafs: usize,
}

impl WorldMirror {
    /// `for (i = 0; i < numleafs; i++) leafs[i+1].efrags = NULL;`
    /// В C выход за массив — UB; здесь `numleafs` клампится к длине (пометь dedup).
    pub fn clear_leaf_efrags(&mut self) {
        let n = self.numleafs.min(self.leaves.len().saturating_sub(1));
        for leaf in self.leaves.iter_mut().take(n + 1).skip(1) {
            leaf.efrags_present = false;
        }
    }
}

/// Рендер-состояние `tr` (gl_local.h) — dedup минимально: только то, что
/// пишет `R_NewMap`. `r_viewleaf`/`r_oldviewleaf` — указатели, сведены к bool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RendererMirror {
    pub sky_texturenum: i32,
    pub viewleaf_present: bool,
    pub oldviewleaf_present: bool,
}

impl RendererMirror {
    pub fn new() -> Self {
        Self {
            sky_texturenum: -1,
            viewleaf_present: false,
            oldviewleaf_present: false,
        }
    }
}

impl Default for RendererMirror {
    fn default() -> Self {
        Self::new()
    }
}

/// Уровни `MsgDev` (D_ERROR/D_WARN/D_INFO) — dedup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgLevel {
    Error,
    Warn,
    Info,
}

// ===========================================================================
// --- Сервисы хоста: FS / GL / движок за трейтом ----------------------------
// ===========================================================================

/// Внешние зависимости gl_rmisc.c (REALIZATION, см. SUMMARY.md).
/// Дефолты трейта нейтральные — без паник: bool → `false`, Option → `None`,
/// texnum → `0`, void → no-op («нет движка»). Пустой impl валиден: вся
/// собственная логика файла (sky-детект в `r_new_map`, парсеры, таблица)
/// работает поверх нейтрального бэкенда. Конкретика: FS — `std::fs` +
/// парсинг заголовков картинок в [`RealRmiscBackend`]; загрузка текстуры —
/// туда же (TGA-декодер + libGL FFI-подмножество); движковые
/// `R_SetupSky`/`GL_BuildLightmaps`/`R_GenerateVBO`/`CL_ClearEfrags`/
/// `R_ClearDecals` (gl_rmain.c/gl_sky.c/gl_decals.c — НЕ экспорт libGL)
/// остаются швом интегратора, их дефолт — no-op.
pub trait RmiscServices {
    /// `Host_IsDedicated` → по умолчанию false (клиент).
    fn is_dedicated(&mut self) -> bool {
        false
    }
    /// `FS_FileExists` → по умолчанию false.
    fn fs_file_exists(&mut self, _filename: &str) -> bool {
        false
    }
    /// `FS_LoadFile` (строка целиком) → по умолчанию None.
    fn fs_load_file(&mut self, _filename: &str) -> Option<String> {
        None
    }
    /// `FS_Open(filename, "w", false)` → opaque handle; по умолчанию None.
    fn fs_open_write(&mut self, _filename: &str) -> Option<u32> {
        None
    }
    /// `FS_Printf` → по умолчанию false.
    fn fs_write(&mut self, _handle: u32, _text: &str) -> bool {
        false
    }
    /// `FS_Close` → по умолчанию no-op.
    fn fs_close(&mut self, _handle: u32) {}
    /// `FS_LoadImage` + width/height → по умолчанию None.
    fn fs_load_image_size(&mut self, _path: &str) -> Option<(u16, u16)> {
        None
    }
    /// `GL_LoadTexture(path, NULL, 0, flags, NULL)` → int (в C пишется в
    /// `unsigned short dt_texturenum`; усечение делает вызывающий).
    /// По умолчанию 0 («не загружена», та же семантика, что C-0/no-texture).
    fn gl_load_texture(&mut self, _path: &str, _flags: u32) -> i32 {
        0
    }
    /// `GL_SetTextureType(texnum, TEX_DETAIL)` → по умолчанию no-op.
    fn gl_set_texture_type(&mut self, _texnum: u32, _ty: TexType) {}
    /// `R_GetTexture(gl_texturenum)->xscale/yscale = …` → по умолчанию no-op.
    fn gl_set_texture_scales(&mut self, _gl_texturenum: i32, _xscale: f32, _yscale: f32) {}
    /// `MsgDev(level, …)` — по умолчанию тишина (в тестах мокается легко);
    /// парсеры дополнительно собирают те же строки в outcome-структуры.
    fn msg_dev(&mut self, _level: MsgLevel, _msg: &str) {}
    /// `CL_ClearEfrags` → по умолчанию no-op.
    fn clear_efrags(&mut self) {}
    /// `R_ClearDecals` → по умолчанию no-op.
    fn clear_decals(&mut self) {}
    /// `R_SetupSky(movevars->skyName)` → по умолчанию no-op.
    fn setup_sky(&mut self, _sky_name: &str) {}
    /// `GL_BuildLightmaps` → по умолчанию no-op.
    fn build_lightmaps(&mut self) {}
    /// `R_GenerateVBO` → по умолчанию no-op.
    fn generate_vbo(&mut self) {}
}

/// Нейтральный бэкенд: ничего не переопределяет, все вызовы — нейтральные
/// дефолты трейта (без паник). Легаси-имя сохранено как API; алиас
/// [`NeutralRmiscBackend`] — то же самое под честным именем.
#[derive(Debug, Default)]
pub struct TodoRmiscBackend;

impl RmiscServices for TodoRmiscBackend {}

/// Алиас нейтрального бэкенда под не-панятийным именем.
pub type NeutralRmiscBackend = TodoRmiscBackend;

// ===========================================================================
// --- RealRmiscBackend: std::fs + заголовки картинок + libGL FFI ------------
// Стиль W3-B003. Контекст GL крейт НЕ создаёт: вызовы `gl_load_texture`
// идут в текущий контекст интегратора; без контекста их выполнять нельзя —
// поэтому GL-вызов делается только после успешного TGA-декода, а промах
// файла/формата возвращает 0 до всякого GL. Движковые
// setup_sky/build_lightmaps/generate_vbo/clear_* здесь НЕ переопределены
// (нейтральный no-op трейта): это функции рендерера движка (gl_rmain.c/
// gl_sky.c/gl_decals.c/gl_rsurf.c), в libGL их нет — шов интегратора.
// ===========================================================================

use std::collections::HashMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

#[link(name = "GL")]
extern "C" {
    fn glGenTextures(n: i32, textures: *mut u32);
    fn glBindTexture(target: u32, texture: u32);
    fn glTexImage2D(
        target: u32,
        level: i32,
        internal_format: i32,
        width: i32,
        height: i32,
        border: i32,
        format: u32,
        ty: u32,
        pixels: *const u8,
    );
    fn glTexParameteri(target: u32, pname: u32, param: i32);
    fn glDeleteTextures(n: i32, textures: *const u32);
    fn glGetError() -> u32;
}

/// GL-константы подмножества загрузки текстуры (glext/gl.h значения).
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_RGBA8: i32 = 0x8058;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
pub const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
pub const GL_TEXTURE_WRAP_S: u32 = 0x2802;
pub const GL_TEXTURE_WRAP_T: u32 = 0x2803;
pub const GL_LINEAR: i32 = 0x2601;
pub const GL_CLAMP_TO_EDGE: i32 = 0x812F;
/// `GL_NO_ERROR`.
pub const GL_NO_ERROR: u32 = 0;

fn be16(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}
fn le16(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}
fn le32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

/// Размер картинки из заголовка файла — минимальный аналог
/// `FS_LoadImage` + `pic->width/height` (полные пиксели не нужны: в C
/// результат тут же освобождается `FS_FreeImage`). Поддерживаются
/// PNG (IHDR), GIF, BMP (DIB >= 40), JPEG (SOF-сегмент), TGA (заголовок);
/// прочее/битое → None.
pub fn parse_image_size(b: &[u8]) -> Option<(u16, u16)> {
    // PNG: сигнатура + IHDR(width BE @16, height BE @20)
    if b.len() >= 24 && &b[0..8] == b"\x89PNG\r\n\x1a\n" && &b[12..16] == b"IHDR" {
        return Some((u16::try_from(be32(&b[16..20])).ok()?, u16::try_from(be32(&b[20..24])).ok()?));
    }
    // GIF: logical screen descriptor @6/@8 (LE)
    if b.len() >= 10 && (&b[0..6] == b"GIF87a" || &b[0..6] == b"GIF89a") {
        return Some((le16(&b[6..8]), le16(&b[8..10])));
    }
    // BMP: DIB-заголовок >= 40 байт @14, width i32 @18, height |i32| @22
    if b.len() >= 26 && &b[0..2] == b"BM" && le32(&b[14..18]) >= 40 {
        let w = i32::from_le_bytes([b[18], b[19], b[20], b[21]]);
        let h = i32::from_le_bytes([b[22], b[23], b[24], b[25]]);
        if w > 0 && h != 0 {
            return Some((u16::try_from(w).ok()?, u16::try_from(h.unsigned_abs()).ok()?));
        }
        return None;
    }
    // TGA: тип @2, width LE @12, height LE @14
    if b.len() >= 18 && matches!(b[2], 1 | 2 | 3 | 9 | 10 | 11) {
        let (w, h) = (le16(&b[12..14]), le16(&b[14..16]));
        if w > 0 && h > 0 {
            return Some((w, h));
        }
        return None;
    }
    // JPEG: FFD8, затем сегменты; SOFn (кроме DHT C4 / JPG C8 / DAC CC):
    // len(2) precision(1) height BE(2) width BE(2)
    if b.len() >= 4 && b[0] == 0xFF && b[1] == 0xD8 {
        let mut i = 2usize;
        while i + 1 < b.len() {
            if b[i] != 0xFF {
                return None;
            }
            let marker = b[i + 1];
            // standalone-маркеры без длины: TEM(01), RSTn(D0-D7), SOI(D8), EOI(D9)
            if marker == 0x01 || (0xD0..=0xD9).contains(&marker) {
                i += 2;
                continue;
            }
            if i + 3 >= b.len() {
                return None;
            }
            let len = be16(&b[i + 2..i + 4]) as usize;
            if len < 2 {
                return None;
            }
            if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                if i + 9 > b.len() {
                    return None;
                }
                let h = be16(&b[i + 5..i + 7]);
                let w = be16(&b[i + 7..i + 9]);
                if w > 0 && h > 0 {
                    return Some((w, h));
                }
                return None;
            }
            if marker == 0xDA {
                return None; // SOS начался раньше SOF — размера нет
            }
            i += 2 + len;
        }
    }
    None
}

/// Декодер TGA → RGBA (строка 0 = верх): типы 2/3 (raw) и 10/11 (RLE),
/// 24/32bpp truecolor и 8bpp grayscale; colormapped (1/9), 16bpp и битые
/// данные → None. Деталь-текстуры gfx/detail в движке — TGA, этого хватает
/// для `gl_load_texture` бэкенда; PNG/JPEG требуют imagelib (шов) → 0.
pub fn decode_tga(b: &[u8]) -> Option<(u16, u16, Vec<u8>)> {
    if b.len() < 18 {
        return None;
    }
    let id_len = b[0] as usize;
    let cmap_type = b[1];
    let img_type = b[2];
    if !matches!(img_type, 2 | 3 | 10 | 11) {
        return None;
    }
    let (w, h) = (le16(&b[12..14]) as usize, le16(&b[14..16]) as usize);
    let depth = b[16] as usize;
    let descriptor = b[17];
    if w == 0 || h == 0 || w.checked_mul(h).is_none() || (cmap_type != 0 && !matches!(depth, 24 | 32)) {
        return None;
    }
    let bpp = match depth {
        8 if img_type == 3 || img_type == 11 => 1,
        24 | 32 => depth / 8,
        _ => return None,
    };
    let cmap_len = le16(&b[5..7]) as usize * ((b[7] as usize + 7) / 8);
    let mut pos = 18usize.checked_add(id_len)?.checked_add(if cmap_type != 0 { cmap_len } else { 0 })?;
    let total = w.checked_mul(h)?;
    let mut px: Vec<[u8; 4]> = Vec::new();
    px.try_reserve_exact(total).ok()?;
    let read_px = |b: &[u8], pos: &mut usize| -> Option<[u8; 4]> {
        let p = b.get(*pos..*pos + bpp)?;
        *pos += bpp;
        Some(match bpp {
            1 => [p[0], p[0], p[0], 255],       // gray
            3 => [p[2], p[1], p[0], 255],       // BGR
            _ => [p[2], p[1], p[0], p[3]],      // BGRA
        })
    };
    if img_type == 10 || img_type == 11 {
        // RLE: заголовок пакета, бит7 = run, биты0-6 = count-1
        while px.len() < total {
            let head = *b.get(pos)?;
            pos += 1;
            let count = (head & 0x7F) as usize + 1;
            if px.len() + count > total {
                return None;
            }
            if head & 0x80 != 0 {
                let p = read_px(b, &mut pos)?;
                for _ in 0..count {
                    px.push(p);
                }
            } else {
                for _ in 0..count {
                    px.push(read_px(b, &mut pos)?);
                }
            }
        }
    } else {
        for _ in 0..total {
            px.push(read_px(b, &mut pos)?);
        }
    }
    // Ориентация: descriptor бит5 (0x20) = top-origin, бит4 (0x10) = right-origin.
    let top_origin = descriptor & 0x20 != 0;
    let right_origin = descriptor & 0x10 != 0;
    let mut out = Vec::with_capacity(total * 4);
    for row in 0..h {
        let src_row = if top_origin { row } else { h - 1 - row };
        let cols: Box<dyn Iterator<Item = usize>> = if right_origin {
            Box::new((0..w).rev())
        } else {
            Box::new(0..w)
        };
        for col in cols {
            out.extend_from_slice(&px[src_row * w + col]);
        }
    }
    Some((u16::try_from(w).ok()?, u16::try_from(h).ok()?, out))
}

/// Конкретный бэкенд поверх файловой системы (корень — каталог игры) и
/// libGL-подмножества. FS — настоящий (`std::fs`, game-paths относительно
/// корня); `fs_load_image_size` — [`parse_image_size`] по реальным байтам;
/// `gl_load_texture` — [`decode_tga`] + glGenTextures/glBindTexture/
/// glTexImage2D (нужен текущий GL-контекст; промах → 0 до вызова GL);
/// type/scales хранятся в реестре (в C это поля `gltexture_t`, не GL-вызов);
/// `msg_dev` пишет в stderr. `setup_sky`/`build_lightmaps`/`generate_vbo`/
/// `clear_efrags`/`clear_decals` не переопределены (no-op трейта) —
/// renderer движка, шов интегратора (см. doc трейта).
#[derive(Debug, Default)]
pub struct RealRmiscBackend {
    root: PathBuf,
    dedicated: bool,
    open_files: HashMap<u32, std::fs::File>,
    next_handle: u32,
    texture_types: HashMap<u32, TexType>,
    texture_scales: HashMap<i32, (f32, f32)>,
}

impl RealRmiscBackend {
    /// Корень игровых путей; пустой корень = текущий каталог процесса.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into(), ..Self::default() }
    }
    pub fn with_dedicated(mut self, dedicated: bool) -> Self {
        self.dedicated = dedicated;
        self
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    /// Записанный `gl_set_texture_type` (None — не ставился).
    pub fn texture_type(&self, texnum: u32) -> Option<TexType> {
        self.texture_types.get(&texnum).copied()
    }
    /// Записанные `gl_set_texture_scales` (None — не ставились).
    pub fn texture_scales(&self, gl_texturenum: i32) -> Option<(f32, f32)> {
        self.texture_scales.get(&gl_texturenum).copied()
    }
    fn resolve(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }
}

impl RmiscServices for RealRmiscBackend {
    fn is_dedicated(&mut self) -> bool {
        self.dedicated
    }
    fn fs_file_exists(&mut self, filename: &str) -> bool {
        self.resolve(filename).is_file()
    }
    fn fs_load_file(&mut self, filename: &str) -> Option<String> {
        let bytes = std::fs::read(self.resolve(filename)).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
    fn fs_open_write(&mut self, filename: &str) -> Option<u32> {
        let path = self.resolve(filename);
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).ok()?;
            }
        }
        let file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(path).ok()?;
        loop {
            self.next_handle = self.next_handle.wrapping_add(1);
            if self.next_handle != 0 && !self.open_files.contains_key(&self.next_handle) {
                break;
            }
        }
        let h = self.next_handle;
        self.open_files.insert(h, file);
        Some(h)
    }
    fn fs_write(&mut self, handle: u32, text: &str) -> bool {
        match self.open_files.get_mut(&handle) {
            Some(f) => f.write_all(text.as_bytes()).and_then(|_| f.flush()).is_ok(),
            None => false,
        }
    }
    fn fs_close(&mut self, handle: u32) {
        self.open_files.remove(&handle); // drop закрывает файл
    }
    fn fs_load_image_size(&mut self, path: &str) -> Option<(u16, u16)> {
        let bytes = std::fs::read(self.resolve(path)).ok()?;
        parse_image_size(&bytes)
    }
    fn gl_load_texture(&mut self, path: &str, _flags: u32) -> i32 {
        // _flags (TF_*) — движковые, на libGL-загрузку не мапятся (шов).
        let bytes = match std::fs::read(self.resolve(path)) {
            Ok(b) => b,
            Err(_) => return 0,
        };
        let (w, h, rgba) = match decode_tga(&bytes) {
            Some(d) => d,
            None => return 0,
        };
        // Дальше — настоящий GL в ТЕКУЩИЙ контекст интегратора (W3-B003).
        unsafe {
            let mut tex: u32 = 0;
            glGenTextures(1, &mut tex);
            if tex == 0 {
                return 0;
            }
            glBindTexture(GL_TEXTURE_2D, tex);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
            glTexImage2D(
                GL_TEXTURE_2D,
                0,
                GL_RGBA8,
                w as i32,
                h as i32,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                rgba.as_ptr(),
            );
            if glGetError() != GL_NO_ERROR {
                glDeleteTextures(1, &tex);
                return 0;
            }
            tex as i32
        }
    }
    fn gl_set_texture_type(&mut self, texnum: u32, ty: TexType) {
        self.texture_types.insert(texnum, ty);
    }
    fn gl_set_texture_scales(&mut self, gl_texturenum: i32, xscale: f32, yscale: f32) {
        self.texture_scales.insert(gl_texturenum, (xscale, yscale));
    }
    fn msg_dev(&mut self, _level: MsgLevel, msg: &str) {
        eprint!("{}", msg);
    }
}

// ===========================================================================
// --- dmaterial_t / detail_table (gl_rmisc.c:23-108) ------------------------
// ===========================================================================

/// `dmaterial_t` (gl_rmisc.c:23-30) — оригинальный тип этого файла, не dedup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dmaterial {
    pub texname: &'static str,
    pub detail: &'static str,
    pub material: u8,
    pub l_min: i32,
    pub l_max: i32,
}

const fn dm(texname: &'static str, detail: &'static str, material: u8, l_min: i32, l_max: i32) -> Dmaterial {
    Dmaterial { texname, detail, material, l_min, l_max }
}

/// `detail_table` (gl_rmisc.c:43-108), 62 записи, порядок и дубли
/// (`bath` встречается дважды: 'M' раньше 'T') сохранены как в C.
pub const DETAIL_TABLE: &[Dmaterial] = &[
    dm("crt", "dt_conc", b'C', 0, 0),
    dm("rock", "dt_rock1", b'C', 0, 0),
    dm("conc", "dt_conc", b'C', 0, 0),
    dm("wall", "dt_brick", b'C', 0, 0),
    dm("crete", "dt_conc", b'C', 0, 0),
    dm("generic", "dt_brick", b'C', 0, 0),
    dm("metal", "dt_metal%i", b'M', 1, 2),
    dm("mtl", "dt_metal%i", b'M', 1, 2),
    dm("pipe", "dt_metal%i", b'M', 1, 2),
    dm("elev", "dt_metal%i", b'M', 1, 2),
    dm("sign", "dt_metal%i", b'M', 1, 2),
    dm("barrel", "dt_metal%i", b'M', 1, 2),
    dm("bath", "dt_ssteel1", b'M', 1, 2),
    dm("refbridge", "dt_metal%i", b'M', 1, 2),
    dm("panel", "dt_ssteel1", b'M', 0, 0),
    dm("brass", "dt_ssteel1", b'M', 0, 0),
    dm("car", "dt_metal%i", b'M', 1, 2),
    dm("circuit", "dt_metal%i", b'M', 1, 2),
    dm("steel", "dt_ssteel1", b'M', 0, 0),
    dm("reflect", "dt_ssteel1", b'G', 0, 0),
    dm("dirt", "dt_ground%i", b'D', 1, 5),
    dm("drt", "dt_ground%i", b'D', 1, 5),
    dm("out", "dt_ground%i", b'D', 1, 5),
    dm("grass", "dt_grass1", b'D', 0, 0),
    dm("mud", "dt_carpet1", b'D', 0, 0),
    dm("vent", "dt_ssteel1", b'V', 1, 4),
    dm("duct", "dt_ssteel1", b'V', 1, 4),
    dm("tile", "dt_smooth%i", b'T', 1, 2),
    dm("labflr", "dt_smooth%i", b'T', 1, 2),
    dm("bath", "dt_smooth%i", b'T', 1, 2),
    dm("grate", "dt_stone%i", b'G', 1, 4),
    dm("stone", "dt_stone%i", b'G', 1, 4),
    dm("grt", "dt_stone%i", b'G', 1, 4),
    dm("wood", "dt_wood%i", b'W', 1, 3),
    dm("wd", "dt_wood%i", b'W', 1, 3),
    dm("table", "dt_wood%i", b'W', 1, 3),
    dm("board", "dt_wood%i", b'W', 1, 3),
    dm("chair", "dt_wood%i", b'W', 1, 3),
    dm("brd", "dt_wood%i", b'W', 1, 3),
    dm("carp", "dt_carpet1", b'W', 1, 3),
    dm("book", "dt_wood%i", b'W', 1, 3),
    dm("box", "dt_wood%i", b'W', 1, 3),
    dm("cab", "dt_wood%i", b'W', 1, 3),
    dm("couch", "dt_wood%i", b'W', 1, 3),
    dm("crate", "dt_wood%i", b'W', 1, 3),
    dm("poster", "dt_plaster%i", b'W', 1, 2),
    dm("sheet", "dt_plaster%i", b'W', 1, 2),
    dm("stucco", "dt_plaster%i", b'W', 1, 2),
    dm("comp", "dt_smooth1", b'P', 0, 0),
    dm("cmp", "dt_smooth1", b'P', 0, 0),
    dm("elec", "dt_smooth1", b'P', 0, 0),
    dm("vend", "dt_smooth1", b'P', 0, 0),
    dm("monitor", "dt_smooth1", b'P', 0, 0),
    dm("phone", "dt_smooth1", b'P', 0, 0),
    dm("glass", "dt_ssteel1", b'Y', 0, 0),
    dm("window", "dt_ssteel1", b'Y', 0, 0),
    dm("flesh", "dt_rough1", b'F', 0, 0),
    dm("meat", "dt_rough1", b'F', 0, 0),
    dm("fls", "dt_rough1", b'F', 0, 0),
    dm("ground", "dt_ground%i", b'D', 1, 5),
    dm("gnd", "dt_ground%i", b'D', 1, 5),
    dm("snow", "dt_snow%i", b'O', 1, 2),
];

/// Регистр texture-фильтров: `tex_filters[MAX_TEXTURES]` + `num_texfilters`
/// (gl_rmisc.c:38-39) одним объектом вместо глобалок.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TexFilterRegistry {
    pub filters: Vec<Dfilter>,
}

impl TexFilterRegistry {
    pub fn new() -> Self {
        Self { filters: Vec::new() }
    }
    pub fn len(&self) -> usize {
        self.filters.len()
    }
    pub fn is_empty(&self) -> bool {
        self.filters.is_empty()
    }
    pub fn contains(&self, texname: &str) -> bool {
        self.filters.iter().any(|tf| q_stricmp(&tf.texname, texname))
    }
    /// `R_FindTexFilter` (методная форма).
    pub fn find(&self, texname: &str) -> Option<&ImgFilter> {
        self.filters
            .iter()
            .find(|tf| q_stricmp(&tf.texname, texname))
            .map(|tf| &tf.filter)
    }
}

/// `dfilter_t` (gl_rmisc.c:32-36) — оригинальный тип этого файла, не dedup.
/// `texname[64]` в C → строка, обрезанная до 63 байт (Q_strncpy с NUL).
#[derive(Clone, Debug, PartialEq)]
pub struct Dfilter {
    pub texname: String,
    pub filter: ImgFilter,
}

/// Свободная форма `R_FindTexFilter` (gl_rmisc.c:402-416).
pub fn r_find_tex_filter<'a>(registry: &'a TexFilterRegistry, texname: &str) -> Option<&'a ImgFilter> {
    registry.find(texname)
}

// ===========================================================================
// --- Строковые помощники (Q_str* / Q_atof / Q_atoi) ------------------------
// Семантика — как в crtlib; сравнение ASCII case-insensitive (имена текстур).
// ===========================================================================

/// `Q_stricmp(a, b) == 0`.
pub fn q_stricmp(a: &str, b: &str) -> bool {
    a.as_bytes().eq_ignore_ascii_case(b.as_bytes())
}

/// `Q_strnicmp(a, b, n) == 0`: байты до первого NUL в любой из строк;
/// короче n при равном хвосте из NUL — равны.
pub fn q_strnicmp(a: &str, b: &str, n: usize) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    for i in 0..n {
        let ca = ab.get(i).copied().unwrap_or(0);
        let cb = bb.get(i).copied().unwrap_or(0);
        if ca == 0 || cb == 0 {
            return ca == cb;
        }
        if ca.to_ascii_lowercase() != cb.to_ascii_lowercase() {
            return false;
        }
    }
    true
}

/// `Q_stristr(haystack, needle) != NULL` (crtlib.c:352). Пустой needle:
/// в C — true при непустом haystack, false при пустом.
pub fn q_stristr_contains(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return !haystack.is_empty();
    }
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    h.len() >= n.len() && h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}

fn is_ascii_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// `Q_atof`: strtod-подобный префиксный разбор ("12abc" → 12, мусор → 0).
pub fn q_atof(s: &str) -> f32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && is_ascii_ws(b[i]) {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let mut digits = false;
    while i < b.len() && b[i].is_ascii_digit() {
        digits = true;
        i += 1;
    }
    if i < b.len() && b[i] == b'.' {
        let mut j = i + 1;
        let mut frac = false;
        while j < b.len() && b[j].is_ascii_digit() {
            frac = true;
            j += 1;
        }
        if digits || frac {
            digits = true;
            i = j;
        }
    }
    if !digits {
        return 0.0;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
            j += 1;
        }
        let exp_start = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            i = j;
        }
    }
    s[start..i].parse::<f64>().unwrap_or(0.0) as f32
}

/// `Q_atoi`: префиксный разбор со знаком, переполнение клампится к i32.
pub fn q_atoi(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && is_ascii_ws(b[i]) {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut val: i64 = 0;
    let mut any = false;
    while i < b.len() && b[i].is_ascii_digit() {
        any = true;
        val = val.saturating_mul(10).saturating_add((b[i] - b'0') as i64);
        i += 1;
    }
    if !any {
        return 0;
    }
    let v = if neg { -val } else { val };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

fn truncate_bytes(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

/// `FS_StripExtension` (filesystem.c:2910-2926) — байт-в-байт, включая
/// «точка в позиции 0 не режется» и «нет точки до разделителя — как есть».
pub fn fs_strip_extension(path: &str) -> String {
    let b = path.as_bytes();
    let mut length = b.len();
    if length > 0 {
        length -= 1;
    }
    while length > 0 && b[length] != b'.' {
        length -= 1;
        if b[length] == b'/' || b[length] == b'\\' || b[length] == b':' {
            return path.to_string();
        }
    }
    if length > 0 {
        path[..length].to_string()
    } else {
        path.to_string()
    }
}

// ===========================================================================
// --- COM_ParseFile (common.c:31-116) ---------------------------------------
// ===========================================================================

/// Токенизатор `COM_ParseFile`: skip whitespace (`<= ' '`), `//`-комментарии,
/// quoted-строки с `\"`-эскейпом, односимвольные токены `{ } ) ( ' ,`,
/// обычные слова до whitespace/одиночных символов.
pub struct ComParseFile<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ComParseFile<'a> {
    pub fn new(data: &'a str) -> Self {
        Self { data: data.as_bytes(), pos: 0 }
    }

    fn byte_at(&self, i: usize) -> u8 {
        self.data.get(i).copied().unwrap_or(0)
    }

    fn is_single(c: u8) -> bool {
        matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',')
    }

    /// Следующий токен; `None` = EOF (в C возвращается NULL, token пуст).
    pub fn next_token(&mut self) -> Option<String> {
        // skipwhite (+ // comments)
        let c = loop {
            let mut c = self.byte_at(self.pos);
            while c <= b' ' {
                if c == 0 {
                    return None;
                }
                self.pos += 1;
                c = self.byte_at(self.pos);
            }
            if c == b'/' && self.byte_at(self.pos + 1) == b'/' {
                while self.byte_at(self.pos) != 0 && self.byte_at(self.pos) != b'\n' {
                    self.pos += 1;
                }
                continue;
            }
            break c;
        };

        // quoted string
        if c == b'"' {
            self.pos += 1;
            let mut tok: Vec<u8> = Vec::new();
            loop {
                let c = self.byte_at(self.pos);
                if c == 0 {
                    return Some(String::from_utf8_lossy(&tok).into_owned());
                }
                self.pos += 1;
                if c == b'\\' && self.byte_at(self.pos) == b'"' {
                    tok.push(b'"');
                    self.pos += 1;
                    continue;
                }
                if c == b'"' {
                    return Some(String::from_utf8_lossy(&tok).into_owned());
                }
                tok.push(c);
            }
        }

        // single-char token
        if Self::is_single(c) {
            self.pos += 1;
            return Some((c as char).to_string());
        }

        // regular word
        let mut tok: Vec<u8> = Vec::new();
        let mut c = c;
        loop {
            tok.push(c);
            self.pos += 1;
            c = self.byte_at(self.pos);
            if Self::is_single(c) || c <= b' ' {
                break;
            }
        }
        Some(String::from_utf8_lossy(&tok).into_owned())
    }

    /// Токен или пустая строка — зеркалит C-вызовы без проверки NULL
    /// (COM_ParseFile при EOF оставляет `token[0] == 0`).
    pub fn token_or_empty(&mut self) -> String {
        self.next_token().unwrap_or_default()
    }
}

// ===========================================================================
// --- R_DetailTextureForName (gl_rmisc.c:110-171) ---------------------------
// ===========================================================================

fn format_detail(detail: &str, n: i32) -> String {
    // va(detail, n): в таблице единственный плейсхолдер — %i.
    detail.replacen("%i", &n.to_string(), 1)
}

/// `R_DetailTextureForName`. `random_long` — `Com_RandomLong(lMin, lMax)`
/// (вызывается только для записей с `l_min + l_max > 0`, как в C).
/// Возвращает готовое имя detail-текстуры (уже отформатированное) или None.
pub fn r_detail_texture_for_name(
    name: Option<&str>,
    random_long: &mut dyn FnMut(i32, i32) -> i32,
) -> Option<String> {
    let name = name?;
    if name.is_empty() {
        return None;
    }
    if q_strnicmp(name, "sky", 3) {
        return None; // never details for sky
    }

    // never apply details for liquids (C: name + 1, байтовый сдвиг; имена ASCII)
    let suffix = name.get(1..).unwrap_or("");
    if q_strnicmp(suffix, "!lava", 5) {
        return None;
    }
    if q_strnicmp(suffix, "!slime", 6) {
        return None;
    }
    if q_strnicmp(name, "!cur_90", 7) {
        return None;
    }
    if q_strnicmp(name, "!cur_0", 6) {
        return None;
    }
    if q_strnicmp(name, "!cur_270", 8) {
        return None;
    }
    if q_strnicmp(name, "!cur_180", 8) {
        return None;
    }
    if q_strnicmp(name, "!cur_up", 7) {
        return None;
    }
    if q_strnicmp(name, "!cur_dwn", 8) {
        return None;
    }
    if name.starts_with('!') {
        return None;
    }

    // never apply details to the special textures
    if q_strnicmp(name, "origin", 6) {
        return None;
    }
    if q_strnicmp(name, "clip", 4) {
        return None;
    }
    if q_strnicmp(name, "hint", 4) {
        return None;
    }
    if q_strnicmp(name, "skip", 4) {
        return None;
    }
    if q_strnicmp(name, "translucent", 11) {
        return None;
    }
    if q_strnicmp(name, "3dsky", 5) {
        return None;
    }
    if q_strnicmp(name, "scroll", 6) {
        return None;
    }
    if name.starts_with('@') {
        return None;
    }

    if q_strnicmp(name, "null", 4) {
        return None;
    }

    for entry in DETAIL_TABLE {
        if q_stristr_contains(name, entry.texname) {
            if entry.l_min + entry.l_max > 0 {
                let n = random_long(entry.l_min, entry.l_max);
                return Some(format_detail(entry.detail, n));
            }
            return Some(entry.detail.to_string());
        }
    }

    None
}

// ===========================================================================
// --- R_CreateDetailTexturesList (gl_rmisc.c:173-214) -----------------------
// ===========================================================================

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreateDetailOutcome {
    pub file_opened: bool,
    pub lines_written: usize,
    pub open_failed: bool,
}

/// `R_CreateDetailTexturesList`: файл открывается лениво, при первом
/// совпавшей текстуре; ошибка открытия — `MsgDev(D_ERROR)` и break.
/// NULL-текстуры пропускаются (в C разыменование — UB; здесь не падаем).
pub fn r_create_detail_textures_list(
    filename: &str,
    textures: &[Option<TextureMirror>],
    gl_detailscale: f32,
    backend: &mut dyn RmiscServices,
    random_long: &mut dyn FnMut(i32, i32) -> i32,
) -> CreateDetailOutcome {
    let mut out = CreateDetailOutcome::default();
    let mut handle: Option<u32> = None;

    for tex_opt in textures {
        let tex = match tex_opt {
            Some(t) => t,
            None => continue,
        };
        let detail_name = match r_detail_texture_for_name(Some(&tex.name), random_long) {
            Some(d) => d,
            None => continue,
        };

        if handle.is_none() {
            match backend.fs_open_write(filename) {
                Some(h) => {
                    handle = Some(h);
                    out.file_opened = true;
                }
                None => {
                    backend.msg_dev(MsgLevel::Error, &format!("Can't write {}\n", filename));
                    out.open_failed = true;
                    break;
                }
            }
        }

        let (x_scale, y_scale) = match backend.fs_load_image_size(&format!("gfx/detail/{}", detail_name)) {
            Some((pic_w, pic_h)) => (
                (pic_w as f32 / tex.width as f32) * gl_detailscale,
                (pic_h as f32 / tex.height as f32) * gl_detailscale,
            ),
            None => (10.0, 10.0),
        };

        let line = format!("{} detail/{} {:.2} {:.2}\n", tex.name, detail_name, x_scale, y_scale);
        let Some(h) = handle else { break }; // сюда доходим только после успешного open
        // C игнорирует результат FS_Printf; считаем только успешные записи.
        if backend.fs_write(h, &line) {
            out.lines_written += 1;
        }
    }

    if let Some(h) = handle {
        backend.fs_close(h);
    }
    out
}

// ===========================================================================
// --- R_ParseDetailTextures (gl_rmisc.c:216-306) ----------------------------
// ===========================================================================

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseDetailOutcome {
    pub file_loaded: bool,
    pub generated_list: bool,
    pub records: usize,
    pub loaded: usize,
    pub skipped_bad_scale: usize,
}

/// `R_ParseDetailTextures`. Формат записи: `texname detailpath xScale yScale` (токены).
/// Фиксы для `{` (texname/detailname, склеенные токенизатором) — как в C;
/// при EOF последующие токены пустые (масштабы 0 → запись пропускается).
pub fn r_parse_detail_textures(
    filename: &str,
    r_detailtextures: i32,
    gl_detailscale: f32,
    textures: &mut [Option<TextureMirror>],
    backend: &mut dyn RmiscServices,
    random_long: &mut dyn FnMut(i32, i32) -> i32,
) -> ParseDetailOutcome {
    let mut out = ParseDetailOutcome::default();

    if r_detailtextures >= 2 && !backend.fs_file_exists(filename) {
        out.generated_list = true;
        let _ = r_create_detail_textures_list(filename, textures, gl_detailscale, backend, random_long);
    }

    let content = match backend.fs_load_file(filename) {
        Some(c) => c,
        None => return out,
    };
    out.file_loaded = true;

    let mut parser = ComParseFile::new(&content);
    while let Some(first) = parser.next_token() {
        out.records += 1;

        // read texname ('{' склеивается со следующим токеном)
        let texname = if first == "{" {
            let mut s = String::from("{");
            s.push_str(&parser.token_or_empty());
            s
        } else {
            first
        };

        // read detailtexture name
        let mut detail_texname = parser.token_or_empty();

        // trying the scales or '{'
        let mut token = parser.token_or_empty();
        if token == "{" {
            detail_texname.push_str(&token);
            token = parser.token_or_empty();
            detail_texname.push_str(&token);
            token = parser.token_or_empty(); // parse scales
        }

        let detail_path = format!("gfx/{}", detail_texname);

        let x_scale = q_atof(&token);
        token = parser.token_or_empty();
        let y_scale = q_atof(&token);

        if x_scale <= 0.0 || y_scale <= 0.0 {
            out.skipped_bad_scale += 1;
            continue;
        }

        // search for existing texture and uploading detail texture
        for tex_opt in textures.iter_mut() {
            let tex = match tex_opt {
                Some(t) => t,
                None => continue,
            };
            if !q_stricmp(&tex.name, &texname) {
                continue;
            }
            tex.dt_texturenum = backend.gl_load_texture(&detail_path, TF_FORCE_COLOR) as u16;
            if tex.dt_texturenum != 0 {
                backend.gl_set_texture_type(tex.dt_texturenum as u32, TEX_DETAIL);
                backend.gl_set_texture_scales(tex.gl_texturenum, x_scale, y_scale);
                out.loaded += 1;
            }
            break;
        }
    }

    out
}

// ===========================================================================
// --- R_ParseTexFilters (gl_rmisc.c:308-400) --------------------------------
// ===========================================================================

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseTexFiltersOutcome {
    pub file_loaded: bool,
    pub added: usize,
    pub warnings: Vec<String>,
    /// `num_texfilters` после парсинга (всего в регистре, не только новых).
    pub total: usize,
}

fn parse_blend_func(token: &str, texname: &str, warnings: &mut Vec<String>) -> u32 {
    if q_stricmp(token, "modulate") || q_stricmp(token, "GL_MODULATE") {
        GL_MODULATE
    } else if q_stricmp(token, "replace") || q_stricmp(token, "GL_REPLACE") {
        GL_REPLACE
    } else if q_stricmp(token, "add") || q_stricmp(token, "GL_ADD") {
        GL_ADD
    } else if q_stricmp(token, "decal") || q_stricmp(token, "GL_DECAL") {
        GL_DECAL
    } else if q_stricmp(token, "blend") || q_stricmp(token, "GL_BLEND") {
        GL_BLEND
    } else if q_stricmp(token, "add_signed") || q_stricmp(token, "GL_ADD_SIGNED") {
        GL_ADD_SIGNED
    } else {
        // Верbatim баг C: MsgDev(..., texname, token) при формате
        // "unknown blendFunc '%s' specified for texture '%s'" — аргументы
        // перепутаны (первый %s = texname). Сохраняем как есть.
        warnings.push(format!(
            "unknown blendFunc '{}' specified for texture '{}'\n",
            texname, token
        ));
        0
    }
}

/// `R_ParseTexFilters`. Формат записи: `texname filter factor bias blend flags`.
/// Неизвестное имя фильтра молча остаётся `BLUR_FILTER` (memset как в C).
/// Переполнение регистра (>= MAX_TEXTURES) в C — UB запись за массив;
/// здесь запись пропускается с предупреждением (безопасное отклонение).
pub fn r_parse_tex_filters(
    filename: &str,
    registry: &mut TexFilterRegistry,
    backend: &mut dyn RmiscServices,
) -> ParseTexFiltersOutcome {
    let mut out = ParseTexFiltersOutcome {
        total: registry.len(),
        ..Default::default()
    };
    let content = match backend.fs_load_file(filename) {
        Some(c) => c,
        None => return out,
    };
    out.file_loaded = true;

    let mut parser = ComParseFile::new(&content);
    while let Some(texname) = parser.next_token() {
        let mut filter = ImgFilter::default();

        // parse filter
        let token = parser.token_or_empty();
        if q_stricmp(&token, "blur") {
            filter.filter = BLUR_FILTER;
        } else if q_stricmp(&token, "blur2") {
            filter.filter = BLUR_FILTER2;
        } else if q_stricmp(&token, "edge") {
            filter.filter = EDGE_FILTER;
        } else if q_stricmp(&token, "emboss") {
            filter.filter = EMBOSS_FILTER;
        }

        // factor / bias
        filter.factor = q_atof(&parser.token_or_empty());
        filter.bias = q_atof(&parser.token_or_empty());

        // blendFunc
        let token = parser.token_or_empty();
        let warn_before = out.warnings.len();
        filter.blend_func = parse_blend_func(&token, &texname, &mut out.warnings);
        if out.warnings.len() > warn_before {
            let w = out.warnings.last().unwrap().clone();
            backend.msg_dev(MsgLevel::Warn, &w);
        }

        // flags
        filter.flags = q_atoi(&parser.token_or_empty());

        // make sure what factor is not zeroed
        if filter.factor == 0.0 {
            let w = format!("texfilter for texture {} has factor 0! Ignored\n", texname);
            backend.msg_dev(MsgLevel::Warn, &w);
            out.warnings.push(w);
            continue;
        }

        // check if already existed
        if registry.contains(&texname) {
            let w = format!("texture {} has specified multiple filters! Ignored\n", texname);
            backend.msg_dev(MsgLevel::Warn, &w);
            out.warnings.push(w);
            continue;
        }

        if registry.len() >= MAX_TEXTURES {
            let w = format!("tex filter table full (MAX_TEXTURES) for texture {}\n", texname);
            backend.msg_dev(MsgLevel::Warn, &w);
            out.warnings.push(w);
            continue;
        }

        registry.filters.push(Dfilter {
            texname: truncate_bytes(&texname, 63),
            filter,
        });
        out.added += 1;
    }

    out.total = registry.len();
    backend.msg_dev(MsgLevel::Info, &format!("{} texture filters parsed\n", out.total));
    out
}

// ===========================================================================
// --- R_ClearStaticEntities / R_NewMap (gl_rmisc.c:425-485) -----------------
// ===========================================================================

/// `R_ClearStaticEntities`. `num_statics` — `clgame.numStatics`.
pub fn r_clear_static_entities(
    world: &mut WorldMirror,
    num_statics: &mut usize,
    backend: &mut dyn RmiscServices,
) {
    if backend.is_dedicated() {
        return;
    }
    world.clear_leaf_efrags();
    *num_statics = 0;
    backend.clear_efrags();
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct NewMapOutcome {
    pub detail_file: Option<String>,
    pub sky_texturenum: i32,
}

/// `R_NewMap`. `sky_name` — `cl.refdef.movevars->skyName`.
/// Sky-детект: `Q_strncmp(name, "sky", 3) == 0` (чувствительно к регистру!)
/// и размер ровно 256x128; последний совпавший выигрывает, как в C.
pub fn r_new_map(
    world: &mut WorldMirror,
    renderer: &mut RendererMirror,
    sky_name: &str,
    r_detailtextures: i32,
    gl_detailscale: f32,
    backend: &mut dyn RmiscServices,
    random_long: &mut dyn FnMut(i32, i32) -> i32,
) -> NewMapOutcome {
    backend.clear_decals(); // clear all level decals

    let mut detail_file = None;
    if r_detailtextures != 0 {
        let mapname = fs_strip_extension(&world.name);
        let filepath = format!("{}_detail.txt", mapname);
        detail_file = Some(filepath.clone());
        r_parse_detail_textures(
            &filepath,
            r_detailtextures,
            gl_detailscale,
            &mut world.textures,
            backend,
            random_long,
        );
    }

    // clear out efrags in case the level hasn't been reloaded
    world.clear_leaf_efrags();

    renderer.sky_texturenum = -1;
    renderer.viewleaf_present = false;
    renderer.oldviewleaf_present = false;

    // clearing texture chains (+ sky detection)
    for (i, tex_opt) in world.textures.iter_mut().enumerate() {
        let tex = match tex_opt {
            Some(t) => t,
            None => continue,
        };
        if tex.name.starts_with("sky") && tex.width == 256 && tex.height == 128 {
            renderer.sky_texturenum = i as i32;
        }
        tex.texture_chain_present = false;
    }

    backend.setup_sky(sky_name);
    backend.build_lightmaps();
    backend.generate_vbo();

    NewMapOutcome {
        detail_file,
        sky_texturenum: renderer.sky_texturenum,
    }
}

// ===========================================================================
// --- Тесты -----------------------------------------------------------------
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default)]
    struct Mock {
        dedicated: bool,
        files: HashMap<String, String>,
        images: HashMap<String, (u16, u16)>,
        open_fails: bool,
        load_texture_value: i32,
        next_handle: u32,
        opened: Vec<String>,
        writes: Vec<String>,
        closed: Vec<u32>,
        gl_loaded: Vec<(String, u32)>,
        tex_types: Vec<(u32, u32)>,
        scales: Vec<(i32, f32, f32)>,
        msgs: Vec<(MsgLevel, String)>,
        calls: Vec<String>,
        sky_names: Vec<String>,
    }

    impl RmiscServices for Mock {
        fn is_dedicated(&mut self) -> bool {
            self.dedicated
        }
        fn fs_file_exists(&mut self, filename: &str) -> bool {
            self.files.contains_key(filename)
        }
        fn fs_load_file(&mut self, filename: &str) -> Option<String> {
            self.files.get(filename).cloned()
        }
        fn fs_open_write(&mut self, filename: &str) -> Option<u32> {
            if self.open_fails {
                return None;
            }
            self.next_handle += 1;
            self.opened.push(filename.to_string());
            Some(self.next_handle)
        }
        fn fs_write(&mut self, _handle: u32, text: &str) -> bool {
            self.writes.push(text.to_string());
            true
        }
        fn fs_close(&mut self, handle: u32) {
            self.closed.push(handle);
        }
        fn fs_load_image_size(&mut self, path: &str) -> Option<(u16, u16)> {
            self.images.get(path).copied()
        }
        fn gl_load_texture(&mut self, path: &str, flags: u32) -> i32 {
            self.gl_loaded.push((path.to_string(), flags));
            self.load_texture_value
        }
        fn gl_set_texture_type(&mut self, texnum: u32, ty: TexType) {
            self.tex_types.push((texnum, ty));
        }
        fn gl_set_texture_scales(&mut self, gl_texturenum: i32, xscale: f32, yscale: f32) {
            self.scales.push((gl_texturenum, xscale, yscale));
        }
        fn msg_dev(&mut self, level: MsgLevel, msg: &str) {
            self.msgs.push((level, msg.to_string()));
        }
        fn clear_efrags(&mut self) {
            self.calls.push("clear_efrags".to_string());
        }
        fn clear_decals(&mut self) {
            self.calls.push("clear_decals".to_string());
        }
        fn setup_sky(&mut self, sky_name: &str) {
            self.calls.push("setup_sky".to_string());
            self.sky_names.push(sky_name.to_string());
        }
        fn build_lightmaps(&mut self) {
            self.calls.push("build_lightmaps".to_string());
        }
        fn generate_vbo(&mut self) {
            self.calls.push("generate_vbo".to_string());
        }
    }

    fn tex(name: &str, width: u32, height: u32) -> Option<TextureMirror> {
        Some(TextureMirror {
            name: name.to_string(),
            width,
            height,
            gl_texturenum: 42,
            dt_texturenum: 0,
            texture_chain_present: true,
        })
    }

    #[test]
    fn detail_table_shape_and_bath_duplicate() {
        assert_eq!(DETAIL_TABLE.len(), 62);
        let baths: Vec<&Dmaterial> = DETAIL_TABLE.iter().filter(|e| e.texname == "bath").collect();
        assert_eq!(baths.len(), 2);
        assert_eq!(baths[0].material, b'M'); // dt_ssteel1, раньше по таблице
        assert_eq!(baths[1].material, b'T'); // dt_smooth%i
        assert_eq!(DETAIL_TABLE[0].texname, "crt");
        assert_eq!(DETAIL_TABLE[61].texname, "snow");
    }

    #[test]
    fn detail_exclusions() {
        let mut rng = |_lo: i32, _hi: i32| 1;
        for name in [
            "skybox1",
            "!lava",
            "!slime2",
            "!cur_90",
            "!cur_0",
            "!cur_270",
            "!cur_180",
            "!cur_up",
            "!cur_dwn",
            "!anything",
            "origin1",
            "clip",
            "hintx",
            "skipme",
            "translucent",
            "3dskyfoo",
            "scroll1",
            "@metal",
            "nulltex",
        ] {
            assert_eq!(r_detail_texture_for_name(Some(name), &mut rng), None, "name={name}");
        }
        assert_eq!(r_detail_texture_for_name(None, &mut rng), None);
        assert_eq!(r_detail_texture_for_name(Some(""), &mut rng), None);
        // !lava-check идёт по name+1: "x!lava" как суффикс тоже отсекается
        assert_eq!(r_detail_texture_for_name(Some("x!lava"), &mut rng), None);
    }

    #[test]
    fn detail_matches_first_in_table_order() {
        let mut hi = |_lo: i32, hi: i32| hi;
        // conc раньше wall
        assert_eq!(
            r_detail_texture_for_name(Some("conc_wall"), &mut hi),
            Some("dt_conc".to_string())
        );
        // диапазон: metal 1..2 -> hi
        assert_eq!(
            r_detail_texture_for_name(Some("METAL_plate"), &mut hi),
            Some("dt_metal2".to_string())
        );
        // wood 1..3 -> hi
        assert_eq!(
            r_detail_texture_for_name(Some("wood_door"), &mut hi),
            Some("dt_wood3".to_string())
        );
        // bath: первая запись таблицы ('M') выигрывает у второй ('T')
        assert_eq!(
            r_detail_texture_for_name(Some("bath"), &mut hi),
            Some("dt_ssteel1".to_string())
        );
        assert_eq!(r_detail_texture_for_name(Some("zzzqqq"), &mut hi), None);

        let mut lo = |lo: i32, _hi: i32| lo;
        assert_eq!(
            r_detail_texture_for_name(Some("dirt_floor"), &mut lo),
            Some("dt_ground1".to_string())
        );
    }

    #[test]
    fn create_list_scales_and_lazy_open() {
        let textures = vec![tex("conc1", 128, 128), tex("zzz", 64, 64), tex("metalplate", 64, 32)];
        let mut mock = Mock::default();
        mock.images.insert("gfx/detail/dt_conc".to_string(), (256, 128));
        let mut rng = |lo: i32, _hi: i32| lo;
        let out = r_create_detail_textures_list("map_detail.txt", &textures, 2.0, &mut mock, &mut rng);
        assert!(out.file_opened);
        assert!(!out.open_failed);
        assert_eq!(out.lines_written, 2);
        assert_eq!(mock.opened, vec!["map_detail.txt".to_string()]);
        assert_eq!(
            mock.writes,
            vec![
                "conc1 detail/dt_conc 4.00 2.00\n".to_string(),
                "metalplate detail/dt_metal1 10.00 10.00\n".to_string(),
            ]
        );
        assert_eq!(mock.closed.len(), 1);
    }

    #[test]
    fn create_list_no_match_no_file_and_open_failure_breaks() {
        let textures = vec![tex("zzz", 64, 64)];
        let mut mock = Mock::default();
        let mut rng = |lo: i32, _hi: i32| lo;
        let out = r_create_detail_textures_list("f.txt", &textures, 1.0, &mut mock, &mut rng);
        assert!(!out.file_opened && !out.open_failed && out.lines_written == 0);
        assert!(mock.opened.is_empty() && mock.writes.is_empty() && mock.closed.is_empty());

        let textures = vec![tex("conc1", 128, 128), tex("metal", 64, 64)];
        let mut mock = Mock { open_fails: true, ..Mock::default() };
        let out = r_create_detail_textures_list("f.txt", &textures, 1.0, &mut mock, &mut rng);
        assert!(out.open_failed);
        assert_eq!(out.lines_written, 0);
        assert!(mock
            .msgs
            .iter()
            .any(|(l, m)| *l == MsgLevel::Error && m == "Can't write f.txt\n"));
    }

    #[test]
    fn parse_detail_basic_bad_scale_and_brace_texname() {
        let mut textures = vec![tex("conc1", 128, 128), tex("metal", 64, 64)];
        let mut mock = Mock { load_texture_value: 7, ..Mock::default() };
        mock.files.insert(
            "m_detail.txt".to_string(),
            "conc1 detail/dt_conc 2.5 3.5\nmetal detail/dt_metal1 0 1\n".to_string(),
        );
        let mut rng = |lo: i32, _hi: i32| lo;
        let out = r_parse_detail_textures("m_detail.txt", 1, 1.0, &mut textures, &mut mock, &mut rng);
        assert!(out.file_loaded && !out.generated_list);
        assert_eq!(out.records, 2);
        assert_eq!(out.skipped_bad_scale, 1);
        assert_eq!(out.loaded, 1);
        assert_eq!(textures[0].as_ref().unwrap().dt_texturenum, 7);
        assert_eq!(textures[1].as_ref().unwrap().dt_texturenum, 0);
        assert_eq!(mock.gl_loaded, vec![("gfx/detail/dt_conc".to_string(), TF_FORCE_COLOR)]);
        assert_eq!(mock.tex_types, vec![(7, TEX_DETAIL)]);
        assert_eq!(mock.scales, vec![(42, 2.5, 3.5)]);

        // '{' в начале texname склеивается со следующим токеном
        let mut textures = vec![tex("{conc", 128, 128)];
        let mut mock = Mock { load_texture_value: 9, ..Mock::default() };
        mock.files.insert("m_detail.txt".to_string(), "{ conc detail/dt_conc 1 2\n".to_string());
        let out = r_parse_detail_textures("m_detail.txt", 1, 1.0, &mut textures, &mut mock, &mut rng);
        assert_eq!(out.loaded, 1);
        assert_eq!(textures[0].as_ref().unwrap().dt_texturenum, 9);
    }

    #[test]
    fn parse_detail_generates_list_when_level2_and_missing() {
        let mut textures = vec![tex("zzz", 64, 64)]; // совпадений нет — файл не создастся
        let mut mock = Mock::default();
        let mut rng = |lo: i32, _hi: i32| lo;
        let out = r_parse_detail_textures("missing.txt", 2, 1.0, &mut textures, &mut mock, &mut rng);
        assert!(out.generated_list);
        assert!(!out.file_loaded);
        assert!(mock.opened.is_empty());
    }

    #[test]
    fn parse_tex_filters_full_cycle() {
        let mut registry = TexFilterRegistry::new();
        let mut mock = Mock::default();
        mock.files.insert(
            "texfilters.txt".to_string(),
            concat!(
                "conc blur 1.5 0.1 modulate 1\n",
                "METAL edge 2 0 GL_ADD 0\n",
                "conc blur2 1 0 replace 0\n",
                "water weirdfilter 0 0 decal 0\n",
                "glass emboss 3 -0.5 unknownblend 2\n",
            )
            .to_string(),
        );
        let out = r_parse_tex_filters("texfilters.txt", &mut registry, &mut mock);
        assert!(out.file_loaded);
        assert_eq!(out.added, 3);
        assert_eq!(out.total, 3);

        let conc = registry.find("CONC").unwrap();
        assert_eq!(conc.filter, BLUR_FILTER);
        assert_eq!(conc.factor, 1.5);
        assert_eq!(conc.bias, 0.1);
        assert_eq!(conc.blend_func, GL_MODULATE);
        assert_eq!(conc.flags, 1);

        let metal = r_find_tex_filter(&registry, "metal").unwrap();
        assert_eq!(metal.filter, EDGE_FILTER);
        assert_eq!(metal.blend_func, GL_ADD);

        let glass = registry.find("glass").unwrap();
        assert_eq!(glass.filter, EMBOSS_FILTER);
        assert_eq!(glass.blend_func, 0); // unknown blend -> memset 0
        assert_eq!(glass.flags, 2);

        assert!(out.warnings.iter().any(|w| w.contains("has specified multiple filters")));
        assert!(out.warnings.iter().any(|w| w.contains("has factor 0")));
        // баг C с перепутанными аргументами воспроизведён буквально:
        // "unknown blendFunc 'glass' specified for texture 'unknownblend'"
        assert!(out
            .warnings
            .iter()
            .any(|w| w == "unknown blendFunc 'glass' specified for texture 'unknownblend'\n"));
        assert!(mock.msgs.iter().any(|(l, m)| *l == MsgLevel::Info && m == "3 texture filters parsed\n"));
    }

    #[test]
    fn parse_tex_filters_missing_file() {
        let mut registry = TexFilterRegistry::new();
        registry.filters.push(Dfilter { texname: "x".to_string(), filter: ImgFilter::default() });
        let mut mock = Mock::default();
        let out = r_parse_tex_filters("nope.txt", &mut registry, &mut mock);
        assert!(!out.file_loaded);
        assert_eq!(out.total, 1);
    }

    #[test]
    fn clear_static_entities_dedicated_and_normal() {
        let world = WorldMirror {
            leaves: vec![
                LeafMirror { efrags_present: true },
                LeafMirror { efrags_present: true },
                LeafMirror { efrags_present: true },
            ],
            numleafs: 2,
            ..WorldMirror::default()
        };

        let mut w = world.clone();
        let mut statics = 5usize;
        let mut mock = Mock { dedicated: true, ..Mock::default() };
        r_clear_static_entities(&mut w, &mut statics, &mut mock);
        assert_eq!(statics, 5);
        assert!(w.leaves.iter().all(|l| l.efrags_present));
        assert!(mock.calls.is_empty());

        let mut w = world;
        let mut mock = Mock::default();
        r_clear_static_entities(&mut w, &mut statics, &mut mock);
        assert_eq!(statics, 0);
        assert!(w.leaves[0].efrags_present); // dummy-leaf не трогается
        assert!(!w.leaves[1].efrags_present && !w.leaves[2].efrags_present);
        assert_eq!(mock.calls, vec!["clear_efrags".to_string()]);
    }

    #[test]
    fn new_map_sky_detail_and_call_order() {
        let mut world = WorldMirror {
            name: "maps/crossfire.bsp".to_string(),
            textures: vec![
                tex("conc1", 128, 128),
                tex("sky", 256, 128),
                tex("SKYupper", 256, 128), // Q_strncmp чувствителен к регистру — не sky
                tex("skybig", 512, 256),   // не тот размер
                None,
            ],
            leaves: vec![
                LeafMirror { efrags_present: true },
                LeafMirror { efrags_present: true },
            ],
            numleafs: 1,
        };
        // texture_chain_present у всех true (см. tex()), r_new_map их сбросит
        let mut renderer = RendererMirror { sky_texturenum: 99, viewleaf_present: true, oldviewleaf_present: true };
        let mut mock = Mock { load_texture_value: 3, ..Mock::default() };
        mock.files.insert(
            "maps/crossfire_detail.txt".to_string(),
            "conc1 detail/dt_conc 4 4\n".to_string(),
        );
        let mut rng = |lo: i32, _hi: i32| lo;
        let out = r_new_map(&mut world, &mut renderer, "desert", 1, 1.0, &mut mock, &mut rng);

        assert_eq!(out.detail_file.as_deref(), Some("maps/crossfire_detail.txt"));
        assert_eq!(out.sky_texturenum, 1);
        assert_eq!(renderer.sky_texturenum, 1);
        assert!(!renderer.viewleaf_present && !renderer.oldviewleaf_present);
        assert!(!world.leaves[1].efrags_present);
        assert!(world.leaves[0].efrags_present);
        assert!(world.textures.iter().flatten().all(|t| !t.texture_chain_present));
        assert_eq!(world.textures[0].as_ref().unwrap().dt_texturenum, 3);
        assert_eq!(
            mock.calls,
            vec![
                "clear_decals".to_string(),
                "setup_sky".to_string(),
                "build_lightmaps".to_string(),
                "generate_vbo".to_string(),
            ]
        );
        assert_eq!(mock.sky_names, vec!["desert".to_string()]);

        // r_detailtextures == 0: detail-файл не запрашивается
        let mut world2 = WorldMirror { name: "maps/x.bsp".to_string(), ..WorldMirror::default() };
        let mut renderer2 = RendererMirror::new();
        let mut mock2 = Mock::default();
        let out2 = r_new_map(&mut world2, &mut renderer2, "desert", 0, 1.0, &mut mock2, &mut rng);
        assert_eq!(out2.detail_file, None);
    }

    #[test]
    fn tokenizer_and_number_helpers() {
        let mut p = ComParseFile::new("a // comment\n{b} \"q x\\\"y\" tail");
        assert_eq!(p.next_token().as_deref(), Some("a"));
        assert_eq!(p.next_token().as_deref(), Some("{"));
        assert_eq!(p.next_token().as_deref(), Some("b"));
        assert_eq!(p.next_token().as_deref(), Some("}"));
        assert_eq!(p.next_token().as_deref(), Some("q x\"y"));
        assert_eq!(p.next_token().as_deref(), Some("tail"));
        assert_eq!(p.next_token(), None);
        assert_eq!(p.token_or_empty(), "");

        assert_eq!(q_atof("12abc"), 12.0);
        assert_eq!(q_atof(" -1.5e2x"), -150.0);
        assert_eq!(q_atof(".5"), 0.5);
        assert_eq!(q_atof("junk"), 0.0);
        assert_eq!(q_atof(""), 0.0);
        assert_eq!(q_atoi("42x"), 42);
        assert_eq!(q_atoi("-7"), -7);
        assert_eq!(q_atoi("x"), 0);
    }

    #[test]
    fn strip_extension_cases() {
        assert_eq!(fs_strip_extension("maps/x.bsp"), "maps/x");
        assert_eq!(fs_strip_extension("maps/x"), "maps/x");
        assert_eq!(fs_strip_extension("a.b/c"), "a.b/c");
        assert_eq!(fs_strip_extension(".bsp"), ".bsp");
        assert_eq!(fs_strip_extension("x."), "x");
        assert_eq!(fs_strip_extension(""), "");
        assert_eq!(fs_strip_extension("maps.d/x.bsp"), "maps.d/x");
    }

    #[test]
    fn trait_defaults_are_neutral_and_owned_logic_runs() {
        // Пустой (нейтральный) бэкенд: все дефолты без паник и с нейтральными возвратами.
        let mut b = TodoRmiscBackend;
        assert!(!b.is_dedicated());
        assert!(!b.fs_file_exists("x.txt"));
        assert_eq!(b.fs_load_file("x.txt"), None);
        assert_eq!(b.fs_open_write("x.txt"), None);
        assert!(!b.fs_write(1, "x"));
        b.fs_close(1);
        assert_eq!(b.fs_load_image_size("x.png"), None);
        assert_eq!(b.gl_load_texture("x.tga", TF_FORCE_COLOR), 0);
        b.gl_set_texture_type(1, TEX_DETAIL);
        b.gl_set_texture_scales(1, 1.0, 2.0);
        b.msg_dev(MsgLevel::Warn, "w\n");
        b.clear_efrags();
        b.clear_decals();
        b.setup_sky("desert");
        b.build_lightmaps();
        b.generate_vbo();

        // Собственная логика поверх нейтрального бэкенда: sky-детект и сбросы работают.
        let mut world = WorldMirror {
            name: "maps/m.bsp".to_string(),
            textures: vec![tex("sky1", 256, 128)],
            leaves: vec![LeafMirror::default(), LeafMirror { efrags_present: true }],
            numleafs: 1,
        };
        let mut renderer = RendererMirror::new();
        let mut rng = |lo: i32, _hi: i32| lo;
        let out = r_new_map(&mut world, &mut renderer, "desert", 1, 1.0, &mut TodoRmiscBackend, &mut rng);
        assert_eq!(out.sky_texturenum, 0);
        let mut statics = 3usize;
        r_clear_static_entities(&mut world, &mut statics, &mut TodoRmiscBackend);
        assert_eq!(statics, 0);
        assert!(!world.leaves[1].efrags_present);
    }

    fn png_bytes(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
        v.extend_from_slice(&13u32.to_be_bytes());
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0]);
        v
    }

    #[test]
    fn real_backend_fs_roundtrip_and_registry() {
        let root = std::env::temp_dir().join(format!("w3b017-real-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut b = RealRmiscBackend::new(root.clone());
        assert!(!b.is_dedicated());
        assert_eq!(b.root(), root.as_path());

        let h = b.fs_open_write("maps/x_detail.txt").expect("open write");
        assert!(b.fs_write(h, "conc detail/dt_conc 1 2\n"));
        assert!(!b.fs_write(h + 999, "nope")); // чужой handle
        b.fs_close(h);
        assert!(b.fs_file_exists("maps/x_detail.txt"));
        assert_eq!(b.fs_load_file("maps/x_detail.txt").as_deref(), Some("conc detail/dt_conc 1 2\n"));
        assert_eq!(b.fs_load_file("absent.txt"), None);

        std::fs::write(root.join("pic.png"), png_bytes(300, 200)).unwrap();
        assert_eq!(b.fs_load_image_size("pic.png"), Some((300, 200)));
        assert_eq!(b.fs_load_image_size("absent.png"), None);

        // GL-путь пропуска: нет файла/декода — 0 без единого GL-вызова.
        assert_eq!(b.gl_load_texture("missing.tga", TF_FORCE_COLOR), 0);
        assert_eq!(b.gl_load_texture("pic.png", TF_FORCE_COLOR), 0); // не TGA
        // Реестр type/scales (поля gltexture_t в C).
        b.gl_set_texture_type(7, TEX_DETAIL);
        assert_eq!(b.texture_type(7), Some(TEX_DETAIL));
        assert_eq!(b.texture_type(8), None);
        b.gl_set_texture_scales(42, 2.5, 3.5);
        assert_eq!(b.texture_scales(42), Some((2.5, 3.5)));

        let mut dedicated = RealRmiscBackend::new(root.clone()).with_dedicated(true);
        assert!(dedicated.is_dedicated());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn image_size_headers_and_tga_decoder() {
        assert_eq!(parse_image_size(&png_bytes(300, 200)), Some((300, 200)));
        assert_eq!(parse_image_size(&png_bytes(0, 5)), Some((0, 5)));

        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&17u16.to_le_bytes());
        gif.extend_from_slice(&9u16.to_le_bytes());
        assert_eq!(parse_image_size(&gif), Some((17, 9)));

        let mut bmp = vec![0u8; 26];
        bmp[0] = b'B';
        bmp[1] = b'M';
        bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
        bmp[18..22].copy_from_slice(&64i32.to_le_bytes());
        bmp[22..26].copy_from_slice(&(-32i32).to_le_bytes());
        assert_eq!(parse_image_size(&bmp), Some((64, 32)));

        // JPEG: APP0-сегмент, затем SOF0 (precision 8, h=48, w=80)
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        jpg.extend_from_slice(&[0u8; 14]);
        jpg.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 8]);
        jpg.extend_from_slice(&48u16.to_be_bytes());
        jpg.extend_from_slice(&80u16.to_be_bytes());
        assert_eq!(parse_image_size(&jpg), Some((80, 48)));
        assert_eq!(parse_image_size(&[0xFF, 0xD8, 0xFF, 0xDA]), None); // SOS без SOF
        assert_eq!(parse_image_size(b"junk"), None);

        fn tga_header(img_type: u8, w: u16, h: u16, depth: u8, descriptor: u8) -> Vec<u8> {
            let mut v = vec![0u8; 18];
            v[2] = img_type;
            v[12..14].copy_from_slice(&w.to_le_bytes());
            v[14..16].copy_from_slice(&h.to_le_bytes());
            v[16] = depth;
            v[17] = descriptor;
            v
        }
        // Размер из заголовка TGA
        assert_eq!(parse_image_size(&tga_header(2, 5, 7, 24, 0)), Some((5, 7)));
        assert_eq!(parse_image_size(&tga_header(99, 5, 7, 24, 0)), None);

        // Raw 2x2 24bpp, bottom-origin (descriptor=0): хранится с нижней строки, BGR.
        let mut raw = tga_header(2, 2, 2, 24, 0);
        raw.extend_from_slice(&[10, 20, 30, 40, 50, 60]); // нижний ряд (BGR)
        raw.extend_from_slice(&[70, 80, 90, 100, 110, 120]); // верхний ряд
        let (w, h, rgba) = decode_tga(&raw).expect("decode raw");
        assert_eq!((w, h), (2, 2));
        assert_eq!(
            rgba,
            vec![
                90, 80, 70, 255, 120, 110, 100, 255, // верхний ряд первым
                30, 20, 10, 255, 60, 50, 40, 255,
            ]
        );

        // RLE 3x1 32bpp, top-origin: run-пакет из 3 пикселей BGRA(1,2,3,4)
        let mut rle = tga_header(10, 3, 1, 32, 0x20);
        rle.extend_from_slice(&[0x82, 1, 2, 3, 4]);
        let (w, h, rgba) = decode_tga(&rle).expect("decode rle");
        assert_eq!((w, h), (3, 1));
        assert_eq!(rgba, vec![3, 2, 1, 4, 3, 2, 1, 4, 3, 2, 1, 4]);

        // Битые/неподдерживаемые: усечённый raw, colormapped тип, 16bpp
        let mut short = tga_header(2, 4, 4, 24, 0);
        short.extend_from_slice(&[1, 2, 3]);
        assert_eq!(decode_tga(&short), None);
        assert_eq!(decode_tga(&tga_header(1, 1, 1, 8, 0)), None);
        assert_eq!(decode_tga(&tga_header(2, 1, 1, 16, 0)), None);
        assert_eq!(decode_tga(b"tiny"), None);
    }
}
