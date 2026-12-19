//! Порт `CMenuItemsHolder` (mainui/controls/ItemsHolder.h/.cpp, a1batross, GPLv3).
//!
//! Контрол-владелец списка `CMenuBaseItem`: навигация курсора (стрелки/Tab,
//! `AdjustCursor` со wrap), маршрутизация Key/Char/MouseMove (включая
//! `QMF_EVENTSIGNOREFOCUS`-broadcast и `m_pItemAtCursorOnDown` для release),
//! фокусные события `QM_GOTFOCUS`/`QM_LOSTFOCUS`, загрузка `.res`
//! (`LoadRES` + `RES_ExpectString`), именованные события.
//!
//! Движковые зависимости (`UI_CursorInRect`, `uiStatic.realTime`,
//! `ui_borderclip`, `EngFuncs::COM_LoadFile`, `Con_DPrintf`,
//! `UI_DrawRectangle`, `PlayLocalSound` базы) вынесены в локальные трейты
//! [`MenuItem`] / [`EngineHooks`] — помечены `dedup: заменить каноническим
//! портом CMenuBaseItem/движка при интеграции`.
//!
//! Отличия от C++ (вынужденные):
//! - владение: `Vec<I>` вместо `CUtlVector<CMenuBaseItem*>`; указатели
//!   заменены индексами (`m_pItemAtCursorOnDown: Option<usize>`,
//!   `SetCursorToItem`/`RemoveItem` — по индексу, не по ссылке);
//! - `CMenuBaseItem` — трейт [`MenuItem`] с дефолтами по BaseItem.h
//!   (`IsVisible`, `ToggleInactive`, `SetInactive`, `PlayLocalSound`-гейт);
//! - виртуальные `_Init`/`_VidInit` — опциональные fn-хуки поля́ми;
//! - `COM_ParseFile` — локальный реплицирующий токенизатор (common.c:31-116).
//! - `MouseMove`: C++-блок после цикла (`if (!i)`) — мёртвый код
//!   (`i == -1` после reverse-цикла): сохранён как есть, плюс bounds-guard.

const fn bit(n: u32) -> u32 {
    1u32 << n
}

// ---------------------------------------------------------------------------
// Dedup-константы: Primitive.h:52-70 (флаги QMF_*), EventSystem.h:67-75,
// engine/keydefs.h, BaseMenu.cpp:64 (uiSoundMove=""), Utils.h:79-82 (PackRGBA).
// ---------------------------------------------------------------------------

pub const QMF_GRAYED: u32 = bit(1);
pub const QMF_INACTIVE: u32 = bit(2);
pub const QMF_DROPSHADOW: u32 = bit(4);
pub const QMF_SILENT: u32 = bit(5);
pub const QMF_HASMOUSEFOCUS: u32 = bit(6);
pub const QMF_MOUSEONLY: u32 = bit(7);
pub const QMF_NOTIFY: u32 = bit(9);
pub const QMF_HASKEYBOARDFOCUS: u32 = bit(11);
pub const QMF_DIALOG: u32 = bit(12);
pub const QMF_DISABLESCAILING: u32 = bit(13);
pub const QMF_EVENTSIGNOREFOCUS: u32 = bit(14);
pub const QMF_CLOSING: u32 = bit(29);
pub const QMF_HIDDENBYPARENT: u32 = bit(30);
pub const QMF_HIDDEN: u32 = bit(31);

pub const QM_GOTFOCUS: i32 = 1;
pub const QM_LOSTFOCUS: i32 = 2;
pub const QM_RELEASED: i32 = 3;
pub const QM_CHANGED: i32 = 4;
pub const QM_PRESSED: i32 = 5;
pub const QM_IMRESIZED: i32 = 6;

pub const K_TAB: i32 = 9;
pub const K_ENTER: i32 = 13;
pub const K_UPARROW: i32 = 128;
pub const K_DOWNARROW: i32 = 129;
pub const K_LEFTARROW: i32 = 130;
pub const K_RIGHTARROW: i32 = 131;
pub const K_KP_UPARROW: i32 = 161;
pub const K_KP_LEFTARROW: i32 = 163;
pub const K_KP_RIGHTARROW: i32 = 165;
pub const K_KP_DOWNARROW: i32 = 167;
pub const K_MOUSE1: i32 = 241;
pub const K_MOUSE2: i32 = 243;
pub const K_MOUSE3: i32 = 242;
pub const K_MOUSE4: i32 = 244;
pub const K_MOUSE5: i32 = 245;

/// `uiSoundMove` (BaseMenu.cpp:64) — в Xash3D пустая строка.
pub const UI_SOUND_MOVE: &str = "";

/// `UI::Key::IsMouse` (Utils.h:243-255). dedup.
pub fn is_mouse_key(key: i32) -> bool {
    matches!(key, K_MOUSE1 | K_MOUSE2 | K_MOUSE3 | K_MOUSE4 | K_MOUSE5)
}

/// `PackRGBA` (Utils.h:79-82). dedup.
pub const fn pack_rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}

/// Красная рамка `ui_borderclip` в `Draw`: `PackRGBA(255,0,0,255)`.
pub const BORDER_CLIP_RGBA: u32 = pack_rgba(255, 0, 0, 255);

/// dedup wave2: `Point`/`Size` — канон `xtypes` (Primitive.h). Локальный
/// `impl new` удалён: канонический `new` тождествен по сигнатуре.
pub use xtypes::{Point, Size};

// ---------------------------------------------------------------------------
// EngineHooks — шов окружения (dedup).
// ---------------------------------------------------------------------------

/// Глобалы движка, которые C++-код ItemsHolder.cpp читает напрямую:
/// `UI_CursorInRect` (BaseMenu.cpp:149-156, курсор — глобальный
/// `uiStatic.cursorX/Y`), `uiStatic.realTime`, `ui_borderclip->value`,
/// `EngFuncs::COM_LoadFile`, `Con_DPrintf`, `UI_DrawRectangle`.
pub trait EngineHooks {
    /// `UI_CursorInRect(pos, size)` — попадание глобального курсора в rect
    /// (включительно по обеим границам, BaseMenu.cpp:149-156).
    fn cursor_in_rect(&self, pos: Point, size: Size) -> bool;
    /// `uiStatic.realTime`.
    fn real_time(&self) -> i32;
    /// `ui_borderclip->value != 0`.
    fn border_clip(&self) -> bool;
    /// `UI_DrawRectangle(pos, size, rgba)`.
    fn draw_rectangle(&mut self, pos: Point, size: Size, rgba: u32);
    /// `EngFuncs::COM_LoadFile(filename)` -> содержимое файла или `None`.
    fn load_file(&self, filename: &str) -> Option<String>;
    /// `Con_DPrintf(fmt, ...)`.
    fn debug_print(&self, _msg: &str) {}
}

/// Нулевой движок: курсор в (0,0), время 0, borderclip выкл., файлов нет,
/// рисование — no-op. Реальную логику это не заменяет (см. NEEDS).
#[derive(Clone, Copy, Debug, Default)]
pub struct StubEngineHooks {
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub real_time: i32,
    pub border_clip: bool,
}

impl EngineHooks for StubEngineHooks {
    fn cursor_in_rect(&self, pos: Point, size: Size) -> bool {
        if self.cursor_x < pos.x || self.cursor_x > pos.x + size.w {
            return false;
        }
        if self.cursor_y < pos.y || self.cursor_y > pos.y + size.h {
            return false;
        }
        true
    }
    fn real_time(&self) -> i32 {
        self.real_time
    }
    fn border_clip(&self) -> bool {
        self.border_clip
    }
    fn draw_rectangle(&mut self, _pos: Point, _size: Size, _rgba: u32) {}
    fn load_file(&self, _filename: &str) -> Option<String> {
        None
    }
}

// ---------------------------------------------------------------------------
// MenuItem — минимальный шов CMenuBaseItem (BaseItem.h). dedup.
// ---------------------------------------------------------------------------

/// Подмножество `CMenuBaseItem`, которое использует ItemsHolder.cpp.
/// Дефолты повторяют BaseItem.h: `IsVisible` (:86), `ToggleInactive` (:63-66),
/// `SetInactive` (:69-73; внимание: параметр в C++ назван `visible`, но
/// `true` ставит `QMF_INACTIVE`), `PlayLocalSound`-гейт `QMF_SILENT` (:126-132;
/// сам звук — движковый no-op, переопределяется типом айтема).
pub trait MenuItem {
    fn flags(&self) -> u32;
    fn flags_mut(&mut self) -> &mut u32;

    /// `IsVisible()` (BaseItem.h:86).
    fn is_visible(&self) -> bool {
        self.flags() & QMF_HIDDEN == 0
    }

    /// `szTag` — тег для поиска в .res (BaseItem.h:172).
    fn tag(&self) -> Option<&str> {
        None
    }

