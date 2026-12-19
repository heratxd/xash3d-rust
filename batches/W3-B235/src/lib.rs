//! Порт `xash3d/vgui_support/vgui_main.h` (225 строк, Xash3D) — PASS 1:
//! интерфейс `vgui_support`: типы `FontCache` / `CEngineSurface` /
//! `CEngineApp`, свободные функции ввода/клипа и глобалы
//! (`g_api`, `g_FontCache`, `surface`, `root`).
//!
//! Это заголовочный файл: тел здесь нет, кроме inline-определений
//! (пустые заглушки `CEngineSurface`, `CEngineApp::main`).
//! Inline-тела перенесены дословно; реализации из .cpp остаются за
//! соседними батчами и помечены STUB/NEEDS (без `todo!`-паник):
//! - `vgui_font.cpp` (B232) — `FontCache::GetTextureForChar` /
//!   `AllocatePageForChar`;
//! - `vgui_surf.cpp` (B236) — методы поверхности, ходящие в `g_api`
//!   и `ClipRect`;
//! - `vgui_input.cpp` (B233) / `vgui_clip.cpp` (B231) — свободные
//!   функции объявлены здесь как трейт [`VguiMainHost`], диспетч —
//!   тонкие обёртки с именами C.
//!
//! Внешние типы Valve VGUI (`Panel`, `Font`, `Cursor`, `SurfaceBase`,
//! `App`) и движковые (`vguiapi_t`, `vpoint_t`, `qboolean`) — локальные
//! минимальные версии `dedup`, заменяются настоящими при сведении
//! крейтов. Указатели `Font*`/`Panel*`/`Cursor*` представлены id-типами
//! ([`FontId`]/[`PanelId`]/[`CursorId`], как `Font*`-identity в B232).

#![forbid(unsafe_code)]

use std::sync::{Mutex, MutexGuard, OnceLock};

// ============================ dedup: движок / VGUI ==========================

/// `qboolean` из `xash3d_types.h` (C: `int`, 0 — false). // dedup
pub type Qboolean = bool;

/// `vec2_t` из `xash3d_types.h`: пара float. // dedup
pub type Vec2 = [f32; 2];

/// `vpoint_t` из `engine/vgui_api.h`: точка + текстурная координата. // dedup
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VpointT {
    pub point: Vec2,
    pub coord: Vec2,
}

/// Identity `Font*` (ключ кэша в оригинале — сам указатель). // dedup
pub type FontId = usize;
/// Identity `Panel*`. // dedup
pub type PanelId = usize;
/// Identity `Cursor*`. // dedup
pub type CursorId = usize;

/// `enum VGUI_MouseAction` из `vgui_api.h`. // dedup
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum VguiMouseAction {
    MaPressed = 0,
    MaReleased,
    MaDouble,
    MaWheel,
}
/// Исходное имя типа.
#[allow(non_camel_case_types)]
pub type VGUI_MouseAction = VguiMouseAction;
impl VguiMouseAction {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::MaPressed),
            1 => Some(Self::MaReleased),
            2 => Some(Self::MaDouble),
            3 => Some(Self::MaWheel),
            _ => None,
        }
    }
}

/// `enum VGUI_KeyAction` из `vgui_api.h`. // dedup
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum VguiKeyAction {
    KaTyped = 0,
    KaPressed,
    KaReleased,
}
/// Исходное имя типа.
#[allow(non_camel_case_types)]
pub type VGUI_KeyAction = VguiKeyAction;
impl VguiKeyAction {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::KaTyped),
            1 => Some(Self::KaPressed),
            2 => Some(Self::KaReleased),
            _ => None,
        }
    }
}

/// `enum VGUI_KeyCode` из `vgui_api.h`: `KEY_0=0 .. KEY_LAST=103`. // dedup
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum VguiKeyCode {
    Key0 = 0, Key1, Key2, Key3, Key4, Key5, Key6, Key7, Key8, Key9,
    KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM,
    KeyN, KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    KeyPad0, KeyPad1, KeyPad2, KeyPad3, KeyPad4, KeyPad5, KeyPad6, KeyPad7,
    KeyPad8, KeyPad9, KeyPadDivide, KeyPadMultiply, KeyPadMinus, KeyPadPlus,
    KeyPadEnter, KeyPadDecimal, KeyLBracket, KeyRBracket, KeySemicolon,
    KeyApostrophe, KeyBackquote, KeyComma, KeyPeriod, KeySlash, KeyBackslash,
    KeyMinus, KeyEqual, KeyEnter, KeySpace, KeyBackspace, KeyTab, KeyCapsLock,
    KeyNumLock, KeyEscape, KeyScrollLock, KeyInsert, KeyDelete, KeyHome,
    KeyEnd, KeyPageUp, KeyPageDown, KeyBreak, KeyLShift, KeyRShift, KeyLAlt,
    KeyRAlt, KeyLControl, KeyRControl, KeyLWin, KeyRWin, KeyApp, KeyUp,
    KeyLeft, KeyDown, KeyRight, KeyF1, KeyF2, KeyF3, KeyF4, KeyF5, KeyF6,
    KeyF7, KeyF8, KeyF9, KeyF10, KeyF11, KeyF12, KeyLast,
}
/// Исходное имя типа.
#[allow(non_camel_case_types)]
pub type VGUI_KeyCode = VguiKeyCode;
impl VguiKeyCode {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
    pub fn from_i32(v: i32) -> Option<Self> {
        use VguiKeyCode::*;
        Some(match v {
            0 => Key0, 1 => Key1, 2 => Key2, 3 => Key3, 4 => Key4, 5 => Key5,
            6 => Key6, 7 => Key7, 8 => Key8, 9 => Key9, 10 => KeyA, 11 => KeyB,
            12 => KeyC, 13 => KeyD, 14 => KeyE, 15 => KeyF, 16 => KeyG, 17 => KeyH,
            18 => KeyI, 19 => KeyJ, 20 => KeyK, 21 => KeyL, 22 => KeyM, 23 => KeyN,
            24 => KeyO, 25 => KeyP, 26 => KeyQ, 27 => KeyR, 28 => KeyS, 29 => KeyT,
            30 => KeyU, 31 => KeyV, 32 => KeyW, 33 => KeyX, 34 => KeyY, 35 => KeyZ,
            36 => KeyPad0, 37 => KeyPad1, 38 => KeyPad2, 39 => KeyPad3, 40 => KeyPad4,
            41 => KeyPad5, 42 => KeyPad6, 43 => KeyPad7, 44 => KeyPad8, 45 => KeyPad9,
            46 => KeyPadDivide, 47 => KeyPadMultiply, 48 => KeyPadMinus, 49 => KeyPadPlus,
            50 => KeyPadEnter, 51 => KeyPadDecimal, 52 => KeyLBracket, 53 => KeyRBracket,
            54 => KeySemicolon, 55 => KeyApostrophe, 56 => KeyBackquote, 57 => KeyComma,
            58 => KeyPeriod, 59 => KeySlash, 60 => KeyBackslash, 61 => KeyMinus,
            62 => KeyEqual, 63 => KeyEnter, 64 => KeySpace, 65 => KeyBackspace, 66 => KeyTab,
            67 => KeyCapsLock, 68 => KeyNumLock, 69 => KeyEscape, 70 => KeyScrollLock,
            71 => KeyInsert, 72 => KeyDelete, 73 => KeyHome, 74 => KeyEnd, 75 => KeyPageUp,
            76 => KeyPageDown, 77 => KeyBreak, 78 => KeyLShift, 79 => KeyRShift, 80 => KeyLAlt,
            81 => KeyRAlt, 82 => KeyLControl, 83 => KeyRControl, 84 => KeyLWin, 85 => KeyRWin,
            86 => KeyApp, 87 => KeyUp, 88 => KeyLeft, 89 => KeyDown, 90 => KeyRight,
            91 => KeyF1, 92 => KeyF2, 93 => KeyF3, 94 => KeyF4, 95 => KeyF5, 96 => KeyF6,
            97 => KeyF7, 98 => KeyF8, 99 => KeyF9, 100 => KeyF10, 101 => KeyF11,
            102 => KeyF12, 103 => KeyLast,
            _ => return None,
        })
    }
}

