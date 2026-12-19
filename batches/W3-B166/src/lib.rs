//! Порт `xash3d/mainui/controls/TabView.{h,cpp}` (48 + 110 строк, GPLv3+):
//! `CMenuTabView : public CMenuItemsHolder` — вкладки сверху (полоса табов
//! во всю ширину, высота `m_scChSize * 1.5`), сепаратор-линия под табами,
//! контент выбранного айтема под ножницами (`UI::Scissor`).
//!
//! Соответствие C++ -> Rust:
//! - Класс `CMenuTabView` -> [`CMenuTabView`] (alias [`MenuTabView`]).
//!   Поля базы `CMenuBaseItem`/`CMenuItemsHolder`, реально читаемые в
//!   `TabView.cpp` (`iFlags`, `font`, `eTextAlignment`, `m_scPos`,
//!   `m_scSize`, `m_scChSize`, `charSize`, `pos`, `size`, `m_pItems`,
//!   `m_iCursor`, `m_bWrapCursor`), лежат плоско в этой же структуре
//!   (dedup: канонические `CMenuBaseItem`/`CMenuItemsHolder` — соседние
//!   батчи, здесь только нужное подмножество).
//! - Айтемы `CMenuBaseItem*` -> `Box<dyn `[TabItem]`>` (владение вместо
//!   указателей; родительский бэкпоинтер `m_pParent` в Rust не хранится,
//!   см. SUMMARY.md NEEDS).
//! - `CalcPosition()` / `CalcSizes()` (`CMenuBaseItem`, BaseItem.cpp) и
//!   виртуальный хук `_VidInit()` (`CMenuItemsHolder`) — через трейт
//!   [`TabViewEngine`] (dedup на базу); `VidInitItems()` (ItemsHolder.cpp)
//!   реализован здесь как [`CMenuTabView::vid_init_items`] — тривиальный
//!   проход по айтемам.
//! - `UI_FillRect` / `UI_DrawString` / `UI_DrawRectangle` /
//!   `UI_CursorInRect` / `UI::Scissor::PushScissor|PopScissor` — методы
//!   [`TabViewEngine`].
//! - Глобалы `uiStatic.outlineWidth` (`UI_OUTLINE_WIDTH`) и extern-цвета
//!   `uiColorHelp` / `uiColorBlack` / `uiInputTextColor` /
//!   `uiInputBgColor` / `uiInputFgColor` / `uiPromptFocusColor`
//!   (мутабельные, перечитываются из colors.lst) — структура
//!   [`UiGlobals`], передаётся параметром (dedup).
//! - `SetCharSize(QM_BOLDFONT)` в ctor — [`CMenuTabView::set_char_size`]
//!   (та же логика, что `CMenuBaseItem::SetCharSize`, BaseItem.cpp:100-121;
//!   dedup на базу).
//!
//! Сохранённые квирки C++:
//! - `m_szTab.w = m_scSize.w / m_pItems.Count()` при нуле айтемов —
//!   деление на ноль (в C++ UB/SIGFPE, в Rust panic); не исправлено.
//! - Вся арифметика `* 1.5f` — float с усечением к `int` при присвоении,
//!   как в C++ (не `(m_scChSize * 3) / 2`).

#![allow(non_camel_case_types, non_snake_case, dead_code, clippy::too_many_arguments)]

// ---------------------------------------------------------------------------
// Dedup: минимальные типы, канонические версии — в соседних батчах.
// ---------------------------------------------------------------------------

/// dedup wave2D: `Point`/`Size` — канон `xtypes` (Primitive.h). Локальные
/// определения и `impl new` удалены (канон тождествен по полям/`new`;
/// derived `Eq`/`Hash` канона честные по обоим полям — баг `Primitive.h:171`
/// (`Size ==` только по `w`) не воспроизводится, как и в локальной копии).
/// Публичные имена сохранены re-export'ом.
pub use xtypes::{Point, Size};

/// C++: `typedef int HFont;` (font/FontRenderer.h:5) — dedup.
pub type HFont = i32;

/// C++: `enum ETextAlignment` (Primitive.h) — dedup. Хранится сырым
/// `u32`, как поле `eTextAlignment` в C++ (`unsigned int`); нужны только
/// значения, реально встречающиеся у TabView.
pub const QM_CENTER: u32 = 0;
/// `QM_TOPLEFT = QM_TOP | QM_LEFT = 1 | 4` — дефолт `CMenuBaseItem` ctor.
pub const QM_TOPLEFT: u32 = (1 << 0) | (1 << 2);

