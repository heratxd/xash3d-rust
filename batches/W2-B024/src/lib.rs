//! Порт `xash3d/engine/client/cl_scrn.c` (746 строк), standalone crate.
//!
//! Что в файле на самом деле: оверлеи (FPS / позиция / net-speeds / r-speeds),
//! скриншоты и levelshot-plaque, dirty-rect + tile-clear (backtile-контур),
//! credits-шрифт, палитра частиц, регистрация текстур, `viewsize`
//! (`sizeup`/`sizedown`), жизненный цикл экрана (`SCR_Init`/`SCR_VidInit`/
//! `SCR_Shutdown`). Screenfade (`screenfade_t`) и «scramble» в этом файле
//! отсутствуют — fade живёт в `cl_parse.c`/`cl_game.c`; здесь из «fade-подобного»
//! только тайминг plaque (`disable_screen`) и FPS-тайминг, они перенесены как есть.
//!
//! Движок/рендер/шрифт/FS — локальный трейт [`ScrHost`] без дефолтных тел:
//! все методы обязательны, шов интеграции с реальным GL/FS-движком.
//! Конкретный программный хост [`LocalScrHost`] в этом же крейте реализует
//! весь трейт на состоянии крейта (in-memory FS/cvar/команды/текстуры,
//! std::fs fallback, настоящие CRC32 и `Q_memprint`), типы для него —
//! минимальные локальные копии, помечены `integrator: dedup`.
//! Статики C (`scr_dirty`, `scr_old_dirty[2]`, статики `SCR_DrawFPS`,
//! `scr_init`) — поля [`ScreenState`]; глобалы `cls`/`cl`/`clgame`/`menu`/`host` —
//! снимок в нём же + хост-трейт. Нулевая инициализация статиков C сохранена:
//! `dirty`/`old_dirty` стартуют с нулей, сентинел `9999/-9999` ставится только
//! после первого `SCR_TileClear`.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::path::Path;

// ---- константы из заголовков движка (dedup: integrator заменит на общие) ----

/// C `common/qfont.h`: `#define NUM_GLYPHS 256` (integrator: dedup)
pub const NUM_GLYPHS: usize = 256;
/// C `common/render_api.h`: `TF_NOPICMIP = (1<<4)` (integrator: dedup)
pub const TF_NOPICMIP: u32 = 1 << 4;
/// C `common/render_api.h`: `TF_UNCOMPRESSED = (1<<5)` (integrator: dedup)
pub const TF_UNCOMPRESSED: u32 = 1 << 5;
/// C `common/render_api.h`: `TF_LUMINANCE = (1<<9)` (integrator: dedup)
pub const TF_LUMINANCE: u32 = 1 << 9;
/// C `common/render_api.h`: `TF_CLAMP = (1<<11)` (integrator: dedup)
pub const TF_CLAMP: u32 = 1 << 11;
/// C `common/render_api.h`: `TF_NOMIPMAP = (1<<12)` (integrator: dedup)
pub const TF_NOMIPMAP: u32 = 1 << 12;
/// C `engine/client/gl_local.h`: `#define TF_IMAGE (TF_UNCOMPRESSED|TF_NOPICMIP|TF_NOMIPMAP|TF_CLAMP)`
pub const TF_IMAGE: u32 = TF_UNCOMPRESSED | TF_NOPICMIP | TF_NOMIPMAP | TF_CLAMP;
/// CRC дефолтного `gfx.wad` из `SCR_LoadCreditsFont` (сравнение в C литералом).
pub const DEFAULT_GFX_WAD_CRC: u32 = 0x49eb9f16;
/// Размер `qfont_t` в файле: `4*i32 + 256*(2*i16) + 4` байта data-поле.
pub const QFONT_FILE_SIZE: usize = 16 + NUM_GLYPHS * 4 + 4;

// ---- минимальные типы движка (integrator: dedup) ----

/// C: `rgba_t` + `MakeRGBA(r,g,b,a)` (integrator: dedup — локальный RGBA).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}
impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
    /// C: `MakeRGBA(color, 255, 255, 255, 255)`.
    pub const WHITE: Self = Self::new(255, 255, 255, 255);
    /// C: `MakeRGBA(color, 255, 0, 0, 255)` (ветка `< 1 fps`).
    pub const RED: Self = Self::new(255, 0, 0, 255);
}

/// C: `wrect_t` из `common/wrect.h` (integrator: dedup).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WRect {
    pub left: i32,
    pub right: i32,
    pub top: i32,
    pub bottom: i32,
}

/// C: `dirty_t { int x1, y1, x2, y2; }` — грязный прямоугольник кадра.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirtyRect {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}
impl Default for DirtyRect {
    /// C: статики `scr_dirty`/`scr_old_dirty` zero-init.
    fn default() -> Self {
        Self { x1: 0, y1: 0, x2: 0, y2: 0 }
    }
}
impl DirtyRect {
    /// Сентинел после `SCR_TileClear`: `x1=y1=9999, x2=y2=-9999`.
    pub const EMPTY_SENTINEL: Self = Self { x1: 9999, y1: 9999, x2: -9999, y2: -9999 };
    /// C: `SCR_AddDirtyPoint`.
    pub fn add_point(&mut self, x: i32, y: i32) {
        if x < self.x1 { self.x1 = x; }
        if x > self.x2 { self.x2 = x; }
        if y < self.y1 { self.y1 = y; }
        if y > self.y2 { self.y2 = y; }
    }
    /// Объединение в стиле цикла `SCR_TileClear` (min/max по полям, без нормализации).
    pub fn union(&self, other: &DirtyRect) -> Self {
        Self {
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
            x2: self.x2.max(other.x2),
            y2: self.y2.max(other.y2),
        }
    }
    /// Проверка из C: `if (clear.y2 <= clear.y1) return; // nothing disturbed`.
    pub fn is_disturbed(&self) -> bool {
        self.y2 > self.y1
    }
    /// Ширина inclusive: `x2 - x1 + 1` как в вызовах `R_DrawTileClear`.
    pub fn width_inclusive(&self) -> i32 {
        self.x2 - self.x1 + 1
    }
    pub fn height_inclusive(&self) -> i32 {
        self.y2 - self.y1 + 1
    }
}

/// C: `connstate_t` (`client.h`), только используемые в файле значения полны.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum ConnState {
    #[default]
    Uninitialized = 0,
    Disconnected = 1,
    Connecting = 2,
    Connected = 3,
    Active = 4,
    Cinematic = 5,
}

/// C: `scrshot_t` (`client.h`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum ScrShot {
    #[default]
    Inactive = 0,
    Normal = 1,
    Snapshot = 2,
    Plaque = 3,
    Savegame = 4,
    Demoshot = 5,
    Envshot = 6,
    Skyshot = 7,
    Mapshot = 8,
}

/// C: типы `VID_*` скриншотов (`client.h`, `#define VID_SCREENSHOT 0` ...).
/// integrator: dedup — локальная копия VID-констант.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum ShotKind {
    Screenshot = 0,
    Levelshot = 1,
    Minishot = 2,
    Mapshot = 3,
    Snapshot = 4,
}

/// C: `scrstate_t` для `CL_DrawHUD(...)` в `SCR_DrawPlaque` (integrator: dedup).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum HudState {
    Loading = 1,
    Active = 2,
    Paused = 3,
    ChangeLevel = 4,
}
impl Default for HudState {
    fn default() -> Self { Self::Loading }
}

/// C: `keydest_t` (`common/common.h`, integrator: dedup).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum KeyDest {
    #[default]
    Console = 0,
    Game = 1,
    Menu = 2,
    Message = 3,
}

/// C: `host_state` (`common/common.h`, integrator: dedup) — нужны только
/// сравнения с `HOST_RESTART`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum HostState {
    Init = 0,
    Frame = 1,
    Shutdown = 2,
    ErrFatal = 3,
    Sleep = 4,
    NoFocus = 5,
    Restart = 6,
    Crashed = 7,
}
impl Default for HostState {
    fn default() -> Self { Self::Frame }
}

/// C: уровни `MsgDev` (D_NOTE/D_WARN/D_ERROR/D_AICONSOLE), integrator: dedup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgLevel {
    Note,
    Warn,
    Error,
    AiConsole,
}

/// C: описание cvar для регистрации (integrator: dedup — локальный `convar_t` снимок).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CvarDef {
    pub name: &'static str,
    pub default_value: &'static str,
    pub archive: bool,
    pub help: &'static str,
}

/// Cvars, читаемые этим файлом каждый кадр (дефолты — из `SCR_Init`;
/// `width`/`height`/`showfps`/`showpos`/`net_speeds` регистрируются вне файла:
/// `width`=`640`, `height`=`480` в `console.c`).
/// integrator: dedup — значения вместо указателей `convar_t*`.
#[derive(Clone, Debug, PartialEq)]
pub struct Cvars {
    pub center_time: f32,      // scr_centertime "2.5"
    pub loading: f32,          // scr_loading "0"
    pub download: f32,         // scr_download "0"
    pub width: i32,            // scr_width ("width", console.c)
    pub height: i32,           // scr_height ("height", console.c)
    pub viewsize: f32,         // scr_viewsize "120" CVAR_ARCHIVE
    pub testlights: i32,       // cl_testlights "0"
    pub allow_levelshots: i32, // cl_allow_levelshots, cvar "allow_levelshots" "0" ARCHIVE
    pub levelshot_name: String, // cl_levelshot_name "*black"
    pub envshot_size: i32,     // cl_envshot_size "256" ARCHIVE
    pub dark: i32,             // scr_dark, cvar "v_dark" "0"
    pub showfps: i32,          // cl_showfps (вне файла)
    pub showpos: i32,          // cl_showpos (вне файла)
    pub net_speeds: i32,       // net_speeds (вне файла)
}
impl Default for Cvars {
    fn default() -> Self {
        Self {
            center_time: 2.5,
            loading: 0.0,
            download: 0.0,
            width: 640,
            height: 480,
            viewsize: 120.0,
            testlights: 0,
            allow_levelshots: 0,
            levelshot_name: "*black".to_string(),
            envshot_size: 256,
            dark: 0,
            showfps: 0,
            showpos: 0,
            net_speeds: 0,
        }
    }
}

