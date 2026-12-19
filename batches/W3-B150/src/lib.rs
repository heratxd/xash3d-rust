//! Порт `xash3d/mainui/controls/BaseWindow.cpp` (186 строк) +
//! `BaseWindow.h` (109 строк) — базовый класс окна меню
//! (`CMenuBaseWindow : CMenuItemsHolder`): показ/скрытие через стек окон,
//! анимация перехода (alpha по `TTT_PERIOD`), drag окна мышью, Escape =
//! hide + звук, `SaveAndPopMenu`, проброс геометрии (`xpos/ypos/wide/tall`)
//! в фон, `IsMaximized`.
//!
//! Наследование C++ (`CMenuBaseItem` -> `CMenuItemsHolder` -> окно) в Rust
//! заменено инъекцией: движок/`uiStatic`/стек окон/alpha — трейт
//! [`WindowEngine`], виртуальные методы базового `ItemsHolder` (на которые
//! окно делегирует: `Init/VidInit/Reload/MouseMove/Key*/Draw/
//! CalcItemsPositions`) — трейт [`ItemsHolderBehavior`]. Оба объединены
//! супертрейтом [`BaseWindowEnv`]; методы окна принимают `&mut E:
//! BaseWindowEnv`. Реализаций движка в крейте нет (только [`NoopBaseWindowEnv`
//! для тестов/clip-логики).
//!
//! Сохранённые quirks оригинала:
//! - `KeyValueData("enabled"|"visible", ..)` — пустая ветка: ключ молча
//!   глотается, возвращается `true`, видимость/enabled НЕ применяются.
//! - Геометрические ключи применяются ДВАЖДЫ: и в `background`, и в самом
//!   окне (`CMenuBaseItem::KeyValueData`); результат фона игнорируется.
//! - `Hide()` играет `uiSoundOut` напрямую через `EngFuncs::PlayLocalSound`
//!   (мимо проверки `QMF_SILENT`), а Escape в `KeyDown` — через
//!   `CMenuBaseItem::PlayLocalSound` (с проверкой `QMF_SILENT`): на главном
//!   стеке без silent звук двойной.
//! - `DrawAnimation`: alpha не клампится; ветка `ANIM_NO` в C++ читает
//!   неинициализированную `alpha` (UB) — здесь сразу `true`.
//! - Мёртвая ветка `#else` в `Show()` (не компилируется при `#if 1`) не
//!   перенесена.

#![allow(non_camel_case_types, dead_code)]

use std::sync::atomic::{AtomicU64, Ordering};

// --- dedup: примитивы из Primitive.h / Coord.h (канон — W3-B140) ---

// DEDUP wave2-retry: канон `xtypes::{Point, Size}` (Coord.h/Primitive.h):
// локальные `ZERO`/`new` идентичны каноническим.
/// C: `struct Point { int x, y; }` (дефолт 0,0) — см. `xtypes::Point`.
pub use xtypes::{Point, Size};

// --- dedup: константы/flat-хелперы из Primitive.h, keydefs.h, Utils.h,
//     PicButton.h, BaseMenu.cpp (канон — соответствующие батчи) ---

/// integrator: dedup — C: `QMF_HIDDEN = BIT(31)` (`Primitive.h:69`).
pub const QMF_HIDDEN: u32 = 1 << 31;
/// integrator: dedup — C: `QMF_SILENT = BIT(5)` (`Primitive.h:57`).
pub const QMF_SILENT: u32 = 1 << 5;
/// integrator: dedup — C: `QM_CENTER = 0` (`Primitive.h:75`).
pub const QM_CENTER: u32 = 0;
/// integrator: dedup — C: `QM_LEFT = BIT(2)` (`Primitive.h:78`).
pub const QM_LEFT: u32 = 1 << 2;
/// integrator: dedup — C: `QM_RIGHT = BIT(3)` (`Primitive.h:79`).
pub const QM_RIGHT: u32 = 1 << 3;

/// integrator: dedup — C: `K_MOUSE1 = 241` (`engine/keydefs.h:158`).
pub const K_MOUSE1: i32 = 241;
/// integrator: dedup — C: `K_ESCAPE = 27` (`engine/keydefs.h:24`).
pub const K_ESCAPE: i32 = 27;
/// integrator: dedup — C: `K_AUX2 = 208`, `K_B_BUTTON = K_AUX2`
/// (`engine/keydefs.h:91-92`).
pub const K_B_BUTTON: i32 = 208;

/// integrator: dedup — C: `#define TTT_PERIOD 200.0f` (`PicButton.h:31`):
/// период анимации перехода окна, мс.
pub const TTT_PERIOD: f32 = 200.0;

/// integrator: dedup — C: `uiSoundOut = "media/launch_dnmenu1.wav"`
/// (не-CS16CLIENT ветка, `BaseMenu.cpp:56`).
pub const UI_SOUND_OUT: &str = "media/launch_dnmenu1.wav";

/// C: `isrange(min, value, max)` (`Primitive.h:26`) — включительно по обеим
/// границам.
pub fn isrange(min: i32, value: i32, max: i32) -> bool {
    value >= min && value <= max
}

/// integrator: dedup — C: `UI::Key::IsEscape` (`Utils.h:206`): `K_ESCAPE`
/// и `K_B_BUTTON` (FWGS-расширение включено по умолчанию).
pub fn is_escape(key: i32) -> bool {
    matches!(key, K_ESCAPE | K_B_BUTTON)
}

/// integrator: dedup — C: `atoi` (crtlib): пропуск ведущего whitespace,
/// знак, десятичные цифры; нет цифр — 0. Арифметика wrapping, как нативный
/// `int` при переполнении в C — UB, Rust-насыщение здесь не требуется.
pub fn c_atoi(s: &str) -> i32 {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut negative = false;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        negative = bytes[i] == b'-';
        i += 1;
    }
    let mut value: i32 = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value
            .wrapping_mul(10)
            .wrapping_add((bytes[i] - b'0') as i32);
        i += 1;
    }
    if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

// --- dedup: минимальный фон окна (канон — порт BackgroundBitmap) ---

/// integrator: dedup — минимальная копия `CMenuBackgroundBitmap`
/// (`BackgroundBitmap.h`): здесь нужны только `pos`/`size`
/// (унаследованные `CMenuBaseItem`) и геометрия из `KeyValueData`.
/// Полная отрисовка фона — отдельный батч.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BackgroundBitmap {
    /// C: `pos` (`CMenuBaseItem`, ресолюшн-независимая позиция).
    pub pos: Point,
    /// C: `size` (`CMenuBaseItem`).
    pub size: Size,
}