/// C++: `enum EFontSizes` (font/FontRenderer.h:32-46, без `CLIENT_DLL` и
/// без `MAINUI_RENDER_PICBUTTON_TEXT`) — dedup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum EFontSizes {
    /// `QM_DEFAULTFONT = 0` (medium).
    QM_DEFAULTFONT = 0,
    /// `QM_SMALLFONT = 1`.
    QM_SMALLFONT = 1,
    /// `QM_BIGFONT = 2`.
    QM_BIGFONT = 2,
    /// `QM_BOLDFONT = 3`.
    QM_BOLDFONT = 3,
}
impl EFontSizes {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// `UI_SMALL_CHAR_HEIGHT = 20` (FontRenderer.h:19) — dedup.
pub const UI_SMALL_CHAR_HEIGHT: i32 = 20;
/// `UI_MED_CHAR_HEIGHT = 26` (FontRenderer.h:22) — dedup.
pub const UI_MED_CHAR_HEIGHT: i32 = 26;
/// `UI_BIG_CHAR_HEIGHT = 40` без `CS16CLIENT` (FontRenderer.h:29) — dedup.
pub const UI_BIG_CHAR_HEIGHT: i32 = 40;

/// `QMF_DROPSHADOW = BIT(4)` (Primitive.h:56) — dedup.
pub const QMF_DROPSHADOW: u32 = 1 << 4;
/// `QMF_HASMOUSEFOCUS = BIT(6)` — dedup; нужен `AddItem` базы.
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;
/// `QMF_HIDDENBYPARENT = BIT(30)` — dedup; нужен `AddItem` базы.
pub const QMF_HIDDENBYPARENT: u32 = 1 << 30;

/// `ETF_SHADOW = BIT(1)` (BaseMenu.h:179) — dedup.
pub const ETF_SHADOW: u32 = 1 << 1;

/// Дефолтные значения extern-цветов (BaseMenu.cpp:68-77) — dedup.
/// Реальные значения мутабельны и перечитываются из colors.lst;
/// рабочие копии живут в [`UiGlobals`].
pub const UI_COLOR_HELP: u32 = 0xFF7F_7F7F;
/// `uiColorBlack = 0x80000000`.
pub const UI_COLOR_BLACK: u32 = 0x8000_0000;
/// `uiInputTextColor = 0xFFF0B418`.
pub const UI_INPUT_TEXT_COLOR: u32 = 0xFFF0_B418;
/// `uiInputBgColor = 0x80383838`.
pub const UI_INPUT_BG_COLOR: u32 = 0x8038_3838;
/// `uiInputFgColor = 0xFF555555`.
pub const UI_INPUT_FG_COLOR: u32 = 0xFF55_5555;
/// `uiPromptFocusColor = 0xFFFFFF00`.
pub const UI_PROMPT_FOCUS_COLOR: u32 = 0xFFFF_FF00;
/// `uiStatic.outlineWidth = 4` при инициализации (BaseMenu.cpp:1099) — dedup.
pub const UI_OUTLINE_WIDTH_DEFAULT: i32 = 4;

/// Глобалы меню, которые читает `TabView.cpp` (dedup на `uiStatic_t` из
/// BaseMenu.h и extern-цвета из BaseMenu.cpp).
#[derive(Clone, Debug)]
pub struct UiGlobals {
    /// `uiStatic.outlineWidth` = `UI_OUTLINE_WIDTH`.
    pub outline_width: i32,
    /// `uiColorHelp`.
    pub color_help: u32,
    /// `uiColorBlack`.
    pub color_black: u32,
    /// `uiInputTextColor`.
    pub input_text_color: u32,
    /// `uiInputBgColor`.
    pub input_bg_color: u32,
    /// `uiInputFgColor`.
    pub input_fg_color: u32,
    /// `uiPromptFocusColor`.
    pub prompt_focus_color: u32,
}
impl Default for UiGlobals {
    fn default() -> Self {
        Self {
            outline_width: UI_OUTLINE_WIDTH_DEFAULT,
            color_help: UI_COLOR_HELP,
            color_black: UI_COLOR_BLACK,
            input_text_color: UI_INPUT_TEXT_COLOR,
            input_bg_color: UI_INPUT_BG_COLOR,
            input_fg_color: UI_INPUT_FG_COLOR,
            prompt_focus_color: UI_PROMPT_FOCUS_COLOR,
        }
    }
}

// ---------------------------------------------------------------------------
// Айтем вкладки (CMenuBaseItem глазами TabView.cpp) — dedup на базу.
// ---------------------------------------------------------------------------

/// Подмножество `CMenuBaseItem`, нужное `CMenuTabView`: имя (TabView
/// пишет в `szName` через `SetTabName`), флаги (база чистит два бита в
/// `AddItem`), `Init`/`VidInit`/`Draw` (проходы базы).
pub trait TabItem {
    /// `CMenuBaseItem::szName`.
    fn sz_name(&self) -> &str;
    /// Запись в `szName` (`SetTabName`).
    fn set_sz_name(&mut self, name: &str);
    /// `CMenuBaseItem::iFlags` (мутабельно) — для `AddItem` базы.
    fn flags_mut(&mut self) -> &mut u32;
    /// `CMenuBaseItem::Init()` — база зовёт из `AddItem`. Дефолт пустой,
    /// как в BaseItem.cpp:55-58.
    fn init(&mut self) {}
    /// `CMenuBaseItem::VidInit()` — зовёт `VidInitItems`. Дефолт пустой.
    fn vid_init(&mut self, _engine: &mut dyn TabViewEngine) {}
    /// `CMenuBaseItem::Draw()` — зовётся из `CMenuTabView::Draw` под ножницами.
    fn draw(&mut self, engine: &mut dyn TabViewEngine);
}

/// Движок + база глазами `TabView.cpp` (dedup: реализация —
/// `UI_FillRect` / `UI_DrawString` / `UI_DrawRectangle` /
/// `UI_CursorInRect` из BaseMenu.cpp, `UI::Scissor` из controls/Scissor,
/// `CMenuBaseItem::CalcPosition|CalcSizes`, хук `_VidInit`).
pub trait TabViewEngine {
    /// `UI_FillRect(Point, Size, color)`.
    fn fill_rect(&mut self, pos: Point, size: Size, color: u32);
    /// `UI_FillRect(x, y, w, h, color)` (int-перегрузка).
    fn fill_rect_xy(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32);
    /// `UI_DrawString(font, pos, size, text, color, char_h, justify, flags)`.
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
    /// `UI_DrawRectangle(pos, size, color)`.
    fn draw_rectangle(&mut self, pos: Point, size: Size, color: u32);
    /// `UI_CursorInRect(pos, size)`.
    fn cursor_in_rect(&mut self, pos: Point, size: Size) -> bool;
    /// `UI::Scissor::PushScissor(pos, size)`.
    fn push_scissor(&mut self, pos: Point, size: Size);
    /// `UI::Scissor::PopScissor()`.
    fn pop_scissor(&mut self);
    /// `CMenuBaseItem::CalcPosition()` (BaseItem.cpp:154-186) — dedup:
    /// нужен родитель, скейлы `uiStatic` и `ScreenWidth/Height`.
    fn calc_position(&mut self, view: &mut CMenuTabView);
    /// `CMenuBaseItem::CalcSizes()` (BaseItem.cpp:188-219) — dedup.
    fn calc_sizes(&mut self, view: &mut CMenuTabView);
    /// `CMenuItemsHolder::_VidInit()` — виртуальный хук, дефолт пустой
    /// (ItemsHolder.h:83). Дефолт трейта соответствует C++.
    fn _vid_init(&mut self, _view: &mut CMenuTabView) {}
}

// ---------------------------------------------------------------------------
// CMenuTabView
// ---------------------------------------------------------------------------

/// Порт `class CMenuTabView : public CMenuItemsHolder` (TabView.h:20-46).
pub struct CMenuTabView {
    // --- поля CMenuBaseItem, читаемые/пишемые в TabView.cpp (dedup) ---
    /// `CMenuBaseItem::iFlags`.
    pub i_flags: u32,
    /// `CMenuBaseItem::pos` (сырая, нешарпированная позиция).
    pub pos: Point,
    /// `CMenuBaseItem::size` (сырой размер).
    pub size: Size,
    /// `CMenuBaseItem::charSize`.
    pub char_size: i32,
    /// `CMenuBaseItem::eTextAlignment` (сырой `unsigned int`).
    pub e_text_alignment: u32,
    /// `CMenuBaseItem::font`.
    pub font: HFont,
    /// `CMenuBaseItem::m_scPos` (render-позиция).
    pub sc_pos: Point,
    /// `CMenuBaseItem::m_scSize` (render-размер).
    pub sc_size: Size,
    /// `CMenuBaseItem::m_scChSize`.
    pub sc_ch_size: i32,

