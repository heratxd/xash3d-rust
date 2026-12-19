//! Port of `xash3d/mainui/EngineCallback.cpp` (95 lines) — the glue
//! between the mainui (`EngFuncs` static class, defined in
//! `enginecallback_menu.h`) and the engine font / image functions.
//!
//! Only the 11 out-of-line functions of that `.cpp` are ported here
//! (the many `static inline` wrappers in `enginecallback_menu.h` are
//! a different file and out of scope):
//!
//! | # | C++ (`EngFuncs::`) | Rust ([`EngineCallbacks`]) |
//! |---|-------------------|----------------------------|
//! | 1 | `PIC_Set` | [`EngineCallbacks::pic_set`] |
//! | 2 | `FillRGBA` | [`EngineCallbacks::fill_rgba`] |
//! | 3 | `DrawLogo` | [`EngineCallbacks::draw_logo`] |
//! | 4 | `DrawCharacter` | [`EngineCallbacks::draw_character`] |
//! | 5 | `DrawSetTextColor` | [`EngineCallbacks::draw_set_text_color`] |
//! | 6 | `DrawConsoleString` | [`EngineCallbacks::draw_console_string`] |
//! | 7 | `ConsoleStringLen` | [`EngineCallbacks::console_string_len`] |
//! | 8 | `ConsoleCharacterHeight` | [`EngineCallbacks::console_character_height`] |
//! | 9 | `UtfProcessChar` | [`EngineCallbacks::utf_process_char`] |
//! |10 | `UtfMoveLeft` | [`EngineCallbacks::utf_move_left`] |
//! |11 | `UtfMoveRight` | [`EngineCallbacks::utf_move_right`] |
//!
//! Pure logic is REAL: the alpha-factor scaling (`a *= alphaFactor`
//! when enabled), the `DrawLogo` suppression while the factor is
//! enabled, the file-static text `color` (`PackRGBA` packing), and
//! the `DrawConsoleString` geometry (`ScreenWidth - x`, `charSz`
//! fetched through the font backend, `QM_TOPLEFT` justify).
//!
//! Everything that reaches out of this file is behind a local trait
//! seam whose defaults are safe no-ops / zero values (never panics):
//! the integrator links the real engine backends there
//! ([`EngineRenderer`] = `engfuncs.pfnPIC_Set` / `pfnFillRGBA` /
//! `pfnDrawLogo` / `pfnDrawCharacter`, [`ConsoleFontBackend`] =
//! `g_FontMgr.GetFontTall` / `GetTextSize` + `UI_DrawString`).
//! [`UtfFuncs`] additionally ships a concrete port of the `Utils.cpp`
//! decoder ([`ConUtfFuncs`]); [`NullEngineRenderer`] /
//! [`NullConsoleFontBackend`] / [`NullUtfFuncs`] are the no-op
//! backends and [`RecordingEngineRenderer`] /
//! [`RecordingConsoleFontBackend`] / [`RecordingUtfFuncs`] record
//! every call for tests.
//!
//! Minimal shared types are reproduced locally and marked
//! `// dedup:` — they mirror `Primitive.h` (`Point`/`Size`),
//! `engine/menu_int.h` (`HIMAGE`), `font/FontRenderer.h` (`HFont`)
//! and `Utils.h` (`PackRGBA`); canonical definitions live in those
//! batches / the main crate when it lands.

// dedup wave2: canonical xtypes types (Primitive.h `Point`/`Size`);
// C++ operators / `Scale()` remain out of scope here.
pub use xtypes::{Point, Size};

/// dedup: `engine/menu_int.h` — `typedef int HIMAGE;` (handle to a graphic).
pub type HImage = i32;
/// dedup: `font/FontRenderer.h` — `typedef int HFont;` (handle to a font).
pub type HFont = i32;

/// dedup: `Primitive.h` `QM_TOP = BIT(0)`, `QM_LEFT = BIT(2)`,
/// `QM_TOPLEFT = QM_TOP | QM_LEFT` (= 5) — the only justify value this
/// file passes to `UI_DrawString`.
pub const QM_TOPLEFT: u32 = 0b0101;

/// Default alpha of the C++ header declaration
/// `PIC_Set(..., int a = 255)` / `DrawSetTextColor(..., int alpha = 255)`
/// (`enginecallback_menu.h`); Rust has no parameter defaults, so
/// callers pass it explicitly.
pub const DEFAULT_ALPHA: i32 = 255;

/// dedup: `Utils.h` `PackRGBA` — `((a)<<24 | (r)<<16 | (g)<<8 | (b))`
/// over `unsigned int` parameters. C++ `int` arguments convert to
/// `unsigned int` (wrap), mirrored by the `as u32` casts.
pub fn pack_rgba(r: i32, g: i32, b: i32, a: i32) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

