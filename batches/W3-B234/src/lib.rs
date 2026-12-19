//! Порт `xash3d/vgui_support/vgui_int.cpp` (132 строки) — взаимодействие
//! vgui-support DLL с движком: жизненный цикл корневого VGUI (`Startup`/
//! `Shutdown`/`Paint`/`GetPanel`) и регистрация колбэков в `vguiapi_t`.
//!
//! # Mapping (C -> Rust)
//!
//! | C | Rust | Примечание |
//! |---|---|---|
//! | глобалы `g_api`, `g_FontCache`, `rootpanel`, `surface`, `staticApp` | поля [`VGuiInt`] + глобальный экземпляр в `thread_local` для C-колбэков | порядок и семантика сохранены |
//! | `VGui_Startup(w,h)` | [`VGuiInt::startup`] / [`v_gui_startup`] | тот же порядок вызовов |
//! | `VGui_Shutdown()` | [`VGuiInt::shutdown`] / [`v_gui_shutdown`] | `FontCache` НЕ освобождается, как в C |
//! | `VGui_Paint()` | [`VGuiInt::paint`] / [`v_gui_paint`] | guards и последовательность те же |
//! | `VGui_GetPanel()` | [`VGuiInt::get_panel`] / [`v_gui_get_panel`] | `*mut c_void` = адрес корневого `Panel`, null если нет |
//! | `InitAPI(vguiapi_t*)` | [`VGuiInt::init_api`] / [`init_api`] | C-экспорт — см. NEEDS в SUMMARY.md |
//! | `vguiapi_t` | [`VguiApi`] | dedup: `engine/vgui_api.h`, только поля, трогаемые этим файлом |
//! | `VGUI_Mouse/MouseMove/Key` (vgui_input.cpp) | [`InputHandlers`] | dedup: соседний файл, инжектятся в `init_api` |
//! | `Panel`, `Cursor`, `CEngineSurface`, `CEngineApp`, `FontCache` | минимальные типы ниже | dedup: `VGUI_Panel`/`vgui_surf.cpp`/`vgui_main.h`/`vgui_font.cpp` |
//! | `EnableScissor(qboolean)` (vgui_clip.cpp) | трейт [`ScissorHost`] | dedup |
//! | `g_api->DrawInit()` / `g_api->IsInGame()` | поля `draw_init`/`is_in_game` в [`VguiApi`] | движковые fn-указатели |
//!
//! Отличия от C (безопасность, не семантика): разыменование null `g_api`
//! (в C краш) заменено на пропуск вызова/ранний возврат; владение панелями —
//! `Rc<RefCell<Panel>>` вместо сырых `new`/`delete`.
//!
//! Не портировано: `CEngineApp::main` (пустой стаб в заголовке), деструктор
//! `CEngineSurface` с `g_api->DrawShutdown()` (живёт в vgui_surf.cpp, dedup),
//! commented-out проверки (`cls.state`, `SDL_GetWindowSize`, ASSERT-ы).

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

//-----------------------------------------------------------------------------
// Dedup: engine/vgui_api.h — только то, что нужно сигнатурам этого файла
//-----------------------------------------------------------------------------

/// `enum VGUI_MouseAction` (vgui_api.h:152-158).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VGuiMouseAction {
    /// `MA_PRESSED`
    MaPressed = 0,
    /// `MA_RELEASED`
    MaReleased,
    /// `MA_DOUBLE`
    MaDouble,
    /// `MA_WHEEL`
    MaWheel,
}

/// `enum VGUI_KeyAction` (vgui_api.h:146-151).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VGuiKeyAction {
    /// `KA_TYPED`
    KaTyped = 0,
    /// `KA_PRESSED`
    KaPressed,
    /// `KA_RELEASED`
    KaReleased,
}

/// `enum VGUI_KeyCode` — dedup: полный список из 104 клавиш
/// (`KEY_0=0..KEY_LAST=103`) живёт в `engine/vgui_api.h:38-144`;
/// здесь коду нужна лишь ширина/знаковость.
pub type VGuiKeyCode = i32;

