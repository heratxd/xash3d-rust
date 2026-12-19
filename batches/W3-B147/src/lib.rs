//! Порт `xash3d/mainui/controls/BackgroundBitmap.cpp` + `.h`
//! (`CMenuBackgroundBitmap` — фон главного меню).
//!
//! Реальны: выбор ветки отрисовки в `Draw` (forceColor / in-game cvars /
//! WON `szPic` / тайловый GameUI-layout), ceil-математика масштабов и
//! позиций тайлов, парсер `resource/BackgroundLayout.txt` (токенизатор
//! `COM_ParseFile`), загрузка splash и логотипа, RAII-шаблон
//! `OverrideAlphaFactor` для root-окна в переходе.
//!
//! Движок/UI вынесены в локальный трейт [`BackgroundBackend`]:
//! `EngFuncs::PIC_*`, `COM_LoadFile/ParseFile/FreeFile`, `FileExists`,
//! `UI_FillRect/UI_DrawRectangleExt/UI_DrawPic`, cvars, `uiStatic`
//! (alpha factor, scale), размеры экрана (`ScreenWidth/Height`).
//!
//! dedup: минимальные копии `Point`/`Size` (Coord.h/Primitive.h),
//! `CColor` (Color.h), `HIMAGE`, флагов `QMF_*` (Primitive.h),
//! `EAnimation` (BaseWindow.h), цветов `uiColorWhite/Black` (BaseMenu),
//! `PIC_NOFLIP_TGA` (menu_int.h). При интеграции заменить общими типами.
//!
//! Статики оригинала (`s_bEnableLogoMovie`, `s_BackgroundImageSize`,
//! `s_iBackgroundCount`, `s_Backgroudns[]`) — в [`BackgroundState`],
//! он живёт внутри экземпляра контрола (в C — общие на все экземпляры;
//! при интеграции вынести в глобал/синглтон фреймворка).

// ---------------------------------------------------------------------------
// Константы оригинала
// ---------------------------------------------------------------------------

/// `ART_BACKGROUND` — WON-style splash.
pub const ART_BACKGROUND: &str = "gfx/shell/splash.bmp";
/// `MAX_BACKGROUNDS` (SC 5.0 have 35 tiled backgrounds!).
pub const MAX_BACKGROUNDS: usize = 48;
/// `QMF_INACTIVE = BIT(2)`.
pub const QMF_INACTIVE: u32 = 1 << 2;
/// `QMF_DISABLESCAILING = BIT(13)` (орфография оригинала сохранена).
pub const QMF_DISABLESCAILING: u32 = 1 << 13;
/// `PIC_NOFLIP_TGA = (1U << 2)`.
pub const PIC_NOFLIP_TGA: u32 = 1 << 2;
/// Пустой `HIMAGE`.
pub const HIMAGE_NULL: HImage = 0;
/// `colorBase.SetDefault(0xFF505050)` в `VidInit`.
pub const DEFAULT_COLOR_BASE: u32 = 0xFF505050;
/// `uiColorWhite` (BaseMenu.cpp).
pub const UI_COLOR_WHITE: u32 = 0xFFFF_FFFF;
/// `uiColorBlack` (BaseMenu.cpp).
pub const UI_COLOR_BLACK: u32 = 0x8000_0000;
/// `uiInputFgColor` (BaseMenu.cpp:74) — дефолт `colorStroke` в
/// `CMenuBaseItem::VidInit` (BaseItem.cpp:68).
pub const UI_INPUT_FG_COLOR: u32 = 0xFF55_5555;

// ---------------------------------------------------------------------------
// dedup: Point / Size / CColor / HImage / EAnimation
// ---------------------------------------------------------------------------

// DEDUP wave2-retry: канон `xtypes::{Point, Size}` (Primitive.h):
// локальные `ZERO`/`new`/`scale` идентичны каноническим.
pub use xtypes::{Point, Size};

/// `class CColor` (Color.h), минимальный порт: rgba + флаг инициализации.
/// Байты: b=0, g=1, r=2, a=3.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CColor {
    pub rgba: u32,
    init: bool,
}

impl Default for CColor {
    fn default() -> Self {
        Self { rgba: 0, init: false }
    }
}

impl CColor {
    pub const fn new(rgba: u32) -> Self {
        Self { rgba, init: false }
    }
    /// `Set(color)`.
    pub fn set(&mut self, color: u32) {
        self.rgba = color;
        self.init = true;
    }
    /// `SetDefault(color)` — только если `!IsOk()`.
    pub fn set_default(&mut self, color: u32) {
        if !self.is_ok() {
            self.set(color);
        }
    }
    /// `IsOk()`.
    pub const fn is_ok(&self) -> bool {
        self.init
    }
    pub const fn r(&self) -> u32 {
        (self.rgba >> 16) & 0xFF
    }
    pub const fn g(&self) -> u32 {
        (self.rgba >> 8) & 0xFF
    }
    pub const fn b(&self) -> u32 {
        self.rgba & 0xFF
    }
    pub const fn a(&self) -> u32 {
        (self.rgba >> 24) & 0xFF
    }
}

impl From<u32> for CColor {
    fn from(rgba: u32) -> Self {
        Self::new(rgba)
    }
}

/// `HIMAGE` (handle картинки движка; 0 = null).
pub type HImage = u32;

/// `CMenuBaseWindow::EAnimation` (BaseWindow.h).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum EAnimation {
    #[default]
    AnimNo = 0,
    AnimOut,
    AnimIn,
}

impl EAnimation {
    pub const fn is_anim_out(self) -> bool {
        matches!(self, Self::AnimOut)
    }
    /// `eTransitionType != 0` — окно в переходе.
    pub const fn in_transition(self) -> bool {
        !matches!(self, Self::AnimNo)
    }
}

/// dedup: срез родителя, нужный этому контролу (`m_pParent`:
/// `CMenuItemsHolder` + для root-окон `CMenuBaseWindow`).
#[derive(Clone, Copy, Debug, Default)]
pub struct ParentInfo {
    pub flags: u32,
    pub size: Size,
    pub is_window: bool,
    pub is_root: bool,
    pub transition: EAnimation,
}

// ---------------------------------------------------------------------------
// Backend: EngFuncs / UI_* / uiStatic / gpGlobals (stub-интерфейс интеграции)
// ---------------------------------------------------------------------------

/// Локальный трейт окружения движка. По умолчанию — no-op/нулевые ответы,
/// реальная реализация — при интеграции с движком.
pub trait BackgroundBackend {
    // PIC_*
    /// `EngFuncs::PIC_Load(name, flags)`; 0 при неудаче.
    fn pic_load(&mut self, _name: &str, _flags: u32) -> HImage {
        HIMAGE_NULL
    }
    fn pic_width(&mut self, _pic: HImage) -> i32 {
        0
    }
    fn pic_height(&mut self, _pic: HImage) -> i32 {
        0
    }
    /// `EngFuncs::PIC_Set(h, r, g, b, a)`.
    fn pic_set(&mut self, _pic: HImage, _r: i32, _g: i32, _b: i32, _a: i32) {}
    /// `EngFuncs::PIC_Draw(x, y, w, h)`.
    fn pic_draw(&mut self, _x: i32, _y: i32, _w: i32, _h: i32) {}

