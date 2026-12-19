//! Порт `xash3d/mainui/font/FreeTypeFont.h` (72 строки) +
//! `FreeTypeFont.cpp` (292 строки) — FreeType2-бэкенд шрифтового рендера
//! mainui (`CFreeTypeFont : CBaseFont`, только не-Windows + `MAINUI_USE_FREETYPE`).
//!
//! # Trait-driven backend + реальные FFI-реализации (REALIZATION)
//!
//! Вся FreeType C API (`FT_New_Face`, `FT_Set_Pixel_Sizes`, `FT_Get_Char_Index`,
//! `FT_Load_Char`, `FT_Load_Glyph(FT_LOAD_RENDER|…)`, доступ к
//! `face->size->metrics` / `face->glyph->metrics` / `face->glyph->bitmap` /
//! `face->bbox.xMax`) вынесена за локальный трейт [`FreeTypeApi`], а FontConfig
//! (`FcInit`, `FcFontMatch`, `FcPatternGetString("file")`, построение паттерна
//! в `FontMatch`) — за [`FontConfigApi`]. Методы трейтов имеют нейтральные
//! дефолтные тела (`Err(Invalid_Handle)` / нули / `None` / `false`); готовые
//! заглушки [`UnimplementedFreeType`] / [`UnimplementedFontConfig`] целиком
//! полагаются на эти дефолты и безопасны при любом вызове.
//!
//! Реальные реализации без внешних крейтов — [`RealFreeType`] поверх
//! `libfreetype` (`#[link(name = "freetype")]`: `FT_Init_FreeType` /
//! `FT_New_Face` / `FT_New_Memory_Face` / `FT_Set_Pixel_Sizes` /
//! `FT_Get_Char_Index` / `FT_Load_Char` / `FT_Load_Glyph` / `FT_Done_Face` /
//! `FT_Done_FreeType`, raw-структуры FT_* по системным заголовкам) и
//! [`RealFontConfig`] поверх `libfontconfig` (`#[link(name = "fontconfig")]`:
//! `FcInit` / `FcPatternCreate`(+AddString/AddInteger) /
//! `FcConfigSubstitute` / `FcDefaultSubstitute` / `FcFontMatch` /
//! `FcPatternGetString("file")` / `FcPatternDestroy` — как `FontMatch` в C++).
//! Логика крейта от формата `FT_Face` не зависит: фейс — ассоциированный тип
//! `FreeTypeApi::Face`, размеры и битовые карты ходят через owned-структуры
//! [`FtFaceMetrics`] / [`FtGlyphMetrics`] / [`FtGlyphSlot`]/[`FtBitmap`].
//!
//! Глобальный `static FT_Library m_Library` (C++) заменён экземпляром бэкенда
//! внутри [`CFreeTypeFont`]; при нескольких шрифтах интегратор вкладывает
//! один и тот же (разделяемый) бэкенд — см. NEEDS в SUMMARY.md. У
//! [`RealFreeType`] библиотека — `Arc` внутри и в бэкенде, и в каждом
//! [`FtFaceHandle`], поэтому `FT_Done_FreeType` не выполнится раньше
//! `FT_Done_Face` последнего фейса. Ошибка `FT_Init_FreeType` не паникует:
//! бэкенд запоминает код, и все загрузки отдают graceful `Err(code)`.
//!
//! # Что реально (pure logic, покрыто тестами на фейковом бэкенде)
//!
//! - округление 26.6 → пиксель [`pixel`] (`PIXEL(x)` из C++);
//! - построение FontConfig-паттерна: вес `weight/5`, наклон по `FONT_ITALIC`
//!   ([`fc_weight_from_weight`], [`slant_from_flags`], [`font_match_spec`],
//!   [`CFreeTypeFont::find_font_data_file`]);
//! - `Create`: поля, обрезка имени в фикс. буферы (32 / 4096, как C), сброс
//!   имени при провале поиска файла, сохранение имени при провале
//!   `FT_New_Face`, метрики через `PIXEL`;
//! - `GetCharABCWidths`: кэш по коду символа (BTreeMap вместо CUtlRBTree),
//!   fallback на `face->bbox.xMax` при ошибке `FT_Load_Char`, корректировка
//!   blur/outline ([`adjust_abc_widths`], дословно строки 268–278 оригинала);
//! - клиппинг глифа и блит в RGBA-буфер ([`glyph_clip`], [`blit_glyph`],
//!   [`CFreeTypeFont::get_char_rgba`]) — включая C-к quirks: сдвиг назначения
//!   на `blur+outline`, пропуск левых/верхних пикселей вне холста, запись
//!   нулевых пикселей внутри клипа, `drawSize` не трогается при ошибке загрузки;
//! - `HasChar` (`FT_Get_Char_Index != 0`).
//!
//! # Dedup
//!
//! Минимальные локальные копии типов из соседних заголовков помечены
//! `integrator: dedup`: [`Point`]/[`Size`] (`Coord.h`), флаги `FONT_*`
//! (`FontRenderer.h`), [`pack_rgba`] (`Utils.h`), поля базы `CBaseFont`
//! (`BaseFontBackend.h`) — последние НЕ оформлены отдельным классом, а лежат
//! полями в [`CFreeTypeFont`] (вместе с геттерами). Эффекты пост-обработки
//! (`ApplyBlur`/`ApplyOutline`/`ApplyScanline`/`ApplyStrikeout` из
//! `BaseFontBackend.cpp`) — в этой паре только вызовы; здесь они за трейтом
//! [`GlyphEffects`] с пустыми дефолтами ([`NoGlyphEffects`]).

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals)]

use std::collections::BTreeMap;

// =====================================================================
// dedup wave2E: базовые типы mainui — канон `xtypes`
// =====================================================================

/// DEDUP wave2E: `Point`/`Size` — канон `xtypes` (Primitive.h/Coord.h).
/// f32-омонима (FreeType) в файле нет: единственный `Point` здесь —
/// i32 mainui (`Coord.h:25-51`), он и заменён. Локальные `impl new`
/// удалены: канонический `new(x, y)`/`new(w, h)` тождествен по сигнатуре
/// (const fn — суперсет; канон также даёт `ZERO`/`scale`/ops, здесь не нужны).
/// Derived `Hash`/`#[repr(C)]` канона — суперсет локальных derive.
pub use xtypes::{Point, Size};

/// integrator: dedup — C: `FONT_NONE = 0` (`FontRenderer.h:7-13`).
pub const FONT_NONE: i32 = 0;
/// integrator: dedup — C: `FONT_ITALIC = 1 << 0` (`FontRenderer.h:10`).
pub const FONT_ITALIC: i32 = 1 << 0;
/// integrator: dedup — C: `FONT_UNDERLINE = 1 << 1` (`FontRenderer.h:11`).
pub const FONT_UNDERLINE: i32 = 1 << 1;
/// integrator: dedup — C: `FONT_STRIKEOUT = 1 << 2` (`FontRenderer.h:12`).
pub const FONT_STRIKEOUT: i32 = 1 << 2;

/// integrator: dedup — C: `PackRGBA(r,g,b,a) = (a<<24)|(r<<16)|(g<<8)|b`
/// (`mainui/Utils.h:79-82`). В RGBA-буфер пишется
/// `pack_rgba(...).to_le_bytes()` — байт-в-байт как `uint32_t*` запись в C
/// на little-endian (C++-код кастит `byte*` в `uint32_t*`).
pub fn pack_rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}

// =====================================================================
// PIXEL: округление 26.6 в большую сторону (FreeTypeFont.cpp:26)
// =====================================================================

/// C: `#define PIXEL(x) ((((x)+63) & -64)>>6)` — «round a 26.6 pixel
/// coordinate to the nearest larger integer». `wrapping_add` — вместо UB
/// переполнения в C для экстремальных входов.
pub fn pixel(x: i32) -> i32 {
    (x.wrapping_add(63) & -64) >> 6
}

// =====================================================================
// abc_t (FreeTypeFont.h:33-42) + кэш ширин
// =====================================================================

/// C: `struct abc_t { int ch; int a, b, c; bool operator<(…) }`
/// (`FreeTypeFont.h:33-42`). Сравнение — только по `ch` (как C
/// `operator<`); `PartialEq`/`Eq` согласованы с `Ord` (равны ⟺ равные `ch`),
/// поля `a/b/c` в равенстве не участвуют.
#[derive(Debug, Clone, Copy)]
pub struct abc_t {
    pub ch: i32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
}

impl PartialEq for abc_t {
    fn eq(&self, other: &Self) -> bool {
        self.ch == other.ch
    }
}
impl Eq for abc_t {}
impl PartialOrd for abc_t {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for abc_t {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.ch.cmp(&other.ch)
    }
}

/// Корректировка ширин из `GetCharABCWidths` (`FreeTypeFont.cpp:268-278`),
/// дословно и со всеми C-к quirks: `b` растёт только на `blur+outline`
/// один раз (не дважды), а при `outline_size != 0` отрицательные `a`/`c`
/// частично компенсируются (`+= outline_size`).
pub fn adjust_abc_widths(
    raw_a: i32,
    raw_b: i32,
    raw_c: i32,
    blur: i32,
    outline_size: i32,
) -> (i32, i32, i32) {
    let mut a = raw_a;
    let mut b = raw_b;
    let mut c = raw_c;
    a -= blur + outline_size;
    b += blur + outline_size;
    if outline_size != 0 {
        if a < 0 {
            a += outline_size;
        }
        if c < 0 {
            c += outline_size;
        }
    }
    (a, b, c)
}

// =====================================================================
// FreeType: owned-снапшоты C-структур + трейт бэкенда (нейтральные дефолты)
// =====================================================================

/// C: `FT_Error` (`int`). Ненулевое значение = ошибка (как в C-проверках
/// `if (FT_…(...))`).
pub type FtError = i32;
/// C: `FT_UInt` (`unsigned int`).
pub type FtUInt = u32;

/// C: `FT_LOAD_DEFAULT = 0x0` (`freetype.h`).
pub const FT_LOAD_DEFAULT: u32 = 0x0;
/// C: `FT_LOAD_RENDER = (1L << 2)` (`freetype.h`).
pub const FT_LOAD_RENDER: u32 = 1 << 2;
/// C: `FT_LOAD_TARGET_NORMAL = FT_LOAD_TARGET_(FT_RENDER_MODE_NORMAL)`
/// = `(0 & 15) << 16 = 0` (`freetype.h`).
pub const FT_LOAD_TARGET_NORMAL: u32 = 0;

/// Снапшот `face->size->metrics` (поля в 26.6, нужны только используемые
/// в паре `FreeTypeFont.cpp:157-159`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FtFaceMetrics {
    /// C: `metrics.ascender`.
    pub ascender: i32,
    /// C: `metrics.height`.
    pub height: i32,
    /// C: `metrics.max_advance`.
    pub max_advance: i32,
}