    // --- поля CMenuItemsHolder, используемые TabView.cpp (dedup) ---
    /// `CMenuItemsHolder::m_iCursor`.
    pub m_i_cursor: i32,
    /// `CMenuItemsHolder::m_iCursorPrev`.
    pub m_i_cursor_prev: i32,
    /// `CMenuItemsHolder::m_bInit`.
    pub m_b_init: bool,
    /// `CMenuItemsHolder::m_bWrapCursor`.
    pub m_b_wrap_cursor: bool,
    /// `CMenuItemsHolder::m_pItems` (владение вместо указателей).
    items: Vec<Box<dyn TabItem>>,

    // --- собственное поле TabView.h:45 ---
    /// `Size m_szTab;` — размер одного таба, считается в `VidInit`.
    sz_tab: Size,
}

/// Короткий alias в стиле соседних батчей.
pub type MenuTabView = CMenuTabView;

impl Default for CMenuTabView {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuTabView {
    /// C++: `CMenuTabView() : BaseClass() { m_bWrapCursor = true;`
    /// `SetCharSize( QM_BOLDFONT ); eTextAlignment = QM_CENTER; }`
    /// (TabView.cpp:18-23). Порядок базы: ctor `CMenuItemsHolder`
    /// (`m_iCursor=0`, `m_iCursorPrev=0`, `m_bInit=false`,
    /// `m_bWrapCursor=true` — ItemsHolder.cpp:23-29) и ctor
    /// `CMenuBaseItem` (`iFlags=0`, `pos=(0,0)`, `size=(0,0)`,
    /// `eTextAlignment=QM_TOPLEFT` (перезаписан ниже),
    /// `SetCharSize(QM_DEFAULTFONT)`, перезаписан ниже) — BaseItem.cpp:23-45.
    pub fn new() -> Self {
        let mut view = Self {
            i_flags: 0,
            pos: Point::default(),
            size: Size::default(),
            char_size: 0,
            e_text_alignment: QM_TOPLEFT,
            font: 0,
            sc_pos: Point::default(),
            sc_size: Size::default(),
            sc_ch_size: 0,
            m_i_cursor: 0,
            m_i_cursor_prev: 0,
            m_b_init: false,
            m_b_wrap_cursor: true,
            items: Vec::new(),
            sz_tab: Size::default(),
        };
        view.m_b_wrap_cursor = true;
        view.set_char_size(EFontSizes::QM_BOLDFONT);
        view.e_text_alignment = QM_CENTER;
        view
    }

    /// C++ `CMenuBaseItem::SetCharSize(fs)` (BaseItem.cpp:100-121):
    /// `font = fs + 1`; `charSize` по размеру шрифта. Dedup на базу,
    /// перенесено дословно, т.к. ctor TabView его зовёт.
    pub fn set_char_size(&mut self, fs: EFontSizes) {
        self.font = fs.as_i32() + 1; // handles guaranteed to match font sizes
        self.char_size = match fs {
            EFontSizes::QM_DEFAULTFONT | EFontSizes::QM_BOLDFONT => UI_MED_CHAR_HEIGHT,
            EFontSizes::QM_SMALLFONT => UI_SMALL_CHAR_HEIGHT,
            EFontSizes::QM_BIGFONT => UI_BIG_CHAR_HEIGHT,
        };
    }

