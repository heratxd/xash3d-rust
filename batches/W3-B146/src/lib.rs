//! Порт `xash3d/mainui/controls/Action.{h,cpp}` (48 + 193 строки, GPLv2+):
//! `CMenuAction` — пункт меню «метка с фоном»: нажатие по Enter/левой
//! кнопке мыши, отрисовка текста с фоном-картинкой или заливкой, серый /
//! сфокусированный / пульсирующий режимы, статус-подсказка при `QMF_NOTIFY`.
//!
//! Соответствие C++ -> Rust:
//! - Класс `CMenuAction : public CMenuBaseItem` -> [`MenuAction`]. Поля
//!   базы `CMenuBaseItem`, реально читаемые в `Action.cpp` (`iFlags`,
//!   `size`, `font`, `szName`, `szStatusText`, `colorBase`, `colorFocus`,
//!   `eTextAlignment`, `eFocusAnimation`, `bDrawStroke`, `colorStroke`,
//!   `iStrokeWidth`, `m_scPos`, `m_scSize`, `m_scChSize`, `charSize`),
//!   лежат плоско в этой же структуре (dedup: канонический
//!   `CMenuBaseItem` — отдельный батч, здесь только нужное подмножество).
//! - Перегрузка `SetBackground(const char*, color)` /
//!   `SetBackground(color, focused)` -> [`MenuAction::set_background_pic`] /
//!   [`MenuAction::set_background_fill`] (+ варианты `.._default_*` с
//!   дефолтами C++: `uiColorWhite` и `0`).
//! - `m_pParent->ItemAtCursor()` — в Rust не указатель на родителя, а
//!   параметр `is_item_at_cursor: bool` у [`MenuAction::draw`], который
//!   передаёт вызывающий код (dedup на `CMenuItemsHolder`).
//! - `BaseClass::VidInit()` и `_Event(QM_PRESSED)` / `PlayLocalSound` —
//!   через трейт [`ActionEngine`] (dedup на движок/родителя); сама проверка
//!   `QMF_SILENT` из `CMenuBaseItem::PlayLocalSound` сохранена в
//!   [`MenuAction::play_local_sound`].
//! - Глобалы `uiStatic` / `uiColorHelp` / `uiColorDkGrey` / `uiSoundLaunch`
//!   (мутабельные extern, перечитываются из colors.lst) — структура
//!   [`UiGlobals`], передаётся параметром (dedup).
//!
//! Сохранённые квирки C++:
//! - В `VidInit` картинка перезаписывает ОБА размера, даже если
//!   принудительно пересчитывался только один (Action.cpp:49-51).
//! - Высота текста делится на `scaleX` (не `scaleY`) — Action.cpp:59.
//! - `PackAlpha(colorBase, …)`: старый альфа-канал `colorBase` не
//!   очищается, а OR-ится с новым (Utils.h:102-105).
//! - `m_bLimitBySize` / `bIgnoreColorstring` в C++ конструкторе не
//!   инициализируются (мусор); в Rust — `false` (см. SUMMARY.md).

// ---------------------------------------------------------------------------
// Dedup: минимальные типы, канонические версии — в соседних батчах.
// ---------------------------------------------------------------------------

// dedup wave2: canonical xtypes types (Coord.h / Primitive.h `Point`/`Size`).
pub use xtypes::{Point, Size};

/// C++: `typedef int HFont;` (font/FontRenderer.h) — dedup.
pub type HFont = i32;

/// C++: `typedef int HIMAGE;` (handle картинки, EngFuncs::PIC_Load) — dedup.
pub type HImage = i32;

/// C++: `class CColor` (Color.h) — минимальная версия (dedup,
/// канонический порт — W3-B132): только `rgba` + флаг `init`, `Set`,
/// `SetDefault`, `operator unsigned int`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CColor {
    pub rgba: u32,
    init: bool,
}
impl CColor {
    /// `CColor()`: `rgba = 0`, `init = false`.
    pub const fn new() -> Self {
        Self { rgba: 0, init: false }
    }
    /// `CColor(unsigned int)`: слово как есть, `init` остаётся `false`.
    pub const fn from_rgba(rgba: u32) -> Self {
        Self { rgba, init: false }
    }
    /// `Set(color)`: `rgba = color; init = true;`
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }
    /// `operator=(color)` -> [`set`](Self::set); возвращает присвоенное.
    pub fn assign(&mut self, color: u32) -> u32 {
        self.set(color);
        color
    }
    /// `SetDefault(color)`: [`set`](Self::set) только если не `IsOk()`.
    pub fn set_default(&mut self, color: u32) {
        if !self.is_ok() {
            self.set(color);
        }
    }
    /// `IsOk()`: флаг `init`.
    pub const fn is_ok(&self) -> bool {
        self.init
    }
    /// `operator unsigned int()`.
    pub const fn to_rgba(&self) -> u32 {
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
        Self::from_rgba(rgba)
    }
}
impl From<CColor> for u32 {
    fn from(c: CColor) -> u32 {
        c.rgba
    }
}

// ---------------------------------------------------------------------------
// Dedup: константы Primitive.h / BaseMenu.h / EventSystem.h / keydefs.h.
// ---------------------------------------------------------------------------

/// `QMF_GRAYED = BIT(1)` (Primitive.h:54) — dedup.
pub const QMF_GRAYED: u32 = 1 << 1;
/// `QMF_SILENT = BIT(5)` (Primitive.h:57) — dedup, нужен `PlayLocalSound`.
pub const QMF_SILENT: u32 = 1 << 5;
/// `QMF_DROPSHADOW = BIT(4)` (Primitive.h:56) — dedup.
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// `QMF_HASMOUSEFOCUS = BIT(6)` (Primitive.h:58) — dedup.
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
/// `QMF_MOUSEONLY = BIT(7)` (Primitive.h:59) — dedup.
pub const QMF_MOUSEONLY: u32 = 1 << 7;
/// `QMF_NOTIFY = BIT(9)` (Primitive.h:60) — dedup.
pub const QMF_NOTIFY: u32 = 1 << 9;