    // Файлы
    /// `EngFuncs::FileExists(path, gamedirOnly)`.
    fn file_exists(&mut self, _path: &str, _gamedir_only: bool) -> bool {
        false
    }
    /// `EngFuncs::COM_LoadFile(path)` (+ парсинг + `COM_FreeFile` внутри).
    fn load_file(&mut self, _path: &str) -> Option<String> {
        None
    }

    // Рисование примитивов UI
    /// `UI_FillRect(pos, size, color)`.
    fn fill_rect(&mut self, _pos: Point, _size: Size, _color: u32) {}
    /// `UI_DrawRectangleExt(pos, size, color, width)`.
    fn draw_rectangle_ext(&mut self, _pos: Point, _size: Size, _color: u32, _width: i32) {}
    /// `UI_DrawPic(pos, size, color, picName)`.
    fn draw_pic(&mut self, _pos: Point, _size: Size, _color: u32, _pic: &str) {}

    // Состояние игры / cvars
    /// `EngFuncs::ClientInGame()`.
    fn client_in_game(&mut self) -> bool {
        false
    }
    /// `EngFuncs::GetCvarFloat(name)`.
    fn cvar_float(&mut self, _name: &str) -> f32 {
        0.0
    }

    // uiStatic: alpha factor + scale
    /// `uiStatic.enableAlphaFactor`.
    fn alpha_factor_enabled(&mut self) -> bool {
        false
    }
    /// `uiStatic.alphaFactor`.
    fn alpha_factor(&mut self) -> f32 {
        1.0
    }
    /// `UI_DisableAlphaFactor()`.
    fn disable_alpha_factor(&mut self) {}
    /// `UI_EnableAlphaFactor(flAlphaFactor)`.
    fn enable_alpha_factor(&mut self, _factor: f32) {}
    /// `uiStatic.scaleX`.
    fn scale_x(&mut self) -> f32 {
        1.0
    }
    /// `uiStatic.scaleY`.
    fn scale_y(&mut self) -> f32 {
        1.0
    }

    // Экран (Utils.h: ScreenWidth/ScreenHeight = gpGlobals->scrWidth/Height)
    fn screen_width(&mut self) -> f32 {
        0.0
    }
    fn screen_height(&mut self) -> f32 {
        0.0
    }

    /// `Con_DPrintf(...)`. По умолчанию — no-op.
    fn con_dprintf(&mut self, _message: &str) {}
}

/// Пустой backend: вся логика/математика контрола работает, рендера нет.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopBackgroundBackend;

impl BackgroundBackend for NoopBackgroundBackend {}

/// FULL MENU: публичный записывающий backend фона (в тестах crate
/// жил локальный `Rec`; интегратору нужен доступный). Пишет все
/// PIC_/fill/draw-вызовы Draw для проверки эмиссии фона главного меню.
#[derive(Clone, Debug, Default)]
pub struct RecordingBackgroundBackend {
    pub fill_rects: Vec<(Point, Size, u32)>,
    pub pic_draws: Vec<(i32, i32, i32, i32)>,
    pub pic_sets: Vec<(HImage, i32, i32, i32, i32)>,
    pub draw_pics: Vec<(Point, Size, u32, String)>,
    /// Настраиваемые ответы (дефолты = Noop).
    pub screen_w: f32,
    pub screen_h: f32,
    pub in_game: bool,
    pub render_world: f32,
}
impl RecordingBackgroundBackend {
    pub fn new() -> Self {
        Self::default()
    }
}
impl BackgroundBackend for RecordingBackgroundBackend {
    fn pic_set(&mut self, pic: HImage, r: i32, g: i32, b: i32, a: i32) {
        self.pic_sets.push((pic, r, g, b, a));
    }
    fn pic_draw(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.pic_draws.push((x, y, w, h));
    }
    fn fill_rect(&mut self, pos: Point, size: Size, color: u32) {
        self.fill_rects.push((pos, size, color));
    }
    fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: &str) {
        self.draw_pics.push((pos, size, color, pic.to_owned()));
    }
    fn screen_width(&mut self) -> f32 {
        if self.screen_w != 0.0 {
            self.screen_w
        } else {
            800.0
        }
    }
    fn screen_height(&mut self) -> f32 {
        if self.screen_h != 0.0 {
            self.screen_h
        } else {
            600.0
        }
    }
    fn client_in_game(&mut self) -> bool {
        self.in_game
    }
    fn cvar_float(&mut self, name: &str) -> f32 {
        if name == "ui_renderworld" {
            self.render_world
        } else {
            0.0
        }
    }
}

// ---------------------------------------------------------------------------
// Токенизатор COM_ParseFile (engine/common/common.c) — дословная семантика:
// skip whitespace (<= ' '), пропуск // комментариев, quoted-строки с \" ,
// односимвольные токены {}()' , , обычное слово до whitespace/спецсимвола.
// ---------------------------------------------------------------------------

/// Итератор токенов текста в духе `COM_ParseFile`.
pub struct ComTokenizer<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ComTokenizer<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { data: text.as_bytes(), pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    /// Следующий токен; `None` — конец файла (`NULL` в оригинале).
    pub fn next_token(&mut self) -> Option<String> {
        // skipwhite + skip // comments
        let mut c = loop {
            match self.peek() {
                None => return None,
                Some(b'\x00') => return None,
                Some(ch) if ch <= b' ' => {
                    self.pos += 1;
                }
                Some(b'/') if self.data.get(self.pos + 1) == Some(&b'/') => {
                    while let Some(ch) = self.peek() {
                        if ch == b'\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                Some(ch) => break ch,
            }
        };
        let _ = &mut c;

        // quoted string
        if self.peek() == Some(b'"') {
            self.pos += 1;
            let mut token: Vec<u8> = Vec::new();
            loop {
                let ch = match self.peek() {
                    // unexpected line end (EOF): C возвращает накопленный токен
                    None => break,
                    Some(0) => break,
                    Some(ch) => ch,
                };
                self.pos += 1;
                if ch == b'\\' && self.peek() == Some(b'"') {
                    token.push(b'"');
                    self.pos += 1;
                    continue;
                }
                if ch == b'"' {
                    break;
                }
                token.push(ch);
            }
            return Some(String::from_utf8_lossy(&token).into_owned());
        }

        // parse single characters
        if matches!(self.peek(), Some(b'{') | Some(b'}') | Some(b')') | Some(b'(') | Some(b'\'') | Some(b',')) {
            let ch = self.peek().unwrap();
            self.pos += 1;
            return Some((ch as char).to_string());
        }

        // parse a regular word: do { ... } while (c > 32), стоп на спецсимволе
        let mut token: Vec<u8> = Vec::new();
        loop {
            let ch = self.peek()?;
            token.push(ch);
            self.pos += 1;
            match self.peek() {
                None => break,
                Some(next)
                    if next <= b' '
                        || matches!(next, b'{' | b'}' | b')' | b'(' | b'\'' | b',') =>
                {
                    break;
                }
                Some(_) => continue,
            }
        }
        Some(String::from_utf8_lossy(&token).into_owned())
    }
}

impl Iterator for ComTokenizer<'_> {
    type Item = String;
    fn next(&mut self) -> Option<String> {
        self.next_token()
    }
}

/// `atoi(token)`: ведущие пробелы, знак, цифры; нет цифр — 0.
pub fn c_atoi(token: &str) -> i32 {
    let bytes = token.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i] <= b' ' {
        i += 1;
    }
    let mut negative = false;
    if i < bytes.len() && (bytes[i] == b'-' || bytes[i] == b'+') {
        negative = bytes[i] == b'-';
        i += 1;
    }
    let mut value: i32 = 0;
    let mut any = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        value = value
            .wrapping_mul(10)
            .wrapping_add((bytes[i] - b'0') as i32);
        any = true;
        i += 1;
    }
    if !any {
        0
    } else if negative {
        value.wrapping_neg()
    } else {
        value
    }
}

