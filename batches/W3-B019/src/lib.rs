//! Порт `xash3d/engine/client/gl_rstrobe.c` (855 строк) — strobe / black-frame
//! insertion (BFI) рендерера: чередование нормальных и чёрных кадров для
//! снижения motion-blur при V-SYNC (`gl_swapInterval`), с фазами
//! (+) / (-) и периодической сменой фаз (swap), cooldown при нестабильном
//! FPS (standard deviation кольца `deltaArray`) и экспериментальным
//! debug-анализом (diff-бары, PWM frequency/duty/period, brightness
//! reduction, «badness»).
//!
//! Соответствие C -> Rust:
//! - глобальный `static Strobe strobe` и все function-local `static`
//!   (`_currentFPS`, `_processFrame`, `R_Strobe_Tick`, `R_Strobe_DrawDebugInfo`,
//!   prev-счётчики в `_generateDebugInfo`) — поля [`Strobe`] (префикс
//!   `fps_` / `tick_` / `draw_` / `debug_prev_`); поведение 1:1, включая
//!   то, что `_reset` (memset только `strobe`) эти статики НЕ трогает.
//! - `Sys_DoubleTime`, `CL_IsInConsole/Menu`, cvar'ы, `R_Set2DMode`,
//!   `Con_DrawString*`, `Cvar_Get/Set`, `MsgDev` и все `pgl*` — трейт
//!   [`StrobePlatform`] (все методы обязательные, без дефолтов) и его
//!   реальная реализация [`RealStrobePlatform`]: GL — прямой FFI в libGL
//!   (`#[link(name = "GL")]`, подмножество в стиле W3-B003/RealGl, без
//!   кросс-батч зависимостей), время — `Instant`, cvar'ы — HashMap-store,
//!   `R_Set2DMode` — настоящая GL-последовательность из `gl_draw.c`,
//!   `Con_DrawStringLen` — портированный алгоритм метрики шрифта.
//!   Режим [`StrobeGlMode::Recording`] того же типа — для тестов без
//!   GL-контекста (команды пишутся в `gl_commands`, в libGL не ходят).
//! - Чистая математика (stddev, loss, means, reduction'ы, badness,
//!   diff-бары, debug-строка, frame-state switch) — настоящая, без GL.
//!
//! Известные C-особенности, сохранённые как есть (не «чинить» при dedup):
//! - рекурсия `R_Strobe_Tick` при смене интервала (outer call продолжает
//!   кадр ещё раз после возврата inner — двойная обработка того же тика);
//! - в `_dutyCycle` для положительных интервалов множитель всегда 1,
//!   для отрицательных — `abs(interval)`;
//! - `_badness_reduced` при `Diff == 0` даёт `-inf`, при `200` даёт `+inf`;
//! - `cdTimer`, сброшенный `_reset` в `0.0`, на первом тике увеличивается
//!   на всё `currentTime - 0` (статика `recentTime2` тоже 0).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::collections::HashMap;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXorAssign, Not};
use std::time::Instant;

// =====================================================================
// Константы оригинала (строки 7-10)
// =====================================================================

pub const DEVIATION_LIMIT: f64 = 1.25;
pub const DEVIATION_SIZE: usize = 120;

/// C-макрос `lossCalculator(x, y) = ((x) - (y)) * 100.0 / (x)`.
pub fn loss_calculator(x: f64, y: f64) -> f64 {
    ((x) - (y)) * 100.0 / (x)
}

fn abs_i32(x: i32) -> i32 {
    // C abs(INT_MIN) — UB; wrapping повторяет x86-результат (INT_MIN).
    x.wrapping_abs()
}

/// Трункация как у `Q_snprintf(dst, size, ...)`: не более `size-1` байт.
/// (C-`Q_strcat` в `_generateDiffBar` размер не проверяет — переполнение
/// буфера не воспроизводим, вместо него безопасная обрезка.)
fn truncate_like_snprintf(s: String, size: usize) -> String {
    if size == 0 {
        return String::new();
    }
    let max = size - 1;
    if s.len() > max {
        // все генерируемые строки ASCII — граница не разрежет UTF-8
        s[..max].to_string()
    } else {
        s
    }
}

/// C `printf("%.*f")` для не-конечных значений: glibc печатает `inf`/`-inf`/`nan`.
fn c_fixed(v: f64, prec: usize) -> String {
    if v.is_nan() {
        if v.is_sign_negative() {
            "-nan".to_string()
        } else {
            "nan".to_string()
        }
    } else if v.is_infinite() {
        if v > 0.0 {
            "inf".to_string()
        } else {
            "-inf".to_string()
        }
    } else {
        format!("{:.*}", prec, v)
    }
}

// =====================================================================
// DEDUP-типы (канон живёт в движке; при интеграции заменить)
// =====================================================================

/// DEDUP(rectf_t, common/wrect.h): `con_rect` в C — `rectf_t` (float x/y/w/h).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ConRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// DEDUP(rgba_t): `MakeRGBA(color, 255,255,255,255)` в `R_Strobe_DrawDebugInfo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

/// DEDUP(GLenum): значения из gl.h.
pub type GlEnum = u32;
pub const GL_SCISSOR_TEST: GlEnum = 0x0B11;
pub const GL_COLOR_BUFFER_BIT: GlEnum = 0x00004000;

/// DEDUP(CVAR_ARCHIVE, engine/common/crtlib.h:74) = `BIT(0)`.
pub const CVAR_ARCHIVE: u32 = 1 << 0;

// =====================================================================
// Cvar-спецификации из R_Strobe_Init (строки 848-854)
// =====================================================================

/// Один `Cvar_Get(name, default, CVAR_ARCHIVE, description)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CvarSpec {
    pub name: &'static str,
    pub default_value: &'static str,
    pub description: &'static str,
}

pub const STROBE_CVAR_SPECS: [CvarSpec; 4] = [
    CvarSpec {
        name: "r_strobe",
        default_value: "0",
        description: "black frame replacement algorithm interval",
    },
    CvarSpec {
        name: "r_strobe_swapinterval",
        default_value: "0",
        description: "swapping phase interval (seconds)",
    },
    CvarSpec {
        name: "r_strobe_debug",
        default_value: "0",
        description: "show strobe debug information",
    },
    CvarSpec {
        name: "r_strobe_cooldown",
        default_value: "3",
        description: "strobe cooldown period in seconds",
    },
];

// =====================================================================
// CountType / FrameState (строки 17-33)
// =====================================================================

/// C `enum CountType` (строки 17-26). `TotalFrame` — default в свитче.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountType {
    TotalFrame,
    PositiveFrame,
    PositiveNormalFrame,
    PositiveBlackFrame,
    NegativeFrame,
    NegativeNormalFrame,
    NegativeBlackFrame,
}

/// C `enum FrameState` — бит-флаги: `BIT(0)=1`, `BIT(1)=2`, `BIT(2)=4`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameState(pub u32);

pub const PHASE_POSITIVE: FrameState = FrameState(1 << 0);
pub const PHASE_INVERTED: FrameState = FrameState(1 << 1);
pub const FRAME_RENDER: FrameState = FrameState(1 << 2);

impl FrameState {
    pub fn contains(self, bit: FrameState) -> bool {
        self.0 & bit.0 != 0
    }
    pub fn bits(self) -> u32 {
        self.0
    }
}

impl BitOr for FrameState {
    type Output = FrameState;
    fn bitor(self, rhs: FrameState) -> FrameState {
        FrameState(self.0 | rhs.0)
    }
}
impl BitAnd for FrameState {
    type Output = FrameState;
    fn bitand(self, rhs: FrameState) -> FrameState {
        FrameState(self.0 & rhs.0)
    }
}
impl BitOrAssign for FrameState {
    fn bitor_assign(&mut self, rhs: FrameState) {
        self.0 |= rhs.0;
    }
}
impl BitAndAssign for FrameState {
    fn bitand_assign(&mut self, rhs: FrameState) {
        self.0 &= rhs.0;
    }
}
impl BitXorAssign for FrameState {
    fn bitxor_assign(&mut self, rhs: FrameState) {
        self.0 ^= rhs.0;
    }
}
impl Not for FrameState {
    type Output = FrameState;
    fn not(self) -> FrameState {
        FrameState(!self.0)
    }
}

// =====================================================================
// Платформа (все внешние зависимости оригинала)
// =====================================================================

