//! Порт `mainui/font/WinAPIFont.{h,cpp}` (`CWinAPIFont`, Win32/GDI-бэкенд
//! шрифта) в Rust.
//!
//! Standalone: package `w3_b175`, edition 2021, ноль зависимостей.
//!
//! Разделение труда:
//! - GDI-вызовы — за локальным трейтом [`WinGdi`]. Дефолтные тела трейта
//!   нейтральны (sentinel `0`/`None`/пусто — эквивалент working-failure
//!   в сохранённом API без `Result`). Конкретика: на Windows —
//!   [`Win32Gdi`] (реальный `extern "system"` FFI в `gdi32`, см. блок
//!   `#[cfg(windows)]`), на прочих платформах (desktop Linux) —
//!   [`UnsupportedWinGdi`]: каждый метод ставит `Err(Unsupported)`
//!   ([`GdiError::Unsupported`], доступен через `last_error()`) и
//!   возвращает тот же sentinel, ничего не рисуя.
//! - Эффекты базы `CBaseFont::Apply*` — за трейтом [`FontEffects`]
//!   (нейтральная no-op дефолтная реализация; реальная — батч
//!   BaseFontBackend). `DebugLog` — тоже нейтральный no-op по умолчанию.
//! - Чистая glyph/atlas-логика реальная: ABC-кэш с коррекцией на
//!   blur/outline, путь `GetGlyphOutline` (DWORD-выравнивание строк,
//!   `xstart`, grayscale→RGBA, пропуск отрицательных координат —
//!   безопасное отклонение от C, где проверки `>= 0` нет) и fallback-путь
//!   через DIB (luminance→alpha, таб → чёрный), формулы `drawSize` —
//!   дословно как в C, включая `+ outline` (а не `* 2`) в fallback-пути.

use std::cmp::Ordering;
use std::collections::BTreeMap;

// --- dedup: минимальные типы зависимостей ---

/// DEDUP wave2E: `Point`/`Size` (`Coord.h`) — канон `xtypes`.
/// Локальные `impl new` удалены: канонический `new` тождествен по сигнатуре
/// (const fn — суперсет). Доступы к полям без изменений.
pub use xtypes::{Point, Size};

/// dedup: `FontRenderer.h` `EFontFlags` (как `int`-константы).
pub const FONT_NONE: i32 = 0;
pub const FONT_ITALIC: i32 = 1 << 0;
pub const FONT_UNDERLINE: i32 = 1 << 1;
pub const FONT_STRIKEOUT: i32 = 1 << 2;

/// dedup: `Q_strncpy(dst, src, dst_size)` — копирует не более
/// `dst.len() - 1` байт, остаток забивает нулями (NUL-терминация).
pub fn q_strncpy(dst: &mut [u8], src: &[u8]) {
    if dst.is_empty() {
        return;
    }
    let n = src.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&src[..n]);
    for b in &mut dst[n..] {
        *b = 0;
    }
}

/// dedup-подмножество `CBaseFont` (BaseFontBackend.h): только поля,
/// которые реально читает/пишет WinAPIFont и его геттеры.
/// Поля `m_glyphs`, `m_bAdditive` вынесены/опущены: glyph-атлас базы —
/// зона BaseFontBackend-батча (`m_bAdditive` здесь не используется,
/// оставлено поле для паритета набора).
#[derive(Debug, Clone, PartialEq)]
pub struct BaseFont {
    /// `char m_szName[32]`.
    pub name: [u8; 32],
    pub tall: i32,
    pub weight: i32,
    pub flags: i32,
    pub height: i32,
    pub max_char_width: i32,
    pub ascent: i32,
    pub additive: bool,
    pub blur: i32,
    pub brighten: f32,
    pub scanline_offset: i32,
    pub scanline_scale: f32,
    pub outline_size: i32,
    pub ellipsis_wide: i32,
}

impl Default for BaseFont {
    /// Ctor `CBaseFont()`: все поля zero-init (список инициализации в C).
    fn default() -> Self {
        Self {
            name: [0; 32],
            tall: 0,
            weight: 0,
            flags: 0,
            height: 0,
            max_char_width: 0,
            ascent: 0,
            additive: false,
            blur: 0,
            brighten: 0.0,
            scanline_offset: 0,
            scanline_scale: 0.0,
            outline_size: 0,
            ellipsis_wide: 0,
        }
    }
}

impl BaseFont {
    pub fn new() -> Self {
        Self::default()
    }
    /// `GetName()` — строка до первого NUL в `m_szName`.
    pub fn get_name(&self) -> String {
        bytes_to_name(&self.name)
    }
    /// `GetTall()`.
    pub fn get_tall(&self) -> i32 {
        self.tall
    }
    /// `GetHeight()`: `m_iHeight + GetEfxOffset()`.
    pub fn get_height(&self) -> i32 {
        self.height + self.get_efx_offset()
    }
    /// `GetMaxCharWidth()`.
    pub fn get_max_char_width(&self) -> i32 {
        self.max_char_width
    }
    /// `GetAscent()`.
    pub fn get_ascent(&self) -> i32 {
        self.ascent
    }
    /// `GetFlags()`.
    pub fn get_flags(&self) -> i32 {
        self.flags
    }
    /// `GetWeight()`.
    pub fn get_weight(&self) -> i32 {
        self.weight
    }
    /// `GetEfxOffset()`: `m_iBlur + m_iOutlineSize`.
    pub fn get_efx_offset(&self) -> i32 {
        self.blur + self.outline_size
    }
    /// `GetEllipsisWide()`.
    pub fn get_ellipsis_wide(&self) -> i32 {
        self.ellipsis_wide
    }
}

fn bytes_to_name(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// `abc_t` (WinAPIFont.h): запись ABC-кэша, сортировка — только по `ch`
/// (`operator<`), как в C (здесь `Ord` — по `ch`, `PartialEq` — по всем
/// полям, последние нужны тестам; кэш хранится в `BTreeMap<i32, AbcT>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbcT {
    pub ch: i32,
    pub a: i32,
    pub b: i32,
    pub c: i32,
}

impl PartialOrd for AbcT {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for AbcT {
    fn cmp(&self, other: &Self) -> Ordering {
        self.ch.cmp(&other.ch)
    }
}

// --- dedup: минимальные GDI-структуры (только используемые поля) ---

/// dedup: `LOGFONTA` — в Create нужны лишь `lfCharSet`,
/// `lfPitchAndFamily`, `lfFaceName[32]`; остальные поля Win32-структуры
/// здесь не моделируются (трейт получает уже собранный запрос).
#[derive(Debug, Clone, PartialEq)]
pub struct LogFontA {
    pub charset: u8,
    pub pitch_and_family: u8,
    pub face_name: [u8; 32],
}

impl Default for LogFontA {
    fn default() -> Self {
        Self {
            charset: 0,
            pitch_and_family: 0,
            face_name: [0; 32],
        }
    }
}

impl LogFontA {
    pub fn face_name_str(&self) -> String {
        bytes_to_name(&self.face_name)
    }
}

/// dedup: `BITMAPINFOHEADER` целиком — `#[repr(C)]`, `size_of == 40`,
/// в Create заполняются `size/width/height/planes/bit_count/compression`,
/// остальные поля — нули как после `= { 0 }` в C.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BitmapInfoHeader {
    pub size: u32,
    pub width: i32,
    pub height: i32,
    pub planes: u16,
    pub bit_count: u16,
    pub compression: u32,
    pub size_image: u32,
    pub x_pels_per_meter: i32,
    pub y_pels_per_meter: i32,
    pub clr_used: u32,
    pub clr_important: u32,
}

impl BitmapInfoHeader {
    pub fn new_zeroed() -> Self {
        Self {
            size: 0,
            width: 0,
            height: 0,
            planes: 0,
            bit_count: 0,
            compression: 0,
            size_image: 0,
            x_pels_per_meter: 0,
            y_pels_per_meter: 0,
            clr_used: 0,
            clr_important: 0,
        }
    }
}

/// dedup: `TEXTMETRIC` — только `tmHeight/tmMaxCharWidth/tmAscent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextMetric {
    pub height: i32,
    pub max_char_width: i32,
    pub ascent: i32,
}

/// dedup: `GLYPHMETRICS` — только `gmBlackBoxX/Y`, `gmptGlyphOrigin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlyphMetrics {
    pub black_box_x: u32,
    pub black_box_y: u32,
    pub origin_x: i32,
    pub origin_y: i32,
}

/// dedup: результат `GetGlyphOutline`: требуемый размер буфера и метрики.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlyphOutline {
    pub bytes_needed: i32,
    pub metrics: GlyphMetrics,
}

/// dedup: `MAT2` (свёрнута до 4 LONG); `MAT2_IDENTITY` — та самая матрица
/// `{{0,1},{0,0},{0,0},{0,1}}` из GetCharRGBA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mat2 {
    pub e_m11: i32,
    pub e_m12: i32,
    pub e_m21: i32,
    pub e_m22: i32,
}

pub const MAT2_IDENTITY: Mat2 = Mat2 {
    e_m11: 1,
    e_m12: 0,
    e_m21: 0,
    e_m22: 1,
};

/// dedup: `ABC` от GetCharABCWidthsW/A.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AbcWidths {
    pub a: i32,
    pub b: i32,
    pub c: i32,
}

// --- Win32-константы (windows.h), только используемые ---

pub const DEFAULT_CHARSET: i32 = 1;
pub const OUT_DEFAULT_PRECIS: i32 = 0;
pub const CLIP_DEFAULT_PRECIS: i32 = 0;
pub const PROOF_QUALITY: i32 = 2;
pub const DEFAULT_PITCH: i32 = 0;
pub const FF_DONTCARE: i32 = 0x10;
pub const MM_TEXT: i32 = 1;
pub const TA_LEFT: i32 = 0;
pub const TA_TOP: i32 = 0;
pub const TA_UPDATECP: i32 = 0x0800;
pub const GGO_GRAY8_BITMAP: u32 = 6;
pub const BI_RGB: u32 = 0;
pub const DIB_RGB_COLORS: u32 = 0;
pub const OPAQUE: u32 = 2;
pub const TRANSPARENT: u32 = 1;

/// Макрос `RGB(r,g,b)` из windows.h.
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

/// Handles — в C указатели; здесь `usize` (0 = NULL).
pub type HFont = usize;
pub type Hdc = usize;
pub type HBitmap = usize;

// --- Трейты: GDI / эффекты базы / лог ---

/// Ошибка GDI-бэкенда. Существующий трейт [`WinGdi`] кодирует отказ
/// legacy-значениями (`0`/`None`/пустой буфер), поэтому Err-семантика
/// живёт в бэкендах: [`UnsupportedWinGdi`] ставит её в `last_error`,
/// [`Win32Gdi`] мапит failure Win32 в те же sentinel'ы.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GdiError {
    /// Платформа не Windows: GDI недоступен (напр. desktop Linux).
    Unsupported,
    /// Win32-вызов вернул failure (NULL / FALSE / 0).
    Failed(&'static str),
}