/// Cvars, регистрируемые в `SCR_Init` (порядок и строки — как в C, включая
/// то, что `allow_levelshots`/`v_dark` — имена cvar, а переменные
/// `cl_allow_levelshots`/`scr_dark`).
pub const SCR_CVAR_DEFS: &[CvarDef] = &[
    CvarDef { name: "scr_centertime", default_value: "2.5", archive: false, help: "centerprint hold time" },
    CvarDef { name: "cl_levelshot_name", default_value: "*black", archive: false, help: "contains path to current levelshot" },
    CvarDef { name: "allow_levelshots", default_value: "0", archive: true, help: "allow engine to use indivdual levelshots instead of 'loading' image" },
    CvarDef { name: "scr_loading", default_value: "0", archive: false, help: "loading bar progress" },
    CvarDef { name: "scr_download", default_value: "0", archive: false, help: "downloading bar progress" },
    CvarDef { name: "cl_testlights", default_value: "0", archive: false, help: "test dynamic lights" },
    CvarDef { name: "cl_envshot_size", default_value: "256", archive: true, help: "envshot size of cube side" },
    CvarDef { name: "v_dark", default_value: "0", archive: false, help: "starts level from dark screen" },
    CvarDef { name: "viewsize", default_value: "120", archive: true, help: "screen size" },
];

/// Команды, регистрируемые в `SCR_Init` (обработчики `timerefresh`/`skyname`/
/// `viewpos` — в других файлах; здесь только имена, как в C).
pub const SCR_COMMAND_DEFS: &[(&str, &str)] = &[
    ("timerefresh", "turn quickly and print rendering statistcs"),
    ("skyname", "set new skybox by basename"),
    ("viewpos", "prints current player origin"),
    ("sizeup", "screen size up to 10 points"),
    ("sizedown", "screen size down to 10 points"),
];

// ---- credits-шрифт (qfont) ----

/// C: `charinfo` из `common/qfont.h` (integrator: dedup).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharInfo {
    pub startoffset: i16,
    pub charwidth: i16,
}

/// Распарсенный `qfont_t` (integrator: dedup — без поля `data`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QfontData {
    pub width: i32,
    pub height: i32,
    pub rowcount: i32,
    pub rowheight: i32,
    pub glyphs: Vec<CharInfo>,
}

/// C: `cl_font_t` (`client.h`, creditsFont) — локальная копия, integrator: dedup.
#[derive(Clone, Debug, PartialEq)]
pub struct CreditsFont {
    pub h_font_texture: i32,
    pub font_rc: [WRect; NUM_GLYPHS],
    pub char_widths: [u8; NUM_GLYPHS],
    pub char_height: i32,
    pub valid: bool,
}
impl Default for CreditsFont {
    fn default() -> Self {
        Self {
            h_font_texture: 0,
            font_rc: std::array::from_fn(|_| WRect::default()),
            char_widths: [0; NUM_GLYPHS],
            char_height: 0,
            valid: false,
        }
    }
}

/// C: `SCREENINFO` (`cdll_int.h`) — только поля, которые пишет этот файл.
/// integrator: dedup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenInfo {
    pub i_char_height: i32,
    pub char_widths: [i16; NUM_GLYPHS],
}
impl Default for ScreenInfo {
    fn default() -> Self {
        Self { i_char_height: 0, char_widths: [0; NUM_GLYPHS] }
    }
}

/// Разбор буфера `.fnt` как `qfont_t` (little-endian, как на x86-host в C).
/// Возвращает `None` при длине `< QFONT_FILE_SIZE` — зеркало проверки
/// `length >= sizeof(qfont_t)` в `SCR_LoadCreditsFont`.
pub fn parse_qfont(bytes: &[u8]) -> Option<QfontData> {
    if bytes.len() < QFONT_FILE_SIZE {
        return None;
    }
    let rd_i32 = |off: usize| i32::from_le_bytes([bytes[off], bytes[off + 1], bytes[off + 2], bytes[off + 3]]);
    let mut glyphs = Vec::with_capacity(NUM_GLYPHS);
    for i in 0..NUM_GLYPHS {
        let off = 16 + i * 4;
        glyphs.push(CharInfo {
            startoffset: i16::from_le_bytes([bytes[off], bytes[off + 1]]),
            charwidth: i16::from_le_bytes([bytes[off + 2], bytes[off + 3]]),
        });
    }
    Some(QfontData {
        width: rd_i32(0),
        height: rd_i32(4),
        rowcount: rd_i32(8),
        rowheight: rd_i32(12),
        glyphs,
    })
}

/// Чистая математика rect'ов глифов из `SCR_LoadCreditsFont`:
/// `left = (word)startoffset % fontWidth`, `right = left + charwidth`,
/// `top = (word)startoffset / fontWidth`, `bottom = top + rowheight`.
/// `(word)` в C — приведение к `u16` (отрицательные `startoffset` заворачиваются).
/// Паника/деление на ноль не возникает: вызывающий обязан проверить `font_width != 0`,
/// как C (`if (fontWidth == 0) return;`) — здесь при нуле возвращается пустой vec.
pub fn build_glyph_rects(glyphs: &[CharInfo], font_width: i32, rowheight: i32) -> Vec<(WRect, i16)> {
    if font_width == 0 {
        return Vec::new();
    }
    glyphs
        .iter()
        .map(|g| {
            let off = g.startoffset as u16 as i32;
            let left = off % font_width;
            let top = off / font_width;
            (
                WRect { left, right: left + g.charwidth as i32, top, bottom: top + rowheight },
                g.charwidth,
            )
        })
        .collect()
}

// ---- палитра частиц ----

/// Чистая часть `SCR_InstallParticlePalette` при наличии картинки:
/// `palette[i] = {p[i*4+0], p[i*4+1], p[i*4+2]}` для `i in 0..256`.
/// `None`, если буфер короче `255*4+3` (в C это был бы UB-доступ; здесь fallback).
pub fn palette_from_image(pic_palette: &[u8]) -> Option<[[u8; 3]; NUM_GLYPHS]> {
    if pic_palette.len() < 255 * 4 + 3 {
        return None;
    }
    let mut out = [[0u8; 3]; NUM_GLYPHS];
    for (i, px) in out.iter_mut().enumerate() {
        px[0] = pic_palette[i * 4];
        px[1] = pic_palette[i * 4 + 1];
        px[2] = pic_palette[i * 4 + 2];
    }
    Some(out)
}

/// Grayscale-запас из C: `palette[i] = {i, i, i}`.
pub fn grayscale_palette() -> [[u8; 3]; NUM_GLYPHS] {
    let mut out = [[0u8; 3]; NUM_GLYPHS];
    for (i, px) in out.iter_mut().enumerate() {
        *px = [i as u8, i as u8, i as u8];
    }
    out
}

// ---- FPS-тайминг (статики SCR_DrawFPS) ----

/// Состояние-статики `SCR_DrawFPS` явно (один экземпляр в `ScreenState` =
/// те же статики). `minfps` стартует с 9999, остальные с 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FpsCalc {
    pub nexttime: f64,
    pub lasttime: f64,
    pub framerate: f64,
    pub avgrate: f64,
    pub framecount: i32,
    pub minfps: i32,
    pub maxfps: i32,
}
impl Default for FpsCalc {
    fn default() -> Self {
        Self { nexttime: 0.0, lasttime: 0.0, framerate: 0.0, avgrate: 0.0, framecount: 0, minfps: 9999, maxfps: 0 }
    }
}

/// Результат одного `tick`: готовая строка и цвет из C-веток.
#[derive(Clone, Debug, PartialEq)]
pub struct FpsFrame {
    pub text: String,
    pub color: Rgba,
    /// Для ветки `>= 1 fps`.
    pub curfps: Option<i32>,
    /// `(int)(1.0f/calc + 0.5f)` для ветки `< 1 fps`.
    pub spf: Option<i32>,
}
impl FpsCalc {
    /// Перенос тела `SCR_DrawFPS` без гейтов и отрисовки (гейты — [`fps_allowed`]).
    /// `host_framecount` — `host.framecount` из C (делитель для `avgrate`).
    /// Возвращает `None`, когда `calc == 0` (C делает `return` до отрисовки).
    pub fn tick(&mut self, newtime: f64, showfps: i32, host_framecount: i32) -> Option<FpsFrame> {
        if newtime >= self.nexttime {
            self.framerate = self.framecount as f64 / (newtime - self.lasttime);
            self.lasttime = newtime;
            self.nexttime = (self.nexttime + 1.0).max(self.lasttime - 1.0);
            self.framecount = 0;
        }
        self.framecount += 1;
        let calc = self.framerate;
        if calc == 0.0 {
            return None;
        }
        if calc < 1.0 {
            let spf = (1.0 / calc + 0.5) as i32;
            return Some(FpsFrame {
                text: format!("{:4} spf", spf),
                color: Rgba::RED,
                curfps: None,
                spf: Some(spf),
            });
        }
        let curfps = (calc + 0.5) as i32;
        if curfps < self.minfps { self.minfps = curfps; }
        if curfps > self.maxfps { self.maxfps = curfps; }
        self.avgrate += (calc - self.avgrate) / host_framecount as f64;
        let text = match showfps {
            3 => format!(
                "fps: ^1{:4} min, ^3{:4} cur, ^2{:4} max | ^3{:.2} avg",
                self.minfps, curfps, self.maxfps, self.avgrate
            ),
            2 => format!("fps: ^1{:4} min, ^3{:4} cur, ^2{:4} max", self.minfps, curfps, self.maxfps),
            _ => format!("{:4} fps", curfps),
        };
        Some(FpsFrame { text, color: Rgba::WHITE, curfps: Some(curfps), spf: None })
    }
}