/// Все внешние вызовы `gl_rstrobe.c`: время, консоль/меню, cvar'ы,
/// `R_Set2DMode`, `Con_DrawString*`, `MsgDev`, `Cvar_Get/Set` и `pgl*`.
/// Все методы обязательные (дефолтов нет); реальная реализация —
/// [`RealStrobePlatform`].
pub trait StrobePlatform {
    /// `Sys_DoubleTime()`
    fn double_time(&mut self) -> f64;
    /// `CL_IsInConsole()`
    fn is_in_console(&self) -> bool;
    /// `CL_IsInMenu()`
    fn is_in_menu(&self) -> bool;
    /// `vid_fullscreen->integer`
    fn vid_fullscreen(&self) -> i32;
    /// `gl_swapInterval->integer`
    fn gl_swap_interval(&self) -> i32;
    /// `r_strobe->integer`
    fn r_strobe(&self) -> i32;
    /// `r_strobe_swapinterval->integer`
    fn r_strobe_swapinterval(&self) -> i32;
    /// `r_strobe_debug->integer`
    fn r_strobe_debug(&self) -> i32;
    /// `r_strobe_cooldown->integer`
    fn r_strobe_cooldown(&self) -> i32;
    /// `cl_showfps->integer`
    fn cl_showfps(&self) -> i32;
    /// `scr_width->integer` (C cvar `width`)
    fn scr_width(&self) -> i32;
    /// `cls.state == ca_active`
    fn cls_active(&self) -> bool;
    /// `cl.background`
    fn cl_background(&self) -> bool;
    /// `con_rect`
    fn con_rect(&self) -> ConRect;
    /// `pglEnable(cap)`
    fn enable(&mut self, cap: GlEnum);
    /// `pglDisable(cap)`
    fn disable(&mut self, cap: GlEnum);
    /// `pglScissor(x, y, width, height)`
    fn scissor(&mut self, x: i32, y: i32, width: i32, height: i32);
    /// `pglClearColor(r, g, b, a)`
    fn clear_color(&mut self, r: f32, g: f32, b: f32, a: f32);
    /// `pglClear(mask)`
    fn clear(&mut self, mask: GlEnum);
    /// `R_Set2DMode(enable)`
    fn set_2d_mode(&mut self, enable: bool);
    /// `Cvar_Get(name, default_value, flags, description)`
    fn cvar_get(&mut self, name: &str, default_value: &str, flags: u32, description: &str);
    /// `Cvar_Set(name, value)`
    fn cvar_set(&mut self, name: &str, value: &str);
    /// `MsgDev(D_WARN, message)` в этом файле
    fn msg_dev_warn(&mut self, message: &str);
    /// `Con_DrawStringLen(text, &fixer, &offsetY)`: возвращает `(fixer, offsetY)`.
    fn con_draw_string_len(&mut self, text: &str) -> (i32, i32);
    /// `Con_DrawString(x, y, text, color)`
    fn con_draw_string(&mut self, x: i32, y: i32, text: &str, color: Rgba);
}

// =====================================================================
// Реальная платформа: прямой GL FFI в libGL (стиль W3-B003 RealGl)
// =====================================================================
//
// Самодостаточное подмножество GL 1.0: все 13 символов проверены
// `nm -D /usr/lib/libGL.so.1` (glEnable/glDisable/glScissor/
// glClearColor/glClear/glViewport/glMatrixMode/glLoadIdentity/
// glOrtho/glDepthMask/glColor4f/glLoadMatrixf/glGetError — все T).
// Кросс-батч вызовов в W3-B003::RealGl здесь нет намеренно (тот trait
// шире и для strobe не нужен) — дублирование extern-блокa. Контекст
// крейт НЕ создаёт: вызовы идут в текущий контекст интегратора.

pub const GL_PROJECTION: GlEnum = 0x1701;
pub const GL_MODELVIEW: GlEnum = 0x1700;
pub const GL_DEPTH_TEST: GlEnum = 0x0B71;
pub const GL_CULL_FACE: GlEnum = 0x0B44;

#[link(name = "GL")]
extern "C" {
    fn glEnable(cap: GlEnum);
    fn glDisable(cap: GlEnum);
    fn glScissor(x: i32, y: i32, width: i32, height: i32);
    fn glClearColor(r: f32, g: f32, b: f32, a: f32);
    fn glClear(mask: GlEnum);
    fn glViewport(x: i32, y: i32, width: i32, height: i32);
    fn glMatrixMode(mode: GlEnum);
    fn glLoadIdentity();
    fn glOrtho(
        left: f64,
        right: f64,
        bottom: f64,
        top: f64,
        z_near: f64,
        z_far: f64,
    );
    fn glDepthMask(flag: u8); // GLboolean
    fn glColor4f(r: f32, g: f32, b: f32, a: f32);
    fn glLoadMatrixf(m: *const f32);
    fn glGetError() -> GlEnum;
}

/// Одна GL-команда, записанная [`RealStrobePlatform`] (в обоих режимах —
/// как зеркальный лог; в Recording-режиме это всё, что происходит).
#[derive(Debug, Clone, PartialEq)]
pub enum StrobeGlCommand {
    Enable(GlEnum),
    Disable(GlEnum),
    Scissor(i32, i32, i32, i32),
    ClearColor(f32, f32, f32, f32),
    Clear(GlEnum),
    Viewport(i32, i32, i32, i32),
    MatrixMode(GlEnum),
    LoadIdentity,
    LoadMatrixf([f32; 16]),
    Ortho(f64, f64, f64, f64, f64, f64),
    DepthMask(bool),
    Color4f(f32, f32, f32, f32),
}

/// Real — вызовы уходят в libGL (нужен текущий GL-контекст);
/// Recording — только запись в `gl_commands` (тесты без контекста).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrobeGlMode {
    Real,
    Recording,
}

fn identity16() -> [f32; 16] {
    let mut m = [0.0f32; 16];
    m[0] = 1.0;
    m[5] = 1.0;
    m[10] = 1.0;
    m[15] = 1.0;
    m
}

/// Реальная платформа strobe. Состояние движка интегратор синкает полями
/// (`in_console`, `in_menu`, …) / cvar-store'ом до вызовов `tick` /
/// `draw_debug_info` — как глобалки в C. `double_time` — монотонный
/// `Instant` с момента создания (или `now_override` для детерминизма).
#[derive(Debug)]
pub struct RealStrobePlatform {
    start: Instant,
    /// Если задан — `double_time` возвращает его (детерминированные тесты).
    pub now_override: Option<f64>,
    pub in_console: bool,
    pub in_menu: bool,
    /// `cls.state == ca_active`.
    pub cls_active_state: bool,
    pub cl_background_state: bool,
    pub con_rect_value: ConRect,
    /// Моноширинная метрика шрифта для `Con_DrawStringLen` (C берёт
    /// `charWidths[c]` настоящего шрифта; здесь — настраиваемая ширина).
    pub char_width: i32,
    pub char_height: i32,
    /// Cvar-store: `cvar_get` создаёт с дефолтом, `cvar_set` перезаписывает,
    /// геттеры парсят отсюда, фолбэк — C-дефолты движка (см. impl).
    pub cvars: HashMap<String, String>,
    /// Описания cvar'ов из `cvar_get` (для инспекции интегратором).
    pub cvar_descriptions: HashMap<String, String>,
    /// Флаги `cvar_get` по имени (как в Cvar_Get).
    pub cvar_flags: HashMap<String, u32>,
    pub warnings: Vec<String>,
    /// NEEDS(font): настоящая отрисовка глифов (`Con_DrawCharacter`,
    /// console.c/gl_draw.c, атлас шрифта) — снаружи этого файла; здесь
    /// каждый вызов честно записывается сюда (позиции и текст реальны,
    /// метрика `con_draw_string_len` — настоящий алгоритм).
    pub drawn_strings: Vec<(i32, i32, String, Rgba)>,
    /// `glState.in2DMode` + размеры `glState.width/height`.
    pub in_2d_mode: bool,
    pub viewport_width: i32,
    pub viewport_height: i32,
    /// `RI.projectionMatrix` / `RI.worldviewMatrix` для `R_Set2DMode(false)`.
    pub projection_matrix: [f32; 16],
    pub worldview_matrix: [f32; 16],
    pub gl_mode: StrobeGlMode,
    pub gl_commands: Vec<StrobeGlCommand>,
    pub clear_color_value: [f32; 4],
    pub scissor_value: [i32; 4],
}

impl Default for RealStrobePlatform {
    fn default() -> Self {
        Self::new()
    }
}

impl RealStrobePlatform {
    /// Режим Real: GL-вызовы идут в libGL текущий контекст интегратора.
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            now_override: None,
            in_console: false,
            in_menu: false,
            cls_active_state: true,
            cl_background_state: false,
            con_rect_value: ConRect::default(),
            char_width: 8,
            char_height: 16,
            cvars: HashMap::new(),
            cvar_descriptions: HashMap::new(),
            cvar_flags: HashMap::new(),
            warnings: Vec::new(),
            drawn_strings: Vec::new(),
            in_2d_mode: false,
            viewport_width: 640,
            viewport_height: 480,
            projection_matrix: identity16(),
            worldview_matrix: identity16(),
            gl_mode: StrobeGlMode::Real,
            gl_commands: Vec::new(),
            clear_color_value: [0.0; 4],
            scissor_value: [0; 4],
        }
    }

    /// Режим Recording: libGL не вызывается, команды только пишутся.
    pub fn recording() -> Self {
        Self {
            gl_mode: StrobeGlMode::Recording,
            ..Self::new()
        }
    }

    /// Задать детерминированное «текущее время» для `double_time`.
    pub fn set_now(&mut self, now: f64) {
        self.now_override = Some(now);
    }

    /// `glGetError()` текущего контекста (0 = GL_NO_ERROR).
    pub fn get_error(&self) -> GlEnum {
        unsafe { glGetError() }
    }

    fn cvar_int(&self, name: &str, fallback: i32) -> i32 {
        match self.cvars.get(name) {
            Some(v) => v.trim().parse::<f64>().map(|f| f as i32).unwrap_or(0),
            None => fallback,
        }
    }

    fn is_real(&self) -> bool {
        self.gl_mode == StrobeGlMode::Real
    }

    fn gl_viewport(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.gl_commands.push(StrobeGlCommand::Viewport(x, y, w, h));
        if self.is_real() {
            unsafe { glViewport(x, y, w, h) }
        }
    }
    fn gl_matrix_mode(&mut self, mode: GlEnum) {
        self.gl_commands.push(StrobeGlCommand::MatrixMode(mode));
        if self.is_real() {
            unsafe { glMatrixMode(mode) }
        }
    }
    fn gl_load_identity(&mut self) {
        self.gl_commands.push(StrobeGlCommand::LoadIdentity);
        if self.is_real() {
            unsafe { glLoadIdentity() }
        }
    }
    fn gl_load_matrixf(&mut self, m: &[f32; 16]) {
        self.gl_commands.push(StrobeGlCommand::LoadMatrixf(*m));
        if self.is_real() {
            unsafe { glLoadMatrixf(m.as_ptr()) }
        }
    }
    fn gl_ortho(&mut self, l: f64, r: f64, b: f64, t: f64, zn: f64, zf: f64) {
        self.gl_commands
            .push(StrobeGlCommand::Ortho(l, r, b, t, zn, zf));
        if self.is_real() {
            unsafe { glOrtho(l, r, b, t, zn, zf) }
        }
    }
    fn gl_depth_mask(&mut self, flag: bool) {
        self.gl_commands.push(StrobeGlCommand::DepthMask(flag));
        if self.is_real() {
            unsafe { glDepthMask(flag as u8) }
        }
    }
    fn gl_color4f(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.gl_commands.push(StrobeGlCommand::Color4f(r, g, b, a));
        if self.is_real() {
            unsafe { glColor4f(r, g, b, a) }
        }
    }
}

