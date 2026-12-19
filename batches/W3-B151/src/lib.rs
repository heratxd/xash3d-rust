//! Порт `xash3d/mainui/controls/Bitmap.cpp` (184 строки) + `Bitmap.h`
//! (83 строки) — control'ы `CMenuBitmap` и `CMenuBannerBitmap` главного меню.
//!
//! Реальная логика портирована 1:1: конструкторы, `SetPicture`/`SetRenderMode`,
//! `VidInit` (fallback focus-пикчи, дефолтные цвета), `KeyUp`/`KeyDown`
//! (enter/левая мышь => `QM_PRESSED`, звук только на отпускании),
//! все ветки `Draw` (нет пикчи / grayed / mouseonly без фокуса / не под
//! курсором / pressed / highlight / pulse / default), `CMenuBannerBitmap`
//! (фиксированный rect 72,72,736,128, `QMF_INACTIVE`, additive;
//! guard'ы перехода окна и `GetTitleTransFraction`; `VidInit` с рескейлом
//! ширины под высоту и `SetupTitleQuadForLast`).
//!
//! Engine/render-зависимости (`UI_DrawPic`, `UI_FillRect`, `UI_DrawString`,
//! `EngFuncs::PIC_Load/PIC_Size/PlayLocalSound`, глобалка `uiStatic`,
//! статики `CMenuPicButton`, родитель-держатель) вынесены в локальные трейты
//! [`BitmapEnv`] / [`PicButtonEnv`] и минимальные типы. Все типы ниже —
//! `dedup`-кандидаты: при слиянии батчей интегратор оставляет канонические
//! определения (Primitive/Color/BaseMenu/BaseItem/BaseWindow/PicButton/Key)
//! и заменяет эти копии, тела методов при этом не меняются.
//!
//! Варианты сборки C++: порт покрывает ОБА пути `#ifdef CS16CLIENT` /
//! без него (методы `draw_cs16client`/`vid_init_cs16client`), а также
//! активный по умолчанию (`TA_ALT_MODE2` определён, `TA_ALT_MODE` — нет)
//! кусок в `CMenuBannerBitmap::VidInit`. Глобалки `uiColorWhite` и т.п. —
//! константы со значениями из `BaseMenu.cpp`; `uiSoundLaunch` — значение
//! не-CS16CLIENT сборки (`media/launch_select2.wav`), CS16CLIENT-значение
//! (`sound/UI/buttonclickrelease.wav`) — отдельной константой.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::ops::Deref;
use std::ops::DerefMut;

// ---------------------------------------------------------------------------
// dedup: минимальные типы из Primitive.h / Color.h / FontRenderer.h
// ---------------------------------------------------------------------------

/// `BIT(n) = (1U << n)`.
pub const fn BIT(n: u32) -> u32 {
    1u32 << n
}

/// Флаги `QMF_*` (подмножество Primitive.h, используемое Bitmap).
pub const QMF_GRAYED: u32 = BIT(1);
/// Disables any input.
pub const QMF_INACTIVE: u32 = BIT(2);
/// Don't play sounds.
pub const QMF_SILENT: u32 = BIT(5);
pub const QMF_HASMOUSEFOCUS: u32 = BIT(6);
/// Only mouse input allowed.
pub const QMF_MOUSEONLY: u32 = BIT(7);

// DEDUP wave2: `Point`/`Size` (Primitive.h) — канон `xtypes` (поля и
// `new` идентичны прежним локальным; локальные inherent impl содержали
// только `new`, который канон предоставляет). NB: канонический derived
// `PartialEq` у `Size` корректен (баг C++ `w == a.w && w == a.w` не
// воспроизводится; Bitmap сравнение Size не использует).
pub use xtypes::{Point, Size};

/// `CColor` (Color.h): `rgba` + флаг `init`; `SetDefault` ставит значение
/// только если `!init`. Конструктор от `u32` в оригинале оставляет
/// `init = false` — сохранено.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CColor {
    pub rgba: u32,
    init: bool,
}
impl CColor {
    pub const fn new() -> Self {
        Self { rgba: 0, init: false }
    }
    /// `CColor(unsigned int)`: значение есть, `init` остаётся false.
    pub const fn from_value(rgba: u32) -> Self {
        Self { rgba, init: false }
    }
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }
    pub fn set_default(&mut self, color: u32) {
        if !self.is_ok() {
            self.set(color);
        }
    }
    pub fn is_ok(&self) -> bool {
        self.init
    }
    /// `operator unsigned int()`.
    pub const fn value(&self) -> u32 {
        self.rgba
    }
}
impl Default for CColor {
    fn default() -> Self {
        Self::new()
    }
}
impl From<u32> for CColor {
    fn from(rgba: u32) -> Self {
        Self::from_value(rgba)
    }
}

/// `enum ERenderMode` (Primitive.h), `#[repr(C)]`, 0 — Default.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ERenderMode {
    #[default]
    QM_DRAWNORMAL = 0,
    QM_DRAWHOLES = 1,
    QM_DRAWTRANS = 2,
    QM_DRAWADDITIVE = 3,
}
impl ERenderMode {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// `enum EFocusAnimation` (Primitive.h), `#[repr(C)]`, 0 — Default.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EFocusAnimation {
    #[default]
    QM_NOFOCUSANIMATION = 0,
    QM_HIGHLIGHTIFFOCUS = 1,
    QM_PULSEIFFOCUS = 2,
}
impl EFocusAnimation {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// `enum EAnimation` из `CMenuBaseWindow` (BaseWindow.h).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EAnimation {
    #[default]
    ANIM_NO = 0,
    ANIM_OUT = 1,
    ANIM_IN = 2,
}

/// Мини-снимок родителя-окна для `CMenuBannerBitmap::Draw`
/// (в C++ — `m_pParent->IsWindow()` + каст к `CMenuBaseWindow*`).
#[derive(Clone, Copy, Debug, Default)]
pub struct ParentWindowInfo {
    pub is_window: bool,
    pub is_root: bool,
    pub transition: EAnimation,
}

/// `enum menuEvent_e` (EventSystem.h, подмножество): `_Event(...)` в Bitmap
/// вызывается только с `QM_PRESSED`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuEvent {
    QM_GOTFOCUS = 1,
    QM_LOSTFOCUS = 2,
    QM_RELEASED = 3,
    QM_CHANGED = 4,
    QM_PRESSED = 5,
    QM_IMRESIZED = 6,
}