    /// `m_scPos` (рендер-позиция).
    fn render_pos(&self) -> Point {
        Point::default()
    }
    /// `m_scSize` (рендер-размер).
    fn render_size(&self) -> Size {
        Size::default()
    }

    /// `m_iLastFocusTime`.
    fn last_focus_time(&self) -> i32 {
        0
    }
    fn set_last_focus_time(&mut self, _t: i32) {}

    /// `m_bPressed` (protected в C++; ItemsHolder — friend).
    fn is_pressed(&self) -> bool {
        false
    }
    fn set_pressed(&mut self, _v: bool) {}

    /// `m_pParent != nullptr` — проставляется `AddItem`/`RemoveItem`.
    fn parented(&self) -> bool {
        false
    }
    fn set_parented(&mut self, _v: bool) {}

    fn key_down(&mut self, _key: i32) -> bool {
        false
    }
    fn key_up(&mut self, _key: i32) -> bool {
        false
    }
    /// `Char(int)`.
    fn char_input(&mut self, _ch: i32) {}
    /// `MouseMove(x, y)` (BaseItem.h:60 — по умолчанию `true`).
    fn mouse_move(&mut self, _x: i32, _y: i32) -> bool {
        true
    }

    fn init(&mut self) {}
    fn vid_init(&mut self) {}
    fn reload(&mut self) {}
    fn draw(&mut self) {}
    fn think(&mut self) {}

    /// `ToggleInactive()` (BaseItem.h:63-66).
    fn toggle_inactive(&mut self) {
        *self.flags_mut() ^= QMF_INACTIVE;
    }
    /// `SetInactive(inactive)` (BaseItem.h:69-73, ItemsHolder.cpp:303-307).
    fn set_inactive(&mut self, inactive: bool) {
        if inactive {
            *self.flags_mut() |= QMF_INACTIVE;
        } else {
            *self.flags_mut() &= !QMF_INACTIVE;
        }
    }

    fn calc_position(&mut self) {}
    fn calc_sizes(&mut self) {}

    /// `_Event(ev)` — `QM_GOTFOCUS`/`QM_LOSTFOCUS` из `CursorMoved`.
    fn on_event(&mut self, _ev: i32) {}

    /// `PlayLocalSound(name)` (BaseItem.h:126-132): `QMF_SILENT` глушит.
    fn play_local_sound(&mut self, _name: &str) {
        if self.flags() & QMF_SILENT != 0 {
            return;
        }
        // движковый EngFuncs::PlayLocalSound — шов на тип айтема (dedup).
    }

    /// `KeyValueData(key, data)` — применение пары из .res.
    fn key_value_data(&mut self, _key: &str, _data: &str) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// CEventCallback (EventSystem.h:85-161) — только та часть, что нужна здесь:
// хранение имени + факт «callback задан» для RegisterNamedEvent/FindEventByName.
// ---------------------------------------------------------------------------

/// `EventCallback` как функция над айтемом + extradata.
pub type ItemEventFn = fn(&mut dyn MenuItem, Option<usize>);

fn noop_item_event(_item: &mut dyn MenuItem, _extra: Option<usize>) {}

/// Минимальный `CEventCallback`. dedup: на интеграции заменить каноническим
/// портом EventSystem (union из 4 видов колбэков маппится на enum).
#[derive(Clone, Debug)]
pub struct EventCallback {
    /// `szName` — имя для поиска по .res (EventSystem.h:149).
    pub sz_name: Option<String>,
    pub cb: Option<ItemEventFn>,
    /// `pExtra`.
    pub extra: Option<usize>,
}

impl Default for EventCallback {
    fn default() -> Self {
        Self {
            sz_name: None,
            cb: None,
            extra: None,
        }
    }
}

impl EventCallback {
    pub fn new(cb: ItemEventFn, extra: Option<usize>) -> Self {
        Self {
            sz_name: None,
            cb: Some(cb),
            extra,
        }
    }

    /// `CEventCallback::NoopCb` (EventSystem.h:126).
    pub fn noop() -> Self {
        Self::new(noop_item_event, None)
    }

    /// `operator bool()` (EventSystem.h:98-108).
    pub fn is_set(&self) -> bool {
        self.cb.is_some()
    }
}

// ---------------------------------------------------------------------------
// Результат FindItemByTag: в C++ возвращается `this` (сам холдер) либо айтем.
// ---------------------------------------------------------------------------

/// `CMenuBaseItem*` из `FindItemByTag` как значение: сам холдер или индекс.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindTarget {
    /// Совпал собственный `szTag` холдера — возвращается `this`.
    Holder,
    /// Индекс в `items`.
    Item(usize),
}

/// Виртуальные `_Init`/`_VidInit` подклассов (ItemsHolder.h:82-83).
pub type HolderHook<I> = fn(&mut ItemsHolder<I>);

// ---------------------------------------------------------------------------
// CMenuItemsHolder
// ---------------------------------------------------------------------------

pub struct ItemsHolder<I: MenuItem> {
    // m_pItems (ItemsHolder.h:91)
    items: Vec<I>,

    // m_iCursor / m_iCursorPrev (h:88-89), ctor cpp:24 — оба 0.
    cursor: i32,
    cursor_prev: i32,

    // m_events (h:94) — «it's unnecessary to register here, only for searching by res»
    events: Vec<EventCallback>,

    // m_bInit / m_bWrapCursor (=true в ctor, cpp:25) / m_szResFile (h:96-99)
    init: bool,
    wrap_cursor: bool,
    res_file: Option<String>,

    // m_pItemAtCursorOnDown (h:102, private)
    item_at_cursor_on_down: Option<usize>,

    // --- собственное подмножество CMenuBaseItem (база холдера) ---
    /// `iFlags` базы.
    flags: u32,
    /// `szTag` базы (участвует в FindItemByTag до айтемов).
    tag: Option<String>,
    /// `m_scPos` базы; `GetPositionOffset` возвращает его (cpp:657-660).
    sc_pos: Point,
    /// `m_scSize` базы.
    sc_size: Size,
    /// Результат `BaseClass::KeyValueData` (cpp:652-655): база возвращает
    /// false по умолчанию; setter — эмуляция подкласса для .res-ветки `this`.
    base_key_value_data: bool,

    /// `_Init()` подкласса (h:82).
    init_hook: Option<HolderHook<I>>,
    /// `_VidInit()` подкласса (h:83).
    vid_init_hook: Option<HolderHook<I>>,
}

impl<I: MenuItem> Default for ItemsHolder<I> {
    fn default() -> Self {
        Self::new()
    }
}