// ---------------------------------------------------------------------------
// OverrideAlphaFactor (RAII из .cpp): на время Draw root-окна в переходе
// отключает глобальный alpha factor и возвращает его при выходе.
// ---------------------------------------------------------------------------

/// `class OverrideAlphaFactor`.
#[derive(Clone, Copy, Debug)]
pub struct OverrideAlphaFactor {
    pub b_override: bool,
    pub fl_alpha_factor: f32,
}

impl Default for OverrideAlphaFactor {
    fn default() -> Self {
        Self::new()
    }
}

impl OverrideAlphaFactor {
    pub const fn new() -> Self {
        Self { b_override: false, fl_alpha_factor: 1.0 }
    }

    /// `Override()`: если `uiStatic.enableAlphaFactor` — сохранить и отключить.
    pub fn apply<B: BackgroundBackend>(&mut self, backend: &mut B) {
        if backend.alpha_factor_enabled() {
            self.b_override = true;
            self.fl_alpha_factor = backend.alpha_factor();
            backend.disable_alpha_factor();
        }
    }

    /// Деструктор оригинала: `if (bOverride) UI_EnableAlphaFactor(fl)`.
    /// В Rust вызывается явно на всех выходах из `Draw` (single-exit).
    pub fn restore<B: BackgroundBackend>(&mut self, backend: &mut B) {
        if self.b_override {
            self.b_override = false;
            backend.enable_alpha_factor(self.fl_alpha_factor);
        }
    }
}

// ---------------------------------------------------------------------------
// Статики фона: bimage_t + s_* (BackgroundState)
// ---------------------------------------------------------------------------

/// `bimage_t` — один тайл GameUI-фона (или единственный WON splash).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BackgroundImage {
    pub h_image: HImage,
    pub coord: Point,
    pub size: Size,
}

/// Статическое состояние класса (в C — file-scope статики).
#[derive(Clone, Copy, Debug)]
pub struct BackgroundState {
    enable_logo_movie: bool,
    background_image_size: Size,
    background_count: usize,
    backgrounds: [BackgroundImage; MAX_BACKGROUNDS],
}

impl Default for BackgroundState {
    fn default() -> Self {
        Self::new()
    }
}

impl BackgroundState {
    pub const fn new() -> Self {
        Self {
            enable_logo_movie: false,
            background_image_size: Size::ZERO,
            background_count: 0,
            backgrounds: [BackgroundImage { h_image: HIMAGE_NULL, coord: Point::ZERO, size: Size::ZERO }; MAX_BACKGROUNDS],
        }
    }

    /// `ShouldDrawLogoMovie()`.
    pub const fn should_draw_logo_movie(&self) -> bool {
        self.enable_logo_movie
    }
    pub const fn background_image_size(&self) -> Size {
        self.background_image_size
    }
    /// `s_iBackgroundCount`.
    pub const fn background_count(&self) -> usize {
        self.background_count
    }
    pub const fn backgrounds(&self) -> &[BackgroundImage; MAX_BACKGROUNDS] {
        &self.backgrounds
    }
    /// Загруженные тайлы (первые `background_count`).
    pub fn loaded_backgrounds(&self) -> &[BackgroundImage] {
        &self.backgrounds[..self.background_count]
    }

    /// `LoadBackgroundImage(gamedirOnly)` — Steam/GameUI-стиль:
    /// `resource/BackgroundLayout.txt`: `resolution W H`, далее на тайл
    /// `file scaledIgnored x y`. При неудаче — `false`, уже загруженные
    /// тайлы и размеры НЕ откатываются (goto freefile в оригинале).
    pub fn load_background_image<B: BackgroundBackend>(
        &mut self,
        backend: &mut B,
        gamedir_only: bool,
    ) -> bool {
        self.background_count = 0;
        self.enable_logo_movie = false; // no logos for Steam background

        let Some(content) = backend.load_file("resource/BackgroundLayout.txt") else {
            return false;
        };
        let mut tokens = ComTokenizer::new(&content);

        // resolution at first!
        match tokens.next_token() {
            Some(token) if token == "resolution" => {}
            _ => return false,
        }
        let Some(token) = tokens.next_token() else { return false };
        self.background_image_size.w = c_atoi(&token);
        let Some(token) = tokens.next_token() else { return false };
        self.background_image_size.h = c_atoi(&token);

        // Now read all tiled background list
        while let Some(token) = tokens.next_token() {
            let mut img = BackgroundImage::default();

            if !backend.file_exists(&token, gamedir_only) {
                return false;
            }
            img.h_image = backend.pic_load(&token, PIC_NOFLIP_TGA);
            if img.h_image == HIMAGE_NULL {
                return false;
            }

            // ignore "scaled" attribute. What does it mean?
            if tokens.next_token().is_none() {
                return false;
            }
            let Some(token) = tokens.next_token() else { return false };
            img.coord.x = c_atoi(&token);
            let Some(token) = tokens.next_token() else { return false };
            img.coord.y = c_atoi(&token);

            img.size.w = backend.pic_width(img.h_image);
            img.size.h = backend.pic_height(img.h_image);

            // В C запись без проверки MAX_BACKGROUNDS (overflow при >48
            // тайлах). Здесь — fail вместо UB (см. SUMMARY NEEDS).
            if self.background_count >= MAX_BACKGROUNDS {
                return false;
            }
            self.backgrounds[self.background_count] = img;
            self.background_count += 1;
        }

        true
    }

    /// `CheckBackgroundSplash(gamedirOnly)` — WON-стиль: `ART_BACKGROUND`.
    pub fn check_background_splash<B: BackgroundBackend>(
        &mut self,
        backend: &mut B,
        gamedir_only: bool,
    ) -> bool {
        self.background_count = 0; // not a steam background
        self.enable_logo_movie = false;

        if backend.file_exists(ART_BACKGROUND, gamedir_only) {
            let h_image = backend.pic_load(ART_BACKGROUND, 0);
            if h_image == HIMAGE_NULL {
                return false;
            }

            self.backgrounds[0] = BackgroundImage {
                h_image,
                coord: Point::ZERO,
                size: Size::new(backend.pic_width(h_image), backend.pic_height(h_image)),
            };
            self.background_image_size = self.backgrounds[0].size;
            self.background_count = 1;

            if gamedir_only {
                // if we doesn't have logo.avi in gamedir we don't want to draw it
                self.enable_logo_movie = backend.file_exists("media/logo.avi", true);
            }

            return true;
        }

        false
    }