/// `typedef int HFont` (FontRenderer.h).
pub type HFont = i32;
/// `typedef int HIMAGE` (engine/menu_int.h); 0 в C++ — «нет картинки».
pub type HImage = i32;

/// `enum EFontSizes` (FontRenderer.h) без ветки `CLIENT_DLL`
/// (там `QM_DEFAULTFONT = 1` вместо 0) и без `QM_LIGHTBLUR/QM_HEAVYBLUR`
/// (только при `MAINUI_RENDER_PICBUTTON_TEXT`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EFontSizes {
    QM_DEFAULTFONT = 0,
    QM_SMALLFONT = 1,
    QM_BIGFONT = 2,
    QM_BOLDFONT = 3,
}
impl EFontSizes {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Высоты символов (FontRenderer.h); `UI_BIG_CHAR_HEIGHT=40` — не-CS16CLIENT ветка.
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;

// ---------------------------------------------------------------------------
// dedup: константы из keydefs.h / Utils.h / BaseMenu.h / BaseMenu.cpp
// ---------------------------------------------------------------------------

/// `K_ENTER` (engine/keydefs.h).
pub const K_ENTER: i32 = 13;
/// `K_KP_ENTER`.
pub const K_KP_ENTER: i32 = 169;
/// `K_MOUSE1`.
pub const K_MOUSE1: i32 = 241;
/// `K_A_BUTTON = K_AUX1` (FWGS-расширение; без `XASH_DISABLE_FWGS_EXTENSIONS`).
pub const K_A_BUTTON: i32 = 207;

/// `UI::Key::IsEnter` (Utils.h).
pub fn is_enter(key: i32) -> bool {
    matches!(key, K_ENTER | K_KP_ENTER | K_A_BUTTON)
}
/// `UI::Key::IsLeftMouse` (Utils.h).
pub fn is_left_mouse(key: i32) -> bool {
    key == K_MOUSE1
}

/// `UI_PULSE_DIVISOR` (BaseMenu.h).
pub const UI_PULSE_DIVISOR: f32 = 75.0;

/// `uiColorWhite` (BaseMenu.cpp): 255,255,255,255.
pub const UI_COLOR_WHITE: u32 = 0xFFFF_FFFF;
/// `uiColorDkGrey` (BaseMenu.cpp): значение `0x80404040` как в оригинале.
pub const UI_COLOR_DK_GREY: u32 = 0x8040_4040;

/// `uiSoundLaunch`, не-CS16CLIENT сборка (BaseMenu.cpp).
pub const UI_SOUND_LAUNCH: &str = "media/launch_select2.wav";
/// `uiSoundLaunch`, CS16CLIENT сборка (BaseMenu.cpp).
pub const UI_SOUND_LAUNCH_CS16: &str = "sound/UI/buttonclickrelease.wav";

/// `PackAlpha(ulRGB, ulAlpha) = ulRGB | (ulAlpha << 24)` (Utils.h), verbatim:
/// старые биты альфы НЕ очищаются (OR), как в C++.
pub const fn pack_alpha(ul_rgb: u32, ul_alpha: u32) -> u32 {
    ul_rgb | (ul_alpha << 24)
}

/// `QM_LEFT` (Primitive.h, `ETextAlignment`) — для CS16CLIENT-ветки баннера.
pub const QM_LEFT: u32 = BIT(2);
/// `ETF_SHADOW` (BaseMenu.h).
pub const ETF_SHADOW: u32 = BIT(1);
/// `ETF_NOSIZELIMIT` (BaseMenu.h).
pub const ETF_NOSIZELIMIT: u32 = BIT(2);

// ---------------------------------------------------------------------------
// Трейты окружения: UI_DrawPic/UI_FillRect/UI_DrawString, EngFuncs, uiStatic,
// CalcPosition/CalcSizes (Framework) и статики CMenuPicButton.
// Реализации при интеграции даёт движковый/фреймворк-крейт (dedup).
// ---------------------------------------------------------------------------

/// Рендер + engine-окружение `CMenuBitmap` / `CMenuBannerBitmap`.
pub trait BitmapEnv {
    /// `UI_FillRect(pos, size, color)`.
    fn fill_rect(&mut self, pos: Point, size: Size, color: u32);
    /// `UI_DrawPic(pos, size, color, pic, renderMode)`. `pic = None`
    /// соответствует NULL в C++ (pressed/focus-пикчи могут быть не заданы).
    fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: Option<&str>, mode: ERenderMode);
    /// `UI_DrawString(font, pos, size, text, color, charH, justify, flags)` —
    /// только CS16CLIENT-ветка баннера.
    fn draw_string(&mut self, font: HFont, pos: Point, size: Size, text: &str, color: u32, char_h: i32, justify: u32, flags: u32);
    /// `EngFuncs::PlayLocalSound(name)` (гейт `QMF_SILENT` — в `CMenuBitmap`).
    fn play_local_sound(&mut self, name: &str);
    /// `uiStatic.realTime`.
    fn real_time(&self) -> i32;
    /// `uiStatic.xOffset` / `uiStatic.yOffset`.
    fn x_offset(&self) -> i32;
    fn y_offset(&self) -> i32;
    /// `uiStatic.hBigFont`.
    fn h_big_font(&self) -> HFont;
    /// `uiPromptTextColor` / `uiPromptFocusColor` / `uiInputFgColor`
    /// (дефолты `CMenuBaseItem::VidInit`).
    fn prompt_text_color(&self) -> u32;
    fn prompt_focus_color(&self) -> u32;
    fn input_fg_color(&self) -> u32;
    /// `EngFuncs::PIC_Load(pic)`; `None` <=> `NULL`/0 в C++.
    fn pic_load(&mut self, pic: &str) -> Option<HImage>;
    /// `EngFuncs::PIC_Size(hPic)`.
    fn pic_size(&self, pic: HImage) -> Size;
    /// `CMenuBaseItem::CalcPosition` (тела — Framework, другой батч).
    fn calc_position(&mut self, item: &mut MenuBitmap);
    /// `CMenuBaseItem::CalcSizes` (тела — Framework, другой батч).
    fn calc_sizes(&mut self, item: &mut MenuBitmap);
}

