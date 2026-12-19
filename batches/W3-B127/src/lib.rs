//! Port of Xash3D MainUI `BaseMenu.cpp` / `BaseMenu.h` (framework only).
//!
//! C++ virtuals / engine callbacks are behind local traits:
//! - [`WindowStack`] — `CWindowStack` (WindowSystem.h, **dedup**);
//! - [`FontBackend`] — `CFontManager` subset (`g_FontMgr`, **dedup**);
//! - [`UiBackend`] — `EngFuncs` + `gpGlobals` + misc UI globals used here.
//! Pure layout / logic (scaling, cursor, rects, string wrapping, colour
//! and background-map list parsing, event routing) is implemented for real.
//! Render / engine calls go exclusively through the traits.
//!
//! Deviations forced by Rust ownership (documented, see SUMMARY.md):
//! - the C++ globals `uiStatic`, `gMenu`, `g_bCursorDown`, `cursorDY`,
//!   colour globals and function-statics become fields of [`UiStatic`];
//! - the `CMenuEntry` linked list (`s_pEntries`) becomes [`MenuRegistry`]
//!   (still head-insertion, i.e. last registered runs first);
//! - `bgmaps[32][80]` becomes `Vec<String>` capped at [`UI_MAX_BGMAPS`]
//!   entries of 79 chars.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Instant;

// ============================ constants (BaseMenu.h) ============================

pub const UI_MAX_MENUDEPTH: usize = 64;
pub const UI_MAX_MENUITEMS: usize = 64;
pub const UI_PULSE_DIVISOR: f32 = 75.0;
pub const UI_MAXGAMES: usize = 1024;
pub const UI_MAX_BGMAPS: usize = 32;
pub const MAX_HINT_TEXT: usize = 512;
pub const UI_BUTTONS_WIDTH: i32 = 240;
pub const UI_BUTTONS_HEIGHT: i32 = 40;

/// Dialogs are 640px wide: `DLG_X = ((uiStatic.width - 640) / 2 - 192)`.
pub fn dlg_x(st: &UiStatic) -> i32 {
    (st.width - 640) / 2 - 192
}

// button / arrow pictures (BaseMenu.h)
pub const UI_DESCEND: &str = "gfx/shell/down";
pub const UI_ASCEND: &str = "gfx/shell/up";
pub const UI_LEFTARROW: &str = "gfx/shell/larrowdefault";
pub const UI_LEFTARROWFOCUS: &str = "gfx/shell/larrowflyover";
pub const UI_LEFTARROWPRESSED: &str = "gfx/shell/larrowpressed";
pub const UI_RIGHTARROW: &str = "gfx/shell/rarrowdefault";
pub const UI_RIGHTARROWFOCUS: &str = "gfx/shell/rarrowflyover";
pub const UI_RIGHTARROWPRESSED: &str = "gfx/shell/rarrowpressed";
pub const UI_UPARROW: &str = "gfx/shell/uparrowd";
pub const UI_UPARROWFOCUS: &str = "gfx/shell/uparrowf";
pub const UI_UPARROWPRESSED: &str = "gfx/shell/uparrowp";
pub const UI_DOWNARROW: &str = "gfx/shell/dnarrowd";
pub const UI_DOWNARROWFOCUS: &str = "gfx/shell/dnarrowf";
pub const UI_DOWNARROWPRESSED: &str = "gfx/shell/dnarrowp";

// sounds (non-CS16CLIENT build, BaseMenu.cpp)
pub const UI_SOUND_IN: &str = "media/launch_upmenu1.wav";
pub const UI_SOUND_OUT: &str = "media/launch_dnmenu1.wav";
pub const UI_SOUND_LAUNCH: &str = "media/launch_select2.wav";
pub const UI_SOUND_ROLLOVER: &str = "";
pub const UI_SOUND_GLOW: &str = "media/launch_glow1.wav";
pub const UI_SOUND_BUZZ: &str = "media/launch_deny2.wav";
pub const UI_SOUND_KEY: &str = "media/launch_select1.wav";
pub const UI_SOUND_REMOVE_KEY: &str = "media/launch_deny1.wav";
pub const UI_SOUND_MOVE: &str = ""; // Xash3D does not use move sound
pub const UI_SOUND_NULL: &str = "";

// default colours (ARGB-style packed, BaseMenu.cpp)
pub const UI_COLOR_HELP: u32 = 0xFF7F7F7F;
pub const UI_PROMPT_BG_COLOR: u32 = 0xFF383838;
pub const UI_PROMPT_TEXT_COLOR: u32 = 0xFFF0B418;
pub const UI_PROMPT_FOCUS_COLOR: u32 = 0xFFFFFF00;
pub const UI_INPUT_TEXT_COLOR: u32 = 0xFFF0B418;
pub const UI_INPUT_BG_COLOR: u32 = 0x80383838;
pub const UI_INPUT_FG_COLOR: u32 = 0xFF555555;
pub const UI_COLOR_WHITE: u32 = 0xFFFFFFFF;
pub const UI_COLOR_DK_GREY: u32 = 0x80404040;
pub const UI_COLOR_BLACK: u32 = 0x80000000;
pub const UI_COLOR_CONSOLE: u32 = 0xFFF0B418;

/// Colour presets for `^N` colour strings (BaseMenu.cpp `g_iColorTable`).
pub const COLOR_TABLE: [u32; 8] = [
    0xFF000000, // black
    0xFFFF0000, // red
    0xFF00FF00, // green
    0xFFFFFF00, // yellow
    0xFF0000FF, // blue
    0xFF00FFFF, // cyan
    0xFFF0B418, // dialog/button letters
    0xFFFFFFFF, // white
];

// engine key constants used here (keydefs.h / Primitive.h, dedup)
pub const K_MOUSE1: i32 = 241;
pub const KEY_CONSOLE: i32 = 0;
pub const KEY_GAME: i32 = 1;
pub const KEY_MENU: i32 = 2;

// update page pseudo-URLs (engine/menu_int.h, dedup)
pub const PLATFORM_UPDATE_PAGE: &str = "PlatformUpdatePage";
pub const GENERIC_UPDATE_PAGE: &str = "GenericUpdatePage";
/// Used instead when built with `XASH_DISABLE_FWGS_EXTENSIONS`.
pub const FALLBACK_UPDATE_PAGE: &str = "https://github.com/FWGS/xash3d/releases/latest";

// alignment flags (Primitive.h QM_*, dedup)
pub const QM_TOP: u32 = 1 << 0;
pub const QM_BOTTOM: u32 = 1 << 1;
pub const QM_LEFT: u32 = 1 << 2;
pub const QM_RIGHT: u32 = 1 << 3;
pub const QM_CENTER: u32 = 0;
pub const QM_TOPLEFT: u32 = QM_TOP | QM_LEFT;
pub const QM_TOPRIGHT: u32 = QM_TOP | QM_RIGHT;
pub const QM_BOTTOMLEFT: u32 = QM_BOTTOM | QM_LEFT;
pub const QM_BOTTOMRIGHT: u32 = QM_BOTTOM | QM_RIGHT;
pub const QM_ALL_EDGES: u32 = QM_TOP | QM_BOTTOM | QM_LEFT | QM_RIGHT;

// item flags subset actually read by BaseMenu (Primitive.h QMF_*, dedup)
pub const QMF_GRAYED: u32 = 1 << 1;
pub const QMF_HASMOUSEFOCUS: u32 = 1 << 6;

/// Render modes (Primitive.h `ERenderMode`, dedup).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ERenderMode {
    DrawNormal = 0,
    DrawHoles = 1,
    DrawTrans = 2,
    DrawAdditive = 3,
}
pub use ERenderMode::*;

/// Text flags (BaseMenu.h `ETextFlags`).
pub mod text_flags {
    pub const FORCECOL: u32 = 1 << 0;
    pub const SHADOW: u32 = 1 << 1;
    pub const NOSIZELIMIT: u32 = 1 << 2;
    pub const ADDITIVE: u32 = 1 << 3;
}

// btns_main.bmp button ids (BtnsBMPTable.h `EDefaultBtns`, dedup)
pub const PC_NEW_GAME: i32 = 0;
pub const PC_RESUME_GAME: i32 = 1;
pub const PC_HAZARD_COURSE: i32 = 2;
pub const PC_CONFIG: i32 = 3;
pub const PC_LOAD_GAME: i32 = 4;
pub const PC_SAVE_LOAD_GAME: i32 = 5;
pub const PC_VIEW_README: i32 = 6;
pub const PC_QUIT: i32 = 7;
pub const PC_MULTIPLAYER: i32 = 8;
pub const PC_EASY: i32 = 9;
pub const PC_MEDIUM: i32 = 10;
pub const PC_DIFFICULT: i32 = 11;
pub const PC_SAVE_GAME: i32 = 12;
pub const PC_LOAD_GAME2: i32 = 13;
pub const PC_CANCEL: i32 = 14;
pub const PC_GAME_OPTIONS: i32 = 15;
pub const PC_VIDEO: i32 = 16;
pub const PC_AUDIO: i32 = 17;
pub const PC_CONTROLS: i32 = 18;
pub const PC_DONE: i32 = 19;
pub const PC_QUICKSTART: i32 = 20;
pub const PC_USE_DEFAULTS: i32 = 21;
pub const PC_OK: i32 = 22;
pub const PC_VID_OPT: i32 = 23;
pub const PC_VID_MODES: i32 = 24;
pub const PC_ADV_CONTROLS: i32 = 25;
pub const PC_ORDER_HL: i32 = 26;
pub const PC_DELETE: i32 = 27;
pub const PC_INET_GAME: i32 = 28;
pub const PC_CHAT_ROOMS: i32 = 29;
pub const PC_LAN_GAME: i32 = 30;
pub const PC_CUSTOMIZE: i32 = 31;
pub const PC_SKIP: i32 = 32;
pub const PC_EXIT: i32 = 33;
pub const PC_CONNECT: i32 = 34;
pub const PC_REFRESH: i32 = 35;
pub const PC_FILTER: i32 = 36;
pub const PC_FILTER2: i32 = 37;
pub const PC_CREATE: i32 = 38;
pub const PC_CREATE_GAME: i32 = 39;
pub const PC_CHAT_ROOMS2: i32 = 40;
pub const PC_LIST_ROOMS: i32 = 41;
pub const PC_SEARCH: i32 = 42;
pub const PC_SERVERS: i32 = 43;
pub const PC_JOIN: i32 = 44;
pub const PC_FIND: i32 = 45;
pub const PC_CREATE_ROOM: i32 = 46;
pub const PC_JOIN_GAME: i32 = 47;
pub const PC_SEARCH_GAMES: i32 = 48;
pub const PC_FIND_GAME: i32 = 49;
pub const PC_START_GAME: i32 = 50;
pub const PC_VIEW_GAME_INFO: i32 = 51;
pub const PC_UPDATE: i32 = 52;
pub const PC_ADD_SERVER: i32 = 53;
pub const PC_DISCONNECT: i32 = 54;
pub const PC_CONSOLE: i32 = 55;
pub const PC_CONTENT_CONTROL: i32 = 56;
pub const PC_UPDATE2: i32 = 57;
pub const PC_VISIT_WON: i32 = 58;
pub const PC_PREVIEWS: i32 = 59;
pub const PC_ADV_OPT: i32 = 60;
pub const PC_3DINFO_SITE: i32 = 61;
pub const PC_CUSTOM_GAME: i32 = 62;
pub const PC_ACTIVATE: i32 = 63;
pub const PC_INSTALL: i32 = 64;
pub const PC_VISIT_WEB_SITE: i32 = 65;
pub const PC_REFRESH_LIST: i32 = 66;
pub const PC_DEACTIVATE: i32 = 67;
pub const PC_ADV_OPT2: i32 = 68;
pub const PC_SPECTATE_GAME: i32 = 69;
pub const PC_SPECTATE_GAMES: i32 = 70;
pub const PC_BUTTONCOUNT: usize = 71;

// ============================ dedup minimal types ============================

/// Font handle (FontManager.h: `typedef int HFont`). **dedup**
pub type HFont = i32;
/// Picture handle (engine `HIMAGE`). **dedup**; `0` means invalid.
pub type HImage = i32;

// DEDUP wave2-retry: канон `xtypes::{Point, Size, Rect}` (Primitive.h).
pub use xtypes::{Point, Rect, Size};

/// `Rect::IsInside(b)` (`Primitive.h`): `outer` полностью содержит `inner`
/// (включительно по краям). Локальный хелпер вместо бывшего inherent
/// `Rect::is_inside(&Rect)`: у канона `Rect::is_inside` принимает `Point`.
pub fn rect_contains(outer: &Rect, inner: &Rect) -> bool {
    let (l1, r1) = (outer.pt, Point::new(outer.pt.x + outer.sz.w, outer.pt.y + outer.sz.h));
    let (l2, r2) = (inner.pt, Point::new(inner.pt.x + inner.sz.w, inner.pt.y + inner.sz.h));
    l2.x >= l1.x && r2.x <= r1.x && l2.y >= l1.y && r2.y <= r1.y
}

// ---- colour packing helpers (Utils.h, dedup) ----

pub const fn pack_rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    (a << 24) | (r << 16) | (g << 8) | b
}
pub const fn pack_rgb(r: u32, g: u32, b: u32) -> u32 {
    pack_rgba(r, g, b, 0xFF)
}
pub fn unpack_rgba(c: u32) -> (i32, i32, i32, i32) {
    let (r, g, b) = unpack_rgb(c);
    (r, g, b, ((c & 0xFF00_0000) >> 24) as i32)
}
pub fn unpack_rgb(c: u32) -> (i32, i32, i32) {
    (
        ((c & 0x00FF_0000) >> 16) as i32,
        ((c & 0x0000_FF00) >> 8) as i32,
        (c & 0xFF) as i32,
    )
}
/// C++: `(ulRGB) | (ulAlpha << 24)` — note OR, not replace.
pub const fn pack_alpha(rgb: u32, alpha: u32) -> u32 {
    rgb | (alpha << 24)
}
pub const fn unpack_alpha(c: u32) -> u32 {
    (c & 0xFF00_0000) >> 24
}
pub const fn color_index(c: u8) -> usize {
    ((c.wrapping_sub(b'0')) & 7) as usize
}
/// `^<digit>` colour-string escape at `bytes[i]` (Utils.h `IsColorString`).
pub fn is_color_string_at(bytes: &[u8], i: usize) -> bool {
    i + 1 < bytes.len() && bytes[i] == b'^' && bytes[i + 1].is_ascii_digit()
}

/// `bound(min, num, max)` macro from Primitive.h (dedup).
pub fn bound<T: PartialOrd + Copy>(min: T, num: T, max: T) -> T {
    if num >= min {
        if num < max { num } else { max }
    } else {
        min
    }
}

/// C `atoi`: leading space/sign/digits, stops at first non-digit, else 0.
pub fn atoi_c(s: &str) -> i32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let mut neg = false;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        neg = b[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    let mut any = false;
    while i < b.len() && b[i].is_ascii_digit() {
        v = v * 10 + (b[i] - b'0') as i64;
        any = true;
        i += 1;
    }
    if !any {
        return 0;
    }
    let v = if neg { -v } else { v };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `COM_ExtractExtension` (BaseMenu.cpp): after last '.', or whole string.
pub fn com_extract_extension(s: &str) -> &str {
    match s.rfind('.') {
        Some(i) => &s[i + 1..],
        None => s,
    }
}

/// Monotonic seconds (BaseMenu.cpp `Sys_DoubleTime`, Linux/glibc variant).
pub fn sys_double_time() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Minimal `COM_ParseFile`-style tokenizer: whitespace separated tokens,
/// `"quoted"` tokens, `{`/`}`/`;` singletons, `//` and `/* */` comments.
/// Exact engine semantics (bracket handling etc.) — **NEEDS** verification
/// against `COM_ParseFile` in the engine batch; sufficient for colors.lst
/// and chapterbackgrounds.txt.
pub fn tokenize_config(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c == b'/' && i + 1 < b.len() && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && i + 1 < b.len() && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else if c == b'"' {
            i += 1;
            let start = i;
            while i < b.len() && b[i] != b'"' {
                i += 1;
            }
            out.push(text[start..i].to_string());
            if i < b.len() {
                i += 1; // closing quote
            }
        } else if c == b'{' || c == b'}' || c == b';' {
            out.push((c as char).to_string());
            i += 1;
        } else {
            let start = i;
            while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'"' {
                if b[i] == b'/' && i + 1 < b.len() && (b[i + 1] == b'/' || b[i + 1] == b'*') {
                    break;
                }
                i += 1;
            }
            if i > start {
                out.push(text[start..i].to_string());
            }
        }
    }
    out
}

/// `GAMEINFO` subset (common/gameinfo.h, **dedup**; only fields read here
/// plus the full fixed layout names are kept).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GameInfo {
    pub gamefolder: String,
    pub startmap: String,
    pub trainmap: String,
    pub title: String,
    pub version: String,
    pub flags: i16,
    pub game_url: String,
    pub update_url: String,
    pub type_: String,
    pub date: String,
    pub size: String,
    pub gamemode: i32,
}

// ============================ window stack (dedup) ============================

/// `CWindowStack` interface (WindowSystem.h). **dedup**: the real stack
/// lives in the WindowSystem batch; this trait is the surface BaseMenu uses.
pub trait WindowStack {
    fn is_active(&self) -> bool;
    fn count(&self) -> usize;
    fn clean(&mut self);
    fn vid_init(&mut self, first_time: bool);
    fn update(&mut self);
    fn key_down_event(&mut self, key: i32);
    fn key_up_event(&mut self, key: i32);
    fn char_event(&mut self, ch: i32);
    fn mouse_event(&mut self, x: i32, y: i32);
    fn input_method_resized(&mut self);
}

/// Minimal real stack: a count of windows plus the active index and the
/// current item's flags/visibility (read by `UI_DrawMouseCursor`).
/// Event counters are test instrumentation.
#[derive(Debug, Clone, Default)]
pub struct SimpleWindowStack {
    pub count: usize,
    pub active: Option<usize>,
    pub current_flags: u32,
    pub current_visible: bool,
    pub updates: u32,
    pub key_downs: u32,
    pub key_ups: u32,
    pub chars: u32,
    pub mouse_events: u32,
    pub vid_inits: u32,
    pub input_resizes: u32,
}
impl SimpleWindowStack {
    pub fn new() -> Self {
        Self::default()
    }
    /// Push a window; returns its index and makes it active.
    pub fn add(&mut self) -> usize {
        let idx = self.count;
        self.count += 1;
        self.active = Some(idx);
        idx
    }
    pub fn remove_last(&mut self) -> bool {
        if self.count == 0 {
            return false;
        }
        self.count -= 1;
        self.active = if self.count == 0 { None } else { Some(self.count - 1) };
        true
    }
}
impl WindowStack for SimpleWindowStack {
    fn is_active(&self) -> bool {
        self.count > 0 // C++: !stack.IsEmpty()
    }
    fn count(&self) -> usize {
        self.count
    }
    fn clean(&mut self) {
        self.count = 0;
        self.active = None;
    }
    fn vid_init(&mut self, _first_time: bool) {
        self.vid_inits += 1;
    }
    fn update(&mut self) {
        self.updates += 1;
    }
    fn key_down_event(&mut self, _key: i32) {
        self.key_downs += 1;
    }
    fn key_up_event(&mut self, _key: i32) {
        self.key_ups += 1;
    }
    fn char_event(&mut self, _ch: i32) {
        self.chars += 1;
    }
    fn mouse_event(&mut self, _x: i32, _y: i32) {
        self.mouse_events += 1;
    }
    fn input_method_resized(&mut self) {
        self.input_resizes += 1;
    }
}

// ============================ font backend (dedup) ============================

/// Stateful UTF-8 byte decoder mirroring `EngFuncs::UtfProcessChar`
/// (0 resets / returns 0; complete codepoints returned; invalid -> 0).
#[derive(Debug, Clone, Default)]
pub struct UtfDecoder {
    remaining: u8,
    code: u32,
    min: u32,
}
impl UtfDecoder {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn process(&mut self, byte: u8) -> i32 {
        if byte == 0 {
            self.remaining = 0;
            self.code = 0;
            self.min = 0;
            return 0;
        }
        if self.remaining == 0 {
            if byte < 0x80 {
                return byte as i32;
            }
            let (rem, min, code) = if byte >= 0xF0 {
                (3, 0x10000, (byte & 0x07) as u32)
            } else if byte >= 0xE0 {
                (2, 0x800, (byte & 0x0F) as u32)
            } else if byte >= 0xC0 {
                (1, 0x80, (byte & 0x1F) as u32)
            } else {
                return 0; // stray continuation / invalid lead
            };
            self.remaining = rem;
            self.min = min;
            self.code = code;
            return 0;
        }
        if byte & 0xC0 != 0x80 {
            self.remaining = 0;
            self.code = 0;
            self.min = 0;
            return 0;
        }
        self.code = (self.code << 6) | (byte & 0x3F) as u32;
        self.remaining -= 1;
        if self.remaining > 0 {
            return 0;
        }
        let c = self.code;
        let min = self.min;
        self.code = 0;
        self.min = 0;
        if c < min || (0xD800..0xE000).contains(&c) || c > 0x10_FFFF {
            return 0; // overlong / surrogate / out of range
        }
        c as i32
    }
}

