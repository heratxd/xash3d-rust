//! Порт `xash3d/mainui/font/FontManager.{h,cpp}` (86 + 534 строки) —
//! менеджер шрифтов главного меню Xash3D: реестр `CBaseFont*`, билдер
//! `CFontBuilder`, текстовые метрики (`GetTextSize`/`CutText`/высоты),
//! `VidInit` дефолтных шрифтов.
//!
//! Граница порта:
//! - Вся логика именно `FontManager.cpp` перенесена реально: хендлы
//!   `index+1`, дедуп билдера, фолбэк на битмапный шрифт, форсированная
//!   замена слота, байтовый UTF-цикл текстовых функций, `GetTextHeight`
//!   с удвоением высоты на `\n` (баг оригинала сохранён, см. ниже).
//! - Бэкенды шрифтов (`CBaseFont`: FreeType/STB/WinAPI/Bitmap, глифы,
//!   текстуры `PIC_Load`, `UploadGlyphsForRanges`) — НЕ этот файл:
//!   они заменены локальным трейтом [`BaseFont`] + трейтом фабрики
//!   [`FontFactory`] (создание первичного/битмапного шрифта,
//!   `Sys_DoubleTime`, `Con_DPrintf`). Интегратор подставит реальные
//!   бэкенды при слиянии.
//! - `uiStatic` (глобалка из BaseMenu.h) — трейт [`UiStaticFonts`] +
//!   минимальный локальный [`UiStatic`] (только шрифтовые поля и
//!   `scale_y`), помечен `integrator: dedup`.
//! - `EngFuncs::UtfProcessChar` — локальная автоматная реплика
//!   `Con_UtfProcessChar` (FWGS-ветка, дефолт сборки) [`UtfDecoder`],
//!   плюс cp1251-ветка `#else` отдельной функцией. Dedup с движковым
//!   `Utils`-портом при слиянии.
//! - Глобалка `g_FontMgr` в Rust не моделируется (нет места для
//!   владеющего экземпляра без ленивой инициализации) — менеджер
//!   создаёт интегратор; [`FontBuilder::create`] принимает `&mut
//!   FontManager` вместо обращения к глобалке. См. NEEDS в SUMMARY.md.
//!
//! Сохранённые особенности/баги оригинала (осознанно, не чинить здесь):
//! - `GetFontByName` возвращает **0-based** индекс `i`, а не хендл `i+1`
//!   (в C++ это баг: возвращённое значение как хендл невалидно).
//! - `GetTextHeight`: `height += height` на каждый `\n` — высота
//!   удваивается, а не прибавляется `fontTall`.
//! - Форсированный путь билдера возвращает индекс из `InsertBefore`
//!   (без `+1`), в отличие от `AddToTail()+1`.
//! - Дедуп в билдере работает только при `force_handle == 0`
//!   (`if (!m_hForceHandle)`); при дефолтном `-1` поиск пропускается.
//! - `GetCharacterWidthScaled`/`GetTextWideScaled`/`CutText` масштабируют
//!   только при `SCALE_FONTS` (мобильные/`MAINUI_FONT_SCALE`); на десктопе
//!   (дефолт CMake того и другого нет) — без масштаба. Здесь это
//!   рантайм-флаг `scale_fonts` менеджера, дефолт `false`.
//! - `MAINUI_RENDER_PICBUTTON_TEXT` (дефолт CMake OFF) — рантайм-флаг
//!   `render_picbutton_text`, дефолт `false`.
//! - Поля билдера `m_fBrighten`/`m_fScanlineScale` в C++ не инициализируются
//!   конструктором (UB при передаче в `Create`). В Rust детерминированно
//!   `0.0` до явных сеттеров.
//!
//! Отступления ради безопасности Rust (задокументированы):
//! - `DeleteFont`: в C++ `m_Fonts[hFont] = NULL` — off-by-one (пишет слот
//!   `hFont`, а не `hFont-1`, затирая чужой указатель и оставляя висячий).
//!   Здесь безопасно очищается именно слот `hFont-1`.
//! - `DebugDraw` при невалидном хендле в C++ разыменовывает null. Здесь — no-op.
//! - Деление на `tall == 0` при `SCALE_FONTS` в C++ — UB; здесь возвращается 0.

#![allow(dead_code)]


// =====================================================================
// dedup: минимальные типы из соседних заголовков
// (integrator: свести с каноном мейн-крейта)
// =====================================================================

/// integrator: dedup with `mainui/font/FontRenderer.h` —
/// C: `typedef int HFont;` Хендл = индекс в реестре + 1 (0/-1 — невалидны,
/// за исключением исторического возврата `GetFontByName`, см. шапку).
pub type HFont = i32;

/// dedup wave2D: `Point` — канон `xtypes` (Primitive.h). Локальное определение,
/// `impl new` и операторы `Add`/`Sub`/`AddAssign`/`SubAssign` удалены:
/// канонические тождественны. Публичное имя сохранено re-export'ом;
/// `Size` в этом батче не было и не добавляется.
pub use xtypes::Point;

/// integrator: dedup with `mainui/font/FontRenderer.h` — `enum EFontFlags`.
pub const FONT_NONE: i32 = 0;
pub const FONT_ITALIC: i32 = 1 << 0;
pub const FONT_UNDERLINE: i32 = 1 << 1;
pub const FONT_STRIKEOUT: i32 = 1 << 2;

/// integrator: dedup with `mainui/font/FontRenderer.h` — размеры символов.
pub const UI_CONSOLE_CHAR_WIDTH: i32 = 9;
pub const UI_CONSOLE_CHAR_HEIGHT: i32 = 18;
pub const UI_SMALL_CHAR_WIDTH: i32 = 10;
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;
pub const UI_MED_CHAR_WIDTH: i32 = 13;
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
/// `CS16CLIENT`-ветка даёт 25x50; здесь не-CS16CLIENT ветка (десктоп).
pub const UI_BIG_CHAR_WIDTH: i32 = 20;
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;

/// integrator: dedup with `mainui/font/FontRenderer.h` — `enum EFontSizes`,
/// ветка без `CLIENT_DLL` (там `QM_DEFAULTFONT = 1`, остальные +1).
/// `QM_LIGHTBLUR`/`QM_HEAVYBLUR` существуют только при
/// `MAINUI_RENDER_PICBUTTON_TEXT`; константы даны всегда.
pub const QM_DEFAULTFONT: HFont = 0;
pub const QM_SMALLFONT: HFont = 1;
pub const QM_BIGFONT: HFont = 2;
pub const QM_BOLDFONT: HFont = 3;
pub const QM_LIGHTBLUR: HFont = 4;
pub const QM_HEAVYBLUR: HFont = 5;

/// integrator: dedup with `FontManager.cpp` #defines (не-CS16CLIENT).
/// Android-ветка: `RobotoCondensed`/`DroidSans`/вес 1000 (см. NEEDS про CS16CLIENT).
#[cfg(target_os = "android")]
pub const DEFAULT_MENUFONT: &str = "RobotoCondensed";
#[cfg(not(target_os = "android"))]
pub const DEFAULT_MENUFONT: &str = "Trebuchet MS";
#[cfg(target_os = "android")]
pub const DEFAULT_CONFONT: &str = "DroidSans";
#[cfg(not(target_os = "android"))]
pub const DEFAULT_CONFONT: &str = "Tahoma";
#[cfg(target_os = "android")]
pub const DEFAULT_WEIGHT: i32 = 1000;
#[cfg(not(target_os = "android"))]
pub const DEFAULT_WEIGHT: i32 = 500;

/// integrator: dedup with `mainui/Utils.cpp` — таблица cp1251[64] байтов 0x80..0xBF.
pub const TABLE_CP1251: [i32; 64] = [
    0x0402, 0x0403, 0x201A, 0x0453, 0x201E, 0x2026, 0x2020, 0x2021, 0x20AC, 0x2030, 0x0409, 0x2039,
    0x040A, 0x040C, 0x040B, 0x040F, 0x0452, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x007F, 0x2122, 0x0459, 0x203A, 0x045A, 0x045C, 0x045B, 0x045F, 0x00A0, 0x040E, 0x045E, 0x0408,
    0x00A4, 0x0490, 0x00A6, 0x00A7, 0x0401, 0x00A9, 0x0404, 0x00AB, 0x00AC, 0x00AD, 0x00AE, 0x0407,
    0x00B0, 0x00B1, 0x0406, 0x0456, 0x0491, 0x00B5, 0x00B6, 0x00B7, 0x0451, 0x2116, 0x0454, 0x00BB,
    0x0458, 0x0405, 0x0455, 0x0457,
];