/// Статики `CMenuPicButton`, нужные баннеру.
pub trait PicButtonEnv {
    /// `CMenuPicButton::GetTitleTransFraction()`.
    fn title_trans_fraction(&self) -> f32;
    /// `CMenuPicButton::GetLastButtonText()` (CS16CLIENT-ветка);
    /// `String` — клон, чтобы не держать borrow на время `draw_string`.
    fn last_button_text(&self) -> Option<String>;
    /// `CMenuPicButton::SetupTitleQuadForLast(x, y, w, h)`.
    fn setup_title_quad_for_last(&mut self, x: i32, y: i32, w: i32, h: i32);
    /// `CMenuPicButton::SetTransPicForLast(pic)`; `None` <=> 0.
    fn set_trans_pic_for_last(&mut self, pic: Option<HImage>);
}

// ---------------------------------------------------------------------------
// CMenuBitmap
// ---------------------------------------------------------------------------

/// `CMenuBitmap : CMenuBaseItem`. Поля базового item'а — подмножество
/// `CMenuBaseItem` (BaseItem.h), реально используемое Bitmap (+ holдеры
/// для `SetCharSize`/дефолтов `VidInit`); остальные методы базового класса
/// (Think/Char/KeyValueData/...) здесь не портируются.
pub struct MenuBitmap {
    // --- подмножество CMenuBaseItem ---
    pub i_flags: u32,
    /// `pos` (нескейленная координата; `SetCoord`).
    pub pos: Point,
    /// `size` (нескейленный размер; `SetSize`).
    pub size: Size,
    /// `charSize` (высота символа из `SetCharSize`).
    pub char_size: i32,
    /// `font` (`HFont = fs + 1`).
    pub font: HFont,
    pub color_base: CColor,
    pub color_focus: CColor,
    pub color_stroke: CColor,
    pub focus_animation: EFocusAnimation,
    /// `m_bPressed` (protected в C++).
    pub pressed: bool,
    /// `m_scPos` (скейленная позиция, ставит `CalcPosition`).
    pub sc_pos: Point,
    /// `m_scSize` (скейленный размер, ставит `CalcSizes`).
    pub sc_size: Size,
    /// `m_scChSize`.
    pub sc_ch_size: i32,

    // --- собственные поля CMenuBitmap (Bitmap.h) ---
    /// `szPic` (NULL = None).
    pub sz_pic: Option<String>,
    pub render_mode: ERenderMode,
    /// `szFocusPic` (NULL = None).
    pub sz_focus_pic: Option<String>,
    pub focus_render_mode: ERenderMode,
    /// `szPressPic` (NULL = None).
    pub sz_press_pic: Option<String>,
    pub press_render_mode: ERenderMode,
}

impl Default for MenuBitmap {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuBitmap {
    /// `CMenuBitmap::CMenuBitmap()`: `BaseClass()`, `SetPicture(NULL)`,
    /// `SetRenderMode(QM_DRAWNORMAL)`.
    /// Конструктор базового item'а (BaseItem.cpp): имя "", `SetCharSize`
    /// по умолчанию (QM_DEFAULTFONT), rect (0,0,0,0), флаги 0,
    /// `eFocusAnimation = QM_NOFOCUSANIMATION`.
    pub fn new() -> Self {
        let mut item = Self {
            i_flags: 0,
            pos: Point::new(0, 0),
            size: Size::new(0, 0),
            char_size: 0,
            font: 0,
            color_base: CColor::new(),
            color_focus: CColor::new(),
            color_stroke: CColor::new(),
            focus_animation: EFocusAnimation::QM_NOFOCUSANIMATION,
            pressed: false,
            sc_pos: Point::new(0, 0),
            sc_size: Size::new(0, 0),
            sc_ch_size: 0,
            sz_pic: None,
            render_mode: ERenderMode::QM_DRAWNORMAL,
            sz_focus_pic: None,
            focus_render_mode: ERenderMode::QM_DRAWNORMAL,
            sz_press_pic: None,
            press_render_mode: ERenderMode::QM_DRAWNORMAL,
        };
        item.set_char_size(EFontSizes::QM_DEFAULTFONT);
        item.set_picture(None, None, None);
        item.set_render_mode(
            ERenderMode::QM_DRAWNORMAL,
            ERenderMode::QM_DRAWNORMAL,
            ERenderMode::QM_DRAWNORMAL,
        );
        item
    }

    /// `SetPicture(pic, focusPic = NULL, pressPic = NULL)` (Bitmap.h).
    /// В C++ — голые указатели без копирования; здесь владение `String`.
    pub fn set_picture(&mut self, pic: Option<&str>, focus_pic: Option<&str>, press_pic: Option<&str>) {
        self.sz_pic = pic.map(str::to_owned);
        self.sz_focus_pic = focus_pic.map(str::to_owned);
        self.sz_press_pic = press_pic.map(str::to_owned);
    }

    /// `SetRenderMode(renderMode, focusRenderMode = QM_DRAWNORMAL,
    /// pressRenderMode = QM_DRAWNORMAL)` (Bitmap.h). В Rust дефолты
    /// параметрами не выражаются — передавайте все три явно.
    pub fn set_render_mode(&mut self, render_mode: ERenderMode, focus_render_mode: ERenderMode, press_render_mode: ERenderMode) {
        self.render_mode = render_mode;
        self.focus_render_mode = focus_render_mode;
        self.press_render_mode = press_render_mode;
    }

    /// `SetCoord/SetSize/SetRect` (BaseItem.h, инлайн).
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.set_coord(x, y);
        self.set_size(w, h);
    }

    /// `SetCharSize(fs)` (BaseItem.cpp): `font = fs + 1`, высота по размеру.
    /// Ветки `QM_LIGHTBLUR/QM_HEAVYBLUR` (только при
    /// `MAINUI_RENDER_PICBUTTON_TEXT`) не портируются — enum'а нет.
    pub fn set_char_size(&mut self, fs: EFontSizes) {
        self.font = fs.as_i32() + 1;
        self.char_size = match fs {
            EFontSizes::QM_DEFAULTFONT | EFontSizes::QM_BOLDFONT => UI_MED_CHAR_HEIGHT,
            EFontSizes::QM_SMALLFONT => UI_SMALL_CHAR_HEIGHT,
            EFontSizes::QM_BIGFONT => UI_BIG_CHAR_HEIGHT,
        };
    }

    /// `IsPressed()` (BaseItem.h).
    pub fn is_pressed(&self) -> bool {
        self.pressed
    }