/// `CFontManager` subset used by `UI_DrawString` (FontManager.h, **dedup**).
/// All methods have defaults so test doubles / null backends stay tiny;
/// defaults are ASCII-only metrics (width = charH/2).
pub trait FontBackend {
    fn vid_init(&mut self) {}
    /// Cached width of `"..."` for the font (C++ has no charH here).
    /// Default 0 = no ellipsis budget; real backends override.
    fn ellipsis_wide(&mut self, _font: HFont) -> i32 {
        0
    }
    fn char_width_scaled(&mut self, _font: HFont, _ch: i32, char_h: i32) -> i32 {
        char_h / 2
    }
    fn draw_character(
        &mut self,
        font: HFont,
        ch: i32,
        pt: Point,
        char_h: i32,
        color: u32,
        additive: bool,
    ) -> i32 {
        let w = self.char_width_scaled(font, ch, char_h);
        let _ = (pt, color, additive);
        w
    }
    /// `EngFuncs::UtfProcessChar`. Default: stateless ASCII passthrough;
    /// real backends should embed a [`UtfDecoder`].
    fn utf_process_char(&mut self, byte: u8) -> i32 {
        if byte == 0 {
            0
        } else if byte < 0x80 {
            byte as i32
        } else {
            0
        }
    }
}

// ============================ engine backend ============================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorKind {
    Normal,
    No,
}

/// Everything BaseMenu.cpp takes from `EngFuncs` / `gpGlobals` / other
/// MainUI units. All defaults are no-ops / zeroes; integrators override
/// what they wire to the real engine.
pub trait UiBackend: FontBackend {
    // screen (gpGlobals scrWidth/scrHeight, as float like the C macros)
    fn screen_width(&self) -> f32 {
        800.0
    }
    fn screen_height(&self) -> f32 {
        600.0
    }
    fn time(&self) -> f64 {
        0.0 // gpGlobals->time
    }
    // pictures
    fn pic_load(&mut self, _name: &str) -> HImage {
        1
    }
    fn pic_set(&mut self, _h: HImage, _r: i32, _g: i32, _b: i32, _a: i32) {}
    fn pic_draw(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}
    fn pic_draw_trans(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}
    fn pic_draw_additive(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}
    fn pic_draw_holes(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}
    fn fill_rgba(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _r: i32, _g: i32, _b: i32, _a: i32) {}
    // sound / misc engine
    fn play_local_sound(&mut self, _name: &str) {}
    fn start_sound(&mut self, name: &str) {
        self.play_local_sound(name);
    }
    fn play_background_track(&mut self, _a: &str, _b: &str) {}
    fn client_cmd(&mut self, _cmd: &str) {}
    fn print_msg(&mut self, _msg: &str) {} // Con_Printf
    fn shell_execute(&mut self, _url: &str) {}
    fn set_cursor(&mut self, _kind: CursorKind) {}
    fn set_console_default_color(&mut self, _r: i32, _g: i32, _b: i32) {}
    fn random_long(&mut self, min: i32, _max: i32) -> i32 {
        min
    }
    // state queries
    fn client_in_game(&self) -> bool {
        false
    }
    fn cl_is_active(&self) -> bool {
        false
    }
    fn demo_playback(&self) -> bool {
        false
    }
    fn get_cvar_float(&self, _name: &str) -> f32 {
        0.0
    }
    fn get_cvar_string(&self, _name: &str) -> String {
        String::new()
    }
    fn get_game_info(&self) -> GameInfo {
        GameInfo::default()
    }
    // registration / keys
    fn cvar_register(&mut self, _name: &str, _value: &str) {}
    fn cmd_add_command(&mut self, _name: &str) {}
    fn cmd_remove_command(&mut self, _name: &str) {}
    fn create_maps_list(&mut self) {}
    fn key_set_dest(&mut self, _dest: i32) {}
    fn key_clear_states(&mut self) {}
    // files
    fn file_exists(&self, _path: &str) -> bool {
        false
    }
    fn load_file_text(&self, _path: &str) -> Option<String> {
        None
    }
    // other MainUI units called from here (dedup: their own batches)
    fn main_menu(&mut self) {} // UI_Main_Menu
    fn load_background(&mut self) {} // CMenuBackgroundBitmap::LoadBackground
    fn load_bmp_buttons(&mut self) {} // UI_LoadBmpButtons
    fn clear_button_stack(&mut self) {} // CMenuPicButton::ClearButtonStack
    fn load_custom_strings(&mut self) {}
    fn free_custom_strings(&mut self) {}
    fn load_script_config(&mut self) {}
    fn draw_final_credits(&mut self) {}
    fn credits_active(&mut self) -> i32 {
        0
    }
}

/// Do-nothing backend (all trait defaults).
#[derive(Debug, Default)]
pub struct NullBackend;
impl FontBackend for NullBackend {}
impl UiBackend for NullBackend {}

// ============================ MENU PIC WIRING ============================
//
// C: mainui грузит через `EngFuncs::PIC_Load` -> движковый
// `pfnPIC_Load` (`cl_menu.c:366`) -> `GL_LoadTexture(name, raw, size, TF_IMAGE)`.
// Имена в Main.cpp — БЕЗ расширения (`gfx/shell/min_n`, `larrowdefault`,
// `splash`, `head_*`); движковый imagelib пробует расширения сам
// (W3-B010 `LoaderKind::Auto` = TGA/BMP по магии). Кнопки Default-пикчей —
// НЕ отдельные файлы: `UI_LoadBmpButtons` (`Btns.cpp`) режет
// `gfx/shell/btns_main.bmp` на куски 240x78 (`#btns_N.bmp`) и грузит каждый
// через `PIC_Load` с raw-буфером; `PicButton::Draw` рисует срез
// `rect[state]` (0/26/52..78) из куска `buttonsPics[id]`.
//
// Этот модуль — адаптер поверх существующего шва [`UiBackend`]
// (`pic_load/pic_set/pic_draw*`): [`MenuPicBackend`] реально читает байты
// через [`PicSource`], декодирует TGA/BMP (топ-строка = верх), кэширует
// `HImage`(>0) по нормализованному имени и отдаёт id носителю через
// `pic_set`/`pic_draw*`. GL-аплоад НЕ выдумывается: id — тот, что вернул
// внутренний `UiBackend::pic_load` (у интегратора W2-B019 это его seam).
// Декодированные RGBA лежат в кэше (`DecodedImage`) — интегратор с GL
// может забрать `MenuPicBackend::decoded(id)` и зааплоадить; синтетический
// тест проверяет именно их, реальный пиксель-настоящий путь — `FsPicSource`.

/// Источник байтов картинок меню (`COM_LoadFile` в C).
/// `read` — дословный путь, как его просят (`gfx/shell/...`).
pub trait PicSource {
    fn read(&mut self, rel_path: &str) -> Option<Vec<u8>>;
}

/// Файловый источник: корень игры (`CS16_DIR` или `valve`/`cstrike` внутри).
/// Кандидаты в порядке проб: дословный путь; `<root>/<rel>` для каждого
/// game-dir; `<root>/valve/<rel>`; `<root>/cstrike/<rel>`. `CS16_DIR`
/// читается на каждый вызов (тесты могут его переопределять).
#[derive(Debug, Default)]
pub struct FsPicSource {
    pub root: Option<PathBuf>,
    pub game_dirs: Vec<&'static str>,
}
impl FsPicSource {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: Some(root.into()), game_dirs: vec!["valve", "cstrike"] }
    }
    pub fn from_env() -> Self {
        let root = std::env::var_os("CS16_DIR").map(PathBuf::from);
        Self { root, game_dirs: vec!["valve", "cstrike"] }
    }
    fn candidates(&self, rel: &str) -> Vec<PathBuf> {
        let mut out = Vec::new();
        out.push(PathBuf::from(rel));
        if let Some(root) = &self.root {
            out.push(root.join(rel));
            for gd in &self.game_dirs {
                out.push(root.join(gd).join(rel));
            }
        }
        out
    }
}
impl PicSource for FsPicSource {
    fn read(&mut self, rel_path: &str) -> Option<Vec<u8>> {
        let rel = rel_path.trim_start_matches('/');
        for cand in self.candidates(rel) {
            if let Ok(b) = std::fs::read(&cand) {
                return Some(b);
            }
        }
        None
    }
}

/// Декодированная картинка: RGBA, строка 0 = верх (`h` строк по `w*4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedImage {
    pub w: i32,
    pub h: i32,
    pub rgba: Vec<u8>,
}

/// Шов аплоада в GL (интегратор): получает декодированные RGBA.
/// Возвращает ненулевой `HImage`-id.
pub trait GlUpload {
    fn upload(&mut self, _name: &str, _img: &DecodedImage) -> HImage {
        0
    }
}

/// Записывающий no-GL аплоадер для тестов/интеграции без GL-контекста:
/// ids монотонно с 1, RGBA не теряется (см. `uploaded`).
#[derive(Debug, Default)]
pub struct RecordingGlUpload {
    pub uploaded: Vec<(String, DecodedImage)>,
    pub next_id: HImage,
}
impl RecordingGlUpload {
    pub fn new() -> Self {
        Self { next_id: 1, ..Self::default() }
    }
}
impl GlUpload for RecordingGlUpload {
    fn upload(&mut self, name: &str, img: &DecodedImage) -> HImage {
        self.next_id += 1;
        self.uploaded.push((name.to_owned(), img.clone()));
        self.next_id - 1
    }
}

const MENU_PIC_EXTS: [&str; 4] = [".tga", ".bmp", ".png", ".jpg"];

/// Нормализация имени как в движке: без расширения, нижний регистр,
/// `\` -> `/`, ведущий `/` срезан. `btns_main.bmp` -> `gfx/shell/btns_main`.
pub fn normalize_pic_name(name: &str) -> String {
    let mut n = name.trim().replace('\\', "/");
    while n.starts_with('/') {
        n.remove(0);
    }
    let lower = n.to_ascii_lowercase();
    for ext in MENU_PIC_EXTS {
        if let Some(stripped) = lower.strip_suffix(ext) {
            return stripped.to_owned();
        }
    }
    lower
}

/// Кандидаты путей для нормализованного имени (движок пробует расширения
/// в порядке imagelib; здесь TGA первым, затем BMP — как TGA/BMP-декодеры).
pub fn pic_path_candidates(name: &str) -> Vec<String> {
    let n = normalize_pic_name(name);
    vec![format!("{n}.tga"), format!("{n}.bmp"), n]
}

/// Декодер TGA -> RGBA (верх = строка 0): типы 2/3 (raw) и 10/11 (RLE),
/// 24/32bpp truecolor + 8bpp gray; colormapped/16bpp/битые -> None.
/// Семантика — sibling W3-B017 `decode_tga` (там же тесты); здесь копия
/// под свой периметр (B127 без deps на B017 до этой задачи).
pub fn decode_tga(b: &[u8]) -> Option<DecodedImage> {
    fn le16(p: &[u8]) -> usize {
        u16::from_le_bytes([p[0], p[1]]) as usize
    }
    if b.len() < 18 {
        return None;
    }
    let id_len = b[0] as usize;
    let cmap_type = b[1];
    let img_type = b[2];
    if !matches!(img_type, 2 | 3 | 10 | 11) {
        return None;
    }
    let (w, h) = (le16(&b[12..14]), le16(&b[14..16]));
    let depth = b[16] as usize;
    let descriptor = b[17];
    if w == 0 || h == 0 || (cmap_type != 0 && !matches!(depth, 24 | 32)) {
        return None;
    }
    let bpp = match depth {
        8 if img_type == 3 || img_type == 11 => 1,
        24 | 32 => depth / 8,
        _ => return None,
    };
    let cmap_len = le16(&b[5..7]) * ((b[7] as usize + 7) / 8);
    let mut pos = 18usize.checked_add(id_len)?.checked_add(if cmap_type != 0 { cmap_len } else { 0 })?;
    let total = w.checked_mul(h)?;
    if u16::try_from(w).is_err() || u16::try_from(h).is_err() {
        return None;
    }
    let mut px: Vec<[u8; 4]> = Vec::new();
    px.try_reserve_exact(total).ok()?;
    fn read_px(b: &[u8], pos: &mut usize, bpp: usize) -> Option<[u8; 4]> {
        let p = b.get(*pos..pos.checked_add(bpp)?)?;
        *pos += bpp;
        Some(match bpp {
            1 => [p[0], p[0], p[0], 255],
            3 => [p[2], p[1], p[0], 255],
            _ => [p[2], p[1], p[0], p[3]],
        })
    }
    if img_type == 10 || img_type == 11 {
        while px.len() < total {
            let head = *b.get(pos)?;
            pos += 1;
            let count = (head & 0x7F) as usize + 1;
            if px.len() + count > total {
                return None;
            }
            if head & 0x80 != 0 {
                let p = read_px(b, &mut pos, bpp)?;
                for _ in 0..count {
                    px.push(p);
                }
            } else {
                for _ in 0..count {
                    px.push(read_px(b, &mut pos, bpp)?);
                }
            }
        }
    } else {
        for _ in 0..total {
            px.push(read_px(b, &mut pos, bpp)?);
        }
    }
    let top_origin = descriptor & 0x20 != 0;
    let right_origin = descriptor & 0x10 != 0;
    let mut out = Vec::with_capacity(total * 4);
    for row in 0..h {
        let src_row = if top_origin { row } else { h - 1 - row };
        let cols: Box<dyn Iterator<Item = usize>> = if right_origin {
            Box::new((0..w).rev())
        } else {
            Box::new(0..w)
        };
        for col in cols {
            out.extend_from_slice(&px[src_row * w + col]);
        }
    }
    Some(DecodedImage { w: w as i32, h: h as i32, rgba: out })
}

/// Декодер BMP -> RGBA (верх = строка 0): 1/4/8bpp палитра, 24/32bpp BI_RGB,
/// top-down (отрицательная высота) и bottom-up. Семантика — sibling
/// W3-B010 `load_bmp` (img_bmp.c); здесь компактный эквивалент под периметр.
pub fn decode_bmp(b: &[u8]) -> Option<DecodedImage> {
    fn le16(p: &[u8]) -> u16 {
        u16::from_le_bytes([p[0], p[1]])
    }
    fn le32(p: &[u8]) -> u32 {
        u32::from_le_bytes([p[0], p[1], p[2], p[3]])
    }
    if b.len() < 14 + 40 || &b[0..2] != b"BM" {
        return None;
    }
    let off = le32(&b[10..14]) as usize;
    let hdr = le32(&b[14..18]) as usize;
    if hdr < 40 || b.len() < 14 + hdr {
        return None;
    }
    let base = 14usize;
    let w_signed = le32(&b[base + 4..base + 8]) as i32;
    let h_signed = le32(&b[base + 8..base + 12]) as i32;
    let planes = le16(&b[base + 12..base + 14]);
    let bpp = le16(&b[base + 14..base + 16]) as u32;
    let compression = le32(&b[base + 16..base + 20]);
    let clr_used = le32(&b[base + 32..base + 36]);
    if planes != 1 || compression != 0 || w_signed == 0 || h_signed == 0 {
        return None;
    }
    let w = w_signed.unsigned_abs() as usize;
    let h = h_signed.unsigned_abs() as usize;
    let top_down = h_signed < 0;
    let pal_entries = if bpp <= 8 {
        if clr_used == 0 {
            1usize << bpp
        } else {
            clr_used as usize
        }
    } else {
        0
    };
    let pal_start = base + hdr;
    let pal = |i: usize| -> Option<[u8; 4]> {
        let p = b.get(pal_start + i * 4..pal_start + i * 4 + 4)?;
        Some([p[2], p[1], p[0], 255]) // BGRA -> RGBA
    };
    let row_bytes = (w * bpp as usize + 7) / 8;
    let stride = (row_bytes + 3) & !3;
    let mut out = vec![0u8; w.checked_mul(h)?.checked_mul(4)?];
    for y in 0..h {
        let src_row = if top_down { y } else { h - 1 - y };
        let row_off = off.checked_add(src_row.checked_mul(stride)?)?;
        for x in 0..w {
            let px: [u8; 4] = match bpp {
                24 => {
                    let p = b.get(row_off + x * 3..row_off + x * 3 + 3)?;
                    [p[2], p[1], p[0], 255]
                }
                32 => {
                    let p = b.get(row_off + x * 4..row_off + x * 4 + 4)?;
                    [p[2], p[1], p[0], p[3]]
                }
                8 => {
                    let idx = *b.get(row_off + x)? as usize;
                    pal(idx)?
                }
                4 => {
                    let byte = *b.get(row_off + x / 2)?;
                    let idx = if x % 2 == 0 { (byte >> 4) as usize } else { (byte & 0x0F) as usize };
                    pal(idx)?
                }
                1 => {
                    let byte = *b.get(row_off + x / 8)?;
                    let idx = if (byte >> (7 - (x % 8))) & 1 == 1 { 1 } else { 0 };
                    pal(idx)?
                }
                _ => return None,
            };
            let o = (y * w + x) * 4;
            out[o..o + 4].copy_from_slice(&px);
        }
    }
    Some(DecodedImage { w: w as i32, h: h as i32, rgba: out })
}

/// Декод по магии (как imagelib Auto): TGA не имеет магии — пробуем TGA,
/// затем BMP; сигнатура `BM` решает однозначно.
pub fn decode_pic_bytes(b: &[u8]) -> Option<DecodedImage> {
    if b.len() >= 2 && &b[0..2] == b"BM" {
        decode_bmp(b)
    } else {
        decode_tga(b).or_else(|| decode_bmp(b))
    }
}

/// `UI_LoadBmpButtons` (Btns.cpp): режет `btns_main.bmp` на куски
/// `width x 78` снизу вверх (первый кусок = `PC_NEW_GAME`, файл хранится
/// bottom-up; `img_data` стартует с последнего куска и шагает вверх).
/// Возвращает `buttonsPics`-совместимый список RGBA-slices: индекс = PC_*.
/// Битые данные / высота не кратна 78 -> пустой `Vec`.
pub fn slice_btns_main(bmp_bytes: &[u8]) -> Vec<DecodedImage> {
    let full = match decode_bmp(bmp_bytes) {
        Some(d) => d,
        None => return Vec::new(),
    };
    if full.w <= 0 || full.h % 78 != 0 || full.h == 0 {
        return Vec::new();
    }
    let count = (full.h / 78) as usize;
    let w = full.w as usize;
    let mut out = Vec::with_capacity(count);
    // Btns.cpp: img_data стартует с ПОСЛЕДНЕГО среза в файле (= верх
    // изображения при bottom-up) и шагает вверх: PC0 = верхний срез.
    // DecodedImage уже верх-первый, поэтому PC i = строки
    // [78*i .. 78*(i+1)) верх-первого буфера.
    for i in 0..count {
        let y0 = 78 * i;
        let mut rgba = Vec::with_capacity(w * 78 * 4);
        for row in y0..y0 + 78 {
            let s = row * w * 4;
            rgba.extend_from_slice(&full.rgba[s..s + w * 4]);
        }
        out.push(DecodedImage { w: full.w, h: 78, rgba });
    }
    out
}