    /// C++ `Point CMenuTabView::GetPositionOffset() const` (TabView.cpp:25-31):
    /// `m_scPos` со сдвигом вниз на `m_scChSize * 1.5f`
    /// (float, усечение к `int` при `+=` в `ret.y`).
    ///
    /// Перекрывает `CMenuItemsHolder::GetPositionOffset` (возвращал
    /// просто `m_scPos`): родительские айтемы встают ниже полосы табов.
    pub fn get_position_offset(&self) -> Point {
        let mut ret = self.sc_pos;
        ret.y = (ret.y as f32 + self.sc_ch_size as f32 * 1.5) as i32;
        ret
    }

    /// То же, что [`get_position_offset`](Self::get_position_offset),
    /// под именем оригинала.
    pub fn GetPositionOffset(&self) -> Point {
        self.get_position_offset()
    }

    /// C++ `void CMenuTabView::VidInit()` (TabView.cpp:33-43).
    ///
    /// Порядок базы здесь НЕ как в `CMenuItemsHolder::VidInit`:
    /// `CalcPosition(); CalcSizes(); _VidInit(); VidInitItems();` —
    /// и только потом размер таба. `CalcPosition`/`CalcSizes`/`_VidInit`
    /// — через [`TabViewEngine`] (dedup).
    ///
    /// Квирк: `m_scSize.w / m_pItems.Count()` при пустом списке —
    /// деление на ноль (C++ UB, Rust panic); сохранено как есть.
    pub fn vid_init(&mut self, engine: &mut dyn TabViewEngine) {
        engine.calc_position(self);
        engine.calc_sizes(self);
        engine._vid_init(self);
        self.vid_init_items(engine);

        self.sz_tab.w = self.sc_size.w / self.item_count() as i32;
        self.sz_tab.h = (self.sc_ch_size as f32 * 1.5) as i32;
    }

    /// То же, что [`vid_init`](Self::vid_init), под именем оригинала.
    pub fn VidInit(&mut self, engine: &mut dyn TabViewEngine) {
        self.vid_init(engine)
    }

    /// C++ `CMenuItemsHolder::VidInitItems()` (ItemsHolder.cpp:291-295):
    /// `VidInit()` каждого айтема по порядку. Dedup, перенесено дословно.
    pub fn vid_init_items(&mut self, engine: &mut dyn TabViewEngine) {
        for item in self.items.iter_mut() {
            item.vid_init(engine);
        }
    }

    /// Размер одного таба (`m_szTab`, TabView.h:45) после `vid_init`.
    pub fn tab_size(&self) -> Size {
        self.sz_tab
    }

    /// C++ `void CMenuTabView::DrawTab(...)` (TabView.cpp:45-74), private.
    ///
    /// Цвета: по умолчанию текст `uiInputTextColor`, заливка `uiColorBlack`;
    /// выбранный и НЕ подсвеченный курсором — `uiInputBgColor`/`uiInputFgColor`;
    /// подсвеченный (в т.ч. выбранный) — текст `uiPromptFocusColor`,
    /// заливка остаётся чёрной. Тень текста — по `QMF_DROPSHADOW`.
    /// Справа от таба (кроме последнего) — вертикальный сепаратор
    /// `UI_OUTLINE_WIDTH` на всю высоту таба плюс по outline сверху/снизу.
    fn draw_tab(
        &self,
        engine: &mut dyn TabViewEngine,
        ui: &UiGlobals,
        pt: Point,
        name: &str,
        is_end: bool,
        is_selected: bool,
        is_highlighted: bool,
    ) {
        let mut text_color = ui.input_text_color;
        let mut fill_color = ui.color_black;
        let textflags: u32 = if self.i_flags & QMF_DROPSHADOW != 0 {
            ETF_SHADOW
        } else {
            0
        };

        if is_selected && !is_highlighted {
            fill_color = ui.input_bg_color;
            text_color = ui.input_fg_color;
        } else if is_highlighted {
            text_color = ui.prompt_focus_color;
        }

        engine.fill_rect(pt, self.sz_tab, fill_color);
        engine.draw_string(
            self.font,
            pt,
            self.sz_tab,
            name,
            text_color,
            self.sc_ch_size,
            self.e_text_alignment,
            textflags,
        );

        if !is_end {
            let x = pt.x + self.sz_tab.w;
            let y = pt.y - ui.outline_width;
            let w = ui.outline_width;
            let h = self.sz_tab.h + ui.outline_width + ui.outline_width;

            // draw right
            engine.fill_rect_xy(x, y, w, h, ui.color_help);
        }
    }