    /// Видимая часть `CMenuBaseItem::_Event`: `QM_PRESSED` ставит
    /// `m_bPressed = true` и зовёт `onPressed`. Колбэк `onPressed`
    /// (CEventCallback) здесь НЕ хранится/не вызывается — NEEDS в SUMMARY.
    pub fn event(&mut self, ev: MenuEvent) {
        match ev {
            MenuEvent::QM_PRESSED => {
                self.pressed = true;
            }
            _ => {}
        }
    }

    /// `PlayLocalSound(name)` (BaseItem.h инлайн): гейт `QMF_SILENT`.
    pub fn play_local_sound<E: BitmapEnv>(&self, env: &mut E, name: &str) {
        if self.i_flags & QMF_SILENT != 0 {
            return;
        }
        env.play_local_sound(name);
    }

    /// `CMenuBitmap::VidInit`:
    /// ```text
    /// colorBase.SetDefault(uiColorWhite); colorFocus.SetDefault(uiColorWhite);
    /// BaseClass::VidInit();  // CalcPosition(); CalcSizes();
    ///                        // color*.SetDefault(prompt...);
    /// if (!szFocusPic) szFocusPic = szPic;
    /// ```
    pub fn vid_init<E: BitmapEnv>(&mut self, env: &mut E) {
        self.color_base.set_default(UI_COLOR_WHITE);
        self.color_focus.set_default(UI_COLOR_WHITE);

        env.calc_position(self);
        env.calc_sizes(self);
        self.color_base.set_default(env.prompt_text_color());
        self.color_focus.set_default(env.prompt_focus_color());
        self.color_stroke.set_default(env.input_fg_color());

        if self.sz_focus_pic.is_none() {
            self.sz_focus_pic = self.sz_pic.clone();
        }
    }

    /// `CMenuBitmap::KeyUp(key)` (verbatim): звук `uiSoundLaunch` + `_Event`
    /// только на enter (и не `QMF_MOUSEONLY`) либо левую мышь при
    /// `QMF_HASMOUSEFOCUS`. Возврат — «звук назначен», даже если `QMF_SILENT`
    /// заглушил фактическое воспроизведение.
    pub fn key_up<E: BitmapEnv>(&mut self, key: i32, env: &mut E) -> bool {
        let mut sound: Option<&str> = None;
        if is_enter(key) && (self.i_flags & QMF_MOUSEONLY) == 0 {
            sound = Some(UI_SOUND_LAUNCH);
        } else if is_left_mouse(key) && (self.i_flags & QMF_HASMOUSEFOCUS) != 0 {
            sound = Some(UI_SOUND_LAUNCH);
        }
        if let Some(sound) = sound {
            self.event(MenuEvent::QM_PRESSED);
            self.play_local_sound(env, sound);
        }
        sound.is_some()
    }

    /// `CMenuBitmap::KeyDown(key)` (verbatim): та же проверка, `_Event`
    /// без звука. Звука/окружения не требует.
    pub fn key_down(&mut self, key: i32) -> bool {
        let mut handled = false;
        if is_enter(key) && (self.i_flags & QMF_MOUSEONLY) == 0 {
            handled = true;
        } else if is_left_mouse(key) && (self.i_flags & QMF_HASMOUSEFOCUS) != 0 {
            handled = true;
        }
        if handled {
            self.event(MenuEvent::QM_PRESSED);
        }
        handled
    }

    /// `CMenuBitmap::Draw()` (verbatim, включая fallthrough после pressed).
    ///
    /// `is_at_cursor` — результат `this == m_pParent->ItemAtCursor()`:
    /// родитель считает вызывающий (ItemsHolder — другой батч). В C++
    /// `m_pParent` разыменовывается без проверки на этом месте — NULL там UB;
    /// в Rust вызывающий обязан передать осмысленное значение.
    pub fn draw<E: BitmapEnv>(&self, env: &mut E, is_at_cursor: bool) {
        let Some(pic) = self.sz_pic.as_deref() else {
            env.fill_rect(self.sc_pos, self.sc_size, self.color_base.value());
            return;
        };

        if (self.i_flags & QMF_GRAYED) != 0 {
            env.draw_pic(self.sc_pos, self.sc_size, UI_COLOR_DK_GREY, Some(pic), self.render_mode);
            return;
        }

        if (self.i_flags & QMF_MOUSEONLY) != 0 && (self.i_flags & QMF_HASMOUSEFOCUS) == 0 {
            env.draw_pic(self.sc_pos, self.sc_size, self.color_base.value(), Some(pic), self.render_mode);
            return;
        }

        if !is_at_cursor {
            env.draw_pic(self.sc_pos, self.sc_size, self.color_base.value(), Some(pic), self.render_mode);
            return;
        }

        if self.pressed {
            env.draw_pic(
                self.sc_pos,
                self.sc_size,
                self.color_base.value(),
                self.sz_press_pic.as_deref(),
                self.press_render_mode,
            );
        }

        match self.focus_animation {
            EFocusAnimation::QM_HIGHLIGHTIFFOCUS => {
                env.draw_pic(
                    self.sc_pos,
                    self.sc_size,
                    self.color_base.value(),
                    self.sz_focus_pic.as_deref(),
                    self.focus_render_mode,
                );
            }
            EFocusAnimation::QM_PULSEIFFOCUS => {
                // C++: PackAlpha(colorBase,
                //   255 * (0.5 + 0.5 * sin((float)realTime / UI_PULSE_DIVISOR)))
                // Аргумент float-аргумент деления затем промоутится в double
                // для sin() — повторено в Rust. Приведение double->unsigned в
                // C++ — усечение к нулю; `as u32` в Rust то же (при значении
                // вне диапазона было бы UB, здесь диапазон [0,255]).
                let alpha = (255.0
                    * (0.5 + 0.5 * ((env.real_time() as f32 / UI_PULSE_DIVISOR) as f64).sin())) as u32;
                let color = pack_alpha(self.color_base.value(), alpha);
                env.draw_pic(
                    self.sc_pos,
                    self.sc_size,
                    color,
                    self.sz_focus_pic.as_deref(),
                    self.focus_render_mode,
                );
            }
            _ => {
                env.draw_pic(self.sc_pos, self.sc_size, self.color_base.value(), Some(pic), self.render_mode);
            }
        }
    }

