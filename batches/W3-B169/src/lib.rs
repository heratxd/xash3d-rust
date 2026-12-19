//! Порт `xash3d/mainui/font/BitmapFont.h` (43 строки) +
//! `BitmapFont.cpp` (121 строка) — `CBitmapFont`, bitmap-фонт-бэкенд
//! на встроенной 16x16 BMP-таблице `menufont_bmp`.
//!
//! В Rust наследования нет: [`BitmapFont`] содержит подобъект базы
//! [`BaseFont`] (локальная минимальная копия `CBaseFont` из
//! `BaseFontBackend.h/.cpp`, поля и геттеры — дословно оттуда), а все
//! вызовы движка (`EngFuncs::PIC_Load/PIC_Width/PIC_Height/PIC_Set/
//! PIC_DrawTrans/PIC_DrawAdditive`, `Con_DPrintf`) вынесены в локальный
//! трейт [`BitmapFontBackend`].
//!
//! Сам массив `menufont_bmp` (32888 байт) — отдельный батч W3-B138
//! (`MENU_FONT_BMP`): здесь он не дублируется, а передаётся параметром
//! [`BitmapFont::create`] на интеграции (см. SUMMARY.md, NEEDS).
//! Таблица cp1251 локально тоже dedup (канон — `Utils.cpp`).

use std::borrow::Cow;

// =====================================================================
// Dedup-типы зависимостей. integrator: dedup — свести с общими модулями.
// =====================================================================

/// integrator: dedup — C (`extdll_menu.h`): `typedef unsigned char byte;`.
pub type byte = u8;

/// integrator: dedup — C (`engine/menu_int.h:23`): `typedef int HIMAGE;`.
pub type HIMAGE = i32;

/// dedup wave2D: `Point`/`Size` — канон `xtypes` (Primitive.h/Coord.h).
/// Локальные определения и `impl new` удалены (канон тождествен по полям/`new`,
/// `const fn` — суперсет). Публичные имена сохранены re-export'ом.
pub use xtypes::{Point, Size};

/// integrator: dedup — C (`common/wrect.h:19-22`):
/// `typedef struct wrect_s { int left, right, top, bottom; } wrect_t;`
/// (порядок полей как в C).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WRect {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

/// integrator: dedup — C (`mainui/font/BaseFontBackend.h:28-34`):
/// `struct charRange_t { int chMin, chMax; const int *sequence; int size; }`.
/// В Rust указатель заменён срезом (время жизни `'a`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharRange<'a> {
    pub ch_min: i32,
    pub ch_max: i32,
    pub sequence: &'a [i32],
    pub size: i32,
}

// ---------------------------------------------------------------------------
// Dedup: макросы цвета Utils.h:74-77 и Q_strncpy Utils.h:153+
// ---------------------------------------------------------------------------

/// integrator: dedup — C (`Utils.h:75`): `#define Red(x) (((x) & 0xFF0000) >> 16)`.
pub fn red(color: u32) -> i32 {
    ((color & 0x00FF_0000) >> 16) as i32
}

/// integrator: dedup — C (`Utils.h:76`): `#define Green(x) (((x) & 0xFF00) >> 8)`.
pub fn green(color: u32) -> i32 {
    ((color & 0x0000_FF00) >> 8) as i32
}

/// integrator: dedup — C (`Utils.h:77`): `#define Blue(x) (((x) & 0xFF) >> 0)`.
pub fn blue(color: u32) -> i32 {
    (color & 0x0000_00FF) as i32
}

/// integrator: dedup — C (`Utils.h:74`): `#define Alpha(x) (((x) & 0xFF000000) >> 24)`.
pub fn alpha(color: u32) -> i32 {
    ((color & 0xFF00_0000) >> 24) as i32
}

/// integrator: dedup — C (`mainui/Utils.h:153-...`): `Q_strncpy(dst, src, size)`:
/// копирует не более `size-1` байт `src` в `dst` и завершает NUL; остаток
/// буфера после NUL не трогает (как C). Возврат — число скопированных
/// байт без завершающего NUL (в оригинале вызывающий возврат игнорирует).
/// Пустой `dst` / пустой `src` — 0 (ветки `!dst || !src || !size`).
pub fn q_strncpy(dst: &mut [u8], src: &str) -> usize {
    if dst.is_empty() || src.is_empty() {
        return 0;
    }
    let src_bytes = src.as_bytes();
    let n = src_bytes.len().min(dst.len() - 1);
    dst[..n].copy_from_slice(&src_bytes[..n]);
    dst[n] = 0;
    n
}

// ---------------------------------------------------------------------------
// Dedup: таблица cp1251 (Utils.cpp:413-422) — verbatim.
// ---------------------------------------------------------------------------