    /// `LoadBackground()`: mod (new-style, затем WON), потом base.
    /// No-op, если фон уже загружен.
    pub fn load_background<B: BackgroundBackend>(&mut self, backend: &mut B) {
        if self.background_count != 0 {
            return;
        }

        // try to load backgrounds from mod
        if self.load_background_image(backend, true) {
            backend.con_dprintf("Loading new-style background from game succeded\n");
            return; // at first check new gameui backgrounds
        }
        if self.check_background_splash(backend, true) {
            backend.con_dprintf("Loading old-style background from game succeded\n");
            return; // then check won-style
        }

        // try from base directory
        if self.load_background_image(backend, false) {
            backend.con_dprintf("Loading new-style background from base succeded\n");
            return; // gameui bgs are allowed to be inherited
        }
        if self.check_background_splash(backend, false) {
            backend.con_dprintf("Loading old-style background from base succeded\n");
        }
    }
}

// ---------------------------------------------------------------------------
// Масштабы фона (ветка #else в Draw; parallax — #if 0, намертво выключен)
// ---------------------------------------------------------------------------

/// Cover-масштаб: больший экран по пропорциям определяет общий scale.
/// `ScreenWidth * img.h > ScreenHeight * img.w` — по ширине, иначе по высоте.
pub fn background_scales(screen_width: f32, screen_height: f32, image_size: Size) -> (f32, f32) {
    if screen_width * image_size.h as f32 > screen_height * image_size.w as f32 {
        let x_scale = screen_width / image_size.w as f32;
        (x_scale, x_scale)
    } else {
        let y_scale = screen_height / image_size.h as f32;
        (y_scale, y_scale)
    }
}

// ---------------------------------------------------------------------------
// CMenuBackgroundBitmap
// ---------------------------------------------------------------------------

/// `class CMenuBackgroundBitmap : public CMenuBitmap`.
/// Поля базы (`CMenuBaseItem`/`CMenuBitmap`), используемые этим файлом.
#[derive(Clone, Debug)]
pub struct MenuBackgroundBitmap {
    /// `szPic` (`const char*`, 0 в конструкторе).
    pub sz_pic: Option<String>,
    /// `iFlags` — `QMF_INACTIVE|QMF_DISABLESCAILING`.
    pub i_flags: u32,
    /// `bForceWON` — если true, szPic рисуется вместо Steam-фона.
    /// В самом `Draw` из этого .cpp не читается; хранится для диалога.
    pub b_force_won: bool,
    /// `bForceColor` — диалоги ставят, тогда рисуется только цвет.
    pub b_force_color: bool,
    /// `pos`.
    pub pos: Point,
    /// `size`.
    pub size: Size,
    /// `colorBase` (`CColor`).
    pub color_base: CColor,
    /// `bDrawStroke`.
    pub b_draw_stroke: bool,
    /// `colorStroke` (`CColor`).
    pub color_stroke: CColor,
    /// `m_scPos` (render position).
    pub m_sc_pos: Point,
    /// `m_scSize` (render size).
    pub m_sc_size: Size,
    /// `m_pParent` (dedup-срез).
    pub parent: Option<ParentInfo>,
    /// Статики класса (см. [`BackgroundState`]).
    pub state: BackgroundState,
}

/// Имя оригинала — для поиска при интеграции.
pub type CMenuBackgroundBitmap = MenuBackgroundBitmap;

impl Default for MenuBackgroundBitmap {
    fn default() -> Self {
        Self::new()
    }
}

impl MenuBackgroundBitmap {
    /// Конструктор: `szPic=0`, `iFlags=QMF_INACTIVE|QMF_DISABLESCAILING`,
    /// `bForceWON=bForceColor=false`.
    pub fn new() -> Self {
        Self {
            sz_pic: None,
            i_flags: QMF_INACTIVE | QMF_DISABLESCAILING,
            b_force_won: false,
            b_force_color: false,
            pos: Point::ZERO,
            size: Size::ZERO,
            color_base: CColor::default(),
            color_stroke: CColor::default(),
            b_draw_stroke: false,
            m_sc_pos: Point::ZERO,
            m_sc_size: Size::ZERO,
            parent: None,
            state: BackgroundState::new(),
        }
    }

    /// `SetPicture(pic, focusPic, pressPic)` базы `CMenuBitmap`:
    /// здесь нужен только `szPic` (focus/press фону не нужны) — dedup.
    pub fn set_picture(&mut self, pic: Option<String>) {
        self.sz_pic = pic;
    }

    /// `SetInactive(bool)` override — пустая заглушка оригинала.
    pub fn set_inactive(&mut self, _inactive: bool) {}
    /// `ToggleInactive()` override — пустая заглушка оригинала.
    pub fn toggle_inactive(&mut self) {}

    /// `ShouldDrawLogoMovie()` / счётчик / размер (доступ к статикам).
    pub fn should_draw_logo_movie(&self) -> bool {
        self.state.should_draw_logo_movie()
    }
    pub fn background_count(&self) -> usize {
        self.state.background_count()
    }
    pub fn background_image_size(&self) -> Size {
        self.state.background_image_size()
    }

    /// `LoadBackground()` — см. [`BackgroundState::load_background`].
    pub fn load_background<B: BackgroundBackend>(&mut self, backend: &mut B) {
        self.state.load_background(backend);
    }

    /// `VidInit()`: растянуться на родителя (сырой размер при
    /// `QMF_DISABLESCAILING` у родителя, иначе `Size::Scale()`),
    /// `colorBase.SetDefault(0xFF505050)`, затем базовая часть
    /// [`Self::base_vid_init`].
    ///
    /// BaseItem-поля, которых нет в этом срезе (`colorFocus`/
    /// `charSize`/`m_scChSize`, `GetPositionOffset`, абсолютное
    /// позиционирование) — dedup при слиянии с W3-B149; см. REMAINING.
    pub fn vid_init<B: BackgroundBackend>(&mut self, backend: &mut B) {
        if let Some(parent) = &self.parent {
            self.pos = Point::ZERO;
            // fill parent
            if parent.flags & QMF_DISABLESCAILING != 0 {
                self.size = parent.size;
            } else {
                self.size = parent.size.scale(backend.scale_x(), backend.scale_y());
            }
        }

        self.color_base.set_default(DEFAULT_COLOR_BASE);
        self.base_vid_init(backend);
    }

    /// `CMenuBaseItem::VidInit()` (BaseItem.cpp:60-73):
    /// `CalcPosition()` + `CalcSizes()` + `SetDefault` для
    /// colorFocus/colorStroke. calc берёт экран из backend
    /// (`ScreenWidth/ScreenHeight`), scale — из backend uiStatic.
    /// colorFocus в срезе нет (dedup) — только colorStroke.
    pub fn base_vid_init<B: BackgroundBackend>(&mut self, backend: &mut B) {
        self.calc_position(backend);
        self.calc_sizes(backend);
        self.color_stroke.set_default(UI_INPUT_FG_COLOR);
    }

    /// `CMenuBaseItem::CalcPosition()` (BaseItem.cpp:154-186) без
    /// `IsAbsolutePositioned()`/`GetPositionOffset()` (dedup, W3-B149):
    /// родительское смещение не добавляется.
    fn calc_position<B: BackgroundBackend>(&mut self, backend: &mut B) {
        if self.i_flags & QMF_DISABLESCAILING != 0 {
            self.m_sc_pos = self.pos;
        } else {
            self.m_sc_pos = self.pos.scale(backend.scale_x(), backend.scale_y());
        }
        if self.m_sc_pos.x < 0 {
            let base = match &self.parent {
                Some(p) => p.size.w,
                None => backend.screen_width() as i32,
            };
            self.m_sc_pos.x = base + self.m_sc_pos.x;
        }
        if self.m_sc_pos.y < 0 {
            let base = match &self.parent {
                Some(p) => p.size.h,
                None => backend.screen_height() as i32,
            };
            self.m_sc_pos.y = base + self.m_sc_pos.y;
        }
    }