/// CMenuBackgroundBitmap (алиас под исходное имя — для интегратора/греппоимости).
pub type CMenuBackgroundBitmap = BackgroundBitmap;

/// C: `#define REMAP_RATIO (1.6f)` (`BaseItem.cpp:223`) — ремап координат
/// ресурс-файлов 640x480 в реальный экран.
const REMAP_RATIO: f32 = 1.6;

/// Геометрия `CMenuBaseItem::KeyValueData` (`BaseItem.cpp:227-268`):
/// `xpos`/`ypos` (`c<off>` — центр 320/240, отрицательные — от правого/
/// нижнего края 640/480), `wide`/`tall`; всё умножается на `REMAP_RATIO`
/// с усечением к нулю, как `(int)(coord * 1.6f)`. Прочие ключи — no-op.
/// Возврат всегда `true`, как в C.
fn apply_base_item_geometry(pos: &mut Point, size: &mut Size, key: &str, data: &str) -> bool {
    match key {
        "xpos" => {
            let coord = match data.strip_prefix('c') {
                Some(rest) => 320i32.wrapping_add(c_atoi(rest)),
                None => {
                    let c = c_atoi(data);
                    if c < 0 {
                        c.wrapping_add(640)
                    } else {
                        c
                    }
                }
            };
            pos.x = (coord as f32 * REMAP_RATIO) as i32;
        }
        "ypos" => {
            let coord = match data.strip_prefix('c') {
                Some(rest) => 240i32.wrapping_add(c_atoi(rest)),
                None => {
                    let c = c_atoi(data);
                    if c < 0 {
                        c.wrapping_add(480)
                    } else {
                        c
                    }
                }
            };
            pos.y = (coord as f32 * REMAP_RATIO) as i32;
        }
        "wide" => {
            size.w = (c_atoi(data) as f32 * REMAP_RATIO) as i32;
        }
        "tall" => {
            size.h = (c_atoi(data) as f32 * REMAP_RATIO) as i32;
        }
        _ => {}
    }
    true
}

impl BackgroundBitmap {
    pub const fn new() -> Self {
        Self {
            pos: Point::ZERO,
            size: Size::ZERO,
        }
    }

    /// C: `background.KeyValueData(key, data)` — в `CMenuBitmap` своего
    /// override нет, работает `CMenuBaseItem::KeyValueData`; окно зовёт
    /// только с геометрическими ключами. Результат окном игнорируется.
    pub fn key_value_data(&mut self, key: &str, data: &str) -> bool {
        apply_base_item_geometry(&mut self.pos, &mut self.size, key, data)
    }
}

// ---------------------------------------------------------------------------
// Окружение: движок/uiStatic/стек окон + делегирование базовому классу.
// ---------------------------------------------------------------------------

/// Идентификатор окна в стеке (в C — адрес объекта `this`).
pub type WindowId = u64;
/// Идентификатор стека окон (в C — адрес `CWindowStack`; главное меню —
/// `&uiStatic.menu`).
pub type WindowStackId = u64;
/// Идентификатор родительского `ItemsHolder` (`m_pParent` в C — указатель).
pub type ItemsHolderId = u64;

/// C: стек главного меню `uiStatic.menu` (конструктор окна ставит именно его;
/// подклассы вида client-окна переприсваивают свой — `m_pStack` protected).
pub const MAIN_MENU_STACK_ID: WindowStackId = 0;

/// Виртуальные методы `CMenuItemsHolder`/`CMenuBaseItem`, в которые
/// `CMenuBaseWindow` делегирует (`BaseClass::KeyDown` и т.п., явные вызовы
/// `CMenuItemsHolder::Draw`/`CalcItemsPositions`). В C это методы того же
/// объекта; здесь — поведение базового класса, подставляемое интегратором
/// (реальная реализация `ItemsHolder` — отдельный батч). Дефолты повторяют
/// нейтральные места оригинала (`MouseMove` по умолчанию `true`, ключи —
/// `false` у пустого держателя).
pub trait ItemsHolderBehavior {
    /// C: `Init()` (`CMenuItemsHolder::Init`).
    fn init(&mut self) {}
    /// C: `VidInit()`.
    fn vid_init(&mut self) {}
    /// C: `Reload()`.
    fn reload(&mut self) {}
    /// C: `MouseMove(x, y)`; результат в `Show()` игнорируется.
    fn mouse_move(&mut self, _x: i32, _y: i32) -> bool {
        true
    }
    /// C: `BaseClass::KeyDown(key)` — финальный возврат `KeyDown` окна.
    fn key_down(&mut self, _key: i32) -> bool {
        false
    }
    /// C: `BaseClass::KeyUp(key)` — финальный возврат `KeyUp` окна.
    fn key_up(&mut self, _key: i32) -> bool {
        false
    }
    /// C: `CMenuItemsHolder::Draw()` — отрисовка окна без drag-логики окна.
    fn draw(&mut self) {}
    /// C: `CalcItemsPositions()` — пересчёт позиций дочерних элементов
    /// после сдвига окна при drag.
    fn calc_items_positions(&mut self) {}
}