/// Pure core of `PIC_Set`'s / `FillRGBA`'s alpha handling
/// (lines 22-23 / 30-31): when the alpha factor is enabled,
/// `a *= uiStatic.alphaFactor` — in C++ an `int *= float`, i.e.
/// float multiply with truncation back to `int`.
pub fn scale_alpha(alpha: i32, enable_alpha_factor: bool, alpha_factor: f32) -> i32 {
    if enable_alpha_factor {
        (alpha as f32 * alpha_factor) as i32
    } else {
        alpha
    }
}

/// Pure geometry of `DrawConsoleString` (lines 59-64): the string box
/// starts at `(x, y)` and extends to the right/bottom screen edge —
/// `sz.w = ScreenWidth - pt.x`, `sz.h = ScreenHeight - pt.y`, where
/// `ScreenWidth`/`ScreenHeight` are `(float)gpGlobals->scrWidth/scrHeight`
/// (`Utils.h`) assigned into `int` fields (truncation). A position past
/// the edge yields a negative size, exactly as in C++.
pub fn remaining_size(x: i32, y: i32, screen_width: f32, screen_height: f32) -> Size {
    Size {
        w: (screen_width - x as f32) as i32,
        h: (screen_height - y as f32) as i32,
    }
}

/// Engine image / logo / character entry points (`engfuncs.pfn*`)
/// used by this file. Defaults are no-ops (the C functions return
/// `void`, so a backend that draws nothing is a safe stub): link the
/// real `ui_enginefuncs_t` table here at integration time.
pub trait EngineRenderer {
    /// C: `engfuncs.pfnPIC_Set( hPic, r, g, b, a )`.
    fn pfn_pic_set(&mut self, _h_pic: HImage, _r: i32, _g: i32, _b: i32, _a: i32) {}
    /// C: `engfuncs.pfnFillRGBA( x, y, width, height, r, g, b, a )`.
    fn pfn_fill_rgba(
        &mut self,
        _x: i32,
        _y: i32,
        _width: i32,
        _height: i32,
        _r: i32,
        _g: i32,
        _b: i32,
        _a: i32,
    ) {
    }
    /// C: `engfuncs.pfnDrawLogo( filename, x, y, width, height )`.
    fn pfn_draw_logo(&mut self, _filename: &str, _x: f32, _y: f32, _width: f32, _height: f32) {}
    /// C: `engfuncs.pfnDrawCharacter( x, y, width, height, ch, ulRGBA, hFont )`.
    fn pfn_draw_character(
        &mut self,
        _x: i32,
        _y: i32,
        _width: i32,
        _height: i32,
        _ch: i32,
        _ul_rgba: i32,
        _h_font: HImage,
    ) {
    }
}

/// Console-font / console-string backend: `g_FontMgr` plus the mainui
/// `UI_DrawString` (BaseMenu). Zero defaults match what the C callers
/// here do with the results: `DrawConsoleString` returns the drawn
/// width (0 = nothing drawn), `ConsoleCharacterHeight` returns the
/// tall (0 = unknown height), and `ConsoleStringLen`'s out-parameters
/// read as `(0, 0)`.
pub trait ConsoleFontBackend {
    /// C: `g_FontMgr.GetFontTall( font )`.
    fn get_font_tall(&mut self, _font: HFont) -> i32 {
        0
    }
    /// C: `g_FontMgr.GetTextSize( font, text, length, height )` —
    /// the out-parameters come back as `(length, height)`; this file
    /// always passes both pointers non-null.
    fn get_text_size(&mut self, _font: HFont, _text: &str) -> (i32, i32) {
        (0, 0)
    }
    /// C: `UI_DrawString( font, pos, size, str, col, charH, justify )`
    /// (flags default 0); returns the drawn width in pixels.
    fn draw_string(
        &mut self,
        _font: HFont,
        _pos: Point,
        _size: Size,
        _text: &str,
        _color: u32,
        _char_h: i32,
        _justify: u32,
    ) -> i32 {
        0
    }
}

/// UTF helpers forwarded verbatim from mainui `Utils.cpp`
/// (`Con_UtfProcessChar` / `Con_UtfMoveLeft` / `Con_UtfMoveRight`).
/// Defaults mirror the C fallbacks: `0` from `Con_UtfProcessChar`
/// means "no complete char yet / reset" (the protocol
/// `UI_DrawString` and the move helpers branch on), `Con_UtfMoveLeft`
/// returns its initial `k = 0` when no printable char was seen, and
/// `Con_UtfMoveRight` returns its tail `pos + 1` when the scan finds
/// nothing (so a cursor advancing by the result always progresses).
/// A concrete stateful decoder is [`ConUtfFuncs`].
pub trait UtfFuncs {
    /// C: `Con_UtfProcessChar( ch )`.
    fn con_utf_process_char(&mut self, _ch: i32) -> i32 {
        0
    }
    /// C: `Con_UtfMoveLeft( str, pos )`.
    fn con_utf_move_left(&mut self, _text: &str, _pos: i32) -> i32 {
        0
    }
    /// C: `Con_UtfMoveRight( str, pos, length )`.
    fn con_utf_move_right(&mut self, _text: &str, pos: i32, _length: i32) -> i32 {
        pos + 1
    }
}