/// Гейты `SCR_DrawFPS` до тайминга (важно: при отказе C не трогает статики).
pub fn fps_allowed(state: &ScreenState) -> bool {
    if state.state != ConnState::Active {
        return false;
    }
    if state.cvars.showfps == 0 || state.background {
        return false;
    }
    matches!(state.scrshot_action, ScrShot::Normal | ScrShot::Snapshot | ScrShot::Inactive)
}

// ---- форматирование оверлеев (чистые) ----

/// C: `VectorLength(velocity)`.
pub fn vector_length(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// Чистый формат `SCR_DrawPos`: `showpos >= 2` — вектор скорости, иначе длина.
/// Форматные строки C: `"%.2f %.2f %2.2f"` и `"%.2f"`.
pub fn format_pos_text(origin: [f32; 3], angles: [f32; 3], velocity: [f32; 3], showpos: i32) -> String {
    let vel = if showpos >= 2 {
        format!("{:.2} {:.2} {:2.2}", velocity[0], velocity[1], velocity[2])
    } else {
        format!("{:.2}", vector_length(velocity))
    };
    format!(
        "pos: {:.2} {:.2} {:.2}\nang: {:.2} {:.2} {:.2}\nvel: {}",
        origin[0], origin[1], origin[2], angles[0], angles[1], angles[2], vel
    )
}

/// Снимок счётчиков `cls.netchan` для `SCR_NetSpeeds` (integrator: dedup).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NetChanStats {
    pub mtime: f32, // cl.mtime[0]
    pub compress: bool,
    pub total_received: u64,
    pub total_received_uncompressed: u64,
    pub total_sended: u64,
    pub total_sended_uncompressed: u64,
    pub netsplit_total_received: u64,
    pub netsplit_total_received_uncompressed: u64,
}

/// Чистый формат `SCR_NetSpeeds` по режимам 1/2; `memprint` — `Q_memprint`
/// движка (вызывается только для полей выбранной ветки, как в C).
/// `None` для прочих режимов (C: `default: return`).
pub fn format_net_speeds(mode: i32, stats: &NetChanStats, memprint: &mut dyn FnMut(u64) -> String) -> Option<String> {
    let mins = (stats.mtime / 60.0f32) as i32;
    let secs = (stats.mtime % 60.0f32) as i32; // C: (int)fmod(time, 60.0f)
    match mode {
        1 => {
            if stats.compress {
                Some(format!(
                    "Game Time: {:02}:{:02}\nTotal received from server:\n Huffman {}\nUncompressed {}\nSplit {}\n",
                    mins, secs,
                    memprint(stats.total_received),
                    memprint(stats.total_received_uncompressed),
                    memprint(stats.netsplit_total_received),
                ))
            } else {
                let ratio = stats.netsplit_total_received as f32 / stats.netsplit_total_received_uncompressed as f32;
                Some(format!(
                    "Game Time: {:02}:{:02}\nTotal received from server:\nUncompressed {}\nSplit {}/{}({:.6})\n",
                    mins, secs,
                    memprint(stats.total_received_uncompressed),
                    memprint(stats.netsplit_total_received),
                    memprint(stats.netsplit_total_received_uncompressed),
                    ratio,
                ))
            }
        }
        2 => {
            if stats.compress {
                Some(format!(
                    "Game Time: {:02}:{:02}\nTotal sended to server:\nHuffman {}\nUncompressed {}\n",
                    mins, secs,
                    memprint(stats.total_sended),
                    memprint(stats.total_sended_uncompressed),
                ))
            } else {
                Some(format!(
                    "Game Time: {:02}:{:02}\nTotal sended to server:\nUncompressed {}\n",
                    mins, secs,
                    memprint(stats.total_sended_uncompressed),
                ))
            }
        }
        _ => None,
    }
}

/// Разбиение сообщения на строки для построчной отрисовки (`SCR_NetSpeeds`/
/// `SCR_RSpeeds`): C заменяет `\n` на `\0` и рисует, пока не кончится строка;
/// хвостовой `\n` даёт финальную пустую строку — `split('\n')` это повторяет.
pub fn split_draw_lines(msg: &str) -> impl Iterator<Item = &str> {
    msg.split('\n')
}

// ---- скриншоты: план (чистый) ----

/// Что реально сделать для `prior`-действия из `SCR_MakeScreenShot`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotPlan {
    /// `return` в C без очистки состояния.
    Inactive,
    Shot(ShotKind),
    /// Кубошот: `skyshot=false` — envshot, `true` — skyshot.
    Cubemap { skyshot: bool },
}

/// Чистый выбор операции + размера (`envshot_viewsize > 0` перекрывает cvar).
pub fn plan_screenshot(action: ScrShot, envshot_viewsize_override: i32, envshot_size_cvar: i32) -> (ShotPlan, i32) {
    let viewsize = if envshot_viewsize_override > 0 { envshot_viewsize_override } else { envshot_size_cvar };
    let plan = match action {
        ScrShot::Inactive => ShotPlan::Inactive,
        ScrShot::Normal => ShotPlan::Shot(ShotKind::Screenshot),
        ScrShot::Snapshot => ShotPlan::Shot(ShotKind::Snapshot),
        ScrShot::Plaque => ShotPlan::Shot(ShotKind::Levelshot),
        ScrShot::Savegame | ScrShot::Demoshot => ShotPlan::Shot(ShotKind::Minishot),
        ScrShot::Envshot => ShotPlan::Cubemap { skyshot: false },
        ScrShot::Skyshot => ShotPlan::Cubemap { skyshot: true },
        ScrShot::Mapshot => ShotPlan::Shot(ShotKind::Mapshot),
    };
    (plan, viewsize)
}

// ---- tile-clear: чистая геометрия ----

/// Один вызов `R_DrawTileClear(x, y, w, h)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Чистая геометрия `SCR_TileClear` поверх уже объединённого `clear`.
/// Последовательность мутаций `clear` и повторный пересчёт ширин — как в C,
/// включая вырожденные случаи вне вьюпорта (нормализации нет).
/// Пустой результат при `clear.y2 <= clear.y1`.
#[allow(unused_assignments)] // финальные clear.x2/clear.y2 в C тоже мертвы после своих веток
pub fn tile_clear_rects(mut clear: DirtyRect, viewport: [i32; 4]) -> Vec<TileRect> {
    if !clear.is_disturbed() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let top = viewport[1];
    let bottom = top + viewport[3] - 1;
    let left = viewport[0];
    let right = left + viewport[2] - 1;

    if clear.y1 < top {
        let i = if clear.y2 < top - 1 { clear.y2 } else { top - 1 };
        out.push(TileRect { x: clear.x1, y: clear.y1, w: clear.x2 - clear.x1 + 1, h: i - clear.y1 + 1 });
        clear.y1 = top;
    }
    if clear.y2 > bottom {
        let i = if clear.y1 > bottom + 1 { clear.y1 } else { bottom + 1 };
        out.push(TileRect { x: clear.x1, y: i, w: clear.x2 - clear.x1 + 1, h: clear.y2 - i + 1 });
        clear.y2 = bottom;
    }
    if clear.x1 < left {
        let i = if clear.x2 < left - 1 { clear.x2 } else { left - 1 };
        out.push(TileRect { x: clear.x1, y: clear.y1, w: i - clear.x1 + 1, h: clear.y2 - clear.y1 + 1 });
        clear.x1 = left;
    }
    if clear.x2 > right {
        let i = if clear.x1 > right + 1 { clear.x1 } else { right + 1 };
        out.push(TileRect { x: i, y: clear.y1, w: clear.x2 - i + 1, h: clear.y2 - clear.y1 + 1 });
        clear.x2 = right;
    }
    out
}

// ---- viewsize ----

/// C: `SCR_SizeUp_f`: `min(viewsize + 10, 120)`.
pub fn size_up(value: f32) -> f32 {
    (value + 10.0).min(120.0)
}
/// C: `SCR_SizeDown_f`: `max(viewsize - 10, 30)`.
pub fn size_down(value: f32) -> f32 {
    (value - 10.0).max(30.0)
}

// ---- маршрутизация SCR_UpdateScreen ----