impl StrobePlatform for RealStrobePlatform {
    fn double_time(&mut self) -> f64 {
        match self.now_override {
            Some(now) => now,
            None => self.start.elapsed().as_secs_f64(),
        }
    }
    fn is_in_console(&self) -> bool {
        self.in_console
    }
    fn is_in_menu(&self) -> bool {
        self.in_menu
    }
    fn vid_fullscreen(&self) -> i32 {
        self.cvar_int("vid_fullscreen", 0)
    }
    fn gl_swap_interval(&self) -> i32 {
        // движок: Cvar_Get("gl_swapInterval", "0", ...) (vid_common.c)
        self.cvar_int("gl_swapInterval", 0)
    }
    fn r_strobe(&self) -> i32 {
        self.cvar_int("r_strobe", 0)
    }
    fn r_strobe_swapinterval(&self) -> i32 {
        self.cvar_int("r_strobe_swapinterval", 0)
    }
    fn r_strobe_debug(&self) -> i32 {
        self.cvar_int("r_strobe_debug", 0)
    }
    fn r_strobe_cooldown(&self) -> i32 {
        self.cvar_int("r_strobe_cooldown", 3)
    }
    fn cl_showfps(&self) -> i32 {
        // движок: Cvar_Get("cl_showfps", "1", ...) (cl_main.c)
        self.cvar_int("cl_showfps", 1)
    }
    fn scr_width(&self) -> i32 {
        // движок: scr_width = Cvar_Get("width", "640", ...) (console.c)
        self.cvar_int("width", 640)
    }
    fn cls_active(&self) -> bool {
        self.cls_active_state
    }
    fn cl_background(&self) -> bool {
        self.cl_background_state
    }
    fn con_rect(&self) -> ConRect {
        self.con_rect_value
    }
    fn enable(&mut self, cap: GlEnum) {
        self.gl_commands.push(StrobeGlCommand::Enable(cap));
        if self.is_real() {
            unsafe { glEnable(cap) }
        }
    }
    fn disable(&mut self, cap: GlEnum) {
        self.gl_commands.push(StrobeGlCommand::Disable(cap));
        if self.is_real() {
            unsafe { glDisable(cap) }
        }
    }
    fn scissor(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.scissor_value = [x, y, width, height];
        self.gl_commands
            .push(StrobeGlCommand::Scissor(x, y, width, height));
        if self.is_real() {
            unsafe { glScissor(x, y, width, height) }
        }
    }
    fn clear_color(&mut self, r: f32, g: f32, b: f32, a: f32) {
        self.clear_color_value = [r, g, b, a];
        self.gl_commands
            .push(StrobeGlCommand::ClearColor(r, g, b, a));
        if self.is_real() {
            unsafe { glClearColor(r, g, b, a) }
        }
    }
    fn clear(&mut self, mask: GlEnum) {
        self.gl_commands.push(StrobeGlCommand::Clear(mask));
        if self.is_real() {
            unsafe { glClear(mask) }
        }
    }
    /// `R_Set2DMode` (gl_draw.c:244): последовательность GL 1-в-1; кэш —
    /// повторное `true` при уже установленном 2D-режиме есть no-op.
    /// `GL_Cull(0)` из оригинала раскрыт в `glDisable(GL_CULL_FACE)`.
    fn set_2d_mode(&mut self, enable: bool) {
        if enable {
            if self.in_2d_mode {
                return;
            }
            let (w, h) = (self.viewport_width, self.viewport_height);
            self.gl_viewport(0, 0, w, h);
            self.gl_matrix_mode(GL_PROJECTION);
            self.gl_load_identity();
            self.gl_ortho(0.0, w as f64, h as f64, 0.0, -99999.0, 99999.0);
            self.gl_matrix_mode(GL_MODELVIEW);
            self.gl_load_identity();
            self.disable(GL_CULL_FACE);
            self.gl_depth_mask(false);
            self.disable(GL_DEPTH_TEST);
            self.gl_color4f(1.0, 1.0, 1.0, 1.0);
            self.in_2d_mode = true;
        } else {
            self.gl_depth_mask(true);
            self.enable(GL_DEPTH_TEST);
            self.in_2d_mode = false;
            let proj = self.projection_matrix;
            let world = self.worldview_matrix;
            self.gl_matrix_mode(GL_PROJECTION);
            self.gl_load_matrixf(&proj);
            self.gl_matrix_mode(GL_MODELVIEW);
            self.gl_load_matrixf(&world);
        }
    }
    fn cvar_get(&mut self, name: &str, default_value: &str, flags: u32, description: &str) {
        // Cvar_Get: создаёт с дефолтом, если ещё нет; существующее не трогает.
        self.cvars.entry(name.to_string()).or_insert_with(|| default_value.to_string());
        self.cvar_descriptions.insert(name.to_string(), description.to_string());
        self.cvar_flags.insert(name.to_string(), flags);
    }
    fn cvar_set(&mut self, name: &str, value: &str) {
        self.cvars.insert(name.to_string(), value.to_string());
    }
    fn msg_dev_warn(&mut self, message: &str) {
        self.warnings.push(message.to_string());
        eprint!("{message}");
    }
    /// Алгоритм `Con_DrawStringLen` (console.c:710): `^<digit>` — цвет,
    /// не рисуется; `\n` сбрасывает текущую длину; возвращается максимум
    /// по строкам. Ширины — моноширинные (`char_width`/`char_height`).
    fn con_draw_string_len(&mut self, text: &str) -> (i32, i32) {
        let height = self.char_height;
        let chars: Vec<char> = text.chars().collect();
        let mut cur_length = 0i32;
        let mut length = 0i32;
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if c == '^' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
                i += 2;
                continue;
            }
            if c == '\n' {
                i += 1;
                cur_length = 0;
                continue;
            }
            cur_length += self.char_width;
            i += 1;
            if cur_length > length {
                length = cur_length;
            }
        }
        (length, height)
    }
    fn con_draw_string(&mut self, x: i32, y: i32, text: &str, color: Rgba) {
        // NEEDS(font): глиф-рендер Con_DrawCharacter живёт в console.c —
        // вне этого батча; вызов записывается с реальными координатами.
        self.drawn_strings.push((x, y, text.to_string(), color));
    }
}

// =====================================================================
// Strobe (строки 35-51) + C-статики остальных функций
// =====================================================================

#[derive(Debug, Clone)]
pub struct Strobe {
    // --- поля C-struct Strobe (строки 37-50) ---
    /// Cooldown trigger status
    pub cd_triggered: bool,
    pub frame_state: FrameState,
    /// Frame counter
    pub f_counter: i32,
    /// Positive phase counters
    pub p_counter: i32,
    pub p_n_counter: i32,
    pub p_b_counter: i32,
    /// Negative phase counters
    pub n_counter: i32,
    pub n_n_counter: i32,
    pub n_b_counter: i32,
    pub strobe_interval: i32,
    pub swap_interval: i32,
    pub elapsed_time: f64,
    pub deviation: f64,
    /// Cooldown timer
    pub cd_timer: f64,
    pub initial_time: f64,

    // --- C function-local statics (НЕ трогает _reset/memset) ---
    /// `_currentFPS`: `static double oldTime`
    pub fps_old_time: f64,
    /// `_currentFPS`: `static int mark`
    pub fps_mark: i32,
    /// `_currentFPS`: `static double oldVal`
    pub fps_old_val: f64,
    /// `_processFrame`: `static qboolean phase`
    pub process_phase: bool,
    /// `_generateDebugInfo`: `static int positiveNormal` и т.д.
    pub debug_prev_positive_normal: i32,
    pub debug_prev_positive_black: i32,
    pub debug_prev_negative_normal: i32,
    pub debug_prev_negative_black: i32,
    /// `R_Strobe_Tick`: `static int frameSnapshot`
    pub tick_frame_snapshot: i32,
    /// `R_Strobe_Tick`: `static double recentTime2`
    pub tick_recent_time2: f64,
    /// `R_Strobe_Tick`: `static double recentTime`
    pub tick_recent_time: f64,
    /// `R_Strobe_Tick`: `static double deltaArray[DEVIATION_SIZE]`
    pub tick_delta_array: [f64; DEVIATION_SIZE],
    /// `R_Strobe_DrawDebugInfo`: `static double oldTime`
    pub draw_old_time: f64,
    /// `R_Strobe_DrawDebugInfo`: `static int offsetX`
    pub draw_offset_x: i32,
    /// `R_Strobe_DrawDebugInfo`: `static char debugStr[2048]`
    pub draw_debug_str: String,
}