/// integrator: dedup with `mainui/font/BaseFontBackend.h` — `struct charRange_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CharRange {
    pub ch_min: i32,
    pub ch_max: i32,
    pub sequence: Option<&'static [i32]>,
    pub size: i32,
}

/// Диапазоны `UploadTextureForFont` (C++ массив в FontManager.cpp):
/// ASCII printable, cp1251-таблица, кириллица U+0400..U+045F.
pub const UPLOAD_RANGES: [CharRange; 3] = [
    CharRange {
        ch_min: 33,
        ch_max: 126,
        sequence: None,
        size: 0,
    },
    CharRange {
        ch_min: 0,
        ch_max: 0,
        sequence: Some(&TABLE_CP1251),
        size: 64,
    },
    CharRange {
        ch_min: 0x0400,
        ch_max: 0x045F,
        sequence: None,
        size: 0,
    },
];

/// `stricmp` (ASCII case-insensitive, как в C++ с десктопной локалью).
pub fn stricmp(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// integrator: dedup with `mainui/Utils.h` макрос `IsColorString(p)`:
/// `^` + цифра `0..=9` в следующей позиции (байтовый взгляд, `(p)+1` существует).
pub fn is_color_string(bytes: &[u8], pos: usize) -> bool {
    pos + 1 < bytes.len()
        && bytes[pos] == b'^'
        && (b'0'..=b'9').contains(&bytes[pos + 1])
}

/// Байты C-строки: до первого NUL (в C++ `char*` на NUL обрывается).
fn c_bytes(text: &str) -> &[u8] {
    let b = text.as_bytes();
    match b.iter().position(|&c| c == 0) {
        Some(i) => &b[..i],
        None => b,
    }
}

// =====================================================================
// dedup/движок: UtfProcessChar (Utils.cpp, состояние на вызовы)
// =====================================================================

/// Реплика `EngFuncs::UtfProcessChar` / `Con_UtfProcessChar`
/// (FWGS-ветка `#ifndef XASH_DISABLE_FWGS_EXTENSIONS` — дефолт).
/// Состояние: `m` — оставшееся число байтов многобайтового символа
/// (-1 = ожидание первого байта), `k` — уже принятых, `uc` — аккумулятор.
#[derive(Debug, Clone, Copy)]
pub struct UtfDecoder {
    m: i32,
    k: i32,
    uc: i32,
}

impl Default for UtfDecoder {
    fn default() -> Self {
        Self { m: -1, k: 0, uc: 0 }
    }
}

impl UtfDecoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// C: `UtfProcessChar(0)` — сброс состояния, возврат 0.
    pub fn reset(&mut self) {
        self.m = -1;
        self.k = 0;
        self.uc = 0;
    }

    /// Подать один байт; ненулевой возврат — завершённый кодпоинт
    /// (или ASCII-символ как есть), 0 — «нужно ещё байтов / мусор».
    pub fn process_char(&mut self, input: i32) -> i32 {
        if input == 0 {
            self.reset();
            return 0;
        }
        if self.m == -1 {
            self.uc = 0;
            if input >= 0xF8 {
                return 0;
            } else if input >= 0xF0 {
                self.uc = input & 0x07;
                self.m = 3;
            } else if input >= 0xE0 {
                self.uc = input & 0x0F;
                self.m = 2;
            } else if input >= 0xC0 {
                self.uc = input & 0x1F;
                self.m = 1;
            } else if input <= 0x7F {
                return input; // ascii
            }
            // 0x80..0xBF: m остаётся -1
            self.k = 0;
            return 0;
        } else if self.k <= self.m {
            self.uc <<= 6;
            self.uc += input & 0x3F;
            self.k += 1;
        }
        if input > 0xBF || self.m < 0 {
            self.m = -1;
            return 0;
        }
        if self.k == self.m {
            self.k = -1;
            self.m = -1;
            return self.uc;
        }
        0
    }
}

/// Ветка `#else` (`XASH_DISABLE_FWGS_EXTENSIONS`) `Con_UtfProcessChar`:
/// cp1251-таблица для 0x80..0xBF, сдвиг в кириллицу для 0xC0..0xFF.
pub fn con_utf_process_char_cp1251(input: i32) -> i32 {
    if (0x80..=0xBF).contains(&input) {
        TABLE_CP1251[(input - 0x80) as usize]
    } else if (0xC0..=0xFF).contains(&input) {
        input - 0xC0 + 0x410
    } else {
        input
    }
}

// =====================================================================
// Трейты бэкенда / фабрики / uiStatic (движок и FS — за трейтами)
// =====================================================================

/// integrator: dedup with `mainui/font/BaseFontBackend.h` — `class CBaseFont`
/// (минимальная поверхность, нужная именно менеджеру). Реальные бэкенды
/// (FreeType/STB/WinAPI/Bitmap) при слиянии реализуют этот трейт;
/// `get_height` обязан повторять C++ `GetHeight() = m_iHeight + GetEfxOffset()`.
pub trait BaseFont {
    /// C++ `Create(name, tall, weight, blur, brighten, outlineSize,
    /// scanlineOffset, scanlineScale, flags)`.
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
    /// C++ `GetCharABCWidths(ch, a, b, c)` — out-параметры как возврат.
    fn get_char_abc_widths(&self, ch: i32) -> (i32, i32, i32);
    fn has_char(&self, ch: i32) -> bool;
    fn upload_glyphs_for_ranges(&mut self, ranges: &[CharRange]);
    fn draw_character(
        &self,
        ch: i32,
        pt: Point,
        char_h: i32,
        color: u32,
        force_additive: bool,
    ) -> i32;
    fn debug_draw(&self);

    fn name(&self) -> &str;
    fn tall(&self) -> i32;
    /// C++ `GetHeight()`.
    fn get_height(&self) -> i32;
    fn ascent(&self) -> i32;
    fn flags(&self) -> i32;
    fn weight(&self) -> i32;
    fn blur(&self) -> i32;
    fn outline_size(&self) -> i32;
    fn max_char_width(&self) -> i32;

    /// C++ `GetEfxOffset() = m_iBlur + m_iOutlineSize`.
    fn efx_offset(&self) -> i32 {
        self.blur() + self.outline_size()
    }
    /// C++ `GetEllipsisWide()` (значение выставляет бэкенд при загрузке глифов).
    fn ellipsis_wide(&self) -> i32 {
        0
    }
    /// C++ `CBaseFont::IsEqualTo` — дефолтная реализация повторяет оригинал:
    /// `stricmp(name)` + равенство tall/weight/blur/flags.
    fn is_equal_to(&self, name: &str, tall: i32, weight: i32, blur: i32, flags: i32) -> bool {
        stricmp(name, self.name())
            && self.tall() == tall
            && self.weight() == weight
            && self.blur() == blur
            && self.flags() == flags
    }
}

/// Фабрика бэкендов + движковые хуки менеджера.
/// В C++ выбор бэкенда — `#ifdef MAINUI_USE_FREETYPE/STB/_WIN32`, иначе Bitmap;
/// здесь его делает интегратор. `double_time` — `Sys_DoubleTime`,
/// `con_dprintf` — `Con_DPrintf` (дефолт — молчание).
pub trait FontFactory {
    fn create_font(&self) -> Box<dyn BaseFont>;
    fn create_bitmap_font(&self) -> Box<dyn BaseFont>;
    fn double_time(&self) -> f64 {
        0.0
    }
    fn con_dprintf(&self, _msg: &str) {}
}

/// Подмножество глобалки `uiStatic` (BaseMenu.h), нужное `VidInit`.
/// integrator: dedup with `uiStatic_t`.
pub trait UiStaticFonts {
    fn scale_y(&self) -> f32;
    fn set_h_default_font(&mut self, h: HFont);
    fn set_h_small_font(&mut self, h: HFont);
    fn set_h_big_font(&mut self, h: HFont);
    fn set_h_bold_font(&mut self, h: HFont);
    fn set_h_console_font(&mut self, h: HFont);
    fn set_h_light_blur(&mut self, _h: HFont) {}
    fn set_h_heavy_blur(&mut self, _h: HFont) {}
}

/// Минимальный локальный `uiStatic` (только шрифтовые поля + `scale_y`).
/// integrator: dedup with `uiStatic_t` мейн-крейта.
#[derive(Debug, Default, Clone, Copy)]
pub struct UiStatic {
    pub scale_y: f32,
    pub h_default_font: HFont,
    pub h_small_font: HFont,
    pub h_big_font: HFont,
    pub h_bold_font: HFont,
    pub h_console_font: HFont,
    pub h_light_blur: HFont,
    pub h_heavy_blur: HFont,
}

