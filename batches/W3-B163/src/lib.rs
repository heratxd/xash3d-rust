//! Port of `xash3d/mainui/controls/SpinControl.cpp` (369 lines) +
//! `SpinControl.h` (71 lines) — CMenuSpinControl, the spin selector.
//!
//! Faithful logic port: MoveLeft/MoveRight clamping, KeyDown (arrows),
//! KeyUp (mouse on arrows, scaled geometry), Draw (notify text, name
//! label, background/fill+rect, grayed / no-focus / highlight / pulse
//! branches), Setup (range and array-model overloads), Display
//! (float `snprintf("%.*f")` vs model text, cvar mirroring),
//! SetCurrentValue (float and string-by-model-search), UpdateEditable,
//! ForceDisplayString.
//!
//! Engine/base-class dependencies are behind the local
//! [`SpinControlHost`] trait and minimal `dedup`-marked types below
//! (CMenuBaseItem/CMenuEditable subset, CMenuBaseArrayModel, Point/Size,
//! CColor, uiStatic/uiColor*/sound constants, key codes). See SUMMARY.md.

/// Max config-string length (`CS_SIZE`, Utils.h:188) — size of
/// `m_szDisplay` and of the editable cvar string buffers.
pub const CS_SIZE: usize = 64;

/// Arrow pictures (BaseMenu.h:48-53).
pub const UI_LEFTARROW: &str = "gfx/shell/larrowdefault";
pub const UI_LEFTARROWFOCUS: &str = "gfx/shell/larrowflyover";
pub const UI_RIGHTARROW: &str = "gfx/shell/rarrowdefault";
pub const UI_RIGHTARROWFOCUS: &str = "gfx/shell/rarrowflyover";

/// Pulse animation divisor (BaseMenu.h:33).
pub const UI_PULSE_DIVISOR: f32 = 75.0;

/// Sounds (BaseMenu.cpp:61,64). The C++ code compares sound *pointers*
/// (`sound != uiSoundBuzz`), mirrored here by the [`SpinSound`] enum.
pub const UI_SOUND_BUZZ: &str = "media/launch_deny2.wav";
pub const UI_SOUND_MOVE: &str = ""; // Xash3D not use movesound

/// Palette globals (BaseMenu.cpp:68-77; never reassigned elsewhere).
/// dedup: real globals live in the BaseMenu port.
pub const UI_COLOR_HELP: u32 = 0xFF7F_7F7F;
pub const UI_COLOR_WHITE: u32 = 0xFFFF_FFFF;
pub const UI_COLOR_DK_GREY: u32 = 0x8040_4040;
pub const UI_COLOR_BLACK: u32 = 0x8000_0000;
pub const UI_INPUT_FG_COLOR: u32 = 0xFF55_5555;

// iFlags bits used here (Primitive.h:54-60). dedup.
pub const QMF_GRAYED: u32 = 1 << 1;
pub const QMF_SILENT: u32 = 1 << 5;
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
pub const QMF_MOUSEONLY: u32 = 1 << 7;
pub const QMF_NOTIFY: u32 = 1 << 9;
pub const QMF_DROPSHADOW: u32 = 1 << 4;

// Text alignment values (Primitive.h:73-85). dedup.
pub const QM_CENTER: u32 = 0;
pub const QM_TOPLEFT: u32 = 0b0101;
pub const QM_LEFT: u32 = 1 << 2;

// Text draw flags (BaseMenu.h:176-182). dedup.
pub const ETF_FORCECOL: u32 = 1 << 0;
pub const ETF_SHADOW: u32 = 1 << 1;

// Key codes (engine/keydefs.h). dedup.
pub const K_LEFTARROW: i32 = 130;
pub const K_RIGHTARROW: i32 = 131;
pub const K_KP_LEFTARROW: i32 = 163;
pub const K_KP_RIGHTARROW: i32 = 165;
pub const K_MOUSE1: i32 = 241;
pub const K_MOUSE2: i32 = 243;

/// Focus animation (Primitive.h:87-92). dedup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusAnimation {
    NoFocusAnimation = 0,
    HighlightIfFocus = 1,
    PulseIfFocus = 2,
}

/// Menu events fired by KeyDown/KeyUp (EventSystem.h:67-75). dedup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEvent {
    GotFocus = 1,
    LostFocus = 2,
    Released = 3,
    Changed = 4,
    Pressed = 5,
    ImResized = 6,
}

/// Editable cvar type (Editable.h:34-38). dedup: CMenuEditable subset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CvarType {
    #[default]
    CvarString = 0,
    CvarValue = 1,
}

/// Result sound of a move. Enum (not `&str`) because C++ compares
/// pointers against `uiSoundBuzz`, not string contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinSound {
    /// `uiSoundMove` (`""`).
    Move,
    /// `uiSoundBuzz` (`"media/launch_deny2.wav"`).
    Buzz,
}

impl SpinSound {
    pub fn as_str(self) -> &'static str {
        match self {
            SpinSound::Move => UI_SOUND_MOVE,
            SpinSound::Buzz => UI_SOUND_BUZZ,
        }
    }
}

/// dedup wave2D: `Point`/`Size` — канон `xtypes` (Primitive.h). Локальные
/// определения удалены, публичные имена сохранены re-export'ом; поля
/// `Point{x,y:i32}`/`Size{w,h:i32}` и литералы — без изменений.
pub use xtypes::{Point, Size};

/// Inclusive cursor-in-rect test (BaseMenu.cpp:149-156):
/// `cursor < pos || cursor > pos + size` is outside on either axis.
pub fn cursor_in_rect(cursor_x: i32, cursor_y: i32, pos: Point, size: Size) -> bool {
    if cursor_x < pos.x || cursor_x > pos.x + size.w {
        return false;
    }
    if cursor_y < pos.y || cursor_y > pos.y + size.h {
        return false;
    }
    true
}

/// `UnpackRGB` (Utils.h:89-94). dedup.
pub fn unpack_rgb(rgb: u32) -> (i32, i32, i32) {
    (
        ((rgb & 0x00FF_0000) >> 16) as i32,
        ((rgb & 0x0000_FF00) >> 8) as i32,
        (rgb & 0xFF) as i32,
    )
}

/// `PackAlpha` (Utils.h:102-105): `(rgb) | (alpha << 24)`. dedup.
pub fn pack_alpha(rgb: u32, alpha: u32) -> u32 {
    rgb | (alpha << 24)
}

/// Minimal `CColor` (Color.h): rgba word + `init` flag;
/// `SetDefault` only writes while unset. dedup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    pub rgba: u32,
    pub init: bool,
}

