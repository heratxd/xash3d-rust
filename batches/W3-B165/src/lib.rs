//! Порт `mainui/controls/Table.{h,cpp}` (CMenuTable) — табличный контрол меню.
//!
//! PASS 1: перенесена реальная логика (rows/cols/sort/клавиатура/мышь/скроллбар/
//! отрисовка через sink). Движок (PIC_*, UI_Draw*, шрифты, звуки, uiStatic)
//! заменён локальными трейтами [`TableModel`] / [`TableDrawSink`] и минимальными
//! типами — все они помечены `dedup` (интегратор заменит на общие типы крейта).
//! Отрисовка не рисует сама: геометрия, порядок вызовов и все состояния
//! (iTopItem/iCurItem/iHighlight/sbar) считаются здесь и отдаются в sink.

/// dedup: `MAX_TABLE_COLUMNS` (Table.h:23).
pub const MAX_TABLE_COLUMNS: usize = 16;
/// dedup: `HEADER_HEIGHT_FRAC` (Table.cpp:23).
pub const HEADER_HEIGHT_FRAC: f32 = 1.75;
/// dedup: `UI_PULSE_DIVISOR` (BaseMenu.h:33).
pub const UI_PULSE_DIVISOR: f32 = 75.0;

// --- keydefs.h (dedup, значения как в engine/keydefs.h) ---
pub const K_ENTER: i32 = 13;
pub const K_BACKSPACE: i32 = 127;
pub const K_UPARROW: i32 = 128;
pub const K_DOWNARROW: i32 = 129;
pub const K_DEL: i32 = 148;
pub const K_PGDN: i32 = 149;
pub const K_PGUP: i32 = 150;
pub const K_HOME: i32 = 151;
pub const K_END: i32 = 152;
pub const K_KP_HOME: i32 = 160;
pub const K_KP_UPARROW: i32 = 161;
pub const K_KP_PGUP: i32 = 162;
pub const K_KP_END: i32 = 166;
pub const K_KP_DOWNARROW: i32 = 167;
pub const K_KP_PGDN: i32 = 168;
pub const K_AUX1: i32 = 207;
pub const K_AUX30: i32 = 236;
pub const K_AUX31: i32 = 237;
pub const K_AUX32: i32 = 238;
pub const K_MWHEELDOWN: i32 = 239;
pub const K_MWHEELUP: i32 = 240;
pub const K_MOUSE1: i32 = 241;

// --- Primitive.h флаги/выравнивание (dedup) ---
pub const QMF_GRAYED: u32 = 1 << 1;
pub const QMF_INACTIVE: u32 = 1 << 2;
pub const QMF_DROPSHADOW: u32 = 1 << 4;
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
pub const QMF_HASKEYBOARDFOCUS: u32 = 1 << 11;
pub const QM_CENTER: u32 = 0;
pub const QM_TOP: u32 = 1 << 0;
pub const QM_BOTTOM: u32 = 1 << 1;
pub const QM_LEFT: u32 = 1 << 2;
pub const QM_RIGHT: u32 = 1 << 3;
pub const ETF_FORCECOL: u32 = 1 << 0;
pub const ETF_SHADOW: u32 = 1 << 1;
pub const ETF_NOSIZELIMIT: u32 = 1 << 2;

// --- цвета BaseMenu.cpp (dedup; интегратор подменит на общие uiColor*) ---
pub const UI_COLOR_BLACK: u32 = 0x8000_0000;
pub const UI_COLOR_HELP: u32 = 0xFF7F_7F7F;
pub const UI_COLOR_WHITE: u32 = 0xFFFF_FFFF;
pub const UI_COLOR_DK_GREY: u32 = 0x8040_4040;
pub const UI_INPUT_FG_COLOR: u32 = 0xFF55_5555;
pub const UI_INPUT_TEXT_COLOR: u32 = 0xFFF0_B418;

// --- картинки стрелок (BaseMenu.h, dedup) ---
pub const UI_UPARROW: &str = "gfx/shell/uparrowd";
pub const UI_UPARROWFOCUS: &str = "gfx/shell/uparrowf";
pub const UI_UPARROWPRESSED: &str = "gfx/shell/uparrowp";
pub const UI_DOWNARROW: &str = "gfx/shell/dnarrowd";
pub const UI_DOWNARROWFOCUS: &str = "gfx/shell/dnarrowf";
pub const UI_DOWNARROWPRESSED: &str = "gfx/shell/dnarrowp";
pub const UI_ASCEND: &str = "gfx/shell/up";
pub const UI_DESCEND: &str = "gfx/shell/down";

/// dedup: `PackRGB(r,g,b) = PackRGBA(r,g,b,0xFF)`.
pub fn pack_rgb(r: i32, g: i32, b: i32) -> u32 {
    pack_rgba(r, g, b, 0xFF)
}
pub fn pack_rgba(r: i32, g: i32, b: i32, a: i32) -> u32 {
    (((a as u32) & 0xFF) << 24)
        | (((r as u32) & 0xFF) << 16)
        | (((g as u32) & 0xFF) << 8)
        | ((b as u32) & 0xFF)
}
/// dedup: `PackAlpha(rgb, alpha)` — как в Utils.h:102 (без маскирования rgb).
pub fn pack_alpha(rgb: u32, alpha: u32) -> u32 {
    rgb | (alpha << 24)
}
pub fn unpack_rgba(c: u32) -> (i32, i32, i32, i32) {
    (
        ((c & 0xFF00_00) >> 16) as i32,
        ((c & 0xFF00) >> 8) as i32,
        (c & 0xFF) as i32,
        ((c & 0xFF00_0000) >> 24) as i32,
    )
}
/// dedup: `bound(min,num,max)` (Primitive.h:29) — max включительно.
fn bound(min: i32, num: i32, max: i32) -> i32 {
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

/// dedup: минимальный `CColor` (Color.h) — только rgba + init/SetDefault.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MenuColor {
    pub rgba: u32,
    init: bool,
}
impl MenuColor {
    pub fn new(rgba: u32) -> Self {
        Self { rgba, init: false }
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
    pub fn is_ok(&self) -> bool {
        self.init
    }
    pub fn value(&self) -> u32 {
        self.rgba
    }
}
impl From<u32> for MenuColor {
    fn from(rgba: u32) -> Self {
        Self::new(rgba)
    }
}
impl From<MenuColor> for u32 {
    fn from(c: MenuColor) -> Self {
        c.rgba
    }
}

/// dedup wave2D: `Point`/`Size` — канон `xtypes` (Primitive.h). Локальные
/// определения и `impl new`/`scale(&self,…)` удалены (канон тождествен,
/// `const fn` — суперсет). Вне канона были `Size::mul_f(s)` (= оба поля на s)
/// и `Size::add_vertical(a: Size)` — переписаны на канон в местах вызова:
/// `mul_f(s)` → `scale(s, s)`, `add_vertical(a)` → `add_vertical(a.h)`.
pub use xtypes::{Point, Size};

/// dedup: `UI_CursorInRect(x,y,w,h)` (BaseMenu.cpp:149) — границы включительно.
pub fn cursor_in_rect_xy(cx: i32, cy: i32, x: i32, y: i32, w: i32, h: i32) -> bool {
    if cx < x || cx > x + w {
        return false;
    }
    if cy < y || cy > y + h {
        return false;
    }
    true
}
pub fn cursor_in_rect(cx: i32, cy: i32, p: Point, s: Size) -> bool {
    cursor_in_rect_xy(cx, cy, p.x, p.y, s.w, s.h)
}

/// dedup: `EFocusAnimation` (Primitive.h:87).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FocusAnimation {
    #[default]
    NoFocusAnimation,
    HighlightIfFocus,
    PulseIfFocus,
}

/// dedup: `ECellType` (model/BaseModel.h:20), порядок/значения как в C++.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum CellType {
    Text = 0,
    ImageDefault,
    ImageAdditive,
    ImageTrans,
    ImageHoles,
}
/// dedup: режим отрисовки картинки (ERenderMode, Primitive.h:101).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageDrawMode {
    Default,
    Additive,
    Trans,
    Holes,
}

/// dedup: `CMenuBaseModel` (model/BaseModel.h) — локальный трейт модели таблицы.
/// Обязательные методы как в C++ pure virtual; остальные — с дефолтами C++.
pub trait TableModel {
    fn update(&mut self);
    fn columns(&self) -> i32;
    fn rows(&self) -> i32;
    fn cell_text(&self, line: i32, column: i32) -> Option<&str>;
    fn on_delete_entry(&mut self, _line: i32) {}
    fn on_activate_entry(&mut self, _line: i32) {}
    fn alignment_for_column(&self, _column: i32) -> u32 {
        QM_LEFT
    }
    fn cell_type(&self, _line: i32, _column: i32) -> CellType {
        CellType::Text
    }
    /// C++: `GetLineColor(line, fillColor&, force&) -> bool`.
    fn line_color(&self, _line: i32) -> Option<(u32, bool)> {
        None
    }
    /// C++: `GetCellColors(line, col, textColor&, force&) -> bool`.
    fn cell_colors(&self, _line: i32, _column: i32) -> Option<(u32, bool)> {
        None
    }
    fn is_cell_text_wrapped(&self, _line: i32, _column: i32) -> bool {
        true
    }
    /// false = сортировка не поддерживается для колонки.
    fn sort(&mut self, _column: i32, _ascend: bool) -> bool {
        false
    }
}

