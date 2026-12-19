//! Port of `xash3d/engine/client/vgui/vgui_draw.c` (777 lines) +
//! `vgui_draw.h` (41 lines) — batch W3-B038.
//!
//! Faithful: texture registry (`g_textures`/`g_textureId`/`g_iBoundTexture`),
//! setup-drawing state prep (text/rect/image), quad vertex prep with
//! scr/scrInfo scaling, mouse-pos scaling, the 256-entry virtual-key
//! translation table (incl. the `K_KP_SLASH` double-assignment), cursor
//! selection, startup size bucketing and library-loader name resolution.
//! All of that math/prep is REAL and unit-tested as data.
//!
//! GL / SDL / engine / support-library calls go through local traits
//! (`GlBackend`, `PlatformBackend`, `VguiSupportBackend`, `LibraryLoader`)
//! with neutral defaults (no-op / 0 / false / None — integrator overrides).
//! [`RealGl`] поверх `GlBackend` — конкретное FFI-подмножество libGL
//! (стиль W3-B003): enable/blend/alpha/texenv/color/quads/bind/subimage.
//! Types that live elsewhere in the engine are minimal local copies
//! marked `// dedup: ...`.

// ---------------------------------------------------------------------------
// Constants from vgui_draw.h
// ---------------------------------------------------------------------------

/// `VGUI_MAX_TEXTURES` — "a half of total textures count".
pub const VGUI_MAX_TEXTURES: i32 = 2048;

/// Default support library name. dedup: `VGUI_SUPPORT_DLL` in
/// `engine/common/port.h` (`"libvgui_support." OS_LIB_EXT` on Linux,
/// `"../vgui_support." OS_LIB_EXT` in the other branch).
pub const VGUI_SUPPORT_DLL_DEFAULT: &str = "libvgui_support.so";

// ---------------------------------------------------------------------------
// Engine key codes. dedup: `engine/keydefs.h` (K_*), values verbatim.
// ---------------------------------------------------------------------------
pub const K_TAB: i32 = 9;
pub const K_ENTER: i32 = 13;
pub const K_ESCAPE: i32 = 27;
pub const K_SPACE: i32 = 32;
pub const K_BACKSPACE: i32 = 127;
pub const K_UPARROW: i32 = 128;
pub const K_DOWNARROW: i32 = 129;
pub const K_LEFTARROW: i32 = 130;
pub const K_RIGHTARROW: i32 = 131;
pub const K_ALT: i32 = 132;
pub const K_CTRL: i32 = 133;
pub const K_SHIFT: i32 = 134;
pub const K_F1: i32 = 135;
pub const K_F2: i32 = 136;
pub const K_F3: i32 = 137;
pub const K_F4: i32 = 138;
pub const K_F5: i32 = 139;
pub const K_F6: i32 = 140;
pub const K_F7: i32 = 141;
pub const K_F8: i32 = 142;
pub const K_F9: i32 = 143;
pub const K_F10: i32 = 144;
pub const K_F11: i32 = 145;
pub const K_F12: i32 = 146;
pub const K_INS: i32 = 147;
pub const K_DEL: i32 = 148;
pub const K_PGDN: i32 = 149;
pub const K_PGUP: i32 = 150;
pub const K_HOME: i32 = 151;
pub const K_END: i32 = 152;
pub const K_KP_HOME: i32 = 160;
pub const K_KP_UPARROW: i32 = 161;
pub const K_KP_PGUP: i32 = 162;
pub const K_KP_LEFTARROW: i32 = 163;
pub const K_KP_5: i32 = 164;
pub const K_KP_RIGHTARROW: i32 = 165;
pub const K_KP_END: i32 = 166;
pub const K_KP_DOWNARROW: i32 = 167;
pub const K_KP_PGDN: i32 = 168;
pub const K_KP_ENTER: i32 = 169;
pub const K_KP_INS: i32 = 170;
pub const K_KP_DEL: i32 = 171;
pub const K_KP_SLASH: i32 = 172;
pub const K_KP_MINUS: i32 = 173;
pub const K_KP_PLUS: i32 = 174;
pub const K_CAPSLOCK: i32 = 175;
pub const K_KP_NUMLOCK: i32 = 176;
pub const K_WIN: i32 = 177;
pub const K_PAUSE: i32 = 255;
pub const K_MWHEELDOWN: i32 = 239;
pub const K_MWHEELUP: i32 = 240;
pub const K_MOUSE1: i32 = 241;
pub const K_MOUSE2: i32 = 243;
pub const K_MOUSE3: i32 = 242;

// ---------------------------------------------------------------------------
// VGUI enums. dedup: `engine/vgui_api.h`, discriminants verbatim from 0.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum MouseCode {
    Left = 0,
    Right,
    Middle,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum KeyCode {
    Key0 = 0,
    Key1,
    Key2,
    Key3,
    Key4,
    Key5,
    Key6,
    Key7,
    Key8,
    Key9,
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Pad0,
    Pad1,
    Pad2,
    Pad3,
    Pad4,
    Pad5,
    Pad6,
    Pad7,
    Pad8,
    Pad9,
    PadDivide,
    PadMultiply,
    PadMinus,
    PadPlus,
    PadEnter,
    PadDecimal,
    LBracket,
    RBracket,
    Semicolon,
    Apostrophe,
    Backquote,
    Comma,
    Period,
    Slash,
    Backslash,
    Minus,
    Equal,
    Enter,
    Space,
    Backspace,
    Tab,
    Capslock,
    Numlock,
    Escape,
    Scrolllock,
    Insert,
    Delete,
    Home,
    End,
    Pageup,
    Pagedown,
    Break,
    LShift,
    RShift,
    LAlt,
    RAlt,
    LControl,
    RControl,
    LWin,
    RWin,
    App,
    Up,
    Left,
    Down,
    Right,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Last,
}