impl std::fmt::Display for GdiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GdiError::Unsupported => write!(f, "Win32 GDI unsupported on this platform"),
            GdiError::Failed(api) => write!(f, "Win32 GDI call failed: {api}"),
        }
    }
}

impl std::error::Error for GdiError {}

/// Результат GDI-операции с явной ошибкой.
pub type GdiResult<T> = Result<T, GdiError>;

/// Канонический Err не-Windows бэкенда.
pub const ERR_UNSUPPORTED: GdiError = GdiError::Unsupported;

/// Все Win32 GDI-вызовы, используемые WinAPIFont.cpp. Дефолтные тела
/// нейтральны: `0`/`None`/пусто = working-failure (аналог
/// `Err(Unsupported)`/`Err(Failed)` в legacy-кодировке сигнатур),
/// колбэк enum не вызывается. Конкретика: [`Win32Gdi`] под
/// `#[cfg(windows)]`, [`UnsupportedWinGdi`] под `#[cfg(not(windows))]`;
/// фейк в тестах переопределяет нужные. `ext_text_out_w` принимает
/// `dib`-слайс — модель общего `m_pBuf`: в C ExtTextOutW пишет прямо
/// в биты DIB-секции.
pub trait WinGdi {
    /// `CreateCompatibleDC(NULL)`.
    fn create_compatible_dc(&mut self) -> Hdc {
        0 // NULL DC = failure
    }
    /// `EnumFontFamiliesExA(dc, &font, callback, 0)`; колбэк вызывается на
    /// каждое совпавшее семейство (в C — `FontEnumProc`, ставит `m_bFound`).
    fn enum_font_families_ex(
        &mut self,
        _dc: Hdc,
        _font: &LogFontA,
        _callback: &mut dyn FnMut(),
    ) -> i32 {
        0 // колбэк не зовём: семейство не найдено
    }
    /// `CreateFontA(...)` целиком; `None` = NULL/failure.
    #[allow(clippy::too_many_arguments)]
    fn create_font_a(
        &mut self,
        _height: i32,
        _width: i32,
        _escapement: i32,
        _orientation: i32,
        _weight: i32,
        _italic: bool,
        _underline: bool,
        _strikeout: bool,
        _charset: i32,
        _out_precision: i32,
        _clip_precision: i32,
        _quality: i32,
        _pitch_and_family: i32,
        _face_name: &str,
    ) -> Option<HFont> {
        None // NULL HFONT = failure
    }
    /// `SetMapMode(dc, mode)`.
    fn set_map_mode(&mut self, _dc: Hdc, _mode: i32) {
        // нейтрально: ничего не делаем
    }
    /// `SelectObject(dc, obj)`; возвращает previous object (как в C).
    fn select_object(&mut self, _dc: Hdc, _obj: usize) -> usize {
        0 // previous = NULL
    }
    /// `SetTextAlign(dc, mode)`.
    fn set_text_align(&mut self, _dc: Hdc, _mode: i32) {
        // нейтрально: ничего не делаем
    }
    /// `GetTextMetrics(dc, &tm)`; `None` = FALSE.
    fn get_text_metrics(&mut self, _dc: Hdc) -> Option<TextMetric> {
        None // FALSE = failure
    }
    /// `CreateDIBSection(dc, &header, DIB_RGB_COLORS, &bits, NULL, 0)`:
    /// возвращает handle и биты (в C биты принадлежат GDI-секции, указатель
    /// хранится в `m_pBuf`; здесь владеет ими шрифт — `CWinAPIFont::buf`).
    fn create_dib_section(
        &mut self,
        _dc: Hdc,
        _header: &BitmapInfoHeader,
        _usage: u32,
    ) -> (HBitmap, Vec<u8>) {
        (0, Vec::new()) // NULL HBITMAP + пустые биты
    }
    /// `GetCharABCWidthsW(dc, first, last, &abc)`; `None` = FALSE.
    fn get_char_abc_widths_w(&mut self, _dc: Hdc, _first: u32, _last: u32) -> Option<AbcWidths> {
        None // FALSE = failure
    }
    /// `GetCharABCWidthsA(dc, first, last, &abc)`; `None` = FALSE.
    fn get_char_abc_widths_a(&mut self, _dc: Hdc, _first: u32, _last: u32) -> Option<AbcWidths> {
        None // FALSE = failure
    }
    /// `GetGlyphOutlineW` в C пишется через ANSI-вызов: возвращает
    /// bytes-needed и метрики; при `Some(buf)` заполняет буфер
    /// (в C — второй вызов; первый — с NULL).
    fn get_glyph_outline(
        &mut self,
        _dc: Hdc,
        _ch: u32,
        _format: u32,
        _mat: &Mat2,
        _buf: Option<&mut [u8]>,
    ) -> GlyphOutline {
        GlyphOutline::default() // bytes_needed=0 → caller уйдёт в fallback
    }
    /// `SetBkColor(dc, color)`.
    fn set_bk_color(&mut self, _dc: Hdc, _color: u32) -> u32 {
        0 // previous COLORREF не определён при отказе
    }
    /// `SetTextColor(dc, color)`.
    fn set_text_color(&mut self, _dc: Hdc, _color: u32) -> u32 {
        0 // previous COLORREF не определён при отказе
    }
    /// `SetBkMode(dc, mode)`.
    fn set_bk_mode(&mut self, _dc: Hdc, _mode: u32) -> i32 {
        0 // previous mode не определён при отказе (caller игнорирует)
    }
    /// `MoveToEx(dc, x, y, NULL)`.
    fn move_to_ex(&mut self, _dc: Hdc, _x: i32, _y: i32) {
        // нейтрально: курсор не двигаем
    }
    /// `ExtTextOutW(dc, 0, 0, 0, NULL, text, count, NULL)` — пишет в DIB.
    fn ext_text_out_w(&mut self, _dc: Hdc, _dib: &mut [u8], _text: &[u16]) {
        // нейтрально: в DIB ничего не рисуем
    }
}

/// dedup: `CBaseFont::ApplyBlur/ApplyOutline/ApplyScanline/ApplyStrikeout`
/// (BaseFontBackend.cpp — отдельный батч). Параметры состояния шрифта
/// переданы явно, чтобы трейту не нужна была ссылка на `CWinAPIFont`.
/// Дефолтные тела нейтральны (no-op): без реальной реализации BaseFont
/// глиф остаётся как нарисован GDI-путём.
pub trait FontEffects {
    /// `ApplyBlur(rgbaSz, rgba)`; нужны `m_iBlur`, `m_fBrighten`.
    fn apply_blur(&mut self, _blur: i32, _brighten: f32, _sz: Size, _rgba: &mut [u8]) {
        // нейтрально: пиксели не трогаем (реальная реализация — BaseFontBackend)
    }
    /// `ApplyOutline(pt, rgbaSz, rgba)`; нужен `m_iOutlineSize`.
    fn apply_outline(&mut self, _outline_size: i32, _pt: Point, _sz: Size, _rgba: &mut [u8]) {
        // нейтрально: пиксели не трогаем (реальная реализация — BaseFontBackend)
    }
    /// `ApplyScanline(rgbaSz, rgba)`; нужны offset/scale.
    fn apply_scanline(
        &mut self,
        _scanline_offset: i32,
        _scanline_scale: f32,
        _sz: Size,
        _rgba: &mut [u8],
    ) {
        // нейтрально: пиксели не трогаем (реальная реализация — BaseFontBackend)
    }
    /// `ApplyStrikeout(rgbaSz, rgba)`; нужны `m_iFlags`.
    fn apply_strikeout(&mut self, _flags: i32, _sz: Size, _rgba: &mut [u8]) {
        // нейтрально: пиксели не трогаем (реальная реализация — BaseFontBackend)
    }
}

/// dedup: `Con_DPrintf` (движковый лог). Дефолт нейтрален: no-op.
pub trait DebugLog {
    fn con_dprintf(&mut self, _msg: &str) {
        // нейтрально: сообщение выбрасывается (реальный Con_DPrintf — движок)
    }
}

// --- Конкретные GDI-бэкенды ---
//
// WinAPI font backend — Windows-only в оригинале (`#if _WIN32 &&
// MAINUI_USE_CUSTOM_FONT_RENDER && !MAINUI_USE_STB`). На Windows здесь
// реальный FFI к gdi32; на прочих платформах GDI не существует, поэтому
// [`UnsupportedWinGdi`] честно возвращает Err(Unsupported) в encoded-
// форме трейта и ничего не рисует (desktop Linux = Err, без паник).

/// FFI-подмножество gdi32, нужное трейту [`WinGdi`] (только Windows).
/// На Linux блок вырезан `#[cfg(windows)]` и не компилируется; синтаксис
/// проверяется rustfmt. Сигнатуры — по windows.h (`UNICODE`-варианты
/// там, где код C использовал W-вызовы; ANSI — где A).
#[cfg(windows)]
mod win32_ffi {
    use super::BitmapInfoHeader;
    use std::ffi::c_void;

    /// Полный `LOGFONTA` (60 байт) — нужен EnumFontFamiliesExA и
    /// CreateFontIndirectA; укороченная публичная [`LogFontA`] — только
    /// поля запроса enum из C-кода Create.
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct LogFontAWin {
        pub height: i32,
        pub width: i32,
        pub escapement: i32,
        pub orientation: i32,
        pub weight: i32,
        pub italic: u8,
        pub underline: u8,
        pub strike_out: u8,
        pub charset: u8,
        pub out_precision: u8,
        pub clip_precision: u8,
        pub quality: u8,
        pub pitch_and_family: u8,
        pub face_name: [u8; 32],
    }

    /// Полный `TEXTMETRIC` (ANSI-вариант `GetTextMetricsA`, layout тот же).
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct TextMetricWin {
        pub height: i32,
        pub ascent: i32,
        pub descent: i32,
        pub internal_leading: i32,
        pub external_leading: i32,
        pub ave_char_width: i32,
        pub max_char_width: i32,
        pub weight: i32,
        pub overhang: i32,
        pub digitized_aspect_x: i32,
        pub digitized_aspect_y: i32,
        pub first_char: u8,
        pub last_char: u8,
        pub default_char: u8,
        pub break_char: u8,
        pub italic: u8,
        pub underlined: u8,
        pub struck_out: u8,
        pub pitch_and_family: u8,
        pub charset: u8,
    }

    /// `GLYPHMETRICS` целиком.
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct GlyphMetricsWin {
        pub black_box_x: u32,
        pub black_box_y: u32,
        pub origin_x: i32,
        pub origin_y: i32,
        pub cell_inc_x: u32,
        pub cell_inc_y: u32,
    }

    /// `MAT2` (layout-гарантированный близнец публичного [`Mat2`]).
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct Mat2Win {
        pub e_m11: i32,
        pub e_m12: i32,
        pub e_m21: i32,
        pub e_m22: i32,
    }

