//! Port of `engine/client/touch.c` + `touch.h` (Xash3D touchscreen controls).
//!
//! Faithful core (REAL): button lists, default-button table, grid
//! normalisation (`IN_TouchCheckCoords`), aspect layout, visibility rules,
//! hit-testing (strict bounds, reverse/front-to-back), command buttons
//! (`+cmd`/`-cmd`), move/joy/dpad/look motion math incl. nonlinear look,
//! editor move/resize/select, fade/highlight, config serialisation text.
//!
//! Engine/render/SDL/FS deps are behind [`TouchHost`] with minimal local
//! types ([`TouchSettings`] = cvars, [`KeyDest`], [`RenderMode`],
//! [`FontChar`]). Items marked `dedup` must be merged with the central
//! engine crates when integrated; nothing here talks to SDL/GL/FS directly.

#![allow(clippy::too_many_arguments)]

/// `touch.h`: event kinds (`event_down=0, event_up, event_motion`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchEventType {
    Down = 0,
    Up = 1,
    Motion = 2,
}
pub use TouchEventType::{Down as EventDown, Motion as EventMotion, Up as EventUp};

/// `touchButtonType` in touch.c.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchButtonType {
    Command = 0,
    Move = 1,
    Joy = 2,
    Dpad = 3,
    Look = 4,
}
impl TouchButtonType {
    /// Keyword in `command` selecting the type, as in Touch_AddButton /
    /// Touch_SetCommand (independent `if`s; non-keyword leaves type as-is).
    pub fn from_command(cmd: &str) -> Option<Self> {
        match cmd {
            "_look" => Some(Self::Look),
            "_move" => Some(Self::Move),
            "_joy" => Some(Self::Joy),
            "_dpad" => Some(Self::Dpad),
            _ => None,
        }
    }
}

/// `touchState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TouchState {
    None = 0,
    Edit = 1,
    EditMove = 2,
}

/// `touchRound` (`round_none=0, round_grid, round_aspect`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchRound {
    None = 0,
    Grid = 1,
    Aspect = 2,
}
impl TouchRound {
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::Grid,
            2 => Self::Aspect,
            _ => Self::None,
        }
    }
    pub fn to_i32(self) -> i32 {
        self as i32
    }
}

/// Which of the two button lists (`list_user` / `list_edit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    User,
    Edit,
}

// TOUCH_FL_* from engine/mobility_int.h (dedup: central constants later).
pub const TOUCH_FL_HIDE: i32 = 1 << 0;
pub const TOUCH_FL_NOEDIT: i32 = 1 << 1;
pub const TOUCH_FL_CLIENT: i32 = 1 << 2;
pub const TOUCH_FL_MP: i32 = 1 << 3;
pub const TOUCH_FL_SP: i32 = 1 << 4;
pub const TOUCH_FL_DEF_SHOW: i32 = 1 << 5;
pub const TOUCH_FL_DEF_HIDE: i32 = 1 << 6;
pub const TOUCH_FL_DRAW_ADDITIVE: i32 = 1 << 7;
pub const TOUCH_FL_STROKE: i32 = 1 << 8;
pub const TOUCH_FL_PRECISION: i32 = 1 << 9;

/// `engine/keydefs.h` K_MOUSE1 (dedup).
pub const K_MOUSE1: i32 = 241;

/// Commands registered in Touch_Init (23).
pub const TOUCH_COMMANDS: [&str; 23] = [
    "touch_addbutton", "touch_removebutton", "touch_enableedit", "touch_disableedit",
    "touch_settexture", "touch_setcolor", "touch_setcommand", "touch_setflags",
    "touch_show", "touch_hide", "touch_list", "touch_removeall", "touch_loaddefaults",
    "touch_roundall", "touch_exportconfig", "touch_set_stroke", "touch_setclientonly",
    "touch_reloadconfig", "touch_writeconfig", "touch_deleteprofile", "touch_generate_code",
    "touch_fade", "touch_toggleselection",
];
/// Commands removed in Touch_Shutdown (20; deleteprofile/fade/toggleselection
/// are *not* removed in C — kept faithful).
pub const TOUCH_SHUTDOWN_COMMANDS: [&str; 20] = [
    "touch_addbutton", "touch_removebutton", "touch_enableedit", "touch_disableedit",
    "touch_settexture", "touch_setcolor", "touch_setcommand", "touch_setflags",
    "touch_show", "touch_hide", "touch_list", "touch_removeall", "touch_loaddefaults",
    "touch_roundall", "touch_exportconfig", "touch_set_stroke", "touch_setclientonly",
    "touch_reloadconfig", "touch_writeconfig", "touch_generate_code",
];

/// `cls.key_dest` subset used by touch.c (dedup: central client state).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyDest {
    Game,
    Console,
    Message,
    Menu,
}
impl Default for KeyDest {
    fn default() -> Self {
        Self::Game
    }
}

/// `kRenderTransTexture` / `kRenderTransAdd` (dedup: central render mode).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderMode {
    TransTexture,
    TransAdd,
}

/// Font glyph metrics for Touch_DrawCharacter (dedup: creditsFont).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontChar {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub tex_w: i32,
    pub tex_h: i32,
}

/// Platform/engine callbacks. All have no-op defaults so a port can be
/// exercised head-less; the real engine implements GL/SDL/FS/Cbuf here.
#[allow(unused_variables)]
pub trait TouchHost {
    /// `scr_width->value, scr_height->value` (floats, SCR_W/SCR_H).
    fn screen_wh(&self) -> (f32, f32) {
        (800.0, 600.0)
    }
    /// `scr_width->integer, scr_height->integer` (TO_SCRN_X/Y macros).
    fn screen_wh_int(&self) -> (i32, i32) {
        let (w, h) = self.screen_wh();
        (w as i32, h as i32)
    }
    /// `CL_GetMaxClients()` (1 == singleplayer).
    fn max_clients(&self) -> i32 {
        1
    }
    /// `host.frametime`.
    fn frame_time(&self) -> f32 {
        0.0
    }
    fn key_dest(&self) -> KeyDest {
        KeyDest::Game
    }
    /// `cls.fillImage` texture handle.
    fn fill_image(&self) -> i32 {
        0
    }
    /// `host.mouse_visible`.
    fn mouse_visible(&self) -> bool {
        false
    }
    /// `CL_GetMousePosition(&xi,&yi)`.
    fn mouse_position(&self) -> (i32, i32) {
        (0, 0)
    }
    /// `clgame.scrInfo.iCharHeight / iHeight` for '#'-text aspect defaults.
    fn char_height_ratio(&self) -> f32 {
        0.0
    }
    // --- command buffer / messages ---
    /// `Cbuf_AddText`.
    fn exec_command(&mut self, cmd: &str) {}
    /// `Msg` / `MsgDev`.
    fn msg(&mut self, text: &str) {}
    // --- console / menu input (IN_TouchEvent menu branch) ---
    /// `Key_EnableTextInput(enable, force)`.
    fn enable_text_input(&mut self, enable: bool, force: bool) {}
    fn con_bottom(&mut self) {}
    fn con_page_up(&mut self, lines: i32) {}
    fn con_page_down(&mut self, lines: i32) {}
    /// `UI_MouseMove(x,y)` in pixels.
    fn mouse_move(&mut self, x: f32, y: f32) {}
    /// `Key_Event(key, down)`.
    fn key_event(&mut self, key: i32, down: bool) {}
    // --- VGUI branch ---
    fn vgui_active(&self) -> bool {
        false
    }
    fn vgui_mouse_move(&mut self, x: f32, y: f32) {}
    fn vgui_key_event(&mut self, key: i32, down: i32) {}
    /// `clgame.dllFuncs.pfnTouchEvent(...) != 0`.
    fn client_touch_event(
        &mut self,
        ty: TouchEventType,
        finger: i32,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
    ) -> bool {
        false
    }
    // --- rendering ---
    fn set_color(&mut self, r: u8, g: u8, b: u8, a: u8) {}
    fn set_render_mode(&mut self, mode: RenderMode) {}
    /// `R_DrawStretchPic(x,y,w,h,s1,t1,s2,t2,texture)`.
    fn draw_stretch_pic(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        s1: f32,
        t1: f32,
        s2: f32,
        t2: f32,
        texture: i32,
    ) {
    }
    /// `Con_DrawString(x,y,text,color)`; returns x after the string.
    fn draw_string(&mut self, x: f32, y: f32, text: &str, color: [u8; 4]) -> f32 {
        x
    }
    /// `GL_LoadTexture(file,NULL,0,TF_NOPICMIP,NULL)`.
    fn load_texture(&mut self, file: &str) -> i32 {
        -1
    }
    // --- credits font (Touch_DrawCharacter/Text) ---
    fn font_valid(&self) -> bool {
        false
    }
    fn font_texture(&self) -> i32 {
        0
    }
    fn font_char(&self, _number: u8) -> Option<FontChar> {
        None
    }
    /// `cls.creditsFont.charWidths[c]` (pixels at 1024-unit font size).
    fn font_char_width(&self, _c: u8) -> f32 {
        0.0
    }
    /// `cls.creditsFont.charHeight`.
    fn font_char_height(&self) -> f32 {
        0.0
    }
    // --- filesystem (config load/write) ---
    fn fs_exists(&mut self, path: &str) -> bool {
        false
    }
    fn fs_write(&mut self, path: &str, contents: &str) -> bool {
        false
    }
    fn fs_delete(&mut self, path: &str) {}
    fn fs_rename(&mut self, from: &str, to: &str) {}
    /// `Sys_CheckParm(name)`.
    fn check_parm(&mut self, _name: &str) -> bool {
        false
    }
    /// `pfnGetScreenInfo(NULL)` refresh hack in Touch_InitConfig.
    fn update_screen_info(&mut self) {}
    /// `UI_AddTouchButtonToList` (Touch_ListButtons_f).
    fn ui_add_touch_button(&mut self, _name: &str, _tex: &str, _cmd: &str, _color: [u8; 4], _flags: i32) {}
    // --- command registration ---
    fn register_command(&mut self, _name: &str) {}
    fn unregister_command(&mut self, _name: &str) {}
    // --- SDL / platform (Touch_SetClientOnly, Touch_Init) ---
    fn set_mouse_visible(&mut self, _visible: bool) {}
    fn sdl_set_client_only(&mut self, _state: bool) {}
    fn deactivate_mouse(&mut self) {}
    fn get_relative_mouse_state(&mut self) {}
    fn android_separate_mouse_and_touch(&mut self) {}
}

/// No-op host for head-less use/testing.
#[derive(Clone, Copy, Debug, Default)]
pub struct NullTouchHost;
impl TouchHost for NullTouchHost {}

/// Cvar block (dedup: central cvar system). Defaults = Touch_Init values.
/// `touch_enable` default "0" on desktop, "1" on Android/iPhone/Sailfish
/// (`DEFAULT_TOUCH_ENABLE`, common/defaults.h) — desktop default here.
#[derive(Clone, Debug, PartialEq)]
pub struct TouchSettings {
    pub touch_enable: bool,
    pub in_menu: bool,
    pub pitch: f32,
    pub yaw: f32,
    pub forwardzone: f32,
    pub sidezone: f32,
    pub nonlinear_look: bool,
    pub pow_factor: f32,
    pub pow_mult: f32,
    pub exp_mult: f32,
    pub grid_count: i32,
    pub grid_enable: bool,
    pub config_file: String,
    pub precise_amount: f32,
    pub highlight: [f32; 4],
    pub dpad_radius: f32,
    pub joy_radius: f32,
    pub move_indicator: f32,
    pub joy_texture: String,
    /// `touch_joy_texture->modified` cvar flag (consumed by Touch_Draw).
    pub joy_texture_modified: bool,
}
impl Default for TouchSettings {
    fn default() -> Self {
        Self {
            touch_enable: false,
            in_menu: false,
            pitch: 90.0,
            yaw: 120.0,
            forwardzone: 0.06,
            sidezone: 0.06,
            nonlinear_look: false,
            pow_factor: 1.3,
            pow_mult: 400.0,
            exp_mult: 0.0,
            grid_count: 50,
            grid_enable: true,
            config_file: "touch.cfg".into(),
            precise_amount: 0.5,
            highlight: [1.0, 1.0, 1.0, 1.0],
            dpad_radius: 1.0,
            joy_radius: 1.0,
            move_indicator: 0.0,
            joy_texture: "touch_default/joy.tga".into(),
            joy_texture_modified: false,
        }
    }
}

/// `touch_button_t`. Strings truncated like the C fixed arrays
/// (`name[32]`, `texturefile/command[256]`, Q_strncpy semantics).
#[derive(Clone, Debug, PartialEq)]
pub struct TouchButton {
    pub ty: TouchButtonType,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub texture: i32,
    pub color: [u8; 4],
    pub texturefile: String,
    pub command: String,
    pub name: String,
    pub finger: i32,
    pub flags: i32,
    pub fade: f32,
    pub fadespeed: f32,
    pub fadeend: f32,
    pub aspect: f32,
}
impl TouchButton {
    pub fn new(name: &str, texture: &str, command: &str, x1: f32, y1: f32, x2: f32, y2: f32, color: [u8; 4]) -> Self {
        let mut b = Self {
            ty: TouchButtonType::Command, // Mem_Alloc zeroes -> touch_command
            x1, y1, x2, y2,
            texture: -1,
            color,
            texturefile: trunc_str(texture, 256),
            command: String::new(),
            name: trunc_str(name, 32),
            finger: -1,
            flags: 0,
            fade: 1.0,
            fadespeed: 0.0,
            fadeend: 0.0,
            aspect: 0.0,
        };
        if let Some(t) = TouchButtonType::from_command(command) {
            b.ty = t;
        }
        b.command = trunc_str(command, 256);
        b
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        // Strict bounds, exactly as Touch_ButtonPress / Touch_ButtonEdit.
        x > self.x1 && x < self.x2 && y < self.y2 && y > self.y1
    }
}

/// `touchdefaultbutton_t`.
#[derive(Clone, Debug, PartialEq)]
pub struct TouchDefaultButton {
    pub name: String,
    pub texturefile: String,
    pub command: String,
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub color: [u8; 4],
    pub round: i32,
    pub aspect: f32,
    pub flags: i32,
}