impl KeyCode {
    pub fn from_i32(v: i32) -> Option<Self> {
        Some(match v {
            0 => Self::Key0, 1 => Self::Key1, 2 => Self::Key2, 3 => Self::Key3,
            4 => Self::Key4, 5 => Self::Key5, 6 => Self::Key6, 7 => Self::Key7,
            8 => Self::Key8, 9 => Self::Key9, 10 => Self::KeyA, 11 => Self::KeyB,
            12 => Self::KeyC, 13 => Self::KeyD, 14 => Self::KeyE, 15 => Self::KeyF,
            16 => Self::KeyG, 17 => Self::KeyH, 18 => Self::KeyI, 19 => Self::KeyJ,
            20 => Self::KeyK, 21 => Self::KeyL, 22 => Self::KeyM, 23 => Self::KeyN,
            24 => Self::KeyO, 25 => Self::KeyP, 26 => Self::KeyQ, 27 => Self::KeyR,
            28 => Self::KeyS, 29 => Self::KeyT, 30 => Self::KeyU, 31 => Self::KeyV,
            32 => Self::KeyW, 33 => Self::KeyX, 34 => Self::KeyY, 35 => Self::KeyZ,
            36 => Self::Pad0, 37 => Self::Pad1, 38 => Self::Pad2, 39 => Self::Pad3,
            40 => Self::Pad4, 41 => Self::Pad5, 42 => Self::Pad6, 43 => Self::Pad7,
            44 => Self::Pad8, 45 => Self::Pad9, 46 => Self::PadDivide,
            47 => Self::PadMultiply, 48 => Self::PadMinus, 49 => Self::PadPlus,
            50 => Self::PadEnter, 51 => Self::PadDecimal, 52 => Self::LBracket,
            53 => Self::RBracket, 54 => Self::Semicolon, 55 => Self::Apostrophe,
            56 => Self::Backquote, 57 => Self::Comma, 58 => Self::Period,
            59 => Self::Slash, 60 => Self::Backslash, 61 => Self::Minus,
            62 => Self::Equal, 63 => Self::Enter, 64 => Self::Space,
            65 => Self::Backspace, 66 => Self::Tab, 67 => Self::Capslock,
            68 => Self::Numlock, 69 => Self::Escape, 70 => Self::Scrolllock,
            71 => Self::Insert, 72 => Self::Delete, 73 => Self::Home,
            74 => Self::End, 75 => Self::Pageup, 76 => Self::Pagedown,
            77 => Self::Break, 78 => Self::LShift, 79 => Self::RShift,
            80 => Self::LAlt, 81 => Self::RAlt, 82 => Self::LControl,
            83 => Self::RControl, 84 => Self::LWin, 85 => Self::RWin,
            86 => Self::App, 87 => Self::Up, 88 => Self::Left, 89 => Self::Down,
            90 => Self::Right, 91 => Self::F1, 92 => Self::F2, 93 => Self::F3,
            94 => Self::F4, 95 => Self::F5, 96 => Self::F6, 97 => Self::F7,
            98 => Self::F8, 99 => Self::F9, 100 => Self::F10, 101 => Self::F11,
            102 => Self::F12, 103 => Self::Last,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum KeyAction {
    Typed = 0,
    Pressed,
    Released,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum MouseAction {
    Pressed = 0,
    Released,
    Double,
    Wheel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum DefaultCursor {
    User = 0, // dc_user
    None,     // dc_none
    Arrow,    // dc_arrow
    IBeam,    // dc_ibeam
    Hourglass,// dc_hourglass
    Crosshair,// dc_crosshair
    UpArrow,  // dc_up
    SizeNwSe, // dc_sizenwse
    SizeNeSw, // dc_sizenesw
    SizeWe,   // dc_sizewe
    SizeNs,   // dc_sizens
    SizeAll,  // dc_sizeall
    No,       // dc_no
    Hand,     // dc_hand
    Last,     // dc_last
}

/// SDL system cursor kinds. dedup: SDL2 `SDL_SystemCursor` (platform layer).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemCursorKind {
    Arrow,
    IBeam,
    Wait,
    Crosshair,
    SizeNwSe,
    SizeNeSw,
    SizeWe,
    SizeNs,
    SizeAll,
    No,
    Hand,
}

/// `VGUI_InitCursors` mapping (SDL branch). `dc_none` and everything not
/// listed stay NULL (0); `dc_up` aliases ARROW exactly as in C. `dc_user`
/// is never assigned in C either.
pub const fn system_cursor_for(c: DefaultCursor) -> Option<SystemCursorKind> {
    Some(match c {
        DefaultCursor::Arrow | DefaultCursor::UpArrow => SystemCursorKind::Arrow,
        DefaultCursor::IBeam => SystemCursorKind::IBeam,
        DefaultCursor::Hourglass => SystemCursorKind::Wait,
        DefaultCursor::Crosshair => SystemCursorKind::Crosshair,
        DefaultCursor::SizeNwSe => SystemCursorKind::SizeNwSe,
        DefaultCursor::SizeNeSw => SystemCursorKind::SizeNeSw,
        DefaultCursor::SizeWe => SystemCursorKind::SizeWe,
        DefaultCursor::SizeNs => SystemCursorKind::SizeNs,
        DefaultCursor::SizeAll => SystemCursorKind::SizeAll,
        DefaultCursor::No => SystemCursorKind::No,
        DefaultCursor::Hand => SystemCursorKind::Hand,
        _ => return None,
    })
}

/// `VGUI_CursorSelect` visibility rule: hidden only for dc_user/dc_none.
pub const fn cursor_visible(c: DefaultCursor) -> bool {
    !matches!(c, DefaultCursor::User | DefaultCursor::None)
}

// ---------------------------------------------------------------------------
// Color table. dedup: `g_color_table[8]` in `engine/client/console.c:50`.
// ---------------------------------------------------------------------------
pub const COLOR_TABLE: [[u8; 4]; 8] = [
    [0, 0, 0, 255],       // black
    [255, 0, 0, 255],     // red
    [0, 255, 0, 255],     // green
    [255, 255, 0, 255],   // yellow
    [0, 0, 255, 255],     // blue
    [0, 255, 255, 255],   // cyan
    [255, 0, 255, 255],   // magenta
    [240, 180, 24, 255],  // default color (can be changed by user)
];

/// `VGUI_GetColor(i, j)`. C indexes unchecked; Rust panics out of range
/// (same UB-free analogue — callers pass table indices).
pub fn get_color(i: usize, j: usize) -> u8 {
    COLOR_TABLE[i][j]
}
pub fn get_color_checked(i: usize, j: usize) -> Option<u8> {
    COLOR_TABLE.get(i).and_then(|row| row.get(j).copied())
}

// ---------------------------------------------------------------------------
// Geometry prep (REAL math, no GL needed)
// ---------------------------------------------------------------------------

/// `vpoint_t`. dedup: `engine/vgui_api.h` (`vec2_t point, coord`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VPoint {
    pub point: [f32; 2],
    pub coord: [f32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadVertex {
    pub tex: [f32; 2],
    pub pos: [f32; 2],
}

/// `VGUI_DrawQuad` prep: 4 vertices UL, (lr.x,ul.y), LR, (ul.x,lr.y) with
/// texcoords mixed the same way, positions scaled by (xscale, yscale).
/// C asserts both pointers non-NULL.
pub fn quad_vertices(ul: &VPoint, lr: &VPoint, xscale: f32, yscale: f32) -> [QuadVertex; 4] {
    let v = |tex: [f32; 2], x: f32, y: f32| QuadVertex {
        tex,
        pos: [x * xscale, y * yscale],
    };
    [
        v(ul.coord, ul.point[0], ul.point[1]),
        v([lr.coord[0], ul.coord[1]], lr.point[0], ul.point[1]),
        v(lr.coord, lr.point[0], lr.point[1]),
        v([ul.coord[0], lr.coord[1]], ul.point[0], lr.point[1]),
    ]
}

/// Scale factors: `scr_width/scrInfo.iWidth`, `scr_height/scrInfo.iHeight`.
pub fn scale_factors(scr_w: f32, scr_h: f32, info_w: i32, info_h: i32) -> (f32, f32) {
    ((scr_w / info_w as f32), (scr_h / info_h as f32))
}

/// `VGUI_GetMousePos`/`VGui_MouseMove` scaling: float division, C casts
/// the quotient to `int` (truncation toward zero) — Rust `as i32` matches.
pub fn scale_pos(x: i32, y: i32, xscale: f32, yscale: f32) -> (i32, i32) {
    ((x as f32 / xscale) as i32, (y as f32 / yscale) as i32)
}

/// GL color prep shared by all three SetupDrawing* functions:
/// components truncated to u8, alpha is `255 - pColor[3]` (VGUI alpha is
/// inverted: 0 = opaque).
pub fn gl_color(p: &[i32; 4]) -> [u8; 4] {
    [
        p[0] as u8,
        p[1] as u8,
        p[2] as u8,
        255i32.wrapping_sub(p[3]) as u8,
    ]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AlphaFunc {
    Greater(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SetupState {
    pub color: [u8; 4],
    pub blend: bool,
    pub alpha_test: bool,
    pub alpha_func: Option<AlphaFunc>,
    pub tex_env_modulate: bool,
}

/// `VGUI_SetupDrawingRect`: BLEND on, ALPHA_TEST off, SRC_ALPHA/
/// ONE_MINUS_SRC_ALPHA, no tex-env call.
pub fn setup_rect_state(p: &[i32; 4]) -> SetupState {
    SetupState {
        color: gl_color(p),
        blend: true,
        alpha_test: false,
        alpha_func: None,
        tex_env_modulate: false,
    }
}

/// `VGUI_SetupDrawingText` and `VGUI_SetupDrawingImage` are byte-identical
/// in C: BLEND on, ALPHA_TEST on GREATER 0.0, same blend func, tex-env
/// MODULATE.
pub fn setup_text_state(p: &[i32; 4]) -> SetupState {
    SetupState {
        color: gl_color(p),
        blend: true,
        alpha_test: true,
        alpha_func: Some(AlphaFunc::Greater(0.0)),
        tex_env_modulate: true,
    }
}
pub fn setup_image_state(p: &[i32; 4]) -> SetupState {
    setup_text_state(p)
}

// ---------------------------------------------------------------------------
// Texture image descriptor. dedup: `rgbdata_t` (engine/renders? image.h),
// `PF_RGBA_32`, `IMAGE_HAS_COLOR|IMAGE_HAS_ALPHA`, `TF_IMAGE|TF_NEAREST`,
// `TEX_VGUI` — real numeric values live in the GL/image layer; local
// placeholders here only carry the distinguishing flags.
// ---------------------------------------------------------------------------
pub const IMAGE_HAS_COLOR: u32 = 1;
pub const IMAGE_HAS_ALPHA: u32 = 2;
pub const TF_IMAGE: u32 = 1;
pub const TF_NEAREST: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Rgba32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbImageDesc {
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub size: i32,
    pub format: PixelFormat,
    pub flags: u32,
    pub has_buffer: bool,
}

pub fn vgui_texture_name(id: i32) -> String {
    format!("*vgui{id}")
}

fn make_desc(id: i32, w: i32, h: i32, flags: u32, has_buffer: bool) -> RgbImageDesc {
    RgbImageDesc {
        name: vgui_texture_name(id),
        width: w,
        height: h,
        // C: `r_image.size = width * height * 4` (unchecked i32 mult).
        size: w.wrapping_mul(h).wrapping_mul(4),
        format: PixelFormat::Rgba32,
        flags,
        has_buffer,
    }
}

/// `VGUI_UploadTexture` descriptor: HAS_COLOR|HAS_ALPHA, buffer present.
pub fn upload_texture_desc(id: i32, w: i32, h: i32) -> RgbImageDesc {
    make_desc(id, w, h, IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA, true)
}

/// `VGUI_CreateTexture` descriptor: HAS_ALPHA only, buffer NULL,
/// loaded with TF_IMAGE|TF_NEAREST (vs TF_IMAGE for upload).
pub fn create_texture_desc(id: i32, w: i32, h: i32) -> RgbImageDesc {
    make_desc(id, w, h, IMAGE_HAS_ALPHA, false)
}

pub fn valid_texture_id(id: i32) -> bool {
    id > 0 && id < VGUI_MAX_TEXTURES
}

// ---------------------------------------------------------------------------
// Startup size bucketing + loader-name resolution (pure, from VGui_Startup)
// ---------------------------------------------------------------------------

/// Height floor 480; width bucketed up to the next of
/// 640/800/1024/1152/1280/1600; above 1600 unchanged unless the DLL_LOADER
/// branch applies (`is_dll_loader`: vguiloader contains ".dll").
pub fn normalize_startup_size(mut width: i32, mut height: i32, is_dll_loader: bool) -> (i32, i32) {
    if height < 480 {
        height = 480;
    }
    if width <= 640 {
        width = 640;
    } else if width <= 800 {
        width = 800;
    } else if width <= 1024 {
        width = 1024;
    } else if width <= 1152 {
        width = 1152;
    } else if width <= 1280 {
        width = 1280;
    } else if width <= 1600 {
        width = 1600;
    } else if is_dll_loader {
        width = 1600;
    }
    (width, height)
}

/// Loader-name resolution from `VGui_Startup`, in C order:
/// 1. `-vguilib` param given -> "vgui_support.dll" if it contains ".dll"
///    else the default support name;
/// 2. client lib contains ".dll" -> "vgui_support.dll" (overwrites);
/// 3. still empty -> `-vguiloader` param, else default.
pub fn resolve_vgui_loader(
    vguilib_param: Option<&str>,
    client_lib_is_dll: bool,
    vguiloader_param: Option<&str>,
    default: &str,
) -> String {
    let mut loader = String::new();
    if let Some(v) = vguilib_param {
        loader = if v.contains(".dll") {
            "vgui_support.dll".to_string()
        } else {
            default.to_string()
        };
    }
    if client_lib_is_dll {
        loader = "vgui_support.dll".to_string();
    }
    if loader.is_empty() {
        loader = match vguiloader_param {
            Some(p) => p.to_string(),
            None => default.to_string(),
        };
    }
    loader
}

// ---------------------------------------------------------------------------
// Key translation table (VGUI_InitKeyTranslationTable / VGUI_MapKey)
// ---------------------------------------------------------------------------

const fn build_key_table() -> [i32; 256] {
    let mut t = [-1i32; 256]; // Q_memset(..., -1, ...)
    const fn set(c: &mut [i32; 256], idx: i32, v: KeyCode) {
        c[idx as usize] = v as i32;
    }
    set(&mut t, '0' as i32, KeyCode::Key0);
    set(&mut t, '1' as i32, KeyCode::Key1);
    set(&mut t, '2' as i32, KeyCode::Key2);
    set(&mut t, '3' as i32, KeyCode::Key3);
    set(&mut t, '4' as i32, KeyCode::Key4);
    set(&mut t, '5' as i32, KeyCode::Key5);
    set(&mut t, '6' as i32, KeyCode::Key6);
    set(&mut t, '7' as i32, KeyCode::Key7);
    set(&mut t, '8' as i32, KeyCode::Key8);
    set(&mut t, '9' as i32, KeyCode::Key9);
    set(&mut t, 'A' as i32, KeyCode::KeyA); set(&mut t, 'a' as i32, KeyCode::KeyA);
    set(&mut t, 'B' as i32, KeyCode::KeyB); set(&mut t, 'b' as i32, KeyCode::KeyB);
    set(&mut t, 'C' as i32, KeyCode::KeyC); set(&mut t, 'c' as i32, KeyCode::KeyC);
    set(&mut t, 'D' as i32, KeyCode::KeyD); set(&mut t, 'd' as i32, KeyCode::KeyD);
    set(&mut t, 'E' as i32, KeyCode::KeyE); set(&mut t, 'e' as i32, KeyCode::KeyE);
    set(&mut t, 'F' as i32, KeyCode::KeyF); set(&mut t, 'f' as i32, KeyCode::KeyF);
    set(&mut t, 'G' as i32, KeyCode::KeyG); set(&mut t, 'g' as i32, KeyCode::KeyG);
    set(&mut t, 'H' as i32, KeyCode::KeyH); set(&mut t, 'h' as i32, KeyCode::KeyH);
    set(&mut t, 'I' as i32, KeyCode::KeyI); set(&mut t, 'i' as i32, KeyCode::KeyI);
    set(&mut t, 'J' as i32, KeyCode::KeyJ); set(&mut t, 'j' as i32, KeyCode::KeyJ);
    set(&mut t, 'K' as i32, KeyCode::KeyK); set(&mut t, 'k' as i32, KeyCode::KeyK);
    set(&mut t, 'L' as i32, KeyCode::KeyL); set(&mut t, 'l' as i32, KeyCode::KeyL);
    set(&mut t, 'M' as i32, KeyCode::KeyM); set(&mut t, 'm' as i32, KeyCode::KeyM);
    set(&mut t, 'N' as i32, KeyCode::KeyN); set(&mut t, 'n' as i32, KeyCode::KeyN);
    set(&mut t, 'O' as i32, KeyCode::KeyO); set(&mut t, 'o' as i32, KeyCode::KeyO);
    set(&mut t, 'P' as i32, KeyCode::KeyP); set(&mut t, 'p' as i32, KeyCode::KeyP);
    set(&mut t, 'Q' as i32, KeyCode::KeyQ); set(&mut t, 'q' as i32, KeyCode::KeyQ);
    set(&mut t, 'R' as i32, KeyCode::KeyR); set(&mut t, 'r' as i32, KeyCode::KeyR);
    set(&mut t, 'S' as i32, KeyCode::KeyS); set(&mut t, 's' as i32, KeyCode::KeyS);
    set(&mut t, 'T' as i32, KeyCode::KeyT); set(&mut t, 't' as i32, KeyCode::KeyT);
    set(&mut t, 'U' as i32, KeyCode::KeyU); set(&mut t, 'u' as i32, KeyCode::KeyU);
    set(&mut t, 'V' as i32, KeyCode::KeyV); set(&mut t, 'v' as i32, KeyCode::KeyV);
    set(&mut t, 'W' as i32, KeyCode::KeyW); set(&mut t, 'w' as i32, KeyCode::KeyW);
    set(&mut t, 'X' as i32, KeyCode::KeyX); set(&mut t, 'x' as i32, KeyCode::KeyX);
    set(&mut t, 'Y' as i32, KeyCode::KeyY); set(&mut t, 'y' as i32, KeyCode::KeyY);
    set(&mut t, 'Z' as i32, KeyCode::KeyZ); set(&mut t, 'z' as i32, KeyCode::KeyZ);
    // Numpad digits around K_KP_5 (164): offsets -5..+4.
    set(&mut t, K_KP_5 - 5, KeyCode::Pad0);
    set(&mut t, K_KP_5 - 4, KeyCode::Pad1);
    set(&mut t, K_KP_5 - 3, KeyCode::Pad2);
    set(&mut t, K_KP_5 - 2, KeyCode::Pad3);
    set(&mut t, K_KP_5 - 1, KeyCode::Pad4);
    set(&mut t, K_KP_5 - 0, KeyCode::Pad5);
    set(&mut t, K_KP_5 + 1, KeyCode::Pad6);
    set(&mut t, K_KP_5 + 2, KeyCode::Pad7);
    set(&mut t, K_KP_5 + 3, KeyCode::Pad8);
    set(&mut t, K_KP_5 + 4, KeyCode::Pad9);
    set(&mut t, K_KP_SLASH, KeyCode::PadDivide); // overwritten below, as in C
    set(&mut t, '*' as i32, KeyCode::PadMultiply);
    set(&mut t, K_KP_MINUS, KeyCode::PadMinus);
    set(&mut t, K_KP_PLUS, KeyCode::PadPlus);
    set(&mut t, K_KP_ENTER, KeyCode::PadEnter);
    // K_KP_DECIMAL assignment commented out in C.
    set(&mut t, '[' as i32, KeyCode::LBracket);
    set(&mut t, ']' as i32, KeyCode::RBracket);
    set(&mut t, ';' as i32, KeyCode::Semicolon);
    set(&mut t, '\'' as i32, KeyCode::Apostrophe);
    set(&mut t, '`' as i32, KeyCode::Backquote);
    set(&mut t, ',' as i32, KeyCode::Comma);
    set(&mut t, '.' as i32, KeyCode::Period);
    set(&mut t, K_KP_SLASH, KeyCode::Slash); // <-- final value wins (C bug kept)
    set(&mut t, '\\' as i32, KeyCode::Backslash);
    set(&mut t, '-' as i32, KeyCode::Minus);
    set(&mut t, '=' as i32, KeyCode::Equal);
    set(&mut t, K_ENTER, KeyCode::Enter);
    set(&mut t, K_SPACE, KeyCode::Space);
    set(&mut t, K_BACKSPACE, KeyCode::Backspace);
    set(&mut t, K_TAB, KeyCode::Tab);
    set(&mut t, K_CAPSLOCK, KeyCode::Capslock);
    set(&mut t, K_KP_NUMLOCK, KeyCode::Numlock);
    set(&mut t, K_ESCAPE, KeyCode::Escape);
    set(&mut t, K_INS, KeyCode::Insert);
    set(&mut t, K_DEL, KeyCode::Delete);
    set(&mut t, K_HOME, KeyCode::Home);
    set(&mut t, K_END, KeyCode::End);
    set(&mut t, K_PGUP, KeyCode::Pageup);
    set(&mut t, K_PGDN, KeyCode::Pagedown);
    set(&mut t, K_PAUSE, KeyCode::Break);
    set(&mut t, K_SHIFT, KeyCode::LShift); // SHIFT -> left SHIFT (C comment)
    set(&mut t, K_ALT, KeyCode::LAlt);     // ALT -> left ALT
    set(&mut t, K_CTRL, KeyCode::LControl); // CTRL -> left CTRL
    set(&mut t, K_WIN, KeyCode::LWin);
    set(&mut t, K_UPARROW, KeyCode::Up);
    set(&mut t, K_LEFTARROW, KeyCode::Left);
    set(&mut t, K_DOWNARROW, KeyCode::Down);
    set(&mut t, K_RIGHTARROW, KeyCode::Right);
    set(&mut t, K_F1, KeyCode::F1);
    set(&mut t, K_F2, KeyCode::F2);
    set(&mut t, K_F3, KeyCode::F3);
    set(&mut t, K_F4, KeyCode::F4);
    set(&mut t, K_F5, KeyCode::F5);
    set(&mut t, K_F6, KeyCode::F6);
    set(&mut t, K_F7, KeyCode::F7);
    set(&mut t, K_F8, KeyCode::F8);
    set(&mut t, K_F9, KeyCode::F9);
    set(&mut t, K_F10, KeyCode::F10);
    set(&mut t, K_F11, KeyCode::F11);
    set(&mut t, K_F12, KeyCode::F12);
    t
}

/// The translation table exactly as `VGUI_InitKeyTranslationTable` builds it.
pub const KEY_TABLE: [i32; 256] = build_key_table();

/// `VGUI_MapKey` raw result: -1 for out-of-range or unmapped keys.
pub fn map_key_raw(table: &[i32; 256], key_code: i32) -> i32 {
    if key_code < 0 || key_code as usize >= table.len() {
        -1
    } else {
        table[key_code as usize]
    }
}

/// `VGUI_MapKey` as enum: None wherever C yields -1.
pub fn map_key(table: &[i32; 256], key_code: i32) -> Option<KeyCode> {
    KeyCode::from_i32(map_key_raw(table, key_code))
}

// ---------------------------------------------------------------------------
// Backends (GL / SDL+engine / vgui_support lib / dynamic loader)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlCap {
    Blend,
    AlphaTest,
    Texture2d,
}

/// GL calls used by this file. Neutral defaults: no-op, `load_*` -> 0,
/// `texture_sizes` -> (0, 0). Реальный путь — [`RealGl`] (FFI libGL),
/// интегратор может переопределить любой метод.
/// dedup: `gl_local.h` pgl* wrappers, `GL_Bind`, `GL_LoadTextureInternal`,
/// `GL_SetTextureType`, `GL_FreeImage`, `R_GetTexture`.
pub trait GlBackend {
    fn enable(&mut self, _cap: GlCap) {}
    fn disable(&mut self, _cap: GlCap) {}
    fn blend_func_src_alpha(&mut self) {}
    fn alpha_func_greater(&mut self, _ref: f32) {}
    fn tex_env_modulate(&mut self) {}
    fn color4ub(&mut self, _c: [u8; 4]) {}
    fn begin_quads(&mut self) {}
    fn tex_coord2f(&mut self, _u: f32, _v: f32) {}
    fn vertex2f(&mut self, _x: f32, _y: f32) {}
    fn end(&mut self) {}
    /// `GL_Bind(XASH_TEXTURE0, tex)`; unit 0 = XASH_TEXTURE0.
    fn bind(&mut self, _tex: i32) {}
    fn load_texture_internal(&mut self, _desc: &RgbImageDesc, _flags: u32) -> i32 {
        0
    }
    fn set_texture_type_vgui(&mut self, _tex: i32) {}
    fn free_image(&mut self, _name: &str) {}
    fn tex_sub_image2d(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _rgba: &[u8]) {}
    /// `R_GetTexture(texnum)->{srcWidth, srcHeight}`.
    fn texture_sizes(&mut self, _tex: i32) -> (i32, i32) {
        (0, 0)
    }
    fn enable_texture(&mut self, enable: bool) {
        if enable {
            self.enable(GlCap::Texture2d)
        } else {
            self.disable(GlCap::Texture2d)
        }
    }
}

/// SDL cursor + engine-input calls. Neutral defaults: no-op, cursor
/// handle 0 (NULL), mouse pos (0, 0), utf-force — identity (символ как
/// есть; вызывающий гейтит через `utf8_enabled`, как в C).
/// dedup: SDL2 (`SDL_CreateSystemCursor` etc.), `CL_GetMousePosition`,
/// `SDLash_EnableTextInput`, `Con_UtfProcessCharForce` (console.c).
pub trait PlatformBackend {
    fn create_system_cursor(&mut self, _kind: SystemCursorKind) -> usize {
        0
    }
    fn set_cursor(&mut self, _handle: usize) {}
    fn set_relative_mouse_mode(&mut self, _on: bool) {}
    fn show_cursor(&mut self, _show: bool) {}
    fn get_relative_mouse_state(&mut self) {}
    fn enable_text_input(&mut self, _enable: bool, _force: bool) {}
    fn get_mouse_position(&mut self) -> (i32, i32) {
        (0, 0)
    }
    fn utf_process_char_force(&mut self, ch: i32) -> i32 {
        ch
    }
}

/// Callbacks supplied by the loaded vgui_support library (the tail of
/// `vguiapi_t` after `ProcessUtfChar`). Neutral defaults: no-op,
/// panel 0 (NULL).
/// dedup: `engine/vgui_api.h` `vguiapi_t` Startup..MouseMove fields.
pub trait VguiSupportBackend {
    fn startup(&mut self, _w: i32, _h: i32) {}
    fn shutdown(&mut self) {}
    fn paint(&mut self) {}
    /// Returns opaque panel pointer (`void*` -> usize, 0 = NULL).
    fn get_panel(&mut self) -> usize {
        0
    }
    fn mouse(&mut self, _action: MouseAction, _code: i32) {}
    fn key(&mut self, _action: KeyAction, _code: Option<KeyCode>) {}
    fn mouse_move(&mut self, _x: i32, _y: i32) {}
}

/// Dynamic library loading used by `VGui_Startup`/`VGui_Shutdown`.
/// dedup: `Com_LoadLibrary`, `Com_GetProcAddress`, `Com_FreeLibrary`,
/// `Com_GetLibraryError`, `Com_ResetLibraryError`, `FS_SysFileExists`,
/// `Sys_GetParmFromCmdLine` (common/library layer).
pub trait LibraryLoader {
    fn load_library(&mut self, _path: &str) -> Option<usize> {
        None
    }
    fn proc_exists(&mut self, _handle: usize, _name: &str) -> bool {
        false
    }
    fn free_library(&mut self, _handle: usize) {}
    fn reset_library_error(&mut self) {}
    fn library_error(&mut self) -> String {
        String::new()
    }
    fn sys_file_exists(&mut self, _path: &str) -> bool {
        false
    }
    fn parm_from_cmdline(&mut self, _name: &str) -> Option<String> {
        None
    }
}

/// Нейтральные бэкенды поверх дефолтов трейтов: пустые impl'ы — все
/// вызовы no-op/0/false/None, ничего не падает. Удобны интегратору
/// для выключенных подсистем и тестам.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullGlBackend;
impl GlBackend for NullGlBackend {}

#[derive(Debug, Default, Clone, Copy)]
pub struct NullPlatformBackend;
impl PlatformBackend for NullPlatformBackend {}

#[derive(Debug, Default, Clone, Copy)]
pub struct NullVguiSupportBackend;
impl VguiSupportBackend for NullVguiSupportBackend {}

#[derive(Debug, Default, Clone, Copy)]
pub struct NullLibraryLoader;
impl LibraryLoader for NullLibraryLoader {}

// ---------------------------------------------------------------------------
// RealGl: конкретное FFI-подмножество libGL (стиль W3-B003 RealGl).
// Контекст крейт не создаёт: вызовы идут в текущий GL-контекст
// интегратора. `GL_LoadTextureInternal`/`GL_SetTextureType`/`GL_FreeImage`/
// `R_GetTexture` — движковая обвязка: здесь заменены прямым
// glGenTextures/glTexImage2D, реестром имя->tex внутри RealGl и
// glGetTexLevelParameteriv (размер аллоцированного уровня 0).
// ---------------------------------------------------------------------------

pub type GlEnum = u32;
pub type GlInt = i32;

/// `GL_TEXTURE_2D`.
pub const GL_TEXTURE_2D: GlEnum = 0x0DE1;
pub const GL_BLEND_G: GlEnum = 0x0BE2;
pub const GL_ALPHA_TEST_G: GlEnum = 0x0BC0;
pub const GL_SRC_ALPHA: GlEnum = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: GlEnum = 0x0303;
pub const GL_GREATER: GlEnum = 0x0204;
pub const GL_TEXTURE_ENV: GlEnum = 0x2300;
pub const GL_TEXTURE_ENV_MODE: GlEnum = 0x2200;
pub const GL_MODULATE: GlEnum = 0x2100;
pub const GL_QUADS: GlEnum = 0x0007;
pub const GL_RGBA: GlEnum = 0x1908;
pub const GL_UNSIGNED_BYTE: GlEnum = 0x1401;
pub const GL_TEXTURE_WIDTH: GlEnum = 0x1000;
pub const GL_TEXTURE_HEIGHT: GlEnum = 0x1001;
pub const GL_TEXTURE_BINDING_2D: GlEnum = 0x8069;
pub const GL_TEXTURE_MIN_FILTER: GlEnum = 0x2801;
pub const GL_TEXTURE_MAG_FILTER: GlEnum = 0x2800;
pub const GL_TEXTURE_WRAP_S: GlEnum = 0x2802;
pub const GL_TEXTURE_WRAP_T: GlEnum = 0x2803;
pub const GL_CLAMP: GlEnum = 0x2900;
pub const GL_NEAREST: GlEnum = 0x2600;
pub const GL_LINEAR: GlEnum = 0x2601;

/// `GlCap` -> GL enum способности (Blend/AlphaTest/Texture2d).
pub const fn gl_cap_enum(cap: GlCap) -> GlEnum {
    match cap {
        GlCap::Blend => GL_BLEND_G,
        GlCap::AlphaTest => GL_ALPHA_TEST_G,
        GlCap::Texture2d => GL_TEXTURE_2D,
    }
}

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;

#[link(name = "GL")]
extern "C" {
    fn glEnable(cap: GlEnum);
    fn glDisable(cap: GlEnum);
    fn glBlendFunc(src: GlEnum, dst: GlEnum);
    fn glAlphaFunc(func: GlEnum, reference: f32);
    fn glTexEnvi(target: GlEnum, pname: GlEnum, param: GlInt);
    fn glColor4ub(r: u8, g: u8, b: u8, a: u8);
    fn glBegin(mode: GlEnum);
    fn glTexCoord2f(s: f32, t: f32);
    fn glVertex2f(x: f32, y: f32);
    fn glEnd();
    fn glBindTexture(target: GlEnum, tex: u32);
    fn glGenTextures(n: GlInt, textures: *mut u32);
    fn glDeleteTextures(n: GlInt, textures: *const u32);
    fn glTexImage2D(
        target: GlEnum, level: GlInt, internalformat: GlInt, width: GlInt,
        height: GlInt, border: GlInt, format: GlEnum, ty: GlEnum,
        pixels: *const c_void,
    );
    fn glTexSubImage2D(
        target: GlEnum, level: GlInt, xoffset: GlInt, yoffset: GlInt,
        width: GlInt, height: GlInt, format: GlEnum, ty: GlEnum,
        pixels: *const c_void,
    );
    fn glTexParameteri(target: GlEnum, pname: GlEnum, param: GlInt);
    fn glGetTexLevelParameteriv(target: GlEnum, level: GlInt, pname: GlEnum, params: *mut GlInt);
    fn glGetIntegerv(pname: GlEnum, params: *mut GlInt);
    fn glGetError() -> GlEnum;
}

/// Реальный GL-бэкенд поверх [`GlBackend`]: каждый метод — прямой вызов
/// `gl*` в текущий контекст. Исключения движковой обвязки (см. секцию
/// выше): `set_texture_type_vgui` только ведёт реестр TEX_VGUI-текстур
/// (GL-аналога нет), `load_texture_internal` аллоцирует через
/// glGenTextures+glTexImage2D (пиксели — NULL: `RgbImageDesc` буфера
/// не несёт, как `has_buffer=false` в C для CreateTexture),
/// `free_image` удаляет по имени из внутреннего реестра.
#[derive(Debug, Default)]
pub struct RealGl {
    textures_by_name: HashMap<String, i32>,
    vgui_textures: HashSet<i32>,
}

impl RealGl {
    pub fn new() -> Self {
        Self::default()
    }
    /// `glGetError()` текущего контекста (GL_NO_ERROR = 0 при успехе).
    pub fn get_error(&self) -> GlEnum {
        unsafe { glGetError() }
    }
    /// Текстура помечалась ли через `set_texture_type_vgui` (TEX_VGUI).
    pub fn is_vgui_texture(&self, tex: i32) -> bool {
        self.vgui_textures.contains(&tex)
    }
    /// GL-текстура по имени (`*vgui{id}`), загруженная через этот RealGl.
    pub fn texture_for_name(&self, name: &str) -> Option<i32> {
        self.textures_by_name.get(name).copied()
    }
}

impl GlBackend for RealGl {
    fn enable(&mut self, cap: GlCap) {
        unsafe { glEnable(gl_cap_enum(cap)) }
    }
    fn disable(&mut self, cap: GlCap) {
        unsafe { glDisable(gl_cap_enum(cap)) }
    }
    fn blend_func_src_alpha(&mut self) {
        unsafe { glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA) }
    }
    fn alpha_func_greater(&mut self, reference: f32) {
        unsafe { glAlphaFunc(GL_GREATER, reference) }
    }
    fn tex_env_modulate(&mut self) {
        unsafe { glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE as GlInt) }
    }
    fn color4ub(&mut self, c: [u8; 4]) {
        unsafe { glColor4ub(c[0], c[1], c[2], c[3]) }
    }
    fn begin_quads(&mut self) {
        unsafe { glBegin(GL_QUADS) }
    }
    fn tex_coord2f(&mut self, u: f32, v: f32) {
        unsafe { glTexCoord2f(u, v) }
    }
    fn vertex2f(&mut self, x: f32, y: f32) {
        unsafe { glVertex2f(x, y) }
    }
    fn end(&mut self) {
        unsafe { glEnd() }
    }
    fn bind(&mut self, tex: i32) {
        unsafe { glBindTexture(GL_TEXTURE_2D, tex.max(0) as u32) }
    }
    fn load_texture_internal(&mut self, desc: &RgbImageDesc, flags: u32) -> i32 {
        if desc.width <= 0 || desc.height <= 0 {
            return 0;
        }
        let mut tex: u32 = 0;
        unsafe {
            glGenTextures(1, &mut tex);
            if tex == 0 {
                return 0;
            }
            glBindTexture(GL_TEXTURE_2D, tex);
            let filter = if flags & TF_NEAREST != 0 { GL_NEAREST } else { GL_LINEAR };
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, filter as GlInt);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, filter as GlInt);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP as GlInt);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP as GlInt);
            glTexImage2D(
                GL_TEXTURE_2D, 0, GL_RGBA as GlInt, desc.width, desc.height, 0,
                GL_RGBA, GL_UNSIGNED_BYTE, std::ptr::null(),
            );
        }
        let tex = tex as i32;
        self.textures_by_name.insert(desc.name.clone(), tex);
        tex
    }
    fn set_texture_type_vgui(&mut self, tex: i32) {
        self.vgui_textures.insert(tex);
    }
    fn free_image(&mut self, name: &str) {
        if let Some(tex) = self.textures_by_name.remove(name) {
            if tex > 0 {
                unsafe { glDeleteTextures(1, &(tex as u32)) };
            }
            self.vgui_textures.remove(&tex);
        }
    }
    fn tex_sub_image2d(&mut self, x: i32, y: i32, w: i32, h: i32, rgba: &[u8]) {
        if w <= 0 || h <= 0 || rgba.is_empty() {
            return;
        }
        unsafe {
            glTexSubImage2D(
                GL_TEXTURE_2D, 0, x, y, w, h, GL_RGBA, GL_UNSIGNED_BYTE,
                rgba.as_ptr().cast(),
            )
        }
    }
    fn texture_sizes(&mut self, tex: i32) -> (i32, i32) {
        if tex <= 0 {
            return (0, 0);
        }
        unsafe {
            let mut prev: GlInt = 0;
            glGetIntegerv(GL_TEXTURE_BINDING_2D, &mut prev);
            glBindTexture(GL_TEXTURE_2D, tex as u32);
            let (mut w, mut h) = (0 as GlInt, 0 as GlInt);
            glGetTexLevelParameteriv(GL_TEXTURE_2D, 0, GL_TEXTURE_WIDTH, &mut w);
            glGetTexLevelParameteriv(GL_TEXTURE_2D, 0, GL_TEXTURE_HEIGHT, &mut h);
            glBindTexture(GL_TEXTURE_2D, prev.max(0) as u32);
            (w, h)
        }
    }
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VguiError {
    /// `VGUI_GenerateTexture` at the limit (C: Sys_Error, fatal).
    TextureLimitExceeded,
    BadTexture(i32),
}

impl std::fmt::Display for VguiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VguiError::TextureLimitExceeded => {
                write!(f, "VGUI_GenerateTexture: VGUI_MAX_TEXTURES limit exceeded")
            }
            VguiError::BadTexture(id) => write!(f, "bad texture {id}"),
        }
    }
}
impl std::error::Error for VguiError {}