    // C++-имена (алиасы для 1:1 читаемости с оригиналом).
    #[allow(non_snake_case)]
    pub fn SetPicture(&mut self, pic: Option<&str>, focus_pic: Option<&str>, press_pic: Option<&str>) {
        self.set_picture(pic, focus_pic, press_pic)
    }
    #[allow(non_snake_case)]
    pub fn SetRenderMode(&mut self, m: ERenderMode, f: ERenderMode, p: ERenderMode) {
        self.set_render_mode(m, f, p)
    }
    #[allow(non_snake_case)]
    pub fn VidInit<E: BitmapEnv>(&mut self, env: &mut E) {
        self.vid_init(env)
    }
    #[allow(non_snake_case)]
    pub fn KeyUp<E: BitmapEnv>(&mut self, key: i32, env: &mut E) -> bool {
        self.key_up(key, env)
    }
    #[allow(non_snake_case)]
    pub fn KeyDown(&mut self, key: i32) -> bool {
        self.key_down(key)
    }
    #[allow(non_snake_case)]
    pub fn Draw<E: BitmapEnv>(&self, env: &mut E, is_at_cursor: bool) {
        self.draw(env, is_at_cursor)
    }
}

// ---------------------------------------------------------------------------
// CMenuBannerBitmap
// ---------------------------------------------------------------------------

/// `UI_BANNER_POSX` (Bitmap.h).
pub const UI_BANNER_POSX: i32 = 72;
/// `UI_BANNER_POSY`.
pub const UI_BANNER_POSY: i32 = 72;
/// `UI_BANNER_WIDTH`.
pub const UI_BANNER_WIDTH: i32 = 736;
/// `UI_BANNER_HEIGHT`.
pub const UI_BANNER_HEIGHT: i32 = 128;

/// `CMenuBannerBitmap : CMenuBitmap` (наследование через `Deref` к `inner`).
pub struct MenuBannerBitmap {
    pub inner: MenuBitmap,
}

impl Default for MenuBannerBitmap {
    fn default() -> Self {
        Self::new()
    }
}

impl Deref for MenuBannerBitmap {
    type Target = MenuBitmap;
    fn deref(&self) -> &MenuBitmap {
        &self.inner
    }
}
impl DerefMut for MenuBannerBitmap {
    fn deref_mut(&mut self) -> &mut MenuBitmap {
        &mut self.inner
    }
}

impl MenuBannerBitmap {
    /// Конструктор (Bitmap.h): `BaseClass()`, `iFlags = QMF_INACTIVE`,
    /// `SetCharSize(QM_BIGFONT)`, `SetRect(72,72,736,128)`,
    /// `SetRenderMode(QM_DRAWADDITIVE)`.
    pub fn new() -> Self {
        let mut inner = MenuBitmap::new();
        inner.i_flags = QMF_INACTIVE;
        inner.set_char_size(EFontSizes::QM_BIGFONT);
        inner.set_rect(UI_BANNER_POSX, UI_BANNER_POSY, UI_BANNER_WIDTH, UI_BANNER_HEIGHT);
        inner.set_render_mode(
            ERenderMode::QM_DRAWADDITIVE,
            ERenderMode::QM_DRAWNORMAL,
            ERenderMode::QM_DRAWNORMAL,
        );
        Self { inner }
    }

    /// `SetInactive(bool)` — override в Bitmap.h пустой (no-op): баннер
    /// нельзя активировать/деактивировать этим методом, verbatim.
    pub fn set_inactive(&mut self, _visible: bool) {}
    /// `ToggleInactive()` — пустой override, verbatim.
    pub fn toggle_inactive(&mut self) {}

    /// `CMenuBannerBitmap::Draw`, ветка без `CS16CLIENT` (дефолтная сборка;
    /// `TA_ALT_MODE` не определён — его ранний `return` не эмулируется):
    /// ```text
    /// window = parent->IsWindow() ? (BaseWindow*)parent : NULL
    /// if (GetTitleTransFraction() < 1.0) return;
    /// if (window && window->IsRoot() && window->eTransitionType == ANIM_OUT) return;
    /// BaseClass::Draw();
    /// ```
    /// `parent = None` соответствует отсутствию родителя (в C++ там
    /// разыменование NULL — UB); `is_window = false` — родитель не окно.
    pub fn draw<E: BitmapEnv + PicButtonEnv>(&self, env: &mut E, parent: Option<&ParentWindowInfo>, is_at_cursor: bool) {
        let window = parent.filter(|p| p.is_window);
        if env.title_trans_fraction() < 1.0 {
            return;
        }
        if let Some(w) = window {
            if w.is_root && w.transition == EAnimation::ANIM_OUT {
                return;
            }
        }
        self.inner.draw(env, is_at_cursor);
    }

    /// `CMenuBannerBitmap::Draw`, ветка `CS16CLIENT`:
    /// `text = GetLastButtonText(); if (!text) return;`
    /// `UI_DrawString(hBigFont, m_scPos, m_scSize, text, uiPromptTextColor,
    /// m_scChSize, QM_LEFT, ETF_SHADOW | ETF_NOSIZELIMIT)`.
    pub fn draw_cs16client<E: BitmapEnv + PicButtonEnv>(&self, env: &mut E) {
        let Some(text) = env.last_button_text() else {
            return;
        };
        let font = env.h_big_font();
        let color = env.prompt_text_color();
        env.draw_string(
            font,
            self.inner.sc_pos,
            self.inner.sc_size,
            &text,
            color,
            self.inner.sc_ch_size,
            QM_LEFT,
            ETF_SHADOW | ETF_NOSIZELIMIT,
        );
    }

    /// `CMenuBannerBitmap::VidInit`, ветка без `CS16CLIENT`:
    /// `BaseClass::VidInit()`; нет пикчи/`PIC_Load` fail — выход;
    /// `factor = m_scSize.h / sz.h; m_scSize.w = sz.w * factor;`
    /// `SetupTitleQuadForLast(xOffset+pos.x, yOffset+pos.y, m_scSize.w, m_scSize.h)`;
    /// при `TA_ALT_MODE2 && !TA_ALT_MODE` (дефолт PicButton.h) — повторный
    /// `PIC_Load(szPic)` и `SetTransPicForLast(...)`.
    /// Деление float 0.0 в C++ — UB/Inf; в Rust f32 даёт inf и `as i32`
    /// насыщается — вызывающий с `sz.h == 0` получит насыщенное значение.
    pub fn vid_init<E: BitmapEnv + PicButtonEnv>(&mut self, env: &mut E) {
        self.inner.vid_init(env);

        let Some(pic) = self.inner.sz_pic.clone() else {
            return;
        };
        let Some(h_pic) = env.pic_load(&pic) else {
            return;
        };
        let sz = env.pic_size(h_pic);
        let factor = self.inner.sc_size.h as f32 / sz.h as f32;
        self.inner.sc_size.w = (sz.w as f32 * factor) as i32;

        let x = env.x_offset() + self.inner.pos.x;
        let y = env.y_offset() + self.inner.pos.y;
        let (w, h) = (self.inner.sc_size.w, self.inner.sc_size.h);
        env.setup_title_quad_for_last(x, y, w, h);

        // TA_ALT_MODE2 && !TA_ALT_MODE: вторая загрузка той же пикчи.
        let trans_pic = env.pic_load(&pic);
        env.set_trans_pic_for_last(trans_pic);
    }