/// Снапшот полей `face->glyph->metrics`, используемых в
/// `GetCharABCWidths` (`FreeTypeFont.cpp:261-265`), все в 26.6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FtGlyphMetrics {
    /// C: `metrics.horiBearingX`.
    pub hori_bearing_x: i32,
    /// C: `metrics.width`.
    pub width: i32,
    /// C: `metrics.horiAdvance`.
    pub hori_advance: i32,
}

/// Снапшот `face->glyph->bitmap` после `FT_LOAD_RENDER`
/// (`FreeTypeFont.cpp:182,198-206`): одноканальный alpha-буфер,
/// `buffer.len() == width * rows` (в C это `bitmap.buffer` с `pitch == width`
/// для монохромного рендера NORMAL).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FtBitmap {
    pub width: i32,
    pub rows: i32,
    pub buffer: Vec<u8>,
}

/// Снапшот `face->glyph` (`FT_GlyphSlotRec`): метрики + отрендеренный битмап
/// + `bitmap_left`/`bitmap_top` (поля слота, не битмапа).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FtGlyphSlot {
    pub metrics: FtGlyphMetrics,
    pub bitmap: FtBitmap,
    /// C: `slot->bitmap_left` (может быть отрицательным).
    pub bitmap_left: i32,
    /// C: `slot->bitmap_top`.
    pub bitmap_top: i32,
}

/// FreeType C API за трейтом. Дефолтные тела нейтральны (`Err` с
/// `Invalid_Handle` / нули): интегратор реализует методы через FFI к
/// `libfreetype` (методы принимают `&self` —
/// реальная реализация прячет мутабельность `FT_Face` за своим барьером).
/// Соответствие C-вызовов:
///
/// | метод | C |
/// |---|---|
/// | [`new_face`](FreeTypeApi::new_face) | `FT_New_Face(lib, path, 0, &face)` |
/// | [`set_pixel_sizes`](FreeTypeApi::set_pixel_sizes) | `FT_Set_Pixel_Sizes(face, 0, tall)` |
/// | [`face_metrics`](FreeTypeApi::face_metrics) | `face->size->metrics.{ascender,height,max_advance}` |
/// | [`face_bbox_x_max`](FreeTypeApi::face_bbox_x_max) | `face->bbox.xMax` (fallback-ширина) |
/// | [`get_char_index`](FreeTypeApi::get_char_index) | `FT_Get_Char_Index(face, ch)` |
/// | [`load_char`](FreeTypeApi::load_char) | `FT_Load_Char(face, ch, FT_LOAD_DEFAULT)` → `face->glyph->metrics` |
/// | [`load_glyph_rendered`](FreeTypeApi::load_glyph_rendered) | `FT_Load_Glyph(face, idx, FT_LOAD_RENDER \| FT_LOAD_TARGET_NORMAL)` → `face->glyph` |
pub trait FreeTypeApi {
    /// Аналог `FT_Face` (непрозрачный хэндл бэкенда).
    type Face;

    /// C: `FT_New_Face`. `Err(code)` при `code != 0`, как проверка `if (FT_New_Face(...))`.
    fn new_face(&self, _path: &str, _face_index: i32) -> Result<Self::Face, FtError> {
        Err(FT_ERR_INVALID_HANDLE)
    }

    /// C: `FT_Set_Pixel_Sizes(face, pixel_width, pixel_height)`.
    /// В оригинале результат игнорируется.
    fn set_pixel_sizes(&self, _face: &Self::Face, _pixel_width: u32, _pixel_height: u32) -> FtError {
        FT_ERR_INVALID_HANDLE
    }

    /// C: чтение `face->size->metrics`.
    fn face_metrics(&self, _face: &Self::Face) -> FtFaceMetrics {
        FtFaceMetrics::default()
    }

    /// C: `face->bbox.xMax` (26.6) — единственное поле bbox, нужное паре
    /// (fallback в `GetCharABCWidths` при ошибке загрузки, строка 256).
    fn face_bbox_x_max(&self, _face: &Self::Face) -> i32 {
        0
    }

    /// C: `FT_Get_Char_Index(face, ch)`; 0 = символа в шрифте нет.
    fn get_char_index(&self, _face: &Self::Face, _ch: i32) -> FtUInt {
        0
    }

    /// C: `FT_Load_Char(face, ch, load_flags)`; при `Ok` — метрики слота.
    fn load_char(&self, _face: &Self::Face, _ch: i32, _load_flags: u32) -> Result<FtGlyphMetrics, FtError> {
        Err(FT_ERR_INVALID_HANDLE)
    }

    /// C: `FT_Load_Glyph(face, glyph_index, load_flags)` с рендером;
    /// при `Ok` — полный снапшот слота (метрики + битмап + left/top).
    fn load_glyph_rendered(
        &self,
        _face: &Self::Face,
        _glyph_index: u32,
        _load_flags: u32,
    ) -> Result<FtGlyphSlot, FtError> {
        Err(FT_ERR_INVALID_HANDLE)
    }
}

/// Заглушка бэкенда: все методы — нейтральные дефолты трейта
/// (`Err(Invalid_Handle)` / нули), любой вызов безопасен.
pub struct UnimplementedFreeType;

impl FreeTypeApi for UnimplementedFreeType {
    type Face = ();
}

// =====================================================================
// REALIZATION: реальный FreeType FFI (libfreetype, без крейтов)
// =====================================================================
//
// Сигнатуры и layout'ы сверены с системными заголовками:
//   /usr/include/freetype2/freetype/{freetype.h,ftimage.h,fttypes.h,ftterrdef.h}
// Raw FT_*Rec-структуры объявлены только до нужных C++-полей (FaceRec —
// до `charmap`, GlyphSlotRec — полностью использованный префикс); офсеты
// ключевых полей пиннятся тестом `ft_ffi_struct_offsets_match_lp64_headers`
// (LP64: c_long/указатели 8 байт — как в измеренном C-прогоне).
// Битовую карту нормализуем в owned-снапшот см. `load_glyph_rendered`.

use std::ffi::{c_char, c_int, c_long, c_short, c_uchar, c_uint, c_ulong, c_ushort, c_void, CString};
use std::sync::Arc;

/// C: `FT_Err_Cannot_Open_Resource = 0x01` (`fterrdef.h`) — код синтетических
/// ошибок бэкенда не нужен, настоящие коды приходят из libfreetype как есть.
const FT_ERR_INVALID_ARGUMENT: FtError = 0x06; // FT_Err_Invalid_Argument
const FT_ERR_INVALID_HANDLE: FtError = 0x20; // FT_Err_Invalid_Handle
const FT_ERR_INVALID_LIBRARY_HANDLE: FtError = 0x21; // FT_Err_Invalid_Library_Handle

/// C: `FT_Generic` (`fttypes.h`): `void* data; FT_Generic_Finalizer finalizer;`
#[repr(C)]
struct FT_Generic {
    data: *mut c_void,
    finalizer: Option<extern "C" fn(*mut c_void)>,
}

/// C: `FT_Vector` (`ftimage.h`): `FT_Pos x, y;` (FT_Pos = c_long).
#[repr(C)]
#[derive(Clone, Copy)]
struct FT_Vector {
    x: c_long,
    y: c_long,
}

/// C: `FT_BBox` (`ftimage.h`): `FT_Pos xMin, yMin, xMax, yMax;`
#[repr(C)]
struct FT_BBox {
    xMin: c_long,
    yMin: c_long,
    xMax: c_long,
    yMax: c_long,
}

/// C: `FT_Glyph_Metrics` (`freetype.h`), все поля — `FT_Pos` (26.6).
#[repr(C)]
struct FT_Glyph_Metrics {
    width: c_long,
    height: c_long,
    horiBearingX: c_long,
    horiBearingY: c_long,
    horiAdvance: c_long,
    vertBearingX: c_long,
    vertBearingY: c_long,
    vertAdvance: c_long,
}

/// C: `FT_Size_Metrics` (`freetype.h`).
#[repr(C)]
struct FT_Size_Metrics {
    x_ppem: c_ushort,
    y_ppem: c_ushort,
    x_scale: c_long, // FT_Fixed
    y_scale: c_long, // FT_Fixed
    ascender: c_long,
    descender: c_long,
    height: c_long,
    max_advance: c_long,
}

/// C: `FT_Bitmap` (`ftimage.h`).
#[repr(C)]
struct FT_Bitmap {
    rows: c_uint,
    width: c_uint,
    pitch: c_int,
    buffer: *mut c_uchar,
    num_grays: c_ushort,
    pixel_mode: c_uchar,
    palette_mode: c_uchar,
    palette: *mut c_void,
}

/// C: `FT_Outline` (`ftimage.h`) — нужна только для правильного размера
/// `FT_GlyphSlotRec` после `bitmap_top` (поля не читаются).
#[repr(C)]
struct FT_Outline {
    n_contours: c_ushort,
    n_points: c_ushort,
    points: *mut FT_Vector,
    tags: *mut c_uchar,
    contours: *mut c_ushort,
    flags: c_int,
}

/// C: `FT_SizeRec` (`freetype.h`) до `internal` (opaque-хэндл).
#[repr(C)]
struct FT_SizeRec {
    face: *mut FT_FaceRec,
    generic: FT_Generic,
    metrics: FT_Size_Metrics,
    internal: *mut c_void,
}

/// C: `FT_GlyphSlotRec` (`freetype.h`) — префикс до `internal`.
#[repr(C)]
struct FT_GlyphSlotRec {
    library: *mut c_void, // FT_Library
    face: *mut FT_FaceRec,
    next: *mut FT_GlyphSlotRec,
    glyph_index: c_uint, // FT_UInt, new in 2.10
    generic: FT_Generic,
    metrics: FT_Glyph_Metrics,
    linearHoriAdvance: c_long, // FT_Fixed
    linearVertAdvance: c_long, // FT_Fixed
    advance: FT_Vector,
    format: c_uint, // FT_Glyph_Format (enum, 4 байта)
    bitmap: FT_Bitmap,
    bitmap_left: c_int,
    bitmap_top: c_int,
    outline: FT_Outline,
    num_subglyphs: c_uint,
    subglyphs: *mut c_void, // FT_SubGlyph
    control_data: *mut c_void,
    control_len: c_long,
    lsb_delta: c_long,
    rsb_delta: c_long,
    other: *mut c_void,
    internal: *mut c_void, // FT_Slot_Internal
}

/// C: `FT_FaceRec` (`freetype.h`) — префикс до `charmap` (дальше идёт
/// приватная часть библиотеки; порт читает только `bbox`/`glyph`/`size`).
#[repr(C)]
struct FT_FaceRec {
    num_faces: c_long,
    face_index: c_long,
    face_flags: c_long,
    style_flags: c_long,
    num_glyphs: c_long,
    family_name: *mut c_char,
    style_name: *mut c_char,
    num_fixed_sizes: c_int,
    available_sizes: *mut c_void, // FT_Bitmap_Size*
    num_charmaps: c_int,
    charmaps: *mut *mut c_void, // FT_CharMap*
    generic: FT_Generic,
    bbox: FT_BBox,
    units_per_EM: c_ushort,
    ascender: c_short,
    descender: c_short,
    height: c_short,
    max_advance_width: c_short,
    max_advance_height: c_short,
    underline_position: c_short,
    underline_thickness: c_short,
    glyph: *mut FT_GlyphSlotRec,
    size: *mut FT_SizeRec,
    charmap: *mut c_void, // FT_CharMap
}