/// dedup: sink отрисовки (PIC_* / UI_* из движка). Интегратор реализует на движке.
pub trait TableDrawSink {
    fn fill_rect(&mut self, pos: Point, size: Size, color: u32);
    fn draw_string(
        &mut self,
        pos: Point,
        size: Size,
        text: &str,
        color: u32,
        char_h: i32,
        alignment: u32,
        textflags: u32,
    );
    fn draw_pic(&mut self, pos: Point, size: Size, color: u32, name: &str);
    fn draw_rectangle_ext(&mut self, pos: Point, size: Size, color: u32, width: i32, flags: u32);
    fn push_scissor(&mut self, pos: Point, size: Size);
    fn pop_scissor(&mut self);
    /// `PIC_Load(name)` + `PIC_Size`: None = картинка не загрузилась (пропуск).
    fn pic_size(&self, name: &str) -> Option<Size>;
    /// `PIC_Set(pic,r,g,b,a)` + PIC_Draw* по режиму.
    fn draw_image(
        &mut self,
        pos: Point,
        size: Size,
        rgba: (i32, i32, i32, i32),
        mode: ImageDrawMode,
        name: &str,
    );
}

/// dedup: снимок глобального состояния движка (uiStatic), нужного Table.
#[derive(Debug, Clone, Copy)]
pub struct TableEnv {
    pub cursor_x: i32,
    pub cursor_y: i32,
    /// uiStatic.realTime, мс.
    pub real_time_ms: i32,
    /// g_bCursorDown (кнопка мыши зажата) — для drag-скролла в Draw.
    pub cursor_down: bool,
    /// cursorDY: в Draw потребляется (обнуляется), как в C++.
    pub cursor_dy: f32,
    /// g_FontMgr.GetFontAscent(font).
    pub font_ascent: i32,
    /// `this == m_pParent->ItemAtCursor()` из Draw.
    pub is_item_at_cursor: bool,
    pub scale_x: f32,
    pub scale_y: f32,
    /// uiStatic.outlineWidth — дефолтная толщина рамки.
    pub outline_width: i32,
}
impl Default for TableEnv {
    fn default() -> Self {
        Self {
            cursor_x: 0,
            cursor_y: 0,
            real_time_ms: 0,
            cursor_down: false,
            cursor_dy: 0.0,
            font_ascent: 0,
            is_item_at_cursor: false,
            scale_x: 1.0,
            scale_y: 1.0,
            outline_width: 0,
        }
    }
}

/// Звук из KeyUp/KeyDown (uiSoundMove/uiSoundBuzz/uiSoundNull; в C++ — const char*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableSound {
    Move,
    Buzz,
    Null,
}
/// Результат KeyUp/KeyDown: handled == (sound != NULL) в C++.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TableKeyResult {
    pub handled: bool,
    pub sound: Option<TableSound>,
}
impl TableKeyResult {
    /// C++: `_Event(QM_CHANGED)` только если sound != uiSoundBuzz.
    pub fn changed_event(&self) -> bool {
        matches!(self.sound, Some(TableSound::Move) | Some(TableSound::Null))
    }
    fn from_sound(sound: Option<TableSound>) -> Self {
        Self {
            handled: sound.is_some(),
            sound,
        }
    }
}

/// Колонка таблицы (Table.h:145-149).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TableColumn {
    pub width: f32,
    pub fixed: bool,
    // C++ имена: flWidth, fStaticWidth
}
impl TableColumn {
    pub fn new(width: f32, fixed: bool) -> Self {
        Self { width, fixed }
    }
}

/// `CMenuTable` — порт Table.{h,cpp}. Модель владеется опционально
/// (C++: `m_pModel`, NULL до SetModel; VidInit/Draw до SetModel в C++ падают —
/// здесь безопасно трактуются как rows=cols=0).
pub struct MenuTable<M: TableModel> {
    model: Option<M>,

    // --- поля CMenuBaseItem, нужные Table (dedup, интегратор заменит базовым классом) ---
    pub flags: u32,
    pub pos: Point,
    pub size: Size,
    /// m_scChSize (высота символа, QM_SMALLFONT выставляет конструктор C++-базы).
    pub char_h: i32,
    pub stroke_width: i32,
    pub draw_stroke: bool,
    pub focus_animation: FocusAnimation,
    pub color_stroke: MenuColor,
    pub color_base: MenuColor,
    pub color_focus: MenuColor,
    scale_x: f32,
    scale_y: f32,

    // --- публичные поля Table.h:131-138 ---
    pub framed_hint_text: bool,          // bFramedHintText
    pub allow_sorting: bool,             // bAllowSorting
    pub show_scroll_bar: bool,           // bShowScrollBar
    pub stroke_focused_color: MenuColor, // iStrokeFocusedColor
    pub background_color: MenuColor,     // iBackgroundColor
    pub header_color: MenuColor,         // iHeaderColor

    // --- private Table.h ---
    header_texts: [Option<String>; MAX_TABLE_COLUMNS],
    columns: [TableColumn; MAX_TABLE_COLUMNS],
    fixed_summ: f32,   // flFixedSumm (после VidInit уже * scaleX)
    dynamic_summ: f32, // flDynamicSumm
    background: Option<String>,
    up_arrow_pic: String,
    up_arrow_focus_pic: String,
    up_arrow_pressed_pic: String,
    down_arrow_pic: String,
    down_arrow_focus_pic: String,
    down_arrow_pressed_pic: String,

    top_item: i32, // iTopItem
    num_rows: i32, // iNumRows
    sbar_pos: Point,
    sbar_size: Size,
    scroll_bar_sliding: bool,    // iScrollBarSliding
    highlight: i32,              // iHighlight
    cur_item: i32,               // iCurItem
    last_item_mouse_change: i32, // m_iLastItemMouseChange (realTime, мс)

    sorting_column: i32, // m_iSortingColumn
    ascend: bool,        // m_bAscend (в C++ ctor не инициализируется! здесь false)

    header_size: Size,
    up_arrow: Point,
    down_arrow: Point,
    arrow: Size,
    box_pos: Point,
    box_size: Size,

    // C++ `static float ac_y` в двух ветках Draw — здесь поля экземпляра.
    drag_accum_box: f32,
    drag_accum_sbar: f32,
}

impl<M: TableModel> Default for MenuTable<M> {
    fn default() -> Self {
        Self::new()
    }
}

impl<M: TableModel> MenuTable<M> {
    pub fn new() -> Self {
        Self {
            model: None,
            flags: 0,
            pos: Point::default(),
            size: Size::default(),
            char_h: 0,
            stroke_width: 0,
            draw_stroke: true, // Table ctor: bDrawStroke = true
            focus_animation: FocusAnimation::HighlightIfFocus, // eFocusAnimation = QM_HIGHLIGHTIFFOCUS
            color_stroke: MenuColor::default(),
            color_base: MenuColor::default(),
            color_focus: MenuColor::default(),
            scale_x: 1.0,
            scale_y: 1.0,
            framed_hint_text: false,
            allow_sorting: false,
            show_scroll_bar: true,
            stroke_focused_color: MenuColor::default(),
            background_color: MenuColor::default(),
            header_color: MenuColor::default(),
            header_texts: std::array::from_fn(|_| None),
            columns: [TableColumn::default(); MAX_TABLE_COLUMNS],
            fixed_summ: 0.0,
            dynamic_summ: 0.0,
            background: None,
            up_arrow_pic: UI_UPARROW.to_string(),
            up_arrow_focus_pic: UI_UPARROWFOCUS.to_string(),
            up_arrow_pressed_pic: UI_UPARROWPRESSED.to_string(),
            down_arrow_pic: UI_DOWNARROW.to_string(),
            down_arrow_focus_pic: UI_DOWNARROWFOCUS.to_string(),
            down_arrow_pressed_pic: UI_DOWNARROWPRESSED.to_string(),
            top_item: 0,
            num_rows: 0,
            sbar_pos: Point::default(),
            sbar_size: Size::default(),
            scroll_bar_sliding: false,
            highlight: -1,
            cur_item: 0,
            last_item_mouse_change: 0,
            sorting_column: -1,
            ascend: false,
            header_size: Size::default(),
            up_arrow: Point::default(),
            down_arrow: Point::default(),
            arrow: Size::default(),
            box_pos: Point::default(),
            box_size: Size::default(),
            drag_accum_box: 0.0,
            drag_accum_sbar: 0.0,
        }
    }

    pub fn with_model(model: M) -> Self {
        let mut t = Self::new();
        t.set_model(Some(model));
        t
    }

