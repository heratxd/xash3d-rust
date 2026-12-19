//! Port of `xash3d/vgui_support/vgui_surf.cpp` (339 lines) — `CEngineSurface`.
//!
//! The C++ class is the VGUI `SurfaceBase` implementation backed by the
//! engine (`g_api`, type `vguiapi_t` in `engine/vgui_api.h`), the VGUI
//! `Panel`/`Font`/`Cursor` objects and the global font cache / scissor
//! globals (`vgui_main.h`, `vgui_clip.cpp`).
//!
//! Faithful (REAL) parts: all vertex generation math — `InitVertex`
//! translation, the rect/quad coordinates handed to `DrawQuad`, texture
//! coordinate interpolation on clipping (`ClipRect`/`InterpTCoord` from
//! `vgui_clip.cpp`, pulled in here because every draw below depends on it),
//! the paint-stack translate/scissor arithmetic, the `^N` colour escape in
//! `drawPrintText`, and its exact width accumulation (including the places
//! where a `continue` skips the trailing `iWide + abcC` advance).
//!
//! Engine / VGUI-library dependencies are replaced by small local traits
//! (`VguiApi`, `PanelLike`, `FontLike`, `CursorLike`, `FontCacheLike`) and
//! minimal types (`VPoint`, `VguiDefaultCursor`, `ScissorRect`), each marked
//! `dedup:` for the integrator to merge with the owning modules.
//!
//! Deviations forced by safety (no C UB):
//! * `Assert(...)` was an empty macro in C, so asserts are dropped, not
//!   turned into panics. Empty-stack / mismatched-panel `popMakeCurrent`
//!   is a no-op / still pops, instead of reading `stack[-1]`.
//! * The `static bool hasColor` / `static int numColor` locals of
//!   `drawPrintText` become per-instance fields (init `false`/`7`, as in C)
//!   so the state is testable; behaviour for a single surface is identical.
//! * `drawPrintText` clamps `textLen` to the slice length (C would read
//!   past the buffer); it also returns the accumulated width (C: `void`).
//! * `char ch = ProcessUtfChar(...)` truncation is modelled by passing the
//!   returned `i32` through to the font/cache traits unchanged.

/// `vpoint_t` from `vgui_api.h`: screen point + texture coordinate.
///
/// dedup: merge with the `vgui_api.h` port (batch owning `vpoint_t`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VPoint {
    /// `vec2_t point` — x/y in pixels (stored as `f32`, as in C).
    pub point: [f32; 2],
    /// `vec2_t coord` — u/v texture coordinates.
    pub coord: [f32; 2],
}

/// `VGUI_DefaultCursor` from `vgui_api.h` (values preserved).
///
/// dedup: merge with the `vgui_api.h` port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum VguiDefaultCursor {
    DcUser = 0,
    DcNone = 1,
    DcArrow = 2,
    DcIbeam = 3,
    DcHourglass = 4,
    DcCrosshair = 5,
    DcUp = 6,
    DcSizenwse = 7,
    DcSizenesw = 8,
    DcSizewe = 9,
    DcSizens = 10,
    DcSizeall = 11,
    DcNo = 12,
    DcHand = 13,
    DcLast = 14,
}

impl VguiDefaultCursor {
    pub fn to_i32(self) -> i32 {
        self as i32
    }
    /// C casts blindly (`(VGUI_DefaultCursor)cursor->getDefaultCursor()`);
    /// unknown values fall back to `DcArrow` instead of being UB.
    pub fn from_i32(v: i32) -> Self {
        match v {
            0 => Self::DcUser,
            1 => Self::DcNone,
            2 => Self::DcArrow,
            3 => Self::DcIbeam,
            4 => Self::DcHourglass,
            5 => Self::DcCrosshair,
            6 => Self::DcUp,
            7 => Self::DcSizenwse,
            8 => Self::DcSizenesw,
            9 => Self::DcSizewe,
            10 => Self::DcSizens,
            11 => Self::DcSizeall,
            12 => Self::DcNo,
            13 => Self::DcHand,
            14 => Self::DcLast,
            _ => Self::DcArrow,
        }
    }
}

/// Scissor state: the `g_ScissorRect`/`g_bScissor` globals of `vgui_clip.cpp`
/// (kept per-surface here; `SetScissorRect` alone does not enable, exactly as
/// in C — enabling is a separate `EnableScissor` call elsewhere).
///
/// dedup: merge with the `vgui_clip.cpp` port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScissorRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub enabled: bool,
}

impl Default for ScissorRect {
    fn default() -> Self {
        Self { left: 0, top: 0, right: 0, bottom: 0, enabled: false }
    }
}

impl ScissorRect {
    /// `SetScissorRect(left, top, right, bottom)` — sets rect, keeps `enabled`.
    pub fn set_rect(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        self.left = left;
        self.top = top;
        self.right = right;
        self.bottom = bottom;
    }
    /// `EnableScissor(enable)`.
    pub fn set_enabled(&mut self, enable: bool) {
        self.enabled = enable;
    }
    pub fn rect(&self) -> [i32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }
}

/// `InterpTCoord` from `vgui_clip.cpp`: interpolate a texture coordinate.
/// `mins == maxs` yields the midpoint factor 0.5 (degenerate extent).
pub fn interp_t_coord(val: f32, mins: f32, maxs: f32, t_min: f32, t_max: f32) -> f32 {
    let fl_percent = if mins != maxs { (val - mins) / (maxs - mins) } else { 0.5 };
    t_min + (t_max - t_min) * fl_percent
}

/// `ClipRect` from `vgui_clip.cpp`, with the scissor rect passed in instead of
/// the globals. Returns `None` iff fully clipped (`pOutUL > pOutLR` on either
/// axis; touching edges, `==`, are kept — as in C). When scissoring is
/// disabled the input rectangle is copied through unchanged.
pub fn clip_rect(
    in_ul: &VPoint,
    in_lr: &VPoint,
    scissor: &ScissorRect,
) -> Option<(VPoint, VPoint)> {
    if !scissor.enabled {
        return Some((*in_ul, *in_lr));
    }
    let mut out_ul = *in_ul;
    let mut out_lr = *in_lr;
    // pick whichever left side is larger
    if (scissor.left as f32) > in_ul.point[0] {
        out_ul.point[0] = scissor.left as f32;
    }
    // pick whichever right side is smaller (`<=`, as in C)
    if (scissor.right as f32) <= in_lr.point[0] {
        out_lr.point[0] = scissor.right as f32;
    }
    // pick whichever top side is larger
    if (scissor.top as f32) > in_ul.point[1] {
        out_ul.point[1] = scissor.top as f32;
    }
    // pick whichever bottom side is smaller (`<=`, as in C)
    if (scissor.bottom as f32) <= in_lr.point[1] {
        out_lr.point[1] = scissor.bottom as f32;
    }
    if out_ul.point[0] > out_lr.point[0] || out_ul.point[1] > out_lr.point[1] {
        return None;
    }
    out_ul.coord[0] = interp_t_coord(out_ul.point[0], in_ul.point[0], in_lr.point[0], in_ul.coord[0], in_lr.coord[0]);
    out_lr.coord[0] = interp_t_coord(out_lr.point[0], in_ul.point[0], in_lr.point[0], in_ul.coord[0], in_lr.coord[0]);
    out_ul.coord[1] = interp_t_coord(out_ul.point[1], in_ul.point[1], in_lr.point[1], in_ul.coord[1], in_lr.coord[1]);
    out_lr.coord[1] = interp_t_coord(out_lr.point[1], in_ul.point[1], in_lr.point[1], in_ul.coord[1], in_lr.coord[1]);
    Some((out_ul, out_lr))
}

