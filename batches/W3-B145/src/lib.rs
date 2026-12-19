//! Порт `xash3d/mainui/WindowSystem.h` (61 строка) +
//! `WindowSystem.cpp` (345 строк) — `CWindowStack`, стек меню-окон.
//!
//! Соответствие C++ -> Rust:
//! - `CWindowStack` -> [`WindowStack<W>`]; `CUtlLinkedList<CMenuBaseWindow*>`
//!   -> `Vec<WindowRef<W>>` (`Rc<RefCell<W>>` = не-владеющий указатель C++,
//!   только разделяемый), `active: int` (+ `InvalidIndex`) ->
//!   `active: Option<usize>` (позиция в Vec).
//! - Методы сохраняют имена C++ в snake_case: `Current`->[`WindowStack::current`],
//!   `IsActive`->`is_active`, `Count`->`count`, `Clean`->`clean`,
//!   `Add`->`add`, `Remove`->`remove`, `IsVisible`->`is_visible`,
//!   `VidInit`->`vid_init`, `Update`->`update`, `KeyUpEvent`->`key_up_event`,
//!   `KeyDownEvent`->`key_down_event`, `CharEvent`->`char_event`,
//!   `MouseEvent`->`mouse_event`, `InputMethodResized`->`input_method_resized`.
//! - `CMenuBaseWindow` (и унаследованные `CMenuItemsHolder`/`CMenuBaseItem`
//!   методы, дёргаемые отсюда) -> локальный трейт [`MenuWindow`] (dedup,
//!   см. SUMMARY.md). Поле `eTransitionType` -> `transition()`, enum
//!   `EAnimation` -> [`Animation`], `iFlags` -> `i_flags()`/`i_flags_mut()`
//!   с битами [`QMF_CLOSING`]/[`QMF_HIDDEN`], `szName` -> `sz_name()`.
//! - Сравнение `this == &uiStatic.menu` -> поле `is_main_menu`
//!   ([`WindowStack::new_main_menu`]); остальные обращения к `uiStatic`
//!   (`firstDraw`, `enterSound`, `m_fDemosPlayed`, `m_iOldMenuDepth`) —
//!   срез [`UiStaticSlice`], передаётся параметром в `add`/`remove`.
//! - Движок/глобалки (`EngFuncs::KEY_SetDest`, `ClientCmd`, `gpGlobals->time`,
//!   `CL_IsActive`, `UI_CloseMenu`, cvar `ui_show_window_stack`,
//!   `Con_DPrintf`, `Con_NXPrintf`/`con_nprint_t`) -> трейт
//!   [`WindowSystemEnv`] (dedup) + [`NoopEnv`].
//! - `Rect`/`Point`/`Size` — минимальные dedup-копии из `Primitive.h`
//!   (`Rect::IsInside` нужен region-тесту в `Update`).
//!
//! Логика `Update`/`Add`/`Remove`/`VidInit` перенесена дословно, включая
//! квирки оригинала (см. комментарии у методов): закрытие только флагом
//! `QMF_CLOSING` с физическим удалением в `Update`, повторный
//! `DrawAnimation` окном `ANIM_OUT` на ход ниже по draw-list, сохранение
//! курсора в `VidInit` только при `calledOnce` и валидных индексах.

use std::cell::RefCell;
use std::rc::Rc;

// ---------------------------------------------------------------------------
// dedup: минимальные типы из Primitive.h / EventSystem.h.
// При интеграции заменить общими типами каркаса (один канонический
// Point/Size/Rect на всё дерево), здесь — локальные копии.
// ---------------------------------------------------------------------------

/// `QMF_CLOSING = BIT(29)` (`Primitive.h:67`).
pub const QMF_CLOSING: u32 = 1u32 << 29;
/// `QMF_HIDDEN = BIT(31)` (`Primitive.h:69`).
pub const QMF_HIDDEN: u32 = 1u32 << 31;

/// `enum menuEvent_e::QM_IMRESIZED` (`EventSystem.h:67-75`, значение 6).
pub const QM_IMRESIZED: i32 = 6;

// dedup wave2: canonical xtypes types (`Primitive.h:111-117,154-157`).
pub use xtypes::{Point, Rect, Size};

/// `Rect::IsInside(b)` (`Primitive.h:201-212`): `outer` полностью содержит
/// `inner` (включительно по краям); арифметика wrapping, как в C. Локальный
/// хелпер вместо бывшего inherent `Rect::is_inside(&Rect)`: у канона
/// `Rect::is_inside` принимает `Point`, а конструктор `new(pt, sz)` заменён
/// на `from_point_size(pt, sz)`.
pub fn rect_contains(outer: &Rect, inner: &Rect) -> bool {
    let r1x = outer.pt.x.wrapping_add(outer.sz.w);
    let r1y = outer.pt.y.wrapping_add(outer.sz.h);
    let r2x = inner.pt.x.wrapping_add(inner.sz.w);
    let r2y = inner.pt.y.wrapping_add(inner.sz.h);
    inner.pt.x >= outer.pt.x && r2x <= r1x && inner.pt.y >= outer.pt.y && r2y <= r1y
}

/// `enum { KEY_CONSOLE = 0, KEY_GAME, KEY_MENU }` (`Primitive.h:45-50`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum KeyDest {
    Console = 0,
    Game = 1,
    Menu = 2,
}

/// `CMenuBaseWindow::EAnimation` (`BaseWindow.h:42-47`); порядок значений
/// значим: в `Update` сравнивается `eTransitionType > ANIM_OUT`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum Animation {
    #[default]
    AnimNo = 0,
    AnimOut = 1,
    AnimIn = 2,
}

// ---------------------------------------------------------------------------
// dedup: трейт окна (CMenuBaseWindow + используемая часть наследников).
// Реальный класс живёт в controls/BaseWindow.h(+ItemsHolder.h/BaseItem.h);
// при интеграции этот трейт заменить связкой с настоящим типом окна.
// ---------------------------------------------------------------------------

/// Элемент под курсором окна (`CMenuBaseItem*` из `ItemAtCursor()`).
pub trait MenuItem {
    /// `CMenuBaseItem::_Event(int)` (`BaseItem.h:190`).
    fn event(&mut self, ev: i32);
}