/// Обёртка над внутренним [`UiBackend`]: перехватывает `pic_load`
/// (реальный декод + кэш + ненулевой id) и проксирует `pic_draw*`
/// в тот же inner-шов — GL сам не вызывается.
pub struct MenuPicBackend<B: UiBackend, S: PicSource> {
    pub inner: B,
    pub source: S,
    pub cache: HashMap<String, HImage>,
    pub decoded: HashMap<HImage, DecodedImage>,
    pub buttons: Vec<DecodedImage>,
    pub loads: Vec<String>,
    pub next_id: HImage,
    /// Последний `pic_set`-id (для `pic_draw_rect`-адаптера B190).
    pub current: HImage,
    pub current_name: String,
    pub current_rect: (i32, i32),
}
impl<B: UiBackend, S: PicSource> MenuPicBackend<B, S> {
    pub fn new(inner: B, source: S) -> Self {
        Self {
            inner,
            source,
            cache: HashMap::new(),
            decoded: HashMap::new(),
            buttons: Vec::new(),
            loads: Vec::new(),
            next_id: 1,
            current: 0,
            current_name: String::new(),
            current_rect: (0, 26),
        }
    }
    /// Разобрать обратно на inner (интегратор: shim держал &mut поля хоста,
    /// после кадра надо вернуть их — borrow заканчивается здесь).
    pub fn into_inner(self) -> B {
        self.inner
    }
    pub fn decoded_of(&self, id: HImage) -> Option<&DecodedImage> {
        self.decoded.get(&id)
    }
    pub fn cached_id(&self, name: &str) -> Option<HImage> {
        self.cache.get(&normalize_pic_name(name)).copied()
    }
    fn alloc(&mut self) -> HImage {
        let id = self.next_id;
        self.next_id += 1;
        if self.next_id == 0 {
            self.next_id = 1;
        }
        id
    }
    /// Публичный доступ к приватному ensure (интегратор греет кнопки до draw).
    pub fn ensure_buttons_pub(&mut self) {
        self.ensure_buttons();
    }
    fn ensure_buttons(&mut self) {
        if !self.buttons.is_empty() {
            return;
        }
        if let Some(bytes) = self.source.read("gfx/shell/btns_main.bmp") {
            self.buttons = slice_btns_main(&bytes);
        }
    }
    /// `buttonsPics[pc]` (ленивая нарезка btns_main.bmp): `Some` только
    /// если файл прочитан и декодирован; id кэшируется как `#btns_<pc>.bmp`.
    pub fn button_pic(&mut self, pc: i32) -> Option<HImage> {
        if pc < 0 {
            return None;
        }
        let key = format!("#btns_{pc}.bmp");
        if let Some(&id) = self.cache.get(&key) {
            return Some(id);
        }
        self.ensure_buttons();
        let img = self.buttons.get(pc as usize)?.clone();
        let id = self.alloc();
        self.decoded.insert(id, img);
        self.cache.insert(key, id);
        Some(id)
    }
    /// Реальный `pic_load` логика: нормализация -> кэш -> байты -> декод.
    /// `#btns_<N>.bmp` -> срез btns_main; иначе кандидаты расширений.
    /// Успех кэшируется; промах -> 0 (C: `GL_LoadTexture` промах = 0,
    /// `draw_pic` B127 такой pic пропускает).
    pub fn pic_load_decoded(&mut self, name: &str) -> HImage {
        let key = normalize_pic_name(name);
        if let Some(&id) = self.cache.get(&key) {
            self.loads.push(name.to_owned());
            return id;
        }
        // синтетический btns-срез (Btns.cpp: sprintf "#btns_%d.bmp")
        if let Some(rest) = key.strip_prefix("#btns_") {
            if let Ok(pc) = rest.parse::<i32>() {
                if let Some(id) = self.button_pic(pc) {
                    self.loads.push(name.to_owned());
                    return id;
                }
                return 0;
            }
        }
        for cand in pic_path_candidates(name) {
            if let Some(bytes) = self.source.read(&cand) {
                if let Some(img) = decode_pic_bytes(&bytes) {
                    let id = self.alloc();
                    self.decoded.insert(id, img);
                    self.cache.insert(key.clone(), id);
                    self.loads.push(name.to_owned());
                    return id;
                }
            }
        }
        0
    }
}
impl<B: UiBackend, S: PicSource> FontBackend for MenuPicBackend<B, S> {
    fn char_width_scaled(&mut self, f: HFont, ch: i32, char_h: i32) -> i32 {
        self.inner.char_width_scaled(f, ch, char_h)
    }
    fn draw_character(&mut self, f: HFont, ch: i32, pt: Point, h: i32, color: u32, a: bool) -> i32 {
        self.inner.draw_character(f, ch, pt, h, color, a)
    }
    fn ellipsis_wide(&mut self, f: HFont) -> i32 {
        self.inner.ellipsis_wide(f)
    }
    fn utf_process_char(&mut self, byte: u8) -> i32 {
        self.inner.utf_process_char(byte)
    }
    fn vid_init(&mut self) {
        self.inner.vid_init()
    }
}
impl<B: UiBackend, S: PicSource> UiBackend for MenuPicBackend<B, S> {
    fn screen_width(&self) -> f32 {
        self.inner.screen_width()
    }
    fn screen_height(&self) -> f32 {
        self.inner.screen_height()
    }
    fn time(&self) -> f64 {
        self.inner.time()
    }
    fn pic_load(&mut self, name: &str) -> HImage {
        let id = self.pic_load_decoded(name);
        if id != 0 {
            // inner-шов: интегратор поднимает GL-текстуру по этому id.
            let _ = self.inner.pic_load(name);
            id
        } else {
            0
        }
    }
    fn pic_set(&mut self, h: HImage, r: i32, g: i32, b: i32, a: i32) {
        self.current = h;
        self.inner.pic_set(h, r, g, b, a);
    }
    fn pic_draw(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if self.current != 0 {
            self.inner.pic_draw(x, y, w, h);
        }
    }
    fn pic_draw_trans(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if self.current != 0 {
            self.inner.pic_draw_trans(x, y, w, h);
        }
    }
    fn pic_draw_additive(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if self.current != 0 {
            self.inner.pic_draw_additive(x, y, w, h);
        }
    }
    fn pic_draw_holes(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if self.current != 0 {
            self.inner.pic_draw_holes(x, y, w, h);
        }
    }
    fn fill_rgba(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, g: i32, b: i32, a: i32) {
        self.inner.fill_rgba(x, y, w, h, r, g, b, a);
    }
    fn play_local_sound(&mut self, n: &str) {
        self.inner.play_local_sound(n);
    }
    fn play_background_track(&mut self, a: &str, b: &str) {
        self.inner.play_background_track(a, b);
    }
    fn client_cmd(&mut self, c: &str) {
        self.inner.client_cmd(c);
    }
    fn print_msg(&mut self, m: &str) {
        self.inner.print_msg(m);
    }
    fn shell_execute(&mut self, u: &str) {
        self.inner.shell_execute(u);
    }
    fn set_cursor(&mut self, k: CursorKind) {
        self.inner.set_cursor(k);
    }
    fn set_console_default_color(&mut self, r: i32, g: i32, b: i32) {
        self.inner.set_console_default_color(r, g, b);
    }
    fn random_long(&mut self, min: i32, max: i32) -> i32 {
        self.inner.random_long(min, max)
    }
    fn client_in_game(&self) -> bool {
        self.inner.client_in_game()
    }
    fn cl_is_active(&self) -> bool {
        self.inner.cl_is_active()
    }
    fn demo_playback(&self) -> bool {
        self.inner.demo_playback()
    }
    fn get_cvar_float(&self, n: &str) -> f32 {
        self.inner.get_cvar_float(n)
    }
    fn get_cvar_string(&self, n: &str) -> String {
        self.inner.get_cvar_string(n)
    }
    fn get_game_info(&self) -> GameInfo {
        self.inner.get_game_info()
    }
    fn load_file_text(&self, path: &str) -> Option<String> {
        self.inner.load_file_text(path)
    }
    fn file_exists(&self, path: &str) -> bool {
        self.inner.file_exists(path)
    }
    fn main_menu(&mut self) {
        self.inner.main_menu();
    }
    fn load_background(&mut self) {
        self.inner.load_background();
    }
    fn load_bmp_buttons(&mut self) {
        self.ensure_buttons();
        self.inner.load_bmp_buttons();
    }
    fn clear_button_stack(&mut self) {
        self.inner.clear_button_stack();
    }
}
impl<B: UiBackend, S: PicSource> main_menu::MainMenuBackend for MenuPicBackend<B, S> {
    fn cl_active_live(&self) -> bool {
        self.inner.cl_is_active()
    }
    fn localize(&self, s: &str) -> String {
        s.to_string()
    }
    fn get_cvar_float_named(&self, n: &str) -> f32 {
        self.inner.get_cvar_float(n)
    }
    fn cvar_set_value(&mut self, n: &str, v: f32) {
        let _ = (n, v);
    }
    fn check_game_dll(&self) -> bool {
        false
    }
    fn preview_url(&self) -> String {
        String::new()
    }
    fn shell_execute_url(&mut self, _u: &str) {}
    fn close_menu(&mut self) {}
    fn set_active_menu(&mut self, _a: bool) {}
    fn key_set_dest_menu(&mut self, _d: i32) {}
    fn show_menu(&mut self, _n: &str) {}
}

/// `UiBackend` B190-`MainDrawBackend`-совместимый адаптер поверх
/// [`MenuPicBackend`]: `pic_set(name)` разрешает имя через кэш
/// (`#btns_N` для Default-кнопок — см. `main_pic_button_id`), ставит
/// текущий id и зовёт inner `UiBackend::pic_set`;
/// `pic_draw_additive_rect` -> inner `pic_draw_additive` с rect-срезом
/// (интегратор режет UV по `rect_top..rect_bottom`).
pub struct MainDrawAdapter<'a, B: UiBackend, S: PicSource> {
    pub pic: &'a mut MenuPicBackend<B, S>,
    pub sets: Vec<(String, HImage, i32, i32, i32, i32)>,
    pub draws: Vec<(HImage, i32, i32, i32, i32, i32, i32)>,
    pub last_rect: (i32, i32),
}
impl<'a, B: UiBackend, S: PicSource> MainDrawAdapter<'a, B, S> {
    pub fn new(pic: &'a mut MenuPicBackend<B, S>) -> Self {
        Self { pic, sets: Vec::new(), draws: Vec::new(), last_rect: (0, 26) }
    }
    /// Имя слота B190 -> `#btns_<PC>.bmp` (Default-кнопки) или путь как есть.
    /// `saveRestore` зависит от CL — вне draw не разрешимо: по умолчанию
    /// `PC_LOAD_GAME` (B190 `vid_init` ставит `PC_SAVE_LOAD_GAME` при
    /// клиенте; интегратор может переопределить перед draw).
    pub fn pic_button_id(&mut self, slot_name: &str) -> HImage {
        let pc = match slot_name {
            "console" => Some(PC_CONSOLE),
            "resumeGame" => Some(PC_RESUME_GAME),
            "disconnect" => Some(PC_DISCONNECT),
            "newGame" => Some(PC_NEW_GAME),
            "hazardCourse" => Some(PC_HAZARD_COURSE),
            "saveRestore" => Some(PC_LOAD_GAME),
            "configuration" => Some(PC_CONFIG),
            "multiPlayer" => Some(PC_MULTIPLAYER),
            "customGame" => Some(PC_CUSTOM_GAME),
            "previews" => Some(PC_PREVIEWS),
            "quit" => Some(PC_QUIT),
            _ => None,
        };
        match pc {
            Some(pc) => self.pic.button_pic(pc).unwrap_or(0),
            None => self.pic.pic_load_decoded(slot_name),
        }
    }
}
impl<B: UiBackend, S: PicSource> w3_b190::MainDrawBackend for MainDrawAdapter<'_, B, S> {
    fn pic_set(&mut self, name: &str, r: i32, g: i32, b: i32, a: i32) {
        let id = self.pic_button_id(name);
        self.pic.current = id;
        self.pic.current_name = name.to_owned();
        self.sets.push((name.to_owned(), id, r, g, b, a));
        self.pic.inner.pic_set(id, r, g, b, a);
    }
    fn pic_draw_additive_rect(&mut self, x: i32, y: i32, w: i32, h: i32, top: i32, bottom: i32) {
        self.last_rect = (top, bottom);
        self.pic.current_rect = (top, bottom);
        let id = self.pic.current;
        self.draws.push((id, x, y, w, h, top, bottom));
        if id != 0 {
            self.pic.inner.pic_draw_additive(x, y, w, h);
        }
    }
    fn pic_draw_additive(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let id = self.pic.current;
        if id != 0 {
            self.pic.inner.pic_draw_additive(x, y, w, h);
        }
    }
    fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: &str) {
        let id = self.pic.pic_load_decoded(pic);
        self.pic.current = id;
        let (r, g, b, a) = unpack_rgba(color);
        self.pic.inner.pic_set(id, r, g, b, a);
        if id != 0 {
            self.pic.inner.pic_draw(pos.x, pos.y, size.w, size.h);
        }
    }
    fn fill_rect(&mut self, pos: Point, size: Size, color: u32) {
        let (r, g, b, a) = unpack_rgba(color);
        self.pic.inner.fill_rgba(pos.x, pos.y, size.w, size.h, r, g, b, a);
    }
    fn draw_rectangle(&mut self, pos: Point, size: Size, color: u32) {
        let (r, g, b, a) = unpack_rgba(color);
        // точечная рамка: 1px рёбра (как B127 draw_rectangle_ext outline=1)
        self.pic.inner.fill_rgba(pos.x, pos.y, size.w, 1, r, g, b, a);
        self.pic.inner.fill_rgba(pos.x, pos.y + size.h - 1, size.w, 1, r, g, b, a);
        self.pic.inner.fill_rgba(pos.x, pos.y, 1, size.h, r, g, b, a);
        self.pic.inner.fill_rgba(pos.x + size.w - 1, pos.y, 1, size.h, r, g, b, a);
    }
    fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32, a: i32) {
        let _ = (r, g, b, a); // интегратор ставит цвет консоли сам
    }
    fn draw_console_string(&mut self, x: i32, y: i32, text: &str) {
        let _ = (x, y, text); // шрифт — FontBackend интегратора
    }
    fn draw_string(&mut self, pos: Point, size: Size, text: &str, color: u32, flags: u32) {
        let _ = (pos, size, text, color, flags);
    }
}

// ============================ colours / palette ============================

/// The mutable colour globals of BaseMenu.cpp, grouped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiPalette {
    pub help: u32,
    pub prompt_bg: u32,
    pub prompt_text: u32,
    pub prompt_focus: u32,
    pub input_text: u32,
    pub input_bg: u32,
    pub input_fg: u32,
    pub white: u32,
    pub dk_grey: u32,
    pub black: u32,
    pub console: u32,
}
impl Default for UiPalette {
    fn default() -> Self {
        Self {
            help: UI_COLOR_HELP,
            prompt_bg: UI_PROMPT_BG_COLOR,
            prompt_text: UI_PROMPT_TEXT_COLOR,
            prompt_focus: UI_PROMPT_FOCUS_COLOR,
            input_text: UI_INPUT_TEXT_COLOR,
            input_bg: UI_INPUT_BG_COLOR,
            input_fg: UI_INPUT_FG_COLOR,
            white: UI_COLOR_WHITE,
            dk_grey: UI_COLOR_DK_GREY,
            black: UI_COLOR_BLACK,
            console: UI_COLOR_CONSOLE,
        }
    }
}

// ============================ menu entry registry ============================

pub type MenuPrecacheFn = fn();
pub type MenuShowFn = fn();

/// `CMenuEntry` (BaseMenu.h): command + optional precache/show callbacks.
#[derive(Debug, Clone)]
pub struct MenuEntry {
    pub command: String,
    pub precache: Option<MenuPrecacheFn>,
    pub show: Option<MenuShowFn>,
}
impl MenuEntry {
    pub fn new(command: &str, precache: Option<MenuPrecacheFn>, show: Option<MenuShowFn>) -> Self {
        Self { command: command.to_string(), precache, show }
    }
    pub fn command_only(command: &str, show: MenuShowFn) -> Self {
        Self::new(command, None, Some(show))
    }
}

/// `s_pEntries` linked list: registration prepends, so iteration order is
/// reverse registration order (as in C++).
#[derive(Debug, Clone, Default)]
pub struct MenuRegistry {
    entries: Vec<MenuEntry>,
}
impl MenuRegistry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn register(&mut self, entry: MenuEntry) {
        self.entries.insert(0, entry); // C++: m_pNext = s_pEntries; s_pEntries = this
    }
    pub fn add(&mut self, command: &str, precache: Option<MenuPrecacheFn>, show: Option<MenuShowFn>) {
        self.register(MenuEntry::new(command, precache, show));
    }
    pub fn add_command(&mut self, command: &str, show: MenuShowFn) {
        self.register(MenuEntry::command_only(command, show));
    }
    pub fn entries(&self) -> &[MenuEntry] {
        &self.entries
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// Names `UI_Init` registers as console commands (non-empty + show set).
    pub fn command_names(&self) -> impl Iterator<Item = &str> {
        self.entries
            .iter()
            .filter(|e| !e.command.is_empty() && e.show.is_some())
            .map(|e| e.command.as_str())
    }
    pub fn precache_all(&self) {
        for e in &self.entries {
            if let Some(f) = e.precache {
                f();
            }
        }
    }
    pub fn register_commands<B: UiBackend>(&self, eng: &mut B) {
        for name in self.command_names() {
            eng.cmd_add_command(name);
        }
    }
    pub fn remove_commands<B: UiBackend>(&self, eng: &mut B) {
        for name in self.command_names() {
            eng.cmd_remove_command(name);
        }
    }
}

// ============================ CMenu / file dialog / update dialog ============================

/// `class CMenu` (BaseMenu.h): holds the game info.
#[derive(Debug, Clone, Default)]
pub struct CMenu {
    pub game_info: GameInfo,
}
impl CMenu {
    pub fn new() -> Self {
        Self::default()
    }
    /// `UI_OpenUpdatePage` (BaseMenu.cpp).
    pub fn open_update_page<B: UiBackend>(&self, eng: &mut B, engine: bool, prefer_store: bool) {
        let url: &str = if engine || self.game_info.update_url.is_empty() {
            // C++ macros PLATFORM_UPDATE_PAGE / GENERIC_UPDATE_PAGE;
            // with XASH_DISABLE_FWGS_EXTENSIONS it uses FALLBACK_UPDATE_PAGE.
            if prefer_store { PLATFORM_UPDATE_PAGE } else { GENERIC_UPDATE_PAGE }
        } else {
            &self.game_info.update_url
        };
        eng.shell_execute(url);
    }
}

/// `uiFileDialogGlobal_t` (BaseMenu.h).
#[derive(Debug, Default)]
pub struct UiFileDialogGlobal {
    pub patterns: Vec<String>, // capped at 32, each truncated to 255 chars
    pub result: String,
    pub valid: bool,
    pub callback: Option<fn(bool)>,
    pub preview: bool,
}
impl UiFileDialogGlobal {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn npatterns(&self) -> usize {
        self.patterns.len()
    }
    pub fn add_pattern(&mut self, p: &str) -> bool {
        if self.patterns.len() >= 32 {
            return false;
        }
        self.patterns.push(p.chars().take(255).collect());
        true
    }
    pub fn set_result(&mut self, r: &str) {
        self.result = r.chars().take(255).collect();
    }
}

/// State of `UI_UpdateDialog_f`'s static `CMenuYesNoMessageBox` and its
/// static `ignore` / `preferStore` flags (BaseMenu.cpp). The message box
/// widget itself is another batch (**dedup**); only the logic lives here.
#[derive(Debug, Clone, Default)]
pub struct UpdateDialog {
    pub ignore: bool,
    pub prefer_store: bool,
    pub message: String,
    pub positive_text: String,
    pub negative_text: String,
    pub shown: bool,
}
impl UpdateDialog {
    pub fn new() -> Self {
        Self::default()
    }
    /// `UI_UpdateDialog_f`: returns false (and shows nothing) when ignored.
    pub fn show(&mut self, argv1: &str) -> bool {
        if self.ignore {
            self.shown = false;
            return false;
        }
        self.prefer_store = argv1 != "nostore";
        self.message = "A new update is available.\nPress Update to open download page.".to_string();
        self.positive_text = "Update".to_string(); // PC_UPDATE
        self.negative_text = "Later".to_string(); // PC_CANCEL
        self.shown = true;
        true
    }
    pub fn on_positive<B: UiBackend>(&mut self, eng: &mut B, menu: &CMenu) {
        let prefer = self.prefer_store;
        self.shown = false;
        menu.open_update_page(eng, true, prefer);
    }
    pub fn on_negative(&mut self) {
        self.ignore = true;
        self.shown = false;
    }
}

// ============================ UiStatic (uiStatic_t) ============================

