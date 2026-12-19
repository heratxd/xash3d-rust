//! Порт `xash3d/mainui/controls/Slider.cpp` (210 строк) + `Slider.h`
//! (69 строк) — контрол `CMenuSlider` (ползунок значения cvar).
//!
//! REAL-логика перенесена дословно, включая quirk'и оригинала:
//! - `VidInit`: `range < 0.05` поднимается до `0.05`; центральный бокс
//!   `w = scSize.w / 5`, `h = scSize.h - outline*2`;
//!   `numSteps = (max - min) / range + 1` (float -> int усечение);
//!   `drawStep = (scSize.w - outline - centerBox.w) / numSteps`.
//! - Мышь при нажатии (`KeyDown(K_MOUSE1)`): дистанция считается от
//!   `pos.x + outline + centerBox.w` — **полная** ширина бокса, а при
//!   перетаскивании в `Draw` — от `centerBox.w / 2`. Расхождение между
//!   press и drag сохранено (один и тот же курсор даёт разные значения).
//! - `numSteps = floor(dist / drawStep)`, значение —
//!   `bound(min, numSteps * range + min, max)`; при нажатии и drag'е
//!   последовательность `SetCvarValue(cur)` + `_Event(QM_CHANGED)`.
//! - Стрелки: `cur ±= range`; выход за границу — clamp + buzz-звук и
//!   **без** `SetCvarValue`/`QM_CHANGED`; обычный шаг — notify + key-звук.
//!   Граница ровно достигнутая (`cur == min/max`) buzz не даёт.
//! - `KeyUp`: всегда `true`; если `keepSlider`, сначала notify, потом
//!   `keepSlider = false`.
//! - `Draw`: drag только внутри расширенного rect
//!   `(pos.x, pos.y-40, size.w, size.h+80)` (включительно), иначе
//!   `keepSlider = false`; затем clamp cur в диапазон; позиция ползунка
//!   `sliderX = pos.x + outline/2 + (cur-min)/(max-min) *
//!   (size.w - outline - centerBox.w)` (float -> int усечение).
//! - `UpdateEditable`: `cur = GetCvarFloat(cvarName)` без clamp и без
//!   notify (clamp случится только в следующем `Draw`).
//! - Inline из Slider.h: `Setup` (без пересчёта шагов и без clamp),
//!   `SetCurrentValue` (тернарный clamp как в C++: NaN проходит
//!   насквозь), `SetKeepSlider(int)`.
//!
//! Движковые зависимости (`EngFuncs::*`, `UI_*` draw/cursor,
//! `PlayLocalSound`, глобальные цвета/звуки, `uiStatic`) вынесены в
//! локальный trait [`SliderBackend`]; реализация движка — у интегратора.
//! Базовые классы `CMenuBaseItem`/`CMenuEditable` свёрнуты в поля
//! [`CMenuSlider`] (плоско); `CalcPosition`/`CalcSizes` и prompt-цвета
//! базового `VidInit` делегируются в `SliderBackend::base_vid_init`.
//!
//! Минимальные типы помечены `dedup` (см. SUMMARY.md): `Point`/`Size`
//! (Primitive.h), `CColor` (Color.h), константы `K_*`/`QMF_*`/`ETF_*`,
//! `EFocusAnimation`, цвета/звуки по умолчанию (BaseMenu.cpp).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

/// C: `#define UI_SLIDER_MAIN "gfx/shell/slider"` (Slider.h:20).
pub const UI_SLIDER_MAIN: &str = "gfx/shell/slider";

/// C: `#define K_LEFTARROW 130` (engine/keydefs.h:32). dedup.
pub const K_LEFTARROW: i32 = 130;
/// C: `#define K_RIGHTARROW 131` (engine/keydefs.h:33). dedup.
pub const K_RIGHTARROW: i32 = 131;
/// C: `#define K_MOUSE1 241` (engine/keydefs.h:158). dedup.
pub const K_MOUSE1: i32 = 241;

/// C: `QM_CHANGED` в enum `menuEvent_e` (EventSystem.h:67-75):
/// GOTFOCUS=1, LOSTFOCUS=2, RELEASED=3, CHANGED=4. dedup.
pub const QM_CHANGED: i32 = 4;

/// C: `QMF_DROPSHADOW = BIT(4)` (Primitive.h:56). dedup.
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// C: `QMF_SILENT = BIT(5)` (Primitive.h:57). dedup.
pub const QMF_SILENT: u32 = 1 << 5;
/// C: `QMF_NOTIFY = BIT(9)` (Primitive.h:60). dedup.
pub const QMF_NOTIFY: u32 = 1 << 9;

/// C: `ETF_FORCECOL = BIT(0)` (BaseMenu.h:178). dedup.
pub const ETF_FORCECOL: u32 = 1 << 0;
/// C: `ETF_SHADOW = BIT(1)` (BaseMenu.h:179). dedup.
pub const ETF_SHADOW: u32 = 1 << 1;

/// Флаги выравнивания текста (C: `enum ETextAlignment`, Primitive.h:73;
/// комбинации — OR битов). dedup, минимальная копия как `u32`.
pub const QM_CENTER: u32 = 0;
pub const QM_TOP: u32 = 1 << 0;
pub const QM_BOTTOM: u32 = 1 << 1;
pub const QM_LEFT: u32 = 1 << 2;
pub const QM_RIGHT: u32 = 1 << 3;
pub const QM_TOPLEFT: u32 = QM_TOP | QM_LEFT;

/// C: `enum EFocusAnimation` (Primitive.h:87-92). dedup.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EFocusAnimation {
    #[default]
    QM_NOFOCUSANIMATION = 0,
    /// just simple hightlight
    QM_HIGHLIGHTIFFOCUS = 1,
    /// pulse animation
    QM_PULSEIFFOCUS = 2,
}

/// C: `enum EFontSizes` (font/FontRenderer.h:32-46), ветка без
/// `CLIENT_DLL`: `QM_DEFAULTFONT = 0`. dedup.
pub const QM_DEFAULTFONT: i32 = 0;
pub const QM_SMALLFONT: i32 = 1;
pub const QM_BIGFONT: i32 = 2;
pub const QM_BOLDFONT: i32 = 3;
/// C: `#define UI_MED_CHAR_HEIGHT 26` (FontRenderer.h:22). dedup.
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
/// C: `#define UI_SMALL_CHAR_HEIGHT 20` (FontRenderer.h:19). dedup.
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;
/// C: `#define UI_BIG_CHAR_HEIGHT 40` (FontRenderer.h:29, без CS16CLIENT). dedup.
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;

/// C: `uiColorWhite = 0xFFFFFFFF` (BaseMenu.cpp:75), значение по
/// умолчанию глобали; рантайм-конфиг может переопределить — поэтому
/// цвет берётся через `SliderBackend`, а не напрямую отсюда. dedup.
pub const UI_COLOR_WHITE_DEFAULT: u32 = 0xFFFF_FFFF;
/// C: `uiColorHelp = 0xFF7F7F7F` (BaseMenu.cpp:68). dedup.
pub const UI_COLOR_HELP_DEFAULT: u32 = 0xFF7F_7F7F;
/// C: `uiInputBgColor = 0x80383838` (BaseMenu.cpp:73). dedup.
pub const UI_INPUT_BG_COLOR_DEFAULT: u32 = 0x8038_3838;

