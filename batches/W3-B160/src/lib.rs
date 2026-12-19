//! Порт `mainui/controls/ProgressBar.{h,cpp}` (CMenuProgressBar) в Rust.
//!
//! Standalone: package `w3_b160`, edition 2021, ноль зависимостей.
//! Движок/UI/base-item — локальные `dedup`-типы и трейты ниже; логика
//! самого ProgressBar перенесена дословно (см. [`CMenuProgressBar`]).

// --- dedup: локальные типы зависимостей (координаты/цвет/cvar/base item) ---

/// dedup wave2: `Point`/`Size` — канон `xtypes` (Primitive.h). Локальный
/// `impl new` удалён: канонический `new` тождествен по сигнатуре (const fn).
pub use xtypes::{Point, Size};

/// dedup: `Color.h` `CColor` — ядро: `rgba`, `init`, `Set`/`SetDefault`/`IsOk`,
/// конверсия в `u32`. Байтовые врапперы `r/g/b/a` здесь не нужны и опущены.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CColor {
    pub rgba: u32,
    init: bool,
}

impl Default for CColor {
    fn default() -> Self {
        Self { rgba: 0, init: false }
    }
}

impl From<u32> for CColor {
    /// Ctor `CColor(unsigned int)`: `init = false`.
    fn from(rgba: u32) -> Self {
        Self { rgba, init: false }
    }
}

impl From<CColor> for u32 {
    fn from(c: CColor) -> u32 {
        c.rgba
    }
}

impl CColor {
    /// Ctor `CColor()`: `rgba = 0, init = false`.
    pub fn new() -> Self {
        Self::default()
    }
    /// Ctor `CColor(rgba_)`: `rgba = rgba_, init = false`.
    pub fn new_rgba(rgba_: u32) -> Self {
        Self::from(rgba_)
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
    pub fn as_u32(&self) -> u32 {
        self.rgba
    }
}

/// dedup: `common/cvardef.h` `cvar_t` (`struct cvar_s`) — поля, реально
/// читаемые ProgressBar и нужные реестру: `name`, `string`, `flags`, `value`.
/// Поле `next` (engine-owned список) опущено: связь — `Rc<RefCell<CvarT>>`
/// в трейтах ниже, а не сырой указатель.
#[derive(Debug, Clone, PartialEq)]
pub struct CvarT {
    pub name: String,
    pub string: String,
    pub flags: i32,
    pub value: f32,
}

impl CvarT {
    pub fn new(name: &str, string: &str, flags: i32, value: f32) -> Self {
        Self {
            name: name.to_owned(),
            string: string.to_owned(),
            flags,
            value,
        }
    }
}

/// dedup: минимальная база `BaseItem.h` `CMenuBaseItem` — только поля,
/// используемые ProgressBar: `m_scPos`, `m_scSize`, `colorBase`
/// (в C `m_sc*` protected, `colorBase` public; здесь поля pub для доступа
/// из [`CMenuProgressBar`], семантика та же).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MenuBaseItem {
    pub sc_pos: Point,
    pub sc_size: Size,
    pub color_base: CColor,
}

impl MenuBaseItem {
    pub fn new() -> Self {
        Self::default()
    }
    /// `GetRenderPosition()` из BaseItem.h.
    pub fn get_render_position(&self) -> Point {
        self.sc_pos
    }
    /// `GetRenderSize()` из BaseItem.h.
    pub fn get_render_size(&self) -> Size {
        self.sc_size
    }
    /// `SetRect(x, y, w, h)` из BaseItem.h (через `SetCoord`/`SetSize`).
    pub fn set_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.sc_pos = Point::new(x, y);
        self.sc_size = Size::new(w, h);
    }
}

/// Глобалы из `BaseMenu.cpp` (строки 73–74), используемые только в `Draw`.
pub const UI_INPUT_BG_COLOR: u32 = 0x8038_3838;
pub const UI_INPUT_FG_COLOR: u32 = 0xFF55_5555;