/// No-op [`EngineRenderer`]: relies on the trait's empty defaults
/// (the C `pfn*` entry points return `void`).
#[derive(Debug, Default, Clone, Copy)]
pub struct NullEngineRenderer;
impl EngineRenderer for NullEngineRenderer {}

/// [`EngineRenderer`] that records every forwarded call. This is the
/// concrete backend the tests assert the callback logic against; an
/// integrator may equally use it to observe traffic in a harness.
#[derive(Debug, Default, Clone)]
pub struct RecordingEngineRenderer {
    pub pic: Vec<(HImage, i32, i32, i32, i32)>,
    pub fill: Vec<(i32, i32, i32, i32, i32, i32, i32, i32)>,
    pub logo: Vec<(String, f32, f32, f32, f32)>,
    pub character: Vec<(i32, i32, i32, i32, i32, i32, HImage)>,
}

impl EngineRenderer for RecordingEngineRenderer {
    fn pfn_pic_set(&mut self, h_pic: HImage, r: i32, g: i32, b: i32, a: i32) {
        self.pic.push((h_pic, r, g, b, a));
    }
    fn pfn_fill_rgba(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        r: i32,
        g: i32,
        b: i32,
        a: i32,
    ) {
        self.fill.push((x, y, width, height, r, g, b, a));
    }
    fn pfn_draw_logo(&mut self, filename: &str, x: f32, y: f32, width: f32, height: f32) {
        self.logo.push((filename.to_string(), x, y, width, height));
    }
    fn pfn_draw_character(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        ch: i32,
        ul_rgba: i32,
        h_font: HImage,
    ) {
        self.character
            .push((x, y, width, height, ch, ul_rgba, h_font));
    }
}

/// Compat alias for the pre-realization stub name; now the no-op backend.
pub type TodoEngineRenderer = NullEngineRenderer;

/// No-op [`ConsoleFontBackend`]: relies on the trait's zero defaults
/// (tall 0, size `(0, 0)`, drawn width 0).
#[derive(Debug, Default, Clone, Copy)]
pub struct NullConsoleFontBackend;
impl ConsoleFontBackend for NullConsoleFontBackend {}

/// [`ConsoleFontBackend`] with configurable metrics that records
/// every call and returns the configured values: `tall` from
/// `get_font_tall`, `text_size` from `get_text_size`, `draw_ret`
/// (drawn width) from `draw_string`. Used by the tests; an
/// integrator can substitute a thin adapter over the real
/// `g_FontMgr` / `UI_DrawString` with the same shapes.
#[derive(Debug, Clone)]
pub struct RecordingConsoleFontBackend {
    pub tall: i32,
    pub text_size: (i32, i32),
    pub draw_ret: i32,
    pub tall_calls: Vec<HFont>,
    pub size_calls: Vec<(HFont, String)>,
    pub draws: Vec<(HFont, Point, Size, String, u32, i32, u32)>,
}

impl Default for RecordingConsoleFontBackend {
    fn default() -> Self {
        Self {
            tall: 0,
            text_size: (0, 0),
            draw_ret: 0,
            tall_calls: Vec::new(),
            size_calls: Vec::new(),
            draws: Vec::new(),
        }
    }
}

impl RecordingConsoleFontBackend {
    pub fn new(tall: i32, text_size: (i32, i32), draw_ret: i32) -> Self {
        Self {
            tall,
            text_size,
            draw_ret,
            ..Self::default()
        }
    }
}

impl ConsoleFontBackend for RecordingConsoleFontBackend {
    fn get_font_tall(&mut self, font: HFont) -> i32 {
        self.tall_calls.push(font);
        self.tall
    }
    fn get_text_size(&mut self, font: HFont, text: &str) -> (i32, i32) {
        self.size_calls.push((font, text.to_string()));
        self.text_size
    }
    fn draw_string(
        &mut self,
        font: HFont,
        pos: Point,
        size: Size,
        text: &str,
        color: u32,
        char_h: i32,
        justify: u32,
    ) -> i32 {
        self.draws
            .push((font, pos, size, text.to_string(), color, char_h, justify));
        self.draw_ret
    }
}

/// Compat alias for the pre-realization stub name; now the no-op backend.
pub type TodoConsoleFontBackend = NullConsoleFontBackend;

/// No-op [`UtfFuncs`]: relies on the trait's C-fallback defaults.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullUtfFuncs;
impl UtfFuncs for NullUtfFuncs {}

