//! Port of `xash3d/mainui/controls/PlayerModelView.{h,cpp}` (64 + 243 lines)
//! — `CMenuPlayerModelView`, the player-model preview widget of the main UI.
//!
//! Real (ported) logic, i.e. the view-state math and state machine:
//! - constructor defaults (`fov_x = 40`, `PMV_DONTCARE`, `bDrawAsPlayer`,
//!   `QM_HIGHLIGHTIFFOCUS`, player image handle 0, no entity, no drag);
//! - `VidInit`: `SetDefault` colours, stroke-width fallback to
//!   `uiStatic.outlineWidth`, base `VidInit`, viewport from the scaled
//!   rect, [`PlayerModelView::calc_fov`], zeroing + initialising the
//!   engine player-model entity (number 1, sequence 1, fullbright,
//!   controllers 127, origin `45 / tan(fov_y/2)`, yaw 180, `player` flag);
//! - `CalcFov`: `x = vp_w / tan(deg2rad(fov_x) * 0.5)`,
//!   `fov_y = rad2deg(atan(vp_h / x)) * 2`;
//! - `KeyDown`/`KeyUp`: mouse-drag arming on `K_MOUSE1` inside the rect,
//!   ±10° yaw steps with a *single-step* ±360 wrap (the C++ `if`/`else if`,
//!   not a modulo — including its swapped keypad mapping, see below),
//!   sequence++ on `K_ENTER`/`K_AUX1`/`K_MOUSE2`, launch sound, base-class
//!   fallthrough for everything else, `true` when there is no entity;
//! - `Draw` state decisions: focus-vs-stroke rectangle, image-vs-model
//!   branch (`PMV_DONTCARE` + `ui_showmodels == 0`, or `PMV_SHOWIMAGE`),
//!   alpha rendermode/`renderamt = trunc(alpha * 255)`, mouse-drag yaw
//!   (`diffX / scaleX`, single-step wrap, prev-cursor tracking; the pitch
//!   block was `#if 0` in C++ and stays unported).
//!
//! Render/engine dependencies are behind the local [`PlayerModelViewEnv`]
//! trait (draw calls are trait methods for the integrator to implement —
//! see SUMMARY.md); [`UiStaticView`] is the snapshot of the `uiStatic`
//! fields this file reads. Minimal types are marked `dedup`.
//!
//! Quirks preserved faithfully:
//! - `K_LEFTARROW`/`K_KP_RIGHTARROW` *decrease* yaw and
//!   `K_RIGHTARROW`/`K_KP_LEFTARROW` *increase* it (keypad mapping is
//!   swapped in the C++ source);
//! - handled keys return `false`, no-entity returns `true`, unhandled
//!   keys return whatever `CMenuBaseItem::KeyDown` returns (`false`);
//! - `K_MOUSE1` press inside the rect only arms the drag, then falls
//!   through to the base handler (no sound).
//!
//! Deviations (only where the C++ would crash on a null entity):
//! - `VidInit` with `GetPlayerModel() == null` leaves `ent == None`
//!   instead of `memset(NULL, ...)`; `Draw`'s model branch with no
//!   entity returns after the background/frame instead of dereferencing
//!   null. `KeyUp`/`KeyDown` already guarded null in C++ (unchanged).

/// `HIMAGE` (`engine/menu_int.h`): handle to a graphic, 0 = none.
pub type HImage = i32;
/// `HFont` (`mainui`): font handle.
pub type HFont = i32;

pub const K_ENTER: i32 = 13;
pub const K_LEFTARROW: i32 = 130;
pub const K_RIGHTARROW: i32 = 131;
pub const K_KP_LEFTARROW: i32 = 163;
pub const K_KP_RIGHTARROW: i32 = 165;
pub const K_AUX1: i32 = 207;
pub const K_MOUSE1: i32 = 241;
pub const K_MOUSE2: i32 = 243; // NB: 243 > K_MOUSE3 (242), as in keydefs.h

/// `ET_NORMAL` (`common/entity_types.h`).
pub const ET_NORMAL: i32 = 0;
/// `kRenderNormal` (`common/const.h` render-mode enum, value 0).
pub const K_RENDER_NORMAL: i32 = 0;
/// `kRenderTransTexture` (value 2).
pub const K_RENDER_TRANS_TEXTURE: i32 = 2;
/// `EF_FULLBRIGHT` (`common/const.h`): `1 << 27`.
pub const EF_FULLBRIGHT: i32 = 1 << 27;

/// `QM_CENTER` (`mainui/Primitive.h`, text-alignment enum, value 0).
pub const QM_CENTER: i32 = 0;
/// `ETF_SHADOW` (`mainui/BaseMenu.h`): `BIT(1)`.
pub const ETF_SHADOW: i32 = 2;

/// `uiSoundLaunch` (non-CS16CLIENT value, `mainui/BaseMenu.cpp`).
/// The CS16CLIENT build uses `"sound/UI/buttonclickrelease.wav"` — see
/// SUMMARY.md NEEDS.
pub const UI_SOUND_LAUNCH: &str = "media/launch_select2.wav";

/// `DEG2RAD(x)` (`mainui/Utils.h`).
pub fn deg2rad(x: f32) -> f32 {
    x * (std::f32::consts::PI / 180.0)
}
/// `RAD2DEG(x)`.
pub fn rad2deg(x: f32) -> f32 {
    x * (180.0 / std::f32::consts::PI)
}

/// The C++ three-times repeated wrap, exactly: one conditional step,
/// *not* a full modulo. `wrap(540) == 180`, `wrap(-540) == -180`.
pub fn wrap_angle_deg(mut yaw: f32) -> f32 {
    if yaw > 180.0 {
        yaw -= 360.0;
    } else if yaw < -180.0 {
        yaw += 360.0;
    }
    yaw
}

/// `UI_CursorInRect` (`mainui/BaseMenu.cpp`): inclusive bounds
/// (`cursor > x + w` is out, `cursor == x + w` is in).
pub fn cursor_in_rect(cursor_x: i32, cursor_y: i32, pos: Point, size: Size) -> bool {
    if cursor_x < pos.x || cursor_x > pos.x + size.w {
        return false;
    }
    if cursor_y < pos.y || cursor_y > pos.y + size.h {
        return false;
    }
    true
}

/// dedup wave2: `Point`/`Size` — канон `xtypes` (Primitive.h).
pub use xtypes::{Point, Size};