/// dedup: макрос `bound(min, x, max)` из common — дословно сравнениями,
/// не `clamp` (при NaN возвращает `x`, как макрос).
pub fn bound<T: PartialOrd + Copy>(min: T, x: T, max: T) -> T {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

// --- dedup: внешние движковые/UI вызовы за трейтами ---

/// dedup: `EngFuncs::CvarRegister(const char*, const char*, int)`.
/// Возвращает shared-handle на cvar (в C — `cvar_t*` движка).
/// `std::rc::Rc<RefCell<CvarT>>` — локальная замена сырого указателя.
pub trait EngFuncs {
    fn cvar_register(
        &mut self,
        name: &str,
        default_value: &str,
        flags: i32,
    ) -> Option<std::rc::Rc<std::cell::RefCell<CvarT>>>;
}

/// dedup: `UI_FillRect` / `UI_DrawRectangle` из `BaseMenu.h`.
pub trait UiDraw {
    /// `UI_FillRect(int x, int y, int w, int h, unsigned int color)`
    /// (inline-overload `(Point, Size, color)` раскрывается вызывающим).
    fn ui_fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32);
    /// `UI_DrawRectangle(Point, Size, unsigned int color)`
    /// (outlineWidth из `uiStatic` в C остаётся за реализацией трейта).
    fn ui_draw_rectangle(&mut self, pos: Point, size: Size, color: u32);
}

/// Записывающая реализация [`UiDraw`] для тестов и разбора команд draw.
#[derive(Debug, Default)]
pub struct RecordingUi {
    pub calls: Vec<DrawCmd>,
}

impl RecordingUi {
    pub fn new() -> Self {
        Self::default()
    }
}

impl UiDraw for RecordingUi {
    fn ui_fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.calls.push(DrawCmd::FillRect { x, y, w, h, color });
    }
    fn ui_draw_rectangle(&mut self, pos: Point, size: Size, color: u32) {
        self.calls.push(DrawCmd::DrawRectangle { pos, size, color });
    }
}

/// Одна UI-команда `Draw` в порядке вызовов C.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrawCmd {
    FillRect { x: i32, y: i32, w: i32, h: i32, color: u32 },
    DrawRectangle { pos: Point, size: Size, color: u32 },
}

// --- Порт ProgressBar.h/.cpp ---

/// `CMenuProgressBar : public CMenuBaseItem` (ProgressBar.h).
/// База — композиция [`MenuBaseItem`] вместо наследования.
#[derive(Debug, Clone)]
pub struct CMenuProgressBar {
    /// База CMenuBaseItem: `m_scPos`, `m_scSize`, `colorBase`.
    pub base: MenuBaseItem,
    min: f32,
    max: f32,
    value: f32,
    cvar: Option<std::rc::Rc<std::cell::RefCell<CvarT>>>,
}

impl Default for CMenuProgressBar {
    fn default() -> Self {
        Self::new()
    }
}

impl CMenuProgressBar {
    /// Ctor: `m_flMin = 0, m_flMax = 100, m_flValue = 0, m_pCvar = NULL`;
    /// база — `CMenuBaseItem()` по умолчанию.
    pub fn new() -> Self {
        Self {
            base: MenuBaseItem::new(),
            min: 0.0,
            max: 100.0,
            value: 0.0,
            cvar: None,
        }
    }

    /// `LinkCvar(const char *cvName, float flMin, float flMax)`:
    /// `m_pCvar = EngFuncs::CvarRegister(cvName, "0", 0)`, затем
    /// `m_flMax = flMax; m_flMin = flMin;` (порядок как в C).
    pub fn link_cvar(
        &mut self,
        cv_name: &str,
        fl_min: f32,
        fl_max: f32,
        eng: &mut dyn EngFuncs,
    ) {
        self.cvar = eng.cvar_register(cv_name, "0", 0);
        self.max = fl_max;
        self.min = fl_min;
    }