impl UiStaticFonts for UiStatic {
    fn scale_y(&self) -> f32 {
        self.scale_y
    }
    fn set_h_default_font(&mut self, h: HFont) {
        self.h_default_font = h;
    }
    fn set_h_small_font(&mut self, h: HFont) {
        self.h_small_font = h;
    }
    fn set_h_big_font(&mut self, h: HFont) {
        self.h_big_font = h;
    }
    fn set_h_bold_font(&mut self, h: HFont) {
        self.h_bold_font = h;
    }
    fn set_h_console_font(&mut self, h: HFont) {
        self.h_console_font = h;
    }
    fn set_h_light_blur(&mut self, h: HFont) {
        self.h_light_blur = h;
    }
    fn set_h_heavy_blur(&mut self, h: HFont) {
        self.h_heavy_blur = h;
    }
}

/// C++ `CFontManager::UploadTextureForFont`: диапазоны [`UPLOAD_RANGES`]
/// (ASCII printable + cp1251 + кириллица) в бэкенд.
pub fn upload_texture_for_font(font: &mut dyn BaseFont) {
    font.upload_glyphs_for_ranges(&UPLOAD_RANGES);
}

/// Результат `CutText`: вместо out-параметров `*width`/`*remaining` в C++
/// — всегда заполненные поля (в C++ на раннем выходе `*width` не трогается;
/// здесь ранний выход даёт `wide = 0`, см. шапку).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CutTextResult {
    /// Возвращаемый индекс (байтовый, от начала текста).
    pub index: i32,
    pub wide: i32,
    pub remaining: bool,
}

// =====================================================================
// CFontManager
// =====================================================================

/// integrator: dedup with `mainui/font/FontManager.h` — `class CFontManager`.
/// Реестр: `Vec<Option<Box<dyn BaseFont>>>` — `None` вместо null-слота
/// после `DeleteFont` (C++-семантика: слот остаётся, указатель null).
pub struct FontManager {
    fonts: Vec<Option<Box<dyn BaseFont>>>,
    factory: Box<dyn FontFactory>,
    /// C++: `static float prevScale` внутри `VidInit` — здесь поле
    /// экземпляра (одно глобальное поведение при одном менеджере).
    prev_scale: f32,
    /// `SCALE_FONTS` (дефолт CMake OFF; на мобильных/Android — ON в C++).
    scale_fonts: bool,
    /// `MAINUI_RENDER_PICBUTTON_TEXT` (дефолт CMake OFF).
    render_picbutton_text: bool,
}

impl FontManager {
    /// C++ ctor: `m_Fonts.EnsureCapacity(4)` (+ `FT_Init_FreeType` при
    /// FreeType — обязанность фабрики/бэкенда, здесь no-op).
    pub fn new(factory: Box<dyn FontFactory>) -> Self {
        Self::new_with_options(factory, false, false)
    }

    pub fn new_with_options(
        factory: Box<dyn FontFactory>,
        scale_fonts: bool,
        render_picbutton_text: bool,
    ) -> Self {
        FontManager {
            fonts: Vec::with_capacity(4),
            factory,
            prev_scale: 0.0,
            scale_fonts,
            render_picbutton_text,
        }
    }