/// `#define ColorIndex(c) (((c) - '0') & 7)` from the top of `vgui_surf.cpp`.
pub fn color_index(c: u8) -> i32 {
    ((c as i32) - ('0' as i32)) & 7
}

/// Pure form of `CEngineSurface::InitVertex` (also the method below):
/// screen point is `(x + translate_x, y + translate_y)`, coord is `(u, v)`.
pub fn make_vertex(translate_x: i32, translate_y: i32, x: i32, y: i32, u: f32, v: f32) -> VPoint {
    VPoint {
        point: [(x + translate_x) as f32, (y + translate_y) as f32],
        coord: [u, v],
    }
}

/// Minimal `Panel` surface used by `vgui_surf.cpp`.
///
/// dedup: merge with the VGUI `Panel` port; identity is `panel_id`.
pub trait PanelLike {
    fn panel_id(&self) -> usize;
    /// `Panel::getSize(w, h)`.
    fn get_size(&self) -> (i32, i32);
    /// `Panel::getInset(l, t, r, b)`.
    fn get_inset(&self) -> [i32; 4];
    /// `Panel::getAbsExtents(l, t, r, b)`.
    fn get_abs_extents(&self) -> [i32; 4];
    /// `Panel::getClipRect(l, t, r, b)`.
    fn get_clip_rect(&self) -> [i32; 4];
}

/// Minimal `Cursor` surface used by `setCursor`.
///
/// dedup: merge with the VGUI `Cursor` port.
pub trait CursorLike {
    fn cursor_id(&self) -> usize;
    /// `Cursor::getDefaultCursor()` — a `VGUI_DefaultCursor` as `i32`.
    fn get_default_cursor(&self) -> i32;
}

/// Minimal `Font` surface used by `drawPrintText`.
///
/// dedup: merge with the VGUI `Font` port (`vgui_font.cpp`).
pub trait FontLike {
    fn font_id(&self) -> u32;
    /// `Font::getTall()`.
    fn get_tall(&self) -> i32;
    /// `Font::getCharABCwide(ch, abcA, abcB, abcC)`.
    fn get_char_abcwide(&self, ch: i32) -> (i32, i32, i32);
}

/// Minimal `FontCache` surface (`g_FontCache` in `vgui_main.h`): returns the
/// texture id and the 4 texcoords `[u0, v0, u1, v1]` for a char, or `None`
/// on a cache miss (C: `GetTextureForChar` returns `false`).
///
/// dedup: merge with the `FontCache` port (`vgui_font.cpp`).
pub trait FontCacheLike {
    fn get_texture_for_char(&mut self, font_id: u32, ch: i32) -> Option<(i32, [f32; 4])>;
}

/// The subset of `vguiapi_t` (`engine/vgui_api.h`) actually called from
/// `vgui_surf.cpp` (plus `GetCursorPos` for the header-inline `GetMousePos`).
///
/// dedup: merge with the `vguiapi_t` port.
pub trait VguiApi {
    /// `DrawShutdown` — called from `~CEngineSurface` (i.e. `Drop` here).
    fn draw_shutdown(&mut self);
    fn cursor_select(&mut self, cursor: VguiDefaultCursor);
    /// `GenerateTexture`.
    fn generate_texture(&mut self) -> i32;
    fn setup_drawing_rect(&mut self, color: &[i32; 4]);
    fn setup_drawing_text(&mut self, color: &[i32; 4]);
    fn setup_drawing_image(&mut self, color: &[i32; 4]);
    fn enable_texture(&mut self, enable: bool);
    /// `BindTexture`.
    fn bind_texture(&mut self, id: i32);
    /// `UploadTexture(id, rgba, wide, tall)`; the C buffer is byte data.
    fn upload_texture(&mut self, id: i32, rgba: &[u8], wide: i32, tall: i32);
    /// `DrawQuad(ul, lr)`.
    fn draw_quad(&mut self, ul: &VPoint, lr: &VPoint);
    /// `GetColor(i, j) -> byte`.
    fn get_color(&mut self, i: i32, j: i32) -> u8;
    /// `ProcessUtfChar(unsigned char) -> int`.
    fn process_utf_char(&mut self, ch: u8) -> i32;
    /// Notification for the local `SetScissorRect` (in C a free function in
    /// `vgui_clip.cpp`, not part of `g_api`); default: no-op.
    fn set_scissor_rect(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        let _ = (left, top, right, bottom);
    }
    /// `GetCursorPos(&x, &y)` for the header-inline `GetMousePos`.
    fn get_cursor_pos(&mut self) -> (i32, i32) {
        (0, 0)
    }
}

/// `paintState_t` (nested in `CEngineSurface` in `vgui_main.h`); `m_pPanel`
/// is reduced to its `panel_id` handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaintState {
    pub panel_id: usize,
    pub translate_x: i32,
    pub translate_y: i32,
    pub scissor_left: i32,
    pub scissor_right: i32,
    pub scissor_top: i32,
    pub scissor_bottom: i32,
}

/// `CEngineSurface : SurfaceBase` from `vgui_surf.cpp`, owning the engine
/// api (the C++ global `g_api`) instead of referencing it.
pub struct CEngineSurface<A: VguiApi> {
    api: A,
    embedded_panel_id: usize,
    current_cursor_id: Option<usize>,
    current_font: Option<Box<dyn FontLike>>,
    translate_x: i32,
    translate_y: i32,
    /// `[0, 1] = 0`, `[2] = width`, `[3] = height` of the embedded panel.
    surface_extents: [i32; 4],
    paint_stack: Vec<PaintState>,
    draw_text_pos: [i32; 2],
    draw_color: [i32; 4],
    draw_text_color: [i32; 4],
    scissor: ScissorRect,
    /// Former `static bool hasColor` in `drawPrintText`.
    text_has_color: bool,
    /// Former `static int numColor` in `drawPrintText` (init 7 = default).
    text_num_color: i32,
}