impl Default for Strobe {
    /// Нулевая инициализация, как C `static Strobe strobe;` до `R_Strobe_Init`.
    fn default() -> Self {
        Self {
            cd_triggered: false,
            frame_state: FrameState(0),
            f_counter: 0,
            p_counter: 0,
            p_n_counter: 0,
            p_b_counter: 0,
            n_counter: 0,
            n_n_counter: 0,
            n_b_counter: 0,
            strobe_interval: 0,
            swap_interval: 0,
            elapsed_time: 0.0,
            deviation: 0.0,
            cd_timer: 0.0,
            initial_time: 0.0,
            fps_old_time: 0.0,
            fps_mark: 0,
            fps_old_val: 0.0,
            process_phase: false,
            debug_prev_positive_normal: 0,
            debug_prev_positive_black: 0,
            debug_prev_negative_normal: 0,
            debug_prev_negative_black: 0,
            tick_frame_snapshot: 0,
            tick_recent_time2: 0.0,
            tick_recent_time: 0.0,
            tick_delta_array: [0.0; DEVIATION_SIZE],
            draw_old_time: 0.0,
            draw_offset_x: 0,
            draw_debug_str: String::new(),
        }
    }
}

impl Strobe {
    pub fn new() -> Self {
        Self::default()
    }

    /// C `_reset` (строки 620-625): memset только core-полей
    /// `Strobe` + `frameState = PHASE_POSITIVE|FRAME_RENDER` +
    /// `initialTime = Sys_DoubleTime()` (здесь — аргумент `now`).
    /// Function-local statics _currentFPS/_processFrame/Tick/Draw
    /// в оригинале memset не затрагивает — они сохраняются и здесь.
    pub fn reset_core(&mut self, now: f64) {
        self.cd_triggered = false;
        self.frame_state = FrameState(0);
        self.f_counter = 0;
        self.p_counter = 0;
        self.p_n_counter = 0;
        self.p_b_counter = 0;
        self.n_counter = 0;
        self.n_n_counter = 0;
        self.n_b_counter = 0;
        self.strobe_interval = 0;
        self.swap_interval = 0;
        self.elapsed_time = 0.0;
        self.deviation = 0.0;
        self.cd_timer = 0.0;
        self.initial_time = now;

        self.frame_state = PHASE_POSITIVE | FRAME_RENDER;
        self.initial_time = now;
    }

    // --- _checkState и обёртки (строки 107-128) ---

    /// C `__checkState(i)`: `frameState & i`.
    pub fn check_state(&self, i: FrameState) -> bool {
        self.frame_state.contains(i)
    }
    /// C `_isPhaseInverted`.
    pub fn is_phase_inverted(&self) -> bool {
        self.check_state(PHASE_INVERTED)
    }
    /// C `_isNormal`.
    pub fn is_normal(&self) -> bool {
        self.check_state(FRAME_RENDER)
    }
    /// C `_isPositive`.
    pub fn is_positive(&self) -> bool {
        self.check_state(PHASE_POSITIVE)
    }

    /// C `_cooldown` (строки 94-105): `cooldown` — `r_strobe_cooldown->integer`.
    /// При `cdTimer > 0` возвращает `abs(cooldown) - cdTimer`, иначе сам cvar как есть.
    pub fn cooldown(&self, cooldown_cvar: i32) -> f64 {
        if self.cd_timer > 0.0 {
            abs_i32(cooldown_cvar) as f64 - self.cd_timer
        } else {
            cooldown_cvar as f64
        }
    }

    /// C `_standardDeviation(data, n)` (строки 55-71): популяционный stddev.
    /// Пустой срез -> NaN, как деление на 0 в C.
    pub fn standard_deviation(data: &[f64]) -> f64 {
        let n = data.len() as f64;
        let mut mean = 0.0f64;
        for &v in data {
            mean += v;
        }
        mean /= n;
        let mut sum_deviation = 0.0f64;
        for &v in data {
            sum_deviation += (v - mean) * (v - mean);
        }
        (sum_deviation / n).sqrt()
    }

    pub fn geometric_mean(x: f64, y: f64) -> f64 {
        (x * y).abs().sqrt()
    }

    pub fn arithmetic_mean(x: f64, y: f64) -> f64 {
        (x + y) / 2.0
    }

    // --- FPS (строки 130-179) ---

    /// C `_currentFPS` (строки 130-157); `now` — `Sys_DoubleTime()`.
    /// Статики оригинала живут в `fps_old_time/mark/old_val`.
    /// Обратите внимание: `oldVal` пишется ДО клампа `val < 0`.
    pub fn current_fps(&mut self, now: f64) -> f64 {
        let cur_time = now;
        let diff = cur_time - self.fps_old_time;
        let val: f64;
        if diff > 0.5 {
            val = (self.f_counter - self.fps_mark) as f64 / diff;
            self.fps_old_time = cur_time;
            self.fps_mark = self.f_counter;
        } else {
            val = self.fps_old_val;
        }
        self.fps_old_val = val;
        let mut val = val;
        if val < 0.0 {
            val = 0.0;
        }
        val
    }

    /// C `_effectiveFPS` (строки 159-179).
    pub fn effective_fps(&mut self, now: f64) -> f64 {
        let mut strobe_interval = self.strobe_interval;
        if strobe_interval > 0 {
            self.current_fps(now) / (strobe_interval + 1) as f64
        } else if strobe_interval < 0 {
            strobe_interval = abs_i32(strobe_interval);
            (self.current_fps(now) * strobe_interval as f64) / (strobe_interval + 1) as f64
        } else {
            0.0
        }
    }

    // --- PWM-метрики (строки 287-344) ---

    /// C `_frequency`: `1 / ((1/fps) * (abs(interval)+1))`.
    pub fn frequency(&mut self, now: f64) -> f64 {
        let fps = self.current_fps(now);
        1.0 / ((1.0 / fps) * (abs_i32(self.strobe_interval) + 1) as f64)
    }

    /// C `_dutyCycle`: `((1/(abs+1)) * 100) * (interval < 0 ? -interval : 1)`.
    pub fn duty_cycle(&self) -> f64 {
        let strobe_interval = self.strobe_interval;
        ((1.0 / (abs_i32(strobe_interval) + 1) as f64) * 100.0)
            * (if strobe_interval < 0 {
                strobe_interval.wrapping_neg()
            } else {
                1
            }) as f64
    }

    /// C `_positivePhaseShift`.
    pub fn positive_phase_shift(&mut self, now: f64) -> f64 {
        if self.is_phase_inverted() {
            (1.0 / self.current_fps(now)) * 1000.0
        } else {
            0.0
        }
    }

    /// C `_negativePhaseShift`: `abs(interval) * positivePhaseShift`.
    pub fn negative_phase_shift(&mut self, now: f64) -> f64 {
        let p = self.positive_phase_shift(now);
        abs_i32(self.strobe_interval) as f64 * p
    }

    /// C `_period`: `1 / frequency * 1000`.
    pub fn period(&mut self, now: f64) -> f64 {
        1.0 / self.frequency(now) * 1000.0
    }

    // --- Brightness reduction (строки 326-349) ---

    /// C `_actualBrightnessReduction`: `lossCalculator(fps, efps)`.
    pub fn actual_brightness_reduction(&mut self, now: f64) -> f64 {
        let cur = self.current_fps(now);
        let eff = self.effective_fps(now);
        loss_calculator(cur, eff)
    }

    pub fn logarithmic_brightness_reduction(&mut self, base: f64, now: f64) -> f64 {
        let cur = self.current_fps(now);
        let eff = self.effective_fps(now);
        loss_calculator(base.ln(), (base * eff / cur).ln())
    }

    pub fn square_brightness_reduction(&mut self, base: f64, now: f64) -> f64 {
        let cur = self.current_fps(now);
        let eff = self.effective_fps(now);
        loss_calculator(base.sqrt(), (base * eff / cur).sqrt())
    }

    pub fn cube_brightness_reduction(&mut self, base: f64, now: f64) -> f64 {
        let cur = self.current_fps(now);
        let eff = self.effective_fps(now);
        loss_calculator(base.cbrt(), (base * eff / cur).cbrt())
    }

    /// C `_otherBrightnessReduction(base, reductionFunction)`.
    pub fn other_brightness_reduction(
        &mut self,
        base: f64,
        reduction_function: fn(f64) -> f64,
        now: f64,
    ) -> f64 {
        let cur = self.current_fps(now);
        let eff = self.effective_fps(now);
        loss_calculator(
            reduction_function(base),
            reduction_function(base * eff / cur),
        )
    }

    // --- Badness (строки 351-412) ---

    /// C `_badness_reduced` (строки 351-383).
    pub fn badness_reduced(&mut self, pwm_involved: bool, now: f64) -> f64 {
        let diff_p_nb = self.p_n_counter - self.p_b_counter;
        let diff_n_nb = self.n_n_counter - self.n_b_counter;
        let mut diff_p = 0.0f64;
        let mut diff_n = 0.0f64;
        if self.p_counter != 0 {
            diff_p = abs_i32(diff_p_nb) as f64 * 100.0 / self.p_counter as f64;
        }
        if self.n_counter != 0 {
            diff_n = abs_i32(diff_n_nb) as f64 * 100.0 / self.n_counter as f64;
        }
        if diff_p_nb < 0 {
            diff_p = -diff_p;
        }
        if diff_n_nb < 0 {
            diff_n = -diff_n;
        }
        let mut diff = (diff_p - diff_n).abs();
        if diff < 0.0 {
            diff = 0.0;
        } else if diff > 200.0 {
            diff = 200.0;
        }
        let badness = -((200.0 - diff) / diff).ln();
        if pwm_involved {
            badness * self.period(now)
        } else {
            badness
        }
    }