/// `uiStatic_t` + the BaseMenu.cpp globals/statics, owned. Field types keep
/// the C++ meanings (`first_draw`, `hide_cursor`, … stay `i32`).
#[derive(Debug)]
pub struct UiStatic {
    pub menu: SimpleWindowStack,
    pub client: SimpleWindowStack,
    pub bgmaps: Vec<String>,
    pub bgmapcount: i32,
    pub h_font: HImage, // legacy qfont
    pub h_default_font: HFont,
    pub h_small_font: HFont,
    pub h_big_font: HFont,
    pub h_console_font: HFont,
    pub h_bold_font: HFont,
    pub m_f_demos_played: bool,
    pub m_f_no_old_background: bool,
    pub m_i_old_menu_depth: i32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub outline_width: i32,
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub real_time: i32,
    pub first_draw: i32,
    pub enter_sound: f32,
    pub mouse_in_rect: i32,
    pub hide_cursor: i32,
    pub framecount: i32,
    pub initialized: i32,
    pub buttons_pics: [HImage; PC_BUTTONCOUNT],
    pub buttons_width: i32,
    pub buttons_height: i32,
    pub buttons_draw_width: i32,
    pub buttons_draw_height: i32,
    pub width: i32,
    pub text_input: bool,
    pub enable_alpha_factor: bool,
    pub alpha_factor: f32,
    pub x_offset: i32,
    pub y_offset: i32,
    pub is_forked_engine: bool,
    pub need_map_list_update: bool,
    pub next_frame_active: bool,
    // --- globals/statics of BaseMenu.cpp, as instance fields ---
    pub colors: UiPalette,
    pub cursor_down: bool, // g_bCursorDown
    pub cursor_dy: f32,    // cursorDY (touch scroll)
    pub update_dialog: UpdateDialog,
    load_stuff_done: bool,          // static `loadStuff` in UI_UpdateMenu
    background_map_first: bool,     // static `first` in UI_StartBackGroundMap
    music_first: bool,              // static `first` in UI_UpdateMenu firstDraw
    prev_cursor_down: bool,         // static `prevDown` in UI_MouseMove (never reset in C++)
}

impl Default for UiStatic {
    fn default() -> Self {
        Self {
            menu: SimpleWindowStack::new(),
            client: SimpleWindowStack::new(),
            bgmaps: Vec::new(),
            bgmapcount: 0,
            h_font: 0,
            h_default_font: 0,
            h_small_font: 0,
            h_big_font: 0,
            h_console_font: 0,
            h_bold_font: 0,
            m_f_demos_played: false,
            m_f_no_old_background: false,
            m_i_old_menu_depth: 0,
            scale_x: 0.0,
            scale_y: 0.0,
            outline_width: 0,
            cursor_x: 0,
            cursor_y: 0,
            real_time: 0,
            first_draw: 0,
            enter_sound: 0.0,
            mouse_in_rect: 0,
            hide_cursor: 0,
            framecount: 0,
            initialized: 0,
            buttons_pics: [0; PC_BUTTONCOUNT],
            buttons_width: 0,
            buttons_height: 0,
            buttons_draw_width: 0,
            buttons_draw_height: 0,
            width: 0,
            text_input: false,
            enable_alpha_factor: false,
            alpha_factor: 0.0,
            x_offset: 0,
            y_offset: 0,
            is_forked_engine: false,
            need_map_list_update: false,
            next_frame_active: false,
            colors: UiPalette::default(),
            cursor_down: false,
            cursor_dy: 0.0,
            update_dialog: UpdateDialog::new(),
            load_stuff_done: false,
            background_map_first: true,
            music_first: true,
            prev_cursor_down: false,
        }
    }
}

impl UiStatic {
    pub fn new() -> Self {
        Self::default()
    }

    /// `UI_IsXashFWGS`.
    pub fn is_xash_fwgs(&self) -> bool {
        self.is_forked_engine
    }

    // ---- scaling (UI_ScaleCoords pointer overload) ----
    pub fn scale_coords(&self, x: Option<&mut i32>, y: Option<&mut i32>, w: Option<&mut i32>, h: Option<&mut i32>) {
        if let Some(v) = x {
            *v = (*v as f32 * self.scale_x) as i32;
        }
        if let Some(v) = y {
            *v = (*v as f32 * self.scale_y) as i32;
        }
        if let Some(v) = w {
            *v = (*v as f32 * self.scale_x) as i32;
        }
        if let Some(v) = h {
            *v = (*v as f32 * self.scale_y) as i32;
        }
    }
    pub fn scale_xy(&self, x: &mut i32, y: &mut i32) {
        self.scale_coords(Some(x), Some(y), None, None);
    }
    pub fn scale_rect(&self, x: &mut i32, y: &mut i32, w: &mut i32, h: &mut i32) {
        self.scale_xy(x, y);
        self.scale_xy(w, h);
    }
    pub fn scale_point(&self, p: Point) -> Point {
        p.scale(self.scale_x, self.scale_y)
    }
    pub fn scale_size(&self, s: Size) -> Size {
        s.scale(self.scale_x, self.scale_y)
    }

    /// `UI_CursorInRect` — inclusive bounds.
    pub fn cursor_in_rect(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        if self.cursor_x < x || self.cursor_x > x + w {
            return false;
        }
        if self.cursor_y < y || self.cursor_y > y + h {
            return false;
        }
        true
    }
    pub fn cursor_in_rect_pt(&self, pos: Point, size: Size) -> bool {
        self.cursor_in_rect(pos.x, pos.y, size.w, size.h)
    }

    /// `UI_EnableAlphaFactor` / `UI_DisableAlphaFactor`.
    pub fn enable_alpha_factor(&mut self, a: f32) {
        self.enable_alpha_factor = true;
        self.alpha_factor = bound(0.0f32, a, 1.0f32);
    }
    pub fn disable_alpha_factor(&mut self) {
        self.enable_alpha_factor = false;
    }

    // ---- drawing primitives (behind UiBackend) ----

    /// `UI_DrawPic`. Normal mode falls through to trans when an alpha
    /// factor is enabled (C++ intentional fallthrough).
    pub fn draw_pic<B: UiBackend>(
        &self,
        eng: &mut B,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: u32,
        pic: &str,
        mode: ERenderMode,
    ) {
        let hp = eng.pic_load(pic);
        if hp == 0 {
            return;
        }
        let (r, g, b, a) = unpack_rgba(color);
        eng.pic_set(hp, r, g, b, a);
        match mode {
            DrawNormal if !self.enable_alpha_factor => eng.pic_draw(x, y, w, h),
            DrawNormal | DrawTrans => eng.pic_draw_trans(x, y, w, h),
            DrawAdditive => eng.pic_draw_additive(x, y, w, h),
            DrawHoles => eng.pic_draw_holes(x, y, w, h),
        }
    }
    pub fn draw_pic_pt<B: UiBackend>(&self, eng: &mut B, pos: Point, size: Size, color: u32, pic: &str, mode: ERenderMode) {
        self.draw_pic(eng, pos.x, pos.y, size.w, size.h, color, pic, mode);
    }

    /// `UI_FillRect`.
    pub fn fill_rect<B: UiBackend>(&self, eng: &mut B, x: i32, y: i32, w: i32, h: i32, color: u32) {
        let (r, g, b, a) = unpack_rgba(color);
        eng.fill_rgba(x, y, w, h, r, g, b, a);
    }
    pub fn fill_rect_pt<B: UiBackend>(&self, eng: &mut B, pos: Point, size: Size, color: u32) {
        self.fill_rect(eng, pos.x, pos.y, size.w, size.h, color);
    }

    /// `UI_DrawRectangleExt`: `outline_width == 0` means "use the global".
    /// Edge order (left, right, top, bottom) follows the C++.
    pub fn draw_rectangle_ext<B: UiBackend>(
        &self,
        eng: &mut B,
        in_x: i32,
        in_y: i32,
        in_w: i32,
        in_h: i32,
        color: u32,
        outline_width: i32,
        flag: u32,
    ) {
        let ow = if outline_width == 0 { self.outline_width } else { outline_width };
        if flag & QM_LEFT != 0 {
            self.fill_rect(eng, in_x - ow, in_y - ow, ow, in_h + 2 * ow, color);
        }
        if flag & QM_RIGHT != 0 {
            self.fill_rect(eng, in_x + in_w, in_y - ow, ow, in_h + 2 * ow, color);
        }
        if flag & QM_TOP != 0 {
            self.fill_rect(eng, in_x, in_y - ow, in_w, ow, color);
        }
        if flag & QM_BOTTOM != 0 {
            self.fill_rect(eng, in_x, in_y + in_h, in_w, ow, color);
        }
    }
    pub fn draw_rectangle<B: UiBackend>(&self, eng: &mut B, x: i32, y: i32, w: i32, h: i32, color: u32, flag: u32) {
        self.draw_rectangle_ext(eng, x, y, w, h, color, self.outline_width, flag);
    }
    pub fn draw_rectangle_default<B: UiBackend>(&self, eng: &mut B, x: i32, y: i32, w: i32, h: i32, color: u32) {
        self.draw_rectangle(eng, x, y, w, h, color, QM_ALL_EDGES);
    }
    pub fn draw_rectangle_pt<B: UiBackend>(&self, eng: &mut B, pos: Point, size: Size, color: u32, flag: u32) {
        self.draw_rectangle(eng, pos.x, pos.y, size.w, size.h, color, flag);
    }
    pub fn draw_rectangle_ext_pt<B: UiBackend>(
        &self,
        eng: &mut B,
        pos: Point,
        size: Size,
        color: u32,
        outline_width: i32,
        flag: u32,
    ) {
        self.draw_rectangle_ext(eng, pos.x, pos.y, size.w, size.h, color, outline_width, flag);
    }

    /// `UI_DrawString` — faithful port: word wrap to last whitespace,
    /// `...` ellipsis + give-up when no vertical room, `^N` colour escapes,
    /// optional shadow. Returns the rightmost drawn x (or `x` if empty).
    /// (`DEBUG_WHITESPACE` variant is off in the C++ build and not ported.)
    #[allow(clippy::too_many_arguments)]
    pub fn draw_string<B: UiBackend>(
        &self,
        eng: &mut B,
        font: HFont,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        string: &str,
        color: u32,
        char_h: i32,
        justify: u32,
        flags: u32,
    ) -> i32 {
        let bytes = string.as_bytes();
        if bytes.is_empty() {
            return x;
        }
        let shadow_modulate;
        let mut ofs_x = 0;
        let mut ofs_y = 0;
        if flags & text_flags::SHADOW != 0 {
            shadow_modulate = pack_alpha(self.colors.black, unpack_alpha(color));
            ofs_x = char_h / 8;
            ofs_y = char_h / 8;
        } else {
            shadow_modulate = 0;
        }
        let mut modulate = color;
        let mut yy = if justify & QM_TOP != 0 {
            y
        } else if justify & QM_BOTTOM != 0 {
            y + h - char_h
        } else {
            y + (h - char_h) / 2
        };
        let ellipsis_wide = eng.ellipsis_wide(font);
        let mut max_x = x;
        let mut i = 0usize;
        let mut giveup = false;
        eng.utf_process_char(0);
        while i < bytes.len() && !giveup {
            // collect one line into `line` (logical length `len`, as in C++)
            let mut line: Vec<u8> = Vec::new();
            let mut len = 0usize;
            let mut j = i;
            let mut pixel_wide = 0i32;
            let mut save_pixel_wide = 0i32;
            let mut save_j = 0usize;
            eng.utf_process_char(0);
            while j < bytes.len() {
                if bytes[j] == b'\n' {
                    j += 1;
                    break;
                }
                if len >= 1023 {
                    break;
                }
                // tentative char at line[len] (not yet counted)
                if line.len() == len {
                    line.push(bytes[j]);
                } else {
                    line[len] = bytes[j];
                }
                let uch = eng.utf_process_char(bytes[j]);
                if is_color_string_at(bytes, j) {
                    // line[len] already holds bytes[j]; append the digit byte
                    line.truncate(len + 1);
                    line.push(bytes[j + 1]);
                    len += 2;
                    j += 2;
                } else if uch == 0 {
                    len += 1;
                    j += 1;
                } else {
                    // C++: `yy < (yy + h) - charH` — i.e. room for another line
                    let has_room = yy < (yy + h) - char_h;
                    if has_room {
                        if uch == ' ' as i32 && pixel_wide < w {
                            save_pixel_wide = pixel_wide;
                            save_j = j;
                        }
                    } else if pixel_wide + ellipsis_wide < w && j > 0 {
                        save_pixel_wide = pixel_wide;
                        save_j = j;
                    }
                    let char_wide = eng.char_width_scaled(font, uch, char_h);
                    if flags & text_flags::NOSIZELIMIT == 0 && pixel_wide + char_wide > w {
                        if has_room {
                            if save_j != 0 && save_pixel_wide != 0 {
                                pixel_wide = save_pixel_wide;
                                len -= j - save_j; // skip whitespace
                                j = save_j + 1; // skip whitespace
                            }
                            break;
                        } else {
                            if save_j != 0 && save_pixel_wide != 0 {
                                pixel_wide = save_pixel_wide;
                                len -= j - save_j;
                                j = save_j;
                                if len > 0 {
                                    line.truncate(len);
                                    line.extend_from_slice(b"...");
                                    len += 3;
                                }
                            }
                            giveup = true;
                            break;
                        }
                    } else {
                        pixel_wide += char_wide;
                        j += 1;
                        len += 1;
                    }
                }
            }
            line.truncate(len);
            // horizontal alignment
            let mut xx = if justify & QM_LEFT != 0 {
                x
            } else if justify & QM_RIGHT != 0 {
                x + (w - pixel_wide)
            } else {
                x + (((w - pixel_wide) as f32) / 2.0) as i32
            };
            // draw the line
            eng.utf_process_char(0);
            let mut l = 0usize;
            while l < line.len() {
                if is_color_string_at(&line, l) {
                    let n = color_index(line[l + 1]);
                    if n == 7 && color != 0 {
                        modulate = color;
                    } else if flags & text_flags::FORCECOL == 0 {
                        modulate = pack_alpha(COLOR_TABLE[n], unpack_alpha(color));
                    }
                    l += 2;
                    continue;
                }
                let ch_raw = line[l];
                l += 1;
                let ch = eng.utf_process_char(ch_raw);
                if ch == 0 {
                    continue;
                }
                if flags & text_flags::SHADOW != 0 {
                    eng.draw_character(
                        font,
                        ch,
                        Point::new(xx + ofs_x, yy + ofs_y),
                        char_h,
                        shadow_modulate,
                        flags & text_flags::ADDITIVE != 0,
                    );
                }
                xx += eng.draw_character(font, ch, Point::new(xx, yy), char_h, modulate, flags & text_flags::ADDITIVE != 0);
                max_x = max_x.max(xx);
            }
            yy += char_h;
            i = j;
        }
        eng.utf_process_char(0);
        max_x
    }
    pub fn draw_string_pt<B: UiBackend>(
        &self,
        eng: &mut B,
        font: HFont,
        pos: Point,
        size: Size,
        string: &str,
        color: u32,
        char_h: i32,
        justify: u32,
        flags: u32,
    ) -> i32 {
        self.draw_string(eng, font, pos.x, pos.y, size.w, size.h, string, color, char_h, justify, flags)
    }

    /// `UI_DrawMouseCursor`. The C++ body is `_WIN32`-only (and its fallback
    /// loop re-reads the same item); elsewhere it is a TODO no-op. Here the
    /// fast path is ported for all platforms behind `UiBackend::set_cursor`.
    pub fn draw_mouse_cursor<B: UiBackend>(&self, eng: &mut B) {
        if self.hide_cursor != 0 || self.is_xash_fwgs() {
            return;
        }
        let kind = if self.menu.current_visible
            && self.menu.current_flags & QMF_HASMOUSEFOCUS != 0
            && self.menu.current_flags & QMF_GRAYED != 0
        {
            CursorKind::No
        } else {
            CursorKind::Normal
        };
        eng.set_cursor(kind);
    }

    // ---- background map / menu lifecycle ----

    /// `UI_StartBackGroundMap`: only ever tries once (function-static `first`).
    pub fn start_background_map<B: UiBackend>(&mut self, eng: &mut B) -> bool {
        if !self.background_map_first {
            return false;
        }
        self.background_map_first = false;
        if self.bgmapcount == 0 || eng.cl_is_active() || eng.demo_playback() {
            return false;
        }
        let bgmapid = eng.random_long(0, self.bgmapcount - 1);
        let idx = bound(0, bgmapid, self.bgmaps.len() as i32 - 1).max(0) as usize;
        let name = match self.bgmaps.get(idx) {
            Some(n) => n.clone(),
            None => return false,
        };
        if !eng.file_exists(&format!("maps/{name}.bsp")) {
            return false;
        }
        eng.client_cmd(&format!("map_background {name}\n"));
        true
    }

    /// `UI_CloseMenu`.
    pub fn close_menu<B: UiBackend>(&mut self, eng: &mut B) {
        self.menu.clean();
        eng.clear_button_stack();
        if !self.client.is_active() {
            eng.key_set_dest(KEY_GAME);
        }
    }

    /// `UI_UpdateMenu` (per-frame).
    pub fn update_menu<B: UiBackend>(&mut self, eng: &mut B, fl_time: f32) {
        if self.initialized == 0 {
            return;
        }
        if !self.load_stuff_done {
            eng.load_custom_strings();
            eng.load_script_config();
            self.load_stuff_done = true;
        }
        eng.draw_final_credits();
        if self.next_frame_active {
            eng.main_menu();
            self.next_frame_active = false;
        }
        if self.client.is_active() {
            self.client.update();
            self.real_time = (fl_time * 1000.0) as i32;
            self.framecount += 1;
        }
        if !self.menu.is_active() {
            if self.framecount != 0 {
                self.framecount = 0;
            }
            return;
        }
        self.real_time = (fl_time * 1000.0) as i32;
        self.framecount += 1;
        if !eng.client_in_game() && eng.get_cvar_float("cl_background") != 0.0 {
            return; // don't draw menu while level is loading
        }
        if self.first_draw != 0 {
            if self.start_background_map(eng) {
                return; // loading background, skip the rest this frame
            }
            self.first_draw = 0;
            if self.music_first {
                if !eng.cl_is_active() {
                    eng.play_background_track("gamestartup", "gamestartup");
                }
                self.music_first = false;
            }
        }
        self.draw_mouse_cursor(eng);
        if self.enter_sound > 0.0 && (self.enter_sound as f64) <= eng.time() {
            eng.play_local_sound(UI_SOUND_IN);
            self.enter_sound = -1.0;
        }
        self.menu.update();
    }

    /// `UI_KeyEvent`.
    pub fn key_event(&mut self, key: i32, down: i32) {
        if self.initialized == 0 {
            return;
        }
        if key == K_MOUSE1 {
            self.cursor_down = down != 0;
        }
        let client_active = self.client.is_active();
        let menu_active = self.menu.is_active();
        if client_active && !menu_active {
            if down != 0 {
                self.client.key_down_event(key);
            } else {
                self.client.key_up_event(key);
            }
        }
        if menu_active {
            if down != 0 {
                self.menu.key_down_event(key);
            } else {
                self.menu.key_up_event(key);
            }
        }
    }

    /// `UI_CharEvent`.
    pub fn char_event(&mut self, key: i32) {
        if self.initialized == 0 {
            return;
        }
        let client_active = self.client.is_active();
        let menu_active = self.menu.is_active();
        if client_active && !menu_active {
            self.client.char_event(key);
        }
        if menu_active {
            self.menu.char_event(key);
        }
    }

    /// `UI_MouseMove`. Note the C++ `prevDown` static is never reset to
    /// false once set — preserved here via `prev_cursor_down`.
    pub fn mouse_move<B: UiBackend>(&mut self, eng: &mut B, x: i32, y: i32) {
        if self.initialized == 0 {
            return;
        }
        let client_active = self.client.is_active();
        let menu_active = self.menu.is_active();
        if !client_active && !menu_active {
            return;
        }
        if self.cursor_x == x && self.cursor_y == y {
            return;
        }
        if self.cursor_down {
            if !self.prev_cursor_down {
                self.prev_cursor_down = true;
                self.cursor_dy = 0.0;
            } else if y - self.cursor_y != 0 {
                self.cursor_dy += (y - self.cursor_y) as f32;
            }
        } else {
            self.cursor_dy = 0.0;
        }
        self.cursor_x = x;
        self.cursor_y = y;
        let (sw, sh) = (eng.screen_width() as i32, eng.screen_height() as i32);
        self.mouse_in_rect = if self.cursor_in_rect(1, 1, sw - 1, sh - 1) { 1 } else { 0 };
        self.cursor_x = bound(0, self.cursor_x, sw);
        self.cursor_y = bound(0, self.cursor_y, sh);
        if client_active && !menu_active {
            self.client.mouse_event(x, y);
        }
        if menu_active {
            self.menu.mouse_event(x, y);
        }
    }