/// Поверхность `CMenuBaseWindow`, вызываемая из `WindowSystem.cpp`.
pub trait MenuWindow {
    /// `iFlags` (`BaseItem.h:164`).
    fn i_flags(&self) -> u32;
    fn i_flags_mut(&mut self) -> &mut u32;

    /// `eTransitionType` (`BaseWindow.h:84`).
    fn transition(&self) -> Animation;
    fn transition_mut(&mut self) -> &mut Animation;

    /// `EnableTransition(type)` (`BaseWindow.cpp:182-185`): в оригинале
    /// также ставит `m_iTransitionStartTime = uiStatic.realTime` — это
    /// забота конкретной реализации, дефолт только выставляет тип.
    fn enable_transition(&mut self, ty: Animation) {
        *self.transition_mut() = ty;
    }

    /// `DisableTransition()` (`BaseWindow.h:65`): `eTransitionType = ANIM_NO`.
    fn disable_transition(&mut self) {
        *self.transition_mut() = Animation::AnimNo;
    }

    /// `szName` (`BaseItem.h:170`) — для отладочной печати стека.
    fn sz_name(&self) -> &str;

    /// `IsRoot()` (`BaseWindow.h:57`), по умолчанию `false`.
    fn is_root(&self) -> bool {
        false
    }

    /// `IsMaximized()` (`BaseWindow.h:67-75`): в оригинале считается от
    /// `gpGlobals->scrWidth/scrHeight` и `QMF_HIDDEN`; здесь — готовая проверка.
    fn is_maximized(&self) -> bool;

    /// `GetRenderPosition()` (`BaseItem.h:147`).
    fn render_position(&self) -> Point;
    /// `GetRenderSize()` (`BaseItem.h:148`).
    fn render_size(&self) -> Size;

    /// `VidInit()` (`BaseItem.h:38`).
    fn vid_init(&mut self);
    /// `Reload()` (`BaseItem.h:42`).
    fn reload(&mut self);

    /// `GetCursor()` (`ItemsHolder.h:71`).
    fn get_cursor(&self) -> i32;
    /// `GetCursorPrev()` (`ItemsHolder.h:72`).
    fn get_cursor_prev(&self) -> i32;
    /// `ItemCount()` (`ItemsHolder.h:73`).
    fn item_count(&self) -> i32;
    /// `SetCursor(newCursor, notify)` (`ItemsHolder.h:51`).
    fn set_cursor(&mut self, new_cursor: i32, notify: bool);

    /// `Think()` (`BaseItem.h:53`).
    fn think(&mut self);
    /// `Draw()` (`BaseItem.h:50`).
    fn draw(&mut self);
    /// `DrawAnimation()` (`BaseWindow.h:54`): `false` — анимация ещё идёт,
    /// `true` — закончена (стек вызовет `DisableTransition`).
    fn draw_animation(&mut self) -> bool;

    /// `KeyUp(int)` (`BaseItem.h:46`); результат стеком отбрасывается.
    fn key_up(&mut self, key: i32) -> bool;
    /// `KeyDown(int)` (`BaseItem.h:47`).
    fn key_down(&mut self, key: i32) -> bool;
    /// `Char(int)` (`BaseItem.h:56`).
    fn char_event(&mut self, key: i32);
    /// `MouseMove(x, y)` (`ItemsHolder.h:42`).
    fn mouse_move(&mut self, x: i32, y: i32) -> bool;

    /// `ItemAtCursor()` (`ItemsHolder.h:57`).
    fn item_at_cursor(&mut self) -> Option<&mut dyn MenuItem>;
}

/// Разделяемая ссылка на окно, аналог `CMenuBaseWindow*` в стеке.
pub type WindowRef<W> = Rc<RefCell<W>>;

// ---------------------------------------------------------------------------
// dedup: окружение движка + срез uiStatic.
// ---------------------------------------------------------------------------

/// Движковые вызовы и глобалки, нужные `WindowSystem.cpp`.
pub trait WindowSystemEnv {
    /// `gpGlobals->time`.
    fn time(&self) -> f32;
    /// `EngFuncs::KEY_SetDest(dest)`.
    fn key_set_dest(&mut self, dest: KeyDest);
    /// `CL_IsActive()` (`enginecallback_menu.h:302`).
    fn client_is_active(&self) -> bool;
    /// `UI_CloseMenu()` (`BaseMenu.cpp:612`).
    fn close_menu(&mut self);
    /// `EngFuncs::ClientCmd(immediate, cmd)`; в коде — `ClientCmd(FALSE, "demos\n")`.
    fn client_cmd(&mut self, immediate: bool, cmd: &str);
    /// `Con_DPrintf(fmt)` — только для ветки «окно не в стеке» в `Remove`.
    fn con_dprintf(&mut self, message: &str);
    /// `ui_show_window_stack && ui_show_window_stack->value` (`WindowSystem.cpp:183`).
    fn show_window_stack(&self) -> bool;
    /// `Con_NXPrintf(&con, ...)` с полями `con_nprint_t`
    /// (`index`, `time_to_live`, `color`): заголовок `"Stack:\n"` и строки окон.
    fn con_nx_printf(&mut self, index: i32, time_to_live: f32, color: [f32; 3], message: &str);
}

/// Пустое окружение: только логика стека, без движка и отладочной печати.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopEnv;

impl WindowSystemEnv for NoopEnv {
    fn time(&self) -> f32 {
        0.0
    }
    fn key_set_dest(&mut self, _dest: KeyDest) {}
    fn client_is_active(&self) -> bool {
        false
    }
    fn close_menu(&mut self) {}
    fn client_cmd(&mut self, _immediate: bool, _cmd: &str) {}
    fn con_dprintf(&mut self, _message: &str) {}
    fn show_window_stack(&self) -> bool {
        false
    }
    fn con_nx_printf(&mut self, _index: i32, _time_to_live: f32, _color: [f32; 3], _message: &str) {}
}

/// Срез `uiStatic` (`BaseMenu.h:75-119`), трогаемый только этим файлом.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiStaticSlice {
    /// `m_fDemosPlayed` (`BaseMenu.h:92`).
    pub demos_played: bool,
    /// `m_iOldMenuDepth` (`BaseMenu.h:94`).
    pub old_menu_depth: i32,
    /// `firstDraw` (`BaseMenu.h:103`, `int`, в коде присваивается `true`).
    pub first_draw: i32,
    /// `enterSound` (`BaseMenu.h:104`).
    pub enter_sound: f32,
}