/// `ETF_FORCECOL = BIT(0)` (BaseMenu.h:178) — dedup.
pub const ETF_FORCECOL: u32 = 1 << 0;
/// `ETF_SHADOW = BIT(1)` (BaseMenu.h:179) — dedup.
pub const ETF_SHADOW: u32 = 1 << 1;
/// `ETF_NOSIZELIMIT = BIT(2)` (BaseMenu.h:180) — dedup.
pub const ETF_NOSIZELIMIT: u32 = 1 << 2;

/// `QM_PRESSED = 5` (EventSystem.h:67-75: GOTFOCUS=1, LOSTFOCUS,
/// RELEASED, CHANGED, PRESSED) — dedup.
pub const QM_PRESSED: i32 = 5;

/// `UI_PULSE_DIVISOR 75.0f` (BaseMenu.h:33) — dedup.
pub const UI_PULSE_DIVISOR: f32 = 75.0;

/// `uiColorWhite = 0xFFFFFFFF` (BaseMenu.cpp:75) — dedup.
pub const UI_COLOR_WHITE: u32 = 0xFFFF_FFFF;
/// `uiColorDkGrey = 0x80404040` (BaseMenu.cpp:76) — dedup.
pub const UI_COLOR_DK_GREY: u32 = 0x8040_4040;
/// `uiColorHelp = 0xFF7F7F7F` (BaseMenu.cpp:68) — dedup.
pub const UI_COLOR_HELP: u32 = 0xFF7F_7F7F;
/// `uiSoundLaunch` без `CS16CLIENT` (BaseMenu.cpp:57) — dedup.
pub const UI_SOUND_LAUNCH: &str = "media/launch_select2.wav";

/// `K_ENTER = 13` (engine/keydefs.h:23) — dedup.
pub const K_ENTER: i32 = 13;
/// `K_KP_ENTER = 169` (engine/keydefs.h:66) — dedup.
pub const K_KP_ENTER: i32 = 169;
/// `K_MOUSE1 = 241` (engine/keydefs.h:158) — dedup.
pub const K_MOUSE1: i32 = 241;
/// `K_A_BUTTON = K_AUX1 = 207` (engine/keydefs.h:88-89) — dedup;
/// в `UI::Key::IsEnter` под `#ifndef XASH_DISABLE_FWGS_EXTENSIONS`.
pub const K_A_BUTTON: i32 = 207;

/// C++ `UI::Key::IsEnter(key)` (Utils.h:219-231) — dedup на `Utils.h`.
pub const fn is_enter(key: i32) -> bool {
    matches!(key, K_ENTER | K_KP_ENTER | K_A_BUTTON)
}

/// C++ `UI::Key::IsLeftMouse(key)` (Utils.h:233-241) — dedup на `Utils.h`.
pub const fn is_left_mouse(key: i32) -> bool {
    key == K_MOUSE1
}

/// C++ `UnpackRGB(r,g,b,ulRGB)` (Utils.h:89-94) — dedup на `Utils.h`.
pub const fn unpack_rgb(ul_rgb: u32) -> (i32, i32, i32) {
    (
        ((ul_rgb & 0x00FF_0000) >> 16) as i32,
        ((ul_rgb & 0x0000_FF00) >> 8) as i32,
        (ul_rgb & 0x0000_00FF) as i32,
    )
}

/// C++ `PackAlpha(ulRGB, ulAlpha) = ulRGB | (ulAlpha << 24)` (Utils.h:102-105)
/// — dedup. Старый альфа-канал входного цвета НЕ очищается (OR).
pub const fn pack_alpha(ul_rgb: u32, ul_alpha: u32) -> u32 {
    ul_rgb | (ul_alpha << 24)
}

/// C++ `enum EFocusAnimation` (Primitive.h:87-92) — dedup.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum FocusAnimation {
    /// `QM_NOFOCUSANIMATION = 0`.
    #[default]
    NoFocusAnimation = 0,
    /// `QM_HIGHLIGHTIFFOCUS = 1`.
    HighlightIfFocus = 1,
    /// `QM_PULSEIFFOCUS = 2`.
    PulseIfFocus = 2,
}
impl FocusAnimation {
    pub const fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::HighlightIfFocus,
            2 => Self::PulseIfFocus,
            _ => Self::NoFocusAnimation,
        }
    }
}

/// Глобалы меню, которые читает `Action.cpp` (dedup на `uiStatic_t` из
/// BaseMenu.h:74-132 и extern-цвета/звук из BaseMenu.cpp).
#[derive(Clone, Debug)]
pub struct UiGlobals {
    /// `uiStatic.scaleX`.
    pub scale_x: f32,
    /// `uiStatic.scaleY` (в Action.cpp не читается, но часть `uiStatic`).
    pub scale_y: f32,
    /// `uiStatic.realTime`, мс.
    pub real_time: i32,
    /// `uiColorHelp` (может перечитываться из colors.lst).
    pub color_help: u32,
    /// `uiColorDkGrey`.
    pub color_dk_grey: u32,
    /// `uiSoundLaunch` (`""` при `CS16CLIENT` — другая строка, см. NEEDS).
    pub sound_launch: &'static str,
}
impl Default for UiGlobals {
    fn default() -> Self {
        Self {
            scale_x: 1.0,
            scale_y: 1.0,
            real_time: 0,
            color_help: UI_COLOR_HELP,
            color_dk_grey: UI_COLOR_DK_GREY,
            sound_launch: UI_SOUND_LAUNCH,
        }
    }
}