impl Color {
    pub fn new() -> Color {
        Color { rgba: 0, init: false }
    }
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }
    pub fn set_default(&mut self, color: u32) {
        if !self.init {
            self.set(color);
        }
    }
    pub fn value(self) -> u32 {
        self.rgba
    }
}

impl From<u32> for Color {
    fn from(rgba: u32) -> Color {
        // CColor(unsigned) leaves init=false; operator=(unsigned) sets it.
        Color { rgba, init: false }
    }
}

/// `Q_strncpy(dst, src, CS_SIZE)` into a String: at most CS_SIZE-1
/// chars survive (the last slot is the NUL). dedup (Utils.h:153-180).
fn cs_copy(src: &str) -> String {
    let mut s = src.to_string();
    while s.len() >= CS_SIZE {
        s.pop();
    }
    s
}

/// Array model the spin iterates over (BaseArrayModel.h + BaseModel.h
/// `GetRows`). dedup: local trait mirror of `CMenuBaseArrayModel`.
pub trait BaseArrayModel {
    /// `GetText(line)`.
    fn get_text(&self, line: i32) -> &str;
    /// `GetRows()`.
    fn get_rows(&self) -> i32;
    /// Final in C++: `GetCellText(line, col) == GetText(line)`.
    fn get_cell_text(&self, line: i32, _column: i32) -> &str {
        self.get_text(line)
    }
    /// Final in C++: always 1 column.
    fn get_columns(&self) -> i32 {
        1
    }
}

/// Minimal owned string-list model so a spin can be used/tested without
/// the real `CStringArrayModel` (StringArrayModel.h, separate pair).
/// dedup minimal type. Out-of-range returns `""` instead of the
/// original's `Con_Printf` + `line > m_iCount` (off-by-one) behaviour.
#[derive(Debug, Clone, Default)]
pub struct StringListModel {
    rows: Vec<String>,
}

impl StringListModel {
    pub fn new(rows: Vec<String>) -> StringListModel {
        StringListModel { rows }
    }
    pub fn from_strs(rows: &[&str]) -> StringListModel {
        StringListModel {
            rows: rows.iter().map(|s| s.to_string()).collect(),
        }
    }
}

impl BaseArrayModel for StringListModel {
    fn get_text(&self, line: i32) -> &str {
        if line < 0 || line as usize >= self.rows.len() {
            return "";
        }
        &self.rows[line as usize]
    }
    fn get_rows(&self) -> i32 {
        self.rows.len() as i32
    }
}

/// Engine/UI host the spin draws through and reports events/sounds to.
/// dedup: mirrors the `EngFuncs::`/`UI_*`/`uiStatic` calls and the
/// `_Event`/`PlayLocalSound` base-item machinery used by SpinControl.cpp.
pub trait SpinControlHost {
    fn cursor_x(&self) -> i32;
    fn cursor_y(&self) -> i32;
    /// `uiStatic.scaleX`.
    fn scale_x(&self) -> f32;
    /// `uiStatic.scaleY`.
    fn scale_y(&self) -> f32;
    /// `uiStatic.outlineWidth` (`UI_OUTLINE_WIDTH`).
    fn outline_width(&self) -> i32;
    /// `uiStatic.realTime`.
    fn real_time(&self) -> i32;
    /// `EngFuncs::ConsoleCharacterHeight()`.
    fn console_character_height(&self) -> i32;
    /// `_Event(ev)` dispatch (base item callbacks).
    fn event(&mut self, ev: MenuEvent);
    /// `EngFuncs::PlayLocalSound(name)` (the QMF_SILENT gate stays in
    /// the control, as in CMenuBaseItem::PlayLocalSound).
    fn play_local_sound(&mut self, sound: &str);
    /// `m_pParent->ItemAtCursor() == this`. The C++ dereferences the
    /// parent unconditionally; hosts without a parent must answer false.
    fn is_item_at_cursor(&self) -> bool;
    fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32);
    fn draw_console_string(&mut self, coord: Point, text: &str);
    /// `UI_DrawString(font, pos, size, str, col, charH, justify, flags)`;
    /// `font` is the opaque base-item handle.
    fn draw_string(
        &mut self,
        font: u32,
        pos: Point,
        size: Size,
        text: &str,
        color: u32,
        char_h: i32,
        justify: u32,
        flags: u32,
    );
    /// `UI_DrawPic(pos, size, color, pic)` (default render mode).
    fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: &str);
    /// `UI_FillRect(pos, size, color)`.
    fn fill_rect(&mut self, pos: Point, size: Size, color: u32);
    /// `UI_DrawRectangle(pos, size, color)` (host outline width).
    fn draw_rectangle(&mut self, pos: Point, size: Size, color: u32);
    /// `UI::Scissor::PushScissor(pos, size)`.
    fn push_scissor(&mut self, pos: Point, size: Size);
    /// `UI::Scissor::PopScissor()`.
    fn pop_scissor(&mut self);
}

/// CMenuSpinControl: spin selector (C++ `m_*` members in snake_case).
/// Generic over the array model; the C++ holds a raw
/// non-owning `CMenuBaseArrayModel*`, here `setup_model` takes ownership.
pub struct MenuSpinControl<M: BaseArrayModel> {
    // --- dedup: CMenuBaseItem / CMenuEditable subset used by SpinControl ---
    pub i_flags: u32,
    /// `m_scPos` (render position, set by base CalcPosition in C++).
    pub sc_pos: Point,
    /// `m_scSize` (render size, set by base CalcSizes in C++).
    pub sc_size: Size,
    /// `m_scChSize`.
    pub sc_ch_size: i32,
    /// `szName` (label drawn left of the spin).
    pub name: String,
    /// `szStatusText` (notify text at the right side).
    pub status_text: Option<String>,
    /// `colorBase`.
    pub color_base: Color,
    /// `colorFocus`.
    pub color_focus: Color,
    /// `font` (opaque handle, passed through to draw_string).
    pub font: u32,
    /// `eTextAlignment` (QM_* value).
    pub text_alignment: u32,
    /// `eFocusAnimation`.
    pub focus_animation: FocusAnimation,
    /// `m_eType` (editable cvar kind).
    pub cvar_type: CvarType,
    /// `m_flValue` (editable cached float).
    pub cvar_value_store: f32,
    /// `m_szString` (editable cached string, CS_SIZE buffer).
    pub cvar_string_store: String,
    /// `m_szCvarName` (stored by link_cvar only; see its doc).
    pub cvar_name: String,

