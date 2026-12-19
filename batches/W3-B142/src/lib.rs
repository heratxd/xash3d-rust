//! Port of `xash3d/mainui/udll_int.cpp` (82 lines) — the MainUI DLL entry
//! point.
//!
//! The C++ file contains no menu logic at all: it only holds the globals
//! (`EngFuncs::engfuncs`, `EngFuncs::textfuncs`, `gpGlobals`, `gMenu`), the
//! static 16-entry `UI_FUNCTIONS` table built from the `UI_*` functions
//! defined in other mainui files, and the two exported entry points the
//! engine calls after loading the menu DLL:
//!
//! - `GetMenuAPI` — copies the function table out to the engine, copies the
//!   engine-funcs table in, zeroes the text-funcs table (unless
//!   `XASH_DISABLE_FWGS_EXTENSIONS`), stores `gpGlobals`, returns `TRUE`.
//!   Null `pFunctionTable`/`pEngfuncsFromEngine` -> `FALSE` (note:
//!   `pGlobals` is *not* checked). Null-check + copies are REAL logic here.
//! - `GiveTextAPI` (fwgs-extensions builds only) — copies the text-funcs
//!   table in, returns `TRUE`; null -> `FALSE`.
//!
//! Mapping of the rest:
//! - `EngFuncs::engfuncs`  -> [`ENG_FUNCS`] (and `MenuDllState::engfuncs`)
//! - `EngFuncs::textfuncs` -> [`TEXT_FUNCS`] (and `MenuDllState::textfuncs`)
//! - `gpGlobals`           -> [`GP_GLOBALS`] (and `MenuDllState::globals`)
//! - `gMenu`               -> [`G_MENU`], a [`CMenuStub`] placeholder (the
//!   real `CMenu` lives in `BaseMenu.h`, outside this file — see NEEDS)
//! - `gFunctionTable`      -> [`G_FUNCTION_TABLE`] (and
//!   `MenuDllState::function_table`), populated from a [`MenuCallbacks`]
//!   implementation / explicit `UI_*` pointers via [`UiFunctions::new`] or
//!   [`function_table_from_callbacks`]; the real `UI_*` symbols are defined
//!   in other mainui files and are registered at integration time.
//!
//! Minimal types are marked `dedup` (see SUMMARY.md): exact at the byte
//! level where this file needs it, opaque where the layout belongs to
//! another translation unit (`ui_enginefuncs_t` slot words, `netadr_s`).

use std::ffi::{c_char, c_int};
use std::ptr;

/// C++ `FALSE` (from `extdll_menu.h`).
pub const FALSE: c_int = 0;
/// C++ `TRUE` (`!FALSE`).
pub const TRUE: c_int = 1;
/// Alias of [`FALSE`] matching the `BOOL`/`qboolean` returns of the C API.
pub const C_FALSE: c_int = FALSE;
/// Alias of [`TRUE`].
pub const C_TRUE: c_int = TRUE;

/// `true` unless the `disable-fwgs-extensions` feature mirrors
/// `XASH_DISABLE_FWGS_EXTENSIONS` for this build.
pub const FWGS_EXTENSIONS_ENABLED: bool = cfg!(not(feature = "disable-fwgs-extensions"));

/// Number of function-pointer slots in `ui_enginefuncs_t`
/// (`engine/menu_int.h` lines 47–166): every field is one pointer.
pub const UI_ENGINEFUNCS_SLOTS: usize = 81;

/// Number of entries in `UI_FUNCTIONS` / `gFunctionTable`
/// (`engine/menu_int.h` lines 175–193, `udll_int.cpp` lines 28–46).
pub const UI_FUNCTIONS_COUNT: usize = 16;

/// `ui_globalvars_t` (`engine/menu_int.h` lines 31–45), exact field layout.
/// Dedup: canonical engine type when the menu-int port is deduplicated.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(non_snake_case)]
pub struct UiGlobalVars {
    pub time: f32,
    pub frametime: f32,
    pub scrWidth: c_int,
    pub scrHeight: c_int,
    pub maxClients: c_int,
    pub developer: c_int,
    pub demoplayback: c_int,
    pub demorecording: c_int,
    pub demoname: [c_char; 64],
    pub maptitle: [c_char; 64],
}

impl UiGlobalVars {
    /// All-zero globals (the C++ side never constructs one directly; the
    /// pointer is owned by the engine).
    pub const ZEROED: Self = UiGlobalVars {
        time: 0.0,
        frametime: 0.0,
        scrWidth: 0,
        scrHeight: 0,
        maxClients: 0,
        developer: 0,
        demoplayback: 0,
        demorecording: 0,
        demoname: [0; 64],
        maptitle: [0; 64],
    };
}

impl Default for UiGlobalVars {
    fn default() -> Self {
        UiGlobalVars::ZEROED
    }
}

/// `ui_enginefuncs_t` as raw pointer-sized slots.
/// Dedup: byte-faithful stand-in (81 fn-pointer slots) for the typed
/// engine table; the per-field signatures belong to `menu_int.h` and are
/// only needed by the files that *call* through the table, not by this
/// entry-point file, which copies the table verbatim (`memcpy`).
/// Replace with the canonical typed `ui_enginefuncs_t` at dedup.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UiEngineFuncs {
    pub words: [usize; UI_ENGINEFUNCS_SLOTS],
}