// ---------------------------------------------------------------------------
// State: file-scope globals of vgui_draw.c, grouped.
// ---------------------------------------------------------------------------
pub struct VGuiDraw {
    /// `g_textures[VGUI_MAX_TEXTURES]` — GL texture numbers by VGUI id.
    pub textures: [i32; VGUI_MAX_TEXTURES as usize],
    /// `g_textureId` — last generated id (monotonic, never decremented).
    pub texture_id: i32,
    /// `g_iBoundTexture`.
    pub bound_texture: i32,
    /// `vgui.initialized`.
    pub initialized: bool,
    /// `static qboolean failed` inside `VGui_Startup` (latched forever).
    pub failed: bool,
    /// `s_currentCursor`.
    pub current_cursor: DefaultCursor,
    /// `host.mouse_visible`.
    pub mouse_visible: bool,
    /// `s_pDefaultCursor[20]` SDL handles (0 = NULL).
    pub cursors: [usize; 20],
    /// `s_pVGuiSupport` handle (0 = NULL).
    pub support_handle: usize,
    /// `s_pVirtualKeyTrans` + its `bInitted` guard.
    pub key_table: [i32; 256],
    pub key_table_initted: bool,
    /// MsgDev output sinks (C logs via MsgDev; kept as data for tests).
    pub log: Vec<String>,
    // Engine inputs (dedup: scr_width/scr_height cvars, clgame.scrInfo,
    // cls.state/key_dest, cl.refdef.paused, tr.defaultTexture, cls.fillImage,
    // vgui_utf8 cvar) — plain fields the orchestrator wires up.
    pub scr_width: f32,
    pub scr_height: f32,
    pub scr_info_w: i32,
    pub scr_info_h: i32,
    pub state_active: bool,
    pub key_dest_game: bool,
    pub paused: bool,
    pub utf8_enabled: bool,
    pub default_texture: i32,
    pub fill_image: i32,
}