/// C: `uiSoundBuzz = "media/launch_deny2.wav"` (BaseMenu.cpp:61). dedup.
pub const UI_SOUND_BUZZ: &str = "media/launch_deny2.wav";
/// C: `uiSoundKey = "media/launch_select1.wav"` (BaseMenu.cpp:62). dedup.
pub const UI_SOUND_KEY: &str = "media/launch_select1.wav";

// ---------------------------------------------------------------------------
// Минимальные типы (dedup)
// ---------------------------------------------------------------------------

/// C-макрос `bound(min, num, max)` (Primitive.h:29):
/// `num >= min ? (num < max ? num : max) : min`.
/// При `min > max` возвращает `min` при `num < min`, иначе `max`, как макрос.
pub fn bound(min: f32, num: f32, max: f32) -> f32 {
    if num >= min {
        if num < max {
            num
        } else {
            max
        }
    } else {
        min
    }
}

/// C: `UI_CursorInRect(x, y, w, h)` (BaseMenu.cpp:149-156) — границы
/// включительно: курсор вне `[x, x+w] x [y, y+h]` -> `false`. dedup.
pub fn cursor_in_rect_xy(cursor_x: i32, cursor_y: i32, x: i32, y: i32, w: i32, h: i32) -> bool {
    if cursor_x < x || cursor_x > x + w {
        return false;
    }
    if cursor_y < y || cursor_y > y + h {
        return false;
    }
    true
}

/// C: `UnpackRGB(r, g, b, ulRGB)` (Utils.h:89-94). dedup.
pub fn unpack_rgb(ul_rgb: u32) -> (i32, i32, i32) {
    let r = ((ul_rgb & 0xFF00_00) >> 16) as i32;
    let g = ((ul_rgb & 0xFF00) >> 8) as i32;
    let b = (ul_rgb & 0xFF) as i32;
    (r, g, b)
}

/// dedup wave2: `Point`/`Size` — канон `xtypes` (Primitive.h). Локальный
/// `impl new` удалён: канонический `new` тождествен по сигнатуре (const fn);
/// derived `Eq` канона корректен (баг `Primitive.h:171` не воспроизводится).
pub use xtypes::{Point, Size};

/// C: `class CColor` (Color.h:20), минимальная копия без `ColorWrap`
/// r/g/b/a (Slider.cpp пользуется только `SetDefault`/`IsOk` через
/// базовый `VidInit`). dedup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CColor {
    pub rgba: u32,
    pub init: bool,
}

impl CColor {
    pub const fn new(rgba: u32) -> Self {
        CColor { rgba, init: false }
    }
    /// C: `Set(color)` — всегда ставит и помечает init.
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }
    /// C: `SetDefault(color)` — ставит только если ещё не init.
    pub fn set_default(&mut self, color: u32) {
        if !self.is_ok() {
            self.set(color);
        }
    }
    /// C: `IsOk()`.
    pub fn is_ok(&self) -> bool {
        self.init
    }
}

impl Default for CColor {
    fn default() -> Self {
        CColor::new(0)
    }
}

/// C: `enum cvarType_e` (Editable.h:34-38). dedup.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CvarType {
    CVAR_STRING = 0,
    #[default]
    CVAR_VALUE = 1,
}

// ---------------------------------------------------------------------------
// Engine deps -> локальный trait (stub у интегратора)
// ---------------------------------------------------------------------------

/// Локальная замена движковых зависимостей Slider.cpp: курсора и
/// `UI_CursorInRect` (`uiStatic.cursorX/Y`), скейла (`uiStatic.scaleX`),
/// `EngFuncs::ConsoleCharacterHeight/GetCvarFloat/CvarSetValue/
/// PlayLocalSound`, глобальных цветов (`uiColorWhite/uiColorHelp/
/// uiInputBgColor` из BaseMenu.cpp), отрисовки (`UI_DrawRectangleExt`,
/// `UI_DrawPic`, `UI_DrawString`, `DrawSetTextColor`,
/// `DrawConsoleString`), `_Event(QM_CHANGED)` (BaseItem::_Event ->
/// `onChanged`), `onCvarChange`/`WriteCvar` из Editable и проверки
/// `this == m_pParent->ItemAtCursor()`.
///
/// Все методы имеют default no-op/нулевые значения (кроме
/// `cursor_in_rect` — дефолт дословно повторяет BaseMenu.cpp), поэтому
/// чистая математика ползунка тестируется без движка.
pub trait SliderBackend {
    /// `uiStatic.cursorX`.
    fn cursor_x(&self) -> i32 {
        0
    }
    /// `uiStatic.cursorY`.
    fn cursor_y(&self) -> i32 {
        0
    }
    /// C: `UI_CursorInRect(x, y, w, h)` — включительно по краям.
    fn cursor_in_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        cursor_in_rect_xy(self.cursor_x(), self.cursor_y(), x, y, w, h)
    }
    /// `uiStatic.scaleX` (нужен только статус-текст в Draw).
    fn scale_x(&self) -> f32 {
        1.0
    }
    /// `EngFuncs::ConsoleCharacterHeight()`.
    fn console_character_height(&self) -> i32 {
        0
    }
    /// `EngFuncs::GetCvarFloat(name)`.
    fn get_cvar_float(&self, _name: &str) -> f32 {
        0.0
    }
    /// `EngFuncs::CvarSetValue(name, value)` — финальная запись cvar в
    /// движок из `CMenuEditable::WriteCvar` (вызывается только при
    /// `bUpdateImmediately` из `SetCvarValue`).
    fn cvar_set_value(&mut self, _name: &str, _value: f32) {}
    /// Callback `onCvarChange` из `CMenuEditable::SetCvarValue`
    /// (внутреннее изменение значения, до записи в движок).
    fn on_cvar_change(&mut self, _value: f32) {}
    /// C: `_Event(QM_CHANGED)` — диспетч в `onChanged` (BaseItem.cpp:129).
    fn event_changed(&mut self) {}
    /// `EngFuncs::PlayLocalSound(name)`; проверка `QMF_SILENT` — в
    /// `CMenuSlider::play_local_sound`, как `CMenuBaseItem::PlayLocalSound`.
    fn play_local_sound_raw(&mut self, _name: &str) {}
    /// `this == m_pParent->ItemAtCursor()`. В C++ при
    /// `QM_HIGHLIGHTIFFOCUS` родитель разыменовывается безусловно;
    /// интегратор здесь должен вернуть `false`, если родителя нет.
    fn is_item_at_cursor(&self) -> bool {
        false
    }
    /// Глобалка `uiColorWhite`.
    fn color_white(&self) -> u32 {
        UI_COLOR_WHITE_DEFAULT
    }
    /// Глобалка `uiColorHelp`.
    fn color_help(&self) -> u32 {
        UI_COLOR_HELP_DEFAULT
    }
    /// Глобалка `uiInputBgColor`.
    fn input_bg_color(&self) -> u32 {
        UI_INPUT_BG_COLOR_DEFAULT
    }
    /// Базовый `CMenuBaseItem::VidInit`: `CalcPosition` + `CalcSizes`
    /// (заполняет `sc_pos`/`sc_size`/`sc_ch_size`) и `SetDefault`
    /// prompt-цветов. Вызывается из `CMenuSlider::vid_init` ровно на том
    /// же месте, что `BaseClass::VidInit()` в C++ (после установки
    /// белых цветов слайдера и до расчёта шагов); prompt-`SetDefault`
    /// там — no-op, т.к. `init` уже выставлен белым. Реализация —
    /// у интегратора (Parent/ScreenWidth/scale), здесь пустой дефолт.
    fn base_vid_init(&mut self, _item: &mut CMenuSlider) {}
    /// `EngFuncs::DrawSetTextColor(r, g, b)`.
    fn draw_set_text_color(&mut self, _r: i32, _g: i32, _b: i32) {}
    /// `EngFuncs::DrawConsoleString(coord, str)`.
    fn draw_console_string(&mut self, _coord: Point, _text: &str) {}
    /// `UI_DrawRectangleExt(x, y, w, h, color, outlineWidth)`.
    fn draw_rectangle_ext(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _color: u32, _outline: i32) {}
    /// `UI_DrawPic(x, y, w, h, color, pic)`.
    fn draw_pic(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _color: u32, _pic: &str) {}
    /// `UI_DrawString(font, x, y, w, h, str, color, charH, justify, flags)`.
    #[allow(clippy::too_many_arguments)]
    fn draw_string(
        &mut self,
        _font: i32,
        _x: i32,
        _y: i32,
        _w: i32,
        _h: i32,
        _text: &str,
        _color: u32,
        _char_h: i32,
        _justify: u32,
        _flags: u32,
    ) {
    }
}