    /// `CMenuBaseItem::CalcSizes()` (BaseItem.cpp:188-220) без
    /// `m_scChSize` (в срезе поля нет — dedup).
    fn calc_sizes<B: BackgroundBackend>(&mut self, backend: &mut B) {
        if self.i_flags & QMF_DISABLESCAILING != 0 {
            self.m_sc_size = self.size;
        } else {
            self.m_sc_size = self.size.scale(backend.scale_x(), backend.scale_y());
        }
        if self.m_sc_size.w < 0 {
            let base = match &self.parent {
                Some(p) => p.size.w,
                None => backend.screen_width() as i32,
            };
            self.m_sc_size.w = base + self.m_sc_size.w - self.m_sc_pos.x;
        }
        if self.m_sc_size.h < 0 {
            let base = match &self.parent {
                Some(p) => p.size.h,
                None => backend.screen_height() as i32,
            };
            self.m_sc_size.h = base + self.m_sc_size.h - self.m_sc_pos.y;
        }
    }

    /// `DrawInGameBackground()`: чёрная заливка всего rect'а.
    fn draw_in_game_background<B: BackgroundBackend>(&self, backend: &mut B) {
        backend.fill_rect(self.m_sc_pos, self.m_sc_size, UI_COLOR_BLACK);
    }

    /// `DrawColor()`: опциональный stroke + заливка `colorBase`.
    fn draw_color<B: BackgroundBackend>(&self, backend: &mut B) {
        if self.b_draw_stroke {
            backend.draw_rectangle_ext(self.m_sc_pos, self.m_sc_size, self.color_stroke.rgba, 1);
        }
        backend.fill_rect(self.m_sc_pos, self.m_sc_size, self.color_base.rgba);
    }

    /// `DrawBackgroundLayout(p, xScale, yScale)`: каждый тайл —
    /// `(int)ceil(coord*scale)` / `(int)ceil(size*scale)`, `PIC_Set` белым
    /// (255,255,255,255), `PIC_Draw(p + d, dw, dt)`.
    fn draw_background_layout<B: BackgroundBackend>(
        &self,
        backend: &mut B,
        p: Point,
        x_scale: f32,
        y_scale: f32,
    ) {
        // iterate and draw all the background pieces
        for bimage in self.state.loaded_backgrounds() {
            let dx = (bimage.coord.x as f32 * x_scale).ceil() as i32;
            let dy = (bimage.coord.y as f32 * y_scale).ceil() as i32;
            let dw = (bimage.size.w as f32 * x_scale).ceil() as i32;
            let dt = (bimage.size.h as f32 * y_scale).ceil() as i32;

            backend.pic_set(bimage.h_image, 255, 255, 255, 255);
            backend.pic_draw(
                p.x.wrapping_add(dx),
                p.y.wrapping_add(dy),
                dw,
                dt,
            );
        }
    }

    /// `Draw()`. HACKHACK оригинала: для root-окна в переходе alpha factor
    /// игнорируется (guard восстанавливается на любом выходе, как RAII),
    /// а при `ANIM_OUT` фон не рисуется вовсе.
    pub fn draw<B: BackgroundBackend>(&self, backend: &mut B) {
        let mut alpha_factor = OverrideAlphaFactor::new();
        self.draw_inner(backend, &mut alpha_factor);
        alpha_factor.restore(backend);
    }