    /// C++ `void CMenuTabView::Draw()` (TabView.cpp:76-110).
    ///
    /// Рамка (`UI_DrawRectangle`), полоса табов слева направо, линия
    /// `UI_OUTLINE_WIDTH` под табами во всю ширину, чёрная заливка
    /// контента, затем контент айтема под курсором — под ножницами
    /// (`PushScissor`/`PopScissor` всегда парой, даже если контент
    /// пуст по высоте). Курсор вне диапазона — контент не рисуется.
    pub fn draw(&mut self, engine: &mut dyn TabViewEngine, ui: &UiGlobals) {
        // draw frame first
        engine.draw_rectangle(self.sc_pos, self.sc_size, ui.color_help);

        // draw tabs
        let count = self.item_count();
        let mut tab_offset = self.sc_pos;
        for i in 0..count {
            let is_end = i + 1 == count;
            let is_highlighted = engine.cursor_in_rect(tab_offset, self.sz_tab);
            let is_selected = i as i32 == self.m_i_cursor;

            // szName айтема; клон короткой строки ради borrow-разделения
            // с неизменяемым доступом в draw_tab (там self — &self TabView).
            let name = self.items[i as usize].sz_name().to_owned();
            self.draw_tab(
                engine,
                ui,
                tab_offset,
                &name,
                is_end,
                is_selected,
                is_highlighted,
            );
            tab_offset.x += self.sz_tab.w;
        }

        let content_offset = Point::new(
            self.sc_pos.x,
            (self.sc_pos.y as f32 + self.sc_ch_size as f32 * 1.5) as i32,
        );
        let content_size = Size::new(
            self.sc_size.w,
            (self.sc_size.h as f32 - self.sc_ch_size as f32 * 1.5) as i32,
        );

        // draw line after tab
        engine.fill_rect_xy(
            content_offset.x,
            content_offset.y,
            self.sc_size.w,
            ui.outline_width,
            ui.color_help,
        );

        // fill background
        engine.fill_rect(content_offset, content_size, ui.color_black);

        // draw contents
        if self.m_i_cursor >= 0 && (self.m_i_cursor as usize) < self.items.len() {
            let idx = self.m_i_cursor as usize;
            engine.push_scissor(content_offset, content_size);
            self.items[idx].draw(engine);
            engine.pop_scissor();
        }
    }

    /// То же, что [`draw`](Self::draw), под именем оригинала.
    pub fn Draw(&mut self, engine: &mut dyn TabViewEngine, ui: &UiGlobals) {
        self.draw(engine, ui)
    }

    /// C++ inline `SetTabName(idx, name)` (TabView.h:30-34):
    /// `if (m_pItems.IsValidIndex(idx)) m_pItems[idx]->szName = name;`
    /// Невалидный индекс — тихий no-op.
    pub fn set_tab_name(&mut self, idx: i32, name: &str) {
        if idx >= 0 && (idx as usize) < self.items.len() {
            self.items[idx as usize].set_sz_name(name);
        }
    }

    /// То же, что [`set_tab_name`](Self::set_tab_name), под именем оригинала.
    pub fn SetTabName(&mut self, idx: i32, name: &str) {
        self.set_tab_name(idx, name)
    }

    /// C++ inline `AddTabItem(item, name)` (TabView.h:36-40):
    /// `AddItem(item); SetTabName(m_pItems.Count() - 1, name);`
    pub fn add_tab_item(&mut self, item: Box<dyn TabItem>, name: &str) {
        self.add_item(item);
        let last = self.item_count() as i32 - 1;
        self.set_tab_name(last, name);
    }

    /// То же, что [`add_tab_item`](Self::add_tab_item), под именем оригинала.
    pub fn AddTabItem(&mut self, item: Box<dyn TabItem>, name: &str) {
        self.add_tab_item(item, name)
    }

    /// C++ `CMenuItemsHolder::AddItem(CMenuBaseItem&)` (ItemsHolder.cpp:508-515):
    /// `AddToTail`, очистить `QMF_HASMOUSEFOCUS|QMF_HIDDENBYPARENT`, `Init()`.
    /// Бэкпоинтер `m_pParent = this` в Rust не хранится (владение Box) —
    /// см. SUMMARY.md NEEDS. Dedup на базу.
    pub fn add_item(&mut self, mut item: Box<dyn TabItem>) {
        *item.flags_mut() &= !(QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT);
        self.items.push(item);
        // Init() у уже положенного айтема — как в C++ (указатель тот же).
        if let Some(last) = self.items.last_mut() {
            last.init();
        }
    }

    /// То же, что [`add_item`](Self::add_item), под именем оригинала.
    pub fn AddItem(&mut self, item: Box<dyn TabItem>) {
        self.add_item(item)
    }

    // --- доступ к списку/курсору (ItemsHolder.h inline, dedup) ---

    /// C++ `int ItemCount() const { return m_pItems.Count(); }`.
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    /// C++ `int GetCursor() const { return m_iCursor; }`.
    pub fn get_cursor(&self) -> i32 {
        self.m_i_cursor
    }

    /// C++ `int GetCursorPrev() const { return m_iCursorPrev; }`.
    pub fn get_cursor_prev(&self) -> i32 {
        self.m_i_cursor_prev
    }

    /// C++ `bool WasInit() const { return m_bInit; }`.
    pub fn was_init(&self) -> bool {
        self.m_b_init
    }