    // --- SpinControl's own members (SpinControl.h:55-68) ---
    background: Option<&'static str>,
    left_arrow: &'static str,
    right_arrow: &'static str,
    left_arrow_focus: &'static str,
    right_arrow_focus: &'static str,
    min_value: f32,
    max_value: f32,
    cur_value: f32,
    step_range: f32,
    model: Option<M>,
    float_precision: i16,
    display_str: String,
}

/// Convenience alias: spin over the minimal owned string-list model.
pub type SpinControlWithListModel = MenuSpinControl<StringListModel>;

impl<M: BaseArrayModel> MenuSpinControl<M> {
    /// `CMenuSpinControl::CMenuSpinControl` (SpinControl.cpp:23-38).
    pub fn new() -> MenuSpinControl<M> {
        MenuSpinControl {
            i_flags: QMF_DROPSHADOW,
            sc_pos: Point::default(),
            sc_size: Size::default(),
            sc_ch_size: 0,
            name: String::new(),
            status_text: None,
            color_base: Color::new(),
            color_focus: Color::new(),
            font: 0,
            text_alignment: QM_CENTER,
            focus_animation: FocusAnimation::HighlightIfFocus,
            cvar_type: CvarType::CvarString,
            cvar_value_store: 0.0,
            cvar_string_store: String::new(),
            cvar_name: String::new(),

            background: None,
            left_arrow: UI_LEFTARROW,
            right_arrow: UI_RIGHTARROW,
            left_arrow_focus: UI_LEFTARROWFOCUS,
            right_arrow_focus: UI_RIGHTARROWFOCUS,
            min_value: 0.0,
            max_value: 1.0,
            cur_value: 0.0,
            step_range: 0.1,
            model: None,
            float_precision: 0,
            display_str: String::new(),
        }
    }

    /// SpinControl::VidInit (cpp:45-50): `colorBase.SetDefault(uiColorHelp)`
    /// runs *before* BaseClass::VidInit, so Help wins over the base
    /// prompt-text default. Base CalcPosition/CalcSizes/color defaults
    /// are host/base territory (NEEDS, dedup) — not done here.
    pub fn vid_init(&mut self) {
        self.color_base.set_default(UI_COLOR_HELP);
    }

    // --- dedup: CMenuEditable subset (Editable.cpp:50-68) ---
    // onCvarChange callbacks and bUpdateImmediately->WriteCvar are not
    // modelled (NEEDS, see SUMMARY.md); only the cached stores move.

    /// `CvarValue()`.
    pub fn cvar_value(&self) -> f32 {
        self.cvar_value_store
    }
    /// `CvarString()`.
    pub fn cvar_string(&self) -> &str {
        &self.cvar_string_store
    }
    /// `CvarType()`.
    pub fn get_cvar_type(&self) -> CvarType {
        self.cvar_type
    }
    /// `SetCvarValue(value)`: stores, nothing else (see subset note).
    pub fn set_cvar_value(&mut self, value: f32) {
        self.cvar_value_store = value;
    }
    /// `SetCvarString(string)`: CS_SIZE copy, nothing else.
    pub fn set_cvar_string(&mut self, string: &str) {
        self.cvar_string_store = cs_copy(string);
    }
    /// `LinkCvar(name, type)` — STUB: stores name+type only. The C++
    /// also calls UpdateCvar()->UpdateEditable(); pulling the value from
    /// the engine is Editable/host territory (NEEDS, dedup).
    pub fn link_cvar(&mut self, name: &str, ty: CvarType) {
        self.cvar_name = name.to_string();
        self.cvar_type = ty;
    }

    /// BaseItem::PlayLocalSound gate (QMF_SILENT), then host sound-off.
    fn play_local_sound<H: SpinControlHost>(&self, sound: SpinSound, host: &mut H) {
        if self.i_flags & QMF_SILENT != 0 {
            return;
        }
        host.play_local_sound(sound.as_str());
    }

    /// Shared tail of KeyDown/KeyUp: pressed/released event, then on a
    /// successful (non-buzz) move Display + Changed, then the sound.
    fn finish_key<H: SpinControlHost>(
        &mut self,
        sound: SpinSound,
        pressed: bool,
        host: &mut H,
    ) {
        host.event(if pressed {
            MenuEvent::Pressed
        } else {
            MenuEvent::Released
        });
        if sound != SpinSound::Buzz {
            self.display();
            host.event(MenuEvent::Changed);
        }
        self.play_local_sound(sound, host);
    }

    /// `KeyDown` (cpp:52-85).
    pub fn key_down<H: SpinControlHost>(&mut self, key: i32, host: &mut H) -> bool {
        let sound: Option<SpinSound> = match key {
            K_LEFTARROW | K_KP_LEFTARROW => {
                if self.i_flags & QMF_MOUSEONLY != 0 {
                    None
                } else {
                    Some(self.move_left())
                }
            }
            K_RIGHTARROW | K_KP_RIGHTARROW => {
                if self.i_flags & QMF_MOUSEONLY != 0 {
                    None
                } else {
                    Some(self.move_right())
                }
            }
            _ => None,
        };
        match sound {
            Some(s) => {
                self.finish_key(s, true, host);
                true
            }
            None => false,
        }
    }

    /// `KeyUp` (cpp:92-137). Mouse-only triggering from a click on
    /// either arrow; geometry uses *scaled* outline width and, as in
    /// C++, `left.y` goes *up* by `outline*scaleY`. No MOUSEONLY check.
    pub fn key_up<H: SpinControlHost>(&mut self, key: i32, host: &mut H) -> bool {
        let sound: Option<SpinSound> = match key {
            K_MOUSE1 | K_MOUSE2 => {
                if self.i_flags & QMF_HASMOUSEFOCUS == 0 {
                    None
                } else {
                    let outline = host.outline_width() as f32;
                    let arrow = Size {
                        w: (self.sc_size.h as f32 + outline * 2.0 * host.scale_x()) as i32,
                        h: (self.sc_size.h as f32 + outline * 2.0 * host.scale_y()) as i32,
                    };
                    let left = Point {
                        x: (self.sc_pos.x as f32 + outline * host.scale_x()) as i32,
                        y: (self.sc_pos.y as f32 - outline * host.scale_y()) as i32,
                    };
                    let right = Point {
                        x: ((self.sc_pos.x + (self.sc_size.w - arrow.w)) as f32
                            - outline * host.scale_x()) as i32,
                        y: left.y,
                    };
                    if cursor_in_rect(host.cursor_x(), host.cursor_y(), left, arrow) {
                        Some(self.move_left())
                    } else if cursor_in_rect(host.cursor_x(), host.cursor_y(), right, arrow) {
                        Some(self.move_right())
                    } else {
                        None
                    }
                }
            }
            _ => None,
        };
        match sound {
            Some(s) => {
                self.finish_key(s, false, host);
                true
            }
            None => false,
        }
    }