impl Default for UiEngineFuncs {
    fn default() -> Self {
        UiEngineFuncs::ZEROED
    }
}

impl UiEngineFuncs {
    /// `memset(..., 0, sizeof(ui_enginefuncs_t))` equivalent.
    pub const ZEROED: Self = UiEngineFuncs {
        words: [0; UI_ENGINEFUNCS_SLOTS],
    };

    /// Slot `index` (0-based, `menu_int.h` field order). Panics out of range.
    pub fn word(&self, index: usize) -> usize {
        self.words[index]
    }

    /// Write slot `index`. Panics out of range.
    pub fn set_word(&mut self, index: usize, value: usize) {
        self.words[index] = value;
    }
}

/// `pfnEnableTextInput` (`ui_textfuncs_t::pfnEnableTextInput`).
pub type PfnEnableTextInput = Option<unsafe extern "C" fn(c_int)>;
/// `pfnUtfProcessChar`.
pub type PfnUtfProcessChar = Option<unsafe extern "C" fn(c_int) -> c_int>;
/// `pfnUtfMoveLeft`.
pub type PfnUtfMoveLeft = Option<unsafe extern "C" fn(*mut c_char, c_int) -> c_int>;
/// `pfnUtfMoveRight`.
pub type PfnUtfMoveRight =
    Option<unsafe extern "C" fn(*mut c_char, c_int, c_int) -> c_int>;

/// `ui_textfuncs_t` (`engine/menu_int.h` lines 168–173), exact layout.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(non_snake_case)]
pub struct UiTextFuncs {
    pub pfnEnableTextInput: PfnEnableTextInput,
    pub pfnUtfProcessChar: PfnUtfProcessChar,
    pub pfnUtfMoveLeft: PfnUtfMoveLeft,
    pub pfnUtfMoveRight: PfnUtfMoveRight,
}

impl UiTextFuncs {
    /// `memset(..., 0, sizeof(ui_textfuncs_t))` equivalent — this is what
    /// `GetMenuAPI` does to `EngFuncs::textfuncs` on every successful call.
    pub const ZEROED: Self = UiTextFuncs {
        pfnEnableTextInput: None,
        pfnUtfProcessChar: None,
        pfnUtfMoveLeft: None,
        pfnUtfMoveRight: None,
    };

    /// All four slots null.
    pub fn is_zeroed(&self) -> bool {
        *self == UiTextFuncs::ZEROED
    }
}

/// `netadr_s` passed by value to `pfnAddServerToList`.
/// Dedup: opaque zero-sized stand-in — the real layout lives in the
/// engine net headers and this file never inspects an address, it only
/// places the pointer in the table. Replace with canonical `netadr_s`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetAdr;

/// `UI_VidInit` slot type (`pfnVidInit`).
pub type PfnVidInit = Option<unsafe extern "C" fn() -> c_int>;
/// `UI_Init` slot type (`pfnInit`).
pub type PfnInit = Option<unsafe extern "C" fn()>;
/// `UI_Shutdown` slot type (`pfnShutdown`).
pub type PfnShutdown = PfnInit;
/// `UI_UpdateMenu` slot type (`pfnRedraw`).
pub type PfnRedraw = Option<unsafe extern "C" fn(f32)>;
/// `UI_KeyEvent` slot type (`pfnKeyEvent`).
pub type PfnKeyEvent = Option<unsafe extern "C" fn(c_int, c_int)>;
/// `UI_MouseMove` slot type (`pfnMouseMove`).
pub type PfnMouseMove = PfnKeyEvent;
/// `UI_SetActiveMenu` slot type (`pfnSetActiveMenu`).
pub type PfnSetActiveMenu = Option<unsafe extern "C" fn(c_int)>;
/// `UI_AddServerToList` slot type (`pfnAddServerToList`).
pub type PfnAddServerToList = Option<unsafe extern "C" fn(NetAdr, *const c_char)>;
/// `UI_GetCursorPos` slot type (`pfnGetCursorPos`).
pub type PfnGetCursorPos = Option<unsafe extern "C" fn(*mut c_int, *mut c_int)>;
/// `UI_SetCursorPos` slot type (`pfnSetCursorPos`).
pub type PfnSetCursorPos = PfnKeyEvent;
/// `UI_ShowCursor` slot type (`pfnShowCursor`).
pub type PfnShowCursor = PfnSetActiveMenu;
/// `UI_CharEvent` slot type (`pfnCharEvent`).
pub type PfnCharEvent = PfnSetActiveMenu;
/// `UI_MouseInRect` slot type (`pfnMouseInRect`).
pub type PfnMouseInRect = Option<unsafe extern "C" fn() -> c_int>;
/// `UI_IsVisible` slot type (`pfnIsVisible`).
pub type PfnIsVisible = PfnMouseInRect;
/// `UI_CreditsActive` slot type (`pfnCreditsActive`).
pub type PfnCreditsActive = PfnMouseInRect;
/// `UI_FinalCredits` slot type (`pfnFinalCredits`).
pub type PfnFinalCredits = PfnInit;