/// [`UtfFuncs`] returning configurable results and recording calls
/// as `process:<ch>` / `left:<text>:<pos>` / `right:<text>:<pos>:<len>`.
/// Used by the tests to verify verbatim forwarding.
#[derive(Debug, Default, Clone)]
pub struct RecordingUtfFuncs {
    pub process_ret: i32,
    pub left_ret: i32,
    pub right_ret: i32,
    pub calls: Vec<String>,
}

impl UtfFuncs for RecordingUtfFuncs {
    fn con_utf_process_char(&mut self, ch: i32) -> i32 {
        self.calls.push(format!("process:{ch}"));
        self.process_ret
    }
    fn con_utf_move_left(&mut self, text: &str, pos: i32) -> i32 {
        self.calls.push(format!("left:{text}:{pos}"));
        self.left_ret
    }
    fn con_utf_move_right(&mut self, text: &str, pos: i32, length: i32) -> i32 {
        self.calls.push(format!("right:{text}:{pos}:{length}"));
        self.right_ret
    }
}

/// Compat alias for the pre-realization stub name; now the no-op backend.
pub type TodoUtfFuncs = NullUtfFuncs;

/// Concrete [`UtfFuncs`]: the stateful multibyte decoder of mainui
/// `Utils.cpp` (`Con_UtfProcessChar` / `Con_UtfMoveLeft` /
/// `Con_UtfMoveRight`, FWGS branch), adapted to iterate the bytes of
/// a Rust `&str` instead of a NUL-terminated `char*`. Byte positions
/// past the end of the slice behave as the C NUL terminator did
/// (`Con_UtfProcessChar(0)` == 0, never a char boundary), instead of
/// reading out of bounds. dedup: if the `Utils.cpp` batch lands a
/// canonical decoder, this struct is the seam to swap it in — the
/// state machine and the move helpers' reset/early-return quirks
/// are ported faithfully here.
#[derive(Debug, Clone)]
pub struct ConUtfFuncs {
    /// C static `m`: -1 idle, otherwise continuation bytes still expected.
    m: i32,
    /// C static `k`: continuation bytes consumed for the pending char.
    k: i32,
    /// C static `uc`: code point accumulated so far.
    uc: i32,
}

impl Default for ConUtfFuncs {
    fn default() -> Self {
        Self { m: -1, k: 0, uc: 0 }
    }
}

impl ConUtfFuncs {
    pub fn new() -> Self {
        Self::default()
    }
}

impl UtfFuncs for ConUtfFuncs {
    fn con_utf_process_char(&mut self, input: i32) -> i32 {
        if input == 0 {
            self.m = -1;
            self.k = 0;
            self.uc = 0;
            return 0;
        }
        if self.m == -1 {
            self.uc = 0;
            if input >= 0xF8 {
                return 0;
            } else if input >= 0xF0 {
                self.uc = input & 0x07;
                self.m = 3;
            } else if input >= 0xE0 {
                self.uc = input & 0x0F;
                self.m = 2;
            } else if input >= 0xC0 {
                self.uc = input & 0x1F;
                self.m = 1;
            } else if input <= 0x7F {
                return input; // ascii
            }
            // 0x80..=0xBF stray continuation: m stays -1, as in C.
            self.k = 0;
            return 0;
        }
        if self.k <= self.m {
            self.uc <<= 6;
            self.uc += input & 0x3F;
            self.k += 1;
        }
        if input > 0xBF || self.m < 0 {
            self.m = -1;
            return 0;
        }
        if self.k == self.m {
            self.k = -1;
            self.m = -1;
            return self.uc;
        }
        0
    }

    fn con_utf_move_left(&mut self, text: &str, pos: i32) -> i32 {
        self.con_utf_process_char(0);
        if pos == 1 {
            return 0;
        }
        // C loops i in [0, pos); clamped to the bytes present — a
        // past-end byte is the NUL terminator, which decodes to 0
        // and never moves `k`.
        let limit = (pos - 1).min(text.len() as i32).max(0);
        let mut k = 0;
        for i in 0..limit {
            if self.con_utf_process_char(text.as_bytes()[i as usize] as i32) != 0 {
                k = i + 1;
            }
        }
        self.con_utf_process_char(0);
        k
    }

    fn con_utf_move_right(&mut self, text: &str, pos: i32, length: i32) -> i32 {
        self.con_utf_process_char(0);
        let bytes = text.as_bytes();
        let mut i = pos.max(0);
        while i <= length && (i as usize) < bytes.len() {
            if self.con_utf_process_char(bytes[i as usize] as i32) != 0 {
                return i + 1;
            }
            i += 1;
        }
        self.con_utf_process_char(0);
        pos + 1
    }
}

