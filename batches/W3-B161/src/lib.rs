//! Порт `xash3d/mainui/controls/ScrollView.h` (34 строки) +
//! `ScrollView.cpp` (164 строки) — `CMenuScrollView`, скроллируемый
//! держатель пунктов меню.
//!
//! Логика скролла перенесена реально и точно, включая quirks оригинала:
//! - `VidInit`: сначала `BaseClass::VidInit()` (ItemsHolder: свой
//!   CalcPosition/CalcSizes + VidInit каждого пункта со СТАРЫМ `m_iPos`
//!   в офсете), и только потом `m_iPos = 0` — пункты после сброса не
//!   переинициализируются, их render-позиции остаются stale до следующего
//!   пересчёта;
//! - `m_bDisableScrolling = (m_iMax < size.h)` — строгое `<` и ЛОГИЧЕСКАЯ
//!   высота (`size.h`), а не render-`m_scSize.h`;
//! - `m_iMax *= uiStatic.scaleX` — вертикальный максимум умножается на
//!   `scaleX` (verbatim, не `scaleY`);
//! - кламп — макрос `bound(0, newPos, m_iMax - m_scSize.h)` с его
//!   семантикой при `min > max` (возвращает `max`, поз. может стать
//!   отрицательной);
//! - `K_MOUSE1` в `KeyDown` — пустой case (тело закомментировано в C++):
//!   проходит через bound/recalc-проверку как no-op;
//! - drag мышью в `Draw`: `newPos -= (cursorY - holdingY) / 2` с
//!   целочисленным делением к нулю; `HoldingPoint` обновляется всегда
//!   внутри drag-ветки, даже если позиция не изменилась.
//!
//! Движковые/родительские зависимости (`uiStatic`, `EngFuncs::KEY_IsDown`,
//! `UI_DrawRectangleExt`, `UI::Scissor`, `Con_NPrintf`, базовый
//! `CMenuItemsHolder`) вынесены в локальный trait [`ScrollViewHost`],
//! минимальные типы (`Point`/`Size`/`Color`, пункт меню) помечены `dedup` —
//! при слиянии заменить каноническими из skeleton-крейта (см. SUMMARY.md).
//! Поля скроллбара (`m_scScrollBarPos`/`m_scScrollBarSize`/
//! `m_bScrollBarSliding`) в C++ объявлены, но нигде не используются —
//! сохранены как есть, отрисовки скроллбара в оригинале нет.

#![allow(non_camel_case_types, non_snake_case, dead_code)]

// ---------------------------------------------------------------------------
// Минимальные типы (dedup: Primitive.h). При интеграции — канон xtypes.
// ---------------------------------------------------------------------------

/// dedup wave2C: `Point`/`Size` — канон `xtypes` (Primitive.h). Локальные
/// `impl new`/`scale_with`/`Scale`, `Add`/`Sub`/`AddAssign`/`SubAssign`
/// удалены: канон даёт тождественные `new` (const fn), `scale`/`scale_with`
/// (alias; `scale_with` принимает `self` по значению — `Copy`, вызовы на
/// полях не меняются) и операторы `Add`/`Sub`/`AddAssign`/`SubAssign`
/// (для `Size` — суперсет: `AddAssign`/`SubAssign` локально не было).
/// `Scale` (CamelCase-алиас) в каноне нет; вызовов его в файле не было.
/// Derived `Eq` канона корректен (баг `Primitive.h:171` не воспроизводится,
/// как и в локальной копии). Доступы к полям `Point.x/y`, `Size.w/h` — без изменений.
pub use xtypes::{Point, Size};

/// C: цвет меню — `unsigned int` ARGB (`CColor::SetDefault(unsigned int)`,
/// дефолт `uiInputFgColor = 0xFF555555`, `BaseMenu.cpp`) (dedup).
pub type Color = u32;
/// Дефолтное значение `uiInputFgColor` из `BaseMenu.cpp:74`.
pub const UI_INPUT_FG_COLOR_DEFAULT: Color = 0xFF555555;

// ---------------------------------------------------------------------------
// Хелперы Primitive.h (dedup) и константы keydefs.h (dedup)
// ---------------------------------------------------------------------------

/// C++: `template isrange(min, value, max)` = `value >= min && value <= max`
/// (границы включительно).
pub fn isrange(min: i32, value: i32, max: i32) -> bool {
    value >= min && value <= max
}

/// C-макрос `bound(min, num, max)` = `num >= min ? (num < max ? num : max) : min`.
/// При `max < min` и `num >= min` возвращает `max` — как макрос (quirk ScrollView).
pub fn bound(min: i32, num: i32, max: i32) -> i32 {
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

/// Флаги `QMF_*` (`Primitive.h`), нужные здесь (dedup, значения как в C++).
pub const QMF_DISABLESCAILING: u32 = 1 << 13; // орфография оригинала
pub const QMF_HIDDENBYPARENT: u32 = 1 << 30;

/// Коды клавиш из `engine/keydefs.h` (dedup).
pub const K_UPARROW: i32 = 128;
pub const K_DOWNARROW: i32 = 129;
pub const K_PGDN: i32 = 149;
pub const K_PGUP: i32 = 150;
pub const K_MWHEELDOWN: i32 = 239;
pub const K_MWHEELUP: i32 = 240;
pub const K_MOUSE1: i32 = 241;

// ---------------------------------------------------------------------------
// Пункт меню: минимальный CMenuBaseItem (dedup)
// ---------------------------------------------------------------------------

/// Контекст пересчёта render-позиции пункта — то, что `CMenuBaseItem::
/// CalcPosition/CalcSizes` брали из родителя (`m_pParent->GetPositionOffset()`,
/// `m_pParent->GetRenderSize()`), глобалок `ScreenWidth/ScreenHeight` и
/// `uiStatic.scaleX/scaleY`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalcContext {
    /// `parent->GetPositionOffset()` (для ScrollView — с текущим `-m_iPos`).
    pub parent_offset: Point,
    /// `parent->GetRenderSize()` (`m_scSize` держателя).
    pub parent_render_size: Size,
    /// `ScreenWidth/ScreenHeight`.
    pub screen_size: Size,
    /// `uiStatic.scaleX`.
    pub scale_x: f32,
    /// `uiStatic.scaleY`.
    pub scale_y: f32,
}

/// Минимальный контракт пункта для ScrollView (dedup: при слиянии —
/// настоящий `CMenuBaseItem`). Реальный пересчёт — [`BaseItemCore::vid_init`].
pub trait ScrollItem {
    /// Логические `pos` (до масштаба), как в C++ поле `pos`.
    fn logical_position(&self) -> Point;
    /// Логический `size` (до масштаба), как в C++ поле `size`.
    fn logical_size(&self) -> Size;
    /// `GetRenderPosition()` = `m_scPos`.
    fn render_position(&self) -> Point;
    /// `GetRenderSize()` = `m_scSize`.
    fn render_size(&self) -> Size;
    /// `iFlags`.
    fn flags(&self) -> u32;
    fn set_flags(&mut self, flags: u32);
    /// `VidInit()` пункта: пересчёт render-позиции/размера по контексту родителя.
    fn vid_init(&mut self, ctx: &CalcContext);
    /// `Draw()` пункта (вызывается держателем только для видимых).
    fn draw(&mut self);
}