/// `UI_FUNCTIONS` (`engine/menu_int.h` lines 175–193): the table handed to
/// the engine by `GetMenuAPI`. Field order is the C++ order, which is also
/// the `gFunctionTable` initialiser order in `udll_int.cpp` lines 28–46.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(non_snake_case)]
pub struct UiFunctions {
    pub pfnVidInit: PfnVidInit,
    pub pfnInit: PfnInit,
    pub pfnShutdown: PfnShutdown,
    pub pfnRedraw: PfnRedraw,
    pub pfnKeyEvent: PfnKeyEvent,
    pub pfnMouseMove: PfnMouseMove,
    pub pfnSetActiveMenu: PfnSetActiveMenu,
    pub pfnAddServerToList: PfnAddServerToList,
    pub pfnGetCursorPos: PfnGetCursorPos,
    pub pfnSetCursorPos: PfnSetCursorPos,
    pub pfnShowCursor: PfnShowCursor,
    pub pfnCharEvent: PfnCharEvent,
    pub pfnMouseInRect: PfnMouseInRect,
    pub pfnIsVisible: PfnIsVisible,
    pub pfnCreditsActive: PfnCreditsActive,
    pub pfnFinalCredits: PfnFinalCredits,
}

impl UiFunctions {
    /// Empty (`memset` 0) table.
    pub const ZEROED: Self = UiFunctions {
        pfnVidInit: None,
        pfnInit: None,
        pfnShutdown: None,
        pfnRedraw: None,
        pfnKeyEvent: None,
        pfnMouseMove: None,
        pfnSetActiveMenu: None,
        pfnAddServerToList: None,
        pfnGetCursorPos: None,
        pfnSetCursorPos: None,
        pfnShowCursor: None,
        pfnCharEvent: None,
        pfnMouseInRect: None,
        pfnIsVisible: None,
        pfnCreditsActive: None,
        pfnFinalCredits: None,
    };

    /// Build the table from the 16 `UI_*` entry points in `gFunctionTable`
    /// order (`udll_int.cpp` lines 28–46). The real `UI_*` symbols live in
    /// other mainui files; integration registers them here (or via
    /// [`function_table_from_callbacks`]).
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        pfn_vid_init: PfnVidInit,
        pfn_init: PfnInit,
        pfn_shutdown: PfnShutdown,
        pfn_redraw: PfnRedraw,
        pfn_key_event: PfnKeyEvent,
        pfn_mouse_move: PfnMouseMove,
        pfn_set_active_menu: PfnSetActiveMenu,
        pfn_add_server_to_list: PfnAddServerToList,
        pfn_get_cursor_pos: PfnGetCursorPos,
        pfn_set_cursor_pos: PfnSetCursorPos,
        pfn_show_cursor: PfnShowCursor,
        pfn_char_event: PfnCharEvent,
        pfn_mouse_in_rect: PfnMouseInRect,
        pfn_is_visible: PfnIsVisible,
        pfn_credits_active: PfnCreditsActive,
        pfn_final_credits: PfnFinalCredits,
    ) -> Self {
        UiFunctions {
            pfnVidInit: pfn_vid_init,
            pfnInit: pfn_init,
            pfnShutdown: pfn_shutdown,
            pfnRedraw: pfn_redraw,
            pfnKeyEvent: pfn_key_event,
            pfnMouseMove: pfn_mouse_move,
            pfnSetActiveMenu: pfn_set_active_menu,
            pfnAddServerToList: pfn_add_server_to_list,
            pfnGetCursorPos: pfn_get_cursor_pos,
            pfnSetCursorPos: pfn_set_cursor_pos,
            pfnShowCursor: pfn_show_cursor,
            pfnCharEvent: pfn_char_event,
            pfnMouseInRect: pfn_mouse_in_rect,
            pfnIsVisible: pfn_is_visible,
            pfnCreditsActive: pfn_credits_active,
            pfnFinalCredits: pfn_final_credits,
        }
    }

    /// How many of the 16 slots are set.
    pub fn count_set(&self) -> usize {
        [
            self.pfnVidInit.is_some(),
            self.pfnInit.is_some(),
            self.pfnShutdown.is_some(),
            self.pfnRedraw.is_some(),
            self.pfnKeyEvent.is_some(),
            self.pfnMouseMove.is_some(),
            self.pfnSetActiveMenu.is_some(),
            self.pfnAddServerToList.is_some(),
            self.pfnGetCursorPos.is_some(),
            self.pfnSetCursorPos.is_some(),
            self.pfnShowCursor.is_some(),
            self.pfnCharEvent.is_some(),
            self.pfnMouseInRect.is_some(),
            self.pfnIsVisible.is_some(),
            self.pfnCreditsActive.is_some(),
            self.pfnFinalCredits.is_some(),
        ]
        .into_iter()
        .filter(|set| *set)
        .count()
    }

    /// All 16 slots set — the state of `gFunctionTable` in C++.
    pub fn is_complete(&self) -> bool {
        self.count_set() == UI_FUNCTIONS_COUNT
    }
}