/// Пустой backend: только чистая математика, без побочных эффектов.
pub struct NoopSliderBackend;

impl SliderBackend for NoopSliderBackend {}

// ---------------------------------------------------------------------------
// CMenuSlider
// ---------------------------------------------------------------------------

/// C: `class CMenuSlider : public CMenuEditable` (Slider.h:24).
/// Поля `CMenuBaseItem`/`CMenuEditable` развёрнуты плоско и публичны
/// (в C++ часть была protected — интегратору/бэкенду нужен доступ
/// как минимум к `sc_*` в `base_vid_init`).
#[derive(Debug, Clone, PartialEq)]
pub struct CMenuSlider {
    // -- поля CMenuBaseItem (BaseItem.h:164-205), минимально нужные --
    pub i_flags: u32,
    pub pos: Point,
    pub size: Size,
    pub char_size: i32,
    pub sz_name: String,
    /// C: `const char *szStatusText` — `None` = NULL (Draw пропускает
    /// статус-блок); пустая строка в C++ — non-null и рисуется.
    pub sz_status_text: Option<String>,
    pub color_base: CColor,
    pub color_focus: CColor,
    pub e_text_alignment: u32,
    pub e_focus_animation: EFocusAnimation,
    /// C: `HFont font` (`typedef int HFont`).
    pub font: i32,
    /// C: `Point m_scPos` (scaled render position).
    pub sc_pos: Point,
    /// C: `Size m_scSize`.
    pub sc_size: Size,
    /// C: `int m_scChSize`.
    pub sc_ch_size: i32,

    // -- поля CMenuEditable (Editable.h:79-87), минимально нужные --
    /// C: `const char *m_szCvarName` — `None` = NULL.
    pub cvar_name: Option<String>,
    pub cvar_type: CvarType,
    /// C: `float m_flValue` — значение из `SetCvarValue` (не путать с
    /// `cur_value`: `UpdateEditable` пишет только в `cur_value`).
    pub cvar_value: f32,
    /// C: `float m_flOriginalValue`.
    pub cvar_original_value: f32,
    /// C: `bool bUpdateImmediately` (в C++ ctor Editable его не
    /// инициализирует — здесь честно `false`, см. SUMMARY.md NEEDS).
    pub b_update_immediately: bool,
    b_force_update: bool,

    // -- собственные поля Slider.h:57-66 --
    pub min_value: f32,
    pub max_value: f32,
    pub cur_value: f32,
    pub draw_step: f32,
    pub num_steps: i32,
    pub range: f32,
    /// C: `int m_iKeepSlider` — не bool: `SetKeepSlider(int)`.
    pub keep_slider: i32,
    pub slider_outline_width: i32,
    /// C: `Size m_scCenterBox`.
    pub center_box: Size,
}

impl Default for CMenuSlider {
    fn default() -> Self {
        Self::new()
    }
}

fn steps_from_dist(dist: i32, draw_step: f32) -> i32 {
    // C++: `numSteps = floor(dist / m_flDrawStep)` — int делится на float,
    // floor() даёт float, присваивание int усекает. При draw_step == 0
    // в C++ float->int переполнение — UB; Rust `as i32` насыщает
    // (inf -> MAX, -inf -> MIN, NaN -> 0), значение потом clamp'ится bound'ом.
    (dist as f32 / draw_step).floor() as i32
}

impl CMenuSlider {
    /// C: `CMenuSlider::CMenuSlider()` (Slider.cpp:22-37) поверх
    /// `CMenuBaseItem`/`CMenuEditable` ctor'ов.
    pub fn new() -> Self {
        let mut s = CMenuSlider {
            i_flags: 0,
            pos: Point::new(0, 0),
            size: Size::new(0, 0),
            char_size: 0,
            sz_name: String::new(),
            sz_status_text: None,
            color_base: CColor::new(0),
            color_focus: CColor::new(0),
            e_text_alignment: QM_TOPLEFT,
            e_focus_animation: EFocusAnimation::QM_NOFOCUSANIMATION,
            font: 0,
            sc_pos: Point::new(0, 0),
            sc_size: Size::new(0, 0),
            sc_ch_size: 0,
            cvar_name: None,
            cvar_type: CvarType::CVAR_STRING,
            cvar_value: 0.0,
            cvar_original_value: 0.0,
            b_update_immediately: false,
            b_force_update: false,
            min_value: 0.0,
            max_value: 0.0,
            cur_value: 0.0,
            draw_step: 0.0,
            num_steps: 0,
            range: 0.0,
            keep_slider: 0,
            slider_outline_width: 0,
            center_box: Size::new(0, 0),
        };
        s.set_char_size(QM_DEFAULTFONT);
        s.slider_outline_width = 6;
        s.size.w = 200;
        s.size.h = 2 + s.slider_outline_width * 2;
        s.range = 1.0;
        s.e_focus_animation = EFocusAnimation::QM_HIGHLIGHTIFFOCUS;
        s.i_flags |= QMF_DROPSHADOW;
        s
    }