/// Внутренний `vgui::KeyCode` (Valve, `VGUI_KeyCode.h` — в репозитории
/// отсутствует): число без проверки диапазона. // dedup
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyCode(pub i32);
impl KeyCode {
    pub const fn from_i32(v: i32) -> Self {
        Self(v)
    }
    pub const fn as_i32(self) -> i32 {
        self.0
    }
}

/// Внутренний `vgui::MouseCode` (Valve, `VGUI_MouseCode.h`). // dedup
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseCode(pub i32);
impl MouseCode {
    pub const fn from_i32(v: i32) -> Self {
        Self(v)
    }
    pub const fn as_i32(self) -> i32 {
        self.0
    }
}

/// Минимальный `vguiapi_t` (`vgui_api.h`, таблица из 28 полей) — только
/// слоты, используемые этим заголовком и деструктором поверхности:
/// `GetCursorPos` (inline в `vgui_main.h:154`) и `DrawShutdown`
/// (тело `~CEngineSurface` в `vgui_surf.cpp`). // dedup NEEDS
#[derive(Clone, Copy, Debug, Default)]
pub struct VguiApiT {
    /// `GetCursorPos(int *x, int *y)` — пара `(x, y)` вместо out-указателей.
    pub get_cursor_pos: Option<fn(&mut i32, &mut i32)>,
    /// `DrawShutdown(void)`.
    pub draw_shutdown: Option<fn()>,
}
/// Исходное имя типа.
pub type VguiApi = VguiApiT;

// ============================ FontCache (строки 56–115) =====================

/// `typedef unsigned short HCacheEntry;`
pub type HCacheEntry = u16;

/// Бакеты размеров страницы шрифта (анонимный enum в классе,
/// `FONT_PAGE_SIZE_COUNT` — последний).
pub const FONT_PAGE_SIZE_16: usize = 0;
pub const FONT_PAGE_SIZE_32: usize = 1;
pub const FONT_PAGE_SIZE_64: usize = 2;
pub const FONT_PAGE_SIZE_128: usize = 3;
pub const FONT_PAGE_SIZE_COUNT: usize = 4;

/// `FontCache::s_pFontPageSize[FONT_PAGE_SIZE_COUNT]`
/// (значение — `vgui_font.cpp:28`).
pub const S_P_FONT_PAGE_SIZE: [i32; FONT_PAGE_SIZE_COUNT] = [16, 32, 64, 128];

/// `FontCache::CacheEntry_t` — один символ в кэше.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CacheEntryT {
    /// `Font *font` — identity указателя (см. [`FontId`]).
    pub font: FontId,
    /// C++ `char` (signed на целевой платформе).
    pub ch: i8,
    /// C++ `byte page`.
    pub page: u8,
    pub tex_coords: [f32; 4],
    /// Двусвязный LRU-список.
    pub next_entry: HCacheEntry,
    pub prev_entry: HCacheEntry,
}

/// `FontCache::Page_t` — одна текстурная страница.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageT {
    pub texture_id: i16,
    pub font_height: i16,
    /// Полный размер страницы.
    pub wide: i16,
    pub tall: i16,
    /// Позиция следующего нового символа.
    pub next_x: i16,
    pub next_y: i16,
}

/// `FontCache` (`vgui_main.h:56-115`).
///
/// Поля 1:1 с C++: `m_CharCache` (`CUtlRBTree`, здесь `Vec` — индекс
/// совпадает с `HCacheEntry`), `m_PageList` (`CUtlVector<Page_t>`),
/// `m_pCurrPage[FONT_PAGE_SIZE_COUNT]`, `m_LRUListHeadIndex`.
#[derive(Clone, Debug)]
pub struct FontCache {
    char_cache: Vec<CacheEntryT>,
    page_list: Vec<PageT>,
    curr_page: [i32; FONT_PAGE_SIZE_COUNT],
    lru_list_head_index: HCacheEntry,
}

impl Default for FontCache {
    fn default() -> Self {
        Self::new()
    }
}

impl FontCache {
    pub const FONT_PAGE_SIZE_16: usize = FONT_PAGE_SIZE_16;
    pub const FONT_PAGE_SIZE_32: usize = FONT_PAGE_SIZE_32;
    pub const FONT_PAGE_SIZE_64: usize = FONT_PAGE_SIZE_64;
    pub const FONT_PAGE_SIZE_128: usize = FONT_PAGE_SIZE_128;
    pub const FONT_PAGE_SIZE_COUNT: usize = FONT_PAGE_SIZE_COUNT;
    /// `FontCache::s_pFontPageSize`.
    pub const S_P_FONT_PAGE_SIZE: [i32; FONT_PAGE_SIZE_COUNT] = S_P_FONT_PAGE_SIZE;