/// Конкретный минимальный пункт (dedup): хранит логику/рендер как
/// `CMenuBaseItem` и реализует `CalcPosition`/`CalcSizes` из `BaseItem.cpp`
/// один в один (включая negative-wrap). Собственный `Draw` конкретного
/// контрола здесь — только счётчик вызовов (leaf-отрисовка вне ScrollView).
#[derive(Debug, Clone, PartialEq)]
pub struct BaseItemCore {
    /// Логическая позиция `pos`.
    pub pos: Point,
    /// Логический размер `size`.
    pub size: Size,
    /// `iFlags`.
    pub flags: u32,
    /// `IsAbsolutePositioned()`: абсолютные не прибавляют offset родителя
    /// и wrap negative-координат берут от экрана, а не от родителя.
    pub absolute: bool,
    /// Render-позиция `m_scPos` (после `vid_init`).
    pub render_pos: Point,
    /// Render-размер `m_scSize` (после `vid_init`).
    pub render_size: Size,
    /// Сколько раз вызывался `vid_init` (spy для тестов пересчёта).
    pub vid_init_count: usize,
    /// Сколько раз вызывался `draw` (spy: держатель пропускает hidden).
    pub draw_count: usize,
}

impl BaseItemCore {
    pub fn new(pos: Point, size: Size) -> Self {
        BaseItemCore {
            pos,
            size,
            flags: 0,
            absolute: false,
            render_pos: Point::default(),
            render_size: Size::default(),
            vid_init_count: 0,
            draw_count: 0,
        }
    }

    pub fn with_flags(mut self, flags: u32) -> Self {
        self.flags = flags;
        self
    }

    pub fn with_absolute(mut self, absolute: bool) -> Self {
        self.absolute = absolute;
        self
    }

    /// `CMenuBaseItem::VidInit()` (CalcPosition + CalcSizes; SetDefault
    /// цветов пункта на скролл не влияет и опущен — см. NEEDS).
    pub fn vid_init(&mut self, ctx: &CalcContext) {
        self.vid_init_count += 1;
        let no_scale = self.flags & QMF_DISABLESCAILING != 0;

        // CalcPosition:
        let mut sc = if no_scale {
            self.pos
        } else {
            self.pos.scale_with(ctx.scale_x, ctx.scale_y)
        };
        let wrap_w = if !self.absolute {
            ctx.parent_render_size.w
        } else {
            ctx.screen_size.w
        };
        let wrap_h = if !self.absolute {
            ctx.parent_render_size.h
        } else {
            ctx.screen_size.h
        };
        if sc.x < 0 {
            sc.x = wrap_w + sc.x;
        }
        if sc.y < 0 {
            sc.y = wrap_h + sc.y;
        }
        if !self.absolute {
            sc += ctx.parent_offset;
        }
        self.render_pos = sc;

        // CalcSizes:
        let mut sz = if no_scale {
            self.size
        } else {
            self.size.scale_with(ctx.scale_x, ctx.scale_y)
        };
        if sz.w < 0 {
            sz.w = wrap_w + sz.w - self.render_pos.x;
        }
        if sz.h < 0 {
            sz.h = wrap_h + sz.h - self.render_pos.y;
        }
        self.render_size = sz;
    }

    /// `Draw()` базы пуст; конкретный контрол рисует себя сам — здесь spy.
    pub fn draw(&mut self) {
        self.draw_count += 1;
    }
}

impl ScrollItem for BaseItemCore {
    fn logical_position(&self) -> Point {
        self.pos
    }
    fn logical_size(&self) -> Size {
        self.size
    }
    fn render_position(&self) -> Point {
        self.render_pos
    }
    fn render_size(&self) -> Size {
        self.render_size
    }
    fn flags(&self) -> u32 {
        self.flags
    }
    fn set_flags(&mut self, flags: u32) {
        self.flags = flags;
    }
    fn vid_init(&mut self, ctx: &CalcContext) {
        BaseItemCore::vid_init(self, ctx)
    }
    fn draw(&mut self) {
        BaseItemCore::draw(self)
    }
}

// ---------------------------------------------------------------------------
// Хост движка / базового класса (dedup)
// ---------------------------------------------------------------------------

/// Шов движка и `CMenuItemsHolder` для ScrollView (dedup): в C++ это
/// глобалки `uiStatic`/`ScreenWidth`, `EngFuncs::KEY_IsDown`,
/// `UI_DrawRectangleExt`, `UI::Scissor::Push/PopScissor`, `Con_NPrintf` и
/// методы базового `CMenuItemsHolder`. Реальная отрисовка/навигация
/// курсора держателя — на стороне интегратора (см. NEEDS); сам ScrollView
/// (скролл-математика, флаги видимости, drag) — в [`ScrollView`].
pub trait ScrollViewHost {
    /// `uiStatic.cursorX`.
    fn cursor_x(&self) -> i32;
    /// `uiStatic.cursorY`.
    fn cursor_y(&self) -> i32;
    /// `uiStatic.scaleX`.
    fn scale_x(&self) -> f32;
    /// `uiStatic.scaleY`.
    fn scale_y(&self) -> f32;
    /// `ScreenWidth/ScreenHeight` (для negative-wrap в CalcPosition/CalcSizes).
    fn screen_size(&self) -> Size;
    /// Глобалка `uiInputFgColor` для `colorStroke.SetDefault(...)`.
    fn input_fg_color(&self) -> Color;
    /// `EngFuncs::KEY_IsDown(key)`.
    fn is_key_down(&self, key: i32) -> bool;
    /// `UI_DrawRectangleExt(pos, size, color, width)`.
    fn draw_rectangle_ext(&mut self, pos: Point, size: Size, color: Color, width: i32);
    /// `UI::Scissor::PushScissor(pos, size)`.
    fn push_scissor(&mut self, pos: Point, size: Size);
    /// `UI::Scissor::PopScissor()`.
    fn pop_scissor(&mut self);
    /// `Con_NPrintf(0, "Drawn: %i Skipped: %i", drawn, skipped)`.
    fn con_nprintf(&mut self, drawn: i32, skipped: i32);
    /// `CMenuItemsHolder::KeyDown(key)` — результат навигации держателя.
    fn holder_key_down(&mut self, key: i32) -> bool {
        let _ = key;
        false
    }
    /// `CMenuItemsHolder::MouseMove(x, y)` — refresh фокуса после скролла.
    fn holder_mouse_move(&mut self, x: i32, y: i32) -> bool {
        let _ = (x, y);
        true
    }
}