/// The `EngFuncs` glue of `EngineCallback.cpp`, as an instance over
/// three backends. The `uiStatic` fields this file reads
/// (`enableAlphaFactor`, `alphaFactor`, `hConsoleFont` — dedup:
/// `BaseMenu.h` `uiStatic_t`, only these three fields mirrored) and
/// the screen size (`gpGlobals` via the `ScreenWidth`/`ScreenHeight`
/// macros) are plain fields the integrator keeps in sync; the
/// file-static `color` (line 50) is [`EngineCallbacks::text_color`],
/// zero-initialised exactly like the C++ static.
pub struct EngineCallbacks<E: EngineRenderer, F: ConsoleFontBackend, U: UtfFuncs> {
    /// C: `uiStatic.enableAlphaFactor`.
    pub enable_alpha_factor: bool,
    /// C: `uiStatic.alphaFactor` (zero until `UI_EnableAlphaFactor`).
    pub alpha_factor: f32,
    /// C: `uiStatic.hConsoleFont`.
    pub h_console_font: HFont,
    /// C: `ScreenWidth` = `(float)gpGlobals->scrWidth`.
    pub screen_width: f32,
    /// C: `ScreenHeight` = `(float)gpGlobals->scrHeight`.
    pub screen_height: f32,
    /// C: file-static `color` (line 50), set by `DrawSetTextColor`.
    pub text_color: u32,
    engine: E,
    font: F,
    utf: U,
}

impl<E: EngineRenderer, F: ConsoleFontBackend, U: UtfFuncs> EngineCallbacks<E, F, U> {
    pub fn new(engine: E, font: F, utf: U, screen_width: f32, screen_height: f32) -> Self {
        Self {
            enable_alpha_factor: false,
            alpha_factor: 0.0,
            h_console_font: 0,
            screen_width,
            screen_height,
            text_color: 0,
            engine,
            font,
            utf,
        }
    }

    pub fn engine(&self) -> &E {
        &self.engine
    }
    pub fn engine_mut(&mut self) -> &mut E {
        &mut self.engine
    }
    pub fn font(&self) -> &F {
        &self.font
    }
    pub fn font_mut(&mut self) -> &mut F {
        &mut self.font
    }
    pub fn utf(&self) -> &U {
        &self.utf
    }
    pub fn utf_mut(&mut self) -> &mut U {
        &mut self.utf
    }

    /// C++ `EngFuncs::PIC_Set` (lines 20-26): scale alpha by the
    /// factor when enabled, then forward to `pfnPIC_Set`.
    pub fn pic_set(&mut self, h_pic: HImage, r: i32, g: i32, b: i32, a: i32) {
        let a = scale_alpha(a, self.enable_alpha_factor, self.alpha_factor);
        self.engine.pfn_pic_set(h_pic, r, g, b, a);
    }

    /// C++ `EngFuncs::FillRGBA` (lines 28-34): same alpha scaling,
    /// then forward to `pfnFillRGBA`.
    pub fn fill_rgba(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        r: i32,
        g: i32,
        b: i32,
        a: i32,
    ) {
        let a = scale_alpha(a, self.enable_alpha_factor, self.alpha_factor);
        self.engine.pfn_fill_rgba(x, y, width, height, r, g, b, a);
    }

    /// C++ `EngFuncs::DrawLogo` (lines 36-42): suppressed entirely
    /// while the alpha factor is enabled; otherwise forwarded.
    pub fn draw_logo(&mut self, filename: &str, x: f32, y: f32, width: f32, height: f32) {
        if self.enable_alpha_factor {
            return;
        }
        self.engine.pfn_draw_logo(filename, x, y, width, height);
    }

    /// C++ `EngFuncs::DrawCharacter` (lines 45-48): direct forward —
    /// note the alpha factor is *not* applied to `ul_rgba` here.
    pub fn draw_character(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        ch: i32,
        ul_rgba: i32,
        h_font: HImage,
    ) {
        self.engine
            .pfn_draw_character(x, y, width, height, ch, ul_rgba, h_font);
    }