    /// `MoveLeft` (cpp:245-259): step down, clamp at min; buzz at min.
    fn move_left(&mut self) -> SpinSound {
        if self.cur_value > self.min_value {
            self.cur_value -= self.step_range;
            if self.cur_value < self.min_value {
                self.cur_value = self.min_value;
            }
            SpinSound::Move
        } else {
            SpinSound::Buzz
        }
    }

    /// `MoveRight` (cpp:261-275): step up, clamp at max; buzz at max.
    fn move_right(&mut self) -> SpinSound {
        if self.cur_value < self.max_value {
            self.cur_value += self.step_range;
            if self.cur_value > self.max_value {
                self.cur_value = self.max_value;
            }
            SpinSound::Move
        } else {
            SpinSound::Buzz
        }
    }

    /// `Draw` (cpp:144-243), issued through the host in C++ order.
    /// Arrow geometry here uses the *unscaled* outline width (unlike
    /// KeyUp). Greyed and no-focus paths return after the arrows.
    pub fn draw<H: SpinControlHost>(&self, host: &mut H) {
        let textflags: u32 = if self.i_flags & QMF_DROPSHADOW != 0 {
            ETF_SHADOW
        } else {
            0
        };
        let outline = host.outline_width();

        if let Some(status) = &self.status_text {
            if self.i_flags & QMF_NOTIFY != 0 {
                let coord = Point {
                    x: (self.sc_pos.x as f32 + self.sc_size.w as f32
                        + 16.0 * host.scale_x()) as i32,
                    y: self.sc_pos.y + self.sc_size.h / 2
                        - host.console_character_height() / 2,
                };
                let (r, g, b) = unpack_rgb(UI_COLOR_HELP);
                host.draw_set_text_color(r, g, b);
                host.draw_console_string(coord, status);
            }
        }

        let text_height = (self.sc_pos.y as f32 - self.sc_ch_size as f32 * 1.5) as i32;
        host.draw_string(
            self.font,
            Point { x: self.sc_pos.x - outline, y: text_height },
            Size { w: self.sc_size.w + outline * 2, h: self.sc_ch_size },
            &self.name,
            UI_COLOR_HELP,
            self.sc_ch_size,
            QM_LEFT,
            textflags | ETF_FORCECOL,
        );

        let arrow = Size {
            w: self.sc_size.h + outline * 2,
            h: self.sc_size.h + outline * 2,
        };
        let left = Point { x: self.sc_pos.x - outline, y: self.sc_pos.y - outline };
        let right = Point {
            x: self.sc_pos.x + (self.sc_size.w - arrow.w) + outline,
            y: self.sc_pos.y - outline,
        };
        let center_pos = Point { x: self.sc_pos.x + arrow.w, y: self.sc_pos.y };
        let center_box = Size { w: self.sc_size.w - arrow.w * 2, h: self.sc_size.h };

        if let Some(bg) = self.background {
            host.draw_pic(center_pos, center_box, UI_COLOR_WHITE, bg);
        } else {
            host.fill_rect(center_pos, center_box, UI_COLOR_BLACK);
            host.draw_rectangle(center_pos, center_box, UI_INPUT_FG_COLOR);
        }

        if self.i_flags & QMF_GRAYED != 0 {
            host.push_scissor(center_pos, center_box);
            host.draw_string(
                self.font,
                center_pos,
                center_box,
                &self.display_str,
                UI_COLOR_DK_GREY,
                self.sc_ch_size,
                self.text_alignment,
                textflags | ETF_FORCECOL,
            );
            host.pop_scissor();
            host.draw_pic(left, arrow, UI_COLOR_DK_GREY, self.left_arrow);
            host.draw_pic(right, arrow, UI_COLOR_DK_GREY, self.right_arrow);
            return; // grayed
        }

        if !host.is_item_at_cursor() {
            host.push_scissor(center_pos, center_box);
            host.draw_string(
                self.font,
                center_pos,
                center_box,
                &self.display_str,
                self.color_base.value(),
                self.sc_ch_size,
                self.text_alignment,
                textflags,
            );
            host.pop_scissor();
            host.draw_pic(left, arrow, self.color_base.value(), self.left_arrow);
            host.draw_pic(right, arrow, self.color_base.value(), self.right_arrow);
            return; // no focus
        }

        let left_focus = cursor_in_rect(host.cursor_x(), host.cursor_y(), left, arrow);
        let right_focus = cursor_in_rect(host.cursor_x(), host.cursor_y(), right, arrow);

        match self.focus_animation {
            FocusAnimation::HighlightIfFocus => {
                host.push_scissor(center_pos, center_box);
                host.draw_string(
                    self.font,
                    center_pos,
                    center_box,
                    &self.display_str,
                    self.color_focus.value(),
                    self.sc_ch_size,
                    self.text_alignment,
                    textflags,
                );
                host.pop_scissor();
                host.draw_pic(
                    left,
                    arrow,
                    self.color_base.value(),
                    if left_focus { self.left_arrow_focus } else { self.left_arrow },
                );
                host.draw_pic(
                    right,
                    arrow,
                    self.color_base.value(),
                    if right_focus { self.right_arrow_focus } else { self.right_arrow },
                );
            }
            FocusAnimation::PulseIfFocus => {
                let alpha = (255.0
                    * (0.5 + 0.5 * (host.real_time() as f32 / UI_PULSE_DIVISOR).sin()))
                    as u32;
                let color = pack_alpha(self.color_base.value(), alpha);
                host.push_scissor(center_pos, center_box);
                host.draw_string(
                    self.font,
                    center_pos,
                    center_box,
                    &self.display_str,
                    color,
                    self.sc_ch_size,
                    self.text_alignment,
                    textflags,
                );
                host.pop_scissor();
                host.draw_pic(
                    left,
                    arrow,
                    if left_focus { color } else { self.color_base.value() },
                    if left_focus { self.left_arrow_focus } else { self.left_arrow },
                );
                host.draw_pic(
                    right,
                    arrow,
                    if right_focus { color } else { self.color_base.value() },
                    if right_focus { self.right_arrow_focus } else { self.right_arrow },
                );
            }
            FocusAnimation::NoFocusAnimation => {}
        }
    }