/// Движок + родительское меню глазами `Action.cpp` (dedup: реализация —
/// `EngFuncs::*` / `g_FontMgr` / `UI_Draw*` / `CMenuBaseItem::_Event` /
/// `CMenuItemsHolder` из соседних батчей).
pub trait ActionEngine {
    /// `EngFuncs::PIC_Load(path) -> HIMAGE`.
    fn pic_load(&mut self, path: &str) -> HImage;
    /// `EngFuncs::PIC_Width(handle)`.
    fn pic_width(&mut self, handle: HImage) -> i32;
    /// `EngFuncs::PIC_Height(handle)`.
    fn pic_height(&mut self, handle: HImage) -> i32;
    /// `g_FontMgr.GetTextWideScaled(font, text, height)`.
    fn text_wide_scaled(&mut self, font: HFont, text: &str, char_size: i32) -> i32;
    /// `g_FontMgr.GetTextHeightExt(font, text, height, visible_width)`.
    fn text_height_ext(
        &mut self,
        font: HFont,
        text: &str,
        char_size: i32,
        width: i32,
    ) -> i32;
    /// `EngFuncs::ConsoleCharacterHeight()`.
    fn console_character_height(&mut self) -> i32;
    /// `EngFuncs::PlayLocalSound(name)` (без проверки `QMF_SILENT` —
    /// она в [`MenuAction::play_local_sound`], как `CMenuBaseItem`).
    fn play_local_sound(&mut self, name: &str);
    /// `_Event(ev)` у `CMenuBaseItem` (диспатч в `onPressed` и т.п.).
    fn on_event(&mut self, ev: i32);
    /// `CMenuBaseItem::VidInit()` (вызов `BaseClass::VidInit()` в конце).
    fn base_vid_init(&mut self);
    /// `UI_DrawRectangleExt(m_scPos, m_scSize, color, width)`.
    fn draw_rectangle_ext(&mut self, pos: Point, size: Size, color: u32, width: i32);
    /// `UI_DrawPic(m_scPos, m_scSize, color, path)`.
    fn draw_pic(&mut self, pos: Point, size: Size, color: u32, path: &str);
    /// `UI_FillRect(m_scPos, m_scSize, color)`.
    fn fill_rect(&mut self, pos: Point, size: Size, color: u32);
    /// `EngFuncs::DrawSetTextColor(r, g, b)`.
    fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32);
    /// `EngFuncs::DrawConsoleString(coord, text)`.
    fn draw_console_string(&mut self, coord: Point, text: &str);
    /// `UI_DrawString(font, pos, size, text, color, char_h, justify, flags)`.
    #[allow(clippy::too_many_arguments)]
    fn draw_string(
        &mut self,
        font: HFont,
        pos: Point,
        size: Size,
        text: &str,
        color: u32,
        char_h: i32,
        alignment: u32,
        flags: u32,
    );
}

// ---------------------------------------------------------------------------
// CMenuAction
// ---------------------------------------------------------------------------

/// Порт `class CMenuAction : public CMenuBaseItem` (Action.h:22-46).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuAction {
    // --- поля CMenuBaseItem, читаемые Action.cpp (dedup) ---
    /// `CMenuBaseItem::iFlags`.
    pub i_flags: u32,
    /// `CMenuBaseItem::pos`.
    pub pos: Point,
    /// `CMenuBaseItem::size`.
    pub size: Size,
    /// `CMenuBaseItem::charSize`.
    pub char_size: i32,
    /// `CMenuBaseItem::szName` (в C++ может быть NULL; здесь строка, пустая = NULL-ish, см. SUMMARY).
    pub sz_name: String,
    /// `CMenuBaseItem::szStatusText` (NULL -> `None`).
    pub sz_status_text: Option<String>,
    /// `CMenuBaseItem::colorBase`.
    pub color_base: CColor,
    /// `CMenuBaseItem::colorFocus`.
    pub color_focus: CColor,
    /// `CMenuBaseItem::eTextAlignment` (`enum ETextAlignment`, сырой `unsigned int`).
    pub e_text_alignment: u32,
    /// `CMenuBaseItem::eFocusAnimation`.
    pub e_focus_animation: FocusAnimation,
    /// `CMenuBaseItem::font`.
    pub font: HFont,
    /// `CMenuBaseItem::bDrawStroke`.
    pub b_draw_stroke: bool,
    /// `CMenuBaseItem::colorStroke`.
    pub color_stroke: CColor,
    /// `CMenuBaseItem::iStrokeWidth`.
    pub i_stroke_width: i32,
    /// `CMenuBaseItem::m_scPos` (render-позиция).
    pub sc_pos: Point,
    /// `CMenuBaseItem::m_scSize` (render-размер).
    pub sc_size: Size,
    /// `CMenuBaseItem::m_scChSize`.
    pub sc_ch_size: i32,

    // --- собственные поля Action.h:37-45 ---
    /// `bool m_bLimitBySize;` (public). В C++ не инициализируется в ctor.
    pub m_b_limit_by_size: bool,
    /// `bool bIgnoreColorstring;` (public). В C++ не инициализируется в ctor.
    pub b_ignore_colorstring: bool,
    /// `CColor m_iBackcolor;` (private).
    back_color: CColor,
    /// `CColor m_iBackColorFocused;` (private).
    back_color_focused: CColor,
    /// `const char *m_szBackground;` (private, NULL -> `None`).
    background: Option<String>,
    /// `bool m_bfillBackground;` (private).
    fill_background: bool,
    /// `bool forceCalcW` (private).
    force_calc_w: bool,
    /// `bool forceCalcY` (private).
    force_calc_y: bool,
}