impl<A: VguiApi> CEngineSurface<A> {
    /// Ctor: colours default to opaque white `[255; 4]`, extents
    /// `[0, 0, panel_w, panel_h]`, text pos / translate zero, no font/cursor.
    pub fn new(api: A, embedded_panel: &dyn PanelLike) -> Self {
        let (w, h) = embedded_panel.get_size();
        Self::with_size(api, embedded_panel.panel_id(), w, h)
    }

    /// Ctor from a raw size (same initial state as `new`).
    pub fn with_size(api: A, embedded_panel_id: usize, width: i32, height: i32) -> Self {
        Self {
            api,
            embedded_panel_id,
            current_cursor_id: None,
            current_font: None,
            translate_x: 0,
            translate_y: 0,
            surface_extents: [0, 0, width, height],
            paint_stack: Vec::new(),
            draw_text_pos: [0, 0],
            draw_color: [255, 255, 255, 255],
            draw_text_color: [255, 255, 255, 255],
            scissor: ScissorRect::default(),
            text_has_color: false,
            text_num_color: 7,
        }
    }

    pub fn api(&self) -> &A {
        &self.api
    }
    pub fn api_mut(&mut self) -> &mut A {
        &mut self.api
    }
    pub fn get_embedded_panel(&self) -> usize {
        self.embedded_panel_id
    }
    /// Always `true` in C ("What differs when window does not has focus?").
    pub fn has_focus(&self) -> bool {
        true
    }
    pub fn draw_color(&self) -> [i32; 4] {
        self.draw_color
    }
    pub fn draw_text_color(&self) -> [i32; 4] {
        self.draw_text_color
    }
    pub fn draw_text_pos(&self) -> [i32; 2] {
        self.draw_text_pos
    }
    pub fn surface_extents(&self) -> [i32; 4] {
        self.surface_extents
    }
    pub fn translate(&self) -> (i32, i32) {
        (self.translate_x, self.translate_y)
    }
    pub fn current_cursor_id(&self) -> Option<usize> {
        self.current_cursor_id
    }
    pub fn current_font_id(&self) -> Option<u32> {
        self.current_font.as_ref().map(|f| f.font_id())
    }
    pub fn paint_stack_len(&self) -> usize {
        self.paint_stack.len()
    }
    pub fn paint_stack(&self) -> &[PaintState] {
        &self.paint_stack
    }
    pub fn scissor(&self) -> ScissorRect {
        self.scissor
    }
    /// `EnableScissor` (global in `vgui_clip.cpp`).
    pub fn enable_scissor(&mut self, enable: bool) {
        self.scissor.set_enabled(enable);
    }
    /// `SetScissorRect` (global in `vgui_clip.cpp`): stores the rect and
    /// notifies the api; does not change the enabled flag.
    pub fn set_scissor_rect(&mut self, left: i32, top: i32, right: i32, bottom: i32) {
        self.scissor.set_rect(left, top, right, bottom);
        self.api.set_scissor_rect(left, top, right, bottom);
    }
    /// Former statics of `drawPrintText`, exposed for tests/inspection.
    pub fn text_color_state(&self) -> (bool, i32) {
        (self.text_has_color, self.text_num_color)
    }

    pub fn set_cursor(&mut self, cursor: &dyn CursorLike) {
        self.current_cursor_id = Some(cursor.cursor_id());
        self.api
            .cursor_select(VguiDefaultCursor::from_i32(cursor.get_default_cursor()));
    }

    /// `SetupPaintState`: copy translate, then `SetScissorRect(...)`.
    pub fn setup_paint_state(&mut self, paint_state: &PaintState) {
        self.translate_x = paint_state.translate_x;
        self.translate_y = paint_state.translate_y;
        self.set_scissor_rect(
            paint_state.scissor_left,
            paint_state.scissor_top,
            paint_state.scissor_right,
            paint_state.scissor_bottom,
        );
    }

    /// `InitVertex`: point = `(x + _translateX, y + _translateY)`.
    pub fn init_vertex(&self, x: i32, y: i32, u: f32, v: f32) -> VPoint {
        make_vertex(self.translate_x, self.translate_y, x, y, u, v)
    }

    fn clip(&self, ul: &VPoint, lr: &VPoint) -> Option<(VPoint, VPoint)> {
        clip_rect(ul, lr, &self.scissor)
    }

    pub fn create_new_texture_id(&mut self) -> i32 {
        self.api.generate_texture()
    }

    pub fn draw_set_color(&mut self, r: i32, g: i32, b: i32, a: i32) {
        self.draw_color = [r, g, b, a];
    }

    pub fn draw_set_text_color(&mut self, r: i32, g: i32, b: i32, a: i32) {
        self.draw_text_color = [r, g, b, a];
    }