/// The `touch` global + `g_DefaultButtons`/`g_LastDefaultButton`.
/// Button pointers in C become `Option<usize>` indices (move into
/// `list_user`, edit/selection into `list_user`, hidebutton into `list_edit`).
#[derive(Clone, Debug)]
pub struct TouchSystem {
    pub initialized: bool,
    pub list_user: Vec<TouchButton>,
    pub list_edit: Vec<TouchButton>,
    pub state: TouchState,
    pub look_finger: i32,
    pub move_finger: i32,
    pub move_idx: Option<usize>,
    pub move_start_x: f32,
    pub move_start_y: f32,
    pub forward: f32,
    pub side: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub edit_idx: Option<usize>,
    pub selection_idx: Option<usize>,
    pub hidebutton_idx: Option<usize>,
    pub resize_finger: i32,
    pub showeditbuttons: bool,
    pub clientonly: bool,
    pub scolor: [u8; 4],
    pub swidth: i32,
    pub precision: bool,
    pub joytexture: i32,
    pub configchanged: bool,
    pub defaults: Vec<TouchDefaultButton>,
    pub settings: TouchSettings,
    /// `static float y1` console-scroll accumulator in IN_TouchEvent.
    console_scroll_y: f32,
}
impl Default for TouchSystem {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------- helpers

pub fn trunc_str(s: &str, cap_incl_nul: usize) -> String {
    let max = cap_incl_nul.saturating_sub(1);
    s.chars().take(max).collect()
}

/// C `bound(min, x, max)` macro.
pub fn bound(min: f32, x: f32, max: f32) -> f32 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

/// C `Q_atoi` (dedup crtlib): leading sign/digits, else 0.
pub fn atoi(s: &str) -> i32 {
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
        any = true;
        v = v.saturating_mul(10).saturating_add((b[i] - b'0') as i64);
        i += 1;
    }
    if !any {
        return 0;
    }
    (if neg { -v } else { v }) as i32
}

/// C `Q_atof` prefix parse (dedup crtlib).
pub fn atof(s: &str) -> f32 {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
        i += 1;
    }
    let mut any = false;
    while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
        any = true;
        i += 1;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let mut j = i + 1;
        if j < b.len() && (b[j] == b'-' || b[j] == b'+') {
            j += 1;
        }
        if j < b.len() && b[j].is_ascii_digit() {
            i = j;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
        }
    }
    if !any {
        return 0.0;
    }
    s[start..i].parse::<f32>().unwrap_or(0.0)
}

/// `GRID_COUNT_X/Y`, `GRID_X/Y` macros. grid_count<=0: C divides by zero;
/// here yields 0 (callers guard) — documented divergence.
pub fn grid_count_x(s: &TouchSettings) -> f32 {
    s.grid_count as f32
}
pub fn grid_x(s: &TouchSettings) -> f32 {
    if s.grid_count <= 0 {
        0.0
    } else {
        1.0 / grid_count_x(s)
    }
}
pub fn grid_y(s: &TouchSettings, scr_w: f32, scr_h: f32) -> f32 {
    if s.grid_count <= 0 || scr_h == 0.0 {
        0.0
    } else {
        scr_w / scr_h / grid_count_x(s)
    }
}
pub fn grid_count_y(s: &TouchSettings, scr_w: f32, scr_h: f32) -> f32 {
    if scr_w == 0.0 {
        0.0
    } else {
        grid_count_x(s) * scr_h / scr_w
    }
}

/// `IN_TouchCheckCoords`: min size 2 grid cells, clamp into [0,1] by
/// shifting, then optional grid rounding. Order preserved from C.
pub fn touch_check_coords(
    s: &TouchSettings,
    scr_w: f32,
    scr_h: f32,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
) -> (f32, f32, f32, f32) {
    let (mut x1, mut y1, mut x2, mut y2) = (x1, y1, x2, y2);
    let gx = grid_x(s);
    let gy = grid_y(s, scr_w, scr_h);
    if x2 - x1 < gx * 2.0 {
        x2 = x1 + gx * 2.0;
    }
    if y2 - y1 < gy * 2.0 {
        y2 = y1 + gy * 2.0;
    }
    if x1 < 0.0 {
        x2 -= x1;
        x1 = 0.0;
    }
    if y1 < 0.0 {
        y2 -= y1;
        y1 = 0.0;
    }
    if y2 > 1.0 {
        y1 -= y2 - 1.0;
        y2 = 1.0;
    }
    if x2 > 1.0 {
        x1 -= x2 - 1.0;
        x2 = 1.0;
    }
    if s.grid_enable && s.grid_count > 0 {
        let gcx = grid_count_x(s);
        let gcy = grid_count_y(s, scr_w, scr_h);
        if gcy != 0.0 {
            x1 = (x1 * gcx).round() / gcx;
            x2 = (x2 * gcx).round() / gcx;
            y1 = (y1 * gcy).round() / gcy;
            y2 = (y2 * gcy).round() / gcy;
        }
    }
    (x1, y1, x2, y2)
}

/// `Q_stricmpext` (dedup crtlib): case-insensitive, `?` any single char,
/// `\` escapes next char, `*` via starcmp. Faithful quirk: returns true
/// when the pattern is exhausted, regardless of trailing text.
pub fn str_icmp_ext(pattern: &str, text: &str) -> bool {
    let p = pattern.as_bytes();
    let t = text.as_bytes();
    fn at(b: &[u8], i: usize) -> u8 {
        b.get(i).copied().unwrap_or(0)
    }
    fn cmp_ext(p: &[u8], t: &[u8], mut pi: usize, mut ti: usize) -> bool {
        loop {
            let c = at(p, pi);
            pi += 1;
            if c == 0 {
                return true;
            }
            match c {
                b'?' => {
                    let tc = at(t, ti);
                    ti += 1;
                    if tc == 0 {
                        return false;
                    }
                }
                b'\\' => {
                    let pc = at(p, pi).to_ascii_lowercase();
                    pi += 1;
                    let tc = at(t, ti).to_ascii_lowercase();
                    ti += 1;
                    if pc != tc {
                        return false;
                    }
                }
                b'*' => return star_cmp(p, t, pi, ti),
                _ => {
                    let tc = at(t, ti).to_ascii_lowercase();
                    ti += 1;
                    if c.to_ascii_lowercase() != tc {
                        return false;
                    }
                }
            }
        }
    }
    fn star_cmp(p: &[u8], t: &[u8], mut pi: usize, mut ti: usize) -> bool {
        // while((c=*p++)=='?'||c=='*'){ if(c=='?' && *t++=='\0') return false; }
        loop {
            let c = at(p, pi);
            pi += 1;
            if c == b'?' {
                let tc = at(t, ti);
                ti += 1;
                if tc == 0 {
                    return false;
                }
            } else if c == b'*' {
                // continue
            } else {
                if c == 0 {
                    return true;
                }
                // for(c1 = c=='\\' ? *p : c;;) try each text position
                let c1 = if c == b'\\' { at(p, pi) } else { c };
                let mut tj = ti;
                loop {
                    if at(t, tj).to_ascii_lowercase() == c1 && cmp_ext(p, t, pi - 1, tj) {
                        return true;
                    }
                    let tc = at(t, tj);
                    tj += 1;
                    if tc == 0 {
                        return false;
                    }
                }
            }
        }
    }
    cmp_ext(p, t, 0, 0)
}

/// Pattern match used everywhere in touch.c:
/// `(strstr(name,"*") && Q_stricmpext(name,button)) || !strncmp(name,button,32)`.
pub fn is_match(pattern: &str, name: &str) -> bool {
    (pattern.contains('*') && str_icmp_ext(pattern, name)) || pattern == name
}