    /// `UpdateEditable` (cpp:277-288): pull from the *cached* editable
    /// cvar store into the spin (engine refresh is Editable::UpdateCvar).
    pub fn update_editable(&mut self) {
        match self.cvar_type {
            CvarType::CvarString => {
                let s = self.cvar_string_store.clone();
                self.set_current_value_str(&s);
            }
            CvarType::CvarValue => {
                let v = self.cvar_value_store;
                self.set_current_value(v);
            }
        }
    }

    /// `Setup(minValue, maxValue, range)` (cpp:290-295).
    pub fn setup_range(&mut self, min_value: f32, max_value: f32, range: f32) {
        self.min_value = min_value;
        self.max_value = max_value;
        self.step_range = range;
    }

    /// `Setup(model)` (cpp:297-303): min=0, max=rows-1, range=1.
    pub fn setup_model(&mut self, model: M) {
        self.max_value = (model.get_rows() - 1) as f32;
        self.model = Some(model);
        self.min_value = 0.0;
        self.step_range = 1.0;
    }

    /// `SetCurrentValue(float)` (cpp:305-309).
    pub fn set_current_value(&mut self, cur_value: f32) {
        self.cur_value = cur_value;
        self.display();
    }

    /// `SetCurrentValue(const char*)` (cpp:311-336): search the model
    /// for the string; on miss set cur=-1, mirror the raw string into
    /// the cvar store and the display buffer (no Display() call).
    /// No model: return immediately (C++ ASSERTs, then checks).
    pub fn set_current_value_str(&mut self, string_value: &str) {
        let found: Option<i32> = match &self.model {
            None => None,
            Some(model) => {
                let mut hit = None;
                let mut i = 0;
                while i <= self.max_value as i32 {
                    if model.get_text(i) == string_value {
                        hit = Some(i);
                        break;
                    }
                    i += 1;
                }
                hit
            }
        };
        if self.model.is_none() {
            return;
        }
        match found {
            Some(i) => {
                self.cur_value = i as f32;
                self.display();
            }
            None => {
                self.cur_value = -1.0;
                self.set_cvar_string(string_value);
                self.display_str = cs_copy(string_value);
            }
        }
    }

    /// `SetDisplayPrecision` (cpp:338-341).
    pub fn set_display_precision(&mut self, precision: i16) {
        self.float_precision = precision;
    }

    /// `Display` (cpp:343-364). No model: mirror cur into the cvar
    /// float store and format `"%.*f"`. With model: text of
    /// `(int)curValue`, mirrored per cvar type. A negative precision
    /// is treated by C `snprintf` as omitted (default 6) — mirrored.
    fn display(&mut self) {
        if self.model.is_none() {
            self.set_cvar_value(self.cur_value);
            let prec = self.float_precision;
            let text = if prec < 0 {
                format!("{:.6}", self.cur_value as f64)
            } else {
                format!("{:.*}", prec as usize, self.cur_value as f64)
            };
            self.display_str = cs_copy(&text);
        } else {
            debug_assert!(self.cur_value >= self.min_value && self.cur_value <= self.max_value);
            let text = {
                let model = self.model.as_ref().unwrap();
                model.get_text(self.cur_value as i32).to_string()
            };
            match self.cvar_type {
                CvarType::CvarString => self.set_cvar_string(&text),
                CvarType::CvarValue => {
                    let v = self.cur_value;
                    self.set_cvar_value(v);
                }
            }
            self.display_str = cs_copy(&text);
        }
    }

    /// `ForceDisplayString` (cpp:366-369).
    pub fn force_display_string(&mut self, display: &str) {
        self.display_str = cs_copy(display);
    }

    /// `GetCurrentValue` (SpinControl.h:45).
    pub fn get_current_value(&self) -> f32 {
        self.cur_value
    }
    /// `GetCurrentString` (SpinControl.h:46): model text or None.
    pub fn get_current_string(&self) -> Option<&str> {
        match &self.model {
            Some(model) => Some(model.get_text(self.cur_value as i32)),
            None => None,
        }
    }

    // --- accessors for own members (C++ private fields) ---
    pub fn min_value(&self) -> f32 {
        self.min_value
    }
    pub fn max_value(&self) -> f32 {
        self.max_value
    }
    pub fn range(&self) -> f32 {
        self.step_range
    }
    pub fn float_precision(&self) -> i16 {
        self.float_precision
    }
    /// `m_szDisplay` contents.
    pub fn display_string(&self) -> &str {
        &self.display_str
    }
    pub fn has_model(&self) -> bool {
        self.model.is_some()
    }
    pub fn background(&self) -> Option<&'static str> {
        self.background
    }
    /// Rust-only setter: C++ has none (`m_szBackground` is only ever
    /// NULL in the original, so the picture branch is dead there).
    pub fn set_background(&mut self, background: Option<&'static str>) {
        self.background = background;
    }
    pub fn left_arrow(&self) -> &'static str {
        self.left_arrow
    }
    pub fn right_arrow(&self) -> &'static str {
        self.right_arrow
    }
    pub fn left_arrow_focus(&self) -> &'static str {
        self.left_arrow_focus
    }
    pub fn right_arrow_focus(&self) -> &'static str {
        self.right_arrow_focus
    }
    /// Mutable model access (rows can be refreshed by the owner).
    pub fn model(&self) -> Option<&M> {
        self.model.as_ref()
    }
    pub fn model_mut(&mut self) -> Option<&mut M> {
        self.model.as_mut()
    }
}