/// integrator: dedup — C (`mainui/Utils.cpp:413-422`):
/// `const int table_cp1251[64]` — Unicode-код -> индекс в CP1251 (0x80..0xBF).
/// Используется только поиском в [`glyph_code`].
pub const TABLE_CP1251: [i32; 64] = [
    0x0402, 0x0403, 0x201A, 0x0453, 0x201E, 0x2026, 0x2020, 0x2021,
    0x20AC, 0x2030, 0x0409, 0x2039, 0x040A, 0x040C, 0x040B, 0x040F,
    0x0452, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x007F, 0x2122, 0x0459, 0x203A, 0x045A, 0x045C, 0x045B, 0x045F,
    0x00A0, 0x040E, 0x045E, 0x0408, 0x00A4, 0x0490, 0x00A6, 0x00A7,
    0x0401, 0x00A9, 0x0404, 0x00AB, 0x00AC, 0x00AD, 0x00AE, 0x0407,
    0x00B0, 0x00B1, 0x0406, 0x0456, 0x0491, 0x00B5, 0x00B6, 0x00B7,
    0x0451, 0x2116, 0x0454, 0x00BB, 0x0458, 0x0405, 0x0455, 0x0457,
];

/// integrator: dedup — verbatim-алиас C-имени (`const int table_cp1251[64]`).
#[allow(non_upper_case_globals)]
pub const table_cp1251: &[i32; 64] = &TABLE_CP1251;

// ---------------------------------------------------------------------------
// Ремап символа в код листа 16x16 (BitmapFont.cpp:83-93) — дословно,
// включая привязку else и отсутствие break в поиске.
// ---------------------------------------------------------------------------

/// Код глифа в листе 16x16 для Unicode-символа `ch`
/// (`CBitmapFont::DrawCharacter`, BitmapFont.cpp:83-93).
///
/// Дословно как в C++:
///
/// * `0x0410..=0x042F` (А..Я) -> `ch - 0x410 + 0xC0`;
/// * затем **отдельный** `if`: `0x0430..=0x044F` (а..я) ->
///   `ch - 0x430 + 0xE0`, **иначе** поиск по [`TABLE_CP1251`]:
///   при совпадении `ch = i + 0x80`. Из-за привязки `else` именно ко
///   второму `if` верхние А..Я после ремапа всё же проходят поиск
///   (совпадений там нет — таблица не содержит 0xC0..0xDF, результат
///   не меняется). Поиск без `break`: цикл идёт до конца, при
///   повторном совпадении с уже заменённым `ch` победит последнее.
pub fn glyph_code(mut ch: i32) -> i32 {
    if (0x0410..=0x042F).contains(&ch) {
        ch = ch - 0x0410 + 0x00C0;
    }
    if (0x0430..=0x044F).contains(&ch) {
        ch = ch - 0x0430 + 0x00E0;
    } else {
        for i in 0..64 {
            if TABLE_CP1251[i] == ch {
                ch = i as i32 + 0x0080;
            }
        }
    }
    ch
}

/// Прямоугольник глифа `code` в листе картинки `image_width`x`image_height`
/// (`CBitmapFont::DrawCharacter`, BitmapFont.cpp:100-113), float-арифметика
/// `f32` как в оригинале; присвоения в `wrect_t` (int) — усечение к нулю.
///
/// * `col = (code & 15) * 0.0625 + 0.5/256`
/// * `row = (code >> 4) * 0.0625 + 0.5/256`
/// * `size = 0.0625 - 1/256`
/// * `top = h*row`, `left = w*col`,
///   `bottom = top + h*size`, `right = left + w*size`
///   (в C++ `top`/`left` к моменту правых выражений уже усечены в int —
///   сохранено).
pub fn glyph_rect(code: i32, image_width: i32, image_height: i32) -> WRect {
    let col = (code & 15) as f32 * 0.0625 + (0.5f32 / 256.0f32);
    let row = (code >> 4) as f32 * 0.0625 + (0.5f32 / 256.0f32);
    let size = 0.0625f32 - (1.0f32 / 256.0f32);

    let w = image_width as f32;
    let h = image_height as f32;

    let top = (h * row) as i32;
    let left = (w * col) as i32;
    let bottom = (top as f32 + h * size) as i32;
    let right = (left as f32 + w * size) as i32;

    WRect {
        left,
        right,
        top,
        bottom,
    }
}

// ---------------------------------------------------------------------------
// CBaseFont: локальная dedup-копия подобъекта базы
// (BaseFontBackend.h:36-117, ctor — BaseFontBackend.cpp:20-28).
// ---------------------------------------------------------------------------

/// integrator: dedup with `CBaseFont` (`mainui/font/BaseFontBackend.h/.cpp`).
///
/// Локальная минимальная копия базового подобъекта: только поля, которые
/// трогает/наблюдает `CBitmapFont` (Create пишет их все, кроме
/// `m_bAdditive`), и публичные геттеры BaseFontBackend.h:55-63,73.
/// Методы базы вне BitmapFont (`IsEqualTo`, `DebugDraw`, `GetTextureName`,
/// protected `Apply*`, реестр глифов `m_glyphs`) здесь не моделируются —
/// при интеграции заменить полным каноническим портом.
///
/// Расхождение с C++: в ctor `CBaseFont` поля `m_iScanlineOffset`,
/// `m_iScanlineScale`, `m_iOutlineSize`, `m_bAdditive` не перечислены в
/// списке инициализации (индетерминированы до Create); здесь всё ноль.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BaseFont {
    /// `char m_szName[32]` (BaseFontBackend.h:81).
    name_buf: [u8; 32],
    /// `int m_iTall, m_iWeight, m_iFlags, m_iHeight, m_iMaxCharWidth` (строка 82).
    tall: i32,
    weight: i32,
    flags: i32,
    height: i32,
    max_char_width: i32,
    /// `int m_iAscent` (строка 83).
    ascent: i32,
    /// `bool m_bAdditive` (строка 84) — CBitmapFont не трогает.
    additive: bool,
    /// `int m_iBlur; float m_fBrighten` (строки 87-88).
    blur: i32,
    brighten: f32,
    /// `int m_iScanlineOffset; float m_fScanlineScale` (строки 91-92).
    scanline_offset: i32,
    scanline_scale: f32,
    /// `int m_iOutlineSize` (строка 95).
    outline_size: i32,
    /// `int m_iEllipsisWide` (строка 96).
    ellipsis_wide: i32,
}