    pub fn with_factory<F: FontFactory + 'static>(factory: F) -> Self {
        Self::new(Box::new(factory))
    }

    pub fn set_scale_fonts(&mut self, v: bool) {
        self.scale_fonts = v;
    }
    pub fn set_render_picbutton_text(&mut self, v: bool) {
        self.render_picbutton_text = v;
    }
    pub fn scale_fonts(&self) -> bool {
        self.scale_fonts
    }
    pub fn render_picbutton_text(&self) -> bool {
        self.render_picbutton_text
    }

    /// Число слотов реестра (включая null-слоты после `DeleteFont` —
    /// C++ `m_Fonts.Count()`).
    pub fn font_count(&self) -> usize {
        self.fonts.len()
    }

    /// C++ `VidInit`: пересоздаёт дефолтные шрифты при первом вызове
    /// или при изменении `scaleY` больше чем на 0.1 (порог только без
    /// `SCALE_FONTS`; с ним — только первый вызов: дословно препроцессор).
    pub fn vid_init(&mut self, ui: &mut dyn UiStaticFonts) {
        let scale = ui.scale_y();
        let cond = self.prev_scale == 0.0
            || (!self.scale_fonts && (scale - self.prev_scale).abs() > 0.1);
        if cond {
            self.delete_all_fonts();

            let mut b = FontBuilder::new(
                DEFAULT_MENUFONT,
                (UI_MED_CHAR_HEIGHT as f32 * scale) as i32,
                DEFAULT_WEIGHT,
            );
            b.set_handle_num(QM_DEFAULTFONT);
            let h = b.create(self);
            ui.set_h_default_font(h);

            let mut b = FontBuilder::new(
                DEFAULT_MENUFONT,
                (UI_SMALL_CHAR_HEIGHT as f32 * scale) as i32,
                DEFAULT_WEIGHT,
            );
            b.set_handle_num(QM_SMALLFONT);
            let h = b.create(self);
            ui.set_h_small_font(h);

            let mut b = FontBuilder::new(
                DEFAULT_MENUFONT,
                (UI_BIG_CHAR_HEIGHT as f32 * scale) as i32,
                DEFAULT_WEIGHT,
            );
            b.set_handle_num(QM_BIGFONT);
            let h = b.create(self);
            ui.set_h_big_font(h);

            let mut b = FontBuilder::new(
                DEFAULT_MENUFONT,
                (UI_MED_CHAR_HEIGHT as f32 * scale) as i32,
                1000,
            );
            b.set_handle_num(QM_BOLDFONT);
            let h = b.create(self);
            ui.set_h_bold_font(h);

            if self.render_picbutton_text {
                let mut b = FontBuilder::new(
                    DEFAULT_MENUFONT,
                    (UI_MED_CHAR_HEIGHT as f32 * scale) as i32,
                    1000,
                );
                b.set_handle_num(QM_LIGHTBLUR);
                b.set_blur_params(2, 1.0);
                let h = b.create(self);
                ui.set_h_light_blur(h);

                let mut b = FontBuilder::new(
                    DEFAULT_MENUFONT,
                    (UI_MED_CHAR_HEIGHT as f32 * scale) as i32,
                    1000,
                );
                b.set_handle_num(QM_HEAVYBLUR);
                b.set_blur_params(8, 1.75);
                let h = b.create(self);
                ui.set_h_heavy_blur(h);
            }

            let mut b = FontBuilder::new(
                DEFAULT_CONFONT,
                (UI_CONSOLE_CHAR_HEIGHT as f32 * scale) as i32,
                500,
            );
            b.set_outline_size(1);
            let h = b.create(self);
            ui.set_h_console_font(h);

            self.prev_scale = scale;
        }
    }

    /// C++ `DeleteAllFonts`: delete каждого + `RemoveAll()`.
    pub fn delete_all_fonts(&mut self) {
        self.fonts.clear();
    }

    /// C++ `DeleteFont` (с исправленным off-by-one, см. шапку):
    /// слот шрифта становится null, объект уничтожается.
    pub fn delete_font(&mut self, h_font: HFont) {
        if h_font >= 1 {
            let idx = (h_font - 1) as usize;
            if idx < self.fonts.len() {
                let _ = self.fonts[idx].take();
            }
        }
    }

    /// C++ `GetIFontFromHandle`: `m_Fonts[font-1]` при валидном индексе.
    pub fn get_ifont_from_handle(&self, font: HFont) -> Option<&dyn BaseFont> {
        if font < 1 {
            return None;
        }
        self.fonts
            .get((font - 1) as usize)
            .and_then(|slot| slot.as_deref())
    }

    // Возвращает `&mut Box<dyn BaseFont>`, а не `&mut dyn BaseFont`:
    // `&mut` инвариантен по pointee, поэтому урезать `dyn + 'static`
    // (тип в боксе) до короткого lifetime заимствования нельзя.
    fn get_ifont_from_handle_mut(&mut self, font: HFont) -> Option<&mut Box<dyn BaseFont>> {
        if font < 1 {
            return None;
        }
        match self.fonts.get_mut((font - 1) as usize) {
            Some(slot) => slot.as_mut(),
            None => None,
        }
    }

    pub fn get_ellipsis_wide(&self, font: HFont) -> i32 {
        match self.get_ifont_from_handle(font) {
            Some(f) => f.ellipsis_wide(),
            None => 0,
        }
    }

    /// C++ `GetCharABCWide(font, ch, a, b, c)` — out-тройка возвратом;
    /// невалидный шрифт — `(0, 0, 0)` как в оригинале.
    pub fn get_char_abc_wide(&self, font: HFont, ch: i32) -> (i32, i32, i32) {
        match self.get_ifont_from_handle(font) {
            Some(f) => f.get_char_abc_widths(ch),
            None => (0, 0, 0),
        }
    }

    /// C++ private `GetCharacterWidth`: `a + b + c`.
    pub(crate) fn get_character_width(&self, font: HFont, ch: i32) -> i32 {
        let (a, b, c) = self.get_char_abc_wide(font, ch);
        a + b + c
    }

    /// C++ `GetCharacterWidthScaled`: без `SCALE_FONTS` — обычная ширина.
    pub fn get_character_width_scaled(&self, font: HFont, ch: i32, height: i32) -> i32 {
        let w = self.get_character_width(font, ch);
        if self.scale_fonts {
            let tall = self.get_font_tall(font);
            if tall == 0 {
                return 0; // C++: деление на 0 — UB; здесь guard
            }
            (w as f32 * (height as f32 / tall as f32)) as i32
        } else {
            w
        }
    }

    /// C++ `GetFontByName`: `stricmp` по реестру. **Возвращает 0-based
    /// индекс `i`** (баг оригинала, не `i+1`); не найден — `-1`.
    /// Null-слоты пропускаются (в C++ — разыменование null).
    pub fn get_font_by_name(&self, name: &str) -> HFont {
        for (i, slot) in self.fonts.iter().enumerate() {
            if let Some(f) = slot {
                if stricmp(name, f.name()) {
                    return i as i32; // C++ bug preserved: not i + 1
                }
            }
        }
        -1
    }

    pub fn get_font_tall(&self, font: HFont) -> i32 {
        match self.get_ifont_from_handle(font) {
            Some(f) => f.tall(),
            None => 0,
        }
    }

    pub fn get_font_ascent(&self, font: HFont) -> i32 {
        match self.get_ifont_from_handle(font) {
            Some(f) => f.ascent(),
            None => 0,
        }
    }

    pub fn get_font_underlined(&self, font: HFont) -> bool {
        match self.get_ifont_from_handle(font) {
            Some(f) => f.flags() & FONT_UNDERLINE != 0,
            None => false,
        }
    }

    /// C++ `GetTextSize(font, text, *wide, *tall, size)` — пара возвратом.
    /// Пропуск `^N` кодов, многострочность по `\n` (только если `\n` не
    /// последний символ — дословно), `size` ограничивает счётчик `i`
    /// по байтам (пропуск цветового кода `i` не инкрементит).
    pub fn get_text_size(&self, font_handle: HFont, text: &str, size: i32) -> (i32, i32) {
        let bytes = c_bytes(text);
        let font = match self.get_ifont_from_handle(font_handle) {
            Some(f) if !bytes.is_empty() => f,
            _ => return (0, 0),
        };

        let font_tall = font.get_height();
        let mut wide = 0i32;
        let mut tall = font_tall;
        let mut x = 0i32;
        let mut pos = 0usize;
        let mut i = 0i32;
        let mut decoder = UtfDecoder::new(); // UtfProcessChar(0)

        while pos < bytes.len() && (size < 0 || i < size) {
            if is_color_string(bytes, pos) {
                pos += 2;
                continue;
            }
            let uch = decoder.process_char(bytes[pos] as i32);
            if uch != 0 {
                if uch == b'\n' as i32 && pos + 1 < bytes.len() {
                    tall += font_tall;
                    x = 0;
                } else {
                    let (a, b, c) = font.get_char_abc_widths(uch);
                    x += a + b + c;
                    if x > wide {
                        wide = x;
                    }
                }
            }
            i += 1;
            pos += 1;
        }
        decoder.reset(); // UtfProcessChar(0)
        (wide, tall)
    }

    /// C++ private `GetTextWide` через `GetTextSize`.
    pub(crate) fn get_text_wide(&self, font: HFont, text: &str, size: i32) -> i32 {
        self.get_text_size(font, text, size).0
    }

    /// C++ `GetTextHeight` — упрощённая версия (только `\n`).
    /// **Баг оригинала сохранён**: `height += height` на каждый `\n`.
    pub fn get_text_height(&self, font_handle: HFont, text: &str, size: i32) -> i32 {
        let bytes = c_bytes(text);
        let font = match self.get_ifont_from_handle(font_handle) {
            Some(f) if !bytes.is_empty() => f,
            _ => return 0,
        };
        let mut height = font.get_height();
        let mut i = 0i32;
        let mut pos = 0usize;
        while pos < bytes.len() && (size < 0 || i < size) {
            if bytes[pos] == b'\n' {
                height += height; // C++ bug preserved
            }
            pos += 1;
            i += 1;
        }
        height
    }

    /// C++ `GetTextHeightExt`: построчно через `CutText(...,
    /// stopAtWhitespace=true)`, прибавляя параметр `height` за строку.
    pub fn get_text_height_ext(
        &self,
        font_handle: HFont,
        text: &str,
        height: i32,
        visible_width: i32,
        size: i32,
    ) -> i32 {
        let bytes = c_bytes(text);
        if self.get_ifont_from_handle(font_handle).is_none()
            || bytes.is_empty()
            || visible_width == 0
        {
            return 0;
        }
        let mut y = 0i32;
        let mut offset = 0usize;
        while offset < bytes.len() && (size < 0 || (offset as i32) < size) {
            let pos = self.cut_text_bytes(
                font_handle,
                &bytes[offset..],
                height,
                visible_width,
                false,
                true,
            );
            if pos.index == 0 {
                break;
            }
            y += height;
            offset += pos.index as usize;
        }
        y
    }

    /// C++ `CutText(...)` — см. [`FontManager::cut_text_bytes`] (логика),
    /// C-обёртка над байтами C-строки.
    pub fn cut_text(
        &self,
        font_handle: HFont,
        text: &str,
        height: i32,
        visible_size: i32,
        reverse: bool,
        stop_at_whitespace: bool,
    ) -> CutTextResult {
        self.cut_text_bytes(font_handle, c_bytes(text), height, visible_size, reverse, stop_at_whitespace)
    }

    /// Дословный порт тела `CutText` на байтовом срезе (индексы — байтовые,
    /// как `ch - text` в C++). Прямой ход режет по `visible_size` с `>=`;
    /// обратный (`reverse`) сначала считает полную ширину, затем снимает
    /// символы слева. `\n` на прямом ходу: `pos` инкрементится и break.
    fn cut_text_bytes(
        &self,
        font_handle: HFont,
        bytes: &[u8],
        height: i32,
        mut visible_size: i32,
        reverse: bool,
        stop_at_whitespace: bool,
    ) -> CutTextResult {
        let font = match self.get_ifont_from_handle(font_handle) {
            Some(f) if !bytes.is_empty() && visible_size > 0 => f,
            _ => {
                return CutTextResult {
                    index: 0,
                    wide: 0,
                    remaining: false,
                }
            }
        };

        if self.scale_fonts {
            visible_size =
                (visible_size as f32 / height as f32 * font.tall() as f32) as i32;
        }

        let mut wide = 0i32;
        let mut pos = 0usize;
        let mut white_space_pos = 0usize;
        let mut decoder = UtfDecoder::new(); // UtfProcessChar(0)

        // --- проход 1: полная ширина / прямой рез ---
        while pos < bytes.len() {
            if is_color_string(bytes, pos) {
                pos += 2;
                continue;
            }
            let uch = decoder.process_char(bytes[pos] as i32);
            let mut x = 0i32;
            if uch != 0 {
                if uch == b'\n' as i32 {
                    pos += 1;
                    break;
                }
                let (a, b, c) = font.get_char_abc_widths(uch);
                x = a + b + c;
                if uch == b' ' as i32 {
                    white_space_pos = pos;
                }
            }
            if !reverse && wide + x >= visible_size {
                break; // pos не инкрементится
            }
            pos += 1;
            wide += x;
        }
        decoder.reset(); // UtfProcessChar(0)

        if !reverse {
            let remaining = pos < bytes.len();
            let index = if stop_at_whitespace && white_space_pos != 0 {
                white_space_pos
            } else {
                pos
            };
            return CutTextResult {
                index: index as i32,
                wide,
                remaining,
            };
        }

        if wide < visible_size {
            return CutTextResult {
                index: 0,
                wide,
                remaining: false,
            };
        }

        // --- проход 2 (reverse): снять символы слева до вписывания ---
        pos = 0;
        white_space_pos = 0;
        while pos < bytes.len() && wide > visible_size {
            if is_color_string(bytes, pos) {
                pos += 2;
                continue;
            }
            let uch = decoder.process_char(bytes[pos] as i32);
            if uch != 0 {
                let (a, b, c) = font.get_char_abc_widths(uch);
                wide -= a + b + c;
                if uch == b' ' as i32 {
                    white_space_pos = pos;
                }
            }
            pos += 1;
        }
        decoder.reset(); // UtfProcessChar(0)

        let index = if stop_at_whitespace && white_space_pos != 0 {
            white_space_pos
        } else {
            pos
        };
        CutTextResult {
            index: index as i32,
            wide,
            remaining: true,
        }
    }

    /// C++ `GetTextWideScaled`: без `SCALE_FONTS` — `GetTextWide` как есть;
    /// невалидный шрифт — 0 (проверка в оригинале до масштаба).
    pub fn get_text_wide_scaled(
        &self,
        font: HFont,
        text: &str,
        height: i32,
        size: i32,
    ) -> i32 {
        if self.get_ifont_from_handle(font).is_none() {
            return 0;
        }
        let w = self.get_text_wide(font, text, size);
        if self.scale_fonts {
            let tall = self.get_font_tall(font);
            if tall == 0 {
                return 0; // C++: деление на 0 — UB; здесь guard
            }
            (w as f32 * (height as f32 / tall as f32)) as i32
        } else {
            w
        }
    }

    /// C++ `DrawCharacter`: делегирование бэкенду; нет шрифта — 0.
    pub fn draw_character(
        &self,
        font_handle: HFont,
        ch: i32,
        pt: Point,
        char_h: i32,
        color: u32,
        force_additive: bool,
    ) -> i32 {
        match self.get_ifont_from_handle(font_handle) {
            Some(f) => f.draw_character(ch, pt, char_h, color, force_additive),
            None => 0,
        }
    }

    /// C++ `DebugDraw` (при невалидном хендле оригинал падает; здесь no-op).
    pub fn debug_draw(&self, font_handle: HFont) {
        if let Some(f) = self.get_ifont_from_handle(font_handle) {
            f.debug_draw();
        }
    }

    /// C++ `UploadTextureForFont(font)` (private) — публичный делегат.
    pub fn upload_texture_for_font(&mut self, font_handle: HFont) {
        if let Some(f) = self.get_ifont_from_handle_mut(font_handle) {
            upload_texture_for_font(&mut **f);
        }
    }

    // --- внутреннее для FontBuilder (C++ friend class) ---

    pub(crate) fn factory(&self) -> &dyn FontFactory {
        self.factory.as_ref()
    }

    /// C++ `m_Fonts.AddToTail(font) + 1`.
    pub(crate) fn push_font(&mut self, font: Box<dyn BaseFont>) -> HFont {
        self.fonts.push(Some(font));
        self.fonts.len() as i32
    }
}