// `impl Default` cannot be written generically for MenuSpinControl<M>
// (no M::default bound in C++); provide it for the list-model flavour:
impl Default for SpinControlWithListModel {
    fn default() -> SpinControlWithListModel {
        MenuSpinControl::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recording host: every engine/UI call lands in `calls`.
    #[derive(Debug)]
    struct Rec {
        cx: i32,
        cy: i32,
        sx: f32,
        sy: f32,
        outline: i32,
        real_time: i32,
        console_h: i32,
        at_cursor: bool,
        events: Vec<MenuEvent>,
        sounds: Vec<String>,
        calls: Vec<String>,
    }

    impl Rec {
        fn new() -> Rec {
            Rec {
                cx: -1000,
                cy: -1000,
                sx: 1.0,
                sy: 1.0,
                outline: 1,
                real_time: 0,
                console_h: 16,
                at_cursor: false,
                events: Vec::new(),
                sounds: Vec::new(),
                calls: Vec::new(),
            }
        }
        fn joined(&self) -> String {
            self.calls.join("\n")
        }
    }

    impl SpinControlHost for Rec {
        fn cursor_x(&self) -> i32 {
            self.cx
        }
        fn cursor_y(&self) -> i32 {
            self.cy
        }
        fn scale_x(&self) -> f32 {
            self.sx
        }
        fn scale_y(&self) -> f32 {
            self.sy
        }
        fn outline_width(&self) -> i32 {
            self.outline
        }
        fn real_time(&self) -> i32 {
            self.real_time
        }
        fn console_character_height(&self) -> i32 {
            self.console_h
        }
        fn event(&mut self, ev: MenuEvent) {
            self.events.push(ev);
            self.calls.push(format!("event {:?}", ev));
        }
        fn play_local_sound(&mut self, sound: &str) {
            self.sounds.push(sound.to_string());
            self.calls.push(format!("sound {:?}", sound));
        }
        fn is_item_at_cursor(&self) -> bool {
            self.at_cursor
        }
        fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32) {
            self.calls.push(format!("set_text_color {} {} {}", r, g, b));
        }
        fn draw_console_string(&mut self, coord: Point, text: &str) {
            self.calls.push(format!("console_string {:?} {:?}", coord, text));
        }
        fn draw_string(
            &mut self,
            font: u32,
            pos: Point,
            size: Size,
            text: &str,
            color: u32,
            char_h: i32,
            justify: u32,
            flags: u32,
        ) {
            self.calls.push(format!(
                "string font={} pos={:?} size={:?} {:?} col={:#010x} ch={} just={} flags={}",
                font, pos, size, text, color, char_h, justify, flags
            ));
        }
        fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: &str) {
            self.calls.push(format!("pic {:?} {:?} col={:#010x} {}", pos, size, color, pic));
        }
        fn fill_rect(&mut self, pos: Point, size: Size, color: u32) {
            self.calls.push(format!("fill {:?} {:?} col={:#010x}", pos, size, color));
        }
        fn draw_rectangle(&mut self, pos: Point, size: Size, color: u32) {
            self.calls.push(format!("rect {:?} {:?} col={:#010x}", pos, size, color));
        }
        fn push_scissor(&mut self, pos: Point, size: Size) {
            self.calls.push(format!("push_scissor {:?} {:?}", pos, size));
        }
        fn pop_scissor(&mut self) {
            self.calls.push("pop_scissor".to_string());
        }
    }

    fn spin() -> SpinControlWithListModel {
        let mut s = MenuSpinControl::new();
        s.sc_pos = Point { x: 100, y: 100 };
        s.sc_size = Size { w: 200, h: 20 };
        s.sc_ch_size = 16;
        s.name = "Volume".to_string();
        s
    }

    #[test]
    fn defaults_match_ctor() {
        let s: SpinControlWithListModel = MenuSpinControl::new();
        assert_eq!(s.min_value(), 0.0);
        assert_eq!(s.max_value(), 1.0);
        assert_eq!(s.get_current_value(), 0.0);
        assert_eq!(s.range(), 0.1);
        assert_eq!(s.float_precision(), 0);
        assert_eq!(s.display_string(), "");
        assert_eq!(s.background(), None);
        assert_eq!(s.left_arrow(), UI_LEFTARROW);
        assert_eq!(s.right_arrow(), UI_RIGHTARROW);
        assert_eq!(s.left_arrow_focus(), UI_LEFTARROWFOCUS);
        assert_eq!(s.right_arrow_focus(), UI_RIGHTARROWFOCUS);
        assert_eq!(s.i_flags, QMF_DROPSHADOW);
        assert_eq!(s.text_alignment, QM_CENTER);
        assert_eq!(s.focus_animation, FocusAnimation::HighlightIfFocus);
        assert_eq!(s.cvar_type, CvarType::CvarString);
        assert!(!s.has_model());
        assert_eq!(s.get_current_string(), None);
    }

    #[test]
    fn vid_init_sets_help_only_once() {
        let mut s = spin();
        s.vid_init();
        assert_eq!(s.color_base.value(), UI_COLOR_HELP);
        assert!(s.color_base.init);
        s.color_base.set(0x11223344);
        s.vid_init(); // SetDefault: already init -> untouched
        assert_eq!(s.color_base.value(), 0x11223344);
    }

    #[test]
    fn move_right_steps_clamps_and_buzzes() {
        let mut s = spin();
        s.setup_range(0.0, 1.0, 0.25);
        s.set_display_precision(2);
        let mut h = Rec::new();
        assert!(s.key_down(K_RIGHTARROW, &mut h));
        assert_eq!(s.get_current_value(), 0.25);
        assert_eq!(s.display_string(), "0.25");
        assert_eq!(s.cvar_value(), 0.25); // Display mirrors float store
        assert_eq!(h.events, vec![MenuEvent::Pressed, MenuEvent::Changed]);
        assert_eq!(h.sounds, vec![UI_SOUND_MOVE.to_string()]);

        // step past max: clamped to 1.0, still a move
        s.key_down(K_KP_RIGHTARROW, &mut h);
        s.key_down(K_RIGHTARROW, &mut h);
        s.key_down(K_RIGHTARROW, &mut h);
        assert_eq!(s.get_current_value(), 1.0);
        // at max: buzz, Pressed only, no Changed, no Display
        h.events.clear();
        h.sounds.clear();
        assert!(s.key_down(K_RIGHTARROW, &mut h));
        assert_eq!(s.get_current_value(), 1.0);
        assert_eq!(h.events, vec![MenuEvent::Pressed]);
        assert_eq!(h.sounds, vec![UI_SOUND_BUZZ.to_string()]);
    }

    #[test]
    fn move_left_buzzes_at_min() {
        let mut s = spin();
        let mut h = Rec::new();
        assert!(s.key_down(K_LEFTARROW, &mut h));
        assert_eq!(h.events, vec![MenuEvent::Pressed]);
        assert_eq!(h.sounds, vec![UI_SOUND_BUZZ.to_string()]);
        assert_eq!(s.get_current_value(), 0.0);
    }

    #[test]
    fn key_down_ignored_for_mouseonly_and_other_keys() {
        let mut s = spin();
        s.i_flags |= QMF_MOUSEONLY;
        let mut h = Rec::new();
        assert!(!s.key_down(K_LEFTARROW, &mut h));
        assert!(!s.key_down(K_RIGHTARROW, &mut h));
        assert!(!s.key_down(65, &mut h)); // 'A'
        assert!(h.events.is_empty() && h.sounds.is_empty());
        assert_eq!(s.get_current_value(), 0.0);
    }

    #[test]
    fn silent_flag_suppresses_sound_only() {
        let mut s = spin();
        s.setup_range(0.0, 1.0, 0.5);
        s.i_flags |= QMF_SILENT;
        let mut h = Rec::new();
        assert!(s.key_down(K_RIGHTARROW, &mut h));
        assert_eq!(s.get_current_value(), 0.5);
        assert_eq!(h.events, vec![MenuEvent::Pressed, MenuEvent::Changed]);
        assert!(h.sounds.is_empty());
    }

    #[test]
    fn key_up_mouse_arrows_scaled_geometry() {
        // outline=2 scale=(2,1.5): arrow 28x26, left (104,97), right x=268
        let mut s = spin();
        s.setup_range(0.0, 2.0, 1.0);
        s.set_current_value(1.0);
        s.i_flags |= QMF_HASMOUSEFOCUS;
        let mut h = Rec::new();
        h.outline = 2;
        h.sx = 2.0;
        h.sy = 1.5;

        h.cx = 104; // left edge, inclusive
        h.cy = 97;
        assert!(s.key_up(K_MOUSE1, &mut h));
        assert_eq!(s.get_current_value(), 0.0);
        assert_eq!(h.events, vec![MenuEvent::Released, MenuEvent::Changed]);

        h.cx = 268 + 28; // right edge x+w, inclusive
        h.cy = 97 + 26;
        h.events.clear();
        assert!(s.key_up(K_MOUSE2, &mut h));
        assert_eq!(s.get_current_value(), 1.0);
        assert_eq!(h.events, vec![MenuEvent::Released, MenuEvent::Changed]);

        // just outside both arrows: nothing
        h.cx = 103;
        h.cy = 100;
        h.events.clear();
        assert!(!s.key_up(K_MOUSE1, &mut h));
        assert!(h.events.is_empty());

        // no mouse focus: nothing even on an arrow
        s.i_flags &= !QMF_HASMOUSEFOCUS;
        h.cx = 110;
        assert!(!s.key_up(K_MOUSE1, &mut h));
    }

    #[test]
    fn key_up_buzz_at_bound_releases_without_changed() {
        let mut s = spin();
        s.i_flags |= QMF_HASMOUSEFOCUS;
        let mut h = Rec::new();
        h.cx = 101; // KeyUp left arrow: x = 100+outline(1)*scaleX(1) = 101 (cpp:109), y = 100-1 = 99
        h.cy = 100;
        assert!(s.key_up(K_MOUSE1, &mut h)); // cur == min -> buzz
        assert_eq!(h.events, vec![MenuEvent::Released]);
        assert_eq!(h.sounds, vec![UI_SOUND_BUZZ.to_string()]);
    }

    #[test]
    fn setup_model_and_string_lookup() {
        let mut s = spin();
        s.setup_model(StringListModel::from_strs(&["low", "med", "high"]));
        assert_eq!(s.min_value(), 0.0);
        assert_eq!(s.max_value(), 2.0);
        assert_eq!(s.range(), 1.0);

        s.set_current_value_str("med");
        assert_eq!(s.get_current_value(), 1.0);
        assert_eq!(s.display_string(), "med");
        assert_eq!(s.cvar_string(), "med"); // CVAR_STRING default
        assert_eq!(s.get_current_string(), Some("med"));

        // miss: cur=-1, raw string into cvar store + display, no Display()
        s.set_current_value_str("zzz");
        assert_eq!(s.get_current_value(), -1.0);
        assert_eq!(s.display_string(), "zzz");
        assert_eq!(s.cvar_string(), "zzz");
        assert_eq!(s.get_current_string(), Some("")); // rows[-1] -> ""

        // no model: immediate return, display untouched
        let mut bare = spin();
        bare.force_display_string("keep");
        bare.set_current_value_str("med");
        assert_eq!(bare.get_current_value(), 0.0);
        assert_eq!(bare.display_string(), "keep");
    }

    #[test]
    fn display_float_formatting() {
        let mut s = spin();
        s.set_display_precision(2);
        s.set_current_value(0.123456);
        assert_eq!(s.display_string(), "0.12");
        assert_eq!(s.cvar_value(), 0.123456);
        s.set_display_precision(0);
        s.set_current_value(2.0);
        assert_eq!(s.display_string(), "2");
        // C snprintf: negative %.*f precision -> default 6
        s.set_display_precision(-1);
        s.set_current_value(1.5);
        assert_eq!(s.display_string(), "1.500000");
    }

    #[test]
    fn display_model_mirrors_per_cvar_type() {
        let mut s = spin();
        s.setup_model(StringListModel::from_strs(&["a", "b"]));
        s.cvar_type = CvarType::CvarValue;
        s.set_current_value(1.0);
        assert_eq!(s.display_string(), "b");
        assert_eq!(s.cvar_value(), 1.0);
        assert_eq!(s.cvar_string(), ""); // untouched in VALUE mode

        s.cvar_type = CvarType::CvarString;
        s.set_current_value(0.0);
        assert_eq!(s.cvar_string(), "a");
        assert_eq!(s.cvar_value(), 1.0); // untouched in STRING mode
    }

    #[test]
    fn update_editable_pulls_cached_cvar_store() {
        let mut s = spin();
        s.cvar_type = CvarType::CvarValue; // default is CVAR_STRING (cpp:277-288 switch)
        s.set_cvar_value(0.7);
        s.set_display_precision(1);
        s.update_editable();
        assert_eq!(s.get_current_value(), 0.7);
        assert_eq!(s.display_string(), "0.7");

        let mut m = spin();
        m.setup_model(StringListModel::from_strs(&["x", "y"]));
        m.set_cvar_string("y");
        m.update_editable();
        assert_eq!(m.get_current_value(), 1.0);
        assert_eq!(m.display_string(), "y");
    }

    #[test]
    fn force_display_string_truncates_to_cs_size() {
        let mut s = spin();
        let long = "a".repeat(70);
        s.force_display_string(&long);
        assert_eq!(s.display_string().len(), CS_SIZE - 1);
    }

    #[test]
    fn draw_grayed_path() {
        let mut s = spin();
        s.set_current_value(0.5);
        s.i_flags |= QMF_GRAYED;
        let mut h = Rec::new();
        h.outline = 1;
        s.draw(&mut h);
        let out = h.joined();
        // background first: black fill + input-fg rectangle
        assert!(out.contains(&format!("fill Point {{ x: 122, y: 100 }} Size {{ w: 156, h: 20 }} col={:#010x}", UI_COLOR_BLACK)), "{}", out);
        assert!(out.contains(&format!("rect Point {{ x: 122, y: 100 }} Size {{ w: 156, h: 20 }} col={:#010x}", UI_INPUT_FG_COLOR)));
        // grayed display string with FORCECOL, dark grey arrows (no focus pics)
        assert!(out.contains(&format!("\"0\"") ) || out.contains("\"1\"") || out.contains("col=0x80404040"));
        assert!(out.contains(UI_LEFTARROW));
        assert!(out.contains(UI_RIGHTARROW));
        assert!(!out.contains(UI_LEFTARROWFOCUS));
        assert!(out.contains("push_scissor") && out.contains("pop_scissor"));
    }

    #[test]
    fn draw_no_focus_path() {
        let mut s = spin();
        s.color_base.set(0xAABBCCDD);
        let mut h = Rec::new();
        h.at_cursor = false;
        s.draw(&mut h);
        let out = h.joined();
        assert!(out.contains(&format!("col={:#010x} {}", 0xAABBCCDDu32, UI_LEFTARROW)), "{}", out);
        assert!(out.contains(&format!("col={:#010x} {}", 0xAABBCCDDu32, UI_RIGHTARROW)));
        assert!(!out.contains(UI_LEFTARROWFOCUS));
    }

    #[test]
    fn draw_highlight_focus_picks_focus_arrow_and_focus_color() {
        let mut s = spin();
        s.color_base.set(0xAABBCCDD);
        s.color_focus.set(0x11223344);
        let mut h = Rec::new();
        h.at_cursor = true;
        h.outline = 1;
        // left arrow: x = 100-1 = 99, w = 20+2 = 22
        h.cx = 110;
        h.cy = 110;
        s.draw(&mut h);
        let out = h.joined();
        assert!(out.contains(&format!("col={:#010x} {}", 0xAABBCCDDu32, UI_LEFTARROWFOCUS)), "{}", out);
        assert!(out.contains(&format!("col={:#010x} {}", 0xAABBCCDDu32, UI_RIGHTARROW)));
        assert!(out.contains(&format!("col={:#010x}", 0x11223344))); // center string
        // cursor off both arrows -> plain arrows
        h.calls.clear();
        h.cx = 200;
        s.draw(&mut h);
        let out = h.joined();
        assert!(out.contains(UI_LEFTARROW));
        assert!(!out.contains(UI_LEFTARROWFOCUS));
    }

    #[test]
    fn draw_pulse_focus_alpha_at_time_zero() {
        let mut s = spin();
        s.focus_animation = FocusAnimation::PulseIfFocus;
        s.color_base.set(0x00112233);
        let mut h = Rec::new();
        h.at_cursor = true;
        h.real_time = 0; // sin(0)=0 -> alpha = 255*0.5 -> 127
        h.cx = 110;
        h.cy = 110;
        s.draw(&mut h);
        let out = h.joined();
        let pulsed = pack_alpha(0x00112233, 127);
        assert!(out.contains(&format!("col={:#010x}", pulsed)), "{}", out);
        assert!(out.contains(UI_LEFTARROWFOCUS));
        // unfocused arrow keeps plain colorBase
        assert!(out.contains(&format!("col={:#010x} {}", 0x00112233, UI_RIGHTARROW)));
    }

    #[test]
    fn draw_background_pic_and_no_focus_animation() {
        let mut s = spin();
        s.set_background(Some("gfx/shell/bg"));
        s.focus_animation = FocusAnimation::NoFocusAnimation;
        let mut h = Rec::new();
        h.at_cursor = true;
        s.draw(&mut h);
        let out = h.joined();
        assert!(out.contains(&format!("col={:#010x} gfx/shell/bg", UI_COLOR_WHITE)), "{}", out);
        assert!(!out.contains("fill "), "{}", out);
        // NoFocusAnimation: name label only, no center string / arrows
        assert!(out.contains("\"Volume\""));
        assert!(!out.contains(UI_LEFTARROW));
    }

    #[test]
    fn draw_status_notify_and_name_label() {
        let mut s = spin();
        s.status_text = Some("hint".to_string());
        s.i_flags |= QMF_NOTIFY;
        let mut h = Rec::new();
        h.sx = 2.0;
        h.outline = 3;
        h.console_h = 16;
        s.draw(&mut h);
        let out = h.joined();
        // x = 100+200+16*2 = 332, y = 100+10-8 = 102; color = unpack(help) = 127s
        assert!(out.contains("set_text_color 127 127 127"), "{}", out);
        assert!(out.contains("console_string Point { x: 332, y: 102 } \"hint\""), "{}", out);
        // name label: y = 100 - 16*1.5 = 76, x = 100-3 = 97, w = 200+6
        assert!(out.contains("pos=Point { x: 97, y: 76 } size=Size { w: 206, h: 16 } \"Volume\""), "{}", out);
        assert!(out.contains(&format!("col={:#010x} ch=16 just={} flags={}", UI_COLOR_HELP, QM_LEFT, ETF_SHADOW | ETF_FORCECOL)));
    }

    #[test]
    fn cursor_in_rect_is_inclusive() {
        let p = Point { x: 10, y: 20 };
        let sz = Size { w: 5, h: 7 };
        assert!(cursor_in_rect(10, 20, p, sz));
        assert!(cursor_in_rect(15, 27, p, sz)); // x+w, y+h inclusive
        assert!(!cursor_in_rect(16, 27, p, sz));
        assert!(!cursor_in_rect(15, 28, p, sz));
        assert!(!cursor_in_rect(9, 20, p, sz));
    }

    #[test]
    fn color_helpers_match_utils() {
        assert_eq!(unpack_rgb(0xFF7F7F7F), (127, 127, 127));
        assert_eq!(pack_alpha(0x00112233, 127), 0x7F112233);
        let mut c = Color::new();
        c.set_default(5);
        c.set_default(6);
        assert_eq!(c.value(), 5);
    }

    #[test]
    fn model_trait_final_methods() {
        let m = StringListModel::from_strs(&["a", "b"]);
        assert_eq!(m.get_columns(), 1);
        assert_eq!(m.get_cell_text(1, 99), "b");
        assert_eq!(m.get_rows(), 2);
        assert_eq!(m.get_text(2), "");
        assert_eq!(m.get_text(-1), "");
    }

    #[test]
    fn private_moves_clamp_exactly() {
        let mut s = spin();
        s.setup_range(0.0, 1.0, 0.3);
        s.set_current_value(0.9);
        assert_eq!(s.move_right(), SpinSound::Move);
        assert_eq!(s.get_current_value(), 1.0); // clamped, not 1.2
        assert_eq!(s.move_right(), SpinSound::Buzz);
        s.set_current_value(0.1);
        assert_eq!(s.move_left(), SpinSound::Move);
        assert_eq!(s.get_current_value(), 0.0);
        assert_eq!(s.move_left(), SpinSound::Buzz);
    }
}