impl BaseFont {
    /// `CBaseFont()` (BaseFontBackend.cpp:20-28): всё value-init в ноль.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Q_strncpy(m_szName, name, sizeof(m_szName))` без предобнуления буфера,
    /// как вызов в Create (байты после NUL от прошлого имени не видны
    /// через [`BaseFont::get_name`], ровно как в C).
    fn set_name(&mut self, name: &str) {
        q_strncpy(&mut self.name_buf, name);
    }

    /// `GetHeight()` (BaseFontBackend.h:55): `m_iHeight + GetEfxOffset()`.
    pub fn get_height(&self) -> i32 {
        self.height + self.get_efx_offset()
    }

    /// `GetTall()` (BaseFontBackend.h:56).
    pub fn get_tall(&self) -> i32 {
        self.tall
    }

    /// `GetName()` (BaseFontBackend.h:57): C-строка до первого NUL.
    /// `Q_strncpy` режет по байтам — суррогат/рваная UTF-8-граница при
    /// длинном имени даёт lossy-результат (имена шрифтов ASCII).
    pub fn get_name(&self) -> Cow<'_, str> {
        let end = self
            .name_buf
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(self.name_buf.len());
        String::from_utf8_lossy(&self.name_buf[..end])
    }

    /// `GetAscent()` (BaseFontBackend.h:58).
    pub fn get_ascent(&self) -> i32 {
        self.ascent
    }

    /// `GetMaxCharWidth()` (BaseFontBackend.h:59).
    pub fn get_max_char_width(&self) -> i32 {
        self.max_char_width
    }

    /// `GetFlags()` (BaseFontBackend.h:60).
    pub fn get_flags(&self) -> i32 {
        self.flags
    }

    /// `GetWeight()` (BaseFontBackend.h:61).
    pub fn get_weight(&self) -> i32 {
        self.weight
    }

    /// `GetEfxOffset()` (BaseFontBackend.h:62): `m_iBlur + m_iOutlineSize`.
    pub fn get_efx_offset(&self) -> i32 {
        self.blur + self.outline_size
    }

    /// `GetEllipsisWide()` (BaseFontBackend.h:73; в C++ не const).
    pub fn get_ellipsis_wide(&self) -> i32 {
        self.ellipsis_wide
    }

    // Derived-акцессоры protected-полей базы (в C++ — protected-члены,
    // снаружи недоступны; здесь нужны тестам/интегратору).

    /// `m_iBlur`.
    pub fn blur(&self) -> i32 {
        self.blur
    }

    /// `m_fBrighten`.
    pub fn brighten(&self) -> f32 {
        self.brighten
    }

    /// `m_iOutlineSize`.
    pub fn outline_size(&self) -> i32 {
        self.outline_size
    }

    /// `m_iScanlineOffset`.
    pub fn scanline_offset(&self) -> i32 {
        self.scanline_offset
    }

    /// `m_fScanlineScale`.
    pub fn scanline_scale(&self) -> f32 {
        self.scanline_scale
    }

    /// `m_bAdditive`.
    pub fn is_additive(&self) -> bool {
        self.additive
    }
}

/// C++-имя базового класса (для traceability при интеграции).
pub type CBaseFont = BaseFont;

// ---------------------------------------------------------------------------
// Backend-шов: EngFuncs (PIC_*/Con_DPrintf)
// ---------------------------------------------------------------------------

/// Окружение движка для [`BitmapFont`]: статические обёртки `EngFuncs`
/// из `enginecallback_menu.h` и `Con_DPrintf`.
///
/// * `pic_load` — `PIC_Load(name, raw, size, flags)` (строки 37-38);
///   в Create зовётся с `name = "#XASH_SYSTEMFONT_001.bmp"`,
///   `data = menufont_bmp`, `flags = 0`.
/// * `pic_width` / `pic_height` — строки 43-46.
/// * `pic_set` — строка 51 (+ тело в EngineCallback.cpp:20-25).
/// * `pic_draw_trans` / `pic_draw_additive` — строки 57-60 (вариант
///   `(x, y, width, height, prc)`).
/// * `con_dprintf` — `Con_DPrintf(fmt)` (enginecallback; в стабах
///   BitmapFont.cpp константные строки с `\n`).
pub trait BitmapFontBackend {
    fn pic_load(&mut self, name: &str, data: &[u8], flags: i32) -> HIMAGE;
    fn pic_width(&mut self, h_pic: HIMAGE) -> i32;
    fn pic_height(&mut self, h_pic: HIMAGE) -> i32;
    fn pic_set(&mut self, h_pic: HIMAGE, r: i32, g: i32, b: i32, a: i32);
    fn pic_draw_trans(&mut self, x: i32, y: i32, width: i32, height: i32, rect: &WRect);
    fn pic_draw_additive(&mut self, x: i32, y: i32, width: i32, height: i32, rect: &WRect);
    fn con_dprintf(&mut self, msg: &str);
}