impl Default for MenuAction {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuAction {
    /// C++: `CMenuAction() : BaseClass() { m_szBackground = NULL;`
    /// `m_bfillBackground = false; forceCalcW = forceCalcY = false; }`
    /// (Action.cpp:23-28).
    pub fn new() -> Self {
        Self {
            i_flags: 0,
            pos: Point::default(),
            size: Size::default(),
            char_size: 0,
            sz_name: String::new(),
            sz_status_text: None,
            color_base: CColor::new(),
            color_focus: CColor::new(),
            e_text_alignment: 0,
            e_focus_animation: FocusAnimation::NoFocusAnimation,
            font: 0,
            b_draw_stroke: false,
            color_stroke: CColor::new(),
            i_stroke_width: 0,
            sc_pos: Point::default(),
            sc_size: Size::default(),
            sc_ch_size: 0,
            m_b_limit_by_size: false,
            b_ignore_colorstring: false,
            back_color: CColor::new(),
            back_color_focused: CColor::new(),
            background: None,
            fill_background: false,
            force_calc_w: false,
            force_calc_y: false,
        }
    }

    // --- доступ к приватным полям (в C++ — только через методы) ---

    /// `m_szBackground` (NULL -> `None`).
    pub fn background_path(&self) -> Option<&str> {
        self.background.as_deref()
    }
    /// `m_iBackcolor` как `unsigned int`.
    pub fn back_color(&self) -> u32 {
        self.back_color.to_rgba()
    }
    /// `m_iBackColorFocused` как `unsigned int`.
    pub fn back_color_focused(&self) -> u32 {
        self.back_color_focused.to_rgba()
    }
    /// `m_bfillBackground`.
    pub fn fill_background(&self) -> bool {
        self.fill_background
    }
    /// `forceCalcW`.
    pub fn force_calc_w(&self) -> bool {
        self.force_calc_w
    }
    /// `forceCalcY`.
    pub fn force_calc_y(&self) -> bool {
        self.force_calc_y
    }

    /// C++ `CMenuBaseItem::PlayLocalSound(name)` (BaseItem.h:126-132):
    /// при `QMF_SILENT` — тихо, иначе `EngFuncs::PlayLocalSound(name)`.
    pub fn play_local_sound<E: ActionEngine>(&self, engine: &mut E, name: &str) {
        if self.i_flags & QMF_SILENT != 0 {
            return;
        }
        engine.play_local_sound(name);
    }

    /// C++ `void CMenuAction::VidInit()` (Action.cpp:35-70).
    ///
    /// `uiStatic` -> [`UiGlobals`]; `EngFuncs::PIC_*` / `g_FontMgr` ->
    /// [`ActionEngine`]; `BaseClass::VidInit()` -> [`ActionEngine::base_vid_init`].
    pub fn vid_init<E: ActionEngine>(&mut self, engine: &mut E, ui: &UiGlobals) {
        self.back_color.set_default(0);

        if !self.force_calc_w {
            self.force_calc_w = self.size.w < 1;
        }
        if !self.force_calc_y {
            self.force_calc_y = self.size.h < 1;
        }

        if self.force_calc_w || self.force_calc_y {
            if let Some(path) = self.background.clone() {
                let handle = engine.pic_load(&path);
                self.size.w = engine.pic_width(handle);
                self.size.h = engine.pic_height(handle);
            } else {
                if self.force_calc_w {
                    // int / float -> float, назначение в int — усечение к нулю.
                    let wide = engine.text_wide_scaled(self.font, &self.sz_name.clone(), self.char_size);
                    self.size.w = (wide as f32 / ui.scale_x) as i32;
                }
                if self.force_calc_y {
                    // Квирк C++: высота тоже делится на scaleX (Action.cpp:59),
                    // а ширина — текущая (возможно только что пересчитанная).
                    let name = self.sz_name.clone();
                    let h = engine.text_height_ext(self.font, &name, self.char_size, self.size.w);
                    self.size.h = (h as f32 / ui.scale_x) as i32;
                }
            }
            self.m_b_limit_by_size = false;
        } else {
            self.m_b_limit_by_size = true;
        }

        engine.base_vid_init();
    }

    /// Условие нажатия, общее для `KeyUp`/`KeyDown` (Action.cpp:81-84, 99-102):
    /// Enter без `QMF_MOUSEONLY`, либо левая мышь при `QMF_HASMOUSEFOCUS`.
    fn is_press_key(&self, key: i32) -> bool {
        (is_enter(key) && self.i_flags & QMF_MOUSEONLY == 0)
            || (is_left_mouse(key) && self.i_flags & QMF_HASMOUSEFOCUS != 0)
    }

    /// C++ `bool CMenuAction::KeyUp(int key)` (Action.cpp:77-93):
    /// при нажатии — `_Event(QM_PRESSED)` + `PlayLocalSound(uiSoundLaunch)`,
    /// возвращает, было ли нажатие.
    pub fn key_up<E: ActionEngine>(&mut self, engine: &mut E, ui: &UiGlobals, key: i32) -> bool {
        let sound: Option<&str> = if self.is_press_key(key) {
            Some(ui.sound_launch)
        } else {
            None
        };
        if let Some(sound) = sound {
            engine.on_event(QM_PRESSED);
            self.play_local_sound(engine, sound);
        }
        sound.is_some()
    }

    /// C++ `bool CMenuAction::KeyDown(int key)` (Action.cpp:95-108):
    /// то же условие, `_Event(QM_PRESSED)`, БЕЗ звука.
    pub fn key_down<E: ActionEngine>(&mut self, engine: &mut E, key: i32) -> bool {
        let handled = self.is_press_key(key);
        if handled {
            engine.on_event(QM_PRESSED);
        }
        handled
    }