/// Куда ведёт `SCR_UpdateScreen` по `cls.state`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateRoute {
    Nothing,
    Plaque,
    RenderView,
    Cinematic,
    /// C: `default: Host_Error("SCR_UpdateScreen: bad cls.state\n")`.
    BadState,
}
pub fn update_screen_route(state: ConnState) -> UpdateRoute {
    match state {
        ConnState::Disconnected => UpdateRoute::Nothing,
        ConnState::Connecting | ConnState::Connected => UpdateRoute::Plaque,
        ConnState::Active => UpdateRoute::RenderView,
        ConnState::Cinematic => UpdateRoute::Cinematic,
        ConnState::Uninitialized => UpdateRoute::BadState,
    }
}

/// Гейты `SCR_BeginLoadingPlaque` после стопа звука (порядок проверок — как в C).
pub fn can_begin_loading_plaque(state: &ScreenState) -> bool {
    if state.disable_screen != 0.0 {
        return false; // already set
    }
    if state.state == ConnState::Disconnected {
        return false; // if at console, don't bring up the plaque
    }
    if state.key_dest == KeyDest::Console {
        return false;
    }
    true
}

// ---- состояние экрана (статик C + снимок cls/cl/clgame/menu) ----

/// Зарегистрированные текстуры `cls.*Image` из `SCR_RegisterTextures`
/// (integrator: dedup — handles текстур движка).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegisteredTextures {
    pub fill_image: i32,
    pub particle_image: i32,
    pub old_particle_image: i32,
    pub pause_icon: i32,
    pub loading_bar: i32,
    pub tile_image: i32,
    pub h_chrome_sprite: i32,
}

/// Заглушка draw-state (`client_draw_t`/`gameui_draw_t`): `SCR_VidInit` их
/// зануляет memset'ом. integrator: dedup — заменить на настоящий draw state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawState {
    pub generation: u32,
    pub dirty: bool,
}

/// Заглушка `center_print_t` (integrator: dedup).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CenterPrint {
    pub lines: i32,
    pub total_height: i32,
}

/// Поза локального игрока для `SCR_DrawPos` (integrator: dedup —
/// `CL_GetLocalPlayer()` оригинала).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerPose {
    pub origin: [f32; 3],
    pub angles: [f32; 3],
}

/// Состояние файла: `scr_dirty`-статики, `scr_init` и снимок полей
/// `cls`/`cl`/`clgame`/`menu`, которые читает/пишет `cl_scrn.c`.
pub struct ScreenState {
    pub state: ConnState,
    /// C: `cls.scrshot_action`.
    pub scrshot_action: ScrShot,
    /// C: `cls.scrshot_request`.
    pub scrshot_request: ScrShot,
    pub shotname: String,
    /// C: `cls.envshot_vieworg` (`const float*`, `NULL` после шота).
    pub envshot_vieworg: Option<[f32; 3]>,
    pub envshot_viewsize: i32,
    pub envshot_disable_vis: bool,
    /// C: `cls.disable_screen` (timestamp начала plaque, `0` — выключено).
    pub disable_screen: f32,
    /// C: `cls.disable_servercount`.
    pub disable_servercount: i32,
    pub draw_changelevel: bool,
    pub key_dest: KeyDest,
    /// C: `cl.changelevel` / `cl.background` / `cl.audio_prepped`.
    pub changelevel: bool,
    pub background: bool,
    pub audio_prepped: bool,
    /// C: `cl.frame.client.velocity`.
    pub velocity: [f32; 3],
    /// C: `cl.refdef.viewport[4]`.
    pub viewport: [i32; 4],
    pub cvars: Cvars,
    /// C-статики `scr_dirty` / `scr_old_dirty[2]`.
    pub dirty: DirtyRect,
    pub old_dirty: [DirtyRect; 2],
    /// C-статик `scr_init`.
    pub initialized: bool,
    /// Статики `SCR_DrawFPS`.
    pub fps: FpsCalc,
    pub credits_font: CreditsFont,
    pub scr_info: ScreenInfo,
    /// C: `clgame.palette[256]`.
    pub palette: [[u8; 3]; NUM_GLYPHS],
    pub textures: RegisteredTextures,
    /// C: `clgame.ds` / `menu.ds` / `clgame.centerPrint`.
    pub game_draw_state: DrawState,
    pub menu_draw_state: DrawState,
    pub center_print: CenterPrint,
    /// C: `menu.globals->{scrWidth,scrHeight}` при наличии globals.
    pub menu_scr_size: Option<(i32, i32)>,
    /// C: `clgame.load_sequence`.
    pub load_sequence: i32,
}
impl ScreenState {
    pub fn new() -> Self {
        Self {
            state: ConnState::default(),
            scrshot_action: ScrShot::Inactive,
            scrshot_request: ScrShot::Inactive,
            shotname: String::new(),
            envshot_vieworg: None,
            envshot_viewsize: 0,
            envshot_disable_vis: false,
            disable_screen: 0.0,
            disable_servercount: 0,
            draw_changelevel: false,
            key_dest: KeyDest::default(),
            changelevel: false,
            background: false,
            audio_prepped: false,
            velocity: [0.0; 3],
            viewport: [0, 0, 640, 480],
            cvars: Cvars::default(),
            dirty: DirtyRect::default(),
            old_dirty: [DirtyRect::default(), DirtyRect::default()],
            initialized: false,
            fps: FpsCalc::default(),
            credits_font: CreditsFont::default(),
            scr_info: ScreenInfo::default(),
            palette: grayscale_palette(),
            textures: RegisteredTextures::default(),
            game_draw_state: DrawState::default(),
            menu_draw_state: DrawState::default(),
            center_print: CenterPrint::default(),
            menu_scr_size: None,
            load_sequence: 0,
        }
    }
}
impl Default for ScreenState {
    fn default() -> Self { Self::new() }
}

// ---- хост-трейт: движок/рендер/FS (integrator: dedup — реализовать на движке) ----

/// Всё внешнее, что дёргает `cl_scrn.c`: 57 обязательных методов, без
/// дефолтных тел. Реальный GL/FS-движок реализует их на своей инфраструктуре;
/// программная реализация на состоянии этого крейта — [`LocalScrHost`].
pub trait ScrHost {
    // время / счётчики
    /// C: `Sys_DoubleTime()`.
    fn now(&mut self) -> f64;
    /// C: `host.realtime`.
    fn realtime(&mut self) -> f64;
    /// C: `host.framecount`.
    fn host_framecount(&mut self) -> i32;
    /// C: `cl.servercount`.
    fn servercount(&mut self) -> i32;

    // консольная отрисовка
    /// C: `Con_DrawString(x, y, text, color)`.
    fn draw_string(&mut self, _x: i32, _y: i32, _text: &str, _color: Rgba);
    /// C: `Con_DrawStringLen(text, &offset, &height)` → `(offset, height)`.
    /// `None` вместо `text` — как вызовы с `NULL` в C.
    fn draw_string_len(&mut self, _text: Option<&str>) -> (i32, i32);
    /// C: `R_DrawTileClear(x, y, w, h)`.
    fn draw_tile_clear(&mut self, _r: TileRect);
    /// C: `R_DrawStretchPic(x, y, w, h, s1, t1, s2, t2, tex)`.
    fn draw_stretch_pic(&mut self, _x: f32, _y: f32, _w: f32, _h: f32, _s1: f32, _t1: f32, _s2: f32, _t2: f32, _tex: i32);
    /// C: `GL_SetRenderMode(kRenderNormal)`.
    fn set_render_normal(&mut self);
    /// C: `CL_DrawHUD(state)`.
    fn draw_hud(&mut self, _state: HudState);
    /// C: `SCR_DrawCinematic()` (другой файл).
    fn draw_cinematic(&mut self);
    /// C: `R_SpeedsMessage(buf)` → есть сообщение?
    fn rspeeds_message(&mut self) -> Option<String>;
    /// C: `Q_memprint(value)`.
    fn memprint(&mut self, _value: u64) -> String;
    /// C: `Con_ClearNotify()`.
    fn clear_notify(&mut self);

    // видео / скриншоты / текстуры
    /// C: `V_PreRender()`.
    fn pre_render(&mut self) -> bool;
    /// C: `V_RenderView()`.
    fn render_view(&mut self);
    /// C: `V_PostRender()`.
    fn post_render(&mut self);
    /// C: `Host_Error(msg)` (в движке фатален; здесь — точка интеграции).
    fn host_error(&mut self, _msg: &str);
    /// C: `VID_ScreenShot(name, kind)`.
    fn screenshot(&mut self, _name: &str, _kind: ShotKind) -> bool;
    /// C: `VID_CubemapShot(name, viewsize, vieworg, skyshot)`.
    fn cubemap_shot(&mut self, _name: &str, _viewsize: i32, _vieworg: Option<[f32; 3]>, _skyshot: bool) -> bool;
    /// C: `GL_LoadTexture(name, NULL, 0, flags, NULL)`.
    fn load_texture(&mut self, _name: &str, _flags: u32) -> i32;
    /// C: `R_GetTextureParms(&width, NULL, tex)` — только ширина.
    fn texture_width(&mut self, _tex: i32) -> i32;
    /// C: `pfnSPR_Load(name)` → HSPRITE (здесь i32-handle, integrator: dedup).
    fn load_sprite(&mut self, _name: &str) -> i32;