/// Движковое окружение окна: `uiStatic` (курсор, `realTime`), `gpGlobals`
/// (размер экрана для `IsMaximized`), `EngFuncs::*`, alpha-фактор
/// (`UI_EnableAlphaFactor`/`UI_DisableAlphaFactor` из `BaseMenu`) и стек
/// окон (`uiStatic.menu`/`uiStatic.client`, порт `WindowSystem` — отдельный
/// батч). Реализаций движка в крейте нет.
pub trait WindowEngine {
    /// C: `(uiStatic.cursorX, uiStatic.cursorY)`.
    fn cursor(&self) -> Point;
    /// C: `uiStatic.realTime` (мс).
    fn real_time_ms(&self) -> i32;
    /// C: `(gpGlobals->scrWidth, gpGlobals->scrHeight)`.
    fn screen_size(&self) -> (i32, i32);
    /// C: `EngFuncs::PlayLocalSound(name)` — прямой вызов, БЕЗ проверки
    /// `QMF_SILENT` (так зовёт `Hide()`).
    fn play_local_sound_direct(&mut self, name: &str);
    /// C: `EngFuncs::ClientCmd(immediate, cmd)`.
    fn client_cmd(&mut self, immediate: bool, command: &str);
    /// C: `UI_EnableAlphaFactor(alpha)`.
    fn enable_alpha_factor(&mut self, alpha: f32);
    /// C: `UI_DisableAlphaFactor()`.
    fn disable_alpha_factor(&mut self);
    /// C: `Con_DPrintf(...)` (неизвестный `textAlignment`). По умолчанию
    /// no-op — лог теряется, как dedup.
    fn log(&mut self, _message: &str) {}
    /// C: `stack == &uiStatic.menu` (сравнение указателей в `Hide()`).
    /// По умолчанию — известный главный стек [`MAIN_MENU_STACK_ID`].
    fn is_main_menu_stack(&self, stack_id: WindowStackId) -> bool {
        stack_id == MAIN_MENU_STACK_ID
    }
    /// C: `m_pStack->Add(this)` (логика `CWindowStack::Add` — WindowSystem).
    fn stack_add(&mut self, stack_id: WindowStackId, window_id: WindowId);
    /// C: `m_pStack->Remove(this)`.
    fn stack_remove(&mut self, stack_id: WindowStackId, window_id: WindowId);
    /// C: `m_pStack->IsVisible(this)`; `i_flags` окна пробрасывается, т.к.
    /// `CWindowStack::IsVisible` смотрит `QMF_HIDDEN` окна.
    fn stack_is_visible(
        &self,
        stack_id: WindowStackId,
        window_id: WindowId,
        i_flags: u32,
    ) -> bool;
}

/// Объединённое окружение окна: движок + поведение базового держателя.
pub trait BaseWindowEnv: WindowEngine + ItemsHolderBehavior {}

impl<T: WindowEngine + ItemsHolderBehavior> BaseWindowEnv for T {}

/// Пустое окружение: курсор (0,0), время 0, экран 800x600, стек пуст
/// (окно никогда не видно), базовое поведение — дефолты трейта.
/// Только для юнит-тестов/integration-заглушек; реальное поведение даёт
/// интегратор на живом `uiStatic`/стеке.
#[derive(Clone, Copy, Debug)]
pub struct NoopBaseWindowEnv {
    pub cursor: Point,
    pub real_time_ms: i32,
    pub screen_width: i32,
    pub screen_height: i32,
}

impl Default for NoopBaseWindowEnv {
    fn default() -> Self {
        Self {
            cursor: Point::ZERO,
            real_time_ms: 0,
            screen_width: 800,
            screen_height: 600,
        }
    }
}

impl ItemsHolderBehavior for NoopBaseWindowEnv {}

impl WindowEngine for NoopBaseWindowEnv {
    fn cursor(&self) -> Point {
        self.cursor
    }
    fn real_time_ms(&self) -> i32 {
        self.real_time_ms
    }
    fn screen_size(&self) -> (i32, i32) {
        (self.screen_width, self.screen_height)
    }
    fn play_local_sound_direct(&mut self, _name: &str) {}
    fn client_cmd(&mut self, _immediate: bool, _command: &str) {}
    fn enable_alpha_factor(&mut self, _alpha: f32) {}
    fn disable_alpha_factor(&mut self) {}
    fn stack_add(&mut self, _stack_id: WindowStackId, _window_id: WindowId) {}
    fn stack_remove(&mut self, _stack_id: WindowStackId, _window_id: WindowId) {}
    fn stack_is_visible(
        &self,
        _stack_id: WindowStackId,
        _window_id: WindowId,
        _i_flags: u32,
    ) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// CMenuBaseWindow
// ---------------------------------------------------------------------------

/// C: `enum EAnimation { ANIM_NO = 0, ANIM_OUT, ANIM_IN }` (`BaseWindow.h:42`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EAnimation {
    /// C: `ANIM_NO = 0` — нет анимации.
    #[default]
    AnimNo = 0,
    /// C: `ANIM_OUT = 1` — анимация закрытия окна.
    AnimOut = 1,
    /// C: `ANIM_IN = 2` — анимация открытия окна.
    AnimIn = 2,
}

impl EAnimation {
    pub const ANIM_NO: Self = Self::AnimNo;
    pub const ANIM_OUT: Self = Self::AnimOut;
    pub const ANIM_IN: Self = Self::AnimIn;

    /// Числовое значение варианта, как в C-перечислении.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

static NEXT_WINDOW_ID: AtomicU64 = AtomicU64::new(1);

fn next_window_id() -> WindowId {
    NEXT_WINDOW_ID.fetch_add(1, Ordering::Relaxed)
}

/// Порт `CMenuBaseWindow` (`BaseWindow.h:24`): окно-держатель элементов
/// с background'ом, анимацией перехода и drag'ом.
///
/// Поля `i_flags`/`pos`/`size`/`name` — унаследованные публичные поля
/// `CMenuBaseItem` (`iFlags`/`pos`/`size`/`szName`); `sc_pos`/`sc_size` —
/// protected рендер-позиция/размер (`m_scPos`/`m_scSize`).
/// `CMenuBaseWindow` без имени не создаётся (приватный дефолтный
/// конструктор удалён в оригинале — здесь `Default` = `"Unnamed Window"`).
#[derive(Clone, Debug)]
pub struct MenuBaseWindow {
    /// Идентификатор окна в стеке (в C — `this`). Назначается автоматически
    /// счётчиком или явно через [`MenuBaseWindow::with_id`]; интегратор
    /// должен держать его уникальным в пределах стека.
    id: WindowId,
    /// C: `iFlags` (`CMenuBaseItem`).
    pub i_flags: u32,
    /// C: `pos` (`CMenuBaseItem`, логическая позиция из RES).
    pub pos: Point,
    /// C: `size` (`CMenuBaseItem`).
    pub size: Size,
    /// C: `szName` (`CMenuBaseItem`); конструктор по умолчанию —
    /// `"Unnamed Window"`.
    pub name: String,
    /// C: `background` (`CMenuBackgroundBitmap`, публичное поле окна).
    pub background: BackgroundBitmap,
    /// C: `bAllowDrag` (публичное; конструктор ставит `false` — `UNDONE`).
    pub allow_drag: bool,
    /// C: `eTransitionType` (публичное; валидно только в переходе).
    pub transition_type: EAnimation,

