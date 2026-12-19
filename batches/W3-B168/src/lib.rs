//! Порт `mainui/font/BaseFontBackend.{h,cpp}` — общий код бэкенда шрифтов.
//!
//! C++-иерархия: абстрактный `CBaseFont` (чисто виртуальные `Create`,
//! `GetCharRGBA`, `GetCharABCWidths`, `HasChar`) + дефолтные реализации
//! `UploadGlyphsForRanges` (атлас глифов в BMP-страницу), `DrawCharacter`,
//! `DebugDraw`, деструктор (`PIC_Free`), `GetTextureName`, `IsEqualTo` и
//! protected post-обработка буфера глифа (`ApplyBlur/Outline/Scanline/Strikeout`).
//!
//! Соответствие в Rust:
//! - [`FontBackend`] — трейт вместо `CBaseFont`: обязательные методы =
//!   чисто виртуальные сабклассов (FreeType/Stb/BMP/WinAPI — отдельные батчи),
//!   дефолтные методы = дефолтная логика базового класса.
//! - [`BaseFontCore`] — защищённые/приватные поля `CBaseFont` + RB-tree глифов
//!   (`BTreeMap<ch, Glyph>`, inorder-обход = сортировка по `ch`, как в C++).
//!   Сабкласс встраивает `core: BaseFontCore` и отдаёт доступ через
//!   `core()/core_mut()`; \`apply_*\` лежат на ядре — аналог protected-методов.
//! - [`FontEngine`] (**dedup**) — локальный трейт движковых зависимостей
//!   (`EngFuncs::PIC_*`, `Con_DPrintf`, `UI_DrawRectangleExt`).
//! - [`BmpAtlas`] (**dedup**) — минимальная локальная копия `CBMP` из
//!   `BMPUtils.h` (только то, что нужно `UploadGlyphsForRanges`).
//! - [`Point`]/[`Size`]/[`WRect`]/[`HImage`] (**dedup**) — минимальные копии
//!   `Coord.h` / `Primitive.h`, `wrect_t` (`common/wrect.h`), `HIMAGE`
//!   (`engine/menu_int.h`, `int`).

use std::collections::BTreeMap;

// ---------------------------------------------------------------------------
// dedup: базовые типы (Coord.h / Primitive.h / wrect.h / menu_int.h)
// ---------------------------------------------------------------------------

/// dedup wave2D: `Point`/`Size` — канон `xtypes` (Primitive.h/Coord.h).
/// Локальные определения и `impl new` удалены (канон тождествен по полям/`new`,
/// `const fn` — суперсет; канон добавляет `Hash` — суперсет).
/// Публичные имена сохранены re-export'ом.
pub use xtypes::{Point, Size};

/// `wrect_t` (`common/wrect.h`): поля в том же порядке, что в C.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WRect {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

/// `typedef int HIMAGE` (`engine/menu_int.h`). 0 — «нет текстуры»
/// (значение по умолчанию у `glyph_t.texture` в C++).
pub type HImage = i32;

// ---------------------------------------------------------------------------
// dedup: флаги шрифта (font/FontRenderer.h, enum EFontFlags)
// ---------------------------------------------------------------------------

pub const FONT_NONE: i32 = 0;
pub const FONT_ITALIC: i32 = 1 << 0;
pub const FONT_UNDERLINE: i32 = 1 << 1;
pub const FONT_STRIKEOUT: i32 = 1 << 2;

// ---------------------------------------------------------------------------
// dedup: флаги выравнивания прямоугольника (Primitive.h, ETextAlignment;
// BIT(n) = 1U << n) и дефолт UI_DrawRectangleExt.
// ---------------------------------------------------------------------------

pub const QM_TOP: i32 = 1 << 0;
pub const QM_BOTTOM: i32 = 1 << 1;
pub const QM_LEFT: i32 = 1 << 2;
pub const QM_RIGHT: i32 = 1 << 3;
/// Дефолтный `flag` у `UI_DrawRectangleExt` (`BaseMenu.h`).
pub const QM_DEFAULT: i32 = QM_TOP | QM_BOTTOM | QM_LEFT | QM_RIGHT;

/// `PackRGBA` (`Utils.h`): `((a)<<24|(r)<<16|(g)<<8|(b))`, без маскировки
/// компонент (как в C: значения >255 «залезают» в соседний байт).
pub fn pack_rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}

/// `UnpackRGBA` (`Utils.h`): возвращает `(r, g, b, alpha)`.
pub fn unpack_rgba(color: u32) -> (i32, i32, i32, i32) {
    let a = ((color & 0xFF00_0000) >> 24) as i32;
    let r = ((color & 0x00FF_0000) >> 16) as i32;
    let g = ((color & 0x0000_FF00) >> 8) as i32;
    let b = (color & 0xFF) as i32;
    (r, g, b, a)
}

/// `#ifdef SCALE_FONTS` в C++ определён только для мобильных платформ
/// (`__ANDROID__`/`TARGET_OS_IPHONE`/`__SAILFISH__`/`MAINUI_FONT_SCALE`,
/// `BaseFontBackend.h:24`). Десктопная сборка его не определяет, поэтому
/// здесь `false`; ветки масштабирования сохранены под этим флагом.
pub const SCALE_FONTS: bool = false;

/// `#define MAX_PAGE_SIZE 256` (`BaseFontBackend.cpp:74`) — стартовая
/// страница атласа глифов.
pub const MAX_PAGE_SIZE: u32 = 256;

// ---------------------------------------------------------------------------
// dedup: движковый трейт (EngFuncs PIC_* + Con_DPrintf + UI_DrawRectangleExt)
// ---------------------------------------------------------------------------

/// Зависимости от движка, которые нужны базовому бэкенду шрифта. Реальная
/// привязка к `ui_enginefuncs_t` — задача интегратора (см. SUMMARY.md).
pub trait FontEngine {
    /// `EngFuncs::PIC_Load(name, raw, size, flags)` — регистрация BMP-атласа.
    fn pic_load(&mut self, name: &str, raw_image: &[u8], flags: i32) -> HImage;
    /// `EngFuncs::PIC_Load(name)` (перегрузка без данных, `flags = 0`).
    fn pic_load_named(&mut self, name: &str) -> HImage;
    /// `EngFuncs::PIC_Free(name)`.
    fn pic_free(&mut self, name: &str);
    /// `EngFuncs::PIC_Width(h)`.
    fn pic_width(&mut self, h: HImage) -> i32;
    /// `EngFuncs::PIC_Height(h)`.
    fn pic_height(&mut self, h: HImage) -> i32;
    /// `EngFuncs::PIC_Set(h, r, g, b, a)` (в C++ `a = 255` по умолчанию).
    fn pic_set(&mut self, h: HImage, r: i32, g: i32, b: i32, a: i32);
    /// `EngFuncs::PIC_DrawTrans(pt, sz, prc)`; `rect = None` — перегрузка
    /// без `wrect_t*` (`prc = NULL`).
    fn pic_draw_trans(&mut self, pt: Point, sz: Size, rect: Option<WRect>);
    /// `EngFuncs::PIC_DrawAdditive(pt, sz, prc)`.
    fn pic_draw_additive(&mut self, pt: Point, sz: Size, rect: WRect);
    /// `Con_DPrintf(fmt, ...)` — здесь строка уже отформатирована.
    fn con_dprintf(&mut self, msg: &str);
    /// `UI_DrawRectangleExt(pt, sz, color, outlineWidth, flag)`.
    fn draw_rectangle_ext(&mut self, pt: Point, sz: Size, color: u32, outline_width: i32, flag: i32);
}

// ---------------------------------------------------------------------------
// dedup: CBMP (BMPUtils.h) — только конструктор/Increase/доступ к данным
// ---------------------------------------------------------------------------

/// Размер `bmp_t` при `#pragma pack(1)` (`BMPUtils.h:26-43`): 2+4*4+4+4+2+2+4*7 = 54.
/// Плюс палитра (`cbPalBytes = 0` для 32-бит), поэтому `bitmapDataOffset = 54`.
pub const BMP_HEADER_SIZE: usize = 54;
const BI_SIZE: u32 = 40; // размер BITMAPINFOHEADER

