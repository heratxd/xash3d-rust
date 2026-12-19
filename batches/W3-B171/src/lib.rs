//! Порт `mainui/font/FontRenderer.h` (112 строк) в Rust.
//!
//! Standalone: package `w3_b171`, edition 2021, ноль зависимостей.
//! В файле только типы билдера шрифта: `HFont`, `EFontFlags`, константы
//! размеров символов, `EFontSizes` и `CFontBuilder` с его сеттерами.
//! `CFontBuilder::Create()` в C++ объявлен здесь, а определён в
//! `FontManager.cpp` (`CFontManager` + `CBaseFont` backend-ы +
//! `Sys_DoubleTime`/`Con_DPrintf`); движковая часть `Create()` поэтому
//! унесена за трейт [`FontCreator`].
//!
//! Условные компиляции C перенесены на фичи Cargo:
//! `CS16CLIENT` -> `cs16client`, `CLIENT_DLL` -> `client_dll`,
//! `MAINUI_RENDER_PICBUTTON_TEXT` -> `mainui_render_picbutton_text`.
//!
//! Quirks оригинала (Repair: NO — не чинены, только отмечены):
//! - Ctor `CFontBuilder` в C++ НЕ инициализирует `m_fBrighten`,
//!   `m_fScanlineScale`, `m_iPreferredType` (мусор). В Rust они
//!   детерминированно `0.0` / `0.0` / `0` — см. NEEDS в SUMMARY.md.
//! - `m_szName` — `const char*`; null-имя в Rust не представимо,
//!   имя копируется в owned `String`.
//! - `SetHandleNum` в C++ private, доступен только friend-классу
//!   `CFontManager`; в Rust метод `pub`, но помечен как restricted
//!   for FontManager (границы crate-пакетов friend не воспроизводят).

use std::ops::{BitAnd, BitOr, BitOrAssign};

// --- HFont: typedef int HFont (строка 5) ---

/// `typedef int HFont; // handle to a font` — каноническое определение
/// этого батча. (Локальные dedup-копии уже есть в W3-B127/W3-B134/
/// W3-B146; при сведении заменить их этим типом.)
pub type HFont = i32;

// --- EFontFlags (строки 7-13) ---

/// `enum EFontFlags { FONT_NONE=0, FONT_ITALIC=1<<0, FONT_UNDERLINE=1<<1,
/// FONT_STRIKEOUT=1<<2 }`.
///
/// В C++ это plain-`int` enum: значения свободно текут в `int`
/// параметры (`SetFlags(int)`), поэтому Rust-версия — struct-обёртка
/// над `i32` с битовыми операциями, а не закрытый enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EFontFlags(pub i32);

/// C-имя `FONT_NONE` (= 0) как plain `i32` — для `set_flags(i32)`.
pub const FONT_NONE: i32 = 0;
/// C-имя `FONT_ITALIC` (= `1 << 0`).
pub const FONT_ITALIC: i32 = 1 << 0;
/// C-имя `FONT_UNDERLINE` (= `1 << 1`).
pub const FONT_UNDERLINE: i32 = 1 << 1;
/// C-имя `FONT_STRIKEOUT` (= `1 << 2`).
pub const FONT_STRIKEOUT: i32 = 1 << 2;

impl EFontFlags {
    pub const NONE: Self = Self(FONT_NONE);
    pub const ITALIC: Self = Self(FONT_ITALIC);
    pub const UNDERLINE: Self = Self(FONT_UNDERLINE);
    pub const STRIKEOUT: Self = Self(FONT_STRIKEOUT);

    /// Сырые биты (`int` в C++).
    pub fn bits(self) -> i32 {
        self.0
    }