    /// C: `m_scPos` (`CMenuBaseItem`, protected) — рендер-позиция.
    sc_pos: Point,
    /// C: `m_scSize` (`CMenuBaseItem`, protected) — рендер-размер.
    sc_size: Size,
    /// C: `m_pParent` — родитель-держатель, ставится через [`Self::link`].
    parent: Option<ItemsHolderId>,
    /// C: `m_pStack` (protected): по умолчанию `&uiStatic.menu`; подкласс
    /// может переключить (client-окна ставят `&uiStatic.client`).
    stack_id: WindowStackId,
    /// C: `m_iTransitionStartTime` (protected, мс `uiStatic.realTime`).
    transition_start_time: i32,
    /// C: `m_iCursor` (`CMenuItemsHolder`, protected).
    cursor: i32,
    /// C: `m_iCursorPrev` (`CMenuItemsHolder`, protected).
    cursor_prev: i32,
    /// C: `m_bHolding` (drag активен).
    holding: bool,
    /// C: `m_bHoldOffset` — курсор на предыдущем кадре drag'а.
    hold_offset: Point,
    /// Отклонение от C: там `IsRoot()` — виртуальный (подклассы-фреймворки
    /// возвращают `true`); здесь — поле-флаг, ставит интегратор.
    is_root: bool,
    /// C: `eTextAlignment` (`CMenuBaseItem`) — нужен только ветке
    /// `textAlignment` в базовом `KeyValueData`.
    text_alignment: u32,
}

/// CMenuBaseWindow (алиас под исходное имя).
pub type CMenuBaseWindow = MenuBaseWindow;

impl Default for MenuBaseWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuBaseWindow {
    /// C: `CMenuBaseWindow(const char *name = "Unnamed Window")`:
    /// `bAllowDrag = false`, `m_bHolding = false`, `szName = name`,
    /// `m_pStack = &uiStatic.menu`, `DisableTransition()` (тип `ANIM_NO`;
    /// `m_iTransitionStartTime` в C остаётся неинициализированным — здесь 0).
    pub fn new() -> Self {
        Self::with_id(next_window_id(), "Unnamed Window")
    }

    /// Как [`Self::new`], но с явным именем окна.
    pub fn with_name(name: &str) -> Self {
        Self::with_id(next_window_id(), name)
    }

    /// Полный конструктор с явным id окна (детерминированные тесты,
    /// интегратор со своей таблицей окон).
    pub fn with_id(id: WindowId, name: &str) -> Self {
        let mut window = Self {
            id,
            i_flags: 0,
            pos: Point::ZERO,
            size: Size::ZERO,
            name: name.to_string(),
            background: BackgroundBitmap::new(),
            allow_drag: false,
            transition_type: EAnimation::AnimNo,
            sc_pos: Point::ZERO,
            sc_size: Size::ZERO,
            parent: None,
            stack_id: MAIN_MENU_STACK_ID,
            transition_start_time: 0,
            cursor: 0,
            cursor_prev: 0,
            holding: false,
            hold_offset: Point::ZERO,
            is_root: false,
            text_alignment: QM_CENTER,
        };
        window.disable_transition();
        window
    }

    /// Идентификатор окна в стеке (в C — сам указатель `this`).
    pub const fn id(&self) -> WindowId {
        self.id
    }

    /// C: `GetRenderPosition()` — `m_scPos`.
    pub const fn render_position(&self) -> Point {
        self.sc_pos
    }

    /// C: `GetRenderSize()` — `m_scSize`.
    pub const fn render_size(&self) -> Size {
        self.sc_size
    }

    /// Установить рендер-позицию (в C — `CalcPosition`, порт ItemsHolder).
    pub fn set_render_position(&mut self, pos: Point) {
        self.sc_pos = pos;
    }

    /// Установить рендер-размер (в C — `CalcSizes`, порт ItemsHolder).
    pub fn set_render_size(&mut self, size: Size) {
        self.sc_size = size;
    }

    /// C: `GetCursor()` (`CMenuItemsHolder`).
    pub const fn cursor(&self) -> i32 {
        self.cursor
    }

    /// C: `GetCursorPrev()` (`CMenuItemsHolder`).
    pub const fn cursor_prev(&self) -> i32 {
        self.cursor_prev
    }

    /// Прямая установка курсоров — сантехника для порта `ItemsHolder`
    /// (`SetCursor`) и хака сохранения курсоров в `CWindowStack::VidInit`;
    /// само окно ставит их только в `Show()`.
    pub fn set_cursor_values(&mut self, cursor: i32, cursor_prev: i32) {
        self.cursor = cursor;
        self.cursor_prev = cursor_prev;
    }

    /// C: `Parent()` — `m_pParent`.
    pub const fn parent_id(&self) -> Option<ItemsHolderId> {
        self.parent
    }

    /// C: `Link(CMenuItemsHolder *h)` — `m_pParent = h`; `None` = NULL.
    pub fn link(&mut self, parent: Option<ItemsHolderId>) {
        self.parent = parent;
    }

    /// C: `WindowStack()` — `m_pStack` как идентификатор стека.
    pub const fn window_stack(&self) -> WindowStackId {
        self.stack_id
    }

    /// Переприсвоить стек окна (protected `m_pStack` в C; конструкторы
    /// client-окон так ставят `&uiStatic.client`).
    pub fn set_window_stack(&mut self, stack_id: WindowStackId) {
        self.stack_id = stack_id;
    }

    /// C: `m_iTransitionStartTime` (protected).
    pub const fn transition_start_time(&self) -> i32 {
        self.transition_start_time
    }

    /// C: `m_bHolding` — drag зажат в этот момент.
    pub const fn is_holding(&self) -> bool {
        self.holding
    }

    /// C: `m_bHoldOffset` — позиция курсора на прошлом кадре drag'а.
    pub const fn hold_offset(&self) -> Point {
        self.hold_offset
    }

    /// C: `eTextAlignment` (`CMenuBaseItem`).
    pub const fn text_alignment(&self) -> u32 {
        self.text_alignment
    }

    /// C: `virtual bool IsRoot() { return false; }` — в C переопределяют
    /// подклассы-фреймворки; здесь флаг (см. поле `is_root`).
    pub const fn is_root(&self) -> bool {
        self.is_root
    }

    /// Поставить флаг root-окна (аналог override `IsRoot() -> true`).
    pub fn set_root(&mut self, is_root: bool) {
        self.is_root = is_root;
    }

    /// C: `IsWindow() override { return true; }`.
    pub const fn is_window(&self) -> bool {
        true
    }

    /// C: `IsAbsolutePositioned() override { return true; }`
    /// (в C — приватный override; здесь публичный геттер для интегратора).
    pub const fn is_absolute_positioned(&self) -> bool {
        true
    }