    // FS / шрифт / картинки
    /// C: `CRC32_File(&crc, path)` → `Some(crc)` при успехе.
    fn crc32_file(&mut self, _path: &str) -> Option<u32>;
    /// C: `FS_FileExists(path, false)`.
    fn file_exists(&mut self, _path: &str) -> bool;
    /// C: `Cvar_VariableString(name)`.
    fn cvar_string(&mut self, _name: &str) -> String;
    /// C: `FS_LoadFile(path, &len, false)`.
    fn load_file(&mut self, _path: &str) -> Option<Vec<u8>>;
    /// C: `FS_LoadImage(name, NULL, 0)` → palette-байты картинки.
    fn load_image(&mut self, _name: &str) -> Option<Vec<u8>>;
    /// C: `FS_LoadImage(name, fakebuffer, size)` (внутренняя палитра `#valve.pal`).
    fn load_internal_image(&mut self, _name: &str, _size: usize) -> Option<Vec<u8>>;

    // игрок / звук / буфер команд
    /// C: `CL_GetLocalPlayer()`.
    fn local_player(&mut self) -> PlayerPose;
    /// C: `S_StopAllSounds()`.
    fn stop_all_sounds(&mut self);
    /// C: `Cbuf_AddText(text)`.
    fn add_text(&mut self, _text: &str);

    // cvar-команды и жизненный цикл
    /// C: `MsgDev(level, ...)`.
    fn msg_dev(&mut self, _level: MsgLevel, _text: &str);
    /// C: `Cvar_Get(name, default, flags, help)` при инициализации.
    fn register_cvar(&mut self, _def: &CvarDef);
    /// C: `Cmd_AddCommand(name, func, help)`.
    fn add_command(&mut self, _name: &str, _help: &str);
    /// C: `Cmd_RemoveCommand(name)`.
    fn remove_command(&mut self, _name: &str);
    /// C: `Cvar_SetFloat(name, value)` (`SCR_SizeUp_f`/`SCR_SizeDown_f`).
    fn set_cvar_float(&mut self, _name: &str, _value: f32);
    /// C: `Com_ResetLibraryError()`.
    fn reset_library_error(&mut self);
    /// C: `Com_GetLibraryError()`.
    fn library_error(&mut self) -> String;
    /// C: `host.state`.
    fn host_state(&mut self) -> HostState;
    /// C: `UI_LoadProgs()`.
    fn ui_load_progs(&mut self) -> bool;
    /// C: `UI_UnloadProgs()`.
    fn ui_unload_progs(&mut self) -> bool;
    /// C: `UI_SetActiveMenu(active)`.
    fn set_active_menu(&mut self, _active: bool);
    /// C: `host.developer` (get).
    fn developer_level(&mut self) -> i32;
    /// C: `host.developer = v`.
    fn set_developer_level(&mut self, _v: i32);
    /// C: `Sys_CheckParm(param) != 0`.
    fn check_parm(&mut self, _param: &str) -> bool;
    /// C: `Sys_Warn(...)`.
    fn sys_warn(&mut self, _text: &str);
    /// C: `SCR_InitCinematic()` (другой файл).
    fn init_cinematic(&mut self);
    /// C: `CL_InitNetgraph()` (другой файл).
    fn init_netgraph(&mut self);
    /// C: `SCR_RebuildGammaTable()` (другой файл).
    fn rebuild_gamma_table(&mut self);
    /// C: `VGui_Startup(w, h)`.
    fn vgui_startup(&mut self, _w: i32, _h: i32);
    /// C: `menu.globals != NULL`.
    fn menu_globals_present(&mut self) -> bool;
    /// C: `menu.hInstance` / `clgame.hInstance` (DLL загружена).
    fn menu_loaded(&mut self) -> bool;
    fn game_loaded(&mut self) -> bool;
    /// C: `menu.dllFuncs.pfnVidInit()`.
    fn menu_vid_init(&mut self);
    /// C: `clgame.dllFuncs.pfnVidInit()`.
    fn game_vid_init(&mut self);
    /// C: `Con_VidInit()`.
    fn con_vid_init(&mut self);
}

// ---- настоящие CRC32 / Q_memprint (crclib.c, crtlib.c) ----

/// IEEE CRC32 (init/final XOR `0xFFFFFFFF`, полином `0xEDB88320`) —
/// тот же, что `CRC32_Init/ProcessBuffer/Final` + `CRC32_File` в C
/// (`engine/common/crclib.c`). Таблица строится из полинома, не копией.
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, entry) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *entry = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

/// Порт `Q_pretifymem(value, digits)` из `crtlib.c` (`Q_memprint` = digits 2):
/// `> Mb`/`> Kb`/`bytes`, интеграл без дробной части при `|v-(int)v| < 1e-5`,
/// запятые через каждые 3 цифры целой части (алгоритм C с `pos -= 3`).
pub fn pretify_mem(value: f32, digits_after_decimal: i32) -> String {
    let onekb = 1024.0f32;
    let onemb = onekb * onekb;
    let (value, suffix) = if value > onemb {
        (value / onemb, " Mb")
    } else if value > onekb {
        (value / onekb, " Kb")
    } else {
        (value, " bytes")
    };
    let digits = digits_after_decimal.max(0) as usize;
    let val = if (value - value as i32 as f32).abs() < 0.00001 {
        format!("{}{}", value as i32, suffix)
    } else {
        format!("{:.*}{}", digits, value, suffix)
    };
    let dot = val.find('.').or_else(|| val.find(' ')).unwrap_or(val.len());
    let mut pos = dot as i32 - 3;
    let mut out = String::new();
    for ch in val.chars() {
        if pos >= 0 && pos % 3 == 0 && !out.is_empty() {
            out.push(',');
        }
        pos -= 1;
        out.push(ch);
    }
    out
}

/// C: `Q_memprint(value)` — `pretify_mem(value, 2)`, значение идёт через `float`.
pub fn memprint(value: u64) -> String {
    pretify_mem(value as f32, 2)
}

/// Алгоритм `Con_DrawStringLen` (`console.c`) поверх табличных ширин шрифта:
/// высота — всегда `char_height`; длина — максимум по строкам, сброс на `\n`,
/// color-строки `^x` пропускаются (2 байта, ширину не дают), ширина символа —
/// `char_widths[byte]` (как C-индексация по unsigned char; для UTF-8 считается
/// по байтам, как и в C после `Con_UtfProcessChar` для ASCII-пути). `None` —
/// вызов только за высотой: `(0, char_height)`.
pub fn con_string_len(text: Option<&str>, char_widths: &[i32; NUM_GLYPHS], char_height: i32) -> (i32, i32) {
    let Some(text) = text else { return (0, char_height) };
    let bytes = text.as_bytes();
    let mut cur = 0i32;
    let mut max = 0i32;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            i += 1;
            cur = 0;
            if i >= bytes.len() {
                break;
            }
        }
        if bytes[i] == b'^' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        cur += char_widths[bytes[i] as usize];
        i += 1;
        if cur > max {
            max = cur;
        }
    }
    (max, char_height)
}

// ---- LocalScrHost: конкретная программная реализация ScrHost ----

/// Одна отрисованная строка, записанная [`LocalScrHost`].
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnString {
    pub x: i32,
    pub y: i32,
    pub text: String,
    pub color: Rgba,
}

/// Один `R_DrawStretchPic`, записанный [`LocalScrHost`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StretchPicCall {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub s1: f32,
    pub t1: f32,
    pub s2: f32,
    pub t2: f32,
    pub tex: i32,
}

/// Один запрошенный скриншот, записанный [`LocalScrHost`].
#[derive(Clone, Debug, PartialEq)]
pub enum ShotCall {
    Shot { name: String, kind: ShotKind },
    Cubemap { name: String, viewsize: i32, vieworg: Option<[f32; 3]>, skyshot: bool },
}

/// Информация о текстуре в реестре [`LocalScrHost`] (handle → имя/флаги/ширина).
#[derive(Clone, Debug, PartialEq)]
pub struct TextureInfo {
    pub name: String,
    pub flags: u32,
    pub width: i32,
}