    /// `CMenuBannerBitmap::VidInit`, ветка `CS16CLIENT`: только
    /// `BaseClass::VidInit()` (вся логика с PIC_* внутри `#ifndef CS16CLIENT`).
    pub fn vid_init_cs16client<E: BitmapEnv>(&mut self, env: &mut E) {
        self.inner.vid_init(env);
    }

    #[allow(non_snake_case)]
    pub fn Draw<E: BitmapEnv + PicButtonEnv>(&self, env: &mut E, parent: Option<&ParentWindowInfo>, is_at_cursor: bool) {
        self.draw(env, parent, is_at_cursor)
    }
    #[allow(non_snake_case)]
    pub fn VidInit<E: BitmapEnv + PicButtonEnv>(&mut self, env: &mut E) {
        self.vid_init(env)
    }
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockEnv {
        calls: Vec<String>,
        real_time: i32,
        trans_fraction: f32,
        last_text: Option<String>,
        pic_present: bool,
        pic_size: Size,
        prompt_text_color: u32,
        prompt_focus_color: u32,
        input_fg_color: u32,
        x_offset: i32,
        y_offset: i32,
    }

    impl MockEnv {
        fn new() -> Self {
            Self {
                trans_fraction: 1.0,
                pic_present: true,
                pic_size: Size::new(100, 50),
                prompt_text_color: 0xFFF0B418,
                prompt_focus_color: 0xFFFFFF00,
                input_fg_color: 0xFF555555,
                ..Default::default()
            }
        }
        fn count(&self, prefix: &str) -> usize {
            self.calls.iter().filter(|c| c.starts_with(prefix)).count()
        }
    }