    /// C: `EnableTransition(EAnimation type)` — тип перехода + старт
    /// из `uiStatic.realTime`.
    pub fn enable_transition<E: BaseWindowEnv>(&mut self, env: &E, ty: EAnimation) {
        self.transition_type = ty;
        self.transition_start_time = env.real_time_ms();
    }

    /// C: `DisableTransition() { eTransitionType = ANIM_NO; }` — время
    /// старта НЕ трогает.
    pub fn disable_transition(&mut self) {
        self.transition_type = EAnimation::AnimNo;
    }

    /// `CMenuBaseItem::PlayLocalSound(name)`: тихая игра при `QMF_SILENT`.
    /// (Не путать с прямым `EngFuncs::PlayLocalSound` в `Hide()`.)
    fn play_local_sound_item<E: WindowEngine>(&self, env: &mut E, name: &str) {
        if self.i_flags & QMF_SILENT != 0 {
            return;
        }
        env.play_local_sound_direct(name);
    }

    /// C: `DragDrop(int down)` (приватный): `m_bHolding = down`,
    /// `m_bHoldOffset = (uiStatic.cursorX, uiStatic.cursorY)`.
    pub fn drag_drop<E: WindowEngine>(&mut self, env: &E, down: bool) {
        self.holding = down;
        self.hold_offset = env.cursor();
    }

    /// C: `Show()`: `Init(); VidInit(); Reload();` стек, курсоры,
    /// `MouseMove(uiStatic.cursorX, uiStatic.cursorY)` (иначе курсор
    /// невалиден до первого движения мыши), анимация входа.
    pub fn show<E: BaseWindowEnv>(&mut self, env: &mut E) {
        env.init();
        env.vid_init();
        env.reload();
        let (id, stack_id) = (self.id, self.stack_id);
        env.stack_add(stack_id, id);
        self.cursor = 0;
        self.cursor_prev = -1;
        let cursor = env.cursor();
        let _ = env.mouse_move(cursor.x, cursor.y);
        self.enable_transition(env, EAnimation::AnimIn);
    }

    /// C: `Hide()`: на главном стеке (`m_pStack == &uiStatic.menu`, хак!) —
    /// прямой `EngFuncs::PlayLocalSound(uiSoundOut)`; снять со стека;
    /// анимация выхода.
    pub fn hide<E: BaseWindowEnv>(&mut self, env: &mut E) {
        if env.is_main_menu_stack(self.stack_id) {
            env.play_local_sound_direct(UI_SOUND_OUT);
        }
        let (id, stack_id) = (self.id, self.stack_id);
        env.stack_remove(stack_id, id);
        self.enable_transition(env, EAnimation::AnimOut);
    }

    /// C: `IsVisible() const { return m_pStack->IsVisible(this); }` —
    /// видимость целиком определяет стек (`WindowSystem`).
    pub fn is_visible<E: BaseWindowEnv>(&self, env: &E) -> bool {
        env.stack_is_visible(self.stack_id, self.id, self.i_flags)
    }

    /// C: `SaveAndPopMenu()`: `ClientCmd(FALSE, "trysaveconfig\n")`, потом
    /// `Hide()`. Виртуал в C — подклассы могут переопределить; здесь
    /// дефолтное поведение.
    pub fn save_and_pop_menu<E: BaseWindowEnv>(&mut self, env: &mut E) {
        env.client_cmd(false, "trysaveconfig\n");
        self.hide(env);
    }

    /// C: `KeyDown(int key)`: `K_MOUSE1` + drag — старт drag'а; Escape —
    /// `Hide()` + звук выхода (через `PlayLocalSound` элемента, с учётом
    /// `QMF_SILENT`), `true`; иначе делегирование держателю.
    pub fn key_down<E: BaseWindowEnv>(&mut self, env: &mut E, key: i32) -> bool {
        if key == K_MOUSE1 && self.allow_drag {
            self.drag_drop(env, true);
        }
        if is_escape(key) {
            self.hide(env);
            self.play_local_sound_item(env, UI_SOUND_OUT);
            return true;
        }
        env.key_down(key)
    }

    /// C: `KeyUp(int key)`: `K_MOUSE1` + drag — конец drag'а; далее
    /// делегирование держателю.
    pub fn key_up<E: BaseWindowEnv>(&mut self, env: &mut E, key: i32) -> bool {
        if key == K_MOUSE1 && self.allow_drag {
            self.drag_drop(env, false);
        }
        env.key_up(key)
    }

    /// C: `Draw()`: при drag'е (не root, зажато, разрешено) окно сдвигается
    /// на дельту курсора, `m_bHoldOffset` обновляется, пересчитываются
    /// позиции элементов; затем отрисовка держателя. Комментарий
    /// `// CalcPosition();` оригинала сохранён по смыслу: зовётся только
    /// `CalcItemsPositions`.
    pub fn draw<E: BaseWindowEnv>(&mut self, env: &mut E) {
        if !self.is_root && self.holding && self.allow_drag {
            let cursor = env.cursor();
            self.sc_pos.x = self
                .sc_pos
                .x
                .wrapping_add(cursor.x.wrapping_sub(self.hold_offset.x));
            self.sc_pos.y = self
                .sc_pos
                .y
                .wrapping_add(cursor.y.wrapping_sub(self.hold_offset.y));
            self.hold_offset = cursor;
            env.calc_items_positions();
        }
        env.draw();
    }

    /// C: `virtual bool DrawAnimation()`: alpha по elapsed/`TTT_PERIOD`
    /// (`ANIM_IN` — рост к 1, `ANIM_OUT` — спад к 0). Пока анимация идёт:
    /// `UI_EnableAlphaFactor(alpha)`, `Draw()`, `UI_DisableAlphaFactor()`,
    /// `false`; иначе `true` («больше не звать до следующего перехода»).
    /// Alpha не клампится. `ANIM_NO` — сразу `true` (в C там неинициали-
    /// зированная `alpha`, UB). В C метод виртуальный — переопределения
    /// подклассов здесь не воспроизводятся, интегратор оборачивает сам.
    pub fn draw_animation<E: BaseWindowEnv>(&mut self, env: &mut E) -> bool {
        let elapsed =
            (env.real_time_ms().wrapping_sub(self.transition_start_time) as f32) / TTT_PERIOD;
        let alpha = match self.transition_type {
            EAnimation::AnimIn => elapsed,
            EAnimation::AnimOut => 1.0 - elapsed,
            EAnimation::AnimNo => return true,
        };
        if (self.transition_type == EAnimation::AnimIn && alpha < 1.0)
            || (self.transition_type == EAnimation::AnimOut && alpha > 0.0)
        {
            env.enable_alpha_factor(alpha);
            self.draw(env);
            env.disable_alpha_factor();
            return false;
        }
        true
    }