/// `CColor` (`mainui/Color.h`), byte-faithful: packed `rgba`, `init` flag
/// set by `Set`/`SetDefault`, channel bytes b=0,g=1,r=2,a=3.
/// Dedup: canonical mainui colour when the Color port is deduplicated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub rgba: u32,
    init: bool,
}

impl Color {
    /// `CColor()`: zero, not initialised.
    pub const fn new() -> Self {
        Color { rgba: 0, init: false }
    }
    /// `CColor(unsigned rgba)`: packed, still not initialised.
    pub const fn from_rgba(rgba: u32) -> Self {
        Color { rgba, init: false }
    }
    /// `Set(color)`: store and mark initialised.
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }
    /// `SetDefault(color)`: store only if not [`Color::is_ok`].
    pub fn set_default(&mut self, color: u32) {
        if !self.is_ok() {
            self.set(color);
        }
    }
    /// `IsOk()`.
    pub fn is_ok(&self) -> bool {
        self.init
    }
    /// Blue byte (`b`, byte 0).
    pub fn b(&self) -> u8 {
        (self.rgba & 0xff) as u8
    }
    /// Green byte (`g`, byte 1).
    pub fn g(&self) -> u8 {
        ((self.rgba >> 8) & 0xff) as u8
    }
    /// Red byte (`r`, byte 2).
    pub fn r(&self) -> u8 {
        ((self.rgba >> 16) & 0xff) as u8
    }
    /// Alpha byte (`a`, byte 3).
    pub fn a(&self) -> u8 {
        ((self.rgba >> 24) & 0xff) as u8
    }
}

impl Default for Color {
    fn default() -> Self {
        Color::new()
    }
}

/// `EFocusAnimation` (`mainui/Primitive.h`). Dedup.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusAnimation {
    NoFocusAnimation = 0,
    HighlightIfFocus = 1,
    PulseIfFocus = 2,
}

impl FocusAnimation {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(FocusAnimation::NoFocusAnimation),
            1 => Some(FocusAnimation::HighlightIfFocus),
            2 => Some(FocusAnimation::PulseIfFocus),
            _ => None,
        }
    }
}

/// The `eOverrideMode` enum of `PlayerModelView.h` (`PMV_*`).
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverrideMode {
    DontCare = 0,
    ShowModel = 1,
    ShowImage = 2,
}

impl OverrideMode {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(OverrideMode::DontCare),
            1 => Some(OverrideMode::ShowModel),
            2 => Some(OverrideMode::ShowImage),
            _ => None,
        }
    }
}

/// `ref_menu_params_t` (`ref_params_t` / `ref_viewpass_t` depending on
/// `NEW_ENGINE_INTERFACE`), only the fields this file touches.
/// Dedup: canonical ref-params type at integration.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RefDef {
    /// `[x, y, w, h]`.
    pub viewport: [i32; 4],
    pub fov_x: f32,
    pub fov_y: f32,
    pub viewangles: [f32; 3],
    pub time: f32,
    pub frametime: f32,
}

/// `entity_state_t` (`common/entity_state.h`), only the fields this file
/// touches. Dedup: canonical entity-state type at integration.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EntityState {
    pub number: i32,
    pub body: i32,
    pub sequence: i32,
    pub effects: i32,
    pub scale: f32,
    pub rendermode: i32,
    pub renderamt: i32,
    pub framerate: f32,
    pub frame: f32,
    pub animtime: f32,
    pub controller: [u8; 4],
    pub origin: [f32; 3],
    pub angles: [f32; 3],
}

/// `latchedvars_t` subset (`common/cl_entity.h`). Dedup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Latched {
    pub prevcontroller: [u8; 4],
}

/// `cl_entity_t` (`common/cl_entity.h`), only the fields this file
/// touches. Dedup: canonical client-entity type at integration.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ClEntity {
    pub index: i32,
    pub player: bool,
    pub curstate: EntityState,
    pub latched: Latched,
    pub origin: [f32; 3],
    pub angles: [f32; 3],
}

/// Snapshot of the `uiStatic_t` fields this file reads
/// (`cursorX/Y`, `scaleX/Y`, `outlineWidth`, `enableAlphaFactor`,
/// `alphaFactor`). Dedup: subset of the canonical `uiStatic_t`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UiStaticView {
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub outline_width: i32,
    pub enable_alpha_factor: bool,
    pub alpha_factor: f32,
}

/// The `CMenuBaseItem` slice this widget uses (`mainui/controls/BaseItem.h`):
/// scaled rect/char size, font, colours, stroke width, focus animation,
/// selection and the `QMF_SILENT` gate of `PlayLocalSound`.
/// Dedup: canonical `CMenuBaseItem` port at integration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BaseItemState {
    pub sc_pos: Point,
    pub sc_size: Size,
    pub sc_char_size: i32,
    pub font: HFont,
    pub color_base: Color,
    pub color_stroke: Color,
    pub color_focus: Color,
    pub stroke_width: i32,
    pub focus_animation: FocusAnimation,
    /// `IsCurrentSelected()` in the parent framework.
    pub current_selected: bool,
    /// `iFlags & QMF_SILENT`.
    pub silent: bool,
}

impl Default for BaseItemState {
    fn default() -> Self {
        BaseItemState {
            sc_pos: Point::default(),
            sc_size: Size::default(),
            sc_char_size: 0,
            font: 0,
            color_base: Color::new(),
            color_stroke: Color::new(),
            color_focus: Color::new(),
            stroke_width: 0,
            focus_animation: FocusAnimation::NoFocusAnimation,
            current_selected: false,
            silent: false,
        }
    }
}