/// Stub for the 16 `UI_*` menu entry points defined outside this file
/// (`BaseMenu.cpp` et al. in mainui). Each getter returns the `extern "C"`
/// pointer placed in the corresponding `UI_FUNCTIONS` slot.
/// Engine FFI behind a local trait: implementors supply the real
/// trampolines at integration; this file only assembles/copies the table.
pub trait MenuCallbacks {
    /// `UI_VidInit`.
    fn pfn_vid_init(&self) -> PfnVidInit;
    /// `UI_Init`.
    fn pfn_init(&self) -> PfnInit;
    /// `UI_Shutdown`.
    fn pfn_shutdown(&self) -> PfnShutdown;
    /// `UI_UpdateMenu`.
    fn pfn_redraw(&self) -> PfnRedraw;
    /// `UI_KeyEvent`.
    fn pfn_key_event(&self) -> PfnKeyEvent;
    /// `UI_MouseMove`.
    fn pfn_mouse_move(&self) -> PfnMouseMove;
    /// `UI_SetActiveMenu`.
    fn pfn_set_active_menu(&self) -> PfnSetActiveMenu;
    /// `UI_AddServerToList`.
    fn pfn_add_server_to_list(&self) -> PfnAddServerToList;
    /// `UI_GetCursorPos`.
    fn pfn_get_cursor_pos(&self) -> PfnGetCursorPos;
    /// `UI_SetCursorPos`.
    fn pfn_set_cursor_pos(&self) -> PfnSetCursorPos;
    /// `UI_ShowCursor`.
    fn pfn_show_cursor(&self) -> PfnShowCursor;
    /// `UI_CharEvent`.
    fn pfn_char_event(&self) -> PfnCharEvent;
    /// `UI_MouseInRect`.
    fn pfn_mouse_in_rect(&self) -> PfnMouseInRect;
    /// `UI_IsVisible`.
    fn pfn_is_visible(&self) -> PfnIsVisible;
    /// `UI_CreditsActive`.
    fn pfn_credits_active(&self) -> PfnCreditsActive;
    /// `UI_FinalCredits`.
    fn pfn_final_credits(&self) -> PfnFinalCredits;
}

/// Assemble `gFunctionTable` from a [`MenuCallbacks`] provider, in the
/// C++ initialiser order.
pub fn function_table_from_callbacks(callbacks: &dyn MenuCallbacks) -> UiFunctions {
    UiFunctions::new(
        callbacks.pfn_vid_init(),
        callbacks.pfn_init(),
        callbacks.pfn_shutdown(),
        callbacks.pfn_redraw(),
        callbacks.pfn_key_event(),
        callbacks.pfn_mouse_move(),
        callbacks.pfn_set_active_menu(),
        callbacks.pfn_add_server_to_list(),
        callbacks.pfn_get_cursor_pos(),
        callbacks.pfn_set_cursor_pos(),
        callbacks.pfn_show_cursor(),
        callbacks.pfn_char_event(),
        callbacks.pfn_mouse_in_rect(),
        callbacks.pfn_is_visible(),
        callbacks.pfn_credits_active(),
        callbacks.pfn_final_credits(),
    )
}

/// Convenience: [`UiFunctions`] itself is a trivial [`MenuCallbacks`]
/// provider (identity getters), so a hand-built table can be re-read
/// through the trait.
impl MenuCallbacks for UiFunctions {
    fn pfn_vid_init(&self) -> PfnVidInit {
        self.pfnVidInit
    }
    fn pfn_init(&self) -> PfnInit {
        self.pfnInit
    }
    fn pfn_shutdown(&self) -> PfnShutdown {
        self.pfnShutdown
    }
    fn pfn_redraw(&self) -> PfnRedraw {
        self.pfnRedraw
    }
    fn pfn_key_event(&self) -> PfnKeyEvent {
        self.pfnKeyEvent
    }
    fn pfn_mouse_move(&self) -> PfnMouseMove {
        self.pfnMouseMove
    }
    fn pfn_set_active_menu(&self) -> PfnSetActiveMenu {
        self.pfnSetActiveMenu
    }
    fn pfn_add_server_to_list(&self) -> PfnAddServerToList {
        self.pfnAddServerToList
    }
    fn pfn_get_cursor_pos(&self) -> PfnGetCursorPos {
        self.pfnGetCursorPos
    }
    fn pfn_set_cursor_pos(&self) -> PfnSetCursorPos {
        self.pfnSetCursorPos
    }
    fn pfn_show_cursor(&self) -> PfnShowCursor {
        self.pfnShowCursor
    }
    fn pfn_char_event(&self) -> PfnCharEvent {
        self.pfnCharEvent
    }
    fn pfn_mouse_in_rect(&self) -> PfnMouseInRect {
        self.pfnMouseInRect
    }
    fn pfn_is_visible(&self) -> PfnIsVisible {
        self.pfnIsVisible
    }
    fn pfn_credits_active(&self) -> PfnCreditsActive {
        self.pfnCreditsActive
    }
    fn pfn_final_credits(&self) -> PfnFinalCredits {
        self.pfnFinalCredits
    }
}

/// Placeholder for C++ `CMenu gMenu` (`BaseMenu.h`).
/// Dedup: this file only *defines* the global instance; none of its
/// behaviour is used here. Replace with the canonical `CMenu` port.
#[derive(Debug, Default)]
pub struct CMenuStub;