/// `Com_EscapeCommand` minimal (dedup): quote/backslash escaping.
pub fn escape_command(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c == '\\' || c == '"' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `FS_FileBase`: basename without directory/extension.
pub fn file_base(path: &str) -> String {
    let base = path.rsplit('/').next().unwrap_or(path);
    match base.rfind('.') {
        Some(i) if i > 0 => base[..i].to_string(),
        _ => base.to_string(),
    }
}

// ------------------------------------------------------------------ system

impl TouchSystem {
    pub fn new() -> Self {
        Self {
            initialized: false,
            list_user: Vec::new(),
            list_edit: Vec::new(),
            state: TouchState::None,
            look_finger: -1,
            move_finger: -1,
            move_idx: None,
            move_start_x: 0.0,
            move_start_y: 0.0,
            forward: 0.0,
            side: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            edit_idx: None,
            selection_idx: None,
            hidebutton_idx: None,
            resize_finger: -1,
            showeditbuttons: true,
            clientonly: false,
            scolor: [255, 255, 255, 255],
            swidth: 1,
            precision: false,
            joytexture: 0,
            configchanged: false,
            defaults: Vec::new(),
            settings: TouchSettings::default(),
            console_scroll_y: 0.0,
        }
    }

    fn list(&self, kind: ListKind) -> &Vec<TouchButton> {
        match kind {
            ListKind::User => &self.list_user,
            ListKind::Edit => &self.list_edit,
        }
    }
    fn list_mut(&mut self, kind: ListKind) -> &mut Vec<TouchButton> {
        match kind {
            ListKind::User => &mut self.list_user,
            ListKind::Edit => &mut self.list_edit,
        }
    }

    pub fn check_coords_host(
        &self,
        host: &dyn TouchHost,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    ) -> (f32, f32, f32, f32) {
        let (sw, sh) = host.screen_wh();
        touch_check_coords(&self.settings, sw, sh, x1, y1, x2, y2)
    }

    fn find_in(list: &[TouchButton], name: &str) -> Option<usize> {
        list.iter().position(|b| b.name == name)
    }
    fn find_first_in(list: &[TouchButton], pattern: &str) -> Option<usize> {
        list.iter().position(|b| is_match(pattern, &b.name))
    }

    /// `Touch_FindButton` (user list).
    pub fn find_button(&self, name: &str) -> Option<usize> {
        Self::find_in(&self.list_user, name)
    }
    /// `Touch_FindFirst` (user list).
    pub fn find_first(&self, pattern: &str) -> Option<usize> {
        Self::find_first_in(&self.list_user, pattern)
    }

    /// Adjust user-list indices after removing entries at `removed`
    /// (ascending indices into the pre-removal list).
    fn adjust_user_indices(&mut self, removed: &[usize]) {
        let adj = |cur: &mut Option<usize>| {
            if let Some(i) = *cur {
                if removed.contains(&i) {
                    *cur = None;
                } else {
                    *cur = Some(i - removed.iter().filter(|&&r| r < i).count());
                }
            }
        };
        adj(&mut self.move_idx);
        adj(&mut self.edit_idx);
        adj(&mut self.selection_idx);
    }

    /// `IN_TouchEditClear`.
    pub fn touch_edit_clear(&mut self) {
        if self.state < TouchState::Edit {
            return;
        }
        self.state = TouchState::Edit;
        if let Some(i) = self.edit_idx {
            if let Some(b) = self.list_user.get_mut(i) {
                b.finger = -1;
            }
        }
        self.resize_finger = -1;
        self.edit_idx = None;
        self.selection_idx = None;
    }

    /// `Touch_RemoveButtonFromList` + `Touch_RemoveButton`.
    /// C searches `list_user` hard-coded even for the edit list (and would
    /// corrupt edit links on a user/edit name clash); observable behaviour
    /// kept here: removal always targets the user list for `User`, edit
    /// duplicates are preserved (see Touch_InitEditor "close" buttons).
    pub fn remove_button(&mut self, name: &str) {
        self.touch_edit_clear();
        // Original (pre-removal) indices of matches, removed descending.
        let removed: Vec<usize> = self
            .list_user
            .iter()
            .enumerate()
            .filter(|(_, b)| is_match(name, &b.name))
            .map(|(i, _)| i)
            .collect();
        for &i in removed.iter().rev() {
            self.list_user.remove(i);
        }
        self.adjust_user_indices(&removed);
    }

    /// `Touch_ClearList` (user list when called via RemoveAll).
    pub fn clear_list(&mut self, kind: ListKind) {
        self.list_mut(kind).clear();
        match kind {
            ListKind::User => {
                self.move_idx = None;
                self.edit_idx = None;
                self.selection_idx = None;
            }
            ListKind::Edit => {
                self.hidebutton_idx = None;
            }
        }
    }

    /// `Touch_RemoveAll_f`.
    pub fn remove_all(&mut self) {
        self.touch_edit_clear();
        self.clear_list(ListKind::User);
    }

    /// `Touch_AddButton`. Returns index in the target list.
    /// Replaces an existing same-name button in the *user* list
    /// (C dedup search); edit-list adds never dedup (duplicate "close").
    pub fn add_button(
        &mut self,
        kind: ListKind,
        name: &str,
        texture: &str,
        command: &str,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: [u8; 4],
    ) -> usize {
        self.touch_edit_clear();
        if kind == ListKind::User {
            let name_owned = trunc_str(name, 32);
            // RemoveButtonFromList loop: while(find_first) remove.
            loop {
                match Self::find_first_in(&self.list_user, &name_owned) {
                    Some(i) => {
                        self.list_user.remove(i);
                        self.adjust_user_indices(&[i]);
                    }
                    None => break,
                }
            }
        }
        let b = TouchButton::new(name, texture, command, x1, y1, x2, y2, color);
        let list = self.list_mut(kind);
        list.push(b);
        list.len() - 1
    }

    /// `Touch_AddClientButton` (touch.h). No-op before Touch_Init.
    pub fn add_client_button(
        &mut self,
        host: &dyn TouchHost,
        name: &str,
        texture: &str,
        command: &str,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: [u8; 4],
        round: i32,
        aspect: f32,
        flags: i32,
    ) {
        if !self.initialized {
            return;
        }
        let (mut x1, mut y1, mut x2, mut y2) = (x1, y1, x2, y2);
        if round != 0 {
            let c = self.check_coords_host(host, x1, y1, x2, y2);
            x1 = c.0;
            y1 = c.1;
            x2 = c.2;
            y2 = c.3;
        }
        if round == TouchRound::Aspect.to_i32() {
            let (sw, sh) = host.screen_wh();
            y2 = y1 + (x2 - x1) * (sw / sh) * aspect;
        }
        let idx = self.add_button(ListKind::User, name, texture, command, x1, y1, x2, y2, color);
        let b = &mut self.list_user[idx];
        b.flags |= flags | TOUCH_FL_CLIENT | TOUCH_FL_NOEDIT;
        b.aspect = aspect;
    }

    /// `Touch_AddDefaultButton`. Cap: C returns when count >= 255.
    pub fn add_default_button(
        &mut self,
        name: &str,
        texturefile: &str,
        command: &str,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: [u8; 4],
        round: i32,
        aspect: f32,
        flags: i32,
    ) {
        if self.defaults.len() >= 255 {
            return;
        }
        self.defaults.push(TouchDefaultButton {
            name: trunc_str(name, 32),
            texturefile: trunc_str(texturefile, 256),
            command: trunc_str(command, 256),
            x1,
            y1,
            x2,
            y2,
            color,
            round,
            aspect,
            flags,
        });
    }

    /// `Touch_ResetDefaultButtons`.
    pub fn reset_default_buttons(&mut self) {
        self.defaults.clear();
    }

    /// `Touch_LoadDefaults_f`.
    pub fn load_defaults(&mut self, host: &dyn TouchHost) {
        let defaults = self.defaults.clone();
        let (sw, sh) = host.screen_wh();
        for d in &defaults {
            let (mut x1, mut y1, mut x2, mut y2) = (d.x1, d.y1, d.x2, d.y2);
            let c = touch_check_coords(&self.settings, sw, sh, x1, y1, x2, y2);
            x1 = c.0;
            y1 = c.1;
            x2 = c.2;
            y2 = c.3;
            if d.aspect != 0.0 && d.round == TouchRound::Aspect.to_i32() {
                if d.texturefile.starts_with('#') {
                    y2 = y1 + host.char_height_ratio() * d.aspect + (self.swidth * 2) as f32 / sh;
                } else {
                    y2 = y1 + (x2 - x1) * (sw / sh) * d.aspect;
                }
            }
            let c = touch_check_coords(&self.settings, sw, sh, x1, y1, x2, y2);
            x1 = c.0;
            y1 = c.1;
            x2 = c.2;
            y2 = c.3;
            let idx = self.add_button(
                ListKind::User,
                &d.name,
                &d.texturefile,
                &d.command,
                x1,
                y1,
                x2,
                y2,
                d.color,
            );
            self.list_user[idx].flags |= d.flags;
            self.list_user[idx].aspect = d.aspect;
        }
    }

    /// `Touch_SetColor` (all pattern matches in list).
    pub fn set_color(&mut self, kind: ListKind, pattern: &str, color: [u8; 4]) {
        for b in self.list_mut(kind) {
            if is_match(pattern, &b.name) {
                b.color = color;
            }
        }
    }
    /// `Touch_SetTexture` (first exact match; texture=-1 marks reload).
    pub fn set_texture(&mut self, kind: ListKind, name: &str, texture: &str) {
        if let Some(i) = Self::find_in(self.list(kind), name) {
            let tex = trunc_str(texture, 256);
            let b = &mut self.list_mut(kind)[i];
            b.texture = -1;
            b.texturefile = tex;
        }
    }
    /// `Touch_SetCommand` (first exact match; keyword retype, no reset).
    pub fn set_command(&mut self, kind: ListKind, name: &str, command: &str) {
        if let Some(i) = Self::find_in(self.list(kind), name) {
            let b = &mut self.list_mut(kind)[i];
            if let Some(t) = TouchButtonType::from_command(command) {
                b.ty = t;
            }
            b.command = trunc_str(command, 256);
        }
    }
    /// `Touch_HideButtons` (user list, pattern).
    pub fn hide_buttons(&mut self, pattern: &str, hide: bool) {
        for b in &mut self.list_user {
            if is_match(pattern, &b.name) {
                if hide {
                    b.flags |= TOUCH_FL_HIDE;
                } else {
                    b.flags &= !TOUCH_FL_HIDE;
                }
            }
        }
    }
    /// `Touch_FadeButtons` (pattern in list).
    pub fn fade_buttons(&mut self, kind: ListKind, pattern: &str, speed: f32, end: f32, start: f32) {
        for b in self.list_mut(kind) {
            if is_match(pattern, &b.name) {
                if start >= 0.0 {
                    b.fade = start;
                }
                b.fadespeed = speed;
                b.fadeend = end;
            }
        }
    }

    /// `Touch_SetClientOnly`. SDL part via host.
    pub fn set_client_only(&mut self, host: &mut dyn TouchHost, state: bool) {
        self.clientonly = state;
        host.set_mouse_visible(state);
        self.move_finger = -1;
        self.look_finger = -1;
        self.forward = 0.0;
        self.side = 0.0;
        host.sdl_set_client_only(state);
        if state {
            host.deactivate_mouse();
        } else {
            host.get_relative_mouse_state();
        }
    }

    /// `Touch_IsVisible` (max_clients supplied by host in C callers).
    pub fn is_visible(&self, b: &TouchButton, max_clients: i32) -> bool {
        if b.flags & TOUCH_FL_CLIENT == 0 && self.clientonly {
            return false;
        }
        if self.state >= TouchState::Edit {
            return true;
        }
        if b.flags & TOUCH_FL_HIDE != 0 {
            return false;
        }
        if b.flags & TOUCH_FL_SP != 0 && max_clients != 1 {
            return false;
        }
        if b.flags & TOUCH_FL_MP != 0 && max_clients == 1 {
            return false;
        }
        true
    }

    // ------------------------------------------------------------ editor

    /// `Touch_EnableEdit_f`.
    pub fn enable_edit(&mut self) {
        if self.state == TouchState::None {
            self.state = TouchState::Edit;
        }
        self.resize_finger = -1;
        self.move_finger = -1;
        self.look_finger = -1;
        self.move_idx = None;
        self.configchanged = true;
    }

    /// `Touch_DisableEdit_f`.
    pub fn disable_edit(&mut self, host: &mut dyn TouchHost) {
        self.state = TouchState::None;
        if let Some(i) = self.edit_idx {
            if let Some(b) = self.list_user.get_mut(i) {
                b.finger = -1;
            }
        }
        if let Some(i) = self.selection_idx {
            if let Some(b) = self.list_user.get_mut(i) {
                b.finger = -1;
            }
        }
        self.edit_idx = None;
        self.selection_idx = None;
        self.resize_finger = -1;
        self.move_finger = -1;
        self.look_finger = -1;
        if self.settings.in_menu {
            self.settings.in_menu = false; // Cvar_Set("touch_in_menu","0")
        } else if host.key_dest() == KeyDest::Game {
            self.write_config(host);
        }
    }

    /// `Touch_ToggleSelection_f`.
    pub fn toggle_selection(&mut self) {
        if let Some(i) = self.selection_idx {
            if let Some(b) = self.list_user.get_mut(i) {
                b.flags ^= TOUCH_FL_HIDE;
            }
        }
    }

    /// `Touch_ReloadConfig_f` (exec part via host).
    pub fn reload_config(&mut self, host: &mut dyn TouchHost) {
        self.state = TouchState::None;
        if let Some(i) = self.edit_idx {
            if let Some(b) = self.list_user.get_mut(i) {
                b.finger = -1;
            }
        }
        if let Some(i) = self.selection_idx {
            if let Some(b) = self.list_user.get_mut(i) {
                b.finger = -1;
            }
        }
        self.edit_idx = None;
        self.selection_idx = None;
        self.resize_finger = -1;
        self.move_finger = -1;
        self.look_finger = -1;
        let cfg = self.settings.config_file.clone();
        host.exec_command(&format!("exec {cfg}\n"));
    }

    /// `Touch_InitEditor`.
    pub fn init_editor(&mut self, host: &dyn TouchHost) {
        let (sw, sh) = host.screen_wh();
        let x = 0.1 * (sh / sw);
        let mut y = 0.05f32;
        self.clear_list(ListKind::Edit);
        let white = [255u8, 255, 255, 255];
        let mut add = |sys: &mut Self, name: &str, tex: &str, cmd: &str, x1: f32, y1: f32, x2: f32, y2: f32, f: i32| {
            let i = sys.add_button(ListKind::Edit, name, tex, cmd, x1, y1, x2, y2, white);
            sys.list_edit[i].flags |= f;
            i
        };
        add(self, "close", "touch_default/edit_close.tga", "touch_disableedit", 0.0, y, x, y + 0.1, TOUCH_FL_NOEDIT);
        add(self, "close", "#Close and save", "", x, y, x + 0.2, y + 0.1, TOUCH_FL_NOEDIT);
        y += 0.2;
        add(self, "cancel", "touch_default/edit_reset.tga", "touch_reloadconfig", 0.0, y, x, y + 0.1, TOUCH_FL_NOEDIT);
        add(self, "close", "#Cancel and reset", "", x, y, x + 0.2, y + 0.1, TOUCH_FL_NOEDIT);
        y += 0.2;
        let i = add(self, "showhide", "touch_default/edit_hide.tga", "touch_toggleselection", 0.0, y, x, y + 0.1, 0);
        self.list_edit[i].flags |= TOUCH_FL_HIDE | TOUCH_FL_NOEDIT;
        self.hidebutton_idx = Some(i);
    }

    /// `Touch_RoundAll_f`.
    pub fn round_all(&mut self, host: &dyn TouchHost) {
        if !self.settings.grid_enable {
            return;
        }
        let (sw, sh) = host.screen_wh();
        for b in &mut self.list_user {
            let c = touch_check_coords(&self.settings, sw, sh, b.x1, b.y1, b.x2, b.y2);
            b.x1 = c.0;
            b.y1 = c.1;
            b.x2 = c.2;
            b.y2 = c.3;
        }
    }

    // ------------------------------------------------------------ motion

    /// `Touch_Motion` (walk + look). Called only for event_motion.
    pub fn motion(&mut self, finger: i32, x: f32, y: f32, mut dx: f32, mut dy: f32) {
        if finger == self.move_finger {
            if self.settings.forwardzone <= 0.0 {
                self.settings.forwardzone = 0.5;
            }
            if self.settings.sidezone <= 0.0 {
                self.settings.sidezone = 0.3;
            }
            let mv = self.move_idx.and_then(|i| self.list_user.get(i).cloned());
            match mv.as_ref().map(|b| b.ty) {
                None | Some(TouchButtonType::Move) => {
                    self.forward = (self.move_start_y - y) / self.settings.forwardzone;
                    self.side = (x - self.move_start_x) / self.settings.sidezone;
                }
                Some(TouchButtonType::Joy) => {
                    let b = mv.unwrap();
                    self.forward = ((b.y2 + b.y1) - y * 2.0) / (b.y2 - b.y1) * self.settings.joy_radius;
                    self.side = (x * 2.0 - (b.x2 + b.x1)) / (b.x2 - b.x1) * self.settings.joy_radius;
                }
                Some(TouchButtonType::Dpad) => {
                    let b = mv.unwrap();
                    self.forward = (((b.y2 + b.y1) - y * 2.0) / (b.y2 - b.y1) * self.settings.dpad_radius).round();
                    self.side = ((x * 2.0 - (b.x2 + b.x1)) / (b.x2 - b.x1) * self.settings.dpad_radius).round();
                }
                _ => {}
            }
            self.forward = bound(-1.0, self.forward, 1.0);
            self.side = bound(-1.0, self.side, 1.0);
        }

        if finger == self.look_finger {
            if self.precision {
                dx *= self.settings.precise_amount;
                dy *= self.settings.precise_amount;
            }
            if self.settings.nonlinear_look {
                let dabs0 = (dx * dx + dy * dy).sqrt();
                if dabs0 < 0.000001 {
                    return;
                }
                let dcos = dx / dabs0;
                let dsin = dy / dabs0;
                let mut dabs = dabs0;
                if self.settings.exp_mult > 1.0 {
                    dabs = (dabs * self.settings.exp_mult).exp() - 1.0;
                    dabs /= self.settings.exp_mult;
                }
                if self.settings.pow_mult > 1.0 && self.settings.pow_factor > 1.0 {
                    dabs = (dabs * self.settings.pow_mult).powf(self.settings.pow_factor) / self.settings.pow_mult;
                }
                dx = dabs * dcos;
                dy = dabs * dsin;
            }
            if dx.is_nan() || dy.is_nan() {
                return;
            }
            self.yaw -= dx * self.settings.yaw;
            self.pitch += dy * self.settings.pitch;
        }
    }

    /// `Touch_ButtonPress`: front-to-back hit testing on `kind` list.
    pub fn button_press(
        &mut self,
        kind: ListKind,
        ty: TouchEventType,
        finger: i32,
        x: f32,
        y: f32,
        host: &mut dyn TouchHost,
    ) -> bool {
        let mut result = false;
        let len = self.list(kind).len();
        let max_clients = host.max_clients();
        for rev in 0..len {
            let idx = len - 1 - rev;
            let (bty, flags, bfinger, hit, command) = {
                let b = &self.list(kind)[idx];
                (b.ty, b.flags, b.finger, b.contains(x, y), b.command.clone())
            };
            if !self.is_visible(&self.list(kind)[idx].clone(), max_clients) {
                continue;
            }
            if ty == TouchEventType::Down && hit {
                self.list_mut(kind)[idx].finger = finger;
                if bty == TouchButtonType::Command {
                    host.exec_command(&format!("{command}\n"));
                    if flags & TOUCH_FL_PRECISION != 0 {
                        self.precision = true;
                    }
                    result = true;
                }
                if matches!(bty, TouchButtonType::Move | TouchButtonType::Joy | TouchButtonType::Dpad) {
                    if self.move_finger != -1 {
                        self.list_mut(kind)[idx].finger = self.move_finger;
                        continue;
                    }
                    result = true;
                    if self.look_finger == finger {
                        self.move_finger = -1;
                        self.look_finger = -1;
                        let list = self.list_mut(kind);
                        for nb in list.iter_mut() {
                            if nb.ty == TouchButtonType::Move || nb.ty == TouchButtonType::Look {
                                nb.finger = -1;
                            }
                        }
                        host.msg(&format!("Touch: touch_move on look finger {finger}!\n"));
                        continue;
                    }
                    self.move_finger = finger;
                    // C stores pointer to the user-list button; edit-list
                    // move buttons do not exist in practice (press on edit
                    // list only routes commands). Keep user index only.
                    if kind == ListKind::User {
                        self.move_idx = Some(idx);
                    }
                    let (bx1, by1, bx2, by2) = {
                        let b = &self.list(kind)[idx];
                        (b.x1, b.y1, b.x2, b.y2)
                    };
                    match bty {
                        TouchButtonType::Move => {
                            self.move_start_x = x;
                            self.move_start_y = y;
                        }
                        TouchButtonType::Joy => {
                            self.move_start_y = (by2 + by1) / 2.0;
                            self.move_start_x = (bx2 + bx1) / 2.0;
                            self.forward = ((by2 + by1) - y * 2.0) / (by2 - by1);
                            self.side = (x * 2.0 - (bx2 + bx1)) / (bx2 - bx1);
                        }
                        TouchButtonType::Dpad => {
                            self.move_start_y = (by2 + by1) / 2.0;
                            self.move_start_x = (bx2 + bx1) / 2.0;
                            self.forward = (((by2 + by1) - y * 2.0) / (by2 - by1)).round();
                            self.side = ((x * 2.0 - (bx2 + bx1)) / (bx2 - bx1)).round();
                        }
                        _ => unreachable!(),
                    }
                }
                if bty == TouchButtonType::Look {
                    if self.look_finger != -1 {
                        self.list_mut(kind)[idx].finger = self.look_finger;
                        continue;
                    }
                    result = true;
                    if self.move_finger == finger {
                        self.move_finger = -1;
                        self.look_finger = -1;
                        let list = self.list_mut(kind);
                        for nb in list.iter_mut() {
                            if nb.ty == TouchButtonType::Move || nb.ty == TouchButtonType::Look {
                                nb.finger = -1;
                            }
                        }
                        host.msg(&format!("touch: touch_look on move finger {finger}!\n"));
                        continue;
                    }
                    self.look_finger = finger;
                }
            }
            if ty == TouchEventType::Up && finger == bfinger {
                self.list_mut(kind)[idx].finger = -1;
                if bty == TouchButtonType::Command {
                    if command.starts_with('+') {
                        let mut c = command.clone();
                        c.replace_range(..1, "-");
                        host.exec_command(&format!("{c}\n"));
                    }
                    if flags & TOUCH_FL_PRECISION != 0 {
                        self.precision = false;
                    }
                    result = true;
                }
                if matches!(bty, TouchButtonType::Move | TouchButtonType::Joy | TouchButtonType::Dpad) {
                    self.move_finger = -1;
                    self.forward = 0.0;
                    self.side = 0.0;
                    self.move_idx = None;
                }
                if bty == TouchButtonType::Look {
                    self.look_finger = -1;
                }
            }
        }
        result
    }

    /// `Touch_EditMove`.
    pub fn edit_move(&mut self, ty: TouchEventType, finger: i32, dx: f32, dy: f32, host: &dyn TouchHost) {
        let Some(eidx) = self.edit_idx else { return };
        if self.list_user.get(eidx).map(|b| b.finger) == Some(finger) {
            if ty == TouchEventType::Up {
                let (x1, y1, x2, y2) = {
                    let b = &self.list_user[eidx];
                    (b.x1, b.y1, b.x2, b.y2)
                };
                let c = self.check_coords_host(host, x1, y1, x2, y2);
                {
                    let b = &mut self.list_user[eidx];
                    b.x1 = c.0;
                    b.y1 = c.1;
                    b.x2 = c.2;
                    b.y2 = c.3;
                }
                let (bty, bhide) = {
                    let b = &self.list_user[eidx];
                    (b.ty, b.flags & TOUCH_FL_HIDE != 0)
                };
                self.touch_edit_clear();
                if bty == TouchButtonType::Command {
                    self.selection_idx = Some(eidx);
                    if let Some(h) = self.hidebutton_idx {
                        if let Some(hb) = self.list_edit.get_mut(h) {
                            hb.texture = -1;
                            hb.flags &= !TOUCH_FL_HIDE;
                            hb.texturefile = if bhide {
                                "touch_default/edit_show.tga".into()
                            } else {
                                "touch_default/edit_hide.tga".into()
                            };
                        }
                    }
                }
            }
            if ty == TouchEventType::Motion {
                let b = &mut self.list_user[eidx];
                b.y1 += dy;
                b.y2 += dy;
                b.x1 += dx;
                b.x2 += dx;
            }
        } else {
            match ty {
                TouchEventType::Down => {
                    if self.resize_finger == -1 {
                        self.resize_finger = finger;
                    }
                }
                TouchEventType::Up => {
                    if self.resize_finger == finger {
                        self.resize_finger = -1;
                    }
                }
                TouchEventType::Motion => {
                    if self.resize_finger == finger {
                        let b = &mut self.list_user[eidx];
                        b.y2 += dy;
                        b.x2 += dx;
                    }
                }
            }
        }
    }

    /// `Touch_ButtonEdit`.
    pub fn button_edit(
        &mut self,
        ty: TouchEventType,
        finger: i32,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        host: &mut dyn TouchHost,
    ) -> bool {
        let (sw, sh) = host.screen_wh();
        if ty == TouchEventType::Down {
            if x < grid_x(&self.settings) && y < grid_y(&self.settings, sw, sh) {
                self.showeditbuttons = !self.showeditbuttons;
                return true;
            }
            if self.showeditbuttons
                && self.button_press(ListKind::Edit, ty, finger, x, y, host)
            {
                return true;
            }
        }
        let len = self.list_user.len();
        for rev in 0..len {
            let idx = len - 1 - rev;
            let b = self.list_user[idx].clone();
            if ty == TouchEventType::Down && b.contains(x, y) {
                self.list_user[idx].finger = finger;
                if b.flags & TOUCH_FL_NOEDIT != 0 {
                    continue;
                }
                self.edit_idx = Some(idx);
                self.selection_idx = None;
                // Bring command button to front (move to list end).
                if idx + 1 < len && b.ty == TouchButtonType::Command {
                    let btn = self.list_user.remove(idx);
                    self.list_user.push(btn);
                    let new_idx = self.list_user.len() - 1;
                    self.edit_idx = Some(new_idx);
                    if let Some(m) = self.move_idx {
                        if m == idx {
                            self.move_idx = Some(new_idx);
                        } else if m > idx {
                            self.move_idx = Some(m - 1);
                        }
                    }
                }
                self.state = TouchState::EditMove;
                let _ = (dx, dy);
                return true;
            }
            if ty == TouchEventType::Up && finger == b.finger {
                self.list_user[idx].finger = -1;
            }
        }
        if ty == TouchEventType::Down {
            self.selection_idx = None;
            if let Some(h) = self.hidebutton_idx {
                if let Some(hb) = self.list_edit.get_mut(h) {
                    hb.flags |= TOUCH_FL_HIDE;
                }
            }
        }
        false
    }

    /// `Touch_ControlsEvent`. Returns 1/true like C.
    pub fn controls_event(
        &mut self,
        ty: TouchEventType,
        finger: i32,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        host: &mut dyn TouchHost,
    ) -> i32 {
        if self.state == TouchState::EditMove {
            self.edit_move(ty, finger, dx, dy, host);
            return 1;
        }
        if self.state == TouchState::Edit && self.button_edit(ty, finger, x, y, dx, dy, host) {
            return 1;
        }
        if self.button_press(ListKind::User, ty, finger, x, y, host) {
            return 1;
        }
        if ty == TouchEventType::Motion {
            self.motion(finger, x, y, dx, dy);
        }
        1
    }

    /// `IN_TouchEvent` (touch.h). Returns 1 handled / 0 delegate-to-mouse.
    pub fn touch_event(
        &mut self,
        ty: TouchEventType,
        finger: i32,
        x: f32,
        y: f32,
        dx: f32,
        dy: f32,
        host: &mut dyn TouchHost,
    ) -> i32 {
        let (swi, shi) = host.screen_wh_int();
        let to_x = |v: f32| swi as f32 * v;
        let to_y = |v: f32| shi as f32 * v;
        if host.key_dest() != KeyDest::Game && !self.settings.in_menu {
            self.move_finger = -1;
            self.resize_finger = -1;
            self.look_finger = -1;
            let kd = host.key_dest();
            if kd == KeyDest::Console || kd == KeyDest::Message {
                host.enable_text_input(true, true);
                if kd == KeyDest::Console {
                    self.console_scroll_y += dy;
                    if dy > 0.4 {
                        host.con_bottom();
                    }
                    if self.console_scroll_y > 0.01 {
                        host.con_page_up(1);
                        self.console_scroll_y = 0.0;
                    }
                    if self.console_scroll_y < -0.01 {
                        host.con_page_down(1);
                        self.console_scroll_y = 0.0;
                    }
                }
                if ty == TouchEventType::Down && x < 0.1 && y > 0.9 {
                    host.exec_command("escape\n");
                }
            }
            host.mouse_move(to_x(x), to_y(y));
            if ty == TouchEventType::Down {
                host.key_event(K_MOUSE1, true);
            }
            if ty == TouchEventType::Up {
                host.key_event(K_MOUSE1, false);
            }
            return 0;
        }

        if host.vgui_active() {
            host.vgui_mouse_move(to_x(x), to_y(y));
            if ty != TouchEventType::Motion {
                host.vgui_key_event(K_MOUSE1, if ty == TouchEventType::Down { 1 } else { 0 });
            }
            if host.mouse_visible() && ty == TouchEventType::Motion {
                return 0;
            }
        }

        if !self.initialized || (!self.settings.touch_enable && !self.clientonly) {
            return 0;
        }
        if host.client_touch_event(ty, finger, x, y, dx, dy) {
            return 1;
        }
        self.controls_event(ty, finger, x, y, dx, dy, host)
    }

    /// `Touch_GetMove`: adds accumulated values, zeroes yaw/pitch.
    pub fn get_move_into(
        &mut self,
        forward: &mut f32,
        side: &mut f32,
        yaw: &mut f32,
        pitch: &mut f32,
    ) {
        *forward += self.forward;
        *side += self.side;
        *yaw += self.yaw;
        *pitch += self.pitch;
        self.yaw = 0.0;
        self.pitch = 0.0;
    }
    /// Convenience: `(forward, side, yaw, pitch)` added to zeroes.
    pub fn get_move(&mut self) -> (f32, f32, f32, f32) {
        let (mut f, mut s, mut y, mut p) = (0.0, 0.0, 0.0, 0.0);
        self.get_move_into(&mut f, &mut s, &mut y, &mut p);
        (f, s, y, p)
    }

    /// `Touch_KeyEvent`: emulates touch from mouse when touch disabled
    /// but client-only buttons are up.
    pub fn touch_key_event(&mut self, key: i32, down: i32, host: &mut dyn TouchHost) -> i32 {
        if self.settings.touch_enable {
            return 0;
        }
        if !self.clientonly {
            return 0;
        }
        let (xi, yi) = host.mouse_position();
        let (sw, sh) = host.screen_wh();
        let ty = if down != 0 { TouchEventType::Down } else { TouchEventType::Up };
        let finger = if key == K_MOUSE1 { 0 } else { 1 };
        self.controls_event(ty, finger, xi as f32 / sw, yi as f32 / sh, 0.0, 0.0, host)
    }

    // ------------------------------------------------------------ drawing

    fn to_scrn_x(&self, host: &dyn TouchHost, v: f32) -> f32 {
        host.screen_wh_int().0 as f32 * v
    }
    fn to_scrn_y(&self, host: &dyn TouchHost, v: f32) -> f32 {
        host.screen_wh_int().1 as f32 * v
    }

    /// `Touch_DrawTexture`.
    pub fn draw_texture(
        &self,
        host: &mut dyn TouchHost,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        texture: i32,
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    ) {
        if x1 >= x2 || y1 >= y2 {
            return;
        }
        host.set_color(r, g, b, a);
        let (dx, dy, dw, dh) = (
            self.to_scrn_x(host, x1),
            self.to_scrn_y(host, y1),
            self.to_scrn_x(host, x2 - x1),
            self.to_scrn_y(host, y2 - y1),
        );
        host.draw_stretch_pic(dx, dy, dw, dh, 0.0, 0.0, 1.0, 1.0, texture);
    }

    /// `Touch_DrawCharacter` (credits font via host). Returns width.
    pub fn draw_character(
        &self,
        host: &mut dyn TouchHost,
        x: f32,
        y: f32,
        number: i32,
        size: f32,
    ) -> f32 {
        if !host.font_valid() {
            return 0.0;
        }
        let number = (number & 255) as u8;
        let Some(prc) = host.font_char(number) else { return 0.0 };
        if prc.tex_w == 0 || prc.tex_h == 0 {
            return 0.0;
        }
        let (s1, t1) = (prc.left as f32 / prc.tex_w as f32, prc.top as f32 / prc.tex_h as f32);
        let (s2, t2) = (prc.right as f32 / prc.tex_w as f32, prc.bottom as f32 / prc.tex_h as f32);
        let width = (prc.right - prc.left) as f32 / 1024.0 * size;
        let height = (prc.bottom - prc.top) as f32 / 1024.0 * size;
        let tex = host.font_texture();
        let (dx, dy) = (self.to_scrn_x(host, x), self.to_scrn_y(host, y));
        let (dw, dh) = (self.to_scrn_x(host, width), self.to_scrn_x(host, height)); // C: TO_SCRN_X(height)
        host.draw_stretch_pic(dx, dy, dw, dh, s1, t1, s2, t2, tex);
        width
    }

    /// `Touch_DrawText`. Returns final x1 (or 2*GRID_X when font invalid).
    pub fn draw_text(
        &self,
        host: &mut dyn TouchHost,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        s: &str,
        color: [u8; 4],
        size: f32,
    ) -> f32 {
        let (sw, sh) = host.screen_wh();
        let gx = grid_x(&self.settings);
        let mut x1 = x1;
        let mut y1 = y1;
        let x = x1;
        let maxy = y2;
        let maxx = if x2 != 0.0 {
            x2 - host.font_char_width(b'M') / 1024.0 * size
        } else {
            1.0
        };
        if !host.font_valid() {
            return gx * 2.0;
        }
        host.set_render_mode(RenderMode::TransAdd);
        let a = color[3] as f32 / 255.0;
        host.set_color(
            (color[0] as f32 * a) as u8,
            (color[1] as f32 * a) as u8,
            (color[2] as f32 * a) as u8,
            255,
        );
        let bytes = s.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b';' && x1 < maxx {
                let c = bytes[i];
                i += 1;
                x1 += self.draw_character(host, x1, y1, c as i32, size);
            }
            y1 += host.font_char_height() / 1024.0 * size / sh * sw;
            if y1 >= maxy {
                break;
            }
            if i < bytes.len() && (bytes[i] == b'\n' || bytes[i] == b';') {
                i += 1;
            }
            x1 = x;
        }
        host.set_render_mode(RenderMode::TransTexture);
        x1
    }

    /// `Touch_DrawButtons` for one list.
    pub fn draw_buttons(&mut self, kind: ListKind, host: &mut dyn TouchHost) {
        let max_clients = host.max_clients();
        let (sw, sh) = host.screen_wh();
        let len = self.list(kind).len();
        for idx in 0..len {
            let b = self.list(kind)[idx].clone();
            if self.is_visible(&b, max_clients) {
                let mut color = b.color;
                let mut fade_val = b.fade;
                if b.fadespeed != 0.0 {
                    let nb = &mut self.list_mut(kind)[idx];
                    nb.fade += nb.fadespeed * host.frame_time();
                    nb.fade = bound(0.0, nb.fade, 1.0);
                    if nb.fade == 0.0 || nb.fade == 1.0 {
                        nb.fadespeed = 0.0;
                    }
                    if (nb.fade >= nb.fadeend && nb.fadespeed > 0.0)
                        || (nb.fade <= nb.fadeend && nb.fadespeed < 0.0)
                    {
                        nb.fadespeed = 0.0;
                        nb.fade = nb.fadeend;
                    }
                    fade_val = nb.fade;
                }
                if b.finger != -1 && b.flags & TOUCH_FL_CLIENT == 0 {
                    for ch in 0..4 {
                        color[ch] = bound(0.0, color[ch] as f32 * self.settings.highlight[ch], 255.0) as u8;
                    }
                }
                // C: color[3] *= fade (after highlight), once.
                color[3] = (color[3] as f32 * fade_val) as u8;
                if b.texturefile.starts_with('#') {
                    let size = if b.aspect != 0.0 { b.aspect } else { 1.0 };
                    let tx = self.swidth as f32 / sw;
                    let ty = self.swidth as f32 / sh;
                    let text = b.texturefile[1..].to_string();
                    self.draw_text(host, tx + b.x1, ty + b.y1, b.x2, b.y2, &text, color, size);
                } else if !b.texturefile.is_empty() {
                    // texture load through host, stored back
                    let mut tex = b.texture;
                    if tex == -1 {
                        tex = host.load_texture(&b.texturefile);
                        self.list_mut(kind)[idx].texture = tex;
                    }
                    if b.flags & TOUCH_FL_DRAW_ADDITIVE != 0 {
                        host.set_render_mode(RenderMode::TransAdd);
                    }
                    self.draw_texture(host, b.x1, b.y1, b.x2, b.y2, tex, color[0], color[1], color[2], color[3]);
                    host.set_render_mode(RenderMode::TransTexture);
                }
                if b.flags & TOUCH_FL_STROKE != 0 {
                    let fade = self.list(kind)[idx].fade;
                    let sc = self.scolor;
                    host.set_color(sc[0], sc[1], sc[2], (sc[3] as f32 * fade) as u8);
                    let fill = host.fill_image();
                    let w = self.swidth as f32;
                    let (x1p, y1p) = (self.to_scrn_x(host, b.x1), self.to_scrn_y(host, b.y1));
                    let (x2p, y2p) = (self.to_scrn_x(host, b.x2), self.to_scrn_y(host, b.y2));
                    let hgt = self.to_scrn_y(host, b.y2 - b.y1);
                    let wid = self.to_scrn_x(host, b.x2 - b.x1);
                    host.draw_stretch_pic(x1p, y1p, w, hgt - w, 0.0, 0.0, 1.0, 1.0, fill);
                    host.draw_stretch_pic(x1p + w, y1p, wid - w, w, 0.0, 0.0, 1.0, 1.0, fill);
                    host.draw_stretch_pic(x2p - w, y1p + w, w, hgt - w, 0.0, 0.0, 1.0, 1.0, fill);
                    host.draw_stretch_pic(x1p, y2p - w, wid - w, w, 0.0, 0.0, 1.0, 1.0, fill);
                    host.set_color(255, 255, 255, 255);
                }
            }
            // Editor overlay (outside visibility, as in C).
            if self.state >= TouchState::Edit && b.flags & TOUCH_FL_NOEDIT == 0 {
                let cur = self.list(kind)[idx].clone();
                let fill = host.fill_image();
                if cur.flags & TOUCH_FL_HIDE == 0 {
                    self.draw_texture(host, cur.x1, cur.y1, cur.x2, cur.y2, fill, 255, 255, 0, 32);
                } else {
                    self.draw_texture(host, cur.x1, cur.y1, cur.x2, cur.y2, fill, 128, 128, 128, 128);
                }
                let (px, py) = (self.to_scrn_x(host, cur.x1), self.to_scrn_y(host, cur.y1));
                host.draw_string(px, py, &cur.name.clone(), [255, 255, 127, 255]);
            }
        }
    }

    /// `Touch_Draw`.
    pub fn draw(&mut self, host: &mut dyn TouchHost) {
        if !self.initialized || (!self.settings.touch_enable && !self.clientonly) {
            return;
        }
        if host.key_dest() != KeyDest::Game && !self.settings.in_menu {
            return;
        }
        host.set_render_mode(RenderMode::TransTexture);
        let (sw, sh) = host.screen_wh();
        if self.state >= TouchState::Edit && self.settings.grid_enable {
            let fill = host.fill_image();
            let (r, g, b, a) = if self.settings.in_menu {
                (32, 32, 32, 255)
            } else {
                (0, 0, 0, 112)
            };
            self.draw_texture(host, 0.0, 0.0, 1.0, 1.0, fill, r, g, b, a);
            host.set_color(0, 224, 224, 112);
            let gx = grid_x(&self.settings);
            if gx > 0.0 {
                let mut x = 0.0;
                while x < 1.0 {
                    let px = self.to_scrn_x(host, x);
                    let full_h = self.to_scrn_y(host, 1.0);
                    host.draw_stretch_pic(px, 0.0, 1.0, full_h, 0.0, 0.0, 1.0, 1.0, fill);
                    x += gx;
                }
            }
            let gy = grid_y(&self.settings, sw, sh);
            if gy > 0.0 {
                let mut y = 0.0;
                while y < 1.0 {
                    let py = self.to_scrn_y(host, y);
                    let full_w = self.to_scrn_x(host, 1.0);
                    host.draw_stretch_pic(0.0, py, full_w, 1.0, 0.0, 0.0, 1.0, 1.0, fill);
                    y += gy;
                }
            }
        }

        self.draw_buttons(ListKind::User, host);

        if self.state >= TouchState::Edit {
            let fill = host.fill_image();
            if let Some(ei) = self.edit_idx {
                if let Some(eb) = self.list_user.get(ei).cloned() {
                    let c = touch_check_coords(&self.settings, sw, sh, eb.x1, eb.y1, eb.x2, eb.y2);
                    self.draw_texture(host, c.0, c.1, c.2, c.3, fill, 0, 255, 0, 32);
                }
            }
            let (gx, gy) = (grid_x(&self.settings), grid_y(&self.settings, sw, sh));
            self.draw_texture(host, 0.0, 0.0, gx, gy, fill, 255, 255, 255, 64);
            if self.showeditbuttons {
                self.draw_buttons(ListKind::Edit, host);
            }
            if let Some(si) = self.selection_idx {
                if let Some(sel) = self.list_user.get(si).cloned() {
                    self.draw_texture(host, sel.x1, sel.y1, sel.x2, sel.y2, fill, 255, 0, 0, 64);
                    let white = [255u8, 255, 255, 255];
                    host.draw_string(0.0, self.to_scrn_y(host, gy * 11.0), "Selection:", white);
                    let nx = host.draw_string(0.0, self.to_scrn_y(host, gy * 12.0), "Name: ", white);
                    host.draw_string(nx, self.to_scrn_y(host, gy * 12.0), &sel.name.clone(), white);
                    let tx = host.draw_string(0.0, self.to_scrn_y(host, gy * 13.0), "Texture: ", white);
                    host.draw_string(tx, self.to_scrn_y(host, gy * 13.0), &sel.texturefile.clone(), white);
                    let cx = host.draw_string(0.0, self.to_scrn_y(host, gy * 14.0), "Command: ", white);
                    host.draw_string(cx, self.to_scrn_y(host, gy * 14.0), &sel.command.clone(), white);
                }
            }
        }

        host.set_color(255, 255, 255, 255);

        if self.move_finger != -1 && self.move_idx.is_some() && self.settings.move_indicator != 0.0 {
            if self.settings.joy_texture_modified {
                self.settings.joy_texture_modified = false;
                let f = self.settings.joy_texture.clone();
                self.joytexture = host.load_texture(&f);
            }
            let mv = self.move_idx.and_then(|i| self.list_user.get(i).cloned());
            let (width, height) = match mv.as_ref().map(|b| b.ty) {
                Some(TouchButtonType::Move) | None => {
                    (self.settings.sidezone, self.settings.forwardzone)
                }
                Some(_) => {
                    let b = mv.as_ref().unwrap();
                    ((b.x2 - b.x1) / 2.0, (b.y2 - b.y1) / 2.0)
                }
            };
            let gx = grid_x(&self.settings);
            let gy = grid_y(&self.settings, sw, sh);
            let ind = self.settings.move_indicator;
            let joy = self.joytexture;
            host.set_color(255, 255, 255, 128);
            let (dx, dy, dw, dh) = (
                self.to_scrn_x(host, self.move_start_x - gx * ind),
                self.to_scrn_y(host, self.move_start_y - gy * ind),
                self.to_scrn_x(host, gx * 2.0 * ind),
                self.to_scrn_y(host, gy * 2.0 * ind),
            );
            host.draw_stretch_pic(dx, dy, dw, dh, 0.0, 0.0, 1.0, 1.0, joy);
            host.set_color(255, 255, 255, 255);
            let (dx2, dy2) = (
                self.to_scrn_x(host, self.move_start_x + self.side * width - gx * ind),
                self.to_scrn_y(host, self.move_start_y - self.forward * height - gy * ind),
            );
            host.draw_stretch_pic(dx2, dy2, dw, dh, 0.0, 0.0, 1.0, 1.0, joy);
        }
    }

    // ------------------------------------------------------------ config io

    fn exported_flags(flags: i32) -> i32 {
        let mut f = flags;
        if f & TOUCH_FL_DEF_SHOW != 0 {
            f &= !TOUCH_FL_HIDE;
        }
        if f & TOUCH_FL_DEF_HIDE != 0 {
            f |= TOUCH_FL_HIDE;
        }
        f
    }

    /// Shared body of Touch_WriteConfig / Touch_ExportConfig_f text.
    fn config_text(&self, profile_file: &str, include_aspect: bool, scr_w: f32, scr_h: f32, preset: bool) -> String {
        let s = &self.settings;
        let mut out = String::new();
        out.push_str("//=======================================================================\n");
        out.push_str(&format!("//\tCopyright SDLash3D team & XashXT group {} ©\n", crate::current_year_str()));
        out.push_str(if preset {
            "//\t\t\ttouchscreen preset\n"
        } else {
            "//\t\t\ttouchscreen config\n"
        });
        out.push_str("//=======================================================================\n");
        out.push_str(&format!("\ntouch_config_file \"{profile_file}\"\n"));
        out.push_str("\n// touch cvars\n");
        out.push_str("\n// sensitivity settings\n");
        out.push_str(&format!("touch_pitch \"{:.6}\"\n", s.pitch));
        out.push_str(&format!("touch_yaw \"{:.6}\"\n", s.yaw));
        out.push_str(&format!("touch_forwardzone \"{:.6}\"\n", s.forwardzone));
        out.push_str(&format!("touch_sidezone \"{:.6}\"\n", s.sidezone));
        out.push_str(&format!("touch_nonlinear_look \"{}\"\n", s.nonlinear_look as i32));
        out.push_str(&format!("touch_pow_factor \"{:.6}\"\n", s.pow_factor));
        out.push_str(&format!("touch_pow_mult \"{:.6}\"\n", s.pow_mult));
        out.push_str(&format!("touch_exp_mult \"{:.6}\"\n", s.exp_mult));
        out.push_str("\n// grid settings\n");
        out.push_str(&format!("touch_grid_count \"{}\"\n", s.grid_count));
        out.push_str(&format!("touch_grid_enable \"{}\"\n", s.grid_enable as i32));
        out.push_str("\n// global overstroke (width, r, g, b, a)\n");
        out.push_str(&format!(
            "touch_set_stroke {} {} {} {} {}\n",
            self.swidth, self.scolor[0], self.scolor[1], self.scolor[2], self.scolor[3]
        ));
        out.push_str("\n// highlight when pressed\n");
        for (n, v) in [("r", s.highlight[0]), ("g", s.highlight[1]), ("b", s.highlight[2]), ("a", s.highlight[3])] {
            out.push_str(&format!("touch_highlight_{n} \"{v:.6}\"\n"));
        }
        out.push_str("\n// _joy and _dpad options\n");
        out.push_str(&format!("touch_dpad_radius \"{:.6}\"\n", s.dpad_radius));
        out.push_str(&format!("touch_joy_radius \"{:.6}\"\n", s.joy_radius));
        out.push_str("\n// how much slowdown when Precise Look button pressed\n");
        out.push_str(&format!("touch_precise_amount \"{:.6}\"\n", s.precise_amount));
        out.push_str("\n// enable/disable move indicator\n");
        out.push_str(&format!("touch_move_indicator \"{}\"\n", s.move_indicator as i32));
        out.push_str("\n// reset menu state when execing config\n");
        out.push_str("touch_setclientonly 0\n");
        out.push_str("\n// touch buttons\n");
        out.push_str("touch_removeall\n");
        for b in &self.list_user {
            if b.flags & TOUCH_FL_CLIENT != 0 {
                continue;
            }
            let flags = Self::exported_flags(b.flags);
            let esc = escape_command(&b.command);
            if include_aspect {
                let aspect = (b.y2 - b.y1) / ((b.x2 - b.x1) / (scr_h / scr_w));
                out.push_str(&format!(
                    "touch_addbutton \"{}\" \"{}\" \"{}\" {:.6} {:.6} {:.6} {:.6} {} {} {} {} {} {:.6}\n",
                    b.name, b.texturefile, esc, b.x1, b.y1, b.x2, b.y2,
                    b.color[0], b.color[1], b.color[2], b.color[3], flags, aspect
                ));
            } else {
                out.push_str(&format!(
                    "touch_addbutton \"{}\" \"{}\" \"{}\" {:.6} {:.6} {:.6} {:.6} {} {} {} {} {}\n",
                    b.name, b.texturefile, esc, b.x1, b.y1, b.x2, b.y2,
                    b.color[0], b.color[1], b.color[2], b.color[3], flags
                ));
            }
        }
        if preset {
            out.push_str("\n// round button coordinates to grid\n");
            out.push_str("touch_roundall\n");
        }
        out
    }

    /// `Touch_WriteConfig` file dance via host FS. False = skipped/failed.
    pub fn write_config(&mut self, host: &mut dyn TouchHost) -> bool {
        if self.list_user.is_empty() {
            return false;
        }
        if host.check_parm("-nowriteconfig") || !self.configchanged {
            return false;
        }
        let cfg = self.settings.config_file.clone();
        host.msg(&format!("IN_TouchWriteConfig(): {cfg}\n"));
        let newfile = format!("{cfg}.new");
        let bakfile = format!("{cfg}.bak");
        let text = self.config_text(&cfg, false, 0.0, 0.0, false);
        if host.fs_write(&newfile, &text) {
            host.fs_delete(&bakfile);
            host.fs_rename(&cfg, &bakfile);
            host.fs_delete(&cfg);
            host.fs_rename(&newfile, &cfg);
            true
        } else {
            host.msg(&format!("Couldn't write {cfg}.\n"));
            false
        }
    }

    /// Serialised write-config text (no FS), for tests/tools.
    pub fn write_config_text(&self) -> Option<String> {
        if self.list_user.is_empty() {
            return None;
        }
        Some(self.config_text(&self.settings.config_file.clone(), false, 0.0, 0.0, false))
    }

    /// `Touch_ExportConfig_f` to a named file via host FS.
    pub fn export_config(&mut self, host: &mut dyn TouchHost, name: &str) -> bool {
        if self.list_user.is_empty() {
            return false;
        }
        let (sw, sh) = host.screen_wh();
        let profilename = if name.contains("touch_presets/") {
            format!("touch_profiles/{} (copy).cfg", file_base(name))
        } else {
            name.to_string()
        };
        host.msg(&format!("Exporting config to {name}\n"));
        let text = self.config_text(&profilename, true, sw, sh, true);
        if host.fs_write(name, &text) {
            true
        } else {
            host.msg(&format!("Couldn't write {name}.\n"));
            false
        }
    }

    /// `Touch_GenetateCode_f` (sic) output text.
    pub fn generate_code_text(&self, scr_w: f32, scr_h: f32) -> Option<String> {
        if self.list_user.is_empty() {
            return None;
        }
        let mut out = String::new();
        let mut c = [0u8; 4];
        for b in &self.list_user {
            if b.flags & TOUCH_FL_CLIENT != 0 {
                continue;
            }
            let flags = Self::exported_flags(b.flags);
            let aspect = (b.y2 - b.y1) / ((b.x2 - b.x1) / (scr_h / scr_w));
            if c != b.color {
                out.push_str(&format!(
                    "unsigned char color[] = {{ {}, {}, {}, {} }};\n",
                    b.color[0], b.color[1], b.color[2], b.color[3]
                ));
                c = b.color;
            }
            let round = if b.ty == TouchButtonType::Command {
                if (aspect - 1.0).abs() < 0.0001 {
                    2
                } else {
                    1
                }
            } else {
                0
            };
            out.push_str(&format!(
                "TOUCH_ADDDEFAULT( \"{}\", \"{}\", \"{}\", {:.6}, {:.6}, {:.6}, {:.6}, color, {}, {:.6}, {} );\n",
                b.name, b.texturefile, b.command, b.x1, b.y1, b.x2, b.y2, round, aspect, flags
            ));
        }
        Some(out)
    }

    // ------------------------------------------------------------ lifecycle

    /// `Touch_Init`: default button table + command registration (via host).
    /// Cvar defaults live in `settings` (TouchSettings::default).
    pub fn init(&mut self, host: &mut dyn TouchHost) -> bool {
        if self.initialized {
            return false;
        }
        self.move_finger = -1;
        self.resize_finger = -1;
        self.look_finger = -1;
        self.state = TouchState::None;
        self.showeditbuttons = true;
        self.clientonly = false;
        self.precision = false;
        self.scolor = [255, 255, 255, 255];
        self.swidth = 1;
        self.defaults.clear();
        self.list_edit.clear();
        self.list_user.clear();
        let w = [255u8, 255, 255, 255];
        // (name, texture, command, x1,y1,x2,y2, round, aspect, flags)
        let defs: &[(&str, &str, &str, f32, f32, f32, f32, i32, f32, i32)] = &[
            ("look", "", "_look", 0.5, 0.0, 1.0, 1.0, 0, 0.0, 0),
            ("move", "", "_move", 0.0, 0.0, 0.5, 1.0, 0, 0.0, 0),
            ("invnext", "touch_default/next_weap.tga", "invnext", 0.0, 0.530200, 0.12, 0.757428, 2, 1.0, 0),
            ("invprev", "touch_default/prev_weap.tga", "invprev", 0.0, 0.075743, 0.12, 0.302971, 2, 1.0, 0),
            ("use", "touch_default/use.tga", "+use", 0.88, 0.454457, 1.0, 0.681685, 2, 1.0, 0),
            ("jump", "touch_default/jump.tga", "+jump", 0.88, 0.227228, 1.0, 0.454457, 2, 1.0, 0),
            ("attack", "touch_default/shoot.tga", "+attack", 0.76, 0.530200, 0.88, 0.757428, 2, 1.0, 0),
            ("attack2", "touch_default/shoot_alt.tga", "+attack2", 0.76, 0.302971, 0.88, 0.530200, 2, 1.0, 0),
            ("loadquick", "touch_default/load.tga", "loadquick", 0.76, 0.0, 0.84, 0.151486, 2, 1.0, 16),
            ("savequick", "touch_default/save.tga", "savequick", 0.84, 0.0, 0.92, 0.151486, 2, 1.0, 16),
            ("messagemode", "touch_default/keyboard.tga", "messagemode", 0.84, 0.0, 0.92, 0.151486, 2, 1.0, 8),
            ("reload", "touch_default/reload.tga", "+reload", 0.0, 0.302971, 0.12, 0.530200, 2, 1.0, 0),
            ("flashlight", "touch_default/flash_light_filled.tga", "impulse 100", 0.92, 0.0, 1.0, 0.151486, 2, 1.0, 0),
            ("scores", "touch_default/map.tga", "+showscores", 0.76, 0.0, 0.84, 0.151486, 2, 1.0, 8),
            ("show_numbers", "touch_default/show_weapons.tga", "exec touch_default/numbers.cfg", 0.44, 0.833171, 0.52, 0.984656, 2, 1.0, 0),
            ("duck", "touch_default/crouch.tga", "+duck", 0.88, 0.757428, 1.0, 0.984656, 2, 1.0, 0),
            ("tduck", "touch_default/tduck.tga", ";+duck", 0.56, 0.833171, 0.62, 0.946785, 2, 1.0, 0),
            ("edit", "touch_default/settings.tga", "touch_enableedit", 0.42, 0.0, 0.5, 0.151486, 2, 1.0, 32),
            ("menu", "touch_default/menu.tga", "escape", 0.0, 0.833171, 0.08, 0.984656, 2, 1.0, 0),
        ];
        for d in defs {
            self.add_default_button(d.0, d.1, d.2, d.3, d.4, d.5, d.6, w, d.7, d.8, d.9);
        }
        for c in TOUCH_COMMANDS {
            host.register_command(c);
        }
        host.android_separate_mouse_and_touch();
        self.initialized = true;
        true
    }

    /// `Touch_InitConfig`: exec config file or load defaults, init editor.
    pub fn init_config(&mut self, host: &mut dyn TouchHost) {
        if !self.initialized {
            return;
        }
        host.update_screen_info();
        let cfg = self.settings.config_file.clone();
        if host.fs_exists(&cfg) {
            host.exec_command(&format!("exec \"{cfg}\"\n"));
        } else {
            self.load_defaults(host);
        }
        self.init_editor(host);
        let f = self.settings.joy_texture.clone();
        self.joytexture = host.load_texture(&f);
        self.configchanged = false;
    }

    /// `Touch_Shutdown`.
    pub fn shutdown(&mut self, host: &mut dyn TouchHost) {
        if !self.initialized {
            return;
        }
        self.remove_all();
        for c in TOUCH_SHUTDOWN_COMMANDS {
            host.unregister_command(c);
        }
        self.defaults.clear();
        self.initialized = false;
    }

    // ------------------------------------------------------------ *_f cmds
    // `args` = full argv including command name at [0], like Cmd_Argv.

    fn arg<'a>(args: &[&'a str], i: usize) -> &'a str {
        args.get(i).copied().unwrap_or("")
    }

    /// `Touch_AddButton_f`.
    pub fn add_button_cmd(&mut self, args: &[&str], host: &dyn TouchHost) {
        let argc = args.len();
        if argc >= 12 {
            let color = [
                atoi(Self::arg(args, 8)) as u8,
                atoi(Self::arg(args, 9)) as u8,
                atoi(Self::arg(args, 10)) as u8,
                atoi(Self::arg(args, 11)) as u8,
            ];
            let idx = self.add_button(
                ListKind::User,
                Self::arg(args, 1),
                Self::arg(args, 2),
                Self::arg(args, 3),
                atof(Self::arg(args, 4)),
                atof(Self::arg(args, 5)),
                atof(Self::arg(args, 6)),
                atof(Self::arg(args, 7)),
                color,
            );
            if argc >= 13 {
                self.list_user[idx].flags = atoi(Self::arg(args, 12));
            }
            if argc >= 14 {
                let aspect = atof(Self::arg(args, 13));
                if aspect != 0.0 {
                    let (sw, sh) = host.screen_wh();
                    let b = &mut self.list_user[idx];
                    if !b.texturefile.starts_with('#') {
                        b.y2 = b.y1 + (b.x2 - b.x1) * (sw / sh) * aspect;
                    }
                    b.aspect = aspect;
                }
            }
            return;
        }
        if argc == 8 {
            self.add_button(
                ListKind::User,
                Self::arg(args, 1),
                Self::arg(args, 2),
                Self::arg(args, 3),
                atof(Self::arg(args, 4)),
                atof(Self::arg(args, 5)),
                atof(Self::arg(args, 6)),
                atof(Self::arg(args, 7)),
                [255, 255, 255, 255],
            );
            return;
        }
        if argc == 4 {
            self.add_button(
                ListKind::User,
                Self::arg(args, 1),
                Self::arg(args, 2),
                Self::arg(args, 3),
                0.4, 0.4, 0.6, 0.6,
                [255, 255, 255, 255],
            );
            return;
        }
        let _ = host;
    }

    /// `Touch_ListButtons_f` (msgs via host; sets configchanged like C).
    pub fn list_buttons_cmd(&mut self, host: &mut dyn TouchHost) {
        let items: Vec<(String, String, String, [f32; 4], [u8; 4], i32)> = self
            .list_user
            .iter()
            .map(|b| (b.name.clone(), b.texturefile.clone(), b.command.clone(), [b.x1, b.y1, b.x2, b.y2], b.color, b.flags))
            .collect();
        for (name, tex, cmd, xy, color, flags) in &items {
            host.msg(&format!(
                "{name} {tex} {cmd} {:.6} {:.6} {:.6} {:.6} {} {} {} {} {}\n",
                xy[0], xy[1], xy[2], xy[3], color[0], color[1], color[2], color[3], flags
            ));
            if flags & TOUCH_FL_CLIENT != 0 {
                continue;
            }
            host.ui_add_touch_button(&name, &tex, &cmd, *color, *flags);
        }
        self.configchanged = true;
    }

    /// `Touch_Stroke_f` (no argc check in C; missing args parse as 0).
    pub fn stroke_cmd(&mut self, args: &[&str]) {
        self.swidth = atoi(Self::arg(args, 1));
        self.scolor = [
            atoi(Self::arg(args, 2)) as u8,
            atoi(Self::arg(args, 3)) as u8,
            atoi(Self::arg(args, 4)) as u8,
            atoi(Self::arg(args, 5)) as u8,
        ];
    }

    /// `Touch_SetColor_f`; returns usage message on bad argc.
    pub fn set_color_cmd(&mut self, args: &[&str]) -> Option<&'static str> {
        if args.len() == 6 {
            let color = [
                atoi(Self::arg(args, 2)) as u8,
                atoi(Self::arg(args, 3)) as u8,
                atoi(Self::arg(args, 4)) as u8,
                atoi(Self::arg(args, 5)) as u8,
            ];
            let pat = Self::arg(args, 1).to_string();
            self.set_color(ListKind::User, &pat, color);
            None
        } else {
            Some("Usage: touch_setcolor <pattern> <r> <g> <b> <a>\n")
        }
    }
    /// `Touch_SetTexture_f`.
    pub fn set_texture_cmd(&mut self, args: &[&str]) -> Option<&'static str> {
        if args.len() == 3 {
            let (n, t) = (Self::arg(args, 1).to_string(), Self::arg(args, 2).to_string());
            self.set_texture(ListKind::User, &n, &t);
            None
        } else {
            Some("Usage: touch_settexture <name> <file>\n")
        }
    }
    /// `Touch_SetFlags_f` (usage text keeps C's "<file>" typo).
    pub fn set_flags_cmd(&mut self, args: &[&str]) -> Option<&'static str> {
        if args.len() == 3 {
            if let Some(i) = Self::find_in(&self.list_user, Self::arg(args, 1)) {
                self.list_user[i].flags = atoi(Self::arg(args, 2));
            }
            None
        } else {
            Some("Usage: touch_setflags <name> <file>\n")
        }
    }
    /// `Touch_SetCommand_f`.
    pub fn set_command_cmd(&mut self, args: &[&str]) -> Option<&'static str> {
        if args.len() == 3 {
            let (n, c) = (Self::arg(args, 1).to_string(), Self::arg(args, 2).to_string());
            self.set_command(ListKind::User, &n, &c);
            None
        } else {
            Some("Usage: touch_command <name> <command>\n")
        }
    }
    /// `Touch_Hide_f` / `Touch_Show_f`.
    pub fn hide_cmd(&mut self, args: &[&str]) {
        self.hide_buttons(Self::arg(args, 1), true);
    }
    pub fn show_cmd(&mut self, args: &[&str]) {
        self.hide_buttons(Self::arg(args, 1), false);
    }
    /// `Touch_Fade_f`.
    pub fn fade_cmd(&mut self, args: &[&str]) {
        if args.len() < 4 {
            return;
        }
        let start = if args.len() > 4 { atof(Self::arg(args, 4)) } else { -1.0 };
        let pat = Self::arg(args, 1).to_string();
        self.fade_buttons(
            ListKind::User,
            &pat,
            atof(Self::arg(args, 2)),
            atof(Self::arg(args, 3)),
            start,
        );
    }
    /// `Touch_DeleteProfile_f`.
    pub fn delete_profile_cmd(&mut self, args: &[&str], host: &mut dyn TouchHost) -> Option<&'static str> {
        if args.len() != 2 {
            return Some("Usage: touch_deleteprofile <name>\n");
        }
        host.fs_delete(&format!("touch_profiles/{}.cfg", Self::arg(args, 1)));
        None
    }
    /// `Touch_GenetateCode_f` argc guard + text via host msg.
    pub fn generate_code_cmd(&mut self, args: &[&str], host: &mut dyn TouchHost) {
        if args.len() != 1 {
            host.msg("Usage: touch_generate_code\n");
            return;
        }
        let (sw, sh) = host.screen_wh();
        if let Some(t) = self.generate_code_text(sw, sh) {
            host.msg(&t);
        }
    }
    /// `Touch_ExportConfig_f` argc guard.
    pub fn export_config_cmd(&mut self, args: &[&str], host: &mut dyn TouchHost) {
        if args.len() != 2 {
            host.msg("Usage: touch_exportconfig <name>\n");
            return;
        }
        let name = Self::arg(args, 1).to_string();
        self.export_config(host, &name);
    }
}