/// Запись вызова `UI_DrawRectangleExt` (для [`SimpleHost`]-spy).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawRectCall {
    pub pos: Point,
    pub size: Size,
    pub color: Color,
    pub width: i32,
}

/// Готовый минимальный хост (dedup-стаб движка): поля `uiStatic`, флаг
/// зажатой `K_MOUSE1`, настраиваемые результаты holder-вызовов и запись
/// всех draw/scissor/nprintf вызовов. Интегратор заменит настоящим движком.
#[derive(Debug, Clone, PartialEq)]
pub struct SimpleHost {
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub screen_size: Size,
    pub input_fg_color: Color,
    /// Зажата ли `K_MOUSE1` (`KEY_IsDown(K_MOUSE1)`).
    pub mouse1_down: bool,
    /// Что вернёт `holder_key_down`.
    pub holder_key_down_result: bool,
    /// Что вернёт `holder_mouse_move`.
    pub holder_mouse_move_result: bool,
    pub rect_calls: Vec<DrawRectCall>,
    pub scissor_pushes: Vec<(Point, Size)>,
    pub scissor_pops: usize,
    pub nprintf_calls: Vec<(i32, i32)>,
    pub holder_key_down_calls: Vec<i32>,
    pub holder_mouse_move_calls: Vec<(i32, i32)>,
    /// Порядок host-операций: "rect", "nprintf", "push", "pop".
    pub events: Vec<&'static str>,
}

impl Default for SimpleHost {
    fn default() -> Self {
        SimpleHost {
            cursor_x: 0,
            cursor_y: 0,
            scale_x: 1.0,
            scale_y: 1.0,
            screen_size: Size::new(1024, 768),
            input_fg_color: UI_INPUT_FG_COLOR_DEFAULT,
            mouse1_down: false,
            holder_key_down_result: false,
            holder_mouse_move_result: true,
            rect_calls: Vec::new(),
            scissor_pushes: Vec::new(),
            scissor_pops: 0,
            nprintf_calls: Vec::new(),
            holder_key_down_calls: Vec::new(),
            holder_mouse_move_calls: Vec::new(),
            events: Vec::new(),
        }
    }
}

impl ScrollViewHost for SimpleHost {
    fn cursor_x(&self) -> i32 {
        self.cursor_x
    }
    fn cursor_y(&self) -> i32 {
        self.cursor_y
    }
    fn scale_x(&self) -> f32 {
        self.scale_x
    }
    fn scale_y(&self) -> f32 {
        self.scale_y
    }
    fn screen_size(&self) -> Size {
        self.screen_size
    }
    fn input_fg_color(&self) -> Color {
        self.input_fg_color
    }
    fn is_key_down(&self, key: i32) -> bool {
        key == K_MOUSE1 && self.mouse1_down
    }
    fn draw_rectangle_ext(&mut self, pos: Point, size: Size, color: Color, width: i32) {
        self.events.push("rect");
        self.rect_calls.push(DrawRectCall {
            pos,
            size,
            color,
            width,
        });
    }
    fn push_scissor(&mut self, pos: Point, size: Size) {
        self.events.push("push");
        self.scissor_pushes.push((pos, size));
    }
    fn pop_scissor(&mut self) {
        self.events.push("pop");
        self.scissor_pops += 1;
    }
    fn con_nprintf(&mut self, drawn: i32, skipped: i32) {
        self.events.push("nprintf");
        self.nprintf_calls.push((drawn, skipped));
    }
    fn holder_key_down(&mut self, key: i32) -> bool {
        self.holder_key_down_calls.push(key);
        self.holder_key_down_result
    }
    fn holder_mouse_move(&mut self, x: i32, y: i32) -> bool {
        self.holder_mouse_move_calls.push((x, y));
        self.holder_mouse_move_result
    }
}

// ---------------------------------------------------------------------------
// CMenuScrollView
// ---------------------------------------------------------------------------

/// Порт `CMenuScrollView : CMenuItemsHolder`.
///
/// Базовая часть (`CMenuBaseItem`/`CMenuItemsHolder`, dedup): логические
/// `pos`/`size`, render `m_scPos`/`m_scSize`, `iFlags`, stroke-поля и
/// `parent_offset` (offset родителя в `CalcPosition` самого вью; в C++ —
/// цепочка `m_pParent`, здесь без родителя = `(0,0)`).
/// Собственные поля ScrollView — как в `ScrollView.h`, включая
/// неиспользуемые поля скроллбара.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollView<I: ScrollItem = BaseItemCore> {
    // --- база (dedup) ---
    pos: Point,
    size: Size,
    sc_pos: Point,
    sc_size: Size,
    flags: u32,
    /// Offset родителя для собственного CalcPosition (0 без родителя).
    parent_offset: Point,
    b_draw_stroke: bool,
    color_stroke: Color,
    stroke_width: i32,
    items: Vec<I>,

    // --- собственные поля ScrollView.h ---
    scroll_bar_pos: Point,    // m_scScrollBarPos — в C++ не используется
    scroll_bar_size: Size,    // m_scScrollBarSize — в C++ не используется
    scroll_bar_sliding: bool, // m_bScrollBarSliding — в C++ не используется
    disable_scrolling: bool,  // m_bDisableScrolling
    holding_mouse1: bool,     // m_bHoldingMouse1
    holding_point: Point,     // m_HoldingPoint
    i_pos: i32,               // m_iPos — текущий скролл-офсет
    i_max: i32,               // m_iMax — максимум контента (после scaleX!)
}

impl<I: ScrollItem> Default for ScrollView<I> {
    fn default() -> Self {
        Self::new()
    }
}

impl<I: ScrollItem> ScrollView<I> {
    /// C++: конструктор ставит только `m_bHoldingMouse1(false)` поверх
    /// дефолтов базы (`pos/size=0`, `iFlags=0`, `bDrawStroke=false`,
    /// `iStrokeWidth=0`). Остальные свои поля в C++ не инициализированы
    /// до `VidInit`; здесь — нули/`false` (см. SUMMARY, NEEDS).
    pub fn new() -> Self {
        ScrollView {
            pos: Point::default(),
            size: Size::default(),
            sc_pos: Point::default(),
            sc_size: Size::default(),
            flags: 0,
            parent_offset: Point::default(),
            b_draw_stroke: false,
            color_stroke: 0,
            stroke_width: 0,
            items: Vec::new(),
            scroll_bar_pos: Point::default(),
            scroll_bar_size: Size::default(),
            scroll_bar_sliding: false,
            disable_scrolling: false,
            holding_mouse1: false,
            holding_point: Point::default(),
            i_pos: 0,
            i_max: 0,
        }
    }