/// C: `FT_Library = FT_LibraryRec*` — непрозрачный хэндл (структура
/// приватна в библиотеке), поэтому голый `*mut c_void`.
type FT_Library = *mut c_void;
/// C: `FT_Face = FT_FaceRec*`.
type FT_Face = *mut FT_FaceRec;

#[link(name = "freetype")]
extern "C" {
    fn FT_Init_FreeType(alibrary: *mut FT_Library) -> FtError;
    fn FT_Done_FreeType(library: FT_Library) -> FtError;
    fn FT_New_Face(
        library: FT_Library,
        filepathname: *const c_char,
        face_index: c_long,
        aface: *mut FT_Face,
    ) -> FtError;
    fn FT_New_Memory_Face(
        library: FT_Library,
        file_base: *const c_uchar,
        file_size: c_long,
        face_index: c_long,
        aface: *mut FT_Face,
    ) -> FtError;
    fn FT_Done_Face(face: FT_Face) -> FtError;
    fn FT_Set_Pixel_Sizes(face: FT_Face, pixel_width: c_uint, pixel_height: c_uint) -> FtError;
    fn FT_Load_Glyph(face: FT_Face, glyph_index: c_uint, load_flags: c_int) -> FtError;
    fn FT_Load_Char(face: FT_Face, char_code: c_ulong, load_flags: c_int) -> FtError;
    fn FT_Get_Char_Index(face: FT_Face, charcode: c_ulong) -> c_uint;
}

/// RAII-обёртка над `FT_Library`: `FT_Done_FreeType` в Drop. Живёт в
/// `Arc` и в бэкенде, и в каждом [`FtFaceHandle`] — библиотека умирает
/// только после последнего фейса (C-аналог — статичный `m_Library`,
/// который вообще никогда не освобождался).
struct FtLibraryInner {
    library: FT_Library,
}

impl Drop for FtLibraryInner {
    fn drop(&mut self) {
        if !self.library.is_null() {
            unsafe {
                FT_Done_FreeType(self.library);
            }
            self.library = std::ptr::null_mut();
        }
    }
}

/// Хэндл фейса `FreeTypeApi::Face` для [`RealFreeType`]: Drop вызывает
/// `FT_Done_Face` (тело Drop выполняется ДО дропа полей, т.е. пока `Arc`
/// библиотеки ещё жив). В C++ фейс утекал при повторном `Create` — здесь
/// старый фейс освобождается дропом `Option<Face>` в `create`.
pub struct FtFaceHandle {
    face: FT_Face,
    _library: Arc<FtLibraryInner>,
}

impl Drop for FtFaceHandle {
    fn drop(&mut self) {
        if !self.face.is_null() {
            unsafe {
                FT_Done_Face(self.face);
            }
            self.face = std::ptr::null_mut();
        }
    }
}

/// Реальный FreeType-бэкенд поверх `libfreetype` (без крейтов).
///
/// `FT_Init_FreeType` вызывается в [`new`](Self::new) (аналог статика
/// `CFreeTypeFont::m_Library` из C++). Если инициализация не удалась,
/// конструктор НЕ паникует: код ошибки запоминается
/// ([`init_error`](Self::init_error)), а [`new_face`](FreeTypeApi::new_face)/
/// [`new_memory_face`](Self::new_memory_face) отдают graceful
/// `Err(that_code)` — headless/битая среда переживается без падений.
/// Чтения с null-фейса (битый хэндл) тоже безопасны: нули/`Err`, как
/// безопасные расхождения порта с C (там был бы UB/crash).
pub struct RealFreeType {
    library: Option<Arc<FtLibraryInner>>,
    init_error: Option<FtError>,
}

impl RealFreeType {
    /// C-аналог: `FT_Init_FreeType(&m_Library)` — только сейчас она
    /// инициализируется в конструкторе, а не статиком при первом `Create`
    /// (в C++ `FT_New_Face(m_Library=null, …)` вообще полагался на то, что
    /// кто-то до этого вызвал `FT_Init_FreeType` снаружи).
    pub fn new() -> Self {
        let mut library: FT_Library = std::ptr::null_mut();
        let err = unsafe { FT_Init_FreeType(&mut library) };
        if err != 0 || library.is_null() {
            RealFreeType {
                library: None,
                init_error: Some(if err != 0 { err } else { FT_ERR_INVALID_LIBRARY_HANDLE }),
            }
        } else {
            RealFreeType {
                library: Some(Arc::new(FtLibraryInner { library })),
                init_error: None,
            }
        }
    }

    /// Удалась ли `FT_Init_FreeType`.
    pub fn is_initialized(&self) -> bool {
        self.library.is_some()
    }

    /// Код ошибки `FT_Init_FreeType`, если инициализация не удалась.
    pub fn init_error(&self) -> Option<FtError> {
        self.init_error
    }

    fn library_handle(&self) -> Result<Arc<FtLibraryInner>, FtError> {
        self.library
            .clone()
            .ok_or_else(|| self.init_error.unwrap_or(FT_ERR_INVALID_LIBRARY_HANDLE))
    }

    /// C: `FT_New_Memory_Face(lib, data, len, face_index, &face)` —
    /// фейс из памяти (в трейтовом [`new_face`](FreeTypeApi::new_face)
    /// только путейный вариант, как в C++ `FT_New_Face`).
    pub fn new_memory_face(&self, data: &[u8], face_index: i32) -> Result<FtFaceHandle, FtError> {
        let library = self.library_handle()?;
        if data.is_empty() {
            return Err(FT_ERR_INVALID_ARGUMENT);
        }
        let mut face: FT_Face = std::ptr::null_mut();
        let err = unsafe {
            FT_New_Memory_Face(
                library.library,
                data.as_ptr(),
                data.len() as c_long,
                face_index as c_long,
                &mut face,
            )
        };
        if err != 0 || face.is_null() {
            return Err(if err != 0 { err } else { FT_ERR_INVALID_HANDLE });
        }
        Ok(FtFaceHandle {
            face,
            _library: library,
        })
    }
}

impl Default for RealFreeType {
    fn default() -> Self {
        Self::new()
    }
}

impl FreeTypeApi for RealFreeType {
    type Face = FtFaceHandle;

    fn new_face(&self, path: &str, face_index: i32) -> Result<FtFaceHandle, FtError> {
        let library = self.library_handle()?;
        let c_path = CString::new(path).map_err(|_| FT_ERR_INVALID_ARGUMENT)?;
        let mut face: FT_Face = std::ptr::null_mut();
        let err = unsafe {
            FT_New_Face(
                library.library,
                c_path.as_ptr(),
                face_index as c_long,
                &mut face,
            )
        };
        if err != 0 || face.is_null() {
            return Err(if err != 0 { err } else { FT_ERR_INVALID_HANDLE });
        }
        Ok(FtFaceHandle {
            face,
            _library: library,
        })
    }

    fn set_pixel_sizes(&self, face: &FtFaceHandle, pixel_width: u32, pixel_height: u32) -> FtError {
        if face.face.is_null() {
            return FT_ERR_INVALID_HANDLE;
        }
        unsafe { FT_Set_Pixel_Sizes(face.face, pixel_width, pixel_height) }
    }

    fn face_metrics(&self, face: &FtFaceHandle) -> FtFaceMetrics {
        if face.face.is_null() {
            return FtFaceMetrics::default();
        }
        let size = unsafe { (*face.face).size };
        if size.is_null() {
            return FtFaceMetrics::default();
        }
        let m = unsafe { &(*size).metrics };
        FtFaceMetrics {
            ascender: m.ascender as i32,
            height: m.height as i32,
            max_advance: m.max_advance as i32,
        }
    }

    fn face_bbox_x_max(&self, face: &FtFaceHandle) -> i32 {
        if face.face.is_null() {
            0
        } else {
            unsafe { (*face.face).bbox.xMax as i32 }
        }
    }

    fn get_char_index(&self, face: &FtFaceHandle, ch: i32) -> FtUInt {
        if face.face.is_null() {
            0
        } else {
            // C: int ch молча конвертируется в FT_ULong — повторяем как есть.
            unsafe { FT_Get_Char_Index(face.face, ch as c_ulong) }
        }
    }

    fn load_char(&self, face: &FtFaceHandle, ch: i32, load_flags: u32) -> Result<FtGlyphMetrics, FtError> {
        if face.face.is_null() {
            return Err(FT_ERR_INVALID_HANDLE);
        }
        let err = unsafe { FT_Load_Char(face.face, ch as c_ulong, load_flags as c_int) };
        if err != 0 {
            return Err(err);
        }
        let slot = unsafe { (*face.face).glyph };
        if slot.is_null() {
            return Err(FT_ERR_INVALID_HANDLE);
        }
        let m = unsafe { &(*slot).metrics };
        Ok(FtGlyphMetrics {
            hori_bearing_x: m.horiBearingX as i32,
            width: m.width as i32,
            hori_advance: m.horiAdvance as i32,
        })
    }

    fn load_glyph_rendered(
        &self,
        face: &FtFaceHandle,
        glyph_index: u32,
        load_flags: u32,
    ) -> Result<FtGlyphSlot, FtError> {
        if face.face.is_null() {
            return Err(FT_ERR_INVALID_HANDLE);
        }
        let err = unsafe { FT_Load_Glyph(face.face, glyph_index, load_flags as c_int) };
        if err != 0 {
            return Err(err);
        }
        let slot_ptr = unsafe { (*face.face).glyph };
        if slot_ptr.is_null() {
            return Err(FT_ERR_INVALID_HANDLE);
        }
        let slot = unsafe { &*slot_ptr };
        let m = &slot.metrics;

        // Битмап: C++ молча предполагал `pitch == width` и top-down строки.
        // Нормализуем честно: шаг между строками — `pitch` (может быть с
        // паддингом и может быть отрицательным = bottom-up), в снапшот
        // идёт плотный top-down `width × rows`, как ждёт `blit_glyph`.
        let w = slot.bitmap.width as usize;
        let h = slot.bitmap.rows as usize;
        let total = w.checked_mul(h).ok_or(FT_ERR_INVALID_ARGUMENT)?;
        let mut buffer = vec![0u8; total];
        if !slot.bitmap.buffer.is_null() && w > 0 && h > 0 {
            let pitch = slot.bitmap.pitch as isize;
            let abs_pitch = pitch.unsigned_abs();
            for r in 0..h {
                let src_row = if pitch < 0 { h - 1 - r } else { r };
                unsafe {
                    let src = slot.bitmap.buffer.add(src_row * abs_pitch);
                    std::ptr::copy_nonoverlapping(src, buffer.as_mut_ptr().add(r * w), w);
                }
            }
        }

        Ok(FtGlyphSlot {
            metrics: FtGlyphMetrics {
                hori_bearing_x: m.horiBearingX as i32,
                width: m.width as i32,
                hori_advance: m.horiAdvance as i32,
            },
            bitmap: FtBitmap {
                width: slot.bitmap.width as i32,
                rows: slot.bitmap.rows as i32,
                buffer,
            },
            bitmap_left: slot.bitmap_left,
            bitmap_top: slot.bitmap_top,
        })
    }
}