    /// C `_badness` (строки 385-412).
    pub fn badness(&mut self, pwm_involved: bool, now: f64) -> f64 {
        let diff_p_nb = self.p_n_counter - self.p_b_counter;
        let diff_n_nb = self.n_n_counter - self.n_b_counter;
        let mut diff_p = 0.0f64;
        let mut diff_n = 0.0f64;
        if self.p_counter != 0 {
            diff_p = abs_i32(diff_p_nb) as f64 * 100.0 / self.p_counter as f64;
        }
        if self.n_counter != 0 {
            diff_n = abs_i32(diff_n_nb) as f64 * 100.0 / self.n_counter as f64;
        }
        let mut absolute_difference = (diff_p - diff_n).abs();
        if absolute_difference > 100.0 {
            absolute_difference = 100.0;
        }
        let badness = -((absolute_difference
            + Self::geometric_mean(100.0 - diff_p, 100.0 - diff_n))
            / (absolute_difference + Self::geometric_mean(diff_p, diff_n)))
            .ln();
        if pwm_involved {
            badness * self.period(now)
        } else {
            badness
        }
    }

    // --- Frame counters (строки 414-453) ---

    /// C `_frameCount(type)`.
    pub fn frame_count(&self, count_type: CountType) -> i32 {
        match count_type {
            CountType::PositiveFrame => self.p_counter,
            CountType::PositiveNormalFrame => self.p_n_counter,
            CountType::PositiveBlackFrame => self.p_b_counter,
            CountType::NegativeFrame => self.n_counter,
            CountType::NegativeNormalFrame => self.n_n_counter,
            CountType::NegativeBlackFrame => self.n_b_counter,
            CountType::TotalFrame => self.f_counter,
        }
    }

    // --- Diff bar (строки 181-285) ---

    /// C `_generateDiffBar(dst, size, type)`; возвращает строку.
    /// `type`: 0 = positive, 1 = negative, 2 = difference of difference,
    /// прочие — diff остаётся 0 (C `default`).
    /// Деление в C целочисленное (round() вокруг уже усечённого результата).
    pub fn generate_diff_bar(&self, size: usize, bar_type: i32) -> String {
        let mut diff_nb = 0i32;
        let mut diff = 0i32;
        match bar_type {
            0 => {
                diff_nb = self.p_n_counter - self.p_b_counter;
                if self.p_counter != 0 {
                    let diff = ((abs_i32(diff_nb) * 100 / self.p_counter) as f64).round() as i32;
                    // round уже применён; положить обратно через локальную переменную ниже
                    return truncate_like_snprintf(
                        self.render_diff_bar(diff, diff_nb, bar_type, true),
                        size,
                    );
                }
            }
            1 => {
                diff_nb = self.n_n_counter - self.n_b_counter;
                if self.n_counter != 0 {
                    let d = ((abs_i32(diff_nb) * 100 / self.n_counter) as f64).round() as i32;
                    return truncate_like_snprintf(
                        self.render_diff_bar(d, diff_nb, bar_type, true),
                        size,
                    );
                }
            }
            2 => {
                if self.n_counter != 0 && self.p_counter != 0 {
                    let a = (self.p_n_counter - self.p_b_counter) * 100 / self.p_counter;
                    let b = (self.n_n_counter - self.n_b_counter) * 100 / self.n_counter;
                    diff = abs_i32(a - b);
                }
            }
            _ => {}
        }
        let neg = diff_nb < 0;
        truncate_like_snprintf(self.render_diff_bar(diff, diff_nb, bar_type, neg), size)
    }

    fn render_diff_bar(&self, diff: i32, _diff_nb: i32, bar_type: i32, neg: bool) -> String {
        let mut out = String::from("^3[");
        for bar_counter in 0i32..=20 {
            if bar_counter == 10 {
                out.push('O');
            } else if bar_counter < 10 {
                if bar_type == 2 {
                    if 100 - (bar_counter * 11) <= diff / 2 {
                        out.push_str("^4=^3");
                    } else {
                        out.push_str("^3=");
                    }
                } else if neg {
                    if 100 - (bar_counter * 11) <= diff {
                        out.push_str("^4=^3");
                    } else {
                        out.push_str("^3=");
                    }
                } else {
                    out.push_str("^3=");
                }
            } else {
                // bar_counter > 10
                if bar_type == 2 {
                    if ((bar_counter - 11) * 11) >= diff / 2 {
                        out.push_str("^3=");
                    } else {
                        out.push_str("^4=^3");
                    }
                } else if neg {
                    out.push_str("^3=");
                } else if ((bar_counter - 11) * 11) >= diff {
                    out.push_str("^3=");
                } else {
                    out.push_str("^4=^3");
                }
            }
        }
        out.push(']');
        out
    }

    // --- Debug info (строки 455-572) ---

    /// C `_generateDebugInfo(dst, size)`; `cooldown_cvar` —
    /// `r_strobe_cooldown->integer`, `now` — `Sys_DoubleTime()`.
    /// Обновляет prev-счётчики (C `static`) в конце, как оригинал.
    pub fn generate_debug_info(&mut self, size: usize, cooldown_cvar: i32, now: f64) -> String {
        let diff_p_nb = self.p_n_counter - self.p_b_counter;
        let diff_n_nb = self.n_n_counter - self.n_b_counter;
        let mut diff_p = 0.0f64;
        let mut diff_n = 0.0f64;
        if self.p_counter != 0 {
            diff_p = diff_p_nb as f64 * 100.0 / self.p_counter as f64;
        }
        if self.n_counter != 0 {
            diff_n = diff_n_nb as f64 * 100.0 / self.n_counter as f64;
        }
        let diff_t = (diff_p - diff_n).abs();
        diff_p = diff_p.abs();
        diff_n = diff_n.abs();

        let diff_bar_p = self.generate_diff_bar(128, 0);
        let diff_bar_n = self.generate_diff_bar(128, 1);
        let diff_bar_t = self.generate_diff_bar(128, 2);

        let n_positive_normal = self.frame_count(CountType::PositiveNormalFrame);
        let n_positive_black = self.frame_count(CountType::PositiveBlackFrame);
        let n_negative_normal = self.frame_count(CountType::NegativeNormalFrame);
        let n_negative_black = self.frame_count(CountType::NegativeBlackFrame);

        let strobe_method = self.strobe_interval;
        let mut strobemethod = format!(
            "{} {}",
            strobe_method,
            if strobe_method > 0 { "[R" } else { "[B" }
        );
        // C: "%d [R" / "%d [B" — пробел выше уже есть в формате
        strobemethod = format!(
            "{}{}",
            strobe_method,
            if strobe_method > 0 { " [R" } else { " [B" }
        );
        for _ in 1..=abs_i32(strobe_method) {
            strobemethod.push_str(if strobe_method > 0 { " - B" } else { " - R" });
        }
        strobemethod.push(']');

        // Все вызываемые хелперы берут один и тот же `now`:
        // в C повторные _currentFPS() с тем же временем идемпотентны
        // (вторая строка diff==0 -> oldVal), порядок аргументов не важен.
        let cur_fps = self.current_fps(now);
        let eff_fps = self.effective_fps(now);
        let frequency = self.frequency(now);
        let duty_cycle = self.duty_cycle();
        let pos_shift = self.positive_phase_shift(now);
        let neg_shift = self.negative_phase_shift(now);
        let period = self.period(now);
        let actual_red = self.actual_brightness_reduction(now);
        let log_red = self.logarithmic_brightness_reduction(350.0, now);
        let square_red = self.square_brightness_reduction(350.0, now);
        let cube_red = self.cube_brightness_reduction(350.0, now);
        let geom = Self::geometric_mean(diff_p, diff_n);
        let arith_minus_geom = Self::arithmetic_mean(diff_p, diff_n) - geom;
        let badness = self.badness(false, now);
        let badness_pwm = self.badness(true, now);
        let badness_r = self.badness_reduced(false, now);
        let badness_r_pwm = self.badness_reduced(true, now);
        let cooldown = if self.cd_timer >= 0.0 && self.cd_triggered {
            format!(
                "^1 {} secs\n[STROBING DISABLED] ^3",
                c_fixed(self.cooldown(cooldown_cvar), 2)
            )
        } else {
            "0".to_string()
        };

        let pos_normal_line = if n_positive_normal > self.debug_prev_positive_normal {
            format!("^2 |-> Normal Frame Count: {}^7", n_positive_normal)
        } else {
            format!(" |-> Normal Frame Count: {}", n_positive_normal)
        };
        let pos_black_line = if n_positive_black > self.debug_prev_positive_black {
            format!("^2 |-> Black Frame Count: {}^7", n_positive_black)
        } else {
            format!(" |-> Black Frame Count: {}", n_positive_black)
        };
        let neg_normal_line = if n_negative_normal > self.debug_prev_negative_normal {
            format!("^2 |-> Normal Frame Count: {}^7", n_negative_normal)
        } else {
            format!(" |-> Normal Frame Count: {}", n_negative_normal)
        };
        let neg_black_line = if n_negative_black > self.debug_prev_negative_black {
            format!("^2 |-> Black Frame Count: {}^7", n_negative_black)
        } else {
            format!(" |-> Black Frame Count: {}", n_negative_black)
        };

        let is_inverted = if self.is_phase_inverted() { 1 } else { 0 };
        let out = format!(
            "{} FPS\n{} eFPS\n\
Strobe Method: {}\n\
Strobe Phase Swap Interval: {} second(s)\n\
Strobe Cooldown Delay: {} second(s)\n\
Elapsed Time: {} second(s)\n\
isPhaseInverted = {}\n\
Total Frame Count: {}\n\
^7(+) Phase Frame Count: {}\n\
{}\n\
{}\n\
(-) Phase Frame Count: {}\n\
{}\n\
{}\n\
^5=====ANALYSIS=====\n^3\
PWM Simulation:\n\
 |-> Frequency: {} Hz\n\
 |-> Duty Cycle: {}%\n\
 |-> Phase Shift: +{} || -{} millisecond(s)\n\
 |-> Period: {} millisecond(s)\n\
Brightness Reduction:\n\
 |-> [^7LINEAR^3] Actual Reduction: {}%\n\
 |-> [^7LOG^3] Realistic Reduction (350 cd/m2 base): {}%\n\
 |-> [^7SQUARE^3] Realistic Reduction (350 cd/m2 base): {}%\n\
 |-> [^7CUBE^3] Realistic Reduction (350 cd/m2 base): {}%\n\
Difference (+): {} - {}%\n\
Difference (-): {} - {}%\n\
Difference (Total): {} - {} / 200\n\
Geometric Mean: {}\n\
Geometric / Arithmetic Mean Difference: {}\n\
[^7EXPERIMENTAL^3] Badness: {}\n\
[^7EXPERIMENTAL^3] Badness x PWM Period: {}\n\
[^7EXPERIMENTAL^3] Badness (Reduced): {}\n\
[^7EXPERIMENTAL^3] Badness (Reduced) x PWM Period: {}\n\
Stability:\n\
 |-> Standard Deviation: {}\n\
 |-> Cooldown: {}\n\
^5=====ANALYSIS=====\n^3",
            c_fixed(cur_fps, 2),
            c_fixed(eff_fps, 2),
            strobemethod,
            self.swap_interval,
            cooldown_cvar,
            c_fixed(self.elapsed_time, 2),
            is_inverted,
            self.frame_count(CountType::TotalFrame),
            self.frame_count(CountType::PositiveFrame),
            pos_normal_line,
            pos_black_line,
            self.frame_count(CountType::NegativeFrame),
            neg_normal_line,
            neg_black_line,
            c_fixed(frequency, 2),
            c_fixed(duty_cycle, 2),
            c_fixed(pos_shift, 2),
            c_fixed(neg_shift, 2),
            c_fixed(period, 2),
            c_fixed(actual_red, 2),
            c_fixed(log_red, 2),
            c_fixed(square_red, 2),
            c_fixed(cube_red, 2),
            diff_bar_p,
            c_fixed(diff_p, 2),
            diff_bar_n,
            c_fixed(diff_n, 2),
            diff_bar_t,
            c_fixed(diff_t, 2),
            c_fixed(geom, 4),
            c_fixed(arith_minus_geom, 4),
            c_fixed(badness, 4),
            c_fixed(badness_pwm, 4),
            c_fixed(badness_r, 4),
            c_fixed(badness_r_pwm, 4),
            c_fixed(self.deviation, 3),
            cooldown,
        );

        self.debug_prev_positive_normal = n_positive_normal;
        self.debug_prev_positive_black = n_positive_black;
        self.debug_prev_negative_normal = n_negative_normal;
        self.debug_prev_negative_black = n_negative_black;

        truncate_like_snprintf(out, size)
    }