    fn draw_inner<B: BackgroundBackend>(
        &self,
        backend: &mut B,
        alpha_factor: &mut OverrideAlphaFactor,
    ) {
        // HACKHACK: Don't draw background for root windows, which goes out
        // and in transition; for window which goes in and in transition,
        // alpha factor should be ignored
        if let Some(parent) = &self.parent {
            if parent.is_window && parent.is_root && parent.transition.in_transition() {
                alpha_factor.apply(backend);

                if parent.transition.is_anim_out() {
                    return;
                }
            }
        }

        if self.b_force_color {
            self.draw_color(backend);
            return;
        }

        if backend.client_in_game() {
            if backend.cvar_float("cl_background") != 0.0 {
                return;
            }

            if backend.cvar_float("ui_renderworld") != 0.0 {
                self.draw_in_game_background(backend);
                return;
            }
        }

        if self.state.background_count() == 0 {
            self.draw_color(backend);
            return;
        }

        if let Some(sz_pic) = &self.sz_pic {
            backend.draw_pic(self.m_sc_pos, self.m_sc_size, UI_COLOR_WHITE, sz_pic);
            return;
        }

        // Disable parallax effect. It's just funny, but not really needed
        // (#if 0 ветка с flParallaxScale=0.02 в оригинале выключена).
        let p = Point::ZERO;

        // work out scaling factors
        let (x_scale, y_scale) = background_scales(
            backend.screen_width(),
            backend.screen_height(),
            self.state.background_image_size(),
        );

        self.draw_background_layout(backend, p, x_scale, y_scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};

    /// Записывающий backend: все вызовы — в `events` строками.
    #[derive(Default)]
    struct Rec {
        events: Vec<String>,
        files: HashSet<String>,
        // gamedir-вариант файла: (path, gamedir_only) -> существует
        files_gamedir: HashSet<(String, bool)>,
        pics: HashMap<String, (HImage, i32, i32)>,
        next_pic: HImage,
        in_game: bool,
        cvars: HashMap<String, f32>,
        screen: (f32, f32),
        scale: (f32, f32),
        alpha_enabled: bool,
        alpha: f32,
        layout_content: Option<String>,
        load_file_calls: Vec<String>,
    }

    impl Rec {
        fn new() -> Self {
            Self {
                next_pic: 100,
                screen: (800.0, 600.0),
                scale: (1.0, 1.0),
                alpha: 0.5,
                ..Self::default()
            }
        }
        fn add_pic(&mut self, name: &str, w: i32, h: i32) -> HImage {
            self.next_pic += 1;
            let handle = self.next_pic;
            self.pics.insert(name.to_string(), (handle, w, h));
            handle
        }
        fn has(&self, s: &str) -> bool {
            self.events.iter().any(|e| e == s)
        }
        fn count(&self, s: &str) -> usize {
            self.events.iter().filter(|e| *e == s).count()
        }
    }

    impl BackgroundBackend for Rec {
        fn pic_load(&mut self, name: &str, flags: u32) -> HImage {
            self.events.push(format!("pic_load:{name}:{flags}"));
            self.pics.get(name).map(|p| p.0).unwrap_or(0)
        }
        fn pic_width(&mut self, pic: HImage) -> i32 {
            self.pics.values().find(|p| p.0 == pic).map(|p| p.1).unwrap_or(0)
        }
        fn pic_height(&mut self, pic: HImage) -> i32 {
            self.pics.values().find(|p| p.0 == pic).map(|p| p.2).unwrap_or(0)
        }
        fn pic_set(&mut self, pic: HImage, r: i32, g: i32, b: i32, a: i32) {
            self.events.push(format!("pic_set:{pic}:{r},{g},{b},{a}"));
        }
        fn pic_draw(&mut self, x: i32, y: i32, w: i32, h: i32) {
            self.events.push(format!("pic_draw:{x},{y},{w},{h}"));
        }
        fn file_exists(&mut self, path: &str, gamedir_only: bool) -> bool {
            self.events.push(format!("exists:{path}:{}", gamedir_only as u8));
            self.files.contains(path) || self.files_gamedir.contains(&(path.to_string(), gamedir_only))
        }
        fn load_file(&mut self, path: &str) -> Option<String> {
            self.load_file_calls.push(path.to_string());
            self.layout_content.clone()
        }
        fn fill_rect(&mut self, pos: Point, size: Size, color: u32) {
            self.events.push(format!("fill:{},{},{}x{},#{color:08X}", pos.x, pos.y, size.w, size.h));
        }
        fn draw_rectangle_ext(&mut self, pos: Point, size: Size, color: u32, width: i32) {
            self.events.push(format!("stroke:{},{},{}x{},#{color:08X}:w{width}", pos.x, pos.y, size.w, size.h));
        }
        fn draw_pic(&mut self, pos: Point, size: Size, color: u32, pic: &str) {
            self.events.push(format!("drawpic:{pic}:{},{},{}x{},#{color:08X}", pos.x, pos.y, size.w, size.h));
        }
        fn client_in_game(&mut self) -> bool {
            self.in_game
        }
        fn cvar_float(&mut self, name: &str) -> f32 {
            *self.cvars.get(name).unwrap_or(&0.0)
        }
        fn alpha_factor_enabled(&mut self) -> bool {
            self.alpha_enabled
        }
        fn alpha_factor(&mut self) -> f32 {
            self.alpha
        }
        fn disable_alpha_factor(&mut self) {
            self.events.push("alpha_disable".to_string());
            self.alpha_enabled = false;
        }
        fn enable_alpha_factor(&mut self, factor: f32) {
            self.events.push(format!("alpha_enable:{factor}"));
            self.alpha_enabled = true;
        }
        fn scale_x(&mut self) -> f32 {
            self.scale.0
        }
        fn scale_y(&mut self) -> f32 {
            self.scale.1
        }
        fn screen_width(&mut self) -> f32 {
            self.screen.0
        }
        fn screen_height(&mut self) -> f32 {
            self.screen.1
        }
        fn con_dprintf(&mut self, message: &str) {
            self.events.push(format!("log:{message}"));
        }
    }

    fn bg() -> MenuBackgroundBitmap {
        let mut b = MenuBackgroundBitmap::new();
        b.m_sc_pos = Point::new(1, 2);
        b.m_sc_size = Size::new(640, 480);
        b
    }

    #[test]
    fn ctor_defaults() {
        let b = MenuBackgroundBitmap::new();
        assert_eq!(b.i_flags, QMF_INACTIVE | QMF_DISABLESCAILING);
        assert_eq!(b.sz_pic, None);
        assert!(!b.b_force_won && !b.b_force_color);
        assert_eq!(b.background_count(), 0);
        assert!(!b.should_draw_logo_movie());
        assert_eq!(b.background_image_size(), Size::ZERO);
    }

    #[test]
    fn set_inactive_and_toggle_are_noops() {
        let mut b = MenuBackgroundBitmap::new();
        let flags = b.i_flags;
        b.set_inactive(true);
        b.toggle_inactive();
        b.set_inactive(false);
        assert_eq!(b.i_flags, flags);
    }

    #[test]
    fn vid_init_parent_scaled_and_default_color() {
        let mut b = MenuBackgroundBitmap::new();
        b.parent = Some(ParentInfo { flags: 0, size: Size::new(320, 200), ..Default::default() });
        let mut rec = Rec::new();
        rec.scale = (2.0, 3.0);
        b.vid_init(&mut rec);
        assert_eq!(b.pos, Point::ZERO);
        assert_eq!(b.size, Size::new(640, 600));
        assert_eq!(b.color_base.rgba, DEFAULT_COLOR_BASE);
        assert!(b.color_base.is_ok());
        assert_eq!((b.color_base.r(), b.color_base.g(), b.color_base.b(), b.color_base.a()), (0x50, 0x50, 0x50, 0xFF));
    }

    #[test]
    fn vid_init_parent_disable_scaling_keeps_raw_size_and_preset_color() {
        let mut b = MenuBackgroundBitmap::new();
        b.color_base.set(0xFF112233);
        b.parent = Some(ParentInfo {
            flags: QMF_DISABLESCAILING,
            size: Size::new(320, 200),
            ..Default::default()
        });
        let mut rec = Rec::new();
        rec.scale = (2.0, 3.0);
        b.vid_init(&mut rec);
        assert_eq!(b.size, Size::new(320, 200));
        // SetDefault не перезаписывает уже заданный цвет
        assert_eq!(b.color_base.rgba, 0xFF112233);
    }

    #[test]
    fn vid_init_no_parent_keeps_size() {
        let mut b = MenuBackgroundBitmap::new();
        b.size = Size::new(10, 20);
        let mut rec = Rec::new();
        b.vid_init(&mut rec);
        assert_eq!(b.size, Size::new(10, 20));
        assert_eq!(b.color_base.rgba, DEFAULT_COLOR_BASE);
    }

    #[test]
    fn vid_init_runs_base_calc_with_disable_scaling() {
        // Фон всегда QMF_DISABLESCAILING: m_sc* = сырые pos/size,
        // отрицательные — от родителя/экрана (BaseItem.cpp:161-218).
        let mut b = MenuBackgroundBitmap::new();
        b.pos = Point::new(-10, 5);
        b.size = Size::new(-20, 40);
        let mut rec = Rec::new();
        rec.screen = (800.0, 600.0);
        b.vid_init(&mut rec);
        assert_eq!(b.m_sc_pos, Point::new(790, 5));
        assert_eq!(b.m_sc_size, Size::new(-10, 40)); // 800 + (-20) - 790 (как в C)
        assert_eq!(b.color_stroke.rgba, UI_INPUT_FG_COLOR);
    }

    #[test]
    fn vid_init_base_calc_parent_base_and_scaled() {
        // Родитель есть: отрицательный pos/size считаются от РАЗМЕРА
        // родителя (не экрана), scale — backend uiStatic.
        let mut b = MenuBackgroundBitmap::new();
        b.i_flags = 0; // без DISABLESCAILING — ветка Scale()
        b.pos = Point::new(-5, -7);
        b.size = Size::new(-30, 50);
        b.parent = Some(ParentInfo { size: Size::new(200, 100), ..Default::default() });
        let mut rec = Rec::new();
        rec.scale = (2.0, 1.0);
        rec.screen = (800.0, 600.0);
        b.vid_init(&mut rec);
        // vid_init растянул pos/size на родителя до calc:
        assert_eq!(b.pos, Point::ZERO);
        assert_eq!(b.size, Size::new(400, 100));
        assert_eq!(b.m_sc_pos, Point::new(0, 0));
        assert_eq!(b.m_sc_size, Size::new(800, 100));
    }

    #[test]
    fn draw_force_color_with_stroke() {
        let mut b = bg();
        b.b_force_color = true;
        b.b_draw_stroke = true;
        b.color_stroke.set(0xFF00FF00);
        b.color_base.set(0xFF505050);
        let mut rec = Rec::new();
        b.draw(&mut rec);
        assert_eq!(
            rec.events,
            vec![
                "stroke:1,2,640x480,#FF00FF00:w1".to_string(),
                "fill:1,2,640x480,#FF505050".to_string(),
            ]
        );
    }

    #[test]
    fn draw_no_backgrounds_falls_back_to_color() {
        let mut b = bg();
        b.color_base.set(0xFF505050);
        let mut rec = Rec::new();
        b.draw(&mut rec);
        assert_eq!(rec.count("fill:1,2,640x480,#FF505050"), 1);
    }

    #[test]
    fn draw_in_game_cl_background_skips_everything() {
        let mut b = bg();
        let mut rec = Rec::new();
        rec.in_game = true;
        rec.cvars.insert("cl_background".to_string(), 1.0);
        rec.cvars.insert("ui_renderworld".to_string(), 1.0);
        b.draw(&mut rec);
        assert!(rec.events.is_empty());
    }

    #[test]
    fn draw_in_game_renderworld_black_fill() {
        let mut b = bg();
        let mut rec = Rec::new();
        rec.in_game = true;
        rec.cvars.insert("ui_renderworld".to_string(), 1.0);
        b.draw(&mut rec);
        assert_eq!(rec.events, vec!["fill:1,2,640x480,#80000000".to_string()]);
    }

    #[test]
    fn draw_anim_out_root_window_draws_nothing_and_restores_alpha() {
        let mut b = bg();
        b.b_force_color = true;
        b.parent = Some(ParentInfo {
            is_window: true,
            is_root: true,
            transition: EAnimation::AnimOut,
            ..Default::default()
        });
        let mut rec = Rec::new();
        rec.alpha_enabled = true;
        rec.alpha = 0.5;
        b.draw(&mut rec);
        assert_eq!(rec.events, vec!["alpha_disable".to_string(), "alpha_enable:0.5".to_string()]);
    }

    #[test]
    fn draw_anim_in_root_window_ignores_alpha_but_restores_it() {
        let mut b = bg();
        b.b_force_color = true;
        b.color_base.set(0xFF505050);
        b.parent = Some(ParentInfo {
            is_window: true,
            is_root: true,
            transition: EAnimation::AnimIn,
            ..Default::default()
        });
        let mut rec = Rec::new();
        rec.alpha_enabled = true;
        rec.alpha = 0.25;
        b.draw(&mut rec);
        assert_eq!(
            rec.events,
            vec![
                "alpha_disable".to_string(),
                "fill:1,2,640x480,#FF505050".to_string(),
                "alpha_enable:0.25".to_string(),
            ]
        );
    }

    #[test]
    fn draw_non_root_transition_window_keeps_alpha() {
        let mut b = bg();
        b.b_force_color = true;
        b.color_base.set(0xFF505050);
        b.parent = Some(ParentInfo {
            is_window: true,
            is_root: false,
            transition: EAnimation::AnimOut,
            ..Default::default()
        });
        let mut rec = Rec::new();
        rec.alpha_enabled = true;
        b.draw(&mut rec);
        assert!(!rec.has("alpha_disable"));
        assert!(rec.has("fill:1,2,640x480,#FF505050"));
    }

    #[test]
    fn scales_both_branches() {
        // 800*50=40000 > 600*100=60000? нет -> по высоте: 600/50=12
        assert_eq!(background_scales(800.0, 600.0, Size::new(100, 50)), (12.0, 12.0));
        // 800*200=160000 > 600*100=60000 -> по ширине: 800/100=8
        assert_eq!(background_scales(800.0, 600.0, Size::new(100, 200)), (8.0, 8.0));
        // равенство -> else ветка (строго >)
        assert_eq!(background_scales(800.0, 600.0, Size::new(80, 60)), (10.0, 10.0));
    }

    fn b_with_tiles() -> MenuBackgroundBitmap {
        let mut b = bg();
        b.state.background_image_size = Size::new(100, 50);
        b.state.backgrounds[0] = BackgroundImage {
            h_image: 7,
            coord: Point::new(10, 5),
            size: Size::new(33, 21),
        };
        b.state.backgrounds[1] = BackgroundImage {
            h_image: 8,
            coord: Point::new(0, 0),
            size: Size::new(100, 50),
        };
        b.state.background_count = 2;
        b
    }

    #[test]
    fn draw_layout_ceil_math() {
        let b = b_with_tiles();
        let mut rec = Rec::new();
        rec.screen = (250.0, 200.0);
        // 250*50=12500 > 200*100=20000? нет -> yScale=200/50=4, xScale=4
        b.draw(&mut rec);
        // tile0: dx=ceil(40)=40, dy=ceil(20)=20, dw=ceil(132)=132, dt=ceil(84)=84
        assert!(rec.has("pic_set:7:255,255,255,255"));
        assert!(rec.has("pic_draw:40,20,132,84"));
        assert!(rec.has("pic_draw:0,0,400,200"));
    }

    #[test]
    fn draw_layout_ceil_fractional_scale() {
        let b = b_with_tiles();
        let mut rec = Rec::new();
        // image 100x50, screen 1024x768: 1024*50=51200 > 768*100=76800? нет
        // yScale = 768/50 = 15.36
        rec.screen = (1024.0, 768.0);
        b.draw(&mut rec);
        // dx=ceil(10*15.36)=ceil(153.6)=154, dy=ceil(5*15.36)=77,
        // dw=ceil(33*15.36)=ceil(506.88)=507, dt=ceil(21*15.36)=ceil(322.56)=323
        assert!(rec.has("pic_draw:154,77,507,323"), "events: {:?}", rec.events);
    }

    #[test]
    fn draw_szpic_wins_over_layout() {
        let mut b = b_with_tiles();
        b.b_force_won = true;
        b.set_picture(Some("gfx/shell/splash.bmp".to_string()));
        let mut rec = Rec::new();
        b.draw(&mut rec);
        assert_eq!(
            rec.events,
            vec!["drawpic:gfx/shell/splash.bmp:1,2,640x480,#FFFFFFFF".to_string()]
        );
    }

    const LAYOUT: &str = "// comment before\nresolution 640 480\n\"gfx/bg/a.tga\" scaled 0 0\ngfx/bg/b.tga whatever 100 50\n";

    fn rec_with_layout() -> Rec {
        let mut rec = Rec::new();
        rec.layout_content = Some(LAYOUT.to_string());
        rec.files.insert("gfx/bg/a.tga".to_string());
        rec.files.insert("gfx/bg/b.tga".to_string());
        rec.add_pic("gfx/bg/a.tga", 320, 240);
        rec.add_pic("gfx/bg/b.tga", 100, 50);
        rec
    }

    #[test]
    fn load_background_image_success() {
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = rec_with_layout();
        assert!(b.state.load_background_image(&mut rec, true));
        assert_eq!(b.state.background_image_size(), Size::new(640, 480));
        assert_eq!(b.state.background_count(), 2);
        assert_eq!(b.state.backgrounds[0].coord, Point::new(0, 0));
        assert_eq!(b.state.backgrounds[0].size, Size::new(320, 240));
        assert_eq!(b.state.backgrounds[1].coord, Point::new(100, 50));
        assert_eq!(b.state.backgrounds[1].size, Size::new(100, 50));
        assert!(!b.state.should_draw_logo_movie());
        // PIC_Load именно с PIC_NOFLIP_TGA (4)
        assert!(rec.has("pic_load:gfx/bg/a.tga:4"));
    }

    #[test]
    fn load_background_image_no_file() {
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = Rec::new();
        assert!(!b.state.load_background_image(&mut rec, false));
        assert_eq!(rec.load_file_calls, vec!["resource/BackgroundLayout.txt".to_string()]);
        assert_eq!(b.state.background_count(), 0);
    }

    #[test]
    fn load_background_image_bad_first_token() {
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = Rec::new();
        rec.layout_content = Some("resolutio 640 480".to_string());
        assert!(!b.state.load_background_image(&mut rec, true));
        assert_eq!(b.state.background_image_size(), Size::ZERO);
    }

    #[test]
    fn load_background_image_missing_tile_file_keeps_partial_state() {
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = rec_with_layout();
        rec.files.remove("gfx/bg/b.tga");
        assert!(!b.state.load_background_image(&mut rec, true));
        // goto freefile: первый тайл уже в массиве, размер уже прочитан
        assert_eq!(b.state.background_count(), 1);
        assert_eq!(b.state.background_image_size(), Size::new(640, 480));
    }

    #[test]
    fn load_background_image_pic_load_failure() {
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = rec_with_layout();
        rec.pics.remove("gfx/bg/a.tga");
        assert!(!b.state.load_background_image(&mut rec, true));
        assert_eq!(b.state.background_count(), 0);
    }

    #[test]
    fn load_background_image_truncated_mid_tile() {
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = Rec::new();
        rec.layout_content = Some("resolution 640 480 gfx/bg/a.tga scaled 5".to_string());
        rec.files.insert("gfx/bg/a.tga".to_string());
        rec.add_pic("gfx/bg/a.tga", 10, 10);
        assert!(!b.state.load_background_image(&mut rec, true));
        assert_eq!(b.state.background_count(), 0);
    }

    #[test]
    fn check_splash_success_gamedir_logo() {
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = Rec::new();
        rec.files.insert(ART_BACKGROUND.to_string());
        rec.files.insert("media/logo.avi".to_string());
        rec.add_pic(ART_BACKGROUND, 640, 480);
        assert!(b.state.check_background_splash(&mut rec, true));
        assert_eq!(b.state.background_count(), 1);
        assert_eq!(b.state.background_image_size(), Size::new(640, 480));
        assert_eq!(b.state.backgrounds[0].coord, Point::ZERO);
        assert!(b.state.should_draw_logo_movie());
    }

    #[test]
    fn check_splash_base_no_logo_check_and_missing() {
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = Rec::new();
        assert!(!b.state.check_background_splash(&mut rec, false));
        rec.files.insert(ART_BACKGROUND.to_string());
        rec.files.insert("media/logo.avi".to_string());
        rec.add_pic(ART_BACKGROUND, 320, 200);
        assert!(b.state.check_background_splash(&mut rec, false));
        assert!(!b.state.should_draw_logo_movie()); // logo только при gamedirOnly
    }

    #[test]
    fn load_background_prefers_game_new_style() {
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = rec_with_layout();
        b.load_background(&mut rec);
        assert_eq!(b.state.background_count(), 2);
        assert!(rec.has("log:Loading new-style background from game succeded\n"));
    }

    #[test]
    fn load_background_falls_back_to_base_splash() {
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = Rec::new();
        rec.files_gamedir.insert((ART_BACKGROUND.to_string(), false));
        rec.add_pic(ART_BACKGROUND, 640, 480);
        b.load_background(&mut rec);
        assert_eq!(b.state.background_count(), 1);
        assert!(rec.has("log:Loading old-style background from base succeded\n"));
    }

    #[test]
    fn load_background_noop_when_already_loaded() {
        let mut b = b_with_tiles();
        let mut rec = Rec::new();
        b.load_background(&mut rec);
        assert!(rec.load_file_calls.is_empty());
        assert!(rec.events.is_empty());
    }

    #[test]
    fn tokenizer_semantics() {
        let mut t = ComTokenizer::new("  // c\n\"a b\" {x} token, 'q' a{b \"esc\\\"q\" tail");
        let got: Vec<String> = t.by_ref().collect();
        assert_eq!(
            got,
            vec!["a b", "{", "x", "}", "token", ",", "'", "q", "'", "a", "{", "b", "esc\"q", "tail"]
        );
        assert_eq!(t.next_token(), None);
    }

    #[test]
    fn tokenizer_eof_in_quote_returns_partial() {
        let mut t = ComTokenizer::new("\"unterminated");
        assert_eq!(t.next_token(), Some("unterminated".to_string()));
        assert_eq!(t.next_token(), None);
    }

    #[test]
    fn c_atoi_semantics() {
        assert_eq!(c_atoi("640"), 640);
        assert_eq!(c_atoi("-12x"), -12);
        assert_eq!(c_atoi("  +7"), 7);
        assert_eq!(c_atoi("abc"), 0);
        assert_eq!(c_atoi(""), 0);
        assert_eq!(c_atoi("-"), 0);
    }

    #[test]
    fn noop_backend_smoke() {
        let mut b = MenuBackgroundBitmap::new();
        let mut backend = NoopBackgroundBackend;
        b.vid_init(&mut backend);
        b.draw(&mut backend);
        b.load_background(&mut backend);
        assert_eq!(b.state.background_count(), 0);
    }

    // --- FULL MENU recording-тесты (публичный Recording-Backend) ---

    #[test]
    fn full_recording_background_draw_color() {
        // Нет тайлов и нет szPic -> DrawColor: fill_rect(colorBase).
        let mut b = MenuBackgroundBitmap::new();
        let mut rec = RecordingBackgroundBackend::new();
        b.draw(&mut rec);
        assert_eq!(rec.fill_rects.len(), 1);
        assert_eq!(rec.fill_rects[0].2, b.color_base.rgba);
        assert!(rec.pic_draws.is_empty() && rec.draw_pics.is_empty());
    }

    #[test]
    fn full_recording_background_draw_pic_white() {
        // C Draw: ветка szPic достижима только когда тайлов >0
        // (background_count==0 -> DrawColor раньше). Загружаем 1 тайл
        // через публичный load_background_image на Rec-backend-подобном
        // окружении, затем рисуем Recording-backend'ом.
        let mut b = MenuBackgroundBitmap::new();
        b.set_picture(Some("gfx/shell/splash.bmp".to_owned()));
        // Подделываем загруженный тайл напрямую в state (тест только;
        // поля state — приватные, тест в том же модуле видит).
        b.state.backgrounds[0].h_image = 42;
        b.state.backgrounds[0].coord = Point::new(0, 0);
        b.state.backgrounds[0].size = Size::new(100, 100);
        b.state.background_count = 1;
        let mut rec = RecordingBackgroundBackend::new();
        b.draw(&mut rec);
        assert_eq!(rec.draw_pics.len(), 1);
        assert_eq!(rec.draw_pics[0].3, "gfx/shell/splash.bmp");
        assert_eq!(rec.draw_pics[0].2, 0xFFFF_FFFF);
    }
}