/// `Q_timestamp(TIME_YEAR_ONLY)` placeholder (dedup: central time).
/// WriteConfig embeds the year; port uses a fixed token the integrator
/// replaces — kept deterministic for tests.
pub fn current_year_str() -> &'static str {
    "YEAR"
}

// ------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct TestHost {
        commands: Vec<String>,
        msgs: Vec<String>,
        draws: usize,
        textures: Vec<String>,
        written: Vec<(String, String)>,
        deleted: Vec<String>,
        renamed: Vec<(String, String)>,
        registered: Vec<String>,
        unregistered: Vec<String>,
        mouse_moves: Vec<(f32, f32)>,
        key_events: Vec<(i32, bool)>,
        vgui_keys: Vec<(i32, i32)>,
        page_ups: i32,
        page_downs: i32,
        bottoms: i32,
        text_input: Vec<(bool, bool)>,
        max_clients_v: i32,
        key_dest_v: KeyDest,
        frame_time_v: f32,
        exists_v: bool,
        client_touch_v: bool,
        vgui_v: bool,
        mouse_vis_v: bool,
        mouse_pos_v: (i32, i32),
        font_v: bool,
        fill_v: i32,
        write_ok: bool,
        ui_list: Vec<String>,
        visible_set: Vec<bool>,
    }
    impl TestHost {
        fn new() -> Self {
            Self {
                max_clients_v: 1,
                key_dest_v: KeyDest::Game,
                fill_v: 99,
                write_ok: true,
                ..Default::default()
            }
        }
    }
    impl TouchHost for TestHost {
        fn screen_wh(&self) -> (f32, f32) {
            (800.0, 600.0)
        }
        fn max_clients(&self) -> i32 {
            self.max_clients_v
        }
        fn frame_time(&self) -> f32 {
            self.frame_time_v
        }
        fn key_dest(&self) -> KeyDest {
            self.key_dest_v
        }
        fn fill_image(&self) -> i32 {
            self.fill_v
        }
        fn mouse_visible(&self) -> bool {
            self.mouse_vis_v
        }
        fn mouse_position(&self) -> (i32, i32) {
            self.mouse_pos_v
        }
        fn char_height_ratio(&self) -> f32 {
            0.05
        }
        fn exec_command(&mut self, cmd: &str) {
            self.commands.push(cmd.to_string());
        }
        fn msg(&mut self, t: &str) {
            self.msgs.push(t.to_string());
        }
        fn enable_text_input(&mut self, e: bool, f: bool) {
            self.text_input.push((e, f));
        }
        fn con_bottom(&mut self) {
            self.bottoms += 1;
        }
        fn con_page_up(&mut self, _n: i32) {
            self.page_ups += 1;
        }
        fn con_page_down(&mut self, _n: i32) {
            self.page_downs += 1;
        }
        fn mouse_move(&mut self, x: f32, y: f32) {
            self.mouse_moves.push((x, y));
        }
        fn key_event(&mut self, k: i32, d: bool) {
            self.key_events.push((k, d));
        }
        fn vgui_active(&self) -> bool {
            self.vgui_v
        }
        fn vgui_key_event(&mut self, k: i32, d: i32) {
            self.vgui_keys.push((k, d));
        }
        fn client_touch_event(&mut self, _t: TouchEventType, _f: i32, _x: f32, _y: f32, _dx: f32, _dy: f32) -> bool {
            self.client_touch_v
        }
        fn draw_stretch_pic(&mut self, _x: f32, _y: f32, _w: f32, _h: f32, _s1: f32, _t1: f32, _s2: f32, _t2: f32, _t: i32) {
            self.draws += 1;
        }
        fn load_texture(&mut self, f: &str) -> i32 {
            self.textures.push(f.to_string());
            7
        }
        fn font_valid(&self) -> bool {
            self.font_v
        }
        fn font_texture(&self) -> i32 {
            42
        }
        fn font_char(&self, _n: u8) -> Option<FontChar> {
            Some(FontChar { left: 0, top: 0, right: 512, bottom: 256, tex_w: 1024, tex_h: 1024 })
        }
        fn font_char_width(&self, _c: u8) -> f32 {
            512.0
        }
        fn font_char_height(&self) -> f32 {
            512.0
        }
        fn fs_exists(&mut self, _p: &str) -> bool {
            self.exists_v
        }
        fn fs_write(&mut self, p: &str, c: &str) -> bool {
            self.written.push((p.to_string(), c.to_string()));
            self.write_ok
        }
        fn fs_delete(&mut self, p: &str) {
            self.deleted.push(p.to_string());
        }
        fn fs_rename(&mut self, f: &str, t: &str) {
            self.renamed.push((f.to_string(), t.to_string()));
        }
        fn ui_add_touch_button(&mut self, n: &str, _t: &str, _c: &str, _col: [u8; 4], _f: i32) {
            self.ui_list.push(n.to_string());
        }
        fn register_command(&mut self, n: &str) {
            self.registered.push(n.to_string());
        }
        fn unregister_command(&mut self, n: &str) {
            self.unregistered.push(n.to_string());
        }
        fn set_mouse_visible(&mut self, v: bool) {
            self.visible_set.push(v);
        }
    }

    fn sys_with(host: &mut TestHost) -> TouchSystem {
        let mut s = TouchSystem::new();
        s.init(host);
        s.settings.touch_enable = true;
        s
    }
    fn add(s: &mut TouchSystem, name: &str, cmd: &str, x1: f32, y1: f32, x2: f32, y2: f32) -> usize {
        s.add_button(ListKind::User, name, "t.tga", cmd, x1, y1, x2, y2, [255, 255, 255, 255])
    }

    #[test]
    fn init_defaults_table_and_commands() {
        let mut h = TestHost::new();
        let mut s = TouchSystem::new();
        assert!(s.init(&mut h));
        assert!(!s.init(&mut h)); // idempotent
        assert_eq!(s.defaults.len(), 19);
        assert_eq!(s.defaults[0].name, "look");
        assert_eq!(s.defaults[0].command, "_look");
        assert_eq!(s.defaults[2].round, 2);
        assert_eq!(h.registered.len(), 23);
        s.shutdown(&mut h);
        assert_eq!(h.unregistered.len(), 20);
        assert!(!s.initialized);
    }

    #[test]
    fn check_coords_min_clamp_grid() {
        let s = TouchSettings::default(); // grid 50, 800x600
        // min size: GRID_X=0.02 -> 0.04 wide; GRID_Y=800/600/50=0.026667 -> 0.0533
        let (x1, y1, x2, y2) = touch_check_coords(&s, 800.0, 600.0, 0.111, 0.111, 0.12, 0.12);
        assert!((x2 - x1 - 0.04).abs() < 0.011, "{x1} {x2}");
        assert!(y2 > y1);
        // grid rounding on X: round(0.111*50)/50 = 6/50 = 0.12
        assert!((x1 - 0.12).abs() < 1e-6, "{x1}");
        // clamp shift at right edge
        let (x1, _, x2, _) = touch_check_coords(&s, 800.0, 600.0, 0.99, 0.1, 1.5, 0.5);
        assert!(x2 <= 1.0 + 1e-6 && x1 >= 0.0);
        // grid disabled: no rounding
        let mut s2 = TouchSettings::default();
        s2.grid_enable = false;
        let (x1, _, _, _) = touch_check_coords(&s2, 800.0, 600.0, 0.111, 0.1, 0.9, 0.5);
        assert!((x1 - 0.111).abs() < 1e-6);
    }

    #[test]
    fn command_button_plus_minus_and_bounds() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        add(&mut s, "jump", "+jump", 0.1, 0.1, 0.3, 0.3);
        // outside (strict bounds)
        s.touch_event(TouchEventType::Down, 1, 0.05, 0.2, 0.0, 0.0, &mut h);
        assert!(h.commands.is_empty());
        s.touch_event(TouchEventType::Down, 1, 0.2, 0.2, 0.0, 0.0, &mut h);
        assert_eq!(h.commands, vec!["+jump\n"]);
        assert_eq!(s.list_user[0].finger, 1);
        s.touch_event(TouchEventType::Up, 1, 0.9, 0.9, 0.0, 0.0, &mut h); // no bounds on up
        assert_eq!(h.commands, vec!["+jump\n", "-jump\n"]);
        assert_eq!(s.list_user[0].finger, -1);
    }

    #[test]
    fn move_and_look_math() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        add(&mut s, "move", "_move", 0.0, 0.0, 0.5, 1.0);
        add(&mut s, "look", "_look", 0.5, 0.0, 1.0, 1.0);
        s.touch_event(TouchEventType::Down, 1, 0.1, 0.5, 0.0, 0.0, &mut h);
        s.touch_event(TouchEventType::Motion, 1, 0.16, 0.4, 0.06, -0.1, &mut h);
        assert!((s.forward - 1.0).abs() < 1e-6, "{}", s.forward); // (0.5-0.4)/0.06 clamp 1
        assert!((s.side - 1.0).abs() < 1e-6);
        s.touch_event(TouchEventType::Down, 2, 0.8, 0.5, 0.0, 0.0, &mut h);
        s.touch_event(TouchEventType::Motion, 2, 0.8, 0.5, 0.01, -0.02, &mut h);
        assert!((s.yaw - (-1.2)).abs() < 1e-5);
        assert!((s.pitch - (-1.8)).abs() < 1e-5);
        let (f, sd, y, p) = s.get_move();
        assert!((f - 1.0).abs() < 1e-6 && (y + 1.2).abs() < 1e-5);
        assert_eq!(s.yaw, 0.0); // consumed
        let _ = sd;
        let _ = p;
    }

    #[test]
    fn joy_instant_and_dpad_round() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        add(&mut s, "joy", "_joy", 0.0, 0.0, 0.4, 0.4);
        s.touch_event(TouchEventType::Down, 3, 0.3, 0.1, 0.0, 0.0, &mut h);
        // forward=((0.4)-0.2)/0.4=0.5 ; side=(0.6-0.4)/0.4=0.5
        assert!((s.forward - 0.5).abs() < 1e-6 && (s.side - 0.5).abs() < 1e-6);
        s.touch_event(TouchEventType::Up, 3, 0.3, 0.1, 0.0, 0.0, &mut h);
        assert_eq!(s.forward, 0.0);
        add(&mut s, "dpad", "_dpad", 0.5, 0.0, 0.9, 0.4);
        s.touch_event(TouchEventType::Down, 4, 0.65, 0.32, 0.0, 0.0, &mut h);
        // fwd=round((0.4-0.64)/0.4)=round(-0.6)=-1 ; side=round((1.3-1.4)/0.4)=round(-0.25)=0
        assert_eq!(s.forward, -1.0);
        assert_eq!(s.side, 0.0);
    }

    #[test]
    fn nonlinear_look_exp_pow() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        add(&mut s, "look", "_look", 0.0, 0.0, 1.0, 1.0);
        s.settings.nonlinear_look = true;
        s.settings.exp_mult = 0.0;
        s.settings.pow_mult = 0.0;
        s.touch_event(TouchEventType::Down, 1, 0.5, 0.5, 0.0, 0.0, &mut h);
        s.touch_event(TouchEventType::Motion, 1, 0.5, 0.5, 0.03, 0.04, &mut h);
        // dabs=0.05, identity rescale; yaw=-0.03*120, pitch=0.04*90
        assert!((s.yaw + 3.6).abs() < 1e-4, "{}", s.yaw);
        assert!((s.pitch - 3.6).abs() < 1e-4);
        // tiny motion skipped (div-by-zero guard)
        let y0 = s.yaw;
        s.touch_event(TouchEventType::Motion, 1, 0.5, 0.5, 0.0, 0.0, &mut h);
        assert_eq!(s.yaw, y0);
    }

    #[test]
    fn visibility_sp_mp_clientonly() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        let sp = add(&mut s, "sp", "loadquick", 0.0, 0.0, 0.1, 0.1);
        s.list_user[sp].flags |= TOUCH_FL_SP;
        h.max_clients_v = 32;
        assert!(!s.is_visible(&s.list_user[sp].clone(), 32));
        assert!(s.is_visible(&s.list_user[sp].clone(), 1));
        let mp = add(&mut s, "mp", "x", 0.2, 0.0, 0.3, 0.1);
        s.list_user[mp].flags |= TOUCH_FL_MP;
        assert!(!s.is_visible(&s.list_user[mp].clone(), 1));
        s.clientonly = true;
        assert!(!s.is_visible(&s.list_user[mp].clone(), 32));
        // C Touch_IsVisible: clientonly check comes BEFORE state>=edit,
        // so edit does not resurrect a non-CLIENT button in clientonly mode.
        s.state = TouchState::Edit;
        assert!(!s.is_visible(&s.list_user[mp].clone(), 32));
        s.clientonly = false;
        // ...but edit overrides the MP rule (hidden at max_clients==1 otherwise)
        assert!(s.is_visible(&s.list_user[mp].clone(), 1));
    }

    #[test]
    fn wildcard_match_and_hide() {
        assert!(is_match("*jump*", "jump"));
        assert!(is_match("*mp", "jump"));
        assert!(is_match("J*p", "jump")); // starcmp: post-* char compared raw-lowercase in C
        // Touch_IsMatch (touch.c) only calls Q_stricmpext when the pattern
        // contains '*'; without '*', only strncmp(name,button,32)==0 matches.
        assert!(!is_match("jum?", "jump"));
        assert!(str_icmp_ext("jum?", "jump")); // ext itself handles '?'
        assert!(is_match("jump", "jump"));
        assert!(!is_match("duck", "jump"));
        // C-faithful: Q_stricmpext("lo","look")==true (pattern exhausted)
        assert!(str_icmp_ext("lo", "look"));
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        add(&mut s, "jump", "+jump", 0.0, 0.0, 0.1, 0.1);
        add(&mut s, "duck", "+duck", 0.2, 0.0, 0.3, 0.1);
        s.hide_buttons("*ump", true);
        assert_ne!(s.list_user[0].flags & TOUCH_FL_HIDE, 0);
        assert_eq!(s.list_user[1].flags & TOUCH_FL_HIDE, 0);
        s.hide_buttons("*ump", false);
        assert_eq!(s.list_user[0].flags & TOUCH_FL_HIDE, 0);
    }

    #[test]
    fn client_button_aspect_and_flags() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        // round=2 (aspect): IN_TouchCheckCoords runs first (grid default on,
        // count 50): GRID_COUNT_Y = 50*600/800 = 37.5, so y1 snaps to
        // round(0.1*37.5)/37.5 = 4/37.5 = 0.106667; then aspect:
        // y2 = 0.106667 + (0.3-0.1)*(800/600)*1 = 0.373333
        s.add_client_button(&h, "cb", "x.tga", "invnext", 0.1, 0.1, 0.3, 0.1, [1, 2, 3, 4], 2, 1.0, 0);
        let b = &s.list_user[s.list_user.len() - 1];
        assert!((b.y2 - 0.373333).abs() < 1e-4, "{}", b.y2);
        assert_ne!(b.flags & TOUCH_FL_CLIENT, 0);
        assert_ne!(b.flags & TOUCH_FL_NOEDIT, 0);
        assert_eq!(b.aspect, 1.0);
        // uninitialized system: no-op
        let mut s2 = TouchSystem::new();
        s2.add_client_button(&h, "cb", "x", "y", 0.0, 0.0, 0.1, 0.1, [0; 4], 0, 0.0, 0);
        assert!(s2.list_user.is_empty());
    }

    #[test]
    fn load_defaults_aspect() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        s.load_defaults(&h);
        assert_eq!(s.list_user.len(), 19);
        let inv = s.find_button("invnext").unwrap();
        let b = &s.list_user[inv];
        // width 0.12*(800/600)=0.16 height from y1 (pre-grid second check
        // may snap), allow grid tolerance
        assert!((b.y2 - b.y1 - 0.16).abs() < 0.03, "{} {}", b.y1, b.y2);
        assert_eq!(b.ty, TouchButtonType::Command);
        let look = s.find_button("look").unwrap();
        assert_eq!(s.list_user[look].ty, TouchButtonType::Look);
    }

    #[test]
    fn add_button_replaces_and_keyword_types() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        add(&mut s, "move", "_move", 0.0, 0.0, 0.5, 1.0);
        add(&mut s, "move", "+jump", 0.0, 0.0, 0.2, 0.2);
        assert_eq!(s.list_user.len(), 1);
        assert_eq!(s.list_user[0].command, "+jump");
        // non-keyword via SetCommand does not reset type (C behaviour)
        s.set_command(ListKind::User, "move", "_joy");
        assert_eq!(s.list_user[0].ty, TouchButtonType::Joy);
        s.set_command(ListKind::User, "move", "something");
        assert_eq!(s.list_user[0].ty, TouchButtonType::Joy);
        assert_eq!(s.list_user[0].command, "something");
    }

    #[test]
    fn edit_flow_move_resize_select() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        add(&mut s, "b1", "+jump", 0.2, 0.2, 0.4, 0.4);
        s.init_editor(&h);
        assert_eq!(s.list_edit.len(), 5);
        assert_eq!(s.list_edit.iter().filter(|b| b.name == "close").count(), 3);
        s.enable_edit();
        // down on b1 (not in top-left grid cell) -> edit_move state
        assert_eq!(s.touch_event(TouchEventType::Down, 5, 0.3, 0.3, 0.0, 0.0, &mut h), 1);
        assert_eq!(s.state, TouchState::EditMove);
        // motion by edit finger shifts whole button
        s.touch_event(TouchEventType::Motion, 5, 0.3, 0.3, 0.05, -0.05, &mut h);
        let b = &s.list_user[s.edit_idx.unwrap()];
        assert!((b.x1 - 0.25).abs() < 1e-6 && (b.y1 - 0.15).abs() < 1e-6);
        // up -> checked coords, selection set, hidebutton shown with hide icon
        s.touch_event(TouchEventType::Up, 5, 0.3, 0.3, 0.0, 0.0, &mut h);
        assert_eq!(s.state, TouchState::Edit);
        assert!(s.selection_idx.is_some());
        let hb = &s.list_edit[s.hidebutton_idx.unwrap()];
        assert_eq!(hb.flags & TOUCH_FL_HIDE, 0);
        assert_eq!(hb.texturefile, "touch_default/edit_hide.tga");
        // toggle selection hides it
        s.toggle_selection();
        let si = s.selection_idx.unwrap();
        assert_ne!(s.list_user[si].flags & TOUCH_FL_HIDE, 0);
    }

    #[test]
    fn edit_top_left_toggles_edit_buttons() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        s.init_editor(&h);
        s.enable_edit();
        assert!(s.showeditbuttons);
        s.touch_event(TouchEventType::Down, 9, 0.005, 0.005, 0.0, 0.0, &mut h);
        assert!(!s.showeditbuttons);
    }

    #[test]
    fn fade_and_highlight_in_draw() {
        let mut h = TestHost::new();
        h.frame_time_v = 0.1;
        let mut s = sys_with(&mut h);
        let i = add(&mut s, "f", "x", 0.0, 0.0, 0.2, 0.2);
        s.list_user[i].fade = 1.0;
        s.fade_buttons(ListKind::User, "f", -5.0, 0.0, -1.0);
        s.draw_buttons(ListKind::User, &mut h);
        // fade 1 - 5*0.1 = 0.5 (not end yet)
        assert!((s.list_user[i].fade - 0.5).abs() < 1e-6, "{}", s.list_user[i].fade);
        s.draw_buttons(ListKind::User, &mut h);
        assert_eq!(s.list_user[i].fade, 0.0); // reached fadeend
        assert_eq!(s.list_user[i].fadespeed, 0.0);
    }

    #[test]
    fn config_text_skips_client_and_def_flags() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        add(&mut s, "jump", "+jump", 0.1, 0.1, 0.3, 0.3);
        let i = add(&mut s, "shown", "x", 0.0, 0.0, 0.1, 0.1);
        s.list_user[i].flags |= TOUCH_FL_DEF_SHOW | TOUCH_FL_HIDE;
        let j = add(&mut s, "hidden", "x", 0.0, 0.0, 0.1, 0.1);
        s.list_user[j].flags |= TOUCH_FL_DEF_HIDE;
        s.add_client_button(&h, "tmp", "x", "y", 0.0, 0.0, 0.1, 0.1, [0; 4], 0, 0.0, 0);
        let t = s.write_config_text().unwrap();
        assert!(t.contains("touch_addbutton \"jump\""));
        assert!(t.contains("touch_setclientonly 0"));
        assert!(t.contains("touch_removeall"));
        assert!(!t.contains("\"tmp\""));
        // DEF_SHOW clears HIDE in output line for "shown"
        let line = t.lines().find(|l| l.contains("\"shown\"")).unwrap().to_string();
        assert!(line.ends_with(&format!("{}", TOUCH_FL_DEF_SHOW)), "{line}");
        let line2 = t.lines().find(|l| l.contains("\"hidden\"")).unwrap().to_string();
        assert!(line2.ends_with(&format!("{}", TOUCH_FL_DEF_HIDE | TOUCH_FL_HIDE)), "{line2}");
    }

    #[test]
    fn write_config_file_dance() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        add(&mut s, "jump", "+jump", 0.1, 0.1, 0.3, 0.3);
        // configchanged=false -> no-op like C
        assert!(!s.write_config(&mut h));
        assert!(h.written.is_empty());
        s.configchanged = true;
        assert!(s.write_config(&mut h));
        assert_eq!(h.written[0].0, "touch.cfg.new");
        assert_eq!(h.deleted, vec!["touch.cfg.bak".to_string(), "touch.cfg".to_string()]);
        assert_eq!(h.renamed.len(), 2);
    }

    #[test]
    fn generate_code_round_and_color() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        // square in aspect terms: width .2, height .2/(600/800)=.2667 -> aspect 1
        add(&mut s, "sq", "+jump", 0.1, 0.1, 0.3, 0.366667);
        let i = add(&mut s, "mv", "_move", 0.0, 0.0, 0.5, 1.0);
        s.list_user[i].color = [9, 8, 7, 6];
        let t = s.generate_code_text(800.0, 600.0).unwrap();
        assert!(t.contains("unsigned char color[] = { 255, 255, 255, 255 };"), "{t}");
        assert!(t.contains("unsigned char color[] = { 9, 8, 7, 6 };"));
        assert!(t.contains("\"sq\", \"t.tga\", \"+jump\""));
        // sq round=2 (command, aspect~1), mv round=0 (non-command)
        assert!(t.lines().any(|l| l.contains("\"sq\"") && l.contains(", 2,")), "{t}");
        assert!(t.lines().any(|l| l.contains("\"mv\"") && l.contains(", 0,")), "{t}");
    }

    #[test]
    fn menu_branch_delegates_to_mouse() {
        let mut h = TestHost::new();
        h.key_dest_v = KeyDest::Menu;
        let mut s = sys_with(&mut h);
        add(&mut s, "jump", "+jump", 0.0, 0.0, 1.0, 1.0);
        let r = s.touch_event(TouchEventType::Down, 1, 0.5, 0.5, 0.0, 0.0, &mut h);
        assert_eq!(r, 0);
        assert_eq!(h.mouse_moves, vec![(400.0, 300.0)]);
        assert_eq!(h.key_events, vec![(K_MOUSE1, true)]);
        assert!(h.commands.is_empty());
    }

    #[test]
    fn console_branch_scroll_and_escape() {
        let mut h = TestHost::new();
        h.key_dest_v = KeyDest::Console;
        let mut s = sys_with(&mut h);
        s.touch_event(TouchEventType::Motion, 1, 0.5, 0.5, 0.0, 0.5, &mut h);
        assert_eq!(h.bottoms, 1); // dy>0.4
        assert_eq!(h.page_ups, 1); // accumulated >0.01
        s.touch_event(TouchEventType::Down, 1, 0.05, 0.95, 0.0, 0.0, &mut h);
        assert!(h.commands.contains(&"escape\n".to_string()));
        assert_eq!(h.text_input.len(), 2);
    }

    #[test]
    fn disabled_and_client_touch_gate() {
        let mut h = TestHost::new();
        let mut s = TouchSystem::new();
        s.init(&mut h);
        // touch_enable=false, clientonly=false -> 0
        add(&mut s, "jump", "+jump", 0.0, 0.0, 1.0, 1.0);
        assert_eq!(s.touch_event(TouchEventType::Down, 1, 0.5, 0.5, 0.0, 0.0, &mut h), 0);
        s.settings.touch_enable = true;
        h.client_touch_v = true;
        assert_eq!(s.touch_event(TouchEventType::Down, 1, 0.5, 0.5, 0.0, 0.0, &mut h), 1);
        assert!(h.commands.is_empty()); // client consumed
    }

    #[test]
    fn precision_flag_flow() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        let i = add(&mut s, "precise", "+attack", 0.0, 0.0, 0.2, 0.2);
        s.list_user[i].flags |= TOUCH_FL_PRECISION;
        add(&mut s, "look", "_look", 0.5, 0.0, 1.0, 1.0);
        s.touch_event(TouchEventType::Down, 1, 0.1, 0.1, 0.0, 0.0, &mut h);
        assert!(s.precision);
        s.touch_event(TouchEventType::Down, 2, 0.8, 0.5, 0.0, 0.0, &mut h);
        s.touch_event(TouchEventType::Motion, 2, 0.8, 0.5, 0.02, 0.0, &mut h);
        // dx halved by precise_amount 0.5: yaw -= 0.01*120 = -1.2
        assert!((s.yaw + 1.2).abs() < 1e-5, "{}", s.yaw);
        s.touch_event(TouchEventType::Up, 1, 0.1, 0.1, 0.0, 0.0, &mut h);
        assert!(!s.precision);
    }

    #[test]
    fn move_finger_conflict_recovery() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        add(&mut s, "m1", "_move", 0.0, 0.0, 0.5, 1.0);
        add(&mut s, "m2", "_move", 0.0, 0.0, 0.5, 1.0);
        s.touch_event(TouchEventType::Down, 1, 0.2, 0.5, 0.0, 0.0, &mut h);
        assert_eq!(s.move_finger, 1);
        // second finger on another move button: finger reverted, first kept
        s.touch_event(TouchEventType::Down, 2, 0.2, 0.5, 0.0, 0.0, &mut h);
        assert_eq!(s.move_finger, 1);
        assert_eq!(s.list_user[1].finger, 1); // reverted to first finger
    }

    #[test]
    fn cmd_parsers() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        s.add_button_cmd(&["touch_addbutton", "b", "t.tga", "+jump", "0.1", "0.2", "0.3", "0.4", "1", "2", "3", "4", "7", "1.5"], &h);
        let b = &s.list_user[0];
        assert_eq!(b.color, [1, 2, 3, 4]);
        assert_eq!(b.flags, 7);
        assert!((b.aspect - 1.5).abs() < 1e-6);
        // y2 recomputed: 0.2 + 0.2*(800/600)*1.5 = 0.6
        assert!((b.y2 - 0.6).abs() < 1e-6, "{}", b.y2);
        assert!(s.set_color_cmd(&["touch_setcolor", "b", "9"]).is_some());
        assert!(s.set_color_cmd(&["touch_setcolor", "b", "9", "8", "7", "6"]).is_none());
        assert_eq!(s.list_user[0].color, [9, 8, 7, 6]);
        s.stroke_cmd(&["touch_set_stroke", "3", "10", "20", "30", "40"]);
        assert_eq!(s.swidth, 3);
        assert_eq!(s.scolor, [10, 20, 30, 40]);
        s.fade_cmd(&["touch_fade", "b", "-1", "0.25"]);
        assert_eq!(s.list_user[0].fadeend, 0.25);
        // atoi/atof prefix behaviour
        assert_eq!(atoi("12abc"), 12);
        assert_eq!(atoi("-3x"), -3);
        assert_eq!(atoi("zz"), 0);
        assert!((atof("0.5zz") - 0.5).abs() < 1e-6);
        assert_eq!(atof(""), 0.0);
    }

    #[test]
    fn draw_text_no_font_and_with_font() {
        let mut h = TestHost::new();
        let mut s = sys_with(&mut h);
        // invalid font: returns GRID_X*2 = 0.04
        let r = s.draw_text(&mut h, 0.0, 0.0, 1.0, 1.0, "hi", [255, 255, 255, 255], 1.0);
        assert!((r - 0.04).abs() < 1e-6);
        h.font_v = true;
        let draws0 = h.draws;
        s.draw_text(&mut h, 0.0, 0.0, 0.0, 1.0, "AB\nC", [255, 255, 255, 255], 1.0);
        assert!(h.draws > draws0);
    }

    #[test]
    fn init_config_exec_or_defaults() {
        let mut h = TestHost::new();
        h.exists_v = false;
        let mut s = sys_with(&mut h);
        s.init_config(&mut h);
        assert_eq!(s.list_user.len(), 19);
        assert_eq!(s.list_edit.len(), 5);
        assert!(!h.textures.is_empty()); // joy texture loaded
        let mut h2 = TestHost::new();
        h2.exists_v = true;
        let mut s2 = sys_with(&mut h2);
        s2.init_config(&mut h2);
        assert!(h2.commands.iter().any(|c| c.contains("exec \"touch.cfg\"")), "{:?}", h2.commands);
        assert!(s2.list_user.is_empty());
    }

    #[test]
    fn key_event_emulation() {
        let mut h = TestHost::new();
        h.mouse_pos_v = (400, 300);
        let mut s = TouchSystem::new();
        s.init(&mut h);
        add(&mut s, "jump", "+jump", 0.25, 0.25, 0.75, 0.75);
        // Touch_KeyEvent only reaches CLIENT buttons: in clientonly mode
        // Touch_IsVisible hides non-CLIENT buttons and ButtonPress skips them.
        s.list_user[0].flags |= TOUCH_FL_CLIENT;
        // touch disabled + not clientonly -> nothing
        s.touch_key_event(K_MOUSE1, 1, &mut h);
        assert!(h.commands.is_empty());
        s.clientonly = true;
        s.touch_key_event(K_MOUSE1, 1, &mut h); // down at (0.5,0.5)
        assert_eq!(h.commands, vec!["+jump\n"]);
        s.touch_key_event(K_MOUSE1, 0, &mut h);
        assert_eq!(h.commands, vec!["+jump\n", "-jump\n"]);
    }
}