impl Default for VGuiDraw {
    fn default() -> Self {
        Self::new()
    }
}

impl VGuiDraw {
    pub fn new() -> Self {
        VGuiDraw {
            textures: [0; VGUI_MAX_TEXTURES as usize],
            texture_id: 0,
            bound_texture: 0,
            initialized: false,
            failed: false,
            current_cursor: DefaultCursor::User, // enum zero-value in C
            mouse_visible: false,
            cursors: [0; 20],
            support_handle: 0,
            key_table: [-1; 256],
            key_table_initted: false,
            log: Vec::new(),
            scr_width: 0.0,
            scr_height: 0.0,
            scr_info_w: 0,
            scr_info_h: 0,
            state_active: false,
            key_dest_game: false,
            paused: false,
            utf8_enabled: false,
            default_texture: 0,
            fill_image: 0,
        }
    }

    pub fn scales(&self) -> (f32, f32) {
        scale_factors(self.scr_width, self.scr_height, self.scr_info_w, self.scr_info_h)
    }

    // --- vgui_draw.h API ---------------------------------------------------

    /// `VGui_IsActive`.
    pub fn is_active(&self) -> bool {
        self.initialized
    }

    /// `VGui_RunFrame` — stub in C, faithfully a no-op.
    pub fn run_frame(&mut self) {}

    /// `VGui_Paint`: forwards only when initialized.
    pub fn paint(&mut self, support: &mut dyn VguiSupportBackend) {
        if self.initialized {
            support.paint();
        }
    }

    /// `pfnVGui_GetPanel`: panel pointer when initialized, else NULL.
    pub fn get_panel(&mut self, support: &mut dyn VguiSupportBackend) -> usize {
        if self.initialized {
            support.get_panel()
        } else {
            0
        }
    }

    // --- engine-exported helpers (vguiapi_t engine side) -------------------

    /// `VGUI_IsInGame`: `cls.state == ca_active && cls.key_dest == key_game`.
    pub fn is_in_game(&self) -> bool {
        self.state_active && self.key_dest_game
    }

    /// `VGUI_GetMousePos`: scale CL_GetMousePosition by scr/scrInfo.
    pub fn get_mouse_pos(&mut self, platform: &mut dyn PlatformBackend) -> (i32, i32) {
        let (x, y) = platform.get_mouse_position();
        let (xs, ys) = self.scales();
        scale_pos(x, y, xs, ys)
    }

    /// `VGUI_UtfProcessChar`: force-process only when `vgui_utf8` is on.
    pub fn utf_process_char(&mut self, platform: &mut dyn PlatformBackend, ch: i32) -> i32 {
        if self.utf8_enabled {
            platform.utf_process_char_force(ch)
        } else {
            ch
        }
    }

    /// `VGUI_SetVisible`.
    pub fn set_visible(&mut self, platform: &mut dyn PlatformBackend, state: bool) {
        self.mouse_visible = state;
        platform.show_cursor(state);
        if !state {
            platform.get_relative_mouse_state();
        }
        platform.enable_text_input(state, true);
    }

    /// `VGUI_InitCursors` (SDL branch): create the listed system cursors,
    /// leave the rest NULL, then set the arrow cursor.
    pub fn init_cursors(&mut self, platform: &mut dyn PlatformBackend) {
        let listed = [
            DefaultCursor::Arrow,
            DefaultCursor::IBeam,
            DefaultCursor::Hourglass,
            DefaultCursor::Crosshair,
            DefaultCursor::UpArrow,
            DefaultCursor::SizeNwSe,
            DefaultCursor::SizeNeSw,
            DefaultCursor::SizeWe,
            DefaultCursor::SizeNs,
            DefaultCursor::SizeAll,
            DefaultCursor::No,
            DefaultCursor::Hand,
        ];
        for c in listed {
            if let Some(kind) = system_cursor_for(c) {
                let h = platform.create_system_cursor(kind);
                self.cursors[c as usize] = h;
            }
        }
        let arrow = self.cursors[DefaultCursor::Arrow as usize];
        platform.set_cursor(arrow);
    }

    /// `VGUI_CursorSelect`. Order preserved from C: the SDL block runs
    /// BEFORE the same-cursor early-out, and `s_currentCursor`/visibility
    /// update happens after it.
    pub fn cursor_select(&mut self, platform: &mut dyn PlatformBackend, cursor: DefaultCursor) {
        if !self.key_dest_game || self.paused {
            return;
        }
        let visible = cursor_visible(cursor);
        if self.mouse_visible {
            platform.set_relative_mouse_mode(false);
            platform.set_cursor(self.cursors[cursor as usize]);
            platform.show_cursor(true);
        } else {
            platform.show_cursor(false);
            // C: dead `if (host.mouse_visible) SDL_GetRelativeMouseState`
            // inside the else — unreachable, kept unreachable.
        }
        if self.current_cursor == cursor {
            return;
        }
        self.current_cursor = cursor;
        self.mouse_visible = visible;
    }

    // --- key events ---------------------------------------------------------