/// Пустой backend: картинка не грузится (0), размеры 0, всё остальное no-op.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopBitmapFontBackend;

impl BitmapFontBackend for NoopBitmapFontBackend {
    fn pic_load(&mut self, _name: &str, _data: &[u8], _flags: i32) -> HIMAGE {
        0
    }
    fn pic_width(&mut self, _h_pic: HIMAGE) -> i32 {
        0
    }
    fn pic_height(&mut self, _h_pic: HIMAGE) -> i32 {
        0
    }
    fn pic_set(&mut self, _h_pic: HIMAGE, _r: i32, _g: i32, _b: i32, _a: i32) {}
    fn pic_draw_trans(&mut self, _x: i32, _y: i32, _width: i32, _height: i32, _rect: &WRect) {}
    fn pic_draw_additive(&mut self, _x: i32, _y: i32, _width: i32, _height: i32, _rect: &WRect) {}
    fn con_dprintf(&mut self, _msg: &str) {}
}

/// Имя встроенной картинки листа шрифта
/// (BitmapFont.cpp:41: `"#XASH_SYSTEMFONT_001.bmp"`).
pub const SYSTEM_FONT_NAME: &str = "#XASH_SYSTEMFONT_001.bmp";

// ---------------------------------------------------------------------------
// CBitmapFont (BitmapFont.h:21-41, BitmapFont.cpp:21-121)
// ---------------------------------------------------------------------------

/// `class CBitmapFont : public CBaseFont` (BitmapFont.h:21).
///
/// Композиция вместо наследования: поле `base` — подобъект `CBaseFont`.
/// Приватные поля C++ (`hImage`, `iImageWidth`, `iImageHeight`) — поля
/// с derived-акцессорами [`BitmapFont::h_image`] и др.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BitmapFont {
    /// Базовый подобъект `CBaseFont`.
    base: BaseFont,
    /// `HIMAGE hImage` (BitmapFont.h:39) — 0 до Create / при провале загрузки.
    h_image: HIMAGE,
    /// `int iImageWidth` (BitmapFont.h:40).
    i_image_width: i32,
    /// `int iImageHeight` (BitmapFont.h:40).
    i_image_height: i32,
}

impl BitmapFont {
    /// `CBitmapFont() : CBaseFont(), hImage(0) {}` (BitmapFont.cpp:21).
    ///
    /// Расхождение: `iImageWidth/iImageHeight` в C++ ctor не инициализированы
    /// (индетерминированы до Create); здесь 0.
    pub fn new() -> Self {
        Self::default()
    }

    /// `bool Create(name, tall, weight, blur, brighten, outlineSize,
    /// scanlineOffset, scanlineScale, flags)` (BitmapFont.cpp:24-49) — дословно:
    ///
    /// * `Q_strncpy(m_szName, name, 32)` под-объекта базы;
    /// * `m_iHeight = m_iTall = tall`, `m_iWeight`, `m_iFlags`, `m_iBlur`,
    ///   `m_fBrighten`, `m_iOutlineSize`, `m_iScanlineOffset`,
    ///   `m_fScanlineScale`; `m_iAscent = 0`, `m_iMaxCharWidth = 0`;
    /// * `hImage = PIC_Load("#XASH_SYSTEMFONT_001.bmp", menufont_bmp, sizeof, 0)`;
    /// * `iImageWidth = PIC_Width(hImage)`, `iImageHeight = PIC_Height(hImage)`
    ///   (зовутся даже при `hImage == 0`);
    /// * `GetCharABCWidths('.', a, m_iEllipsisWide, c)`, затем `m_iEllipsisWide *= 3`;
    /// * возврат `hImage != 0`.
    ///
    /// Параметр `menu_font_bmp` — `menufont_bmp` из C (отдельный батч
    /// W3-B138, `&MENU_FONT_BMP`, 32888 байт): в C он compile-time const,
    /// здесь передаётся явно — интегратор подставляет канонический массив.
    #[allow(clippy::too_many_arguments)]
    pub fn create<B: BitmapFontBackend>(
        &mut self,
        backend: &mut B,
        menu_font_bmp: &[u8],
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
        self.base.set_name(name); // Q_strncpy( m_szName, name, sizeof( m_szName ) )
        self.base.height = tall;
        self.base.tall = tall;
        self.base.weight = weight;
        self.base.flags = flags;

        self.base.blur = blur;
        self.base.brighten = brighten;

        self.base.outline_size = outline_size;

        self.base.scanline_offset = scanline_offset;
        self.base.scanline_scale = scanline_scale;
        self.base.ascent = 0;
        self.base.max_char_width = 0;

        self.h_image = backend.pic_load(SYSTEM_FONT_NAME, menu_font_bmp, 0);
        self.i_image_width = backend.pic_width(self.h_image);
        self.i_image_height = backend.pic_height(self.h_image);

        let (_, b, _) = self.get_char_abc_widths('.' as i32);
        self.base.ellipsis_wide = b;
        self.base.ellipsis_wide *= 3;

        self.h_image != 0
    }