    /// Solid rect. Early-out when alpha `>= 255` (yes, `>=` — faithful),
    /// vertices at texcoord `(0,0)-(0,0)`, texture disabled around the quad.
    pub fn draw_filled_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        if self.draw_color[3] >= 255 {
            return;
        }
        let rect0 = self.init_vertex(x0, y0, 0.0, 0.0);
        let rect1 = self.init_vertex(x1, y1, 0.0, 0.0);
        let Some((cul, clr)) = self.clip(&rect0, &rect1) else { return };
        self.api.setup_drawing_rect(&self.draw_color);
        self.api.enable_texture(false);
        self.api.draw_quad(&cul, &clr);
        self.api.enable_texture(true);
    }

    /// 1px outline made of 4 `drawFilledRect` calls (same alpha early-out).
    pub fn draw_outlined_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        if self.draw_color[3] >= 255 {
            return;
        }
        self.draw_filled_rect(x0, y0, x1, y0 + 1); // top
        self.draw_filled_rect(x0, y1 - 1, x1, y1); // bottom
        self.draw_filled_rect(x0, y0 + 1, x0 + 1, y1 - 1); // left
        self.draw_filled_rect(x1 - 1, y0 + 1, x1, y1 - 1); // right
    }

    pub fn draw_set_text_font(&mut self, font: Option<Box<dyn FontLike>>) {
        self.current_font = font;
    }

    pub fn draw_set_text_pos(&mut self, x: i32, y: i32) {
        self.draw_text_pos = [x, y];
    }

    /// `drawPrintText(text, textLen)`. Returns the total width consumed
    /// (C advances `_drawTextPos[0]` by it; C returned `void`).
    ///
    /// Per-char advance is exactly as in C, quirks included:
    /// `abcA` is added before the texture lookup, and the trailing
    /// `iWide + abcC` is only added when a quad was actually drawn
    /// (cache miss and clip-out both `continue` past it).
    pub fn draw_print_text(
        &mut self,
        font_cache: &mut dyn FontCacheLike,
        text: &[u8],
        text_len: i32,
    ) -> i32 {
        if self.current_font.is_none() || self.draw_text_color[3] >= 255 {
            return 0;
        }
        let len = if text_len <= 0 {
            0
        } else {
            (text_len as usize).min(text.len())
        };
        let x = self.draw_text_pos[0] + self.translate_x;
        let y = self.draw_text_pos[1] + self.translate_y;
        let (font_id, i_tall) = {
            let f = self.current_font.as_ref().expect("font checked above");
            (f.font_id(), f.get_tall())
        };

        // HACKHACK: allow color strings in VGUI — resolved before the
        // single-char escape handling below, as in C.
        let mut cur_text_color: [i32; 4] = [0, 0, 0, 0];
        if self.text_num_color != 7 {
            for j in 0..3 {
                cur_text_color[j] = self.api.get_color(self.text_num_color, j as i32) as i32;
            }
        } else {
            for j in 0..3 {
                cur_text_color[j] = self.draw_text_color[j];
            }
        }
        cur_text_color[3] = self.draw_text_color[3]; // copy alpha

        if len == 1 {
            let b = text[0];
            if b == b'^' {
                self.text_has_color = true;
                return 0; // skip '^'
            } else if self.text_has_color && b.is_ascii_digit() {
                self.text_num_color = color_index(b);
                self.text_has_color = false; // handled
                return 0; // skip colornum
            } else {
                self.text_has_color = false;
            }
        }

        let mut i_total_width: i32 = 0;
        for i in 0..len {
            let ch = self.api.process_utf_char(text[i]);
            if ch == 0 {
                continue;
            }
            let (abc_a, abc_b, abc_c) = {
                let f = self.current_font.as_ref().expect("font checked above");
                f.get_char_abcwide(ch)
            };
            i_total_width += abc_a;
            let i_wide = abc_b;
            // (the `iswspace` guard is commented out in C — always drawn)
            let Some((i_tex_id, tex_coords)) =
                font_cache.get_texture_for_char(font_id, ch)
            else {
                continue;
            };
            let ul = VPoint {
                point: [(x + i_total_width) as f32, y as f32],
                coord: [tex_coords[0], tex_coords[1]],
            };
            let lr = VPoint {
                point: [ul.point[0] + i_wide as f32, ul.point[1] + i_tall as f32],
                coord: [tex_coords[2], tex_coords[3]],
            };
            let Some((cul, clr)) = self.clip(&ul, &lr) else { continue };
            self.draw_set_texture(i_tex_id);
            self.api.setup_drawing_text(&cur_text_color);
            self.api.draw_quad(&cul, &clr); // draw the letter
            i_total_width += i_wide + abc_c;
        }
        self.draw_text_pos[0] += i_total_width;
        i_total_width
    }

    /// `&str` convenience: `draw_print_text(cache, text.as_bytes(), len)`.
    pub fn draw_print_text_str(
        &mut self,
        font_cache: &mut dyn FontCacheLike,
        text: &str,
    ) -> i32 {
        self.draw_print_text(font_cache, text.as_bytes(), text.len() as i32)
    }

    pub fn draw_set_texture_rgba(&mut self, id: i32, rgba: &[u8], wide: i32, tall: i32) {
        self.api.upload_texture(id, rgba, wide, tall);
    }

    pub fn draw_set_texture(&mut self, id: i32) {
        self.api.bind_texture(id);
    }

    /// Textured rect, texcoords `(0,0)-(1,1)`. Unlike `drawFilledRect` there
    /// is no alpha early-out in C.
    pub fn draw_textured_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let rect0 = self.init_vertex(x0, y0, 0.0, 0.0);
        let rect1 = self.init_vertex(x1, y1, 1.0, 1.0);
        let Some((cul, clr)) = self.clip(&rect0, &rect1) else { return };
        self.api.setup_drawing_image(&self.draw_color);
        self.api.draw_quad(&cul, &clr);
    }

    /// `pushMakeCurrent`: corrected top-left origin and scissor rect are
    /// relative to `_surfaceExtents[0..2]`; insets only when `use_insets`.
    pub fn push_make_current(&mut self, panel: &dyn PanelLike, use_insets: bool) {
        let mut insets = [0, 0, 0, 0];
        if use_insets {
            insets = panel.get_inset();
        }
        let abs_extents = panel.get_abs_extents();
        let clip_rect_p = panel.get_clip_rect();
        let ex = self.surface_extents;
        let paint_state = PaintState {
            panel_id: panel.panel_id(),
            translate_x: insets[0] + abs_extents[0] - ex[0],
            translate_y: insets[1] + abs_extents[1] - ex[1],
            scissor_left: clip_rect_p[0] - ex[0],
            scissor_top: clip_rect_p[1] - ex[1],
            scissor_right: clip_rect_p[2] - ex[0],
            scissor_bottom: clip_rect_p[3] - ex[1],
        };
        self.paint_stack.push(paint_state);
        self.setup_paint_state(&paint_state);
    }

    /// `popMakeCurrent`: returns whether the popped panel matched. When the
    /// popped index was 0 the current translate/scissor are deliberately
    /// left untouched (C only re-setups state for `top > 0`).
    pub fn pop_make_current(&mut self, panel: &dyn PanelLike) -> bool {
        let Some(top) = self.paint_stack.len().checked_sub(1) else {
            return false; // C asserted here (no-op macro) then read stack[-1]
        };
        let matched = self.paint_stack[top].panel_id == panel.panel_id();
        self.paint_stack.remove(top);
        if top > 0 {
            let prev = self.paint_stack[top - 1];
            self.setup_paint_state(&prev);
        }
        matched
    }

    /// Always `false`: "Xash3D always working in 32-bit mode … VGUI cannot
    /// change video modes" (bpp/wide/tall unused, as in C).
    pub fn set_fullscreen_mode(&mut self, _wide: i32, _tall: i32, _bpp: i32) -> bool {
        false
    }

    /// No-op (same reason as `setFullscreenMode`).
    pub fn set_windowed_mode(&mut self) {}

    // --- header-inline SurfaceBase stubs (vgui_main.h, not vgui_surf.cpp) ---
    pub fn set_title(&mut self, _title: &str) {}
    pub fn create_popup(&mut self) {}
    pub fn is_within(&self, _x: i32, _y: i32) -> bool {
        true
    }
    pub fn get_mouse_pos(&mut self) -> (i32, i32) {
        self.api.get_cursor_pos()
    }
    pub fn create_plat(&mut self) -> bool {
        false
    }
    pub fn recreate_context(&mut self) -> bool {
        false
    }
    pub fn enable_mouse_capture(&mut self, _state: bool) {}
    pub fn invalidate(&mut self) {}
    pub fn set_as_top_most(&mut self, _state: bool) {}
    pub fn apply_changes(&mut self) {}
    pub fn swap_buffers(&mut self) {}
}