    /// `VGUI_InitKeyTranslationTable` (idempotent via bInitted).
    pub fn init_key_translation_table(&mut self) {
        if self.key_table_initted {
            return;
        }
        self.key_table_initted = true;
        self.key_table = KEY_TABLE;
    }

    /// `VGUI_MapKey` raw (-1 sentinel).
    pub fn map_key_raw(&mut self, key_code: i32) -> i32 {
        self.init_key_translation_table();
        map_key_raw(&self.key_table, key_code)
    }

    /// `VGUI_MapKey` as enum (None == C's -1).
    pub fn map_key(&mut self, key_code: i32) -> Option<KeyCode> {
        KeyCode::from_i32(self.map_key_raw(key_code))
    }

    /// `VGui_KeyEvent` dispatch. `down`: 0 released, 1 pressed, 2 typed
    /// (any other nonzero is "pressed" per the C ternary).
    pub fn key_event(
        &mut self,
        platform: &mut dyn PlatformBackend,
        support: &mut dyn VguiSupportBackend,
        key: i32,
        down: i32,
    ) {
        if !self.initialized {
            return;
        }
        if self.mouse_visible {
            platform.enable_text_input(true, false);
        }
        match classify_key_event(key, down, self.map_key(key)) {
            KeyEventOutcome::Ignored => {}
            KeyEventOutcome::Mouse(action, code) => support.mouse(action, code),
            KeyEventOutcome::Key(action, code) => support.key(action, code),
        }
    }

    /// `VGui_MouseMove`: scaled, only when initialized.
    pub fn mouse_move(&mut self, support: &mut dyn VguiSupportBackend, x: i32, y: i32) {
        if self.initialized {
            let (xs, ys) = self.scales();
            let (sx, sy) = scale_pos(x, y, xs, ys);
            support.mouse_move(sx, sy);
        }
    }

    // --- drawing backend (GAME_EXPORT) --------------------------------------

    /// `VGUI_DrawInit`: zero texture table, reset counters.
    pub fn draw_init(&mut self) {
        self.textures = [0; VGUI_MAX_TEXTURES as usize];
        self.texture_id = 0;
        self.bound_texture = 0;
    }

    /// `VGUI_DrawShutdown`: free "*vgui{i}" for i in 1..g_textureId.
    pub fn draw_shutdown(&mut self, gl: &mut dyn GlBackend) {
        for i in 1..self.texture_id {
            gl.free_image(&vgui_texture_name(i));
        }
    }

    /// `VGUI_GenerateTexture`: pre-increment, limit is fatal in C
    /// (Sys_Error); here `Err` and texture_id stays incremented, as in C
    /// the increment happens before the check.
    pub fn generate_texture(&mut self) -> Result<i32, VguiError> {
        self.texture_id = self.texture_id.wrapping_add(1);
        if self.texture_id >= VGUI_MAX_TEXTURES {
            return Err(VguiError::TextureLimitExceeded);
        }
        Ok(self.texture_id)
    }

    fn bad_texture_log(&mut self, what: &str, id: i32) {
        self.log
            .push(format!("{what}: bad texture {id}. Ignored"));
    }

    /// `VGUI_UploadTexture`: TF_IMAGE, HAS_COLOR|HAS_ALPHA, binds after.
    pub fn upload_texture(
        &mut self,
        gl: &mut dyn GlBackend,
        id: i32,
        _buffer: &[u8],
        width: i32,
        height: i32,
    ) -> Result<i32, VguiError> {
        if !valid_texture_id(id) {
            self.bad_texture_log("VGUI_UploadTexture", id);
            return Err(VguiError::BadTexture(id));
        }
        let desc = upload_texture_desc(id, width, height);
        let tex = gl.load_texture_internal(&desc, TF_IMAGE);
        gl.set_texture_type_vgui(tex);
        self.textures[id as usize] = tex;
        self.bound_texture = id;
        Ok(tex)
    }

    /// `VGUI_CreateTexture`: TF_IMAGE|TF_NEAREST, HAS_ALPHA, no buffer.
    pub fn create_texture(
        &mut self,
        gl: &mut dyn GlBackend,
        id: i32,
        width: i32,
        height: i32,
    ) -> Result<i32, VguiError> {
        if !valid_texture_id(id) {
            self.bad_texture_log("VGUI_CreateTexture", id);
            return Err(VguiError::BadTexture(id));
        }
        let desc = create_texture_desc(id, width, height);
        let tex = gl.load_texture_internal(&desc, TF_IMAGE | TF_NEAREST);
        gl.set_texture_type_vgui(tex);
        self.textures[id as usize] = tex;
        self.bound_texture = id;
        Ok(tex)
    }

    /// `VGUI_UploadTextureBlock`: rejects bad id, zero GL texture and the
    /// fill image; otherwise TexSubImage2D + bind bookkeeping.
    pub fn upload_texture_block(
        &mut self,
        gl: &mut dyn GlBackend,
        id: i32,
        draw_x: i32,
        draw_y: i32,
        rgba: &[u8],
        block_w: i32,
        block_h: i32,
    ) -> Result<(), VguiError> {
        if !valid_texture_id(id)
            || self.textures[id as usize] == 0
            || self.textures[id as usize] == self.fill_image
        {
            self.bad_texture_log("VGUI_UploadTextureBlock", id);
            return Err(VguiError::BadTexture(id));
        }
        gl.tex_sub_image2d(draw_x, draw_y, block_w, block_h, rgba);
        self.bound_texture = id;
        Ok(())
    }

    fn apply_setup(&mut self, gl: &mut dyn GlBackend, st: &SetupState) {
        gl.enable(GlCap::Blend);
        if st.alpha_test {
            gl.enable(GlCap::AlphaTest);
        } else {
            gl.disable(GlCap::AlphaTest);
        }
        if let Some(AlphaFunc::Greater(r)) = st.alpha_func {
            gl.alpha_func_greater(r);
        }
        gl.blend_func_src_alpha();
        if st.tex_env_modulate {
            gl.tex_env_modulate();
        }
        gl.color4ub(st.color);
    }

    /// `VGUI_SetupDrawingRect`.
    pub fn setup_drawing_rect(&mut self, gl: &mut dyn GlBackend, p: &[i32; 4]) -> SetupState {
        let st = setup_rect_state(p);
        self.apply_setup(gl, &st);
        st
    }

    /// `VGUI_SetupDrawingText`.
    pub fn setup_drawing_text(&mut self, gl: &mut dyn GlBackend, p: &[i32; 4]) -> SetupState {
        let st = setup_text_state(p);
        self.apply_setup(gl, &st);
        st
    }

    /// `VGUI_SetupDrawingImage` — identical to text in C.
    pub fn setup_drawing_image(&mut self, gl: &mut dyn GlBackend, p: &[i32; 4]) -> SetupState {
        let st = setup_image_state(p);
        self.apply_setup(gl, &st);
        st
    }

    /// `VGUI_BindTexture`: unknown id falls back to slot 1 (the
    /// "bogus index 2700 in GoldSrc" note), bound unconditionally.
    pub fn bind_texture(&mut self, gl: &mut dyn GlBackend, mut id: i32) {
        if valid_texture_id(id) && self.textures[id as usize] != 0 {
            gl.bind(self.textures[id as usize]);
            self.bound_texture = id;
        } else {
            id = 1;
            self.bound_texture = 1;
            gl.bind(self.textures[id as usize]);
        }
    }

    /// Texture number `VGUI_GetTextureSizes` would query: bound texture,
    /// or `tr.defaultTexture` when nothing is bound.
    pub fn texnum_for_sizes(&self) -> i32 {
        if self.bound_texture != 0 {
            self.textures[self.bound_texture as usize]
        } else {
            self.default_texture
        }
    }

    /// `VGUI_GetTextureSizes`: NULL out-params are skipped (C `if (width)`).
    pub fn get_texture_sizes(
        &mut self,
        gl: &mut dyn GlBackend,
        width: Option<&mut i32>,
        height: Option<&mut i32>,
    ) {
        let texnum = self.texnum_for_sizes();
        let (w, h) = gl.texture_sizes(texnum);
        if let Some(wp) = width {
            *wp = w;
        }
        if let Some(hp) = height {
            *hp = h;
        }
    }

    /// `VGUI_EnableTexture`.
    pub fn enable_texture(&mut self, gl: &mut dyn GlBackend, enable: bool) {
        gl.enable_texture(enable);
    }

    /// `VGUI_DrawQuad`: scaled prep fed to GL in C order.
    pub fn draw_quad(&mut self, gl: &mut dyn GlBackend, ul: &VPoint, lr: &VPoint) {
        let (xs, ys) = self.scales();
        let verts = quad_vertices(ul, lr, xs, ys);
        gl.begin_quads();
        for v in &verts {
            gl.tex_coord2f(v.tex[0], v.tex[1]);
            gl.vertex2f(v.pos[0], v.pos[1]);
        }
        gl.end();
    }

    // --- startup / shutdown (VGui_Startup / VGui_Shutdown) -------------------

    /// `VGui_Startup(width, height)`. Library loading goes through the
    /// loader trait; the internal-gamelibs branch loads "client" /
    /// "InitVGUISupportAPI" first and (as in C) still continues into the
    /// external load afterwards. `default_lib` is `VGUI_SUPPORT_DLL`;
    /// `dll_loader_build` folds in the `DLL_LOADER` compile-time branch.
    pub fn startup(
        &mut self,
        loader: &mut dyn LibraryLoader,
        platform: &mut dyn PlatformBackend,
        support: &mut dyn VguiSupportBackend,
        width: i32,
        height: i32,
        client_lib_is_dll: bool,
        default_lib: &str,
        dll_loader_build: bool,
    ) {
        if self.failed {
            return;
        }
        let mut last_loader = String::new();
        if !self.initialized {
            // XASH_INTERNAL_GAMELIBS branch.
            if let Some(h) = loader.load_library("client") {
                if loader.proc_exists(h, "InitVGUISupportAPI") {
                    self.support_handle = h;
                    self.initialized = true;
                    self.init_cursors(platform);
                    self.log
                        .push("vgui_support: found internal client support".into());
                }
            }
            loader.reset_library_error();

            // HACKHACK: preload -vguilib so deps resolve against it.
            let vguilib = loader.parm_from_cmdline("-vguilib");
            if let Some(ref v) = vguilib {
                last_loader = if v.contains(".dll") {
                    "vgui_support.dll".into()
                } else {
                    default_lib.into()
                };
                if loader.load_library(v).is_none() {
                    self.log.push(
                        "VGUI preloading failed. Default library will be used!".into(),
                    );
                }
            }

            let vguiloader_param = if last_loader.is_empty() && !client_lib_is_dll {
                loader.parm_from_cmdline("-vguiloader")
            } else {
                None
            };
            let loader_name = resolve_vgui_loader(
                vguilib.as_deref(),
                client_lib_is_dll,
                vguiloader_param.as_deref(),
                default_lib,
            );
            last_loader = loader_name.clone();

            match loader.load_library(&loader_name) {
                Some(h) => {
                    self.support_handle = h;
                    if loader.proc_exists(h, "InitAPI") {
                        self.initialized = true;
                        self.init_cursors(platform);
                    } else {
                        self.log.push(
                            "Failed to find vgui_support library entry point!".into(),
                        );
                    }
                }
                None => match loader.load_library(&format!("../{loader_name}")) {
                    Some(h) => {
                        self.support_handle = h;
                        if loader.proc_exists(h, "InitAPI") {
                            self.initialized = true;
                            self.init_cursors(platform);
                        } else {
                            self.log.push(
                                "Failed to find vgui_support library entry point!".into(),
                            );
                        }
                    }
                    None => {
                        if loader.sys_file_exists(&loader_name) {
                            let e = loader.library_error();
                            self.log.push(format!(
                                "Failed to load vgui_support library: {e}"
                            ));
                        } else {
                            self.log.push("vgui_support: not found".into());
                        }
                    }
                },
            }
        }

        let is_dll = dll_loader_build && last_loader.contains(".dll");
        let (w, h) = normalize_startup_size(width, height, is_dll);
        if self.initialized {
            support.startup(w, h);
        } else {
            self.failed = true;
        }
    }

    /// `VGui_Shutdown`: support Shutdown, free library, clear state.
    pub fn shutdown(&mut self, loader: &mut dyn LibraryLoader, support: &mut dyn VguiSupportBackend) {
        if self.initialized {
            // C calls vgui.Shutdown unconditionally when the pointer is
            // set; after a successful InitAPI it always is.
            support.shutdown();
        }
        if self.support_handle != 0 {
            let h = self.support_handle;
            loader.free_library(h);
            self.support_handle = 0;
        }
        self.initialized = false;
    }
}

/// Classification of a `VGui_KeyEvent` — mouse buttons/wheel first (they
/// ignore `down == 2`), everything else Key(Typed|Pressed|Released).
#[derive(Debug, Clone, PartialEq)]
pub enum KeyEventOutcome {
    Ignored,
    Mouse(MouseAction, i32),
    Key(KeyAction, Option<KeyCode>),
}