    /// `FontCache::FontCache()` (`vgui_font.cpp:30`): sentinel-голова
    /// LRU сама на себя, `m_pCurrPage[i] = -1`.
    pub fn new() -> Self {
        let list_head = CacheEntryT {
            font: 0,
            ch: 0,
            ..CacheEntryT::default()
        };
        Self {
            char_cache: vec![CacheEntryT {
                next_entry: 0,
                prev_entry: 0,
                ..list_head
            }],
            page_list: Vec::new(),
            curr_page: [-1; FONT_PAGE_SIZE_COUNT],
            lru_list_head_index: 0,
        }
    }

    /// `static bool CacheEntryLessFunc(lhs, rhs)` (`vgui_font.cpp:43`):
    /// сначала указатель шрифта, затем символ.
    pub fn cache_entry_less_func(lhs: &CacheEntryT, rhs: &CacheEntryT) -> bool {
        if lhs.font < rhs.font {
            true
        } else if lhs.font > rhs.font {
            false
        } else {
            lhs.ch < rhs.ch
        }
    }

    /// `int ComputePageType(int charTall) const` (`vgui_font.cpp:112`):
    /// первый бакет с `charTall < size`, иначе `-1`.
    pub fn compute_page_type(&self, char_tall: i32) -> i32 {
        for (i, size) in S_P_FONT_PAGE_SIZE.iter().enumerate() {
            if char_tall < *size {
                return i as i32;
            }
        }
        -1
    }

    /// Нет в заголовке: `GetTextureForChar(Font*, char, int*, float**)`.
    /// В Rust `float**` становится вызывающим `[f32; 4]`.
    ///
    /// STUB (PASS 1): тело — `vgui_font.cpp` (B232, нужен `Font` + `g_api`).
    /// Всегда `false`, out-параметры не трогает (без паники).
    pub fn get_texture_for_char(
        &mut self,
        _font: FontId,
        _ch: i8,
        _texture_id: &mut i32,
        _tex_coords: &mut [f32; 4],
    ) -> bool {
        false
    }

    // Приватный в C++ (`AllocatePageForChar`, строка 99); здесь pub —
    // Rust-видимость внутри крейта для тестов не нужна, тело за B232.
    /// STUB (PASS 1): тело — `vgui_font.cpp:122` (B232). Всегда `false`.
    pub fn allocate_page_for_char(
        &mut self,
        _char_wide: i32,
        _char_tall: i32,
        _page_index: &mut i32,
        _draw_x: &mut i32,
        _draw_y: &mut i32,
        _twide: &mut i32,
        _ttall: &mut i32,
    ) -> bool {
        false
    }

    pub fn char_cache(&self) -> &[CacheEntryT] {
        &self.char_cache
    }
    pub fn page_list(&self) -> &[PageT] {
        &self.page_list
    }
    pub fn curr_page(&self) -> &[i32; FONT_PAGE_SIZE_COUNT] {
        &self.curr_page
    }
    pub fn lru_list_head_index(&self) -> HCacheEntry {
        self.lru_list_head_index
    }
}

// ============================ CEngineSurface (117–189) ======================

/// Приватный `paintState_t` (строка 120). В Rust тип публичен (иначе
/// нельзя именовать поле стека), в C++ он виден только классу.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaintStateT {
    pub panel: Option<PanelId>,
    pub translate_x: i32,
    pub translate_y: i32,
    pub scissor_left: i32,
    pub scissor_right: i32,
    pub scissor_top: i32,
    pub scissor_bottom: i32,
}

/// Виртуальный интерфейс `SurfaceBase` в объёме переопределений
/// `CEngineSurface` из заголовка (строки 146–180). Inline-тела —
/// в impl ниже; методы, чьи тела живут в `vgui_surf.cpp`, — STUB. // dedup
pub trait SurfaceBase {
    fn get_embedded_panel(&self) -> Option<PanelId>;
    fn set_fullscreen_mode(&mut self, wide: i32, tall: i32, bpp: i32) -> bool;
    fn set_windowed_mode(&mut self);
    fn set_title(&mut self, title: &str);
    fn create_popup(&mut self, embedded_panel: Option<PanelId>);
    fn is_within(&self, x: i32, y: i32) -> bool;
    fn has_focus(&self) -> bool;
    /// C++: `GetMousePos(int &x, int &y)` — пара вместо out-параметров.
    fn get_mouse_pos(&self) -> (i32, i32);
    fn create_new_texture_id(&mut self) -> i32;
    fn draw_set_color(&mut self, r: i32, g: i32, b: i32, a: i32);
    fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32, a: i32);
    fn draw_filled_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32);
    fn draw_outlined_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32);
    fn draw_set_text_font(&mut self, font: Option<FontId>);
    fn draw_set_text_pos(&mut self, x: i32, y: i32);
    fn draw_print_text(&mut self, text: &str, text_len: i32);
    fn draw_set_texture_rgba(&mut self, id: i32, rgba: &[u8], wide: i32, tall: i32);
    fn draw_set_texture(&mut self, id: i32);
    fn draw_textured_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32);
    fn create_plat(&mut self) -> bool;
    fn recreate_context(&mut self) -> bool;
    fn set_cursor(&mut self, cursor: Option<CursorId>);
    fn push_make_current(&mut self, panel: Option<PanelId>, use_insets: bool);
    fn pop_make_current(&mut self, panel: Option<PanelId>);
    fn enable_mouse_capture(&mut self, state: bool);
    fn invalidate(&mut self, panel: Option<PanelId>);
    fn set_as_top_most(&mut self, state: bool);
    fn apply_changes(&mut self);
    fn swap_buffers(&mut self);
}

/// `CEngineSurface : public SurfaceBase` (строки 117–189).
///
/// Поля — композиция базы (`_embeddedPanel` из `SurfaceBase`) и своих:
/// `_translateX/Y`, `_surfaceExtents[4]`, `_paintStack`, защищённые
/// `_hCurrentFont`, `_hCurrentCursor`, `_drawTextPos[2]`,
/// `_drawColor[4]`, `_drawTextColor[4]`.
pub struct CEngineSurface {
    embedded_panel: Option<PanelId>,
    translate_x: i32,
    translate_y: i32,
    surface_extents: [i32; 4],
    paint_stack: Vec<PaintStateT>,
    current_font: Option<FontId>,
    current_cursor: Option<CursorId>,
    draw_text_pos: [i32; 2],
    draw_color: [i32; 4],
    draw_text_color: [i32; 4],
}