impl<A: VguiApi> Drop for CEngineSurface<A> {
    /// `~CEngineSurface { g_api->DrawShutdown(); }`
    fn drop(&mut self) {
        self.api.draw_shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct Shared {
        events: Vec<String>,
        quads: Vec<(VPoint, VPoint)>,
        next_tex: i32,
    }

    struct MockApi {
        s: Rc<RefCell<Shared>>,
    }
    impl MockApi {
        fn new(s: &Rc<RefCell<Shared>>) -> Self {
            Self { s: s.clone() }
        }
        fn ev(&self, e: String) {
            self.s.borrow_mut().events.push(e);
        }
    }
    impl VguiApi for MockApi {
        fn draw_shutdown(&mut self) {
            self.ev("shutdown".into());
        }
        fn cursor_select(&mut self, c: VguiDefaultCursor) {
            self.ev(format!("cursor:{}", c.to_i32()));
        }
        fn generate_texture(&mut self) -> i32 {
            let mut sh = self.s.borrow_mut();
            sh.next_tex += 1;
            let id = sh.next_tex;
            sh.events.push(format!("gen_tex:{}", id));
            id
        }
        fn setup_drawing_rect(&mut self, c: &[i32; 4]) {
            self.ev(format!("rect:{},{},{},{}", c[0], c[1], c[2], c[3]));
        }
        fn setup_drawing_text(&mut self, c: &[i32; 4]) {
            self.ev(format!("text:{},{},{},{}", c[0], c[1], c[2], c[3]));
        }
        fn setup_drawing_image(&mut self, c: &[i32; 4]) {
            self.ev(format!("image:{},{},{},{}", c[0], c[1], c[2], c[3]));
        }
        fn enable_texture(&mut self, e: bool) {
            self.ev(format!("enable_tex:{}", e));
        }
        fn bind_texture(&mut self, id: i32) {
            self.ev(format!("bind:{}", id));
        }
        fn upload_texture(&mut self, id: i32, rgba: &[u8], w: i32, h: i32) {
            self.ev(format!("upload:{}:{}x{}:{}", id, w, h, rgba.len()));
        }
        fn draw_quad(&mut self, ul: &VPoint, lr: &VPoint) {
            let mut sh = self.s.borrow_mut();
            sh.events.push("quad".into());
            sh.quads.push((*ul, *lr));
        }
        fn get_color(&mut self, i: i32, j: i32) -> u8 {
            self.ev(format!("get_color:{},{}", i, j));
            (i * 10 + j) as u8
        }
        fn process_utf_char(&mut self, ch: u8) -> i32 {
            ch as i32
        }
        fn set_scissor_rect(&mut self, l: i32, t: i32, r: i32, b: i32) {
            self.ev(format!("scissor:{},{},{},{}", l, t, r, b));
        }
    }

    struct MockPanel {
        id: usize,
        size: (i32, i32),
        inset: [i32; 4],
        abs: [i32; 4],
        clip: [i32; 4],
    }
    impl MockPanel {
        fn new(id: usize) -> Self {
            Self {
                id,
                size: (800, 600),
                inset: [5, 6, 7, 8],
                abs: [100, 200, 300, 400],
                clip: [90, 190, 350, 450],
            }
        }
    }
    impl PanelLike for MockPanel {
        fn panel_id(&self) -> usize {
            self.id
        }
        fn get_size(&self) -> (i32, i32) {
            self.size
        }
        fn get_inset(&self) -> [i32; 4] {
            self.inset
        }
        fn get_abs_extents(&self) -> [i32; 4] {
            self.abs
        }
        fn get_clip_rect(&self) -> [i32; 4] {
            self.clip
        }
    }

    struct MockCursor(usize, i32);
    impl CursorLike for MockCursor {
        fn cursor_id(&self) -> usize {
            self.0
        }
        fn get_default_cursor(&self) -> i32 {
            self.1
        }
    }

    struct MockFont {
        id: u32,
        tall: i32,
        abc: (i32, i32, i32),
    }
    impl FontLike for MockFont {
        fn font_id(&self) -> u32 {
            self.id
        }
        fn get_tall(&self) -> i32 {
            self.tall
        }
        fn get_char_abcwide(&self, _ch: i32) -> (i32, i32, i32) {
            self.abc
        }
    }

    struct MockCache {
        miss: Vec<i32>,
        tex_id: i32,
        coords: [f32; 4],
        seen: Vec<(u32, i32)>,
    }
    impl MockCache {
        fn ok() -> Self {
            Self { miss: vec![], tex_id: 42, coords: [0.0, 0.0, 0.5, 1.0], seen: vec![] }
        }
    }
    impl FontCacheLike for MockCache {
        fn get_texture_for_char(&mut self, font_id: u32, ch: i32) -> Option<(i32, [f32; 4])> {
            self.seen.push((font_id, ch));
            if self.miss.contains(&ch) {
                None
            } else {
                Some((self.tex_id, self.coords))
            }
        }
    }

    fn make() -> (Rc<RefCell<Shared>>, CEngineSurface<MockApi>) {
        let s = Rc::new(RefCell::new(Shared::default()));
        let panel = MockPanel::new(1);
        (s.clone(), CEngineSurface::new(MockApi::new(&s), &panel))
    }
    fn events(s: &Rc<RefCell<Shared>>) -> Vec<String> {
        s.borrow().events.clone()
    }
    fn quads(s: &Rc<RefCell<Shared>>) -> Vec<(VPoint, VPoint)> {
        s.borrow().quads.clone()
    }
    fn font() -> Box<dyn FontLike> {
        Box::new(MockFont { id: 9, tall: 10, abc: (1, 5, 2) })
    }

    #[test]
    fn ctor_defaults() {
        let (s, surf) = make();
        assert_eq!(surf.get_embedded_panel(), 1);
        assert_eq!(surf.draw_color(), [255, 255, 255, 255]);
        assert_eq!(surf.draw_text_color(), [255, 255, 255, 255]);
        assert_eq!(surf.surface_extents(), [0, 0, 800, 600]);
        assert_eq!(surf.draw_text_pos(), [0, 0]);
        assert_eq!(surf.translate(), (0, 0));
        assert_eq!(surf.current_font_id(), None);
        assert_eq!(surf.current_cursor_id(), None);
        assert_eq!(surf.text_color_state(), (false, 7));
        assert!(surf.has_focus());
        assert!(events(&s).is_empty());
    }

    #[test]
    fn drop_calls_draw_shutdown() {
        let s = Rc::new(RefCell::new(Shared::default()));
        {
            let _surf = CEngineSurface::with_size(MockApi::new(&s), 3, 640, 480);
        }
        assert_eq!(events(&s), vec!["shutdown".to_string()]);
    }

    #[test]
    fn init_vertex_and_make_vertex() {
        let (_s, mut surf) = make();
        surf.push_make_current(&MockPanel::new(1), false);
        // translate = abs(100,200) - extents(0,0)
        assert_eq!(surf.translate(), (100, 200));
        let v = surf.init_vertex(3, 4, 0.25, 0.75);
        assert_eq!(v.point, [103.0, 204.0]);
        assert_eq!(v.coord, [0.25, 0.75]);
        assert_eq!(make_vertex(0, 0, -5, 7, 1.0, 0.0).point, [-5.0, 7.0]);
    }

    #[test]
    fn color_index_wraps() {
        assert_eq!(color_index(b'0'), 0);
        assert_eq!(color_index(b'7'), 7);
        assert_eq!(color_index(b'8'), 0); // ((8)&7)
        assert_eq!(color_index(b'9'), 1);
    }

    #[test]
    fn interp_t_coord_degenerate_is_midpoint() {
        assert_eq!(interp_t_coord(5.0, 5.0, 5.0, 0.0, 1.0), 0.5);
        assert_eq!(interp_t_coord(50.0, 0.0, 100.0, 0.0, 1.0), 0.5);
        assert_eq!(interp_t_coord(0.0, 0.0, 100.0, 0.25, 0.75), 0.25);
    }

    #[test]
    fn clip_disabled_copies_through() {
        let ul = VPoint { point: [-10.0, -10.0], coord: [0.0, 0.0] };
        let lr = VPoint { point: [10.0, 10.0], coord: [1.0, 1.0] };
        let sc = ScissorRect::default(); // enabled == false
        assert_eq!(clip_rect(&ul, &lr, &sc), Some((ul, lr)));
    }

    #[test]
    fn clip_enabled_interpolates_texcoords() {
        // textured rect 0..100 in both axes, scissor keeps 50..100 / 0..25
        let ul = VPoint { point: [0.0, 0.0], coord: [0.0, 0.0] };
        let lr = VPoint { point: [100.0, 100.0], coord: [1.0, 1.0] };
        let sc = ScissorRect { left: 50, top: 0, right: 100, bottom: 25, enabled: true };
        let (cul, clr) = clip_rect(&ul, &lr, &sc).unwrap();
        assert_eq!(cul.point, [50.0, 0.0]);
        assert_eq!(cul.coord, [0.5, 0.0]);
        assert_eq!(clr.point, [100.0, 25.0]);
        assert_eq!(clr.coord, [1.0, 0.25]);
    }

    #[test]
    fn clip_fully_outside_is_none_touching_edge_kept() {
        let ul = VPoint { point: [200.0, 0.0], coord: [0.0, 0.0] };
        let lr = VPoint { point: [300.0, 10.0], coord: [1.0, 1.0] };
        let sc = ScissorRect { left: 0, top: 0, right: 100, bottom: 100, enabled: true };
        assert_eq!(clip_rect(&ul, &lr, &sc), None);
        // right edge exactly on scissor right: UL.x == LR.x, not > -> kept
        let ul2 = VPoint { point: [100.0, 0.0], coord: [0.0, 0.0] };
        let lr2 = VPoint { point: [150.0, 10.0], coord: [1.0, 1.0] };
        let (cul, clr) = clip_rect(&ul2, &lr2, &sc).unwrap();
        assert_eq!(cul.point[0], 100.0);
        assert_eq!(clr.point[0], 100.0);
    }

    #[test]
    fn filled_rect_alpha_255_is_noop_alpha_254_draws() {
        let (s, mut surf) = make();
        surf.draw_set_color(10, 20, 30, 255);
        surf.draw_filled_rect(0, 0, 10, 10);
        assert!(events(&s).is_empty());
        surf.draw_set_color(10, 20, 30, 254);
        surf.draw_filled_rect(1, 2, 11, 12);
        assert_eq!(
            events(&s),
            vec![
                "rect:10,20,30,254".to_string(),
                "enable_tex:false".to_string(),
                "quad".to_string(),
                "enable_tex:true".to_string(),
            ]
        );
        let q = quads(&s);
        assert_eq!(q[0].0.point, [1.0, 2.0]);
        assert_eq!(q[0].1.point, [11.0, 12.0]);
        assert_eq!(q[0].0.coord, [0.0, 0.0]);
        assert_eq!(q[0].1.coord, [0.0, 0.0]);
    }

    #[test]
    fn filled_rect_fully_clipped_draws_nothing() {
        let (s, mut surf) = make();
        surf.draw_set_color(1, 2, 3, 100);
        surf.enable_scissor(true);
        surf.set_scissor_rect(0, 0, 50, 50);
        let before = events(&s).len(); // just the scissor notification
        surf.draw_filled_rect(100, 100, 200, 200);
        assert_eq!(events(&s).len(), before);
        assert!(quads(&s).is_empty());
    }

    #[test]
    fn outlined_rect_is_four_filled_rects() {
        let (s, mut surf) = make();
        surf.draw_set_color(0, 0, 0, 128);
        surf.draw_outlined_rect(10, 20, 30, 40);
        let q = quads(&s);
        assert_eq!(q.len(), 4);
        let expect = [
            ([10.0, 20.0], [30.0, 21.0]), // top
            ([10.0, 39.0], [30.0, 40.0]), // bottom
            ([10.0, 21.0], [11.0, 39.0]), // left
            ([29.0, 21.0], [30.0, 39.0]), // right
        ];
        for (got, want) in q.iter().zip(expect.iter()) {
            assert_eq!(got.0.point, want.0);
            assert_eq!(got.1.point, want.1);
        }
        // alpha 255: early-out before any sub-rect
        surf.draw_set_color(0, 0, 0, 255);
        surf.draw_outlined_rect(0, 0, 5, 5);
        assert_eq!(quads(&s).len(), 4);
    }

    #[test]
    fn textured_rect_has_no_alpha_early_out_and_full_uv() {
        let (s, mut surf) = make();
        surf.draw_set_color(9, 9, 9, 255); // filled would bail; textured must not
        surf.draw_textured_rect(5, 6, 15, 16);
        assert_eq!(events(&s), vec!["image:9,9,9,255".to_string(), "quad".to_string()]);
        let q = quads(&s);
        assert_eq!(q[0].0.coord, [0.0, 0.0]);
        assert_eq!(q[0].1.coord, [1.0, 1.0]);
    }

    #[test]
    fn textured_rect_clipping_interpolates_uv() {
        let (s, mut surf) = make();
        surf.enable_scissor(true);
        surf.set_scissor_rect(50, 0, 100, 100);
        surf.draw_textured_rect(0, 0, 100, 100);
        let q = quads(&s);
        assert_eq!(q[0].0.point, [50.0, 0.0]);
        assert_eq!(q[0].0.coord, [0.5, 0.0]); // half the texture clipped away
        assert_eq!(q[0].1.coord, [1.0, 1.0]);
    }

    #[test]
    fn set_cursor_maps_default_and_stores_id() {
        let (s, mut surf) = make();
        surf.set_cursor(&MockCursor(77, 2)); // dc_arrow
        assert_eq!(surf.current_cursor_id(), Some(77));
        assert_eq!(events(&s), vec!["cursor:2".to_string()]);
        assert_eq!(VguiDefaultCursor::from_i32(13), VguiDefaultCursor::DcHand);
        assert_eq!(VguiDefaultCursor::from_i32(999), VguiDefaultCursor::DcArrow);
    }

    #[test]
    fn create_texture_and_upload_and_bind() {
        let (s, mut surf) = make();
        assert_eq!(surf.create_new_texture_id(), 1);
        assert_eq!(surf.create_new_texture_id(), 2);
        surf.draw_set_texture_rgba(7, &[1, 2, 3, 4], 2, 2);
        surf.draw_set_texture(7);
        assert_eq!(
            events(&s),
            vec![
                "gen_tex:1".to_string(),
                "gen_tex:2".to_string(),
                "upload:7:2x2:4".to_string(),
                "bind:7".to_string(),
            ]
        );
    }

    #[test]
    fn push_pop_translate_and_scissor_math() {
        let (s, mut surf) = make();
        let p1 = MockPanel::new(1);
        let mut p2 = MockPanel::new(2);
        p2.abs = [10, 20, 0, 0];
        p2.clip = [0, 0, 800, 600];
        surf.push_make_current(&p1, true);
        // translate = inset(5,6) + abs(100,200) - extents(0,0)
        assert_eq!(surf.translate(), (105, 206));
        assert_eq!(surf.scissor().rect(), [90, 190, 350, 450]);
        surf.push_make_current(&p2, false);
        // no insets: translate = 0 + abs(10,20)
        assert_eq!(surf.translate(), (10, 20));
        assert_eq!(surf.scissor().rect(), [0, 0, 800, 600]);
        assert_eq!(surf.paint_stack_len(), 2);
        assert!(events(&s).contains(&"scissor:90,190,350,450".to_string()));
        // pop inner -> restores outer paint state
        assert!(surf.pop_make_current(&p2));
        assert_eq!(surf.translate(), (105, 206));
        assert_eq!(surf.scissor().rect(), [90, 190, 350, 450]);
        // pop last (top==0): C does not re-setup; translate/scissor stay
        assert!(surf.pop_make_current(&p1));
        assert_eq!(surf.translate(), (105, 206));
        assert_eq!(surf.paint_stack_len(), 0);
        // empty pop: safe no-op (C: assert no-op + UB)
        assert!(!surf.pop_make_current(&p1));
    }

    #[test]
    fn pop_mismatched_panel_still_pops_returns_false() {
        let (_s, mut surf) = make();
        let p1 = MockPanel::new(1);
        let other = MockPanel::new(99);
        surf.push_make_current(&p1, false);
        assert!(!surf.pop_make_current(&other));
        assert_eq!(surf.paint_stack_len(), 0);
    }

    #[test]
    fn setup_paint_state_copies_fields() {
        let (s, mut surf) = make();
        let st = PaintState {
            panel_id: 5,
            translate_x: -3,
            translate_y: 7,
            scissor_left: 1,
            scissor_right: 2,
            scissor_top: 3,
            scissor_bottom: 4,
        };
        surf.setup_paint_state(&st);
        assert_eq!(surf.translate(), (-3, 7));
        assert_eq!(surf.scissor().rect(), [1, 3, 2, 4]);
        assert!(events(&s).contains(&"scissor:1,3,2,4".to_string()));
    }

    #[test]
    fn set_scissor_rect_keeps_enabled_flag() {
        let (_s, mut surf) = make();
        surf.enable_scissor(true);
        surf.set_scissor_rect(1, 2, 3, 4);
        assert!(surf.scissor().enabled);
        assert_eq!(surf.scissor().rect(), [1, 2, 3, 4]);
    }

    #[test]
    fn print_text_basic_advance_and_quad() {
        let (s, mut surf) = make();
        surf.draw_set_text_color(200, 201, 202, 100);
        surf.draw_set_text_font(Some(font()));
        surf.draw_set_text_pos(10, 20);
        let mut cache = MockCache::ok();
        let w = surf.draw_print_text(&mut cache, b"AB", 2);
        // per char: abcA(1) + wide(5) + abcC(2) = 8; two chars = 16
        assert_eq!(w, 16);
        assert_eq!(surf.draw_text_pos(), [26, 20]);
        assert_eq!(cache.seen, vec![(9, b'A' as i32), (9, b'B' as i32)]);
        let q = quads(&s);
        assert_eq!(q.len(), 2);
        // 'A': ul.x = 10 + abcA(1) = 11, lr = ul + (wide, tall) = +(5,10)
        assert_eq!(q[0].0.point, [11.0, 20.0]);
        assert_eq!(q[0].1.point, [16.0, 30.0]);
        assert_eq!(q[0].0.coord, [0.0, 0.0]);
        assert_eq!(q[0].1.coord, [0.5, 1.0]);
        // 'B': total now 8, ul.x = 10+8+1 = 19
        assert_eq!(q[1].0.point, [19.0, 20.0]);
        let ev = events(&s);
        assert!(ev.contains(&"bind:42".to_string()));
        assert!(ev.contains(&"text:200,201,202,100".to_string()));
    }

    #[test]
    fn print_text_uses_translate() {
        let (s, mut surf) = make();
        surf.push_make_current(&MockPanel::new(1), false); // +(100,200)
        surf.draw_set_text_color(1, 2, 3, 10); // default alpha 255 would bail
        surf.draw_set_text_font(Some(font()));
        surf.draw_set_text_pos(0, 0);
        let mut cache = MockCache::ok();
        surf.draw_print_text_str(&mut cache, "A");
        let q = quads(&s);
        assert_eq!(q[0].0.point, [101.0, 200.0]);
    }

    #[test]
    fn print_text_guards() {
        let (_s, mut surf) = make();
        let mut cache = MockCache::ok();
        // no font
        assert_eq!(surf.draw_print_text_str(&mut cache, "A"), 0);
        surf.draw_set_text_font(Some(font()));
        // text alpha >= 255
        surf.draw_set_text_color(1, 2, 3, 255);
        assert_eq!(surf.draw_print_text_str(&mut cache, "A"), 0);
        assert_eq!(surf.draw_text_pos(), [0, 0]);
    }

    #[test]
    fn print_text_cache_miss_skips_trailing_advance() {
        let (s, mut surf) = make();
        surf.draw_set_text_color(1, 2, 3, 10);
        surf.draw_set_text_font(Some(font()));
        let mut cache = MockCache::ok();
        cache.miss = vec![b'A' as i32];
        // 'A' miss: only abcA(1) counted; 'B' hits: 1 + (1+5+2) = 9.
        // (order of the two chars in one call: A then B)
        let w = surf.draw_print_text(&mut cache, b"AB", 2);
        assert_eq!(w, 9);
        assert_eq!(quads(&s).len(), 1);
        let q = quads(&s);
        // B drawn at x = 0 + (abcA of A) + abcA of B = 2
        assert_eq!(q[0].0.point[0], 2.0);
    }

    #[test]
    fn print_text_zero_char_skips_entirely() {
        let (s, mut surf) = make();
        surf.draw_set_text_color(1, 2, 3, 10);
        surf.draw_set_text_font(Some(font()));
        let mut cache = MockCache::ok();
        let w = surf.draw_print_text(&mut cache, b"\0A", 2);
        // \0 -> ProcessUtfChar 0 -> continue before any width; then A = 8
        assert_eq!(w, 8);
        assert_eq!(quads(&s).len(), 1);
        assert_eq!(cache.seen.len(), 1); // cache not consulted for \0
    }

    #[test]
    fn print_text_clipped_char_skips_trailing_advance() {
        let (s, mut surf) = make();
        surf.draw_set_text_color(1, 2, 3, 10);
        surf.draw_set_text_font(Some(font()));
        surf.enable_scissor(true);
        surf.set_scissor_rect(1000, 0, 2000, 100); // everything clipped
        let mut cache = MockCache::ok();
        let w = surf.draw_print_text(&mut cache, b"AB", 2);
        // each char: += abcA(1), clip fails -> continue, no trailing advance
        assert_eq!(w, 2);
        assert!(quads(&s).is_empty());
        assert_eq!(surf.draw_text_pos()[0], 2);
    }

    #[test]
    fn print_text_caret_color_escape_sequence() {
        let (s, mut surf) = make();
        surf.draw_set_text_color(200, 201, 202, 100);
        surf.draw_set_text_font(Some(font()));
        let mut cache = MockCache::ok();
        // "^" (len 1) arms the escape, draws nothing
        assert_eq!(surf.draw_print_text(&mut cache, b"^", 1), 0);
        assert_eq!(surf.text_color_state(), (true, 7));
        // "2" (len 1) selects colour 2, draws nothing; GetColor NOT consulted
        // for this call's (discarded) cur colour because numColor was still 7
        assert_eq!(surf.draw_print_text(&mut cache, b"2", 1), 0);
        assert_eq!(surf.text_color_state(), (false, 2));
        assert!(quads(&s).is_empty());
        // next text uses GetColor(2, j) = 20,21,22 with alpha copied
        surf.draw_print_text_str(&mut cache, "A");
        let ev = events(&s);
        assert!(ev.contains(&"get_color:2,0".to_string()));
        assert!(ev.contains(&"get_color:2,1".to_string()));
        assert!(ev.contains(&"get_color:2,2".to_string()));
        assert!(ev.contains(&"text:20,21,22,100".to_string()));
        assert_eq!(quads(&s).len(), 1);
    }

    #[test]
    fn print_text_color_escape_only_for_len1() {
        let (s, mut surf) = make();
        surf.draw_set_text_color(1, 2, 3, 10);
        surf.draw_set_text_font(Some(font()));
        let mut cache = MockCache::ok();
        // "^2" in one call: len==2, no escape handling; both chars drawn
        let w = surf.draw_print_text(&mut cache, b"^2", 2);
        assert_eq!(w, 16);
        assert_eq!(surf.text_color_state(), (false, 7));
        assert_eq!(quads(&s).len(), 2);
        // "^" then a non-digit single char: clears hasColor, char is drawn
        surf.draw_print_text(&mut cache, b"^", 1);
        assert_eq!(surf.text_color_state(), (true, 7));
        let before = quads(&s).len();
        surf.draw_print_text(&mut cache, b"A", 1);
        assert_eq!(surf.text_color_state(), (false, 7));
        assert_eq!(quads(&s).len(), before + 1);
        // "8" after "^": ColorIndex wraps to 0
        surf.draw_print_text(&mut cache, b"^", 1);
        surf.draw_print_text(&mut cache, b"8", 1);
        assert_eq!(surf.text_color_state(), (false, 0));
    }

    #[test]
    fn print_text_len_clamped_and_nonpositive() {
        let (_s, mut surf) = make();
        surf.draw_set_text_color(1, 2, 3, 10);
        surf.draw_set_text_font(Some(font()));
        let mut cache = MockCache::ok();
        assert_eq!(surf.draw_print_text(&mut cache, b"AB", 99), 16); // clamped
        assert_eq!(surf.draw_print_text(&mut cache, b"AB", 0), 0);
        assert_eq!(surf.draw_print_text(&mut cache, b"AB", -3), 0);
        assert_eq!(surf.draw_print_text(&mut cache, b"AB", 1), 8); // 'A' only
    }

    #[test]
    fn fullscreen_and_windowed_are_stubs() {
        let (_s, mut surf) = make();
        assert!(!surf.set_fullscreen_mode(1920, 1080, 32));
        surf.set_windowed_mode(); // no-op, must not panic
        assert!(surf.is_within(10, 10));
        assert!(!surf.create_plat());
        assert!(!surf.recreate_context());
    }

    #[test]
    fn colors_setters() {
        let (_s, mut surf) = make();
        surf.draw_set_color(-1, 256, 0, 7);
        surf.draw_set_text_color(1, 2, 3, 4);
        assert_eq!(surf.draw_color(), [-1, 256, 0, 7]); // stored verbatim
        assert_eq!(surf.draw_text_color(), [1, 2, 3, 4]);
    }
}