/// Engine / framework dependencies of `CMenuPlayerModelView`, supplied by
/// the integrator. Every method mirrors one C++ call site:
/// `EngFuncs::*`, `UI_FillRect`/`UI_DrawString`/`UI_DrawRectangleExt`,
/// the `ui_showmodels` cvar, `gpGlobals` time, `CMenuBaseItem` virtuals,
/// and the `uiColor*` palette defaults of `VidInit`.
///
/// Draw/render calls the integrator must implement (all via this trait):
/// `fill_rect`, `draw_rectangle_ext`, `pic_set`, `pic_draw_trans`,
/// `draw_string` ("No preview"), `clear_scene`,
/// `cl_create_visible_entity`, `render_scene`.
pub trait PlayerModelViewEnv {
    /// `uiStatic` snapshot (subset, see [`UiStaticView`]).
    fn ui_static(&self) -> UiStaticView;
    /// `ui_showmodels->value` (engine cvar, default `"0"`).
    fn ui_showmodels_value(&self) -> f32;
    /// `gpGlobals->time`.
    fn time(&self) -> f32;
    /// `gpGlobals->frametime` (old-interface timing copy in `Draw`).
    fn frametime(&self) -> f32;
    /// `uiColorHelp` (packed rgba) for `backgroundColor.SetDefault`.
    fn default_background_color(&self) -> u32;
    /// `uiInputFgColor` for `colorStroke.SetDefault`.
    fn default_stroke_color(&self) -> u32;
    /// `uiInputTextColor` for `colorFocus.SetDefault`.
    fn default_focus_color(&self) -> u32;
    /// `EngFuncs::GetPlayerModel()` — the engine-owned entity to reinit.
    fn get_player_model(&mut self) -> Option<ClEntity>;
    /// `CMenuBaseItem::VidInit()` (calc scaled pos/size etc.).
    /// Default mirrors the base class doing nothing here (the real base
    /// fills `sc_pos`/`sc_size`/`sc_char_size` from `pos`/`size`).
    fn base_vid_init(&mut self, _base: &mut BaseItemState) {}
    /// `CMenuBaseItem::KeyDown` fallthrough. Base returns `false`
    /// (`BaseItem.cpp` line 95-98).
    fn base_key_down(&mut self, _key: i32) -> bool {
        false
    }
    /// `EngFuncs::PlayLocalSound` (already gated by `silent` on our side,
    /// mirroring `CMenuBaseItem::PlayLocalSound`).
    fn play_local_sound(&mut self, name: &str);
    /// `UI_FillRect(m_scPos, m_scSize, backgroundColor)`.
    fn fill_rect(&mut self, pos: Point, size: Size, color: Color);
    /// `UI_DrawRectangleExt(m_scPos, m_scSize, color, iStrokeWidth)`.
    fn draw_rectangle_ext(&mut self, pos: Point, size: Size, color: Color, stroke_width: i32);
    /// `EngFuncs::PIC_Set(h, r, g, b, a)`.
    fn pic_set(&mut self, image: HImage, r: i32, g: i32, b: i32, a: i32);
    /// `EngFuncs::PIC_DrawTrans(m_scPos, m_scSize)`.
    fn pic_draw_trans(&mut self, pos: Point, size: Size);
    /// `UI_DrawString(font, pos, size, text, color, char_size, align, flags)`.
    fn draw_string(
        &mut self,
        font: HFont,
        pos: Point,
        size: Size,
        text: &str,
        color: Color,
        char_size: i32,
        align: i32,
        flags: i32,
    );
    /// `EngFuncs::ClearScene()`.
    fn clear_scene(&mut self);
    /// `EngFuncs::CL_CreateVisibleEntity(ET_NORMAL, ent)`; return ignored.
    fn cl_create_visible_entity(&mut self, entity_type: i32, ent: &ClEntity) -> i32;
    /// `EngFuncs::RenderScene(&refdef)`.
    fn render_scene(&mut self, refdef: &RefDef);
}

/// `CMenuPlayerModelView` (`PlayerModelView.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerModelView {
    /// `CMenuBaseItem` subobject (see [`BaseItemState`]).
    pub base: BaseItemState,
    /// `hPlayerImage` (0 = no preview image).
    pub h_player_image: HImage,
    /// `refdef`.
    pub refdef: RefDef,
    /// `ent` — null until `VidInit` fetches the player model.
    pub ent: Option<ClEntity>,
    /// `bDrawAsPlayer`.
    pub b_draw_as_player: bool,
    /// `eOverrideMode`.
    pub override_mode: OverrideMode,
    /// `backgroundColor` (own member, distinct from base colours).
    pub background_color: Color,
    /// `outlineFocusColor` — declared in C++ but never used there.
    pub outline_focus_color: Color,
    /// `ent2` — declared in C++, never used there.
    ent2: ClEntity,
    /// `mouseYawControl`.
    mouse_yaw_control: bool,
    /// `prevCursorX`.
    prev_cursor_x: i32,
    /// `prevCursorY`.
    prev_cursor_y: i32,
}

impl Default for PlayerModelView {
    fn default() -> Self {
        PlayerModelView::new()
    }
}

impl PlayerModelView {
    /// C++ constructor: zeroed `refdef` with `fov_x = 40`, `ent = NULL`,
    /// drag off, image 0, highlight-if-focus, `PMV_DONTCARE`,
    /// `bDrawAsPlayer = true`; base-item defaults (colour defaults are
    /// only applied in `VidInit`).
    pub fn new() -> Self {
        let mut base = BaseItemState::default();
        base.focus_animation = FocusAnimation::HighlightIfFocus;
        PlayerModelView {
            base,
            h_player_image: 0,
            refdef: RefDef {
                fov_x: 40.0,
                ..RefDef::default()
            },
            ent: None,
            b_draw_as_player: true,
            override_mode: OverrideMode::DontCare,
            background_color: Color::new(),
            outline_focus_color: Color::new(),
            ent2: ClEntity::default(),
            mouse_yaw_control: false,
            prev_cursor_x: 0,
            prev_cursor_y: 0,
        }
    }

    /// `mouseYawControl` (private in C++).
    pub fn mouse_yaw_control(&self) -> bool {
        self.mouse_yaw_control
    }
    /// `prevCursorX` (private in C++).
    pub fn prev_cursor_x(&self) -> i32 {
        self.prev_cursor_x
    }
    /// `prevCursorY` (private in C++).
    pub fn prev_cursor_y(&self) -> i32 {
        self.prev_cursor_y
    }
    /// `ent2` (private in C++, unused there).
    pub fn ent2(&self) -> &ClEntity {
        &self.ent2
    }

    /// `CalcFov()` — derive `fov_y` from `fov_x` and the viewport aspect.
    /// Assumes `refdef` is valid (C++ comment); zero viewport yields
    /// `atan(0 / 0)` = NaN exactly as in C++.
    pub fn calc_fov(&mut self) {
        let x =
            self.refdef.viewport[2] as f32 / (deg2rad(self.refdef.fov_x) * 0.5).tan();
        let half_fov_y = (self.refdef.viewport[3] as f32 / x).atan();
        self.refdef.fov_y = rad2deg(half_fov_y) * 2.0;
    }