impl CEngineSurface {
    /// `CEngineSurface(Panel *embeddedPanel)` (`vgui_surf.cpp:31`):
    /// цвета 255, `_surfaceExtents = {0, 0, w, h}` из `embeddedPanel->getSize`
    /// (здесь размер — параметры вместо живого `Panel`), остальное нули/null.
    pub fn new(embedded_panel: Option<PanelId>, embedded_wide: i32, embedded_tall: i32) -> Self {
        Self {
            embedded_panel,
            translate_x: 0,
            translate_y: 0,
            surface_extents: [0, 0, embedded_wide, embedded_tall],
            paint_stack: Vec::new(),
            current_font: None,
            current_cursor: None,
            draw_text_pos: [0, 0],
            draw_color: [255; 4],
            draw_text_color: [255; 4],
        }
    }

    /// `void SetupPaintState(const paintState_t&)` — приватный в C++.
    /// Тело `vgui_surf.cpp:70`: translate + `SetScissorRect(...)`. Здесь —
    /// только translate; вызов клип-хоста — NEEDS (B236/B231).
    #[allow(dead_code)]
    fn setup_paint_state(&mut self, paint_state: &PaintStateT) {
        self.translate_x = paint_state.translate_x;
        self.translate_y = paint_state.translate_y;
    }

    /// `void InitVertex(vpoint_t&, int, int, float, float)`
    /// (`vgui_surf.cpp:78`): точка сдвигается текущим translate,
    /// текстурная координата — как есть.
    #[allow(dead_code)]
    fn init_vertex(&self, vertex: &mut VpointT, x: i32, y: i32, u: f32, v: f32) {
        vertex.point = [(x + self.translate_x) as f32, (y + self.translate_y) as f32];
        vertex.coord = [u, v];
    }

    pub fn surface_extents(&self) -> [i32; 4] {
        self.surface_extents
    }
    pub fn paint_stack(&self) -> &[PaintStateT] {
        &self.paint_stack
    }
    pub fn paint_stack_mut(&mut self) -> &mut Vec<PaintStateT> {
        &mut self.paint_stack
    }
    pub fn translate(&self) -> (i32, i32) {
        (self.translate_x, self.translate_y)
    }
    pub fn current_font(&self) -> Option<FontId> {
        self.current_font
    }
    pub fn current_cursor(&self) -> Option<CursorId> {
        self.current_cursor
    }
    pub fn draw_text_pos(&self) -> [i32; 2] {
        self.draw_text_pos
    }
    pub fn draw_color(&self) -> [i32; 4] {
        self.draw_color
    }
    pub fn draw_text_color(&self) -> [i32; 4] {
        self.draw_text_color
    }
}

impl Drop for CEngineSurface {
    /// `~CEngineSurface()` (`vgui_surf.cpp:47`): `g_api->DrawShutdown()`.
    /// Без `g_api`/слота — no-op (в C это разыменование null).
    fn drop(&mut self) {
        if let Some(api) = g_api() {
            if let Some(f) = api.draw_shutdown {
                f();
            }
        }
    }
}

impl SurfaceBase for CEngineSurface {
    /// `getEmbeddedPanel()` — возвращает `_embeddedPanel` (`vgui_surf.cpp:52`).
    fn get_embedded_panel(&self) -> Option<PanelId> {
        self.embedded_panel
    }

    /// `vgui_surf.cpp:321`: активный код всегда `false` (видеорежим
    /// VGUI не меняет; закомментированный `R_DescribeVIDMode` не портирован).
    fn set_fullscreen_mode(&mut self, _wide: i32, _tall: i32, _bpp: i32) -> bool {
        false
    }
    /// `vgui_surf.cpp:333`: no-op (закомментированный `Cvar_SetFloat` пропущен).
    fn set_windowed_mode(&mut self) {}
    /// Inline в заголовке: пусто.
    fn set_title(&mut self, _title: &str) {}
    /// Inline в заголовке: пусто.
    fn create_popup(&mut self, _embedded_panel: Option<PanelId>) {}
    /// Inline в заголовке: всегда true.
    fn is_within(&self, _x: i32, _y: i32) -> bool {
        true
    }
    /// `vgui_surf.cpp:57`: всегда true (комментарий про HOST_NOFOCUS — в силе).
    fn has_focus(&self) -> bool {
        true
    }
    /// Inline в заголовке: `g_api->GetCursorPos(&x, &y)`. Без `g_api` в C —
    /// UB; здесь `(0, 0)` (безопасное отклонение).
    fn get_mouse_pos(&self) -> (i32, i32) {
        let (mut x, mut y) = (0, 0);
        if let Some(api) = g_api() {
            if let Some(f) = api.get_cursor_pos {
                f(&mut x, &mut y);
            }
        }
        (x, y)
    }