    // --- модель ---
    /// C++ SetModel: сохраняет указатель и сразу вызывает Update().
    /// None в Rust — просто очистка (C++ NULL не поддержан осмысленно).
    pub fn set_model(&mut self, model: Option<M>) {
        self.model = model;
        if let Some(m) = self.model.as_mut() {
            m.update();
        }
    }
    pub fn model(&self) -> Option<&M> {
        self.model.as_ref()
    }
    pub fn model_mut(&mut self) -> Option<&mut M> {
        self.model.as_mut()
    }
    pub fn has_model(&self) -> bool {
        self.model.is_some()
    }
    fn rows(&self) -> i32 {
        self.model.as_ref().map(|m| m.rows()).unwrap_or(0)
    }
    fn cols(&self) -> i32 {
        self.model.as_ref().map(|m| m.columns()).unwrap_or(0)
    }

    // --- рамка/флаги базы (dedup минимум) ---
    pub fn set_frame(&mut self, pos: Point, size: Size, char_h: i32) {
        self.pos = pos;
        self.size = size;
        self.char_h = char_h;
    }
    pub fn set_flag(&mut self, flag: u32, on: bool) {
        if on {
            self.flags |= flag;
        } else {
            self.flags &= !flag;
        }
    }
    pub fn has_flag(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
    pub fn set_has_mouse_focus(&mut self, on: bool) {
        self.set_flag(QMF_HASMOUSEFOCUS, on);
    }
    pub fn set_has_keyboard_focus(&mut self, on: bool) {
        self.set_flag(QMF_HASKEYBOARDFOCUS, on);
    }
    pub fn set_grayed(&mut self, on: bool) {
        self.set_flag(QMF_GRAYED, on);
    }
    pub fn set_inactive(&mut self, on: bool) {
        self.set_flag(QMF_INACTIVE, on);
    }
    pub fn set_dropshadow(&mut self, on: bool) {
        self.set_flag(QMF_DROPSHADOW, on);
    }

    // --- заголовки/колонки (Table.h:85-129) ---
    pub fn set_up_arrow_picture(&mut self, up: &str, focus: &str, pressed: &str) {
        self.up_arrow_pic = up.to_string();
        self.up_arrow_focus_pic = focus.to_string();
        self.up_arrow_pressed_pic = pressed.to_string();
    }
    pub fn set_down_arrow_picture(&mut self, down: &str, focus: &str, pressed: &str) {
        self.down_arrow_pic = down.to_string();
        self.down_arrow_focus_pic = focus.to_string();
        self.down_arrow_pressed_pic = pressed.to_string();
    }
    pub fn set_background(&mut self, background: Option<&str>) {
        self.background = background.map(|s| s.to_string());
    }
    pub fn background(&self) -> Option<&str> {
        self.background.as_deref()
    }
    pub fn up_arrow_picture(&self) -> &str {
        &self.up_arrow_pic
    }
    pub fn up_arrow_focus_picture(&self) -> &str {
        &self.up_arrow_focus_pic
    }
    pub fn up_arrow_pressed_picture(&self) -> &str {
        &self.up_arrow_pressed_pic
    }
    pub fn down_arrow_picture(&self) -> &str {
        &self.down_arrow_pic
    }
    pub fn down_arrow_focus_picture(&self) -> &str {
        &self.down_arrow_focus_pic
    }
    pub fn down_arrow_pressed_picture(&self) -> &str {
        &self.down_arrow_pressed_pic
    }

    pub fn set_header_text(&mut self, num: i32, text: &str) {
        if num < MAX_TABLE_COLUMNS as i32 && num >= 0 {
            self.header_texts[num as usize] = Some(text.to_string());
        }
    }
    pub fn set_header_text_opt(&mut self, num: i32, text: Option<&str>) {
        if num < MAX_TABLE_COLUMNS as i32 && num >= 0 {
            self.header_texts[num as usize] = text.map(|s| s.to_string());
        }
    }
    pub fn header_text(&self, num: i32) -> Option<&str> {
        if num >= 0 && (num as usize) < MAX_TABLE_COLUMNS {
            self.header_texts[num as usize].as_deref()
        } else {
            None
        }
    }
    pub fn header_texts(&self) -> &[Option<String>; MAX_TABLE_COLUMNS] {
        &self.header_texts
    }

    /// widths в [0.0; 1.0]; fixed=true — ширина в логических единицах.
    pub fn set_column_width(&mut self, num: i32, width: f32, fixed: bool) {
        if num < MAX_TABLE_COLUMNS as i32 && num >= 0 {
            self.columns[num as usize] = TableColumn::new(width, fixed);
        }
    }
    /// Shortcut SetHeaderText + SetColumnWidth.
    pub fn setup_column(&mut self, num: i32, text: &str, width: f32, fixed: bool) {
        self.set_header_text(num, text);
        self.set_column_width(num, width, fixed);
    }
    pub fn column(&self, num: i32) -> Option<TableColumn> {
        if num >= 0 && (num as usize) < MAX_TABLE_COLUMNS {
            Some(self.columns[num as usize])
        } else {
            None
        }
    }
    pub fn columns_def(&self) -> &[TableColumn; MAX_TABLE_COLUMNS] {
        &self.columns
    }
    pub fn fixed_summ(&self) -> f32 {
        self.fixed_summ
    }
    pub fn dynamic_summ(&self) -> f32 {
        self.dynamic_summ
    }

    // --- сортировка (Table.h:62-83) ---
    pub fn get_current_index(&self) -> i32 {
        self.cur_item
    }
    pub fn get_sorting_column(&self) -> i32 {
        self.sorting_column
    }
    pub fn is_ascend(&self) -> bool {
        self.ascend
    }
    pub fn set_sorting_column(&mut self, column: i32, ascend: bool) {
        self.sorting_column = column;
        self.ascend = ascend;
        let ok = match self.model.as_mut() {
            Some(m) => m.sort(column, ascend),
            None => false,
        };
        if !ok {
            self.sorting_column = -1; // sorting is not supported
        }
    }
    pub fn set_sorting_column_default(&mut self, column: i32) {
        self.set_sorting_column(column, true);
    }
    pub fn swap_order(&mut self) {
        let (c, a) = (self.sorting_column, self.ascend);
        self.set_sorting_column(c, !a);
    }
    pub fn disable_sorting(&mut self) {
        self.set_sorting_column_default(-1);
    }

    // --- геттеры состояния/геометрии ---
    pub fn top_item(&self) -> i32 {
        self.top_item
    }
    pub fn num_rows(&self) -> i32 {
        self.num_rows
    }
    pub fn highlight(&self) -> i32 {
        self.highlight
    }
    pub fn is_scroll_bar_sliding(&self) -> bool {
        self.scroll_bar_sliding
    }
    pub fn header_size(&self) -> Size {
        self.header_size
    }
    pub fn box_pos(&self) -> Point {
        self.box_pos
    }
    pub fn box_size(&self) -> Size {
        self.box_size
    }
    pub fn up_arrow_pos(&self) -> Point {
        self.up_arrow
    }
    pub fn down_arrow_pos(&self) -> Point {
        self.down_arrow
    }
    pub fn arrow_size(&self) -> Size {
        self.arrow
    }
    pub fn scrollbar_pos(&self) -> Point {
        self.sbar_pos
    }
    pub fn scrollbar_size(&self) -> Size {
        self.sbar_size
    }
    pub fn last_item_mouse_change(&self) -> i32 {
        self.last_item_mouse_change
    }

    /// Ширина колонки i в пикселях при общей ширине total_w (как в DrawLine/
    /// клике по заголовку): fixed -> width*scaleX, иначе доля от доступного.
    /// При dynamic_summ==0 в C++ деление на 0.0f; здесь 0 (безопасность).
    pub fn column_pixel_width(&self, i: usize, total_w: i32) -> i32 {
        if i >= MAX_TABLE_COLUMNS {
            return 0;
        }
        let c = self.columns[i];
        if c.fixed {
            (c.width * self.scale_x) as i32
        } else if self.dynamic_summ == 0.0 {
            0
        } else {
            (((total_w as f32) - self.fixed_summ) * c.width / self.dynamic_summ) as i32
        }
    }

    /// Общий блок "подтянуть iTopItem к iCurItem" (дублируется в C++ 4 раза).
    fn adjust_top_to_current(&mut self, rows: i32) {
        if self.cur_item < self.top_item {
            self.top_item = self.cur_item;
        }
        if self.cur_item > self.top_item + self.num_rows - 1 {
            self.top_item = self.cur_item - self.num_rows + 1;
        }
        if self.top_item > rows - self.num_rows {
            self.top_item = rows - self.num_rows;
        }
        if self.top_item < 0 {
            self.top_item = 0;
        }
    }

    /// VidInit (Table.cpp:45-115). env даёт scale/outlineWidth из uiStatic.
    pub fn vid_init(&mut self, env: &TableEnv) {
        self.scale_x = env.scale_x;
        self.scale_y = env.scale_y;

        self.background_color.set_default(UI_COLOR_BLACK);
        self.header_color.set_default(UI_COLOR_HELP);
        self.color_stroke.set_default(UI_INPUT_FG_COLOR);
        self.stroke_focused_color.set_default(UI_INPUT_TEXT_COLOR);

        if self.stroke_width == 0 {
            self.stroke_width = env.outline_width;
        }

        self.num_rows = if self.char_h > 0 {
            (self.size.h - self.stroke_width * 2) / self.char_h - 1
        } else {
            0
        };

        let rows = self.rows();
        if self.cur_item == 0 {
            self.adjust_top_to_current(rows);
        }

        self.fixed_summ = 0.0;
        self.dynamic_summ = 0.0;

        let cols = self.cols().min(MAX_TABLE_COLUMNS as i32).max(0);
        for i in 0..cols {
            let idx = i as usize;
            if self.columns[idx].width == 0.0 {
                // C++: SetColumnWidth(i, 1 / GetColumns(), false) — float деление.
                let w = 1.0f32 / (self.cols() as f32);
                self.set_column_width(i, w, false);
            }
            if self.columns[idx].fixed {
                self.fixed_summ += self.columns[idx].width;
            } else {
                self.dynamic_summ += self.columns[idx].width;
            }
        }

        self.fixed_summ *= self.scale_x;

        self.header_size.h = (self.char_h as f32 * HEADER_HEIGHT_FRAC) as i32;

        self.arrow = if self.show_scroll_bar {
            Size::new(24, 24)
        } else {
            Size::new(0, 0)
        }
        .scale(self.scale_x, self.scale_y);

        self.down_arrow.x = self.pos.x + self.size.w - self.arrow.w + self.stroke_width;
        self.up_arrow.x = self.down_arrow.x;
        self.up_arrow.y = self.pos.y - self.stroke_width;
        self.down_arrow.y = self.up_arrow.y + self.size.h - self.arrow.h + self.stroke_width * 2;
        if !self.framed_hint_text {
            self.up_arrow.y += self.header_size.h;
        }

        self.header_size.w = self.size.w - self.arrow.w + self.stroke_width;

        self.box_pos = Point::new(self.pos.x, self.pos.y + self.header_size.h);
        self.box_size = Size::new(self.header_size.w, self.size.h - self.header_size.h);
        let _ = rows;
    }

    /// MoveView (Table.cpp:117-136) — включая quirk сравнения с abs(delta)
    /// (не с 0): шаг назад от середины всё равно сбрасывает в 0 и возвращает false.
    pub fn move_view(&mut self, delta: i32) -> bool {
        self.top_item += delta;
        if self.top_item < delta.abs() {
            self.top_item = 0;
            return false;
        } else if self.top_item > self.rows() - self.num_rows {
            if self.rows() - self.num_rows < 0 {
                self.top_item = 0;
            } else {
                self.top_item = self.rows() - self.num_rows;
            }
            return false;
        }
        true
    }

    /// MoveCursor (Table.cpp:138-153).
    pub fn move_cursor(&mut self, delta: i32) -> bool {
        self.cur_item += delta;
        if self.cur_item < 0 {
            self.cur_item = 0;
            return false;
        } else if self.cur_item > self.rows() - 1 {
            self.cur_item = self.rows() - 1;
            return false;
        }
        true
    }

    /// SetCurrentIndex (Table.cpp:155-174). bound(0, idx, rows): rows включительно
    /// (quirk C++ — индекс == rows допустим).
    pub fn set_current_index(&mut self, idx: i32) {
        let rows = self.rows();
        self.cur_item = bound(0, idx, rows);
        if self.cur_item < self.top_item {
            self.top_item = self.cur_item;
        }
        if self.num_rows != 0 {
            // check if already vidinit (тот же блок, что adjust_top_to_current,
            // но без повторной проверки cur<top — в C++ она уже сделана выше;
            // результат идентичен, т.к. top только что выровнен)
            if self.cur_item > self.top_item + self.num_rows - 1 {
                self.top_item = self.cur_item - self.num_rows + 1;
            }
            if self.top_item > rows - self.num_rows {
                self.top_item = rows - self.num_rows;
            }
            if self.top_item < 0 {
                self.top_item = 0;
            }
        } else {
            self.top_item = 0; // will be recalculated on vidinit
        }
    }

    fn in_rect(&self, env: &TableEnv, p: Point, s: Size) -> bool {
        cursor_in_rect(env.cursor_x, env.cursor_y, p, s)
    }

    /// KeyUp (Table.cpp:176-289). env — курсор/realTime/sizeX-заменители uiStatic.
    pub fn key_up(&mut self, key: i32, env: &TableEnv) -> TableKeyResult {
        self.scale_x = env.scale_x;
        self.scale_y = env.scale_y;
        let mut sound: Option<TableSound> = None;
        let mut noscroll = false;
        self.scroll_bar_sliding = false;
        let rows = self.rows();
        let cols = self.cols();

        match key {
            K_MOUSE1 => {
                noscroll = true;
                if self.has_flag(QMF_HASMOUSEFOCUS) {
                    if self.in_rect(env, self.up_arrow, self.arrow) {
                        sound = Some(if self.move_view(-5) {
                            TableSound::Move
                        } else {
                            TableSound::Buzz
                        });
                    } else if self.in_rect(env, self.down_arrow, self.arrow) {
                        sound = Some(if self.move_view(5) {
                            TableSound::Move
                        } else {
                            TableSound::Buzz
                        });
                    } else if self.in_rect(env, self.box_pos, self.box_size) {
                        let starty = self.box_pos.y + self.stroke_width;
                        let endy = starty + self.num_rows * self.char_h;
                        if env.cursor_y > starty && env.cursor_y < endy && self.char_h > 0 {
                            let offsety = env.cursor_y - starty;
                            let new_cur = self.top_item + offsety / self.char_h;
                            if new_cur < rows {
                                if new_cur == self.cur_item {
                                    if env.real_time_ms - self.last_item_mouse_change < 200 {
                                        // 200 msec to double click
                                        if let Some(m) = self.model.as_mut() {
                                            m.on_activate_entry(self.cur_item);
                                        }
                                    }
                                } else {
                                    self.cur_item = new_cur;
                                    sound = Some(TableSound::Null);
                                }
                                self.last_item_mouse_change = env.real_time_ms;
                            }
                        }
                    } else if self.allow_sorting && self.in_rect(env, self.pos, self.header_size) {
                        let mut p = self.pos;
                        let mut sz = Size::new(0, self.header_size.h);
                        let n = cols.min(MAX_TABLE_COLUMNS as i32).max(0);
                        for i in 0..n {
                            sz.w = self.column_pixel_width(i as usize, self.header_size.w);
                            if self.in_rect(env, p, sz) {
                                if self.get_sorting_column() != i {
                                    self.set_sorting_column_default(i);
                                } else {
                                    self.swap_order();
                                }
                            }
                            p.x += sz.w;
                        }
                    }
                }
            }
            K_ENTER | K_AUX1 | K_AUX31 | K_AUX32 => {
                if let Some(m) = self.model.as_mut() {
                    m.on_activate_entry(self.cur_item);
                }
            }
            _ => {}
        }

        if !noscroll {
            self.adjust_top_to_current(rows);
        }
        TableKeyResult::from_sound(sound)
    }

    /// KeyDown (Table.cpp:291-397).
    pub fn key_down(&mut self, key: i32, env: &TableEnv) -> TableKeyResult {
        self.scale_x = env.scale_x;
        self.scale_y = env.scale_y;
        let mut sound: Option<TableSound> = None;
        let mut noscroll = false;
        let rows = self.rows();

        match key {
            K_MOUSE1 => {
                noscroll = true;
                if self.has_flag(QMF_HASMOUSEFOCUS) {
                    if self.in_rect(env, self.up_arrow, self.arrow)
                        || self.in_rect(env, self.down_arrow, self.arrow)
                        || self.in_rect(env, self.box_pos, self.box_size)
                        || (self.allow_sorting && self.in_rect(env, self.pos, self.header_size))
                    {
                        // C++: пустые ветки (только noscroll)
                    } else {
                        // ADAMIX: клик по треку скроллбара (выше/ниже ползунка)
                        let above = cursor_in_rect_xy(
                            env.cursor_x,
                            env.cursor_y,
                            self.up_arrow.x,
                            self.up_arrow.y + self.arrow.h,
                            self.arrow.w,
                            self.sbar_pos.y - self.up_arrow.y - self.arrow.h,
                        );
                        let below = cursor_in_rect_xy(
                            env.cursor_x,
                            env.cursor_y,
                            self.up_arrow.x,
                            self.sbar_pos.y + self.sbar_size.h,
                            self.arrow.w,
                            self.down_arrow.y - self.sbar_pos.y - self.sbar_size.h,
                        );
                        if above || below {
                            self.scroll_bar_sliding = true;
                        }
                    }
                }
            }
            K_HOME | K_KP_HOME => {
                if self.cur_item != 0 {
                    self.cur_item = 0;
                    sound = Some(TableSound::Move);
                } else {
                    sound = Some(TableSound::Buzz);
                }
            }
            K_END | K_KP_END => {
                if self.cur_item != rows - 1 {
                    self.cur_item = rows - 1;
                    sound = Some(TableSound::Move);
                } else {
                    sound = Some(TableSound::Buzz);
                }
            }
            // C++: PGDN/PGUP двигают всего на ±2 (не на страницу) — как в файле.
            K_PGDN | K_KP_PGDN => {
                sound = Some(if self.move_cursor(2) {
                    TableSound::Move
                } else {
                    TableSound::Buzz
                });
            }
            K_PGUP | K_KP_PGUP => {
                sound = Some(if self.move_cursor(-2) {
                    TableSound::Move
                } else {
                    TableSound::Buzz
                });
            }
            K_UPARROW | K_KP_UPARROW | K_MWHEELUP => {
                sound = Some(if self.move_cursor(-1) {
                    TableSound::Move
                } else {
                    TableSound::Buzz
                });
            }
            K_DOWNARROW | K_KP_DOWNARROW | K_MWHEELDOWN => {
                sound = Some(if self.move_cursor(1) {
                    TableSound::Move
                } else {
                    TableSound::Buzz
                });
            }
            K_BACKSPACE | K_DEL | K_AUX30 => {
                if let Some(m) = self.model.as_mut() {
                    m.on_delete_entry(self.cur_item);
                }
            }
            _ => {}
        }

        if !noscroll {
            self.adjust_top_to_current(rows);
        }
        TableKeyResult::from_sound(sound)
    }

    fn pulse_color(&self, env: &TableEnv) -> u32 {
        // C++: PackAlpha(colorBase, 255 * (0.5 + 0.5 * sin(realTime / UI_PULSE_DIVISOR)))
        let a =
            (255.0f32 * (0.5 + 0.5 * ((env.real_time_ms as f32) / UI_PULSE_DIVISOR).sin())) as u32;
        pack_alpha(self.color_base.rgba, a)
    }

    /// DrawLine заголовка (Table.cpp:399-455) — const char** вариант.
    /// texts: заголовки; size ограничивается MAX_TABLE_COLUMNS внутри.
    pub fn draw_line_header<S: TableDrawSink>(
        &self,
        p0: Point,
        texts: &[Option<&str>],
        sink: &mut S,
        env: &TableEnv,
        text_color: u32,
        force_col: bool,
        fill_color: u32,
    ) {
        let mut textflags: u32 = 0;
        if self.has_flag(QMF_DROPSHADOW) {
            textflags |= ETF_SHADOW;
        }
        if force_col {
            textflags |= ETF_FORCECOL;
        }
        let mut sz = Size::new(0, self.header_size.h);
        let mut p = p0;
        if fill_color != 0 {
            sz.w = self.header_size.w;
            sink.fill_rect(p, sz, fill_color);
        }
        let size = texts.len().min(MAX_TABLE_COLUMNS);
        for i in 0..size {
            let pt = p;
            sz.w = self.column_pixel_width(i, self.header_size.w);
            // C++: `if (!psz[i]) continue;` — шаг for-цикла (p.x += sz.w) при этом
            // всё равно выполняется.
            let Some(text) = texts[i] else {
                p.x += sz.w;
                continue;
            };
            let mut text_pt = pt;
            if self.allow_sorting && i as i32 == self.get_sorting_column() {
                let pic_name = if self.is_ascend() {
                    UI_ASCEND
                } else {
                    UI_DESCEND
                };
                if let Some(pic0) = sink.pic_size(pic_name) {
                    // C++: PIC_Size(hPic) * uiStatic.scaleX (оба поля на scaleX)
                    let pic_size = pic0.scale(self.scale_x, self.scale_x);
                    let mut pic_pos = pt;
                    pic_pos.y += env.font_ascent;
                    if self.is_ascend() {
                        pic_pos.y -= pic_size.h;
                    }
                    sink.draw_image(
                        pic_pos,
                        pic_size,
                        (255, 255, 255, 255),
                        ImageDrawMode::Additive,
                        pic_name,
                    );
                    text_pt.x += pic_size.w; // C++: pt.x += picSize.w
                }
            }
            self.draw_header_text(sink, text_pt, sz, text, text_color, i, textflags);
            p.x += sz.w;
        }
    }

    fn draw_header_text<S: TableDrawSink>(
        &self,
        sink: &mut S,
        pt: Point,
        sz: Size,
        text: &str,
        text_color: u32,
        i: usize,
        textflags: u32,
    ) {
        let alignment = match self.model.as_ref() {
            Some(m) => m.alignment_for_column(i as i32),
            None => QM_LEFT,
        };
        sink.draw_string(pt, sz, text, text_color, self.char_h, alignment, textflags);
    }

    /// DrawLine строки (Table.cpp:457-567) — по индексу строки модели.
    pub fn draw_line_row<S: TableDrawSink>(
        &self,
        p0: Point,
        line: i32,
        sink: &mut S,
        text_color_in: u32,
        force_col: bool,
        fill_color_in: u32,
    ) {
        let mut text_color = text_color_in;
        let mut fill_color = fill_color_in;
        let mut sz = Size::new(0, self.char_h);
        let Some(model) = self.model.as_ref() else {
            return;
        };
        if let Some((c, force)) = model.line_color(line) {
            if fill_color == 0 || force {
                fill_color = c;
            }
        }
        if fill_color != 0 {
            sz.w = self.header_size.w;
            sink.fill_rect(p0, sz, fill_color);
        }
        let mut p = p0;
        let cols = model.columns().min(MAX_TABLE_COLUMNS as i32).max(0);
        for i in 0..cols {
            let mut textflags: u32 = 0;
            if self.has_flag(QMF_DROPSHADOW) {
                textflags |= ETF_SHADOW;
            }
            sz.w = self.column_pixel_width(i as usize, self.box_size.w);
            let Some(text) = model.cell_text(line, i) else {
                p.x += sz.w;
                continue;
            };
            // копируем текст: sink-вызовы ниже не должны держать borrow модели
            let text_owned = text.to_string();
            let cell_type = model.cell_type(line, i);
            let mut cell_text_color = text_color;
            let custom = model.cell_colors(line, i);
            if let Some((c, force)) = custom {
                if force || force_col {
                    textflags |= ETF_FORCECOL;
                }
                cell_text_color = c;
                text_color = cell_text_color; // C++ перезаписывает textColor локально
            }
            match cell_type {
                CellType::Text => {
                    if !model.is_cell_text_wrapped(line, i) {
                        textflags |= ETF_NOSIZELIMIT;
                    }
                    sink.draw_string(
                        p,
                        sz,
                        &text_owned,
                        cell_text_color,
                        self.char_h,
                        model.alignment_for_column(i),
                        textflags,
                    );
                }
                CellType::ImageDefault
                | CellType::ImageAdditive
                | CellType::ImageTrans
                | CellType::ImageHoles => {
                    let Some(pic0) = sink.pic_size(&text_owned) else {
                        p.x += sz.w;
                        continue;
                    };
                    let mut pic_pos = p;
                    let mut pic_size = pic0;
                    if pic_size.h != 0 {
                        let scale = self.char_h as f32 / pic_size.h as f32;
                        pic_size = pic_size.scale(scale, scale);
                    }
                    match model.alignment_for_column(i) {
                        QM_RIGHT => pic_pos.x += sz.w - pic_size.w,
                        QM_CENTER => pic_pos.x += (sz.w - pic_size.w) / 2,
                        _ => {}
                    }
                    let rgba = match custom {
                        Some((c, _)) => unpack_rgba(c),
                        None => (255, 255, 255, 255),
                    };
                    let mode = match cell_type {
                        CellType::ImageAdditive => ImageDrawMode::Additive,
                        CellType::ImageHoles => ImageDrawMode::Holes,
                        CellType::ImageTrans => ImageDrawMode::Trans,
                        _ => ImageDrawMode::Default,
                    };
                    sink.draw_image(pic_pos, pic_size, rgba, mode, &text_owned);
                }
            }
            p.x += sz.w;
        }
    }

    /// Draw (Table.cpp:569-808). Порядок вызовов sink повторяет C++.
    pub fn draw<S: TableDrawSink>(&mut self, env: &mut TableEnv, sink: &mut S) {
        self.scale_x = env.scale_x;
        self.scale_y = env.scale_y;
        let rows = self.rows();
        let sel_color = pack_rgb(80, 56, 24);

        // HACKHACK: пересчёт iNumRows, не больше числа строк
        self.num_rows = if self.char_h > 0 {
            (self.size.h - self.stroke_width * 2) / self.char_h - 1
        } else {
            0
        };
        if self.num_rows > rows {
            self.num_rows = rows;
        }

        if self.in_rect(env, self.box_pos, self.box_size) {
            let new_cur = if self.char_h > 0 {
                self.top_item + (env.cursor_y - self.box_pos.y) / self.char_h
            } else {
                -1
            };
            self.highlight = if new_cur < rows { new_cur } else { -1 };
        } else {
            self.highlight = -1;
        }

        if let Some(bg) = self.background.clone() {
            sink.draw_pic(self.pos, self.size, UI_COLOR_WHITE, &bg);
        } else if self.framed_hint_text {
            let sz = self.header_size.add_vertical(self.box_size.h);
            sink.fill_rect(self.pos, sz, self.background_color.rgba);
        } else {
            sink.fill_rect(self.box_pos, self.box_size, self.background_color.rgba);
        }

        let columns = self.cols().min(MAX_TABLE_COLUMNS as i32).max(0) as usize;
        let header_refs: Vec<Option<&str>> = self.header_texts[..columns]
            .iter()
            .map(|o| o.as_deref())
            .collect();
        self.draw_line_header(
            self.pos,
            &header_refs,
            sink,
            env,
            self.header_color.rgba,
            true,
            0,
        );

        if self.background.is_none() {
            let color = if self.focus_animation == FocusAnimation::HighlightIfFocus
                && self.has_flag(QMF_HASKEYBOARDFOCUS)
            {
                self.stroke_focused_color.rgba
            } else {
                self.color_stroke.rgba
            };
            if self.framed_hint_text {
                sink.draw_rectangle_ext(
                    self.pos,
                    self.header_size,
                    color,
                    self.stroke_width,
                    QM_LEFT | QM_TOP | QM_RIGHT,
                );
            }
            if self.draw_stroke {
                // C++: UI_DrawRectangleExt(boxPos, boxSize, color, iStrokeWidth) — flags=0
                sink.draw_rectangle_ext(self.box_pos, self.box_size, color, self.stroke_width, 0);
            }
        }

        // --- скроллбар: step и размер ползунка (ADAMIX) ---
        let track_h = self.down_arrow.y - self.up_arrow.y - self.arrow.h;
        let step: f32 = if rows <= 1 {
            1.0
        } else {
            track_h as f32 / (rows - 1) as f32
        };
        self.sbar_pos.x = self.up_arrow.x + (self.arrow.w as f32 * 0.125) as i32;
        self.sbar_size.w = (self.arrow.w as f32 * 0.75) as i32;
        if track_h - ((rows - 1) * self.char_h) / 2 < 2 {
            self.sbar_size.h = (track_h as f32 - step * (rows - self.num_rows) as f32) as i32;
            self.sbar_pos.y = self.up_arrow.y + self.arrow.h + (step * self.top_item as f32) as i32;
        } else {
            self.sbar_size.h = track_h - ((rows - self.num_rows) * self.char_h) / 2;
            self.sbar_pos.y = self.up_arrow.y + self.arrow.h + (self.top_item * self.char_h) / 2;
        }

        // --- drag-скролл (static ac_y в C++ -> поля) ---
        if env.cursor_down
            && !self.scroll_bar_sliding
            && self.has_flag(QMF_HASMOUSEFOCUS)
            && self.char_h > 0
        {
            if self.in_rect(env, self.box_pos, self.box_size) {
                self.drag_accum_box += env.cursor_dy;
                env.cursor_dy = 0.0;
                let ac = self.drag_accum_box;
                if ac > self.char_h as f32 / 2.0 {
                    self.top_item = (self.top_item as f32 - (ac / self.char_h as f32 - 0.5)) as i32;
                    if self.top_item < 0 {
                        self.top_item = 0;
                    }
                    self.drag_accum_box = 0.0;
                }
                if ac < -(self.char_h as f32 / 2.0) {
                    self.top_item = (self.top_item as f32 - (ac / self.char_h as f32 - 0.5)) as i32;
                    if self.top_item > rows - self.num_rows {
                        self.top_item = rows - self.num_rows;
                    }
                    self.drag_accum_box = 0.0;
                }
            } else if step != 0.0 && self.in_rect(env, self.sbar_pos, self.sbar_size) {
                self.drag_accum_sbar += env.cursor_dy;
                env.cursor_dy = 0.0;
                let ac = self.drag_accum_sbar;
                if ac < -step {
                    self.top_item = (self.top_item as f32 + (ac / step + 0.5)) as i32;
                    if self.top_item < 0 {
                        self.top_item = 0;
                    }
                    self.drag_accum_sbar = 0.0;
                }
                if ac > step {
                    self.top_item = (self.top_item as f32 + (ac / step + 0.5)) as i32;
                    if self.top_item > rows - self.num_rows {
                        self.top_item = rows - self.num_rows;
                    }
                    self.drag_accum_sbar = 0.0;
                }
            }
        }

        // стрелочная подложка
        sink.fill_rect(
            Point::new(self.up_arrow.x, self.up_arrow.y + self.arrow.h),
            Size::new(self.arrow.w, track_h),
            UI_INPUT_FG_COLOR,
        );

        // ADAMIX: ползунок тянется мышью
        if self.scroll_bar_sliding {
            let dist = env.cursor_y - self.sbar_pos.y - (self.sbar_size.h >> 1);
            // условие C++ дословно: ((dist/2)>(ch/2)) || ((dist/2)<(ch/2))
            if ((dist / 2) > (self.char_h / 2) || (dist / 2) < (self.char_h / 2))
                && self.top_item <= rows - self.num_rows
                && self.top_item >= 0
            {
                if (dist / 2) > (self.char_h / 2) && self.top_item < rows - self.num_rows - 1 {
                    self.top_item += 1;
                }
                if (dist / 2) < -(self.char_h / 2) && self.top_item > 0 {
                    self.top_item -= 1;
                }
            }
            if self.top_item < 0 {
                self.top_item = 0;
            }
            if self.top_item > rows - self.num_rows - 1 {
                self.top_item = rows - self.num_rows - 1;
            }
        }
        if self.scroll_bar_sliding {
            sink.fill_rect(
                Point::new(self.sbar_pos.x, self.up_arrow.y + self.arrow.h),
                Size::new(self.sbar_size.w, track_h),
                UI_COLOR_BLACK,
            );
        }

        // --- стрелки ---
        if self.has_flag(QMF_GRAYED) {
            sink.draw_pic(
                self.up_arrow,
                self.arrow,
                UI_COLOR_DK_GREY,
                &self.up_arrow_pic.clone(),
            );
            sink.draw_pic(
                self.down_arrow,
                self.arrow,
                UI_COLOR_DK_GREY,
                &self.down_arrow_pic.clone(),
            );
        } else {
            let mut scrollbar_focus = self.in_rect(env, self.sbar_pos, self.sbar_size);
            if self.scroll_bar_sliding {
                scrollbar_focus = true;
            }
            sink.fill_rect(
                self.sbar_pos,
                self.sbar_size,
                if scrollbar_focus {
                    UI_INPUT_TEXT_COLOR
                } else {
                    UI_COLOR_BLACK
                },
            );

            if !env.is_item_at_cursor {
                sink.draw_pic(
                    self.up_arrow,
                    self.arrow,
                    UI_COLOR_WHITE,
                    &self.up_arrow_pic.clone(),
                );
                sink.draw_pic(
                    self.down_arrow,
                    self.arrow,
                    UI_COLOR_WHITE,
                    &self.down_arrow_pic.clone(),
                );
            } else {
                let up_focus = self.in_rect(env, self.up_arrow, self.arrow);
                let down_focus = self.in_rect(env, self.down_arrow, self.arrow);
                match self.focus_animation {
                    FocusAnimation::HighlightIfFocus => {
                        let up_name = if up_focus {
                            self.up_arrow_focus_pic.clone()
                        } else {
                            self.up_arrow_pic.clone()
                        };
                        let down_name = if down_focus {
                            self.down_arrow_focus_pic.clone()
                        } else {
                            self.down_arrow_pic.clone()
                        };
                        sink.draw_pic(self.up_arrow, self.arrow, UI_COLOR_WHITE, &up_name);
                        sink.draw_pic(self.down_arrow, self.arrow, UI_COLOR_WHITE, &down_name);
                    }
                    FocusAnimation::PulseIfFocus => {
                        let pc = self.pulse_color(env);
                        let up_name = if up_focus {
                            self.up_arrow_focus_pic.clone()
                        } else {
                            self.up_arrow_pic.clone()
                        };
                        let down_name = if down_focus {
                            self.down_arrow_focus_pic.clone()
                        } else {
                            self.down_arrow_pic.clone()
                        };
                        sink.draw_pic(
                            self.up_arrow,
                            self.arrow,
                            if up_focus { pc } else { self.color_base.rgba },
                            &up_name,
                        );
                        sink.draw_pic(
                            self.down_arrow,
                            self.arrow,
                            if down_focus { pc } else { self.color_base.rgba },
                            &down_name,
                        );
                    }
                    FocusAnimation::NoFocusAnimation => {}
                }
            }
        }

        // --- строки под scissor ---
        sink.push_scissor(self.box_pos, self.box_size);
        let mut y = self.box_pos.y;
        let mut i = self.top_item;
        let end = (self.num_rows + self.top_item).min(rows);
        while i < rows && i < end {
            let mut color = self.color_base.rgba;
            let mut force_col = false;
            let mut fill_color: u32 = 0;
            if self.has_flag(QMF_GRAYED) {
                color = UI_COLOR_DK_GREY;
                force_col = true;
            } else if !self.has_flag(QMF_INACTIVE) {
                if i == self.cur_item {
                    match self.focus_animation {
                        FocusAnimation::HighlightIfFocus => color = self.color_focus.rgba,
                        FocusAnimation::PulseIfFocus => color = self.pulse_color(env),
                        FocusAnimation::NoFocusAnimation => {}
                    }
                    fill_color = sel_color;
                } else if i == self.highlight {
                    fill_color = 0x8038_3838;
                }
            }
            self.draw_line_row(
                Point::new(self.box_pos.x, y),
                i,
                sink,
                color,
                force_col,
                fill_color,
            );
            i += 1;
            y += self.char_h;
        }
        sink.pop_scissor();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Debug, Clone)]
    struct TestModel {
        cells: Vec<Vec<Option<String>>>,
        cols: i32,
        sortable: bool,
        sort_log: Vec<(i32, bool)>,
        activated: Vec<i32>,
        deleted: Vec<i32>,
    }
    impl TestModel {
        fn new(rows: usize, cols: usize) -> Self {
            let cells = (0..rows)
                .map(|r| (0..cols).map(|c| Some(format!("r{}c{}", r, c))).collect())
                .collect();
            Self {
                cells,
                cols: cols as i32,
                sortable: true,
                sort_log: Vec::new(),
                activated: Vec::new(),
                deleted: Vec::new(),
            }
        }
    }
    impl TableModel for TestModel {
        fn update(&mut self) {}
        fn columns(&self) -> i32 {
            self.cols
        }
        fn rows(&self) -> i32 {
            self.cells.len() as i32
        }
        fn cell_text(&self, line: i32, column: i32) -> Option<&str> {
            self.cells
                .get(line as usize)?
                .get(column as usize)?
                .as_deref()
        }
        fn on_delete_entry(&mut self, line: i32) {
            self.deleted.push(line);
        }
        fn on_activate_entry(&mut self, line: i32) {
            self.activated.push(line);
        }
        fn sort(&mut self, column: i32, ascend: bool) -> bool {
            self.sort_log.push((column, ascend));
            if !self.sortable || column < 0 {
                return false;
            }
            let mut idx: Vec<usize> = (0..self.cells.len()).collect();
            idx.sort_by(|&a, &b| {
                let ka = self.cells[a][column as usize].clone().unwrap_or_default();
                let kb = self.cells[b][column as usize].clone().unwrap_or_default();
                if ascend {
                    ka.cmp(&kb)
                } else {
                    kb.cmp(&ka)
                }
            });
            let old = std::mem::take(&mut self.cells);
            self.cells = idx.iter().map(|&i| old[i].clone()).collect();
            true
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Ev {
        Fill(Point, Size, u32),
        Str(Point, Size, String, u32, u32),
        Pic(Point, Size, u32, String),
        RectExt(Point, Size, u32, i32, u32),
        Push(Point, Size),
        Pop,
        Img(Point, Size, (i32, i32, i32, i32), ImageDrawMode, String),
    }
    struct RecSink {
        ev: Vec<Ev>,
        pics: Vec<(String, Size)>,
    }
    impl RecSink {
        fn new() -> Self {
            Self {
                ev: Vec::new(),
                pics: Vec::new(),
            }
        }
    }
    impl TableDrawSink for RecSink {
        fn fill_rect(&mut self, p: Point, s: Size, c: u32) {
            self.ev.push(Ev::Fill(p, s, c));
        }
        fn draw_string(&mut self, p: Point, s: Size, t: &str, c: u32, _ch: i32, _a: u32, _f: u32) {
            self.ev.push(Ev::Str(p, s, t.to_string(), c, _f));
        }
        fn draw_pic(&mut self, p: Point, s: Size, c: u32, n: &str) {
            self.ev.push(Ev::Pic(p, s, c, n.to_string()));
        }
        fn draw_rectangle_ext(&mut self, p: Point, s: Size, c: u32, w: i32, f: u32) {
            self.ev.push(Ev::RectExt(p, s, c, w, f));
        }
        fn push_scissor(&mut self, p: Point, s: Size) {
            self.ev.push(Ev::Push(p, s));
        }
        fn pop_scissor(&mut self) {
            self.ev.push(Ev::Pop);
        }
        fn pic_size(&self, n: &str) -> Option<Size> {
            self.pics
                .iter()
                .find(|(name, _)| name == n)
                .map(|(_, s)| *s)
        }
        fn draw_image(
            &mut self,
            p: Point,
            s: Size,
            rgba: (i32, i32, i32, i32),
            m: ImageDrawMode,
            n: &str,
        ) {
            self.ev.push(Ev::Img(p, s, rgba, m, n.to_string()));
        }
    }

    fn table(rows: usize, cols: usize) -> MenuTable<TestModel> {
        let mut t = MenuTable::with_model(TestModel::new(rows, cols));
        t.set_frame(Point::new(10, 20), Size::new(200, 100), 10);
        for c in 0..cols as i32 {
            t.setup_column(c, &format!("H{}", c), 0.0, false);
        }
        t
    }
    fn env() -> TableEnv {
        TableEnv {
            outline_width: 2,
            ..Default::default()
        }
    }

    #[test]
    fn ctor_defaults() {
        let t: MenuTable<TestModel> = MenuTable::new();
        assert!(!t.framed_hint_text && !t.allow_sorting && t.show_scroll_bar);
        assert_eq!(t.get_sorting_column(), -1);
        assert_eq!(t.get_current_index(), 0);
        assert_eq!(t.highlight(), -1);
        assert_eq!(t.focus_animation, FocusAnimation::HighlightIfFocus);
        assert!(t.draw_stroke);
        assert_eq!(t.up_arrow_picture(), UI_UPARROW);
        assert_eq!(t.down_arrow_picture(), UI_DOWNARROW);
    }

    #[test]
    fn header_and_width_bounds() {
        let mut t = table(5, 3);
        t.set_header_text(16, "nope");
        t.set_header_text(-1, "nope");
        assert_eq!(t.header_text(16), None);
        t.set_column_width(99, 1.0, true);
        assert_eq!(t.column(99), None);
        t.setup_column(2, "Name", 0.5, true);
        assert_eq!(t.header_text(2), Some("Name"));
        assert_eq!(t.column(2).unwrap().width, 0.5);
        assert!(t.column(2).unwrap().fixed);
    }

    #[test]
    fn vid_init_geometry() {
        let mut t = table(20, 3);
        t.vid_init(&env());
        // num_rows = (100 - 2*2)/10 - 1 = 8
        assert_eq!(t.num_rows(), 8);
        // header_h = 10*1.75 = 17
        assert_eq!(t.header_size().h, 17);
        // header_w = 200 - 24 + 2 = 178
        assert_eq!(t.header_size().w, 178);
        assert_eq!(t.arrow_size(), Size::new(24, 24));
        assert_eq!(t.up_arrow_pos(), Point::new(188, 35)); // 20-2+17
        // downArrow.y считался ДО сдвига upArrow.y на header (Table.cpp:100-105):
        // (20-2)+100-24+4 = 98, сдвигается только up.
        assert_eq!(t.down_arrow_pos().y, 98);
        assert_eq!(t.box_pos(), Point::new(10, 37));
        assert_eq!(t.box_size(), Size::new(178, 83));
        // автоширина 1/3 на колонку
        assert!((t.dynamic_summ() - 1.0).abs() < 1e-5);
        assert_eq!(t.background_color.value(), UI_COLOR_BLACK);
        assert_eq!(t.header_color.value(), UI_COLOR_HELP);
        assert_eq!(t.stroke_width, 2);
    }

    #[test]
    fn vid_init_fixed_summ_scaled() {
        let mut t = table(5, 2);
        t.set_column_width(0, 40.0, true);
        t.set_column_width(1, 0.5, false);
        let mut e = env();
        e.scale_x = 2.0;
        e.scale_y = 2.0;
        t.vid_init(&e);
        assert_eq!(t.fixed_summ(), 80.0);
        assert_eq!(t.dynamic_summ(), 0.5);
        // fixed ширина колонки: 40*2=80; dyn: (178*? header_w = 200-48+2=154; (154-80)*0.5/0.5=74)
        assert_eq!(t.column_pixel_width(0, t.header_size().w), 80);
        assert_eq!(t.column_pixel_width(1, t.header_size().w), 74);
    }

    #[test]
    fn move_cursor_bounds() {
        let mut t = table(5, 2);
        assert!(t.move_cursor(1));
        assert_eq!(t.get_current_index(), 1);
        assert!(!t.move_cursor(-5));
        assert_eq!(t.get_current_index(), 0);
        assert!(!t.move_cursor(99));
        assert_eq!(t.get_current_index(), 4);
    }

    #[test]
    fn move_view_quirk() {
        let mut t = table(20, 2);
        t.vid_init(&env()); // num_rows=8
        t.set_current_index(3); // top=0
                                // C++ quirk: top=3-5=-2 < abs(-5) => 0, false
        assert!(!t.move_view(-5));
        assert_eq!(t.top_item(), 0);
        // шаг вниз до границы: max top = 20-8=12
        for _ in 0..10 {
            t.move_view(5);
        }
        assert_eq!(t.top_item(), 12);
    }

    #[test]
    fn set_current_index_bound_inclusive_rows() {
        let mut t = table(5, 2);
        t.vid_init(&env());
        t.set_current_index(999);
        assert_eq!(t.get_current_index(), 5); // bound(0,idx,rows) — rows включительно
        t.set_current_index(-3);
        assert_eq!(t.get_current_index(), 0);
        t.set_current_index(4);
        assert_eq!(t.get_current_index(), 4);
    }

    #[test]
    fn sorting_supported_and_unsupported() {
        let mut t = table(3, 2);
        t.allow_sorting = true;
        t.set_sorting_column_default(1);
        assert_eq!(t.get_sorting_column(), 1);
        assert!(t.is_ascend());
        t.swap_order();
        assert_eq!(t.get_sorting_column(), 1);
        assert!(!t.is_ascend());
        t.disable_sorting();
        assert_eq!(t.get_sorting_column(), -1);
        assert!(t.is_ascend()); // SetSortingColumn(-1) => ascend=true по умолчанию

        let mut m = TestModel::new(3, 2);
        m.sortable = false;
        let mut t2 = MenuTable::with_model(m);
        t2.set_sorting_column(0, true);
        assert_eq!(t2.get_sorting_column(), -1); // Sort()==false => -1
    }

    #[test]
    fn key_down_navigation_and_delete() {
        let mut t = table(5, 2);
        t.vid_init(&env());
        let e = env();
        let r = t.key_down(K_DOWNARROW, &e);
        assert!(r.handled && r.sound == Some(TableSound::Move) && r.changed_event());
        assert_eq!(t.get_current_index(), 1);
        // PGDN = +2 в C++
        t.key_down(K_PGDN, &e);
        assert_eq!(t.get_current_index(), 3);
        t.key_down(K_PGUP, &e);
        assert_eq!(t.get_current_index(), 1);
        t.key_down(K_UPARROW, &e);
        assert_eq!(t.get_current_index(), 0);
        let r = t.key_down(K_UPARROW, &e);
        assert!(r.handled && r.sound == Some(TableSound::Buzz) && !r.changed_event());
        t.key_down(K_END, &e);
        assert_eq!(t.get_current_index(), 4);
        t.key_down(K_HOME, &e);
        assert_eq!(t.get_current_index(), 0);
        t.key_down(K_DEL, &e);
        assert_eq!(t.model().unwrap().deleted, vec![0]);
    }

    #[test]
    fn key_up_enter_activates() {
        let mut t = table(5, 2);
        t.set_current_index(2);
        let r = t.key_up(K_ENTER, &env());
        assert!(!r.handled);
        assert_eq!(t.model().unwrap().activated, vec![2]);
    }

    #[test]
    fn key_up_mouse_row_and_double_click() {
        let mut t = table(10, 2);
        t.vid_init(&env());
        t.set_has_mouse_focus(true);
        // box_pos=(10,37), stroke=2 => starty=39; строка 2: y in (39+20, 39+30)
        let mut e = env();
        e.cursor_x = 20;
        e.cursor_y = 39 + 25;
        e.real_time_ms = 1000;
        let r = t.key_up(K_MOUSE1, &e);
        assert!(r.handled && r.sound == Some(TableSound::Null));
        assert_eq!(t.get_current_index(), 2);
        assert_eq!(t.last_item_mouse_change(), 1000);
        // второй клик по той же строке в пределах 200мс => OnActivateEntry
        e.real_time_ms = 1150;
        t.key_up(K_MOUSE1, &e);
        assert_eq!(t.model().unwrap().activated, vec![2]);
        // после 200мс — без активации
        e.real_time_ms = 5000;
        t.key_up(K_MOUSE1, &e);
        assert_eq!(t.model().unwrap().activated.len(), 1);
    }

    #[test]
    fn key_up_mouse_header_sort_toggle() {
        let mut t = table(10, 3);
        t.allow_sorting = true;
        t.vid_init(&env());
        t.set_has_mouse_focus(true);
        let mut e = env();
        e.cursor_x = 20; // первая колонка заголовка (pos.y=20..37)
        e.cursor_y = 25;
        t.key_up(K_MOUSE1, &e);
        assert_eq!(t.get_sorting_column(), 0);
        assert!(t.is_ascend());
        t.key_up(K_MOUSE1, &e);
        assert_eq!(t.get_sorting_column(), 0);
        assert!(!t.is_ascend()); // SwapOrder
    }

    #[test]
    fn key_down_mouse_track_starts_sliding() {
        let mut t = table(20, 2);
        t.vid_init(&env());
        t.top_item = 5; // иначе ползунок у верха трека и ловить клик негде
        let mut sink = RecSink::new();
        t.draw(&mut env(), &mut sink); // выставит sbar_pos/size
        t.set_has_mouse_focus(true);
        let mut e = env();
        e.cursor_x = t.up_arrow_pos().x + 2;
        e.cursor_y = t.up_arrow_pos().y + t.arrow_size().h + 1; // сразу под верхней стрелкой
        t.key_down(K_MOUSE1, &e);
        assert!(t.is_scroll_bar_sliding());
        // KeyUp всегда сбрасывает sliding
        t.key_up(K_ENTER, &env());
        assert!(!t.is_scroll_bar_sliding());
    }

    #[test]
    fn draw_smoke_headers_and_rows() {
        let mut t = table(20, 3);
        t.vid_init(&env());
        let mut sink = RecSink::new();
        t.draw(&mut env(), &mut sink);
        let strs: Vec<String> = sink
            .ev
            .iter()
            .filter_map(|e| match e {
                Ev::Str(_, _, s, _, _) => Some(s.clone()),
                _ => None,
            })
            .collect();
        assert!(strs.contains(&"H0".to_string()));
        assert!(strs.contains(&"r0c0".to_string()));
        // num_rows=8 видимых строк * 3 колонки + 3 заголовка
        assert_eq!(strs.len(), 3 + 8 * 3);
        assert!(sink.ev.iter().any(|e| matches!(e, Ev::Push(_, _))));
        assert!(sink.ev.iter().any(|e| matches!(e, Ev::Pop)));
        // выбранная строка залита selColor PackRGB(80,56,24)
        let sel = pack_rgb(80, 56, 24);
        assert!(sink
            .ev
            .iter()
            .any(|e| matches!(e, Ev::Fill(_, _, c) if *c == sel)));
    }

    #[test]
    fn draw_image_cell_mode() {
        struct ImgModel;
        impl TableModel for ImgModel {
            fn update(&mut self) {}
            fn columns(&self) -> i32 {
                1
            }
            fn rows(&self) -> i32 {
                1
            }
            fn cell_text(&self, _l: i32, _c: i32) -> Option<&str> {
                Some("gfx/pic")
            }
            fn cell_type(&self, _l: i32, _c: i32) -> CellType {
                CellType::ImageAdditive
            }
            fn alignment_for_column(&self, _c: i32) -> u32 {
                QM_CENTER
            }
        }
        let mut t = MenuTable::with_model(ImgModel);
        t.set_frame(Point::new(0, 0), Size::new(110, 60), 20);
        t.setup_column(0, "H", 1.0, false);
        let e = env();
        t.vid_init(&e);
        let mut sink = RecSink::new();
        sink.pics.push(("gfx/pic".to_string(), Size::new(40, 10)));
        // char_h=20, pic h=10 => scale=2 => pic 80x20
        t.draw_line_row(Point::new(0, 0), 0, &mut sink, 0xFFFF_FFFF, false, 0);
        assert!(sink.ev.iter().any(|e| matches!(e,
            Ev::Img(_, s, rgba, ImageDrawMode::Additive, n)
            if *s == Size::new(80, 20) && *rgba == (255,255,255,255) && n == "gfx/pic")));
        // отсутствующая картинка => пропуск без паники
        let mut sink2 = RecSink::new();
        t.draw_line_row(Point::new(0, 0), 0, &mut sink2, 0, false, 0);
        assert!(!sink2.ev.iter().any(|e| matches!(e, Ev::Img(..))));
    }

    #[test]
    fn draw_header_sort_icon_shifts_text() {
        let mut t = table(3, 1);
        t.allow_sorting = true;
        t.vid_init(&env());
        t.set_sorting_column_default(0);
        let mut sink = RecSink::new();
        sink.pics.push((UI_ASCEND.to_string(), Size::new(10, 10)));
        let mut e = env();
        e.font_ascent = 5;
        let texts = vec![Some("H0")];
        t.draw_line_header(
            Point::new(10, 20),
            &texts,
            &mut sink,
            &e,
            0xFFFF_FFFF,
            true,
            0,
        );
        // иконка additive на (10, 20+5-10=15), текст сдвинут на picSize.w=10
        assert!(sink.ev.iter().any(|e| matches!(e,
            Ev::Img(p, _, _, ImageDrawMode::Additive, n) if *p == Point::new(10, 15) && n == UI_ASCEND)));
        assert!(sink.ev.iter().any(|e| matches!(e,
            Ev::Str(p, _, s, _, _) if *p == Point::new(20, 20) && s == "H0")));
    }

    #[test]
    fn set_model_calls_update() {
        struct UpdModel(RefCell<i32>);
        impl TableModel for UpdModel {
            fn update(&mut self) {
                *self.0.borrow_mut() += 1;
            }
            fn columns(&self) -> i32 {
                1
            }
            fn rows(&self) -> i32 {
                1
            }
            fn cell_text(&self, _l: i32, _c: i32) -> Option<&str> {
                Some("x")
            }
        }
        let mut t: MenuTable<UpdModel> = MenuTable::new();
        t.set_model(Some(UpdModel(RefCell::new(0))));
        assert_eq!(*t.model().unwrap().0.borrow(), 1);
    }
}