fn write_bmp_header(data: &mut [u8], width: u32, height: i32) {
    let aligned_w = (width + 3) & !3;
    let data_size = aligned_w.wrapping_mul(height.max(0) as u32).wrapping_mul(4);
    let file_size = BMP_HEADER_SIZE as u32 + data_size;
    fn put_u32(data: &mut [u8], off: usize, v: u32) {
        data[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    fn put_u16(data: &mut [u8], off: usize, v: u16) {
        data[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }
    data[0] = b'B';
    data[1] = b'M';
    put_u32(data, 2, file_size);
    put_u32(data, 6, 0); // reserved0
    put_u32(data, 10, BMP_HEADER_SIZE as u32); // bitmapDataOffset
    put_u32(data, 14, BI_SIZE);
    put_u32(data, 18, aligned_w);
    put_u32(data, 22, height as u32);
    put_u16(data, 26, 1); // planes
    put_u16(data, 28, 32); // bitsPerPixel (pixel_size=4)
    put_u32(data, 32, 0); // compression
    put_u32(data, 36, data_size);
    put_u32(data, 40, 0); // hRes
    put_u32(data, 44, 0); // vRes
    put_u32(data, 48, 0); // colors (pixel_size != 1)
    put_u32(data, 52, 0); // importantColors
}

/// Минимальная копия `CBMP`: буфер (заголовок + RGBA-пиксели), рост через
/// [`BmpAtlas::increase`]. Отличие от C++: новый буфер полностью нулевой —
/// в оригинале `Increase` зануляет только первые 4 байта после заголовка
/// (`memset(..., sizeof(bhdr.bitmapDataSize))`, баг), остальное — неинициализировано.
#[derive(Clone, Debug)]
pub struct BmpAtlas {
    data: Vec<u8>,
}

impl BmpAtlas {
    pub fn new(w: u32, h: i32) -> Self {
        let aligned_w = (w + 3) & !3;
        let file_size = BMP_HEADER_SIZE + (aligned_w as usize) * (h.max(0) as usize) * 4;
        let mut data = vec![0u8; file_size];
        write_bmp_header(&mut data, w, h);
        Self { data }
    }

    /// `CBMP::Increase(w, h)`: новый буфер, старые строки копируются со
    /// сдвигом `(new_h - old_h)` (текстура «прибита» к верхнему краю).
    pub fn increase(&mut self, w: u32, h: i32) {
        let (old_w, old_h) = (self.width(), self.height());
        let aligned_w = (w + 3) & !3;
        // assert(bhdr.width >= hdr->width); assert(bhdr.height >= hdr->height);
        assert!(aligned_w >= old_w && h >= old_h);
        let old_data = std::mem::take(&mut self.data);
        let file_size = BMP_HEADER_SIZE + (aligned_w as usize) * (h.max(0) as usize) * 4;
        let mut data = vec![0u8; file_size];
        write_bmp_header(&mut data, w, h);
        let row_bytes = (old_w as usize) * 4;
        for y in 0..old_h {
            let src = BMP_HEADER_SIZE + (y as usize) * row_bytes;
            let dst_y = (y + (h - old_h)) as usize;
            let dst = BMP_HEADER_SIZE + dst_y * (aligned_w as usize) * 4;
            if src + row_bytes <= old_data.len() && dst + row_bytes <= data.len() {
                let row: Vec<u8> = old_data[src..src + row_bytes].to_vec();
                data[dst..dst + row_bytes].copy_from_slice(&row);
            }
        }
        self.data = data;
    }

    /// `hdr->width` (`uint`, уже выровнена в конструкторе).
    pub fn width(&self) -> u32 {
        u32::from_le_bytes(self.data[18..22].try_into().unwrap())
    }

    /// `hdr->height` (`int`).
    pub fn height(&self) -> i32 {
        i32::from_le_bytes(self.data[22..26].try_into().unwrap())
    }

    /// `hdr->fileSize`.
    pub fn file_size(&self) -> u32 {
        u32::from_le_bytes(self.data[2..6].try_into().unwrap())
    }

    /// `GetBitmap()` — весь буфер (заголовок + данные).
    pub fn bitmap(&self) -> &[u8] {
        &self.data
    }

    /// `GetTextureData()`.
    pub fn texture_data(&self) -> &[u8] {
        &self.data[BMP_HEADER_SIZE..]
    }

    /// `GetTextureData()` для записи.
    pub fn texture_data_mut(&mut self) -> &mut [u8] {
        &mut self.data[BMP_HEADER_SIZE..]
    }
}

// ---------------------------------------------------------------------------
// charRange_t (BaseFontBackend.h:28-34)
// ---------------------------------------------------------------------------

/// `charRange_t`: либо непрерывный диапазон `[ch_min, ch_max)`, либо явная
/// последовательность кодов (`sequence` + `size` в C заменены срезом).
#[derive(Clone, Copy, Debug)]
pub struct CharRange<'a> {
    pub ch_min: i32,
    pub ch_max: i32,
    pub sequence: Option<&'a [i32]>,
}

impl<'a> CharRange<'a> {
    /// Диапазон без последовательности (`sequence = NULL` в C).
    pub const fn new_range(ch_min: i32, ch_max: i32) -> Self {
        Self { ch_min, ch_max, sequence: None }
    }

    /// Явная последовательность кодов (`sequence != NULL` в C);
    /// `ch_min/ch_max` не используются.
    pub const fn from_sequence(sequence: &'a [i32]) -> Self {
        Self { ch_min: 0, ch_max: 0, sequence: Some(sequence) }
    }

    /// `size` из C++: `sequence ? size : chMax - chMin`.
    pub fn size(&self) -> i32 {
        match self.sequence {
            Some(seq) => seq.len() as i32,
            None => self.ch_max - self.ch_min,
        }
    }

    /// Код символа по индексу внутри диапазона.
    pub fn char_at(&self, i: i32) -> i32 {
        match self.sequence {
            Some(seq) => seq[i as usize],
            None => self.ch_min + i,
        }
    }
}

// ---------------------------------------------------------------------------
// glyph_t (BaseFontBackend.h:101-113, приватная вложенная структура CBaseFont)
// ---------------------------------------------------------------------------

/// Глиф атласа: код, текстура-владелец страницы и прямоугольник в ней.
/// Порядок/равенство — только по `ch` (как `operator<` в C++).
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub ch: i32,
    pub texture: HImage,
    pub rect: WRect,
}

impl Glyph {
    pub const fn new(ch: i32) -> Self {
        Self { ch, texture: 0, rect: WRect { left: 0, right: 0, top: 0, bottom: 0 } }
    }
}

impl PartialEq for Glyph {
    fn eq(&self, other: &Self) -> bool {
        self.ch == other.ch
    }
}
impl Eq for Glyph {}
impl PartialOrd for Glyph {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Glyph {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.ch.cmp(&other.ch)
    }
}

// ---------------------------------------------------------------------------
// BaseFontCore — поля CBaseFont (BaseFontBackend.h:81-115)
// ---------------------------------------------------------------------------

/// Состояние базового шрифта. Поля публичны (в C — protected, доступны
/// сабклассам); инвариант: `name` — не длиннее 31 байта (как `m_szName[32]`),
/// его гарантирует [`BaseFontCore::set_name`] / [`BaseFontCore::set_create_params`].
///
/// Отличие от C++: конструктор зануляет все поля. В оригинале
/// `m_iScanlineOffset`, `m_fScanlineScale`, `m_iOutlineSize` и `m_bAdditive`
/// в списке инициализации отсутствуют (неинициализированы до `Create()`) —
/// в Rust это детерминированные нули.
#[derive(Clone, Debug)]
pub struct BaseFontCore {
    /// `m_szName[32]` — имя шрифта (обрезается до 31 байта).
    pub name: String,
    /// `m_iTall`.
    pub tall: i32,
    /// `m_iWeight`.
    pub weight: i32,
    /// `m_iFlags` (FONT_*).
    pub flags: i32,
    /// `m_iHeight` — сырая высота; [`BaseFontCore::get_height`] прибавляет
    /// `blur + outline_size`.
    pub font_height: i32,
    /// `m_iMaxCharWidth`.
    pub max_char_width: i32,
    /// `m_iAscent`.
    pub ascent: i32,
    /// `m_bAdditive`.
    pub additive: bool,
    /// `m_iBlur`.
    pub blur: i32,
    /// `m_fBrighten`.
    pub brighten: f32,
    /// `m_iScanlineOffset`.
    pub scanline_offset: i32,
    /// `m_fScanlineScale`.
    pub scanline_scale: f32,
    /// `m_iOutlineSize`.
    pub outline_size: i32,
    /// `m_iEllipsisWide` — заполняется в `UploadGlyphsForRanges`.
    pub ellipsis_wide: i32,
    /// `m_glyphs: CUtlRBTree<glyph_t, int>` — дерево по `ch`;
    /// inorder-обход (`FirstInorder..LastInorder`) = возрастание `ch`.
    glyphs: BTreeMap<i32, Glyph>,
}

impl Default for BaseFontCore {
    fn default() -> Self {
        Self::new()
    }
}

impl BaseFontCore {
    pub fn new() -> Self {
        Self {
            name: String::new(),
            tall: 0,
            weight: 0,
            flags: 0,
            font_height: 0,
            max_char_width: 0,
            ascent: 0,
            additive: false,
            blur: 0,
            brighten: 0.0,
            scanline_offset: 0,
            scanline_scale: 0.0,
            outline_size: 0,
            ellipsis_wide: 0,
            glyphs: BTreeMap::new(),
        }
    }

    // --- inline-геттеры из BaseFontBackend.h:55-62,73 ---

    /// `GetEfxOffset() = m_iBlur + m_iOutlineSize`.
    pub fn get_efx_offset(&self) -> i32 {
        self.blur + self.outline_size
    }

    /// `GetHeight() = m_iHeight + GetEfxOffset()`.
    pub fn get_height(&self) -> i32 {
        self.font_height + self.get_efx_offset()
    }

    /// `GetTall()`.
    pub fn get_tall(&self) -> i32 {
        self.tall
    }

    /// `GetName()`.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `GetAscent()`.
    pub fn get_ascent(&self) -> i32 {
        self.ascent
    }

    /// `GetMaxCharWidth()`.
    pub fn get_max_char_width(&self) -> i32 {
        self.max_char_width
    }

    /// `GetFlags()`.
    pub fn get_flags(&self) -> i32 {
        self.flags
    }

    /// `GetWeight()`.
    pub fn get_weight(&self) -> i32 {
        self.weight
    }

    /// `GetEllipsisWide()`.
    pub fn get_ellipsis_wide(&self) -> i32 {
        self.ellipsis_wide
    }

    // --- имя / параметры Create ---

    /// `Q_strncpy(m_szName, name, sizeof(m_szName))` у сабклассов: имя
    /// обрезается до 31 байта (граница символа не рвётся).
    pub fn set_name(&mut self, name: &str) {
        let mut end = name.len().min(31);
        while end > 0 && !name.is_char_boundary(end) {
            end -= 1;
        }
        self.name.clear();
        self.name.push_str(&name[..end]);
    }

    /// Присваивание полей из параметров `Create(...)` — общий кусок всех
    /// сабклассов (имя + атрибуты). `font_height/max_char_width/ascent`
    /// сабкласс выставляет сам по результатам замера бэкенда.
    #[allow(clippy::too_many_arguments)]
    pub fn set_create_params(
        &mut self,
        name: &str,
        tall: i32,
        weight: i32,
        blur: i32,
        brighten: f32,
        outline_size: i32,
        scanline_offset: i32,
        scanline_scale: f32,
        flags: i32,
    ) {
        self.set_name(name);
        self.tall = tall;
        self.weight = weight;
        self.blur = blur;
        self.brighten = brighten;
        self.outline_size = outline_size;
        self.scanline_offset = scanline_offset;
        self.scanline_scale = scanline_scale;
        self.flags = flags;
    }

    /// `IsEqualTo(name, tall, weight, blur, flags)` — имя сравнивается
    /// `stricmp` (ASCII-регистронезависимо).
    pub fn is_equal_to(&self, name: &str, tall: i32, weight: i32, blur: i32, flags: i32) -> bool {
        if !self.name.eq_ignore_ascii_case(name) {
            return false;
        }
        if self.tall != tall {
            return false;
        }
        if self.weight != weight {
            return false;
        }
        if self.blur != blur {
            return false;
        }
        if self.flags != flags {
            return false;
        }
        true
    }

    // --- GetTextureName (BaseFontBackend.cpp:38-72) ---

    /// Полное (без обрезки) имя текстуры: `"{name}_{tall}_{weight}[_{attribs}]_font.bmp"`,
    /// где `attribs` собирается из флагов/эффектов: `i` (italic), `u` (underline),
    /// `g{blur}{brighten:.2}`, `o{outline}`, `s{offset}{scale:.2}`.
    pub fn texture_name_full(&self) -> String {
        let mut attribs = String::new();
        if self.flags & FONT_ITALIC != 0 {
            attribs.push('i');
        }
        if self.flags & FONT_UNDERLINE != 0 {
            attribs.push('u');
        }
        if self.blur != 0 {
            attribs.push_str(&format!("g{}{:.2}", self.blur, self.brighten));
        }
        if self.outline_size != 0 {
            attribs.push_str(&format!("o{}", self.outline_size));
        }
        if self.scanline_offset != 0 {
            attribs.push_str(&format!("s{}{:.2}", self.scanline_offset, self.scanline_scale));
        }
        if attribs.is_empty() {
            format!("{}_{}_{}_font.bmp", self.name, self.tall, self.weight)
        } else {
            format!("{}_{}_{}_{}_font.bmp", self.name, self.tall, self.weight, attribs)
        }
    }

    /// `GetTextureName(dst, len)` дословно: `snprintf(dst, len - 1, ...)`
    /// пишет не больше `len - 2` символов (+NUL), затем `dst[len - 1] = 0`.
    /// Пишет байты в `dst` (может разрезать UTF-8 на границе — как C).
    pub fn get_texture_name(&self, dst: &mut [u8]) {
        if dst.len() < 2 {
            if !dst.is_empty() {
                dst[0] = 0;
            }
            return;
        }
        let full = self.texture_name_full();
        let max_chars = dst.len() - 2;
        let n = full.len().min(max_chars);
        dst[..n].copy_from_slice(&full.as_bytes()[..n]);
        dst[n] = 0;
        dst[dst.len() - 1] = 0;
    }

    /// Удобная обёртка: имя текстуры, обрезанное как в буфер длиной `len`
    /// (в C++ повсеместно `char name[256]`).
    pub fn texture_name_capped(&self, len: usize) -> String {
        let mut buf = vec![0u8; len];
        self.get_texture_name(&mut buf);
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).into_owned()
    }

    /// Тело деструктора `~CBaseFont` (`BaseFontBackend.cpp:226-231`):
    /// `EngFuncs::PIC_Free(texture_name)`. Своего `Drop` у ядра нет —
    /// движок ядру недоступен, вызывающий обязан вызвать это явно.
    pub fn free_texture(&self, engine: &mut dyn FontEngine) {
        let name = self.texture_name_capped(256);
        engine.pic_free(&name);
    }

    // --- глифы (m_glyphs) ---

    /// `m_glyphs.Find(glyph_t(ch))`.
    pub fn glyph(&self, ch: i32) -> Option<&Glyph> {
        self.glyphs.get(&ch)
    }

    /// `m_glyphs.Insert(glyph)` (ключ — `glyph.ch`; повторная вставка
    /// заменяет запись, в C++ RB-tree дубли по ключу ведут себя иначе —
    /// диапазоны глифов на практике не пересекаются).
    pub fn insert_glyph(&mut self, glyph: Glyph) {
        self.glyphs.insert(glyph.ch, glyph);
    }

    /// Число глифов в дереве.
    pub fn glyph_count(&self) -> usize {
        self.glyphs.len()
    }

    /// Inorder-обход (`FirstInorder..LastInorder`): глифы по возрастанию `ch`.
    pub fn glyphs_inorder(&self) -> impl Iterator<Item = &Glyph> {
        self.glyphs.values()
    }

    // --- protected post-обработка буфера глифа ---

    /// `ApplyBlur(sz, rgba)` (`BaseFontBackend.cpp:304-339`): гауссово
    /// размытие только по альфе, распределение `(2*blur+1)` по f32.
    /// `rgba` обрабатывается попиксельно в пределах `w*h*4` байт; более
    /// короткий срез обрезается до доступной длины (в C — UB).
    pub fn apply_blur(&self, rgba_sz: Size, rgba: &mut [u8]) {
        if self.blur <= 0 {
            return;
        }
        let size = (rgba_sz.w.max(0) as usize)
            .saturating_mul(rgba_sz.h.max(0) as usize)
            .saturating_mul(4)
            .min(rgba.len());
        if size == 0 {
            return;
        }
        let src: Vec<u8> = rgba[..size].to_vec();

        // sigma2 = 0.5*blur; sigma2 *= sigma2 (double в C)
        let sigma2 = 0.5 * f64::from(self.blur);
        let sigma2 = sigma2 * sigma2;
        let norm = 1.0 / (2.0 * 3.14 * sigma2).sqrt();
        let mut distribution = vec![0f32; (self.blur as usize) * 2 + 1];
        for (x, d) in distribution.iter_mut().enumerate() {
            let val = x as i32 - self.blur;
            let v = norm * (2.7f64).powf(-f64::from(val * val) / (2.0 * sigma2));
            *d = (v as f32) * self.brighten;
        }

        let mut offset = 0usize;
        for y in 0..rgba_sz.h {
            for x in 0..rgba_sz.w {
                if offset + 4 > size {
                    return;
                }
                // В C src и dest — разные буферы (src = копия), dest += 4 итеративно.
                let mut dest = [0u8; 4];
                self.get_blur_value_for_pixel(
                    &distribution,
                    &src,
                    Point::new(x, y),
                    rgba_sz,
                    &mut dest,
                );
                rgba[offset..offset + 4].copy_from_slice(&dest);
                offset += 4;
            }
        }
    }

    /// `GetBlurValueForPixel` (`BaseFontBackend.cpp:341-366`). Баг оригинала
    /// сохранён: циклы идут `x < min(x+blur, w)` (верхняя граница исключена),
    /// поэтому правый/нижний соседи никогда не участвуют, а индекс
    /// распределения `(x - src_x) + blur` пробегает только `[0, 2*blur)`.
    pub fn get_blur_value_for_pixel(
        &self,
        distribution: &[f32],
        src: &[u8],
        src_pt: Point,
        src_sz: Size,
        dest: &mut [u8],
    ) {
        if dest.len() < 4 {
            return;
        }
        let mut accum: f32 = 0.0;
        let max_x = (src_pt.x + self.blur).min(src_sz.w);
        let min_x = (src_pt.x - self.blur).max(0);
        let max_y = (src_pt.y + self.blur).min(src_sz.h);
        let min_y = (src_pt.y - self.blur).max(0);
        for x in min_x..max_x {
            for y in min_y..max_y {
                let idx = ((x + y * src_sz.w) * 4) as usize;
                if idx + 4 > src.len() {
                    continue;
                }
                let w = distribution[((x - src_pt.x) + self.blur) as usize];
                let w2 = distribution[((y - src_pt.y) + self.blur) as usize];
                accum += f32::from(src[idx + 3]) * (w * w2);
            }
        }
        dest[0] = 255;
        dest[1] = 255;
        dest[2] = 255;
        dest[3] = ((accum + 0.5) as i32).min(255) as u8;
    }

    /// `ApplyOutline(pt, sz, rgba)` (`BaseFontBackend.cpp:368-408`).
    /// Баги оригинала сохранены: цикл по строкам стартует с `pt.x`, цикл по
    /// столбцам — с `pt.y` (перепутаны); проверка соседа — `test[0]/[1]/[3]`
    /// (канал B не проверяется); запись `src[3] = -1` даёт 255.
    /// Обработка идёт по живому буферу слева направо/сверху вниз, как в C.
    pub fn apply_outline(&self, pt: Point, rgba_sz: Size, rgba: &mut [u8]) {
        if self.outline_size == 0 {
            return;
        }
        let w = rgba_sz.w.max(0);
        let h = rgba_sz.h.max(0);
        let idx = |x: i32, y: i32| ((x + y * w) * 4) as usize;
        for y in pt.x..h {
            for x in pt.y..w {
                let i = idx(x, y);
                if i + 4 > rgba.len() {
                    break;
                }
                if rgba[i + 3] != 0 {
                    continue;
                }
                'shadow: for shadow_x in -self.outline_size..=self.outline_size {
                    for shadow_y in -self.outline_size..=self.outline_size {
                        if shadow_x == 0 && shadow_y == 0 {
                            continue;
                        }
                        let (test_x, test_y) = (shadow_x + x, shadow_y + y);
                        if test_x < 0 || test_x >= rgba_sz.w || test_y < 0 || test_y >= rgba_sz.h {
                            continue;
                        }
                        let t = idx(test_x, test_y);
                        if t + 4 > rgba.len() {
                            continue;
                        }
                        if rgba[t] == 0 || rgba[t + 1] == 0 || rgba[t + 3] == 0 {
                            continue;
                        }
                        rgba[i] = 0;
                        rgba[i + 1] = 0;
                        rgba[i + 2] = 0;
                        rgba[i + 3] = 255;
                        break 'shadow;
                    }
                }
            }
        }
    }

    /// `ApplyScanline(sz, rgba)` (`BaseFontBackend.cpp:410-428`):
    /// строки, не кратные `scanline_offset`, умножаются на `scanline_scale`
    /// по RGB (альфа не трогается). Умножение — через f32 с усечением.
    pub fn apply_scanline(&self, rgba_sz: Size, rgba: &mut [u8]) {
        if self.scanline_offset < 2 {
            return;
        }
        let w = rgba_sz.w.max(0);
        for y in 0..rgba_sz.h.max(0) {
            if y % self.scanline_offset == 0 {
                continue;
            }
            let row_start = (y * w * 4) as usize;
            for x in 0..w {
                let i = row_start + (x * 4) as usize;
                if i + 3 >= rgba.len() {
                    return;
                }
                for c in 0..3 {
                    rgba[i + c] = (f32::from(rgba[i + c]) * self.scanline_scale) as u8;
                }
            }
        }
    }

    /// `ApplyStrikeout(sz, rgba)` (`BaseFontBackend.cpp:430-444`):
    /// средняя строка (`h * 0.5f`, усечение) целиком `(127,127,127,255)`,
    /// только при флаге `FONT_STRIKEOUT`.
    pub fn apply_strikeout(&self, rgba_sz: Size, rgba: &mut [u8]) {
        if self.flags & FONT_STRIKEOUT == 0 {
            return;
        }
        let y = (rgba_sz.h as f32 * 0.5) as i32;
        let w = rgba_sz.w.max(0);
        if y < 0 || y >= rgba_sz.h {
            return;
        }
        let row_start = (y * w * 4) as usize;
        for x in 0..w {
            let i = row_start + (x * 4) as usize;
            if i + 4 > rgba.len() {
                return;
            }
            rgba[i] = 127;
            rgba[i + 1] = 127;
            rgba[i + 2] = 127;
            rgba[i + 3] = 255;
        }
    }
}