    // --- Black frame / process frame (строки 73-92, 574-618) ---

    /// C `_makeFrameBlack(opacity)` (строки 73-92).
    pub fn make_frame_black<P: StrobePlatform>(&self, platform: &mut P, mut opacity: f32) {
        if opacity < 0.0 || opacity > 1.0 {
            opacity = 1.0;
        }
        if platform.is_in_console() {
            platform.enable(GL_SCISSOR_TEST);
            let rect = platform.con_rect();
            platform.scissor(
                rect.x as i32,
                ((-rect.y) - (rect.h * 1.25)) as i32,
                rect.w as i32,
                rect.h as i32,
            );
            platform.clear_color(0.0, 0.0, 0.0, opacity);
            platform.clear(GL_COLOR_BUFFER_BIT);
            platform.disable(GL_SCISSOR_TEST);
        } else {
            platform.clear_color(0.0, 0.0, 0.0, opacity);
            platform.clear(GL_COLOR_BUFFER_BIT);
        }
    }

    /// C `_processFrame` (строки 574-618).
    pub fn process_frame<P: StrobePlatform>(&mut self, platform: &mut P) {
        let first_inverted = self.process_phase != self.is_phase_inverted()
            && (self.strobe_interval == 1 || self.strobe_interval == -1)
            && !self.cd_triggered;

        if self.cd_triggered {
            self.frame_state = FRAME_RENDER | (self.frame_state & PHASE_POSITIVE);
        }

        if self.is_normal() {
            if self.is_positive() {
                self.p_n_counter += 1;
            } else {
                self.n_n_counter += 1;
            }
            if !first_inverted {
                platform.set_2d_mode(false);
            }
        } else {
            if self.is_positive() {
                self.p_b_counter += 1;
            } else {
                self.n_b_counter += 1;
            }
            if !first_inverted {
                self.make_frame_black(platform, 1.0);
            }
        }

        if first_inverted {
            platform.set_2d_mode(false);
            self.make_frame_black(platform, 0.25);
        }

        self.process_phase = self.is_phase_inverted();
        self.f_counter += 1;
    }

    // --- Tick (строки 680-846) ---

    /// C `R_Strobe_Tick` (строки 680-846), включая рекурсию при смене
    /// интервала и продолжение outer-вызова после inner (как в C).
    pub fn tick<P: StrobePlatform>(&mut self, platform: &mut P) {
        let current_time = platform.double_time();

        if platform.is_in_menu() || (platform.vid_fullscreen() == 0 && platform.is_in_console()) {
            platform.set_2d_mode(false);
            return;
        }

        let delta2 = current_time - self.tick_recent_time2;
        self.tick_recent_time2 = current_time;
        self.elapsed_time = current_time - self.initial_time;

        if self.cd_timer >= 0.0 && delta2 > 0.0 {
            self.cd_timer += delta2;
        }
        if self.f_counter - self.tick_frame_snapshot == 1 {
            // C: deltaArray[fCounter % ARRAYSIZE]; отрицательный индекс
            // там UB — здесь rem_euclid (для fCounter >= 0 идентично).
            let idx = self.f_counter.rem_euclid(DEVIATION_SIZE as i32) as usize;
            let fps = self.current_fps(current_time);
            self.tick_delta_array[idx] = fps;
            self.deviation = Self::standard_deviation(&self.tick_delta_array);
        }
        self.tick_frame_snapshot = self.f_counter;

        let cooldown_cvar = platform.r_strobe_cooldown();
        if cooldown_cvar > 0 {
            if self.cd_timer > abs_i32(cooldown_cvar) as f64 && self.cd_triggered {
                self.cd_triggered = false;
                self.cd_timer = -1.0;
            }
            if self.f_counter > DEVIATION_SIZE as i32 {
                if self.deviation > DEVIATION_LIMIT {
                    self.cd_triggered = true;
                    self.cd_timer = 0.0;
                }
            }
        } else {
            self.cd_triggered = false;
        }

        if ((self.strobe_interval != platform.r_strobe() && self.strobe_interval != 0)
            || self.f_counter == i32::MAX)
        {
            let reset_time = platform.double_time();
            self.reset_core(reset_time);
            // C: рекурсивный R_Strobe_Tick(); затем outer ПРОДОЛЖАЕТСЯ ниже.
            self.tick(platform);
        }

        self.strobe_interval = platform.r_strobe();
        self.swap_interval = platform.r_strobe_swapinterval();

        if self.strobe_interval == 0
            || ((platform.gl_swap_interval() == 0) && self.strobe_interval != 0)
            || self.strobe_interval > 25
            || self.strobe_interval < -25
        {
            if platform.gl_swap_interval() == 0 {
                platform.msg_dev_warn(
                    "Strobing requires V-SYNC enabled! (gl_swapInterval != 0) \n",
                );
            }
            if self.strobe_interval != 0 {
                platform.cvar_set("r_strobe", "0");
            }
            platform.set_2d_mode(false);
            return;
        }

        if self.f_counter % 2 == 0 {
            self.p_counter += 1;
            self.frame_state |= PHASE_POSITIVE;
        } else {
            self.n_counter += 1;
            self.frame_state &= !PHASE_POSITIVE;
        }

        if self.swap_interval < 0 {
            self.swap_interval = abs_i32(self.swap_interval);
        }

        if self.swap_interval != 0 && self.strobe_interval % 2 != 0 {
            let delta = current_time - self.tick_recent_time;
            if delta >= self.swap_interval as f64
                && delta < (2 * self.swap_interval) as f64
            {
                self.frame_state |= PHASE_INVERTED;
            } else if delta < self.swap_interval as f64 {
                self.frame_state &= !PHASE_INVERTED;
            } else {
                self.tick_recent_time = current_time;
            }
        }

        let abs_interval = abs_i32(self.strobe_interval);
        let key = self.frame_state & (PHASE_POSITIVE | PHASE_INVERTED);
        // C switch (строки 798-840): case-метки — выражения
        // PHASE_POSITIVE & ~PHASE_INVERTED (= PHASE_POSITIVE) и т.п.
        if key == (PHASE_POSITIVE | PHASE_INVERTED) {
            if abs_interval % 2 == 0 {
                self.frame_state = if (self.p_counter - 1) % (abs_interval + 1)
                    == abs_interval / 2
                {
                    self.frame_state | FRAME_RENDER
                } else {
                    self.frame_state & !FRAME_RENDER
                };
            } else {
                self.frame_state &= !FRAME_RENDER;
            }
        } else if key == PHASE_POSITIVE {
            if abs_interval % 2 == 0 {
                self.frame_state = if (self.p_counter - 1) % (abs_interval + 1) == 0 {
                    self.frame_state | FRAME_RENDER
                } else {
                    self.frame_state & !FRAME_RENDER
                };
            } else if abs_interval == 1 {
                self.frame_state |= FRAME_RENDER;
            } else {
                self.frame_state = if (self.p_counter - 1) % ((abs_interval + 1) / 2) == 0 {
                    self.frame_state | FRAME_RENDER
                } else {
                    self.frame_state & !FRAME_RENDER
                };
            }
        } else if key == PHASE_INVERTED {
            if abs_interval % 2 == 0 {
                self.frame_state = if (self.n_counter - 1) % (abs_interval + 1) == 0 {
                    self.frame_state | FRAME_RENDER
                } else {
                    self.frame_state & !FRAME_RENDER
                };
            } else if abs_interval == 1 {
                self.frame_state |= FRAME_RENDER;
            } else {
                self.frame_state = if (self.n_counter - 1) % ((abs_interval + 1) / 2) == 0 {
                    self.frame_state | FRAME_RENDER
                } else {
                    self.frame_state & !FRAME_RENDER
                };
            }
        } else if key == FrameState(0) {
            if abs_interval % 2 == 0 {
                self.frame_state = if (self.n_counter - 1) % (abs_interval + 1)
                    == abs_interval / 2
                {
                    self.frame_state | FRAME_RENDER
                } else {
                    self.frame_state & !FRAME_RENDER
                };
            } else {
                self.frame_state &= !FRAME_RENDER;
            }
        } else {
            self.frame_state = PHASE_POSITIVE | FRAME_RENDER;
        }

        if self.strobe_interval < 0 {
            self.frame_state ^= FRAME_RENDER;
        }

        self.process_frame(platform);
    }