    /// `ABC`.
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct AbcWin {
        pub a: i32,
        pub b: i32,
        pub c: i32,
    }

    /// `POINT`.
    #[repr(C)]
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct PointWin {
        pub x: i32,
        pub y: i32,
    }

    /// `BITMAPINFO` = заголовок + 1 элемент палитры (BI_RGB её не использует).
    #[repr(C)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct BitmapInfoWin {
        pub header: BitmapInfoHeader,
        pub colors: [u32; 1],
    }

    /// `FONTENUMPROCA` / `FONTENUMPROCW` (layout аргументов одинаков).
    pub type EnumFontProc =
        unsafe extern "system" fn(*const LogFontAWin, *const TextMetricWin, u32, isize) -> i32;

    #[link(name = "gdi32")]
    extern "system" {
        pub fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        pub fn EnumFontFamiliesExA(
            dc: *mut c_void,
            font: *const LogFontAWin,
            callback: Option<EnumFontProc>,
            lparam: isize,
            reserved: u32,
        ) -> i32;
        pub fn CreateFontA(
            height: i32,
            width: i32,
            escapement: i32,
            orientation: i32,
            weight: i32,
            italic: i32,
            underline: i32,
            strikeout: i32,
            charset: i32,
            out_precision: i32,
            clip_precision: i32,
            quality: i32,
            pitch_and_family: i32,
            face_name: *const u8,
        ) -> *mut c_void;
        /// Альтернатива CreateFontA из полного LOGFONTA; трейту не нужна
        /// (C зовёт CreateFontA), используется хелпером
        /// [`Win32Gdi::create_font_indirect_a`].
        pub fn CreateFontIndirectA(font: *const LogFontAWin) -> *mut c_void;
        pub fn DeleteObject(obj: *mut c_void) -> i32;
        pub fn DeleteDC(dc: *mut c_void) -> i32;
        pub fn SetMapMode(dc: *mut c_void, mode: i32) -> i32;
        pub fn SelectObject(dc: *mut c_void, obj: *mut c_void) -> *mut c_void;
        pub fn SetTextAlign(dc: *mut c_void, mode: u32) -> u32;
        pub fn GetTextMetricsA(dc: *mut c_void, metrics: *mut TextMetricWin) -> i32;
        pub fn CreateDIBSection(
            dc: *mut c_void,
            info: *const BitmapInfoWin,
            usage: u32,
            bits: *mut *mut c_void,
            section: *mut c_void,
            offset: u32,
        ) -> *mut c_void;
        pub fn GetCharABCWidthsW(dc: *mut c_void, first: u32, last: u32, abc: *mut AbcWin) -> i32;
        pub fn GetCharABCWidthsA(dc: *mut c_void, first: u32, last: u32, abc: *mut AbcWin) -> i32;
        pub fn GetGlyphOutlineW(
            dc: *mut c_void,
            ch: u32,
            format: u32,
            metrics: *mut GlyphMetricsWin,
            buffer: *mut c_void,
            bytes: u32,
            mat: *const Mat2Win,
        ) -> u32;
        pub fn SetBkColor(dc: *mut c_void, color: u32) -> u32;
        pub fn SetTextColor(dc: *mut c_void, color: u32) -> u32;
        pub fn SetBkMode(dc: *mut c_void, mode: i32) -> i32;
        pub fn MoveToEx(dc: *mut c_void, x: i32, y: i32, point: *mut PointWin) -> i32;
        pub fn ExtTextOutW(
            dc: *mut c_void,
            x: i32,
            y: i32,
            options: u32,
            rect: *const c_void,
            text: *const u16,
            count: i32,
            dx: *const i32,
        ) -> i32;
    }
}