// ---------------------------------------------------------------------------
// FontBackend — трейт вместо CBaseFont
// ---------------------------------------------------------------------------

/// Бэкенд шрифта. Обязательные методы повторяют чисто виртуальные
/// `CBaseFont`; дефолтные — логику базового класса из `.cpp`.
///
/// Сабкласс обязан встроить [`BaseFontCore`] и вернуть его из `core()`;
/// `apply_*`/`upload_*`/`draw_character` работают через это ядро, поэтому
/// все C++-подклассы (FreeType/Stb/BMP/WinAPI) ложатся без копирования ядра.
pub trait FontBackend {
    /// Ядро с полями/глифами базового класса.
    fn core(&self) -> &BaseFontCore;
    /// Мутабельный доступ к ядру.
    fn core_mut(&mut self) -> &mut BaseFontCore;

    /// `Create(name, tall, weight, blur, brighten, outlineSize,
    /// scanlineOffset, scanlineScale, flags) -> bool` (чисто виртуальный).
    #[allow(clippy::too_many_arguments)]
    fn create(
        &mut self,
        name: &str,
        tall: i32,
        weight: i32,
        blur: i32,
        brighten: f32,
        outline_size: i32,
        scanline_offset: i32,
        scanline_scale: f32,
        flags: i32,
    ) -> bool;