/// Shared core of `GetMenuAPI` (safe form): the null-check, both copies
/// and the conditional text-funcs zeroing, exactly as in
/// `udll_int.cpp` lines 53–66. `globals` is stored unchecked (the C++
/// code accepts a null `pGlobals`).
fn get_menu_api_impl(
    engfuncs_dst: &mut UiEngineFuncs,
    textfuncs_dst: &mut UiTextFuncs,
    globals_dst: &mut *mut UiGlobalVars,
    function_table: &UiFunctions,
    out_table: Option<&mut UiFunctions>,
    engfuncs_from_engine: Option<&UiEngineFuncs>,
    globals: *mut UiGlobalVars,
) -> c_int {
    let (Some(out_table), Some(engfuncs_from_engine)) = (out_table, engfuncs_from_engine) else {
        return FALSE;
    };
    *out_table = *function_table;
    *engfuncs_dst = *engfuncs_from_engine;
    #[cfg(not(feature = "disable-fwgs-extensions"))]
    {
        *textfuncs_dst = UiTextFuncs::ZEROED;
    }
    #[cfg(feature = "disable-fwgs-extensions")]
    {
        let _ = textfuncs_dst;
    }
    *globals_dst = globals;
    TRUE
}

/// Shared core of `GiveTextAPI` (safe form), `udll_int.cpp` lines 72–80.
fn give_text_api_impl(
    textfuncs_dst: &mut UiTextFuncs,
    textfuncs_from_engine: Option<&UiTextFuncs>,
) -> c_int {
    let Some(textfuncs_from_engine) = textfuncs_from_engine else {
        return FALSE;
    };
    *textfuncs_dst = *textfuncs_from_engine;
    TRUE
}

/// Instance form of the C++ file-scope state: `EngFuncs::engfuncs`,
/// `EngFuncs::textfuncs`, `gpGlobals` and the registered
/// `gFunctionTable`, with the real `GetMenuAPI`/`GiveTextAPI` logic as
/// methods (testable without touching the `extern "C"` globals).
#[derive(Debug)]
pub struct MenuDllState {
    /// `EngFuncs::engfuncs`.
    pub engfuncs: UiEngineFuncs,
    /// `EngFuncs::textfuncs`.
    pub textfuncs: UiTextFuncs,
    /// `gpGlobals` (raw pointer, owned by the engine; may be null).
    pub globals: *mut UiGlobalVars,
    /// `gFunctionTable` as registered by the integrator.
    pub function_table: UiFunctions,
}

impl Default for MenuDllState {
    fn default() -> Self {
        MenuDllState {
            engfuncs: UiEngineFuncs::ZEROED,
            textfuncs: UiTextFuncs::ZEROED,
            globals: ptr::null_mut(),
            function_table: UiFunctions::ZEROED,
        }
    }
}

impl MenuDllState {
    /// Zeroed state, no globals yet (C++ static-init equivalent).
    pub fn new() -> Self {
        MenuDllState::default()
    }

    /// Register the `UI_*` table (the Rust stand-in for the C++
    /// compile-time `gFunctionTable` initialiser).
    pub fn register_function_table(&mut self, table: UiFunctions) {
        self.function_table = table;
    }

    /// Register the `UI_*` table from a [`MenuCallbacks`] provider.
    pub fn register_callbacks(&mut self, callbacks: &dyn MenuCallbacks) {
        self.function_table = function_table_from_callbacks(callbacks);
    }

    /// `GetMenuAPI` logic: `FALSE` (state untouched) when `out_table` or
    /// `engfuncs_from_engine` is `None`; otherwise copies the registered
    /// table out, copies the engine table in, zeroes text-funcs
    /// (fwgs-extensions builds), stores `globals` unchecked, `TRUE`.
    pub fn get_menu_api(
        &mut self,
        out_table: Option<&mut UiFunctions>,
        engfuncs_from_engine: Option<&UiEngineFuncs>,
        globals: *mut UiGlobalVars,
    ) -> c_int {
        get_menu_api_impl(
            &mut self.engfuncs,
            &mut self.textfuncs,
            &mut self.globals,
            &self.function_table,
            out_table,
            engfuncs_from_engine,
            globals,
        )
    }

    /// `GiveTextAPI` logic: `FALSE` (state untouched) on `None`,
    /// otherwise copies the text-funcs table in and returns `TRUE`.
    pub fn give_text_api(&mut self, textfuncs_from_engine: Option<&UiTextFuncs>) -> c_int {
        give_text_api_impl(&mut self.textfuncs, textfuncs_from_engine)
    }

    /// `gpGlobals` as stored (null until a successful `get_menu_api`).
    pub fn globals_ptr(&self) -> *mut UiGlobalVars {
        self.globals
    }
}

/// `EngFuncs::engfuncs` — engine-funcs table copied in by `GetMenuAPI`.
pub static mut ENG_FUNCS: UiEngineFuncs = UiEngineFuncs::ZEROED;
/// `EngFuncs::textfuncs` — text-funcs table (zeroed by `GetMenuAPI`,
/// copied in by `GiveTextAPI`).
pub static mut TEXT_FUNCS: UiTextFuncs = UiTextFuncs::ZEROED;
/// `gpGlobals` — engine-owned globals pointer stored by `GetMenuAPI`.
pub static mut GP_GLOBALS: *mut UiGlobalVars = ptr::null_mut();
/// `gMenu` — see [`CMenuStub`] (dedup with the real `CMenu` port).
pub static mut G_MENU: CMenuStub = CMenuStub;
/// `gFunctionTable` — set by the integrator via
/// [`set_g_function_table`] before the engine calls `GetMenuAPI`;
/// zeroed (all-null) until then.
pub static mut G_FUNCTION_TABLE: UiFunctions = UiFunctions::ZEROED;