    /// C: `CMenuBaseItem::SetCharSize(fs)` (BaseItem.cpp:100-121):
    /// `font = fs + 1`; charSize по switch, без default (неизвестный fs
    /// меняет только font). Ветки LIGHTBLUR/HEAVYBLUR за
    /// `MAINUI_RENDER_PICBUTTON_TEXT` в Slider не нужны — нет.
    pub fn set_char_size(&mut self, fs: i32) {
        self.font = fs + 1;
        match fs {
            QM_DEFAULTFONT | QM_BOLDFONT => self.char_size = UI_MED_CHAR_HEIGHT,
            QM_SMALLFONT => self.char_size = UI_SMALL_CHAR_HEIGHT,
            QM_BIGFONT => self.char_size = UI_BIG_CHAR_HEIGHT,
            _ => {}
        }
    }

    /// C: `CMenuSlider::Setup(min, max, range)` (Slider.h:40-45) —
    /// только присваивания, без clamp range и без пересчёта шагов.
    pub fn setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.range = range;
    }

    /// C: `SetCurrentValue` (Slider.h:46-50) — тернарный clamp дословно:
    /// `cur > max ? max : (cur < min ? min : cur)`. NaN не удовлетворяет
    /// обоим сравнениям и проходит как есть (в отличие от `bound`).
    pub fn set_current_value(&mut self, cur_value: f32) {
        self.cur_value = if cur_value > self.max_value {
            self.max_value
        } else if cur_value < self.min_value {
            self.min_value
        } else {
            cur_value
        };
    }

    /// C: `GetCurrentValue` (Slider.h:52).
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }

    /// C: `SetKeepSlider(int)` (Slider.h:55).
    pub fn set_keep_slider(&mut self, keep_slider: i32) {
        self.keep_slider = keep_slider;
    }

    /// C: `CMenuSlider::LinkCvar(name)` (Slider.h:35-38) ->
    /// `CMenuEditable::LinkCvar(name, CVAR_VALUE)` (Editable.cpp:31-41):
    /// ставит имя/тип, `m_bForceUpdate = true`, `UpdateCvar()`, сброс.
    pub fn link_cvar(&mut self, name: &str, backend: &mut dyn SliderBackend) {
        self.cvar_name = Some(name.to_owned());
        self.cvar_type = CvarType::CVAR_VALUE;
        self.b_force_update = true;
        self.update_cvar(backend);
        self.b_force_update = false;
    }

    /// C: `CMenuEditable::UpdateCvar()` (Editable.cpp:86-124), ветка
    /// `CVAR_VALUE` (единственная достижимая через Slider::LinkCvar).
    /// Callback-хук `onCvarGet` здесь не поддержан — см. SUMMARY.md.
    fn update_cvar(&mut self, backend: &mut dyn SliderBackend) {
        let mut have_update = self.b_force_update;
        match self.cvar_type {
            CvarType::CVAR_VALUE => {
                let val = backend.get_cvar_float(self.cvar_name.as_deref().unwrap_or(""));
                if self.b_force_update || self.cvar_original_value != val {
                    self.set_original_value(val, backend);
                    have_update = true;
                }
            }
            // C: ветка CVAR_STRING для слайдера недостижима (LinkCvar
            // форсит CVAR_VALUE) и не портируется в этом файле.
            CvarType::CVAR_STRING => {}
        }
        if have_update {
            self.update_editable(backend);
        }
    }

    /// C: `CMenuEditable::SetOriginalValue(val)` (Editable.cpp:79-84).
    fn set_original_value(&mut self, val: f32, backend: &mut dyn SliderBackend) {
        self.cvar_value = val;
        self.cvar_original_value = val;
        self.set_cvar_value(backend, self.cvar_original_value);
    }

    /// C: `CMenuEditable::SetCvarValue(value)` (Editable.cpp:50-56):
    /// `m_flValue = value`; `onCvarChange(this)`; при
    /// `bUpdateImmediately` — `WriteCvar()` (здесь: движковая запись
    /// через backend, без `onCvarWrite`-хука — см. SUMMARY.md).
    pub fn set_cvar_value(&mut self, backend: &mut dyn SliderBackend, value: f32) {
        self.cvar_value = value;
        backend.on_cvar_change(value);
        if self.b_update_immediately {
            let name = self.cvar_name.as_deref().unwrap_or("").to_owned();
            backend.cvar_set_value(&name, value);
        }
    }

    /// Последовательность «tell menu about changes» из Slider.cpp:
    /// `SetCvarValue(m_flCurValue)` затем `_Event(QM_CHANGED)`.
    fn notify_changed(&mut self, backend: &mut dyn SliderBackend) {
        let v = self.cur_value;
        self.set_cvar_value(backend, v);
        backend.event_changed();
    }

    /// C: `CMenuBaseItem::PlayLocalSound` (BaseItem.h:126-132):
    /// при `QMF_SILENT` звука нет в принципе.
    pub fn play_local_sound(&self, backend: &mut dyn SliderBackend, name: &str) {
        if self.i_flags & QMF_SILENT != 0 {
            return;
        }
        backend.play_local_sound_raw(name);
    }

    /// C: `CMenuSlider::VidInit()` (Slider.cpp:44-60).
    pub fn vid_init(&mut self, backend: &mut dyn SliderBackend) {
        if self.range < 0.05 {
            self.range = 0.05;
        }

        let white = backend.color_white();
        self.color_base.set_default(white);
        self.color_focus.set_default(white);

        backend.base_vid_init(self);

        // scale the center box
        self.center_box.w = (self.sc_size.w as f32 / 5.0) as i32;
        self.center_box.h = self.sc_size.h - self.slider_outline_width * 2;

        self.num_steps = (((self.max_value - self.min_value) / self.range) + 1.0) as i32;
        self.draw_step = (self.sc_size.w - self.slider_outline_width - self.center_box.w) as f32
            / self.num_steps as f32;
    }

    /// Значение по шагам: `bound(min, steps * range + min, max)`.
    fn value_from_steps(&self, steps: i32) -> f32 {
        bound(
            self.min_value,
            steps as f32 * self.range + self.min_value,
            self.max_value,
        )
    }

    /// Математика нажатия мыши (`KeyDown(K_MOUSE1)`, Slider.cpp:96-98):
    /// `dist = cursorX - (scPos.x + outline + centerBox.w)` — полная
    /// ширина бокса. Чистый расчёт без побочных эффектов.
    pub fn value_for_cursor_press(&self, cursor_x: i32) -> f32 {
        let dist = cursor_x - (self.sc_pos.x + self.slider_outline_width + self.center_box.w);
        self.value_from_steps(steps_from_dist(dist, self.draw_step))
    }

    /// Математика перетаскивания (`Draw`, Slider.cpp:175-177):
    /// `dist = cursorX - scPos.x - outline - (centerBox.w / 2)` —
    /// половина ширины бокса (int-деление). Чистый расчёт.
    pub fn value_for_cursor_drag(&self, cursor_x: i32) -> f32 {
        let dist = cursor_x - self.sc_pos.x - self.slider_outline_width - (self.center_box.w / 2);
        self.value_from_steps(steps_from_dist(dist, self.draw_step))
    }

    /// Математика позиции ползунка (`Draw`, Slider.cpp:189-191) для
    /// заданного значения (без clamp — в Draw cur уже clamp'нут):
    /// `scPos.x + outline/2 + (v-min)/(max-min) * (scSize.w - outline -
    /// centerBox.w)`, float -> int усечение. При `max == min` деление
    /// на ноль: в C++ UB на касте, в Rust `as i32` насыщает.
    pub fn slider_x_for_value(&self, value: f32) -> i32 {
        let x = self.sc_pos.x + (self.slider_outline_width / 2);
        let track = self.sc_size.w - self.slider_outline_width - self.center_box.w;
        (x as f32 + ((value - self.min_value) / (self.max_value - self.min_value)) * track as f32)
            as i32
    }

    /// C: `CMenuSlider::KeyUp` (Slider.cpp:62-73). Ключ не используется:
    /// отпускание любого ключа при зажатом ползунке шлёт notify.
    /// Всегда возвращает `true`.
    pub fn key_up(&mut self, _key: i32, backend: &mut dyn SliderBackend) -> bool {
        if self.keep_slider != 0 {
            self.notify_changed(backend);
            self.keep_slider = 0;
        }
        true
    }

    /// C: `CMenuSlider::KeyDown` (Slider.cpp:80-139).
    pub fn key_down(&mut self, key: i32, backend: &mut dyn SliderBackend) -> bool {
        match key {
            K_MOUSE1 => {
                if !backend.cursor_in_rect(
                    self.sc_pos.x,
                    self.sc_pos.y,
                    self.sc_size.w,
                    self.sc_size.h,
                ) {
                    self.keep_slider = 0;
                    return true;
                }

                self.keep_slider = 1;
                let cursor_x = backend.cursor_x();
                self.cur_value = self.value_for_cursor_press(cursor_x);
                self.notify_changed(backend);
                true
            }
            K_LEFTARROW => {
                self.cur_value -= self.range;
                if self.cur_value < self.min_value {
                    self.cur_value = self.min_value;
                    self.play_local_sound(backend, UI_SOUND_BUZZ);
                    return true;
                }
                self.notify_changed(backend);
                self.play_local_sound(backend, UI_SOUND_KEY);
                true
            }
            K_RIGHTARROW => {
                self.cur_value += self.range;
                if self.cur_value > self.max_value {
                    self.cur_value = self.max_value;
                    self.play_local_sound(backend, UI_SOUND_BUZZ);
                    return true;
                }
                self.notify_changed(backend);
                self.play_local_sound(backend, UI_SOUND_KEY);
                true
            }
            _ => false,
        }
    }

    /// C: `CMenuSlider::Draw` (Slider.cpp:146-203). Порядок вызовов
    /// backend'а повторяет C++: статус-текст, drag-update, rect, pic,
    /// строка имени.
    pub fn draw(&mut self, backend: &mut dyn SliderBackend) {
        let text_flags: u32 = if self.i_flags & QMF_DROPSHADOW != 0 {
            ETF_SHADOW
        } else {
            0
        };

        if self.sz_status_text.is_some() && (self.i_flags & QMF_NOTIFY) != 0 {
            let coord = Point::new(
                (self.sc_pos.x as f32 + 16.0 * backend.scale_x()) as i32,
                self.sc_pos.y + self.sc_size.h / 2 - backend.console_character_height() / 2,
            );
            let (r, g, b) = unpack_rgb(backend.color_help());
            backend.draw_set_text_color(r, g, b);
            let text = self.sz_status_text.as_deref().unwrap_or("");
            backend.draw_console_string(coord, text);
        }

        if self.keep_slider != 0 {
            if !backend.cursor_in_rect(
                self.sc_pos.x,
                self.sc_pos.y - 40,
                self.sc_size.w,
                self.sc_size.h + 80,
            ) {
                self.keep_slider = 0;
            } else {
                let cursor_x = backend.cursor_x();
                self.cur_value = self.value_for_cursor_drag(cursor_x);
                self.notify_changed(backend);
            }
        }

        // keep value in range
        self.cur_value = bound(self.min_value, self.cur_value, self.max_value);

        let slider_x = self.slider_x_for_value(self.cur_value);

        backend.draw_rectangle_ext(
            self.sc_pos.x + self.slider_outline_width / 2,
            self.sc_pos.y + self.slider_outline_width,
            self.sc_size.w - self.slider_outline_width,
            self.center_box.h,
            backend.input_bg_color(),
            self.slider_outline_width,
        );
        let pic_color = if self.e_focus_animation == EFocusAnimation::QM_HIGHLIGHTIFFOCUS
            && backend.is_item_at_cursor()
        {
            backend.color_help()
        } else {
            backend.color_white()
        };
        backend.draw_pic(
            slider_x,
            self.sc_pos.y,
            self.center_box.w,
            self.sc_size.h,
            pic_color,
            UI_SLIDER_MAIN,
        );

        let text_height = (self.sc_pos.y as f32 - self.sc_ch_size as f32 * 1.5) as i32;
        backend.draw_string(
            self.font,
            self.sc_pos.x,
            text_height,
            self.sc_size.w,
            self.sc_ch_size,
            &self.sz_name.clone(),
            backend.color_help(),
            self.sc_ch_size,
            self.e_text_alignment,
            text_flags | ETF_FORCECOL,
        );
    }

    /// C: `CMenuSlider::UpdateEditable` (Slider.cpp:205-210):
    /// `m_flCurValue = EngFuncs::GetCvarFloat(m_szCvarName)` — без clamp.
    pub fn update_editable(&mut self, backend: &mut dyn SliderBackend) {
        let fl_value = backend.get_cvar_float(self.cvar_name.as_deref().unwrap_or(""));
        self.cur_value = fl_value;
    }

    // -- Имена оригинала (тонкие алиасы для интегратора) --

    /// Алиас [`Self::setup`] под имя из Slider.h.
    pub fn Setup(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.setup(min_value, max_value, range)
    }
    /// Алиас [`Self::set_current_value`].
    pub fn SetCurrentValue(&mut self, cur_value: f32) {
        self.set_current_value(cur_value)
    }
    /// Алиас [`Self::get_current_value`].
    pub fn GetCurrentValue(&self) -> f32 {
        self.get_current_value()
    }
    /// Алиас [`Self::set_keep_slider`].
    pub fn SetKeepSlider(&mut self, keep_slider: i32) {
        self.set_keep_slider(keep_slider)
    }
    /// Алиас [`Self::link_cvar`].
    pub fn LinkCvar(&mut self, name: &str, backend: &mut dyn SliderBackend) {
        self.link_cvar(name, backend)
    }
    /// Алиас [`Self::vid_init`].
    pub fn VidInit(&mut self, backend: &mut dyn SliderBackend) {
        self.vid_init(backend)
    }
    /// Алиас [`Self::key_up`].
    pub fn KeyUp(&mut self, key: i32, backend: &mut dyn SliderBackend) -> bool {
        self.key_up(key, backend)
    }
    /// Алиас [`Self::key_down`].
    pub fn KeyDown(&mut self, key: i32, backend: &mut dyn SliderBackend) -> bool {
        self.key_down(key, backend)
    }
    /// Алиас [`Self::draw`].
    pub fn Draw(&mut self, backend: &mut dyn SliderBackend) {
        self.draw(backend)
    }
    /// Алиас [`Self::update_editable`].
    pub fn UpdateEditable(&mut self, backend: &mut dyn SliderBackend) {
        self.update_editable(backend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        cursor_x: i32,
        cursor_y: i32,
        scale_x: f32,
        console_char_height: i32,
        cvar_float: f32,
        item_at_cursor: bool,
        events: Vec<String>,
        sc_pos: Point,
        sc_size: Size,
        sc_ch_size: i32,
        base_color: u32,
    }

    impl MockBackend {
        fn new() -> Self {
            MockBackend {
                cursor_x: 0,
                cursor_y: 0,
                scale_x: 1.0,
                console_char_height: 18,
                cvar_float: 0.0,
                item_at_cursor: false,
                events: Vec::new(),
                sc_pos: Point::new(10, 20),
                sc_size: Size::new(200, 14),
                sc_ch_size: 26,
                base_color: 0xAABB_CCDD,
            }
        }
    }

    impl SliderBackend for MockBackend {
        fn cursor_x(&self) -> i32 {
            self.cursor_x
        }
        fn cursor_y(&self) -> i32 {
            self.cursor_y
        }
        fn scale_x(&self) -> f32 {
            self.scale_x
        }
        fn console_character_height(&self) -> i32 {
            self.console_char_height
        }
        fn get_cvar_float(&self, _name: &str) -> f32 {
            self.cvar_float
        }
        fn cvar_set_value(&mut self, name: &str, value: f32) {
            self.events.push(format!("cvar_set:{name}={value}"));
        }
        fn on_cvar_change(&mut self, value: f32) {
            self.events.push(format!("cvar_change:{value}"));
        }
        fn event_changed(&mut self) {
            self.events.push("changed".to_string());
        }
        fn play_local_sound_raw(&mut self, name: &str) {
            self.events.push(format!("sound:{name}"));
        }
        fn is_item_at_cursor(&self) -> bool {
            self.item_at_cursor
        }
        fn base_vid_init(&mut self, item: &mut CMenuSlider) {
            // Подделка CalcPosition/CalcSizes + prompt-цветов базы.
            item.sc_pos = self.sc_pos;
            item.sc_size = self.sc_size;
            item.sc_ch_size = self.sc_ch_size;
            item.color_base.set_default(self.base_color);
            item.color_focus.set_default(self.base_color);
        }
        fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32) {
            self.events.push(format!("set_text_color:{r},{g},{b}"));
        }
        fn draw_console_string(&mut self, coord: Point, text: &str) {
            self.events
                .push(format!("console_string:{},{}:{text}", coord.x, coord.y));
        }
        fn draw_rectangle_ext(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, outline: i32) {
            self.events
                .push(format!("rect:{x},{y},{w},{h},{color:08X},{outline}"));
        }
        fn draw_pic(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32, pic: &str) {
            self.events
                .push(format!("pic:{x},{y},{w},{h},{color:08X},{pic}"));
        }
        fn draw_string(
            &mut self,
            font: i32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            text: &str,
            color: u32,
            char_h: i32,
            justify: u32,
            flags: u32,
        ) {
            self.events.push(format!(
                "string:{font},{x},{y},{w},{h},{text},{color:08X},{char_h},{justify},{flags}"
            ));
        }
    }

    /// Готовый слайдер: min=0, max=10, range=0.5, sc=(10,20) 200x14 ->
    /// centerBox=40x2, numSteps=21, drawStep=154/21.
    fn ready_slider() -> (CMenuSlider, MockBackend) {
        let mut s = CMenuSlider::new();
        s.setup(0.0, 10.0, 0.5);
        let mut m = MockBackend::new();
        s.vid_init(&mut m);
        (s, m)
    }

    #[test]
    fn ctor_defaults() {
        let s = CMenuSlider::new();
        assert_eq!((s.size.w, s.size.h), (200, 14));
        assert_eq!(s.slider_outline_width, 6);
        assert_eq!(s.range, 1.0);
        assert_eq!((s.min_value, s.max_value, s.cur_value), (0.0, 0.0, 0.0));
        assert_eq!((s.draw_step, s.num_steps, s.keep_slider), (0.0, 0, 0));
        assert_eq!(s.e_focus_animation, EFocusAnimation::QM_HIGHLIGHTIFFOCUS);
        assert_eq!(s.i_flags & QMF_DROPSHADOW, QMF_DROPSHADOW);
        assert_eq!(s.char_size, UI_MED_CHAR_HEIGHT);
        assert_eq!(s.font, QM_DEFAULTFONT + 1);
        assert_eq!(s.e_text_alignment, QM_TOPLEFT);
        assert_eq!(s.sz_status_text, None);
        assert!(!s.color_base.is_ok() && s.color_base.rgba == 0);
    }

    #[test]
    fn set_char_size_variants() {
        let mut s = CMenuSlider::new();
        s.set_char_size(QM_SMALLFONT);
        assert_eq!((s.font, s.char_size), (QM_SMALLFONT + 1, UI_SMALL_CHAR_HEIGHT));
        s.set_char_size(QM_BIGFONT);
        assert_eq!((s.font, s.char_size), (QM_BIGFONT + 1, UI_BIG_CHAR_HEIGHT));
        s.set_char_size(QM_BOLDFONT);
        assert_eq!((s.font, s.char_size), (QM_BOLDFONT + 1, UI_MED_CHAR_HEIGHT));
        // Неизвестный fs: font меняется (fs+1 до switch), charSize — нет.
        s.set_char_size(99);
        assert_eq!((s.font, s.char_size), (100, UI_MED_CHAR_HEIGHT));
    }

    #[test]
    fn vid_init_steps_center_range_clamp_and_colors() {
        let (s, _m) = ready_slider();
        assert_eq!((s.center_box.w, s.center_box.h), (40, 2));
        assert_eq!(s.num_steps, 21);
        assert!((s.draw_step - 154.0 / 21.0).abs() < 1e-6);
        // Белый SetDefault слайдера раньше базового: prompt-цвет базы
        // (мок 0xAABBCCDD) не перезаписывает, init уже true.
        assert_eq!(s.color_base.rgba, UI_COLOR_WHITE_DEFAULT);
        assert_eq!(s.color_focus.rgba, UI_COLOR_WHITE_DEFAULT);
        assert!(s.color_base.is_ok() && s.color_focus.is_ok());

        // range < 0.05 поднимается ровно до 0.05.
        let mut s2 = CMenuSlider::new();
        s2.setup(0.0, 1.0, 0.01);
        let mut m2 = MockBackend::new();
        s2.vid_init(&mut m2);
        assert_eq!(s2.range, 0.05);

        // centerBox от другого scSize: 100x20 -> 20 x 8.
        let mut s3 = CMenuSlider::new();
        s3.setup(0.0, 10.0, 0.5);
        let mut m3 = MockBackend::new();
        m3.sc_size = Size::new(100, 20);
        s3.vid_init(&mut m3);
        assert_eq!((s3.center_box.w, s3.center_box.h), (20, 8));
        assert_eq!(s3.num_steps, 21);
        assert!((s3.draw_step - 74.0 / 21.0).abs() < 1e-6);
    }

    #[test]
    fn setup_no_recompute_and_set_current_value_clamp() {
        let mut s = CMenuSlider::new();
        s.setup(-2.0, 8.0, 0.25);
        assert_eq!((s.min_value, s.max_value, s.range), (-2.0, 8.0, 0.25));
        // Setup не трогает шаги — это делает только VidInit.
        assert_eq!((s.num_steps, s.draw_step), (0, 0.0));

        s.SetCurrentValue(100.0);
        assert_eq!(s.GetCurrentValue(), 8.0);
        s.SetCurrentValue(-100.0);
        assert_eq!(s.get_current_value(), -2.0);
        s.SetCurrentValue(3.5);
        assert_eq!(s.get_current_value(), 3.5);
        // Тернарный clamp C++: NaN проходит сквозь (bound дал бы min).
        s.set_current_value(f32::NAN);
        assert!(s.cur_value.is_nan());
    }

    #[test]
    fn pure_math_press_drag_and_slider_x() {
        let (s, _m) = ready_slider();
        // floor, а не trunc: -1/7.33 = -0.13 -> -1; trunc дал бы 0.
        assert_eq!(steps_from_dist(-1, s.draw_step), -1);
        assert_eq!(steps_from_dist(0, s.draw_step), 0);

        // Press: origin = 10 + 6 + 40 = 56 (полная ширина бокса).
        assert_eq!(s.value_for_cursor_press(56), 0.0);
        // dist=23 -> steps=3 -> 1.5 (dist=22 дал бы steps=2: 22*21/154=3.0
        // на границе float, не используем как точку).
        assert_eq!(s.value_for_cursor_press(79), 1.5);
        // Drag по тому же курсору: origin = 10 + 6 + 20 = 36 (половина
        // бокса), dist=43 -> steps=5 -> 2.5. Quirk press != drag.
        assert_eq!(s.value_for_cursor_drag(79), 2.5);
        assert_eq!(s.value_for_cursor_drag(36), 0.0);
        // Дальше max/min — clamp bound'ом.
        assert_eq!(s.value_for_cursor_press(10_000), 10.0);
        assert_eq!(s.value_for_cursor_drag(-10_000), 0.0);

        // value -> x: pos.x + 3 + frac * 154.
        assert_eq!(s.slider_x_for_value(0.0), 13);
        assert_eq!(s.slider_x_for_value(5.0), 90);
        assert_eq!(s.slider_x_for_value(10.0), 167);
        // 2.5/10*154 = 38.5 -> 13 + 38.5 = 51.5, усечение к int.
        assert_eq!(s.slider_x_for_value(2.5), 51);
    }

    #[test]
    fn pure_helpers_bound_and_cursor_in_rect() {
        assert_eq!(bound(0.0, 5.0, 10.0), 5.0);
        assert_eq!(bound(0.0, -1.0, 10.0), 0.0);
        assert_eq!(bound(0.0, 11.0, 10.0), 10.0);
        assert_eq!(bound(10.0, 5.0, 0.0), 10.0);
        // Границы включительно (BaseMenu.cpp:151-153).
        assert!(cursor_in_rect_xy(10, 20, 10, 20, 200, 14));
        assert!(cursor_in_rect_xy(210, 34, 10, 20, 200, 14));
        assert!(!cursor_in_rect_xy(211, 34, 10, 20, 200, 14));
        assert!(!cursor_in_rect_xy(210, 35, 10, 20, 200, 14));
        assert!(!cursor_in_rect_xy(9, 20, 10, 20, 200, 14));
        assert_eq!(unpack_rgb(0xFF7F7F7F), (127, 127, 127));
        assert_eq!(unpack_rgb(0xFF0000), (255, 0, 0));
    }

    #[test]
    fn color_set_default_only_first() {
        let mut c = CColor::new(0);
        assert!(!c.is_ok());
        c.set_default(0x1111);
        assert_eq!((c.rgba, c.init), (0x1111, true));
        c.set_default(0x2222);
        assert_eq!(c.rgba, 0x1111);
        c.set(0x3333);
        assert_eq!(c.rgba, 0x3333);
    }

    #[test]
    fn key_up_flushes_only_when_keeping_and_always_true() {
        let (mut s, mut m) = ready_slider();
        s.set_current_value(2.5);
        // Не удерживаем: ни событий, но true для любого ключа.
        assert!(s.key_up(12345, &mut m));
        assert!(m.events.is_empty());

        s.SetKeepSlider(1);
        // Порядок как в C++: SetCvarValue, _Event, потом keep=false.
        assert!(s.KeyUp(K_MOUSE1, &mut m));
        assert_eq!(m.events, vec!["cvar_change:2.5", "changed"]);
        assert_eq!(s.keep_slider, 0);
        // Повторный KeyUp — снова true, без событий.
        assert!(s.key_up(K_MOUSE1, &mut m));
        assert_eq!(m.events.len(), 2);
    }

    #[test]
    fn key_down_arrows_notify_buzz_and_boundary() {
        let (mut s, mut m) = ready_slider();
        assert_eq!(s.cur_value, 0.0);

        assert!(s.key_down(K_RIGHTARROW, &mut m));
        assert_eq!(s.cur_value, 0.5);
        assert_eq!(
            m.events,
            vec!["cvar_change:0.5", "changed", "sound:media/launch_select1.wav"]
        );

        m.events.clear();
        assert!(s.key_down(K_LEFTARROW, &mut m));
        assert_eq!(s.cur_value, 0.0);
        assert_eq!(
            m.events,
            vec!["cvar_change:0", "changed", "sound:media/launch_select1.wav"]
        );

        // На min и шаг влево: clamp + buzz, без notify (C++ return раньше).
        m.events.clear();
        assert!(s.key_down(K_LEFTARROW, &mut m));
        assert_eq!(s.cur_value, 0.0);
        assert_eq!(m.events, vec!["sound:media/launch_deny2.wav"]);

        // На max и шаг вправо: аналогично.
        s.set_current_value(10.0);
        m.events.clear();
        assert!(s.key_down(K_RIGHTARROW, &mut m));
        assert_eq!(s.cur_value, 10.0);
        assert_eq!(m.events, vec!["sound:media/launch_deny2.wav"]);

        // Чужие ключи не обработаны.
        m.events.clear();
        assert!(!s.KeyDown(65, &mut m));
        assert!(m.events.is_empty());
    }

    #[test]
    fn key_down_mouse_press_math_and_outside() {
        let (mut s, mut m) = ready_slider();
        m.cursor_x = 79;
        m.cursor_y = 27;
        assert!(s.key_down(K_MOUSE1, &mut m));
        assert_eq!(s.keep_slider, 1);
        assert_eq!(s.cur_value, 1.5);
        assert_eq!(m.events, vec!["cvar_change:1.5", "changed"]);

        // Вне rect: keep сброшен, true, значение и события не тронуты.
        s.set_keep_slider(1);
        s.set_current_value(5.0);
        m.events.clear();
        m.cursor_y = 100;
        assert!(s.KeyDown(K_MOUSE1, &mut m));
        assert_eq!(s.keep_slider, 0);
        assert_eq!(s.cur_value, 5.0);
        assert!(m.events.is_empty());
    }

    #[test]
    fn silent_suppresses_sounds_but_not_notify() {
        let (mut s, mut m) = ready_slider();
        s.i_flags |= QMF_SILENT;
        // Buzz на границе подавлен полностью.
        assert!(s.key_down(K_LEFTARROW, &mut m));
        assert!(m.events.is_empty());
        // Обычный шаг: notify есть, key-звука нет.
        assert!(s.key_down(K_RIGHTARROW, &mut m));
        assert_eq!(m.events, vec!["cvar_change:0.5", "changed"]);
    }

    #[test]
    fn draw_basic_rect_pic_string_focus() {
        let (mut s, mut m) = ready_slider();
        s.sz_name = "Speed".to_string();
        s.set_current_value(5.0);

        // Не под курсором: pic белым; статус при NOTIFY==0 пропускается.
        s.draw(&mut m);
        assert_eq!(
            m.events,
            vec![
                "rect:13,26,194,2,80383838,6",
                "pic:90,20,40,14,FFFFFFFF,gfx/shell/slider",
                // y = 20 - 26*1.5 = -19; flags = ETF_SHADOW|ETF_FORCECOL = 3
                "string:1,10,-19,200,26,Speed,FF7F7F7F,26,5,3",
            ]
        );

        // Под курсором + highlight-анимация: pic цветом uiColorHelp.
        m.events.clear();
        m.item_at_cursor = true;
        s.Draw(&mut m);
        assert_eq!(m.events[1], "pic:90,20,40,14,FF7F7F7F,gfx/shell/slider");

        // Анимация выключена — снова белый, даже под курсором.
        s.e_focus_animation = EFocusAnimation::QM_NOFOCUSANIMATION;
        m.events.clear();
        s.draw(&mut m);
        assert_eq!(m.events[1], "pic:90,20,40,14,FFFFFFFF,gfx/shell/slider");
    }

    #[test]
    fn draw_status_notify_text() {
        let (mut s, mut m) = ready_slider();
        s.sz_status_text = Some("hint".to_string());
        s.i_flags |= QMF_NOTIFY;
        m.scale_x = 2.0;
        // coord.x = 10 + 16*2 = 42; coord.y = 20 + 14/2 - 18/2 = 18.
        s.draw(&mut m);
        assert_eq!(m.events[0], "set_text_color:127,127,127");
        assert_eq!(m.events[1], "console_string:42,18:hint");
        assert_eq!(m.events.len(), 5);

        // Без QMF_NOTIFY статус не рисуется, даже если текст задан.
        let (mut s2, mut m2) = ready_slider();
        s2.sz_status_text = Some("hint".to_string());
        s2.draw(&mut m2);
        assert_eq!(m2.events.len(), 3);
        assert!(m2.events.iter().all(|e| !e.contains("hint")));
    }

    #[test]
    fn draw_drag_inside_expanded_rect_updates_before_draw() {
        let (mut s, mut m) = ready_slider();
        s.set_current_value(5.0);
        s.set_keep_slider(1);
        m.cursor_x = 79;
        // Расширенный rect из C++: y=20-40=-20, h=14+80=94 -> y в [-20,74]
        // включительно (UI_CursorInRect: вне — только cursorY > y+h).
        // 74 — нижняя граница, ниже исходного rect (20..34).
        m.cursor_y = 74;
        s.draw(&mut m);
        assert_eq!(s.keep_slider, 1);
        assert_eq!(s.cur_value, 2.5);
        // Сначала notify, потом rect/pic/string; pic x при 2.5 -> 51.
        assert_eq!(
            m.events,
            vec![
                "cvar_change:2.5",
                "changed",
                "rect:13,26,194,2,80383838,6",
                "pic:51,20,40,14,FFFFFFFF,gfx/shell/slider",
                "string:1,10,-19,200,26,,FF7F7F7F,26,5,3",
            ]
        );
    }

    #[test]
    fn draw_drag_outside_expanded_rect_releases_without_notify() {
        let (mut s, mut m) = ready_slider();
        s.set_current_value(5.0);
        s.set_keep_slider(1);
        m.cursor_x = 79;
        // На 1 ниже расширенного rect: верх 20-40=-20 + высота 14+80=94
        // -> граница 74 включительно, 75 уже снаружи, drag отменён.
        m.cursor_y = 75;
        s.draw(&mut m);
        assert_eq!(s.keep_slider, 0);
        assert_eq!(s.cur_value, 5.0);
        assert!(m.events.iter().all(|e| !e.starts_with("cvar_change")));
        assert!(m.events.contains(&"pic:90,20,40,14,FFFFFFFF,gfx/shell/slider".to_string()));
    }

    #[test]
    fn update_editable_no_clamp_then_draw_clamps() {
        let (mut s, mut m) = ready_slider();
        s.cvar_name = Some("vol".to_string());
        m.cvar_float = 42.0;
        s.UpdateEditable(&mut m);
        // Как в C++: без clamp и без notify.
        assert_eq!(s.cur_value, 42.0);
        assert!(m.events.is_empty());

        // Draw clamp'ит в max и рисует ползунок в конце трека.
        s.draw(&mut m);
        assert_eq!(s.cur_value, 10.0);
        assert!(m.events.contains(&"pic:167,20,40,14,FFFFFFFF,gfx/shell/slider".to_string()));
    }

    #[test]
    fn link_cvar_value_immediate_and_not() {
        // Не immediate: SetOriginalValue -> SetCvarValue (только change),
        // UpdateEditable подтягивает cur тем же GetCvarFloat.
        let mut s = CMenuSlider::new();
        let mut m = MockBackend::new();
        m.cvar_float = 2.5;
        s.LinkCvar("vol", &mut m);
        assert_eq!(s.cvar_name.as_deref(), Some("vol"));
        assert_eq!(s.cvar_type, CvarType::CVAR_VALUE);
        assert_eq!(s.cvar_value, 2.5);
        assert_eq!(s.cvar_original_value, 2.5);
        assert_eq!(s.cur_value, 2.5);
        assert_eq!(m.events, vec!["cvar_change:2.5"]);

        // Immediate: между change и следующим шагом — запись в движок.
        let mut s2 = CMenuSlider::new();
        s2.b_update_immediately = true;
        let mut m2 = MockBackend::new();
        m2.cvar_float = 2.5;
        s2.link_cvar("vol", &mut m2);
        assert_eq!(
            m2.events,
            vec!["cvar_change:2.5", "cvar_set:vol=2.5"]
        );
        assert_eq!(s2.cur_value, 2.5);
    }

    #[test]
    fn noop_backend_pure_math() {
        let mut s = CMenuSlider::new();
        s.setup(0.0, 10.0, 0.5);
        // Noop base_vid_init не заполняет sc_* — шаги от нулей, но
        // VidInit не паникует; ставим sc_* руками, как CalcSizes.
        s.sc_pos = Point::new(10, 20);
        s.sc_size = Size::new(200, 14);
        s.sc_ch_size = 26;
        let mut b = NoopSliderBackend;
        s.vid_init(&mut b);
        assert_eq!(s.num_steps, 21);
        assert_eq!(s.key_down(K_RIGHTARROW, &mut b), true);
        assert_eq!(s.cur_value, 0.5);
    }
}