impl<I: MenuItem> ItemsHolder<I> {
    /// Ctor (cpp:23-29): курсоры 0, `m_bInit=false`, `m_bWrapCursor=true`.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            cursor: 0,
            cursor_prev: 0,
            events: Vec::new(),
            init: false,
            wrap_cursor: true,
            res_file: None,
            item_at_cursor_on_down: None,
            flags: 0,
            tag: None,
            sc_pos: Point::default(),
            sc_size: Size::default(),
            base_key_value_data: false,
            init_hook: None,
            vid_init_hook: None,
        }
    }

    // --- доступы (h:70-76) ---

    pub fn items(&self) -> &[I] {
        &self.items
    }
    pub fn items_mut(&mut self) -> &mut Vec<I> {
        &mut self.items
    }
    /// `GetCursor()` (h:71).
    pub fn cursor(&self) -> i32 {
        self.cursor
    }
    /// `GetCursorPrev()` (h:72).
    pub fn cursor_prev(&self) -> i32 {
        self.cursor_prev
    }
    /// `ItemCount()` (h:73).
    pub fn item_count(&self) -> usize {
        self.items.len()
    }
    /// `WasInit()` (h:74).
    pub fn was_init(&self) -> bool {
        self.init
    }
    pub fn is_wrap_cursor(&self) -> bool {
        self.wrap_cursor
    }
    /// В C++ поле protected (подклассы пишут напрямую) — здесь setter.
    pub fn set_wrap_cursor(&mut self, v: bool) {
        self.wrap_cursor = v;
    }
    /// `SetResourceFilename` (h:76).
    pub fn set_resource_filename(&mut self, filename: Option<&str>) {
        self.res_file = filename.map(str::to_owned);
    }
    pub fn res_file(&self) -> Option<&str> {
        self.res_file.as_deref()
    }

    // --- собственное/BaseItem-состояние холдера ---

    pub fn flags(&self) -> u32 {
        self.flags
    }
    pub fn flags_mut(&mut self) -> &mut u32 {
        &mut self.flags
    }
    pub fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }
    pub fn set_tag(&mut self, tag: Option<&str>) {
        self.tag = tag.map(str::to_owned);
    }
    /// `GetPositionOffset() const` -> `m_scPos` (cpp:657-660, h:47).
    pub fn get_position_offset(&self) -> Point {
        self.sc_pos
    }
    pub fn set_position(&mut self, pos: Point) {
        self.sc_pos = pos;
    }
    pub fn render_size(&self) -> Size {
        self.sc_size
    }
    pub fn set_render_size(&mut self, size: Size) {
        self.sc_size = size;
    }
    /// `IsWindow() { return false; }` (h:48).
    pub fn is_window(&self) -> bool {
        false
    }
    /// `KeyValueData` базы (cpp:652-655) — результат задаётся подклассом.
    pub fn set_base_key_value_data(&mut self, v: bool) {
        self.base_key_value_data = v;
    }
    pub fn key_value_data(&self, _key: &str, _data: &str) -> bool {
        self.base_key_value_data
    }

    /// `_Init` подкласса (h:82).
    pub fn set_init_hook(&mut self, hook: Option<HolderHook<I>>) {
        self.init_hook = hook;
    }
    /// `_VidInit` подкласса (h:83).
    pub fn set_vid_init_hook(&mut self, hook: Option<HolderHook<I>>) {
        self.vid_init_hook = hook;
    }

    // --- внутренние хелперы по индексам ---

    fn item_mut_at(&mut self, idx: i32) -> Option<&mut I> {
        if idx < 0 {
            return None;
        }
        self.items.get_mut(idx as usize)
    }

    /// Индекс айтема по курсору, если он «может иметь фокус»:
    /// в диапазоне и без `QMF_INACTIVE` (cpp:397-407).
    fn item_at_cursor_index(&self) -> Option<usize> {
        if self.cursor < 0 || self.cursor as usize >= self.items.len() {
            return None;
        }
        let idx = self.cursor as usize;
        if self.items[idx].flags() & QMF_INACTIVE != 0 {
            return None;
        }
        Some(idx)
    }

    /// Индекс айтема по `m_iCursorPrev` с тем же правилом (cpp:409-419).
    fn item_at_cursor_prev_index(&self) -> Option<usize> {
        if self.cursor_prev < 0 || self.cursor_prev as usize >= self.items.len() {
            return None;
        }
        let idx = self.cursor_prev as usize;
        if self.items[idx].flags() & QMF_INACTIVE != 0 {
            return None;
        }
        Some(idx)
    }

    /// `ItemAtCursor()` (cpp:397-407) — ссылка или `None`.
    pub fn item_at_cursor(&self) -> Option<&I> {
        self.item_at_cursor_index().map(|idx| &self.items[idx])
    }
    pub fn item_at_cursor_mut(&mut self) -> Option<&mut I> {
        // индекс считаем до мутабельного доступа (иначе borrow rules)
        if self.cursor < 0 || self.cursor as usize >= self.items.len() {
            return None;
        }
        let idx = self.cursor as usize;
        if self.items[idx].flags() & QMF_INACTIVE != 0 {
            return None;
        }
        self.items.get_mut(idx)
    }

    /// `ItemAtCursorPrev()` (cpp:409-419).
    pub fn item_at_cursor_prev(&self) -> Option<&I> {
        self.item_at_cursor_prev_index()
            .map(|idx| &self.items[idx])
    }
    pub fn item_at_cursor_prev_mut(&mut self) -> Option<&mut I> {
        if self.cursor_prev < 0 || self.cursor_prev as usize >= self.items.len() {
            return None;
        }
        let idx = self.cursor_prev as usize;
        if self.items[idx].flags() & QMF_INACTIVE != 0 {
            return None;
        }
        self.items.get_mut(idx)
    }

    /// `GetItemByIndex(idx)` (h:60-65): валидный индекс — айтем, иначе `None`.
    pub fn get_item_by_index(&self, idx: i32) -> Option<&I> {
        if idx < 0 {
            return None;
        }
        self.items.get(idx as usize)
    }
    pub fn get_item_by_index_mut(&mut self, idx: i32) -> Option<&mut I> {
        if idx < 0 {
            return None;
        }
        self.items.get_mut(idx as usize)
    }

    // --- AddItem / RemoveItem (cpp:508-523) ---

    /// `AddItem(item)` (cpp:508-515): в хвост, parent=this, снять
    /// `QMF_HASMOUSEFOCUS|QMF_HIDDENBYPARENT`, затем `item.Init()`.
    pub fn add_item(&mut self, item: I) {
        self.items.push(item);
        let last = self.items.last_mut().expect("just pushed");
        last.set_parented(true);
        *last.flags_mut() &= !(QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT);
        last.init();
    }

    /// `RemoveItem(item)` (cpp:517-523): нашёл и удалил — parent=NULL.
    /// В C++ поиск по указателю; здесь — по индексу, возвращает удалённый айтем.
    pub fn remove_item_at(&mut self, idx: usize) -> Option<I> {
        if idx >= self.items.len() {
            return None;
        }
        let mut item = self.items.remove(idx);
        item.set_parented(false);
        Some(item)
    }

    /// `FindItemByTag(tag)` (cpp:421-439): сначала собственный `szTag`
    /// холдера (`this`), затем айтемы по порядку; `None` tag — `None`.
    pub fn find_item_by_tag(&self, tag: &str) -> Option<FindTarget> {
        if let Some(own) = self.tag.as_deref() {
            if own == tag {
                return Some(FindTarget::Holder);
            }
        }
        for (i, item) in self.items.iter().enumerate() {
            if let Some(t) = item.tag() {
                if t == tag {
                    return Some(FindTarget::Item(i));
                }
            }
        }
        None
    }

    /// Индекс айтема по тегу (без ветки `this`).
    pub fn item_index_by_tag(&self, tag: &str) -> Option<usize> {
        match self.find_item_by_tag(tag) {
            Some(FindTarget::Item(idx)) => Some(idx),
            _ => None,
        }
    }

    // --- Жизненный цикл: Init/VidInit/Reload (cpp:262-307) ---

    /// `Init()` (cpp:262-274): один раз — `m_bInit=true`, `_Init()`,
    /// затем `LoadRES(m_szResFile)` если имя задано.
    pub fn init(&mut self, eng: &mut dyn EngineHooks) {
        if !self.was_init() {
            self.init = true;
            if let Some(hook) = self.init_hook {
                hook(self);
            }
            if let Some(file) = self.res_file.clone() {
                self.load_res(&file, eng);
            }
        }
    }

    /// `VidInit()` (cpp:276-283): `_VidInit()`, позиция/размеры базы,
    /// `VidInitItems()`.
    pub fn vid_init(&mut self) {
        if let Some(hook) = self.vid_init_hook {
            hook(self);
        }
        self.calc_own_position();
        self.calc_own_sizes();
        self.vid_init_items();
    }

    /// Собственный `CalcPosition()` базы — логика BaseItem.cpp, другой батч:
    /// здесь no-op, `sc_pos` задаётся снаружи (см. NEEDS).
    pub fn calc_own_position(&mut self) {}
    /// Собственный `CalcSizes()` базы — аналогично no-op (см. NEEDS).
    pub fn calc_own_sizes(&mut self) {}

    /// `VidInitItems()` (cpp:291-295, protected в C++).
    pub fn vid_init_items(&mut self) {
        for item in &mut self.items {
            item.vid_init();
        }
    }

    /// `Reload()` (cpp:285-289).
    pub fn reload(&mut self) {
        for item in &mut self.items {
            item.reload();
        }
    }

    /// `ToggleInactive()` (cpp:297-301) — только айтемам, НЕ холдеру.
    pub fn toggle_inactive(&mut self) {
        for item in &mut self.items {
            item.toggle_inactive();
        }
    }

    /// `SetInactive(inactive)` (cpp:303-307) — только айтемам.
    pub fn set_inactive(&mut self, inactive: bool) {
        for item in &mut self.items {
            item.set_inactive(inactive);
        }
    }

    /// `CalcItemsPositions()` (cpp:453-457).
    pub fn calc_items_positions(&mut self) {
        for item in &mut self.items {
            item.calc_position();
        }
    }

    /// `CalcItemsSizes()` (cpp:459-463).
    pub fn calc_items_sizes(&mut self) {
        for item in &mut self.items {
            item.calc_sizes();
        }
    }

    // --- Курсор: CursorMoved/SetCursor/AdjustCursor (cpp:339-506) ---

    /// `CursorMoved()` (cpp:480-506): прежний айтем — `QM_LOSTFOCUS` +
    /// `m_bPressed=false`; новый — `QM_GOTFOCUS` + восстановление pressed,
    /// если он равен `m_pItemAtCursorOnDown`.
    pub fn cursor_moved(&mut self) {
        if self.cursor == self.cursor_prev {
            return;
        }

        if self.cursor_prev >= 0 && (self.cursor_prev as usize) < self.items.len() {
            let idx = self.cursor_prev as usize;
            self.items[idx].on_event(QM_LOSTFOCUS);
            self.items[idx].set_pressed(false);
        }

        if self.cursor >= 0 && (self.cursor as usize) < self.items.len() {
            let idx = self.cursor as usize;
            self.items[idx].on_event(QM_GOTFOCUS);
            if self.item_at_cursor_on_down == Some(idx) {
                self.items[idx].set_pressed(true);
            }
        }
    }

    /// `SetCursor(newCursor, notify)` (cpp:465-478, default notify=true):
    /// вне диапазона / невидимый / `QMF_INACTIVE` — игнорируется.
    pub fn set_cursor(&mut self, new_cursor: i32, notify: bool) {
        if new_cursor < 0 || new_cursor as usize >= self.items.len() {
            return;
        }
        let idx = new_cursor as usize;
        if !self.items[idx].is_visible() || self.items[idx].flags() & QMF_INACTIVE != 0 {
            return;
        }
        self.cursor_prev = self.cursor;
        self.cursor = new_cursor;
        if notify {
            self.cursor_moved();
        }
    }

    /// `SetCursor(newCursor)` с notify=true по умолчанию (h:51).
    pub fn set_cursor_default(&mut self, new_cursor: i32) {
        self.set_cursor(new_cursor, true);
    }

    /// `SetCursorToItem(item, notify)` (cpp:441-451, h:52): в C++ — по
    /// указателю-ссылке; здесь айтем адресуется индексом (см. шапку).
    pub fn set_cursor_to_item(&mut self, idx: usize, notify: bool) {
        if idx < self.items.len() {
            self.set_cursor(idx as i32, notify);
        }
    }

    /// `AdjustCursor(dir)` (cpp:347-395) с goto-wrap — дословно:
    /// пропуск невидимых/`QMF_INACTIVE|QMF_MOUSEONLY`, один wrap;
    /// при повторном выходе за границу — восстановить `m_iCursorPrev`
    /// и `false`; wrap состоялся — вернуть `m_bWrapCursor`.
    pub fn adjust_cursor(&mut self, dir: i32) -> bool {
        let mut wrapped = false;

        'wrap: loop {
            while self.cursor >= 0 && (self.cursor as usize) < self.items.len() {
                let idx = self.cursor as usize;
                let item = &self.items[idx];
                if !item.is_visible()
                    || item.flags() & (QMF_INACTIVE | QMF_MOUSEONLY) != 0
                {
                    self.cursor += dir;
                } else {
                    break;
                }
            }

            if dir > 0 {
                if self.cursor >= self.items.len() as i32 {
                    if wrapped {
                        self.cursor = self.cursor_prev;
                        return false;
                    }
                    self.cursor = 0;
                    wrapped = true;
                    continue 'wrap;
                }
            } else if dir < 0 {
                if self.cursor < 0 {
                    if wrapped {
                        self.cursor = self.cursor_prev;
                        return false;
                    }
                    self.cursor = self.items.len() as i32 - 1;
                    wrapped = true;
                    continue 'wrap;
                }
            }
            break;
        }

        if wrapped {
            self.wrap_cursor
        } else {
            true
        }
    }

    // --- Key / Char / MouseMove (cpp:31-260) ---

    /// `Key(key, down)` (cpp:31-155, private в C++ — здесь pub).
    pub fn key(&mut self, key: i32, down: bool, eng: &mut dyn EngineHooks) -> bool {
        let mut handled = false;

        if !self.items.is_empty() {
            let mut item_idx: Option<usize> = None;

            if down {
                item_idx = self.item_at_cursor_index();
                self.item_at_cursor_on_down = item_idx;
            } else {
                // не слать release тому, кто не получил pressed раньше;
                // и только если его parent — этот холдер (cpp:47-51)
                if let Some(idx) = self.item_at_cursor_on_down {
                    if idx < self.items.len() && self.items[idx].parented() {
                        item_idx = Some(idx);
                    }
                }
                self.item_at_cursor_on_down = None;
            }

            if let Some(idx) = item_idx {
                let (visible, flags, pos, size) = {
                    let it = &self.items[idx];
                    (it.is_visible(), it.flags(), it.render_pos(), it.render_size())
                };
                if visible && flags & (QMF_GRAYED | QMF_INACTIVE) == 0 {
                    // мышиные ключи — только внутри rect айтема (cpp:57-65)
                    if is_mouse_key(key) {
                        if eng.cursor_in_rect(pos, size) {
                            handled = if down {
                                self.items[idx].key_down(key)
                            } else {
                                self.items[idx].key_up(key)
                            };
                            if handled {
                                return handled;
                            }
                        }
                    } else {
                        handled = if down {
                            self.items[idx].key_down(key)
                        } else {
                            self.items[idx].key_up(key)
                        };
                        if handled {
                            return handled;
                        }
                    }
                }
            }

            // QMF_EVENTSIGNOREFOCUS: все, кроме айтема под курсором (cpp:74-94)
            for idx in 0..self.items.len() {
                let flags = self.items[idx].flags();
                if flags & QMF_EVENTSIGNOREFOCUS == 0 {
                    continue;
                }
                if self.item_at_cursor_index() == Some(idx) {
                    continue;
                }
                if flags & (QMF_GRAYED | QMF_INACTIVE) != 0 {
                    continue;
                }
                if !self.items[idx].is_visible() {
                    continue;
                }
                if down {
                    self.items[idx].key_down(key);
                } else {
                    self.items[idx].key_up(key);
                }
            }

            // системные клавиши ждут только down (cpp:96-98)
            if !down {
                return false;
            }

            // навигация по умолчанию (cpp:101-151)
            match key {
                K_UPARROW | K_KP_UPARROW | K_LEFTARROW | K_KP_LEFTARROW => {
                    let cursor_prev_local = self.cursor;
                    self.cursor_prev = self.cursor;
                    self.cursor -= 1;
                    if self.adjust_cursor(-1) {
                        if cursor_prev_local != self.cursor {
                            self.cursor_moved();
                            if let Some(it) = self.item_mut_at(self.cursor) {
                                it.play_local_sound(UI_SOUND_MOVE);
                            }
                            handled = true;
                            if let Some(prev) = self.item_mut_at(self.cursor_prev) {
                                *prev.flags_mut() &= !QMF_HASKEYBOARDFOCUS;
                            }
                            if let Some(cur) = self.item_mut_at(self.cursor) {
                                *cur.flags_mut() |= QMF_HASKEYBOARDFOCUS;
                            }
                        }
                    } else {
                        handled = false;
                    }
                }
                K_DOWNARROW | K_KP_DOWNARROW | K_RIGHTARROW | K_KP_RIGHTARROW | K_TAB => {
                    let cursor_prev_local = self.cursor;
                    self.cursor_prev = self.cursor;
                    self.cursor += 1;
                    if self.adjust_cursor(1) {
                        if cursor_prev_local != self.cursor {
                            self.cursor_moved();
                            if let Some(it) = self.item_mut_at(self.cursor) {
                                it.play_local_sound(UI_SOUND_MOVE);
                            }
                            handled = true;
                            if let Some(prev) = self.item_mut_at(self.cursor_prev) {
                                *prev.flags_mut() &= !QMF_HASKEYBOARDFOCUS;
                            }
                            if let Some(cur) = self.item_mut_at(self.cursor) {
                                *cur.flags_mut() |= QMF_HASKEYBOARDFOCUS;
                            }
                        }
                    } else {
                        handled = false;
                    }
                }
                _ => {}
            }
        }

        handled
    }

    /// `KeyDown(key)` (cpp:157-160).
    pub fn key_down(&mut self, key: i32, eng: &mut dyn EngineHooks) -> bool {
        self.key(key, true, eng)
    }

    /// `KeyUp(key)` (cpp:162-165).
    pub fn key_up(&mut self, key: i32, eng: &mut dyn EngineHooks) -> bool {
        self.key(key, false, eng)
    }

    /// `Char(ch)` (cpp:167-198).
    pub fn char_input(&mut self, ch: i32) {
        if self.items.is_empty() {
            return;
        }

        if let Some(idx) = self.item_at_cursor_index() {
            let it = &self.items[idx];
            if it.is_visible() && it.flags() & (QMF_GRAYED | QMF_INACTIVE) == 0 {
                self.items[idx].char_input(ch);
            }
        }

        for idx in 0..self.items.len() {
            let flags = self.items[idx].flags();
            if flags & QMF_EVENTSIGNOREFOCUS == 0 {
                continue;
            }
            if self.item_at_cursor_index() == Some(idx) {
                continue;
            }
            if flags & (QMF_GRAYED | QMF_INACTIVE) != 0 {
                continue;
            }
            if !self.items[idx].is_visible() {
                continue;
            }
            self.items[idx].char_input(ch);
        }
    }

    /// `MouseMove(x, y)` (cpp:200-260): обратный порядок, первый попавший.
    pub fn mouse_move(&mut self, x: i32, y: i32, eng: &mut dyn EngineHooks) -> bool {
        let mut i: i32 = self.items.len() as i32 - 1;
        while i >= 0 {
            let idx = i as usize;
            let (visible, flags, pos, size) = {
                let it = &self.items[idx];
                (it.is_visible(), it.flags(), it.render_pos(), it.render_size())
            };

            // невидимые/неактивные пропускаются (cpp:214-223)
            if !visible || flags & QMF_INACTIVE != 0 {
                if flags & QMF_HASMOUSEFOCUS != 0 {
                    if !eng.cursor_in_rect(pos, size) {
                        *self.items[idx].flags_mut() &= !QMF_HASMOUSEFOCUS;
                    } else {
                        let rt = eng.real_time();
                        self.items[idx].set_last_focus_time(rt);
                    }
                }
                i -= 1;
                continue;
            }

            // region test; MouseMove не зовётся вне rect (short-circuit, cpp:226)
            let in_rect = eng.cursor_in_rect(pos, size);
            let moved_ok = if in_rect {
                self.items[idx].mouse_move(x, y)
            } else {
                false
            };
            if !in_rect || !moved_ok {
                *self.items[idx].flags_mut() &= !QMF_HASMOUSEFOCUS;
                i -= 1;
                continue;
            }

            if self.cursor != i {
                self.set_cursor(i, true);
                if self.cursor_prev != -1 {
                    if let Some(prev) = self.item_mut_at(self.cursor_prev) {
                        *prev.flags_mut() &= !(QMF_HASMOUSEFOCUS | QMF_HASKEYBOARDFOCUS);
                    }
                }
                let cur = self.cursor;
                if let Some(it) = self.item_mut_at(cur) {
                    it.play_local_sound(UI_SOUND_MOVE);
                }
            }

            let cur = self.cursor;
            if let Some(it) = self.item_mut_at(cur) {
                *it.flags_mut() |= QMF_HASMOUSEFOCUS;
                let rt = eng.real_time();
                it.set_last_focus_time(rt);
            }
            return true;
        }

        // В C++ это `if (!i)` при i==-1 после цикла — недостижимо (cpp:249-257).
        // Сохранено дословно (i==0 никогда не выполнится), плюс bounds-guard:
        // в C++ здесь был бы UB при пустом списке.
        if i == 0 {
            if let Some(it) = self.item_mut_at(self.cursor) {
                *it.flags_mut() &= !QMF_HASMOUSEFOCUS;
                let mouseonly = it.flags() & QMF_MOUSEONLY != 0;
                if mouseonly && self.cursor_prev != -1 {
                    self.cursor = self.cursor_prev;
                }
            }
        }

        false
    }

    // --- Draw / Think (cpp:309-337) ---

    /// `Draw()` (cpp:309-329): пропуск `QMF_HIDDENBYPARENT`/невидимых,
    /// красная рамка при `ui_borderclip`.
    pub fn draw(&mut self, eng: &mut dyn EngineHooks) {
        for idx in 0..self.items.len() {
            let flags = self.items[idx].flags();
            if flags & QMF_HIDDENBYPARENT != 0 {
                continue;
            }
            if !self.items[idx].is_visible() {
                continue;
            }
            self.items[idx].draw();
            // позиция/размер читаются после Draw, как в C++ (cpp:327)
            let (pos, size) = {
                let it = &self.items[idx];
                (it.render_pos(), it.render_size())
            };
            if eng.border_clip() {
                eng.draw_rectangle(pos, size, BORDER_CLIP_RGBA);
            }
        }
    }

    /// `Think()` (cpp:331-337).
    pub fn think(&mut self) {
        for item in &mut self.items {
            item.think();
        }
    }

    // --- Именованные события (cpp:632-650) ---

    /// `RegisterNamedEvent(ev, name)` (cpp:632-639): `ASSERT(name && ev)`.
    pub fn register_named_event(&mut self, mut ev: EventCallback, name: &str) {
        debug_assert!(!name.is_empty());
        debug_assert!(ev.is_set());
        ev.sz_name = Some(name.to_owned());
        self.events.push(ev);
    }

    /// `FindEventByName(name)` (cpp:641-650): первый совпавший или пустой.
    pub fn find_event_by_name(&self, name: &str) -> EventCallback {
        for ev in &self.events {
            if ev.sz_name.as_deref() == Some(name) {
                return ev.clone();
            }
        }
        EventCallback::default()
    }

    pub fn events(&self) -> &[EventCallback] {
        &self.events
    }

    // --- LoadRES (cpp:525-630) ---

    /// `LoadRES(filename)` (cpp:556-630, protected в C++). Формат:
    /// `Name { Tag { k v ... } ... }`. Неизвестные теги пропускаются блоком.
    pub fn load_res(&mut self, filename: &str, eng: &mut dyn EngineHooks) -> bool {
        let text = match eng.load_file(filename) {
            Some(t) => t,
            None => return false,
        };
        let mut parser = ResParser::new(&text);

        // первый токен — имя, только для лога (cpp:565-567);
        // NULL-результат парсера (пустой файл) — провал
        let token = match parser.parse_token() {
            Some(t) => t,
            None => return false,
        };
        eng.debug_print(&format!(
            "Loading res file from {}, name {}\n",
            filename, token
        ));

        if !res_expect_string(&mut parser, "{", true) {
            eng.debug_print("LoadRES: failed to parse, want '{'\n");
            return false;
        }

        loop {
            let token = match parser.parse_token() {
                Some(t) => t,
                None => return false,
            };
            let target = self.find_item_by_tag(&token);

            if !res_expect_string(&mut parser, "{", true) {
                eng.debug_print(&format!(
                    "LoadRES: failed to parse, want '{{', near {}\n",
                    token
                ));
                return false;
            }

            match target {
                Some(FindTarget::Holder) => {
                    // item == this: KeyValueData уходит базе холдера
                    loop {
                        let key = match parser.parse_token() {
                            Some(t) => t,
                            None => return false,
                        };
                        let value = match parser.parse_token() {
                            Some(t) => t,
                            None => return false,
                        };
                        self.key_value_data(&key, &value);
                        if res_expect_string(&mut parser, "}", false) {
                            break;
                        }
                    }
                }
                Some(FindTarget::Item(idx)) => {
                    loop {
                        let key = match parser.parse_token() {
                            Some(t) => t,
                            None => return false,
                        };
                        let value = match parser.parse_token() {
                            Some(t) => t,
                            None => return false,
                        };
                        self.items[idx].key_value_data(&key, &value);
                        if res_expect_string(&mut parser, "}", false) {
                            break;
                        }
                    }
                }
                None => {
                    eng.debug_print(&format!(
                        "LoadRES: cannot find item {}, skipping!\n",
                        token
                    ));
                    while !res_expect_string(&mut parser, "}", true) {}
                }
            }

            if res_expect_string(&mut parser, "}", false) {
                break;
            }
        }

        if !res_expect_string(&mut parser, "}", true) {
            // сообщение как в C++ — буквально want '{' (cpp:625)
            eng.debug_print("LoadRES: failed to parse, want '{'\n");
            return false;
        }

        true
    }
}