/// Конкретная программная реализация [`ScrHost`] на состоянии этого крейта:
/// время/счётчики, cvar- и командный реестры, in-memory FS (файлы и картинки
/// консультируются раньше `std::fs`), кэш текстур по имени с реальными
/// handle/ширинами, журнал отрисовки/сообщений/скриншотов и настоящие
/// [`crc32_ieee`]/[`memprint`]/[`con_string_len`]. Это не GL-рендер: вызовы
/// рисования фиксируются записями (`drawn_strings`, `stretch_pics`, …), а
/// скриншоты — запросами в `shots` с настраиваемым результатом; настоящие
/// GL/FS-операции интегратор подставляет своей реализацией трейта.
pub struct LocalScrHost {
    pub now_value: f64,
    pub realtime_value: f64,
    pub framecount_value: i32,
    pub servercount_value: i32,
    pub host_state_value: HostState,
    pub developer_value: i32,
    pub library_error_value: String,
    pub ui_load_ok: bool,
    pub ui_unload_ok: bool,
    pub ui_load_calls: u32,
    pub ui_unload_calls: u32,
    pub menu_globals_value: bool,
    pub menu_loaded_value: bool,
    pub game_loaded_value: bool,
    pub pre_render_ok: bool,
    pub pre_render_calls: u32,
    pub render_view_calls: u32,
    pub post_render_calls: u32,
    pub screenshot_ok: bool,
    pub cubemap_ok: bool,
    /// Аргументы командной строки для `check_parm`.
    pub args: Vec<String>,
    pub cvar_values: BTreeMap<String, String>,
    pub registered_cvars: Vec<CvarDef>,
    pub commands: BTreeMap<String, String>,
    /// Виртуальная FS: путь → байты (приоритет над `std::fs`).
    pub files: BTreeMap<String, Vec<u8>>,
    /// Виртуальные картинки для `load_image`/`load_internal_image`.
    pub images: BTreeMap<String, Vec<u8>>,
    pub textures_by_name: BTreeMap<String, i32>,
    pub texture_info: BTreeMap<i32, TextureInfo>,
    pub next_texture_handle: i32,
    pub sprites_by_name: BTreeMap<String, i32>,
    pub sprite_info: BTreeMap<i32, String>,
    pub next_sprite_handle: i32,
    pub drawn_strings: Vec<DrawnString>,
    pub tile_clears: Vec<TileRect>,
    pub stretch_pics: Vec<StretchPicCall>,
    pub hud_draws: Vec<HudState>,
    pub cinematic_draws: u32,
    pub render_normal_calls: u32,
    pub host_errors: Vec<String>,
    pub shots: Vec<ShotCall>,
    pub rspeeds_value: Option<String>,
    pub pose: PlayerPose,
    pub stop_all_sounds_calls: u32,
    /// Буфер команд (`Cbuf_AddText` просто дописывает текст).
    pub command_buffer: String,
    pub messages: Vec<(MsgLevel, String)>,
    pub warnings: Vec<String>,
    pub notify_clears: u32,
    pub active_menu: bool,
    pub set_active_menu_calls: u32,
    pub cinematic_inits: u32,
    pub netgraph_inits: u32,
    pub gamma_rebuilds: u32,
    pub vgui_starts: Vec<(i32, i32)>,
    pub menu_vid_init_calls: u32,
    pub game_vid_init_calls: u32,
    pub con_vid_init_calls: u32,
    /// Программный шрифт: ширины символов и высота строки для `con_string_len`.
    pub char_widths: [i32; NUM_GLYPHS],
    pub char_height: i32,
}
impl Default for LocalScrHost {
    fn default() -> Self {
        Self {
            now_value: 0.0,
            realtime_value: 0.0,
            framecount_value: 0,
            servercount_value: 0,
            host_state_value: HostState::Frame,
            developer_value: 0,
            library_error_value: String::new(),
            ui_load_ok: true,
            ui_unload_ok: true,
            ui_load_calls: 0,
            ui_unload_calls: 0,
            menu_globals_value: false,
            menu_loaded_value: false,
            game_loaded_value: false,
            pre_render_ok: true,
            pre_render_calls: 0,
            render_view_calls: 0,
            post_render_calls: 0,
            screenshot_ok: true,
            cubemap_ok: true,
            args: Vec::new(),
            cvar_values: BTreeMap::new(),
            registered_cvars: Vec::new(),
            commands: BTreeMap::new(),
            files: BTreeMap::new(),
            images: BTreeMap::new(),
            textures_by_name: BTreeMap::new(),
            texture_info: BTreeMap::new(),
            next_texture_handle: 0,
            sprites_by_name: BTreeMap::new(),
            sprite_info: BTreeMap::new(),
            next_sprite_handle: 0,
            drawn_strings: Vec::new(),
            tile_clears: Vec::new(),
            stretch_pics: Vec::new(),
            hud_draws: Vec::new(),
            cinematic_draws: 0,
            render_normal_calls: 0,
            host_errors: Vec::new(),
            shots: Vec::new(),
            rspeeds_value: None,
            pose: PlayerPose::default(),
            stop_all_sounds_calls: 0,
            command_buffer: String::new(),
            messages: Vec::new(),
            warnings: Vec::new(),
            notify_clears: 0,
            active_menu: false,
            set_active_menu_calls: 0,
            cinematic_inits: 0,
            netgraph_inits: 0,
            gamma_rebuilds: 0,
            vgui_starts: Vec::new(),
            menu_vid_init_calls: 0,
            game_vid_init_calls: 0,
            con_vid_init_calls: 0,
            char_widths: [8; NUM_GLYPHS],
            char_height: 16,
        }
    }
}
impl LocalScrHost {
    pub fn new() -> Self {
        Self::default()
    }
    /// Положить файл в виртуальную FS (консультируется раньше диска).
    pub fn add_file(&mut self, path: &str, data: impl Into<Vec<u8>>) {
        self.files.insert(path.to_string(), data.into());
    }
    /// Положить картинку в виртуальный реестр картинок.
    pub fn add_image(&mut self, name: &str, data: impl Into<Vec<u8>>) {
        self.images.insert(name.to_string(), data.into());
    }
    /// Выставить значение cvar напрямую (как уже существующий cvar в движке).
    pub fn set_cvar(&mut self, name: &str, value: &str) {
        self.cvar_values.insert(name.to_string(), value.to_string());
    }
    /// Задать метрики программного шрифта.
    pub fn set_font_metrics(&mut self, char_widths: [i32; NUM_GLYPHS], char_height: i32) {
        self.char_widths = char_widths;
        self.char_height = char_height;
    }
    /// Загрузить метрики из снимка [`ScreenInfo`] (`scr_info` после credits-шрифта).
    pub fn set_font_from_screen_info(&mut self, info: &ScreenInfo) {
        self.char_widths = info.char_widths.map(i32::from);
        self.char_height = info.i_char_height;
    }
    /// Установить ширину текстуры по имени (handle выделяется при необходимости,
    /// повторный `load_texture` того же имени вернёт тот же handle из кэша).
    pub fn set_texture_width(&mut self, name: &str, width: i32) -> i32 {
        let tex = self.alloc_texture(name, 0);
        if let Some(info) = self.texture_info.get_mut(&tex) {
            info.width = width;
        }
        tex
    }
    fn alloc_texture(&mut self, name: &str, flags: u32) -> i32 {
        if let Some(&tex) = self.textures_by_name.get(name) {
            return tex;
        }
        self.next_texture_handle += 1;
        let tex = self.next_texture_handle;
        self.textures_by_name.insert(name.to_string(), tex);
        self.texture_info.insert(tex, TextureInfo { name: name.to_string(), flags, width: 0 });
        tex
    }
    fn read_virtual_or_disk(&self, path: &str) -> Option<Vec<u8>> {
        if let Some(data) = self.files.get(path) {
            return Some(data.clone());
        }
        std::fs::read(path).ok()
    }
}
impl ScrHost for LocalScrHost {
    fn now(&mut self) -> f64 { self.now_value }
    fn realtime(&mut self) -> f64 { self.realtime_value }
    fn host_framecount(&mut self) -> i32 { self.framecount_value }
    fn servercount(&mut self) -> i32 { self.servercount_value }
    fn draw_string(&mut self, x: i32, y: i32, text: &str, color: Rgba) {
        self.drawn_strings.push(DrawnString { x, y, text: text.to_string(), color });
    }
    fn draw_string_len(&mut self, text: Option<&str>) -> (i32, i32) {
        con_string_len(text, &self.char_widths, self.char_height)
    }
    fn draw_tile_clear(&mut self, r: TileRect) { self.tile_clears.push(r); }
    fn draw_stretch_pic(&mut self, x: f32, y: f32, w: f32, h: f32, s1: f32, t1: f32, s2: f32, t2: f32, tex: i32) {
        self.stretch_pics.push(StretchPicCall { x, y, w, h, s1, t1, s2, t2, tex });
    }
    fn set_render_normal(&mut self) { self.render_normal_calls += 1; }
    fn draw_hud(&mut self, state: HudState) { self.hud_draws.push(state); }
    fn draw_cinematic(&mut self) { self.cinematic_draws += 1; }
    fn rspeeds_message(&mut self) -> Option<String> { self.rspeeds_value.clone() }
    fn memprint(&mut self, value: u64) -> String { memprint(value) }
    fn clear_notify(&mut self) { self.notify_clears += 1; }
    fn pre_render(&mut self) -> bool { self.pre_render_calls += 1; self.pre_render_ok }
    fn render_view(&mut self) { self.render_view_calls += 1; }
    fn post_render(&mut self) { self.post_render_calls += 1; }
    fn host_error(&mut self, msg: &str) { self.host_errors.push(msg.to_string()); }
    fn screenshot(&mut self, name: &str, kind: ShotKind) -> bool {
        self.shots.push(ShotCall::Shot { name: name.to_string(), kind });
        self.screenshot_ok
    }
    fn cubemap_shot(&mut self, name: &str, viewsize: i32, vieworg: Option<[f32; 3]>, skyshot: bool) -> bool {
        self.shots.push(ShotCall::Cubemap { name: name.to_string(), viewsize, vieworg, skyshot });
        self.cubemap_ok
    }
    fn load_texture(&mut self, name: &str, flags: u32) -> i32 { self.alloc_texture(name, flags) }
    fn texture_width(&mut self, tex: i32) -> i32 {
        self.texture_info.get(&tex).map(|i| i.width).unwrap_or(0)
    }
    fn load_sprite(&mut self, name: &str) -> i32 {
        if let Some(&spr) = self.sprites_by_name.get(name) {
            return spr;
        }
        self.next_sprite_handle += 1;
        let spr = self.next_sprite_handle;
        self.sprites_by_name.insert(name.to_string(), spr);
        self.sprite_info.insert(spr, name.to_string());
        spr
    }
    fn crc32_file(&mut self, path: &str) -> Option<u32> {
        self.read_virtual_or_disk(path).as_deref().map(crc32_ieee)
    }
    fn file_exists(&mut self, path: &str) -> bool {
        self.files.contains_key(path) || Path::new(path).exists()
    }
    fn cvar_string(&mut self, name: &str) -> String {
        self.cvar_values.get(name).cloned().unwrap_or_default()
    }
    fn load_file(&mut self, path: &str) -> Option<Vec<u8>> { self.read_virtual_or_disk(path) }
    fn load_image(&mut self, name: &str) -> Option<Vec<u8>> {
        if let Some(data) = self.images.get(name) {
            return Some(data.clone());
        }
        self.read_virtual_or_disk(name)
    }
    fn load_internal_image(&mut self, name: &str, size: usize) -> Option<Vec<u8>> {
        let mut data = self.load_image(name)?;
        data.truncate(size); // fakebuffer ограничен размером, как в C
        Some(data)
    }
    fn local_player(&mut self) -> PlayerPose { self.pose }
    fn stop_all_sounds(&mut self) { self.stop_all_sounds_calls += 1; }
    fn add_text(&mut self, text: &str) { self.command_buffer.push_str(text); }
    fn msg_dev(&mut self, level: MsgLevel, text: &str) { self.messages.push((level, text.to_string())); }
    fn register_cvar(&mut self, def: &CvarDef) {
        self.registered_cvars.push(*def);
        // Cvar_Get не затирает уже существующее значение.
        self.cvar_values.entry(def.name.to_string()).or_insert_with(|| def.default_value.to_string());
    }
    fn add_command(&mut self, name: &str, help: &str) {
        self.commands.insert(name.to_string(), help.to_string());
    }
    fn remove_command(&mut self, name: &str) { self.commands.remove(name); }
    fn set_cvar_float(&mut self, name: &str, value: f32) {
        self.cvar_values.insert(name.to_string(), format!("{value}"));
    }
    fn reset_library_error(&mut self) { self.library_error_value.clear(); }
    fn library_error(&mut self) -> String { self.library_error_value.clone() }
    fn host_state(&mut self) -> HostState { self.host_state_value }
    fn ui_load_progs(&mut self) -> bool { self.ui_load_calls += 1; self.ui_load_ok }
    fn ui_unload_progs(&mut self) -> bool { self.ui_unload_calls += 1; self.ui_unload_ok }
    fn set_active_menu(&mut self, active: bool) {
        self.active_menu = active;
        self.set_active_menu_calls += 1;
    }
    fn developer_level(&mut self) -> i32 { self.developer_value }
    fn set_developer_level(&mut self, v: i32) { self.developer_value = v; }
    fn check_parm(&mut self, param: &str) -> bool { self.args.iter().any(|a| a == param) }
    fn sys_warn(&mut self, text: &str) { self.warnings.push(text.to_string()); }
    fn init_cinematic(&mut self) { self.cinematic_inits += 1; }
    fn init_netgraph(&mut self) { self.netgraph_inits += 1; }
    fn rebuild_gamma_table(&mut self) { self.gamma_rebuilds += 1; }
    fn vgui_startup(&mut self, w: i32, h: i32) { self.vgui_starts.push((w, h)); }
    fn menu_globals_present(&mut self) -> bool { self.menu_globals_value }
    fn menu_loaded(&mut self) -> bool { self.menu_loaded_value }
    fn game_loaded(&mut self) -> bool { self.game_loaded_value }
    fn menu_vid_init(&mut self) { self.menu_vid_init_calls += 1; }
    fn game_vid_init(&mut self) { self.game_vid_init_calls += 1; }
    fn con_vid_init(&mut self) { self.con_vid_init_calls += 1; }
}