    /// `SetValue(float flValue)`: кламп в `[0, 1]` двумя сравнениями
    /// (`> 1.0f -> 1`, `< 0.0f -> 0`; NaN проходит как есть), затем
    /// `m_flValue = flValue; m_pCvar = NULL;`.
    pub fn set_value(&mut self, fl_value: f32) {
        let mut fl_value = fl_value;
        if fl_value > 1.0 {
            fl_value = 1.0;
        }
        if fl_value < 0.0 {
            fl_value = 0.0;
        }
        self.value = fl_value;
        self.cvar = None;
    }

    /// Значение, рисуемое в `Draw`: при связанном cvar —
    /// `bound(min, cvar->value, max)`, нормированное
    /// `(p - min) / (max - min)` (деление как в C, в т.ч. `/0`);
    /// иначе — `m_flValue`.
    pub fn progress(&self) -> f32 {
        if let Some(cvar) = &self.cvar {
            let p = bound(self.min, cvar.borrow().value, self.max);
            (p - self.min) / (self.max - self.min)
        } else {
            self.value
        }
    }

    /// Команды `Draw` в порядке C: фон `uiInputBgColor`, полоса
    /// шириной `m_scSize.w * flProgress` (в C `int * float -> float`,
    /// затем в параметры `int` — усечение) цветом `colorBase`, рамка
    /// `uiInputFgColor`.
    pub fn draw_commands(&self) -> Vec<DrawCmd> {
        let fl_progress = self.progress();
        vec![
            // draw the background
            DrawCmd::FillRect {
                x: self.base.sc_pos.x,
                y: self.base.sc_pos.y,
                w: self.base.sc_size.w,
                h: self.base.sc_size.h,
                color: UI_INPUT_BG_COLOR,
            },
            DrawCmd::FillRect {
                x: self.base.sc_pos.x,
                y: self.base.sc_pos.y,
                w: (self.base.sc_size.w as f32 * fl_progress) as i32,
                h: self.base.sc_size.h,
                color: self.base.color_base.as_u32(),
            },
            // draw the rectangle
            DrawCmd::DrawRectangle {
                pos: self.base.sc_pos,
                size: self.base.sc_size,
                color: UI_INPUT_FG_COLOR,
            },
        ]
    }

    /// `Draw(void)`: те же команды через [`UiDraw`]
    /// (background → полоса → rectangle).
    pub fn draw(&self, ui: &mut dyn UiDraw) {
        for cmd in self.draw_commands() {
            match cmd {
                DrawCmd::FillRect { x, y, w, h, color } => ui.ui_fill_rect(x, y, w, h, color),
                DrawCmd::DrawRectangle { pos, size, color } => {
                    ui.ui_draw_rectangle(pos, size, color)
                }
            }
        }
    }

    // --- доступы к приватным полям C (m_flMin/m_flMax/m_flValue/m_pCvar) ---