    /// C: `IsMaximized() const` (`BaseWindow.h:67`): не скрыто
    /// (`QMF_HIDDEN` не взведён), рендер-позиция (0,0), рендер-размер в
    /// диапазонах `[scrWidth-1, scrWidth+1]` x `[scrHeight-1, scrHeight+1]`
    /// (`gpGlobals` — через [`WindowEngine::screen_size`]).
    pub fn is_maximized<E: WindowEngine>(&self, env: &E) -> bool {
        let (scr_width, scr_height) = env.screen_size();
        self.i_flags & QMF_HIDDEN == 0
            && self.sc_pos == Point::ZERO
            && isrange(scr_width - 1, self.sc_size.w, scr_width + 1)
            && isrange(scr_height - 1, self.sc_size.h, scr_height + 1)
    }

    /// Базовая часть `CMenuBaseItem::KeyValueData` (`BaseItem.cpp:225`),
    /// достижимая из окна: геометрия в само окно, `labelText` -> `szName`,
    /// `textAlignment` (`west`/`east`, иначе `Con_DPrintf`). Ветки
    /// `visible`/`enabled` здесь недостижимы (окно перехватывает их раньше)
    /// и потому не реализованы — в C они бы звали виртуальные
    /// `SetVisibility`/`Hide`/`Show` окна. Возврат всегда `true`.
    fn base_key_value_data<E: BaseWindowEnv>(
        &mut self,
        env: &mut E,
        key: &str,
        data: &str,
    ) -> bool {
        match key {
            "xpos" | "ypos" | "wide" | "tall" => {
                apply_base_item_geometry(&mut self.pos, &mut self.size, key, data);
            }
            "labelText" => {
                // C: комментарий про Localize закомментирован, имя —
                // копия data (m_bAllocName = true).
                self.name = data.to_string();
            }
            "textAlignment" => match data {
                "west" => self.text_alignment = QM_LEFT,
                "east" => self.text_alignment = QM_RIGHT,
                other => env.log(&format!(
                    "KeyValueData: unknown textAlignment {other}\n"
                )),
            },
            _ => {}
        }
        true
    }