// ---------------------------------------------------------------------------
// CWindowStack
// ---------------------------------------------------------------------------

/// `class CWindowStack` (`WindowSystem.h:24-59`).
///
/// `CUtlLinkedList`: индексы там — стабильные id элементов, а не позиции;
/// здесь позиция в `Vec`, поэтому при физическом удалении в `update`
/// `active` сдвигается на число удалённых ниже него (эквивалент стабильного
/// id: `current()` до и после удаления указывает то же окно).
#[derive(Debug)]
pub struct WindowStack<W: MenuWindow> {
    stack: Vec<WindowRef<W>>,
    active: Option<usize>,
    /// `this == &uiStatic.menu` — стек главного меню (не клиентских окон).
    is_main_menu: bool,
}

impl<W: MenuWindow> Default for WindowStack<W> {
    fn default() -> Self {
        Self::new()
    }
}

impl<W: MenuWindow> WindowStack<W> {
    /// Обычный стек (для `uiStatic.client` и прочих).
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            active: None,
            is_main_menu: false,
        }
    }

    /// Стек главного меню (`uiStatic.menu`): включает main-menu хаки в
    /// `add`/`remove`.
    pub fn new_main_menu() -> Self {
        Self {
            is_main_menu: true,
            ..Self::new()
        }
    }

    /// `this == &uiStatic.menu`.
    pub const fn is_main_menu(&self) -> bool {
        self.is_main_menu
    }

    /// Текущий индекс активного окна (в C++ поле `active` приватное;
    /// геттер добавлен для интеграции/тестов).
    pub const fn active_index(&self) -> Option<usize> {
        self.active
    }

    /// `Current()` (`WindowSystem.h:33-34`).
    pub fn current(&self) -> Option<WindowRef<W>> {
        self.active.and_then(|i| self.stack.get(i).cloned())
    }

    /// `IsActive()` (`WindowSystem.h:36`): стек не пуст.
    pub fn is_active(&self) -> bool {
        !self.stack.is_empty()
    }

    /// `Count()` (`WindowSystem.h:37`).
    pub fn count(&self) -> i32 {
        self.stack.len() as i32
    }

    /// `Clean()` (`WindowSystem.h:38-42`).
    pub fn clean(&mut self) {
        self.stack.clear();
        self.active = None;
    }

    /// Все окна стека снизу вверх (конвенция геттера, в C++ поле приватно).
    pub fn windows(&self) -> &[WindowRef<W>] {
        &self.stack
    }

    fn find(&self, menu: &WindowRef<W>) -> Option<usize> {
        self.stack.iter().position(|w| Rc::ptr_eq(w, menu))
    }

    /// `Add(menu)` (`WindowSystem.cpp:229-263`).
    pub fn add(&mut self, menu: WindowRef<W>, env: &mut dyn WindowSystemEnv, ui: &mut UiStaticSlice) {
        // menu == Current() -> return (до проверки root-анимации).
        if let Some(cur) = self.current() {
            if Rc::ptr_eq(&cur, &menu) {
                return;
            }
        }

        if let Some(i) = self.active {
            if let Some(cur) = self.stack.get(i).cloned() {
                let both_root = cur.borrow().is_root() && menu.borrow().is_root();
                if both_root {
                    cur.borrow_mut().enable_transition(Animation::AnimOut);
                }
            }
        }

        // Уже в стеке: просто сделать активным и снять QMF_CLOSING.
        if let Some(i) = self.find(&menu) {
            self.active = Some(i);
            *menu.borrow_mut().i_flags_mut() &= !QMF_CLOSING;
            return;
        }

        self.active = Some(self.stack.len());
        self.stack.push(menu.clone());
        *menu.borrow_mut().i_flags_mut() &= !QMF_CLOSING;

        if self.is_main_menu {
            ui.first_draw = 1;
            ui.enter_sound = env.time() + 0.15;
            env.key_set_dest(KeyDest::Menu);
        }
    }

    /// `Remove(menu)` (`WindowSystem.cpp:265-316`).
    ///
    /// Окно физически не удаляется: ставится `QMF_CLOSING`, активным
    /// становится верхнее не-закрывающееся окно; выметёт его `update`.
    pub fn remove(&mut self, menu: WindowRef<W>, env: &mut dyn WindowSystemEnv, ui: &mut UiStaticSlice) {
        if self.find(&menu).is_none() {
            // В C++ после Con_DPrintf выполнения не прерывается.
            env.con_dprintf("CWindowStack::Remove: can't remove not opened window");
        }

        // main menu can't close last menu
        let min: i32 = if self.is_main_menu { 1 } else { 0 };

        if self.count() > min {
            *menu.borrow_mut().i_flags_mut() |= QMF_CLOSING;

            for i in (0..self.stack.len()).rev() {
                let win = self.stack[i].clone();
                if win.borrow().i_flags() & QMF_CLOSING == 0 {
                    self.active = Some(i);
                    let both_root = win.borrow().is_root() && menu.borrow().is_root();
                    if both_root {
                        win.borrow_mut().enable_transition(Animation::AnimIn);
                    }
                    break;
                }
            }
        } else if env.client_is_active() {
            env.close_menu();
        } else {
            env.key_set_dest(KeyDest::Console);
        }

        // hacks for demos and some environments where we can't play them on background
        if self.is_main_menu
            && ui.demos_played
            && ui.old_menu_depth == self.count() - 1
        {
            env.client_cmd(false, "demos\n");
            ui.demos_played = false;
            ui.old_menu_depth = 0;
        }
    }

    /// `IsVisible(menu)` (`WindowSystem.cpp:61-74`): текущее окно видимо
    /// всегда (даже с `QMF_HIDDEN`), иначе — не скрытое и присутствующее в стеке.
    pub fn is_visible(&self, menu: &WindowRef<W>) -> bool {
        if let Some(cur) = self.current() {
            if Rc::ptr_eq(&cur, menu) {
                return true;
            }
        }

        if menu.borrow().i_flags() & QMF_HIDDEN != 0 {
            return false;
        }

        self.find(menu).is_some()
    }

    /// `VidInit(firstTime)` (`WindowSystem.cpp:21-59`).
    pub fn vid_init(&mut self, called_once: bool) {
        let windows = self.stack.clone();
        for item in &windows {
            // HACKHACK: save cursor values... (комментарий оригинала)
            let (valid, cursor, cursor_prev) = {
                let w = item.borrow();
                let valid = called_once
                    && w.get_cursor() > 0
                    && w.get_cursor() < w.item_count()
                    && w.get_cursor_prev() > 0
                    && w.get_cursor_prev() < w.item_count();
                (valid, w.get_cursor(), w.get_cursor_prev())
            };

            item.borrow_mut().vid_init();
            item.borrow_mut().reload();

            if valid {
                // don't notify menu widget about cursor changes
                item.borrow_mut().set_cursor(cursor_prev, false);
                item.borrow_mut().set_cursor(cursor, false);
            }
        }
    }

    /// `Update()` (`WindowSystem.cpp:76-227`): think всем, сборка draw-list
    /// снизу вверх с region-тестом, снос закрывающихся, отрисовка задом
    /// наперёд (активное окно — последним из добавленных, посему первым
    /// в обратном проходе), опциональная отладочная печать стека.
    pub fn update(&mut self, env: &mut dyn WindowSystemEnv) {
        if !self.is_active() {
            return;
        }
        // В C++ Current()->IsMaximized() без null-проверки: при непустом
        // стеке active валиден по инварианту Add/Remove; здесь — мягкий выход.
        let Some(current) = self.current() else {
            return;
        };

        let mut draw_list: Vec<WindowRef<W>> = Vec::with_capacity(16);
        let mut remove_list: Vec<usize> = Vec::with_capacity(16);

        let mut stop = current.borrow().is_maximized();

        // always add current window
        draw_list.push(current);

        for i in (0..self.stack.len()).rev() {
            let win = self.stack[i].clone();

            win.borrow_mut().think(); // any window must think

            if self.active == Some(i) {
                continue; // will be added last
            }

            if win.borrow().transition() != Animation::AnimNo {
                draw_list.push(win);
                continue;
            }

            if win.borrow().i_flags() & QMF_CLOSING != 0 {
                // it's better to not change stack while we traverse it
                *win.borrow_mut().i_flags_mut() &= !QMF_CLOSING;
                remove_list.push(i);
                continue;
            }

            // minimized windows
            if win.borrow().i_flags() & QMF_HIDDEN != 0 {
                continue;
            }

            if stop {
                // we don't need to search windows to draw
                continue;
            }

            // maximized, no need to go further anymore,
            // but we need to check for closing windows, so don't break
            if win.borrow().is_maximized() {
                stop = true;
            } else {
                // start region test: окно целиком внутри уже нарисованного
                // (неанимированного) — рисовать не нужно.
                let window = Rect::from_point_size(win.borrow().render_position(), win.borrow().render_size());
                let mut inside = false;

                for drawn in draw_list.iter() {
                    if drawn.borrow().transition() != Animation::AnimNo {
                        continue; // skip animating window
                    }
                    let drawn_window =
                        Rect::from_point_size(drawn.borrow().render_position(), drawn.borrow().render_size());
                    if rect_contains(&drawn_window, &window) {
                        inside = true;
                    }
                }

                if inside {
                    continue;
                }
            }

            // add to draw list
            draw_list.push(win);
        }

        // Индексы в remove_list идут в убывающем порядке обхода, поэтому
        // удаление по позициям не сдвигает ещё не удалённые индексы.
        for &idx in &remove_list {
            self.stack.remove(idx);
            if let Some(a) = self.active {
                if idx < a {
                    self.active = Some(a - 1);
                }
            }
        }

        // FOR_EACH_VEC_BACK(drawList)
        for k in (0..draw_list.len()).rev() {
            let window = draw_list[k].clone();

            if window.borrow().transition() > Animation::AnimOut {
                if window.borrow_mut().draw_animation() {
                    window.borrow_mut().disable_transition();
                }
            }

            if window.borrow().transition() == Animation::AnimNo {
                window.borrow_mut().draw();
            }

            if k != draw_list.len() - 1 {
                let next = draw_list[k + 1].clone();
                if next.borrow().transition() == Animation::AnimOut {
                    if next.borrow_mut().draw_animation() {
                        next.borrow_mut().disable_transition();
                    }
                }
            }
        }

        if env.show_window_stack() {
            let mut index: i32 = 0;
            let time_to_live = 0.1f32;
            let mut color = [1.0f32, 1.0f32, 1.0f32];

            env.con_nx_printf(index, time_to_live, color, "Stack:\n");

            for (l, win) in self.stack.iter().enumerate() {
                index += 1;
                if self.active == Some(l) {
                    color = [0.0, 1.0, 0.0];
                } else if win.borrow().i_flags() & QMF_CLOSING != 0 {
                    // bloody :)
                    color = [1.0, 0.0, 0.0];
                } else {
                    color = [1.0, 1.0, 1.0];
                }

                let visible = if draw_list.iter().any(|w| Rc::ptr_eq(w, win)) {
                    '+'
                } else {
                    '-'
                };

                let text = {
                    let w = win.borrow();
                    if w.is_root() {
                        format!("{} {:p} - {}\n", visible, Rc::as_ptr(win), w.sz_name())
                    } else {
                        format!("{}     {:p} - {}\n", visible, Rc::as_ptr(win), w.sz_name())
                    }
                };
                env.con_nx_printf(index, time_to_live, color, &text);
            }
        }
    }

    /// `InputMethodResized()` (`WindowSystem.cpp:318-324`).
    pub fn input_method_resized(&mut self) {
        if let Some(cur) = self.current() {
            let mut w = cur.borrow_mut();
            if let Some(item) = w.item_at_cursor() {
                item.event(QM_IMRESIZED);
            }
        }
    }

    /// `KeyUpEvent(key)` (`WindowSystem.cpp:326-329`).
    pub fn key_up_event(&mut self, key: i32) {
        if let Some(cur) = self.current() {
            cur.borrow_mut().key_up(key);
        }
    }

    /// `KeyDownEvent(key)` (`WindowSystem.cpp:331-334`).
    pub fn key_down_event(&mut self, key: i32) {
        if let Some(cur) = self.current() {
            cur.borrow_mut().key_down(key);
        }
    }

    /// `CharEvent(ch)` (`WindowSystem.cpp:336-339`).
    pub fn char_event(&mut self, ch: i32) {
        if let Some(cur) = self.current() {
            cur.borrow_mut().char_event(ch);
        }
    }

    /// `MouseEvent(x, y)` (`WindowSystem.cpp:341-344`).
    pub fn mouse_event(&mut self, x: i32, y: i32) {
        if let Some(cur) = self.current() {
            cur.borrow_mut().mouse_move(x, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- моки ---------------------------------------------------------------

    #[derive(Debug, Default)]
    struct MockItem {
        events: Vec<i32>,
    }

    impl MenuItem for MockItem {
        fn event(&mut self, ev: i32) {
            self.events.push(ev);
        }
    }

    #[derive(Debug)]
    struct MockWindow {
        name: String,
        flags: u32,
        transition: Animation,
        root: bool,
        maximized: bool,
        pos: Point,
        size: Size,
        cursor: i32,
        cursor_prev: i32,
        items: i32,
        anim_finished: bool,
        cursor_item: Option<MockItem>,
        log: Vec<String>,
    }

    impl MockWindow {
        fn new(name: &str) -> Self {
            Self {
                name: name.to_string(),
                flags: 0,
                transition: Animation::AnimNo,
                root: false,
                maximized: false,
                pos: Point::new(0, 0),
                size: Size::new(0, 0),
                cursor: 0,
                cursor_prev: 0,
                items: 0,
                anim_finished: true,
                cursor_item: None,
                log: Vec::new(),
            }
        }
        fn count(&self, prefix: &str) -> usize {
            // Точное совпадение или префикс с ':' (параметризованные записи
            // вида "set_cursor:1:false"): иначе "draw" матчило бы и
            // "draw_animation", чего в C++-семантике Draw()/DrawAnimation()
            // быть не должно.
            self.log
                .iter()
                .filter(|s| {
                    s.as_str() == prefix
                        || s.strip_prefix(prefix).is_some_and(|rest| rest.starts_with(':'))
                })
                .count()
        }
    }

    impl MenuWindow for MockWindow {
        fn i_flags(&self) -> u32 {
            self.flags
        }
        fn i_flags_mut(&mut self) -> &mut u32 {
            &mut self.flags
        }
        fn transition(&self) -> Animation {
            self.transition
        }
        fn transition_mut(&mut self) -> &mut Animation {
            &mut self.transition
        }
        fn sz_name(&self) -> &str {
            &self.name
        }
        fn is_root(&self) -> bool {
            self.root
        }
        fn is_maximized(&self) -> bool {
            self.maximized
        }
        fn render_position(&self) -> Point {
            self.pos
        }
        fn render_size(&self) -> Size {
            self.size
        }
        fn vid_init(&mut self) {
            self.log.push("vid_init".to_string());
            // Тестовый мок: сбрасывает курсор, чтобы было видно восстановление.
            self.cursor = 0;
            self.cursor_prev = 0;
        }
        fn reload(&mut self) {
            self.log.push("reload".to_string());
        }
        fn get_cursor(&self) -> i32 {
            self.cursor
        }
        fn get_cursor_prev(&self) -> i32 {
            self.cursor_prev
        }
        fn item_count(&self) -> i32 {
            self.items
        }
        fn set_cursor(&mut self, new_cursor: i32, notify: bool) {
            self.log.push(format!("set_cursor:{}:{}", new_cursor, notify));
            self.cursor = new_cursor;
        }
        fn think(&mut self) {
            self.log.push("think".to_string());
        }
        fn draw(&mut self) {
            self.log.push("draw".to_string());
        }
        fn draw_animation(&mut self) -> bool {
            self.log.push("draw_animation".to_string());
            self.anim_finished
        }
        fn key_up(&mut self, key: i32) -> bool {
            self.log.push(format!("key_up:{}", key));
            true
        }
        fn key_down(&mut self, key: i32) -> bool {
            self.log.push(format!("key_down:{}", key));
            true
        }
        fn char_event(&mut self, key: i32) {
            self.log.push(format!("char:{}", key));
        }
        fn mouse_move(&mut self, x: i32, y: i32) -> bool {
            self.log.push(format!("mouse:{}:{}", x, y));
            true
        }
        fn item_at_cursor(&mut self) -> Option<&mut dyn MenuItem> {
            self.cursor_item
                .as_mut()
                .map(|i| i as &mut dyn MenuItem)
        }
    }

    #[derive(Debug, Default)]
    struct MockEnv {
        time: f32,
        is_active: bool,
        show_stack: bool,
        dests: Vec<KeyDest>,
        close_calls: usize,
        cmds: Vec<(bool, String)>,
        dprintfs: Vec<String>,
        nprints: Vec<(i32, f32, [f32; 3], String)>,
    }

    impl WindowSystemEnv for MockEnv {
        fn time(&self) -> f32 {
            self.time
        }
        fn key_set_dest(&mut self, dest: KeyDest) {
            self.dests.push(dest);
        }
        fn client_is_active(&self) -> bool {
            self.is_active
        }
        fn close_menu(&mut self) {
            self.close_calls += 1;
        }
        fn client_cmd(&mut self, immediate: bool, cmd: &str) {
            self.cmds.push((immediate, cmd.to_string()));
        }
        fn con_dprintf(&mut self, message: &str) {
            self.dprintfs.push(message.to_string());
        }
        fn show_window_stack(&self) -> bool {
            self.show_stack
        }
        fn con_nx_printf(&mut self, index: i32, ttl: f32, color: [f32; 3], message: &str) {
            self.nprints.push((index, ttl, color, message.to_string()));
        }
    }

    fn win(name: &str) -> WindowRef<MockWindow> {
        Rc::new(RefCell::new(MockWindow::new(name)))
    }

    fn set(w: &WindowRef<MockWindow>, f: impl FnOnce(&mut MockWindow)) {
        f(&mut w.borrow_mut());
    }

    fn flags(w: &WindowRef<MockWindow>) -> u32 {
        w.borrow().i_flags()
    }

    fn is_current<W: MenuWindow>(s: &WindowStack<W>, w: &WindowRef<W>) -> bool {
        s.current().is_some_and(|c| Rc::ptr_eq(&c, w))
    }

    // ---- базовый стек --------------------------------------------------------

    #[test]
    fn empty_stack_and_clean() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        assert!(!s.is_active());
        assert_eq!(s.count(), 0);
        assert!(s.current().is_none());

        let a = win("A");
        s.add(a.clone(), &mut env, &mut ui);
        assert!(s.is_active());
        assert_eq!(s.count(), 1);
        assert!(is_current(&s, &a));

        s.clean();
        assert!(!s.is_active());
        assert_eq!(s.count(), 0);
        assert!(s.current().is_none());
        assert_eq!(s.active_index(), None);
    }

    #[test]
    fn add_appends_clears_closing_and_readd_reactivates() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let a = win("A");
        let b = win("B");
        // Add снимает QMF_CLOSING у добавляемого.
        set(&a, |w| w.flags |= QMF_CLOSING);
        s.add(a.clone(), &mut env, &mut ui);
        assert_eq!(flags(&a) & QMF_CLOSING, 0);

        s.add(b.clone(), &mut env, &mut ui);
        assert_eq!(s.count(), 2);
        assert!(is_current(&s, &b));

        // Повторный Add существующего окна: дубля нет, active перемещается.
        set(&a, |w| w.flags |= QMF_CLOSING);
        s.add(a.clone(), &mut env, &mut ui);
        assert_eq!(s.count(), 2);
        assert!(is_current(&s, &a));
        assert_eq!(flags(&a) & QMF_CLOSING, 0);

        // Add(Current()): ранний return, QMF_CLOSING НЕ снимается (квирк C++).
        set(&a, |w| w.flags |= QMF_CLOSING);
        s.add(a.clone(), &mut env, &mut ui);
        assert_eq!(s.count(), 2);
        assert_ne!(flags(&a) & QMF_CLOSING, 0);
    }

    #[test]
    fn add_root_to_root_enables_anim_out_on_previous() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let a = win("A");
        let b = win("B");
        let c = win("C");
        set(&a, |w| w.root = true);
        set(&b, |w| w.root = true);
        s.add(a.clone(), &mut env, &mut ui);
        s.add(b.clone(), &mut env, &mut ui);
        // root -> root: предыдущее уходит в ANIM_OUT.
        assert_eq!(a.borrow().transition(), Animation::AnimOut);
        assert_eq!(b.borrow().transition(), Animation::AnimNo);

        // root -> не-root: анимации нет.
        s.add(c.clone(), &mut env, &mut ui);
        assert_eq!(b.borrow().transition(), Animation::AnimNo);
        assert!(is_current(&s, &c));
    }

    #[test]
    fn add_main_menu_hack_only_for_main_stack() {
        let mut env = MockEnv {
            time: 10.0,
            ..Default::default()
        };
        let mut ui = UiStaticSlice::default();
        let mut s: WindowStack<MockWindow> = WindowStack::new_main_menu();
        assert!(s.is_main_menu());
        s.add(win("Main"), &mut env, &mut ui);
        assert_eq!(ui.first_draw, 1);
        assert!((ui.enter_sound - 10.15).abs() < 1e-6);
        assert_eq!(env.dests, vec![KeyDest::Menu]);

        // Обычный стек тот же хак не делает.
        let mut env2 = MockEnv {
            time: 10.0,
            ..Default::default()
        };
        let mut ui2 = UiStaticSlice::default();
        let mut s2: WindowStack<MockWindow> = WindowStack::new();
        s2.add(win("Client"), &mut env2, &mut ui2);
        assert_eq!(ui2.first_draw, 0);
        assert_eq!(ui2.enter_sound, 0.0);
        assert!(env2.dests.is_empty());
    }

    // ---- Remove --------------------------------------------------------------

    #[test]
    fn remove_marks_closing_and_reactivates_next_nonclosing() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let a = win("A");
        let b = win("B");
        let c = win("C");
        set(&b, |w| w.root = true);
        set(&c, |w| w.root = true);
        s.add(a.clone(), &mut env, &mut ui);
        s.add(b.clone(), &mut env, &mut ui);
        s.add(c.clone(), &mut env, &mut ui);

        s.remove(c.clone(), &mut env, &mut ui);
        // Физически окно не удалено, только помечено.
        assert_eq!(s.count(), 3);
        assert_ne!(flags(&c) & QMF_CLOSING, 0);
        // Активным стало верхнее не-закрывающееся (B), root->root даёт ANIM_IN.
        assert!(is_current(&s, &b));
        assert_eq!(b.borrow().transition(), Animation::AnimIn);
    }

    #[test]
    fn remove_last_in_main_stack_closes_menu_or_goes_console() {
        // CL_IsActive() == true -> UI_CloseMenu()
        let mut s: WindowStack<MockWindow> = WindowStack::new_main_menu();
        let mut env = MockEnv {
            is_active: true,
            ..Default::default()
        };
        let mut ui = UiStaticSlice::default();
        let a = win("Main");
        s.add(a.clone(), &mut env, &mut ui);
        env.dests.clear();
        s.remove(a.clone(), &mut env, &mut ui);
        assert_eq!(env.close_calls, 1);
        assert!(env.dests.is_empty());
        assert_eq!(flags(&a) & QMF_CLOSING, 0); // ветка else флаг не ставит

        // CL_IsActive() == false -> KEY_SetDest(KEY_CONSOLE)
        let mut s2: WindowStack<MockWindow> = WindowStack::new_main_menu();
        let mut env2 = MockEnv::default();
        let mut ui2 = UiStaticSlice::default();
        let b = win("Main2");
        s2.add(b.clone(), &mut env2, &mut ui2);
        env2.dests.clear();
        s2.remove(b.clone(), &mut env2, &mut ui2);
        assert_eq!(env2.close_calls, 0);
        assert_eq!(env2.dests, vec![KeyDest::Console]);
    }

    #[test]
    fn remove_not_in_stack_logs_but_continues() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let a = win("A");
        let outsider = win("X");
        s.add(a.clone(), &mut env, &mut ui);

        s.remove(outsider.clone(), &mut env, &mut ui);
        assert_eq!(
            env.dprintfs,
            vec!["CWindowStack::Remove: can't remove not opened window".to_string()]
        );
        // Как в C++: выполнения после лога не прерывается — флаг закрывающимся
        // ставится и на чужое окно, стек не меняется.
        assert_ne!(flags(&outsider) & QMF_CLOSING, 0);
        assert_eq!(s.count(), 1);
    }

    #[test]
    fn remove_demos_hack() {
        let mut s: WindowStack<MockWindow> = WindowStack::new_main_menu();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let a = win("A");
        let b = win("B");
        s.add(a.clone(), &mut env, &mut ui);
        s.add(b.clone(), &mut env, &mut ui);

        ui.demos_played = true;
        ui.old_menu_depth = s.count() - 1; // 1
        s.remove(b.clone(), &mut env, &mut ui);
        assert_eq!(env.cmds, vec![(false, "demos\n".to_string())]);
        assert!(!ui.demos_played);
        assert_eq!(ui.old_menu_depth, 0);
    }

    // ---- IsVisible / VidInit ---------------------------------------------------

    #[test]
    fn is_visible_rules() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let a = win("A");
        let b = win("B");
        let outsider = win("X");
        s.add(a.clone(), &mut env, &mut ui);
        s.add(b.clone(), &mut env, &mut ui); // B — current

        assert!(s.is_visible(&b));
        assert!(s.is_visible(&a));
        assert!(!s.is_visible(&outsider));

        set(&a, |w| w.flags |= QMF_HIDDEN);
        assert!(!s.is_visible(&a));

        // Current видимо даже с QMF_HIDDEN (проверка порядка в C++).
        set(&b, |w| w.flags |= QMF_HIDDEN);
        assert!(s.is_visible(&b));
    }

    #[test]
    fn vid_init_restores_cursor_only_when_called_once_and_valid() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let a = win("A");
        set(&a, |w| {
            w.items = 3;
            w.cursor = 2;
            w.cursor_prev = 1;
        });
        s.add(a.clone(), &mut env, &mut ui);

        s.vid_init(true);
        {
            let w = a.borrow();
            assert_eq!(w.count("vid_init"), 1);
            assert_eq!(w.count("reload"), 1);
            // сначала cursorPrev, потом cursor, оба без notify
            let sets: Vec<&str> = w
                .log
                .iter()
                .map(String::as_str)
                .filter(|x| x.starts_with("set_cursor"))
                .collect();
            assert_eq!(sets, vec!["set_cursor:1:false", "set_cursor:2:false"]);
            assert_eq!(w.cursor, 2);
        }

        // calledOnce == false: курсор мока сброшен vid_init и не восстанавливается.
        set(&a, |w| {
            w.cursor = 2;
            w.cursor_prev = 1;
        });
        a.borrow_mut().log.clear();
        s.vid_init(false);
        assert_eq!(a.borrow().count("set_cursor"), 0);
        assert_eq!(a.borrow().cursor, 0);

        // cursor == 0: валидность ложна (игнорируется, как в комментарии C++).
        set(&a, |w| {
            w.cursor = 0;
            w.cursor_prev = 1;
        });
        a.borrow_mut().log.clear();
        s.vid_init(true);
        assert_eq!(a.borrow().count("set_cursor"), 0);
    }

    // ---- Update ----------------------------------------------------------------

    #[test]
    fn update_empty_stack_is_noop() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv {
            show_stack: true,
            ..Default::default()
        };
        s.update(&mut env);
        assert!(env.nprints.is_empty());
    }

    #[test]
    fn update_maximized_current_stops_lower_windows_but_they_think() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let bottom = win("Bottom");
        let top = win("Top");
        set(&top, |w| w.maximized = true);
        s.add(bottom.clone(), &mut env, &mut ui);
        s.add(top.clone(), &mut env, &mut ui);

        s.update(&mut env);
        assert_eq!(bottom.borrow().count("think"), 1);
        assert_eq!(bottom.borrow().count("draw"), 0);
        assert_eq!(top.borrow().count("draw"), 1);
    }

    #[test]
    fn update_region_test_skips_fully_covered_window() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let outside = win("Outside");
        let covered = win("Covered");
        let top = win("Top");
        set(&outside, |w| {
            w.pos = Point::new(200, 200);
            w.size = Size::new(10, 10);
        });
        set(&covered, |w| {
            w.pos = Point::new(10, 10);
            w.size = Size::new(10, 10);
        });
        set(&top, |w| {
            w.pos = Point::new(0, 0);
            w.size = Size::new(100, 100);
        });
        s.add(outside.clone(), &mut env, &mut ui);
        s.add(covered.clone(), &mut env, &mut ui);
        s.add(top.clone(), &mut env, &mut ui);

        s.update(&mut env);
        // Целиком внутри Top -> пропущено.
        assert_eq!(covered.borrow().count("draw"), 0);
        assert_eq!(covered.borrow().count("think"), 1);
        // Вне Top -> нарисовано. Top — нарисовано.
        assert_eq!(outside.borrow().count("draw"), 1);
        assert_eq!(top.borrow().count("draw"), 1);
    }

    #[test]
    fn update_maximized_middle_window_stops_search_below() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let bottom = win("Bottom");
        let middle = win("Middle");
        let top = win("Top");
        set(&middle, |w| w.maximized = true);
        set(&top, |w| {
            w.pos = Point::new(300, 300);
            w.size = Size::new(10, 10);
        });
        s.add(bottom.clone(), &mut env, &mut ui);
        s.add(middle.clone(), &mut env, &mut ui);
        s.add(top.clone(), &mut env, &mut ui);

        s.update(&mut env);
        // Maximized само в draw-list попало, ниже поиск остановлен.
        assert_eq!(middle.borrow().count("draw"), 1);
        assert_eq!(bottom.borrow().count("draw"), 0);
        assert_eq!(bottom.borrow().count("think"), 1);
        assert_eq!(top.borrow().count("draw"), 1);
    }

    #[test]
    fn update_closing_window_is_swept_but_active_index_adjusted() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let closing = win("Closing");
        let top = win("Top");
        s.add(closing.clone(), &mut env, &mut ui);
        s.add(top.clone(), &mut env, &mut ui);
        // Add окно уже не трогает: ставим флаг руками.
        set(&closing, |w| w.flags |= QMF_CLOSING);

        s.update(&mut env);
        assert_eq!(s.count(), 1);
        assert!(is_current(&s, &top));
        assert_eq!(flags(&closing) & QMF_CLOSING, 0); // флаг снят при sweeping
        assert_eq!(closing.borrow().count("think"), 1);
        assert_eq!(closing.borrow().count("draw"), 0);
        assert_eq!(top.borrow().count("draw"), 1);
    }

    #[test]
    fn update_hidden_skipped_transition_drawn() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let hidden = win("Hidden");
        let animating = win("Animating");
        let top = win("Top");
        set(&top, |w| {
            w.pos = Point::new(500, 500);
            w.size = Size::new(10, 10);
        });
        set(&hidden, |w| {
            w.flags |= QMF_HIDDEN;
            w.pos = Point::new(900, 900);
        });
        set(&animating, |w| {
            w.flags |= QMF_HIDDEN; // transition проверяется раньше hidden
            w.transition = Animation::AnimOut;
            w.anim_finished = false;
            w.pos = Point::new(950, 950);
        });
        s.add(hidden.clone(), &mut env, &mut ui);
        s.add(animating.clone(), &mut env, &mut ui);
        s.add(top.clone(), &mut env, &mut ui);

        s.update(&mut env);
        assert_eq!(hidden.borrow().count("think"), 1);
        assert_eq!(hidden.borrow().count("draw"), 0);
        // ANIM_OUT анимируется (не draw()), хотя и скрыто флагом.
        assert_eq!(animating.borrow().count("draw_animation"), 1);
        assert_eq!(animating.borrow().count("draw"), 0);
        assert_eq!(s.count(), 3);
    }

    #[test]
    fn update_animation_in_finishes_and_draws_out_animates_once() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let out_win = win("Out");
        let in_win = win("In");
        set(&out_win, |w| {
            w.transition = Animation::AnimOut;
            w.anim_finished = false;
            w.pos = Point::new(900, 900);
            w.size = Size::new(10, 10);
        });
        set(&in_win, |w| w.transition = Animation::AnimIn);
        s.add(out_win.clone(), &mut env, &mut ui);
        s.add(in_win.clone(), &mut env, &mut ui); // In — current

        s.update(&mut env);
        // ANIM_IN (> ANIM_OUT на своём ходу): анимация завершена -> Disable + Draw.
        assert_eq!(in_win.borrow().count("draw_animation"), 1);
        assert_eq!(in_win.borrow().count("draw"), 1);
        assert_eq!(in_win.borrow().transition(), Animation::AnimNo);
        // ANIM_OUT: анимируется на ходу окна ниже в draw-list; не завершена — без Draw.
        assert_eq!(out_win.borrow().count("draw_animation"), 1);
        assert_eq!(out_win.borrow().count("draw"), 0);
        assert_eq!(out_win.borrow().transition(), Animation::AnimOut);
    }

    #[test]
    fn update_debug_prints_window_stack() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv {
            show_stack: true,
            ..Default::default()
        };
        let mut ui = UiStaticSlice::default();
        let bottom = win("Bottom");
        let top = win("Top");
        set(&bottom, |w| {
            w.root = true;
            w.pos = Point::new(200, 200);
            w.size = Size::new(10, 10);
        });
        s.add(bottom.clone(), &mut env, &mut ui);
        s.add(top.clone(), &mut env, &mut ui);

        s.update(&mut env);
        assert_eq!(env.nprints.len(), 3);
        assert_eq!(env.nprints[0].0, 0);
        assert_eq!(env.nprints[0].3, "Stack:\n");
        assert_eq!(env.nprints[0].1, 0.1);
        // Bottom: белая строка, '+' (в draw-list), root-формат без отступа.
        assert_eq!(env.nprints[1].0, 1);
        assert_eq!(env.nprints[1].2, [1.0, 1.0, 1.0]);
        assert!(env.nprints[1].3.starts_with("+ "));
        assert!(env.nprints[1].3.contains(" - Bottom\n"));
        // Top: активная — зелёная, не-root формат с пятью пробелами.
        assert_eq!(env.nprints[2].0, 2);
        assert_eq!(env.nprints[2].2, [0.0, 1.0, 0.0]);
        assert!(env.nprints[2].3.starts_with("+     "));
        assert!(env.nprints[2].3.contains(" - Top\n"));
    }

    // ---- события / Rect ---------------------------------------------------------

    #[test]
    fn input_events_forward_to_current_only() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let a = win("A");
        let b = win("B");
        s.add(a.clone(), &mut env, &mut ui);
        s.add(b.clone(), &mut env, &mut ui);

        s.key_down_event(65);
        s.key_up_event(65);
        s.char_event(97);
        s.mouse_event(10, 20);

        assert_eq!(b.borrow().count("key_down:65"), 1);
        assert_eq!(b.borrow().count("key_up:65"), 1);
        assert_eq!(b.borrow().count("char:97"), 1);
        assert_eq!(b.borrow().count("mouse:10:20"), 1);
        assert!(a.borrow().log.is_empty());

        // Пустой стек: события молча игнорируются.
        let mut empty: WindowStack<MockWindow> = WindowStack::new();
        empty.key_down_event(1);
        empty.char_event(1);
        empty.mouse_event(0, 0);
        empty.input_method_resized();
    }

    #[test]
    fn input_method_resized_notifies_cursor_item() {
        let mut s: WindowStack<MockWindow> = WindowStack::new();
        let mut env = MockEnv::default();
        let mut ui = UiStaticSlice::default();
        let a = win("A");
        set(&a, |w| w.cursor_item = Some(MockItem::default()));
        s.add(a.clone(), &mut env, &mut ui);
        s.input_method_resized();
        assert_eq!(
            a.borrow().cursor_item.as_ref().unwrap().events,
            vec![QM_IMRESIZED]
        );

        // Без элемента под курсором — ничего.
        let b = win("B");
        let mut s2: WindowStack<MockWindow> = WindowStack::new();
        s2.add(b.clone(), &mut env, &mut ui);
        s2.input_method_resized();
    }

    #[test]
    fn rect_is_inside_contains_inclusive() {
        let outer = Rect::from_point_size(Point::new(0, 0), Size::new(100, 100));
        let inner = Rect::from_point_size(Point::new(10, 10), Size::new(10, 10));
        let edge = Rect::from_point_size(Point::new(0, 0), Size::new(100, 100));
        let sticking_out = Rect::from_point_size(Point::new(90, 90), Size::new(20, 20));
        assert!(rect_contains(&outer, &inner));
        assert!(rect_contains(&outer, &edge)); // границы включительно
        assert!(!rect_contains(&outer, &sticking_out));
        assert!(!rect_contains(&inner, &outer));
    }
}