// ---------------------------------------------------------------------------
// RES_ExpectString (cpp:525-548) + COM_ParseFile-токенизатор (common.c:31-116).
// dedup: токенизатор — копия движкового COM_ParseFile.
// ---------------------------------------------------------------------------

/// Текст + позиция вместо `char*`. `pos >= len` — `*data == '\0'` (EOF).
struct ResParser<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ResParser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            data: text.as_bytes(),
            pos: 0,
        }
    }

    fn at_eof(&self) -> bool {
        self.pos >= self.data.len()
    }

    /// `COM_ParseFile(data, token)`: `None` ≡ NULL (EOF до токена).
    fn parse_token(&mut self) -> Option<String> {
        // skipwhite + skip // comments (common.c:44-58)
        loop {
            while self.pos < self.data.len() && self.data[self.pos] <= b' ' {
                self.pos += 1;
            }
            if self.at_eof() {
                return None;
            }
            if self.data[self.pos] == b'/'
                && self.pos + 1 < self.data.len()
                && self.data[self.pos + 1] == b'/'
            {
                while self.pos < self.data.len() && self.data[self.pos] != b'\n' {
                    self.pos += 1;
                }
                continue;
            }
            break;
        }

        let c = self.data[self.pos];

        // quoted string (common.c:61-90)
        if c == b'"' {
            self.pos += 1;
            let mut out: Vec<u8> = Vec::new();
            loop {
                if self.pos >= self.data.len() {
                    return Some(lossy(out));
                }
                let ch = self.data[self.pos];
                self.pos += 1;
                if ch == b'\\'
                    && self.pos < self.data.len()
                    && self.data[self.pos] == b'"'
                {
                    out.push(b'"');
                    self.pos += 1;
                    continue;
                }
                if ch == b'"' {
                    return Some(lossy(out));
                }
                out.push(ch);
            }
        }

        // single-char tokens (common.c:93-99)
        if matches!(c, b'{' | b'}' | b')' | b'(' | b'\'' | b',') {
            self.pos += 1;
            return Some((c as char).to_string());
        }

        // regular word до пробела/пунктуации; пунктуация не потребляется
        // (common.c:102-116)
        let start = self.pos;
        while self.pos < self.data.len() {
            let ch = self.data[self.pos];
            if ch <= b' '
                || matches!(ch, b'{' | b'}' | b')' | b'(' | b'\'' | b',')
            {
                break;
            }
            self.pos += 1;
        }
        Some(lossy(self.data[start..self.pos].to_vec()))
    }
}