    /// `void GetCharRGBA(ch, pt, sz, rgba, drawSize) override` (BitmapFont.cpp:51-55).
    ///
    /// В оригинале — `// stub!`: только `Con_DPrintf("CBitmapFont::GetCharRGBA\n")`,
    /// аргументы и `drawSize` не трогаются.
    pub fn get_char_rgba<B: BitmapFontBackend>(
        &self,
        backend: &mut B,
        _ch: i32,
        _pt: Point,
        _sz: Size,
        _rgba: &mut [u8],
        _draw_size: &mut Size,
    ) {
        backend.con_dprintf("CBitmapFont::GetCharRGBA\n");
    }

    /// `void GetCharABCWidths(int ch, int &a, int &b, int &c) override`
    /// (BitmapFont.cpp:57-63): `(a, b, c)` = `(0, hImage ? m_iHeight/2 : 0, 0)`.
    /// `ch` игнорируется (ширина — половина высоты для любого символа).
    pub fn get_char_abc_widths(&self, _ch: i32) -> (i32, i32, i32) {
        let a = 0;
        let b = if self.h_image != 0 {
            self.base.height / 2
        } else {
            0
        };
        let c = 0;
        (a, b, c)
    }

    /// `bool HasChar(int ch) const` (BitmapFont.cpp:65-71):
    /// ASCII 33..=126 (`!`..`~`) или кириллица `0x0400..=0x045F`.
    pub fn has_char(&self, ch: i32) -> bool {
        if (33..=126).contains(&ch) // ascii
            || (0x0400..=0x045F).contains(&ch)
        // cyrillic
        {
            return true;
        }
        false
    }

    /// `void UploadGlyphsForRanges(charRange_t *range, int rangeSize) override`
    /// (BitmapFont.cpp:73-77). В оригинале — `// stub!`: только
    /// `Con_DPrintf("CBitmapFont::UploadGlyphsForRanges\n")`,
    /// `range`/`rangeSize` игнорируются (сохранены в сигнатуре как в C).
    pub fn upload_glyphs_for_ranges<B: BitmapFontBackend>(
        &self,
        backend: &mut B,
        _range: &[CharRange<'_>],
        _range_size: i32,
    ) {
        backend.con_dprintf("CBitmapFont::UploadGlyphsForRanges\n");
    }

    /// `int DrawCharacter(int ch, Point pt, int charH, unsigned int color,
    /// bool forceAdditive = false) override` (BitmapFont.cpp:79-121) — дословно:
    ///
    /// * ремап `ch` в код листа ([`glyph_code`], cp1251);
    /// * `PIC_Set(hImage, Red(color), Green(color), Blue(color), Alpha(color))`;
    /// * rect глифа 16x16 ([`glyph_rect`]) по `iImageWidth/iImageHeight`;
    /// * `PIC_DrawAdditive(pt.x, pt.y, charH/2, charH, &rc)` при
    ///   `force_additive`, иначе `PIC_DrawTrans(...)` тех же аргументов;
    /// * возврат `charH / 2`.
    ///
    /// `hImage` не проверяется: без Create (размеры 0) всё равно зовутся
    /// Set/Draw с нулевым rect — как в C++.
    pub fn draw_character<B: BitmapFontBackend>(
        &self,
        backend: &mut B,
        ch: i32,
        pt: Point,
        char_h: i32,
        color: u32,
        force_additive: bool,
    ) -> i32 {
        // let's say we have twice lower width from height
        // cp1251 now
        let code = glyph_code(ch);

        // Draw character doesn't works with alpha override
        backend.pic_set(
            self.h_image,
            red(color),
            green(color),
            blue(color),
            alpha(color),
        );

        let rc = glyph_rect(code, self.i_image_width, self.i_image_height);

        if force_additive {
            backend.pic_draw_additive(pt.x, pt.y, char_h / 2, char_h, &rc);
        } else {
            backend.pic_draw_trans(pt.x, pt.y, char_h / 2, char_h, &rc);
        }

        char_h / 2
    }

    // --- Доступ к подобъекту базы и его геттерам (BaseFontBackend.h:55-63,73)

    /// Базовый подобъект `CBaseFont`.
    pub fn base(&self) -> &BaseFont {
        &self.base
    }

    /// Базовый подобъект (изменяемый).
    pub fn base_mut(&mut self) -> &mut BaseFont {
        &mut self.base
    }

    /// `GetHeight()` базы: `m_iHeight + m_iBlur + m_iOutlineSize`.
    pub fn get_height(&self) -> i32 {
        self.base.get_height()
    }

    /// `GetTall()` базы.
    pub fn get_tall(&self) -> i32 {
        self.base.get_tall()
    }

    /// `GetName()` базы.
    pub fn get_name(&self) -> Cow<'_, str> {
        self.base.get_name()
    }

    /// `GetAscent()` базы.
    pub fn get_ascent(&self) -> i32 {
        self.base.get_ascent()
    }