    // --- Draw debug info (строки 627-678) ---

    /// C `R_Strobe_DrawDebugInfo` (строки 627-678).
    pub fn draw_debug_info<P: StrobePlatform>(&mut self, platform: &mut P) {
        let cur_time = platform.double_time();

        if platform.r_strobe() == 0 {
            return;
        }
        if !platform.cls_active() {
            return;
        }
        if (platform.r_strobe_debug() == 0 && platform.cl_showfps() == 0)
            || platform.cl_background()
        {
            return;
        }

        if platform.r_strobe_debug() != 0 {
            if cur_time - self.draw_old_time > 0.100 {
                let cooldown = platform.r_strobe_cooldown();
                self.draw_debug_str = self.generate_debug_info(2048, cooldown, cur_time);
                self.draw_old_time = cur_time;
            }
        } else if platform.cl_showfps() != 0 {
            let efps = self.effective_fps(cur_time);
            self.draw_debug_str = format!("{:3} eFPS", efps.round() as i32);
        }

        let color = Rgba::new(255, 255, 255, 255);
        let (fixer, offset_y) = platform.con_draw_string_len(&self.draw_debug_str.clone());
        if platform.r_strobe_debug() != 0 {
            platform.con_draw_string(
                platform.scr_width() - self.draw_offset_x - 50,
                4,
                &self.draw_debug_str.clone(),
                color,
            );
        } else {
            platform.con_draw_string(
                platform.scr_width() - self.draw_offset_x - 2,
                offset_y + 8,
                &self.draw_debug_str.clone(),
                color,
            );
        }
        if (fixer - self.draw_offset_x).abs() > 50 || self.draw_offset_x == 0 {
            self.draw_offset_x = fixer;
        }
    }

    /// C `R_Strobe_Init` (строки 848-855) как метод.
    pub fn init<P: StrobePlatform>(&mut self, platform: &mut P) {
        r_strobe_init(self, platform);
    }
}

// =====================================================================
// Свободные C-обёртки (gl_local.h:446-448)
// =====================================================================

/// C `R_Strobe_Init` (строки 848-855).
pub fn r_strobe_init<P: StrobePlatform>(strobe: &mut Strobe, platform: &mut P) {
    for spec in STROBE_CVAR_SPECS.iter() {
        platform.cvar_get(
            spec.name,
            spec.default_value,
            CVAR_ARCHIVE,
            spec.description,
        );
    }
    let now = platform.double_time();
    strobe.reset_core(now);
}

/// C `R_Strobe_Tick` (строки 680-846).
pub fn r_strobe_tick<P: StrobePlatform>(strobe: &mut Strobe, platform: &mut P) {
    strobe.tick(platform);
}

/// C `R_Strobe_DrawDebugInfo` (строки 627-678).
pub fn r_strobe_draw_debug_info<P: StrobePlatform>(strobe: &mut Strobe, platform: &mut P) {
    strobe.draw_debug_info(platform);
}

#[allow(non_snake_case)]
pub fn R_Strobe_Init<P: StrobePlatform>(strobe: &mut Strobe, platform: &mut P) {
    r_strobe_init(strobe, platform);
}

#[allow(non_snake_case)]
pub fn R_Strobe_Tick<P: StrobePlatform>(strobe: &mut Strobe, platform: &mut P) {
    r_strobe_tick(strobe, platform);
}

#[allow(non_snake_case)]
pub fn R_Strobe_DrawDebugInfo<P: StrobePlatform>(strobe: &mut Strobe, platform: &mut P) {
    r_strobe_draw_debug_info(strobe, platform);
}