// ---- обёртки с отрисовкой/хостом (порядок вызовов — как в C) ----

/// `SCR_DrawFPS`: гейты → тайминг → `Con_DrawStringLen` → строка по правому краю
/// (`scr_width - offset - 2`, `y = 4`).
pub fn draw_fps(state: &mut ScreenState, host: &mut dyn ScrHost) -> Option<FpsFrame> {
    if !fps_allowed(state) {
        return None;
    }
    let newtime = host.now();
    let host_framecount = host.host_framecount();
    let frame = state.fps.tick(newtime, state.cvars.showfps, host_framecount)?;
    let (offset, _) = host.draw_string_len(Some(&frame.text));
    let x = state.cvars.width - offset - 2;
    host.draw_string(x, 4, &frame.text, frame.color);
    Some(frame)
}

/// `SCR_DrawPos`: гейты → формат → строка по центру (`scr_width / 2`, `y = 4`), белый.
pub fn draw_pos(state: &ScreenState, host: &mut dyn ScrHost) -> bool {
    if state.state != ConnState::Active {
        return false;
    }
    if state.cvars.showpos == 0 || state.background {
        return false;
    }
    let pose = host.local_player();
    let msg = format_pos_text(pose.origin, pose.angles, state.velocity, state.cvars.showpos);
    host.draw_string(state.cvars.width / 2, 4, &msg, Rgba::WHITE);
    true
}

/// Построчная отрисовка многострочного сообщения: высота строки один раз через
/// `Con_DrawStringLen(NULL, NULL, &height)`, старт `(scr_width - backoff, y0)`.
fn draw_lines(host: &mut dyn ScrHost, msg: &str, x: i32, y0: i32) {
    let (_, height) = host.draw_string_len(None);
    let mut y = y0;
    for line in split_draw_lines(msg) {
        host.draw_string(x, y, line, Rgba::WHITE);
        y += height;
    }
}

/// `SCR_NetSpeeds`: гейты → формат → строки с `(scr_width - 320, 256)`.
pub fn net_speeds(state: &ScreenState, host: &mut dyn ScrHost, stats: &NetChanStats) -> bool {
    if state.cvars.net_speeds == 0 || state.state != ConnState::Active {
        return false;
    }
    let mut memprint = |v: u64| host.memprint(v);
    let msg = match format_net_speeds(state.cvars.net_speeds, stats, &mut memprint) {
        Some(m) => m,
        None => return false,
    };
    draw_lines(host, &msg, state.cvars.width - 320, 256);
    true
}

/// `SCR_RSpeeds`: сообщение даёт рендер; строки с `(scr_width - 340, 64)`.
pub fn rspeeds(state: &ScreenState, host: &mut dyn ScrHost) -> bool {
    match host.rspeeds_message() {
        Some(msg) => {
            draw_lines(host, &msg, state.cvars.width - 340, 64);
            true
        }
        None => false,
    }
}

/// `SCR_MakeLevelShot`: только при `scrshot_request == plaque` — `levelshot`.
pub fn make_levelshot(state: &ScreenState, host: &mut dyn ScrHost) -> bool {
    if state.scrshot_request != ScrShot::Plaque {
        return false;
    }
    host.add_text("levelshot\n");
    true
}

/// `SCR_MakeScreenShot`. Возвращает `iRet` (для `Inactive` — `false` без
/// очистки, как `return` в C). Репорт: успех — `Write <name>\n` в D_AICONSOLE
/// кроме снапшотов; провал — `Unable to write <name>\n` в D_ERROR.
pub fn make_screenshot(state: &mut ScreenState, host: &mut dyn ScrHost) -> bool {
    let action = state.scrshot_action;
    let (plan, viewsize) = plan_screenshot(action, state.envshot_viewsize, state.cvars.envshot_size);
    let i_ret = match plan {
        ShotPlan::Inactive => return false,
        ShotPlan::Shot(kind) => host.screenshot(&state.shotname.clone(), kind),
        ShotPlan::Cubemap { skyshot } => {
            host.cubemap_shot(&state.shotname.clone(), viewsize, state.envshot_vieworg, skyshot)
        }
    };
    if i_ret {
        if action != ScrShot::Snapshot {
            host.msg_dev(MsgLevel::AiConsole, &format!("Write {}\n", state.shotname));
        }
    } else {
        host.msg_dev(MsgLevel::Error, &format!("Unable to write {}\n", state.shotname));
    }
    state.envshot_vieworg = None;
    state.scrshot_action = ScrShot::Inactive;
    state.envshot_disable_vis = false;
    state.envshot_viewsize = 0;
    state.shotname.clear();
    i_ret
}

/// `SCR_DrawPlaque`. Возвращает, рисовалась ли плашка.
pub fn draw_plaque(state: &ScreenState, host: &mut dyn ScrHost) -> bool {
    if !((state.cvars.allow_levelshots != 0 && !state.changelevel) || state.background) {
        return false;
    }
    let levelshot = host.load_texture(&state.cvars.levelshot_name.clone(), TF_IMAGE);
    host.set_render_normal();
    host.draw_stretch_pic(
        0.0,
        0.0,
        state.cvars.width as f32,
        state.cvars.height as f32,
        0.0,
        0.0,
        1.0,
        1.0,
        levelshot,
    );
    if !state.background {
        host.draw_hud(HudState::Loading);
    }
    true
}

/// `SCR_BeginLoadingPlaque(is_background)`. Порядок как в C: стоп звука и
/// `audio_prepped=false` — всегда; затем гейты; затем `SCR_UpdateScreen`
/// (со старым `background`), и только потом `disable_screen = host.realtime`,
/// `disable_servercount`, `background = is_background`.
pub fn begin_loading_plaque(state: &mut ScreenState, host: &mut dyn ScrHost, is_background: bool) -> bool {
    host.stop_all_sounds();
    state.audio_prepped = false;
    if !can_begin_loading_plaque(state) {
        return false;
    }
    state.draw_changelevel = !is_background;
    update_screen(state, host);
    state.disable_screen = host.realtime() as f32;
    state.disable_servercount = host.servercount();
    state.background = is_background;
    true
}

/// `SCR_EndLoadingPlaque`.
pub fn end_loading_plaque(state: &mut ScreenState, host: &mut dyn ScrHost) {
    state.disable_screen = 0.0;
    host.clear_notify();
}