    /// `GetMaxCharWidth()` базы.
    pub fn get_max_char_width(&self) -> i32 {
        self.base.get_max_char_width()
    }

    /// `GetFlags()` базы.
    pub fn get_flags(&self) -> i32 {
        self.base.get_flags()
    }

    /// `GetWeight()` базы.
    pub fn get_weight(&self) -> i32 {
        self.base.get_weight()
    }

    /// `GetEfxOffset()` базы.
    pub fn get_efx_offset(&self) -> i32 {
        self.base.get_efx_offset()
    }

    /// `GetEllipsisWide()` базы.
    pub fn get_ellipsis_wide(&self) -> i32 {
        self.base.get_ellipsis_wide()
    }

    // --- Derived-акцессоры приватных полей BitmapFont.h:39-40

    /// `hImage`.
    pub fn h_image(&self) -> HIMAGE {
        self.h_image
    }

    /// `iImageWidth`.
    pub fn image_width(&self) -> i32 {
        self.i_image_width
    }

    /// `iImageHeight`.
    pub fn image_height(&self) -> i32 {
        self.i_image_height
    }
}

/// C++-имя класса (для traceability при интеграции).
pub type CBitmapFont = BitmapFont;

#[cfg(test)]
mod tests {
    use super::*;

    /// Записывающий backend: все швы трекаются с аргументами.
    #[derive(Default)]
    struct Rec {
        load_result: HIMAGE,
        width: i32,
        height: i32,
        loaded: Option<(String, Vec<u8>, i32)>,
        width_calls: Vec<HIMAGE>,
        height_calls: Vec<HIMAGE>,
        set_calls: Vec<(HIMAGE, i32, i32, i32, i32)>,
        /// (additive, x, y, w, h, rect)
        draws: Vec<(bool, i32, i32, i32, i32, WRect)>,
        dprintfs: Vec<String>,
    }

    impl Rec {
        fn loaded_font(width: i32, height: i32) -> Self {
            Self {
                load_result: 7,
                width,
                height,
                ..Self::default()
            }
        }
    }

    impl BitmapFontBackend for Rec {
        fn pic_load(&mut self, name: &str, data: &[u8], flags: i32) -> HIMAGE {
            self.loaded = Some((name.to_string(), data.to_vec(), flags));
            self.load_result
        }
        fn pic_width(&mut self, h_pic: HIMAGE) -> i32 {
            self.width_calls.push(h_pic);
            self.width
        }
        fn pic_height(&mut self, h_pic: HIMAGE) -> i32 {
            self.height_calls.push(h_pic);
            self.height
        }
        fn pic_set(&mut self, h_pic: HIMAGE, r: i32, g: i32, b: i32, a: i32) {
            self.set_calls.push((h_pic, r, g, b, a));
        }
        fn pic_draw_trans(&mut self, x: i32, y: i32, width: i32, height: i32, rect: &WRect) {
            self.draws.push((false, x, y, width, height, *rect));
        }
        fn pic_draw_additive(&mut self, x: i32, y: i32, width: i32, height: i32, rect: &WRect) {
            self.draws.push((true, x, y, width, height, *rect));
        }
        fn con_dprintf(&mut self, msg: &str) {
            self.dprintfs.push(msg.to_string());
        }
    }

    const DUMMY_BMP: &[u8] = b"BM\x01\x02\x03";

    #[test]
    fn ctor_zeroed() {
        let f = BitmapFont::new();
        assert_eq!(f.h_image(), 0);
        assert_eq!(f.image_width(), 0);
        assert_eq!(f.image_height(), 0);
        assert_eq!(f.get_height(), 0);
        assert_eq!(f.get_tall(), 0);
        assert_eq!(f.get_name().as_ref(), "");
        assert_eq!(f.get_ellipsis_wide(), 0);
        // hImage == 0 -> b = 0 (BitmapFont.cpp:60-62)
        assert_eq!(f.get_char_abc_widths('.' as i32), (0, 0, 0));
        assert_eq!(BitmapFont::default(), f);
    }

    #[test]
    fn create_success_stores_everything_and_loads_system_font() {
        let mut f = BitmapFont::new();
        let mut rec = Rec::loaded_font(256, 256);
        let ok = f.create(
            &mut rec, DUMMY_BMP, "Tahoma", 24, 700, 2, 1.5, 3, 4, 0.5, 0x11,
        );
        assert!(ok);
        // PIC_Load("#XASH_SYSTEMFONT_001.bmp", menufont_bmp, sizeof, 0)
        assert_eq!(
            rec.loaded,
            Some((SYSTEM_FONT_NAME.to_string(), DUMMY_BMP.to_vec(), 0))
        );
        assert_eq!(rec.width_calls, [7]);
        assert_eq!(rec.height_calls, [7]);
        assert_eq!(f.h_image(), 7);
        assert_eq!(f.image_width(), 256);
        assert_eq!(f.image_height(), 256);
        // Поля базы (BitmapFont.cpp:26-39)
        assert_eq!(f.get_name().as_ref(), "Tahoma");
        assert_eq!(f.get_tall(), 24);
        assert_eq!(f.get_weight(), 700);
        assert_eq!(f.get_flags(), 0x11);
        assert_eq!(f.base().blur(), 2);
        assert_eq!(f.base().brighten(), 1.5);
        assert_eq!(f.base().outline_size(), 3);
        assert_eq!(f.base().scanline_offset(), 4);
        assert_eq!(f.base().scanline_scale(), 0.5);
        assert_eq!(f.get_ascent(), 0);
        assert_eq!(f.get_max_char_width(), 0);
        // GetHeight = m_iHeight + blur + outline = 24+2+3
        assert_eq!(f.get_height(), 29);
        assert_eq!(f.get_efx_offset(), 5);
        // ellipsis: b = height/2 = 12, *= 3 -> 36
        assert_eq!(f.get_ellipsis_wide(), 36);
    }