/// Трамлин `FontEnumProc` для [`Win32Gdi`]: LPARAM — адрес `*mut dyn FnMut()`
/// трейтового колбэка; синхронный EnumFontFamiliesExA держит его живым.
#[cfg(windows)]
unsafe extern "system" fn win_font_enum_proc(
    _font: *const win32_ffi::LogFontAWin,
    _metrics: *const win32_ffi::TextMetricWin,
    _font_type: u32,
    lparam: isize,
) -> i32 {
    if lparam == 0 {
        return 0;
    }
    let callback = &mut *(lparam as *mut *mut (dyn FnMut() + '_));
    (**callback)();
    0
}

/// Реальный Win32/GDI бэкенд (только `#[cfg(windows)]`; на Linux не
/// существует как тип — там [`UnsupportedWinGdi`], см. [`DefaultGdi`]).
///
/// Handles трейта (`usize`, 0 = NULL) — касты к указателям gdi32.
/// `create_dib_section` копирует биты DIB-секции в `Vec<u8>` (модель
/// владения трейта `CWinAPIFont::buf`), а pointer/len секции кэширует:
/// `ext_text_out_w` после рендера в выбранную в DC секцию перекопирует
/// свежие биты обратно в слайс вызывающего. Секция остаётся жива,
/// пока вызывающий не освободит handle ([`Win32Gdi::delete_object`]) —
/// C-код утекал DC/HFONT/HBITMAP, здесь освобождение — явно на интеграции.
#[cfg(windows)]
#[derive(Debug, Default)]
pub struct Win32Gdi {
    dib_bits: *mut u8,
    dib_len: usize,
}

#[cfg(windows)]
impl Win32Gdi {
    pub fn new() -> Self {
        Self::default()
    }

    /// `DeleteObject(handle)` — HFONT/HBITMAP (C утекал; здесь — явно).
    pub fn delete_object(&mut self, obj: usize) -> bool {
        if obj == 0 {
            return false;
        }
        unsafe { win32_ffi::DeleteObject(obj as *mut std::ffi::c_void) != 0 }
    }

    /// `DeleteDC(dc)`.
    pub fn delete_dc(&mut self, dc: usize) -> bool {
        if dc == 0 {
            return false;
        }
        unsafe { win32_ffi::DeleteDC(dc as *mut std::ffi::c_void) != 0 }
    }

    /// `CreateFontIndirectA` из полного LOGFONTA. Трейтовый
    /// `create_font_a` повторяет C-вызов `CreateFontA`; этот хелпер —
    /// для интеграции, которой удобнее готовый запрос.
    #[allow(clippy::too_many_arguments)]
    pub fn create_font_indirect_a(
        &self,
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: bool,
        underline: bool,
        strikeout: bool,
        charset: u8,
        out_precision: u8,
        clip_precision: u8,
        quality: u8,
        pitch_and_family: u8,
        face_name: &[u8; 32],
    ) -> Option<HFont> {
        let font = win32_ffi::LogFontAWin {
            height,
            width,
            escapement,
            orientation,
            weight,
            italic: italic as u8,
            underline: underline as u8,
            strike_out: strikeout as u8,
            charset,
            out_precision,
            clip_precision,
            quality,
            pitch_and_family,
            face_name: *face_name,
        };
        let handle = unsafe { win32_ffi::CreateFontIndirectA(&font) };
        if handle.is_null() {
            None
        } else {
            Some(handle as usize)
        }
    }
}

#[cfg(windows)]
impl WinGdi for Win32Gdi {
    fn create_compatible_dc(&mut self) -> Hdc {
        let dc = unsafe { win32_ffi::CreateCompatibleDC(std::ptr::null_mut::<std::ffi::c_void>()) };
        dc as usize
    }

    fn enum_font_families_ex(
        &mut self,
        dc: Hdc,
        font: &LogFontA,
        callback: &mut dyn FnMut(),
    ) -> i32 {
        let probe = win32_ffi::LogFontAWin {
            charset: font.charset,
            pitch_and_family: font.pitch_and_family,
            face_name: font.face_name,
            ..Default::default()
        };
        let mut callback_ptr: *mut (dyn FnMut() + '_) = callback;
        let lparam = &mut callback_ptr as *mut *mut (dyn FnMut() + '_) as isize;
        unsafe {
            win32_ffi::EnumFontFamiliesExA(
                dc as *mut std::ffi::c_void,
                &probe,
                Some(win_font_enum_proc),
                lparam,
                0,
            )
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn create_font_a(
        &mut self,
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: bool,
        underline: bool,
        strikeout: bool,
        charset: i32,
        out_precision: i32,
        clip_precision: i32,
        quality: i32,
        pitch_and_family: i32,
        face_name: &str,
    ) -> Option<HFont> {
        // ANSI-имя: байты до первого NUL + завершающий NUL.
        let mut face: Vec<u8> = face_name
            .as_bytes()
            .iter()
            .copied()
            .take_while(|&b| b != 0)
            .collect();
        face.push(0);
        let handle = unsafe {
            win32_ffi::CreateFontA(
                height,
                width,
                escapement,
                orientation,
                weight,
                italic as i32,
                underline as i32,
                strikeout as i32,
                charset,
                out_precision,
                clip_precision,
                quality,
                pitch_and_family,
                face.as_ptr(),
            )
        };
        if handle.is_null() {
            None
        } else {
            Some(handle as usize)
        }
    }

    fn set_map_mode(&mut self, dc: Hdc, mode: i32) {
        unsafe {
            win32_ffi::SetMapMode(dc as *mut std::ffi::c_void, mode);
        }
    }

    fn select_object(&mut self, dc: Hdc, obj: usize) -> usize {
        let previous = unsafe {
            win32_ffi::SelectObject(dc as *mut std::ffi::c_void, obj as *mut std::ffi::c_void)
        };
        previous as usize
    }

    fn set_text_align(&mut self, dc: Hdc, mode: i32) {
        unsafe {
            win32_ffi::SetTextAlign(dc as *mut std::ffi::c_void, mode as u32);
        }
    }

    fn get_text_metrics(&mut self, dc: Hdc) -> Option<TextMetric> {
        let mut metrics = win32_ffi::TextMetricWin::default();
        let ok = unsafe { win32_ffi::GetTextMetricsA(dc as *mut std::ffi::c_void, &mut metrics) };
        if ok == 0 {
            None
        } else {
            Some(TextMetric {
                height: metrics.height,
                max_char_width: metrics.max_char_width,
                ascent: metrics.ascent,
            })
        }
    }

    fn create_dib_section(
        &mut self,
        dc: Hdc,
        header: &BitmapInfoHeader,
        usage: u32,
    ) -> (HBitmap, Vec<u8>) {
        let info = win32_ffi::BitmapInfoWin {
            header: *header,
            colors: [0],
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let handle = unsafe {
            win32_ffi::CreateDIBSection(
                dc as *mut std::ffi::c_void,
                &info,
                usage,
                &mut bits,
                std::ptr::null_mut(),
                0,
            )
        };
        if handle.is_null() {
            self.dib_bits = std::ptr::null_mut();
            self.dib_len = 0;
            return (0, Vec::new());
        }
        let pixels = header.width.unsigned_abs() as usize * header.height.unsigned_abs() as usize;
        let len = (pixels * header.bit_count as usize + 7) / 8;
        let copied = if bits.is_null() || len == 0 {
            Vec::new()
        } else {
            unsafe { std::slice::from_raw_parts(bits as *const u8, len).to_vec() }
        };
        // Кэш pointer'а секции: ExtTextOutW рендерит в неё же, ниже
        // перекопируем свежие биты в слайс вызывающего.
        self.dib_bits = bits as *mut u8;
        self.dib_len = len;
        (handle as usize, copied)
    }

    fn get_char_abc_widths_w(&mut self, dc: Hdc, first: u32, last: u32) -> Option<AbcWidths> {
        let mut abc = win32_ffi::AbcWin::default();
        let ok = unsafe {
            win32_ffi::GetCharABCWidthsW(dc as *mut std::ffi::c_void, first, last, &mut abc)
        };
        if ok == 0 {
            None
        } else {
            Some(AbcWidths {
                a: abc.a,
                b: abc.b,
                c: abc.c,
            })
        }
    }

    fn get_char_abc_widths_a(&mut self, dc: Hdc, first: u32, last: u32) -> Option<AbcWidths> {
        let mut abc = win32_ffi::AbcWin::default();
        let ok = unsafe {
            win32_ffi::GetCharABCWidthsA(dc as *mut std::ffi::c_void, first, last, &mut abc)
        };
        if ok == 0 {
            None
        } else {
            Some(AbcWidths {
                a: abc.a,
                b: abc.b,
                c: abc.c,
            })
        }
    }

    fn get_glyph_outline(
        &mut self,
        dc: Hdc,
        ch: u32,
        format: u32,
        mat: &Mat2,
        buf: Option<&mut [u8]>,
    ) -> GlyphOutline {
        // C использует GetGlyphOutline; при UNICODE это W-вариант.
        let mut metrics = win32_ffi::GlyphMetricsWin::default();
        let mat_win = win32_ffi::Mat2Win {
            e_m11: mat.e_m11,
            e_m12: mat.e_m12,
            e_m21: mat.e_m21,
            e_m22: mat.e_m22,
        };
        let (ptr, size) = match buf {
            Some(bytes) => (
                bytes.as_mut_ptr() as *mut std::ffi::c_void,
                bytes.len() as u32,
            ),
            None => (std::ptr::null_mut(), 0),
        };
        let returned = unsafe {
            win32_ffi::GetGlyphOutlineW(
                dc as *mut std::ffi::c_void,
                ch,
                format,
                &mut metrics,
                ptr,
                size,
                &mat_win,
            )
        };
        GlyphOutline {
            // GDI_ERROR (u32::MAX) -> -1: caller трактует <=0 как fallback.
            bytes_needed: returned as i32,
            metrics: GlyphMetrics {
                black_box_x: metrics.black_box_x,
                black_box_y: metrics.black_box_y,
                origin_x: metrics.origin_x,
                origin_y: metrics.origin_y,
            },
        }
    }

    fn set_bk_color(&mut self, dc: Hdc, color: u32) -> u32 {
        unsafe { win32_ffi::SetBkColor(dc as *mut std::ffi::c_void, color) }
    }

    fn set_text_color(&mut self, dc: Hdc, color: u32) -> u32 {
        unsafe { win32_ffi::SetTextColor(dc as *mut std::ffi::c_void, color) }
    }

    fn set_bk_mode(&mut self, dc: Hdc, mode: u32) -> i32 {
        unsafe { win32_ffi::SetBkMode(dc as *mut std::ffi::c_void, mode as i32) }
    }

    fn move_to_ex(&mut self, dc: Hdc, x: i32, y: i32) {
        unsafe {
            win32_ffi::MoveToEx(dc as *mut std::ffi::c_void, x, y, std::ptr::null_mut());
        }
    }

    fn ext_text_out_w(&mut self, dc: Hdc, dib: &mut [u8], text: &[u16]) {
        unsafe {
            win32_ffi::ExtTextOutW(
                dc as *mut std::ffi::c_void,
                0,
                0,
                0,
                std::ptr::null(),
                text.as_ptr(),
                text.len() as i32,
                std::ptr::null(),
            );
        }
        // Рендер шёл в выбранную DIB-секцию; отражаем биты в слайс
        // вызывающего (модель владения трейта — Vec<u8> шрифта).
        if !self.dib_bits.is_null() && self.dib_len > 0 {
            let fresh = unsafe { std::slice::from_raw_parts(self.dib_bits, self.dib_len) };
            let n = dib.len().min(fresh.len());
            dib[..n].copy_from_slice(&fresh[..n]);
        }
    }
}

/// GDI-бэкенд для не-Windows (desktop Linux и т.п.): GDI там нет, рисовать
/// нечем. Каждый метод ставит `Err(Unsupported)` ([`ERR_UNSUPPORTED`],
/// смотрим через [`UnsupportedWinGdi::last_error`]) и возвращает
/// working-failure sentinel трейта; `CWinAPIFont::create` с ним штатно
/// возвращает `false`. Никаких паник, никакого тихого «нарисовать» —
/// вызывающий обязан выбрать платформенный рендер шрифта (STB и т.п.).
#[cfg(not(windows))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnsupportedWinGdi {
    last_error: GdiError,
}

#[cfg(not(windows))]
impl Default for UnsupportedWinGdi {
    fn default() -> Self {
        Self {
            last_error: GdiError::Unsupported,
        }
    }
}

#[cfg(not(windows))]
impl UnsupportedWinGdi {
    pub fn new() -> Self {
        Self::default()
    }

    /// Последняя ошибка: каждый вызов трейтового метода пишет сюда
    /// `Err(Unsupported)`.
    pub fn last_error(&self) -> GdiError {
        self.last_error
    }

    /// Явная Err-форма для кода, которому нужен `Result`, а не sentinel.
    pub fn unsupported<T>(&mut self) -> GdiResult<T> {
        self.last_error = GdiError::Unsupported;
        Err(GdiError::Unsupported)
    }

    fn fail(&mut self) {
        self.last_error = GdiError::Unsupported;
    }
}

#[cfg(not(windows))]
impl WinGdi for UnsupportedWinGdi {
    fn create_compatible_dc(&mut self) -> Hdc {
        self.fail();
        0
    }

    fn enum_font_families_ex(
        &mut self,
        _dc: Hdc,
        _font: &LogFontA,
        _callback: &mut dyn FnMut(),
    ) -> i32 {
        self.fail();
        0 // колбэк не зовём: семейство «не найдено», create вернёт false
    }

    #[allow(clippy::too_many_arguments)]
    fn create_font_a(
        &mut self,
        _height: i32,
        _width: i32,
        _escapement: i32,
        _orientation: i32,
        _weight: i32,
        _italic: bool,
        _underline: bool,
        _strikeout: bool,
        _charset: i32,
        _out_precision: i32,
        _clip_precision: i32,
        _quality: i32,
        _pitch_and_family: i32,
        _face_name: &str,
    ) -> Option<HFont> {
        self.fail();
        None
    }

    fn set_map_mode(&mut self, _dc: Hdc, _mode: i32) {
        self.fail();
    }

    fn select_object(&mut self, _dc: Hdc, _obj: usize) -> usize {
        self.fail();
        0
    }

    fn set_text_align(&mut self, _dc: Hdc, _mode: i32) {
        self.fail();
    }

    fn get_text_metrics(&mut self, _dc: Hdc) -> Option<TextMetric> {
        self.fail();
        None
    }

    fn create_dib_section(
        &mut self,
        _dc: Hdc,
        _header: &BitmapInfoHeader,
        _usage: u32,
    ) -> (HBitmap, Vec<u8>) {
        self.fail();
        (0, Vec::new())
    }

    fn get_char_abc_widths_w(&mut self, _dc: Hdc, _first: u32, _last: u32) -> Option<AbcWidths> {
        self.fail();
        None
    }

    fn get_char_abc_widths_a(&mut self, _dc: Hdc, _first: u32, _last: u32) -> Option<AbcWidths> {
        self.fail();
        None
    }

    fn get_glyph_outline(
        &mut self,
        _dc: Hdc,
        _ch: u32,
        _format: u32,
        _mat: &Mat2,
        _buf: Option<&mut [u8]>,
    ) -> GlyphOutline {
        self.fail();
        GlyphOutline::default()
    }

    fn set_bk_color(&mut self, _dc: Hdc, _color: u32) -> u32 {
        self.fail();
        0
    }

    fn set_text_color(&mut self, _dc: Hdc, _color: u32) -> u32 {
        self.fail();
        0
    }

    fn set_bk_mode(&mut self, _dc: Hdc, _mode: u32) -> i32 {
        self.fail();
        0
    }

    fn move_to_ex(&mut self, _dc: Hdc, _x: i32, _y: i32) {
        self.fail();
    }

    fn ext_text_out_w(&mut self, _dc: Hdc, _dib: &mut [u8], _text: &[u16]) {
        self.fail(); // ничего не рисуем: DIB-слайс не трогаем
    }
}

/// Платформенный GDI-бэкенд по умолчанию: [`Win32Gdi`] на Windows,
/// [`UnsupportedWinGdi`] везде ещё.
#[cfg(windows)]
pub type DefaultGdi = Win32Gdi;
/// Платформенный GDI-бэкенд по умолчанию: [`Win32Gdi`] на Windows,
/// [`UnsupportedWinGdi`] везде ещё.
#[cfg(not(windows))]
pub type DefaultGdi = UnsupportedWinGdi;

// --- Чистые хелперы glyph/ABC-логики (реальные, тестируются без GDI) ---

/// Строка глифа на DWORD-границе: `while (wide % 4 != 0) wide++;`
pub fn dword_aligned_stride(black_box_x: u32) -> i32 {
    let mut wide = black_box_x as i32;
    while wide % 4 != 0 {
        wide += 1;
    }
    wide
}

/// `xstart`: начало копирования, если AA-битмап шире символа на 2+:
/// `gmBlackBoxX >= b + 2 ? (gmBlackBoxX - b) / 2 : 0`.
pub fn glyph_xstart(black_box_x: i32, b: i32) -> i32 {
    if black_box_x >= b + 2 {
        (black_box_x - b) / 2
    } else {
        0
    }
}

/// Grayscale-пиксель GGO_GRAY8_BITMAP → RGBA из GetCharRGBA:
/// ненулевой → белый, `a = min(gray / 64, 1)`; нулевой → прозрачный.
pub fn grayscale_to_rgba(grayscale: u8) -> [u8; 4] {
    if grayscale != 0 {
        let mut a = (grayscale as f32) / 64.0f32;
        if a > 1.0f32 {
            a = 1.0f32;
        }
        [
            (1.0f32 * 255.0f32) as u8,
            (1.0f32 * 255.0f32) as u8,
            (1.0f32 * 255.0f32) as u8,
            (a * 255.0f32) as u8,
        ]
    } else {
        [0, 0, 0, 0]
    }
}

/// Luminance→alpha fallback-пути: `r*0.34 + g*0.55 + b*0.11` (float→u8 trunc).
pub fn luminance_alpha(r: u8, g: u8, b: u8) -> u8 {
    ((r as f32) * 0.34f32 + (g as f32) * 0.55f32 + (b as f32) * 0.11f32) as u8
}

/// Fallback ABC при отказе GDI: `a=0, b=m_iMaxCharWidth, c=0`.
pub fn abc_fallback(max_char_width: i32) -> AbcWidths {
    AbcWidths {
        a: 0,
        b: max_char_width,
        c: 0,
    }
}

/// Коррекция ABC из GetCharABCWidths (дословно): `a -= blur+outline`,
/// `b += blur+outline`, и при outline ненулевом отрицательные `a`/`c`
/// поправляются на `+outline`.
pub fn adjust_abc_widths(mut finder: AbcT, blur: i32, outline_size: i32) -> AbcT {
    finder.a -= blur + outline_size;
    finder.b += blur + outline_size;
    if outline_size != 0 {
        if finder.a < 0 {
            finder.a += outline_size;
        }
        if finder.c < 0 {
            finder.c += outline_size;
        }
    }
    finder
}

/// Безопасная запись пикселя в RGBA-атлас: проверки C (`x < sz.w`,
/// `y < sz.h`) плюс `x >= 0 && y >= 0` и граница буфера — в C последние
/// отсутствуют (UB при отрицательных).
fn put_rgba(rgba: &mut [u8], sz: Size, x: i32, y: i32, px: [u8; 4]) {
    if x < 0 || y < 0 || x >= sz.w || y >= sz.h {
        return;
    }
    let idx = ((y * sz.w + x) * 4) as usize;
    if idx + 4 <= rgba.len() {
        rgba[idx..idx + 4].copy_from_slice(&px);
    }
}

// --- Порт CWinAPIFont ---

/// `CWinAPIFont : public CBaseFont` — база композицией ([`BaseFont`] dedup).
/// Деструктор в C пуст (DC/HFONT/HBITMAP не освобождаются — утечка как в C;
/// реального Drop с DeleteObject здесь нет, см. NEEDS в SUMMARY).
#[derive(Debug, Clone)]
pub struct CWinAPIFont {
    /// База CBaseFont (dedup-подмножество).
    pub base: BaseFont,
    /// `m_bFound` (public в C). В C ctor его не инициализирует; здесь
    /// `false` + явный сброс перед enum в `create` (безопасное отклонение).
    pub m_b_found: bool,
    /// `CUtlRBTree<abc_t, int> m_ABCCache` — порядок только по `ch`.
    abc_cache: BTreeMap<i32, AbcT>,
    h_font: HFont,
    h_dc: Hdc,
    h_dib: HBitmap,
    /// `int m_rgiBitmapSize[2]`.
    bitmap_size: [i32; 2],
    /// `unsigned char *m_pBuf` — биты DIB-секции (владение здесь, в C — GDI).
    buf: Vec<u8>,
}

impl Default for CWinAPIFont {
    fn default() -> Self {
        Self::new()
    }
}

impl CWinAPIFont {
    /// Ctor `CWinAPIFont()`: база по умолчанию, пустой ABC-кэш
    /// (`m_ABCCache(0,0)` + `SetDefLessFunc`), handles нулевые.
    pub fn new() -> Self {
        Self {
            base: BaseFont::new(),
            m_b_found: false,
            abc_cache: BTreeMap::new(),
            h_font: 0,
            h_dc: 0,
            h_dib: 0,
            bitmap_size: [0, 0],
            buf: Vec::new(),
        }
    }

    /// `Create(name, tall, weight, blur, brighten, outlineSize,
    /// scanlineOffset, scanlineScale, flags)` — полный перенос:
    /// `m_iTall = tall + 6`, проверка семейства через enum, `CreateFontA`
    /// с флагами italic/underline/strikeout как BOOL, метрики, DIB.
    #[allow(clippy::too_many_arguments)]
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
        gdi: &mut dyn WinGdi,
        log: &mut dyn DebugLog,
    ) -> bool {
        q_strncpy(&mut self.base.name, name.as_bytes());

        self.base.tall = tall + 6;
        self.base.weight = weight;
        self.base.flags = flags;
        self.base.blur = blur;
        self.base.brighten = brighten;
        self.base.outline_size = outline_size;
        self.base.scanline_offset = scanline_offset;
        self.base.scanline_scale = scanline_scale;

        // create device context
        self.h_dc = gdi.create_compatible_dc();
        let dc = self.h_dc;

        let charset = DEFAULT_CHARSET;

        // check exists or not
        let mut font = LogFontA::default();
        font.charset = DEFAULT_CHARSET as u8;
        font.pitch_and_family = 0;
        q_strncpy(&mut font.face_name, &self.base.name);
        self.m_b_found = false;
        gdi.enum_font_families_ex(dc, &font, &mut || {
            self.m_b_found = true;
        });
        if !self.m_b_found {
            log.con_dprintf(&format!(
                "Couldn't create windows font {name}: no font found\n"
            ));
            return false;
        }

        let face_name = font.face_name_str();
        let created = gdi.create_font_a(
            self.base.tall,
            0,
            0,
            0,
            self.base.weight,
            self.base.flags & FONT_ITALIC != 0,
            self.base.flags & FONT_UNDERLINE != 0,
            self.base.flags & FONT_STRIKEOUT != 0,
            charset,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            PROOF_QUALITY,
            DEFAULT_PITCH | FF_DONTCARE,
            &face_name,
        );
        match created {
            Some(h) if h != 0 => self.h_font = h,
            _ => {
                // В C проверяется `if (!m_hFont)`; NULL-результат сюда же.
                log.con_dprintf(&format!(
                    "Couldn't create windows font {name}: CreateFont failed\n"
                ));
                return false;
            }
        }

        // set as active font
        gdi.set_map_mode(dc, MM_TEXT);
        gdi.select_object(dc, self.h_font);
        gdi.set_text_align(dc, TA_LEFT | TA_TOP | TA_UPDATECP);

        let tm = match gdi.get_text_metrics(dc) {
            Some(tm) => tm,
            None => {
                log.con_dprintf(&format!(
                    "Couldn't create windows font {name}: GetTextMetrics failed\n"
                ));
                return false;
            }
        };

        self.base.height = tm.height + 2 * self.base.outline_size;
        self.base.max_char_width = tm.max_char_width;
        self.base.ascent = tm.ascent;

        self.bitmap_size[0] = tm.max_char_width + self.base.outline_size * 2;
        self.bitmap_size[1] = tm.height + self.base.outline_size * 2;

        let mut header = BitmapInfoHeader::new_zeroed();
        header.size = std::mem::size_of::<BitmapInfoHeader>() as u32;
        header.width = self.bitmap_size[0];
        header.height = -self.bitmap_size[1];
        header.planes = 1;
        header.bit_count = 32;
        header.compression = BI_RGB;

        let (h_dib, bits) = gdi.create_dib_section(dc, &header, DIB_RGB_COLORS);
        self.h_dib = h_dib;
        self.buf = bits;
        gdi.select_object(dc, self.h_dib);

        true
    }

    /// `GetCharRGBA(ch, pt, sz, rgba, drawSize)`.
    /// `pt` в C-порте не используется (ApplyOutline зовётся с `(0,0)`) —
    /// сохранён в сигнатуре для паритета. После обоих путей — эффекты
    /// базы в порядке C: Blur → Outline(0,0) → Scanline → Strikeout.
    pub fn get_char_rgba(
        &mut self,
        gdi: &mut dyn WinGdi,
        effects: &mut dyn FontEffects,
        ch: i32,
        _pt: Point,
        sz: Size,
        rgba: &mut [u8],
    ) -> Size {
        let dc = self.h_dc;

        // set us up to render into our dib
        gdi.select_object(dc, self.h_font);

        let (a, b, c) = self.get_char_abc_widths(gdi, ch);

        let mut wide = b;
        if self.base.flags & FONT_UNDERLINE != 0 {
            wide += a + c;
        }

        let mut tall = self.base.height;

        // try and get the glyph directly
        gdi.select_object(dc, self.h_font);
        let mut glyph =
            gdi.get_glyph_outline(dc, ch as u32, GGO_GRAY8_BITMAP, &MAT2_IDENTITY, None);
        let bytes_needed = glyph.bytes_needed;

        let draw_size;
        if bytes_needed > 0 {
            let mut lpbuf = vec![0u8; bytes_needed as usize];
            glyph = gdi.get_glyph_outline(
                dc,
                ch as u32,
                GGO_GRAY8_BITMAP,
                &MAT2_IDENTITY,
                Some(&mut lpbuf),
            );
            let gm = glyph.metrics;

            // rows are on DWORD boundaries
            let stride = dword_aligned_stride(gm.black_box_x);

            // see where we should start rendering
            let push_down = self.base.ascent - gm.origin_y;

            // don't copy the first set of pixels if the antialiased bmp
            // is bigger than the char width
            let xstart = glyph_xstart(gm.black_box_x as i32, b);

            for j in 0..gm.black_box_y as i32 {
                for i in xstart..gm.black_box_x as i32 {
                    let x = i - xstart + self.base.blur + self.base.outline_size;
                    let y = j + push_down;
                    // C: только `(x < sz.w) && (y < sz.h)`; здесь ещё
                    // `>= 0` и граница lpbuf (безопасные отклонения).
                    if x < sz.w && y < sz.h && x >= 0 && y >= 0 {
                        let src_idx = j * stride + i;
                        if src_idx < 0 || src_idx as usize >= lpbuf.len() {
                            continue;
                        }
                        let grayscale = lpbuf[src_idx as usize];
                        put_rgba(rgba, sz, x, y, grayscale_to_rgba(grayscale));
                    }
                }
            }

            draw_size = Size {
                w: gm.black_box_x as i32 - xstart + self.base.outline_size * 2 + self.base.blur * 2,
                h: gm.black_box_y as i32,
            };
        } else {
            // use render-to-bitmap to get our font texture
            gdi.set_bk_color(dc, rgb(0, 0, 0));
            gdi.set_text_color(dc, rgb(255, 255, 255));
            gdi.set_bk_mode(dc, OPAQUE);
            if self.base.flags & FONT_UNDERLINE != 0 {
                gdi.move_to_ex(dc, 0, 0);
            } else {
                gdi.move_to_ex(dc, -a, 0);
            }

            // render the character (в C — wchar_t, усечение до u16)
            let wch = ch as u16;
            gdi.ext_text_out_w(dc, &mut self.buf, &[wch]);

            gdi.set_bk_mode(dc, TRANSPARENT);
            if wide > self.bitmap_size[0] {
                wide = self.bitmap_size[0];
            }
            if tall > self.bitmap_size[1] {
                tall = self.bitmap_size[1];
            }

            let outline = self.base.outline_size;
            // iterate through copying the generated dib into the texture
            for j in outline..tall - outline {
                // only copy from within the dib, ignore the outline border
                for i in outline..wide - outline {
                    if i < sz.w && j < sz.h && i >= 0 && j >= 0 {
                        let src_idx = ((i + j * self.bitmap_size[0]) * 4) as usize;
                        if src_idx + 2 >= self.buf.len() {
                            continue;
                        }
                        // Don't want anything drawn for tab characters.
                        let (r, g, b) = if ch == '\t' as i32 {
                            (0, 0, 0)
                        } else {
                            (
                                self.buf[src_idx],
                                self.buf[src_idx + 1],
                                self.buf[src_idx + 2],
                            )
                        };
                        // generate alpha based on luminance conversion
                        put_rgba(rgba, sz, i, j, [r, g, b, luminance_alpha(r, g, b)]);
                    }
                }
            }

            draw_size = Size {
                // Как в C: `wide + outline + blur*2` (не 2*outline).
                w: wide + self.base.outline_size + self.base.blur * 2,
                h: tall,
            };
        }

        effects.apply_blur(self.base.blur, self.base.brighten, sz, rgba);
        effects.apply_outline(self.base.outline_size, Point::new(0, 0), sz, rgba);
        effects.apply_scanline(
            self.base.scanline_offset,
            self.base.scanline_scale,
            sz,
            rgba,
        );
        effects.apply_strikeout(self.base.flags, sz, rgba);

        draw_size
    }

    /// `GetCharABCWidths(ch, &a, &b, &c)` — с RBTree-кэшем (здесь BTreeMap),
    /// GDI-запросом W, при неудаче A, при полном отказе — max-ширина;
    /// затем коррекция blur/outline ([`adjust_abc_widths`]) и вставка в кэш.
    pub fn get_char_abc_widths(&mut self, gdi: &mut dyn WinGdi, ch: i32) -> (i32, i32, i32) {
        // look for it in the cache
        if let Some(hit) = self.abc_cache.get(&ch) {
            return (hit.a, hit.b, hit.c);
        }

        // not in the cache, get from windows (this call is a little slow)
        gdi.select_object(self.h_dc, self.h_font);
        let raw = gdi
            .get_char_abc_widths_w(self.h_dc, ch as u32, ch as u32)
            .or_else(|| gdi.get_char_abc_widths_a(self.h_dc, ch as u32, ch as u32));
        let raw = match raw {
            Some(abc) => abc,
            // failed to get width, just use the max width
            None => abc_fallback(self.base.max_char_width),
        };

        let finder = adjust_abc_widths(
            AbcT {
                ch,
                a: raw.a,
                b: raw.b,
                c: raw.c,
            },
            self.base.blur,
            self.base.outline_size,
        );

        let out = (finder.a, finder.b, finder.c);
        // add to the cache
        self.abc_cache.insert(ch, finder);
        out
    }

    /// `HasChar(ch) const` — в C всегда `true`.
    pub fn has_char(&self, _ch: i32) -> bool {
        true
    }

    // --- доступы (геттеры CBaseFont + приватные поля CWinAPIFont) ---

    pub fn get_height(&self) -> i32 {
        self.base.get_height()
    }
    pub fn get_tall(&self) -> i32 {
        self.base.get_tall()
    }
    pub fn get_name(&self) -> String {
        self.base.get_name()
    }
    pub fn get_ascent(&self) -> i32 {
        self.base.get_ascent()
    }
    pub fn get_max_char_width(&self) -> i32 {
        self.base.get_max_char_width()
    }
    pub fn get_flags(&self) -> i32 {
        self.base.get_flags()
    }
    pub fn get_weight(&self) -> i32 {
        self.base.get_weight()
    }
    pub fn get_efx_offset(&self) -> i32 {
        self.base.get_efx_offset()
    }
    pub fn get_ellipsis_wide(&self) -> i32 {
        self.base.get_ellipsis_wide()
    }

    pub fn h_font(&self) -> HFont {
        self.h_font
    }
    pub fn h_dc(&self) -> Hdc {
        self.h_dc
    }
    pub fn h_dib(&self) -> HBitmap {
        self.h_dib
    }
    /// `m_rgiBitmapSize`.
    pub fn bitmap_size(&self) -> [i32; 2] {
        self.bitmap_size
    }
    /// `m_pBuf` (биты DIB).
    pub fn buf(&self) -> &[u8] {
        &self.buf
    }
    pub fn buf_mut(&mut self) -> &mut [u8] {
        &mut self.buf
    }
    /// Число записей ABC-кэша.
    pub fn abc_cache_len(&self) -> usize {
        self.abc_cache.len()
    }
    /// Запись ABC-кэша по символу, если есть.
    pub fn abc_cache_get(&self, ch: i32) -> Option<AbcT> {
        self.abc_cache.get(&ch).copied()
    }
    /// Очистка ABC-кэша (в C нет — служебный для интеграции/тестов).
    pub fn clear_abc_cache(&mut self) {
        self.abc_cache.clear();
    }
}

/// `FontEnumProc(...)` (CALLBACK): ставит `m_bFound = true`, возвращает 0.
pub fn font_enum_proc(font: &mut CWinAPIFont) -> i32 {
    font.m_b_found = true;
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- фейковый GDI: переопределяет все методы трейта ---

    #[derive(Debug, Clone, PartialEq)]
    struct CreateFontArgs {
        height: i32,
        width: i32,
        escapement: i32,
        orientation: i32,
        weight: i32,
        italic: bool,
        underline: bool,
        strikeout: bool,
        charset: i32,
        out_precision: i32,
        clip_precision: i32,
        quality: i32,
        pitch_and_family: i32,
        face_name: String,
    }

    #[derive(Default)]
    struct FakeGdi {
        found_family: bool,
        enum_face: Option<String>,
        font: Option<HFont>,
        create_font: Option<CreateFontArgs>,
        metrics: Option<TextMetric>,
        header: Option<BitmapInfoHeader>,
        abc_w: Option<AbcWidths>,
        abc_a: Option<AbcWidths>,
        abc_w_calls: usize,
        abc_a_calls: usize,
        glyph_metrics: GlyphMetrics,
        glyph_bytes: Vec<u8>,
        dib_pattern: Option<[u8; 4]>,
        cursor: (i32, i32),
        move_calls: Vec<(i32, i32)>,
        ext_calls: Vec<u16>,
        bk_color: Option<u32>,
        text_color: Option<u32>,
        bk_modes: Vec<u32>,
    }

    impl FakeGdi {
        fn new() -> Self {
            Self {
                found_family: true,
                font: Some(7),
                metrics: Some(TextMetric {
                    height: 18,
                    max_char_width: 10,
                    ascent: 14,
                }),
                ..Self::default()
            }
        }
    }

    impl WinGdi for FakeGdi {
        fn create_compatible_dc(&mut self) -> Hdc {
            1
        }
        fn enum_font_families_ex(
            &mut self,
            _dc: Hdc,
            font: &LogFontA,
            callback: &mut dyn FnMut(),
        ) -> i32 {
            self.enum_face = Some(font.face_name_str());
            if self.found_family {
                callback();
            }
            0
        }
        #[allow(clippy::too_many_arguments)]
        fn create_font_a(
            &mut self,
            height: i32,
            width: i32,
            escapement: i32,
            orientation: i32,
            weight: i32,
            italic: bool,
            underline: bool,
            strikeout: bool,
            charset: i32,
            out_precision: i32,
            clip_precision: i32,
            quality: i32,
            pitch_and_family: i32,
            face_name: &str,
        ) -> Option<HFont> {
            self.create_font = Some(CreateFontArgs {
                height,
                width,
                escapement,
                orientation,
                weight,
                italic,
                underline,
                strikeout,
                charset,
                out_precision,
                clip_precision,
                quality,
                pitch_and_family,
                face_name: face_name.to_owned(),
            });
            self.font
        }
        fn set_map_mode(&mut self, _dc: Hdc, _mode: i32) {}
        fn select_object(&mut self, _dc: Hdc, _obj: usize) -> usize {
            0
        }
        fn set_text_align(&mut self, _dc: Hdc, _mode: i32) {}
        fn get_text_metrics(&mut self, _dc: Hdc) -> Option<TextMetric> {
            self.metrics
        }
        fn create_dib_section(
            &mut self,
            _dc: Hdc,
            header: &BitmapInfoHeader,
            _usage: u32,
        ) -> (HBitmap, Vec<u8>) {
            self.header = Some(*header);
            let len = (header.width.unsigned_abs() * header.height.unsigned_abs() * 4) as usize;
            (9, vec![0u8; len])
        }
        fn get_char_abc_widths_w(
            &mut self,
            _dc: Hdc,
            _first: u32,
            _last: u32,
        ) -> Option<AbcWidths> {
            self.abc_w_calls += 1;
            self.abc_w
        }
        fn get_char_abc_widths_a(
            &mut self,
            _dc: Hdc,
            _first: u32,
            _last: u32,
        ) -> Option<AbcWidths> {
            self.abc_a_calls += 1;
            self.abc_a
        }
        fn get_glyph_outline(
            &mut self,
            _dc: Hdc,
            _ch: u32,
            _format: u32,
            _mat: &Mat2,
            buf: Option<&mut [u8]>,
        ) -> GlyphOutline {
            if self.glyph_bytes.is_empty() {
                return GlyphOutline {
                    bytes_needed: 0,
                    metrics: self.glyph_metrics,
                };
            }
            if let Some(buf) = buf {
                let n = buf.len().min(self.glyph_bytes.len());
                buf[..n].copy_from_slice(&self.glyph_bytes[..n]);
            }
            GlyphOutline {
                bytes_needed: self.glyph_bytes.len() as i32,
                metrics: self.glyph_metrics,
            }
        }
        fn set_bk_color(&mut self, _dc: Hdc, color: u32) -> u32 {
            self.bk_color = Some(color);
            0
        }
        fn set_text_color(&mut self, _dc: Hdc, color: u32) -> u32 {
            self.text_color = Some(color);
            0
        }
        fn set_bk_mode(&mut self, _dc: Hdc, mode: u32) -> i32 {
            self.bk_modes.push(mode);
            0
        }
        fn move_to_ex(&mut self, _dc: Hdc, x: i32, y: i32) {
            self.cursor = (x, y);
            self.move_calls.push((x, y));
        }
        fn ext_text_out_w(&mut self, _dc: Hdc, dib: &mut [u8], text: &[u16]) {
            if let Some(&w) = text.first() {
                self.ext_calls.push(w);
            }
            if let Some(pat) = self.dib_pattern {
                for px in dib.chunks_exact_mut(4) {
                    px.copy_from_slice(&pat);
                }
            }
        }
    }

    #[derive(Debug, PartialEq)]
    enum EffectCall {
        Blur { blur: i32, brighten: f32 },
        Outline { outline: i32, pt: Point },
        Scanline { offset: i32, scale: f32 },
        Strikeout { flags: i32 },
    }

    #[derive(Default)]
    struct RecEffects {
        calls: Vec<EffectCall>,
    }

    impl FontEffects for RecEffects {
        fn apply_blur(&mut self, blur: i32, brighten: f32, _sz: Size, _rgba: &mut [u8]) {
            self.calls.push(EffectCall::Blur { blur, brighten });
        }
        fn apply_outline(&mut self, outline_size: i32, pt: Point, _sz: Size, _rgba: &mut [u8]) {
            self.calls.push(EffectCall::Outline {
                outline: outline_size,
                pt,
            });
        }
        fn apply_scanline(
            &mut self,
            scanline_offset: i32,
            scanline_scale: f32,
            _sz: Size,
            _rgba: &mut [u8],
        ) {
            self.calls.push(EffectCall::Scanline {
                offset: scanline_offset,
                scale: scanline_scale,
            });
        }
        fn apply_strikeout(&mut self, flags: i32, _sz: Size, _rgba: &mut [u8]) {
            self.calls.push(EffectCall::Strikeout { flags });
        }
    }

    #[derive(Default)]
    struct RecLog {
        msgs: Vec<String>,
    }

    impl DebugLog for RecLog {
        fn con_dprintf(&mut self, msg: &str) {
            self.msgs.push(msg.to_owned());
        }
    }

    /// Успешно созданный шрифт: tall=16, height=20, bitmap=[12,20],
    /// blur=2, brighten=1.5, outline=1, scanline=(3, 0.7), max=10, ascent=14.
    fn created_font(flags: i32) -> (CWinAPIFont, FakeGdi) {
        let mut gdi = FakeGdi::new();
        let mut log = RecLog::default();
        let mut f = CWinAPIFont::new();
        let ok = f.create(
            "Arial", 10, 700, 2, 1.5, 1, 3, 0.7, flags, &mut gdi, &mut log,
        );
        assert!(ok);
        assert!(log.msgs.is_empty());
        (f, gdi)
    }

    fn px(rgba: &[u8], sz: Size, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * sz.w + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    }

    #[test]
    fn pure_helpers_match_c_arithmetic() {
        // DWORD-выравнивание строк глифа.
        assert_eq!(dword_aligned_stride(6), 8);
        assert_eq!(dword_aligned_stride(8), 8);
        assert_eq!(dword_aligned_stride(0), 0);
        assert_eq!(dword_aligned_stride(1), 4);
        // xstart.
        assert_eq!(glyph_xstart(6, 4), 1); // (6-4)/2
        assert_eq!(glyph_xstart(5, 4), 0); // < b+2
        assert_eq!(glyph_xstart(10, 4), 3);
        // grayscale → RGBA: a = gray/64 с клампом в 1.
        assert_eq!(grayscale_to_rgba(0), [0, 0, 0, 0]);
        assert_eq!(grayscale_to_rgba(64), [255, 255, 255, 255]);
        assert_eq!(grayscale_to_rgba(32), [255, 255, 255, 127]); // 0.5*255 trunc
        assert_eq!(grayscale_to_rgba(255), [255, 255, 255, 255]); // кламп
                                                                  // luminance: 30*.34 + 40*.55 + 50*.11 = 37.7 → 37.
        assert_eq!(luminance_alpha(30, 40, 50), 37);
        assert_eq!(luminance_alpha(0, 0, 0), 0);
        // adjust: outline=0 — нет поправки отрицательных a/c.
        let adj = adjust_abc_widths(
            AbcT {
                ch: 65,
                a: 1,
                b: 5,
                c: -3,
            },
            2,
            0,
        );
        assert_eq!((adj.a, adj.b, adj.c), (-1, 7, -3));
        // outline=1: a=-2 → +1; c=-2 → +1.
        let adj = adjust_abc_widths(
            AbcT {
                ch: 65,
                a: 1,
                b: 5,
                c: -3,
            },
            2,
            1,
        );
        assert_eq!((adj.a, adj.b, adj.c), (-1, 8, -2));
        // fallback ABC.
        assert_eq!(abc_fallback(10), AbcWidths { a: 0, b: 10, c: 0 });
        // RGB-макрос windows.h.
        assert_eq!(rgb(255, 255, 255), 0x00FF_FFFF);
        assert_eq!(rgb(0, 0, 0), 0);
        assert_eq!(
            MAT2_IDENTITY,
            Mat2 {
                e_m11: 1,
                e_m12: 0,
                e_m21: 0,
                e_m22: 1
            }
        );
    }

    #[test]
    fn create_success_fields_and_gdi_params() {
        let (f, gdi) = created_font(FONT_ITALIC | FONT_STRIKEOUT);
        assert_eq!(f.get_name(), "Arial");
        assert_eq!(f.get_tall(), 16); // tall(10) + 6
        assert_eq!(f.base.weight, 700);
        assert_eq!(f.get_flags(), FONT_ITALIC | FONT_STRIKEOUT);
        assert_eq!(f.base.height, 20); // tmHeight(18) + 2*outline(1)
        assert_eq!(f.get_height(), 23); // + efxOffset blur+outline=3
        assert_eq!(f.get_max_char_width(), 10);
        assert_eq!(f.get_ascent(), 14);
        assert_eq!(f.get_efx_offset(), 3);
        assert_eq!(f.bitmap_size(), [12, 20]);
        assert_eq!(f.h_font(), 7);
        assert_eq!(f.h_dc(), 1);
        assert_eq!(f.h_dib(), 9);
        assert!(f.m_b_found);
        assert_eq!(f.buf().len(), 12 * 20 * 4);
        assert_eq!(gdi.enum_face.as_deref(), Some("Arial"));

        let cf = gdi.create_font.as_ref().unwrap();
        assert_eq!(cf.height, 16);
        assert_eq!((cf.width, cf.escapement, cf.orientation), (0, 0, 0));
        assert_eq!(cf.weight, 700);
        assert!(cf.italic);
        assert!(!cf.underline);
        assert!(cf.strikeout);
        assert_eq!(cf.charset, DEFAULT_CHARSET);
        assert_eq!(cf.out_precision, OUT_DEFAULT_PRECIS);
        assert_eq!(cf.clip_precision, CLIP_DEFAULT_PRECIS);
        assert_eq!(cf.quality, PROOF_QUALITY);
        assert_eq!(cf.pitch_and_family, DEFAULT_PITCH | FF_DONTCARE);
        assert_eq!(cf.face_name, "Arial");

        let h = gdi.header.unwrap();
        assert_eq!(h.size, 40);
        assert_eq!((h.width, h.height), (12, -20));
        assert_eq!((h.planes, h.bit_count), (1, 32));
        assert_eq!(h.compression, BI_RGB);
    }

    #[test]
    fn create_truncates_name_to_31_bytes() {
        let long = "a".repeat(40);
        let mut gdi = FakeGdi::new();
        let mut log = RecLog::default();
        let mut f = CWinAPIFont::new();
        assert!(f.create(&long, 10, 0, 0, 1.0, 0, 0, 0.0, 0, &mut gdi, &mut log));
        // Q_strncpy в буфер 32: 31 символ + NUL.
        assert_eq!(f.get_name().len(), 31);
        assert_eq!(gdi.enum_face.unwrap().len(), 31);
    }

    #[test]
    fn create_failures_log_and_return_false() {
        // Семейство не найдено (enum не вызвал колбэк).
        let mut gdi = FakeGdi::new();
        gdi.found_family = false;
        let mut log = RecLog::default();
        let mut f = CWinAPIFont::new();
        assert!(!f.create("Nope", 10, 0, 0, 1.0, 0, 0, 0.0, 0, &mut gdi, &mut log));
        assert_eq!(
            log.msgs,
            vec!["Couldn't create windows font Nope: no font found\n".to_owned()]
        );
        assert!(gdi.create_font.is_none());

        // CreateFont вернул NULL.
        let mut gdi = FakeGdi::new();
        gdi.font = None;
        let mut log = RecLog::default();
        let mut f = CWinAPIFont::new();
        assert!(!f.create("Arial", 10, 0, 0, 1.0, 0, 0, 0.0, 0, &mut gdi, &mut log));
        assert_eq!(
            log.msgs,
            vec!["Couldn't create windows font Arial: CreateFont failed\n".to_owned()]
        );

        // GetTextMetrics упал.
        let mut gdi = FakeGdi::new();
        gdi.metrics = None;
        let mut log = RecLog::default();
        let mut f = CWinAPIFont::new();
        assert!(!f.create("Arial", 10, 0, 0, 1.0, 0, 0, 0.0, 0, &mut gdi, &mut log));
        assert_eq!(
            log.msgs,
            vec!["Couldn't create windows font Arial: GetTextMetrics failed\n".to_owned()]
        );
    }

    #[test]
    fn abc_widths_cache_adjust_w_then_a_then_fallback() {
        let (mut f, mut gdi) = created_font(0);
        // blur=2 outline=1: raw(1,5,-3) → a=1-3=-2<0→-1; b=5+3=8; c=-3<0→-2.
        gdi.abc_w = Some(AbcWidths { a: 1, b: 5, c: -3 });
        assert_eq!(f.get_char_abc_widths(&mut gdi, 65), (-1, 8, -2));
        assert_eq!(f.abc_cache_len(), 1);
        assert_eq!(
            f.abc_cache_get(65),
            Some(AbcT {
                ch: 65,
                a: -1,
                b: 8,
                c: -2
            })
        );
        // Кэш-хит: GDI больше не зовётся, даже если бэкенд изменился.
        gdi.abc_w = Some(AbcWidths {
            a: 100,
            b: 100,
            c: 100,
        });
        assert_eq!(f.get_char_abc_widths(&mut gdi, 65), (-1, 8, -2));
        assert_eq!(gdi.abc_w_calls, 1);

        // W отказал, A сработал (короткое замыкание || в C).
        gdi.abc_w = None;
        gdi.abc_a = Some(AbcWidths { a: 0, b: 1, c: 0 });
        // raw(0,1,0) → a=0-3=-3→-2; b=1+3=4; c=0.
        assert_eq!(f.get_char_abc_widths(&mut gdi, 66), (-2, 4, 0));
        assert_eq!((gdi.abc_w_calls, gdi.abc_a_calls), (2, 1));

        // Оба отказали: fallback raw(0, max=10, 0) → a=-2, b=13, c=0.
        gdi.abc_a = None;
        assert_eq!(f.get_char_abc_widths(&mut gdi, 67), (-2, 13, 0));
        assert_eq!(f.abc_cache_len(), 3);
    }

    #[test]
    fn glyph_outline_path_pixels_drawsize_and_effects_order() {
        let (mut f, mut gdi) = created_font(0);
        // raw b=1 → adjusted b=4 (1+2+1).
        gdi.abc_w = Some(AbcWidths { a: 0, b: 1, c: 0 });
        // blackBox 6x2, origin_y=10 → pushDown = 14-10 = 4; stride 6→8.
        gdi.glyph_metrics = GlyphMetrics {
            black_box_x: 6,
            black_box_y: 2,
            origin_x: 0,
            origin_y: 10,
        };
        // xstart = 1 (6 >= 4+2, (6-4)/2): i=1..6; dst x = i-1+blur+outline = i+2.
        let mut bytes = vec![0u8; 16]; // stride 8 * 2 ряда
        bytes[1] = 64; // row0 i=1 → a=255 → dst(3,4)
        bytes[2] = 32; // i=2 → a=127 → dst(4,4)
        bytes[3] = 255; // i=3 → кламп 255 → dst(5,4)
        bytes[8 + 1] = 64; // row1 i=1 → dst(3,5)
        gdi.glyph_bytes = bytes;

        let sz = Size::new(16, 16);
        let mut rgba = vec![0u8; (16 * 16 * 4) as usize];
        let mut effects = RecEffects::default();
        // pt (99,99) в C игнорируется WinAPI-путём.
        let draw = f.get_char_rgba(
            &mut gdi,
            &mut effects,
            65,
            Point::new(99, 99),
            sz,
            &mut rgba,
        );

        assert_eq!(draw, Size::new(11, 2)); // 6-1+2*1+2*2, blackBoxY
        assert_eq!(px(&rgba, sz, 3, 4), [255, 255, 255, 255]);
        assert_eq!(px(&rgba, sz, 4, 4), [255, 255, 255, 127]);
        assert_eq!(px(&rgba, sz, 5, 4), [255, 255, 255, 255]);
        assert_eq!(px(&rgba, sz, 3, 5), [255, 255, 255, 255]);
        assert_eq!(px(&rgba, sz, 2, 4), [0, 0, 0, 0]); // i=0 отсечён xstart
        assert_eq!(px(&rgba, sz, 3, 3), [0, 0, 0, 0]); // до pushDown пусто
        assert_eq!(
            effects.calls,
            vec![
                EffectCall::Blur {
                    blur: 2,
                    brighten: 1.5
                },
                EffectCall::Outline {
                    outline: 1,
                    pt: Point::new(0, 0)
                },
                EffectCall::Scanline {
                    offset: 3,
                    scale: 0.7
                },
                EffectCall::Strikeout { flags: 0 },
            ]
        );
        // Fallback в glyph-пути не задействован.
        assert!(gdi.ext_calls.is_empty());
        assert!(gdi.move_calls.is_empty());
    }

    #[test]
    fn dib_fallback_path_underline_tab_and_drawsize() {
        // --- не-таб с underline: wide = b + (a+c), MoveToEx(0,0) ---
        let (mut f, mut gdi) = created_font(FONT_UNDERLINE);
        // raw(2,3,4) → a=2-3=-1→0; b=3+3=6; c=4. wide=6+(0+4)=10.
        gdi.abc_w = Some(AbcWidths { a: 2, b: 3, c: 4 });
        gdi.glyph_bytes = Vec::new(); // bytesNeeded=0 → fallback
        gdi.dib_pattern = Some([30, 40, 50, 255]);

        let sz = Size::new(16, 24);
        let mut rgba = vec![0u8; (16 * 24 * 4) as usize];
        let mut effects = RecEffects::default();
        let draw = f.get_char_rgba(&mut gdi, &mut effects, 65, Point::default(), sz, &mut rgba);

        assert_eq!(draw, Size::new(15, 20)); // wide10+outline1+blur*2=15, tall=height20
        assert_eq!(gdi.bk_color, Some(rgb(0, 0, 0)));
        assert_eq!(gdi.text_color, Some(rgb(255, 255, 255)));
        assert_eq!(gdi.bk_modes, vec![OPAQUE, TRANSPARENT]);
        assert_eq!(gdi.move_calls, vec![(0, 0)]); // underline → (0,0), не (-a,0)
        assert_eq!(gdi.ext_calls, vec![65u16]);
        // Внутренняя область i=1..9, j=1..19: src(30,40,50) → alpha 37.
        assert_eq!(px(&rgba, sz, 1, 1), [30, 40, 50, 37]);
        assert_eq!(px(&rgba, sz, 8, 18), [30, 40, 50, 37]);
        assert_eq!(px(&rgba, sz, 0, 1), [0, 0, 0, 0]); // рамка outline не копируется
        assert_eq!(px(&rgba, sz, 9, 1), [0, 0, 0, 0]); // i < wide-outline=9
        assert_eq!(px(&rgba, sz, 1, 19), [0, 0, 0, 0]); // j < tall-outline=19
        assert_eq!(effects.calls.len(), 4);
        assert_eq!(
            effects.calls[3],
            EffectCall::Strikeout {
                flags: FONT_UNDERLINE
            }
        );

        // --- таб: rgb принудительно 0, dst перезаписан нулями ---
        let (mut f, mut gdi) = created_font(0);
        gdi.abc_w = Some(AbcWidths { a: 0, b: 1, c: 0 }); // b=4, wide=4
        gdi.dib_pattern = Some([30, 40, 50, 255]);
        let sz = Size::new(16, 24);
        let mut rgba = vec![9u8; (16 * 24 * 4) as usize];
        let mut effects = RecEffects::default();
        let draw = f.get_char_rgba(
            &mut gdi,
            &mut effects,
            '\t' as i32,
            Point::default(),
            sz,
            &mut rgba,
        );
        assert_eq!(draw, Size::new(9, 20)); // wide4+1+4=9
                                            // Без underline MoveToEx(-a_adj, 0): a_adj = (0-3<0→-2) → (2,0).
        assert_eq!(gdi.move_calls, vec![(2, 0)]);
        assert_eq!(px(&rgba, sz, 1, 1), [0, 0, 0, 0]);
        assert_eq!(px(&rgba, sz, 2, 18), [0, 0, 0, 0]); // i<3, j<19
        assert_eq!(px(&rgba, sz, 3, 1), [9, 9, 9, 9]); // вне wide-outline — не тронут
        assert_eq!(px(&rgba, sz, 0, 0), [9, 9, 9, 9]);
    }

    #[test]
    fn has_char_always_true_and_enum_proc_sets_found() {
        let mut f = CWinAPIFont::new();
        assert!(!f.m_b_found);
        assert_eq!(font_enum_proc(&mut f), 0);
        assert!(f.m_b_found);
        for ch in [0, 9, 32, 65, 0x0416, -1] {
            assert!(f.has_char(ch));
        }
        // Ord AbcT — только по ch (operator< в C).
        let a = AbcT {
            ch: 1,
            a: 9,
            b: 9,
            c: 9,
        };
        let b = AbcT {
            ch: 2,
            a: 0,
            b: 0,
            c: 0,
        };
        assert!(a < b);
    }

    #[test]
    fn trait_defaults_are_neutral_and_do_not_panic() {
        struct BareGdi;
        impl WinGdi for BareGdi {}
        struct BareEffects;
        impl FontEffects for BareEffects {}
        struct BareLog;
        impl DebugLog for BareLog {}

        let mut gdi = BareGdi;
        assert_eq!(gdi.create_compatible_dc(), 0);
        let mut called = false;
        assert_eq!(
            gdi.enum_font_families_ex(0, &LogFontA::default(), &mut || called = true),
            0
        );
        assert!(!called); // нейтральный enum колбэк не зовёт
        assert_eq!(
            gdi.create_font_a(16, 0, 0, 0, 700, false, false, false, 1, 0, 0, 2, 0x10, "Arial"),
            None
        );
        gdi.set_map_mode(0, MM_TEXT);
        assert_eq!(gdi.select_object(0, 7), 0);
        gdi.set_text_align(0, TA_LEFT | TA_TOP | TA_UPDATECP);
        assert_eq!(gdi.get_text_metrics(0), None);
        assert_eq!(
            gdi.create_dib_section(0, &BitmapInfoHeader::new_zeroed(), 0),
            (0, Vec::new())
        );
        assert_eq!(gdi.get_char_abc_widths_w(0, 65, 65), None);
        assert_eq!(gdi.get_char_abc_widths_a(0, 65, 65), None);
        assert_eq!(
            gdi.get_glyph_outline(0, 65, GGO_GRAY8_BITMAP, &MAT2_IDENTITY, None),
            GlyphOutline::default()
        );
        assert_eq!(gdi.set_bk_color(0, rgb(0, 0, 0)), 0);
        assert_eq!(gdi.set_text_color(0, rgb(255, 255, 255)), 0);
        assert_eq!(gdi.set_bk_mode(0, OPAQUE), 0);
        gdi.move_to_ex(0, -3, 0);
        let mut dib = [1u8, 2, 3, 4];
        gdi.ext_text_out_w(0, &mut dib, &[65]);
        assert_eq!(dib, [1, 2, 3, 4]); // нейтрально: не рисуем

        // FontEffects/DebugLog дефолты — no-op, пиксели/лог не тронуты.
        let mut effects = BareEffects;
        let mut rgba = vec![9u8; 16];
        let sz = Size::new(2, 2);
        effects.apply_blur(2, 1.5, sz, &mut rgba);
        effects.apply_outline(1, Point::new(0, 0), sz, &mut rgba);
        effects.apply_scanline(3, 0.7, sz, &mut rgba);
        effects.apply_strikeout(0, sz, &mut rgba);
        assert_eq!(rgba, vec![9u8; 16]);
        BareLog.con_dprintf("ignored\n");

        // create поверх голых дефолтов — штатный false, не паника.
        let mut log = BareLog;
        let mut font = CWinAPIFont::new();
        assert!(!font.create("Arial", 10, 0, 0, 1.0, 0, 0, 0.0, 0, &mut gdi, &mut log));
    }

    #[cfg(not(windows))]
    #[test]
    fn unsupported_backend_reports_err_and_create_fails_cleanly() {
        let mut gdi = UnsupportedWinGdi::new();
        assert_eq!(gdi.last_error(), ERR_UNSUPPORTED);
        let result: GdiResult<i32> = gdi.unsupported();
        assert_eq!(result, Err(GdiError::Unsupported));

        let mut log = RecLog::default();
        let mut font = CWinAPIFont::new();
        assert!(!font.create("Arial", 10, 0, 0, 1.0, 0, 0, 0.0, 0, &mut gdi, &mut log));
        assert_eq!(
            log.msgs,
            vec!["Couldn't create windows font Arial: no font found\n".to_owned()]
        );
        assert_eq!(gdi.last_error(), GdiError::Unsupported);

        // Direct sentinel'ы каждого метода — без паник и без записи в DIB.
        assert_eq!(gdi.create_compatible_dc(), 0);
        assert_eq!(
            gdi.create_font_a(16, 0, 0, 0, 700, false, false, false, 1, 0, 0, 2, 0x10, "Arial"),
            None
        );
        assert_eq!(gdi.get_text_metrics(0), None);
        assert_eq!(
            gdi.get_glyph_outline(0, 65, GGO_GRAY8_BITMAP, &MAT2_IDENTITY, None),
            GlyphOutline::default()
        );
        let mut dib = [7u8; 4];
        gdi.ext_text_out_w(0, &mut dib, &[65]);
        assert_eq!(dib, [7, 7, 7, 7]);
        assert_eq!(gdi.last_error(), GdiError::Unsupported);
    }
}