    /// C++ `EngFuncs::DrawSetTextColor` (lines 52-55): store
    /// `PackRGBA( r, g, b, alpha )` into the file-static `color`.
    pub fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32, alpha: i32) {
        self.text_color = pack_rgba(r, g, b, alpha);
    }

    /// C++ `EngFuncs::DrawConsoleString` (lines 57-69): box from
    /// `(x, y)` to the screen edge, console-font tall as char size,
    /// stored text color, `QM_TOPLEFT`; returns `UI_DrawString`'s
    /// result unchanged.
    pub fn draw_console_string(&mut self, x: i32, y: i32, string: &str) -> i32 {
        let pt = Point::new(x, y);
        let sz = remaining_size(pt.x, pt.y, self.screen_width, self.screen_height);
        let char_sz = self.font.get_font_tall(self.h_console_font);
        let color = self.text_color;
        self.font.draw_string(
            self.h_console_font,
            pt,
            sz,
            string,
            color,
            char_sz,
            QM_TOPLEFT,
        )
    }

    /// C++ `EngFuncs::ConsoleStringLen` (lines 71-74): delegate to
    /// `g_FontMgr.GetTextSize` with the console font; the C++
    /// out-parameters are returned as `(length, height)`.
    pub fn console_string_len(&mut self, string: &str) -> (i32, i32) {
        self.font.get_text_size(self.h_console_font, string)
    }

    /// C++ `EngFuncs::ConsoleCharacterHeight` (lines 76-79).
    pub fn console_character_height(&mut self) -> i32 {
        self.font.get_font_tall(self.h_console_font)
    }

    /// C++ `EngFuncs::UtfProcessChar` (lines 81-85) — "We have full
    /// unicode support now": verbatim forward to `Con_UtfProcessChar`.
    pub fn utf_process_char(&mut self, ch: i32) -> i32 {
        self.utf.con_utf_process_char(ch)
    }

    /// C++ `EngFuncs::UtfMoveLeft` (lines 87-90): verbatim forward.
    pub fn utf_move_left(&mut self, text: &str, pos: i32) -> i32 {
        self.utf.con_utf_move_left(text, pos)
    }

    /// C++ `EngFuncs::UtfMoveRight` (lines 92-95): verbatim forward.
    pub fn utf_move_right(&mut self, text: &str, pos: i32, length: i32) -> i32 {
        self.utf.con_utf_move_right(text, pos, length)
    }
}

/// [`EngineCallbacks`] wired with the `Null*` no-op backends: every
/// engine call is a safe no-op / zero until the integrator links the
/// real engine tables (or [`ConUtfFuncs`] for the UTF seam).
pub type NullEngineCallbacks =
    EngineCallbacks<NullEngineRenderer, NullConsoleFontBackend, NullUtfFuncs>;

impl NullEngineCallbacks {
    pub fn with_null_backends(screen_width: f32, screen_height: f32) -> Self {
        Self::new(
            NullEngineRenderer,
            NullConsoleFontBackend,
            NullUtfFuncs,
            screen_width,
            screen_height,
        )
    }
}

/// Compat alias for the pre-realization stub name; now the `Null*`
/// backends (calls are no-ops, not panics).
pub type TodoEngineCallbacks = NullEngineCallbacks;