    /// `UI_SetActiveMenu`.
    pub fn set_active_menu<B: UiBackend>(&mut self, eng: &mut B, f_active: bool) {
        if self.initialized == 0 {
            return;
        }
        eng.key_clear_states();
        self.framecount = 0;
        if f_active {
            eng.key_set_dest(KEY_MENU);
            self.next_frame_active = true; // main menu opens next UI_UpdateMenu
        } else {
            self.close_menu(eng);
        }
    }

    /// `UI_IsVisible`.
    pub fn is_visible(&self) -> bool {
        self.initialized != 0 && self.menu.is_active()
    }
    pub fn get_cursor_pos(&self) -> (i32, i32) {
        (self.cursor_x, self.cursor_y)
    }
    /// `UI_SetCursorPos` — dead callback in C++ (only sets mouseInRect).
    pub fn set_cursor_pos(&mut self, _x: i32, _y: i32) {
        self.mouse_in_rect = 1;
    }
    /// `UI_ShowCursor`.
    pub fn show_cursor(&mut self, show: i32) {
        self.hide_cursor = if show != 0 { 0 } else { 1 };
    }
    /// `UI_MouseInRect`.
    pub fn mouse_in_rect_value(&self) -> i32 {
        self.mouse_in_rect
    }

    /// `UI_Precache`: shell arrows/splash, then every entry's precache.
    pub fn precache<B: UiBackend>(&self, eng: &mut B, registry: &MenuRegistry) {
        if self.initialized == 0 {
            return;
        }
        for pic in [
            UI_LEFTARROW,
            UI_LEFTARROWFOCUS,
            UI_RIGHTARROW,
            UI_RIGHTARROWFOCUS,
            UI_UPARROW,
            UI_UPARROWFOCUS,
            UI_DOWNARROW,
            UI_DOWNARROWFOCUS,
            "gfx/shell/splash",
        ] {
            eng.pic_load(pic);
        }
        registry.precache_all();
    }

    /// `UI_LoadBackgroundMapList` (static in C++). Digit-first tokens are
    /// skipped (old format). C++ writes past `bgmaps[32]` on the 33rd token
    /// before breaking — here the list is capped safely first.
    pub fn load_background_map_list<B: UiBackend>(&mut self, eng: &mut B) {
        if !eng.file_exists("scripts/chapterbackgrounds.txt") {
            return;
        }
        self.bgmaps.clear();
        self.bgmapcount = 0;
        let text = match eng.load_file_text("scripts/chapterbackgrounds.txt") {
            Some(t) => t,
            None => {
                eng.print_msg("UI_LoadBackgroundMapList: chapterbackgrounds.txt not found\n");
                return;
            }
        };
        for token in tokenize_config(&text) {
            if token.as_bytes().first().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                continue;
            }
            if self.bgmaps.len() >= UI_MAX_BGMAPS {
                break;
            }
            self.bgmaps.push(token.chars().take(79).collect());
            self.bgmapcount = self.bgmaps.len() as i32;
        }
    }

    /// `UI_ApplyCustomColors`: reads `gfx/shell/colors.lst` if present.
    pub fn apply_custom_colors<B: UiBackend>(&mut self, eng: &mut B) {
        let text = match eng.load_file_text("gfx/shell/colors.lst") {
            Some(t) => t,
            None => {
                eng.print_msg("UI_ApplyCustomColors: colors.lst not found\n");
                return;
            }
        };
        let toks = tokenize_config(&text);
        let mut idx = 0usize;
        while idx < toks.len() {
            let key = toks[idx].to_ascii_uppercase();
            idx += 1;
            let which = match key.as_str() {
                "HELP_COLOR" => 0,
                "PROMPT_BG_COLOR" => 1,
                "PROMPT_TEXT_COLOR" => 2,
                "PROMPT_FOCUS_COLOR" => 3,
                "INPUT_TEXT_COLOR" => 4,
                "INPUT_BG_COLOR" => 5,
                "INPUT_FG_COLOR" => 6,
                "CON_TEXT_COLOR" => 7,
                _ => continue,
            };
            let v = parse_color_tokens(&toks, &mut idx);
            match which {
                0 => self.colors.help = v,
                1 => self.colors.prompt_bg = v,
                2 => self.colors.prompt_text = v,
                3 => self.colors.prompt_focus = v,
                4 => self.colors.input_text = v,
                5 => self.colors.input_bg = v,
                6 => self.colors.input_fg = v,
                _ => self.colors.console = v,
            }
        }
        let (r, g, b) = unpack_rgb(self.colors.console);
        eng.set_console_default_color(r, g, b);
    }

    /// `UI_VidInit`. Returns 1 normally, 0 when only the IME was resized.
    pub fn vid_init<B: UiBackend>( &mut self, eng: &mut B, registry: &MenuRegistry, screen_w: f32, screen_h: f32) -> i32 {
        if self.text_input {
            self.menu.input_method_resized();
            return 0;
        }
        self.precache(eng, registry);
        // don't allow narrower than 4:3 — sizes are based on height normally
        if screen_w * 3.0 < screen_h * 4.0 {
            self.scale_x = screen_w / 1024.0;
            self.scale_y = self.scale_x;
            self.y_offset = (((screen_h / 2.0) / self.scale_x) - 384.0) as i32;
        } else {
            self.scale_x = screen_h / 768.0;
            self.scale_y = self.scale_x;
            self.y_offset = 0;
        }
        self.scale_y = self.scale_x; // C++ assigns scaleX = scaleY in both branches
        self.width = (screen_w / self.scale_x) as i32;
        self.cursor_x = (screen_w / 2.0) as i32;
        self.cursor_y = (screen_h / 2.0) as i32;
        self.outline_width = 4;
        self.buttons_draw_width = UI_BUTTONS_WIDTH;
        self.buttons_draw_height = UI_BUTTONS_HEIGHT;
        // (via locals: scale_coords takes &self, fields can't be lent out)
        let mut ow = self.outline_width;
        let mut bw = self.buttons_draw_width;
        let mut bh = self.buttons_draw_height;
        self.scale_coords(None, None, Some(&mut ow), None);
        self.scale_coords(None, None, Some(&mut bw), Some(&mut bh));
        self.outline_width = ow;
        self.buttons_draw_width = bw;
        self.buttons_draw_height = bh;

        self.load_background_map_list(eng);
        eng.load_background();
        eng.load_bmp_buttons();
        eng.vid_init();
        // C++: `static bool calledOnce = true; ... if (!calledOnce) calledOnce = true;`
        // — it therefore always passes true. Preserved verbatim.
        let called_once = true;
        self.menu.vid_init(called_once);
        1
    }

    /// `UI_Init`.
    pub fn init<B: UiBackend>(&mut self, eng: &mut B, registry: &MenuRegistry, menu: &mut CMenu) {
        // FCVAR_ARCHIVE flag is dropped: the trait surface has no flags (dedup).
        eng.cvar_register("ui_showmodels", "0");
        eng.cvar_register("ui_show_window_stack", "0");
        eng.cvar_register("ui_borderclip", "0");
        eng.cvar_register("ui_language", "english");
        eng.cvar_register("menu_mp_firsttime", "1");
        registry.register_commands(eng);
        eng.create_maps_list();
        self.initialized = 1;
        let version = eng.get_cvar_string("host_ver");
        self.is_forked_engine = !version.is_empty();
        menu.game_info = eng.get_game_info();
        self.apply_custom_colors(eng);
        eng.clear_button_stack();
    }

    /// `UI_Shutdown`: unregister commands, free strings, zero the struct.
    /// (C++ function-statics survive memset; here instance fields reset —
    /// see SUMMARY.md NEEDS.)
    pub fn shutdown<B: UiBackend>(&mut self, eng: &mut B, registry: &MenuRegistry) {
        if self.initialized == 0 {
            return;
        }
        registry.remove_commands(eng);
        eng.free_custom_strings();
        *self = Self::default();
    }
}

/// `UI_ParseColor` core: next three tokens via `atoi`, default 255 each,
/// packed with `PackRGB`. Advances `idx` past consumed tokens.
pub fn parse_color_tokens(toks: &[String], idx: &mut usize) -> u32 {
    let mut color = [0xFFi32; 3];
    for slot in color.iter_mut() {
        if *idx >= toks.len() {
            break;
        }
        *slot = atoi_c(&toks[*idx]) as u32 as i32;
        *idx += 1;
    }
    pack_rgb(color[0] as u32, color[1] as u32, color[2] as u32)
}

/// `UI_StartSound` (defined in EngineCallback.cpp upstream; thin forward).
pub fn ui_start_sound<B: UiBackend>(eng: &mut B, sound: &str) {
    eng.start_sound(sound);
}

/// Menu show-function names declared in BaseMenu.h. The functions
/// themselves live in their own menu batches (**dedup**); this list is the
/// linkage inventory so the integrator can wire `MenuRegistry` entries.
pub const MENU_SHOW_NAMES: &[&str] = &[
    "UI_Main_Menu",
    "UI_NewGame_Menu",
    "UI_LoadGame_Menu",
    "UI_SaveGame_Menu",
    "UI_SaveLoad_Menu",
    "UI_MultiPlayer_Menu",
    "UI_Options_Menu",
    "UI_InternetGames_Menu",
    "UI_LanGame_Menu",
    "UI_ServerBrowser_Menu",
    "UI_PlayerSetup_Menu",
    "UI_Controls_Menu",
    "UI_AdvControls_Menu",
    "UI_GameOptions_Menu",
    "UI_CreateGame_Menu",
    "UI_Audio_Menu",
    "UI_Video_Menu",
    "UI_VidOptions_Menu",
    "UI_VidModes_Menu",
    "UI_CustomGame_Menu",
    "UI_Credits_Menu",
    "UI_Touch_Menu",
    "UI_TouchOptions_Menu",
    "UI_TouchButtons_Menu",
    "UI_TouchEdit_Menu",
    "UI_FileDialog_Menu",
    "UI_TouchButtons_GetButtonList",
    "UI_GamePad_Menu",
    "UI_Zoo_Menu",
    "UI_AdvUserOptions_Menu",
    "UI_AdvServerOptions_Menu",
    "UI_InputDevices_Menu",
];

// ============================ главное меню (menus/Main.cpp) ============================

pub mod main_menu {
    use super::*;

    /// `K_ESCAPE` (engine/keydefs.h:24).
    pub const K_ESCAPE: i32 = 27;
    /// `GAME_NORMAL` / `GAME_SINGLEPLAYER_ONLY` / `GAME_MULTIPLAYER_ONLY`
    /// (common/gameinfo.h).
    pub const GAME_NORMAL: i32 = 0;
    pub const GAME_SINGLEPLAYER_ONLY: i32 = 1;
    pub const GAME_MULTIPLAYER_ONLY: i32 = 2;