    /// STUB (PASS 1): тело — `vgui_surf.cpp:86` (`g_api->GenerateTexture()`),
    /// слот `generate_texture` в минимальном `VguiApiT` отсутствует -> `0`.
    fn create_new_texture_id(&mut self) -> i32 {
        0
    }
    /// `vgui_surf.cpp:91`: чистая запись в `_drawColor`.
    fn draw_set_color(&mut self, r: i32, g: i32, b: i32, a: i32) {
        self.draw_color = [r, g, b, a];
    }
    /// `vgui_surf.cpp:99`: чистая запись в `_drawTextColor`.
    fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32, a: i32) {
        self.draw_text_color = [r, g, b, a];
    }
    /// STUB (PASS 1): тело — `vgui_surf.cpp:107` (`ClipRect` + `g_api`, B236/B231).
    fn draw_filled_rect(&mut self, _x0: i32, _y0: i32, _x1: i32, _y1: i32) {}
    /// STUB (PASS 1): тело — `vgui_surf.cpp:127` (B236).
    fn draw_outlined_rect(&mut self, _x0: i32, _y0: i32, _x1: i32, _y1: i32) {}
    /// `vgui_surf.cpp:137`: `_hCurrentFont = font`.
    fn draw_set_text_font(&mut self, font: Option<FontId>) {
        self.current_font = font;
    }
    /// `vgui_surf.cpp:142`: `_drawTextPos = {x, y}`.
    fn draw_set_text_pos(&mut self, x: i32, y: i32) {
        self.draw_text_pos = [x, y];
    }
    /// STUB (PASS 1): тело — `vgui_surf.cpp:148` (B236).
    fn draw_print_text(&mut self, _text: &str, _text_len: i32) {}
    /// STUB (PASS 1): тело — `vgui_surf.cpp` (B236).
    fn draw_set_texture_rgba(&mut self, _id: i32, _rgba: &[u8], _wide: i32, _tall: i32) {}
    /// STUB (PASS 1): тело — `vgui_surf.cpp` (B236).
    fn draw_set_texture(&mut self, _id: i32) {}
    /// STUB (PASS 1): тело — `vgui_surf.cpp` (B236).
    fn draw_textured_rect(&mut self, _x0: i32, _y0: i32, _x1: i32, _y1: i32) {}
    /// Inline в заголовке: false.
    fn create_plat(&mut self) -> bool {
        false
    }
    /// Inline в заголовке: false.
    fn recreate_context(&mut self) -> bool {
        false
    }
    /// `vgui_surf.cpp:64`: `_currentCursor = cursor` (поле заголовка —
    /// `_hCurrentCursor`); вызов `g_api->CursorSelect(...)` — NEEDS (B236,
    /// слота в минимальном `VguiApiT` нет).
    fn set_cursor(&mut self, cursor: Option<CursorId>) {
        self.current_cursor = cursor;
    }
    /// STUB (PASS 1): тело — `vgui_surf.cpp:275` (стек покраски, B236).
    fn push_make_current(&mut self, _panel: Option<PanelId>, _use_insets: bool) {}
    /// STUB (PASS 1): тело — `vgui_surf.cpp:306` (B236).
    fn pop_make_current(&mut self, _panel: Option<PanelId>) {}

    /// Inline в заголовке («не используется в engine instance»): пусто.
    fn enable_mouse_capture(&mut self, _state: bool) {}
    /// Inline: пусто.
    fn invalidate(&mut self, _panel: Option<PanelId>) {}
    /// Inline: пусто.
    fn set_as_top_most(&mut self, _state: bool) {}
    /// Inline: пусто.
    fn apply_changes(&mut self) {}
    /// Inline: пусто.
    fn swap_buffers(&mut self) {}
}

// ============================ CEngineApp (191–197) ==========================

/// База `App` (Valve `VGUI_App.h`) в объёме, нужном этому заголовку:
/// только `externalMain` из конструктора. // dedup
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct App {
    external_main: bool,
}
impl App {
    pub const fn new(external_main: bool) -> Self {
        Self { external_main }
    }
    pub const fn external_main(&self) -> bool {
        self.external_main
    }
}

/// `CEngineApp : public App` (строки 192–197): приложение как часть
/// движка (`externalMain = true` по умолчанию), `main` — пустой stub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CEngineApp {
    app: App,
}
impl Default for CEngineApp {
    fn default() -> Self {
        Self::new()
    }
}
impl CEngineApp {
    /// `CEngineApp(bool externalMain = true)`.
    pub const fn new() -> Self {
        Self { app: App::new(true) }
    }
    /// `CEngineApp(externalMain)` с явным флагом.
    pub const fn new_with(external_main: bool) -> Self {
        Self { app: App::new(external_main) }
    }
    pub const fn external_main(&self) -> bool {
        self.app.external_main()
    }
    /// Inline в заголовке: `virtual void main(int argc, char* argv[]) { }`.
    /// `char* argv[]` в Rust — `&[String]`, `argc` сохранён для зеркальности.
    pub fn main(&mut self, _argc: i32, _argv: &[String]) {}
}

// ============================ глобалы (52, 218, 221–222) ====================

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

static G_API: OnceLock<Mutex<Option<VguiApiT>>> = OnceLock::new();
static G_FONT_CACHE: OnceLock<Mutex<Option<FontCache>>> = OnceLock::new();
static SURFACE: OnceLock<Mutex<Option<CEngineSurface>>> = OnceLock::new();
static ROOT: OnceLock<Mutex<Option<PanelId>>> = OnceLock::new();

fn g_api_slot() -> &'static Mutex<Option<VguiApiT>> {
    G_API.get_or_init(|| Mutex::new(None))
}
fn g_font_cache_slot() -> &'static Mutex<Option<FontCache>> {
    G_FONT_CACHE.get_or_init(|| Mutex::new(None))
}
fn surface_slot() -> &'static Mutex<Option<CEngineSurface>> {
    SURFACE.get_or_init(|| Mutex::new(None))
}
fn root_slot() -> &'static Mutex<Option<PanelId>> {
    ROOT.get_or_init(|| Mutex::new(None))
}

/// `extern vguiapi_t *g_api` — чтение (копия таблицы слотов).
pub fn g_api() -> Option<VguiApiT> {
    *lock(g_api_slot())
}
/// Запись `g_api` (`InitAPI` в `vgui_int.cpp` кладёт сюда указатель).
pub fn set_g_api(api: Option<VguiApiT>) {
    *lock(g_api_slot()) = api;
}

/// `extern FontCache *g_FontCache` — есть ли живой кэш.
pub fn has_g_font_cache() -> bool {
    lock(g_font_cache_slot()).is_some()
}
/// Запись `g_FontCache` (ленивое создание — в `vgui_int.cpp`, B234).
pub fn set_g_font_cache(cache: Option<FontCache>) {
    *lock(g_font_cache_slot()) = cache;
}
/// Доступ к `g_FontCache` мутабельно; `None`, если кэша нет (в C — null).
pub fn with_g_font_cache_mut<R>(f: impl FnOnce(&mut FontCache) -> R) -> Option<R> {
    lock(g_font_cache_slot()).as_mut().map(f)
}

/// `extern CEngineSurface *surface` — есть ли живая поверхность.
pub fn has_surface() -> bool {
    lock(surface_slot()).is_some()
}
/// Запись `surface` (создаёт `vgui_int.cpp`, B234).
pub fn set_surface(surface: Option<CEngineSurface>) {
    *lock(surface_slot()) = surface;
}
/// Доступ к `surface` неизменяемо; `None`, если поверхности нет.
pub fn with_surface<R>(f: impl FnOnce(&CEngineSurface) -> R) -> Option<R> {
    lock(surface_slot()).as_ref().map(f)
}
/// Доступ к `surface` мутабельно; `None`, если поверхности нет.
pub fn with_surface_mut<R>(f: impl FnOnce(&mut CEngineSurface) -> R) -> Option<R> {
    lock(surface_slot()).as_mut().map(f)
}