// =====================================================================
// FontConfig: паттерн (FontMatch) + трейт бэкенда (нейтральные дефолты)
// =====================================================================

/// C: `FC_SLANT_ROMAN = 0` (`fontconfig.h`).
pub const FC_SLANT_ROMAN: i32 = 0;
/// C: `FC_SLANT_ITALIC = 100` (`fontconfig.h`).
pub const FC_SLANT_ITALIC: i32 = 100;
/// C: `FC_SLANT_OBLIQUE = 110` (`fontconfig.h`); в паре не используется,
/// оставлен для полноты семантики наклона.
pub const FC_SLANT_OBLIQUE: i32 = 110;

/// Вес FontConfig из веса шрифта: C `int nFcWeight = weight / 5;`
/// (`FreeTypeFont.cpp:93`), целочисленное деление с усечением к нулю
/// (как в C и в Rust для `i32`).
pub fn fc_weight_from_weight(weight: i32) -> i32 {
    weight / 5
}

/// Наклон из флагов: C `slant = FC_SLANT_ROMAN; if (flags & FONT_ITALIC)
/// slant = FC_SLANT_ITALIC;` (`FreeTypeFont.cpp:102-104`).
pub fn slant_from_flags(flags: i32) -> i32 {
    if flags & FONT_ITALIC != 0 {
        FC_SLANT_ITALIC
    } else {
        FC_SLANT_ROMAN
    }
}

/// Снапшот FontConfig-паттерна, строящегося в `FontMatch`
/// (`FreeTypeFont.cpp:50-89`): тройки `FC_FAMILY`/`FC_WEIGHT`/`FC_SLANT`
/// (C-вариантная `FontMatch(...)` с `va_list` в Rust — обычная структура).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FcPatternSpec {
    /// C: `FC_FAMILY` (слаг `family`).
    pub family: String,
    /// C: `FC_WEIGHT`, уже `weight / 5`.
    pub weight: i32,
    /// C: `FC_SLANT` (`FC_SLANT_ROMAN`/`FC_SLANT_ITALIC`).
    pub slant: i32,
}

/// `FontMatch(FC_FAMILY, …, FC_WEIGHT, …, FC_SLANT, …, NULL)` без
/// varargs: чистая сборка спеки (`FreeTypeFont.cpp:106-110`).
pub fn font_match_spec(name: &str, fc_weight: i32, slant: i32) -> FcPatternSpec {
    FcPatternSpec {
        family: name.to_owned(),
        weight: fc_weight,
        slant,
    }
}

/// FontConfig C API за трейтом; дефолты нейтральны (`false`/`None`,
/// см. [`FreeTypeApi`]).
pub trait FontConfigApi {
    /// C: `FcInit()`; `false` = инициализация не удалась.
    fn init(&self) -> bool {
        false
    }

    /// C: `FcConfigSubstitute` + `FcDefaultSubstitute` + `FcFontMatch` +
    /// `FcPatternGetString(pattern, "file", 0, &filename)`
    /// (`FreeTypeFont.cpp:81-119`). `None` = паттерн не сматчился или поля
    /// `file` нет.
    fn match_font_file(&self, _pattern: &FcPatternSpec) -> Option<String> {
        None
    }
}

/// Заглушка FontConfig: методы — нейтральные дефолты трейта (`false`/`None`).
pub struct UnimplementedFontConfig;

impl FontConfigApi for UnimplementedFontConfig {}

// =====================================================================
// REALIZATION: реальный FontConfig FFI (libfontconfig, без крейтов)
// =====================================================================
//
// Дословно C++ `FontMatch` + `FindFontDataFile` (FreeTypeFont.cpp:50-126):
// `FcPatternCreate` → `FcPatternAddString("family")` +
// `FcPatternAddInteger("weight")` + `FcPatternAddInteger("slant")` →
// `FcConfigSubstitute(NULL, p, FcMatchPattern)` → `FcDefaultSubstitute(p)` →
// `FcFontMatch(NULL, p, &result)` → `FcPatternGetString(m, "file", 0, &s)` →
// `FcPatternDestroy` обоих паттернов. `FcNameParse`/`FcParseName` трейту не
// нужны: [`FcPatternSpec`] уже разложена по полям. Сигнатуры —
// /usr/include/fontconfig/fontconfig.h (`FcBool = int`, `FcResult = enum/int`).

/// C: `struct _FcPattern` — непрозрачный хэндл паттерна, поэтому
/// голый `*const/*mut c_void` в сигнатурах (алиас — только для читаемости).
type FcPatternPtr = *mut c_void;

/// C: `FcMatchPattern = 0` (`fontconfig.h`, enum `_FcMatchKind`).
const FC_MATCH_PATTERN: c_int = 0;

/// C: имена объектов паттерна (`FC_FAMILY`/`FC_WEIGHT`/`FC_SLANT`/`FC_FILE`).
const FC_FAMILY_OBJ: &[u8] = b"family\0";
const FC_WEIGHT_OBJ: &[u8] = b"weight\0";
const FC_SLANT_OBJ: &[u8] = b"slant\0";
const FC_FILE_OBJ: &[u8] = b"file\0";

#[link(name = "fontconfig")]
extern "C" {
    fn FcInit() -> c_int; // FcBool
    fn FcPatternCreate() -> FcPatternPtr;
    fn FcPatternDestroy(p: FcPatternPtr);
    fn FcPatternAddString(p: FcPatternPtr, object: *const c_char, s: *const c_uchar) -> c_int;
    fn FcPatternAddInteger(p: FcPatternPtr, object: *const c_char, i: c_int) -> c_int;
    fn FcConfigSubstitute(config: *mut c_void, p: FcPatternPtr, kind: c_int) -> c_int;
    fn FcDefaultSubstitute(p: FcPatternPtr);
    fn FcFontMatch(config: *mut c_void, p: FcPatternPtr, result: *mut c_int) -> FcPatternPtr;
    fn FcPatternGetString(
        p: *const c_void,
        object: *const c_char,
        n: c_int,
        s: *mut *mut c_uchar,
    ) -> c_int; // FcResult: 0 = FcResultMatch
}

/// Реальный FontConfig-бэкенд поверх `libfontconfig` (без крейтов).
/// Stateless: `FcInit` идемпотентна и дёргается и в
/// [`init`](FontConfigApi::init), и внутри
/// [`match_font_file`](FontConfigApi::match_font_file) (C++ зовёт её в
/// `FindFontDataFile` перед `FontMatch`; дубликат безопасен).
pub struct RealFontConfig;

impl RealFontConfig {
    pub fn new() -> Self {
        RealFontConfig
    }
}

impl Default for RealFontConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl FontConfigApi for RealFontConfig {
    fn init(&self) -> bool {
        (unsafe { FcInit() }) != 0
    }

    fn match_font_file(&self, pattern: &FcPatternSpec) -> Option<String> {
        if (unsafe { FcInit() }) == 0 {
            return None;
        }
        let pat = unsafe { FcPatternCreate() };
        if pat.is_null() {
            return None;
        }

        // Тело под labelled-блоком: любой ранний выход — после уничтожения
        // входного паттерна ниже (match-паттерн уничтожается на месте).
        let matched: Option<String> = 'body: {
            let family = match CString::new(pattern.family.as_str()) {
                Ok(f) => f,
                Err(_) => break 'body None,
            };
            let added = unsafe {
                FcPatternAddString(pat, FC_FAMILY_OBJ.as_ptr() as *const c_char, family.as_ptr() as *const c_uchar) != 0
                    && FcPatternAddInteger(pat, FC_WEIGHT_OBJ.as_ptr() as *const c_char, pattern.weight) != 0
                    && FcPatternAddInteger(pat, FC_SLANT_OBJ.as_ptr() as *const c_char, pattern.slant) != 0
            };
            if !added {
                break 'body None;
            }
            unsafe {
                FcConfigSubstitute(std::ptr::null_mut(), pat, FC_MATCH_PATTERN);
                FcDefaultSubstitute(pat);
            }
            let mut result: c_int = 0;
            let m = unsafe { FcFontMatch(std::ptr::null_mut(), pat, &mut result) };
            if m.is_null() {
                break 'body None;
            }
            let file = unsafe {
                let mut s: *mut c_uchar = std::ptr::null_mut();
                // C++ результат FcResult не проверяет, только сам вызов
                // (`if (!FcPatternGetString(...)) bRet = true`); повторяем:
                // успех = rc == FcResultMatch (0) и не-null строка.
                if FcPatternGetString(m, FC_FILE_OBJ.as_ptr() as *const c_char, 0, &mut s) == 0
                    && !s.is_null()
                {
                    Some(
                        std::ffi::CStr::from_ptr(s as *const c_char)
                            .to_string_lossy()
                            .into_owned(),
                    )
                } else {
                    None
                }
            };
            unsafe {
                FcPatternDestroy(m);
            }
            file
        };

        unsafe {
            FcPatternDestroy(pat);
        }
        matched
    }
}

// =====================================================================
// GlyphEffects: вызовы Apply* из CBaseFont (BaseFontBackend.cpp)
// =====================================================================

/// Пост-обработка глифа. В оригинале это защищённые методы базы
/// (`CBaseFont::ApplyBlur/ApplyOutline/ApplyScanline/ApplyStrikeout`),
/// вызываемые из `GetCharRGBA` (строки 231–234) — их тела в пару
/// `FreeTypeFont.*` НЕ входят и здесь заменены пустыми дефолтами;
/// интегратор подставляет реальную базу. Порядок и аргументы — как в C
/// (включая `ApplyOutline(Point(xstart, ystart), …)`).
pub trait GlyphEffects: Default {
    /// C: `ApplyBlur(sz, rgba)`.
    fn apply_blur(&self, _sz: Size, _rgba: &mut [u8]) {}
    /// C: `ApplyOutline(Point(xstart, ystart), sz, rgba)`.
    fn apply_outline(&self, _pt: Point, _sz: Size, _rgba: &mut [u8]) {}
    /// C: `ApplyScanline(sz, rgba)`.
    fn apply_scanline(&self, _sz: Size, _rgba: &mut [u8]) {}
    /// C: `ApplyStrikeout(sz, rgba)`.
    fn apply_strikeout(&self, _sz: Size, _rgba: &mut [u8]) {}
}

/// Эффекты-пустышки по умолчанию (ничего не делают).
#[derive(Default)]
pub struct NoGlyphEffects;

impl GlyphEffects for NoGlyphEffects {}

// =====================================================================
// Фиксированные char-буферы (m_szName[32], m_szRealFontFile[4096])
// =====================================================================