    #[test]
    fn create_failure_still_queries_size_and_zeroes_ellipsis() {
        let mut f = BitmapFont::new();
        let mut rec = Rec::default(); // load_result = 0
        rec.width = 111;
        rec.height = 222;
        let ok = f.create(&mut rec, DUMMY_BMP, "X", 24, 0, 0, 0.0, 0, 0, 1.0, 0);
        assert!(!ok);
        // PIC_Width/PIC_Height зовутся с hImage == 0, как в C++
        assert_eq!(rec.width_calls, [0]);
        assert_eq!(rec.height_calls, [0]);
        assert_eq!(f.image_width(), 111);
        assert_eq!(f.image_height(), 222);
        // b = 0 при hImage == 0 -> ellipsis 0, хотя height выставлен
        assert_eq!(f.get_ellipsis_wide(), 0);
        assert_eq!(f.get_char_abc_widths('.' as i32), (0, 0, 0));
    }

    #[test]
    fn create_truncates_name_to_31_bytes() {
        let mut f = BitmapFont::new();
        let mut rec = Rec::loaded_font(256, 256);
        let long = "A".repeat(40);
        assert!(f.create(&mut rec, DUMMY_BMP, &long, 16, 0, 0, 0.0, 0, 0, 1.0, 0));
        assert_eq!(f.get_name().as_ref(), "A".repeat(31).as_str());
    }

    #[test]
    fn abc_widths_half_height_for_any_char_when_loaded() {
        let mut f = BitmapFont::new();
        let mut rec = Rec::loaded_font(256, 256);
        assert!(f.create(&mut rec, DUMMY_BMP, "F", 25, 0, 0, 0.0, 0, 0, 1.0, 0));
        // 25/2 = 12 (целочисленное деление C), ch игнорируется
        assert_eq!(f.get_char_abc_widths(0), (0, 12, 0));
        assert_eq!(f.get_char_abc_widths('x' as i32), (0, 12, 0));
        assert_eq!(f.get_char_abc_widths(0x0410), (0, 12, 0));
    }

    #[test]
    fn has_char_ascii_and_cyrillic_only() {
        let f = BitmapFont::new();
        assert!(!f.has_char(0));
        assert!(!f.has_char(32)); // space — ниже 33
        assert!(f.has_char(33)); // '!'
        assert!(f.has_char('A' as i32));
        assert!(f.has_char(126)); // '~'
        assert!(!f.has_char(127));
        assert!(f.has_char(0x0400));
        assert!(f.has_char(0x0410));
        assert!(f.has_char(0x045F));
        assert!(!f.has_char(0x0460));
        assert!(!f.has_char(0x03FF));
        assert!(!f.has_char(-1));
    }

    #[test]
    fn get_char_rgba_is_stub_dprintf_only() {
        let f = BitmapFont::new();
        let mut rec = Rec::default();
        let mut rgba = [1u8, 2, 3, 4];
        let mut draw_size = Size::new(9, 9);
        f.get_char_rgba(
            &mut rec,
            'A' as i32,
            Point::new(1, 2),
            Size::new(3, 4),
            &mut rgba,
            &mut draw_size,
        );
        assert_eq!(rec.dprintfs, ["CBitmapFont::GetCharRGBA\n"]);
        assert_eq!(rgba, [1, 2, 3, 4]);
        assert_eq!(draw_size, Size::new(9, 9)); // не тронут, как в C++
    }

    #[test]
    fn upload_glyphs_is_stub_dprintf_only() {
        let f = BitmapFont::new();
        let mut rec = Rec::default();
        let seq: &[i32] = &[1, 2, 3];
        let ranges = [CharRange {
            ch_min: 0x410,
            ch_max: 0x42F,
            sequence: seq,
            size: 3,
        }];
        f.upload_glyphs_for_ranges(&mut rec, &ranges, 1);
        assert_eq!(rec.dprintfs, ["CBitmapFont::UploadGlyphsForRanges\n"]);
        assert!(rec.loaded.is_none() && rec.draws.is_empty() && rec.set_calls.is_empty());
    }