/// Register the `UI_*` table the extern `GetMenuAPI` will hand out.
/// Equivalent of the C++ static initialiser of `gFunctionTable`; the
/// real `UI_*` symbols are linked in from the other mainui ports.
/// # Safety
/// Must not be called concurrently with the extern entry points.
pub unsafe fn set_g_function_table(table: UiFunctions) {
    G_FUNCTION_TABLE = table;
}

/// `MENUAPI` typedef (`engine/menu_int.h` line 195).
/// Dedup: signature over the local minimal table types above.
#[allow(non_camel_case_types)]
pub type MENUAPI = Option<
    unsafe extern "C" fn(*mut UiFunctions, *const UiEngineFuncs, *mut UiGlobalVars) -> c_int,
>;
/// `UITEXTAPI` typedef (`engine/menu_int.h` line 197).
#[allow(non_camel_case_types)]
pub type UITEXTAPI = Option<unsafe extern "C" fn(*const UiTextFuncs) -> c_int>;

/// `GetMenuAPI` (`udll_int.cpp` lines 51–67), exported under its C++ name.
/// Copies [`G_FUNCTION_TABLE`] into `p_function_table` and
/// `*p_engfuncs_from_engine` into [`ENG_FUNCS`], zeroes [`TEXT_FUNCS`]
/// (unless the `disable-fwgs-extensions` feature is on), stores
/// `p_globals` into [`GP_GLOBALS`] unchecked, returns [`TRUE`]; either
/// pointer null -> [`FALSE`] with no state change.
/// # Safety
/// Pointers must be null or valid for the duration of the call, as with
/// any C `memcpy` boundary; the tables are the engine's own buffers.
#[no_mangle]
pub extern "C" fn GetMenuAPI(
    p_function_table: *mut UiFunctions,
    p_engfuncs_from_engine: *const UiEngineFuncs,
    p_globals: *mut UiGlobalVars,
) -> c_int {
    // SAFETY: static access is serialised by the engine's single-threaded
    // DLL-load protocol, exactly as the C++ globals were.
    unsafe {
        let out_table = if p_function_table.is_null() {
            None
        } else {
            Some(&mut *p_function_table)
        };
        let engfuncs = if p_engfuncs_from_engine.is_null() {
            None
        } else {
            Some(&*p_engfuncs_from_engine)
        };
        get_menu_api_impl(
            &mut ENG_FUNCS,
            &mut TEXT_FUNCS,
            &mut GP_GLOBALS,
            &G_FUNCTION_TABLE,
            out_table,
            engfuncs,
            p_globals,
        )
    }
}