    impl BitmapEnv for MockEnv {
        fn fill_rect(&mut self, pos: Point, size: Size, color: u32) {
            self.calls.push(format!("fill_rect:{},{},{}x{},#{:08x}", pos.x, pos.y, size.w, size.h, color));
        }
        fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: Option<&str>, mode: ERenderMode) {
            self.calls.push(format!(
                "draw_pic:{},{},{}x{},#{:08x},{:?},{:?}",
                pos.x, pos.y, size.w, size.h, color, pic, mode
            ));
        }
        fn draw_string(&mut self, font: HFont, pos: Point, size: Size, text: &str, color: u32, char_h: i32, justify: u32, flags: u32) {
            self.calls.push(format!(
                "draw_string:f{},{}x{},h{}:#{:08x}:{}:{}:{}",
                font, size.w, size.h, char_h, color, text, justify, flags
            ));
            let _ = pos;
        }
        fn play_local_sound(&mut self, name: &str) {
            self.calls.push(format!("sound:{}", name));
        }
        fn real_time(&self) -> i32 {
            self.real_time
        }
        fn x_offset(&self) -> i32 {
            self.x_offset
        }
        fn y_offset(&self) -> i32 {
            self.y_offset
        }
        fn h_big_font(&self) -> HFont {
            7
        }
        fn prompt_text_color(&self) -> u32 {
            self.prompt_text_color
        }
        fn prompt_focus_color(&self) -> u32 {
            self.prompt_focus_color
        }
        fn input_fg_color(&self) -> u32 {
            self.input_fg_color
        }
        fn pic_load(&mut self, pic: &str) -> Option<HImage> {
            self.calls.push(format!("pic_load:{}", pic));
            if self.pic_present {
                Some(42)
            } else {
                None
            }
        }
        fn pic_size(&self, pic: HImage) -> Size {
            let _ = pic;
            self.pic_size
        }
        fn calc_position(&mut self, item: &mut MenuBitmap) {
            item.sc_pos = item.pos;
            item.sc_ch_size = item.char_size;
        }
        fn calc_sizes(&mut self, item: &mut MenuBitmap) {
            item.sc_size = item.size;
        }
    }

    impl PicButtonEnv for MockEnv {
        fn title_trans_fraction(&self) -> f32 {
            self.trans_fraction
        }
        fn last_button_text(&self) -> Option<String> {
            self.last_text.clone()
        }
        fn setup_title_quad_for_last(&mut self, x: i32, y: i32, w: i32, h: i32) {
            self.calls.push(format!("title_quad:{},{},{}x{}", x, y, w, h));
        }
        fn set_trans_pic_for_last(&mut self, pic: Option<HImage>) {
            self.calls.push(format!("trans_pic:{:?}", pic));
        }
    }

    fn bitmap_with_pic() -> MenuBitmap {
        let mut b = MenuBitmap::new();
        b.set_picture(Some("gfx/a.bmp"), Some("gfx/af.bmp"), Some("gfx/ap.bmp"));
        b.set_rect(10, 20, 30, 40);
        b
    }

    #[test]
    fn ctor_defaults() {
        let b = MenuBitmap::new();
        assert_eq!(b.sz_pic, None);
        assert_eq!(b.sz_focus_pic, None);
        assert_eq!(b.sz_press_pic, None);
        assert_eq!(b.render_mode, ERenderMode::QM_DRAWNORMAL);
        assert_eq!(b.focus_render_mode, ERenderMode::QM_DRAWNORMAL);
        assert_eq!(b.press_render_mode, ERenderMode::QM_DRAWNORMAL);
        assert_eq!(b.i_flags, 0);
        assert!(!b.is_pressed());
        assert_eq!(b.focus_animation, EFocusAnimation::QM_NOFOCUSANIMATION);
        // BaseItem ctor: QM_DEFAULTFONT => font=1, med height.
        assert_eq!(b.font, 1);
        assert_eq!(b.char_size, UI_MED_CHAR_HEIGHT);
    }

    #[test]
    fn vid_init_white_wins_and_focus_fallback() {
        let mut env = MockEnv::new();
        let mut b = MenuBitmap::new();
        b.set_picture(Some("gfx/a.bmp"), None, None);
        b.vid_init(&mut env);
        // SetDefault(white) до BaseClass::VidInit => prompt-цвета не применяются.
        assert_eq!(b.color_base.value(), UI_COLOR_WHITE);
        assert_eq!(b.color_focus.value(), UI_COLOR_WHITE);
        assert_eq!(b.color_stroke.value(), 0xFF555555); // base VidInit default
        assert_eq!(b.sz_focus_pic.as_deref(), Some("gfx/a.bmp"));

        // Уже выставленный цвет не перезаписывается.
        let mut b2 = MenuBitmap::new();
        b2.color_base.set(0x00112233);
        b2.vid_init(&mut env);
        assert_eq!(b2.color_base.value(), 0x00112233);
        // szPic = None => szFocusPic остаётся None.
        assert_eq!(b2.sz_focus_pic, None);
    }

    #[test]
    fn key_down_up_gating() {
        let mut env = MockEnv::new();
        let mut b = bitmap_with_pic();

        assert!(b.key_down(K_ENTER));
        assert!(b.is_pressed());
        b.pressed = false;
        assert!(b.key_down(K_KP_ENTER));
        assert!(b.key_down(K_A_BUTTON));
        assert!(!b.key_down(65)); // 'a'
        assert!(!b.key_down(K_MOUSE1)); // без HASMOUSEFOCUS

        b.i_flags |= QMF_HASMOUSEFOCUS;
        assert!(b.key_down(K_MOUSE1));

        b.i_flags |= QMF_MOUSEONLY;
        b.pressed = false;
        assert!(!b.key_down(K_ENTER)); // mouseonly глушит enter
        assert!(b.key_down(K_MOUSE1));
        assert_eq!(env.count("sound:"), 0); // KeyDown звука нет никогда

        assert!(b.key_up(K_MOUSE1, &mut env));
        assert_eq!(env.count(&format!("sound:{}", UI_SOUND_LAUNCH)), 1);
        assert!(!b.key_up(65, &mut env));

        // QMF_SILENT: KeyUp всё равно true, но звука нет.
        b.i_flags |= QMF_SILENT;
        assert!(b.key_up(K_MOUSE1, &mut env));
        assert_eq!(env.count("sound:"), 1);
    }

    #[test]
    fn draw_no_pic_fill_rect() {
        let mut env = MockEnv::new();
        let mut b = MenuBitmap::new();
        b.set_rect(1, 2, 3, 4);
        b.vid_init(&mut env);
        env.calls.clear();
        b.draw(&mut env, true);
        assert_eq!(env.calls.len(), 1);
        assert!(env.calls[0].starts_with("fill_rect:1,2,3x4,#ffffffff"), "{}", env.calls[0]);
    }

    #[test]
    fn draw_grayed_mouseonly_notcursor() {
        let mut env = MockEnv::new();
        let mut b = bitmap_with_pic();
        b.vid_init(&mut env);
        b.color_base.set(0xFF112233);

        // Grayed: dk grey + render_mode, одна отрисовка.
        b.i_flags |= QMF_GRAYED;
        b.render_mode = ERenderMode::QM_DRAWTRANS;
        env.calls.clear();
        b.draw(&mut env, true);
        assert_eq!(env.calls.len(), 1);
        assert!(env.calls[0].contains("#80404040"), "{}", env.calls[0]);
        assert!(env.calls[0].contains("QM_DRAWTRANS"), "{}", env.calls[0]);

        // Mouseonly без mousefocus: colorBase, даже под курсором.
        b.i_flags = QMF_MOUSEONLY;
        env.calls.clear();
        b.draw(&mut env, true);
        assert_eq!(env.calls.len(), 1);
        assert!(env.calls[0].contains("#ff112233"), "{}", env.calls[0]);

        // Не под курсором: colorBase.
        b.i_flags = 0;
        env.calls.clear();
        b.draw(&mut env, false);
        assert_eq!(env.calls.len(), 1);
        assert!(env.calls[0].contains("Some(\"gfx/a.bmp\")"), "{}", env.calls[0]);
    }

    #[test]
    fn draw_focus_highlight_and_pressed_fallthrough() {
        let mut env = MockEnv::new();
        let mut b = bitmap_with_pic();
        b.vid_init(&mut env);
        b.focus_animation = EFocusAnimation::QM_HIGHLIGHTIFFOCUS;
        b.focus_render_mode = ERenderMode::QM_DRAWADDITIVE;
        b.press_render_mode = ERenderMode::QM_DRAWHOLES;

        // Под курсором, не нажат: только focus-пикча.
        env.calls.clear();
        b.draw(&mut env, true);
        assert_eq!(env.calls.len(), 1);
        assert!(env.calls[0].contains("Some(\"gfx/af.bmp\")"), "{}", env.calls[0]);
        assert!(env.calls[0].contains("QM_DRAWADDITIVE"), "{}", env.calls[0]);

        // Нажат: pressed-пикча И поверх focus (fallthrough, без return).
        b.pressed = true;
        env.calls.clear();
        b.draw(&mut env, true);
        assert_eq!(env.calls.len(), 2);
        assert!(env.calls[0].contains("Some(\"gfx/ap.bmp\")"), "{}", env.calls[0]);
        assert!(env.calls[1].contains("Some(\"gfx/af.bmp\")"), "{}", env.calls[1]);
    }

    #[test]
    fn draw_pulse_alpha() {
        let mut env = MockEnv::new();
        env.real_time = 0; // sin(0)=0 => alpha = (255*0.5) as u32 = 127
        let mut b = bitmap_with_pic();
        b.vid_init(&mut env);
        b.color_base.set(0x00112233); // альфа 0: PackAlpha(OR) виден полностью
        b.focus_animation = EFocusAnimation::QM_PULSEIFFOCUS;
        env.calls.clear();
        b.draw(&mut env, true);
        assert_eq!(env.calls.len(), 1);
        assert!(env.calls[0].contains("#7f112233"), "payload: {}", env.calls[0]);

        // С белым colorBase (alpha=0xFF) OR в PackAlpha не меняет альфу —
        // баг оригинала сохранён verbatim.
        b.color_base.set(UI_COLOR_WHITE);
        env.calls.clear();
        b.draw(&mut env, true);
        assert!(env.calls[0].contains("#ffffffff"), "{}", env.calls[0]);
    }

    #[test]
    fn draw_focus_none_pic_passes_none() {
        // VidInit не вызывался: szFocusPic = None, как NULL в C++.
        let mut env = MockEnv::new();
        let mut b = MenuBitmap::new();
        b.set_picture(Some("gfx/a.bmp"), None, None);
        b.focus_animation = EFocusAnimation::QM_HIGHLIGHTIFFOCUS;
        b.draw(&mut env, true);
        assert_eq!(env.calls.len(), 1);
        assert!(env.calls[0].contains("None"), "{}", env.calls[0]);
    }

    #[test]
    fn banner_ctor_and_noop_inactive() {
        let mut banner = MenuBannerBitmap::new();
        assert_eq!(banner.i_flags, QMF_INACTIVE);
        assert_eq!(banner.pos, Point::new(72, 72));
        assert_eq!(banner.size, Size::new(736, 128));
        assert_eq!(banner.render_mode, ERenderMode::QM_DRAWADDITIVE);
        assert_eq!(banner.focus_render_mode, ERenderMode::QM_DRAWNORMAL);
        assert_eq!(banner.char_size, UI_BIG_CHAR_HEIGHT);
        assert_eq!(banner.font, EFontSizes::QM_BIGFONT.as_i32() + 1);

        banner.set_inactive(false);
        assert_eq!(banner.i_flags, QMF_INACTIVE); // no-op override
        banner.toggle_inactive();
        assert_eq!(banner.i_flags, QMF_INACTIVE);
    }

    #[test]
    fn banner_draw_guards() {
        let mut env = MockEnv::new();
        let mut banner = MenuBannerBitmap::new();
        banner.set_picture(Some("gfx/banner.bmp"), None, None);
        banner.vid_init(&mut env);

        // trans fraction < 1 => ничего.
        env.trans_fraction = 0.5;
        env.calls.clear();
        banner.draw(&mut env, None, true);
        assert_eq!(env.calls.len(), 0);

        // Root window в ANIM_OUT => ничего.
        env.trans_fraction = 1.0;
        let root_out = ParentWindowInfo { is_window: true, is_root: true, transition: EAnimation::ANIM_OUT };
        banner.draw(&mut env, Some(&root_out), true);
        assert_eq!(env.calls.len(), 0);

        // Тот же root, но ANIM_IN => рисуем.
        let root_in = ParentWindowInfo { transition: EAnimation::ANIM_IN, ..root_out };
        banner.draw(&mut env, Some(&root_in), true);
        assert_eq!(env.count("draw_pic:"), 1);

        // Не-окно родитель: window = NULL, рисуем даже если «root/anim_out» в снимке.
        let not_window = ParentWindowInfo { is_window: false, is_root: true, transition: EAnimation::ANIM_OUT };
        env.calls.clear();
        banner.draw(&mut env, Some(&not_window), true);
        assert_eq!(env.count("draw_pic:"), 1);

        // Нет родителя: рисуем (в C++ это UB, в Rust — None-семантика).
        env.calls.clear();
        banner.draw(&mut env, None, true);
        assert_eq!(env.count("draw_pic:"), 1);
    }

    #[test]
    fn banner_vid_init_rescale_and_quad() {
        let mut env = MockEnv::new();
        env.pic_size = Size::new(100, 50);
        env.x_offset = 5;
        env.y_offset = 7;
        let mut banner = MenuBannerBitmap::new();
        banner.set_picture(Some("gfx/banner.bmp"), None, None);
        banner.inner.size = Size::new(736, 128); // size уже из ctor; CalcSizes в моке копирует её в sc_size
        env.calls.clear();
        banner.vid_init(&mut env);
        // factor = 128/50 = 2.56; w = (100*2.56) as i32 = 256
        assert_eq!(banner.sc_size.w, 256);
        assert_eq!(banner.sc_size.h, 128);
        assert_eq!(env.count("pic_load:"), 2); // первая + TA_ALT_MODE2 вторая
        assert!(env.calls.iter().any(|c| c == "title_quad:77,79,256x128"), "{:?}", env.calls);
        assert!(env.calls.iter().any(|c| c == "trans_pic:Some(42)"), "{:?}", env.calls);

        // PIC_Load fail => выход после первой загрузки, quad не ставится.
        let mut env2 = MockEnv::new();
        env2.pic_present = false;
        let mut banner2 = MenuBannerBitmap::new();
        banner2.set_picture(Some("gfx/banner.bmp"), None, None);
        env2.calls.clear();
        banner2.vid_init(&mut env2);
        assert_eq!(env2.count("pic_load:"), 1);
        assert_eq!(env2.count("title_quad:"), 0);
        assert_eq!(env2.count("trans_pic:"), 0);

        // Нет пикчи => сразу выход.
        let mut env3 = MockEnv::new();
        let mut banner3 = MenuBannerBitmap::new();
        banner3.vid_init(&mut env3);
        assert_eq!(env3.count("pic_load:"), 0);
    }

    #[test]
    fn banner_cs16_draw_and_vidinit() {
        let mut env = MockEnv::new();
        let mut banner = MenuBannerBitmap::new();
        banner.set_picture(Some("gfx/banner.bmp"), None, None);
        banner.vid_init_cs16client(&mut env);
        assert_eq!(env.count("pic_load:"), 0); // CS16 VidInit = только база
        assert_eq!(banner.sz_focus_pic.as_deref(), Some("gfx/banner.bmp"));

        // Нет текста последней кнопки => ничего.
        env.calls.clear();
        banner.draw_cs16client(&mut env);
        assert_eq!(env.calls.len(), 0);

        env.last_text = Some("Play".to_string());
        banner.draw_cs16client(&mut env);
        assert_eq!(env.calls.len(), 1);
        // font=7 (mock hBigFont), char_h = sc_ch_size (= big char height после CalcPosition mock'а)
        assert!(
            env.calls[0].starts_with(&format!("draw_string:f7,736x128,h{}:#fff0b418:Play:{}:", UI_BIG_CHAR_HEIGHT, QM_LEFT)),
            "{}",
            env.calls[0]
        );
        assert!(env.calls[0].ends_with(&format!("{}:{}", QM_LEFT, ETF_SHADOW | ETF_NOSIZELIMIT)), "{}", env.calls[0]);
    }

    #[test]
    fn pack_alpha_verbatim_or() {
        assert_eq!(pack_alpha(0x00112233, 127), 0x7F112233);
        assert_eq!(pack_alpha(0xFF112233, 127), 0xFF112233); // OR, не замена
    }
}