    /// `SetCoord(x, y)` базы (inline из `BaseItem.h`).
    pub fn set_coord(&mut self, x: i32, y: i32) {
        self.pos = Point::new(x, y);
    }
    /// `SetSize(w, h)` базы.
    pub fn set_size(&mut self, w: i32, h: i32) {
        self.size = Size::new(w, h);
    }
    /// `SetRect(x, y, w, h)` базы.
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.set_coord(x, y);
        self.set_size(w, h);
    }
    /// Логическая позиция `pos`.
    pub fn logical_position(&self) -> Point {
        self.pos
    }
    /// Логический размер `size`.
    pub fn logical_size(&self) -> Size {
        self.size
    }
    /// `GetRenderPosition()` = `m_scPos`.
    pub fn render_position(&self) -> Point {
        self.sc_pos
    }
    /// `GetRenderSize()` = `m_scSize`.
    pub fn render_size(&self) -> Size {
        self.sc_size
    }
    pub fn flags(&self) -> u32 {
        self.flags
    }
    pub fn set_flags(&mut self, flags: u32) {
        self.flags = flags;
    }
    /// Offset родителя (шов цепочки `m_pParent`; 0 = без родителя).
    pub fn set_parent_offset(&mut self, offset: Point) {
        self.parent_offset = offset;
    }

    pub fn stroke_enabled(&self) -> bool {
        self.b_draw_stroke
    }
    pub fn set_draw_stroke(&mut self, on: bool) {
        self.b_draw_stroke = on;
    }
    pub fn stroke_color(&self) -> Color {
        self.color_stroke
    }
    pub fn stroke_width(&self) -> i32 {
        self.stroke_width
    }
    pub fn set_stroke_width(&mut self, width: i32) {
        self.stroke_width = width;
    }

    /// `AddItem` держателя.
    pub fn add_item(&mut self, item: I) {
        self.items.push(item);
    }
    pub fn items(&self) -> &[I] {
        &self.items
    }
    pub fn items_mut(&mut self) -> &mut Vec<I> {
        &mut self.items
    }
    /// `ItemCount()`.
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    // --- собственные геттеры ScrollView.h ---
    /// `m_scScrollBarPos` (в C++ не используется).
    pub fn scroll_bar_position(&self) -> Point {
        self.scroll_bar_pos
    }
    pub fn set_scroll_bar_position(&mut self, p: Point) {
        self.scroll_bar_pos = p;
    }
    /// `m_scScrollBarSize` (в C++ не используется).
    pub fn scroll_bar_size(&self) -> Size {
        self.scroll_bar_size
    }
    pub fn set_scroll_bar_size(&mut self, s: Size) {
        self.scroll_bar_size = s;
    }
    /// `m_bScrollBarSliding` (в C++ не используется).
    pub fn scroll_bar_sliding(&self) -> bool {
        self.scroll_bar_sliding
    }
    pub fn set_scroll_bar_sliding(&mut self, sliding: bool) {
        self.scroll_bar_sliding = sliding;
    }
    /// `m_bDisableScrolling`.
    pub fn scrolling_disabled(&self) -> bool {
        self.disable_scrolling
    }
    /// `m_bHoldingMouse1`.
    pub fn holding_mouse1(&self) -> bool {
        self.holding_mouse1
    }
    /// `m_HoldingPoint`.
    pub fn holding_point(&self) -> Point {
        self.holding_point
    }
    /// `m_iPos`.
    pub fn scroll_pos(&self) -> i32 {
        self.i_pos
    }
    /// `m_iMax` (уже умноженный на `scaleX`, как в C++ после VidInit).
    pub fn scroll_max(&self) -> i32 {
        self.i_max
    }

    /// `CMenuItemsHolder::GetPositionOffset()` = `m_scPos`, и поверх —
    /// `CMenuScrollView::GetPositionOffset()` = `Point(0, -m_iPos) + base`.
    pub fn get_position_offset(&self) -> Point {
        Point::new(0, -self.i_pos) + self.sc_pos
    }

    /// Контекст пунктов: offset с ТЕКУЩИМ (возможно старым) `m_iPos`,
    /// render-размер вью, экран и масштабы из хоста.
    fn calc_context<H: ScrollViewHost>(&self, host: &H) -> CalcContext {
        CalcContext {
            parent_offset: self.get_position_offset(),
            parent_render_size: self.sc_size,
            screen_size: host.screen_size(),
            scale_x: host.scale_x(),
            scale_y: host.scale_y(),
        }
    }

    /// Собственные CalcPosition+CalcSizes базы (без родителя: wrap
    /// negative — от экрана, затем `+= parent_offset` как в BaseItem:
    /// `if (!IsAbsolutePositioned() && m_pParent) m_scPos += offset`).
    fn calc_self<H: ScrollViewHost>(&mut self, host: &H) {
        let no_scale = self.flags & QMF_DISABLESCAILING != 0;
        let screen = host.screen_size();
        let mut sc = if no_scale {
            self.pos
        } else {
            self.pos.scale_with(host.scale_x(), host.scale_y())
        };
        if sc.x < 0 {
            sc.x = screen.w + sc.x;
        }
        if sc.y < 0 {
            sc.y = screen.h + sc.y;
        }
        sc += self.parent_offset;
        self.sc_pos = sc;

        let mut sz = if no_scale {
            self.size
        } else {
            self.size.scale_with(host.scale_x(), host.scale_y())
        };
        if sz.w < 0 {
            sz.w = screen.w + sz.w - self.sc_pos.x;
        }
        if sz.h < 0 {
            sz.h = screen.h + sz.h - self.sc_pos.y;
        }
        self.sc_size = sz;
    }

    /// `VidInitItems()`: `item->VidInit()` для каждого пункта.
    fn vid_init_items<H: ScrollViewHost>(&mut self, host: &H) {
        let ctx = self.calc_context(host);
        for item in self.items.iter_mut() {
            item.vid_init(&ctx);
        }
    }

    /// Порт `CMenuScrollView::VidInit()` (порядок — verbatim, см. модуль).
    pub fn vid_init<H: ScrollViewHost>(&mut self, host: &H) {
        // colorStroke.SetDefault(uiInputFgColor)
        self.color_stroke = host.input_fg_color();

        // BaseClass::VidInit() = ItemsHolder::VidInit:
        // _VidInit(); CalcPosition(); CalcSizes(); VidInitItems();
        self.calc_self(host);
        self.vid_init_items(host);

        self.i_max = 0;
        self.i_pos = 0;

        for item in self.items.iter() {
            let pt = item.logical_position();
            let sz = item.logical_size();
            self.i_max += pt.y + sz.h;
        }
        // ЛОГИЧЕСКАЯ высота size.h и строгое < — как в оригинале.
        self.disable_scrolling = self.i_max < self.size.h;

        // Verbatim: вертикальный максимум умножается на scaleX.
        self.i_max = (self.i_max as f32 * host.scale_x()) as i32;
    }

    /// То же, что `vid_init`, под именем оригинала.
    pub fn VidInit<H: ScrollViewHost>(&mut self, host: &H) {
        self.vid_init(host)
    }

    /// Пересчёт пунктов после изменения `m_iPos` (KeyDown и drag в Draw).
    fn recalc_items<H: ScrollViewHost>(&mut self, host: &H) {
        self.vid_init_items(host);
    }

    /// Порт `CMenuScrollView::KeyDown(key)`: скролл по колесу/стрелкам/
    /// PgUp/PgDn (шаги 20/100), кламп `bound`, при изменении — пересчёт
    /// пунктов и refresh `MouseMove`; всегда возвращает результат
    /// `CMenuItemsHolder::KeyDown(key)`.
    pub fn key_down<H: ScrollViewHost>(&mut self, host: &mut H, key: i32) -> bool {
        if !self.disable_scrolling {
            let mut new_pos = self.i_pos;
            match key {
                K_MWHEELUP | K_UPARROW => new_pos -= 20,
                K_MWHEELDOWN | K_DOWNARROW => new_pos += 20,
                K_PGUP => new_pos -= 100,
                K_PGDN => new_pos += 100,
                // K_MOUSE1: тело в C++ закомментировано — no-op (verbatim).
                _ => {}
            }
            // TODO оригинала: overscrolling не реализован.
            new_pos = bound(0, new_pos, self.i_max - self.sc_size.h);

            if new_pos != self.i_pos {
                self.i_pos = new_pos;
                self.recalc_items(host);
                let (x, y) = (host.cursor_x(), host.cursor_y());
                host.holder_mouse_move(x, y);
            }
        }
        host.holder_key_down(key)
    }

    /// То же, что `key_down`, под именем оригинала.
    pub fn KeyDown<H: ScrollViewHost>(&mut self, host: &mut H, key: i32) -> bool {
        self.key_down(host, key)
    }

    /// Порт `CMenuScrollView::MouseMove(x, y)` — прямая делегация держателю.
    pub fn mouse_move<H: ScrollViewHost>(&mut self, host: &mut H, x: i32, y: i32) -> bool {
        host.holder_mouse_move(x, y)
    }

    /// То же, что `mouse_move`, под именем оригинала.
    pub fn MouseMove<H: ScrollViewHost>(&mut self, host: &mut H, x: i32, y: i32) -> bool {
        self.mouse_move(host, x, y)
    }

    /// То же, что `get_position_offset`, под именем оригинала.
    pub fn GetPositionOffset(&self) -> Point {
        self.get_position_offset()
    }

    /// Порт `IsRectVisible(pt, sz)` (в C++ private): пересечение rect
    /// пункта с rect вью `m_scPos/m_scSize` по каждой оси, границы
    /// включительно (`isrange` с обоих сторон).
    pub fn is_rect_visible(&self, pt: Point, sz: Size) -> bool {
        Self::rect_visible(self.sc_pos, self.sc_size, pt, sz)
    }

    fn rect_visible(sc_pos: Point, sc_size: Size, pt: Point, sz: Size) -> bool {
        let x =
            isrange(sc_pos.x, pt.x, sc_pos.x + sc_size.w) || isrange(pt.x, sc_pos.x, pt.x + sz.w);
        let y =
            isrange(sc_pos.y, pt.y, sc_pos.y + sc_size.h) || isrange(pt.y, sc_pos.y, pt.y + sz.h);
        x && y
    }

    /// Порт `CMenuScrollView::Draw()`: drag мышью, stroke, расстановка
    /// `QMF_HIDDENBYPARENT` и счётчики, debug `Con_NPrintf`, scissor вокруг
    /// отрисовки держателя (держатель пропускает `QMF_HIDDENBYPARENT`).
    pub fn draw<H: ScrollViewHost>(&mut self, host: &mut H) {
        if host.is_key_down(K_MOUSE1) {
            if !self.holding_mouse1 {
                self.holding_mouse1 = true;
                self.holding_point = Point::new(host.cursor_x(), host.cursor_y());
            }
        } else if self.holding_mouse1 {
            self.holding_mouse1 = false;
        }

        if self.holding_mouse1 && !self.disable_scrolling {
            let mut new_pos = self.i_pos;
            new_pos -= (host.cursor_y() - self.holding_point.y) / 2;

            // TODO оригинала: overscrolling не реализован.
            new_pos = bound(0, new_pos, self.i_max - self.sc_size.h);

            if new_pos != self.i_pos {
                self.i_pos = new_pos;
                self.recalc_items(host);
            }
            self.holding_point = Point::new(host.cursor_x(), host.cursor_y());
        }

        if self.b_draw_stroke {
            let (pos, size, color, width) = (
                self.sc_pos,
                self.sc_size,
                self.color_stroke,
                self.stroke_width,
            );
            host.draw_rectangle_ext(pos, size, color, width);
        }

        let (sc_pos, sc_size) = (self.sc_pos, self.sc_size);
        let (mut drawn, mut skipped) = (0i32, 0i32);
        for item in self.items.iter_mut() {
            if !Self::rect_visible(sc_pos, sc_size, item.render_position(), item.render_size()) {
                item.set_flags(item.flags() | QMF_HIDDENBYPARENT);
                skipped += 1;
            } else {
                item.set_flags(item.flags() & !QMF_HIDDENBYPARENT);
                drawn += 1;
            }
        }

        host.con_nprintf(drawn, skipped);

        host.push_scissor(self.sc_pos, self.sc_size);
        // CMenuItemsHolder::Draw(): пропуск QMF_HIDDENBYPARENT, остальное — item->Draw().
        for item in self.items.iter_mut() {
            if item.flags() & QMF_HIDDENBYPARENT == 0 {
                item.draw();
            }
        }
        host.pop_scissor();
    }

    /// То же, что `draw`, под именем оригинала.
    pub fn Draw<H: ScrollViewHost>(&mut self, host: &mut H) {
        self.draw(host)
    }
}