/// `extern Panel *root` — чтение.
pub fn root_panel() -> Option<PanelId> {
    *lock(root_slot())
}
/// Запись `root` (корневая панель создаётся в `vgui_int.cpp`, B234).
pub fn set_root_panel(panel: Option<PanelId>) {
    *lock(root_slot()) = panel;
}

// ==================== свободные функции (199–216) ===========================

/// Хост свободных функций заголовка: тела — `vgui_input.cpp` (B233)
/// и `vgui_clip.cpp` (B231). `VGui_GetPanel` возвращает `void*` в C;
/// здесь — [`PanelId`] (безопасное отклонение). // dedup NEEDS
pub trait VguiMainHost {
    fn vgui_init_cursors(&mut self);
    fn vgui_cursor_select(&mut self, cursor: Option<CursorId>);
    fn vgui_activate_current_cursor(&mut self);
    fn vgui_get_panel(&mut self) -> Option<PanelId>;
    fn vgui_run_frame(&mut self);
    fn vgui_paint(&mut self);
    fn vgui_mouse(&mut self, action: VguiMouseAction, code: i32);
    fn vgui_key(&mut self, action: VguiKeyAction, code: VguiKeyCode);
    fn vgui_mouse_move(&mut self, x: i32, y: i32);
    fn enable_scissor(&mut self, enable: Qboolean);
    fn set_scissor_rect(&mut self, left: i32, top: i32, right: i32, bottom: i32);
    fn clip_rect(
        &mut self,
        in_ul: &VpointT,
        in_lr: &VpointT,
        out_ul: &mut VpointT,
        out_lr: &mut VpointT,
    ) -> Qboolean;
}

/// `void VGUI_InitCursors(void);` — `vgui_input.cpp`.
#[allow(non_snake_case)]
pub fn VGUI_InitCursors<H: VguiMainHost>(host: &mut H) {
    host.vgui_init_cursors();
}
/// `void VGUI_CursorSelect(Cursor *cursor);`
#[allow(non_snake_case)]
pub fn VGUI_CursorSelect<H: VguiMainHost>(host: &mut H, cursor: Option<CursorId>) {
    host.vgui_cursor_select(cursor);
}
/// `void VGUI_ActivateCurrentCursor(void);`
#[allow(non_snake_case)]
pub fn VGUI_ActivateCurrentCursor<H: VguiMainHost>(host: &mut H) {
    host.vgui_activate_current_cursor();
}
/// `void *VGui_GetPanel(void);` — `void*` заменён на [`PanelId`].
#[allow(non_snake_case)]
pub fn VGui_GetPanel<H: VguiMainHost>(host: &mut H) -> Option<PanelId> {
    host.vgui_get_panel()
}
/// `void VGui_RunFrame(void);`
#[allow(non_snake_case)]
pub fn VGui_RunFrame<H: VguiMainHost>(host: &mut H) {
    host.vgui_run_frame();
}
/// `void VGui_Paint(void);`
#[allow(non_snake_case)]
pub fn VGui_Paint<H: VguiMainHost>(host: &mut H) {
    host.vgui_paint();
}
/// `void VGUI_Mouse(VGUI_MouseAction action, int code);`
#[allow(non_snake_case)]
pub fn VGUI_Mouse<H: VguiMainHost>(host: &mut H, action: VguiMouseAction, code: i32) {
    host.vgui_mouse(action, code);
}
/// `void VGUI_Key(VGUI_KeyAction action, VGUI_KeyCode code);`
#[allow(non_snake_case)]
pub fn VGUI_Key<H: VguiMainHost>(host: &mut H, action: VguiKeyAction, code: VguiKeyCode) {
    host.vgui_key(action, code);
}
/// `void VGUI_MouseMove(int x, int y);`
#[allow(non_snake_case)]
pub fn VGUI_MouseMove<H: VguiMainHost>(host: &mut H, x: i32, y: i32) {
    host.vgui_mouse_move(x, y);
}
/// `void EnableScissor(qboolean enable);` — `vgui_clip.cpp`.
#[allow(non_snake_case)]
pub fn EnableScissor<H: VguiMainHost>(host: &mut H, enable: Qboolean) {
    host.enable_scissor(enable);
}
/// `void SetScissorRect(int left, int top, int right, int bottom);`
#[allow(non_snake_case)]
pub fn SetScissorRect<H: VguiMainHost>(host: &mut H, left: i32, top: i32, right: i32, bottom: i32) {
    host.set_scissor_rect(left, top, right, bottom);
}
/// `qboolean ClipRect(const vpoint_t&, const vpoint_t&, vpoint_t*, vpoint_t*);`
#[allow(non_snake_case)]
pub fn ClipRect<H: VguiMainHost>(
    host: &mut H,
    in_ul: &VpointT,
    in_lr: &VpointT,
    out_ul: &mut VpointT,
    out_lr: &mut VpointT,
) -> Qboolean {
    host.clip_rect(in_ul, in_lr, out_ul, out_lr)
}