    /// C++ `void CMenuAction::Draw()` (Action.cpp:115-178).
    ///
    /// `is_item_at_cursor` = `this == m_pParent->ItemAtCursor()`
    /// (вычисляет вызывающий код, dedup на `CMenuItemsHolder`).
    pub fn draw<E: ActionEngine>(
        &self,
        engine: &mut E,
        ui: &UiGlobals,
        is_item_at_cursor: bool,
    ) {
        let mut textflags: u32 = 0;
        if self.i_flags & QMF_DROPSHADOW != 0 {
            textflags |= ETF_SHADOW;
        }
        if !self.m_b_limit_by_size {
            textflags |= ETF_NOSIZELIMIT;
        }
        if self.b_ignore_colorstring {
            textflags |= ETF_FORCECOL;
        }

        if self.b_draw_stroke {
            engine.draw_rectangle_ext(
                self.sc_pos,
                self.sc_size,
                self.color_stroke.to_rgba(),
                self.i_stroke_width,
            );
        }

        if let Some(path) = &self.background {
            engine.draw_pic(self.sc_pos, self.sc_size, self.back_color.to_rgba(), path);
        } else if self.fill_background {
            if !is_item_at_cursor || self.i_flags & QMF_GRAYED != 0 {
                engine.fill_rect(self.sc_pos, self.sc_size, self.back_color.to_rgba());
            } else {
                engine.fill_rect(
                    self.sc_pos,
                    self.sc_size,
                    self.back_color_focused.to_rgba(),
                );
            }
        }

        if let Some(status) = &self.sz_status_text {
            if self.i_flags & QMF_NOTIFY != 0 {
                // coord.x = m_scPos.x + 16 * scaleX (float -> int, усечение)
                // coord.y = m_scPos.y + m_scSize.h/2 - ConsoleCharacterHeight()/2
                let coord = Point::new(
                    (self.sc_pos.x as f32 + 16.0 * ui.scale_x) as i32,
                    self.sc_pos.y
                        + self.sc_size.h / 2
                        - engine.console_character_height() / 2,
                );
                let (r, g, b) = unpack_rgb(ui.color_help);
                engine.draw_set_text_color(r, g, b);
                engine.draw_console_string(coord, status);
            }
        }

        if self.i_flags & QMF_GRAYED != 0 {
            engine.draw_string(
                self.font,
                self.sc_pos,
                self.sc_size,
                &self.sz_name,
                ui.color_dk_grey,
                self.sc_ch_size,
                self.e_text_alignment,
                textflags | ETF_FORCECOL,
            );
            return; // grayed
        }

        if !is_item_at_cursor
            || self.e_focus_animation == FocusAnimation::NoFocusAnimation
        {
            engine.draw_string(
                self.font,
                self.sc_pos,
                self.sc_size,
                &self.sz_name,
                self.color_base.to_rgba(),
                self.sc_ch_size,
                self.e_text_alignment,
                textflags,
            );
            return; // no focus
        }

        if self.e_focus_animation == FocusAnimation::HighlightIfFocus {
            engine.draw_string(
                self.font,
                self.sc_pos,
                self.sc_size,
                &self.sz_name,
                self.color_focus.to_rgba(),
                self.sc_ch_size,
                self.e_text_alignment,
                textflags,
            );
        } else if self.e_focus_animation == FocusAnimation::PulseIfFocus {
            // PackAlpha(colorBase, 255 * (0.5 + 0.5 * sin(realTime / 75.0f)))
            // double -> unsigned int: усечение к нулю.
            let alpha = (255.0
                * (0.5 + 0.5 * (ui.real_time as f32 / UI_PULSE_DIVISOR).sin() as f64))
                as u32;
            let color = pack_alpha(self.color_base.to_rgba(), alpha);
            engine.draw_string(
                self.font,
                self.sc_pos,
                self.sc_size,
                &self.sz_name,
                color,
                self.sc_ch_size,
                self.e_text_alignment,
                textflags,
            );
        }
    }

    /// C++ `SetBackground(const char *path, unsigned int color = uiColorWhite)`
    /// (Action.cpp:180-185, Action.h:34). `m_bfillBackground = false`.
    pub fn set_background_pic(&mut self, path: impl Into<String>, color: u32) {
        self.background = Some(path.into());
        self.back_color.assign(color);
        self.fill_background = false;
    }

    /// Дефолтный вариант `SetBackground(path)` с `color = uiColorWhite`.
    pub fn set_background_pic_default(&mut self, path: impl Into<String>) {
        self.set_background_pic(path, UI_COLOR_WHITE);
    }

    /// C++ `SetBackground(unsigned int color, unsigned int focused = 0)`
    /// (Action.cpp:187-193, Action.h:35). `m_bfillBackground = true`,
    /// `m_szBackground = NULL`.
    pub fn set_background_fill(&mut self, color: u32, focused: u32) {
        self.fill_background = true;
        self.background = None;
        self.back_color.assign(color);
        self.back_color_focused.assign(focused);
    }