/// `enum VGUI_DefaultCursor` (vgui_api.h:160-177) — нужен для `Cursor::dc_none`.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VGuiDefaultCursor {
    /// `dc_user`
    DcUser = 0,
    /// `dc_none`
    DcNone,
    /// `dc_arrow`
    DcArrow,
    /// `dc_ibeam`
    DcIbeam,
    /// `dc_hourglass`
    DcHourglass,
    /// `dc_crosshair`
    DcCrosshair,
    /// `dc_up`
    DcUp,
    /// `dc_sizenwse`
    DcSizenwse,
    /// `dc_sizenesw`
    DcSizenesw,
    /// `dc_sizewe`
    DcSizewe,
    /// `dc_sizens`
    DcSizens,
    /// `dc_sizeall`
    DcSizeall,
    /// `dc_no`
    DcNo,
    /// `dc_hand`
    DcHand,
    /// `dc_last`
    DcLast,
}

/// `vguiapi_t` — dedup: движковая таблица из `engine/vgui_api.h:184-214`,
/// оставлены только поля, читаемые/пишемые `vgui_int.cpp`.
/// `draw_init`/`is_in_game` предоставляет движок, остальные слоты
/// заполняет [`init_api`] (как `g_api->Startup = VGui_Startup;` и т.д.).
#[derive(Debug, Clone, Copy, Default)]
pub struct VguiApi {
    /// `DrawInit` (движок)
    pub draw_init: Option<fn()>,
    /// `IsInGame` (движок)
    pub is_in_game: Option<fn() -> bool>,
    /// `Startup` (этот файл)
    pub startup: Option<fn(i32, i32)>,
    /// `Shutdown` (этот файл)
    pub shutdown: Option<fn()>,
    /// `GetPanel` (этот файл)
    pub get_panel: Option<fn() -> *mut c_void>,
    /// `Paint` (этот файл)
    pub paint: Option<fn()>,
    /// `Mouse` (vgui_input.cpp)
    pub mouse: Option<fn(VGuiMouseAction, i32)>,
    /// `MouseMove` (vgui_input.cpp)
    pub mouse_move: Option<fn(i32, i32)>,
    /// `Key` (vgui_input.cpp)
    pub key: Option<fn(VGuiKeyAction, VGuiKeyCode)>,
}

/// Колбэки ввода из `vgui_input.cpp` (`VGUI_Mouse`, `VGUI_MouseMove`,
/// `VGUI_Key`) — dedup: в C `InitAPI` ссылается на них напрямую, в Rust
/// они — plain fn-указатели и передаются в [`init_api`].
#[derive(Debug, Clone, Copy)]
pub struct InputHandlers {
    /// `VGUI_Mouse`
    pub mouse: fn(VGuiMouseAction, i32),
    /// `VGUI_MouseMove`
    pub mouse_move: fn(i32, i32),
    /// `VGUI_Key`
    pub key: fn(VGuiKeyAction, VGuiKeyCode),
}

impl InputHandlers {
    /// Собрать из трёх plain fn-указателей.
    pub const fn new(
        mouse: fn(VGuiMouseAction, i32),
        mouse_move: fn(i32, i32),
        key: fn(VGuiKeyAction, VGuiKeyCode),
    ) -> Self {
        Self { mouse, mouse_move, key }
    }
}

//-----------------------------------------------------------------------------
// Dedup: минимальные VGUI-типы (реальные — VGUI.h/vgui_surf.cpp/vgui_font.cpp)
//-----------------------------------------------------------------------------

/// `Cursor` (VGUI_Cursor.h) — dedup: хранит только default-cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    default_cursor: VGuiDefaultCursor,
}

impl Cursor {
    /// `new Cursor( Cursor::dc_none )`
    pub const fn new(default_cursor: VGuiDefaultCursor) -> Self {
        Self { default_cursor }
    }
    /// `getDefaultCursor()`
    pub const fn get_default_cursor(&self) -> VGuiDefaultCursor {
        self.default_cursor
    }
}