    /// Пункты главного меню (`CMenuMain`, menus/Main.cpp:249-fe).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MainMenuItem {
        Console,
        ResumeGame,
        Disconnect,
        NewGame,
        HazardCourse,
        SaveRestore,
        Configuration,
        MultiPlayer,
        CustomGame,
        Previews,
        Quit,
        MinimizeBtn,
        QuitButton,
    }

    /// Действие пункта главного меню (семантика `onReleased` из Main.cpp).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MainMenuAction {
        Console,
        ResumeGame,
        DisconnectDialog,
        NewGameMenu,
        HazardCourse,
        HazardCourseDialog,
        SaveLoadMenu,
        LoadGameMenu,
        OptionsMenu,
        MultiPlayerMenu,
        CustomGameMenu,
        Previews,
        QuitDialog,
        Minimize,
    }

    /// Один пункт: имя/подсказка/картинка/коорд/видимость/grayed.
    #[derive(Debug, Clone, PartialEq)]
    pub struct MainMenuEntry {
        pub kind: MainMenuItem,
        pub name: String,
        pub status: String,
        pub pic: i32,
        pub x: i32,
        pub y: i32,
        pub w: i32,
        pub h: i32,
        pub visible: bool,
        pub grayed: bool,
    }

    impl MainMenuEntry {
        pub fn pt(&self) -> Point {
            Point::new(self.x, self.y)
        }
        pub fn size(&self) -> Size {
            Size::new(self.w, self.h)
        }
        pub fn contains(&self, x: i32, y: i32) -> bool {
            self.visible
                && x >= self.x
                && y >= self.y
                && x < self.x + self.w
                && y < self.y + self.h
        }
    }

    fn entry(kind: MainMenuItem, name: &str, status: &str, pic: i32) -> MainMenuEntry {
        MainMenuEntry {
            kind,
            name: name.to_string(),
            status: status.to_string(),
            pic,
            x: 72,
            y: 0,
            w: UI_BUTTONS_WIDTH,
            h: UI_BUTTONS_HEIGHT,
            visible: true,
            grayed: false,
        }
    }

    /// Бэкенд главного меню: EngFuncs-подмножество из Main.cpp поверх
    /// [`UiBackend`]. Дефолты no-op/0 — интегратор линкует реальные
    /// `EngFuncs::*` (W3-B135) и `UI_*_Menu` (свои батчи).
    pub trait MainMenuBackend: UiBackend {
        /// Живой `CL_IsActive()` (ClientInGame && !cl_background).
        /// Отдельное имя — `UiBackend::cl_is_active` уже есть у базы.
        fn cl_active_live(&self) -> bool {
            UiBackend::cl_is_active(self)
        }
        fn localize(&self, s: &str) -> String {
            s.to_string()
        }
        fn get_cvar_float_named(&self, _name: &str) -> f32 {
            0.0
        }
        fn cvar_set_value(&mut self, _name: &str, _v: f32) {}
        fn host_end_game(&mut self, _msg: &str) {}
        fn play_background_track_stop(&mut self) {}
        fn check_game_dll(&self) -> bool {
            false
        }
        fn shell_execute_url(&mut self, _url: &str) {}
        fn preview_url(&self) -> String {
            String::new()
        }
        fn close_menu(&mut self) {}
        fn set_active_menu(&mut self, _active: bool) {}
        fn key_set_dest_menu(&mut self, _dest: i32) {}
        fn show_menu(&mut self, _name: &str) {}
    }

    /// Recording-бекенд для тестов draw/key главного меню.
    #[derive(Debug, Default)]
    pub struct RecordingMainMenuBackend {
        pub host_allow_changegame: f32,
        pub cvars: Vec<(String, f32)>,
        pub cmds: Vec<String>,
        pub commands: Vec<String>,
        pub close_menu_calls: usize,
        pub shows: Vec<String>,
        pub draw_pics: Vec<(String, i32, i32, i32, i32)>,
        pub draw_strings: Vec<String>,
        pub game_dll: bool,
        pub active: bool,
    }

    impl FontBackend for RecordingMainMenuBackend {}
    impl UiBackend for RecordingMainMenuBackend {
        fn pic_draw(&mut self, x: i32, y: i32, w: i32, h: i32) {
            self.draw_pics.push((String::new(), x, y, w, h));
        }
        fn cl_is_active(&self) -> bool {
            self.active
        }
        fn client_cmd(&mut self, c: &str) {
            self.cmds.push(c.to_string());
        }
        fn get_cvar_float(&self, name: &str) -> f32 {
            if name == "host_allow_changegame" {
                self.host_allow_changegame
            } else {
                0.0
            }
        }
        fn shell_execute(&mut self, u: &str) {
            self.shows.push(u.to_string());
        }
    }
    impl MainMenuBackend for RecordingMainMenuBackend {
        fn cl_active_live(&self) -> bool {
            self.active
        }
        fn cvar_set_value(&mut self, n: &str, v: f32) {
            self.cvars.push((n.to_string(), v));
        }
        fn check_game_dll(&self) -> bool {
            self.game_dll
        }
        fn shell_execute_url(&mut self, u: &str) {
            self.shows.push(u.to_string());
        }
        fn close_menu(&mut self) {
            self.close_menu_calls += 1;
        }
        fn show_menu(&mut self, n: &str) {
            self.commands.push(n.to_string());
            self.shows.push(n.to_string());
        }
    }

    /// Фасад главного меню: `_Init`/`_VidInit`/`Draw`/`KeyDown` из
    /// menus/Main.cpp (CMenuMain), без CMenuFramework/PicButton-батчей.
    pub struct MainMenu {
        pub items: Vec<MainMenuEntry>,
        pub b_train_map: bool,
        pub b_custom_game: bool,
        pub dialog_visible: bool,
        pub dialog_message: String,
        pub dialog_positive: Option<String>,
        pub cl_active: bool,
    }

    impl MainMenu {
        /// `_Init` (Main.cpp:177-303): trainmap/customgame-флаги,
        /// имена/картинки, grayed по gamemode и CheckGameDll.
        pub fn new<B: MainMenuBackend>(gi: &GameInfo, eng: &mut B) -> Self {
            let b_train_map = !gi.trainmap.is_empty()
                && gi.trainmap.to_ascii_lowercase() != gi.startmap.to_ascii_lowercase();
            let b_custom_game = eng.get_cvar_float_named("host_allow_changegame") != 0.0;
            let l = |s: &str| eng.localize(s);
            let mut items = vec![
                entry(MainMenuItem::Console, &l("GameUI_Console"), &l("Show console"), PC_CONSOLE),
                entry(MainMenuItem::ResumeGame, &l("GameUI_GameMenu_ResumeGame"), &l("StringsList_188"), PC_RESUME_GAME),
                entry(MainMenuItem::Disconnect, &l("GameUI_GameMenu_Disconnect"), &l("Disconnect from server"), PC_DISCONNECT),
                entry(MainMenuItem::NewGame, &l("GameUI_NewGame"), &l("StringsList_189"), PC_NEW_GAME),
                entry(MainMenuItem::HazardCourse, &l("GameUI_TrainingRoom"), &l("StringsList_190"), PC_HAZARD_COURSE),
                entry(MainMenuItem::SaveRestore, &l("GameUI_LoadGame"), &l("StringsList_191"), PC_LOAD_GAME),
                entry(MainMenuItem::Configuration, &l("GameUI_Options"), &l("StringsList_193"), PC_CONFIG),
                entry(MainMenuItem::MultiPlayer, &l("GameUI_Multiplayer"), &l("StringsList_198"), PC_MULTIPLAYER),
                entry(MainMenuItem::CustomGame, &l("GameUI_ChangeGame"), &l("StringsList_530"), PC_CUSTOM_GAME),
                entry(MainMenuItem::Previews, &l("Previews"), &l("StringsList_400"), PC_PREVIEWS),
                entry(MainMenuItem::Quit, &l("GameUI_GameMenu_Quit"), &l("StringsList_236"), PC_QUIT),
                entry(MainMenuItem::MinimizeBtn, "", "", -1),
                entry(MainMenuItem::QuitButton, "", "", -1),
            ];
            let set_grayed = |items: &mut Vec<MainMenuEntry>, k: MainMenuItem, v: bool| {
                if let Some(e) = items.iter_mut().find(|e| e.kind == k) {
                    e.grayed = v;
                }
            };
            if gi.gamemode == GAME_MULTIPLAYER_ONLY || gi.startmap.is_empty() {
                set_grayed(&mut items, MainMenuItem::NewGame, true);
            }
            if gi.gamemode == GAME_SINGLEPLAYER_ONLY {
                set_grayed(&mut items, MainMenuItem::MultiPlayer, true);
            }
            if gi.gamemode == GAME_MULTIPLAYER_ONLY {
                set_grayed(&mut items, MainMenuItem::SaveRestore, true);
                set_grayed(&mut items, MainMenuItem::HazardCourse, true);
            }
            if !eng.check_game_dll() {
                set_grayed(&mut items, MainMenuItem::SaveRestore, true);
                set_grayed(&mut items, MainMenuItem::HazardCourse, true);
                set_grayed(&mut items, MainMenuItem::NewGame, true);
            }
            Self {
                items,
                b_train_map,
                b_custom_game,
                dialog_visible: false,
                dialog_message: String::new(),
                dialog_positive: None,
                cl_active: false,
            }
        }

        pub fn item(&self, kind: MainMenuItem) -> &MainMenuEntry {
            self.items.iter().find(|e| e.kind == kind).expect("main menu item")
        }
        fn item_mut(&mut self, kind: MainMenuItem) -> &mut MainMenuEntry {
            self.items.iter_mut().find(|e| e.kind == kind).expect("main menu item")
        }

        /// `_VidInit` (Main.cpp:310-364): visibility resume/disconnect
        /// по CL_IsActive, playerIntroduce-ветки нет (нет PlayerModelView),
        /// координаты x=72, saveRestore-текст/картинка по cl_active.
        pub fn vid_init<B: MainMenuBackend>(
            &mut self,
            eng: &mut B,
            cl_active: bool,
            _screen_w: f32,
            screen_h: f32,
            _scale_x: f32,
            _scale_y: f32,
        ) {
            self.cl_active = cl_active;
            self.item_mut(MainMenuItem::ResumeGame).visible = cl_active;
            self.item_mut(MainMenuItem::Disconnect).visible = cl_active;
            let dev = eng.get_cvar_float_named("developer") != 0.0;
            self.item_mut(MainMenuItem::Console).visible = dev;
            let train = self.b_train_map;
            let custom = self.b_custom_game;
            macro_rules! sety {
                ($k:expr, $v:expr) => {{
                    if let Some(e) = self.items.iter_mut().find(|e| e.kind == $k) {
                        e.y = $v;
                    }
                }};
            }
            sety!(MainMenuItem::Console, if cl_active { 130 } else { 230 });
            sety!(MainMenuItem::ResumeGame, 230);
            sety!(MainMenuItem::Disconnect, 180);
            sety!(MainMenuItem::NewGame, 280);
            sety!(MainMenuItem::HazardCourse, 330);
            {
                let name = if cl_active { Some(eng.localize("Save\\Load Game")) } else { None };
                let status = if cl_active { Some(eng.localize("StringsList_192")) } else { None };
                let e = self.item_mut(MainMenuItem::SaveRestore);
                if let Some(n) = name { e.name = n; }
                if let Some(s) = status { e.status = s; }
                if cl_active { e.pic = PC_SAVE_LOAD_GAME; }
                e.y = if train { 380 } else { 330 };
            }
            sety!(MainMenuItem::Configuration, if train { 430 } else { 380 });
            sety!(MainMenuItem::MultiPlayer, if train { 480 } else { 430 });
            sety!(MainMenuItem::CustomGame, if train { 530 } else { 480 });
            let previews_y = if custom {
                if train { 580 } else { 530 }
            } else if train { 530 } else { 480 };
            sety!(MainMenuItem::Previews, previews_y);
            if eng.preview_url().len() <= 3 {
                self.item_mut(MainMenuItem::Previews).grayed = true;
            }
            let quit_y = if custom {
                if train { 630 } else { 580 }
            } else if train { 580 } else { 530 };
            sety!(MainMenuItem::Quit, quit_y);
            let _ = screen_h;
        }

        /// `draw`: background-баннер и пункты (картинка + имя в UiStatic
        /// вызывающего — PIC через eng: `pic_load(#btns_<pic>.bmp)` ->
        /// `pic_set` -> `pic_draw`; id==0 (файл не найден/не декодился)
        /// пропускается, как `UiStatic::draw_pic` при failed load).
        pub fn draw<B: MainMenuBackend>(&self, eng: &mut B) {
            for e in &self.items {
                if !e.visible {
                    continue;
                }
                if e.pic >= 0 {
                    let name = format!("#btns_{}.bmp", e.pic);
                    let hp = eng.pic_load(&name);
                    if hp != 0 {
                        eng.pic_set(hp, 255, 255, 255, 255);
                        eng.pic_draw(e.x, e.y, e.w, e.h);
                    }
                }
            }
        }

        /// Хит-тест мыши (следующий после background/banner).
        pub fn item_at(&self, x: i32, y: i32) -> Option<MainMenuItem> {
            self.items.iter().find(|e| e.contains(x, y)).map(|e| e.kind)
        }

        /// `mouse_move`: вернуть пункт под курсором.
        pub fn mouse_move(&self, x: i32, y: i32) -> Option<MainMenuItem> {
            self.item_at(x, y)
        }

        fn action_for(&self, kind: MainMenuItem) -> MainMenuAction {
            match kind {
                MainMenuItem::Console => MainMenuAction::Console,
                MainMenuItem::ResumeGame => MainMenuAction::ResumeGame,
                MainMenuItem::Disconnect => MainMenuAction::DisconnectDialog,
                MainMenuItem::NewGame => MainMenuAction::NewGameMenu,
                MainMenuItem::HazardCourse => {
                    if self.cl_active {
                        MainMenuAction::HazardCourseDialog
                    } else {
                        MainMenuAction::HazardCourse
                    }
                }
                MainMenuItem::SaveRestore => {
                    if self.cl_active {
                        MainMenuAction::SaveLoadMenu
                    } else {
                        MainMenuAction::LoadGameMenu
                    }
                }
                MainMenuItem::Configuration => MainMenuAction::OptionsMenu,
                MainMenuItem::MultiPlayer => MainMenuAction::MultiPlayerMenu,
                MainMenuItem::CustomGame => MainMenuAction::CustomGameMenu,
                MainMenuItem::Previews => MainMenuAction::Previews,
                MainMenuItem::Quit | MainMenuItem::QuitButton => MainMenuAction::QuitDialog,
                MainMenuItem::MinimizeBtn => MainMenuAction::Minimize,
            }
        }

        /// Активация видимого не-grayed пункта (семантика onReleased).
        pub fn activate<B: MainMenuBackend>(
            &mut self,
            eng: &mut B,
            kind: MainMenuItem,
        ) -> Option<MainMenuAction> {
            let e = self.item(kind);
            if !e.visible || e.grayed {
                return None;
            }
            let action = self.action_for(kind);
            match action {
                MainMenuAction::Console => {
                    eng.set_active_menu(false);
                    eng.key_set_dest_menu(KEY_CONSOLE);
                }
                MainMenuAction::ResumeGame => eng.close_menu(),
                MainMenuAction::DisconnectDialog => self.disconnect_dialog(eng),
                MainMenuAction::NewGameMenu => eng.show_menu("UI_NewGame_Menu"),
                MainMenuAction::HazardCourse => self.hazard_course_cb(eng),
                MainMenuAction::HazardCourseDialog => {
                    self.dialog_positive = Some("__hazard__".to_string());
                    self.dialog_message = eng.localize("StringsList_234");
                    self.dialog_visible = true;
                }
                MainMenuAction::SaveLoadMenu => eng.show_menu("UI_SaveLoad_Menu"),
                MainMenuAction::LoadGameMenu => eng.show_menu("UI_LoadGame_Menu"),
                MainMenuAction::OptionsMenu => eng.show_menu("UI_Options_Menu"),
                MainMenuAction::MultiPlayerMenu => eng.show_menu("UI_MultiPlayer_Menu"),
                MainMenuAction::CustomGameMenu => eng.show_menu("UI_CustomGame_Menu"),
                MainMenuAction::Previews => {
                    let url = eng.preview_url();
                    if !url.is_empty() {
                        eng.shell_execute_url(&url);
                    }
                }
                MainMenuAction::QuitDialog => self.quit_dialog(eng),
                MainMenuAction::Minimize => eng.client_cmd("minimize\n"),
            }
            Some(action)
        }

        /// `QuitDialog` (Main.cpp:107-116).
        pub fn quit_dialog<B: MainMenuBackend>(&mut self, eng: &mut B) {
            let msg = if eng.cl_active_live()
                && eng.get_cvar_float_named("host_serverstate") != 0.0
                && eng.get_cvar_float_named("maxplayers") == 1.0
            {
                "StringsList_235"
            } else {
                "StringsList_236"
            };
            self.dialog_message = eng.localize(msg);
            self.dialog_positive = Some("quit\n".to_string());
            self.dialog_visible = true;
        }

        /// `DisconnectDialogCb` (Main.cpp:118-123).
        pub fn disconnect_dialog<B: MainMenuBackend>(&mut self, eng: &mut B) {
            self.dialog_positive = Some(
                "cmd disconnect;endgame disconnect;wait;wait;wait;menu_options;menu_main\n".to_string(),
            );
            self.dialog_message = eng.localize("Really disconnect?");
            self.dialog_visible = true;
        }

        pub fn quit_dialog_visible(&self) -> bool {
            self.dialog_visible
        }

        /// Подтверждение YesNo-диалога: positive=true → команда/действие.
        pub fn confirm_yes_no<B: MainMenuBackend>(&mut self, eng: &mut B, positive: bool) {
            self.dialog_visible = false;
            if !positive {
                self.dialog_positive = None;
                return;
            }
            match self.dialog_positive.take().as_deref() {
                Some("__hazard__") => self.hazard_course_cb(eng),
                Some(cmd) => eng.client_cmd(cmd),
                None => {}
            }
        }

        /// `HazardCourseCb` (Main.cpp:160-175).
        pub fn hazard_course_cb<B: MainMenuBackend>(&mut self, eng: &mut B) {
            if eng.get_cvar_float_named("host_serverstate") != 0.0
                && eng.get_cvar_float_named("maxplayers") > 1.0
            {
                eng.host_end_game(&eng.localize("end of the game"));
            }
            eng.cvar_set_value("skill", 1.0);
            eng.cvar_set_value("deathmatch", 0.0);
            eng.cvar_set_value("teamplay", 0.0);
            eng.cvar_set_value("pausable", 1.0);
            eng.cvar_set_value("coop", 0.0);
            eng.cvar_set_value("maxplayers", 1.0);
            eng.play_background_track_stop();
            eng.client_cmd("hazardcourse\n");
        }

        /// `KeyDown` (Main.cpp:137-153): Escape → close (в игре) или
        /// quit-диалог (вне игры); иначе false (Framework не наш батч).
        pub fn key_down<B: MainMenuBackend>(&mut self, eng: &mut B, key: i32) -> bool {
            if key == K_ESCAPE {
                if eng.cl_active_live() {
                    // CL_IsActive() в C уже включает !cl_background;
                    // здесь cl_active — кэш UiStatic, eng.cl_is_active
                    // — живой запрос. В игре Escape закрывает меню,
                    // если диалог не видим.
                    if !self.dialog_visible {
                        eng.close_menu();
                    }
                } else {
                    self.quit_dialog(eng);
                }
                return true;
            }
            if key == K_MOUSE1 {
                return true; // клик обрабатывает mouse-callback; клавиша поглощена
            }
            false
        }

        /// Клик мыши по пункту (`MouseUp`/release PicButton).
        pub fn mouse_up<B: MainMenuBackend>(
            &mut self,
            eng: &mut B,
            x: i32,
            y: i32,
        ) -> Option<MainMenuAction> {
            let kind = self.item_at(x, y)?;
            self.activate(eng, kind)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    #[derive(Default)]
    struct Mock {
        files: HashMap<String, String>,
        missing_files: Vec<String>,
        cvar_floats: HashMap<String, f32>,
        cvar_strings: HashMap<String, String>,
        sw: f32,
        sh: f32,
        time_val: f64,
        in_game: bool,
        cl_active: bool,
        demo: bool,
        pic_ok: bool,
        random_value: i32,
        game_info: GameInfo,
        // records
        loaded_pics: Vec<String>,
        pic_modes: Vec<&'static str>,
        fills: Vec<(i32, i32, i32, i32)>,
        drawn: Vec<(i32, i32, i32, u32)>, // ch, x, y, color
        sounds: Vec<String>,
        bg_tracks: Vec<(String, String)>,
        cmds: Vec<String>,
        shell: Vec<String>,
        prints: Vec<String>,
        dests: Vec<i32>,
        cursor: Option<CursorKind>,
        console_rgb: Option<(i32, i32, i32)>,
        added_cmds: Vec<String>,
        removed_cmds: Vec<String>,
        registered_cvars: Vec<(String, String)>,
        counts: HashMap<&'static str, u32>,
    }
    impl Mock {
        fn new() -> Self {
            Self { sw: 800.0, sh: 600.0, pic_ok: true, ..Default::default() }
        }
        fn bump(&mut self, k: &'static str) {
            *self.counts.entry(k).or_default() += 1;
        }
        fn count(&self, k: &str) -> u32 {
            self.counts.get(k).copied().unwrap_or(0)
        }
        fn drawn_text(&self) -> String {
            self.drawn.iter().filter_map(|(c, _, _, _)| char::from_u32(*c as u32)).collect()
        }
    }
    impl FontBackend for Mock {
        fn vid_init(&mut self) {
            self.bump("font_vid_init");
        }
        fn ellipsis_wide(&mut self, _f: HFont) -> i32 {
            15 // 3 dots at charH=10 in these tests
        }
        fn char_width_scaled(&mut self, _f: HFont, _ch: i32, char_h: i32) -> i32 {
            char_h / 2
        }
        fn draw_character(&mut self, _f: HFont, ch: i32, pt: Point, _h: i32, color: u32, _a: bool) -> i32 {
            self.drawn.push((ch, pt.x, pt.y, color));
            _h / 2
        }
        fn utf_process_char(&mut self, byte: u8) -> i32 {
            if byte == 0 || byte >= 0x80 {
                0
            } else {
                byte as i32
            }
        }
    }
    impl UiBackend for Mock {
        fn screen_width(&self) -> f32 {
            self.sw
        }
        fn screen_height(&self) -> f32 {
            self.sh
        }
        fn time(&self) -> f64 {
            self.time_val
        }
        fn pic_load(&mut self, name: &str) -> HImage {
            self.loaded_pics.push(name.to_string());
            if self.pic_ok {
                1
            } else {
                0
            }
        }
        fn pic_draw(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {
            self.pic_modes.push("normal");
        }
        fn pic_draw_trans(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {
            self.pic_modes.push("trans");
        }
        fn pic_draw_additive(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {
            self.pic_modes.push("additive");
        }
        fn pic_draw_holes(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {
            self.pic_modes.push("holes");
        }
        fn fill_rgba(&mut self, x: i32, y: i32, w: i32, h: i32, _r: i32, _g: i32, _b: i32, _a: i32) {
            self.fills.push((x, y, w, h));
        }
        fn play_local_sound(&mut self, n: &str) {
            self.sounds.push(n.to_string());
        }
        fn play_background_track(&mut self, a: &str, b: &str) {
            self.bg_tracks.push((a.into(), b.into()));
        }
        fn client_cmd(&mut self, c: &str) {
            self.cmds.push(c.to_string());
        }
        fn print_msg(&mut self, m: &str) {
            self.prints.push(m.to_string());
        }
        fn shell_execute(&mut self, u: &str) {
            self.shell.push(u.to_string());
        }
        fn set_cursor(&mut self, k: CursorKind) {
            self.cursor = Some(k);
        }
        fn set_console_default_color(&mut self, r: i32, g: i32, b: i32) {
            self.console_rgb = Some((r, g, b));
        }
        fn random_long(&mut self, _mn: i32, _mx: i32) -> i32 {
            self.random_value
        }
        fn client_in_game(&self) -> bool {
            self.in_game
        }
        fn cl_is_active(&self) -> bool {
            self.cl_active
        }
        fn demo_playback(&self) -> bool {
            self.demo
        }
        fn get_cvar_float(&self, n: &str) -> f32 {
            self.cvar_floats.get(n).copied().unwrap_or(0.0)
        }
        fn get_cvar_string(&self, n: &str) -> String {
            self.cvar_strings.get(n).cloned().unwrap_or_default()
        }
        fn get_game_info(&self) -> GameInfo {
            self.game_info.clone()
        }
        fn cvar_register(&mut self, n: &str, v: &str) {
            self.registered_cvars.push((n.into(), v.into()));
        }
        fn cmd_add_command(&mut self, n: &str) {
            self.added_cmds.push(n.into());
        }
        fn cmd_remove_command(&mut self, n: &str) {
            self.removed_cmds.push(n.into());
        }
        fn create_maps_list(&mut self) {
            self.bump("create_maps_list");
        }
        fn key_set_dest(&mut self, d: i32) {
            self.dests.push(d);
        }
        fn key_clear_states(&mut self) {
            self.bump("key_clear");
        }
        fn file_exists(&self, p: &str) -> bool {
            self.files.contains_key(p)
        }
        fn load_file_text(&self, p: &str) -> Option<String> {
            if self.missing_files.iter().any(|m| m == p) {
                None
            } else {
                self.files.get(p).cloned()
            }
        }
        fn main_menu(&mut self) {
            self.bump("main_menu");
        }
        fn load_background(&mut self) {
            self.bump("load_background");
        }
        fn load_bmp_buttons(&mut self) {
            self.bump("load_bmp_buttons");
        }
        fn clear_button_stack(&mut self) {
            self.bump("clear_button_stack");
        }
        fn load_custom_strings(&mut self) {
            self.bump("load_custom_strings");
        }
        fn free_custom_strings(&mut self) {
            self.bump("free_custom_strings");
        }
        fn load_script_config(&mut self) {
            self.bump("load_script_config");
        }
        fn draw_final_credits(&mut self) {
            self.bump("draw_final_credits");
        }
    }

    fn initialized() -> UiStatic {
        let mut st = UiStatic::new();
        st.initialized = 1;
        st.scale_x = 1.0;
        st.scale_y = 1.0;
        st.outline_width = 4;
        st
    }

    #[test]
    fn scale_and_cursor_in_rect() {
        let mut st = initialized();
        st.scale_x = 1.5;
        st.scale_y = 2.0;
        let (mut x, mut y, mut w, mut h) = (10, 10, 20, 20);
        st.scale_rect(&mut x, &mut y, &mut w, &mut h);
        assert_eq!((x, y, w, h), (15, 20, 30, 40));
        // pointer-style overload with Nones
        let mut only_w = 10;
        st.scale_coords(None, None, Some(&mut only_w), None);
        assert_eq!(only_w, 15);
        assert_eq!(Point::new(10, 10).scale(1.5, 2.0), Point::new(15, 20));
        assert_eq!(Size::new(10, 10).scale(st.scale_x, st.scale_y), Size::new(15, 20));
        st.cursor_x = 5;
        st.cursor_y = 5;
        assert!(st.cursor_in_rect(5, 5, 0, 0)); // inclusive
        assert!(st.cursor_in_rect(0, 0, 5, 5));
        assert!(!st.cursor_in_rect(6, 0, 5, 5));
        assert!(!st.cursor_in_rect(0, 6, 5, 5));
        assert_eq!(dlg_x(&UiStatic { width: 1024, ..UiStatic::default() }), 0);
    }

    #[test]
    fn alpha_factor_clamped() {
        let mut st = UiStatic::new();
        st.enable_alpha_factor(2.0);
        assert!(st.enable_alpha_factor && st.alpha_factor == 1.0);
        st.enable_alpha_factor(-0.5);
        assert_eq!(st.alpha_factor, 0.0);
        st.enable_alpha_factor(0.25);
        st.disable_alpha_factor();
        assert!(!st.enable_alpha_factor);
    }

    #[test]
    fn draw_pic_modes_and_alpha_fallthrough() {
        let mut st = initialized();
        let mut eng = Mock::new();
        st.draw_pic(&mut eng, 0, 0, 10, 10, 0xFF112233, "p", DrawNormal);
        st.draw_pic(&mut eng, 0, 0, 10, 10, 0xFF112233, "p", DrawAdditive);
        st.draw_pic(&mut eng, 0, 0, 10, 10, 0xFF112233, "p", DrawHoles);
        assert_eq!(eng.pic_modes, ["normal", "additive", "holes"]);
        st.enable_alpha_factor(0.5);
        st.draw_pic(&mut eng, 0, 0, 10, 10, 0xFF112233, "p", DrawNormal);
        assert_eq!(eng.pic_modes.last(), Some(&"trans")); // fallthrough
        eng.pic_ok = false;
        let n = eng.pic_modes.len();
        st.draw_pic(&mut eng, 0, 0, 10, 10, 0xFF112233, "missing", DrawNormal);
        assert_eq!(eng.pic_modes.len(), n); // load failure: no draw
    }

    #[test]
    fn draw_rectangle_ext_edges() {
        let mut st = initialized();
        st.outline_width = 3;
        let mut eng = Mock::new();
        st.draw_rectangle_ext(&mut eng, 10, 10, 20, 30, 0xFFFFFFFF, 0, QM_ALL_EDGES);
        assert_eq!(
            eng.fills,
            [
                (7, 7, 3, 36),    // left
                (30, 7, 3, 36),   // right
                (10, 7, 20, 3),   // top
                (10, 40, 20, 3),  // bottom
            ]
        );
        eng.fills.clear();
        st.draw_rectangle_ext(&mut eng, 10, 10, 20, 30, 0xFFFFFFFF, 1, QM_TOP);
        assert_eq!(eng.fills, [(10, 9, 20, 1)]); // explicit width wins over global
    }

    #[test]
    fn draw_string_empty_and_simple() {
        let st = initialized();
        let mut eng = Mock::new();
        assert_eq!(st.draw_string(&mut eng, 1, 5, 7, 100, 10, "", 0xFFFFFFFF, 10, QM_TOP | QM_LEFT, 0), 5);
        let end = st.draw_string(&mut eng, 1, 5, 7, 100, 10, "abc", 0xFFFFFFFF, 10, QM_TOP | QM_LEFT, 0);
        assert_eq!(end, 5 + 15); // 3 * (10/2)
        assert_eq!(eng.drawn_text(), "abc");
    }

    #[test]
    fn draw_string_word_wrap() {
        let st = initialized();
        let mut eng = Mock::new();
        // charW=5, w=26: "aa bb" fits (25), "cc" wraps to line 2
        let end = st.draw_string(&mut eng, 1, 0, 0, 26, 100, "aa bb cc", 0xFFFFFFFF, 10, QM_TOP | QM_LEFT, 0);
        assert_eq!(end, 25);
        assert_eq!(eng.drawn_text(), "aa bbcc");
        let second_line_y: Vec<i32> = eng.drawn.iter().filter(|(c, _, _, _)| *c == 'c' as i32).map(|d| d.2).collect();
        assert_eq!(second_line_y, [10, 10]);
    }

    #[test]
    fn draw_string_ellipsis_giveup() {
        let st = initialized();
        let mut eng = Mock::new();
        // h == charH: no room for a second line -> cut at width, no "..." fits (save_j stays 0)
        let end = st.draw_string(&mut eng, 1, 0, 0, 20, 10, "abcdefgh", 0xFFFFFFFF, 10, QM_TOP | QM_LEFT, 0);
        assert_eq!(end, 20);
        assert_eq!(eng.drawn_text(), "abcd");
    }

    #[test]
    fn draw_string_ellipsis_dots_appended() {
        let st = initialized();
        let mut eng = Mock::new();
        // charW=5, ellipsis=15, w=34, h==charH: the saved position freezes at
        // 'd' (15+15<34; at 'e' 20+15 !< 34), so 'g' overflow cuts back to
        // "abc" + "..." and gives up — exactly the C++ save_j logic.
        let end = st.draw_string(&mut eng, 1, 0, 0, 34, 10, "abcdefgh", 0xFFFFFFFF, 10, QM_TOP | QM_LEFT, 0);
        assert_eq!(eng.drawn_text(), "abc...");
        assert_eq!(end, 30); // 3 chars + 3 dots drawn at 5px each
    }

    #[test]
    fn draw_string_colors_and_shadow() {
        let st = initialized();
        let mut eng = Mock::new();
        // ^1 -> table[1] with alpha of base color 0x80..
        st.draw_string(&mut eng, 1, 0, 0, 100, 10, "^1A^7B", 0x80112233, 16, QM_TOP | QM_LEFT, 0);
        let cols: Vec<u32> = eng.drawn.iter().map(|d| d.3).collect();
        assert_eq!(cols, [pack_alpha(0xFFFF0000, 0x80), 0x80112233]);
        eng.drawn.clear();
        // FORCECOL: ^1 ignored, base colour kept
        st.draw_string(&mut eng, 1, 0, 0, 100, 10, "^1A", 0xFF112233, 16, QM_TOP | QM_LEFT, text_flags::FORCECOL);
        assert_eq!(eng.drawn[0].3, 0xFF112233);
        eng.drawn.clear();
        // shadow: drawn first at +charH/8 offset with black-pack colour
        st.draw_string(&mut eng, 1, 10, 20, 100, 10, "A", 0xFF112233, 16, QM_TOP | QM_LEFT, text_flags::SHADOW);
        assert_eq!(eng.drawn.len(), 2);
        let shadow = pack_alpha(UI_COLOR_BLACK, 0xFF);
        assert_eq!(eng.drawn[0], ('A' as i32, 12, 22, shadow));
        assert_eq!(eng.drawn[1], ('A' as i32, 10, 20, 0xFF112233));
    }

    #[test]
    fn draw_string_center_and_right() {
        let st = initialized();
        let mut eng = Mock::new();
        // "ab" = 10px in w=110 at x=10: center xx=10+(110-10)/2=60
        let end = st.draw_string(&mut eng, 1, 10, 0, 110, 10, "ab", 0xFFFFFFFF, 10, QM_TOP, 0);
        assert_eq!(eng.drawn[0].1, 60);
        assert_eq!(end, 70);
        eng.drawn.clear();
        let end = st.draw_string(&mut eng, 1, 10, 0, 110, 10, "ab", 0xFFFFFFFF, 10, QM_TOP | QM_RIGHT, 0);
        assert_eq!(eng.drawn[0].1, 110);
        assert_eq!(end, 120);
    }

    #[test]
    fn extract_extension_cases() {
        assert_eq!(com_extract_extension("map.bsp"), "bsp");
        assert_eq!(com_extract_extension("noext"), "noext");
        assert_eq!(com_extract_extension("a.b.c"), "c");
        assert_eq!(com_extract_extension(""), "");
        assert_eq!(com_extract_extension("."), "");
        assert_eq!(com_extract_extension("trail."), "");
    }

    #[test]
    fn mouse_move_dy_and_clamp() {
        let mut st = initialized();
        st.menu.add();
        let mut eng = Mock::new(); // 800x600
        st.key_event(K_MOUSE1, 1);
        assert!(st.cursor_down);
        st.mouse_move(&mut eng, 10, 10);
        assert_eq!(st.cursor_dy, 0.0); // first down move resets
        st.mouse_move(&mut eng, 10, 20);
        assert_eq!(st.cursor_dy, 10.0);
        st.mouse_move(&mut eng, 10, 15);
        assert_eq!(st.cursor_dy, 5.0);
        // same coords: early return, stacks not notified again
        let before = st.menu.mouse_events;
        st.mouse_move(&mut eng, 10, 15);
        assert_eq!(st.menu.mouse_events, before);
        // out of bounds: dy accumulates, pos clamped, mouseInRect false (checked pre-clamp)
        st.mouse_move(&mut eng, 900, -5);
        assert_eq!(st.cursor_dy, -15.0);
        assert_eq!(st.get_cursor_pos(), (800, 0));
        assert_eq!(st.mouse_in_rect_value(), 0);
        // button released: dy cleared on next move
        st.key_event(K_MOUSE1, 0);
        st.mouse_move(&mut eng, 100, 100);
        assert_eq!(st.cursor_dy, 0.0);
        assert_eq!(st.mouse_in_rect_value(), 1);
    }

    #[test]
    fn key_and_char_routing() {
        let mut st = initialized();
        st.client.add();
        st.key_event(65, 1);
        st.key_event(65, 0);
        st.char_event(65);
        assert_eq!((st.client.key_downs, st.client.key_ups, st.client.chars), (1, 1, 1));
        assert_eq!(st.menu.key_downs, 0); // client-only while menu inactive
        st.menu.add();
        st.key_event(66, 1);
        st.char_event(66);
        assert_eq!(st.menu.key_downs, 1);
        assert_eq!(st.client.key_downs, 1); // not routed to client when menu active
        assert_eq!(st.client.chars, 1);
        // uninitialized: nothing happens
        let mut dead = UiStatic::new();
        dead.menu.add();
        dead.key_event(K_MOUSE1, 1);
        assert!(!dead.cursor_down);
        assert_eq!(dead.menu.key_downs, 0);
    }

    #[test]
    fn start_background_map_once() {
        let mut st = initialized();
        st.bgmaps = vec!["map_a".into(), "map_b".into()];
        st.bgmapcount = 2;
        let mut eng = Mock::new();
        eng.random_value = 1;
        eng.files.insert("maps/map_b.bsp".into(), String::new());
        assert!(st.start_background_map(&mut eng));
        assert_eq!(eng.cmds, ["map_background map_b\n"]);
        assert!(!st.start_background_map(&mut eng)); // static `first` consumed
        // missing bsp file -> false, still consumed
        let mut st2 = initialized();
        st2.bgmaps = vec!["gone".into()];
        st2.bgmapcount = 1;
        let mut eng2 = Mock::new();
        assert!(!st2.start_background_map(&mut eng2));
        assert!(eng2.cmds.is_empty());
        // client already in game -> false
        let mut st3 = initialized();
        st3.bgmaps = vec!["m".into()];
        st3.bgmapcount = 1;
        let mut eng3 = Mock::new();
        eng3.cl_active = true;
        assert!(!st3.start_background_map(&mut eng3));
    }

    #[test]
    fn update_menu_flow() {
        let mut st = initialized();
        st.menu.add();
        st.first_draw = 1;
        st.enter_sound = 0.5;
        let mut eng = Mock::new();
        eng.time_val = 1.0;
        eng.in_game = true;
        st.update_menu(&mut eng, 1.25);
        assert_eq!(eng.count("load_custom_strings"), 1);
        assert_eq!(eng.count("load_script_config"), 1);
        assert_eq!(eng.count("draw_final_credits"), 1);
        assert_eq!(eng.bg_tracks, [("gamestartup".into(), "gamestartup".into())]);
        assert_eq!(eng.sounds, [UI_SOUND_IN]);
        assert_eq!(st.enter_sound, -1.0);
        assert_eq!(st.real_time, 1250);
        assert_eq!(st.framecount, 1);
        assert_eq!(st.first_draw, 0);
        assert_eq!(st.menu.updates, 1);
        // second frame: no first-load, no music, no enter sound
        st.update_menu(&mut eng, 2.5);
        assert_eq!(eng.count("load_custom_strings"), 1);
        assert_eq!(eng.bg_tracks.len(), 1);
        assert_eq!(eng.sounds.len(), 1);
        assert_eq!(st.framecount, 2);
        // enter sound not yet due
        let mut st2 = initialized();
        st2.menu.add();
        st2.enter_sound = 99.0;
        let mut eng2 = Mock::new();
        eng2.time_val = 1.0;
        eng2.in_game = true;
        st2.update_menu(&mut eng2, 0.0);
        assert!(eng2.sounds.is_empty());
        assert_eq!(st2.enter_sound, 99.0);
    }

    #[test]
    fn update_menu_client_only_and_next_frame() {
        let mut st = initialized();
        st.client.add();
        st.next_frame_active = true;
        let mut eng = Mock::new();
        st.update_menu(&mut eng, 0.5);
        assert_eq!(eng.count("main_menu"), 1);
        assert!(!st.next_frame_active);
        assert_eq!(st.client.updates, 1);
        // menu inactive -> framecount reset to 0 after client tick
        assert_eq!(st.framecount, 0);
        assert_eq!(st.real_time, 500);
        // uninitialized: no-op
        let mut dead = UiStatic::new();
        let mut eng2 = Mock::new();
        dead.update_menu(&mut eng2, 0.0);
        assert_eq!(eng2.count("load_custom_strings"), 0);
    }

    #[test]
    fn set_active_and_close_menu() {
        let mut st = initialized();
        st.menu.add();
        let mut eng = Mock::new();
        st.set_active_menu(&mut eng, true);
        assert_eq!(eng.dests, [KEY_MENU]);
        assert!(st.next_frame_active);
        assert_eq!(eng.count("key_clear"), 1);
        st.framecount = 7;
        st.set_active_menu(&mut eng, false);
        assert_eq!(st.framecount, 0);
        assert_eq!(st.menu.count, 0); // cleaned
        assert_eq!(eng.count("clear_button_stack"), 1);
        assert_eq!(eng.dests.last(), Some(&KEY_GAME)); // client inactive -> KEY_GAME
        // with client active, closing menu must not steal key dest
        let mut st2 = initialized();
        st2.client.add();
        let mut eng2 = Mock::new();
        st2.close_menu(&mut eng2);
        assert!(eng2.dests.is_empty());
    }

    #[test]
    fn cursor_helpers() {
        let mut st = initialized();
        assert!(!st.is_visible());
        st.menu.add();
        assert!(st.is_visible());
        st.show_cursor(0);
        assert_eq!(st.hide_cursor, 1);
        st.show_cursor(5);
        assert_eq!(st.hide_cursor, 0);
        st.set_cursor_pos(1, 2); // dead callback: pos ignored
        assert_eq!(st.mouse_in_rect_value(), 1);
        assert_eq!(st.get_cursor_pos(), (0, 0));
        // mouse cursor: hidden / forked engine suppress
        let mut eng = Mock::new();
        st.hide_cursor = 1;
        st.draw_mouse_cursor(&mut eng);
        assert_eq!(eng.cursor, None);
        st.hide_cursor = 0;
        st.is_forked_engine = true;
        st.draw_mouse_cursor(&mut eng);
        assert_eq!(eng.cursor, None);
        st.is_forked_engine = false;
        st.menu.current_visible = true;
        st.menu.current_flags = QMF_HASMOUSEFOCUS | QMF_GRAYED;
        st.draw_mouse_cursor(&mut eng);
        assert_eq!(eng.cursor, Some(CursorKind::No));
        st.menu.current_flags = QMF_HASMOUSEFOCUS;
        st.draw_mouse_cursor(&mut eng);
        assert_eq!(eng.cursor, Some(CursorKind::Normal));
    }

    #[test]
    fn vid_init_landscape_and_portrait() {
        let reg = MenuRegistry::new();
        let mut st = initialized();
        let mut eng = Mock::new();
        eng.sw = 1024.0;
        eng.sh = 768.0;
        assert_eq!(st.vid_init(&mut eng, &reg, 1024.0, 768.0), 1);
        assert_eq!(st.scale_x, 1.0);
        assert_eq!(st.width, 1024);
        assert_eq!(st.y_offset, 0);
        assert_eq!((st.cursor_x, st.cursor_y), (512, 384));
        assert_eq!(st.outline_width, 4);
        assert_eq!((st.buttons_draw_width, st.buttons_draw_height), (240, 40));
        assert_eq!(eng.count("load_background"), 1);
        assert_eq!(eng.count("load_bmp_buttons"), 1);
        assert_eq!(eng.count("font_vid_init"), 1);
        assert_eq!(st.menu.vid_inits, 1);
        assert_eq!(eng.loaded_pics.len(), 9); // UI_Precache list

        let mut st2 = initialized();
        let mut eng2 = Mock::new();
        assert_eq!(st2.vid_init(&mut eng2, &reg, 600.0, 800.0), 1);
        assert!((st2.scale_x - 600.0 / 1024.0).abs() < 1e-6);
        assert_eq!(st2.width, 1024);
        assert_eq!(st2.y_offset, 298); // trunc(400/0.5859375 - 384) = trunc(298.66)
        assert_eq!(st2.outline_width, 2); // 4 * 0.5859 trunc
        assert_eq!((st2.buttons_draw_width, st2.buttons_draw_height), (140, 23));

        // text-input path: only IME resize, returns 0
        let mut st3 = initialized();
        st3.text_input = true;
        let mut eng3 = Mock::new();
        assert_eq!(st3.vid_init(&mut eng3, &reg, 1024.0, 768.0), 0);
        assert_eq!(st3.menu.input_resizes, 1);
        assert!(eng3.loaded_pics.is_empty());
    }

    #[test]
    fn apply_custom_colors_from_file() {
        let mut st = initialized();
        let mut eng = Mock::new();
        eng.files.insert(
            "gfx/shell/colors.lst".into(),
            "HELP_COLOR 10 20 30\nPROMPT_BG_COLOR 1 2 3\nUNKNOWN 9 9 9\ncon_text_color 7 8 9\nINPUT_FG_COLOR\n".into(),
        );
        st.apply_custom_colors(&mut eng);
        assert_eq!(st.colors.help, pack_rgb(10, 20, 30));
        assert_eq!(st.colors.prompt_bg, pack_rgb(1, 2, 3));
        assert_eq!(st.colors.input_fg, pack_rgb(255, 255, 255)); // EOF defaults
        assert_eq!(eng.console_rgb, Some((7, 8, 9)));
        // missing file: notice printed, colours untouched, no console set
        let mut st2 = initialized();
        let mut eng2 = Mock::new();
        st2.apply_custom_colors(&mut eng2);
        assert_eq!(st2.colors.help, UI_COLOR_HELP);
        assert_eq!(eng2.console_rgb, None);
        assert!(eng2.prints.iter().any(|p| p.contains("not found")));
    }

    #[test]
    fn parse_color_tokens_defaults() {
        let toks: Vec<String> = ["5", "x", "300"].iter().map(|s| s.to_string()).collect();
        let mut idx = 0;
        assert_eq!(parse_color_tokens(&toks, &mut idx), pack_rgb(5, 0, 300));
        assert_eq!(idx, 3);
        let toks2: Vec<String> = ["9"].iter().map(|s| s.to_string()).collect();
        let mut idx2 = 0;
        assert_eq!(parse_color_tokens(&toks2, &mut idx2), pack_rgb(9, 255, 255));
        assert_eq!(atoi_c("  -12abc"), -12);
        assert_eq!(atoi_c("abc"), 0);
        assert_eq!(atoi_c("+7"), 7);
    }

    #[test]
    fn background_map_list_parsing() {
        let mut st = initialized();
        let mut eng = Mock::new();
        let mut content = String::from("1old_format\nmap_a\n2\n\"quoted_map\"\n");
        for i in 0..40 {
            content.push_str(&format!("map_{i}\n"));
        }
        eng.files.insert("scripts/chapterbackgrounds.txt".into(), content);
        st.load_background_map_list(&mut eng);
        assert_eq!(st.bgmapcount, 32); // capped, no C++ overflow
        assert_eq!(st.bgmaps[0], "map_a");
        assert_eq!(st.bgmaps[1], "quoted_map");
        assert_eq!(st.bgmaps[31], "map_29");
        // missing file: list untouched
        let mut st2 = initialized();
        st2.bgmaps = vec!["keep".into()];
        st2.bgmapcount = 1;
        let mut eng2 = Mock::new();
        st2.load_background_map_list(&mut eng2);
        assert_eq!(st2.bgmaps, ["keep"]);
    }

    #[test]
    fn tokenize_config_basics() {
        let toks = tokenize_config("a \"b c\" // comment\nd /* x */ e { f ; }");
        assert_eq!(toks, ["a", "b c", "d", "e", "{", "f", ";", "}"]);
        assert!(tokenize_config("").is_empty());
        assert!(tokenize_config(" // only comment\n").is_empty());
    }

    #[test]
    fn open_update_page_selection() {
        let mut menu = CMenu::new();
        menu.game_info.update_url = "https://example.com/up".into();
        let mut eng = Mock::new();
        menu.open_update_page(&mut eng, false, false);
        assert_eq!(eng.shell, ["https://example.com/up"]);
        menu.open_update_page(&mut eng, true, true);
        assert_eq!(eng.shell.last().unwrap(), PLATFORM_UPDATE_PAGE);
        menu.game_info.update_url.clear();
        menu.open_update_page(&mut eng, false, false);
        assert_eq!(eng.shell.last().unwrap(), GENERIC_UPDATE_PAGE);
    }

    #[test]
    fn update_dialog_flow() {
        let mut dlg = UpdateDialog::new();
        let menu = CMenu::new();
        let mut eng = Mock::new();
        assert!(dlg.show("nostore"));
        assert!(!dlg.prefer_store);
        assert_eq!(dlg.positive_text, "Update");
        dlg.on_positive(&mut eng, &menu);
        // engine=true, prefer_store=false ("nostore") -> GENERIC_UPDATE_PAGE
        assert_eq!(eng.shell, [GENERIC_UPDATE_PAGE]);
    }

    #[test]
    fn update_dialog_ignore_and_prefer() {
        let menu = CMenu::new();
        let mut eng = Mock::new();
        let mut dlg = UpdateDialog::new();
        assert!(dlg.show(""));
        assert!(dlg.prefer_store);
        dlg.on_positive(&mut eng, &menu);
        assert_eq!(eng.shell, [PLATFORM_UPDATE_PAGE]);
        // negative: ignore forever
        let mut dlg2 = UpdateDialog::new();
        assert!(dlg2.show(""));
        dlg2.on_negative();
        assert!(dlg2.ignore && !dlg2.shown);
        assert!(!dlg2.show(""));
    }

    fn dummy_show() {}
    fn precache_a() {
        order().lock().unwrap().push(1);
    }
    fn precache_b() {
        order().lock().unwrap().push(2);
    }
    fn order() -> &'static Mutex<Vec<i32>> {
        static ORDER: OnceLock<Mutex<Vec<i32>>> = OnceLock::new();
        ORDER.get_or_init(|| Mutex::new(Vec::new()))
    }

    #[test]
    fn registry_prepend_order_and_init_shutdown() {
        let mut reg = MenuRegistry::new();
        reg.add_command("cmd_a", dummy_show);
        reg.add("cmd_b", Some(precache_b), Some(dummy_show));
        reg.add_command("cmd_c", dummy_show);
        // head-insertion: iteration is reverse registration order
        let names: Vec<&str> = reg.command_names().collect();
        assert_eq!(names, ["cmd_c", "cmd_b", "cmd_a"]);
        order().lock().unwrap().clear();
        reg.precache_all();
        assert_eq!(*order().lock().unwrap(), [2]); // only B has precache... A/C none; order B runs (single entry)
        // precache order across two entries:
        let mut reg2 = MenuRegistry::new();
        reg2.add("a", Some(precache_a), None);
        reg2.add("b", Some(precache_b), None);
        order().lock().unwrap().clear();
        reg2.precache_all();
        assert_eq!(*order().lock().unwrap(), [2, 1]); // B (last registered) first

        let mut st = UiStatic::new();
        let mut menu = CMenu::new();
        let mut eng = Mock::new();
        eng.cvar_strings.insert("host_ver".into(), "FWGS".into());
        eng.game_info.update_url = "https://up".into();
        st.init(&mut eng, &reg, &mut menu);
        assert!(st.is_xash_fwgs());
        assert_eq!(menu.game_info.update_url, "https://up");
        assert_eq!(eng.count("create_maps_list"), 1);
        assert_eq!(eng.count("clear_button_stack"), 1);
        assert_eq!(eng.added_cmds, ["cmd_c", "cmd_b", "cmd_a"]);
        assert!(eng.registered_cvars.iter().any(|(n, _)| n == "ui_language"));
        assert!(eng.registered_cvars.iter().any(|(n, _)| n == "menu_mp_firsttime"));
        st.scale_x = 3.0;
        st.shutdown(&mut eng, &reg);
        assert_eq!(eng.removed_cmds, ["cmd_c", "cmd_b", "cmd_a"]);
        assert_eq!(eng.count("free_custom_strings"), 1);
        assert_eq!(st.initialized, 0);
        assert_eq!(st.scale_x, 0.0); // memset-zeroed
        // empty host_ver -> not forked
        let mut st2 = UiStatic::new();
        let mut eng2 = Mock::new();
        let mut menu2 = CMenu::new();
        st2.init(&mut eng2, &MenuRegistry::new(), &mut menu2);
        assert!(!st2.is_xash_fwgs());
    }

    #[test]
    fn file_dialog_global_caps() {
        let mut d = UiFileDialogGlobal::new();
        for i in 0..40 {
            d.add_pattern(&format!("pat{i}"));
        }
        assert_eq!(d.npatterns(), 32);
        d.set_result(&"x".repeat(300));
        assert_eq!(d.result.chars().count(), 255);
    }

    #[test]
    fn utf_decoder_multibyte() {
        let mut dec = UtfDecoder::new();
        assert_eq!(dec.process(b'a'), 'a' as i32);
        assert_eq!(dec.process(0), 0);
        // é = C3 A9
        assert_eq!(dec.process(0xC3), 0);
        assert_eq!(dec.process(0xA9), 0xE9);
        // invalid lead resets
        assert_eq!(dec.process(0x80), 0);
        assert_eq!(dec.process(b'z'), 'z' as i32);
    }

    #[test]
    fn sys_double_time_monotonic() {
        let a = sys_double_time();
        let b = sys_double_time();
        assert!(a >= 0.0 && b >= a);
    }

    // ---- MENU PIC WIRING ----

    #[derive(Default)]
    struct MemPicSource {
        files: HashMap<String, Vec<u8>>,
        tried: Vec<String>,
    }
    impl PicSource for MemPicSource {
        fn read(&mut self, rel_path: &str) -> Option<Vec<u8>> {
            self.tried.push(rel_path.to_owned());
            self.files.get(rel_path).cloned()
        }
    }

    #[derive(Default)]
    struct RecInner {
        loads: Vec<String>,
        sets: Vec<(HImage, i32, i32, i32, i32)>,
        draws: Vec<(i32, i32, i32, i32)>,
        additive: usize,
    }
    impl FontBackend for RecInner {}
    impl UiBackend for RecInner {
        fn pic_load(&mut self, name: &str) -> HImage {
            self.loads.push(name.to_owned());
            1
        }
        fn pic_set(&mut self, h: HImage, r: i32, g: i32, b: i32, a: i32) {
            self.sets.push((h, r, g, b, a));
        }
        fn pic_draw(&mut self, x: i32, y: i32, w: i32, h: i32) {
            self.draws.push((x, y, w, h));
        }
        fn pic_draw_additive(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {
            self.additive += 1;
        }
    }

    fn tga_2x2() -> Vec<u8> {
        // 2x2 24bpp raw, bottom-origin: rows in file = bottom, top.
        let mut v = Vec::new();
        v.push(0u8); // id_len
        v.push(0u8); // cmap
        v.push(2u8); // raw truecolor
        v.extend_from_slice(&[0u8; 9]); // cmap spec + x/y origin (9 bytes: 5..14)
        v.extend_from_slice(&2u16.to_le_bytes());
        v.extend_from_slice(&2u16.to_le_bytes());
        v.push(24u8);
        v.push(0u8); // descriptor: bottom-origin
        // bottom row: red, green (BGR)
        v.extend_from_slice(&[0, 0, 255, 0, 255, 0]);
        // top row: blue, white (BGR)
        v.extend_from_slice(&[255, 0, 0, 255, 255, 255]);
        v
    }

    fn bmp_1x1_red() -> Vec<u8> {
        let mut v = Vec::new();
        let pix_off = 14u32 + 40u32;
        let total = pix_off + 4;
        v.extend_from_slice(b"BM");
        v.extend_from_slice(&total.to_le_bytes());
        v.extend_from_slice(&[0u8; 4]);
        v.extend_from_slice(&pix_off.to_le_bytes());
        v.extend_from_slice(&40u32.to_le_bytes());
        v.extend_from_slice(&1i32.to_le_bytes());
        v.extend_from_slice(&1i32.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&24u16.to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes()); // compression
        v.extend_from_slice(&4u32.to_le_bytes()); // size_image
        v.extend_from_slice(&[0u8; 16]);
        v.extend_from_slice(&[0, 0, 255, 0]); // BGR red + pad
        v
    }

    fn btns_main_bmp() -> Vec<u8> {
        // 2px wide, 156 high (2 куска по 78), 24bpp bottom-up.
        // Верх-первый образ: кусок PC0 сверху (красный), PC1 снизу (синий).
        btns_main_bmp_n(2)
    }
    fn btns_main_bmp_n(n_slices: i32) -> Vec<u8> {
        let (w, h) = (2i32, 78 * n_slices);
        let row = (w as usize * 3 + 3) & !3;
        let pix = row * h as usize;
        let off = 14u32 + 40u32;
        let mut v = Vec::new();
        v.extend_from_slice(b"BM");
        v.extend_from_slice(&(off as usize + pix).to_le_bytes()[..4]);
        v.extend_from_slice(&[0u8; 4]);
        v.extend_from_slice(&off.to_le_bytes());
        v.extend_from_slice(&40u32.to_le_bytes());
        v.extend_from_slice(&w.to_le_bytes());
        v.extend_from_slice(&h.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&24u16.to_le_bytes());
        v.extend_from_slice(&0u32.to_le_bytes());
        v.extend_from_slice(&(pix as u32).to_le_bytes());
        v.extend_from_slice(&[0u8; 16]);
        // файл bottom-up: нижние срезы первыми; верхний (PC0) — последним
        for half in 0..n_slices {
            let top = half == n_slices - 1;
            let (b, g, r) = if top { (0u8, 0u8, 255u8) } else { (255u8, 0u8, 0u8) };
            for _ in 0..78 {
                for _ in 0..w {
                    v.extend_from_slice(&[b, g, r]);
                }
                v.extend_from_slice(&[0u8; 2]); // pad to 4 (2*3=6 -> 8)
            }
        }
        v
    }

    #[test]
    fn menu_pic_decode_tga_bmp_and_slice() {
        let t = decode_tga(&tga_2x2()).expect("tga");
        assert_eq!((t.w, t.h), (2, 2));
        // верхняя строка файла = последняя в файле: blue, white
        assert_eq!(&t.rgba[0..4], &[0, 0, 255, 255]);
        assert_eq!(&t.rgba[4..8], &[255, 255, 255, 255]);
        assert_eq!(&t.rgba[8..12], &[255, 0, 0, 255]);

        let b = decode_bmp(&bmp_1x1_red()).expect("bmp");
        assert_eq!((b.w, b.h), (1, 1));
        assert_eq!(&b.rgba, &[255, 0, 0, 255]);

        let slices = slice_btns_main(&btns_main_bmp());
        assert_eq!(slices.len(), 2);
        assert_eq!((slices[0].w, slices[0].h), (2, 78));
        assert_eq!(&slices[0].rgba[0..4], &[255, 0, 0, 255]); // PC_NEW_GAME красный
        assert_eq!(&slices[1].rgba[0..4], &[0, 0, 255, 255]); // PC_RESUME_GAME синий

        assert_eq!(normalize_pic_name("gfx/shell/Min_N.TGA"), "gfx/shell/min_n");
        assert_eq!(normalize_pic_name("gfx\\shell\\btns_main.bmp"), "gfx/shell/btns_main");
    }

    #[test]
    fn menu_pic_backend_loads_and_caches() {
        let mut files = HashMap::new();
        files.insert("gfx/shell/min_n.tga".to_string(), tga_2x2());
        files.insert("gfx/shell/btns_main.bmp".to_string(), btns_main_bmp());
        let src = MemPicSource { files, ..Default::default() };
        let mut be = MenuPicBackend::new(RecInner::default(), src);

        let id1 = be.pic_load("gfx/shell/min_n");
        assert!(id1 != 0, "min_n должен декодиться в ненулевой id");
        let img = be.decoded_of(id1).expect("decoded cached").clone();
        assert_eq!((img.w, img.h), (2, 2));

        // второй load — кэш, тот же id, источник не дёргается
        let tried_before = be.source.tried.len();
        let id2 = be.pic_load("gfx/shell/min_n.tga");
        assert_eq!(id1, id2);
        assert_eq!(be.source.tried.len(), tried_before);

        // btns-срез
        let bid = be.pic_load("#btns_0.bmp");
        assert!(bid != 0 && bid != id1);
        assert_eq!(be.decoded_of(bid).map(|d| (d.w, d.h)), Some((2, 78)));
        let bid2 = be.pic_load("#btns_1.bmp");
        assert!(bid2 != 0 && bid2 != bid);

        // промах -> 0
        assert_eq!(be.pic_load("gfx/shell/nope"), 0);
        assert_eq!(be.cached_id("gfx/shell/nope"), None);
    }

    #[test]
    fn menu_pic_cs16_dir_listing_files() {
        // Реальный список gfx/shell при CS16_DIR: имена из Main.cpp-precache.
        // Файлов pic в CS16 на диске НЕТ (только kb_*.lst) — ветка честно 0,
        // но резолвер пробует именно эти пути (не выдуманные).
        let dir = std::env::var("CS16_DIR").unwrap_or_else(|_| "/home/heratxd/Games/cs16".into());
        if !Path::new(&dir).exists() {
            return; // без CS16_DIR тест не применим
        }
        let mut src = FsPicSource::new(&dir);
        for name in ["gfx/shell/min_n", "gfx/shell/larrowdefault", "gfx/shell/splash", "gfx/shell/btns_main.bmp"] {
            let got = src.read(name);
            // на этой машине pic-файлов нет — ожидаем None (честный промах),
            // но если появятся .tga/.bmp — read обязан их найти.
            if got.is_none() {
                continue;
            }
            let _ = got;
        }
        // kb_*.lst существует именно в valve/gfx/shell (контроль резолвера)
        assert!(src.read("gfx/shell/kb_act.lst").is_some(), "CS16_DIR резолвер: kb_act.lst");
    }

    #[test]
    fn menu_pic_main_menu_draw_emits_loaded_ids() {
        use super::main_menu::*;
        let mut files = HashMap::new();
        files.insert("gfx/shell/btns_main.bmp".to_string(), btns_main_bmp());
        let src = MemPicSource { files, ..Default::default() };
        let mut be = MenuPicBackend::new(RecInner::default(), src);
        let mut mm = MainMenu::new(&GameInfo::default(), &mut be);
        mm.vid_init(&mut be, false, 800.0, 600.0, 1.0, 1.0);
        mm.draw(&mut be);
        // видимые пункты с pic: newGame/config/multiPlayer/customGame?/previews/quit/load
        let sets = be.inner.sets.clone();
        assert!(!sets.is_empty(), "draw должен ставить pic");
        assert!(sets.iter().all(|(id, ..)| *id != 0), "pic id не должен быть 0: {sets:?}");
        assert!(!be.inner.draws.is_empty(), "draw должен эмитить pic_draw");
        // каждый поставленный id резолвится в декодированную картинку 2x78
        for (id, ..) in &sets {
            let d = be.decoded_of(*id).expect("decoded for draw id");
            assert_eq!((d.w, d.h), (2, 78));
        }
    }

    struct NullMainEngine;
    impl w3_b190::MainEngine for NullMainEngine {
        fn cl_is_active(&self) -> bool { false }
        fn get_cvar_float(&self, _n: &str) -> f32 { 0.0 }
        fn cvar_set_value(&mut self, _n: &str, _v: f32) {}
        fn check_game_dll(&self) -> bool { true }
        fn client_cmd(&mut self, _e: bool, _c: &str) {}
        fn host_end_game(&mut self, _m: &str) {}
        fn play_background_track(&mut self, _i: Option<&str>, _l: Option<&str>) {}
        fn key_set_dest(&mut self, _d: i32) {}
        fn shell_execute(&mut self, _u: &str, _a: Option<&str>, _c: bool) {}
        fn pic_load(&mut self, _p: &str) {}
        fn precache_logo(&mut self, _p: &str) {}
        fn get_logo_length(&self) -> f32 { 0.0 }
        fn get_logo_width(&self) -> i32 { 0 }
        fn get_logo_height(&self) -> i32 { 0 }
        fn draw_logo(&mut self, _f: &str, _x: f32, _y: f32, _w: f32, _h: f32) {}
        fn localize(&self, k: &str) -> String { k.to_string() }
        fn menu_string(&self, _i: i32) -> String { String::new() }
        fn ui_close_menu(&mut self) {}
        fn ui_set_active_menu(&mut self, _a: bool) {}
        fn ui_new_game_menu(&mut self) {}
        fn ui_load_game_menu(&mut self) {}
        fn ui_save_load_menu(&mut self) {}
        fn ui_multiplayer_menu(&mut self) {}
        fn ui_options_menu(&mut self) {}
        fn ui_custom_game_menu(&mut self) {}
    }

    #[test]
    fn menu_pic_b190_draw_emits_loaded_ids() {
        let mut files = HashMap::new();
        files.insert("gfx/shell/btns_main.bmp".to_string(), btns_main_bmp_n(71));
        files.insert("gfx/shell/min_n.tga".to_string(), tga_2x2());
        files.insert("gfx/shell/cls_n.tga".to_string(), tga_2x2());
        let src = MemPicSource { files, ..Default::default() };
        let mut be = MenuPicBackend::new(RecInner::default(), src);
        let mut adapter = MainDrawAdapter::new(&mut be);
        let mut menu = w3_b190::MenuMain::new();
        let gi = w3_b190::GameInfo { trainmap: String::new(), startmap: "crossfire".to_string(), gamemode: 0 };
        let mut eng = NullMainEngine;
        menu.init(&mut eng, &gi);
        let ui = w3_b190::UiStaticSnapshot { width: 800, screen_width: 800, screen_height: 600, ..Default::default() };
        struct FrameworkShim;
        impl w3_b190::FrameworkBaseOps for FrameworkShim {
            fn base_key_down(&mut self, _k: i32) -> bool { false }
            fn clear_button_stack(&mut self) {}
        }
        menu.vid_init(&mut eng, &ui, &mut FrameworkShim);
        // draw поверх адаптера: bg/banner/pic/bitmap через MainDrawBackend
        menu.draw(&ui, &mut eng, &mut adapter);
        // pic-ветка: pic_set с ненулевыми id из btns-среза
        assert!(!adapter.sets.is_empty(), "sets: {:?}", adapter.sets);
        assert!(adapter.sets.iter().all(|(_, id, ..)| *id != 0), "id не 0: {:?}", adapter.sets);
        assert!(!adapter.draws.is_empty(), "pic_draw должен эмититься");
        assert!(adapter.draws.iter().all(|(id, ..)| *id != 0), "draw id не 0: {:?}", adapter.draws);
    }

    #[test]
    fn null_backend_smoke() {
        let mut st = UiStatic::new();
        let reg = MenuRegistry::new();
        let mut eng = NullBackend;
        assert_eq!(st.vid_init(&mut eng, &reg, 800.0, 600.0), 1);
        st.draw_pic(&mut eng, 0, 0, 1, 1, 0xFFFFFFFF, "x", DrawNormal);
        let _ = st.draw_string(&mut eng, 1, 0, 0, 100, 10, "hi", 0xFFFFFFFF, 10, 0, 0);
    }

    #[test]
    fn main_menu_draw_and_key_recording() {
        use super::main_menu::*;
        let mut eng = RecordingMainMenuBackend::default();
        eng.host_allow_changegame = 1.0;
        eng.game_dll = true;
        let mut gi = GameInfo::default();
        gi.startmap = "crossfire".to_string();
        gi.gamemode = GAME_MULTIPLAYER_ONLY;
        let mut mm = MainMenu::new(&gi, &mut eng);
        // MP-only: newGame/saveRestore/hazard grayed, multiPlayer нет.
        assert!(mm.item(MainMenuItem::NewGame).grayed);
        assert!(mm.item(MainMenuItem::SaveRestore).grayed);
        assert!(!mm.item(MainMenuItem::MultiPlayer).grayed);
        mm.vid_init(&mut eng, false, 800.0, 600.0, 1.0, 1.0);
        // Layout _VidInit: newGame (72,280) 240x40.
        assert_eq!(mm.item(MainMenuItem::NewGame).pt(), Point::new(72, 280));
        mm.draw(&mut eng);
        assert!(eng.draw_pics.iter().any(|(_, x, y, _, _)| *x == 72 && *y == 280), "{:?}", eng.draw_pics);
        // Курсор над New Game (grayed) -> клик игнорируется.
        mm.mouse_move(100, 300);
        assert_eq!(mm.mouse_move(100, 300), Some(MainMenuItem::NewGame));
        assert_eq!(mm.key_down(&mut eng, K_MOUSE1), true);
        assert!(eng.commands.is_empty(), "grayed item must not fire: {:?}", eng.commands);
        // Escape вне игры -> quit-диалог; повторный Escape диалога не закрывает.
        assert!(mm.key_down(&mut eng, 27));
        assert!(mm.quit_dialog_visible());
        let snapshot = (eng.close_menu_calls, eng.commands.clone());
        assert!(mm.key_down(&mut eng, 27));
        assert_eq!((eng.close_menu_calls, eng.commands.clone()), snapshot);
    }

    #[test]
    fn main_menu_hazard_and_quit_actions() {
        use super::main_menu::*;
        let mut eng = RecordingMainMenuBackend::default();
        eng.host_allow_changegame = 1.0;
        eng.game_dll = true;
        let mut gi = GameInfo::default();
        gi.startmap = "crossfire".to_string();
        gi.trainmap = "trainmap".to_string();
        let mut mm = MainMenu::new(&gi, &mut eng);
        mm.vid_init(&mut eng, false, 800.0, 600.0, 1.0, 1.0);
        assert!(mm.item(MainMenuItem::HazardCourse).visible);
        // HazardCourseCb: skill=1, singleplayer-cvars, hazardcourse cmd.
        assert_eq!(mm.activate(&mut eng, MainMenuItem::HazardCourse), Some(MainMenuAction::HazardCourse));
        assert!(eng.cmds.iter().any(|c| c == "hazardcourse\n"), "{:?}", eng.cmds);
        // QuitDialog -> positive = quit\n.
        mm.quit_dialog(&mut eng);
        mm.confirm_yes_no(&mut eng, true);
        assert!(eng.cmds.iter().any(|c| c == "quit\n"));
        // Disconnect-dialog cb text (Main.cpp:120).
        mm.disconnect_dialog(&mut eng);
        assert!(mm.quit_dialog_visible());
    }

    #[test]
    fn main_menu_in_game_escape_closes() {
        use super::main_menu::*;
        let mut eng = RecordingMainMenuBackend::default();
        eng.active = true;
        let gi = GameInfo::default();
        let mut mm = MainMenu::new(&gi, &mut eng);
        mm.vid_init(&mut eng, true, 800.0, 600.0, 1.0, 1.0);
        assert!(mm.item(MainMenuItem::ResumeGame).visible);
        assert!(mm.key_down(&mut eng, 27));
        assert_eq!(eng.close_menu_calls, 1);
        assert!(!mm.quit_dialog_visible());
    }
}