    /// Дефолтный вариант `SetBackground(color)` с `focused = 0`.
    pub fn set_background_fill_default_focused(&mut self, color: u32) {
        self.set_background_fill(color, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Mock {
        log: Vec<String>,
        pic_w: i32,
        pic_h: i32,
        text_wide: i32,
        text_h: i32,
        console_h: i32,
    }

    impl ActionEngine for Mock {
        fn pic_load(&mut self, path: &str) -> HImage {
            self.log.push(format!("pic_load:{path}"));
            42
        }
        fn pic_width(&mut self, h: HImage) -> i32 {
            self.log.push(format!("pic_width:{h}"));
            self.pic_w
        }
        fn pic_height(&mut self, h: HImage) -> i32 {
            self.log.push(format!("pic_height:{h}"));
            self.pic_h
        }
        fn text_wide_scaled(&mut self, font: HFont, text: &str, char_size: i32) -> i32 {
            self.log.push(format!("wide:{font}:{text}:{char_size}"));
            self.text_wide
        }
        fn text_height_ext(&mut self, font: HFont, text: &str, char_size: i32, w: i32) -> i32 {
            self.log.push(format!("hext:{font}:{text}:{char_size}:{w}"));
            self.text_h
        }
        fn console_character_height(&mut self) -> i32 {
            self.log.push("console_h".to_string());
            self.console_h
        }
        fn play_local_sound(&mut self, name: &str) {
            self.log.push(format!("sound:{name}"));
        }
        fn on_event(&mut self, ev: i32) {
            self.log.push(format!("event:{ev}"));
        }
        fn base_vid_init(&mut self) {
            self.log.push("base_vid_init".to_string());
        }
        fn draw_rectangle_ext(&mut self, pos: Point, size: Size, color: u32, width: i32) {
            self.log.push(format!("rect:{}:{}:{}:{}:{color:#010x}:{width}", pos.x, pos.y, size.w, size.h));
        }
        fn draw_pic(&mut self, pos: Point, size: Size, color: u32, path: &str) {
            self.log.push(format!("pic:{}:{}:{}:{}:{color:#010x}:{path}", pos.x, pos.y, size.w, size.h));
        }
        fn fill_rect(&mut self, pos: Point, size: Size, color: u32) {
            self.log.push(format!("fill:{}:{}:{}:{}:{color:#010x}", pos.x, pos.y, size.w, size.h));
        }
        fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32) {
            self.log.push(format!("textcolor:{r}:{g}:{b}"));
        }
        fn draw_console_string(&mut self, coord: Point, text: &str) {
            self.log.push(format!("console:{}:{}:{text}", coord.x, coord.y));
        }
        fn draw_string(&mut self, font: HFont, pos: Point, size: Size, text: &str, color: u32, char_h: i32, align: u32, flags: u32) {
            self.log.push(format!("str:{font}:{}:{}:{}:{}:{text}:{color:#010x}:{char_h}:{align}:{flags}", pos.x, pos.y, size.w, size.h));
        }
    }

    fn ui() -> UiGlobals {
        UiGlobals::default()
    }

    #[test]
    fn new_defaults_match_ctor() {
        // Action.cpp:23-28
        let a = MenuAction::new();
        assert_eq!(a.background_path(), None);
        assert!(!a.fill_background());
        assert!(!a.force_calc_w());
        assert!(!a.force_calc_y());
        assert_eq!(a.back_color(), 0);
        assert!(!a.m_b_limit_by_size); // Rust: false (C++ — не инициализировано)
        assert!(!a.b_ignore_colorstring);
    }

    #[test]
    fn vid_init_text_path_both_forced_and_scale_x_for_height() {
        // size 0x0 -> forceCalcW/Y; text: w = wide/scaleX, h = hext(w)/scaleX (не scaleY!)
        let mut a = MenuAction::new();
        a.sz_name = "Hello".to_string();
        a.font = 3;
        a.char_size = 20;
        let mut m = Mock { text_wide: 101, text_h: 51, ..Default::default() };
        let mut g = ui();
        g.scale_x = 2.0;
        g.scale_y = 4.0; // не должна повлиять
        a.vid_init(&mut m, &g);
        assert_eq!(a.size, Size::new(50, 25)); // 101/2=50.5->50, 51/2=25.5->25
        assert!(a.force_calc_w() && a.force_calc_y());
        assert!(!a.m_b_limit_by_size);
        assert_eq!(a.back_color(), 0); // SetDefault(0)
        assert!(m.log.iter().any(|s| s == "wide:3:Hello:20"));
        assert!(m.log.iter().any(|s| s == "hext:3:Hello:20:50"), "высота по уже новому w: {:?}", m.log);
        assert_eq!(m.log.last().unwrap(), "base_vid_init");
    }

    #[test]
    fn vid_init_only_h_forced_keeps_w_and_only_measures_height() {
        let mut a = MenuAction::new();
        a.size = Size::new(77, 0);
        a.sz_name = "X".to_string();
        let mut m = Mock { text_wide: 999, text_h: 40, ..Default::default() };
        a.vid_init(&mut m, &ui());
        assert_eq!(a.size, Size::new(77, 40));
        assert!(!a.force_calc_w() && a.force_calc_y());
        assert!(!m.log.iter().any(|s| s.starts_with("wide:")));
        assert!(m.log.iter().any(|s| s == "hext:0:X:0:77"));
    }

    #[test]
    fn vid_init_pic_overwrites_both_dimensions_even_if_only_one_forced() {
        // Квирк Action.cpp:49-51
        let mut a = MenuAction::new();
        a.size = Size::new(77, 0); // forced только Y
        a.set_background_pic("gfx/bg", 0x11223344);
        let mut m = Mock { pic_w: 640, pic_h: 480, ..Default::default() };
        a.vid_init(&mut m, &ui());
        assert_eq!(a.size, Size::new(640, 480));
        assert_eq!(a.back_color(), 0x11223344); // SetDefault(0) не затирает выставленный
        assert!(m.log.iter().any(|s| s == "pic_load:gfx/bg"), "{:?}", m.log);
        assert!(m.log.iter().any(|s| s == "pic_width:42"));
        assert!(m.log.iter().any(|s| s == "pic_height:42"));
    }

    #[test]
    fn vid_init_no_force_sets_limit_flag_and_skips_measure() {
        let mut a = MenuAction::new();
        a.size = Size::new(10, 20);
        let mut m = Mock::default();
        a.vid_init(&mut m, &ui());
        assert!(a.m_b_limit_by_size);
        assert_eq!(a.size, Size::new(10, 20));
        assert_eq!(m.log, vec!["base_vid_init".to_string()]);
    }

    #[test]
    fn vid_init_recaller_can_pin_force_flags() {
        // forceCalcW уже true при size.w>=1 — пересчёт всё равно идёт (Action.cpp:39)
        let mut a = MenuAction::new();
        a.size = Size::new(10, 20);
        a.sz_name = "Y".to_string();
        // выставить private через vid_init с нулевым размером нельзя; проверяем публичный путь:
        // повторный VidInit с положительным размером не трогает size, но force* остаются false
        let mut m = Mock::default();
        a.vid_init(&mut m, &ui());
        assert!(!a.force_calc_w() && !a.force_calc_y());
        a.vid_init(&mut m, &ui());
        assert_eq!(a.size, Size::new(10, 20));
    }

    #[test]
    fn set_background_overloads() {
        let mut a = MenuAction::new();
        a.set_background_pic("p.bmp", 0xAABBCCDD);
        assert_eq!(a.background_path(), Some("p.bmp"));
        assert_eq!(a.back_color(), 0xAABBCCDD);
        assert!(!a.fill_background());

        a.set_background_fill(0x11111111, 0x22222222);
        assert_eq!(a.background_path(), None);
        assert!(a.fill_background());
        assert_eq!(a.back_color(), 0x11111111);
        assert_eq!(a.back_color_focused(), 0x22222222);

        a.set_background_pic_default("q.bmp");
        assert_eq!(a.back_color(), UI_COLOR_WHITE);
        assert!(!a.fill_background());

        a.set_background_fill_default_focused(0x33333333);
        assert_eq!(a.back_color_focused(), 0);
        assert_eq!(a.background_path(), None);
    }

    #[test]
    fn key_up_enter_event_then_sound_and_return_true() {
        let mut a = MenuAction::new();
        let mut m = Mock::default();
        assert!(a.key_up(&mut m, &ui(), K_ENTER));
        assert_eq!(m.log, vec!["event:5".to_string(), format!("sound:{UI_SOUND_LAUNCH}")]);
        // KP_ENTER и A_BUTTON тоже Enter
        for k in [K_KP_ENTER, K_A_BUTTON] {
            let mut m = Mock::default();
            assert!(a.key_up(&mut m, &ui(), k), "key={k}");
        }
    }

    #[test]
    fn key_matrix_mouseonly_and_mousefocus() {
        let mut a = MenuAction::new();
        a.i_flags = QMF_MOUSEONLY;
        let mut m = Mock::default();
        assert!(!a.key_up(&mut m, &ui(), K_ENTER)); // ENTER запрещён MOUSEONLY
        assert!(m.log.is_empty());
        assert!(!a.key_down(&mut m, K_ENTER));

        // левая мышь без HASMOUSEFOCUS — нет
        let mut a = MenuAction::new();
        let mut m = Mock::default();
        assert!(!a.key_up(&mut m, &ui(), K_MOUSE1));

        // левая мышь С HASMOUSEFOCUS — да, даже при MOUSEONLY
        a.i_flags = QMF_HASMOUSEFOCUS | QMF_MOUSEONLY;
        let mut m = Mock::default();
        assert!(a.key_up(&mut m, &ui(), K_MOUSE1));
        assert_eq!(m.log.len(), 2);

        // прочая клавиша — нет
        let mut m = Mock::default();
        assert!(!a.key_up(&mut m, &ui(), 65));
        assert!(m.log.is_empty());
    }

    #[test]
    fn key_down_event_without_sound_silent_suppresses_sound_only() {
        let mut a = MenuAction::new();
        let mut m = Mock::default();
        assert!(a.key_down(&mut m, K_ENTER));
        assert_eq!(m.log, vec!["event:5".to_string()], "KeyDown без звука");

        let mut a = MenuAction::new();
        a.i_flags = QMF_SILENT;
        let mut m = Mock::default();
        assert!(a.key_up(&mut m, &ui(), K_ENTER), "handled даже при SILENT");
        assert_eq!(m.log, vec!["event:5".to_string()], "звук подавлен PlayLocalSound");
    }

    fn base_action() -> MenuAction {
        let mut a = MenuAction::new();
        a.sz_name = "Item".to_string();
        a.font = 1;
        a.sc_pos = Point::new(10, 20);
        a.sc_size = Size::new(100, 30);
        a.sc_ch_size = 24;
        a.e_text_alignment = 6;
        a.color_base.assign(0xFF112233);
        a.color_focus.assign(0xFFFFFF00);
        a
    }

    #[test]
    fn draw_fill_background_focused_vs_unfocused_vs_grayed() {
        let mut a = base_action();
        a.m_b_limit_by_size = true;
        a.set_background_fill(0x80111111, 0x80222222);

        let mut m = Mock::default();
        a.draw(&mut m, &ui(), false);
        assert!(m.log.iter().any(|s| s.starts_with("fill:10:20:100:30:0x80111111")), "{:?}", m.log);

        let mut m = Mock::default();
        a.draw(&mut m, &ui(), true);
        assert!(m.log.iter().any(|s| s.starts_with("fill:10:20:100:30:0x80222222")), "{:?}", m.log);

        // grayed при фокусе — backcolor, не focused (Action.cpp:130-131)
        a.i_flags = QMF_GRAYED;
        let mut m = Mock::default();
        a.draw(&mut m, &ui(), true);
        assert!(m.log.iter().any(|s| s.starts_with("fill:10:20:100:30:0x80111111")), "{:?}", m.log);
    }

    #[test]
    fn draw_pic_background_and_stroke() {
        let mut a = base_action();
        a.m_b_limit_by_size = true;
        a.b_draw_stroke = true;
        a.color_stroke.assign(0xFF0000FF);
        a.i_stroke_width = 2;
        a.set_background_pic("bg.bmp", 0xFF00FF00);
        let mut m = Mock::default();
        a.draw(&mut m, &ui(), false);
        assert!(m.log.iter().any(|s| s.starts_with("rect:10:20:100:30:0xff0000ff:2")), "{:?}", m.log);
        assert!(m.log.iter().any(|s| s.starts_with("pic:10:20:100:30:0xff00ff00:bg.bmp")), "{:?}", m.log);
        assert!(!m.log.iter().any(|s| s.starts_with("fill:")));
    }

    #[test]
    fn draw_textflags_shadow_nolimit_forcecol() {
        let mut a = base_action();
        a.i_flags = QMF_DROPSHADOW;
        a.m_b_limit_by_size = false;
        a.b_ignore_colorstring = true;
        let mut m = Mock::default();
        a.draw(&mut m, &ui(), false);
        // ETF_SHADOW|ETF_NOSIZELIMIT|ETF_FORCECOL = 1|2|4 = 7
        assert!(m.log.iter().any(|s| s == "str:1:10:20:100:30:Item:0xff112233:24:6:7"), "{:?}", m.log);
    }

    #[test]
    fn draw_grayed_uses_dk_grey_and_forcecol() {
        let mut a = base_action();
        a.i_flags = QMF_GRAYED;
        a.m_b_limit_by_size = true;
        let mut m = Mock::default();
        a.draw(&mut m, &ui(), true); // даже в фокусе — grayed ветка первая
        assert!(m.log.iter().any(|s| s == "str:1:10:20:100:30:Item:0x80404040:24:6:1"), "{:?}", m.log);
    }

    #[test]
    fn draw_no_focus_animation_or_not_at_cursor_uses_base() {
        let mut a = base_action();
        a.m_b_limit_by_size = true;
        a.e_focus_animation = FocusAnimation::HighlightIfFocus;
        let mut m = Mock::default();
        a.draw(&mut m, &ui(), false); // не курсор -> base
        assert!(m.log.iter().any(|s| s.contains(":Item:0xff112233:")), "{:?}", m.log);
        assert!(!m.log.iter().any(|s| s.contains("0xffffff00")));

        let mut a = base_action();
        a.m_b_limit_by_size = true;
        a.e_focus_animation = FocusAnimation::NoFocusAnimation;
        let mut m = Mock::default();
        a.draw(&mut m, &ui(), true); // курсор, но NOFOCUSANIMATION -> base
        assert!(m.log.iter().any(|s| s.contains(":Item:0xff112233:")), "{:?}", m.log);
    }

    #[test]
    fn draw_highlight_uses_focus_color() {
        let mut a = base_action();
        a.m_b_limit_by_size = true;
        a.e_focus_animation = FocusAnimation::HighlightIfFocus;
        let mut m = Mock::default();
        a.draw(&mut m, &ui(), true);
        assert!(m.log.iter().any(|s| s == "str:1:10:20:100:30:Item:0xffffff00:24:6:0"), "{:?}", m.log);
    }

    #[test]
    fn draw_pulse_truncates_and_ors_alpha() {
        // realTime=0: sin(0)=0 -> alpha = trunc(255*0.5)=127; PackAlpha OR-ит
        // со старым alpha colorBase: 0x00.. -> 0x7f.., 0xFF.. -> остаётся 0xFF..
        let mut a = base_action();
        a.m_b_limit_by_size = true;
        a.e_focus_animation = FocusAnimation::PulseIfFocus;
        a.color_base.assign(0x00112233);
        let mut m = Mock::default();
        a.draw(&mut m, &ui(), true);
        assert!(m.log.iter().any(|s| s == "str:1:10:20:100:30:Item:0x7f112233:24:6:0"), "{:?}", m.log);

        let mut a = base_action();
        a.m_b_limit_by_size = true;
        a.e_focus_animation = FocusAnimation::PulseIfFocus; // base 0xFF112233
        let mut m = Mock::default();
        a.draw(&mut m, &ui(), true);
        assert!(m.log.iter().any(|s| s.contains(":Item:0xff112233:")), "OR сохраняет 0xFF: {:?}", m.log);
    }

    #[test]
    fn draw_notify_status_text_coord_and_color() {
        // coord.x = 10 + 16*1.5 = 34; coord.y = 20 + 30/2 - 18/2 = 26
        let mut a = base_action();
        a.i_flags = QMF_NOTIFY;
        a.m_b_limit_by_size = true;
        a.sz_status_text = Some("hint".to_string());
        let mut g = ui();
        g.scale_x = 1.5;
        let mut m = Mock { console_h: 18, ..Default::default() };
        a.draw(&mut m, &g, false);
        assert!(m.log.iter().any(|s| s == "textcolor:127:127:127"), "{:?}", m.log);
        assert!(m.log.iter().any(|s| s == "console:34:26:hint"), "{:?}", m.log);

        // без QMF_NOTIFY статуса нет
        let mut a = base_action();
        a.sz_status_text = Some("hint".to_string());
        let mut m = Mock::default();
        a.draw(&mut m, &ui(), false);
        assert!(!m.log.iter().any(|s| s.starts_with("console:")));
    }

    #[test]
    fn helpers_match_utils_h() {
        assert_eq!(unpack_rgb(0xFF7F7F7F), (127, 127, 127));
        assert_eq!(unpack_rgb(0x00112233), (0x11, 0x22, 0x33));
        assert_eq!(pack_alpha(0x00112233, 127), 0x7F112233);
        assert_eq!(pack_alpha(0xFF112233, 0), 0xFF112233);
        assert!(is_enter(K_ENTER) && is_left_mouse(K_MOUSE1) && !is_left_mouse(K_ENTER));
        assert_eq!(FocusAnimation::from_i32(2), FocusAnimation::PulseIfFocus);
        assert_eq!(FocusAnimation::from_i32(99), FocusAnimation::NoFocusAnimation);
    }
}