/// Копия в фиксированный буфер с NUL-терминацией в пределах `dst`
/// (семантика `Q_strncpy(dst, src, len)`: не более `len-1` байт + `\0`).
/// Режет по байтам, как C (может разрезать UTF-8 на границе — читатели
/// ниже используют lossy-конверсию).
fn copy_to_fixed(dst: &mut [u8], src: &str) {
    if dst.is_empty() {
        return;
    }
    let bytes = src.as_bytes();
    let n = bytes.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&bytes[..n]);
    dst[n] = 0;
}

/// Строка из фиксированного буфера: до первого NUL, lossy.
fn fixed_to_string(buf: &[u8]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

// =====================================================================
// Клиппинг и блит глифа (GetCharRGBA, FreeTypeFont.cpp:186-229)
// =====================================================================

/// Результат клиппинга одного глифа в холст `sz`. Поля — промежуточные
/// величины оригинала; `draw_w`/`draw_h` — то, что C пишет в `drawSize`
/// (строки 228–229), включая возможные отрицательные значения при полном
/// клиппе (C-к quirk сохранена).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphClip {
    /// C: `pushDown = m_iAscent - slot->bitmap_top`.
    pub push_down: i32,
    /// C: `pushLeft = slot->bitmap_left`.
    pub push_left: i32,
    /// Первая рисуемая колонка источника (C: `xstart`, строка 194-196).
    pub xstart: i32,
    /// Первая рисуемая строка источника (C: `ystart`, строка 190-192).
    pub ystart: i32,
    /// Граница справа источника (C: `xend`, строка 202-204).
    pub xend: i32,
    /// Граница снизу источника (C: `yend`, строка 198-200).
    pub yend: i32,
    /// C: `drawSize.w = xend - xstart + blur*2 + outline*2`.
    pub draw_w: i32,
    /// C: `drawSize.h = yend - ystart + blur*2 + outline*2`.
    pub draw_h: i32,
}

/// Чистый клиппинг из `GetCharRGBA` (строки 186–229): источник — битмап
/// `bitmap_width × bitmap_rows`, холст — `sz` (размер временного буфера
/// глифа из `UploadGlyphsForRanges`), глиф размещается с учётом
/// `ascent`/`bitmap_top`/`bitmap_left`, рамка `blur+outline` добавляется
/// только к `drawSize`.
pub fn glyph_clip(
    ascent: i32,
    bitmap_left: i32,
    bitmap_top: i32,
    bitmap_width: i32,
    bitmap_rows: i32,
    sz: Size,
    blur: i32,
    outline_size: i32,
) -> GlyphClip {
    let push_down = ascent - bitmap_top;
    let push_left = bitmap_left;

    let mut ystart = 0;
    if push_down < 0 {
        ystart = -push_down;
    }
    let mut xstart = 0;
    if push_left < 0 {
        xstart = -push_left;
    }

    let mut yend = bitmap_rows;
    if push_down + yend > sz.h {
        yend += sz.h - (push_down + yend);
    }
    let mut xend = bitmap_width;
    if push_left + xend > sz.w {
        xend += sz.w - (push_left + xend);
    }

    GlyphClip {
        push_down,
        push_left,
        xstart,
        ystart,
        xend,
        yend,
        draw_w: xend - xstart + blur * 2 + outline_size * 2,
        draw_h: yend - ystart + blur * 2 + outline_size * 2,
    }
}