    pub fn min(&self) -> f32 {
        self.min
    }
    pub fn max(&self) -> f32 {
        self.max
    }
    pub fn value(&self) -> f32 {
        self.value
    }
    /// Есть ли связанный cvar (`m_pCvar != NULL`).
    pub fn has_cvar(&self) -> bool {
        self.cvar.is_some()
    }
    /// Handle связанного cvar, если он есть.
    pub fn cvar(&self) -> Option<std::rc::Rc<std::cell::RefCell<CvarT>>> {
        self.cvar.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    /// Тестовый движок: реестр cvar по имени, как EngFuncs::CvarRegister.
    #[derive(Default)]
    struct TestEng {
        vars: HashMap<String, Rc<RefCell<CvarT>>>,
        calls: Vec<(String, String, i32)>,
    }

    impl EngFuncs for TestEng {
        fn cvar_register(
            &mut self,
            name: &str,
            default_value: &str,
            flags: i32,
        ) -> Option<Rc<RefCell<CvarT>>> {
            self.calls.push((name.to_owned(), default_value.to_owned(), flags));
            if let Some(v) = self.vars.get(name) {
                return Some(v.clone());
            }
            let value: f32 = default_value.parse().unwrap_or(0.0);
            let v = Rc::new(RefCell::new(CvarT::new(name, default_value, flags, value)));
            self.vars.insert(name.to_owned(), v.clone());
            Some(v)
        }
    }

    fn bar() -> CMenuProgressBar {
        let mut b = CMenuProgressBar::new();
        b.base.set_rect(10, 20, 200, 30);
        b.base.color_base = CColor::new_rgba(0xFF00_00FF);
        b
    }

    #[test]
    fn ctor_defaults() {
        let b = CMenuProgressBar::new();
        assert_eq!(b.min(), 0.0);
        assert_eq!(b.max(), 100.0);
        assert_eq!(b.value(), 0.0);
        assert!(!b.has_cvar());
        assert_eq!(b.progress(), 0.0);
    }

    #[test]
    fn set_value_clamps_and_clears_cvar() {
        let mut eng = TestEng::default();
        let mut b = bar();
        b.link_cvar("sv_x", 0.0, 10.0, &mut eng);
        assert!(b.has_cvar());

        b.set_value(1.5);
        assert_eq!(b.value(), 1.0);
        assert!(!b.has_cvar()); // m_pCvar = NULL

        b.set_value(-0.25);
        assert_eq!(b.value(), 0.0);
        b.set_value(0.25);
        assert_eq!(b.value(), 0.25);
        // NaN: оба сравнения ложны, значение проходит как в C.
        b.set_value(f32::NAN);
        assert!(b.value().is_nan());
    }

    #[test]
    fn link_cvar_registers_default_0_and_sets_range() {
        let mut eng = TestEng::default();
        let mut b = bar();
        b.link_cvar("cl_rate", 100.0, 200.0, &mut eng);
        assert_eq!(eng.calls, vec![("cl_rate".to_owned(), "0".to_owned(), 0)]);
        assert_eq!((b.min(), b.max()), (100.0, 200.0));

        // cvar = 150 при [100, 200] -> 0.5
        b.cvar().unwrap().borrow_mut().value = 150.0;
        assert_eq!(b.progress(), 0.5);
        // bound: ниже min -> 0, выше max -> 1
        b.cvar().unwrap().borrow_mut().value = 50.0;
        assert_eq!(b.progress(), 0.0);
        b.cvar().unwrap().borrow_mut().value = 999.0;
        assert_eq!(b.progress(), 1.0);
    }

    #[test]
    fn draw_background_bar_rectangle_exact() {
        let mut b = bar();
        b.set_value(0.25);
        assert_eq!(
            b.draw_commands(),
            vec![
                DrawCmd::FillRect { x: 10, y: 20, w: 200, h: 30, color: UI_INPUT_BG_COLOR },
                DrawCmd::FillRect { x: 10, y: 20, w: 50, h: 30, color: 0xFF00_00FF },
                DrawCmd::DrawRectangle {
                    pos: Point::new(10, 20),
                    size: Size::new(200, 30),
                    color: UI_INPUT_FG_COLOR,
                },
            ]
        );
        // Через трейт — тот же порядок.
        let mut ui = RecordingUi::new();
        b.draw(&mut ui);
        assert_eq!(ui.calls, b.draw_commands());
    }

    #[test]
    fn draw_width_truncates_like_c_int_conversion() {
        let mut b = bar();
        b.base.set_rect(0, 0, 101, 10);
        b.set_value(0.5); // 101 * 0.5 = 50.5 -> 50
        let cmds = b.draw_commands();
        assert_eq!(cmds[1], DrawCmd::FillRect { x: 0, y: 0, w: 50, h: 10, color: 0xFF00_00FF });
    }

    #[test]
    fn colors_match_basemenu_cpp() {
        assert_eq!(UI_INPUT_BG_COLOR, 0x8038_3838);
        assert_eq!(UI_INPUT_FG_COLOR, 0xFF55_5555);
    }

    #[test]
    fn cvar_progress_div_zero_is_nan_like_c() {
        let mut eng = TestEng::default();
        let mut b = bar();
        b.link_cvar("x", 5.0, 5.0, &mut eng);
        b.cvar().unwrap().borrow_mut().value = 5.0;
        assert!(b.progress().is_nan()); // (5-5)/(5-5) в C и Rust: NaN
    }
}