/// `GiveTextAPI` (`udll_int.cpp` lines 70–81), exported under its C++
/// name; only in fwgs-extensions builds (the C++ `#ifndef` gate).
/// Copies `*p_textfuncs_from_engine` into [`TEXT_FUNCS`], returns
/// [`TRUE`]; null -> [`FALSE`].
/// # Safety
/// Pointer must be null or valid for the duration of the call.
#[cfg(not(feature = "disable-fwgs-extensions"))]
#[no_mangle]
pub extern "C" fn GiveTextAPI(p_textfuncs_from_engine: *const UiTextFuncs) -> c_int {
    // SAFETY: see `GetMenuAPI`.
    unsafe {
        let textfuncs = if p_textfuncs_from_engine.is_null() {
            None
        } else {
            Some(&*p_textfuncs_from_engine)
        };
        give_text_api_impl(&mut TEXT_FUNCS, textfuncs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    unsafe extern "C" fn dummy_vid_init() -> c_int {
        1
    }
    unsafe extern "C" fn dummy_init() {}
    unsafe extern "C" fn dummy_redraw(_time: f32) {}
    unsafe extern "C" fn dummy_key_event(_key: c_int, _down: c_int) {}
    unsafe extern "C" fn dummy_add_server(_adr: NetAdr, _info: *const c_char) {}
    unsafe extern "C" fn dummy_mouse_in_rect() -> c_int {
        42
    }
    unsafe extern "C" fn dummy_one_arg(_value: c_int) {}
    unsafe extern "C" fn dummy_get_cursor_pos(_x: *mut c_int, _y: *mut c_int) {}
    unsafe extern "C" fn dummy_utf_process(_ch: c_int) -> c_int {
        0
    }
    unsafe extern "C" fn dummy_utf_left(_str: *mut c_char, _pos: c_int) -> c_int {
        0
    }
    unsafe extern "C" fn dummy_utf_right(
        _str: *mut c_char,
        _pos: c_int,
        _length: c_int,
    ) -> c_int {
        0
    }

    fn dummy_table() -> UiFunctions {
        UiFunctions::new(
            Some(dummy_vid_init),
            Some(dummy_init),
            Some(dummy_init),
            Some(dummy_redraw),
            Some(dummy_key_event),
            Some(dummy_key_event),
            Some(dummy_one_arg),
            Some(dummy_add_server),
            Some(dummy_get_cursor_pos),
            Some(dummy_key_event),
            Some(dummy_one_arg),
            Some(dummy_one_arg),
            Some(dummy_mouse_in_rect),
            Some(dummy_vid_init),
            Some(dummy_vid_init),
            Some(dummy_init),
        )
    }

    fn dummy_textfuncs() -> UiTextFuncs {
        UiTextFuncs {
            pfnEnableTextInput: Some(dummy_one_arg),
            pfnUtfProcessChar: Some(dummy_utf_process),
            pfnUtfMoveLeft: Some(dummy_utf_left),
            pfnUtfMoveRight: Some(dummy_utf_right),
        }
    }

    struct FakeCallbacks;
    impl MenuCallbacks for FakeCallbacks {
        fn pfn_vid_init(&self) -> PfnVidInit {
            Some(dummy_vid_init)
        }
        fn pfn_init(&self) -> PfnInit {
            Some(dummy_init)
        }
        fn pfn_shutdown(&self) -> PfnShutdown {
            Some(dummy_init)
        }
        fn pfn_redraw(&self) -> PfnRedraw {
            Some(dummy_redraw)
        }
        fn pfn_key_event(&self) -> PfnKeyEvent {
            Some(dummy_key_event)
        }
        fn pfn_mouse_move(&self) -> PfnMouseMove {
            Some(dummy_key_event)
        }
        fn pfn_set_active_menu(&self) -> PfnSetActiveMenu {
            Some(dummy_one_arg)
        }
        fn pfn_add_server_to_list(&self) -> PfnAddServerToList {
            Some(dummy_add_server)
        }
        fn pfn_get_cursor_pos(&self) -> PfnGetCursorPos {
            Some(dummy_get_cursor_pos)
        }
        fn pfn_set_cursor_pos(&self) -> PfnSetCursorPos {
            Some(dummy_key_event)
        }
        fn pfn_show_cursor(&self) -> PfnShowCursor {
            Some(dummy_one_arg)
        }
        fn pfn_char_event(&self) -> PfnCharEvent {
            Some(dummy_one_arg)
        }
        fn pfn_mouse_in_rect(&self) -> PfnMouseInRect {
            Some(dummy_mouse_in_rect)
        }
        fn pfn_is_visible(&self) -> PfnIsVisible {
            Some(dummy_vid_init)
        }
        fn pfn_credits_active(&self) -> PfnCreditsActive {
            Some(dummy_vid_init)
        }
        fn pfn_final_credits(&self) -> PfnFinalCredits {
            Some(dummy_init)
        }
    }

    #[test]
    fn constants_match_cpp() {
        assert_eq!((FALSE, TRUE), (0, 1));
        assert_eq!((C_FALSE, C_TRUE), (FALSE, TRUE));
        assert_eq!(
            FWGS_EXTENSIONS_ENABLED,
            cfg!(not(feature = "disable-fwgs-extensions"))
        );
        assert_eq!(UI_FUNCTIONS_COUNT, 16);
        assert_eq!(UI_ENGINEFUNCS_SLOTS, 81);
    }

    #[test]
    fn minimal_tables_layout() {
        assert_eq!(
            std::mem::size_of::<UiEngineFuncs>(),
            UI_ENGINEFUNCS_SLOTS * std::mem::size_of::<usize>()
        );
        assert_eq!(std::mem::size_of::<UiFunctions>(), 16 * std::mem::size_of::<usize>());
        assert!(UiTextFuncs::ZEROED.is_zeroed());
        assert!(!dummy_textfuncs().is_zeroed());
        let g = UiGlobalVars::ZEROED;
        assert_eq!(g.demoname.len(), 64);
        assert_eq!(g.maptitle.len(), 64);
        assert_eq!(g.scrWidth, 0);
    }

    #[test]
    fn dummy_table_complete_and_ordered() {
        let t = dummy_table();
        assert!(t.is_complete());
        assert_eq!(t.count_set(), UI_FUNCTIONS_COUNT);
        assert_eq!(
            t.pfnVidInit,
            Some(dummy_vid_init as unsafe extern "C" fn() -> c_int)
        );
        assert_eq!(
            t.pfnMouseInRect,
            Some(dummy_mouse_in_rect as unsafe extern "C" fn() -> c_int)
        );
        assert_eq!(
            t.pfnAddServerToList,
            Some(dummy_add_server as unsafe extern "C" fn(NetAdr, *const c_char))
        );
        // SAFETY: dummy pointers are callable extern "C" fns.
        unsafe {
            assert_eq!(t.pfnMouseInRect.expect("set")(), 42);
            assert_eq!(t.pfnVidInit.expect("set")(), 1);
        }
        let mut partial = UiFunctions::ZEROED;
        assert!(!partial.is_complete());
        partial.pfnInit = Some(dummy_init);
        assert_eq!(partial.count_set(), 1);
    }

    #[test]
    fn function_table_from_callbacks_matches_new() {
        assert_eq!(function_table_from_callbacks(&FakeCallbacks), dummy_table());
        assert_eq!(
            function_table_from_callbacks(&dummy_table()),
            dummy_table(),
            "UiFunctions is its own identity provider"
        );
    }

    #[test]
    fn get_menu_api_null_args_rejected_state_untouched() {
        let mut state = MenuDllState::new();
        state.register_function_table(dummy_table());
        state.engfuncs.set_word(0, 0xDEAD);
        state.textfuncs = dummy_textfuncs();
        let mut globals = UiGlobalVars::ZEROED;
        state.globals = &mut globals;
        let eng = UiEngineFuncs::ZEROED;
        let mut out = UiFunctions::ZEROED;

        assert_eq!(state.get_menu_api(None, Some(&eng), ptr::null_mut()), FALSE);
        assert_eq!(
            state.get_menu_api(Some(&mut out), None, ptr::null_mut()),
            FALSE
        );
        assert_eq!(state.get_menu_api(None, None, ptr::null_mut()), FALSE);

        assert_eq!(state.engfuncs.word(0), 0xDEAD);
        assert_eq!(state.textfuncs, dummy_textfuncs());
        assert_eq!(state.globals_ptr(), &mut globals as *mut UiGlobalVars);
        assert_eq!(out, UiFunctions::ZEROED);
    }

    #[test]
    fn get_menu_api_success_copies_and_zeroes_textfuncs() {
        let mut state = MenuDllState::new();
        state.register_callbacks(&FakeCallbacks);
        state.textfuncs = dummy_textfuncs();
        let mut eng = UiEngineFuncs::ZEROED;
        eng.set_word(0, 0x1111);
        eng.set_word(80, 0x2222);
        let mut globals = UiGlobalVars {
            scrWidth: 800,
            ..UiGlobalVars::ZEROED
        };
        let mut out = UiFunctions::ZEROED;

        let rc = state.get_menu_api(
            Some(&mut out),
            Some(&eng),
            &mut globals as *mut UiGlobalVars,
        );
        assert_eq!(rc, TRUE);
        assert_eq!(out, dummy_table());
        assert_eq!(state.engfuncs, eng);
        assert_eq!(state.globals_ptr(), &mut globals as *mut UiGlobalVars);
        if FWGS_EXTENSIONS_ENABLED {
            assert!(state.textfuncs.is_zeroed(), "memset on success");
        } else {
            assert_eq!(state.textfuncs, dummy_textfuncs());
        }
    }

    #[test]
    fn get_menu_api_null_globals_accepted_quirk() {
        // C++ checks only pFunctionTable/pEngfuncs; pGlobals may be null.
        let mut state = MenuDllState::new();
        let mut sentinel = UiGlobalVars::ZEROED;
        state.globals = &mut sentinel as *mut UiGlobalVars;
        let eng = UiEngineFuncs::ZEROED;
        let mut out = UiFunctions::ZEROED;
        assert_eq!(
            state.get_menu_api(Some(&mut out), Some(&eng), ptr::null_mut()),
            TRUE
        );
        assert!(state.globals_ptr().is_null());
    }

    #[test]
    fn give_text_api_copy_and_null() {
        let mut state = MenuDllState::new();
        assert_eq!(state.give_text_api(None), FALSE);
        assert!(state.textfuncs.is_zeroed());
        let text = dummy_textfuncs();
        assert_eq!(state.give_text_api(Some(&text)), TRUE);
        assert_eq!(state.textfuncs, text);
        // A later null call must not clobber the stored table.
        assert_eq!(state.give_text_api(None), FALSE);
        assert_eq!(state.textfuncs, text);
    }

    #[test]
    fn extern_entry_points_null_and_success() {
        // Only test touching the extern "C" globals; runs sequentially
        // inside this one test.
        let mut globals = UiGlobalVars::ZEROED;
        let mut eng = UiEngineFuncs::ZEROED;
        eng.set_word(3, 0xBEEF);
        let mut out = UiFunctions::ZEROED;
        unsafe {
            set_g_function_table(dummy_table());
            ENG_FUNCS = UiEngineFuncs::ZEROED;
            TEXT_FUNCS = dummy_textfuncs();
            GP_GLOBALS = ptr::null_mut();

            assert_eq!(GetMenuAPI(ptr::null_mut(), &eng, ptr::null_mut()), FALSE);
            assert_eq!(
                GetMenuAPI(&mut out, ptr::null(), ptr::null_mut()),
                FALSE
            );
            assert_eq!(ENG_FUNCS, UiEngineFuncs::ZEROED, "unchanged on FALSE");

            let rc = GetMenuAPI(
                &mut out,
                &eng as *const UiEngineFuncs,
                &mut globals as *mut UiGlobalVars,
            );
            assert_eq!(rc, TRUE);
            assert_eq!(out, dummy_table());
            assert_eq!(ENG_FUNCS, eng);
            assert_eq!(GP_GLOBALS, &mut globals as *mut UiGlobalVars);
            if FWGS_EXTENSIONS_ENABLED {
                assert!(TEXT_FUNCS.is_zeroed());
            }

            #[cfg(not(feature = "disable-fwgs-extensions"))]
            {
                let text = dummy_textfuncs();
                assert_eq!(GiveTextAPI(ptr::null()), FALSE);
                assert_eq!(GiveTextAPI(&text as *const UiTextFuncs), TRUE);
                assert_eq!(TEXT_FUNCS, text);
            }

            // Restore neutral globals for any other test binary order.
            ENG_FUNCS = UiEngineFuncs::ZEROED;
            TEXT_FUNCS = UiTextFuncs::ZEROED;
            GP_GLOBALS = ptr::null_mut();
            G_FUNCTION_TABLE = UiFunctions::ZEROED;
        }
    }
}