impl Drop for FontManager {
    /// C++ dtor: `DeleteAllFonts()` (+ `FT_Done_FreeType` — за фабрикой).
    fn drop(&mut self) {
        self.delete_all_fonts();
    }
}

// =====================================================================
// CFontBuilder (FontRenderer.h + Create() в FontManager.cpp)
// =====================================================================

/// integrator: dedup with `mainui/font/FontRenderer.h` — `class CFontBuilder`.
/// В C++ `SetHandleNum` приватный (friend только `CFontManager`) — здесь
/// `pub(crate)`. Дефолты сеттеров в C++ (`brighten=1.0`, `outline=1`,
/// `offset=2/scale=0.7`) явными аргументами.
pub struct FontBuilder<'a> {
    name: &'a str,
    tall: i32,
    weight: i32,
    flags: i32,
    blur: i32,
    brighten: f32,
    outline_size: i32,
    scanline_offset: i32,
    scanline_scale: f32,
    force_handle: HFont,
}

impl<'a> FontBuilder<'a> {
    /// C++ ctor: flags/blur/scanline/outline = 0, force = -1.
    /// `brighten`/`scanline_scale` в C++ не инициализированы — здесь 0.0.
    pub fn new(name: &'a str, tall: i32, weight: i32) -> Self {
        FontBuilder {
            name,
            tall,
            weight,
            flags: FONT_NONE,
            blur: 0,
            brighten: 0.0,
            outline_size: 0,
            scanline_offset: 0,
            scanline_scale: 0.0,
            force_handle: -1,
        }
    }

    /// C++ `SetBlurParams(blur, brighten = 1.0f)`.
    pub fn set_blur_params(&mut self, blur: i32, brighten: f32) -> &mut Self {
        self.blur = blur;
        self.brighten = brighten;
        self
    }

    /// C++ `SetOutlineSize(outlineSize = 1)`.
    pub fn set_outline_size(&mut self, outline_size: i32) -> &mut Self {
        self.outline_size = outline_size;
        self
    }

    /// C++ `SetScanlineParams(offset = 2, scale = 0.7f)`.
    pub fn set_scanline_params(&mut self, offset: i32, scale: f32) -> &mut Self {
        self.scanline_offset = offset;
        self.scanline_scale = scale;
        self
    }

    /// C++ `SetFlags(flags)`.
    pub fn set_flags(&mut self, flags: i32) -> &mut Self {
        self.flags = flags;
        self
    }

    /// C++ private `SetHandleNum` (friend `CFontManager` только).
    pub(crate) fn set_handle_num(&mut self, num: HFont) -> &mut Self {
        self.force_handle = num;
        self
    }

    pub fn name(&self) -> &str {
        self.name
    }
    pub fn tall(&self) -> i32 {
        self.tall
    }
    pub fn weight(&self) -> i32 {
        self.weight
    }
    pub fn flags(&self) -> i32 {
        self.flags
    }
    pub fn blur(&self) -> i32 {
        self.blur
    }
    pub fn brighten(&self) -> f32 {
        self.brighten
    }
    pub fn outline_size(&self) -> i32 {
        self.outline_size
    }
    pub fn scanline_offset(&self) -> i32 {
        self.scanline_offset
    }
    pub fn scanline_scale(&self) -> f32 {
        self.scanline_scale
    }
    pub fn force_handle(&self) -> HFont {
        self.force_handle
    }

    /// C++ `CFontBuilder::Create()` — реестр `g_FontMgr` заменён параметром.
    /// Логика дословно: дедуп только при `force_handle == 0`; первичный
    /// бэкенд фабрики, при отказе — битмапный с именем `"Bitmap Font"`,
    /// при отказе обоих — `-1`; успешный шрифт — `UploadTextureForFont`
    /// + лог `Rendering %s(%i, %i) took %f seconds`; форсированная вставка
    /// через swap-remove (C++ `FastRemove`, порядок не сохраняется) +
    /// insert-before возвращает индекс без `+1` (баг оригинала).
    pub fn create(&self, mgr: &mut FontManager) -> HFont {
        if self.force_handle == 0 {
            for (i, slot) in mgr.fonts.iter().enumerate() {
                if let Some(font) = slot {
                    if font.is_equal_to(self.name, self.tall, self.weight, self.blur, self.flags)
                    {
                        return i as i32 + 1;
                    }
                }
            }
        }

        let mut font = mgr.factory.create_font();
        let start_time = mgr.factory.double_time();

        if !font.create(
            self.name,
            self.tall,
            self.weight,
            self.blur,
            self.brighten,
            self.outline_size,
            self.scanline_offset,
            self.scanline_scale,
            self.flags,
        ) {
            font = mgr.factory.create_bitmap_font();
            if !font.create(
                "Bitmap Font",
                self.tall,
                self.weight,
                self.blur,
                self.brighten,
                self.outline_size,
                self.scanline_offset,
                self.scanline_scale,
                self.flags,
            ) {
                return -1;
            }
        }

        upload_texture_for_font(font.as_mut());

        let end_time = mgr.factory.double_time();
        mgr.factory.con_dprintf(&format!(
            "Rendering {}({}, {}) took {} seconds\n",
            font.name(),
            self.tall,
            self.weight,
            end_time - start_time
        ));

        if self.force_handle != -1 && mgr.fonts.len() as i32 != self.force_handle {
            if self.force_handle >= 0 && (self.force_handle as usize) < mgr.fonts.len() {
                let idx = self.force_handle as usize;
                // C++ FastRemove(idx): последний элемент на место idx.
                let _removed = mgr.fonts.swap_remove(idx);
                mgr.fonts.insert(idx, Some(font));
                return idx as i32; // C++ InsertBefore return (no +1)
            }
        }

        mgr.push_font(font)
    }
}