    /// `GetCharRGBA(ch, pt, sz, rgba, drawSize)` (чисто виртуальный):
    /// отрисовать глиф в буфер `rgba` (размер — `sz`); `pt` — точка внутри
    /// буфера, `draw_size` на выходе — фактический размер глифа.
    fn get_char_rgba(
        &mut self,
        ch: i32,
        pt: Point,
        sz: Size,
        rgba: &mut [u8],
        draw_size: &mut Size,
    );

    /// `GetCharABCWidths(ch, &a, &b, &c)` (чисто виртуальный).
    fn get_char_abc_widths(&self, ch: i32) -> (i32, i32, i32);

    /// `HasChar(ch) const` (чисто виртуальный).
    fn has_char(&self, ch: i32) -> bool;

    /// `UploadGlyphsForRanges(range, rangeSize)` (`BaseFontBackend.cpp:76-223`):
    /// упаковка глифов в BMP-атлас со страницами-строками («abscissa atlas»),
    /// рост страницы в высоту/ширину, регистрация текстуры в движке и
    /// расчёт `m_iEllipsisWide` по трём точкам.
    ///
    /// Отличия от C++ (безопасные): проверка границ при копировании пикселей
    /// (в оригинале — голое `memcpy` по указателям), `lines[line]` при росте
    /// в ширину читается через `get` (в оригинале — UB при пустом списке),
    /// временный буфер глифа нулевой длины при вырожденных размерах.
    fn upload_glyphs_for_ranges(
        &mut self,
        engine: &mut dyn FontEngine,
        ranges: &[CharRange<'_>],
    ) {
        let max_width = self.core().get_max_char_width();
        let height = self.core().get_height();
        let temp_size = (max_width.max(0) as usize)
            .saturating_mul(height.max(0) as usize)
            .saturating_mul(4);
        let null_pt = Point::new(0, 0);

        let mut bmp = BmpAtlas::new(MAX_PAGE_SIZE, MAX_PAGE_SIZE as i32);
        let mut temp = vec![0u8; temp_size];

        // abscissa atlas optimization
        let mut lines: Vec<u32> = Vec::new();
        let mut line: usize = 0;

        // texture is reversed by Y coordinates
        let mut xstart: i32 = 0;
        let mut ystart: i32 = bmp.height() - 1;

        for range in ranges {
            let size = range.size();
            for i in 0..size {
                let ch = range.char_at(i);

                // clear temporary buffer
                temp.fill(0);

                // draw it to temp buffer
                let temp_draw_size = Size::new(max_width, height);
                let mut draw_size = Size::default();
                self.get_char_rgba(ch, null_pt, temp_draw_size, &mut temp, &mut draw_size);

                // see if we need to go down or create a new page
                if xstart + draw_size.w > bmp.width() as i32 {
                    // update or push
                    if line < lines.len() {
                        lines[line] = xstart as u32;
                        line += 1;
                        // do we have next or don't have it yet?
                        xstart = lines.get(line).map_or(0, |&v| v as i32);
                    } else {
                        lines.push(xstart as u32);
                        line += 1;
                        // obviously we don't have next
                        xstart = 0;
                    }
                    ystart -= height + 1; // HACKHACK: Add more space between rows

                    // No free space now
                    if ystart - height - 1 <= 0 {
                        if bmp.height() <= bmp.width() as i32 {
                            // prioritize height grow
                            let old_height = bmp.height() - ystart;
                            bmp.increase(bmp.width(), bmp.height() * 2);
                            ystart = bmp.height() - old_height - 1;
                        } else {
                            bmp.increase(bmp.width() * 2, bmp.height());
                            line = 0;
                            xstart = lines.get(line).map_or(0, |&v| v as i32);
                            ystart = bmp.height() - 1;
                        }
                    }
                }

                // set rgbdata rect
                let rect = WRect {
                    top: bmp.height() - ystart,
                    bottom: bmp.height() - ystart + height,
                    left: xstart,
                    right: xstart + draw_size.w,
                };

                // copy glyph to rgbdata (rows reversed by Y; height-1 rows)
                let bw = bmp.width() as usize;
                for y in 0..height - 1 {
                    let ty = ystart - y;
                    if ty < 0 || ty >= bmp.height() || xstart < 0 || draw_size.w <= 0 {
                        continue;
                    }
                    let src_start =
                        (y.max(0) as usize).saturating_mul(max_width.max(0) as usize * 4);
                    let nbytes = (draw_size.w as usize).saturating_mul(4);
                    let dst_start = (ty as usize)
                        .saturating_mul(bw * 4)
                        .saturating_add((xstart as usize) * 4);
                    if src_start + nbytes > temp.len() || dst_start + nbytes > bmp.texture_data().len() {
                        continue;
                    }
                    let row: Vec<u8> = temp[src_start..src_start + nbytes].to_vec();
                    bmp.texture_data_mut()[dst_start..dst_start + nbytes].copy_from_slice(&row);
                }

                // move xstart
                xstart += draw_size.w;

                let mut glyph = Glyph::new(ch);
                glyph.rect = rect;
                glyph.texture = 0; // will be acquired later
                self.core_mut().glyphs.insert(ch, glyph);
            }
        }

        let name = self.core().texture_name_capped(256);
        let h_image = engine.pic_load(&name, bmp.bitmap(), 0);
        engine.con_dprintf(&format!("Uploaded {} to {}\n", name, h_image));

        // В оригинале обход всего дерева с выставлением текстуры тем, у кого
        // она ещё 0 (включая глифы предыдущих загрузок).
        for glyph in self.core_mut().glyphs.values_mut() {
            if glyph.texture == 0 {
                glyph.texture = h_image;
            }
        }

        let (dot_a, dot_b, dot_c) = self.get_char_abc_widths(b'.' as i32);
        self.core_mut().ellipsis_wide = (dot_a + dot_b + dot_c) * 3;
    }

    /// `DrawCharacter(ch, pt, charH, color, forceAdditive = false)`
    /// (`BaseFontBackend.cpp:446-513`): возвращает advance (`a+b+c`),
    /// пробел не рисуется; при [`SCALE_FONTS`] и `char_h > 0` ширина и
    /// размер глифа масштабируются коэффициентом `charH / GetTall()`.
    fn draw_character(
        &self,
        engine: &mut dyn FontEngine,
        ch: i32,
        pt: Point,
        char_h: i32,
        color: u32,
        force_additive: bool,
    ) -> i32 {
        let (a, b, c) = self.get_char_abc_widths(ch);
        let width = a + b + c;

        let core = self.core();
        let scaled = SCALE_FONTS && char_h > 0 && core.get_tall() != 0;
        let factor = if scaled {
            char_h as f32 / core.get_tall() as f32
        } else {
            1.0
        };
        let scaled_width = |w: i32| -> i32 {
            if scaled {
                (w as f32 * factor + 0.5) as i32
            } else {
                w
            }
        };

        // skip whitespace
        if ch == ' ' as i32 {
            return scaled_width(width);
        }

        if let Some(glyph) = core.glyph(ch).copied() {
            let (r, g, b, alpha) = unpack_rgba(color);
            let char_size = if scaled {
                Size::new(
                    ((glyph.rect.right - glyph.rect.left) as f32 * factor + 0.5) as i32,
                    (core.get_height() as f32 * factor + 0.5) as i32,
                )
            } else {
                Size::new(glyph.rect.right - glyph.rect.left, core.get_height())
            };

            let mut pt = pt;
            pt.x += a;

            engine.pic_set(glyph.texture, r, g, b, alpha);
            if force_additive {
                engine.pic_draw_additive(pt, char_size, glyph.rect);
            } else {
                engine.pic_draw_trans(pt, char_size, Some(glyph.rect));
            }
        }

        scaled_width(width)
    }

    /// `DebugDraw()` (`BaseFontBackend.cpp:253-302`): текстура подгружается
    /// по имени, поверх глифов этой текстуры — три рамки: красная (прямоугольник
    /// глифа), зелёная (ABC-ширина) и синяя (Сдвиг на ascent).
    fn debug_draw(&self, engine: &mut dyn FontEngine) {
        let core = self.core();
        let name = core.texture_name_capped(256);
        let h_image = engine.pic_load_named(&name);
        let w = engine.pic_width(h_image);
        let h = engine.pic_height(h_image);
        let x: i32 = 0;
        engine.pic_set(h_image, 255, 255, 255, 255); // a = 255 по умолчанию в C++
        engine.pic_draw_trans(Point::new(x, 0), Size::new(w, h), None);

        let glyphs: Vec<Glyph> = core.glyphs_inorder().copied().collect();
        for glyph in &glyphs {
            if glyph.texture != h_image {
                continue;
            }
            let mut pt = Point::new(x + glyph.rect.left, glyph.rect.top);
            let mut sz = Size::new(
                glyph.rect.right - glyph.rect.left,
                glyph.rect.bottom - pt.y,
            );

            engine.draw_rectangle_ext(pt, sz, pack_rgba(255, 0, 0, 255), 1, QM_DEFAULT);

            let (a, _b, c) = self.get_char_abc_widths(glyph.ch);

            pt.x -= a;
            sz.w += c + a;

            engine.draw_rectangle_ext(
                pt,
                sz,
                pack_rgba(0, 255, 0, 255),
                1,
                QM_LEFT | QM_RIGHT,
            );

            pt.y += core.get_ascent();
            engine.draw_rectangle_ext(pt, sz, pack_rgba(0, 0, 255, 255), 1, QM_TOP);
        }
    }

    /// Тело деструктора `~CBaseFont`: освободить текстуру по имени.
    /// Вызывать при уничтожении бэкенда (в Rust нет автоматического Drop
    /// с доступом к движку).
    fn destroy(&self, engine: &mut dyn FontEngine) {
        self.core().free_texture(engine);
    }
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // --- мок движка ---

    #[derive(Default)]
    struct MockEngine {
        next_image: HImage,
        width: i32,
        height: i32,
        loaded: Vec<(String, usize, i32)>,
        loaded_named: Vec<String>,
        freed: Vec<String>,
        sets: Vec<(HImage, i32, i32, i32, i32)>,
        draws_trans: Vec<(Point, Size, Option<WRect>)>,
        draws_add: Vec<(Point, Size, WRect)>,
        rects: Vec<(Point, Size, u32, i32, i32)>,
        logs: Vec<String>,
    }

    impl MockEngine {
        fn new(next_image: HImage) -> Self {
            Self { next_image, ..Default::default() }
        }
    }

    impl FontEngine for MockEngine {
        fn pic_load(&mut self, name: &str, raw_image: &[u8], flags: i32) -> HImage {
            self.loaded.push((name.to_string(), raw_image.len(), flags));
            self.next_image
        }
        fn pic_load_named(&mut self, name: &str) -> HImage {
            self.loaded_named.push(name.to_string());
            self.next_image
        }
        fn pic_free(&mut self, name: &str) {
            self.freed.push(name.to_string());
        }
        fn pic_width(&mut self, _h: HImage) -> i32 {
            self.width
        }
        fn pic_height(&mut self, _h: HImage) -> i32 {
            self.height
        }
        fn pic_set(&mut self, h: HImage, r: i32, g: i32, b: i32, a: i32) {
            self.sets.push((h, r, g, b, a));
        }
        fn pic_draw_trans(&mut self, pt: Point, sz: Size, rect: Option<WRect>) {
            self.draws_trans.push((pt, sz, rect));
        }
        fn pic_draw_additive(&mut self, pt: Point, sz: Size, rect: WRect) {
            self.draws_add.push((pt, sz, rect));
        }
        fn con_dprintf(&mut self, msg: &str) {
            self.logs.push(msg.to_string());
        }
        fn draw_rectangle_ext(&mut self, pt: Point, sz: Size, color: u32, w: i32, flag: i32) {
            self.rects.push((pt, sz, color, w, flag));
        }
    }

    // --- мок шрифта ---

    struct MockFont {
        core: BaseFontCore,
    }

    impl MockFont {
        fn new() -> Self {
            Self { core: BaseFontCore::new() }
        }
        /// Шрифт: сырая высота 4, max ширина 4, ascent 3;
        /// ABC: '.' -> (1,2,1), ' ' -> (0,3,0), прочие -> (1,4,1).
        fn created() -> Self {
            let mut f = Self::new();
            assert!(f.create("Test", 16, 400, 0, 1.0, 0, 0, 0.0, FONT_NONE));
            f.core.font_height = 4;
            f.core.max_char_width = 4;
            f.core.ascent = 3;
            f
        }
    }

    impl FontBackend for MockFont {
        fn core(&self) -> &BaseFontCore {
            &self.core
        }
        fn core_mut(&mut self) -> &mut BaseFontCore {
            &mut self.core
        }
        #[allow(clippy::too_many_arguments)]
        fn create(
            &mut self,
            name: &str,
            tall: i32,
            weight: i32,
            blur: i32,
            brighten: f32,
            outline_size: i32,
            scanline_offset: i32,
            scanline_scale: f32,
            flags: i32,
        ) -> bool {
            self.core.set_create_params(
                name, tall, weight, blur, brighten, outline_size, scanline_offset, scanline_scale,
                flags,
            );
            true
        }
        fn get_char_rgba(
            &mut self,
            ch: i32,
            _pt: Point,
            sz: Size,
            rgba: &mut [u8],
            draw_size: &mut Size,
        ) {
            draw_size.w = 2;
            draw_size.h = sz.h;
            for px in rgba.chunks_mut(4) {
                for b in px.iter_mut() {
                    *b = ch as u8;
                }
            }
        }
        fn get_char_abc_widths(&self, ch: i32) -> (i32, i32, i32) {
            match ch {
                x if x == '.' as i32 => (1, 2, 1),
                x if x == ' ' as i32 => (0, 3, 0),
                _ => (1, 4, 1),
            }
        }
        fn has_char(&self, ch: i32) -> bool {
            (32..127).contains(&ch)
        }
    }

    fn px(rgba: &[u8], w: i32, x: i32, y: i32) -> [u8; 4] {
        let i = ((x + y * w) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    }

    // --- GetTextureName / IsEqualTo / геттеры ---

    #[test]
    fn texture_name_plain_and_attribs() {
        let mut core = BaseFontCore::new();
        core.set_create_params("Arial", 16, 700, 0, 1.0, 0, 0, 0.0, FONT_NONE);
        assert_eq!(core.texture_name_full(), "Arial_16_700_font.bmp");

        core.set_create_params(
            "Arial", 16, 700, 2, 1.5, 3, 2, 0.7, FONT_ITALIC | FONT_UNDERLINE,
        );
        assert_eq!(
            core.texture_name_full(),
            "Arial_16_700_iug21.50o3s20.70_font.bmp"
        );
    }

    #[test]
    fn texture_name_truncation_like_snprintf() {
        let mut core = BaseFontCore::new();
        core.set_create_params("Arial", 16, 700, 0, 1.0, 0, 0, 0.0, FONT_NONE);
        let mut dst = [0xFFu8; 10];
        core.get_texture_name(&mut dst);
        // snprintf(dst, 9, ...) -> максимум 8 символов + NUL, dst[9] = 0 следом
        assert_eq!(&dst[..8], b"Arial_16");
        assert_eq!(dst[8], 0);
        assert_eq!(dst[9], 0);
        assert_eq!(core.texture_name_capped(256), "Arial_16_700_font.bmp");
    }

    #[test]
    fn is_equal_to_case_insensitive() {
        let mut core = BaseFontCore::new();
        core.set_create_params("Arial", 16, 700, 2, 1.0, 0, 0, 0.0, FONT_ITALIC);
        assert!(core.is_equal_to("arial", 16, 700, 2, FONT_ITALIC));
        assert!(!core.is_equal_to("Arial", 16, 700, 2, FONT_NONE));
        assert!(!core.is_equal_to("Arial", 16, 400, 2, FONT_ITALIC));
        assert!(!core.is_equal_to("Arial", 16, 700, 1, FONT_ITALIC));
        assert!(!core.is_equal_to("Other", 16, 700, 2, FONT_ITALIC));
    }

    #[test]
    fn height_includes_efx_and_name_truncates_to_31() {
        let mut core = BaseFontCore::new();
        core.font_height = 10;
        core.blur = 2;
        core.outline_size = 3;
        assert_eq!(core.get_efx_offset(), 5);
        assert_eq!(core.get_height(), 15);

        core.set_name("12345678901234567890123456789012345"); // 35 символов
        assert_eq!(core.get_name().len(), 31);
    }

    // --- pack/unpack ---

    #[test]
    fn pack_unpack_rgba() {
        let c = pack_rgba(10, 20, 30, 40);
        assert_eq!(c, (40 << 24) | (10 << 16) | (20 << 8) | 30);
        assert_eq!(unpack_rgba(c), (10, 20, 30, 40));
        assert_eq!(unpack_rgba(pack_rgba(255, 0, 0, 255)), (255, 0, 0, 255));
    }

    // --- CharRange ---

    #[test]
    fn char_range_size_and_char_at() {
        let r = CharRange::new_range(65, 69);
        assert_eq!(r.size(), 4);
        assert_eq!(r.char_at(0), 65);
        assert_eq!(r.char_at(3), 68);

        let seq = [1040, 1041, 1103];
        let r = CharRange::from_sequence(&seq);
        assert_eq!(r.size(), 3);
        assert_eq!(r.char_at(2), 1103);
    }

    // --- ApplyScanline / ApplyStrikeout ---

    #[test]
    fn apply_scanline_scales_non_multiple_rows() {
        let mut core = BaseFontCore::new();
        core.scanline_offset = 2;
        core.scanline_scale = 0.5;
        let mut rgba = vec![100u8; 2 * 3 * 4];
        for px in rgba.chunks_mut(4) {
            px[3] = 77;
        }
        core.apply_scanline(Size::new(2, 3), &mut rgba);
        assert_eq!(px(&rgba, 2, 0, 0), [100, 100, 100, 77]); // строка 0 — пропуск
        assert_eq!(px(&rgba, 2, 0, 1), [50, 50, 50, 77]); // строка 1 — *0.5
        assert_eq!(px(&rgba, 2, 1, 2), [100, 100, 100, 77]); // строка 2 — пропуск

        // offset < 2 — no-op
        core.scanline_offset = 1;
        let mut rgba2 = vec![100u8; 2 * 3 * 4];
        core.apply_scanline(Size::new(2, 3), &mut rgba2);
        assert!(rgba2.iter().all(|&b| b == 100));
    }

    #[test]
    fn apply_strikeout_middle_row_only_with_flag() {
        let mut core = BaseFontCore::new();
        let mut rgba = vec![0u8; 3 * 4 * 4];
        core.apply_strikeout(Size::new(3, 4), &mut rgba);
        assert!(rgba.iter().all(|&b| b == 0)); // без флага — no-op

        core.flags = FONT_STRIKEOUT;
        core.apply_strikeout(Size::new(3, 4), &mut rgba);
        assert_eq!(px(&rgba, 3, 0, 2), [127, 127, 127, 255]); // y = 4*0.5 = 2
        assert_eq!(px(&rgba, 3, 2, 2), [127, 127, 127, 255]);
        assert_eq!(px(&rgba, 3, 0, 1), [0, 0, 0, 0]);
    }

    // --- ApplyBlur (включая баг исключающей верхней границы) ---

    #[test]
    fn apply_blur_gaussian_alpha_with_exclusive_upper_bound() {
        let mut core = BaseFontCore::new();
        core.blur = 1;
        core.brighten = 1.0;
        // 3x3, везде rgb=10 alpha=100
        let mut rgba = vec![0u8; 3 * 3 * 4];
        for p in rgba.chunks_mut(4) {
            p[0] = 10;
            p[3] = 100;
        }
        core.apply_blur(Size::new(3, 3), &mut rgba);
        // sigma2=0.25; d0 = 1/sqrt(2*3.14*0.25) ≈ 0.79809, d±1 = d0*2.7^-2 ≈ 0.10897
        // угол (0,0): в окрестности только сам пиксель (верхняя граница исключена):
        //   accum = 100*d0*d0 ≈ 63.66 -> 64
        assert_eq!(px(&rgba, 3, 0, 0), [255, 255, 255, 64]);
        // центр (1,1): x,y ∈ {0,1} -> accum = 100*(d-1+d0)^2 ≈ 82.28 -> 82
        assert_eq!(px(&rgba, 3, 1, 1), [255, 255, 255, 82]);

        // blur == 0 — no-op
        let core0 = BaseFontCore::new();
        let mut rgba0 = vec![7u8; 4 * 4];
        core0.apply_blur(Size::new(1, 1), &mut rgba0);
        assert!(rgba0.iter().all(|&b| b == 7));
    }

    // --- ApplyOutline (включая перепутанные pt.x/pt.y) ---

    #[test]
    fn apply_outline_around_lit_pixel() {
        let mut core = BaseFontCore::new();
        core.outline_size = 1;
        let mut rgba = vec![0u8; 3 * 3 * 4];
        let c = ((1 + 1 * 3) * 4) as usize;
        rgba[c] = 255;
        rgba[c + 1] = 255;
        rgba[c + 2] = 255;
        rgba[c + 3] = 255;
        core.apply_outline(Point::new(0, 0), Size::new(3, 3), &mut rgba);
        assert_eq!(px(&rgba, 3, 1, 1), [255, 255, 255, 255]); // центр не тронут
        assert_eq!(px(&rgba, 3, 0, 0), [0, 0, 0, 255]); // углы стали обводкой
        assert_eq!(px(&rgba, 3, 2, 2), [0, 0, 0, 255]);
        assert!(rgba.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn apply_outline_swap_bug_pt_x_is_row_start() {
        // В оригинале: for (y = pt.x; ...) for (x = pt.y; ...) — строки
        // начинаются с pt.x. При pt=(1,0) строка 0 никогда не обрабатывается.
        let mut core = BaseFontCore::new();
        core.outline_size = 1;
        let mut rgba = vec![0u8; 3 * 3 * 4];
        let c = ((1 + 1 * 3) * 4) as usize;
        rgba[c + 3] = 255;
        rgba[c] = 255;
        rgba[c + 1] = 255;
        core.apply_outline(Point::new(1, 0), Size::new(3, 3), &mut rgba);
        assert_eq!(px(&rgba, 3, 1, 0)[3], 0); // строка 0 пропущена целиком
        assert_eq!(px(&rgba, 3, 0, 1), [0, 0, 0, 255]); // строка 1 обведена
    }

    // --- BmpAtlas ---

    #[test]
    fn bmp_header_and_increase() {
        let mut bmp = BmpAtlas::new(10, 5);
        assert_eq!(bmp.width(), 12); // (10+3) & ~3
        assert_eq!(bmp.height(), 5);
        assert_eq!(bmp.file_size(), 54 + 12 * 5 * 4);
        assert_eq!(&bmp.bitmap()[0..2], b"BM");
        assert_eq!(u32::from_le_bytes(bmp.bitmap()[10..14].try_into().unwrap()), 54);
        assert_eq!(u32::from_le_bytes(bmp.bitmap()[14..18].try_into().unwrap()), 40);
        assert_eq!(u16::from_le_bytes(bmp.bitmap()[28..30].try_into().unwrap()), 32);

        bmp.texture_data_mut()[0] = 0xAB; // пиксель (0,0)
        bmp.increase(12, 10);
        assert_eq!(bmp.width(), 12);
        assert_eq!(bmp.height(), 10);
        // старая строка 0 переехала в строку 10-5 = 5
        let row5 = 5 * 12 * 4;
        assert_eq!(bmp.texture_data()[row5], 0xAB);
        assert_eq!(bmp.texture_data()[0], 0);
    }

    // --- UploadGlyphsForRanges ---

    #[test]
    fn upload_glyphs_packs_atlas_and_sets_ellipsis() {
        let mut font = MockFont::created();
        let mut engine = MockEngine::new(7);
        let seq = ['A' as i32, 'B' as i32];
        let ranges = [CharRange::from_sequence(&seq), CharRange::new_range('C' as i32, 'E' as i32)];
        font.upload_glyphs_for_ranges(&mut engine, &ranges);

        assert_eq!(font.core().glyph_count(), 4);
        let a = font.core().glyph('A' as i32).unwrap();
        assert_eq!(a.texture, 7);
        assert_eq!(a.rect, WRect { left: 0, right: 2, top: 1, bottom: 5 });
        let b = font.core().glyph('B' as i32).unwrap();
        assert_eq!(b.rect.left, 2);
        assert_eq!(b.rect.right, 4);
        assert!(font.core().glyph('D' as i32).is_some());
        assert!(font.core().glyph('E' as i32).is_none());

        // регистрация текстуры: имя из GetTextureName, размер = fileSize, flags = 0
        assert_eq!(engine.loaded.len(), 1);
        assert_eq!(engine.loaded[0].0, "Test_16_400_font.bmp");
        assert_eq!(engine.loaded[0].1, 54 + 256 * 256 * 4);
        assert_eq!(engine.loaded[0].2, 0);
        assert_eq!(engine.logs, vec!["Uploaded Test_16_400_font.bmp to 7\n".to_string()]);

        // '.' ABC = (1,2,1) -> ellipsis 12
        assert_eq!(font.core().get_ellipsis_wide(), 12);

        // содержимое атласа проверяется отдельным тестом с захватом данных
    }

    #[test]
    fn upload_glyph_pixels_land_in_bmp() {
        // Тот же сценарий, но проверяем пиксели — нужен доступ к bmp,
        // поэтому движок-мок хранит копию данных последнего pic_load.
        struct CapEngine {
            data: Vec<u8>,
        }
        impl FontEngine for CapEngine {
            fn pic_load(&mut self, _n: &str, raw: &[u8], _f: i32) -> HImage {
                self.data = raw.to_vec();
                3
            }
            fn pic_load_named(&mut self, _n: &str) -> HImage { 3 }
            fn pic_free(&mut self, _n: &str) {}
            fn pic_width(&mut self, _h: HImage) -> i32 { 256 }
            fn pic_height(&mut self, _h: HImage) -> i32 { 256 }
            fn pic_set(&mut self, _h: HImage, _r: i32, _g: i32, _b: i32, _a: i32) {}
            fn pic_draw_trans(&mut self, _p: Point, _s: Size, _r: Option<WRect>) {}
            fn pic_draw_additive(&mut self, _p: Point, _s: Size, _r: WRect) {}
            fn con_dprintf(&mut self, _m: &str) {}
            fn draw_rectangle_ext(&mut self, _p: Point, _s: Size, _c: u32, _w: i32, _f: i32) {}
        }
        let mut font = MockFont::created();
        let mut engine = CapEngine { data: Vec::new() };
        let ranges = [CharRange::new_range('A' as i32, 'B' as i32)];
        font.upload_glyphs_for_ranges(&mut engine, &ranges);
        let tex = &engine.data[BMP_HEADER_SIZE..];
        // строка 255 (первая скопированная, temp y=0), пиксель x=0: всё 'A'
        assert_eq!(&tex[255 * 256 * 4..255 * 256 * 4 + 4], &[65u8, 65, 65, 65]);
        // строки temp y=1,2 -> строки 254,253; последняя строка temp
        // (y=height-1=3) не копируется (цикл `y < height - 1` в C++)
        assert_eq!(tex[253 * 256 * 4], 65);
        assert_eq!(tex[252 * 256 * 4], 0);
    }

    // --- DrawCharacter ---

    #[test]
    fn draw_character_advance_and_engine_calls() {
        let mut font = MockFont::created();
        let mut engine = MockEngine::new(7);
        let ranges = [CharRange::new_range('A' as i32, 'C' as i32)];
        font.upload_glyphs_for_ranges(&mut engine, &ranges);
        engine.sets.clear();
        engine.draws_trans.clear();
        engine.draws_add.clear();

        let color = pack_rgba(10, 20, 30, 40);
        // 'A': ABC (1,4,1) -> width 6; pt.x += a
        let w = font.draw_character(&mut engine, 'A' as i32, Point::new(100, 50), 0, color, false);
        assert_eq!(w, 6);
        assert_eq!(engine.sets, vec![(7, 10, 20, 30, 40)]);
        assert_eq!(
            engine.draws_trans,
            vec![(
                Point::new(101, 50),
                Size::new(2, 4),
                Some(WRect { left: 0, right: 2, top: 1, bottom: 5 })
            )]
        );

        // additive
        let w = font.draw_character(&mut engine, 'B' as i32, Point::new(0, 0), 0, color, true);
        assert_eq!(w, 6);
        assert_eq!(engine.draws_add.len(), 1);
        assert_eq!(engine.draws_add[0].1, Size::new(2, 4));

        // пробел: только advance, без отрисовки
        let before = engine.draws_trans.len() + engine.draws_add.len();
        let w = font.draw_character(&mut engine, ' ' as i32, Point::new(0, 0), 0, color, false);
        assert_eq!(w, 3);
        assert_eq!(engine.draws_trans.len() + engine.draws_add.len(), before);

        // отсутствующий глиф 'Z': advance есть, отрисовки нет
        let w = font.draw_character(&mut engine, 'Z' as i32, Point::new(0, 0), 0, color, false);
        assert_eq!(w, 6);
        assert_eq!(engine.draws_trans.len() + engine.draws_add.len(), before);
    }

    // --- DebugDraw / destroy ---

    #[test]
    fn debug_draw_three_rects_per_glyph_and_destroy_frees() {
        let mut font = MockFont::created();
        let mut engine = MockEngine::new(7);
        engine.width = 256;
        engine.height = 256;
        let ranges = [CharRange::new_range('A' as i32, 'C' as i32)]; // A, B
        font.upload_glyphs_for_ranges(&mut engine, &ranges);

        font.debug_draw(&mut engine);
        assert_eq!(engine.loaded_named, vec!["Test_16_400_font.bmp".to_string()]);
        assert_eq!(engine.draws_trans.last(), Some(&(Point::new(0, 0), Size::new(256, 256), None)));
        // 2 глифа * 3 рамки
        assert_eq!(engine.rects.len(), 6);
        assert_eq!(engine.rects[0].2, pack_rgba(255, 0, 0, 255)); // красный — глиф
        assert_eq!(engine.rects[0].4, QM_DEFAULT);
        assert_eq!(engine.rects[1].2, pack_rgba(0, 255, 0, 255)); // зелёный — ABC
        assert_eq!(engine.rects[1].4, QM_LEFT | QM_RIGHT);
        assert_eq!(engine.rects[2].2, pack_rgba(0, 0, 255, 255)); // синий — ascent
        assert_eq!(engine.rects[2].4, QM_TOP);
        assert_eq!(engine.rects[2].0.y, 1 + 3); // top=1 + ascent=3

        font.destroy(&mut engine);
        assert_eq!(engine.freed, vec!["Test_16_400_font.bmp".to_string()]);
    }

    #[test]
    fn glyph_ordering_inorder_by_ch() {
        let mut core = BaseFontCore::new();
        for ch in [70, 65, 67] {
            core.insert_glyph(Glyph::new(ch));
        }
        let order: Vec<i32> = core.glyphs_inorder().map(|g| g.ch).collect();
        assert_eq!(order, vec![65, 67, 70]);
    }
}