impl TodoEngineCallbacks {
    pub fn with_todo_backends(screen_width: f32, screen_height: f32) -> Self {
        Self::with_null_backends(screen_width, screen_height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn callbacks(
    ) -> EngineCallbacks<RecordingEngineRenderer, RecordingConsoleFontBackend, RecordingUtfFuncs>
    {
        let mut cb = EngineCallbacks::new(
            RecordingEngineRenderer::default(),
            RecordingConsoleFontBackend::new(13, (0, 0), 0),
            RecordingUtfFuncs::default(),
            800.0,
            600.0,
        );
        cb.h_console_font = 7;
        cb
    }

    #[test]
    fn pack_rgba_matches_utils_h() {
        assert_eq!(pack_rgba(255, 0, 0, 255), 0xFFFF_0000);
        assert_eq!(pack_rgba(1, 2, 3, 4), 0x0401_0203);
        // C++ unsigned-int conversion wraps negatives.
        assert_eq!(pack_rgba(-1, -1, -1, -1), 0xFFFF_FFFF);
        assert_eq!(QM_TOPLEFT, 5);
        assert_eq!(DEFAULT_ALPHA, 255);
    }

    #[test]
    fn scale_alpha_only_when_enabled_and_truncates() {
        assert_eq!(scale_alpha(200, false, 0.0), 200);
        assert_eq!(scale_alpha(200, true, 0.5), 100);
        // C++ `int *= float` truncates toward zero: 201 * 0.5 = 100.5 -> 100.
        assert_eq!(scale_alpha(201, true, 0.5), 100);
        assert_eq!(scale_alpha(255, true, 1.0), 255);
    }

    #[test]
    fn pic_set_and_fill_rgba_scale_alpha() {
        let mut cb = callbacks();
        cb.pic_set(3, 10, 20, 30, 200);
        cb.fill_rgba(1, 2, 3, 4, 10, 20, 30, 200);
        assert_eq!(cb.engine().pic, vec![(3, 10, 20, 30, 200)]);
        assert_eq!(cb.engine().fill, vec![(1, 2, 3, 4, 10, 20, 30, 200)]);

        cb.enable_alpha_factor = true;
        cb.alpha_factor = 0.5;
        cb.pic_set(3, 10, 20, 30, 201);
        cb.fill_rgba(1, 2, 3, 4, 10, 20, 30, 200);
        assert_eq!(cb.engine().pic[1], (3, 10, 20, 30, 100));
        assert_eq!(cb.engine().fill[1], (1, 2, 3, 4, 10, 20, 30, 100));
    }

    #[test]
    fn draw_logo_suppressed_while_alpha_factor_enabled() {
        let mut cb = callbacks();
        cb.draw_logo("logo.avi", 1.0, 2.0, 3.0, 4.0);
        assert_eq!(cb.engine().logo.len(), 1);
        assert_eq!(cb.engine().logo[0].0, "logo.avi");

        cb.enable_alpha_factor = true;
        cb.alpha_factor = 0.25;
        cb.draw_logo("logo.avi", 1.0, 2.0, 3.0, 4.0);
        assert_eq!(cb.engine().logo.len(), 1, "must not forward while enabled");
    }

    #[test]
    fn draw_character_forwards_unscaled_even_with_alpha_factor() {
        let mut cb = callbacks();
        cb.enable_alpha_factor = true;
        cb.alpha_factor = 0.0;
        cb.draw_character(1, 2, 3, 4, 65, 0x1122_3344, 9);
        assert_eq!(
            cb.engine().character,
            vec![(1, 2, 3, 4, 65, 0x1122_3344, 9)]
        );
    }

    #[test]
    fn draw_set_text_color_stores_packed_color() {
        let mut cb = callbacks();
        assert_eq!(cb.text_color, 0, "C++ static starts zero-initialised");
        cb.draw_set_text_color(255, 128, 0, 255);
        assert_eq!(cb.text_color, 0xFFFF_8000);
        cb.draw_set_text_color(1, 2, 3, 4);
        assert_eq!(cb.text_color, pack_rgba(1, 2, 3, 4));
    }

    #[test]
    fn remaining_size_truncates_and_can_go_negative() {
        assert_eq!(remaining_size(10, 20, 800.0, 600.0), Size::new(790, 580));
        assert_eq!(remaining_size(10, 20, 800.9, 600.9), Size::new(790, 580));
        assert_eq!(remaining_size(900, 0, 800.0, 600.0), Size::new(-100, 600));
    }

    #[test]
    fn draw_console_string_uses_geometry_color_and_topleft() {
        let mut cb = callbacks();
        cb.font_mut().draw_ret = 42;
        cb.draw_set_text_color(10, 20, 30, 40);
        let n = cb.draw_console_string(10, 20, "hello");
        assert_eq!(n, 42);
        assert_eq!(cb.font().tall_calls, vec![7]);
        assert_eq!(cb.font().draws.len(), 1);
        let (font, pos, size, text, color, char_h, justify) = &cb.font().draws[0];
        assert_eq!(*font, 7);
        assert_eq!(*pos, Point::new(10, 20));
        assert_eq!(*size, Size::new(790, 580));
        assert_eq!(text, "hello");
        assert_eq!(*color, pack_rgba(10, 20, 30, 40));
        assert_eq!(*char_h, 13);
        assert_eq!(*justify, QM_TOPLEFT);
    }

    #[test]
    fn console_string_len_and_character_height_delegate() {
        let mut cb = callbacks();
        cb.font_mut().text_size = (123, 13);
        assert_eq!(cb.console_string_len("abc"), (123, 13));
        assert_eq!(cb.font().size_calls, vec![(7, "abc".to_string())]);
        assert_eq!(cb.console_character_height(), 13);
        assert_eq!(cb.font().tall_calls, vec![7]);
    }

    #[test]
    fn utf_functions_forward_verbatim() {
        let mut cb = callbacks();
        cb.utf_mut().process_ret = 0x0411;
        cb.utf_mut().left_ret = 3;
        cb.utf_mut().right_ret = 5;
        assert_eq!(cb.utf_process_char(0xD0), 0x0411);
        assert_eq!(cb.utf_move_left("abc", 4), 3);
        assert_eq!(cb.utf_move_right("abc", 4, 10), 5);
        assert_eq!(
            cb.utf().calls,
            vec![
                "process:208".to_string(),
                "left:abc:4".to_string(),
                "right:abc:4:10".to_string()
            ]
        );
    }

    #[test]
    fn null_backends_are_safe_noops_not_panics() {
        let mut cb = NullEngineCallbacks::with_null_backends(800.0, 600.0);
        // void engine forwards: silently dropped.
        cb.pic_set(0, 0, 0, 0, 255);
        cb.fill_rgba(0, 0, 1, 1, 0, 0, 0, 255);
        cb.draw_logo("logo.avi", 0.0, 0.0, 1.0, 1.0);
        cb.draw_character(0, 0, 1, 1, 65, 0, 0);
        // font zeros: nothing drawn, unknown tall/size.
        assert_eq!(cb.draw_console_string(0, 0, "hi"), 0);
        assert_eq!(cb.console_string_len("hi"), (0, 0));
        assert_eq!(cb.console_character_height(), 0);
        // utf C fallbacks: 0 = no complete char, left 0, right pos+1.
        assert_eq!(cb.utf_process_char(65), 0);
        assert_eq!(cb.utf_move_left("abc", 3), 0);
        assert_eq!(cb.utf_move_right("abc", 1, 3), 2);
        // compat constructor wires the same Null backends.
        let mut compat = TodoEngineCallbacks::with_todo_backends(800.0, 600.0);
        compat.pic_set(0, 0, 0, 0, 255);
        assert_eq!(compat.console_character_height(), 0);
    }

    #[test]
    fn trait_defaults_are_noop_zero() {
        struct Bare;
        impl EngineRenderer for Bare {}
        impl ConsoleFontBackend for Bare {}
        impl UtfFuncs for Bare {}
        let mut bare = Bare;
        bare.pfn_pic_set(0, 0, 0, 0, 0);
        bare.pfn_fill_rgba(0, 0, 0, 0, 0, 0, 0, 0);
        bare.pfn_draw_logo("x", 0.0, 0.0, 0.0, 0.0);
        bare.pfn_draw_character(0, 0, 0, 0, 0, 0, 0);
        assert_eq!(bare.get_font_tall(7), 0);
        assert_eq!(bare.get_text_size(7, "abc"), (0, 0));
        assert_eq!(
            bare.draw_string(
                7,
                Point::new(0, 0),
                Size::new(1, 1),
                "abc",
                0,
                0,
                QM_TOPLEFT
            ),
            0
        );
        assert_eq!(bare.con_utf_process_char(65), 0);
        assert_eq!(bare.con_utf_move_left("abc", 3), 0);
        assert_eq!(bare.con_utf_move_right("abc", 3, 3), 4);
    }

    #[test]
    fn con_utf_process_char_decodes_multibyte_per_utils_cpp() {
        let mut utf = ConUtfFuncs::default();
        // ASCII passes through; 0 resets and returns 0.
        assert_eq!(utf.con_utf_process_char(65), 65);
        assert_eq!(utf.con_utf_process_char(0), 0);
        // 2-byte: D0 B1 -> U+0431; first byte alone is incomplete (0).
        assert_eq!(utf.con_utf_process_char(0xD0), 0);
        assert_eq!(utf.con_utf_process_char(0xB1), 0x0431);
        // 3-byte: E2 82 AC -> U+20AC.
        assert_eq!(utf.con_utf_process_char(0xE2), 0);
        assert_eq!(utf.con_utf_process_char(0x82), 0);
        assert_eq!(utf.con_utf_process_char(0xAC), 0x20AC);
        // Stray continuation and >= 0xF8 lead bytes decode to 0.
        assert_eq!(utf.con_utf_process_char(0x80), 0);
        assert_eq!(utf.con_utf_process_char(0xF8), 0);
        // Reset mid-sequence drops the pending char.
        assert_eq!(utf.con_utf_process_char(0xD0), 0);
        assert_eq!(utf.con_utf_process_char(0), 0);
        assert_eq!(utf.con_utf_process_char(0xB1), 0);
    }

    #[test]
    fn con_utf_move_left_right_respect_char_boundaries() {
        // Bytes: a(0) D0(1) B1(2) D0(3) B2(4) — boundaries at 0,1,3,5.
        let text = "a\u{431}\u{432}";
        assert_eq!(text.len(), 5);
        let mut utf = ConUtfFuncs::default();
        assert_eq!(utf.con_utf_move_left(text, 1), 0);
        assert_eq!(utf.con_utf_move_left(text, 3), 1);
        assert_eq!(utf.con_utf_move_left(text, 5), 3);
        assert_eq!(utf.con_utf_move_right(text, 0, 5), 1);
        assert_eq!(utf.con_utf_move_right(text, 1, 5), 3);
        assert_eq!(utf.con_utf_move_right(text, 3, 5), 5);
        // Past-the-end scan finds nothing: C tail fallback pos + 1.
        assert_eq!(utf.con_utf_move_right(text, 5, 5), 6);
        // ASCII sanity: plain byte steps.
        assert_eq!(utf.con_utf_move_left("abc", 3), 2);
        assert_eq!(utf.con_utf_move_right("abc", 1, 3), 2);
    }

    #[test]
    fn engine_callbacks_forward_to_con_utf() {
        let mut cb = EngineCallbacks::new(
            RecordingEngineRenderer::default(),
            RecordingConsoleFontBackend::default(),
            ConUtfFuncs::default(),
            800.0,
            600.0,
        );
        assert_eq!(cb.utf_process_char(0xD0), 0);
        assert_eq!(cb.utf_process_char(0xB1), 0x0431);
        assert_eq!(cb.utf_move_left("a\u{431}x", 3), 1);
        assert_eq!(cb.utf_move_right("a\u{431}x", 1, 4), 3);
    }
}