fn lossy(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `RES_ExpectString(&data, expect, skip)` (cpp:525-548) дословно:
/// нет данных — `true`; `skip=true` — токен потребляется в любом случае;
/// `skip=false` — peek: потребление только при совпадении.
fn res_expect_string(parser: &mut ResParser, expect: &str, skip: bool) -> bool {
    if parser.at_eof() {
        return true;
    }
    let saved = parser.pos;
    let token = parser.parse_token();
    let tmp = parser.pos;

    if skip {
        parser.pos = tmp;
        if parser.at_eof() {
            return true;
        }
    }
    // при skip=false курсор ещё на saved: *data != '\0' (проверено выше)

    if token.as_deref() == Some(expect) {
        parser.pos = tmp; // skip anyway, if expected string was here
        return true;
    }
    if !skip {
        parser.pos = saved;
    }
    false
}

// ===========================================================================
// Тесты. MockItem записывает все вызовы; MockEngine — курсор/время/файлы.
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Debug, Default)]
    struct MockItem {
        flags: u32,
        tag: Option<String>,
        pos: Point,
        size: Size,
        pressed: bool,
        last_focus: i32,
        parented: bool,
        handle_key: bool,
        mouse_ok: bool,
        kv_result: bool,

        init_calls: u32,
        vid_calls: u32,
        reload_calls: u32,
        draw_calls: u32,
        think_calls: u32,
        calc_pos_calls: u32,
        calc_size_calls: u32,
        mouse_calls: u32,
        down_keys: Vec<i32>,
        up_keys: Vec<i32>,
        char_keys: Vec<i32>,
        events: Vec<i32>,
        sounds: Vec<String>,
        kv: Vec<(String, String)>,
    }

    impl MockItem {
        fn new(flags: u32) -> Self {
            Self {
                flags,
                size: Size::new(10, 10),
                mouse_ok: true,
                ..Self::default()
            }
        }
        fn tagged(flags: u32, tag: &str) -> Self {
            Self {
                tag: Some(tag.to_owned()),
                ..Self::new(flags)
            }
        }
        fn at(mut self, x: i32, y: i32) -> Self {
            self.pos = Point::new(x, y);
            self
        }
        fn handling(mut self) -> Self {
            self.handle_key = true;
            self
        }
    }

    impl MenuItem for MockItem {
        fn flags(&self) -> u32 {
            self.flags
        }
        fn flags_mut(&mut self) -> &mut u32 {
            &mut self.flags
        }
        fn tag(&self) -> Option<&str> {
            self.tag.as_deref()
        }
        fn render_pos(&self) -> Point {
            self.pos
        }
        fn render_size(&self) -> Size {
            self.size
        }
        fn last_focus_time(&self) -> i32 {
            self.last_focus
        }
        fn set_last_focus_time(&mut self, t: i32) {
            self.last_focus = t;
        }
        fn is_pressed(&self) -> bool {
            self.pressed
        }
        fn set_pressed(&mut self, v: bool) {
            self.pressed = v;
        }
        fn parented(&self) -> bool {
            self.parented
        }
        fn set_parented(&mut self, v: bool) {
            self.parented = v;
        }
        fn key_down(&mut self, key: i32) -> bool {
            self.down_keys.push(key);
            self.handle_key
        }
        fn key_up(&mut self, key: i32) -> bool {
            self.up_keys.push(key);
            self.handle_key
        }
        fn char_input(&mut self, ch: i32) {
            self.char_keys.push(ch);
        }
        fn mouse_move(&mut self, _x: i32, _y: i32) -> bool {
            self.mouse_calls += 1;
            self.mouse_ok
        }
        fn init(&mut self) {
            self.init_calls += 1;
        }
        fn vid_init(&mut self) {
            self.vid_calls += 1;
        }
        fn reload(&mut self) {
            self.reload_calls += 1;
        }
        fn draw(&mut self) {
            self.draw_calls += 1;
        }
        fn think(&mut self) {
            self.think_calls += 1;
        }
        fn calc_position(&mut self) {
            self.calc_pos_calls += 1;
        }
        fn calc_sizes(&mut self) {
            self.calc_size_calls += 1;
        }
        fn on_event(&mut self, ev: i32) {
            self.events.push(ev);
        }
        fn play_local_sound(&mut self, name: &str) {
            if self.flags & QMF_SILENT == 0 {
                self.sounds.push(name.to_owned());
            }
        }
        fn key_value_data(&mut self, key: &str, data: &str) -> bool {
            self.kv.push((key.to_owned(), data.to_owned()));
            self.kv_result
        }
    }

    #[derive(Debug, Default)]
    struct MockEngine {
        cursor_x: i32,
        cursor_y: i32,
        real_time: i32,
        border_clip: bool,
        files: Vec<(String, String)>,
        loads: RefCell<Vec<String>>,
        rects: Vec<(Point, Size, u32)>,
        logs: RefCell<Vec<String>>,
    }

    impl MockEngine {
        fn with_file(name: &str, text: &str) -> Self {
            Self {
                files: vec![(name.to_owned(), text.to_owned())],
                ..Self::default()
            }
        }
    }

    impl EngineHooks for MockEngine {
        fn cursor_in_rect(&self, pos: Point, size: Size) -> bool {
            if self.cursor_x < pos.x || self.cursor_x > pos.x + size.w {
                return false;
            }
            if self.cursor_y < pos.y || self.cursor_y > pos.y + size.h {
                return false;
            }
            true
        }
        fn real_time(&self) -> i32 {
            self.real_time
        }
        fn border_clip(&self) -> bool {
            self.border_clip
        }
        fn draw_rectangle(&mut self, pos: Point, size: Size, rgba: u32) {
            self.rects.push((pos, size, rgba));
        }
        fn load_file(&self, filename: &str) -> Option<String> {
            self.loads.borrow_mut().push(filename.to_owned());
            self.files
                .iter()
                .find(|(n, _)| n == filename)
                .map(|(_, t)| t.clone())
        }
        fn debug_print(&self, msg: &str) {
            self.logs.borrow_mut().push(msg.to_owned());
        }
    }

    fn holder_with(flags: &[u32]) -> ItemsHolder<MockItem> {
        let mut h = ItemsHolder::new();
        for &f in flags {
            h.add_item(MockItem::new(f));
        }
        h
    }

    // --- AddItem / RemoveItem ---

    #[test]
    fn add_item_parents_clears_flags_and_inits() {
        let mut h = ItemsHolder::<MockItem>::new();
        let mut it = MockItem::new(
            QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT | QMF_INACTIVE,
        );
        it.parented = false;
        h.add_item(it);
        assert_eq!(h.item_count(), 1);
        let it = &h.items()[0];
        assert!(it.parented());
        assert_eq!(it.flags() & (QMF_HASMOUSEFOCUS | QMF_HIDDENBYPARENT), 0);
        assert_ne!(it.flags() & QMF_INACTIVE, 0, "прочие флаги не трогаем");
        assert_eq!(it.init_calls, 1);
    }

    #[test]
    fn remove_item_clears_parent_and_bounds() {
        let mut h = holder_with(&[0, 0]);
        let removed = h.remove_item_at(0).expect("exists");
        assert!(!removed.parented());
        assert_eq!(h.item_count(), 1);
        assert!(h.remove_item_at(5).is_none());
        assert!(h.remove_item_at(0).is_some());
        assert!(h.remove_item_at(0).is_none());
    }

    // --- Навигация ---

    #[test]
    fn navigation_skips_hidden_inactive_mouseonly_and_wraps() {
        let mut eng = MockEngine::default();
        // 0 норма, 1 hidden, 2 inactive, 3 mouseonly, 4 норма
        let mut h = holder_with(&[
            0,
            QMF_HIDDEN,
            QMF_INACTIVE,
            QMF_MOUSEONLY,
            0,
        ]);
        assert!(h.key_down(K_DOWNARROW, &mut eng));
        assert_eq!(h.cursor(), 4);
        assert_eq!(h.cursor_prev(), 0);
        assert_eq!(h.items()[0].events, vec![QM_LOSTFOCUS]);
        assert_eq!(h.items()[4].events, vec![QM_GOTFOCUS]);
        assert_eq!(h.items()[4].sounds, vec![UI_SOUND_MOVE.to_owned()]);
        assert_ne!(h.items()[4].flags() & QMF_HASKEYBOARDFOCUS, 0);
        assert_eq!(h.items()[0].flags() & QMF_HASKEYBOARDFOCUS, 0);

        // Tab — то же направление; wrap с конца на 0
        assert!(h.key_down(K_TAB, &mut eng));
        assert_eq!(h.cursor(), 0);

        // LEFT с 0 — wrap назад на последний доступный (4)
        assert!(h.key_down(K_LEFTARROW, &mut eng));
        assert_eq!(h.cursor(), 4);

        // KP_DOWNARROW тоже вперёд
        assert!(h.key_down(K_KP_DOWNARROW, &mut eng));
        assert_eq!(h.cursor(), 0);
    }

    #[test]
    fn navigation_without_wrap_returns_false_but_cursor_still_wraps() {
        // faithful C++-баг: AdjustCursor при wrap_cursor=false возвращает
        // false, но курсор уже стоит на завернувшемся элементе.
        let mut eng = MockEngine::default();
        let mut h = holder_with(&[0, 0]);
        h.set_wrap_cursor(false);
        h.set_cursor_default(1);
        let handled = h.key_down(K_DOWNARROW, &mut eng);
        assert!(!handled);
        assert_eq!(h.cursor(), 0);
    }

    #[test]
    fn adjust_cursor_all_invisible_restores_prev_and_false() {
        let mut h = holder_with(&[QMF_HIDDEN, QMF_HIDDEN, QMF_HIDDEN]);
        h.cursor = 0;
        h.cursor_prev = 0;
        assert!(!h.adjust_cursor(1));
        assert_eq!(h.cursor(), 0);
        assert!(!h.adjust_cursor(-1));
        assert_eq!(h.cursor(), 0);
    }

    // --- Key dispatch ---

    #[test]
    fn key_dispatch_and_release_tracking() {
        let mut eng = MockEngine::default();
        let mut h = ItemsHolder::<MockItem>::new();
        h.add_item(MockItem::new(0).handling());

        assert!(h.key_down(K_ENTER, &mut eng));
        assert_eq!(h.items()[0].down_keys, vec![K_ENTER]);

        // release уходит тому же айтему (получил down)
        assert!(h.key_up(K_ENTER, &mut eng));
        assert_eq!(h.items()[0].up_keys, vec![K_ENTER]);

        // повторный up без down — не диспатчится
        assert!(!h.key_up(K_ENTER, &mut eng));
        assert_eq!(h.items()[0].up_keys.len(), 1);
    }

    #[test]
    fn mouse_key_checked_against_item_bounds() {
        let mut eng = MockEngine {
            cursor_x: 500,
            cursor_y: 500,
            ..MockEngine::default()
        };
        let mut h = ItemsHolder::<MockItem>::new();
        h.add_item(MockItem::new(0).at(0, 0).handling());

        assert!(!h.key_down(K_MOUSE1, &mut eng));
        assert!(h.items()[0].down_keys.is_empty());

        eng.cursor_x = 5;
        eng.cursor_y = 5;
        assert!(h.key_down(K_MOUSE1, &mut eng));
        assert_eq!(h.items()[0].down_keys, vec![K_MOUSE1]);
        eng.cursor_x = 500;
        eng.cursor_y = 500;
        // release вне rect — тоже не уходит (on_down сброшен при этом)
        assert!(!h.key_up(K_MOUSE1, &mut eng));
        assert!(h.items()[0].up_keys.is_empty());
    }

    #[test]
    fn grayed_cursor_item_gets_no_key_but_navigation_proceeds() {
        let mut eng = MockEngine::default();
        let mut h = holder_with(&[QMF_GRAYED, 0]);
        h.set_cursor_default(0);
        // обычная клавиша: grayed айтем не получает, навигации нет
        assert!(!h.key_down(65, &mut eng));
        assert!(h.items()[0].down_keys.is_empty());
        // стрелка: айтем grayed не получает down, курсор едет дальше
        assert!(h.key_down(K_DOWNARROW, &mut eng));
        assert!(h.items()[0].down_keys.is_empty());
        assert_eq!(h.cursor(), 1);
    }

    #[test]
    fn event_signorefocus_broadcast_key_and_char() {
        let mut eng = MockEngine::default();
        let mut h = holder_with(&[0, QMF_EVENTSIGNOREFOCUS, 0]);
        // курсор на 0, айтем 1 — broadcast; сам курсорный — напрямую
        assert!(!h.key_down(65, &mut eng));
        assert_eq!(h.items()[0].down_keys, vec![65]);
        assert_eq!(h.items()[1].down_keys, vec![65]);
        assert!(h.items()[2].down_keys.is_empty());

        h.char_input(97);
        assert_eq!(h.items()[0].char_keys, vec![97]);
        assert_eq!(h.items()[1].char_keys, vec![97]);
        assert!(h.items()[2].char_keys.is_empty());
    }

    #[test]
    fn cursor_moved_focus_events_and_pressed_restore() {
        let mut eng = MockEngine::default();
        let mut h = holder_with(&[0, 0]);
        // down на айтеме 0 устанавливает on_down; сам айтем «нажался»
        assert!(!h.key_down(K_ENTER, &mut eng));
        h.items_mut()[0].pressed = true;

        h.set_cursor_default(1);
        assert_eq!(h.items()[0].events, vec![QM_LOSTFOCUS]);
        assert!(!h.items()[0].pressed, "без фокуса pressed сбрасывается");
        assert_eq!(h.items()[1].events, vec![QM_GOTFOCUS]);
        assert!(!h.items()[1].pressed);

        // возврат на айтем, равный on_down, — pressed восстанавливается
        h.set_cursor_default(0);
        assert_eq!(h.items()[1].events, vec![QM_GOTFOCUS, QM_LOSTFOCUS]);
        assert!(h.items()[0].pressed);
        assert_eq!(
            h.items()[0].events,
            vec![QM_LOSTFOCUS, QM_GOTFOCUS]
        );
    }

    // --- SetCursor ---

    #[test]
    fn set_cursor_validation_and_to_item() {
        let mut h = holder_with(&[0, QMF_HIDDEN, QMF_INACTIVE, 0]);
        h.set_cursor_default(99);
        assert_eq!(h.cursor(), 0);
        h.set_cursor_default(-1);
        assert_eq!(h.cursor(), 0);
        h.set_cursor_default(1); // hidden
        assert_eq!(h.cursor(), 0);
        h.set_cursor_default(2); // inactive
        assert_eq!(h.cursor(), 0);

        h.set_cursor_to_item(3, false);
        assert_eq!(h.cursor(), 3);
        assert!(h.items()[3].events.is_empty(), "notify=false — без событий");
        h.set_cursor_to_item(0, true);
        assert_eq!(h.items()[3].events, vec![QM_LOSTFOCUS]);
        assert_eq!(h.items()[0].events, vec![QM_GOTFOCUS]);

        // ItemAtCursor: inactive под курсором — None
        h.cursor = 2;
        assert!(h.item_at_cursor().is_none());
        assert!(h.item_at_cursor_prev().is_some());
        assert!(h.get_item_by_index(3).is_some());
        assert!(h.get_item_by_index(4).is_none());
        assert!(h.get_item_by_index(-1).is_none());
    }

    // --- MouseMove ---

    #[test]
    fn mouse_move_hover_sets_cursor_focus_and_time() {
        let mut eng = MockEngine {
            cursor_x: 25,
            cursor_y: 5,
            real_time: 777,
            ..MockEngine::default()
        };
        let mut h = ItemsHolder::<MockItem>::new();
        h.add_item(MockItem::new(0).at(0, 0));
        h.add_item(MockItem::new(0).at(20, 0));

        assert!(h.mouse_move(25, 5, &mut eng));
        assert_eq!(h.cursor(), 1);
        assert_eq!(h.cursor_prev(), 0);
        let b = &h.items()[1];
        assert_ne!(b.flags() & QMF_HASMOUSEFOCUS, 0);
        assert_eq!(b.last_focus_time(), 777);
        assert_eq!(b.sounds, vec![UI_SOUND_MOVE.to_owned()]);
        assert_eq!(b.mouse_calls, 1);
        assert_eq!(h.items()[0].events, vec![QM_LOSTFOCUS]);

        // уход курсора: ни один rect — false, mousefocus у B снят
        eng.cursor_x = 500;
        eng.cursor_y = 500;
        assert!(!h.mouse_move(500, 500, &mut eng));
        assert_eq!(h.items()[1].flags() & QMF_HASMOUSEFOCUS, 0);
        assert_eq!(h.items()[1].mouse_calls, 1, "вне rect MouseMove не зовётся");
    }

    #[test]
    fn mouse_move_invisible_item_with_focus_updates_last_focus() {
        // ветка cpp:214-223: invisible + HASMOUSEFOCUS + курсор внутри —
        // lastFocusTime обновляется, фокус не снимается
        let mut eng = MockEngine {
            cursor_x: 25,
            cursor_y: 5,
            real_time: 4242,
            ..MockEngine::default()
        };
        let mut h = ItemsHolder::<MockItem>::new();
        h.add_item(MockItem::new(QMF_HIDDEN).at(20, 0));
        // HASMOUSEFOCUS выставляется после AddItem (AddItem его снимает, cpp:512) —
        // айтем получил фокус мыши позже, затем стал невидимым
        h.items_mut()[0].flags |= QMF_HASMOUSEFOCUS;
        assert!(!h.mouse_move(25, 5, &mut eng));
        let it = &h.items()[0];
        assert_ne!(it.flags() & QMF_HASMOUSEFOCUS, 0);
        assert_eq!(it.last_focus_time(), 4242);
        assert_eq!(it.mouse_calls, 0);
    }

    // --- Draw / broadcasts ---

    #[test]
    fn draw_skips_hidden_and_border_clip_rect() {
        let mut eng = MockEngine {
            border_clip: true,
            ..MockEngine::default()
        };
        let mut h = ItemsHolder::<MockItem>::new();
        h.add_item(MockItem::new(0).at(1, 2));
        h.add_item(MockItem::new(0));
        // HIDDENBYPARENT выставляется после AddItem (AddItem его снимает, cpp:512) —
        // родитель скрыл айтем уже после добавления
        h.items_mut()[1].flags |= QMF_HIDDENBYPARENT;
        h.add_item(MockItem::new(QMF_HIDDEN));
        h.draw(&mut eng);
        assert_eq!(h.items()[0].draw_calls, 1);
        assert_eq!(h.items()[1].draw_calls, 0);
        assert_eq!(h.items()[2].draw_calls, 0);
        assert_eq!(eng.rects.len(), 1);
        assert_eq!(eng.rects[0].0, Point::new(1, 2));
        assert_eq!(eng.rects[0].2, BORDER_CLIP_RGBA);
        assert_eq!(BORDER_CLIP_RGBA, 0xFFFF_0000);
    }

    #[test]
    fn broadcasts_reload_think_inactive_calc() {
        let mut h = holder_with(&[0, 0]);
        h.reload();
        h.think();
        h.calc_items_positions();
        h.calc_items_sizes();
        h.vid_init_items();
        for it in h.items() {
            assert_eq!(it.reload_calls, 1);
            assert_eq!(it.think_calls, 1);
            assert_eq!(it.calc_pos_calls, 1);
            assert_eq!(it.calc_size_calls, 1);
            assert_eq!(it.vid_calls, 1);
        }
        h.toggle_inactive();
        assert!(h.items().iter().all(|i| i.flags() & QMF_INACTIVE != 0));
        // ToggleInactive холдера себя не трогает (cpp:297-301 пропрокидывает)
        assert_eq!(h.flags(), 0);
        h.set_inactive(false);
        assert!(h.items().iter().all(|i| i.flags() & QMF_INACTIVE == 0));
        h.set_inactive(true);
        assert!(h.items().iter().all(|i| i.flags() & QMF_INACTIVE != 0));
    }

    // --- FindItemByTag / именованные события ---

    #[test]
    fn find_item_by_tag_self_first_then_items() {
        let mut h = ItemsHolder::<MockItem>::new();
        h.set_tag(Some("Root"));
        h.add_item(MockItem::tagged(0, "Btn1"));
        h.add_item(MockItem::new(0)); // без тега — пропускается
        h.add_item(MockItem::tagged(0, "Btn2"));

        assert_eq!(h.find_item_by_tag("Root"), Some(FindTarget::Holder));
        assert_eq!(h.find_item_by_tag("Btn1"), Some(FindTarget::Item(0)));
        assert_eq!(h.find_item_by_tag("Btn2"), Some(FindTarget::Item(2)));
        assert_eq!(h.find_item_by_tag("Nope"), None);
        assert_eq!(h.item_index_by_tag("Btn2"), Some(2));
        assert_eq!(h.item_index_by_tag("Root"), None);
    }

    #[test]
    fn named_events_register_and_find() {
        let mut h = holder_with(&[0]);
        assert!(!h.find_event_by_name("OnOk").is_set());
        h.register_named_event(EventCallback::noop(), "OnOk");
        h.register_named_event(EventCallback::noop(), "OnCancel");

        let ev = h.find_event_by_name("OnOk");
        assert!(ev.is_set());
        assert_eq!(ev.sz_name.as_deref(), Some("OnOk"));
        assert_eq!(h.find_event_by_name("OnCancel").sz_name.as_deref(), Some("OnCancel"));
        assert!(!h.find_event_by_name("Missing").is_set());
        assert_eq!(h.events().len(), 2);
    }

    // --- LoadRES ---

    const RES_OK: &str = "MainMenu {\n\
        Btn1 { \"pos\" \"10 20\" visible 1 }\n\
        Unknown { \"a\" \"b\" }\n\
        Btn2 { x y } // trailing comment\n\
        }";

    #[test]
    fn load_res_happy_path_and_unknown_skip() {
        let mut eng = MockEngine::with_file("menu.res", RES_OK);
        let mut h = ItemsHolder::<MockItem>::new();
        h.add_item(MockItem::tagged(0, "Btn1"));
        h.add_item(MockItem::tagged(0, "Btn2"));

        assert!(h.load_res("menu.res", &mut eng));
        assert_eq!(
            h.items()[0].kv,
            vec![
                ("pos".to_owned(), "10 20".to_owned()),
                ("visible".to_owned(), "1".to_owned()),
            ]
        );
        assert_eq!(h.items()[1].kv, vec![("x".to_owned(), "y".to_owned())]);
        let logs = eng.logs.borrow();
        assert!(logs[0].contains("Loading res file from menu.res, name MainMenu"));
        assert!(
            logs.iter().any(|l| l.contains("cannot find item Unknown")),
            "неизвестный тег пропускается с логом: {:?}",
            *logs
        );
    }

    #[test]
    fn load_res_self_tag_goes_to_base_key_value() {
        let mut eng = MockEngine::with_file(
            "self.res",
            "Root { HolderTag { basekey baseval } }",
        );
        let mut h = ItemsHolder::<MockItem>::new();
        h.set_tag(Some("HolderTag"));
        h.set_base_key_value_data(true);
        assert!(h.key_value_data("anything", "x"), "база — эмуляция подкласса");
        assert!(h.load_res("self.res", &mut eng));
    }

    #[test]
    fn load_res_failures() {
        // нет файла
        let mut eng = MockEngine::default();
        let mut h = holder_with(&[0]);
        assert!(!h.load_res("absent.res", &mut eng));

        // нет открывающей скобки после имени
        let mut eng = MockEngine::with_file("bad.res", "Name Btn1 { }");
        assert!(!h.load_res("bad.res", &mut eng));

        // пустой файл
        let mut eng = MockEngine::with_file("empty.res", "");
        assert!(!h.load_res("empty.res", &mut eng));

        // обрезанный блок ключа (нет значения и закрытий — EOF)
        let mut eng = MockEngine::with_file("cut.res", "R { Btn1 { k");
        let mut h2 = ItemsHolder::<MockItem>::new();
        h2.add_item(MockItem::tagged(0, "Btn1"));
        assert!(!h2.load_res("cut.res", &mut eng));
        assert!(h2.items()[0].kv.is_empty());
    }

    // --- Init / VidInit жизненный цикл ---

    fn init_hook(h: &mut ItemsHolder<MockItem>) {
        h.set_tag(Some("InitedByHook"));
    }
    fn vid_hook(h: &mut ItemsHolder<MockItem>) {
        h.set_tag(Some("VidInitedByHook"));
    }

    #[test]
    fn init_loads_res_once_and_hooks_fire() {
        let mut eng = MockEngine::with_file("menu.res", RES_OK);
        let mut h = ItemsHolder::<MockItem>::new();
        h.add_item(MockItem::tagged(0, "Btn1"));
        h.add_item(MockItem::tagged(0, "Btn2"));
        h.set_resource_filename(Some("menu.res"));
        h.set_init_hook(Some(init_hook));

        assert!(!h.was_init());
        h.init(&mut eng);
        assert!(h.was_init());
        assert_eq!(h.tag(), Some("InitedByHook"), "_Init hook отработал");
        assert_eq!(eng.loads.borrow().len(), 1);
        assert_eq!(h.items()[0].kv.len(), 2, "res применён при Init");

        h.init(&mut eng);
        assert_eq!(eng.loads.borrow().len(), 1, "WasInit — второй Init no-op");

        h.set_vid_init_hook(Some(vid_hook));
        h.vid_init();
        assert_eq!(h.tag(), Some("VidInitedByHook"));
        assert!(h.items().iter().all(|i| i.vid_calls == 1));
    }

    #[test]
    fn empty_holder_is_inert() {
        let mut eng = MockEngine::default();
        let mut h = ItemsHolder::<MockItem>::new();
        assert!(!h.key_down(K_DOWNARROW, &mut eng));
        assert!(!h.key_up(K_ENTER, &mut eng));
        h.char_input(97);
        assert!(!h.mouse_move(0, 0, &mut eng));
        h.draw(&mut eng);
        h.think();
        h.reload();
        assert_eq!(h.item_count(), 0);
        assert_eq!(h.get_position_offset(), Point::default());
        assert!(!h.is_window());
    }
}