    /// C: `KeyValueData(key, data)` (`BaseWindow.cpp:160`): `enabled`/
    /// `visible` — пустая ветка, `true` без применения (quirk); геометрия —
    /// сначала в `background`, затем возврат базового разбора в само окно;
    /// прочее — базовый разбор. Возвращает `true` во всех ветках.
    pub fn key_value_data<E: BaseWindowEnv>(
        &mut self,
        env: &mut E,
        key: &str,
        data: &str,
    ) -> bool {
        if key == "enabled" || key == "visible" {
            return true;
        }
        if matches!(key, "xpos" | "ypos" | "wide" | "tall") {
            let _ = self.background.key_value_data(key, data);
        }
        self.base_key_value_data(env, key, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mock-окружение: порядок всех вызовов в `events`, курсор/время/экран
    /// настраиваемы, видимость стека и возвраты базы — пресеты.
    #[derive(Debug)]
    struct MockEnv {
        events: Vec<String>,
        cursor: Point,
        time: i32,
        screen: (i32, i32),
        base_key_down: bool,
        base_key_up: bool,
        is_visible_result: bool,
        main_stack: WindowStackId,
    }

    impl MockEnv {
        fn new() -> Self {
            Self {
                events: Vec::new(),
                cursor: Point::new(10, 20),
                time: 1000,
                screen: (800, 600),
                base_key_down: false,
                base_key_up: false,
                is_visible_result: false,
                main_stack: MAIN_MENU_STACK_ID,
            }
        }
        fn joined(&self) -> String {
            self.events.join("|")
        }
    }

    impl ItemsHolderBehavior for MockEnv {
        fn init(&mut self) {
            self.events.push("init".into());
        }
        fn vid_init(&mut self) {
            self.events.push("vid_init".into());
        }
        fn reload(&mut self) {
            self.events.push("reload".into());
        }
        fn mouse_move(&mut self, x: i32, y: i32) -> bool {
            self.events.push(format!("mouse_move:{x},{y}"));
            true
        }
        fn key_down(&mut self, key: i32) -> bool {
            self.events.push(format!("base_key_down:{key}"));
            self.base_key_down
        }
        fn key_up(&mut self, key: i32) -> bool {
            self.events.push(format!("base_key_up:{key}"));
            self.base_key_up
        }
        fn draw(&mut self) {
            self.events.push("base_draw".into());
        }
        fn calc_items_positions(&mut self) {
            self.events.push("calc_items_positions".into());
        }
    }

    impl WindowEngine for MockEnv {
        fn cursor(&self) -> Point {
            self.cursor
        }
        fn real_time_ms(&self) -> i32 {
            self.time
        }
        fn screen_size(&self) -> (i32, i32) {
            self.screen
        }
        fn play_local_sound_direct(&mut self, name: &str) {
            self.events.push(format!("sound:{name}"));
        }
        fn client_cmd(&mut self, immediate: bool, command: &str) {
            self.events.push(format!("cmd:{immediate}:{command:?}"));
        }
        fn enable_alpha_factor(&mut self, alpha: f32) {
            self.events.push(format!("enable_alpha:{alpha}"));
        }
        fn disable_alpha_factor(&mut self) {
            self.events.push("disable_alpha".into());
        }
        fn log(&mut self, message: &str) {
            self.events.push(format!("log:{message}"));
        }
        fn is_main_menu_stack(&self, stack_id: WindowStackId) -> bool {
            stack_id == self.main_stack
        }
        fn stack_add(&mut self, stack_id: WindowStackId, window_id: WindowId) {
            self.events.push(format!("stack_add:{stack_id}:{window_id}"));
        }
        fn stack_remove(&mut self, stack_id: WindowStackId, window_id: WindowId) {
            self.events
                .push(format!("stack_remove:{stack_id}:{window_id}"));
        }
        fn stack_is_visible(
            &self,
            stack_id: WindowStackId,
            window_id: WindowId,
            i_flags: u32,
        ) -> bool {
            assert_eq!(stack_id, MAIN_MENU_STACK_ID);
            assert_eq!(window_id, 42);
            assert_eq!(i_flags, 7);
            self.is_visible_result
        }
    }

    fn window42() -> MenuBaseWindow {
        MenuBaseWindow::with_id(42, "Test Window")
    }

    #[test]
    fn ctor_defaults() {
        let w = MenuBaseWindow::new();
        assert_eq!(w.name, "Unnamed Window");
        assert!(!w.allow_drag);
        assert!(!w.is_holding());
        assert_eq!(w.transition_type, EAnimation::AnimNo);
        assert_eq!(w.window_stack(), MAIN_MENU_STACK_ID);
        assert_eq!(w.parent_id(), None);
        assert!(!w.is_root());
        assert!(w.is_window());
        assert!(w.is_absolute_positioned());
        assert_eq!(MenuBaseWindow::default().name, "Unnamed Window");

        let w = MenuBaseWindow::with_name("Dialog");
        assert_eq!(w.name, "Dialog");
        assert_ne!(w.id(), 0);
    }

    #[test]
    fn show_order_and_cursor_reset() {
        let mut env = MockEnv::new();
        let mut w = window42();
        w.set_cursor_values(5, 3);
        w.show(&mut env);
        assert_eq!(
            env.joined(),
            "init|vid_init|reload|stack_add:0:42|mouse_move:10,20"
        );
        assert_eq!(w.cursor(), 0);
        assert_eq!(w.cursor_prev(), -1);
        assert_eq!(w.transition_type, EAnimation::AnimIn);
        assert_eq!(w.transition_start_time(), 1000);
    }

    #[test]
    fn hide_main_stack_plays_direct_sound_before_remove() {
        let mut env = MockEnv::new();
        let mut w = window42();
        w.hide(&mut env);
        assert_eq!(
            env.joined(),
            format!("sound:{UI_SOUND_OUT}|stack_remove:0:42")
        );
        assert_eq!(w.transition_type, EAnimation::AnimOut);
        assert_eq!(w.transition_start_time(), 1000);
    }

    #[test]
    fn hide_foreign_stack_is_silent() {
        let mut env = MockEnv::new();
        let mut w = window42();
        w.set_window_stack(777);
        w.hide(&mut env);
        assert_eq!(env.joined(), "stack_remove:777:42");
    }

    #[test]
    fn escape_hides_and_plays_item_sound() {
        let mut env = MockEnv::new();
        let mut w = window42();
        assert!(w.key_down(&mut env, K_ESCAPE));
        // Hide(): прямой звук (главный стек) + remove; затем элементный
        // PlayLocalSound — второй такой же звук.
        assert_eq!(
            env.joined(),
            format!(
                "sound:{UI_SOUND_OUT}|stack_remove:0:42|sound:{UI_SOUND_OUT}"
            )
        );
        assert_eq!(w.transition_type, EAnimation::AnimOut);

        // K_B_BUTTON — тоже Escape.
        env.events.clear();
        assert!(w.key_down(&mut env, K_B_BUTTON));
        assert!(env.joined().contains("stack_remove"));
    }

    #[test]
    fn escape_sound_suppressed_by_silent_but_hide_direct_sound_stays() {
        let mut env = MockEnv::new();
        let mut w = window42();
        w.i_flags |= QMF_SILENT;
        assert!(w.key_down(&mut env, K_ESCAPE));
        // Только прямой звук из Hide(), элементный подавлен флагом.
        assert_eq!(
            env.joined(),
            format!("sound:{UI_SOUND_OUT}|stack_remove:0:42")
        );
    }

    #[test]
    fn key_down_up_delegate_to_base() {
        let mut env = MockEnv::new();
        env.base_key_down = true;
        env.base_key_up = true;
        let mut w = window42();
        assert!(w.key_down(&mut env, 65));
        assert!(w.key_up(&mut env, 65));
        assert_eq!(env.joined(), "base_key_down:65|base_key_up:65");
        assert!(!w.is_holding());
    }

    #[test]
    fn mouse1_starts_and_ends_drag_only_when_allowed() {
        let mut env = MockEnv::new();
        let mut w = window42();
        // Drag запрещён: K_MOUSE1 уходит в базу, holding не взводится.
        assert!(!w.key_down(&mut env, K_MOUSE1));
        assert!(!w.is_holding());

        w.allow_drag = true;
        env.cursor = Point::new(33, 44);
        let _ = w.key_down(&mut env, K_MOUSE1);
        assert!(w.is_holding());
        assert_eq!(w.hold_offset(), Point::new(33, 44));

        let _ = w.key_up(&mut env, K_MOUSE1);
        assert!(!w.is_holding());
        assert_eq!(w.hold_offset(), Point::new(33, 44));
    }

    #[test]
    fn draw_drags_window_and_recalcs_items() {
        let mut env = MockEnv::new();
        let mut w = window42();
        w.allow_drag = true;
        w.set_render_position(Point::new(100, 100));
        env.cursor = Point::new(150, 130);
        w.drag_drop(&env, true);
        // Курсор ушёл на (+20, -10) с момента нажатия.
        env.cursor = Point::new(170, 120);
        w.draw(&mut env);
        assert_eq!(w.render_position(), Point::new(120, 90));
        assert_eq!(w.hold_offset(), Point::new(170, 120));
        assert_eq!(env.joined(), "calc_items_positions|base_draw");
    }

    #[test]
    fn draw_no_drag_for_root_or_when_not_holding() {
        let mut env = MockEnv::new();
        let mut w = window42();
        w.allow_drag = true;
        w.set_render_position(Point::new(100, 100));
        w.set_root(true);
        env.cursor = Point::new(150, 130);
        w.drag_drop(&env, true);
        env.cursor = Point::new(200, 200);
        w.draw(&mut env);
        assert_eq!(w.render_position(), Point::new(100, 100));
        assert_eq!(env.joined(), "base_draw");

        // Root снят, но drag отпущен: тоже без сдвига.
        let mut env2 = MockEnv::new();
        let mut w2 = window42();
        w2.allow_drag = true;
        w2.set_render_position(Point::new(5, 5));
        env2.cursor = Point::new(50, 50);
        w2.draw(&mut env2);
        assert_eq!(w2.render_position(), Point::new(5, 5));
        assert_eq!(env2.joined(), "base_draw");
    }

    #[test]
    fn draw_animation_in_and_out() {
        let mut env = MockEnv::new();
        let mut w = window42();
        w.enable_transition(&env, EAnimation::AnimIn); // start = 1000
        env.time = 1100; // alpha = 0.5
        assert!(!w.draw_animation(&mut env));
        assert_eq!(env.joined(), "enable_alpha:0.5|base_draw|disable_alpha");

        env.events.clear();
        env.time = 1200; // alpha = 1.0 — анимация кончилась
        assert!(w.draw_animation(&mut env));
        assert!(env.events.is_empty());

        env.time = 1000;
        w.enable_transition(&env, EAnimation::AnimOut);
        assert!(!w.draw_animation(&mut env)); // alpha = 1.0 > 0
        assert_eq!(env.joined(), "enable_alpha:1|base_draw|disable_alpha");

        env.events.clear();
        env.time = 1200; // alpha = 0.0 — кончилась
        assert!(w.draw_animation(&mut env));
        assert!(env.events.is_empty());
    }

    #[test]
    fn draw_animation_no_type_is_instantly_done() {
        let mut env = MockEnv::new();
        let mut w = window42();
        assert!(w.draw_animation(&mut env));
        assert!(env.events.is_empty());
    }

    #[test]
    fn disable_transition_only_clears_type() {
        let env = MockEnv::new();
        let mut w = window42();
        w.enable_transition(&env, EAnimation::AnimIn);
        w.disable_transition();
        assert_eq!(w.transition_type, EAnimation::AnimNo);
        assert_eq!(w.transition_start_time(), 1000); // не тронуто
    }

    #[test]
    fn is_maximized_rules() {
        let env = MockEnv::new(); // 800x600
        let mut w = window42();
        w.set_render_size(Size::new(800, 600));
        assert!(w.is_maximized(&env));
        // Границы isrange включительно: ±1 допустимо.
        w.sc_size = Size::new(801, 599);
        assert!(w.is_maximized(&env));
        w.sc_size = Size::new(802, 600);
        assert!(!w.is_maximized(&env));
        // Позиция не (0,0) — уже не maximized.
        w.sc_size = Size::new(800, 600);
        w.set_render_position(Point::new(1, 0));
        assert!(!w.is_maximized(&env));
        w.set_render_position(Point::ZERO);
        // Скрыто (QMF_HIDDEN) — не maximized.
        w.i_flags |= QMF_HIDDEN;
        assert!(!w.is_maximized(&env));
    }

    #[test]
    fn save_and_pop_menu_saves_then_hides() {
        let mut env = MockEnv::new();
        let mut w = window42();
        w.save_and_pop_menu(&mut env);
        assert_eq!(
            env.joined(),
            format!("cmd:false:\"trysaveconfig\\n\"|sound:{UI_SOUND_OUT}|stack_remove:0:42")
        );
    }

    #[test]
    fn is_visible_forwards_to_stack() {
        let mut env = MockEnv::new();
        let w = window42();
        let mut w2 = w.clone();
        w2.i_flags = 7;
        env.is_visible_result = true;
        assert!(w2.is_visible(&env));
        env.is_visible_result = false;
        assert!(!w2.is_visible(&env));
    }

    #[test]
    fn link_and_parent() {
        let mut w = window42();
        assert_eq!(w.parent_id(), None);
        w.link(Some(9001));
        assert_eq!(w.parent_id(), Some(9001));
        w.link(None);
        assert_eq!(w.parent_id(), None);
    }

    #[test]
    fn key_value_enabled_visible_swallowed() {
        let mut env = MockEnv::new();
        let mut w = window42();
        assert!(w.key_value_data(&mut env, "enabled", "0"));
        assert!(w.key_value_data(&mut env, "visible", "0"));
        // Quirk: пустая ветка — флаги/видимость не изменились.
        assert_eq!(w.i_flags, 0);
        assert!(env.events.is_empty());
    }

    #[test]
    fn key_value_geometry_applies_to_background_and_window() {
        let mut env = MockEnv::new();
        let mut w = window42();
        // xpos: центр c+10 -> 330 * 1.6 = 528.
        assert!(w.key_value_data(&mut env, "xpos", "c10"));
        assert_eq!(w.pos.x, 528);
        assert_eq!(w.background.pos.x, 528);
        // ypos: отрицательный -> +480: -80+480=400 * 1.6 = 640.
        assert!(w.key_value_data(&mut env, "ypos", "-80"));
        assert_eq!(w.pos.y, 640);
        assert_eq!(w.background.pos.y, 640);
        // wide/tall: 100*1.6=160, 50*1.6=80.
        assert!(w.key_value_data(&mut env, "wide", "100"));
        assert!(w.key_value_data(&mut env, "tall", "50"));
        assert_eq!(w.size, Size::new(160, 80));
        assert_eq!(w.background.size, Size::new(160, 80));
        // xpos без центра, неотрицательный: 200*1.6=320.
        assert!(w.key_value_data(&mut env, "xpos", "200"));
        assert_eq!(w.pos.x, 320);
    }

    #[test]
    fn key_value_label_and_alignment_via_base() {
        let mut env = MockEnv::new();
        let mut w = window42();
        assert!(w.key_value_data(&mut env, "labelText", "New Name"));
        assert_eq!(w.name, "New Name");
        assert!(w.key_value_data(&mut env, "textAlignment", "west"));
        assert_eq!(w.text_alignment(), QM_LEFT);
        assert!(w.key_value_data(&mut env, "textAlignment", "east"));
        assert_eq!(w.text_alignment(), QM_RIGHT);
        // Неизвестное выравнивание: Con_DPrintf оригинала, возврат true.
        assert!(w.key_value_data(&mut env, "textAlignment", "north"));
        assert_eq!(
            env.joined(),
            "log:KeyValueData: unknown textAlignment north\n"
        );
        // Неизвестный ключ: true без эффектов.
        assert!(w.key_value_data(&mut env, "whatever", "x"));
    }

    #[test]
    fn c_atoi_matches_c_semantics() {
        assert_eq!(c_atoi("42"), 42);
        assert_eq!(c_atoi("  -7xyz"), -7);
        assert_eq!(c_atoi("+12"), 12);
        assert_eq!(c_atoi(""), 0);
        assert_eq!(c_atoi("abc"), 0);
        assert_eq!(c_atoi("-"), 0);
    }

    #[test]
    fn noop_env_defaults() {
        let mut env = NoopBaseWindowEnv::default();
        assert_eq!(env.screen_size(), (800, 600));
        let mut w = window42();
        w.show(&mut env);
        assert_eq!(w.transition_type, EAnimation::AnimIn);
        assert!(!w.is_visible(&env));
        env.play_local_sound_direct("x"); // no-op, без паники
    }
}