    /// `VidInit()`. Order mirrors the C++: colour defaults → stroke
    /// fallback → base `VidInit` → viewport + `CalcFov` → fetch, zero
    /// (`memset`) and initialise the player-model entity.
    pub fn vid_init(&mut self, env: &mut dyn PlayerModelViewEnv) {
        self.background_color
            .set_default(env.default_background_color());
        self.base.color_stroke.set_default(env.default_stroke_color());
        self.base.color_focus.set_default(env.default_focus_color());

        if self.base.stroke_width == 0 {
            self.base.stroke_width = env.ui_static().outline_width;
        }

        env.base_vid_init(&mut self.base);

        self.refdef.viewport = [
            self.base.sc_pos.x,
            self.base.sc_pos.y,
            self.base.sc_size.w,
            self.base.sc_size.h,
        ];
        self.calc_fov();

        // EngFuncs::GetPlayerModel() + memset(ent, 0, sizeof(cl_entity_t)).
        // Deviation: a null model leaves `ent == None` (C++ would crash).
        match env.get_player_model() {
            Some(_) => {
                let mut ent = ClEntity::default();
                ent.index = 0;
                ent.curstate.body = 0;
                ent.curstate.number = 1; // IMPORTANT: always playerindex 1
                ent.curstate.animtime = env.time();
                ent.curstate.sequence = 1;
                ent.curstate.scale = 1.0;
                ent.curstate.frame = 0.0;
                ent.curstate.framerate = 1.0;
                ent.curstate.effects |= EF_FULLBRIGHT;
                ent.curstate.controller = [127; 4];
                ent.latched.prevcontroller = [127; 4];
                let origin_x = 45.0 / deg2rad(self.refdef.fov_y / 2.0).tan();
                ent.origin[0] = origin_x;
                ent.curstate.origin[0] = origin_x;
                ent.origin[2] = 2.0;
                ent.curstate.origin[2] = 2.0;
                ent.angles[1] = 180.0;
                ent.curstate.angles[1] = 180.0;
                ent.player = self.b_draw_as_player;
                self.ent = Some(ent);
            }
            None => {
                self.ent = None;
            }
        }
    }

    /// `KeyUp(int)`: `true` if no entity; `K_MOUSE1` releases the drag;
    /// any other key with an entity returns `false`.
    pub fn key_up(&mut self, key: i32) -> bool {
        if self.ent.is_none() {
            return true;
        }
        if key == K_MOUSE1 && self.mouse_yaw_control {
            self.mouse_yaw_control = false;
        }
        false
    }

    /// `KeyDown(int)`: `true` if no entity. Arms the mouse drag on
    /// `K_MOUSE1` inside the rect (not already dragging), then:
    /// left/downloads yaw −10°, right/up yaw +10° (single-step wrap,
    /// keypad swapped as in C++), enter/aux1/mouse2 sequence++ — all
    /// followed by the launch sound (unless silent) and `false`.
    /// Everything else (including the arming mouse press) falls through
    /// to `CMenuBaseItem::KeyDown`.
    pub fn key_down(&mut self, key: i32, env: &mut dyn PlayerModelViewEnv) -> bool {
        if self.ent.is_none() {
            return true;
        }

        if key == K_MOUSE1 && !self.mouse_yaw_control {
            let ui = env.ui_static();
            if cursor_in_rect(ui.cursor_x, ui.cursor_y, self.base.sc_pos, self.base.sc_size) {
                self.mouse_yaw_control = true;
                self.prev_cursor_x = ui.cursor_x;
                self.prev_cursor_y = ui.cursor_y;
            }
        }

        match key {
            K_LEFTARROW | K_KP_RIGHTARROW => {
                let ent = self.ent.as_mut().expect("checked above");
                let yaw = wrap_angle_deg(ent.angles[1] - 10.0);
                ent.angles[1] = yaw;
                ent.curstate.angles[1] = yaw;
            }
            K_RIGHTARROW | K_KP_LEFTARROW => {
                let ent = self.ent.as_mut().expect("checked above");
                let yaw = wrap_angle_deg(ent.angles[1] + 10.0);
                ent.angles[1] = yaw;
                ent.curstate.angles[1] = yaw;
            }
            K_ENTER | K_AUX1 | K_MOUSE2 => {
                let ent = self.ent.as_mut().expect("checked above");
                ent.curstate.sequence += 1;
            }
            _ => return env.base_key_down(key),
        }

        // CMenuBaseItem::PlayLocalSound: QMF_SILENT gate, then engine.
        if !self.base.silent {
            env.play_local_sound(UI_SOUND_LAUNCH);
        }
        false
    }