// ---------------------------------------------------------------------------
// Тесты
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn host_scales2() -> SimpleHost {
        SimpleHost {
            scale_x: 2.0,
            scale_y: 2.0,
            screen_size: Size::new(1024, 768),
            input_fg_color: 0xFF112233,
            ..SimpleHost::default()
        }
    }

    /// Вью (10,20,100x50) логически; при scale 2 — sc_pos (20,40), sc_size (200,100).
    /// Пункты: (0,0,10x30) и (0,30,10x40); сумма max = 30 + 70 = 100.
    fn view_2items() -> ScrollView {
        let mut v = ScrollView::new();
        v.set_rect(10, 20, 100, 50);
        v.add_item(BaseItemCore::new(Point::new(0, 0), Size::new(10, 30)));
        v.add_item(BaseItemCore::new(Point::new(0, 30), Size::new(10, 40)));
        v
    }

    #[test]
    fn vid_init_math_scale_x_on_vertical_max() {
        let host = host_scales2();
        let mut v = view_2items();
        v.vid_init(&host);

        assert_eq!(v.stroke_color(), 0xFF112233); // SetDefault(uiInputFgColor) первым
        assert_eq!(v.render_position(), Point::new(20, 40));
        assert_eq!(v.render_size(), Size::new(200, 100));
        // disable: 100 < size.h(50)? нет
        assert!(!v.scrolling_disabled());
        // i_max: сумма 100, умножена на scaleX=2 (verbatim на вертикаль)
        assert_eq!(v.scroll_max(), 200);
        assert_eq!(v.scroll_pos(), 0);

        // Пункты посчитаны в базовом VidInit: scaled + offset(m_scPos + (0,-0))
        let a = &v.items()[0];
        assert_eq!(a.render_pos, Point::new(20, 40));
        assert_eq!(a.render_size, Size::new(20, 60));
        assert_eq!(a.vid_init_count, 1);
        let b = &v.items()[1];
        assert_eq!(b.render_pos, Point::new(20, 100)); // y: 30*2 + 40
        assert_eq!(b.render_size, Size::new(20, 80));
    }

    #[test]
    fn vid_init_disable_strict_less_on_logical_height() {
        let host = SimpleHost::default(); // scale 1

        // Сумма == size.h -> НЕ disabled (строгое <)
        let mut v = ScrollView::new();
        v.set_rect(0, 0, 100, 100);
        v.add_item(BaseItemCore::new(Point::new(0, 0), Size::new(10, 100)));
        v.vid_init(&host);
        assert_eq!(v.scroll_max(), 100);
        assert!(!v.scrolling_disabled());

        // Сумма < size.h -> disabled
        let mut v2 = ScrollView::new();
        v2.set_rect(0, 0, 100, 101);
        v2.add_item(BaseItemCore::new(Point::new(0, 0), Size::new(10, 100)));
        v2.vid_init(&host);
        assert!(v2.scrolling_disabled());
    }

    #[test]
    fn get_position_offset_includes_sc_pos_minus_i_pos() {
        let host = SimpleHost::default();
        let mut v = ScrollView::new();
        v.set_rect(10, 20, 100, 50);
        v.add_item(BaseItemCore::new(Point::new(0, 0), Size::new(10, 200)));
        v.vid_init(&host);
        assert_eq!(v.get_position_offset(), Point::new(10, 20));
        assert_eq!(v.GetPositionOffset(), Point::new(10, 20));

        v.key_down(&mut SimpleHost::default(), K_MWHEELDOWN);
        // host другой: key_down выше с scale 1/экран тот же — i_pos=20
        assert_eq!(v.scroll_pos(), 20);
        assert_eq!(v.get_position_offset(), Point::new(10, 0));
    }

    /// Скроллируемое вью при scale 1: sc_size.h=50, i_max=200, bound-max=150.
    fn scrollable() -> (ScrollView, SimpleHost) {
        let mut host = SimpleHost::default();
        host.cursor_x = 7;
        host.cursor_y = 9;
        let mut v = ScrollView::new();
        v.set_rect(0, 0, 100, 50);
        v.add_item(BaseItemCore::new(Point::new(0, 0), Size::new(10, 200)));
        v.vid_init(&host);
        (v, host)
    }

    #[test]
    fn key_down_steps_clamp_and_holder_passthrough() {
        let (mut v, mut host) = scrollable();
        assert_eq!(v.scroll_max(), 200);
        host.holder_key_down_result = true;
        let base_calls = v.items()[0].vid_init_count; // 1 из vid_init

        // Колесо вниз: +20, пересчёт пунктов, refresh MouseMove, holder вернул true
        assert!(v.key_down(&mut host, K_MWHEELDOWN));
        assert_eq!(v.scroll_pos(), 20);
        assert_eq!(v.items()[0].vid_init_count, base_calls + 1);
        assert_eq!(v.items()[0].render_pos.y, -20); // scaled 0 + offset (0,-20)
        assert_eq!(host.holder_mouse_move_calls, vec![(7, 9)]);

        // PgDn: +100 дважды до клампа 150, третий раз — без пересчёта
        v.key_down(&mut host, K_PGDN);
        assert_eq!(v.scroll_pos(), 120);
        v.key_down(&mut host, K_PGDN);
        assert_eq!(v.scroll_pos(), 150);
        let c = v.items()[0].vid_init_count;
        v.key_down(&mut host, K_PGDN);
        assert_eq!(v.scroll_pos(), 150);
        assert_eq!(v.items()[0].vid_init_count, c); // не изменилась — нет recalc/refresh
        assert_eq!(host.holder_mouse_move_calls.len(), 3);

        // Стрелка вверх -20, PgUp -100 до 0 и кламп
        v.key_down(&mut host, K_UPARROW);
        assert_eq!(v.scroll_pos(), 130);
        v.key_down(&mut host, K_PGUP);
        assert_eq!(v.scroll_pos(), 30);
        v.key_down(&mut host, K_PGUP);
        assert_eq!(v.scroll_pos(), 0);
        let c = v.items()[0].vid_init_count;
        v.key_down(&mut host, K_MWHEELUP);
        assert_eq!(v.scroll_pos(), 0);
        assert_eq!(v.items()[0].vid_init_count, c);

        // Неизвестная клавиша и K_MOUSE1: скролл не двигается, holder всё равно зовётся
        let before = host.holder_key_down_calls.len();
        v.key_down(&mut host, 65); // 'a'
        v.key_down(&mut host, K_MOUSE1); // пустой case в C++
        assert_eq!(v.scroll_pos(), 0);
        assert_eq!(host.holder_key_down_calls.len(), before + 2);
        assert_eq!(host.holder_key_down_calls[before], 65);
        assert_eq!(host.holder_key_down_calls[before + 1], K_MOUSE1);
    }

    #[test]
    fn key_down_when_disabled_only_holder() {
        let mut host = SimpleHost::default();
        let mut v = ScrollView::new();
        v.set_rect(0, 0, 100, 500); // size.h=500 > сумма 100 -> disabled
        v.add_item(BaseItemCore::new(Point::new(0, 0), Size::new(10, 100)));
        v.vid_init(&host);
        assert!(v.scrolling_disabled());

        host.holder_key_down_result = true;
        let c = v.items()[0].vid_init_count;
        assert!(v.key_down(&mut host, K_MWHEELDOWN));
        assert_eq!(v.scroll_pos(), 0);
        assert_eq!(v.items()[0].vid_init_count, c);
        assert!(host.holder_mouse_move_calls.is_empty());
        assert_eq!(host.holder_key_down_calls, vec![K_MWHEELDOWN]);
    }

    #[test]
    fn vid_init_resets_i_pos_after_base_items_quirk() {
        // Quirk: базовый VidInit считает пункты со СТАРЫМ m_iPos, потом m_iPos=0,
        // пункты при этом не пересчитываются (stale render до следующего скролла).
        let (mut v, mut host) = scrollable();
        v.key_down(&mut host, K_MWHEELDOWN); // i_pos=20, пункт render.y=-20
        assert_eq!(v.items()[0].render_pos.y, -20);

        v.vid_init(&host);
        assert_eq!(v.scroll_pos(), 0); // сброшен ПОСЛЕ базового VidInit
                                       // Пункт пересчитан в базовом VidInit ещё со старым offset (0,-20):
        assert_eq!(v.items()[0].render_pos.y, -20);
        assert_eq!(v.get_position_offset(), Point::new(0, 0));
    }

    #[test]
    fn bound_quirk_negative_max_from_scale_x() {
        // scaleX=0.1: i_max=(100*0.1)=10, sc_size.h=50 -> bound(0,20,-40) = -40 verbatim.
        let mut host = SimpleHost {
            scale_x: 0.1,
            scale_y: 1.0,
            ..SimpleHost::default()
        };
        let mut v = ScrollView::new();
        v.set_rect(0, 0, 100, 50);
        v.add_item(BaseItemCore::new(Point::new(0, 0), Size::new(10, 100)));
        v.vid_init(&host);
        assert!(!v.scrolling_disabled()); // 100 < 50 = false
        assert_eq!(v.scroll_max(), 10);

        v.key_down(&mut host, K_MWHEELDOWN);
        assert_eq!(v.scroll_pos(), -40); // макрос bound при min>max
    }

    #[test]
    fn is_rect_visible_overlap_inclusive_edges() {
        let mut v = ScrollView::<BaseItemCore>::new();
        v.set_rect(0, 0, 100, 100);
        v.vid_init(&SimpleHost::default()); // sc (0,0,100,100), без пунктов

        assert!(v.is_rect_visible(Point::new(10, 10), Size::new(20, 20))); // внутри
        assert!(v.is_rect_visible(Point::new(90, 90), Size::new(20, 20))); // частично
        assert!(v.is_rect_visible(Point::new(-10, 0), Size::new(10, 10))); // касается левого края
        assert!(v.is_rect_visible(Point::new(100, 0), Size::new(10, 10))); // pt.x == правый край (isrange <=)
        assert!(v.is_rect_visible(Point::new(100, 100), Size::new(0, 0))); // угол, включительно
        assert!(!v.is_rect_visible(Point::new(101, 0), Size::new(10, 10)));
        assert!(!v.is_rect_visible(Point::new(0, 101), Size::new(10, 10)));
        assert!(!v.is_rect_visible(Point::new(200, 10), Size::new(20, 20)));
        assert!(!v.is_rect_visible(Point::new(-50, 0), Size::new(10, 10)));
    }

    #[test]
    fn item_calc_negative_wrap_and_disable_scaling() {
        let host = host_scales2(); // scale 2, экран 1024x768
        let mut v = ScrollView::new();
        v.set_rect(0, 0, 100, 50); // sc_size (200,100) — wrap-база родителя
                                   // Отрицательная логическая позиция: wrap от render-размера родителя, потом + offset(0,0)
        v.add_item(BaseItemCore::new(Point::new(-10, -5), Size::new(10, 10)));
        // DISABLESCAILING: без масштаба
        v.add_item(
            BaseItemCore::new(Point::new(10, 10), Size::new(20, 20))
                .with_flags(QMF_DISABLESCAILING),
        );
        // Absolute: wrap от экрана, offset родителя не прибавляется
        v.add_item(BaseItemCore::new(Point::new(-10, -10), Size::new(10, 10)).with_absolute(true));
        v.vid_init(&host);

        let neg = &v.items()[0];
        // scaled (-20,-10) -> wrap (200-20, 100-10) = (180,90), offset (0,0)
        assert_eq!(neg.render_pos, Point::new(180, 90));
        assert_eq!(neg.render_size, Size::new(20, 20));

        let dis = &v.items()[1];
        assert_eq!(dis.render_pos, Point::new(10, 10));
        assert_eq!(dis.render_size, Size::new(20, 20));

        let abs = &v.items()[2];
        // scaled (-20,-20) -> wrap от экрана (1024-20, 768-20), без offset
        assert_eq!(abs.render_pos, Point::new(1004, 748));
    }

    #[test]
    fn draw_drag_mouse_hold_and_release() {
        let (mut v, mut host) = scrollable(); // bound-max = 150
        host.cursor_x = 5;
        host.cursor_y = 100;
        host.mouse1_down = true;

        // Захват: holding=true, точка=(5,100); delta=0 — без скролла
        v.draw(&mut host);
        assert!(v.holding_mouse1());
        assert_eq!(v.holding_point(), Point::new(5, 100));
        assert_eq!(v.scroll_pos(), 0);
        let c = v.items()[0].vid_init_count;

        // Курсор вверх на 40: newPos -= (60-100)/2 = -20 -> 20, пересчёт, точка обновлена
        host.cursor_y = 60;
        v.draw(&mut host);
        assert_eq!(v.scroll_pos(), 20);
        assert_eq!(v.items()[0].vid_init_count, c + 1);
        assert_eq!(v.holding_point(), Point::new(5, 60));

        // Дельта 1px: (61-60)/2=0 (усечение к нулю) — без скролла, точка всё равно обновлена
        host.cursor_y = 61;
        v.draw(&mut host);
        assert_eq!(v.scroll_pos(), 20);
        assert_eq!(v.holding_point(), Point::new(5, 61));

        // Отрицательная нечётная дельта: (58-61)/2 = -1 в C++ (к нулю) -> newPos=21
        host.cursor_y = 58;
        v.draw(&mut host);
        assert_eq!(v.scroll_pos(), 21);

        // Отпустила мышь: holding сброшен, движение курсора больше не скроллит
        host.mouse1_down = false;
        host.cursor_y = 0;
        v.draw(&mut host);
        assert!(!v.holding_mouse1());
        assert_eq!(v.scroll_pos(), 21);
    }

    #[test]
    fn draw_drag_blocked_when_scrolling_disabled() {
        let mut host = SimpleHost {
            cursor_y: 100,
            mouse1_down: true,
            ..SimpleHost::default()
        };
        let mut v = ScrollView::new();
        v.set_rect(0, 0, 100, 500);
        v.add_item(BaseItemCore::new(Point::new(0, 0), Size::new(10, 100)));
        v.vid_init(&host);
        assert!(v.scrolling_disabled());

        v.draw(&mut host); // захват точки (0,100), drag заблокирован
        assert!(v.holding_mouse1());
        host.cursor_y = 0;
        v.draw(&mut host);
        assert_eq!(v.scroll_pos(), 0);
        // HoldingPoint НЕ обновлён: обновление только внутри drag-ветки
        assert_eq!(v.holding_point(), Point::new(0, 100));
    }

    #[test]
    fn draw_visibility_stroke_scissor_and_counts() {
        let mut host = SimpleHost {
            input_fg_color: 0xFFABCDEF,
            ..SimpleHost::default()
        };
        let mut v = ScrollView::new();
        v.set_rect(0, 0, 100, 100);
        // A виден (несёт лишний HIDDENBYPARENT — должен сняться), B вне rect
        // (несёт посторонний флаг — должен сохраниться + HIDDENBYPARENT), C частично виден.
        v.add_item(
            BaseItemCore::new(Point::new(10, 10), Size::new(20, 20)).with_flags(QMF_HIDDENBYPARENT),
        );
        v.add_item(
            BaseItemCore::new(Point::new(200, 10), Size::new(20, 20)).with_flags(2 /*GRAYED*/),
        );
        v.add_item(BaseItemCore::new(Point::new(90, 90), Size::new(20, 20)));
        v.set_draw_stroke(true);
        v.set_stroke_width(3);
        v.vid_init(&host);

        v.draw(&mut host);

        // Stroke с цветом из VidInit (SetDefault) и шириной
        assert_eq!(host.rect_calls.len(), 1);
        assert_eq!(host.rect_calls[0].pos, Point::new(0, 0));
        assert_eq!(host.rect_calls[0].size, Size::new(100, 100));
        assert_eq!(host.rect_calls[0].color, 0xFFABCDEF);
        assert_eq!(host.rect_calls[0].width, 3);

        // Con_NPrintf(0, "Drawn: %i Skipped: %i", 2, 1) — до scissor
        assert_eq!(host.nprintf_calls, vec![(2, 1)]);
        assert_eq!(host.events, vec!["rect", "nprintf", "push", "pop"]);
        assert_eq!(
            host.scissor_pushes,
            vec![(Point::new(0, 0), Size::new(100, 100))]
        );
        assert_eq!(host.scissor_pops, 1);

        // Флаги: A очищен, B получил HIDDENBYPARENT поверх GRAYED, C чист
        assert_eq!(v.items()[0].flags(), 0);
        assert_eq!(v.items()[1].flags(), 2 | QMF_HIDDENBYPARENT);
        assert_eq!(v.items()[2].flags(), 0);
        // Holder Draw внутри scissor: рисует только видимых
        assert_eq!(v.items()[0].draw_count, 1);
        assert_eq!(v.items()[1].draw_count, 0);
        assert_eq!(v.items()[2].draw_count, 1);
    }

    #[test]
    fn draw_without_stroke_no_rect_call() {
        let (mut v, mut host) = scrollable();
        v.draw(&mut host);
        assert!(host.rect_calls.is_empty());
        assert_eq!(host.events, vec!["nprintf", "push", "pop"]);
    }

    #[test]
    fn mouse_move_delegates_to_holder() {
        let (mut v, mut host) = scrollable();
        host.holder_mouse_move_result = false;
        assert!(!v.mouse_move(&mut host, 33, 44));
        assert_eq!(host.holder_mouse_move_calls, vec![(33, 44)]);
        assert!(v.MouseMove(&mut host, 1, 2) == false);
    }

    #[test]
    fn simple_host_key_down_only_mouse1() {
        let mut host = SimpleHost::default();
        assert!(!host.is_key_down(K_MOUSE1));
        host.mouse1_down = true;
        assert!(host.is_key_down(K_MOUSE1));
        assert!(!host.is_key_down(K_MWHEELDOWN));
    }

    /// Spy-пункт поверх BaseItemCore — проверка generic-ness ScrollItem.
    struct SpyItem {
        inner: BaseItemCore,
        vid_calls: usize,
    }

    impl ScrollItem for SpyItem {
        fn logical_position(&self) -> Point {
            self.inner.logical_position()
        }
        fn logical_size(&self) -> Size {
            self.inner.logical_size()
        }
        fn render_position(&self) -> Point {
            self.inner.render_position()
        }
        fn render_size(&self) -> Size {
            self.inner.render_size()
        }
        fn flags(&self) -> u32 {
            self.inner.flags()
        }
        fn set_flags(&mut self, f: u32) {
            self.inner.set_flags(f)
        }
        fn vid_init(&mut self, ctx: &CalcContext) {
            self.vid_calls += 1;
            self.inner.vid_init(ctx);
        }
        fn draw(&mut self) {
            self.inner.draw()
        }
    }

    #[test]
    fn generic_scroll_item_spy() {
        let mut host = SimpleHost::default();
        let mut v: ScrollView<SpyItem> = ScrollView::new();
        v.set_rect(0, 0, 100, 50);
        v.add_item(SpyItem {
            inner: BaseItemCore::new(Point::new(0, 0), Size::new(10, 200)),
            vid_calls: 0,
        });
        v.vid_init(&host);
        assert_eq!(v.items()[0].vid_calls, 1);
        v.key_down(&mut host, K_DOWNARROW);
        assert_eq!(v.scroll_pos(), 20);
        assert_eq!(v.items()[0].vid_calls, 2);
        assert_eq!(v.items()[0].inner.render_pos.y, -20);
        // Алиас под именем оригинала работает так же
        v.KeyDown(&mut host, K_UPARROW);
        assert_eq!(v.scroll_pos(), 0);
        assert_eq!(v.items()[0].vid_calls, 3);
    }

    #[test]
    fn scrollbar_fields_preserved_unused() {
        let mut v = ScrollView::<BaseItemCore>::new();
        assert_eq!(v.scroll_bar_position(), Point::new(0, 0));
        assert_eq!(v.scroll_bar_size(), Size::new(0, 0));
        assert!(!v.scroll_bar_sliding());
        v.set_scroll_bar_position(Point::new(95, 0));
        v.set_scroll_bar_size(Size::new(5, 100));
        v.set_scroll_bar_sliding(true);
        assert_eq!(v.scroll_bar_position(), Point::new(95, 0));
        assert_eq!(v.scroll_bar_size(), Size::new(5, 100));
        assert!(v.scroll_bar_sliding());
    }

    #[test]
    fn bound_and_isrange_primitives() {
        assert_eq!(bound(0, 5, 10), 5);
        assert_eq!(bound(0, -3, 10), 0);
        assert_eq!(bound(0, 15, 10), 10);
        assert_eq!(bound(0, 20, -40), -40); // min>max: макрос -> max
        assert!(isrange(0, 0, 10) && isrange(0, 10, 10));
        assert!(!isrange(0, -1, 10) && !isrange(0, 11, 10));
    }
}