/// `SCR_AddDirtyPoint` по состоянию.
pub fn add_dirty_point(state: &mut ScreenState, x: i32, y: i32) {
    state.dirty.add_point(x, y);
}

/// `SCR_DirtyScreen`: весь экран `(0,0)..(width-1,height-1)`.
pub fn dirty_screen(state: &mut ScreenState) {
    add_dirty_point(state, 0, 0);
    let (w, h) = (state.cvars.width, state.cvars.height);
    add_dirty_point(state, w - 1, h - 1);
}

/// `SCR_TileClear`: возвращает выданные rect'ы (и рисует их через хост).
/// При `viewsize >= 120` — ранний выход без ротации старых dirty, как в C.
pub fn tile_clear(state: &mut ScreenState, host: &mut dyn ScrHost) -> Vec<TileRect> {
    if state.cvars.viewsize as i32 >= 120 {
        return Vec::new();
    }
    let mut clear = state.dirty;
    for old in state.old_dirty.iter() {
        clear = clear.union(old);
    }
    state.old_dirty[1] = state.old_dirty[0];
    state.old_dirty[0] = state.dirty;
    state.dirty = DirtyRect::EMPTY_SENTINEL;
    if !clear.is_disturbed() {
        return Vec::new();
    }
    let rects = tile_clear_rects(clear, state.viewport);
    for r in rects.iter() {
        host.draw_tile_clear(*r);
    }
    rects
}

/// `SCR_UpdateScreen`. `false` — `V_PreRender` отказал (как `return` в C).
/// Для плохой стейты: `Host_Error`, затем всё равно `V_PostRender`, как в C
/// после switch (в движке `Host_Error` фатален — интегратор решает).
pub fn update_screen(state: &mut ScreenState, host: &mut dyn ScrHost) -> bool {
    if !host.pre_render() {
        return false;
    }
    match update_screen_route(state.state) {
        UpdateRoute::Nothing => {}
        UpdateRoute::Plaque => {
            draw_plaque(state, host);
        }
        UpdateRoute::RenderView => host.render_view(),
        UpdateRoute::Cinematic => host.draw_cinematic(),
        UpdateRoute::BadState => host.host_error("SCR_UpdateScreen: bad cls.state\n"),
    }
    host.post_render();
    true
}

/// Выбор пути credits-шрифта из `SCR_LoadCreditsFont`: дефолтный `gfx.wad`
/// (CRC совпал или файл не прочитан) → попробовать `creditsfont_<charset>.fnt`.
pub fn credits_font_path(host: &mut dyn ScrHost) -> String {
    let mut path = "gfx/creditsfont.fnt".to_string();
    let need_alt = match host.crc32_file("gfx.wad") {
        None => true,
        Some(crc) => crc == DEFAULT_GFX_WAD_CRC,
    };
    if need_alt {
        let path2 = format!("creditsfont_{}.fnt", host.cvar_string("con_charset"));
        if host.file_exists(&path2) {
            path = path2;
        }
    }
    path
}

/// `SCR_LoadCreditsFont`. Возвращает `true`, если шрифт стал `valid`.
pub fn load_credits_font(state: &mut ScreenState, host: &mut dyn ScrHost) -> bool {
    if state.credits_font.valid {
        return false;
    }
    let path = credits_font_path(host);
    let tex = host.load_texture(&path, TF_IMAGE);
    state.credits_font.h_font_texture = tex;
    let font_width = host.texture_width(tex);
    if font_width == 0 {
        return false;
    }
    if let Some(buffer) = host.load_file(&path) {
        if let Some(src) = parse_qfont(&buffer) {
            state.credits_font.char_height = src.rowheight;
            state.scr_info.i_char_height = src.rowheight;
            let rects = build_glyph_rects(&src.glyphs, font_width, src.rowheight);
            for (i, (rc, w)) in rects.into_iter().enumerate().take(NUM_GLYPHS) {
                state.credits_font.font_rc[i] = rc;
                state.credits_font.char_widths[i] = w as u8; // C: byte charWidths
                state.scr_info.char_widths[i] = w; // C: short charWidths
            }
            state.credits_font.valid = true;
            return true;
        }
    }
    false
}

/// `SCR_InstallParticlePalette`: `palette.lmp` → `palette.pal` → `#valve.pal`
/// (fakebuffer 768); без картинки — grayscale и ворнинг дословно как в C.
/// Возвращает `true`, если палитра не grayscale-fallback.
pub fn install_particle_palette(state: &mut ScreenState, host: &mut dyn ScrHost) -> bool {
    let pic = host
        .load_image("gfx/palette.lmp")
        .or_else(|| host.load_image("gfx/palette.pal"))
        .or_else(|| host.load_internal_image("#valve.pal", 768));
    match pic.as_deref().and_then(palette_from_image) {
        Some(pal) => {
            state.palette = pal;
            true
        }
        None => {
            host.msg_dev(MsgLevel::Warn, "CL_InstallParticlePalette: failed. Force to grayscale\n");
            state.palette = grayscale_palette();
            false
        }
    }
}

/// `SCR_RegisterTextures` (порядок загрузок — как в C).
pub fn register_textures(state: &mut ScreenState, host: &mut dyn ScrHost) {
    state.textures.fill_image = host.load_texture("*white", TF_IMAGE);
    state.textures.particle_image = host.load_texture("*particle", TF_IMAGE);
    state.textures.old_particle_image = host.load_texture("*oldparticle", TF_IMAGE);
    state.textures.pause_icon = host.load_texture("gfx.wad/paused.lmp", TF_IMAGE);
    state.textures.loading_bar = if state.cvars.allow_levelshots != 0 {
        host.load_texture("gfx.wad/lambda.lmp", TF_IMAGE | TF_LUMINANCE)
    } else {
        host.load_texture("gfx.wad/lambda.lmp", TF_IMAGE)
    };
    state.textures.tile_image = host.load_texture(
        "gfx.wad/backtile.lmp",
        TF_UNCOMPRESSED | TF_NOPICMIP | TF_NOMIPMAP,
    );
    state.textures.h_chrome_sprite = host.load_sprite("sprites/shellchrome.spr");
}

/// `SCR_SizeUp_f`: новое значение `viewsize`, также пишется в хост-cvar и снимок.
pub fn size_up_f(state: &mut ScreenState, host: &mut dyn ScrHost) -> f32 {
    let v = size_up(state.cvars.viewsize);
    state.cvars.viewsize = v;
    host.set_cvar_float("viewsize", v);
    v
}

/// `SCR_SizeDown_f`.
pub fn size_down_f(state: &mut ScreenState, host: &mut dyn ScrHost) -> f32 {
    let v = size_down(state.cvars.viewsize);
    state.cvars.viewsize = v;
    host.set_cvar_float("viewsize", v);
    v
}

/// `SCR_VidInit` (порядок: сброс draw-state → menu globals → gamma → VGui →
/// `load_sequence++` → menu/game `pfnVidInit` → `Con_VidInit`).
pub fn vid_init(state: &mut ScreenState, host: &mut dyn ScrHost) {
    state.game_draw_state = DrawState::default();
    state.menu_draw_state = DrawState::default();
    state.center_print = CenterPrint::default();

    if host.menu_globals_present() {
        state.menu_scr_size = Some((state.cvars.width, state.cvars.height));
    }
    host.rebuild_gamma_table();
    host.vgui_startup(state.cvars.width, state.cvars.height);
    state.load_sequence = state.load_sequence.wrapping_add(1);
    if host.menu_loaded() {
        host.menu_vid_init();
    }
    if host.game_loaded() {
        host.game_vid_init();
    }
    host.con_vid_init();
}

/// `SCR_Init`. `false` — уже инициализировано (C: `if (scr_init) return;`).
pub fn init(state: &mut ScreenState, host: &mut dyn ScrHost) -> bool {
    if state.initialized {
        return false;
    }
    host.msg_dev(MsgLevel::Note, "SCR_Init()\n");
    for def in SCR_CVAR_DEFS {
        host.register_cvar(def);
    }
    for (name, help) in SCR_COMMAND_DEFS {
        host.add_command(name, help);
    }
    host.reset_library_error();

    if host.host_state() != HostState::Restart && !host.ui_load_progs() {
        let lib_err = host.library_error();
        host.sys_warn(&format!("can't initialize menu library:\n{lib_err}"));
        if host.developer_level() == 0 {
            host.set_developer_level(1);
        }
    }

    load_credits_font(state, host);
    install_particle_palette(state, host);
    register_textures(state, host);
    host.init_cinematic();
    host.init_netgraph();
    vid_init(state, host);

    if host.host_state() != HostState::Restart {
        if host.developer_level() != 0 && host.check_parm("-toconsole") {
            host.add_text("toggleconsole\n");
        } else {
            host.set_active_menu(true);
        }
    }
    state.initialized = true;
    true
}

/// `SCR_Shutdown`. `false` — не было инициализации.
pub fn shutdown(state: &mut ScreenState, host: &mut dyn ScrHost) -> bool {
    if !state.initialized {
        return false;
    }
    host.msg_dev(MsgLevel::Note, "SCR_Shutdown()\n");
    for (name, _) in SCR_COMMAND_DEFS {
        host.remove_command(name);
    }
    host.set_active_menu(false);
    if host.host_state() != HostState::Restart {
        host.ui_unload_progs();
    }
    state.credits_font.valid = false;
    state.initialized = false;
    true
}