    /// C++ `CMenuBaseItem *GetItemByIndex(int idx)` (ItemsHolder.h:60-65):
    /// NULL при невалидном индексе -> `None`.
    pub fn get_item_by_index(&self, idx: i32) -> Option<&dyn TabItem> {
        if idx >= 0 && (idx as usize) < self.items.len() {
            Some(self.items[idx as usize].as_ref())
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- mock движка: лог вызовов + настраиваемый курсор ---

    #[derive(Default)]
    struct Mock {
        log: Vec<String>,
        /// cursor_in_rect истинна для таба с этим x.
        cursor_x: Option<i32>,
    }

    impl Mock {
        fn new(cursor_x: Option<i32>) -> Self {
            Self {
                log: Vec::new(),
                cursor_x,
            }
        }
    }

    impl TabViewEngine for Mock {
        fn fill_rect(&mut self, pos: Point, size: Size, color: u32) {
            self.log.push(format!(
                "fill:{}:{}:{}:{}:{color:#010x}",
                pos.x, pos.y, size.w, size.h
            ));
        }
        fn fill_rect_xy(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
            self.log
                .push(format!("fillxy:{x}:{y}:{w}:{h}:{color:#010x}"));
        }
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
        ) {
            self.log.push(format!(
                "str:{font}:{}:{}:{}:{}:{text}:{color:#010x}:{char_h}:{alignment}:{flags}",
                pos.x, pos.y, size.w, size.h
            ));
        }
        fn draw_rectangle(&mut self, pos: Point, size: Size, color: u32) {
            self.log.push(format!(
                "rect:{}:{}:{}:{}:{color:#010x}",
                pos.x, pos.y, size.w, size.h
            ));
        }
        fn cursor_in_rect(&mut self, pos: Point, _size: Size) -> bool {
            self.cursor_x == Some(pos.x)
        }
        fn push_scissor(&mut self, pos: Point, size: Size) {
            self.log
                .push(format!("push:{}:{}:{}:{}", pos.x, pos.y, size.w, size.h));
        }
        fn pop_scissor(&mut self) {
            self.log.push("pop".to_string());
        }
        fn calc_position(&mut self, view: &mut CMenuTabView) {
            self.log.push("calc_position".to_string());
            view.sc_pos = view.pos;
        }
        fn calc_sizes(&mut self, view: &mut CMenuTabView) {
            self.log.push("calc_sizes".to_string());
            view.sc_size = view.size;
            view.sc_ch_size = view.char_size;
        }
        fn _vid_init(&mut self, _view: &mut CMenuTabView) {
            self.log.push("_vid_init".to_string());
        }
    }

    // --- mock айтема ---

    struct TestItem {
        name: String,
        flags: u32,
        inited: bool,
        vid_inited: bool,
    }

    impl TestItem {
        fn new(name: &str) -> Self {
            Self {
                name: name.to_string(),
                flags: 0,
                inited: false,
                vid_inited: false,
            }
        }
        fn with_flags(name: &str, flags: u32) -> Self {
            Self {
                flags,
                ..Self::new(name)
            }
        }
    }

    impl TabItem for TestItem {
        fn sz_name(&self) -> &str {
            &self.name
        }
        fn set_sz_name(&mut self, name: &str) {
            self.name = name.to_string();
        }
        fn flags_mut(&mut self) -> &mut u32 {
            &mut self.flags
        }
        fn init(&mut self) {
            self.inited = true;
        }
        fn vid_init(&mut self, engine: &mut dyn TabViewEngine) {
            self.vid_inited = true;
            engine.fill_rect(Point::new(-1, -1), Size::new(0, 0), 0xAA);
        }
        fn draw(&mut self, engine: &mut dyn TabViewEngine) {
            engine.draw_string(0, Point::new(0, 0), Size::new(0, 0), &self.name, 0xDEAD, 0, 0, 0);
        }
    }

    fn ui() -> UiGlobals {
        UiGlobals::default()
    }

    /// TabView: pos(10,20), size(300,200), 3 таба с именами a/b/c.
    fn three_tabs() -> CMenuTabView {
        let mut v = CMenuTabView::new();
        v.pos = Point::new(10, 20);
        v.size = Size::new(300, 200);
        v.add_tab_item(Box::new(TestItem::new("orig1")), "Tab1");
        v.add_tab_item(Box::new(TestItem::new("orig2")), "Tab2");
        v.add_tab_item(Box::new(TestItem::new("orig3")), "Tab3");
        let mut m = Mock::default();
        v.vid_init(&mut m);
        v
    }

    #[test]
    fn ctor_defaults_match_cpp() {
        // TabView.cpp:18-23 + BaseItem/ItemsHolder ctors
        let v = CMenuTabView::new();
        assert!(v.m_b_wrap_cursor);
        assert_eq!(v.e_text_alignment, QM_CENTER);
        assert_eq!(v.font, 4); // QM_BOLDFONT(3) + 1 (SetCharSize)
        assert_eq!(v.char_size, UI_MED_CHAR_HEIGHT); // 26
        assert_eq!(v.i_flags, 0);
        assert_eq!(v.pos, Point::default());
        assert_eq!(v.size, Size::default());
        assert_eq!(v.m_i_cursor, 0);
        assert_eq!(v.m_i_cursor_prev, 0);
        assert!(!v.m_b_init);
        assert_eq!(v.item_count(), 0);
        assert_eq!(v.tab_size(), Size::default());
    }

    #[test]
    fn set_char_size_matches_baseitem() {
        let mut v = CMenuTabView::new();
        v.set_char_size(EFontSizes::QM_SMALLFONT);
        assert_eq!((v.font, v.char_size), (2, UI_SMALL_CHAR_HEIGHT));
        v.set_char_size(EFontSizes::QM_BIGFONT);
        assert_eq!((v.font, v.char_size), (3, UI_BIG_CHAR_HEIGHT));
        v.set_char_size(EFontSizes::QM_DEFAULTFONT);
        assert_eq!((v.font, v.char_size), (1, UI_MED_CHAR_HEIGHT));
    }

    #[test]
    fn position_offset_shifts_by_1_5_char_height() {
        let mut v = CMenuTabView::new();
        v.sc_pos = Point::new(10, 20);
        v.sc_ch_size = 26;
        assert_eq!(v.get_position_offset(), Point::new(10, 59)); // 20 + 39
        // нечётный размер: 25 * 1.5 = 37.5 -> float-сложение с усечением
        v.sc_ch_size = 25;
        assert_eq!(v.get_position_offset(), Point::new(10, 57));
    }

    #[test]
    fn vid_init_order_and_tab_size() {
        let mut v = CMenuTabView::new();
        v.pos = Point::new(10, 20);
        v.size = Size::new(300, 200);
        v.add_tab_item(Box::new(TestItem::new("")), "A");
        v.add_tab_item(Box::new(TestItem::new("")), "B");
        v.add_tab_item(Box::new(TestItem::new("")), "C");
        let mut m = Mock::default();
        v.vid_init(&mut m);

        // TabView::VidInit порядок: CalcPosition, CalcSizes, _VidInit, VidInitItems
        assert_eq!(m.log[0], "calc_position");
        assert_eq!(m.log[1], "calc_sizes");
        assert_eq!(m.log[2], "_vid_init");
        // VidInitItems — по одному VidInit на айтем (mock-пометка fill -1:-1)
        let item_vid = m
            .log
            .iter()
            .filter(|s| s.starts_with("fill:-1:-1"))
            .count();
        assert_eq!(item_vid, 3);
        // m_szTab: w = 300/3 = 100, h = (int)(26 * 1.5f) = 39
        assert_eq!(v.tab_size(), Size::new(100, 39));
        assert_eq!(v.sc_ch_size, 26);
    }

    #[test]
    #[should_panic]
    fn vid_init_zero_items_divides_by_zero_like_cpp() {
        // Квирк TabView.cpp:41: m_scSize.w / m_pItems.Count() при Count()==0.
        let mut v = CMenuTabView::new();
        v.size = Size::new(300, 200);
        let mut m = Mock::default();
        v.vid_init(&mut m);
    }

    #[test]
    fn set_tab_name_valid_and_invalid() {
        let mut v = CMenuTabView::new();
        v.add_item(Box::new(TestItem::new("one")));
        v.add_item(Box::new(TestItem::new("two")));
        v.set_tab_name(1, "Second");
        assert_eq!(v.get_item_by_index(1).unwrap().sz_name(), "Second");
        // вне диапазона — no-op, без паники (IsValidIndex в C++)
        v.set_tab_name(2, "X");
        v.set_tab_name(-1, "X");
        assert_eq!(v.get_item_by_index(0).unwrap().sz_name(), "one");
        assert!(v.get_item_by_index(2).is_none());
        assert!(v.get_item_by_index(-1).is_none());
    }

    #[test]
    fn add_tab_item_names_last_and_add_item_clears_flags_and_inits() {
        let mut v = CMenuTabView::new();
        let flags = QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT | 0x8;
        v.add_tab_item(Box::new(TestItem::with_flags("raw", flags)), "Named");
        assert_eq!(v.item_count(), 1);
        assert_eq!(v.get_item_by_index(0).unwrap().sz_name(), "Named");
        // AddItem базы: сняты HASMOUSEFOCUS|HIDDENBYPARENT, прочие биты целы
        let flags_after = *v.items.iter_mut().next().unwrap().flags_mut();
        assert_eq!(flags_after, 0x8);
    }

    #[test]
    fn draw_tab_colors_selected_highlighted_plain() {
        // Табы x=10,110,210 (w=100); курсор-мышь на x=110 (второй таб).
        let mut v = three_tabs();
        v.m_i_cursor = 0;
        let mut m = Mock::new(Some(110));
        v.draw(&mut m, &ui());

        // рамка первой
        assert_eq!(m.log.first().unwrap(), "rect:10:20:300:200:0xff7f7f7f");
        // таб0: selected && !highlighted -> fill uiInputBgColor, text uiInputFgColor
        assert!(m.log.iter().any(|s| s == "fill:10:20:100:39:0x80383838"), "{:?}", m.log);
        assert!(m.log.iter().any(|s| s == "str:4:10:20:100:39:Tab1:0xff555555:26:0:0"), "{:?}", m.log);
        // таб1: highlighted (не selected) -> fill чёрный, text uiPromptFocusColor
        assert!(m.log.iter().any(|s| s == "fill:110:20:100:39:0x80000000"), "{:?}", m.log);
        assert!(m.log.iter().any(|s| s == "str:4:110:20:100:39:Tab2:0xffffff00:26:0:0"), "{:?}", m.log);
        // таб2: обычный -> fill чёрный, text uiInputTextColor
        assert!(m.log.iter().any(|s| s == "fill:210:20:100:39:0x80000000"), "{:?}", m.log);
        assert!(m.log.iter().any(|s| s == "str:4:210:20:100:39:Tab3:0xfff0b418:26:0:0"), "{:?}", m.log);
    }

    #[test]
    fn draw_selected_and_highlighted_keeps_black_fill() {
        // selected && highlighted: else-if ветка -> только текст prompt-focus,
        // заливка остаётся uiColorBlack (TabView.cpp:51-59)
        let mut v = three_tabs();
        v.m_i_cursor = 1;
        let mut m = Mock::new(Some(110));
        v.draw(&mut m, &ui());
        assert!(m.log.iter().any(|s| s == "fill:110:20:100:39:0x80000000"), "{:?}", m.log);
        assert!(m.log.iter().any(|s| s == "str:4:110:20:100:39:Tab2:0xffffff00:26:0:0"), "{:?}", m.log);
        assert!(!m.log.iter().any(|s| s.contains("0x80383838")));
    }

    #[test]
    fn draw_separators_between_tabs_not_after_last_and_dropshadow() {
        let mut v = three_tabs();
        v.i_flags = QMF_DROPSHADOW;
        let mut m = Mock::new(None);
        v.draw(&mut m, &ui());
        // сепаратор справа от таба: x=pt.x+100, y=pt.y-4, w=4, h=39+4+4=47
        assert!(m.log.iter().any(|s| s == "fillxy:110:16:4:47:0xff7f7f7f"), "{:?}", m.log);
        assert!(m.log.iter().any(|s| s == "fillxy:210:16:4:47:0xff7f7f7f"), "{:?}", m.log);
        // после последнего таба (x=210+100=310) сепаратора нет
        assert!(!m.log.iter().any(|s| s.starts_with("fillxy:310:")), "{:?}", m.log);
        // ETF_SHADOW у всех текстов при QMF_DROPSHADOW
        assert!(m.log.iter().any(|s| s == "str:4:10:20:100:39:Tab1:0xff555555:26:0:2"), "{:?}", m.log);
    }

    #[test]
    fn draw_content_line_fill_scissor_and_selected_item_only() {
        let mut v = three_tabs();
        v.m_i_cursor = 1;
        let mut m = Mock::new(None);
        v.draw(&mut m, &ui());

        // contentOffset = (10, 20 + (int)(26*1.5)) = (10,59)
        // contentSize  = (300, 200 - 39) = (300,161)
        // линия под табами: fillxy(10,59,300,outline=4,help) — ДО заливки фона
        let line = m.log.iter().position(|s| s == "fillxy:10:59:300:4:0xff7f7f7f").unwrap();
        let bg = m.log.iter().position(|s| s == "fill:10:59:300:161:0x80000000").unwrap();
        assert!(line < bg, "линия перед заливкой фона: {:?}", m.log);
        // scissor push/pop вокруг Draw выбранного айтема (Tab2)
        let push = m.log.iter().position(|s| s == "push:10:59:300:161").unwrap();
        let item = m.log.iter().position(|s| s.contains(":Tab2:0x0000dead")).unwrap();
        let pop = m.log.iter().position(|s| s == "pop").unwrap();
        assert!(push < item && item < pop, "{:?}", m.log);
        // остальные айтемы не рисуются
        assert!(!m.log.iter().any(|s| s.contains(":Tab1:0x0000dead")));
        assert!(!m.log.iter().any(|s| s.contains(":Tab3:0x0000dead")));
        assert_eq!(m.log.iter().filter(|s| s.contains("0x0000dead")).count(), 1);
        // pop — последняя запись Draw
        assert_eq!(m.log.last().unwrap(), "pop");
    }

    #[test]
    fn draw_cursor_out_of_range_skips_content_but_draws_chrome() {
        let mut v = three_tabs();
        v.m_i_cursor = 5;
        let mut m = Mock::new(None);
        v.draw(&mut m, &ui());
        assert!(m.log.iter().any(|s| s.starts_with("rect:")));
        assert!(m.log.iter().any(|s| s == "fill:10:59:300:161:0x80000000"));
        assert!(!m.log.iter().any(|s| s.starts_with("push:")));
        assert_eq!(m.log.iter().filter(|s| s.contains("0x0000dead")).count(), 0);

        let mut v = three_tabs();
        v.m_i_cursor = -1;
        let mut m = Mock::new(None);
        v.draw(&mut m, &ui());
        assert!(!m.log.iter().any(|s| s.starts_with("push:")));
    }

    #[test]
    fn draw_content_offsets_truncate_float() {
        // нечётный m_scChSize: 25*1.5f = 37.5 -> (int)37
        let mut v = CMenuTabView::new();
        v.pos = Point::new(0, 20);
        v.size = Size::new(100, 100);
        v.add_tab_item(Box::new(TestItem::new("")), "Only");
        let mut m = Mock::default();
        // подменяем char_size до vid_init вручную через mock calc_sizes:
        // mock берёт char_size поля, выставим 25 после SetCharSize
        v.char_size = 25;
        v.vid_init(&mut m);
        assert_eq!(v.tab_size(), Size::new(100, 37)); // (int)(25*1.5f)
        let mut m2 = Mock::new(None);
        v.draw(&mut m2, &ui());
        // contentOffset.y = (int)(20 + 37.5f) = 57
        // contentSize.h = (int)(100 - 37.5f) = (int)62.5 = 62 (float целиком, не 100-37)
        assert!(m2.log.iter().any(|s| s == "fillxy:0:57:100:4:0xff7f7f7f"), "{:?}", m2.log);
        assert!(m2.log.iter().any(|s| s == "fill:0:57:100:62:0x80000000"), "{:?}", m2.log);
        assert!(m2.log.iter().any(|s| s == "push:0:57:100:62"), "{:?}", m2.log);
    }

    #[test]
    fn ui_globals_defaults_match_base_menu_cpp() {
        let g = UiGlobals::default();
        assert_eq!(g.outline_width, 4);
        assert_eq!(g.color_help, 0xFF7F7F7F);
        assert_eq!(g.color_black, 0x80000000);
        assert_eq!(g.input_text_color, 0xFFF0B418);
        assert_eq!(g.input_bg_color, 0x80383838);
        assert_eq!(g.input_fg_color, 0xFF555555);
        assert_eq!(g.prompt_focus_color, 0xFFFFFF00);
    }
}