// ============================ тесты =========================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn key_code_values_match_vgui_api() {
        assert_eq!(VguiKeyCode::Key0.as_i32(), 0);
        assert_eq!(VguiKeyCode::Key9.as_i32(), 9);
        assert_eq!(VguiKeyCode::KeyA.as_i32(), 10);
        assert_eq!(VguiKeyCode::KeyZ.as_i32(), 35);
        assert_eq!(VguiKeyCode::KeyPad0.as_i32(), 36);
        assert_eq!(VguiKeyCode::KeyEscape.as_i32(), 69);
        assert_eq!(VguiKeyCode::KeyF1.as_i32(), 91);
        assert_eq!(VguiKeyCode::KeyF12.as_i32(), 102);
        assert_eq!(VguiKeyCode::KeyLast.as_i32(), 103);
        assert_eq!(VguiKeyCode::from_i32(0), Some(VguiKeyCode::Key0));
        assert_eq!(VguiKeyCode::from_i32(103), Some(VguiKeyCode::KeyLast));
        assert_eq!(VguiKeyCode::from_i32(104), None);
        assert_eq!(VguiKeyCode::from_i32(-1), None);
        assert_eq!(KeyCode::from_i32(42).as_i32(), 42);
        assert_eq!(MouseCode::from_i32(-3).as_i32(), -3);
    }

    #[test]
    fn action_enums_match_vgui_api() {
        assert_eq!(VguiMouseAction::MaPressed.as_i32(), 0);
        assert_eq!(VguiMouseAction::MaWheel.as_i32(), 3);
        assert_eq!(VguiMouseAction::from_i32(3), Some(VguiMouseAction::MaWheel));
        assert_eq!(VguiMouseAction::from_i32(4), None);
        assert_eq!(VguiKeyAction::KaTyped.as_i32(), 0);
        assert_eq!(VguiKeyAction::KaReleased.as_i32(), 2);
        assert_eq!(VguiKeyAction::from_i32(-1), None);
    }

    #[test]
    fn font_page_size_constants() {
        assert_eq!(
            (FONT_PAGE_SIZE_16, FONT_PAGE_SIZE_32, FONT_PAGE_SIZE_64, FONT_PAGE_SIZE_128, FONT_PAGE_SIZE_COUNT),
            (0, 1, 2, 3, 4)
        );
        assert_eq!(S_P_FONT_PAGE_SIZE, [16, 32, 64, 128]);
        assert_eq!(FontCache::S_P_FONT_PAGE_SIZE, S_P_FONT_PAGE_SIZE);
    }

    #[test]
    fn font_cache_new_matches_ctor() {
        let cache = FontCache::new();
        assert_eq!(*cache.curr_page(), [-1; 4]);
        assert!(cache.page_list().is_empty());
        // Sentinel-голова LRU после конструктора сама на себя.
        assert_eq!(cache.lru_list_head_index(), 0);
        assert_eq!(cache.char_cache().len(), 1);
        let head = cache.char_cache()[0];
        assert_eq!((head.next_entry, head.prev_entry), (0, 0));
        assert_eq!((head.font, head.ch, head.page, head.tex_coords), (0, 0, 0, [0.0; 4]));
    }

    #[test]
    fn cache_entry_less_func_orders_by_font_then_char() {
        let a = CacheEntryT { font: 1, ch: 65, ..CacheEntryT::default() };
        let b = CacheEntryT { font: 2, ch: 65, ..CacheEntryT::default() };
        let c = CacheEntryT { font: 1, ch: 66, ..CacheEntryT::default() };
        assert!(FontCache::cache_entry_less_func(&a, &b));
        assert!(!FontCache::cache_entry_less_func(&b, &a));
        assert!(FontCache::cache_entry_less_func(&a, &c));
        assert!(!FontCache::cache_entry_less_func(&a, &a));
    }

    #[test]
    fn compute_page_type_boundaries() {
        let cache = FontCache::new();
        // Условие строго `<`: высота, равная размеру бакета, уходит выше.
        assert_eq!(cache.compute_page_type(0), 0);
        assert_eq!(cache.compute_page_type(15), 0);
        assert_eq!(cache.compute_page_type(16), 1);
        assert_eq!(cache.compute_page_type(31), 1);
        assert_eq!(cache.compute_page_type(32), 2);
        assert_eq!(cache.compute_page_type(63), 2);
        assert_eq!(cache.compute_page_type(64), 3);
        assert_eq!(cache.compute_page_type(127), 3);
        assert_eq!(cache.compute_page_type(128), -1);
    }

    #[test]
    fn surface_new_defaults() {
        let s = CEngineSurface::new(Some(7), 800, 600);
        assert_eq!(s.get_embedded_panel(), Some(7));
        assert_eq!(s.surface_extents(), [0, 0, 800, 600]);
        assert_eq!(s.draw_color(), [255; 4]);
        assert_eq!(s.draw_text_color(), [255; 4]);
        assert_eq!(s.draw_text_pos(), [0, 0]);
        assert_eq!(s.translate(), (0, 0));
        assert_eq!(s.current_font(), None);
        assert_eq!(s.current_cursor(), None);
        assert!(s.paint_stack().is_empty());
    }

    #[test]
    fn surface_inline_bodies() {
        let mut s = CEngineSurface::new(None, 1024, 768);
        assert!(s.is_within(i32::MIN, i32::MAX));
        assert!(s.has_focus());
        assert!(!s.create_plat());
        assert!(!s.recreate_context());
        // Пустые inline-тела заголовка не должны ничего менять/падать.
        s.set_title("ignored");
        s.create_popup(Some(1));
        s.enable_mouse_capture(true);
        s.invalidate(Some(2));
        s.set_as_top_most(true);
        s.apply_changes();
        s.swap_buffers();
        assert_eq!(s.surface_extents(), [0, 0, 1024, 768]);
        // Surf-стабы PASS 1: безопасные дефолты без паник.
        assert!(!s.set_fullscreen_mode(1920, 1080, 32));
        s.set_windowed_mode();
        assert_eq!(s.create_new_texture_id(), 0);
        s.draw_filled_rect(0, 0, 10, 10);
        s.draw_outlined_rect(0, 0, 10, 10);
        s.draw_print_text("hi", 2);
        s.draw_set_texture_rgba(1, &[0u8; 4], 2, 2);
        s.draw_set_texture(1);
        s.draw_textured_rect(0, 0, 10, 10);
        s.push_make_current(Some(1), true);
        s.pop_make_current(Some(1));
        s.set_cursor(Some(5));
        assert_eq!(s.current_cursor(), Some(5));
    }

    #[test]
    fn font_cache_stubs_return_false() {
        let mut c = FontCache::new();
        let mut tex_id: i32 = -7;
        let mut tex = [9.0f32; 4];
        assert!(!c.get_texture_for_char(1, b'A' as i8, &mut tex_id, &mut tex));
        assert_eq!((tex_id, tex), (-7, [9.0; 4]));
        let (mut pi, mut dx, mut dy, mut tw, mut th) = (0, 0, 0, 0, 0);
        assert!(!c.allocate_page_for_char(10, 10, &mut pi, &mut dx, &mut dy, &mut tw, &mut th));
        assert_eq!((pi, dx, dy, tw, th), (0, 0, 0, 0, 0));
    }

    #[test]
    fn surface_pure_setters() {
        let mut s = CEngineSurface::new(None, 0, 0);
        s.draw_set_color(1, 2, 3, 4);
        assert_eq!(s.draw_color(), [1, 2, 3, 4]);
        s.draw_set_text_color(5, 6, 7, 8);
        assert_eq!(s.draw_text_color(), [5, 6, 7, 8]);
        s.draw_set_text_font(Some(42));
        assert_eq!(s.current_font(), Some(42));
        s.draw_set_text_pos(11, 22);
        assert_eq!(s.draw_text_pos(), [11, 22]);
    }

    #[test]
    fn init_vertex_applies_translate() {
        let mut s = CEngineSurface::new(None, 0, 0);
        s.translate_x = 5;
        s.translate_y = -3;
        let mut v = VpointT::default();
        s.init_vertex(&mut v, 10, 20, 0.25, 0.75);
        assert_eq!(v.point, [15.0, 17.0]);
        assert_eq!(v.coord, [0.25, 0.75]);
    }

    #[test]
    fn engine_app_defaults_and_main_stub() {
        assert!(CEngineApp::new().external_main());
        assert!(CEngineApp::default().external_main());
        assert!(!CEngineApp::new_with(false).external_main());
        let mut app = CEngineApp::new();
        app.main(3, &["xash".to_string(), "-game".to_string(), "valve".to_string()]);
    }

    #[test]
    fn paint_state_fields() {
        let ps = PaintStateT {
            panel: Some(9),
            translate_x: 1,
            translate_y: 2,
            scissor_left: 3,
            scissor_right: 4,
            scissor_top: 5,
            scissor_bottom: 6,
        };
        assert_eq!((ps.panel, ps.translate_x, ps.scissor_bottom), (Some(9), 1, 6));
    }

    #[test]
    fn root_and_font_cache_globals() {
        assert_eq!(root_panel(), None);
        set_root_panel(Some(123));
        assert_eq!(root_panel(), Some(123));
        set_root_panel(None);
        assert_eq!(root_panel(), None);

        assert!(!has_g_font_cache());
        set_g_font_cache(Some(FontCache::new()));
        assert!(has_g_font_cache());
        assert_eq!(with_g_font_cache_mut(|c| c.compute_page_type(20)), Some(1));
        set_g_font_cache(None);
        assert!(!has_g_font_cache());
        assert_eq!(with_g_font_cache_mut(|_| 1), None);
    }

    #[test]
    fn surface_global_slot() {
        assert!(!has_surface());
        set_surface(Some(CEngineSurface::new(Some(3), 640, 480)));
        assert!(has_surface());
        assert_eq!(with_surface(|s| s.surface_extents()), Some([0, 0, 640, 480]));
        assert_eq!(with_surface_mut(|s| s.get_embedded_panel()), Some(Some(3)));
        set_surface(None);
        assert!(!has_surface());
        assert_eq!(with_surface(|_| 1), None);
    }

    static CURSOR: AtomicUsize = AtomicUsize::new(0);
    fn fake_cursor_pos(x: &mut i32, y: &mut i32) {
        *x = 17;
        *y = 23;
    }
    fn fake_shutdown() {
        CURSOR.fetch_add(1, Ordering::SeqCst);
    }

    #[test]
    fn g_api_mouse_pos_and_surface_dtor() {
        let s = CEngineSurface::new(None, 0, 0);
        // Без g_api: (0,0) вместо UB из C.
        assert_eq!(s.get_mouse_pos(), (0, 0));
        set_g_api(Some(VguiApiT {
            get_cursor_pos: Some(fake_cursor_pos),
            draw_shutdown: Some(fake_shutdown),
        }));
        assert_eq!(s.get_mouse_pos(), (17, 23));
        let before = CURSOR.load(Ordering::SeqCst);
        drop(s);
        assert!(CURSOR.load(Ordering::SeqCst) > before);
        set_g_api(None);
    }

    #[derive(Default)]
    struct MockHost {
        calls: Vec<String>,
        panel: Option<PanelId>,
        clip_ok: bool,
    }
    impl VguiMainHost for MockHost {
        fn vgui_init_cursors(&mut self) { self.calls.push("init_cursors".into()); }
        fn vgui_cursor_select(&mut self, c: Option<CursorId>) { self.calls.push(format!("cursor_select:{c:?}")); }
        fn vgui_activate_current_cursor(&mut self) { self.calls.push("activate_cursor".into()); }
        fn vgui_get_panel(&mut self) -> Option<PanelId> { self.calls.push("get_panel".into()); self.panel }
        fn vgui_run_frame(&mut self) { self.calls.push("run_frame".into()); }
        fn vgui_paint(&mut self) { self.calls.push("paint".into()); }
        fn vgui_mouse(&mut self, a: VguiMouseAction, code: i32) { self.calls.push(format!("mouse:{}:{code}", a.as_i32())); }
        fn vgui_key(&mut self, a: VguiKeyAction, c: VguiKeyCode) { self.calls.push(format!("key:{}:{}", a.as_i32(), c.as_i32())); }
        fn vgui_mouse_move(&mut self, x: i32, y: i32) { self.calls.push(format!("mouse_move:{x}:{y}")); }
        fn enable_scissor(&mut self, e: Qboolean) { self.calls.push(format!("scissor:{e}")); }
        fn set_scissor_rect(&mut self, l: i32, t: i32, r: i32, b: i32) { self.calls.push(format!("scissor_rect:{l}:{t}:{r}:{b}")); }
        fn clip_rect(&mut self, _a: &VpointT, _b: &VpointT, out_ul: &mut VpointT, _c: &mut VpointT) -> Qboolean {
            self.calls.push("clip".into());
            out_ul.point = [1.0, 2.0];
            self.clip_ok
        }
    }

    #[test]
    fn free_functions_dispatch_to_host() {
        let mut h = MockHost { panel: Some(77), clip_ok: true, ..MockHost::default() };
        VGUI_InitCursors(&mut h);
        VGUI_CursorSelect(&mut h, Some(4));
        VGUI_ActivateCurrentCursor(&mut h);
        assert_eq!(VGui_GetPanel(&mut h), Some(77));
        VGui_RunFrame(&mut h);
        VGui_Paint(&mut h);
        VGUI_Mouse(&mut h, VguiMouseAction::MaWheel, -120);
        VGUI_Key(&mut h, VguiKeyAction::KaPressed, VguiKeyCode::KeyEscape);
        VGUI_MouseMove(&mut h, 30, 40);
        EnableScissor(&mut h, true);
        SetScissorRect(&mut h, 1, 2, 3, 4);
        let (ul, lr) = (VpointT::default(), VpointT::default());
        let (mut oul, mut olr) = (VpointT::default(), VpointT::default());
        assert!(ClipRect(&mut h, &ul, &lr, &mut oul, &mut olr));
        assert_eq!(oul.point, [1.0, 2.0]);
        assert_eq!(
            h.calls,
            [
                "init_cursors", "cursor_select:Some(4)", "activate_cursor", "get_panel",
                "run_frame", "paint", "mouse:3:-120", "key:1:69", "mouse_move:30:40",
                "scissor:true", "scissor_rect:1:2:3:4", "clip",
            ]
        );
    }
}