    #[test]
    fn glyph_code_cyrillic_and_cp1251_remap() {
        // ASCII — без изменений
        assert_eq!(glyph_code('A' as i32), 0x41);
        assert_eq!(glyph_code(0), 0);
        // Верхняя кириллица А..Я -> 0xC0..0xDF
        assert_eq!(glyph_code(0x0410), 0x00C0);
        assert_eq!(glyph_code(0x042F), 0x00DF);
        // Нижняя кириллица а..я -> 0xE0..0xFF
        assert_eq!(glyph_code(0x0430), 0x00E0);
        assert_eq!(glyph_code(0x044F), 0x00FF);
        // Таблица cp1251: индекс + 0x80 (Utils.cpp:413-422)
        assert_eq!(glyph_code(0x0402), 0x80); // индекс 0
        assert_eq!(glyph_code(0x20AC), 0x88); // индекс 8 (€)
        assert_eq!(glyph_code(0x007F), 0x98); // индекс 24
        assert_eq!(glyph_code(0x00A0), 0xA0); // индекс 32
        assert_eq!(glyph_code(0x0401), 0xA8); // индекс 40 (Ё)
        assert_eq!(glyph_code(0x0451), 0xB8); // индекс 56 (ё)
        // Неизвестные Unicode — без изменений
        assert_eq!(glyph_code(0x4E2D), 0x4E2D);
    }

    #[test]
    fn glyph_rect_16x16_grid() {
        // 'A' = 65: col=1, row=4 на листе 256x256 -> left 16, top 64, size 15px
        assert_eq!(
            glyph_rect(0x41, 256, 256),
            WRect {
                left: 16,
                right: 31,
                top: 64,
                bottom: 79
            }
        );
        // 0xC0: col=0, row=12
        assert_eq!(
            glyph_rect(0xC0, 256, 256),
            WRect {
                left: 0,
                right: 15,
                top: 192,
                bottom: 207
            }
        );
        // Нулевые размеры (до Create) — нулевой rect
        assert_eq!(glyph_rect(0x41, 0, 0), WRect::default());
    }

    #[test]
    fn draw_character_ascii_transparent() {
        let mut f = BitmapFont::new();
        let mut rec = Rec::loaded_font(256, 256);
        assert!(f.create(&mut rec, DUMMY_BMP, "F", 24, 0, 0, 0.0, 0, 0, 1.0, 0));

        let mut draw = Rec::default();
        let w = f.draw_character(
            &mut draw,
            'A' as i32,
            Point::new(10, 20),
            32,
            0x1122_3344,
            false,
        );
        assert_eq!(w, 16); // charH / 2
        // PIC_Set(hImage, Red, Green, Blue, Alpha) = (7, 0x22, 0x33, 0x44, 0x11)
        assert_eq!(draw.set_calls, [(7, 0x22, 0x33, 0x44, 0x11)]);
        assert_eq!(
            draw.draws,
            [(
                false,
                10,
                20,
                16,
                32,
                WRect {
                    left: 16,
                    right: 31,
                    top: 64,
                    bottom: 79
                }
            )]
        );
    }

    #[test]
    fn draw_character_cyrillic_upper_additive() {
        let mut f = BitmapFont::new();
        let mut rec = Rec::loaded_font(256, 256);
        assert!(f.create(&mut rec, DUMMY_BMP, "F", 24, 0, 0, 0.0, 0, 0, 1.0, 0));

        let mut draw = Rec::default();
        // 0x0410 (А) -> код листа 0xC0 (col 0, row 12)
        let w = f.draw_character(&mut draw, 0x0410, Point::new(3, 4), 20, 0xFFFF_FFFF, true);
        assert_eq!(w, 10);
        assert_eq!(draw.set_calls, [(7, 255, 255, 255, 255)]);
        assert_eq!(
            draw.draws,
            [(
                true,
                3,
                4,
                10,
                20,
                WRect {
                    left: 0,
                    right: 15,
                    top: 192,
                    bottom: 207
                }
            )]
        );
    }

    #[test]
    fn draw_character_without_create_uses_zero_image() {
        // До Create hImage=0, размеры 0: Set/Draw всё равно зовутся (как в C++)
        let f = BitmapFont::new();
        let mut draw = Rec::default();
        let w = f.draw_character(&mut draw, 'A' as i32, Point::new(0, 0), 16, 0, false);
        assert_eq!(w, 8);
        assert_eq!(draw.set_calls, [(0, 0, 0, 0, 0)]);
        assert_eq!(draw.draws, [(false, 0, 0, 8, 16, WRect::default())]);
    }

    #[test]
    fn color_macros_match_utils_h() {
        assert_eq!(red(0x1122_3344), 0x22);
        assert_eq!(green(0x1122_3344), 0x33);
        assert_eq!(blue(0x1122_3344), 0x44);
        assert_eq!(alpha(0x1122_3344), 0x11);
        assert_eq!(alpha(0), 0);
    }

    #[test]
    fn noop_backend_create_fails() {
        let mut f = BitmapFont::new();
        let mut noop = NoopBitmapFontBackend;
        assert!(!f.create(&mut noop, DUMMY_BMP, "F", 24, 0, 0, 0.0, 0, 0, 1.0, 0));
        assert_eq!(f.h_image(), 0);
    }

    #[test]
    fn q_strncpy_truncates_and_terminates() {
        let mut buf = [0xFFu8; 8];
        assert_eq!(q_strncpy(&mut buf, "abc"), 3);
        assert_eq!(&buf[..4], b"abc\0");
        let mut buf = [0u8; 4];
        assert_eq!(q_strncpy(&mut buf, "abcdef"), 3);
        assert_eq!(&buf, b"abc\0");
    }
}