pub fn classify_key_event(key: i32, down: i32, mapped: Option<KeyCode>) -> KeyEventOutcome {
    let act = |down: i32| {
        if down != 0 {
            MouseAction::Pressed
        } else {
            MouseAction::Released
        }
    };
    match key {
        K_MOUSE1 => KeyEventOutcome::Mouse(act(down), MouseCode::Left as i32),
        K_MOUSE2 => KeyEventOutcome::Mouse(act(down), MouseCode::Right as i32),
        K_MOUSE3 => KeyEventOutcome::Mouse(act(down), MouseCode::Middle as i32),
        K_MWHEELDOWN => KeyEventOutcome::Mouse(MouseAction::Wheel, 1),
        K_MWHEELUP => KeyEventOutcome::Mouse(MouseAction::Wheel, -1),
        _ => {
            let a = if down == 2 {
                KeyAction::Typed
            } else if down != 0 {
                KeyAction::Pressed
            } else {
                KeyAction::Released
            };
            KeyEventOutcome::Key(a, mapped)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockGl {
        calls: Vec<String>,
        next_tex: i32,
        sizes: (i32, i32),
    }
    impl GlBackend for MockGl {
        fn enable(&mut self, c: GlCap) { self.calls.push(format!("enable {c:?}")); }
        fn disable(&mut self, c: GlCap) { self.calls.push(format!("disable {c:?}")); }
        fn blend_func_src_alpha(&mut self) { self.calls.push("blend".into()); }
        fn alpha_func_greater(&mut self, r: f32) { self.calls.push(format!("alpha>{r}")); }
        fn tex_env_modulate(&mut self) { self.calls.push("texenv modulate".into()); }
        fn color4ub(&mut self, c: [u8; 4]) { self.calls.push(format!("color {c:?}")); }
        fn begin_quads(&mut self) { self.calls.push("begin".into()); }
        fn tex_coord2f(&mut self, u: f32, v: f32) { self.calls.push(format!("tex {u} {v}")); }
        fn vertex2f(&mut self, x: f32, y: f32) { self.calls.push(format!("vtx {x} {y}")); }
        fn end(&mut self) { self.calls.push("end".into()); }
        fn bind(&mut self, tex: i32) { self.calls.push(format!("bind {tex}")); }
        fn load_texture_internal(&mut self, d: &RgbImageDesc, flags: u32) -> i32 {
            self.calls.push(format!("load {} {}x{} flags={flags} buf={}", d.name, d.width, d.height, d.has_buffer));
            self.next_tex += 1;
            self.next_tex
        }
        fn set_texture_type_vgui(&mut self, t: i32) { self.calls.push(format!("settype {t}")); }
        fn free_image(&mut self, n: &str) { self.calls.push(format!("free {n}")); }
        fn tex_sub_image2d(&mut self, x: i32, y: i32, w: i32, h: i32, _r: &[u8]) {
            self.calls.push(format!("sub {x} {y} {w} {h}"));
        }
        fn texture_sizes(&mut self, t: i32) -> (i32, i32) {
            self.calls.push(format!("sizes {t}"));
            self.sizes
        }
    }

    #[derive(Default)]
    struct MockPlatform {
        calls: Vec<String>,
        next_handle: usize,
        mouse: (i32, i32),
        utf_result: i32,
    }
    impl PlatformBackend for MockPlatform {
        fn create_system_cursor(&mut self, k: SystemCursorKind) -> usize {
            self.calls.push(format!("cursor {k:?}"));
            self.next_handle += 1;
            self.next_handle
        }
        fn set_cursor(&mut self, h: usize) { self.calls.push(format!("setcursor {h}")); }
        fn set_relative_mouse_mode(&mut self, on: bool) { self.calls.push(format!("relmode {on}")); }
        fn show_cursor(&mut self, s: bool) { self.calls.push(format!("show {s}")); }
        fn get_relative_mouse_state(&mut self) { self.calls.push("relstate".into()); }
        fn enable_text_input(&mut self, e: bool, f: bool) { self.calls.push(format!("textinput {e} {f}")); }
        fn get_mouse_position(&mut self) -> (i32, i32) { self.mouse }
        fn utf_process_char_force(&mut self, ch: i32) -> i32 {
            self.calls.push(format!("utfforce {ch}"));
            self.utf_result
        }
    }

    #[derive(Default)]
    struct MockSupport {
        calls: Vec<String>,
        panel: usize,
    }
    impl VguiSupportBackend for MockSupport {
        fn startup(&mut self, w: i32, h: i32) { self.calls.push(format!("startup {w} {h}")); }
        fn shutdown(&mut self) { self.calls.push("shutdown".into()); }
        fn paint(&mut self) { self.calls.push("paint".into()); }
        fn get_panel(&mut self) -> usize { self.panel }
        fn mouse(&mut self, a: MouseAction, c: i32) { self.calls.push(format!("mouse {a:?} {c}")); }
        fn key(&mut self, a: KeyAction, c: Option<KeyCode>) { self.calls.push(format!("key {a:?} {c:?}")); }
        fn mouse_move(&mut self, x: i32, y: i32) { self.calls.push(format!("move {x} {y}")); }
    }

    #[derive(Default)]
    struct MockLoader {
        calls: Vec<String>,
        load_ok: Vec<String>,
        procs: Vec<String>,
        parms: Vec<(String, String)>,
        file_exists: bool,
        err: String,
        next_handle: usize,
    }
    impl LibraryLoader for MockLoader {
        fn load_library(&mut self, p: &str) -> Option<usize> {
            self.calls.push(format!("load {p}"));
            if self.load_ok.iter().any(|x| x == p) {
                self.next_handle += 1;
                Some(self.next_handle)
            } else {
                None
            }
        }
        fn proc_exists(&mut self, _h: usize, n: &str) -> bool {
            self.calls.push(format!("proc {n}"));
            self.procs.iter().any(|x| x == n)
        }
        fn free_library(&mut self, h: usize) { self.calls.push(format!("free {h}")); }
        fn reset_library_error(&mut self) { self.calls.push("reseterr".into()); }
        fn library_error(&mut self) -> String { self.err.clone() }
        fn sys_file_exists(&mut self, p: &str) -> bool {
            self.calls.push(format!("exists {p}"));
            self.file_exists
        }
        fn parm_from_cmdline(&mut self, n: &str) -> Option<String> {
            self.calls.push(format!("parm {n}"));
            self.parms.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone())
        }
    }

    fn draw() -> VGuiDraw {
        let mut d = VGuiDraw::new();
        d.scr_width = 1024.0;
        d.scr_height = 768.0;
        d.scr_info_w = 512;
        d.scr_info_h = 384;
        d
    }

    #[test]
    fn max_textures_and_validity() {
        assert_eq!(VGUI_MAX_TEXTURES, 2048);
        assert!(!valid_texture_id(0));
        assert!(valid_texture_id(1));
        assert!(valid_texture_id(2047));
        assert!(!valid_texture_id(2048));
        assert!(!valid_texture_id(-3));
    }

    #[test]
    fn normalize_size_buckets() {
        assert_eq!(normalize_startup_size(320, 200, false), (640, 480));
        assert_eq!(normalize_startup_size(640, 480, false), (640, 480));
        assert_eq!(normalize_startup_size(641, 600, false), (800, 600));
        assert_eq!(normalize_startup_size(1024, 768, false), (1024, 768));
        assert_eq!(normalize_startup_size(1100, 768, false), (1152, 768));
        assert_eq!(normalize_startup_size(1280, 768, false), (1280, 768));
        assert_eq!(normalize_startup_size(1600, 768, false), (1600, 768));
        assert_eq!(normalize_startup_size(1920, 1080, false), (1920, 1080));
        assert_eq!(normalize_startup_size(1920, 1080, true), (1600, 1080));
    }

    #[test]
    fn loader_resolution() {
        assert_eq!(resolve_vgui_loader(None, false, None, "libvgui_support.so"), "libvgui_support.so");
        assert_eq!(resolve_vgui_loader(Some("vgui.dll"), false, None, "def.so"), "vgui_support.dll");
        assert_eq!(resolve_vgui_loader(Some("libx.so"), false, None, "def.so"), "def.so");
        assert_eq!(resolve_vgui_loader(None, true, None, "def.so"), "vgui_support.dll");
        assert_eq!(resolve_vgui_loader(None, false, Some("custom.so"), "def.so"), "custom.so");
        // dll client_lib overwrites vguilib-derived name too.
        assert_eq!(resolve_vgui_loader(Some("libx.so"), true, None, "def.so"), "vgui_support.dll");
    }

    #[test]
    fn color_table_and_get_color() {
        assert_eq!(get_color(7, 0), 240);
        assert_eq!(get_color(7, 1), 180);
        assert_eq!(get_color(7, 2), 24);
        assert_eq!(get_color(7, 3), 255);
        assert_eq!(get_color(1, 0), 255);
        assert_eq!(get_color_checked(8, 0), None);
        assert_eq!(get_color_checked(0, 4), None);
    }

    #[test]
    fn gl_color_alpha_inverted() {
        assert_eq!(gl_color(&[255, 128, 0, 0]), [255, 128, 0, 255]);
        assert_eq!(gl_color(&[255, 128, 0, 255]), [255, 128, 0, 0]);
        assert_eq!(gl_color(&[10, 20, 30, 100]), [10, 20, 30, 155]);
    }

    #[test]
    fn setup_states_differ_rect_vs_text() {
        let p = [1, 2, 3, 4];
        let r = setup_rect_state(&p);
        assert!(r.blend && !r.alpha_test && r.alpha_func.is_none() && !r.tex_env_modulate);
        let t = setup_text_state(&p);
        assert!(t.blend && t.alpha_test && t.tex_env_modulate);
        assert_eq!(t.alpha_func, Some(AlphaFunc::Greater(0.0)));
        assert!(t.tex_env_modulate);
        assert_eq!(setup_image_state(&p), t); // text == image in C
        assert_eq!(r.color, [1, 2, 3, 251]);
    }

    #[test]
    fn setup_calls_order() {
        let mut d = draw();
        let mut gl = MockGl::default();
        d.setup_drawing_rect(&mut gl, &[9, 8, 7, 6]);
        assert_eq!(gl.calls, vec!["enable Blend", "disable AlphaTest", "blend", "color [9, 8, 7, 249]"]);
        let mut gl = MockGl::default();
        d.setup_drawing_text(&mut gl, &[9, 8, 7, 6]);
        assert_eq!(gl.calls, vec!["enable Blend", "enable AlphaTest", "alpha>0", "blend", "texenv modulate", "color [9, 8, 7, 249]"]);
    }

    #[test]
    fn quad_vertices_math() {
        let ul = VPoint { point: [10.0, 20.0], coord: [0.0, 0.0] };
        let lr = VPoint { point: [110.0, 220.0], coord: [1.0, 1.0] };
        let q = quad_vertices(&ul, &lr, 2.0, 0.5);
        assert_eq!(q[0].pos, [20.0, 10.0]);
        assert_eq!(q[0].tex, [0.0, 0.0]);
        assert_eq!(q[1].pos, [220.0, 10.0]);
        assert_eq!(q[1].tex, [1.0, 0.0]);
        assert_eq!(q[2].pos, [220.0, 110.0]);
        assert_eq!(q[2].tex, [1.0, 1.0]);
        assert_eq!(q[3].pos, [20.0, 110.0]);
        assert_eq!(q[3].tex, [0.0, 1.0]);
    }

    #[test]
    fn quad_gl_order_and_scale() {
        let mut d = draw(); // scales 1024/512=2, 768/384=2
        let mut gl = MockGl::default();
        let ul = VPoint { point: [1.0, 2.0], coord: [0.1, 0.2] };
        let lr = VPoint { point: [3.0, 4.0], coord: [0.9, 0.8] };
        d.draw_quad(&mut gl, &ul, &lr);
        assert_eq!(gl.calls.first().unwrap(), "begin");
        assert_eq!(gl.calls.last().unwrap(), "end");
        assert!(gl.calls.iter().any(|c| c == "vtx 2 4"));
        assert!(gl.calls.iter().any(|c| c == "vtx 6 8"));
    }

    #[test]
    fn mouse_scaling_truncates() {
        assert_eq!(scale_pos(101, 51, 2.0, 2.0), (50, 25));
        assert_eq!(scale_pos(-101, 0, 2.0, 2.0), (-50, 0));
        assert_eq!(scale_factors(1024.0, 768.0, 512, 384), (2.0, 2.0));
        let mut d = draw();
        let mut p = MockPlatform { mouse: (101, 51), ..Default::default() };
        assert_eq!(d.get_mouse_pos(&mut p), (50, 25));
    }

    #[test]
    fn generate_and_limit() {
        let mut d = draw();
        assert_eq!(d.generate_texture(), Ok(1));
        assert_eq!(d.generate_texture(), Ok(2));
        d.texture_id = 2047;
        assert_eq!(d.generate_texture(), Err(VguiError::TextureLimitExceeded));
        assert_eq!(d.texture_id, 2048); // incremented before the check, as in C
    }

    #[test]
    fn upload_create_descriptors_and_registry() {
        let u = upload_texture_desc(5, 64, 32);
        assert_eq!(u.name, "*vgui5");
        assert_eq!(u.size, 64 * 32 * 4);
        assert_eq!(u.flags, IMAGE_HAS_COLOR | IMAGE_HAS_ALPHA);
        assert!(u.has_buffer);
        let c = create_texture_desc(5, 64, 32);
        assert_eq!(c.flags, IMAGE_HAS_ALPHA);
        assert!(!c.has_buffer);

        let mut d = draw();
        let mut gl = MockGl::default();
        assert_eq!(d.upload_texture(&mut gl, 0, &[0], 64, 32), Err(VguiError::BadTexture(0)));
        assert!(d.log.iter().any(|l| l == "VGUI_UploadTexture: bad texture 0. Ignored"));
        let tex = d.upload_texture(&mut gl, 3, &[0u8; 4], 64, 32).unwrap();
        assert_eq!(tex, 1);
        assert_eq!(d.textures[3], 1);
        assert_eq!(d.bound_texture, 3);
        assert!(gl.calls.iter().any(|c| c.starts_with("load *vgui3 64x32 flags=1")));
        let tex2 = d.create_texture(&mut gl, 4, 8, 8).unwrap();
        assert_eq!(tex2, 2);
        assert_eq!(d.bound_texture, 4);
        assert!(gl.calls.iter().any(|c| c.contains("flags=3")));
        assert_eq!(d.create_texture(&mut gl, 2048, 8, 8), Err(VguiError::BadTexture(2048)));
    }

    #[test]
    fn upload_block_rejections() {
        let mut d = draw();
        d.fill_image = 42;
        let mut gl = MockGl::default();
        // zero slot
        assert!(d.upload_texture_block(&mut gl, 7, 0, 0, &[0], 1, 1).is_err());
        d.textures[7] = 42; // == fillImage
        assert!(d.upload_texture_block(&mut gl, 7, 0, 0, &[0], 1, 1).is_err());
        d.textures[7] = 9;
        assert!(d.upload_texture_block(&mut gl, 7, 1, 2, &[0], 3, 4).is_ok());
        assert_eq!(d.bound_texture, 7);
        assert!(gl.calls.iter().any(|c| c == "sub 1 2 3 4"));
    }

    #[test]
    fn bind_fallback_to_slot1() {
        let mut d = draw();
        d.textures[1] = 77;
        d.textures[5] = 55;
        let mut gl = MockGl::default();
        d.bind_texture(&mut gl, 5);
        assert_eq!(d.bound_texture, 5);
        d.bind_texture(&mut gl, 6); // empty slot -> fallback
        assert_eq!(d.bound_texture, 1);
        d.bind_texture(&mut gl, 99999); // out of range -> fallback
        assert_eq!(d.bound_texture, 1);
        assert_eq!(gl.calls, vec!["bind 55", "bind 77", "bind 77"]);
    }

    #[test]
    fn texture_sizes_bound_vs_default() {
        let mut d = draw();
        d.default_texture = 100;
        d.textures[2] = 22;
        let mut gl = MockGl { sizes: (640, 480), ..Default::default() };
        let (mut w, mut h) = (0, 0);
        d.get_texture_sizes(&mut gl, Some(&mut w), Some(&mut h));
        assert_eq!((w, h), (640, 480));
        assert!(gl.calls.iter().any(|c| c == "sizes 100"));
        d.bound_texture = 2;
        d.get_texture_sizes(&mut gl, Some(&mut w), None);
        assert_eq!(w, 640);
        assert!(gl.calls.iter().any(|c| c == "sizes 22"));
    }

    #[test]
    fn draw_shutdown_frees_range() {
        let mut d = draw();
        let mut gl = MockGl::default();
        d.texture_id = 4; // frees 1,2,3 (i < g_textureId)
        d.draw_shutdown(&mut gl);
        assert_eq!(gl.calls, vec!["free *vgui1", "free *vgui2", "free *vgui3"]);
    }

    #[test]
    fn draw_init_resets() {
        let mut d = draw();
        d.textures[3] = 9;
        d.texture_id = 5;
        d.bound_texture = 5;
        d.draw_init();
        assert_eq!(d.texture_id, 0);
        assert_eq!(d.bound_texture, 0);
        assert!(d.textures.iter().all(|&t| t == 0));
    }

    #[test]
    fn key_table_letters_digits_pad() {
        assert_eq!(map_key(&KEY_TABLE, '0' as i32), Some(KeyCode::Key0));
        assert_eq!(map_key(&KEY_TABLE, '9' as i32), Some(KeyCode::Key9));
        assert_eq!(map_key(&KEY_TABLE, 'a' as i32), Some(KeyCode::KeyA));
        assert_eq!(map_key(&KEY_TABLE, 'A' as i32), Some(KeyCode::KeyA));
        assert_eq!(map_key(&KEY_TABLE, 'z' as i32), Some(KeyCode::KeyZ));
        assert_eq!(map_key(&KEY_TABLE, K_KP_5 - 5), Some(KeyCode::Pad0));
        assert_eq!(map_key(&KEY_TABLE, K_KP_5), Some(KeyCode::Pad5));
        assert_eq!(map_key(&KEY_TABLE, K_KP_5 + 4), Some(KeyCode::Pad9));
        assert_eq!(map_key(&KEY_TABLE, '*' as i32), Some(KeyCode::PadMultiply));
        assert_eq!(map_key(&KEY_TABLE, K_KP_MINUS), Some(KeyCode::PadMinus));
        assert_eq!(map_key(&KEY_TABLE, K_KP_PLUS), Some(KeyCode::PadPlus));
        assert_eq!(map_key(&KEY_TABLE, K_KP_ENTER), Some(KeyCode::PadEnter));
    }

    #[test]
    fn key_table_kp_slash_overwrite_and_misc() {
        // C assigns K_KP_SLASH twice; the second (KEY_SLASH) wins.
        assert_eq!(map_key(&KEY_TABLE, K_KP_SLASH), Some(KeyCode::Slash));
        assert_eq!(map_key_raw(&KEY_TABLE, K_KP_SLASH), KeyCode::Slash as i32);
        assert_eq!(map_key(&KEY_TABLE, '[' as i32), Some(KeyCode::LBracket));
        assert_eq!(map_key(&KEY_TABLE, ']' as i32), Some(KeyCode::RBracket));
        assert_eq!(map_key(&KEY_TABLE, ';' as i32), Some(KeyCode::Semicolon));
        assert_eq!(map_key(&KEY_TABLE, '\'' as i32), Some(KeyCode::Apostrophe));
        assert_eq!(map_key(&KEY_TABLE, '`' as i32), Some(KeyCode::Backquote));
        assert_eq!(map_key(&KEY_TABLE, ',' as i32), Some(KeyCode::Comma));
        assert_eq!(map_key(&KEY_TABLE, '.' as i32), Some(KeyCode::Period));
        assert_eq!(map_key(&KEY_TABLE, '\\' as i32), Some(KeyCode::Backslash));
        assert_eq!(map_key(&KEY_TABLE, '-' as i32), Some(KeyCode::Minus));
        assert_eq!(map_key(&KEY_TABLE, '=' as i32), Some(KeyCode::Equal));
        assert_eq!(map_key(&KEY_TABLE, K_ENTER), Some(KeyCode::Enter));
        assert_eq!(map_key(&KEY_TABLE, K_SPACE), Some(KeyCode::Space));
        assert_eq!(map_key(&KEY_TABLE, K_BACKSPACE), Some(KeyCode::Backspace));
        assert_eq!(map_key(&KEY_TABLE, K_TAB), Some(KeyCode::Tab));
        assert_eq!(map_key(&KEY_TABLE, K_CAPSLOCK), Some(KeyCode::Capslock));
        assert_eq!(map_key(&KEY_TABLE, K_KP_NUMLOCK), Some(KeyCode::Numlock));
        assert_eq!(map_key(&KEY_TABLE, K_ESCAPE), Some(KeyCode::Escape));
        assert_eq!(map_key(&KEY_TABLE, K_INS), Some(KeyCode::Insert));
        assert_eq!(map_key(&KEY_TABLE, K_DEL), Some(KeyCode::Delete));
        assert_eq!(map_key(&KEY_TABLE, K_HOME), Some(KeyCode::Home));
        assert_eq!(map_key(&KEY_TABLE, K_END), Some(KeyCode::End));
        assert_eq!(map_key(&KEY_TABLE, K_PGUP), Some(KeyCode::Pageup));
        assert_eq!(map_key(&KEY_TABLE, K_PGDN), Some(KeyCode::Pagedown));
        assert_eq!(map_key(&KEY_TABLE, K_PAUSE), Some(KeyCode::Break));
        assert_eq!(map_key(&KEY_TABLE, K_SHIFT), Some(KeyCode::LShift));
        assert_eq!(map_key(&KEY_TABLE, K_ALT), Some(KeyCode::LAlt));
        assert_eq!(map_key(&KEY_TABLE, K_CTRL), Some(KeyCode::LControl));
        assert_eq!(map_key(&KEY_TABLE, K_WIN), Some(KeyCode::LWin));
        assert_eq!(map_key(&KEY_TABLE, K_UPARROW), Some(KeyCode::Up));
        assert_eq!(map_key(&KEY_TABLE, K_LEFTARROW), Some(KeyCode::Left));
        assert_eq!(map_key(&KEY_TABLE, K_F1), Some(KeyCode::F1));
        assert_eq!(map_key(&KEY_TABLE, K_F12), Some(KeyCode::F12));
    }

    #[test]
    fn key_table_unmapped_and_range() {
        // memset -1 leftovers: 153 (between K_END=152 and K_KP_HOME=160),
        // 178 (after K_WIN), control chars.
        for k in [0i32, 1, 153, 154, 178, 200, 203] {
            assert_eq!(map_key_raw(&KEY_TABLE, k), -1, "key {k}");
            assert_eq!(map_key(&KEY_TABLE, k), None);
        }
        assert_eq!(map_key_raw(&KEY_TABLE, -1), -1);
        assert_eq!(map_key_raw(&KEY_TABLE, 256), -1);
        assert_eq!(map_key_raw(&KEY_TABLE, 10000), -1);
    }

    #[test]
    fn key_table_state_init_idempotent() {
        let mut d = draw();
        assert_eq!(d.map_key('q' as i32), Some(KeyCode::KeyQ));
        let baked = d.key_table;
        d.key_table[0] = 12345; // corrupt; re-init must NOT rebuild
        d.init_key_translation_table();
        assert_eq!(d.key_table[0], 12345);
        d.init_key_translation_table();
        assert_eq!(d.key_table[0], 12345);
        let _ = baked;
    }

    #[test]
    fn key_event_classification() {
        let m = |k: i32, dn: i32| classify_key_event(k, dn, map_key(&KEY_TABLE, k));
        assert_eq!(m(K_MOUSE1, 1), KeyEventOutcome::Mouse(MouseAction::Pressed, 0));
        assert_eq!(m(K_MOUSE1, 0), KeyEventOutcome::Mouse(MouseAction::Released, 0));
        assert_eq!(m(K_MOUSE2, 1), KeyEventOutcome::Mouse(MouseAction::Pressed, 1));
        assert_eq!(m(K_MOUSE3, 0), KeyEventOutcome::Mouse(MouseAction::Released, 2));
        // mouse branch ignores down==2 (typed) in C.
        assert_eq!(m(K_MOUSE1, 2), KeyEventOutcome::Mouse(MouseAction::Pressed, 0));
        assert_eq!(m(K_MWHEELDOWN, 1), KeyEventOutcome::Mouse(MouseAction::Wheel, 1));
        assert_eq!(m(K_MWHEELUP, 0), KeyEventOutcome::Mouse(MouseAction::Wheel, -1));
        assert_eq!(m('a' as i32, 2), KeyEventOutcome::Key(KeyAction::Typed, Some(KeyCode::KeyA)));
        assert_eq!(m('a' as i32, 1), KeyEventOutcome::Key(KeyAction::Pressed, Some(KeyCode::KeyA)));
        assert_eq!(m('a' as i32, 0), KeyEventOutcome::Key(KeyAction::Released, Some(KeyCode::KeyA)));
        assert_eq!(m(K_F5, 7), KeyEventOutcome::Key(KeyAction::Pressed, Some(KeyCode::F5)));
    }

    #[test]
    fn key_event_dispatch_and_gating() {
        let mut d = draw();
        let mut p = MockPlatform::default();
        let mut s = MockSupport::default();
        // not initialized -> nothing, not even text-input toggling
        d.key_event(&mut p, &mut s, 'a' as i32, 1);
        assert!(s.calls.is_empty() && p.calls.is_empty());
        d.initialized = true;
        d.mouse_visible = true;
        d.key_event(&mut p, &mut s, K_MOUSE1, 1);
        assert!(p.calls.iter().any(|c| c == "textinput true false"));
        assert!(s.calls.iter().any(|c| c == "mouse Pressed 0"));
        d.key_event(&mut p, &mut s, 'b' as i32, 2);
        assert!(s.calls.iter().any(|c| c.starts_with("key Typed")));
    }

    #[test]
    fn cursor_visibility_and_mapping() {
        assert!(!cursor_visible(DefaultCursor::User));
        assert!(!cursor_visible(DefaultCursor::None));
        assert!(cursor_visible(DefaultCursor::Arrow));
        assert!(cursor_visible(DefaultCursor::Hand));
        assert_eq!(system_cursor_for(DefaultCursor::None), None);
        assert_eq!(system_cursor_for(DefaultCursor::User), None);
        assert_eq!(system_cursor_for(DefaultCursor::Hourglass), Some(SystemCursorKind::Wait));
        assert_eq!(system_cursor_for(DefaultCursor::UpArrow), Some(SystemCursorKind::Arrow));
        assert_eq!(system_cursor_for(DefaultCursor::SizeNwSe), Some(SystemCursorKind::SizeNwSe));
    }

    #[test]
    fn cursor_select_gating_and_order() {
        let mut d = draw();
        let mut p = MockPlatform::default();
        // not in game key_dest / paused -> no-op
        d.cursor_select(&mut p, DefaultCursor::Arrow);
        assert!(p.calls.is_empty());
        d.key_dest_game = true;
        d.paused = true;
        d.cursor_select(&mut p, DefaultCursor::Arrow);
        assert!(p.calls.is_empty());
        d.paused = false;
        d.mouse_visible = true;
        d.init_cursors(&mut p);
        let base = p.calls.len();
        // SDL block runs even when cursor unchanged (C order), then early-out.
        d.current_cursor = DefaultCursor::Arrow;
        d.cursor_select(&mut p, DefaultCursor::Arrow);
        assert!(p.calls[base..].iter().any(|c| c == "relmode false"));
        // change to None -> hidden
        d.cursor_select(&mut p, DefaultCursor::None);
        assert_eq!(d.current_cursor, DefaultCursor::None);
        assert!(!d.mouse_visible);
        // now invisible: else-branch show(false) only
        let base2 = p.calls.len();
        d.cursor_select(&mut p, DefaultCursor::Hand);
        assert!(p.calls[base2..].iter().any(|c| c == "show false"));
        assert!(d.mouse_visible);
    }

    #[test]
    fn init_cursors_handles() {
        let mut d = draw();
        let mut p = MockPlatform::default();
        d.init_cursors(&mut p);
        assert_eq!(d.cursors[DefaultCursor::None as usize], 0);
        assert_eq!(d.cursors[DefaultCursor::User as usize], 0);
        assert_ne!(d.cursors[DefaultCursor::Arrow as usize], 0);
        assert_ne!(d.cursors[DefaultCursor::Hand as usize], 0);
        // last call sets the arrow cursor
        assert!(p.calls.last().unwrap().starts_with("setcursor"));
        // 12 listed cursors created
        assert_eq!(p.calls.iter().filter(|c| c.starts_with("cursor ")).count(), 12);
    }

    #[test]
    fn set_visible_and_utf_and_ingame() {
        let mut d = draw();
        let mut p = MockPlatform::default();
        d.set_visible(&mut p, true);
        assert!(d.mouse_visible);
        assert_eq!(p.calls, vec!["show true", "textinput true true"]);
        p.calls.clear();
        d.set_visible(&mut p, false);
        assert_eq!(p.calls, vec!["show false", "relstate", "textinput false true"]);

        assert_eq!(d.utf_process_char(&mut p, 65), 65);
        d.utf8_enabled = true;
        p.utf_result = 0x0416;
        assert_eq!(d.utf_process_char(&mut p, 65), 0x0416);

        assert!(!d.is_in_game());
        d.state_active = true;
        assert!(!d.is_in_game());
        d.key_dest_game = true;
        assert!(d.is_in_game());
    }

    #[test]
    fn mouse_move_gating() {
        let mut d = draw();
        let mut s = MockSupport::default();
        d.mouse_move(&mut s, 100, 100);
        assert!(s.calls.is_empty());
        d.initialized = true;
        d.mouse_move(&mut s, 100, 100);
        assert_eq!(s.calls, vec!["move 50 50"]);
    }

    #[test]
    fn paint_panel_runframe() {
        let mut d = draw();
        let mut s = MockSupport { panel: 4242, ..Default::default() };
        d.paint(&mut s);
        assert_eq!(d.get_panel(&mut s), 0);
        assert!(s.calls.is_empty());
        d.initialized = true;
        d.paint(&mut s);
        assert_eq!(d.get_panel(&mut s), 4242);
        assert_eq!(s.calls, vec!["paint"]);
        d.run_frame(); // stub: no-op, must not panic
        assert!(d.is_active());
    }

    #[test]
    fn startup_success_external() {
        let mut d = draw();
        let mut loader = MockLoader {
            load_ok: vec!["libvgui_support.so".into()],
            procs: vec!["InitAPI".into()],
            ..Default::default()
        };
        let mut p = MockPlatform::default();
        let mut s = MockSupport::default();
        d.startup(&mut loader, &mut p, &mut s, 500, 300, false, "libvgui_support.so", false);
        assert!(d.initialized);
        assert!(!d.failed);
        // normalized: 500->640, 300->480
        assert_eq!(s.calls, vec!["startup 640 480"]);
        assert!(loader.calls.iter().any(|c| c == "load libvgui_support.so"));
        assert!(loader.calls.iter().any(|c| c == "proc InitAPI"));
    }

    #[test]
    fn startup_not_found_latches_failed() {
        let mut d = draw();
        let mut loader = MockLoader::default();
        let mut p = MockPlatform::default();
        let mut s = MockSupport::default();
        d.startup(&mut loader, &mut p, &mut s, 800, 600, false, "libvgui_support.so", false);
        assert!(!d.initialized);
        assert!(d.failed);
        assert!(d.log.iter().any(|l| l == "vgui_support: not found"));
        assert!(s.calls.is_empty());
        let n = loader.calls.len();
        // latched: second startup returns immediately (static failed in C)
        d.startup(&mut loader, &mut p, &mut s, 800, 600, false, "libvgui_support.so", false);
        assert_eq!(loader.calls.len(), n);
    }

    #[test]
    fn startup_fallback_parent_path_and_error_log() {
        let mut d = draw();
        let mut loader = MockLoader {
            load_ok: vec!["../libvgui_support.so".into()],
            procs: vec!["InitAPI".into()],
            ..Default::default()
        };
        let mut p = MockPlatform::default();
        let mut s = MockSupport::default();
        d.startup(&mut loader, &mut p, &mut s, 1024, 768, false, "libvgui_support.so", false);
        assert!(d.initialized);
        assert!(loader.calls.iter().any(|c| c == "load ../libvgui_support.so"));

        let mut d2 = draw();
        let mut loader2 = MockLoader {
            file_exists: true,
            err: "cannot open shared object".into(),
            ..Default::default()
        };
        d2.startup(&mut loader2, &mut p, &mut s, 800, 600, false, "libvgui_support.so", false);
        assert!(d2
            .log
            .iter()
            .any(|l| l == "Failed to load vgui_support library: cannot open shared object"));
    }

    #[test]
    fn startup_missing_entry_point() {
        let mut d = draw();
        let mut loader = MockLoader {
            load_ok: vec!["libvgui_support.so".into()],
            ..Default::default() // no InitAPI proc
        };
        let mut p = MockPlatform::default();
        let mut s = MockSupport::default();
        d.startup(&mut loader, &mut p, &mut s, 800, 600, false, "libvgui_support.so", false);
        assert!(!d.initialized);
        assert!(d.failed);
        assert!(d.log.iter().any(|l| l == "Failed to find vgui_support library entry point!"));
    }

    #[test]
    fn startup_vguilib_preload_and_dll_name() {
        let mut d = draw();
        let mut loader = MockLoader {
            load_ok: vec!["custom.dll".into(), "vgui_support.dll".into()],
            procs: vec!["InitAPI".into()],
            parms: vec![("-vguilib".into(), "custom.dll".into())],
            ..Default::default()
        };
        let mut p = MockPlatform::default();
        let mut s = MockSupport::default();
        d.startup(&mut loader, &mut p, &mut s, 2560, 1440, false, "libvgui_support.so", true);
        assert!(d.initialized);
        assert!(loader.calls.iter().any(|c| c == "load custom.dll"));
        assert!(loader.calls.iter().any(|c| c == "load vgui_support.dll"));
        // DLL_LOADER branch: width >1600 with .dll loader -> 1600
        assert_eq!(s.calls, vec!["startup 1600 1440"]);
    }

    #[test]
    fn shutdown_frees_and_clears() {
        let mut d = draw();
        d.initialized = true;
        d.support_handle = 7;
        let mut loader = MockLoader::default();
        let mut s = MockSupport::default();
        d.shutdown(&mut loader, &mut s);
        assert_eq!(s.calls, vec!["shutdown"]);
        assert_eq!(loader.calls, vec!["free 7"]);
        assert!(!d.initialized);
        assert_eq!(d.support_handle, 0);
    }

    #[test]
    fn enable_texture_passthrough() {
        let mut d = draw();
        let mut gl = MockGl::default();
        d.enable_texture(&mut gl, true);
        d.enable_texture(&mut gl, false);
        assert_eq!(gl.calls, vec!["enable Texture2d", "disable Texture2d"]);
    }

    #[test]
    fn neutral_defaults_do_not_panic() {
        // Пустые impl'ы трейтов на нейтральных дефолтах: весь путь
        // draw/startup/shutdown проходит без паник и даёт нули.
        let mut d = draw();
        let mut gl = NullGlBackend;
        let mut p = NullPlatformBackend;
        let mut s = NullVguiSupportBackend;
        let mut l = NullLibraryLoader;
        d.setup_drawing_text(&mut gl, &[1, 2, 3, 4]);
        d.setup_drawing_rect(&mut gl, &[1, 2, 3, 4]);
        d.draw_quad(&mut gl, &VPoint { point: [0.0, 0.0], coord: [0.0, 0.0] },
            &VPoint { point: [4.0, 4.0], coord: [1.0, 1.0] });
        d.bind_texture(&mut gl, 3); // fallback-слот 1, bind no-op
        assert_eq!(gl.load_texture_internal(&upload_texture_desc(1, 4, 4), TF_IMAGE), 0);
        assert_eq!(gl.texture_sizes(5), (0, 0));
        assert_eq!(p.create_system_cursor(SystemCursorKind::Arrow), 0);
        assert_eq!(p.get_mouse_position(), (0, 0));
        assert_eq!(d.get_mouse_pos(&mut p), (0, 0));
        assert_eq!(p.utf_process_char_force(0x0416), 0x0416);
        assert_eq!(s.get_panel(), 0);
        assert_eq!(l.load_library("x.so"), None);
        assert!(!l.proc_exists(1, "InitAPI"));
        assert_eq!(l.library_error(), "");
        assert!(!l.sys_file_exists("x.so"));
        assert_eq!(l.parm_from_cmdline("-vguilib"), None);
        // startup на пустом лоадере: not found + failed, без паник.
        d.startup(&mut l, &mut p, &mut s, 800, 600, false, "libvgui_support.so", false);
        assert!(!d.initialized && d.failed);
        d.shutdown(&mut l, &mut s);
    }

    #[test]
    fn real_gl_mapping_and_guards() {
        assert_eq!(gl_cap_enum(GlCap::Blend), GL_BLEND_G);
        assert_eq!(gl_cap_enum(GlCap::AlphaTest), GL_ALPHA_TEST_G);
        assert_eq!(gl_cap_enum(GlCap::Texture2d), GL_TEXTURE_2D);
        assert_eq!((GL_TEXTURE_2D, GL_QUADS, GL_RGBA), (0x0DE1, 0x0007, 0x1908));
        let mut g = RealGl::new();
        // Гарды без GL-вызовов (контекста в тестах нет): tex<=0, пустые
        // размеры и неизвестное имя не трогают GPU.
        assert_eq!(g.texture_sizes(0), (0, 0));
        assert_eq!(g.texture_sizes(-1), (0, 0));
        assert_eq!(g.load_texture_internal(&create_texture_desc(1, 0, 8), TF_IMAGE), 0);
        assert_eq!(g.load_texture_internal(&create_texture_desc(1, 8, 0), TF_IMAGE), 0);
        g.free_image("*vgui99");
        assert_eq!(g.texture_for_name("*vgui99"), None);
        assert!(!g.is_vgui_texture(7));
        g.set_texture_type_vgui(7); // реестр TEX_VGUI, без GL-вызова
        assert!(g.is_vgui_texture(7));
        g.tex_sub_image2d(0, 0, 0, 4, &[0; 4]); // w<=0 -> no-op
        g.tex_sub_image2d(0, 0, 4, 4, &[]); // пустой буфер -> no-op
    }
}