    /// `Draw()`: background fill + focus/stroke frame, then either the
    /// preview image (or "No preview") or the 3D model scene. In the
    /// model branch: clear scene, copy renderer timings (old engine
    /// interface), apply alpha rendermode, apply mouse-drag yaw, create
    /// the visible entity and render. The `#if 0` pitch block is not
    /// ported.
    pub fn draw(&mut self, env: &mut dyn PlayerModelViewEnv) {
        let pos = self.base.sc_pos;
        let size = self.base.sc_size;

        env.fill_rect(pos, size, self.background_color);

        let frame_color =
            if self.base.focus_animation == FocusAnimation::HighlightIfFocus
                && self.base.current_selected
            {
                self.base.color_focus
            } else {
                self.base.color_stroke
            };
        env.draw_rectangle_ext(pos, size, frame_color, self.base.stroke_width);

        // (PMV_DONTCARE && !ui_showmodels->value) || PMV_SHOWIMAGE
        let show_image_branch = (self.override_mode == OverrideMode::DontCare
            && env.ui_showmodels_value() == 0.0)
            || self.override_mode == OverrideMode::ShowImage;

        if show_image_branch {
            if self.h_player_image != 0 {
                env.pic_set(self.h_player_image, 255, 255, 255, 255);
                env.pic_draw_trans(pos, size);
            } else {
                env.draw_string(
                    self.base.font,
                    pos,
                    size,
                    "No preview",
                    self.base.color_base,
                    self.base.sc_char_size,
                    QM_CENTER,
                    ETF_SHADOW,
                );
            }
            return;
        }

        // Model branch. Deviation: no entity -> stop here (C++ would
        // dereference null in the alpha/drag/entity steps below).
        if self.ent.is_none() {
            return;
        }

        env.clear_scene();

        // #ifndef NEW_ENGINE_INTERFACE timing copy.
        self.refdef.time = env.time();
        self.refdef.frametime = env.frametime();

        let ui = env.ui_static();
        {
            let ent = self.ent.as_mut().expect("checked above");
            if ui.enable_alpha_factor {
                ent.curstate.rendermode = K_RENDER_TRANS_TEXTURE;
                // C++ float->int assignment truncates toward zero.
                ent.curstate.renderamt = (ui.alpha_factor * 255.0) as i32;
            } else {
                ent.curstate.rendermode = K_RENDER_NORMAL;
                ent.curstate.renderamt = 255;
            }

            if self.mouse_yaw_control {
                let diff_x = ui.cursor_x - self.prev_cursor_x;
                if diff_x != 0 {
                    let yaw = wrap_angle_deg(ent.angles[1] + diff_x as f32 / ui.scale_x);
                    ent.angles[1] = yaw;
                    ent.curstate.angles[1] = yaw;
                }
                self.prev_cursor_x = ui.cursor_x;
                // Pitch block disabled in C++ (#if 0): not ported.
                self.prev_cursor_y = ui.cursor_y;
            }
        }

        let ent = self.ent.as_ref().expect("checked above");
        env.cl_create_visible_entity(ET_NORMAL, ent);
        // Copy refdef out so the &RefDef borrow cannot alias env calls
        // above (sequential in C++ too); still the same values.
        let refdef = self.refdef;
        env.render_scene(&refdef);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    enum Call {
        FillRect(Point, Size, Color),
        Rect(Point, Size, Color, i32),
        PicSet(HImage, i32, i32, i32, i32),
        PicDrawTrans(Point, Size),
        DrawString(HFont, Point, Size, String, Color, i32, i32, i32),
        ClearScene,
        CreateVisible(i32, ClEntity),
        RenderScene(RefDef),
        Sound(String),
        BaseVidInit,
        BaseKeyDown(i32),
    }

    struct FakeEnv {
        ui: UiStaticView,
        showmodels: f32,
        time: f32,
        frametime: f32,
        bg: u32,
        stroke_c: u32,
        focus_c: u32,
        has_model: bool,
        base_key_result: bool,
        base_pos: Point,
        base_size: Size,
        calls: Vec<Call>,
    }

    impl FakeEnv {
        fn new() -> Self {
            FakeEnv {
                ui: UiStaticView {
                    cursor_x: 0,
                    cursor_y: 0,
                    scale_x: 2.0,
                    scale_y: 2.0,
                    outline_width: 3,
                    enable_alpha_factor: false,
                    alpha_factor: 0.0,
                },
                showmodels: 0.0,
                time: 12.5,
                frametime: 0.016,
                bg: 0xAABBCCDD,
                stroke_c: 0x11223344,
                focus_c: 0x55667788,
                has_model: true,
                base_key_result: false,
                base_pos: Point { x: 10, y: 20 },
                base_size: Size { w: 400, h: 300 },
                calls: Vec::new(),
            }
        }
        fn count(&self, pred: &dyn Fn(&Call) -> bool) -> usize {
            self.calls.iter().filter(|c| pred(c)).count()
        }
        fn sounds(&self) -> usize {
            self.count(&|c| matches!(c, Call::Sound(_)))
        }
    }

    impl PlayerModelViewEnv for FakeEnv {
        fn ui_static(&self) -> UiStaticView {
            self.ui
        }
        fn ui_showmodels_value(&self) -> f32 {
            self.showmodels
        }
        fn time(&self) -> f32 {
            self.time
        }
        fn frametime(&self) -> f32 {
            self.frametime
        }
        fn default_background_color(&self) -> u32 {
            self.bg
        }
        fn default_stroke_color(&self) -> u32 {
            self.stroke_c
        }
        fn default_focus_color(&self) -> u32 {
            self.focus_c
        }
        fn get_player_model(&mut self) -> Option<ClEntity> {
            if self.has_model {
                // Garbage content: VidInit must memset it away.
                Some(ClEntity {
                    index: 99,
                    player: false,
                    curstate: EntityState {
                        sequence: 77,
                        effects: 5,
                        ..EntityState::default()
                    },
                    origin: [9.0, 9.0, 9.0],
                    angles: [1.0, 2.0, 3.0],
                    ..ClEntity::default()
                })
            } else {
                None
            }
        }
        fn base_vid_init(&mut self, base: &mut BaseItemState) {
            self.calls.push(Call::BaseVidInit);
            base.sc_pos = self.base_pos;
            base.sc_size = self.base_size;
            base.sc_char_size = 16;
            base.font = 7;
            let mut c = Color::new();
            c.set(0x01020304);
            base.color_base = c;
        }
        fn base_key_down(&mut self, key: i32) -> bool {
            self.calls.push(Call::BaseKeyDown(key));
            self.base_key_result
        }
        fn play_local_sound(&mut self, name: &str) {
            self.calls.push(Call::Sound(name.to_string()));
        }
        fn fill_rect(&mut self, pos: Point, size: Size, color: Color) {
            self.calls.push(Call::FillRect(pos, size, color));
        }
        fn draw_rectangle_ext(
            &mut self,
            pos: Point,
            size: Size,
            color: Color,
            stroke_width: i32,
        ) {
            self.calls.push(Call::Rect(pos, size, color, stroke_width));
        }
        fn pic_set(&mut self, image: HImage, r: i32, g: i32, b: i32, a: i32) {
            self.calls.push(Call::PicSet(image, r, g, b, a));
        }
        fn pic_draw_trans(&mut self, pos: Point, size: Size) {
            self.calls.push(Call::PicDrawTrans(pos, size));
        }
        fn draw_string(
            &mut self,
            font: HFont,
            pos: Point,
            size: Size,
            text: &str,
            color: Color,
            char_size: i32,
            align: i32,
            flags: i32,
        ) {
            self.calls.push(Call::DrawString(
                font,
                pos,
                size,
                text.to_string(),
                color,
                char_size,
                align,
                flags,
            ));
        }
        fn clear_scene(&mut self) {
            self.calls.push(Call::ClearScene);
        }
        fn cl_create_visible_entity(&mut self, ty: i32, ent: &ClEntity) -> i32 {
            self.calls.push(Call::CreateVisible(ty, *ent));
            0
        }
        fn render_scene(&mut self, refdef: &RefDef) {
            self.calls.push(Call::RenderScene(*refdef));
        }
    }

    fn inited() -> (PlayerModelView, FakeEnv) {
        let mut view = PlayerModelView::new();
        let mut env = FakeEnv::new();
        view.vid_init(&mut env);
        (view, env)
    }

    #[test]
    fn constants_match_cpp() {
        assert_eq!((K_ENTER, K_LEFTARROW, K_RIGHTARROW), (13, 130, 131));
        assert_eq!((K_KP_LEFTARROW, K_KP_RIGHTARROW), (163, 165));
        assert_eq!((K_AUX1, K_MOUSE1, K_MOUSE2), (207, 241, 243));
        assert_eq!(EF_FULLBRIGHT, 1 << 27);
        assert_eq!((ET_NORMAL, K_RENDER_NORMAL, K_RENDER_TRANS_TEXTURE), (0, 0, 2));
        assert_eq!((QM_CENTER, ETF_SHADOW), (0, 2));
        assert_eq!(OverrideMode::DontCare as i32, 0);
        assert_eq!(OverrideMode::ShowModel as i32, 1);
        assert_eq!(OverrideMode::ShowImage as i32, 2);
        assert_eq!(OverrideMode::from_i32(2), Some(OverrideMode::ShowImage));
        assert_eq!(OverrideMode::from_i32(3), None);
        assert_eq!(FocusAnimation::HighlightIfFocus as i32, 1);
    }

    #[test]
    fn new_defaults() {
        let v = PlayerModelView::new();
        assert_eq!(v.refdef.fov_x, 40.0);
        assert_eq!(v.refdef.fov_y, 0.0);
        assert_eq!(v.refdef.viewport, [0; 4]);
        assert!(v.ent.is_none());
        assert!(!v.mouse_yaw_control());
        assert_eq!((v.prev_cursor_x(), v.prev_cursor_y()), (0, 0));
        assert_eq!(v.h_player_image, 0);
        assert_eq!(v.override_mode, OverrideMode::DontCare);
        assert!(v.b_draw_as_player);
        assert_eq!(
            v.base.focus_animation,
            FocusAnimation::HighlightIfFocus
        );
        assert!(!v.background_color.is_ok());
        assert_eq!(v.ent2(), &ClEntity::default());
    }

    #[test]
    fn color_set_default_semantics() {
        let mut c = Color::from_rgba(0x11111111);
        assert!(!c.is_ok());
        c.set_default(0x22222222);
        assert_eq!(c.rgba, 0x22222222);
        assert!(c.is_ok());
        c.set_default(0x33333333); // already ok: kept
        assert_eq!(c.rgba, 0x22222222);
        c.set(0xFFDDCCBB);
        assert_eq!((c.r(), c.g(), c.b(), c.a()), (0xDD, 0xCC, 0xBB, 0xFF));
    }

    #[test]
    fn calc_fov_square_viewport_keeps_fov() {
        let mut v = PlayerModelView::new();
        v.refdef.viewport = [0, 0, 100, 100];
        v.calc_fov();
        assert!((v.refdef.fov_y - 40.0).abs() < 1e-4, "got {}", v.refdef.fov_y);
    }

    #[test]
    fn calc_fov_400x300_fovx40() {
        let mut v = PlayerModelView::new();
        v.refdef.viewport = [0, 0, 400, 300];
        v.calc_fov();
        // x = 400/tan(20deg); fov_y = 2*atan(300/x) ~= 30.56deg
        assert!((v.refdef.fov_y - 30.56).abs() < 0.05, "got {}", v.refdef.fov_y);
    }

    #[test]
    fn wrap_is_single_step_not_modulo() {
        assert_eq!(wrap_angle_deg(190.0), -170.0);
        assert_eq!(wrap_angle_deg(-190.0), 170.0);
        assert_eq!(wrap_angle_deg(180.0), 180.0);
        assert_eq!(wrap_angle_deg(-180.0), -180.0);
        assert_eq!(wrap_angle_deg(540.0), 180.0);
        assert_eq!(wrap_angle_deg(-540.0), -180.0);
        assert_eq!(wrap_angle_deg(45.0), 45.0);
    }

    #[test]
    fn cursor_in_rect_inclusive_edges() {
        let p = Point { x: 10, y: 20 };
        let s = Size { w: 100, h: 50 };
        assert!(cursor_in_rect(10, 20, p, s));
        assert!(cursor_in_rect(110, 70, p, s), "x+w / y+h inclusive");
        assert!(!cursor_in_rect(111, 70, p, s));
        assert!(!cursor_in_rect(110, 71, p, s));
        assert!(!cursor_in_rect(9, 20, p, s));
    }

    #[test]
    fn vid_init_full() {
        let (v, env) = inited();
        // colour defaults applied, stroke fallback, base called once
        assert_eq!(v.background_color.rgba, 0xAABBCCDD);
        assert!(v.background_color.is_ok());
        assert_eq!(v.base.color_stroke.rgba, 0x11223344);
        assert_eq!(v.base.color_focus.rgba, 0x55667788);
        assert_eq!(v.base.stroke_width, 3);
        assert_eq!(env.count(&|c| matches!(c, Call::BaseVidInit)), 1);
        // viewport from scaled rect, fov derived
        assert_eq!(v.refdef.viewport, [10, 20, 400, 300]);
        assert!((v.refdef.fov_y - 30.56).abs() < 0.05);
        // entity memset + init (garbage 99/77 gone)
        let e = v.ent.expect("model");
        assert_eq!(e.index, 0);
        assert_eq!(e.curstate.body, 0);
        assert_eq!(e.curstate.number, 1);
        assert_eq!(e.curstate.animtime, 12.5);
        assert_eq!(e.curstate.sequence, 1);
        assert_eq!(e.curstate.scale, 1.0);
        assert_eq!(e.curstate.frame, 0.0);
        assert_eq!(e.curstate.framerate, 1.0);
        assert_eq!(e.curstate.effects, EF_FULLBRIGHT);
        assert_eq!(e.curstate.controller, [127; 4]);
        assert_eq!(e.latched.prevcontroller, [127; 4]);
        let expect_x = 45.0 / deg2rad(v.refdef.fov_y / 2.0).tan();
        assert!((e.origin[0] - expect_x).abs() < 1e-4);
        assert_eq!(e.origin[0], e.curstate.origin[0]);
        assert_eq!((e.origin[1], e.origin[2]), (0.0, 2.0));
        assert_eq!(e.curstate.origin[2], 2.0);
        assert_eq!(e.angles, [0.0, 180.0, 0.0]);
        assert_eq!(e.curstate.angles, [0.0, 180.0, 0.0]);
        assert!(e.player);
    }

    #[test]
    fn vid_init_presets_and_no_model() {
        // preset colours/stroke survive SetDefault / fallback
        let mut v = PlayerModelView::new();
        v.background_color.set(0xDEADBEEF);
        v.base.stroke_width = 9;
        let mut env = FakeEnv::new();
        v.vid_init(&mut env);
        assert_eq!(v.background_color.rgba, 0xDEADBEEF);
        assert_eq!(v.base.stroke_width, 9);

        // null player model -> ent stays None (documented deviation)
        let mut v2 = PlayerModelView::new();
        let mut env2 = FakeEnv::new();
        env2.has_model = false;
        v2.vid_init(&mut env2);
        assert!(v2.ent.is_none());
        assert_eq!(v2.refdef.viewport, [10, 20, 400, 300]);
    }

    #[test]
    fn vid_init_bdraw_as_player_false() {
        let mut v = PlayerModelView::new();
        v.b_draw_as_player = false;
        let mut env = FakeEnv::new();
        v.vid_init(&mut env);
        assert!(!v.ent.expect("model").player);
    }

    #[test]
    fn keys_without_entity_return_true() {
        let mut v = PlayerModelView::new();
        let mut env = FakeEnv::new();
        assert!(v.key_up(K_MOUSE1));
        assert!(v.key_down(K_RIGHTARROW, &mut env));
        assert!(v.key_down(K_ENTER, &mut env));
        assert_eq!(env.sounds(), 0);
        assert!(env.calls.is_empty(), "no base/sound calls without ent");
    }

    #[test]
    fn keydown_arrows_and_keypad_quirk() {
        let (mut v, mut env) = inited();
        // start yaw 180
        assert!(!v.key_down(K_RIGHTARROW, &mut env));
        assert_eq!(v.ent.as_ref().unwrap().angles[1], -170.0); // 190 -> -170
        assert_eq!(v.ent.as_ref().unwrap().curstate.angles[1], -170.0);
        assert!(!v.key_down(K_LEFTARROW, &mut env));
        assert_eq!(v.ent.as_ref().unwrap().angles[1], -180.0);
        assert!(!v.key_down(K_LEFTARROW, &mut env));
        assert_eq!(v.ent.as_ref().unwrap().angles[1], 170.0); // -190 -> 170
        // swapped keypad: KP_RIGHT decreases, KP_LEFT increases
        assert!(!v.key_down(K_KP_RIGHTARROW, &mut env));
        assert_eq!(v.ent.as_ref().unwrap().angles[1], 160.0);
        assert!(!v.key_down(K_KP_LEFTARROW, &mut env));
        assert_eq!(v.ent.as_ref().unwrap().angles[1], 170.0);
        assert_eq!(env.sounds(), 5);
        assert!(env
            .calls
            .iter()
            .all(|c| !matches!(c, Call::Sound(s) if s != UI_SOUND_LAUNCH)));
    }

    #[test]
    fn keydown_sequence_keys_and_fallthrough() {
        let (mut v, mut env) = inited();
        for key in [K_ENTER, K_AUX1, K_MOUSE2] {
            assert!(!v.key_down(key, &mut env), "key {key}");
        }
        assert_eq!(v.ent.as_ref().unwrap().curstate.sequence, 1 + 3);
        assert_eq!(env.sounds(), 3);

        // unknown key -> base result, no sound
        env.base_key_result = true;
        assert!(v.key_down(65, &mut env));
        assert_eq!(env.sounds(), 3);
        assert_eq!(env.count(&|c| matches!(c, Call::BaseKeyDown(65))), 1);
        env.base_key_result = false;
        assert!(!v.key_down(66, &mut env));
    }

    #[test]
    fn keydown_silent_suppresses_sound() {
        let (mut v, mut env) = inited();
        v.base.silent = true;
        assert!(!v.key_down(K_ENTER, &mut env));
        assert_eq!(v.ent.as_ref().unwrap().curstate.sequence, 2);
        assert_eq!(env.sounds(), 0);
    }

    #[test]
    fn keydown_mouse1_arms_drag_then_falls_through() {
        let (mut v, mut env) = inited();
        // rect is [10,20]+[400,300]; cursor inside
        env.ui.cursor_x = 15;
        env.ui.cursor_y = 25;
        env.base_key_result = true;
        assert!(v.key_down(K_MOUSE1, &mut env), "base result returned");
        assert!(v.mouse_yaw_control());
        assert_eq!((v.prev_cursor_x(), v.prev_cursor_y()), (15, 25));
        assert_eq!(env.sounds(), 0, "arming press plays no sound");
        // second press while dragging: does not re-arm/reset prev
        env.ui.cursor_x = 99;
        assert!(v.key_down(K_MOUSE1, &mut env));
        assert_eq!(v.prev_cursor_x(), 15);
    }

    #[test]
    fn keydown_mouse1_outside_rect_no_drag() {
        let (mut v, mut env) = inited();
        env.ui.cursor_x = 9; // x=10 is first inside column
        env.ui.cursor_y = 25;
        assert!(!v.key_down(K_MOUSE1, &mut env));
        assert!(!v.mouse_yaw_control());
    }

    #[test]
    fn keyup_only_releases_drag() {
        let (mut v, mut env) = inited();
        env.ui.cursor_x = 15;
        env.ui.cursor_y = 25;
        let _ = v.key_down(K_MOUSE1, &mut env);
        assert!(v.mouse_yaw_control());
        assert!(!v.key_up(K_ENTER)); // other key: false, drag kept
        assert!(v.mouse_yaw_control());
        assert!(!v.key_up(K_MOUSE1));
        assert!(!v.mouse_yaw_control());
        assert!(!v.key_up(K_MOUSE1)); // already off: still false w/ ent
    }

    #[test]
    fn draw_image_branch_no_preview() {
        let (mut v, mut env) = inited();
        env.calls.clear();
        v.draw(&mut env); // DontCare + showmodels 0, image 0
        assert_eq!(env.calls.len(), 3, "fill, rect, string: {:?}", env.calls);
        assert!(matches!(env.calls[0], Call::FillRect(..)));
        assert!(matches!(env.calls[1], Call::Rect(..)));
        match &env.calls[2] {
            Call::DrawString(font, pos, size, text, color, ch, align, flags) => {
                assert_eq!(*font, 7);
                assert_eq!(*pos, Point { x: 10, y: 20 });
                assert_eq!(*size, Size { w: 400, h: 300 });
                assert_eq!(text, "No preview");
                assert_eq!(color.rgba, 0x01020304);
                assert_eq!(*ch, 16);
                assert_eq!((*align, *flags), (QM_CENTER, ETF_SHADOW));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn draw_image_branch_with_image_and_showimage_override() {
        let (mut v, mut env) = inited();
        v.h_player_image = 42;
        v.draw(&mut env);
        assert_eq!(env.count(&|c| matches!(c, Call::PicSet(42, 255, 255, 255, 255))), 1);
        assert_eq!(env.count(&|c| matches!(c, Call::PicDrawTrans(..))), 1);
        assert_eq!(env.count(&|c| matches!(c, Call::ClearScene)), 0);
        assert_eq!(env.count(&|c| matches!(c, Call::RenderScene(..))), 0);

        // PMV_SHOWIMAGE wins even when ui_showmodels is on
        let (mut v2, mut env2) = inited();
        env2.showmodels = 1.0;
        v2.override_mode = OverrideMode::ShowImage;
        v2.h_player_image = 5;
        v2.draw(&mut env2);
        assert_eq!(env2.count(&|c| matches!(c, Call::PicDrawTrans(..))), 1);
        assert_eq!(env2.count(&|c| matches!(c, Call::ClearScene)), 0);
    }

    #[test]
    fn draw_frame_color_focus_vs_stroke() {
        let (mut v, mut env) = inited();
        v.base.current_selected = false;
        v.draw(&mut env);
        let rect_color = |env: &FakeEnv| {
            env.calls.iter().find_map(|c| match c {
                Call::Rect(_, _, col, w) => Some((col.rgba, *w)),
                _ => None,
            })
        };
        assert_eq!(rect_color(&env), Some((0x11223344, 3)), "stroke colour");

        let (mut v2, mut env2) = inited();
        v2.base.current_selected = true;
        v2.draw(&mut env2);
        assert_eq!(rect_color(&env2), Some((0x55667788, 3)), "focus colour");

        // non-highlight animation never uses focus colour
        let (mut v3, mut env3) = inited();
        v3.base.current_selected = true;
        v3.base.focus_animation = FocusAnimation::PulseIfFocus;
        v3.draw(&mut env3);
        assert_eq!(rect_color(&env3), Some((0x11223344, 3)));
    }

    #[test]
    fn draw_model_branch_normal_and_timings() {
        let (mut v, mut env) = inited();
        env.showmodels = 1.0; // DontCare + cvar on -> model branch
        env.calls.clear();
        v.draw(&mut env);
        let e = v.ent.as_ref().unwrap();
        assert_eq!(e.curstate.rendermode, K_RENDER_NORMAL);
        assert_eq!(e.curstate.renderamt, 255);
        assert_eq!(env.count(&|c| matches!(c, Call::ClearScene)), 1);
        match env.calls.iter().find(|c| matches!(c, Call::CreateVisible(..))) {
            Some(Call::CreateVisible(ty, ent)) => {
                assert_eq!(*ty, ET_NORMAL);
                assert_eq!(ent.curstate.number, 1);
                assert_eq!(ent.curstate.rendermode, K_RENDER_NORMAL);
            }
            other => panic!("missing create-visible: {other:?}"),
        }
        match env.calls.iter().find(|c| matches!(c, Call::RenderScene(..))) {
            Some(Call::RenderScene(rd)) => {
                assert_eq!(rd.viewport, [10, 20, 400, 300]);
                assert_eq!(rd.time, 12.5);
                assert_eq!(rd.frametime, 0.016);
                assert_eq!(rd.fov_x, 40.0);
            }
            other => panic!("missing render-scene: {other:?}"),
        }
        assert_eq!(v.refdef.time, 12.5);
    }

    #[test]
    fn draw_model_branch_alpha_truncates() {
        let (mut v, mut env) = inited();
        env.showmodels = 1.0;
        env.ui.enable_alpha_factor = true;
        env.ui.alpha_factor = 0.5;
        v.draw(&mut env);
        let e = v.ent.as_ref().unwrap();
        assert_eq!(e.curstate.rendermode, K_RENDER_TRANS_TEXTURE);
        assert_eq!(e.curstate.renderamt, 127, "trunc(0.5 * 255)");
    }

    #[test]
    fn draw_showmodel_override_forces_model() {
        let (mut v, mut env) = inited();
        env.showmodels = 0.0;
        v.override_mode = OverrideMode::ShowModel;
        v.draw(&mut env);
        assert_eq!(env.count(&|c| matches!(c, Call::ClearScene)), 1);
        assert_eq!(env.count(&|c| matches!(c, Call::RenderScene(..))), 1);
        assert_eq!(env.count(&|c| matches!(c, Call::PicDrawTrans(..))), 0);
    }

    #[test]
    fn draw_mouse_drag_yaw_and_prev_tracking() {
        let (mut v, mut env) = inited();
        env.showmodels = 1.0;
        env.ui.cursor_x = 15;
        env.ui.cursor_y = 25;
        assert!(!v.key_down(K_MOUSE1, &mut env));
        // drag right by 20px at scaleX=2 -> +10deg: 180 -> 190 -> -170
        env.ui.cursor_x = 35;
        env.ui.cursor_y = 40;
        v.draw(&mut env);
        let e = v.ent.as_ref().unwrap();
        assert_eq!(e.angles[1], -170.0);
        assert_eq!(e.curstate.angles[1], -170.0);
        assert_eq!((v.prev_cursor_x(), v.prev_cursor_y()), (35, 40));

        // no movement: yaw unchanged, prevY still updated
        env.ui.cursor_y = 41;
        v.draw(&mut env);
        assert_eq!(v.ent.as_ref().unwrap().angles[1], -170.0);
        assert_eq!(v.prev_cursor_y(), 41);

        // drag left 20px -> -10deg back to 180
        env.ui.cursor_x = 15;
        v.draw(&mut env);
        assert_eq!(v.ent.as_ref().unwrap().angles[1], -180.0);
        // note: -180 is not wrapped (strict < -180 check)
        assert!(v.mouse_yaw_control(), "drag persists until KeyUp");
    }

    #[test]
    fn draw_model_branch_without_entity_is_noop_after_frame() {
        let mut v = PlayerModelView::new();
        let mut env = FakeEnv::new();
        env.showmodels = 1.0;
        v.draw(&mut env);
        assert_eq!(env.count(&|c| matches!(c, Call::FillRect(..))), 1);
        assert_eq!(env.count(&|c| matches!(c, Call::ClearScene)), 0);
        assert_eq!(env.count(&|c| matches!(c, Call::RenderScene(..))), 0);
    }
}