// =====================================================================
// Тесты ( PASS 1: не запускались локально; центральный cargo test )
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    // --- мок-бэкенд: буква = 10, пробел = 5, точка = 3, прочее 0 шир. ---
    struct TestFont {
        name: String,
        tall: i32,
        weight: i32,
        flags: i32,
        blur: i32,
        outline_size: i32,
        brighten: f32,
        scanline_offset: i32,
        scanline_scale: f32,
        height: i32,
        ascent: i32,
        max_char_width: i32,
        ellipsis: i32,
        fail_create: bool,
        uploaded: Vec<CharRange>,
        draw_calls: Cell<i32>,
        debug_calls: Cell<i32>,
    }

    impl TestFont {
        fn new(fail_create: bool) -> Self {
            TestFont {
                name: String::new(),
                tall: 0,
                weight: 0,
                flags: 0,
                blur: 0,
                outline_size: 0,
                brighten: 0.0,
                scanline_offset: 0,
                scanline_scale: 0.0,
                height: 0,
                ascent: 0,
                max_char_width: 0,
                ellipsis: 0,
                fail_create,
                uploaded: Vec::new(),
                draw_calls: Cell::new(0),
                debug_calls: Cell::new(0),
            }
        }

        fn widths(ch: i32) -> (i32, i32, i32) {
            match ch {
                x if x == b'.' as i32 => (0, 3, 0),
                x if x == b' ' as i32 => (0, 5, 0),
                0 | 10 => (0, 0, 0),
                _ => (0, 10, 0),
            }
        }
    }

    impl BaseFont for TestFont {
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
            if self.fail_create {
                return false;
            }
            self.name = name.to_string();
            self.tall = tall;
            self.weight = weight;
            self.flags = flags;
            self.blur = blur;
            self.brighten = brighten;
            self.outline_size = outline_size;
            self.scanline_offset = scanline_offset;
            self.scanline_scale = scanline_scale;
            self.height = tall;
            self.ascent = tall * 3 / 4;
            self.max_char_width = 10;
            true
        }

        fn get_char_abc_widths(&self, ch: i32) -> (i32, i32, i32) {
            Self::widths(ch)
        }
        fn has_char(&self, ch: i32) -> bool {
            ch != 0
        }
        fn upload_glyphs_for_ranges(&mut self, ranges: &[CharRange]) {
            self.uploaded = ranges.to_vec();
            let (a, b, c) = Self::widths(b'.' as i32);
            self.ellipsis = (a + b + c) * 3;
        }
        fn draw_character(
            &self,
            ch: i32,
            _pt: Point,
            _char_h: i32,
            _color: u32,
            _force_additive: bool,
        ) -> i32 {
            self.draw_calls.set(self.draw_calls.get() + 1);
            let (a, b, c) = Self::widths(ch);
            a + b + c
        }
        fn debug_draw(&self) {
            self.debug_calls.set(self.debug_calls.get() + 1);
        }
        fn name(&self) -> &str {
            &self.name
        }
        fn tall(&self) -> i32 {
            self.tall
        }
        fn get_height(&self) -> i32 {
            self.height + self.efx_offset()
        }
        fn ascent(&self) -> i32 {
            self.ascent
        }
        fn flags(&self) -> i32 {
            self.flags
        }
        fn weight(&self) -> i32 {
            self.weight
        }
        fn blur(&self) -> i32 {
            self.blur
        }
        fn outline_size(&self) -> i32 {
            self.outline_size
        }
        fn max_char_width(&self) -> i32 {
            self.max_char_width
        }
        fn ellipsis_wide(&self) -> i32 {
            self.ellipsis
        }
    }

    #[derive(Default)]
    struct MockState {
        fail_primary: bool,
        fail_bitmap: bool,
        time: f64,
        logs: Vec<String>,
        primary: usize,
        bitmap: usize,
    }

    struct MockFactory(Rc<RefCell<MockState>>);

    impl FontFactory for MockFactory {
        fn create_font(&self) -> Box<dyn BaseFont> {
            let mut s = self.0.borrow_mut();
            s.primary += 1;
            Box::new(TestFont::new(s.fail_primary))
        }
        fn create_bitmap_font(&self) -> Box<dyn BaseFont> {
            let mut s = self.0.borrow_mut();
            s.bitmap += 1;
            Box::new(TestFont::new(s.fail_bitmap))
        }
        fn double_time(&self) -> f64 {
            let mut s = self.0.borrow_mut();
            s.time += 0.25;
            s.time
        }
        fn con_dprintf(&self, msg: &str) {
            self.0.borrow_mut().logs.push(msg.to_string());
        }
    }

    fn make_manager() -> (FontManager, Rc<RefCell<MockState>>) {
        let state = Rc::new(RefCell::new(MockState::default()));
        let mgr = FontManager::new(Box::new(MockFactory(state.clone())));
        (mgr, state)
    }

    fn decode(bytes: &[u8]) -> Vec<i32> {
        let mut d = UtfDecoder::new();
        let mut out = Vec::new();
        for &b in bytes {
            let uc = d.process_char(b as i32);
            if uc != 0 {
                out.push(uc);
            }
        }
        out
    }

    #[test]
    fn utf_decoder_sequences() {
        assert_eq!(decode(b"AB"), vec![65, 66]);
        assert_eq!(decode("é".as_bytes()), vec![0xE9]); // C3 A9
        assert_eq!(decode("€".as_bytes()), vec![0x20AC]); // E2 82 AC
        assert_eq!(decode(&[0x80, b'A']), vec![65]); // stray continuation
        assert_eq!(decode(&[0xC3]), Vec::<i32>::new()); // truncated
        // cp1251-ветка
        assert_eq!(con_utf_process_char_cp1251(0x80), 0x0402);
        assert_eq!(con_utf_process_char_cp1251(0xC0), 0x410);
        assert_eq!(con_utf_process_char_cp1251(b'A' as i32), 65);
    }

    #[test]
    fn constants_and_ranges() {
        assert_eq!((FONT_ITALIC, FONT_UNDERLINE, FONT_STRIKEOUT), (1, 2, 4));
        assert_eq!(
            (QM_DEFAULTFONT, QM_SMALLFONT, QM_BIGFONT, QM_BOLDFONT),
            (0, 1, 2, 3)
        );
        assert_eq!((UI_MED_CHAR_HEIGHT, UI_SMALL_CHAR_HEIGHT, UI_BIG_CHAR_HEIGHT), (26, 20, 40));
        assert_eq!(TABLE_CP1251.len(), 64);
        assert_eq!(TABLE_CP1251[0], 0x0402);
        assert_eq!(TABLE_CP1251[63], 0x0457);
        assert_eq!(UPLOAD_RANGES[0].ch_min, 33);
        assert_eq!(UPLOAD_RANGES[0].ch_max, 126);
        assert_eq!(UPLOAD_RANGES[1].sequence, Some(&TABLE_CP1251[..]));
        assert_eq!(UPLOAD_RANGES[1].size, 64);
        assert_eq!((UPLOAD_RANGES[2].ch_min, UPLOAD_RANGES[2].ch_max), (0x0400, 0x045F));
        assert!(stricmp("Tahoma", "tahoma"));
        assert!(!stricmp("Tahoma", "Arial"));
        assert!(is_color_string(b"^1x", 0));
        assert!(!is_color_string(b"^x", 0));
        assert!(!is_color_string(b"^", 0));
    }

    #[test]
    fn builder_dedupe_only_at_force_zero() {
        let (mut mgr, state) = make_manager();
        let h1 = FontBuilder::new("Tahoma", 20, 500).create(&mut mgr);
        assert_eq!(h1, 1);
        // тот же force=0: дедуп находит существующий, новый не создаётся
        let mut b = FontBuilder::new("tahoma", 20, 500);
        b.set_handle_num(0);
        assert_eq!(b.create(&mut mgr), 1);
        assert_eq!(state.borrow().primary, 1);
        // дефолтный force=-1: дедуп пропущен, создаётся второй
        assert_eq!(FontBuilder::new("Tahoma", 20, 500).create(&mut mgr), 2);
        assert_eq!(state.borrow().primary, 2);
        assert_eq!(mgr.font_count(), 2);
        // загрузка глифов при создании: ellipsis = 3 * '.' = 9
        assert_eq!(mgr.get_ellipsis_wide(1), 9);
    }

    #[test]
    fn builder_fallback_to_bitmap_and_failure() {
        let state = Rc::new(RefCell::new(MockState {
            fail_primary: true,
            ..Default::default()
        }));
        let mut mgr = FontManager::new(Box::new(MockFactory(state.clone())));
        let h = FontBuilder::new("Missing", 20, 500).create(&mut mgr);
        assert_eq!(h, 1);
        assert_eq!(mgr.get_ifont_from_handle(h).unwrap().name(), "Bitmap Font");
        assert_eq!((state.borrow().primary, state.borrow().bitmap), (1, 1));
        assert!(state.borrow().logs.iter().any(|m| m.contains("Rendering Bitmap Font(20, 500)")));

        // оба бэкенда отказ -> -1, реестр пуст
        let state2 = Rc::new(RefCell::new(MockState {
            fail_primary: true,
            fail_bitmap: true,
            ..Default::default()
        }));
        let mut mgr2 = FontManager::new(Box::new(MockFactory(state2)));
        assert_eq!(FontBuilder::new("Missing", 20, 500).create(&mut mgr2), -1);
        assert_eq!(mgr2.font_count(), 0);
    }

    #[test]
    fn builder_forced_replacement_fastremove_semantics() {
        let (mut mgr, _s) = make_manager();
        assert_eq!(FontBuilder::new("A", 20, 500).create(&mut mgr), 1);
        assert_eq!(FontBuilder::new("B", 20, 500).create(&mut mgr), 2);
        assert_eq!(FontBuilder::new("C", 20, 500).create(&mut mgr), 3);
        // force=1 при count=3: FastRemove(1) -> [A, C], InsertBefore(1) -> [A, New, C]
        let mut b = FontBuilder::new("New", 99, 500);
        b.set_handle_num(1);
        let r = b.create(&mut mgr);
        assert_eq!(r, 1); // C++ InsertBefore: индекс без +1 (баг сохранён)
        assert_eq!(mgr.font_count(), 3);
        assert_eq!(mgr.get_ifont_from_handle(1).unwrap().name(), "A");
        assert_eq!(mgr.get_ifont_from_handle(2).unwrap().name(), "New");
        assert_eq!(mgr.get_ifont_from_handle(3).unwrap().name(), "C");
    }

    #[test]
    fn builder_setters_and_flags() {
        let (mut mgr, _s) = make_manager();
        let mut b = FontBuilder::new("Styled", 20, 700);
        b.set_flags(FONT_UNDERLINE);
        b.set_blur_params(2, 1.5);
        b.set_outline_size(3);
        b.set_scanline_params(2, 0.7);
        assert_eq!((b.blur(), b.brighten(), b.outline_size()), (2, 1.5, 3));
        let h = b.create(&mut mgr);
        assert!(mgr.get_font_underlined(h));
        let f = mgr.get_ifont_from_handle(h).unwrap();
        assert_eq!((f.blur(), f.outline_size(), f.weight()), (2, 3, 700));
        // get_height = tall + efx(blur+outline) как в CBaseFont
        assert_eq!(f.get_height(), 20 + 2 + 3);
        assert!(f.is_equal_to("styled", 20, 700, 2, FONT_UNDERLINE));
        assert!(!f.is_equal_to("styled", 20, 700, 0, FONT_UNDERLINE));
    }

    #[test]
    fn get_font_by_name_is_zero_based_bug() {
        let (mut mgr, _s) = make_manager();
        FontBuilder::new("Tahoma", 20, 500).create(&mut mgr);
        FontBuilder::new("Arial", 20, 500).create(&mut mgr);
        assert_eq!(mgr.get_font_by_name("tahoma"), 0); // не 1 — как в C++
        assert_eq!(mgr.get_font_by_name("ARIAL"), 1);
        assert_eq!(mgr.get_font_by_name("Missing"), -1);
        // а хендлы при этом 1-based:
        assert_eq!(mgr.get_font_tall(1), 20);
        assert_eq!(mgr.get_font_tall(0), 0);
    }

    #[test]
    fn delete_font_and_all() {
        let (mut mgr, _s) = make_manager();
        FontBuilder::new("A", 20, 500).create(&mut mgr);
        FontBuilder::new("B", 30, 500).create(&mut mgr);
        FontBuilder::new("C", 40, 500).create(&mut mgr);
        mgr.delete_font(2);
        assert!(mgr.get_ifont_from_handle(2).is_none());
        assert_eq!(mgr.get_font_tall(1), 20);
        assert_eq!(mgr.get_font_tall(3), 40);
        assert_eq!(mgr.font_count(), 3); // null-слот, как m_Fonts[i]=NULL
        assert_eq!(mgr.get_font_by_name("B"), -1);
        mgr.delete_font(0);
        mgr.delete_font(-1);
        mgr.delete_font(999);
        mgr.delete_all_fonts();
        assert_eq!(mgr.font_count(), 0);
        assert_eq!(mgr.get_font_tall(1), 0);
    }

    #[test]
    fn char_metrics_and_invalid_handles() {
        let (mut mgr, _s) = make_manager();
        let mut b = FontBuilder::new("M", 20, 500);
        b.set_flags(FONT_UNDERLINE | FONT_ITALIC);
        let h = b.create(&mut mgr);
        assert_eq!(mgr.get_char_abc_wide(h, b'A' as i32), (0, 10, 0));
        assert_eq!(mgr.get_character_width(h, b'A' as i32), 10);
        assert_eq!(mgr.get_font_ascent(h), 15);
        assert!(mgr.get_font_underlined(h));
        assert_eq!(mgr.draw_character(h, b'A' as i32, Point::new(1, 2), 20, 0xFFFF_FFFF, false), 10);
        mgr.debug_draw(h);
        // невалидные хендлы: нули/false, без паники (DebugDraw в C++ падает)
        for bad in [-1, 0, 999] {
            assert_eq!(mgr.get_char_abc_wide(bad, 65), (0, 0, 0));
            assert_eq!(mgr.get_font_tall(bad), 0);
            assert_eq!(mgr.get_font_ascent(bad), 0);
            assert!(!mgr.get_font_underlined(bad));
            assert_eq!(mgr.get_ellipsis_wide(bad), 0);
            assert_eq!(mgr.draw_character(bad, 65, Point::default(), 20, 0, false), 0);
            mgr.debug_draw(bad);
        }
    }

    #[test]
    fn text_size_metrics() {
        let (mut mgr, _s) = make_manager();
        let h = FontBuilder::new("M", 20, 500).create(&mut mgr);
        assert_eq!(mgr.get_text_size(h, "ABCDEF", -1), (60, 20));
        assert_eq!(mgr.get_text_size(h, "AB\nCD", -1), (20, 40));
        assert_eq!(mgr.get_text_size(h, "A\n", -1), (10, 20)); // хвостовой \n — не новая строка
        assert_eq!(mgr.get_text_size(h, "A\n\nB", -1), (10, 60));
        assert_eq!(mgr.get_text_size(h, "^2ABC", -1), (30, 20)); // пропуск цветокода
        assert_eq!(mgr.get_text_size(h, "ABCDEF", 3), (30, 20)); // size по байтам
        assert_eq!(mgr.get_text_size(h, "", -1), (0, 0));
        assert_eq!(mgr.get_text_size(999, "ABC", -1), (0, 0));
        assert_eq!(mgr.get_text_size(h, "éé", -1), (20, 20)); // 2-байтный UTF-8
        // C-строка обрывается на NUL
        assert_eq!(mgr.get_text_size(h, "AB\0CD", -1), (20, 20));
    }

    #[test]
    fn text_height_doubling_bug() {
        let (mut mgr, _s) = make_manager();
        let h = FontBuilder::new("M", 20, 500).create(&mut mgr);
        assert_eq!(mgr.get_text_height(h, "ABC", -1), 20);
        assert_eq!(mgr.get_text_height(h, "A\nB", -1), 40); // 20 += 20
        assert_eq!(mgr.get_text_height(h, "\n\n", -1), 80); // 20 -> 40 -> 80
        assert_eq!(mgr.get_text_height(h, "A\nB\nC", 2), 40); // size покрывает 'A' и первый '\n'
        assert_eq!(mgr.get_text_height(h, "", -1), 0);
        assert_eq!(mgr.get_text_height(999, "A\nB", -1), 0);
    }

    #[test]
    fn cut_text_forward_and_whitespace() {
        let (mut mgr, _s) = make_manager();
        let h = FontBuilder::new("M", 20, 500).create(&mut mgr);
        // по 10px/букву, visible=25: рез на третьей букве
        let r = mgr.cut_text(h, "ABCDEF", 20, 25, false, false);
        assert_eq!(r, CutTextResult { index: 2, wide: 20, remaining: true });
        // stopAtWhitespace: "AB CDEF", visible=32 -> пробел на индексе 2
        let r = mgr.cut_text(h, "AB CDEF", 20, 32, false, true);
        assert_eq!((r.index, r.wide, r.remaining), (2, 25, true));
        let r = mgr.cut_text(h, "AB CDEF", 20, 32, false, false);
        assert_eq!(r.index, 3);
        // целиком влезает
        let r = mgr.cut_text(h, "AB", 20, 100, false, false);
        assert_eq!(r, CutTextResult { index: 2, wide: 20, remaining: false });
        // цветокод не ширина и не индекс-символ (позиция байтовая)
        let r = mgr.cut_text(h, "^1ABCDEF", 20, 25, false, false);
        assert_eq!((r.index, r.wide), (4, 20));
        // невалиды
        assert_eq!(mgr.cut_text(h, "ABC", 20, 0, false, false).index, 0);
        assert_eq!(mgr.cut_text(999, "ABC", 20, 25, false, false).wide, 0);
        assert_eq!(mgr.cut_text(h, "", 20, 25, false, false).index, 0);
    }

    #[test]
    fn cut_text_reverse() {
        let (mut mgr, _s) = make_manager();
        let h = FontBuilder::new("M", 20, 500).create(&mut mgr);
        // влезает целиком -> 0, remaining=false
        let r = mgr.cut_text(h, "ABC", 20, 100, true, false);
        assert_eq!(r, CutTextResult { index: 0, wide: 30, remaining: false });
        // "ABCDEF" (60) в 25: снимаем слева A,B,C,D -> индекс 4, wide 20
        let r = mgr.cut_text(h, "ABCDEF", 20, 25, true, false);
        assert_eq!(r, CutTextResult { index: 4, wide: 20, remaining: true });
        // stopAtWhitespace: "A B C D E" в 30 -> последний пробел индекс 3,
        // wide не пересчитывается под индекс (C++ *wide = _wide = 30)
        let r = mgr.cut_text(h, "A B C D E", 20, 30, true, true);
        assert_eq!((r.index, r.wide, r.remaining), (3, 30, true));
        let r = mgr.cut_text(h, "A B C D E", 20, 30, true, false);
        assert_eq!(r.index, 5);
        // \n на прямом проходе обратного разреза: "AB\nCD" в 15
        let r = mgr.cut_text(h, "AB\nCD", 20, 15, true, false);
        assert_eq!((r.index, r.wide), (1, 10));
    }

    #[test]
    fn cut_text_newline_forward() {
        let (mut mgr, _s) = make_manager();
        let h = FontBuilder::new("M", 20, 500).create(&mut mgr);
        // \n: pos инкрементируется и break -> индекс после \n, остаток есть
        let r = mgr.cut_text(h, "AB\nCD", 20, 100, false, false);
        assert_eq!(r, CutTextResult { index: 3, wide: 20, remaining: true });
    }

    #[test]
    fn text_height_ext_lines() {
        let (mut mgr, _s) = make_manager();
        let h = FontBuilder::new("M", 20, 500).create(&mut mgr);
        // 8 букв по 10px в ширину 25 -> по 2 буквы/строку -> 4 строки * 10
        assert_eq!(mgr.get_text_height_ext(h, "AAAAAAAA", 10, 25, -1), 40);
        // size ограничивает байтовый охват
        assert_eq!(mgr.get_text_height_ext(h, "AAAAAAAA", 10, 25, 4), 20);
        assert_eq!(mgr.get_text_height_ext(h, "", 10, 25, -1), 0);
        assert_eq!(mgr.get_text_height_ext(h, "AAAAAAAA", 10, 0, -1), 0);
        assert_eq!(mgr.get_text_height_ext(999, "AAAAAAAA", 10, 25, -1), 0);
    }

    #[test]
    fn scaled_metrics_follow_scale_fonts_flag() {
        // десктоп (SCALE_FONTS off): высота игнорируется
        let (mut mgr, _s) = make_manager();
        let h = FontBuilder::new("M", 20, 500).create(&mut mgr);
        assert_eq!(mgr.get_character_width_scaled(h, b'A' as i32, 999), 10);
        assert_eq!(mgr.get_text_wide_scaled(h, "AB", 999, -1), 20);
        assert_eq!(mgr.get_text_wide_scaled(999, "AB", 999, -1), 0);

        // SCALE_FONTS on: height/tall = 40/20 = 2x
        let state = Rc::new(RefCell::new(MockState::default()));
        let mut mgr2 = FontManager::new_with_options(
            Box::new(MockFactory(state)),
            true,
            false,
        );
        let h2 = FontBuilder::new("M", 20, 500).create(&mut mgr2);
        assert_eq!(mgr2.get_character_width_scaled(h2, b'A' as i32, 40), 20);
        assert_eq!(mgr2.get_text_wide_scaled(h2, "AB", 40, -1), 40);
        // CutText тоже масштабирует visibleSize: 50 -> 50/40*20 = 25
        let r = mgr2.cut_text(h2, "ABCDEF", 40, 50, false, false);
        assert_eq!((r.index, r.wide), (2, 20));
    }

    #[test]
    fn vid_init_creates_default_fonts_and_guards_scale() {
        let (mut mgr, state) = make_manager();
        let mut ui = UiStatic { scale_y: 1.0, ..Default::default() };
        mgr.vid_init(&mut ui);
        assert_eq!(mgr.font_count(), 5);
        assert_eq!(
            (ui.h_default_font, ui.h_small_font, ui.h_big_font, ui.h_bold_font, ui.h_console_font),
            (1, 2, 3, 4, 5)
        );
        assert_eq!(mgr.get_font_tall(1), 26); // UI_MED_CHAR_HEIGHT * 1.0
        assert_eq!(mgr.get_font_tall(2), 20);
        assert_eq!(mgr.get_font_tall(3), 40);
        assert_eq!(mgr.get_font_tall(5), 18); // console tall
        let bold = mgr.get_ifont_from_handle(4).unwrap();
        assert_eq!(bold.weight(), 1000);
        assert_eq!(mgr.get_ifont_from_handle(1).unwrap().weight(), DEFAULT_WEIGHT);
        assert_eq!(mgr.get_ifont_from_handle(5).unwrap().outline_size(), 1);
        assert_eq!(state.borrow().primary, 5);

        // тот же масштаб и +0.05 (в пределах 0.1) — без пересборки
        mgr.vid_init(&mut ui);
        ui.scale_y = 1.05;
        mgr.vid_init(&mut ui);
        assert_eq!(state.borrow().primary, 5);

        // скачок > 0.1 — полная пересборка, prev_scale был 1.0
        ui.scale_y = 1.2;
        mgr.vid_init(&mut ui);
        assert_eq!(state.borrow().primary, 10);
        assert_eq!(mgr.font_count(), 5);
        assert_eq!(ui.h_default_font, 1);
        assert_eq!(mgr.get_font_tall(1), 31); // 26 * 1.2 = 31.2 -> 31
    }

    #[test]
    fn vid_init_picbutton_blur_and_scale_fonts_guard() {
        let state = Rc::new(RefCell::new(MockState::default()));
        let mut mgr = FontManager::new_with_options(
            Box::new(MockFactory(state.clone())),
            true, // SCALE_FONTS: порог 0.1 отключён
            true, // MAINUI_RENDER_PICBUTTON_TEXT
        );
        let mut ui = UiStatic { scale_y: 1.0, ..Default::default() };
        mgr.vid_init(&mut ui);
        assert_eq!(mgr.font_count(), 7);
        assert_eq!((ui.h_light_blur, ui.h_heavy_blur, ui.h_console_font), (5, 6, 7));
        assert_eq!(mgr.get_ifont_from_handle(ui.h_light_blur).unwrap().blur(), 2);
        assert_eq!(mgr.get_ifont_from_handle(ui.h_heavy_blur).unwrap().blur(), 8);
        // при SCALE_FONTS даже большой скачок масштаба не пересобирает
        ui.scale_y = 2.0;
        mgr.vid_init(&mut ui);
        assert_eq!(state.borrow().primary, 7);
    }
}