    /// Обернуть произвольный `int`, как в C++ допускался любой
    /// `int flags` без проверки битов.
    pub fn from_bits(bits: i32) -> Self {
        Self(bits)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Все биты `other` выставлены в `self` (`(self & other) == other`).
    pub fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for EFontFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for EFontFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for EFontFlags {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

// --- Константы размеров символов (строки 15-30) ---

pub const UI_CONSOLE_CHAR_WIDTH: i32 = 9;
pub const UI_CONSOLE_CHAR_HEIGHT: i32 = 18;

pub const UI_SMALL_CHAR_WIDTH: i32 = 10;
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;

pub const UI_MED_CHAR_WIDTH: i32 = 13;
pub const UI_MED_CHAR_HEIGHT: i32 = 26;

#[cfg(feature = "cs16client")]
pub const UI_BIG_CHAR_WIDTH: i32 = 25;
#[cfg(not(feature = "cs16client"))]
pub const UI_BIG_CHAR_WIDTH: i32 = 20;

#[cfg(feature = "cs16client")]
pub const UI_BIG_CHAR_HEIGHT: i32 = 50;
#[cfg(not(feature = "cs16client"))]
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;

// --- EFontSizes (строки 32-46) ---

#[cfg(feature = "client_dll")]
const QM_DEFAULTFONT_VALUE: i32 = 1;
#[cfg(not(feature = "client_dll"))]
const QM_DEFAULTFONT_VALUE: i32 = 0;
const QM_SMALLFONT_VALUE: i32 = QM_DEFAULTFONT_VALUE + 1;
const QM_BIGFONT_VALUE: i32 = QM_DEFAULTFONT_VALUE + 2;
const QM_BOLDFONT_VALUE: i32 = QM_DEFAULTFONT_VALUE + 3;
#[cfg(feature = "mainui_render_picbutton_text")]
const QM_LIGHTBLUR_VALUE: i32 = QM_DEFAULTFONT_VALUE + 4;
#[cfg(feature = "mainui_render_picbutton_text")]
const QM_HEAVYBLUR_VALUE: i32 = QM_DEFAULTFONT_VALUE + 5;

/// `enum EFontSizes` — индексы шрифтов, гарантированно совпадающие
/// с handle-ами (`font = fs + 1` в `CMenuBaseItem::SetCharSize`,
/// `SetHandleNum(QM_*)` в `CFontManager::VidInit`).
///
/// Значения: без `CLIENT_DLL` — `QM_DEFAULTFONT=0, QM_SMALLFONT=1,
/// QM_BIGFONT=2, QM_BOLDFONT=3`; с `CLIENT_DLL` — сдвиг на +1
/// (`QM_DEFAULTFONT=1`, далее 2,3,4). `QM_LIGHTBLUR`/`QM_HEAVYBLUR`
/// (следующие значения) существуют только с фичей
/// `mainui_render_picbutton_text`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
#[allow(non_camel_case_types)] // имена вариантов — как в C++
pub enum EFontSizes {
    QM_DEFAULTFONT = QM_DEFAULTFONT_VALUE,
    QM_SMALLFONT = QM_SMALLFONT_VALUE,
    QM_BIGFONT = QM_BIGFONT_VALUE,
    QM_BOLDFONT = QM_BOLDFONT_VALUE,
    #[cfg(feature = "mainui_render_picbutton_text")]
    QM_LIGHTBLUR = QM_LIGHTBLUR_VALUE,
    #[cfg(feature = "mainui_render_picbutton_text")]
    QM_HEAVYBLUR = QM_HEAVYBLUR_VALUE,
}

impl EFontSizes {
    /// Значение как `int` в C++ (`(int)fs`; именно оно уходит в
    /// `SetHandleNum(HFont)` и в `fs + 1`).
    pub fn as_i32(self) -> i32 {
        self as i32
    }

    /// Обратное преобразование сырого `int`; неизвестное значение —
    /// `None` (в C++ это был бы просто другой int).
    pub fn from_i32(value: i32) -> Option<Self> {
        match value {
            QM_DEFAULTFONT_VALUE => Some(Self::QM_DEFAULTFONT),
            QM_SMALLFONT_VALUE => Some(Self::QM_SMALLFONT),
            QM_BIGFONT_VALUE => Some(Self::QM_BIGFONT),
            QM_BOLDFONT_VALUE => Some(Self::QM_BOLDFONT),
            #[cfg(feature = "mainui_render_picbutton_text")]
            QM_LIGHTBLUR_VALUE => Some(Self::QM_LIGHTBLUR),
            #[cfg(feature = "mainui_render_picbutton_text")]
            QM_HEAVYBLUR_VALUE => Some(Self::QM_HEAVYBLUR),
            _ => None,
        }
    }
}

// HFont — алиас i32, отдельный impl From<EFontSizes> for HFont
// невозможен (тот же тип); конверсия одна — в i32/HFont.
impl From<EFontSizes> for i32 {
    fn from(value: EFontSizes) -> i32 {
        value as i32
    }
}

// --- Движковая часть Create() за трейтом ---

/// Параметры одного `CBaseFont::Create(name, tall, weight, blur,
/// brighten, outlineSize, scanlineOffset, scanlineScale, flags)`
/// вызова плюс `m_hForceHandle` билдера: именно этот набор читает
/// `CFontBuilder::Create()` в `FontManager.cpp:503` (и fallback
/// `Create("Bitmap Font", ...)` на строке 511) из полей билдера.
///
/// Это Rust-адаптер вместо передачи `&CFontBuilder` в трейт:
/// поля билдера в C++ private (+ friend `CFontManager`), а трейт
/// должен читаться внешними реализациями.
#[derive(Debug, Clone, PartialEq)]
pub struct FontCreateParams {
    pub name: String,
    pub tall: i32,
    pub weight: i32,
    pub blur: i32,
    pub brighten: f32,
    pub outline_size: i32,
    pub scanline_offset: i32,
    pub scanline_scale: f32,
    /// Сырой `int flags` билдера (см. [`CFontBuilder::set_flags`]).
    pub flags: i32,
    /// `m_hForceHandle`: `-1` — не задан; иначе позиция вставки
    /// в список шрифтов менеджера (логика FontManager.cpp:524-533).
    pub force_handle: HFont,
}

/// Движковая зависимость `CFontBuilder::Create()`: в C++ тело —
/// `CFontManager` + выбор `CBaseFont` backend-а по дефайнам
/// (`MAINUI_USE_FREETYPE`/`MAINUI_USE_STB`/`_WIN32 && ..._CUSTOM_/
/// иначе `CBitmapFont`), `UploadTextureForFont`, `Sys_DoubleTime`,
/// `Con_DPrintf` и вставка в `g_FontMgr.m_Fonts` (возврат
/// `index + 1`, при полном фейле обоих backend-ов — `-1`).
/// Всё это остаётся за реализацией трейта; здесь только шов.
pub trait FontCreator {
    fn create_font(&mut self, params: &FontCreateParams) -> HFont;
}

/// Записывающая реализация [`FontCreator`] для тестов и разбора
/// вызовов `Create()`: копит параметры, возвращает заданный handle.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordingFontCreator {
    pub calls: Vec<FontCreateParams>,
    pub return_handle: HFont,
}

impl Default for RecordingFontCreator {
    /// Как фейл C++-Create: `return_handle = -1`, вызовов нет.
    fn default() -> Self {
        Self {
            calls: Vec::new(),
            return_handle: -1,
        }
    }
}

impl RecordingFontCreator {
    pub fn new(return_handle: HFont) -> Self {
        Self {
            calls: Vec::new(),
            return_handle,
        }
    }
}

impl FontCreator for RecordingFontCreator {
    fn create_font(&mut self, params: &FontCreateParams) -> HFont {
        self.calls.push(params.clone());
        self.return_handle
    }
}

// --- CFontBuilder (строки 48-109) ---

/// `class CFontBuilder` — билдер параметров шрифта. Порядок полей
/// и сеттеров — как в C++; все сеттеры возвращают `*this`
/// (здесь `&mut Self`) для цепочек вида
/// `CFontBuilder(...).SetHandleNum(...).SetBlurParams(...).Create()`.
///
/// В C++ поля private, доступ — только friend `CFontManager`;
/// здесь поля тоже private, наружу — геттеры.
#[derive(Debug, Clone, PartialEq)]
pub struct CFontBuilder {
    /// `const char *m_szName` (owned-копия; null невозможен в Rust).
    name: String,
    /// `int m_iTall`
    tall: i32,
    /// `int m_iWeight`
    weight: i32,
    /// `int m_iFlags` (инициализируется `FONT_NONE`)
    flags: i32,
    /// `int m_iBlur`
    blur: i32,
    /// `float m_fBrighten` — в C++ ctor не инициализирует; здесь `0.0`.
    brighten: f32,
    /// `int m_iOutlineSize`
    outline_size: i32,
    /// `int m_iPreferredType` — в C++ ctor не инициализирует и ни один
    /// сеттер/вызов в дереве не пишет; здесь `0`. В `CBaseFont::Create`
    /// не передаётся.
    preferred_type: i32,
    /// `int m_iScanlineOffset`
    scanline_offset: i32,
    /// `float m_fScanlineScale` — в C++ ctor не инициализирует; здесь `0.0`.
    scanline_scale: f32,
    /// `HFont m_hForceHandle` (инициализируется `-1`)
    force_handle: HFont,
}

impl CFontBuilder {
    /// Ctor `CFontBuilder(const char *name, int tall, int weight)`:
    /// `m_iFlags = FONT_NONE`, `m_iBlur = m_iScanlineOffset =
    /// m_iOutlineSize = 0`, `m_hForceHandle = -1`.
    /// (`m_fBrighten`/`m_fScanlineScale`/`m_iPreferredType` в C++
    /// не инициализируются — в Rust `0.0`/`0.0`/`0`, см. поля.)
    pub fn new(name: &str, tall: i32, weight: i32) -> Self {
        Self {
            name: name.to_owned(),
            tall,
            weight,
            flags: FONT_NONE,
            blur: 0,
            brighten: 0.0,
            outline_size: 0,
            preferred_type: 0,
            scanline_offset: 0,
            scanline_scale: 0.0,
            force_handle: -1,
        }
    }

    /// `SetBlurParams(int blur, float brighten = 1.0f)` — полная форма.
    pub fn set_blur_params(&mut self, blur: i32, brighten: f32) -> &mut Self {
        self.blur = blur;
        self.brighten = brighten;
        self
    }

    /// Вызов `SetBlurParams(blur)` в C++ (дефолт `brighten = 1.0f`).
    pub fn set_blur_params_default(&mut self, blur: i32) -> &mut Self {
        self.set_blur_params(blur, 1.0)
    }

    /// `SetOutlineSize(int outlineSize = 1)` — полная форма.
    pub fn set_outline_size(&mut self, outline_size: i32) -> &mut Self {
        self.outline_size = outline_size;
        self
    }

    /// Вызов `SetOutlineSize()` в C++ (дефолт `outlineSize = 1`;
    /// единственный реальный вызов — консольный шрифт в FontManager).
    pub fn set_outline_size_default(&mut self) -> &mut Self {
        self.set_outline_size(1)
    }

    /// `SetScanlineParams(int offset = 2, float scale = 0.7f)` — полная форма.
    pub fn set_scanline_params(&mut self, offset: i32, scale: f32) -> &mut Self {
        self.scanline_offset = offset;
        self.scanline_scale = scale;
        self
    }

    /// Вызов `SetScanlineParams()` в C++ (дефолты `offset = 2`,
    /// `scale = 0.7f`). Частичный вызов `SetScanlineParams(offset)`
    /// в Rust — `set_scanline_params(offset, 0.7)`.
    pub fn set_scanline_params_default(&mut self) -> &mut Self {
        self.set_scanline_params(2, 0.7)
    }

    /// `SetFlags(int flags)` — сырой `int`, как в C++ (без проверки
    /// битов; константы — [`FONT_ITALIC`] и т.д. / [`EFontFlags`]).
    pub fn set_flags(&mut self, flags: i32) -> &mut Self {
        self.flags = flags;
        self
    }

    /// `HFont Create()` — в C++ тело живёт в `FontManager.cpp` и
    /// ходит в глобальный `g_FontMgr`; здесь делегирует в
    /// [`FontCreator`] с [`FontCreateParams`]-снапшотом полей
    /// (аргументы в том же порядке, что вызовы `font->Create(...)`
    /// в FontManager.cpp:503/511) и возвращает его handle как есть
    /// (включая `-1` при фейле).
    pub fn create(&mut self, creator: &mut dyn FontCreator) -> HFont {
        let params = self.create_params();
        creator.create_font(&params)
    }

    /// Снапшот полей для [`FontCreator`].
    pub fn create_params(&self) -> FontCreateParams {
        FontCreateParams {
            name: self.name.clone(),
            tall: self.tall,
            weight: self.weight,
            blur: self.blur,
            brighten: self.brighten,
            outline_size: self.outline_size,
            scanline_offset: self.scanline_offset,
            scanline_scale: self.scanline_scale,
            flags: self.flags,
            force_handle: self.force_handle,
        }
    }

    /// `CFontBuilder &SetHandleNum(HFont num)` — **restricted only for
    /// FontManager**: в C++ метод private и доступен friend-классу
    /// `CFontManager` (вызовы — только `VidInit` в FontManager.cpp:
    /// 75-95, с `QM_*` значениями). В Rust метод `pub`, потому что
    /// friend-границы между крейтами нет; вызывать должен только
    /// порт FontManager.
    pub fn set_handle_num(&mut self, num: HFont) -> &mut Self {
        self.force_handle = num;
        self
    }

    /// Та же операция с [`EFontSizes`]: в C++ неявная конверсия
    /// enum→`int` в `SetHandleNum(QM_DEFAULTFONT)` и т.д.
    /// (FontManager.cpp:75,78,81,84,89,94).
    pub fn set_handle_num_from_font_size(&mut self, size: EFontSizes) -> &mut Self {
        self.set_handle_num(HFont::from(size))
    }

    // --- Геттеры приватных полей C++ (доступ friend CFontManager) ---

    /// `m_szName`
    pub fn name(&self) -> &str {
        &self.name
    }
    /// `m_iTall`
    pub fn tall(&self) -> i32 {
        self.tall
    }
    /// `m_iWeight`
    pub fn weight(&self) -> i32 {
        self.weight
    }
    /// `m_iFlags` (сырой `int`)
    pub fn flags(&self) -> i32 {
        self.flags
    }
    /// `m_iBlur`
    pub fn blur(&self) -> i32 {
        self.blur
    }
    /// `m_fBrighten`
    pub fn brighten(&self) -> f32 {
        self.brighten
    }
    /// `m_iOutlineSize`
    pub fn outline_size(&self) -> i32 {
        self.outline_size
    }
    /// `m_iPreferredType` (в C++ не инициализируется и не пишется)
    pub fn preferred_type(&self) -> i32 {
        self.preferred_type
    }
    /// `m_iScanlineOffset`
    pub fn scanline_offset(&self) -> i32 {
        self.scanline_offset
    }
    /// `m_fScanlineScale`
    pub fn scanline_scale(&self) -> f32 {
        self.scanline_scale
    }
    /// `m_hForceHandle` (`-1` — не задан)
    pub fn force_handle(&self) -> HFont {
        self.force_handle
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctor_defaults_like_cpp() {
        let b = CFontBuilder::new("Verdana", 26, 500);
        assert_eq!(b.name(), "Verdana");
        assert_eq!(b.tall(), 26);
        assert_eq!(b.weight(), 500);
        assert_eq!(b.flags(), FONT_NONE);
        assert_eq!(b.blur(), 0);
        assert_eq!(b.outline_size(), 0);
        assert_eq!(b.scanline_offset(), 0);
        assert_eq!(b.force_handle(), -1);
        // В C++ эти три поля ctor не инициализирует (мусор);
        // в Rust детерминированно нули.
        assert_eq!(b.brighten(), 0.0);
        assert_eq!(b.scanline_scale(), 0.0);
        assert_eq!(b.preferred_type(), 0);
    }

    #[test]
    fn setters_chain_and_set_fields() {
        let mut b = CFontBuilder::new("Verdana", 26, 1000);
        b.set_blur_params(8, 1.75)
            .set_outline_size(3)
            .set_scanline_params(4, 0.5)
            .set_flags(FONT_ITALIC | FONT_UNDERLINE);
        assert_eq!(b.blur(), 8);
        assert_eq!(b.brighten(), 1.75);
        assert_eq!(b.outline_size(), 3);
        assert_eq!(b.scanline_offset(), 4);
        assert_eq!(b.scanline_scale(), 0.5);
        assert_eq!(b.flags(), FONT_ITALIC | FONT_UNDERLINE);
    }

    #[test]
    fn setter_cpp_defaults() {
        let mut b = CFontBuilder::new("x", 10, 100);
        // SetBlurParams(2) в C++ -> brighten = 1.0f
        b.set_blur_params_default(2);
        assert_eq!((b.blur(), b.brighten()), (2, 1.0));
        // SetOutlineSize() в C++ -> 1
        b.set_outline_size_default();
        assert_eq!(b.outline_size(), 1);
        // SetScanlineParams() в C++ -> (2, 0.7f)
        b.set_scanline_params_default();
        assert_eq!((b.scanline_offset(), b.scanline_scale()), (2, 0.7));
    }

    #[test]
    fn font_flags_values_and_ops() {
        assert_eq!(FONT_NONE, 0);
        assert_eq!(FONT_ITALIC, 1);
        assert_eq!(FONT_UNDERLINE, 2);
        assert_eq!(FONT_STRIKEOUT, 4);
        let f = EFontFlags::ITALIC | EFontFlags::STRIKEOUT;
        assert_eq!(f.bits(), 1 | 4);
        assert!(f.contains(EFontFlags::ITALIC));
        assert!(!f.contains(EFontFlags::UNDERLINE));
        assert!(!f.is_empty());
        assert!(EFontFlags::NONE.is_empty());
        assert_eq!(EFontFlags::from_bits(7), EFontFlags(7));
        // Сырые биты вне известных флагов пропускаются, как int в C++.
        assert_eq!(EFontFlags::from_bits(0x10).bits(), 0x10);
        let mut g = EFontFlags::NONE;
        g |= EFontFlags::UNDERLINE;
        assert_eq!(g, EFontFlags::UNDERLINE);
        assert_eq!(f & EFontFlags::ITALIC, EFontFlags::ITALIC);
    }

    #[test]
    fn char_size_constants() {
        assert_eq!(
            (UI_CONSOLE_CHAR_WIDTH, UI_CONSOLE_CHAR_HEIGHT),
            (9, 18)
        );
        assert_eq!((UI_SMALL_CHAR_WIDTH, UI_SMALL_CHAR_HEIGHT), (10, 20));
        assert_eq!((UI_MED_CHAR_WIDTH, UI_MED_CHAR_HEIGHT), (13, 26));
        #[cfg(feature = "cs16client")]
        assert_eq!((UI_BIG_CHAR_WIDTH, UI_BIG_CHAR_HEIGHT), (25, 50));
        #[cfg(not(feature = "cs16client"))]
        assert_eq!((UI_BIG_CHAR_WIDTH, UI_BIG_CHAR_HEIGHT), (20, 40));
    }

    #[test]
    fn font_sizes_values_and_roundtrip() {
        // Относительные значения инвариантны к CLIENT_DLL-сдвигу.
        assert_eq!(EFontSizes::QM_SMALLFONT.as_i32(), EFontSizes::QM_DEFAULTFONT.as_i32() + 1);
        assert_eq!(EFontSizes::QM_BIGFONT.as_i32(), EFontSizes::QM_DEFAULTFONT.as_i32() + 2);
        assert_eq!(EFontSizes::QM_BOLDFONT.as_i32(), EFontSizes::QM_DEFAULTFONT.as_i32() + 3);
        #[cfg(not(feature = "client_dll"))]
        assert_eq!(EFontSizes::QM_DEFAULTFONT.as_i32(), 0);
        #[cfg(feature = "client_dll")]
        assert_eq!(EFontSizes::QM_DEFAULTFONT.as_i32(), 1);

        for size in [
            EFontSizes::QM_DEFAULTFONT,
            EFontSizes::QM_SMALLFONT,
            EFontSizes::QM_BIGFONT,
            EFontSizes::QM_BOLDFONT,
        ] {
            assert_eq!(EFontSizes::from_i32(size.as_i32()), Some(size));
            assert_eq!(i32::from(size), size.as_i32());
            assert_eq!(HFont::from(size), size.as_i32());
        }
        assert_eq!(EFontSizes::from_i32(-1), None);

        #[cfg(feature = "mainui_render_picbutton_text")]
        {
            assert_eq!(
                EFontSizes::QM_LIGHTBLUR.as_i32(),
                EFontSizes::QM_DEFAULTFONT.as_i32() + 4
            );
            assert_eq!(
                EFontSizes::QM_HEAVYBLUR.as_i32(),
                EFontSizes::QM_DEFAULTFONT.as_i32() + 5
            );
            assert_eq!(
                EFontSizes::from_i32(EFontSizes::QM_HEAVYBLUR.as_i32()),
                Some(EFontSizes::QM_HEAVYBLUR)
            );
        }
    }

    #[test]
    fn set_handle_num_like_font_manager_vidinit() {
        // Паттерн FontManager.cpp:74-76:
        // CFontBuilder(...).SetHandleNum(QM_DEFAULTFONT).Create()
        let mut b = CFontBuilder::new("Verdana", UI_MED_CHAR_HEIGHT, 500);
        b.set_handle_num_from_font_size(EFontSizes::QM_DEFAULTFONT);
        assert_eq!(b.force_handle(), EFontSizes::QM_DEFAULTFONT.as_i32());

        let mut b2 = CFontBuilder::new("Verdana", UI_BIG_CHAR_HEIGHT, 500);
        b2.set_handle_num(42);
        assert_eq!(b2.force_handle(), 42);
    }

    #[test]
    fn create_delegates_params_and_returns_handle() {
        let mut creator = RecordingFontCreator::new(7);
        let mut b = CFontBuilder::new("Bitmap Font", 18, 500);
        b.set_blur_params(2, 1.0)
            .set_outline_size_default()
            .set_scanline_params(2, 0.7)
            .set_flags(FONT_UNDERLINE)
            .set_handle_num_from_font_size(EFontSizes::QM_SMALLFONT);

        let h = b.create(&mut creator);
        assert_eq!(h, 7);
        assert_eq!(creator.calls.len(), 1);
        let p = &creator.calls[0];
        assert_eq!(p.name, "Bitmap Font");
        assert_eq!(p.tall, 18);
        assert_eq!(p.weight, 500);
        assert_eq!(p.blur, 2);
        assert_eq!(p.brighten, 1.0);
        assert_eq!(p.outline_size, 1);
        assert_eq!(p.scanline_offset, 2);
        assert_eq!(p.scanline_scale, 0.7);
        assert_eq!(p.flags, FONT_UNDERLINE);
        assert_eq!(p.force_handle, EFontSizes::QM_SMALLFONT.as_i32());
        // create_params() — тот же снапшот.
        assert_eq!(b.create_params(), *p);
    }

    #[test]
    fn create_failure_handle_passes_through() {
        // C++ Create() возвращает -1, если и основной, и fallback
        // BitmapFont Create() упали; билдер handle не меняет.
        let mut creator = RecordingFontCreator::default();
        let mut b = CFontBuilder::new("nope", 10, 100);
        assert_eq!(b.create(&mut creator), -1);
        assert_eq!(creator.return_handle, -1);
        assert_eq!(creator.calls.len(), 1);
        assert_eq!(creator.calls[0].force_handle, -1);
    }
}