// =====================================================================
// Тесты: чистая математика + tick/draw на Recording-платформе.
// Real-режим здесь не вызывается (нет GL-контекста) — только проверка,
// что все extern-символы реально резолвятся в libGL (как W3-B003).
// =====================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn recording_platform() -> RealStrobePlatform {
        RealStrobePlatform::recording()
    }

    #[test]
    fn loss_and_means_and_stddev() {
        assert!(approx(loss_calculator(200.0, 150.0), 25.0));
        assert!(approx(Strobe::geometric_mean(4.0, 9.0), 6.0));
        assert!(approx(Strobe::geometric_mean(-4.0, 9.0), 6.0));
        assert!(approx(Strobe::arithmetic_mean(2.0, 5.0), 3.5));
        assert!(approx(Strobe::standard_deviation(&[2.0, 2.0, 2.0]), 0.0));
        assert!(approx(Strobe::standard_deviation(&[1.0, 3.0]), 1.0));
        assert!(Strobe::standard_deviation(&[]).is_nan());
    }

    #[test]
    fn duty_cycle_and_cooldown_math() {
        let mut s = Strobe::new();
        s.strobe_interval = 1;
        assert!(approx(s.duty_cycle(), 50.0));
        s.strobe_interval = 3;
        assert!(approx(s.duty_cycle(), 25.0));
        s.strobe_interval = -3;
        assert!(approx(s.duty_cycle(), 75.0));
        // cd_timer == 0 -> cvar как есть; > 0 -> abs(cvar) - cd_timer
        s.cd_timer = 0.0;
        assert!(approx(s.cooldown(3), 3.0));
        s.cd_timer = 1.0;
        assert!(approx(s.cooldown(-3), 2.0));
    }

    #[test]
    fn fps_family_and_frequency() {
        let mut s = Strobe::new();
        s.f_counter = 120;
        // diff = 1.0 > 0.5 -> 120 кадров/сек
        assert!(approx(s.current_fps(1.0), 120.0));
        // повторный вызов тем же временем: diff == 0 -> старый fps
        assert!(approx(s.current_fps(1.0), 120.0));
        s.strobe_interval = 1;
        assert!(approx(s.effective_fps(1.0), 60.0));
        assert!(approx(s.frequency(1.0), 60.0));
        assert!(approx(s.period(1.0), 1000.0 / 60.0));
        s.strobe_interval = 0;
        assert!(approx(s.effective_fps(1.0), 0.0));
    }

    #[test]
    fn badness_reduced_zero_diff_is_minus_inf() {
        let mut s = Strobe::new();
        // все счётчики 0 -> diff == 0 -> -ln(200/0) = -inf (C-фича)
        let b = s.badness_reduced(false, 1.0);
        assert!(b.is_infinite() && b.is_sign_negative());
        // симметричные ненулевые счётчики: diff тоже 0
        s.p_n_counter = 5;
        s.p_b_counter = 5;
        s.p_counter = 10;
        s.n_n_counter = 5;
        s.n_b_counter = 5;
        s.n_counter = 10;
        assert!(s.badness_reduced(false, 1.0).is_sign_negative());
        // badness при diff_p == diff_n == 0: знаменатель 0 -> ln(inf) -> -inf
        assert!(s.badness(false, 1.0).is_sign_negative());
        // асимметричные счётчики (diff 40 vs 20) -> конечное значение
        s.p_n_counter = 7;
        s.p_b_counter = 3;
        s.n_n_counter = 6;
        s.n_b_counter = 4;
        assert!(s.badness(false, 1.0).is_finite());
        assert!(s.badness_reduced(false, 1.0).is_finite());
    }

    #[test]
    fn reset_core_preserves_function_statics() {
        let mut s = Strobe::new();
        s.fps_old_time = 42.0;
        s.tick_delta_array[3] = 7.0;
        s.p_counter = 9;
        s.reset_core(5.0);
        assert_eq!(s.p_counter, 0);
        assert_eq!(s.initial_time, 5.0);
        assert_eq!(s.frame_state, PHASE_POSITIVE | FRAME_RENDER);
        // function-local static в C memset не трогает:
        assert_eq!(s.fps_old_time, 42.0);
        assert_eq!(s.tick_delta_array[3], 7.0);
    }

    #[test]
    fn frame_count_mapping() {
        let mut s = Strobe::new();
        s.f_counter = 1;
        s.p_counter = 2;
        s.p_n_counter = 3;
        s.p_b_counter = 4;
        s.n_counter = 5;
        s.n_n_counter = 6;
        s.n_b_counter = 7;
        assert_eq!(s.frame_count(CountType::TotalFrame), 1);
        assert_eq!(s.frame_count(CountType::PositiveFrame), 2);
        assert_eq!(s.frame_count(CountType::PositiveNormalFrame), 3);
        assert_eq!(s.frame_count(CountType::PositiveBlackFrame), 4);
        assert_eq!(s.frame_count(CountType::NegativeFrame), 5);
        assert_eq!(s.frame_count(CountType::NegativeNormalFrame), 6);
        assert_eq!(s.frame_count(CountType::NegativeBlackFrame), 7);
    }

    #[test]
    fn diff_bar_and_debug_info_shape() {
        let mut s = Strobe::new();
        s.p_counter = 10;
        s.p_n_counter = 8;
        s.p_b_counter = 2;
        s.n_counter = 10;
        s.n_n_counter = 2;
        s.n_b_counter = 8;
        let bar = s.generate_diff_bar(128, 0);
        assert!(bar.starts_with("^3[") && bar.ends_with(']'), "{bar}");
        let tiny = s.generate_diff_bar(4, 0);
        assert_eq!(tiny.len(), 3);
        let info = s.generate_debug_info(2048, 3, 1.0);
        assert!(info.contains("FPS"), "{info}");
        assert!(info.contains("Strobe Method:"), "{info}");
        assert!(info.contains("ANALYSIS"), "{info}");
        // prev-счётчики обновлены после генерации
        assert_eq!(s.debug_prev_positive_normal, 8);
    }

    #[test]
    fn platform_cvar_store_and_fallbacks() {
        let mut p = recording_platform();
        // C-дефолты движка до регистрации:
        assert_eq!(p.gl_swap_interval(), 0);
        assert_eq!(p.cl_showfps(), 1);
        assert_eq!(p.scr_width(), 640);
        assert_eq!(p.r_strobe(), 0);
        assert_eq!(p.r_strobe_cooldown(), 3);
        // cvar_get создаёт с дефолтом и не перезаписывает существующее:
        p.cvar_get("r_strobe", "0", CVAR_ARCHIVE, "desc");
        p.cvar_set("r_strobe", "2");
        p.cvar_get("r_strobe", "0", CVAR_ARCHIVE, "desc2");
        assert_eq!(p.r_strobe(), 2);
        p.cvar_set("gl_swapInterval", "1");
        p.cvar_set("width", "800");
        assert_eq!(p.gl_swap_interval(), 1);
        assert_eq!(p.scr_width(), 800);
        // msg_dev_warn пишет в лог (и в stderr — проверяем только лог):
        p.msg_dev_warn("warn!\n");
        assert_eq!(p.warnings, vec!["warn!\n".to_string()]);
    }

    #[test]
    fn platform_con_draw_string_len_metric() {
        let mut p = recording_platform();
        p.char_width = 8;
        p.char_height = 16;
        // ^2 — цвет (пропуск), две строки: 3 и 2 символа
        let (len, h) = p.con_draw_string_len("^2abc\nde");
        assert_eq!((len, h), (24, 16));
        assert_eq!(p.con_draw_string_len("^7"), (0, 16));
        assert_eq!(p.con_draw_string_len(""), (0, 16));
    }

    #[test]
    fn platform_set_2d_mode_sequence_and_cache() {
        let mut p = recording_platform();
        p.viewport_width = 800;
        p.viewport_height = 600;
        p.set_2d_mode(true);
        assert!(p.in_2d_mode);
        let n_after_first = p.gl_commands.len();
        p.set_2d_mode(true); // кэш: no-op
        assert_eq!(p.gl_commands.len(), n_after_first);
        assert!(p
            .gl_commands
            .contains(&StrobeGlCommand::Viewport(0, 0, 800, 600)));
        assert!(p
            .gl_commands
            .contains(&StrobeGlCommand::Ortho(0.0, 800.0, 600.0, 0.0, -99999.0, 99999.0)));
        assert!(p.gl_commands.contains(&StrobeGlCommand::DepthMask(false)));
        // false-ветка грузит матрицы интегратора:
        p.projection_matrix = [9.0; 16];
        p.set_2d_mode(false);
        assert!(!p.in_2d_mode);
        assert!(p
            .gl_commands
            .contains(&StrobeGlCommand::LoadMatrixf([9.0; 16])));
    }

    #[test]
    fn make_frame_black_console_scissor_branch() {
        let mut p = recording_platform();
        p.in_console = true;
        p.con_rect_value = ConRect { x: 10.0, y: 20.0, w: 100.0, h: 50.0 };
        let s = Strobe::new();
        s.make_frame_black(&mut p, 1.0);
        assert!(p.gl_commands.contains(&StrobeGlCommand::Enable(GL_SCISSOR_TEST)));
        // y = -20 - 50*1.25 = -82.5 -> trunc к нулю -> -82 (как C cast)
        assert!(p.gl_commands.contains(&StrobeGlCommand::Scissor(10, -82, 100, 50)));
        assert!(p
            .gl_commands
            .contains(&StrobeGlCommand::ClearColor(0.0, 0.0, 0.0, 1.0)));
        assert!(p.gl_commands.contains(&StrobeGlCommand::Clear(GL_COLOR_BUFFER_BIT)));
        assert!(p.gl_commands.contains(&StrobeGlCommand::Disable(GL_SCISSOR_TEST)));
        assert_eq!(p.clear_color_value, [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn tick_alternates_normal_and_black_frames() {
        let mut p = recording_platform();
        p.cvar_set("r_strobe", "1");
        p.cvar_set("gl_swapInterval", "1");
        let mut s = Strobe::new();
        s.reset_core(0.0);
        p.set_now(0.0);
        s.tick(&mut p);
        // кадр 0: positive + normal
        assert_eq!(s.p_counter, 1);
        assert_eq!(s.p_n_counter, 1);
        assert_eq!(s.f_counter, 1);
        assert!(!p.gl_commands
            .iter()
            .any(|c| matches!(c, StrobeGlCommand::Clear(_))));
        p.set_now(0.016);
        s.tick(&mut p);
        // кадр 1: negative + black (interval=1 нечётный, ключ без фаз)
        assert_eq!(s.n_counter, 1);
        assert_eq!(s.n_b_counter, 1);
        assert_eq!(s.f_counter, 2);
        assert!(p.gl_commands.contains(&StrobeGlCommand::Clear(GL_COLOR_BUFFER_BIT)));
        assert!(p.gl_commands.contains(&StrobeGlCommand::ClearColor(0.0, 0.0, 0.0, 1.0)));
    }

    #[test]
    fn tick_disabled_when_no_vsync_zeroes_r_strobe() {
        let mut p = recording_platform();
        p.cvar_set("r_strobe", "1");
        p.cvar_set("gl_swapInterval", "0");
        let mut s = Strobe::new();
        s.reset_core(0.0);
        p.set_now(0.0);
        s.tick(&mut p);
        assert_eq!(p.r_strobe(), 0); // tick сам сбросил cvar в "0"
        assert!(p.warnings.iter().any(|w| w.contains("V-SYNC")));
        assert_eq!(s.f_counter, 0); // кадр не обработан
    }

    #[test]
    fn draw_debug_info_positions_at_top_right() {
        let mut p = recording_platform();
        p.cvar_set("r_strobe", "1");
        p.cvar_set("r_strobe_debug", "1");
        p.cvar_set("width", "800");
        p.set_now(1.0);
        let mut s = Strobe::new();
        s.reset_core(0.0);
        s.draw_debug_info(&mut p);
        assert_eq!(p.drawn_strings.len(), 1);
        let (x, y, text, _color) = &p.drawn_strings[0];
        assert_eq!(*x, 750); // 800 - offset_x(0) - 50
        assert_eq!(*y, 4);
        assert!(text.contains("FPS"), "{text}");
    }

    #[test]
    fn double_time_override_and_monotonic_real_clock() {
        let mut p = recording_platform();
        p.set_now(3.25);
        assert_eq!(p.double_time(), 3.25);
        let mut real = RealStrobePlatform::new();
        let a = real.double_time();
        let b = real.double_time();
        assert!(a >= 0.0 && b >= a);
    }

    #[test]
    fn real_gl_symbols_present_in_libgl() {
        // Без GL-контекста: только проверяем, что extern-адреса ненулевые
        // (линковка с libGL) — вызовы без контекста не делаем.
        let syms: [*const (); 13] = [
            glEnable as *const (),
            glDisable as *const (),
            glScissor as *const (),
            glClearColor as *const (),
            glClear as *const (),
            glViewport as *const (),
            glMatrixMode as *const (),
            glLoadIdentity as *const (),
            glOrtho as *const (),
            glDepthMask as *const (),
            glColor4f as *const (),
            glLoadMatrixf as *const (),
            glGetError as *const (),
        ];
        assert!(syms.iter().all(|s| !s.is_null()));
    }
}