/// `Panel` (VGUI_Panel.h) — dedup: только состояние, трогаемое этим файлом
/// (`setSize`/`getSize`, флаги покраски, видимость, курсор, bounds, repaint).
#[derive(Debug)]
pub struct Panel {
    width: i32,
    height: i32,
    paint_border_enabled: bool,
    paint_background_enabled: bool,
    visible: bool,
    cursor: Option<Cursor>,
    has_surface_base: bool,
    bounds: (i32, i32, i32, i32),
    repaint_count: u64,
    paint_traverse_count: u64,
}

impl Panel {
    /// `new Panel`
    pub fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            paint_border_enabled: true,
            paint_background_enabled: true,
            visible: false,
            cursor: None,
            has_surface_base: false,
            bounds: (0, 0, 0, 0),
            repaint_count: 0,
            paint_traverse_count: 0,
        }
    }

    /// `setSize(w,h)`
    pub fn set_size(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
    }
    /// `getSize(w,h)`
    pub fn get_size(&self) -> (i32, i32) {
        (self.width, self.height)
    }
    /// `setPaintBorderEnabled(bool)`
    pub fn set_paint_border_enabled(&mut self, enabled: bool) {
        self.paint_border_enabled = enabled;
    }
    pub fn paint_border_enabled(&self) -> bool {
        self.paint_border_enabled
    }
    /// `setPaintBackgroundEnabled(bool)`
    pub fn set_paint_background_enabled(&mut self, enabled: bool) {
        self.paint_background_enabled = enabled;
    }
    pub fn paint_background_enabled(&self) -> bool {
        self.paint_background_enabled
    }
    /// `setVisible(bool)`
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }
    pub fn is_visible(&self) -> bool {
        self.visible
    }
    /// `setCursor(Cursor*)`
    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.cursor = Some(cursor);
    }
    pub fn cursor(&self) -> Option<Cursor> {
        self.cursor
    }
    /// `setSurfaceBaseTraverse(surface)` — dedup: реальный Panel хранит
    /// указатель на SurfaceBase; здесь — флаг (surface держит Rc на панель,
    /// обратный указатель дал бы цикл).
    pub fn set_surface_base_traverse(&mut self, _surface: &EngineSurface) {
        self.has_surface_base = true;
    }
    pub fn has_surface_base(&self) -> bool {
        self.has_surface_base
    }
    /// `setBounds(x,y,w,h)`
    pub fn set_bounds(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.bounds = (x, y, width, height);
    }
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        self.bounds
    }
    /// `repaint()`
    pub fn repaint(&mut self) {
        self.repaint_count += 1;
    }
    pub fn repaint_count(&self) -> u64 {
        self.repaint_count
    }
    /// `paintTraverse()`
    pub fn paint_traverse(&mut self) {
        self.paint_traverse_count += 1;
    }
    pub fn paint_traverse_count(&self) -> u64 {
        self.paint_traverse_count
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

/// `CEngineSurface` (vgui_surf.cpp) — dedup: только embedded-панель и
/// extents из конструктора (`_surfaceExtents[2..3]` = размер панели).
/// Деструктор с `DrawShutdown` — в vgui_surf.cpp, здесь не моделируется.
#[derive(Debug)]
pub struct EngineSurface {
    embedded_panel: Option<Rc<RefCell<Panel>>>,
    surface_extents: [i32; 4],
}

impl EngineSurface {
    /// `CEngineSurface(embeddedPanel)`
    pub fn new(embedded_panel: Rc<RefCell<Panel>>) -> Self {
        let (w, h) = embedded_panel.borrow().get_size();
        Self {
            embedded_panel: Some(embedded_panel),
            surface_extents: [0, 0, w, h],
        }
    }
    /// `getEmbeddedPanel()`
    pub fn get_embedded_panel(&self) -> Option<Rc<RefCell<Panel>>> {
        self.embedded_panel.clone()
    }
    pub fn surface_extents(&self) -> [i32; 4] {
        self.surface_extents
    }
}

/// `CEngineApp : App(externalMain=true)` (vgui_main.h:192-197) — dedup:
/// только `start`/`stop`/`setMinimumTickMillisInterval`/`externalTick`.
/// `main()` там пустой стаб — в Rust не нужен.
#[derive(Debug, Default)]
pub struct EngineApp {
    running: bool,
    minimum_tick_millis_interval: i32,
    start_count: u64,
    stop_count: u64,
    external_tick_count: u64,
}

impl EngineApp {
    /// `start()`
    pub fn start(&mut self) {
        self.running = true;
        self.start_count += 1;
    }
    /// `stop()` (идемпотентна, как и повторный `delete` в C-семантике не нужен)
    pub fn stop(&mut self) {
        self.running = false;
        self.stop_count += 1;
    }
    /// `setMinimumTickMillisInterval(ms)`
    pub fn set_minimum_tick_millis_interval(&mut self, millis: i32) {
        self.minimum_tick_millis_interval = millis;
    }
    /// `externalTick()`
    pub fn external_tick(&mut self) {
        self.external_tick_count += 1;
    }
    pub fn is_running(&self) -> bool {
        self.running
    }
    pub fn minimum_tick_millis_interval(&self) -> i32 {
        self.minimum_tick_millis_interval
    }
    pub fn start_count(&self) -> u64 {
        self.start_count
    }
    pub fn stop_count(&self) -> u64 {
        self.stop_count
    }
    pub fn external_tick_count(&self) -> u64 {
        self.external_tick_count
    }
}

/// `FontCache` (vgui_font.cpp) — STUB: этот файл только лениво создаёт
/// объект (`if (!g_FontCache) g_FontCache = new FontCache();`); логика
/// кэша — в соседнем батче.
#[derive(Debug, Default)]
pub struct FontCache;

impl FontCache {
    pub fn new() -> Self {
        Self
    }
}

/// `EnableScissor(qboolean)` (vgui_clip.cpp) — dedup: локальный трейт хоста.
pub trait ScissorHost {
    fn enable_scissor(&mut self, enable: bool);
}

/// Хост ножниц по умолчанию: только запоминает вызовы.
#[derive(Debug, Default)]
pub struct RecordingScissor {
    calls: Vec<bool>,
}

impl RecordingScissor {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn calls(&self) -> &[bool] {
        &self.calls
    }
}

impl ScissorHost for RecordingScissor {
    fn enable_scissor(&mut self, enable: bool) {
        self.calls.push(enable);
    }
}

//-----------------------------------------------------------------------------
// VGuiInt: глобалы vgui_int.cpp как поля + методы 1:1
//-----------------------------------------------------------------------------

/// Состояние этого файла: `g_api`, `g_FontCache`, `rootpanel`, `surface`,
/// `staticApp`.
pub struct VGuiInt {
    api: Option<VguiApi>,
    font_cache: Option<FontCache>,
    root_panel: Option<Rc<RefCell<Panel>>>,
    surface: Option<EngineSurface>,
    app: EngineApp,
    scissor_host: Option<Box<dyn ScissorHost>>,
    scissor_history: Vec<bool>,
}

impl VGuiInt {
    pub fn new() -> Self {
        Self {
            api: None,
            font_cache: None,
            root_panel: None,
            surface: None,
            app: EngineApp::default(),
            scissor_host: None,
            scissor_history: Vec::new(),
        }
    }

    /// Установить хост `EnableScissor` (dedup: vgui_clip.cpp).
    pub fn set_scissor_host(&mut self, host: Box<dyn ScissorHost>) {
        self.scissor_host = Some(host);
    }

    fn enable_scissor(&mut self, enable: bool) {
        self.scissor_history.push(enable);
        if let Some(host) = self.scissor_host.as_mut() {
            host.enable_scissor(enable);
        }
    }
    pub fn scissor_history(&self) -> &[bool] {
        &self.scissor_history
    }

    /// `VGui_Startup(width, height)`.
    pub fn startup(&mut self, width: i32, height: i32) {
        if self.font_cache.is_none() {
            self.font_cache = Some(FontCache::new());
        }

        if let Some(root) = &self.root_panel {
            root.borrow_mut().set_size(width, height);
            return;
        }

        let root = Rc::new(RefCell::new(Panel::new()));
        {
            let mut panel = root.borrow_mut();
            panel.set_size(width, height);
            panel.set_paint_border_enabled(false);
            panel.set_paint_background_enabled(false);
            panel.set_visible(true);
            panel.set_cursor(Cursor::new(VGuiDefaultCursor::DcNone));
        }

        self.app.start();
        self.app.set_minimum_tick_millis_interval(0);

        let surface = EngineSurface::new(root.clone());
        root.borrow_mut().set_surface_base_traverse(&surface);
        self.root_panel = Some(root);
        self.surface = Some(surface);

        // C: g_api->DrawInit() — разыменование null в Rust заменено пропуском.
        if let Some(draw_init) = self.api.and_then(|api| api.draw_init) {
            draw_init();
        }
    }

    /// `VGui_Shutdown()`. Порядок C: `stop()`, `delete rootpanel`,
    /// `delete surface`, обнуление. `FontCache` в C не освобождается —
    /// здесь поле тоже остаётся `Some`.
    pub fn shutdown(&mut self) {
        self.app.stop();
        self.root_panel = None;
        self.surface = None;
    }

    /// `VGui_Paint()`.
    pub fn paint(&mut self) {
        let in_game = self
            .api
            .and_then(|api| api.is_in_game)
            .map(|f| f())
            .unwrap_or(false);
        if !in_game || self.root_panel.is_none() {
            return;
        }

        let Some(surface) = &self.surface else {
            return;
        };
        let Some(embedded) = surface.get_embedded_panel() else {
            return;
        };
        let (w, h) = self
            .root_panel
            .as_ref()
            .expect("checked above")
            .borrow()
            .get_size();

        self.enable_scissor(true);
        self.app.external_tick();
        {
            let mut panel = embedded.borrow_mut();
            panel.set_bounds(0, 0, w, h);
            panel.repaint();
            panel.paint_traverse();
        }
        self.enable_scissor(false);
    }

    /// `VGui_GetPanel()` — `(void*)rootpanel`, null если панели нет.
    pub fn get_panel(&self) -> *mut c_void {
        match &self.root_panel {
            // C: (void*)rootpanel — адрес самого Panel, не обёртки RefCell.
            Some(panel) => RefCell::as_ptr(panel) as *mut c_void,
            None => std::ptr::null_mut(),
        }
    }

    /// `InitAPI(api)`: сохранить таблицу и заполнить слоты колбэков этого
    /// файла + ввода. В C `g_api = api` ставится до присваиваний (алиасинг
    /// одного объекта); здесь копия кладётся после заполнения — внешне
    /// итоговое состояние то же.
    pub fn init_api(&mut self, api: &mut VguiApi, input: InputHandlers) {
        api.startup = Some(v_gui_startup);
        api.shutdown = Some(v_gui_shutdown);
        api.get_panel = Some(v_gui_get_panel);
        api.paint = Some(v_gui_paint);
        api.mouse = Some(input.mouse);
        api.mouse_move = Some(input.mouse_move);
        api.key = Some(input.key);
        self.api = Some(*api);
    }

    // -- наблюдаемое состояние (для тестов/интеграции) --

    pub fn api(&self) -> Option<VguiApi> {
        self.api
    }
    pub fn has_font_cache(&self) -> bool {
        self.font_cache.is_some()
    }
    pub fn has_root_panel(&self) -> bool {
        self.root_panel.is_some()
    }
    pub fn has_surface(&self) -> bool {
        self.surface.is_some()
    }
    /// Хэндл корневого `Panel` (тот же объект, что embedded у surface).
    pub fn root_panel(&self) -> Option<Rc<RefCell<Panel>>> {
        self.root_panel.clone()
    }
    pub fn surface(&self) -> Option<&EngineSurface> {
        self.surface.as_ref()
    }
    pub fn app(&self) -> &EngineApp {
        &self.app
    }
}

impl Default for VGuiInt {
    fn default() -> Self {
        Self::new()
    }
}

//-----------------------------------------------------------------------------
// Глобальный экземпляр + free-функции (C-колбэки регистрируются в init_api)
//-----------------------------------------------------------------------------

// Движок/UI-поток однопоточный (как глобалы в C) — экземпляр живёт в
// thread_local: Rc<Panel> не Send, а Mutex-static тут не нужен.
thread_local! {
    static INSTANCE: RefCell<VGuiInt> = RefCell::new(VGuiInt::new());
}

fn with_instance<R>(f: impl FnOnce(&mut VGuiInt) -> R) -> R {
    INSTANCE.with(|instance| f(&mut instance.borrow_mut()))
}

/// `VGui_Startup` как plain fn для слотов `vguiapi_t`.
pub fn v_gui_startup(width: i32, height: i32) {
    with_instance(|state| state.startup(width, height));
}

/// `VGui_Shutdown` как plain fn.
pub fn v_gui_shutdown() {
    with_instance(|state| state.shutdown());
}

/// `VGui_Paint` как plain fn.
pub fn v_gui_paint() {
    with_instance(|state| state.paint());
}

/// `VGui_GetPanel` как plain fn.
pub fn v_gui_get_panel() -> *mut c_void {
    with_instance(|state| state.get_panel())
}

/// `InitAPI(api)` (глобальный экземпляр). C-экспорт `InitAPI`/
/// `InitVGUISupportAPI` — см. NEEDS в SUMMARY.md.
pub fn init_api(api: &mut VguiApi, input: InputHandlers) {
    with_instance(|state| state.init_api(api, input));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    fn noop_mouse(_action: VGuiMouseAction, _code: i32) {}
    fn noop_mouse_move(_x: i32, _y: i32) {}
    fn noop_key(_action: VGuiKeyAction, _code: VGuiKeyCode) {}
    fn input() -> InputHandlers {
        InputHandlers::new(noop_mouse, noop_mouse_move, noop_key)
    }

    #[test]
    fn startup_creates_everything_in_order() {
        let mut v = VGuiInt::new();
        v.startup(640, 480);

        assert!(v.has_font_cache());
        assert!(v.has_root_panel());
        assert!(v.has_surface());
        assert!(v.app().is_running());
        assert_eq!(v.app().minimum_tick_millis_interval(), 0);
        assert_eq!(v.app().start_count(), 1);

        let root = v.root_panel().expect("root panel");
        let panel = root.borrow();
        assert_eq!(panel.get_size(), (640, 480));
        assert!(!panel.paint_border_enabled());
        assert!(!panel.paint_background_enabled());
        assert!(panel.is_visible());
        assert_eq!(
            panel.cursor().map(|c| c.get_default_cursor()),
            Some(VGuiDefaultCursor::DcNone)
        );
        assert!(panel.has_surface_base());
        drop(panel);

        // surface создан с тем же rootpanel: extents = размер на момент new
        assert_eq!(v.surface().unwrap().surface_extents(), [0, 0, 640, 480]);
        assert!(Rc::ptr_eq(
            &v.surface().unwrap().get_embedded_panel().unwrap(),
            &root
        ));
        assert!(!v.get_panel().is_null());
        assert_eq!(
            v.get_panel() as *const Panel,
            RefCell::as_ptr(&root)
        );
    }

    #[test]
    fn startup_again_only_resizes() {
        let mut v = VGuiInt::new();
        v.startup(640, 480);
        v.startup(800, 600);

        assert_eq!(v.app().start_count(), 1, "app не перезапускается");
        assert_eq!(
            v.root_panel().unwrap().borrow().get_size(),
            (800, 600)
        );
        // surface extents остались от первого создания (как в C)
        assert_eq!(v.surface().unwrap().surface_extents(), [0, 0, 640, 480]);
    }

    #[test]
    fn shutdown_stops_and_clears_but_keeps_font_cache() {
        let mut v = VGuiInt::new();
        v.startup(320, 240);
        v.shutdown();

        assert!(!v.app().is_running());
        assert_eq!(v.app().stop_count(), 1);
        assert!(!v.has_root_panel());
        assert!(!v.has_surface());
        assert!(v.get_panel().is_null());
        // faithful: C не освобождает g_FontCache в VGui_Shutdown
        assert!(v.has_font_cache());

        // повторный shutdown безопасен
        v.shutdown();
        assert_eq!(v.app().stop_count(), 2);
    }

    #[test]
    fn paint_without_startup_or_in_game_is_noop() {
        let mut v = VGuiInt::new();
        v.paint();
        assert!(v.scissor_history().is_empty());
        assert_eq!(v.app().external_tick_count(), 0);

        // rootpanel есть, но api/is_in_game нет -> как !IsInGame()
        v.startup(100, 100);
        v.paint();
        assert!(v.scissor_history().is_empty());
        assert_eq!(v.app().external_tick_count(), 0);
    }

    #[test]
    fn paint_without_embedded_panel_returns_before_scissor() {
        let mut v = VGuiInt::new();
        let mut api = VguiApi::default();
        api.is_in_game = Some(|| true);
        v.init_api(&mut api, input());
        v.startup(100, 100);
        // ломаем инвариант вручную: embedded == NULL
        v.surface.as_mut().unwrap().embedded_panel = None;
        v.paint();
        assert!(v.scissor_history().is_empty());
        assert_eq!(v.app().external_tick_count(), 0);
    }

    #[test]
    fn init_api_fills_all_slots() {
        let mut v = VGuiInt::new();
        let mut api = VguiApi::default();
        v.init_api(&mut api, input());

        // адреса fn-указателей сравнивать бессмысленно (линт fn_addr_eq) —
        // проверяем заполненность слотов; присваивания видны в init_api.
        assert!(api.startup.is_some());
        assert!(api.shutdown.is_some());
        assert!(api.get_panel.is_some());
        assert!(api.paint.is_some());
        assert!(api.mouse.is_some());
        assert!(api.mouse_move.is_some());
        assert!(api.key.is_some());
        // копия таблицы сохранена как g_api
        let stored = v.api().expect("g_api stored");
        assert!(stored.startup.is_some() && stored.key.is_some());
    }

    // Единственный тест на статики/глобальный экземпляр — без гонок с соседями.
    static DRAW_INIT_COUNT: AtomicUsize = AtomicUsize::new(0);
    static IN_GAME: AtomicBool = AtomicBool::new(false);
    fn counting_draw_init() {
        DRAW_INIT_COUNT.fetch_add(1, Ordering::SeqCst);
    }
    fn in_game_flag() -> bool {
        IN_GAME.load(Ordering::SeqCst)
    }

    #[test]
    fn paint_full_cycle_and_draw_init_once() {
        IN_GAME.store(false, Ordering::SeqCst);
        DRAW_INIT_COUNT.store(0, Ordering::SeqCst);

        let mut api = VguiApi::default();
        api.draw_init = Some(counting_draw_init);
        api.is_in_game = Some(in_game_flag);
        init_api(&mut api, input());

        v_gui_startup(1024, 768);
        assert_eq!(DRAW_INIT_COUNT.load(Ordering::SeqCst), 1);
        // второй Startup: только resize, DrawInit не повторяется
        v_gui_startup(800, 600);
        assert_eq!(DRAW_INIT_COUNT.load(Ordering::SeqCst), 1);

        // не в игре -> Paint молчит
        v_gui_paint();
        IN_GAME.store(true, Ordering::SeqCst);
        v_gui_paint();

        with_instance(|state| {
            assert_eq!(state.scissor_history(), [true, false].as_slice());
            assert_eq!(state.app().external_tick_count(), 1);
            let root = state.root_panel().expect("root");
            let panel = root.borrow();
            assert_eq!(panel.bounds(), (0, 0, 800, 600));
            assert_eq!(panel.repaint_count(), 1);
            assert_eq!(panel.paint_traverse_count(), 1);
        });

        v_gui_shutdown();
        assert!(v_gui_get_panel().is_null());
        IN_GAME.store(false, Ordering::SeqCst);
    }

    #[test]
    fn cursor_and_default_cursor_values() {
        let c = Cursor::new(VGuiDefaultCursor::DcNone);
        assert_eq!(c.get_default_cursor(), VGuiDefaultCursor::DcNone);
        assert_eq!(VGuiDefaultCursor::DcUser as i32, 0);
        assert_eq!(VGuiDefaultCursor::DcLast as i32, 14);
        assert_eq!(VGuiMouseAction::MaWheel as i32, 3);
        assert_eq!(VGuiKeyAction::KaReleased as i32, 2);
    }
}