/// Блит глифа в RGBA-холст, строки 206–226 оригинала: для каждого пикселя
/// клипа пишется `PackRGBA(255,255,255,alpha)` при `alpha > 0` и нуль при
/// `alpha == 0` (перезапись, не пропуск). Назначение — строка
/// `j + push_down`, колонка `i + blur_plus_outline` (C: `dst` сдвигается
/// на `4 * sz.w * (ystart + pushDown)`, затем `xdst` — ещё на
/// `4 * (m_iBlur + m_iOutlineSize)`; `pushLeft` в назначение НЕ входит —
/// глиф слева обрезается только со стороны источника).
///
/// Безопасность (расхождение с C, намеренное): выходы за `rgba` или
/// источника пропускаются вместо UB; при `bitmap_width <= 0` — no-op.
pub fn blit_glyph(
    bitmap: &[u8],
    bitmap_width: i32,
    clip: &GlyphClip,
    sz: Size,
    blur_plus_outline: i32,
    rgba: &mut [u8],
) {
    if bitmap_width <= 0 || sz.w <= 0 || sz.h <= 0 {
        return;
    }
    for j in clip.ystart..clip.yend {
        for i in clip.xstart..clip.xend {
            let src_idx = j * bitmap_width + i;
            if src_idx < 0 {
                continue;
            }
            let alpha = match bitmap.get(src_idx as usize) {
                Some(&v) => v,
                None => continue,
            };
            let dst_x = i + blur_plus_outline;
            let dst_y = j + clip.push_down;
            if dst_x < 0 || dst_y < 0 || dst_x >= sz.w || dst_y >= sz.h {
                continue;
            }
            let dst_idx = ((dst_y * sz.w + dst_x) * 4) as usize;
            if dst_idx + 4 > rgba.len() {
                continue;
            }
            if alpha > 0 {
                let px = pack_rgba(0xFF, 0xFF, 0xFF, alpha as u32);
                rgba[dst_idx..dst_idx + 4].copy_from_slice(&px.to_le_bytes());
            } else {
                rgba[dst_idx..dst_idx + 4].copy_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
}

// =====================================================================
// CFreeTypeFont (FreeTypeFont.h:44-68, FreeTypeFont.cpp целиком)
// =====================================================================

/// Порт `CFreeTypeFont`. Бэкенды — параметрами типа (`FT`/`FC`/`E`
/// трейты выше), кэш ABC — `BTreeMap<ch, abc_t>` вместо
/// `CUtlRBTree<abc_t,int> m_ABCCache`, фейс — `Option<FT::Face>` вместо
/// сырого `FT_Face`, файл шрифта — `[u8; 4096]` как `m_szRealFontFile`.
/// Поля базы `CBaseFont` (integrator: dedup, `BaseFontBackend.h:81-96`)
/// лежат прямо здесь — отдельного класса базы в этой паре нет.
pub struct CFreeTypeFont<FT: FreeTypeApi, FC: FontConfigApi, E: GlyphEffects = NoGlyphEffects> {
    ft: FT,
    fc: FC,
    effects: E,

    abc_cache: BTreeMap<i32, abc_t>,
    face: Option<FT::Face>,
    real_font_file: [u8; 4096],

    // --- integrator: dedup — поля CBaseFont (BaseFontBackend.h:81-96) ---
    name_buf: [u8; 32],
    tall: i32,
    weight: i32,
    flags: i32,
    height: i32,
    max_char_width: i32,
    ascent: i32,
    blur: i32,
    brighten: f32,
    scanline_offset: i32,
    scanline_scale: f32,
    outline_size: i32,
}

impl<FT: FreeTypeApi, FC: FontConfigApi, E: GlyphEffects> CFreeTypeFont<FT, FC, E> {
    /// C: `CFreeTypeFont()` (строки 29–33): нулевая база + пустой кэш, без фейса.
    pub fn new(ft: FT, fc: FC) -> Self {
        CFreeTypeFont {
            ft,
            fc,
            effects: E::default(),
            abc_cache: BTreeMap::new(),
            face: None,
            real_font_file: [0; 4096],
            name_buf: [0; 32],
            tall: 0,
            weight: 0,
            flags: 0,
            height: 0,
            max_char_width: 0,
            ascent: 0,
            blur: 0,
            brighten: 0.0,
            scanline_offset: 0,
            scanline_scale: 0.0,
            outline_size: 0,
        }
    }

    /// Конструктор с явными эффектами (C++-аналога нет — база была частью объекта).
    pub fn with_effects(ft: FT, fc: FC, effects: E) -> Self {
        let mut font = Self::new(ft, fc);
        font.effects = effects;
        font
    }

    // --- геттеры полей базы (BaseFontBackend.h:55-62), integrator: dedup ---

    /// C: `GetName()` — имя из фикс. буфера (до первого NUL, lossy).
    pub fn name(&self) -> String {
        fixed_to_string(&self.name_buf)
    }
    /// C: `GetTall()`.
    pub fn tall(&self) -> i32 {
        self.tall
    }
    /// C: `GetWeight()`.
    pub fn weight(&self) -> i32 {
        self.weight
    }
    /// C: `GetFlags()`.
    pub fn flags(&self) -> i32 {
        self.flags
    }
    /// C: `GetAscent()`.
    pub fn ascent(&self) -> i32 {
        self.ascent
    }
    /// C: `GetMaxCharWidth()`.
    pub fn max_char_width(&self) -> i32 {
        self.max_char_width
    }
    /// C: `GetEfxOffset() = m_iBlur + m_iOutlineSize`.
    pub fn efx_offset(&self) -> i32 {
        self.blur + self.outline_size
    }
    /// C: `GetHeight() = m_iHeight + GetEfxOffset()`.
    pub fn get_height(&self) -> i32 {
        self.height + self.efx_offset()
    }
    /// C: `m_iHeight` без эффекта (в C прямого геттера нет).
    pub fn base_height(&self) -> i32 {
        self.height
    }
    /// C: `m_iBlur` (геттера в C нет; поле базы).
    pub fn blur(&self) -> i32 {
        self.blur
    }
    /// C: `m_fBrighten` (геттера в C нет; поле базы).
    pub fn brighten(&self) -> f32 {
        self.brighten
    }
    /// C: `m_iOutlineSize` (геттера в C нет; поле базы).
    pub fn outline_size(&self) -> i32 {
        self.outline_size
    }
    /// C: `m_iScanlineOffset` (геттера в C нет; поле базы).
    pub fn scanline_offset(&self) -> i32 {
        self.scanline_offset
    }
    /// C: `m_fScanlineScale` (геттера в C нет; поле базы).
    pub fn scanline_scale(&self) -> f32 {
        self.scanline_scale
    }

    /// Поиск файла шрифта по FontConfig (`FindFontDataFile`,
    /// `FreeTypeFont.cpp:91-126`). Параметр `tall` в C не используется
    /// (вес берётся напрямую); `data_file` получает обрезанную копию
    /// пути + NUL (как `Q_strncpy(…, dataFileChars)`). При `false`
    /// содержимое `data_file` не трогается, кроме как не пишется вообще.
    fn find_font_data_file(
        &self,
        name: &str,
        tall: i32,
        weight: i32,
        flags: i32,
        data_file: &mut [u8],
    ) -> bool {
        find_font_data_file_with(&self.fc, name, tall, weight, flags, data_file)
    }

    /// C: `Create(...)` (строки 128–162), порядок действий и побочные
    /// эффекты дословно: поля выставляются первыми; при провале поиска
    /// файла имя очищается (`m_szName[0] = 0`) и возвращается `false`;
    /// при провале `FT_New_Face` имя НЕ очищается, фейс сбрасывается
    /// (в C `FT_New_Face` при ошибке зануляет `*aface`; старый фейс C-кодом
    /// не освобождался — утечка в оригинале здесь не повторяется).
    /// Результат `FT_Set_Pixel_Sizes` игнорируется, как в C.
    pub fn create(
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
        copy_to_fixed(&mut self.name_buf, name);
        self.tall = tall;
        self.weight = weight;
        self.flags = flags;
        self.blur = blur;
        self.brighten = brighten;
        self.outline_size = outline_size;
        self.scanline_offset = scanline_offset;
        self.scanline_scale = scanline_scale;

        if !find_font_data_file_with(
            &self.fc,
            name,
            tall,
            weight,
            flags,
            &mut self.real_font_file,
        ) {
            // C: Con_DPrintf("Unable to find font named %s\n", name); — в порту без лога.
            self.name_buf[0] = 0;
            return false;
        }

        let path = fixed_to_string(&self.real_font_file);
        let face = match self.ft.new_face(&path, 0) {
            Ok(face) => face,
            Err(_) => {
                self.face = None;
                return false;
            }
        };

        let _ = self.ft.set_pixel_sizes(&face, 0, tall as u32);
        let metrics = self.ft.face_metrics(&face);
        self.ascent = pixel(metrics.ascender);
        self.height = pixel(metrics.height);
        self.max_char_width = pixel(metrics.max_advance);
        self.face = Some(face);
        true
    }

    /// C: `GetCharRGBA(ch, pt, sz, rgba, drawSize)` (строки 164–235).
    /// `pt` в C не используется (точка назначения — дело вызывающего
    /// атласа); параметр сохранён для сигнатурной верности.
    /// При отсутствии фейса или ошибке `FT_Load_Glyph`: ранний возврат,
    /// `draw_size` не изменяется (как C: `return` до записи в `drawSize`
    /// на строке 177). Перед загрузкой вызывается
    /// [`get_char_abc_widths`](Self::get_char_abc_widths) — как в C
    /// (строка 172, результат там не используется, важен кэш).
    pub fn get_char_rgba(
        &mut self,
        ch: i32,
        _pt: Point,
        sz: Size,
        rgba: &mut [u8],
        draw_size: &mut Size,
    ) {
        let mut a = 0;
        let mut b = 0;
        let mut c = 0;
        self.get_char_abc_widths(ch, &mut a, &mut b, &mut c);

        let face = match self.face.as_ref() {
            Some(face) => face,
            None => return,
        };
        let idx = self.ft.get_char_index(face, ch);
        let slot = match self.ft.load_glyph_rendered(
            face,
            idx,
            FT_LOAD_RENDER | FT_LOAD_TARGET_NORMAL,
        ) {
            Ok(slot) => slot,
            Err(_) => {
                // C: Con_DPrintf("Error in FT_Load_Glyph: %x\n", error); — без лога.
                return;
            }
        };

        let clip = glyph_clip(
            self.ascent,
            slot.bitmap_left,
            slot.bitmap_top,
            slot.bitmap.width,
            slot.bitmap.rows,
            sz,
            self.blur,
            self.outline_size,
        );
        blit_glyph(
            &slot.bitmap.buffer,
            slot.bitmap.width,
            &clip,
            sz,
            self.blur + self.outline_size,
            rgba,
        );

        draw_size.w = clip.draw_w;
        draw_size.h = clip.draw_h;

        self.effects.apply_blur(sz, rgba);
        self.effects.apply_outline(
            Point::new(clip.xstart, clip.ystart),
            sz,
            rgba,
        );
        self.effects.apply_scanline(sz, rgba);
        self.effects.apply_strikeout(sz, rgba);
    }

    /// C: `GetCharABCWidths(ch, a, b, c)` (строки 237–285): кэш ABC по
    /// коду символа; промах кэша — `FT_Load_Char`, при ошибке fallback
    /// `a=0, b=PIXEL(face->bbox.xMax), c=0`, затем корректировка
    /// blur/outline ([`adjust_abc_widths`]) и вставка в кэш.
    /// Расхождение с C (безопасность): без фейса — нули без кэша и без
    /// корректировки (в C был бы разыменованиемнулевой указатель).
    pub fn get_char_abc_widths(&mut self, ch: i32, a: &mut i32, b: &mut i32, c: &mut i32) {
        if let Some(cached) = self.abc_cache.get(&ch) {
            *a = cached.a;
            *b = cached.b;
            *c = cached.c;
            return;
        }

        let mut find = abc_t {
            ch,
            a: 0,
            b: 0,
            c: 0,
        };

        match self.face.as_ref() {
            None => {
                *a = 0;
                *b = 0;
                *c = 0;
                return;
            }
            Some(face) => match self.ft.load_char(face, ch, FT_LOAD_DEFAULT) {
                Err(_) => {
                    find.a = 0;
                    find.b = pixel(self.ft.face_bbox_x_max(face));
                    find.c = 0;
                }
                Ok(m) => {
                    find.a = pixel(m.hori_bearing_x);
                    find.b = pixel(m.width);
                    find.c = pixel(
                        m.hori_advance
                            .wrapping_sub(m.hori_bearing_x)
                            .wrapping_sub(m.width),
                    );
                }
            },
        }

        let (aa, bb, cc) =
            adjust_abc_widths(find.a, find.b, find.c, self.blur, self.outline_size);
        find.a = aa;
        find.b = bb;
        find.c = cc;

        *a = find.a;
        *b = find.b;
        *c = find.c;

        self.abc_cache.insert(ch, find);
    }

    /// C: `HasChar(ch)` (строки 287–290): `FT_Get_Char_Index(face, ch) != 0`.
    /// Без фейса — `false` (в C разыменование нулевого указателя).
    pub fn has_char(&self, ch: i32) -> bool {
        match self.face.as_ref() {
            Some(face) => self.ft.get_char_index(face, ch) != 0,
            None => false,
        }
    }

    /// Доступ к бэкендам/эффектам (интеграторские нужды; в C — глобалы).
    pub fn ft(&self) -> &FT {
        &self.ft
    }
    pub fn fc(&self) -> &FC {
        &self.fc
    }
    pub fn effects(&self) -> &E {
        &self.effects
    }
    /// Заполненный путь к файлу шрифта (`m_szRealFontFile`, строка из буфера).
    pub fn real_font_file(&self) -> String {
        fixed_to_string(&self.real_font_file)
    }
}

/// Тело `FindFontDataFile` отдельной функцией (нужно `create` для
/// дизъюнктных заимствований полей): C `FcInit()` → паттерн
/// `FC_FAMILY`/`FC_WEIGHT`/`FC_SLANT` → `FcFontMatch` → поле `"file"`.
/// `tall` не используется — как в C (параметр есть в сигнатуре оригинала).
fn find_font_data_file_with<FC: FontConfigApi>(
    fc: &FC,
    name: &str,
    _tall: i32,
    weight: i32,
    flags: i32,
    data_file: &mut [u8],
) -> bool {
    if !fc.init() {
        return false;
    }
    let spec = font_match_spec(name, fc_weight_from_weight(weight), slant_from_flags(flags));
    match fc.match_font_file(&spec) {
        Some(filename) => {
            copy_to_fixed(data_file, &filename);
            true
        }
        None => false,
    }
}

// =====================================================================
// Тесты: фейковые бэкенды, реальная логика поверх них
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    // --- фейковый FreeType ---

    #[derive(Clone)]
    struct FakeFt {
        metrics: FtFaceMetrics,
        bbox_x_max: i32,
        load_char_ok: bool,
        glyph_metrics: FtGlyphMetrics,
        slot: FtGlyphSlot,
        new_face_ok: bool,
        load_char_calls: Cell<i32>,
        last_pixel_height: Cell<u32>,
    }

    impl FakeFt {
        fn base() -> Self {
            FakeFt {
                metrics: FtFaceMetrics {
                    ascender: 512,    // PIXEL -> 8
                    height: 640,      // PIXEL -> 10
                    max_advance: 384, // PIXEL -> 6
                },
                bbox_x_max: 200, // PIXEL -> 4
                load_char_ok: true,
                glyph_metrics: FtGlyphMetrics {
                    hori_bearing_x: 64,  // PIXEL -> 1
                    width: 128,          // PIXEL -> 2
                    hori_advance: 192,   // c = PIXEL(192-64-128) = 0
                },
                slot: FtGlyphSlot::default(),
                new_face_ok: true,
                load_char_calls: Cell::new(0),
                last_pixel_height: Cell::new(0),
            }
        }
    }

    impl FreeTypeApi for FakeFt {
        type Face = u32;

        fn new_face(&self, _path: &str, _face_index: i32) -> Result<u32, FtError> {
            if self.new_face_ok {
                Ok(0)
            } else {
                Err(6) // произвольный FT_Error (FT_Err_Cannot_Open_Resource)
            }
        }
        fn set_pixel_sizes(&self, _face: &u32, _w: u32, h: u32) -> FtError {
            self.last_pixel_height.set(h);
            0
        }
        fn face_metrics(&self, _face: &u32) -> FtFaceMetrics {
            self.metrics
        }
        fn face_bbox_x_max(&self, _face: &u32) -> i32 {
            self.bbox_x_max
        }
        fn get_char_index(&self, _face: &u32, ch: i32) -> FtUInt {
            if ch == 65 {
                7
            } else {
                0
            }
        }
        fn load_char(&self, _face: &u32, _ch: i32, _flags: u32) -> Result<FtGlyphMetrics, FtError> {
            self.load_char_calls.set(self.load_char_calls.get() + 1);
            if self.load_char_ok {
                Ok(self.glyph_metrics)
            } else {
                Err(6)
            }
        }
        fn load_glyph_rendered(
            &self,
            _face: &u32,
            _idx: u32,
            _flags: u32,
        ) -> Result<FtGlyphSlot, FtError> {
            Ok(self.slot.clone())
        }
    }

    // --- фейковый FontConfig ---

    struct FakeFc {
        init_ok: bool,
        file: Option<String>,
        last_spec: RefCell<Option<FcPatternSpec>>,
    }

    impl FakeFc {
        fn base() -> Self {
            FakeFc {
                init_ok: true,
                file: Some("/tmp/Foo.ttf".to_owned()),
                last_spec: RefCell::new(None),
            }
        }
    }

    impl FontConfigApi for FakeFc {
        fn init(&self) -> bool {
            self.init_ok
        }
        fn match_font_file(&self, pattern: &FcPatternSpec) -> Option<String> {
            *self.last_spec.borrow_mut() = Some(pattern.clone());
            self.file.clone()
        }
    }

    type TestFont = CFreeTypeFont<FakeFt, FakeFc>;

    fn make_font(ft: FakeFt, fc: FakeFc) -> TestFont {
        CFreeTypeFont::new(ft, fc)
    }

    fn create_default(font: &mut TestFont) -> bool {
        font.create("Foo", 16, 400, 0, 1.0, 0, 0, 0.0, FONT_NONE)
    }

    // --- тесты ---

    #[test]
    fn pixel_rounds_up_including_negatives() {
        assert_eq!(pixel(0), 0);
        assert_eq!(pixel(1), 1);
        assert_eq!(pixel(63), 1);
        assert_eq!(pixel(64), 1);
        assert_eq!(pixel(65), 2);
        assert_eq!(pixel(128), 2);
        assert_eq!(pixel(512), 8);
        assert_eq!(pixel(-1), 0);
        // C PIXEL(-64) = ((-64+63) & -64)>>6 = (-1 & -64)>>6 = -64>>6 = -1
        // (арифметический сдвиг; ceil(-64/64) = -1, а не 0)
        assert_eq!(pixel(-64), -1);
        assert_eq!(pixel(-65), -1);
    }

    #[test]
    fn adjust_abc_widths_matches_c_quirks() {
        // без эффекта — тождество
        assert_eq!(adjust_abc_widths(10, 20, 30, 0, 0), (10, 20, 30));
        // blur=2, outline=3: a-=5, b+=5 (один раз!), c без изменений
        assert_eq!(adjust_abc_widths(10, 20, 30, 2, 3), (5, 25, 30));
        // C++:268-278: a=-3-(0+2)=-5 -> +2=-3; b=10+2=12; c=-1 <0 -> +2=1
        assert_eq!(adjust_abc_widths(-3, 10, -1, 0, 2), (-3, 12, 1));
        // при outline==0 компенсации нет
        assert_eq!(adjust_abc_widths(-3, 10, -1, 0, 0), (-3, 10, -1));
    }

    #[test]
    fn constants_match_system_headers() {
        assert_eq!(FT_LOAD_DEFAULT, 0);
        assert_eq!(FT_LOAD_RENDER, 1 << 2);
        assert_eq!(FT_LOAD_TARGET_NORMAL, 0);
        assert_eq!(FT_LOAD_RENDER | FT_LOAD_TARGET_NORMAL, 4);
        assert_eq!(FC_SLANT_ROMAN, 0);
        assert_eq!(FC_SLANT_ITALIC, 100);
        assert_eq!(fc_weight_from_weight(400), 80);
        assert_eq!(fc_weight_from_weight(401), 80);
        assert_eq!(fc_weight_from_weight(-401), -80);
        assert_eq!(slant_from_flags(FONT_ITALIC), FC_SLANT_ITALIC);
        assert_eq!(slant_from_flags(FONT_NONE), FC_SLANT_ROMAN);
        assert_eq!(slant_from_flags(FONT_ITALIC | FONT_STRIKEOUT), FC_SLANT_ITALIC);
    }

    #[test]
    fn pack_rgba_layout() {
        // PackRGBA(255,255,255,30) = 0x1EFFFFFF; LE-байты [255,255,255,30]
        let px = pack_rgba(255, 255, 255, 30);
        assert_eq!(px, 0x1EFF_FFFF);
        assert_eq!(px.to_le_bytes(), [255, 255, 255, 30]);
        assert_eq!(pack_rgba(1, 2, 3, 4), 0x0401_0203);
    }

    #[test]
    fn abc_t_ordered_by_ch_only() {
        let a = abc_t { ch: 2, a: 9, b: 9, c: 9 };
        let b = abc_t { ch: 5, a: 0, b: 0, c: 0 };
        let a2 = abc_t { ch: 2, a: 0, b: 0, c: 0 };
        assert!(a < b);
        assert_eq!(a, a2);
        assert_eq!(a.cmp(&a2), std::cmp::Ordering::Equal);
    }

    #[test]
    fn create_success_sets_metrics_and_spec() {
        let mut font = make_font(FakeFt::base(), FakeFc::base());
        assert!(font.create("Foo", 16, 400, 1, 0.5, 1, 2, 0.7, FONT_ITALIC));
        assert_eq!(font.name(), "Foo");
        assert_eq!(font.tall(), 16);
        assert_eq!(font.weight(), 400);
        assert_eq!(font.flags(), FONT_ITALIC);
        assert_eq!(font.ascent(), 8); // PIXEL(512)
        assert_eq!(font.base_height(), 10); // PIXEL(640)
        assert_eq!(font.max_char_width(), 6); // PIXEL(384)
        assert_eq!(font.efx_offset(), 2);
        assert_eq!(font.get_height(), 12);
        assert_eq!(font.real_font_file(), "/tmp/Foo.ttf");
        assert_eq!(font.ft().last_pixel_height.get(), 16);
        let spec = font.fc().last_spec.borrow().clone().unwrap();
        assert_eq!(
            spec,
            FcPatternSpec {
                family: "Foo".to_owned(),
                weight: 80,
                slant: FC_SLANT_ITALIC,
            }
        );
        assert!(font.has_char(65));
        assert!(!font.has_char(66));
    }

    #[test]
    fn create_find_fail_clears_name_but_keeps_fields() {
        let mut fc = FakeFc::base();
        fc.init_ok = false;
        let mut font = make_font(FakeFt::base(), fc);
        assert!(!font.create("Foo", 16, 400, 0, 1.0, 0, 0, 0.0, FONT_NONE));
        assert_eq!(font.name(), ""); // m_szName[0] = 0 в C
        assert_eq!(font.tall(), 16); // поля уже выставлены до поиска
        assert!(!font.has_char(65));
    }

    #[test]
    fn create_no_match_also_clears_name() {
        let mut fc = FakeFc::base();
        fc.file = None;
        let mut font = make_font(FakeFt::base(), fc);
        assert!(!create_default(&mut font));
        assert_eq!(font.name(), "");
    }

    #[test]
    fn create_new_face_fail_keeps_name() {
        let mut ft = FakeFt::base();
        ft.new_face_ok = false;
        let mut font = make_font(ft, FakeFc::base());
        assert!(!create_default(&mut font));
        assert_eq!(font.name(), "Foo"); // C имя не очищает на этом пути
        assert_eq!(font.real_font_file(), "/tmp/Foo.ttf");
        assert!(!font.has_char(65)); // фейса нет -> false (безопасное расхождение)
    }

    #[test]
    fn name_truncated_to_31_chars() {
        let mut font = make_font(FakeFt::base(), FakeFc::base());
        let long = "A".repeat(40);
        assert!(font.create(&long, 16, 400, 0, 1.0, 0, 0, 0.0, FONT_NONE));
        assert_eq!(font.name(), "A".repeat(31));
    }

    #[test]
    fn find_font_data_file_truncates_to_buffer() {
        let mut fc = FakeFc::base();
        fc.file = Some("123456789ABC".to_owned());
        let font = make_font(FakeFt::base(), fc);
        let mut buf = [0xAAu8; 8];
        assert!(font.find_font_data_file("Foo", 16, 400, FONT_NONE, &mut buf));
        assert_eq!(&buf[..8], b"1234567\0");
    }

    #[test]
    fn abc_widths_success_and_cache() {
        let mut font = make_font(FakeFt::base(), FakeFc::base());
        assert!(font.create("Foo", 16, 400, 1, 1.0, 1, 0, 0.0, FONT_NONE));
        let (mut a, mut b, mut c) = (0, 0, 0);
        font.get_char_abc_widths(65, &mut a, &mut b, &mut c);
        // raw: a=PIXEL(64)=1, b=PIXEL(128)=2, c=PIXEL(0)=0;
        // adjust(blur=1, outline=1): a=1-2=-1 -> +1 = 0; b=2+2=4; c=0
        assert_eq!((a, b, c), (0, 4, 0));
        assert_eq!(font.ft().load_char_calls.get(), 1);
        // второй вызов — из кэша, FT_Load_Char не дёргается
        let (mut a2, mut b2, mut c2) = (9, 9, 9);
        font.get_char_abc_widths(65, &mut a2, &mut b2, &mut c2);
        assert_eq!((a2, b2, c2), (0, 4, 0));
        assert_eq!(font.ft().load_char_calls.get(), 1);
    }

    #[test]
    fn abc_widths_load_error_falls_back_to_bbox() {
        let mut ft = FakeFt::base();
        ft.load_char_ok = false;
        let mut font = make_font(ft, FakeFc::base());
        assert!(create_default(&mut font));
        let (mut a, mut b, mut c) = (0, 0, 0);
        font.get_char_abc_widths(65, &mut a, &mut b, &mut c);
        // b = PIXEL(face->bbox.xMax=200) = 4, blur/outline = 0
        assert_eq!((a, b, c), (0, 4, 0));
    }

    #[test]
    fn abc_widths_without_face_are_zero() {
        let mut font = make_font(FakeFt::base(), FakeFc::base());
        let (mut a, mut b, mut c) = (9, 9, 9);
        font.get_char_abc_widths(65, &mut a, &mut b, &mut c);
        assert_eq!((a, b, c), (0, 0, 0));
        assert_eq!(font.ft().load_char_calls.get(), 0);
    }

    #[test]
    fn glyph_clip_matches_c_formulas() {
        // pushDown = 10-9 = 1, pushLeft = -1 -> xstart=1, ystart=0
        let clip = glyph_clip(10, -1, 9, 3, 2, Size::new(8, 8), 1, 1);
        assert_eq!(clip.push_down, 1);
        assert_eq!(clip.push_left, -1);
        assert_eq!((clip.xstart, clip.ystart, clip.xend, clip.yend), (1, 0, 3, 2));
        assert_eq!((clip.draw_w, clip.draw_h), (6, 6));

        // клип справа/снизу холстом 4x4
        let clip2 = glyph_clip(0, 0, 0, 10, 10, Size::new(4, 4), 0, 0);
        assert_eq!((clip2.xend, clip2.yend), (4, 4));
        assert_eq!((clip2.draw_w, clip2.draw_h), (4, 4));

        // отрицательный pushDown: ystart = -pushDown; draw_h может уйти в минус (C quirk)
        let clip3 = glyph_clip(5, 0, 8, 2, 2, Size::new(8, 8), 0, 0);
        assert_eq!(clip3.push_down, -3);
        assert_eq!(clip3.ystart, 3);
        assert_eq!(clip3.draw_h, -1);
    }

    #[test]
    fn get_char_rgba_blits_white_on_alpha_with_offset() {
        let mut ft = FakeFt::base();
        ft.metrics.ascender = 640; // ascent = 10
        ft.slot = FtGlyphSlot {
            metrics: FtGlyphMetrics::default(),
            bitmap: FtBitmap {
                width: 3,
                rows: 2,
                buffer: vec![10, 0, 30, 40, 50, 0],
            },
            bitmap_left: -1,
            bitmap_top: 9, // pushDown = 10-9 = 1
        };
        let mut font = make_font(ft, FakeFc::base());
        assert!(font.create("Foo", 16, 400, 1, 1.0, 1, 0, 0.0, FONT_NONE));

        let sz = Size::new(8, 8);
        let mut rgba = vec![7u8; (sz.w * sz.h * 4) as usize];
        let mut draw = Size::new(-1, -1);
        font.get_char_rgba(65, Point::new(0, 0), sz, &mut rgba, &mut draw);

        // клип: xstart=1..3, ystart=0..2, draw = 2+2+2 x 2+2+2
        assert_eq!(draw, Size::new(6, 6));

        let px = |x: i32, y: i32| -> [u8; 4] {
            let idx = ((y * sz.w + x) * 4) as usize;
            [rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3]]
        };
        // назначение: dst_x = src_x + blur+outline = src_x+2, dst_y = src_y + pushDown
        assert_eq!(px(3, 1), [0, 0, 0, 0]); // src(1,0)=0 -> нуль пишется
        assert_eq!(px(4, 1), [255, 255, 255, 30]); // src(2,0)=30
        assert_eq!(px(3, 2), [255, 255, 255, 50]); // src(1,1)=50
        assert_eq!(px(4, 2), [0, 0, 0, 0]); // src(2,1)=0
        // вне клипа буфер не тронут
        assert_eq!(px(0, 0), [7, 7, 7, 7]);
        assert_eq!(px(5, 1), [7, 7, 7, 7]);
    }

    #[test]
    fn get_char_rgba_without_face_leaves_draw_size() {
        let mut font = make_font(FakeFt::base(), FakeFc::base());
        let mut rgba = vec![7u8; 64];
        let mut draw = Size::new(3, 4);
        font.get_char_rgba(65, Point::new(0, 0), Size::new(4, 4), &mut rgba, &mut draw);
        assert_eq!(draw, Size::new(3, 4));
        assert!(rgba.iter().all(|&v| v == 7));
    }

    #[test]
    fn unimplemented_stubs_constructible() {
        // Конструирование + вызовы: дефолты трейтов нейтральны (Err/нули),
        // никакой паники от заглушек быть не должно.
        let _font: CFreeTypeFont<UnimplementedFreeType, UnimplementedFontConfig> =
            CFreeTypeFont::new(UnimplementedFreeType, UnimplementedFontConfig);

        let ft = UnimplementedFreeType;
        assert!(matches!(
            ft.new_face("x.ttf", 0),
            Err(FT_ERR_INVALID_HANDLE)
        ));
        assert_eq!(ft.set_pixel_sizes(&(), 0, 16), FT_ERR_INVALID_HANDLE);
        assert_eq!(ft.face_metrics(&()), FtFaceMetrics::default());
        assert_eq!(ft.face_bbox_x_max(&()), 0);
        assert_eq!(ft.get_char_index(&(), 65), 0);
        assert!(matches!(
            ft.load_char(&(), 65, FT_LOAD_DEFAULT),
            Err(FT_ERR_INVALID_HANDLE)
        ));
        assert!(matches!(
            ft.load_glyph_rendered(&(), 1, FT_LOAD_RENDER | FT_LOAD_TARGET_NORMAL),
            Err(FT_ERR_INVALID_HANDLE)
        ));

        let fc = UnimplementedFontConfig;
        assert!(!fc.init());
        assert_eq!(
            fc.match_font_file(&FcPatternSpec {
                family: "X".to_owned(),
                weight: 0,
                slant: FC_SLANT_ROMAN,
            }),
            None
        );
    }

    // --- REALIZATION: реальные FFI-бэкенды (headless-safe) ---

    #[test]
    fn ft_ffi_struct_offsets_match_lp64_headers() {
        // Эталон — C-прогон по /usr/include/freetype2 (offsetof на LP64).
        use std::mem::offset_of;
        assert_eq!(offset_of!(FT_BBox, xMax), 16);
        assert_eq!(offset_of!(FT_SizeRec, metrics), 24);
        assert_eq!(offset_of!(FT_Size_Metrics, ascender), 24);
        assert_eq!(offset_of!(FT_Size_Metrics, height), 40);
        assert_eq!(offset_of!(FT_Size_Metrics, max_advance), 48);
        assert_eq!(offset_of!(FT_Glyph_Metrics, horiBearingX), 16);
        assert_eq!(offset_of!(FT_Glyph_Metrics, horiAdvance), 32);
        assert_eq!(offset_of!(FT_FaceRec, bbox), 104);
        assert_eq!(offset_of!(FT_FaceRec, glyph), 152);
        assert_eq!(offset_of!(FT_FaceRec, size), 160);
        assert_eq!(offset_of!(FT_GlyphSlotRec, metrics), 48);
        assert_eq!(offset_of!(FT_GlyphSlotRec, bitmap), 152);
        assert_eq!(offset_of!(FT_GlyphSlotRec, bitmap_left), 192);
        assert_eq!(offset_of!(FT_GlyphSlotRec, bitmap_top), 196);
        assert_eq!(offset_of!(FT_GlyphSlotRec, outline), 200);
        assert_eq!(offset_of!(FT_Bitmap, pitch), 8);
        assert_eq!(offset_of!(FT_Bitmap, buffer), 16);
    }

    #[test]
    fn real_freetype_failed_init_is_graceful_err() {
        // FT_Init_FreeType не удалась (симулируем): ни одной паники, все
        // загрузки — Err(код инициализации), чтения с null-фейса — нули/Err.
        let ft = RealFreeType {
            library: None,
            init_error: Some(42),
        };
        assert!(!ft.is_initialized());
        assert_eq!(ft.init_error(), Some(42));
        assert!(matches!(ft.new_face("/anywhere.ttf", 0), Err(42)));
        assert!(matches!(ft.new_memory_face(&[1, 2, 3], 0), Err(42)));

        let handle = FtFaceHandle {
            face: std::ptr::null_mut(),
            _library: std::sync::Arc::new(FtLibraryInner {
                library: std::ptr::null_mut(),
            }),
        };
        assert_eq!(ft.face_metrics(&handle), FtFaceMetrics::default());
        assert_eq!(ft.face_bbox_x_max(&handle), 0);
        assert_eq!(ft.get_char_index(&handle, 65), 0);
        assert_eq!(ft.set_pixel_sizes(&handle, 0, 16), FT_ERR_INVALID_HANDLE);
        assert!(ft.load_char(&handle, 65, FT_LOAD_DEFAULT).is_err());
        assert!(ft
            .load_glyph_rendered(&handle, 1, FT_LOAD_RENDER | FT_LOAD_TARGET_NORMAL)
            .is_err());
    }

    #[test]
    fn real_freetype_missing_font_file_is_graceful_err() {
        // Не требует ни шрифтов, ни дисплея: отсутствующий файл (или
        // проваленная FT_Init в тестовой среде) — просто Err, без паники.
        let ft = RealFreeType::new();
        let r = ft.new_face("/nonexistent/w3b172-no-such-font.ttf", 0);
        match ft.init_error() {
            Some(e) => assert!(matches!(r, Err(v) if v == e)),
            None => {
                assert!(ft.is_initialized());
                assert!(r.is_err());
            }
        }
        assert!(ft.new_memory_face(&[0, 1, 2, 3], 0).is_err());
        assert!(ft.new_memory_face(&[], 0).is_err());
    }

    #[test]
    fn real_fontconfig_init_and_match_do_not_panic() {
        // Headless-safe: результат FcInit/FcFontMatch зависит от среды
        // (fontconfig может подставить дефолтный шрифт даже на левом
        // family) — проверяем только отсутствие паники и непустой путь,
        // если что-то сматчилось. Реальных шрифтов не требуем.
        let fc = RealFontConfig::new();
        let _ = fc.init();
        let spec = FcPatternSpec {
            family: "W3B172 No Such Family ZZZ".to_owned(),
            weight: 80,
            slant: FC_SLANT_ROMAN,
        };
        if let Some(file) = fc.match_font_file(&spec) {
            assert!(!file.is_empty());
        }
    }

    #[test]
    fn real_freetype_loads_system_font_when_present() {
        // Оппортунистический интеграционный тест: если в среде нет ни
        // одного известного шрифта (или FT_Init упала) — ранний выход,
        // тест не требует шрифтов/дисплея. Если шрифт есть — полный путь
        // через обе FFI-реализации и CFreeTypeFont.
        let candidates = [
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ];
        let Some(path) = candidates
            .iter()
            .find(|p| std::path::Path::new(p).exists())
            .copied()
        else {
            return;
        };

        let ft = RealFreeType::new();
        if !ft.is_initialized() {
            return;
        }

        let face = ft.new_face(path, 0).expect("FT_New_Face(system font)");
        assert_eq!(ft.set_pixel_sizes(&face, 0, 16), 0);
        let m = ft.face_metrics(&face);
        assert!(m.height > 0, "face metrics height: {m:?}");
        assert!(ft.face_bbox_x_max(&face) != 0);

        let idx = ft.get_char_index(&face, 'A' as i32);
        assert_ne!(idx, 0);
        assert_eq!(ft.get_char_index(&face, 0x10FFFE), 0); // заведомо нет

        let gm = ft
            .load_char(&face, 'A' as i32, FT_LOAD_DEFAULT)
            .expect("FT_Load_Char(A)");
        assert!(gm.width > 0);

        let slot = ft
            .load_glyph_rendered(&face, idx, FT_LOAD_RENDER | FT_LOAD_TARGET_NORMAL)
            .expect("FT_Load_Glyph(A, RENDER)");
        assert!(slot.bitmap.width > 0 && slot.bitmap.rows > 0);
        assert_eq!(
            slot.bitmap.buffer.len(),
            (slot.bitmap.width * slot.bitmap.rows) as usize
        );
        assert!(slot.bitmap.buffer.iter().any(|&b| b > 0));

        // Тот же файл через FT_New_Memory_Face.
        let data = std::fs::read(path).expect("read system font");
        let face2 = ft.new_memory_face(&data, 0).expect("FT_New_Memory_Face");
        assert_ne!(ft.get_char_index(&face2, 'A' as i32), 0);

        // End-to-end: CFreeTypeFont<RealFreeType, RealFontConfig> через
        // fontconfig-поиск имени. Если fontconfig шрифт не отдал — мягкий
        // выход (реальных шрифтов тест не требует).
        let mut font = CFreeTypeFont::<RealFreeType, RealFontConfig>::new(
            RealFreeType::new(),
            RealFontConfig::new(),
        );
        let mut created = false;
        for name in ["DejaVu Sans", "Liberation Sans", "sans-serif", "sans"] {
            if font.create(name, 16, 400, 0, 1.0, 0, 0, 0.0, FONT_NONE) {
                created = true;
                break;
            }
        }
        if !created {
            return;
        }
        assert!(font.has_char('A' as i32));
        let (mut a, mut b, mut c) = (0, 0, 0);
        font.get_char_abc_widths('A' as i32, &mut a, &mut b, &mut c);
        assert!(b > 0, "abc widths b: {b} (a={a}, c={c})");

        let sz = Size::new(32, 32);
        let mut rgba = vec![0u8; (sz.w * sz.h * 4) as usize];
        let mut draw = Size::new(-1, -1);
        font.get_char_rgba('A' as i32, Point::new(0, 0), sz, &mut rgba, &mut draw);
        assert!(draw.w > 0 && draw.h > 0, "draw size: {draw:?}");
        assert!(rgba.iter().any(|&v| v > 0));
    }
}
