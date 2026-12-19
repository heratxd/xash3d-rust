//! Порт `xash3d/engine/client/console.c` (2096 строк) без рендера.
//!
//! Реально перенесено: кольцевой текстовый буфер консоли (131072 ячеек
//! `short`, wrap по `linewidth`, `\r`/`\n`, color-string `^N`), resize-reflow,
//! page/top/bottom-скролл, notify-записи, CP1251/CP1252 UTF-декодер (stateful,
//! как статики в C), редактирование полей ввода (`field_t`), история команд
//! (64 слота, включая кваки сохранения in-progress строки), `Key_Console` /
//! `Key_Message` как чистые функции с возвратом эффекта, tab-completion
//! (логика из `con_utils.c:Con_CompleteCommand`, вызываемой из console.c).
//!
//! Типы движка вынесены локально и помечены `dedup`: их общие версии должны
//! жить в одном месте при сборке полного движка.
//! Рендер/шрифты/ввод ОС — трейты [`Renderer`], [`FontMetrics`],
//! [`FontLoader`], [`Clipboard`], [`CommandSource`]; дефолтные draw/font-вызовы
//! трейтов — нейтральные no-op/`0`/`false` без паник (REALIZATION, см. SUMMARY.md).
//! Поверх трейтов лежат готовые реальные реализации RUNTIME-прохода:
//! [`BitmapMenuFontLoader`] (BitmapFont из W3-B169 + BMP из W3-B138) и
//! [`GlConsoleRenderer`] (текстурированные квады через `GlBackend` из W3-B003).

// ===========================================================================
// Константы (dedup: общие константы движка)
// ===========================================================================

pub const CON_TIMES: usize = 5;
pub const COLOR_DEFAULT: u8 = b'7';
pub const CON_HISTORY: usize = 64;
pub const MAX_DBG_NOTIFY: usize = 128;
pub const CON_NUMFONTS: usize = 3;
pub const CON_TEXTSIZE: usize = 131_072;
pub const CON_TEXTSIZE_I: i32 = 131_072;
/// dedup: `MAX_STRING` из common.h
pub const MAX_STRING: usize = 256;
pub const MAX_FIELD_LEN: usize = MAX_STRING - 1;
pub const QCHAR_WIDTH: i32 = 16;
pub const CON_MAXCMDS: usize = 4096;

// Коды клавиш из keydefs.h (dedup: keydefs.h)
pub const K_TAB: i32 = 9;
pub const K_ENTER: i32 = 13;
pub const K_ESCAPE: i32 = 27;
pub const K_BACKSPACE: i32 = 127;
pub const K_UPARROW: i32 = 128;
pub const K_DOWNARROW: i32 = 129;
pub const K_LEFTARROW: i32 = 130;
pub const K_RIGHTARROW: i32 = 131;
pub const K_INS: i32 = 147;
pub const K_DEL: i32 = 148;
pub const K_PGDN: i32 = 149;
pub const K_PGUP: i32 = 150;
pub const K_HOME: i32 = 151;
pub const K_END: i32 = 152;
pub const K_KP_ENTER: i32 = 169;
pub const K_KP_INS: i32 = 170;
pub const K_MWHEELDOWN: i32 = 239;
pub const K_MWHEELUP: i32 = 240;

// ===========================================================================
// Минимальные типы движка (dedup)
// ===========================================================================

/// dedup: `rgba_t` (byte[4]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Rgba([r, g, b, a])
    }
    pub fn r(&self) -> u8 {
        self.0[0]
    }
    pub fn g(&self) -> u8 {
        self.0[1]
    }
    pub fn b(&self) -> u8 {
        self.0[2]
    }
    pub fn a(&self) -> u8 {
        self.0[3]
    }
    pub fn set_a(&mut self, a: u8) {
        self.0[3] = a;
    }
}

/// C: `g_color_table[8]`, индекс 7 — настраиваемый пользователем default.
pub const COLOR_TABLE_DEFAULT: [Rgba; 8] = [
    Rgba::new(0, 0, 0, 255),
    Rgba::new(255, 0, 0, 255),
    Rgba::new(0, 255, 0, 255),
    Rgba::new(255, 255, 0, 255),
    Rgba::new(0, 0, 255, 255),
    Rgba::new(0, 255, 255, 255),
    Rgba::new(255, 0, 255, 255),
    Rgba::new(240, 180, 24, 255),
];

/// dedup: `rectf_t` (con_rect).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// dedup: `key_dest` (key_game/key_console/key_message/key_menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyDest {
    Game,
    Console,
    Message,
    Menu,
}

/// dedup: `cls.state` (подмножество, нужное консоли).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientState {
    Uninitialized,
    Disconnected,
    Connecting,
    Connected,
    Active,
    Cinematic,
}

/// dedup: модификаторы клавиш (в C — `Key_IsDown(K_CTRL/K_SHIFT)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyMods {
    pub ctrl: bool,
    pub shift: bool,
}

// ===========================================================================
// Цветовые строки: IsColorString / ColorIndex (common.h)
// ===========================================================================

/// C: `(p && *p=='^' && *(p+1) && *(p+1)>='0' && *(p+1)<='9')`.
pub fn is_color_string(bytes: &[u8], pos: usize) -> bool {
    pos + 1 < bytes.len()
        && bytes[pos] == b'^'
        && bytes[pos + 1] != 0
        && (b'0'..=b'9').contains(&bytes[pos + 1])
}

/// C: `(((c)-'0') & 7)`.
pub fn color_index(c: u8) -> u8 {
    c.wrapping_sub(b'0') & 7
}

/// C: `bound(0, v, 255)` — clamp для MakeRGBA.
pub fn bound255(v: i32) -> u8 {
    v.clamp(0, 255) as u8
}

/// C: `Con_StringLength` — длина без color-префиксов (в байтах, не в символах).
pub fn con_string_length(bytes: &[u8]) -> i32 {
    let mut len = 0i32;
    let mut i = 0usize;
    while i < bytes.len() && bytes[i] != 0 {
        if is_color_string(bytes, i) {
            i += 2;
            continue;
        }
        len += 1;
        i += 1;
    }
    len
}

const fn default_cell() -> i16 {
    ((7i16) << 8) | (' ' as i16)
}
const DEFAULT_CELL: i16 = default_cell();

fn mod_pos(v: i64, total: i64) -> usize {
    if total <= 0 {
        0
    } else {
        v.rem_euclid(total) as usize
    }
}

fn tolower_i32(key: i32) -> i32 {
    if (b'A' as i32..=b'Z' as i32).contains(&key) {
        key + 32
    } else {
        key
    }
}

// ===========================================================================
// field_t — поле ввода (dedup: common.h field_t)
// Буфер в C — `char[MAX_STRING]` с NUL; здесь Vec<u8> без терминатора,
// cursor/scroll/widthInChars — i32, как в C (scroll может уходить в минус
// после Ctrl-E — квак сохранён).
// ===========================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub buffer: Vec<u8>,
    pub cursor: i32,
    pub scroll: i32,
    pub width_in_chars: i32,
}

impl Default for Field {
    fn default() -> Self {
        Field {
            buffer: Vec::new(),
            cursor: 0,
            scroll: 0,
            width_in_chars: 0,
        }
    }
}

impl Field {
    pub fn new(width_in_chars: i32) -> Self {
        Field {
            width_in_chars,
            ..Default::default()
        }
    }
    pub fn len(&self) -> i32 {
        self.buffer.len() as i32
    }
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }
    pub fn text_str(&self) -> String {
        String::from_utf8_lossy(&self.buffer).into_owned()
    }
    /// Установка буфера с капом MAX_STRING-1 (как char[256] с NUL).
    pub fn set_text_bytes(&mut self, bytes: &[u8]) {
        let n = bytes.len().min(MAX_FIELD_LEN);
        self.buffer.clear();
        self.buffer.extend_from_slice(&bytes[..n]);
        if self.cursor > self.len() {
            self.cursor = self.len();
        }
        if self.cursor < 0 {
            self.cursor = 0;
        }
    }
    pub fn set_text(&mut self, s: &str) {
        self.set_text_bytes(s.as_bytes());
    }
    fn clamp_cursor(&mut self) {
        if self.cursor < 0 {
            self.cursor = 0;
        }
        if self.cursor > self.len() {
            self.cursor = self.len();
        }
    }
}

/// C: `Con_ClearField`.
pub fn field_clear(edit: &mut Field) {
    edit.buffer.clear();
    edit.cursor = 0;
    edit.scroll = 0;
}

// ===========================================================================
// Трейты окружения (dedup)
// ===========================================================================

/// dedup: системный буфер обмена (`Sys_GetClipboardData`).
pub trait Clipboard {
    fn get(&self) -> Option<Vec<u8>>;
}

/// Пустой буфер обмена (dedicated/тесты по умолчанию).
#[derive(Clone, Copy, Debug, Default)]
pub struct EmptyClipboard;
impl Clipboard for EmptyClipboard {
    fn get(&self) -> Option<Vec<u8>> {
        None
    }
}

/// Статичный буфер обмена для тестов/CLI.
#[derive(Clone, Debug, Default)]
pub struct StaticClipboard(pub Vec<u8>);
impl Clipboard for StaticClipboard {
    fn get(&self) -> Option<Vec<u8>> {
        if self.0.is_empty() {
            None
        } else {
            Some(self.0.clone())
        }
    }
}

/// Метрики шрифта (dedup: `cl_font_t` — только нужное консоли).
pub trait FontMetrics {
    fn char_width(&self, ch: u8) -> i32;
    fn char_height(&self) -> i32;
    fn is_valid(&self) -> bool;
}

/// dedup: `cl_font_t` (минимальный).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConsoleFont {
    pub valid: bool,
    pub has_texture: bool,
    pub char_widths: [i32; 256],
    pub char_height: i32,
}

impl Default for ConsoleFont {
    fn default() -> Self {
        ConsoleFont {
            valid: false,
            has_texture: false,
            char_widths: [0; 256],
            char_height: 0,
        }
    }
}

impl FontMetrics for ConsoleFont {
    fn char_width(&self, ch: u8) -> i32 {
        self.char_widths[ch as usize]
    }
    fn char_height(&self) -> i32 {
        self.char_height
    }
    fn is_valid(&self) -> bool {
        self.valid
    }
}

/// Загрузка/парсинг консольных шрифтов (`Con_LoadConsoleFont`: GL-текстура +
/// qfont_t из fonts.wad). Нейтральный дефолт (REALIZATION): `false` и шрифт не
/// трогается — `Console::load_conchars` в этом случае просто не сохраняет слот,
/// выбор текущего шрифта по размеру экрана происходит как обычно. Настоящий
/// парсинг/GL-текстуру подставляет интегратор своим impl-ом трейта.
pub trait FontLoader {
    fn load_font(&mut self, _index: usize, _font: &mut ConsoleFont) -> bool {
        false
    }
}

/// Рендерер консоли. Нейтральные дефолты (REALIZATION): `draw_character` не
/// рисует пикселей и возвращает `0` (advance не добавляет; геометрию строк
/// внутренняя логика считает по `FontMetrics::char_width`, а не по возврату
/// рендерера), `draw_background` — no-op. Реальный GL-вызов
/// (`R_DrawStretchPic`/`Con_DrawSolidConsole`) — impl интегратора.
pub trait Renderer {
    fn draw_character(&mut self, _x: i32, _y: i32, _ch: u8, _color: Rgba) -> i32 {
        0
    }
    fn draw_background(&mut self, _rect: RectF, _black: bool, _alpha: u8) {}
    /// Сброс цвета в белый (`pglColor4ub(255,255,255,255)` в конце строк).
    fn set_color(&mut self, _color: Rgba) {}
}

/// Нейтральный no-op рендерер (имя сохранено для совместимости API): draw-вызовы
/// ничего не рисуют, геометрия консоли считается как обычно.
#[derive(Clone, Copy, Debug, Default)]
pub struct TodoRenderer;
impl Renderer for TodoRenderer {}

// ===========================================================================
// RUNTIME: реальный bitmap-шрифт (W3-B169/W3-B138) + GL-квады (W3-B003)
// ===========================================================================

/// Имя GL-текстуры листа меню-шрифта (`PIC_Load` в BitmapFont.cpp:41).
pub const MENU_FONT_TEXTURE_NAME: &str = w3_b169::SYSTEM_FONT_NAME;

/// `GL_TEXTURE_2D` (цель glBindTexture/glTexImage2D; в W3-B003 есть только
/// `GL_TEXTURE` — кэп textured-состояния, не цель бинда).
pub const GL_TEXTURE_2D_TARGET: u32 = 0x0B65;
/// `GL_LINEAR` (glTexParameteri MIN/MAG_FILTER).
pub const GL_LINEAR_FILTER: i32 = 0x2601;
/// `GL_CLAMP_TO_EDGE` (glTexParameteri WRAP_*).
pub const GL_CLAMP_TO_EDGE_WRAP: i32 = 0x812F;
/// `GL_RGBA` (internal/format glTexImage2D).
pub const GL_RGBA_FORMAT: u32 = 0x1908;
/// `GL_UNSIGNED_BYTE` (type glTexImage2D).
pub const GL_UNSIGNED_BYTE_TYPE: u32 = 0x1401;

/// PIC_*-backend для [`w3_b169::BitmapFont`]: `pic_load` реально валидирует
/// BMP через W3-B138 (заголовок + 256x256) и возвращает ненулевой хэндл,
/// `pic_width/pic_height` отдают размеры из заголовка. Запись вызовов —
/// для тестов/диагностики; пиксельный `PIC_Draw*` в загрузке не зовётся.
#[derive(Clone, Debug, Default)]
pub struct MenuPicBackend {
    pub handle: w3_b169::HIMAGE,
    pub load_calls: usize,
    pub loaded_name: Option<String>,
    pub loaded_len: usize,
    pub last_set_color: Option<[i32; 4]>,
    pub draw_calls: u64,
}

impl w3_b169::BitmapFontBackend for MenuPicBackend {
    fn pic_load(&mut self, name: &str, data: &[u8], _flags: i32) -> w3_b169::HIMAGE {
        self.load_calls += 1;
        self.loaded_name = Some(name.to_string());
        self.loaded_len = data.len();
        let ok = w3_b138::parse_menu_font_bmp_header(data)
            .map(|h| {
                h.width == w3_b138::MENU_FONT_WIDTH
                    && h.height == w3_b138::MENU_FONT_HEIGHT
                    && (h.data_offset as usize) <= data.len()
            })
            .unwrap_or(false);
        self.handle = if ok { 1 } else { 0 };
        self.handle
    }
    fn pic_width(&mut self, h_pic: w3_b169::HIMAGE) -> i32 {
        if h_pic != 0 {
            w3_b138::MENU_FONT_WIDTH
        } else {
            0
        }
    }
    fn pic_height(&mut self, h_pic: w3_b169::HIMAGE) -> i32 {
        if h_pic != 0 {
            w3_b138::MENU_FONT_HEIGHT
        } else {
            0
        }
    }
    fn pic_set(&mut self, _h_pic: w3_b169::HIMAGE, r: i32, g: i32, b: i32, a: i32) {
        self.last_set_color = Some([r, g, b, a]);
    }
    fn pic_draw_trans(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _rect: &w3_b169::WRect) {
        self.draw_calls += 1;
    }
    fn pic_draw_additive(&mut self, _x: i32, _y: i32, _w: i32, _h: i32, _rect: &w3_b169::WRect) {
        self.draw_calls += 1;
    }
    fn con_dprintf(&mut self, _msg: &str) {}
}

/// Реальный декодер встроенного меню-BMP (W3-B138) в RGBA8888, строки
/// сверху вниз (BMP хранит снизу вверх — разворачиваем). Пиксель листа —
/// серая палитра 0x00..0xFF: глиф белый на чёрном, поэтому RGBA =
/// `(255,255,255, gray)`: чёрный фон листа прозрачен, белый глиф тонируется
/// текущим `glColor` (как `PIC_Set`+`PIC_DrawTrans` в BitmapFont.cpp).
/// `None` — только при битом вложенном BMP (в норме недостижимо: данные
/// W3-B138 верифицированы), паники нет.
pub fn decode_menu_font_rgba() -> Option<Vec<u8>> {
    let header = w3_b138::MENU_FONT_BMP_HEADER;
    let w = header.width;
    let h = header.height.abs();
    if w <= 0 || h <= 0 || header.bits_per_pixel != 4 {
        return None;
    }
    let data = w3_b138::bmp_pixel_data(&w3_b138::MENU_FONT_BMP)?;
    // BMP-строки 4bpp добиваются до кратного 4 байт.
    let row_bytes = (((w * header.bits_per_pixel as i32) + 31) / 32 * 4) as usize;
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y_top in 0..h {
        let src_row = (h - 1 - y_top) as usize;
        for x in 0..w {
            let byte = *data.get(src_row * row_bytes + (x / 2) as usize)?;
            let nibble = if x % 2 == 0 { byte >> 4 } else { byte & 0x0F };
            let pal = w3_b138::menu_font_palette_entry(nibble as usize)?;
            let gray = pal[2]; // палитра серая: [B,G,R,_] все равны
            let i = ((y_top * w + x) * 4) as usize;
            out[i] = 255;
            out[i + 1] = 255;
            out[i + 2] = 255;
            out[i + 3] = gray;
        }
    }
    Some(out)
}

/// Конкретный [`FontLoader`] на bitmap-листе: создаёт [`w3_b169::BitmapFont`]
/// из `MENU_FONT_BMP` (W3-B138) через [`MenuPicBackend`], ширины глифов —
/// `GetCharABCWidths` (в W3-B169: advance = `tall/2` при живом хэндле),
/// высота — `GetHeight()`. Заодно декодирует лист в RGBA ([`decode_menu_font_rgba`],
/// кэш в `decoded_rgba`) — его хост грузит в GL-текстуру
/// [`upload_menu_font_texture`]. Провал (индекс вне 0..CON_NUMFONTS, tall<=0,
/// битый BMP) → `false`, целевой `ConsoleFont` не трогается.
#[derive(Clone, Debug)]
pub struct BitmapMenuFontLoader {
    pub backend: MenuPicBackend,
    pub bitmap_font: w3_b169::BitmapFont,
    /// Высота глифа (tall) по индексу шрифта 0/1/2 — параметр хоста;
    /// дефолт [16,24,32] (ширины = tall/2: 8/12/16).
    pub tall_by_index: [i32; CON_NUMFONTS],
    decoded_rgba: Option<Vec<u8>>,
}

impl Default for BitmapMenuFontLoader {
    fn default() -> Self {
        Self::with_talls([16, 24, 32])
    }
}

impl BitmapMenuFontLoader {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_talls(tall_by_index: [i32; CON_NUMFONTS]) -> Self {
        BitmapMenuFontLoader {
            backend: MenuPicBackend::default(),
            bitmap_font: w3_b169::BitmapFont::new(),
            tall_by_index,
            decoded_rgba: None,
        }
    }
    /// Декодированный RGBA листа (декод при первом обращении, кэш внутри).
    pub fn decoded_rgba(&mut self) -> Option<&[u8]> {
        if self.decoded_rgba.is_none() {
            self.decoded_rgba = decode_menu_font_rgba();
        }
        self.decoded_rgba.as_deref()
    }
    /// Размеры листа из заголовка BMP (256x256).
    pub fn sheet_size(&self) -> (i32, i32) {
        (w3_b138::MENU_FONT_WIDTH, w3_b138::MENU_FONT_HEIGHT)
    }
}

impl FontLoader for BitmapMenuFontLoader {
    fn load_font(&mut self, index: usize, font: &mut ConsoleFont) -> bool {
        let Some(&tall) = self.tall_by_index.get(index) else {
            return false;
        };
        if tall <= 0 {
            return false;
        }
        let mut bf = w3_b169::BitmapFont::new();
        let ok = bf.create(
            &mut self.backend,
            &w3_b138::MENU_FONT_BMP,
            w3_b169::SYSTEM_FONT_NAME,
            tall,
            0,
            0,
            0.0,
            0,
            0,
            0.0,
            0,
        );
        if !ok {
            return false;
        }
        let mut widths = [0i32; 256];
        for (ch, w) in widths.iter_mut().enumerate() {
            let (a, b, c) = bf.get_char_abc_widths(ch as i32);
            *w = (a + b + c).max(0);
        }
        let height = bf.get_height();
        if height <= 0 || widths[b'A' as usize] <= 0 {
            return false;
        }
        let Some(rgba) = decode_menu_font_rgba() else {
            return false;
        };
        self.decoded_rgba = Some(rgba);
        self.bitmap_font = bf;
        *font = ConsoleFont {
            valid: true,
            has_texture: true,
            char_widths: widths,
            char_height: height,
        };
        true
    }
}

// ---- прямой GL FFI (подмножество в стиле W3-B003 RealGl) ----
// Вызывается ТОЛЬКО явным действием хоста при текущем GL-контексте
// (upload / renderer с direct-bind). Автоматически из draw-путей без
// включённого флага не зовётся — headless-вызовы безопасны.

#[link(name = "GL")]
extern "C" {
    fn glBindTexture(target: u32, texture: u32);
    fn glGenTextures(n: i32, textures: *mut u32);
    fn glTexImage2D(
        target: u32,
        level: i32,
        internal_format: i32,
        width: i32,
        height: i32,
        border: i32,
        format: u32,
        ty: u32,
        pixels: *const u8,
    );
    fn glTexParameteri(target: u32, pname: u32, param: i32);
}

/// Реальная загрузка RGBA-листа в новую GL-текстуру (LINEAR,
/// CLAMP_TO_EDGE). Требует ТЕКУЩИЙ GL-контекст у вызывающего (хост создаёт
/// контекст — как RealGl в W3-B003). Без контекста/при плохом размере →
/// 0, паники нет; вызывающая сторона в тестах без дисплея эту функцию не зовёт.
pub fn upload_menu_font_texture(rgba: &[u8], width: i32, height: i32) -> u32 {
    if width <= 0 || height <= 0 || rgba.len() < (width * height * 4) as usize {
        return 0;
    }
    unsafe {
        let mut tex: u32 = 0;
        glGenTextures(1, &mut tex);
        if tex == 0 {
            return 0;
        }
        glBindTexture(GL_TEXTURE_2D_TARGET, tex);
        glTexParameteri(GL_TEXTURE_2D_TARGET, 0x2801, GL_LINEAR_FILTER); // GL_TEXTURE_MIN_FILTER
        glTexParameteri(GL_TEXTURE_2D_TARGET, 0x2800, GL_LINEAR_FILTER); // GL_TEXTURE_MAG_FILTER
        glTexParameteri(GL_TEXTURE_2D_TARGET, 0x2802, GL_CLAMP_TO_EDGE_WRAP); // WRAP_S
        glTexParameteri(GL_TEXTURE_2D_TARGET, 0x2803, GL_CLAMP_TO_EDGE_WRAP); // WRAP_T
        glTexImage2D(
            GL_TEXTURE_2D_TARGET,
            0,
            GL_RGBA_FORMAT as i32,
            width,
            height,
            0,
            GL_RGBA_FORMAT,
            GL_UNSIGNED_BYTE_TYPE,
            rgba.as_ptr(),
        );
        tex
    }
}

/// Конкретный [`Renderer`] поверх `w3_b003::GlBackend`: каждый символ —
/// реальный текстурированный квад `glBegin(GL_QUADS)` + 4×(`glTexCoord2f` +
/// `glVertex2f`) + `glEnd`, UV — [`w3_b138::glyph_rect_normalized`] (байт
/// консоли = код ячейки листа 16x16, как `ch & 15`/`ch >> 4` в BitmapFont.cpp;
/// текстура залита top-first из [`decode_menu_font_rgba`], поэтому v берётся
/// как есть из normalized-rect). Цвет — `glColor4f` из `Rgba` до квада.
///
/// Headless-безопасность: невалидный шрифт / ch<32 / texture==0 → квада нет,
/// возвращается advance по метрикам (0 при невалидном шрифте); GL-бинда в
/// `GlBackend` W3-B003 нет, поэтому `glBindTexture` делается прямым FFI
/// только когда хост включил [`GlConsoleRenderer::set_direct_bind`] (контекст
/// текущ). С `RecordingGl` рендерер полностью проверяем без дисплея.
pub struct GlConsoleRenderer<G: w3_b003::GlBackend> {
    gl: G,
    font: ConsoleFont,
    texture: u32,
    direct_bind: bool,
    quads_drawn: u64,
}

impl<G: w3_b003::GlBackend> GlConsoleRenderer<G> {
    /// Текстуру биндит хост сам (или её бинд не нужен: RecordingGl).
    pub fn new(gl: G, font: ConsoleFont, texture: u32) -> Self {
        GlConsoleRenderer {
            gl,
            font,
            texture,
            direct_bind: false,
            quads_drawn: 0,
        }
    }
    /// Рендерер сам биндит `texture` прямым `glBindTexture` перед квадом;
    /// вызывать только при текущем GL-контексте.
    pub fn with_direct_gl_bind(gl: G, font: ConsoleFont, texture: u32) -> Self {
        let mut r = Self::new(gl, font, texture);
        r.direct_bind = true;
        r
    }
    pub fn gl(&self) -> &G {
        &self.gl
    }
    pub fn gl_mut(&mut self) -> &mut G {
        &mut self.gl
    }
    pub fn font(&self) -> &ConsoleFont {
        &self.font
    }
    pub fn set_font(&mut self, font: ConsoleFont) {
        self.font = font;
    }
    pub fn texture(&self) -> u32 {
        self.texture
    }
    pub fn set_texture(&mut self, texture: u32) {
        self.texture = texture;
    }
    pub fn direct_bind(&self) -> bool {
        self.direct_bind
    }
    pub fn set_direct_bind(&mut self, on: bool) {
        self.direct_bind = on;
    }
    /// Сколько квадов (символы + фон) реально ушло в GL с создания.
    pub fn quads_drawn(&self) -> u64 {
        self.quads_drawn
    }
    /// Рендерер сконфигурирован на выдачу GL (валидный шрифт или текстура):
    /// сброс цвета/фон без этого — no-op (нейтральная REALIZATION-семантика).
    fn configured(&self) -> bool {
        self.font.valid || self.texture != 0
    }
    fn bind_if_direct(&mut self) {
        if self.direct_bind && self.texture != 0 {
            unsafe { glBindTexture(GL_TEXTURE_2D_TARGET, self.texture) };
        }
    }
}

impl<G: w3_b003::GlBackend> Renderer for GlConsoleRenderer<G> {
    fn draw_character(&mut self, x: i32, y: i32, ch: u8, color: Rgba) -> i32 {
        if !self.font.valid {
            return 0;
        }
        let w = self.font.char_width(ch);
        let h = self.font.char_height();
        if ch < 32 || h <= 0 || self.texture == 0 {
            return w.max(0);
        }
        let [u0, t0, u1, t1] = w3_b138::glyph_rect_normalized(ch);
        self.bind_if_direct();
        self.gl.begin(w3_b003::GL_QUADS);
        self.gl.color4f(
            color.r() as f32 / 255.0,
            color.g() as f32 / 255.0,
            color.b() as f32 / 255.0,
            color.a() as f32 / 255.0,
        );
        let xf = x as f32;
        let yf = y as f32;
        let wf = w as f32;
        let hf = h as f32;
        // TL, TR, BR, BL — экран y-вниз (2D-орто хоста), v — из rect листа.
        self.gl.tex_coord2f(u0, t0);
        self.gl.vertex2f(xf, yf);
        self.gl.tex_coord2f(u1, t0);
        self.gl.vertex2f(xf + wf, yf);
        self.gl.tex_coord2f(u1, t1);
        self.gl.vertex2f(xf + wf, yf + hf);
        self.gl.tex_coord2f(u0, t1);
        self.gl.vertex2f(xf, yf + hf);
        self.gl.end();
        self.quads_drawn += 1;
        w
    }

    fn draw_background(&mut self, rect: RectF, black: bool, alpha: u8) {
        if rect.w <= 0.0 || rect.h <= 0.0 || !self.configured() {
            return;
        }
        // Нетекстурированная подложка: conback-текстура оригинала — шов
        // интегратора; здесь геометрия и альфа настоящие, цвет — тёмный
        // (black: 0, иначе 16/255 — уровень затемнённой подложки).
        let rgb = if black { 0.0 } else { 16.0 / 255.0 };
        let a = alpha as f32 / 255.0;
        self.gl.disable(w3_b003::GL_TEXTURE);
        self.gl.begin(w3_b003::GL_QUADS);
        self.gl.color4f(rgb, rgb, rgb, a);
        self.gl.vertex2f(rect.x, rect.y);
        self.gl.vertex2f(rect.x + rect.w, rect.y);
        self.gl.vertex2f(rect.x + rect.w, rect.y + rect.h);
        self.gl.vertex2f(rect.x, rect.y + rect.h);
        self.gl.end();
        self.gl.enable(w3_b003::GL_TEXTURE);
        self.quads_drawn += 1;
    }

    fn set_color(&mut self, color: Rgba) {
        if !self.configured() {
            return;
        }
        self.gl.color4f(
            color.r() as f32 / 255.0,
            color.g() as f32 / 255.0,
            color.b() as f32 / 255.0,
            color.a() as f32 / 255.0,
        );
    }
}

/// Источник команд/cvars для completion
/// (`Cmd_LookupCmds`/`Cvar_LookupVars` + `cmd_list` для 2-го аргумента).
pub trait CommandSource {
    fn lookup_names(&self) -> Vec<String>;
    /// Автодополнение 2-го аргумента (`autocomplete_list_t.func`).
    fn complete_argument(&self, _argv0: &str, _arg: &str) -> Option<String> {
        None
    }
}

// ===========================================================================
// UTF-декодер: Con_UtfProcessCharForce + CP1251 (состояние — как static в C)
// ===========================================================================

pub const TABLE_CP1251: [i32; 64] = [
    0x0402, 0x0403, 0x201A, 0x0453, 0x201E, 0x2026, 0x2020, 0x2021, 0x20AC, 0x2030, 0x0409, 0x2039,
    0x040A, 0x040C, 0x040B, 0x040F, 0x0452, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x007F, 0x2122, 0x0459, 0x203A, 0x045A, 0x045C, 0x045B, 0x045F, 0x00A0, 0x040E, 0x045E, 0x0408,
    0x00A4, 0x0490, 0x00A6, 0x00A7, 0x0401, 0x00A9, 0x0404, 0x00AB, 0x00AC, 0x00AD, 0x00AE, 0x0407,
    0x00B0, 0x00B1, 0x0406, 0x0456, 0x0491, 0x00B5, 0x00B6, 0x00B7, 0x0451, 0x2116, 0x0454, 0x00BB,
    0x0458, 0x0405, 0x0455, 0x0457,
];

/// Контекст кодовой страницы (в C — глобалы `g_codepage`/`g_utf8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UtfContext {
    pub utf8: bool,
    pub codepage: i32,
}

impl Default for UtfContext {
    fn default() -> Self {
        UtfContext {
            utf8: false,
            codepage: 0,
        }
    }
}

/// Stateful-декодер `Con_UtfProcessCharForce`. Кваки (готовая логика в
/// `force`) сохранены 1:1, включая сдвиг uc до проверки `in > 0xBF`.
#[derive(Clone, Copy, Debug)]
pub struct UtfDecoder {
    m: i32,
    k: i32,
    uc: i32,
    pub codepage: i32,
}

impl Default for UtfDecoder {
    fn default() -> Self {
        UtfDecoder {
            m: -1,
            k: 0,
            uc: 0,
            codepage: 0,
        }
    }
}

impl UtfDecoder {
    pub fn new(codepage: i32) -> Self {
        UtfDecoder {
            codepage,
            ..Default::default()
        }
    }

    /// C: `Con_UtfProcessCharForce(in)`. `in==0` — сброс состояния.
    pub fn force(&mut self, input: i32) -> i32 {
        if input == 0 {
            self.m = -1;
            self.k = 0;
            self.uc = 0;
            return 0;
        }
        // Get character length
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
            self.k = 0;
            return 0;
        }
        // get more chars
        else if self.k <= self.m {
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
            if self.codepage == 1251 {
                if (0x0410..=0x042F).contains(&self.uc) {
                    return self.uc - 0x410 + 0xC0;
                }
                if (0x0430..=0x044F).contains(&self.uc) {
                    return self.uc - 0x430 + 0xE0;
                }
                for (i, &t) in TABLE_CP1251.iter().enumerate() {
                    if t == self.uc {
                        return i as i32 + 0x80;
                    }
                }
            } else if self.codepage == 1252 {
                if self.uc < 255 {
                    return self.uc;
                }
            }
            return '?' as i32;
        }
        0
    }

    /// C: `Con_UtfProcessChar` — при выключенном utf8 возвращает вход как есть.
    pub fn process(&mut self, input: i32, utf8: bool) -> i32 {
        if !utf8 {
            input
        } else {
            self.force(input)
        }
    }

    pub fn reset(&mut self) {
        self.force(0);
    }
}

/// C: `Con_UtfMoveLeft` (состояние декодера сбрасывается до/после — свежий
/// декодер эквивалентен). При `!utf8` возвращает `pos-1` (может быть -1).
pub fn utf_move_left(bytes: &[u8], pos: i32, utf: UtfContext) -> i32 {
    if !utf.utf8 {
        return pos - 1;
    }
    let mut dec = UtfDecoder::new(utf.codepage);
    dec.reset();
    if pos == 1 {
        return 0;
    }
    let mut k = 0i32;
    let mut i = 0i32;
    while i < pos - 1 {
        let b = bytes.get(i as usize).copied().unwrap_or(0) as i32;
        if dec.process(b, true) != 0 {
            k = i + 1;
        }
        i += 1;
    }
    dec.reset();
    k
}

/// C: `Con_UtfMoveRight` (`length` включительно; в Field вызывается с
/// `widthInChars`, а не с длиной строки — квак сохранён вызывающим кодом).
pub fn utf_move_right(bytes: &[u8], pos: i32, length: i32, utf: UtfContext) -> i32 {
    if !utf.utf8 {
        return pos + 1;
    }
    let mut dec = UtfDecoder::new(utf.codepage);
    dec.reset();
    let mut i = pos;
    while i <= length {
        let b = bytes.get(i as usize).copied().unwrap_or(0) as i32;
        if dec.process(b, true) != 0 {
            return i + 1;
        }
        i += 1;
    }
    dec.reset();
    pos + 1
}

// ===========================================================================
// Редактирование поля: Field_Paste / Field_KeyDownEvent / Field_CharEvent
// ===========================================================================

/// C: `Field_Paste` — символы вставляются как набранные (ctrl-v внутри
/// буфера обмена рекурсивно вызовет paste — как в оригинале).
pub fn field_paste(edit: &mut Field, overstrike: &mut bool, clip: &dyn Clipboard) {
    if let Some(data) = clip.get() {
        for b in data {
            field_char_event(edit, b as i32, overstrike, clip);
        }
    }
}

/// C: `Field_KeyDownEvent`.
pub fn field_key_down(
    edit: &mut Field,
    key: i32,
    mods: KeyMods,
    overstrike: &mut bool,
    clip: &dyn Clipboard,
    utf: UtfContext,
) {
    if ((key == K_INS) || (key == K_KP_INS)) && mods.shift {
        field_paste(edit, overstrike, clip);
        return;
    }
    edit.clamp_cursor();
    let len = edit.len();

    if key == K_DEL {
        if edit.cursor < len {
            edit.buffer.remove(edit.cursor as usize);
        }
        return;
    }

    if key == K_BACKSPACE {
        if edit.cursor > 0 {
            let new_cursor = utf_move_left(&edit.buffer, edit.cursor, utf);
            if new_cursor < edit.cursor {
                edit.buffer
                    .drain(new_cursor.max(0) as usize..edit.cursor as usize);
            }
            edit.cursor = new_cursor;
            if edit.scroll != 0 {
                edit.scroll -= 1;
            }
        }
        return;
    }

    if key == K_RIGHTARROW {
        if edit.cursor < len {
            // C передаёт widthInChars вместо длины — сохранено.
            edit.cursor = utf_move_right(&edit.buffer, edit.cursor, edit.width_in_chars, utf);
        }
        if edit.cursor >= edit.scroll + edit.width_in_chars && edit.cursor <= len {
            edit.scroll += 1;
        }
        return;
    }

    if key == K_LEFTARROW {
        if edit.cursor > 0 {
            edit.cursor = utf_move_left(&edit.buffer, edit.cursor, utf);
        }
        if edit.cursor < edit.scroll {
            edit.scroll -= 1;
        }
        return;
    }

    if key == K_HOME || (tolower_i32(key) == 'a' as i32 && mods.ctrl) {
        edit.cursor = 0;
        return;
    }

    if key == K_END || (tolower_i32(key) == 'e' as i32 && mods.ctrl) {
        edit.cursor = len;
        return;
    }

    if key == K_INS {
        *overstrike = !*overstrike;
        return;
    }
}

/// C: `Field_CharEvent`. Ctrl-V(22)=paste, Ctrl-C(3)=clear, Ctrl-A(1)=home
/// (+scroll=0), Ctrl-E(5)=end (+scroll=cursor-width, может быть <0).
pub fn field_char_event(edit: &mut Field, ch: i32, overstrike: &mut bool, clip: &dyn Clipboard) {
    if ch == 'v' as i32 - 'a' as i32 + 1 {
        field_paste(edit, overstrike, clip);
        return;
    }
    if ch == 'c' as i32 - 'a' as i32 + 1 {
        field_clear(edit);
        return;
    }
    edit.clamp_cursor();
    let len = edit.len();

    if ch == 'a' as i32 - 'a' as i32 + 1 {
        edit.cursor = 0;
        edit.scroll = 0;
        return;
    }
    if ch == 'e' as i32 - 'a' as i32 + 1 {
        edit.cursor = len;
        edit.scroll = edit.cursor - edit.width_in_chars;
        return;
    }

    let byte = ch as u8;
    if *overstrike {
        if edit.cursor == MAX_STRING as i32 - 1 {
            return;
        }
        if edit.cursor < len {
            edit.buffer[edit.cursor as usize] = byte;
        } else {
            edit.buffer.push(byte);
        }
        edit.cursor += 1;
    } else {
        if len == MAX_STRING as i32 - 1 {
            return; // all full
        }
        edit.buffer.insert(edit.cursor as usize, byte);
        edit.cursor += 1;
    }

    if edit.cursor >= edit.width_in_chars {
        edit.scroll += 1;
    }
}

// ===========================================================================
// Видимое окно поля: Field_DrawInputLine (расчёт без рендера)
// ===========================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldView {
    pub text: Vec<u8>,
    pub prestep: i32,
    pub draw_len: i32,
    pub cursor_rel: i32,
    pub cursor_char: u8,
    /// Индекс скрываемого overstrike-символа или -1.
    pub hide_char: i32,
}

/// Чистая часть `Field_DrawInputLine`: окно скролла + курсорный символ.
/// `blink_off` заменяет `(host.realtime*4)&1` (фаза мигания — от вызывающего).
pub fn field_visible_view(edit: &mut Field, overstrike: bool, blink_off: bool) -> FieldView {
    let len = edit.len() + 1; // C: Q_strlen+1 (включая NUL)
    let mut draw_len = edit.width_in_chars;
    let prestep;
    if len <= draw_len {
        prestep = 0;
    } else {
        if edit.scroll + draw_len > len {
            edit.scroll = len - draw_len;
            if edit.scroll < 0 {
                edit.scroll = 0;
            }
        }
        prestep = edit.scroll;
    }
    if prestep + draw_len > len {
        draw_len = len - prestep;
    }
    let start = prestep.max(0) as usize;
    let end = (prestep + draw_len).min(edit.len()).max(0) as usize;
    let text = if start <= end && start <= edit.buffer.len() {
        edit.buffer[start..end.min(edit.buffer.len())].to_vec()
    } else {
        Vec::new()
    };
    let cursor_rel = edit.cursor - prestep;
    let cursor_char = if cursor_rel >= 0 {
        text.get(cursor_rel as usize).copied().unwrap_or(0)
    } else {
        0
    };
    let hide_char = if overstrike && cursor_char != 0 && !blink_off {
        cursor_rel
    } else {
        -1
    };
    FieldView {
        text,
        prestep,
        draw_len,
        cursor_rel,
        cursor_char,
        hide_char,
    }
}

// ===========================================================================
// Completion (con_utils.c Con_CompleteCommand, чистая версия)
// ===========================================================================

#[derive(Clone, Debug, Default)]
pub struct CompletionState {
    pub matches: Vec<String>,
    pub shortest_match: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionOutcome {
    pub changed: bool,
    pub second_arg: bool,
    pub matches: Vec<String>,
    pub shortest_match: String,
    /// Строки, которые оригинал печатает через Msg при нескольких совпадениях.
    pub printed_matches: Vec<String>,
}

/// C: `Cmd_CheckName` — argv0 равен имени или `\имя` (без регистра).
pub fn cmd_check_name(argv0: &str, name: &str) -> bool {
    argv0.eq_ignore_ascii_case(name)
        || argv0
            .strip_prefix('\\')
            .is_some_and(|rest| rest.eq_ignore_ascii_case(name))
}

/// Упрощённый токенизатор команд: пробелы + двойные кавычки (без `;`,
/// backslash-escapes и т.п. — полноценный Cmd_TokenizeString — NEEDS dedup).
pub fn tokenize_command(s: &str) -> Vec<String> {
    let mut toks = Vec::new();
    let mut cur = String::new();
    let mut in_q = false;
    let mut started = false;
    for ch in s.chars() {
        if ch == '"' {
            in_q = !in_q;
            started = true;
            continue;
        }
        if !in_q && ch.is_whitespace() {
            if started {
                toks.push(std::mem::take(&mut cur));
                started = false;
            }
            continue;
        }
        cur.push(ch);
        started = true;
    }
    if started {
        toks.push(cur);
    }
    toks
}

fn has_prefix_ci(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len()
        && s.get(..prefix.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(prefix))
}

fn concat_remaining(buf: &mut String, src: &str, tokens: &[String], start: &str) {
    if let Some(idx) = src.find(start) {
        buf.push_str(&src[idx + start.len()..]);
        return;
    }
    for arg in tokens.iter().skip(1) {
        buf.push(' ');
        let has_space = arg.contains(' ');
        if has_space {
            buf.push('"');
        }
        buf.push_str(arg);
        if has_space {
            buf.push('"');
        }
    }
}

/// C: `Con_ClearAutoComplete` — список освобождается, `shortestMatch` в C
/// при этом не чистится (сохранено).
pub fn clear_autocomplete(state: &mut CompletionState) {
    state.matches.clear();
}

/// C: `Con_CompleteCommand` (tab-expansion).
pub fn complete_command(
    field: &mut Field,
    source: &dyn CommandSource,
    state: &mut CompletionState,
) -> CompletionOutcome {
    let original = field.text_str();
    let tokens = tokenize_command(&original);
    let nextcmd = original.as_bytes().last() == Some(&b' ');

    let argv0 = tokens.first().cloned().unwrap_or_default();
    let completion_string = argv0
        .trim_start_matches(|c| c == '\\' || c == '/')
        .to_string();

    let mut outcome = CompletionOutcome {
        changed: false,
        second_arg: false,
        matches: state.matches.clone(),
        shortest_match: state.shortest_match.clone(),
        printed_matches: Vec::new(),
    };
    if completion_string.is_empty() {
        return outcome; // C: return до очистки старого списка
    }

    // free old list + shortestMatch[0]=0, затем поиск
    state.matches.clear();
    state.shortest_match.clear();
    for name in source.lookup_names() {
        if name.starts_with('@') {
            continue; // never show system cvars or cmds
        }
        if state.matches.len() >= CON_MAXCMDS {
            break;
        }
        if !has_prefix_ci(&name, &completion_string) {
            continue;
        }
        state.matches.push(name);
    }
    outcome.matches = state.matches.clone();

    if state.matches.is_empty() {
        return outcome;
    }

    let argc = tokens.len();
    if argc == 2 || (argc == 1 && nextcmd) {
        outcome.second_arg = true;
        let arg1 = tokens.get(1).cloned().unwrap_or_default();
        if let Some(filename) = source.complete_argument(&argv0, &arg1) {
            let buf = format!("{} {}", argv0, filename);
            field.set_text_bytes(buf.as_bytes());
            field.cursor = buf.len() as i32;
            outcome.changed = true;
        }
        return outcome;
    } else if argc >= 3 {
        return outcome; // disable autocomplete for all next args
    }

    let temp = original.clone();
    if state.matches.len() == 1 {
        let mut buf = format!("\\{}", state.matches[0]);
        if argc == 1 {
            buf.push(' ');
        } else {
            concat_remaining(&mut buf, &temp, &tokens, &completion_string);
        }
        let cursor = buf.len() as i32;
        field.set_text_bytes(buf.as_bytes());
        field.cursor = cursor;
        outcome.changed = true;
    } else {
        state.matches.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
        // общий префикс первого и последнего, регистр первого сохраняется
        let first = state.matches[0].clone();
        let last = state.matches[state.matches.len() - 1].clone();
        let mut len = 0usize;
        for (a, b) in first.chars().zip(last.chars()) {
            if a.to_lowercase().eq(b.to_lowercase()) {
                len += a.len_utf8();
            } else {
                break;
            }
        }
        let shortest = first[..len].to_string();
        state.shortest_match = shortest.clone();
        outcome.shortest_match = shortest.clone();
        outcome.matches = state.matches.clone();

        let mut buf = format!("\\{}", shortest);
        // C: cursor выставляется ДО ConcatRemaining (остаток не двигает курсор)
        let cursor = buf.len() as i32;
        concat_remaining(&mut buf, &temp, &tokens, &completion_string);
        field.set_text_bytes(buf.as_bytes());
        field.cursor = cursor;
        outcome.changed = true;

        outcome.printed_matches = state
            .matches
            .iter()
            .filter(|m| has_prefix_ci(m, &shortest))
            .cloned()
            .collect();
    }
    outcome
}

/// C: `Cmd_AutoComplete` — дополнить строку, срезать ведущий `\`/`/`.
pub fn auto_complete_string(input: &str, source: &dyn CommandSource) -> String {
    if input.is_empty() {
        return String::new();
    }
    let mut field = Field::default();
    field.set_text(input);
    let mut state = CompletionState::default();
    complete_command(&mut field, source, &mut state);
    let s = field.text_str();
    if s.starts_with('\\') || s.starts_with('/') {
        s[1..].to_string()
    } else {
        s
    }
}

// ===========================================================================
// Notify-записи (Con_NPrintf / UI_NPrint и NX-варианты)
// ===========================================================================

/// dedup: `con_nprint_t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConNPrint {
    pub index: i32,
    pub time_to_live: f32,
    pub color: [f32; 3],
}

/// dedup: `notify_t`.
#[derive(Clone, Debug)]
pub struct NotifyEntry {
    pub text: String,
    pub expire: f64,
    pub color: Rgba,
    pub key_dest: KeyDest,
}

impl Default for NotifyEntry {
    fn default() -> Self {
        NotifyEntry {
            text: String::new(),
            expire: 0.0,
            color: Rgba::new(255, 255, 255, 255),
            key_dest: KeyDest::Game,
        }
    }
}

// ===========================================================================
// Рисование строк через Renderer (Con_DrawGenericChar/String/StringLen)
// ===========================================================================

/// C: `Con_DrawGenericChar` — гарды как в оригинале, пиксель — трейту.
pub fn draw_generic_char(
    renderer: &mut dyn Renderer,
    font: &dyn FontMetrics,
    x: i32,
    y: i32,
    number_in: i32,
    color: Rgba,
    dec: &mut UtfDecoder,
    utf: UtfContext,
) -> i32 {
    let mut number = number_in & 255;
    if !font.is_valid() {
        return 0;
    }
    number = dec.process(number, utf.utf8);
    if number < 32 {
        return 0;
    }
    if y < -font.char_height() {
        return 0;
    }
    renderer.draw_character(x, y, (number & 255) as u8, color);
    font.char_width((number & 255) as u8)
}

/// C: `Con_DrawStringLen`. Возвращает (length, height). Квак оригинала с
/// захватом `c` до обработки `\n` сохранён.
pub fn draw_string_len(
    text: &[u8],
    font: &dyn FontMetrics,
    dec: &mut UtfDecoder,
    utf: UtfContext,
) -> (i32, i32) {
    let height = font.char_height();
    let mut length = 0i32;
    let mut cur_len = 0i32;
    let mut i = 0usize;
    while i < text.len() && text[i] != 0 {
        let mut c = text[i] as i32;
        if text[i] == b'\n' {
            i += 1;
            cur_len = 0;
        }
        if i < text.len() && is_color_string(text, i) {
            i += 2;
            continue;
        }
        c = dec.process(c, utf.utf8);
        if c != 0 {
            cur_len += font.char_width((c & 255) as u8);
        }
        i += 1;
        if cur_len > length {
            length = cur_len;
        }
    }
    (length, height)
}

/// C: `Con_DrawGenericString` — построчная отрисовка через Renderer,
/// `hide_char` (=numDraws, включая color-строки) пропускает символ.
pub fn draw_generic_string(
    renderer: &mut dyn Renderer,
    font: &dyn FontMetrics,
    x: i32,
    y_in: i32,
    text: &[u8],
    set_color: Rgba,
    force_color: bool,
    hide_char: i32,
    table: &[Rgba; 8],
    dec: &mut UtfDecoder,
    utf: UtfContext,
) -> i32 {
    dec.reset();
    let mut color = set_color;
    let mut draw_len = 0i32;
    let mut num_draws = 0i32;
    let mut y = y_in;
    let mut i = 0usize;
    while i < text.len() && text[i] != 0 {
        if text[i] == b'\n' {
            i += 1;
            if i >= text.len() || text[i] == 0 {
                break;
            }
            draw_len = 0;
            y += font.char_height();
        }
        if i < text.len() && is_color_string(text, i) {
            if !force_color {
                color = table[color_index(text[i + 1]) as usize];
                color.set_a(set_color.a());
            }
            i += 2;
            num_draws += 1;
            continue;
        }
        if i >= text.len() {
            break;
        }
        if hide_char == num_draws {
            draw_len += font.char_width(text[i]);
        } else {
            draw_len += draw_generic_char(
                renderer,
                font,
                x + draw_len,
                y,
                text[i] as i32,
                color,
                dec,
                utf,
            );
        }
        num_draws += 1;
        i += 1;
    }
    renderer.set_color(Rgba::new(255, 255, 255, 255));
    draw_len
}

/// Чистая часть `Field_DrawInputLine`: видимое окно + отрисовка + курсор.
/// `blink_off` — фаза `(realtime*4)&1`.
pub fn field_draw_input_line(
    renderer: &mut dyn Renderer,
    font: &dyn FontMetrics,
    x: i32,
    y: i32,
    edit: &mut Field,
    overstrike: bool,
    blink_off: bool,
    set_color: Rgba,
    table: &[Rgba; 8],
    dec: &mut UtfDecoder,
    utf: UtfContext,
) {
    let view = field_visible_view(edit, overstrike, blink_off);
    draw_generic_string(
        renderer,
        font,
        x,
        y,
        &view.text,
        set_color,
        false,
        view.hide_char,
        table,
        dec,
        utf,
    );
    if blink_off {
        return;
    }
    let upto = view.cursor_rel.clamp(0, view.text.len() as i32) as usize;
    dec.reset();
    let (cur_pos, _) = draw_string_len(&view.text[..upto], font, dec, utf);
    dec.reset();
    if overstrike && view.cursor_char != 0 {
        renderer.draw_character(x + cur_pos, y, view.cursor_char, set_color);
    } else {
        renderer.draw_character(x + cur_pos, y, b'_', set_color);
    }
}

// ===========================================================================
// Исход Key_Console / Key_Message (эффекты вместо Cbuf/Msg/SCR)
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    None,
    Cleared,
    Submitted,
    Completed,
    HistoryUp,
    HistoryDown,
    PageUp,
    PageDown,
    Top,
    Bottom,
    FieldKey,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyOutcome {
    pub action: KeyAction,
    /// Текст, добавленный в командный буфер (Cbuf_AddText).
    pub cbuf: String,
    /// Эхо `>...` в консоль, если было.
    pub echo: Option<String>,
    /// C: `SCR_UpdateScreen()` при disconnected после Enter.
    pub needs_screen_update: bool,
}

impl Default for KeyAction {
    fn default() -> Self {
        KeyAction::None
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MessageOutcome {
    pub cbuf: Option<String>,
    pub log: Option<String>,
    pub new_dest: Option<KeyDest>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToggleOutcome {
    OpenConsole,
    Close { activate_menu: bool },
}

/// Параметры решения `Con_DrawConsole` (чистая часть).
#[derive(Clone, Copy, Debug)]
pub struct DrawConsoleParams {
    pub state: ClientState,
    pub key_dest: KeyDest,
    pub developer: i32,
    pub allow_levelshots: bool,
    pub has_background: bool,
    pub max_frac: f32,
    pub half_frac: f32,
    pub conspeed: f32,
    pub realframetime: f32,
    pub screen_width: i32,
    pub gl_initialized: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DrawOutcome {
    None,
    Solid { frac: f32, fill: bool },
    Notify,
}

// ===========================================================================
// Console (dedup: console_t)
// ===========================================================================

pub struct Console {
    pub initialized: bool,
    /// Аналог `Host_IsDedicated()` для гарда в Con_Print.
    pub dedicated: bool,
    pub text: Vec<i16>,
    pub current: i64,
    pub display: i64,
    pub x: i32,
    pub linewidth: i32,
    pub totallines: i32,
    pub display_frac: f32,
    pub final_frac: f32,
    pub vislines: i32,
    pub times: [f64; CON_TIMES],
    pub color: Rgba,
    pub color_table: [Rgba; 8],
    /// Хэндл текстуры фона (GL — NEEDS).
    pub background: i32,
    pub fonts: [ConsoleFont; CON_NUMFONTS],
    pub cur_font_index: Option<usize>,
    pub last_used_font_index: Option<usize>,
    pub input: Field,
    pub chat: Field,
    pub chat_cmd: String,
    pub history_lines: Vec<Field>,
    pub history_line: i64,
    pub next_history_line: i64,
    pub notify: Vec<NotifyEntry>,
    pub draw_notify: bool,
    /// dedup: глобальный `con_rect`.
    pub rect: RectF,
    pub utf_ctx: UtfContext,
    /// dedup: `host.key_overstrike`.
    pub overstrike: bool,
    pub completion: CompletionState,
}

impl Console {
    pub fn new() -> Self {
        let linewidth = 80i32;
        let totallines = CON_TEXTSIZE_I / linewidth;
        Console {
            initialized: false,
            dedicated: false,
            text: vec![DEFAULT_CELL; CON_TEXTSIZE],
            current: (totallines - 1) as i64,
            display: (totallines - 1) as i64,
            x: 0,
            linewidth,
            totallines,
            display_frac: 0.0,
            final_frac: 0.0,
            vislines: 0,
            times: [0.0; CON_TIMES],
            color: COLOR_TABLE_DEFAULT[7],
            color_table: COLOR_TABLE_DEFAULT,
            background: 0,
            fonts: std::array::from_fn(|_| ConsoleFont::default()),
            cur_font_index: None,
            last_used_font_index: None,
            input: Field::new(linewidth),
            chat: Field::new(linewidth),
            chat_cmd: "say".to_string(),
            history_lines: (0..CON_HISTORY).map(|_| Field::new(linewidth)).collect(),
            history_line: 0,
            next_history_line: 0,
            notify: (0..MAX_DBG_NOTIFY).map(|_| NotifyEntry::default()).collect(),
            draw_notify: false,
            rect: RectF::default(),
            utf_ctx: UtfContext::default(),
            overstrike: false,
            completion: CompletionState::default(),
        }
    }

    pub fn cur_font(&self) -> Option<&ConsoleFont> {
        self.cur_font_index.map(|i| &self.fonts[i])
    }

    /// C: `Con_Init` без регистрации cvar/команд движка (список cvar — ниже).
    pub fn init(&mut self) {
        self.check_resize(640, true);
        field_clear(&mut self.input);
        self.input.width_in_chars = self.linewidth;
        field_clear(&mut self.chat);
        self.chat.width_in_chars = self.linewidth;
        for h in self.history_lines.iter_mut() {
            field_clear(h);
            h.width_in_chars = self.linewidth;
        }
        clear_autocomplete(&mut self.completion);
        self.initialized = true;
    }

    /// C: `Con_Clear`.
    pub fn clear(&mut self) {
        if !self.initialized {
            return;
        }
        for c in self.text.iter_mut() {
            *c = DEFAULT_CELL;
        }
        self.display = self.current;
    }

    /// C: `Con_ClearNotify`.
    pub fn clear_notify(&mut self) {
        self.times = [0.0; CON_TIMES];
    }

    /// C: `Con_ClearTyping`.
    pub fn clear_typing(&mut self) {
        field_clear(&mut self.input);
        self.input.width_in_chars = self.linewidth;
        clear_autocomplete(&mut self.completion);
    }

    /// C: `Con_DefaultColor` — clamp 0..255 в слот 7 таблицы.
    pub fn default_color(&mut self, r: i32, g: i32, b: i32) {
        self.color_table[7] = Rgba::new(bound255(r), bound255(g), bound255(b), 255);
        self.color = self.color_table[7];
    }

    /// C: `Con_CheckResize`. `screen_width`/`gl_initialized` — вместо
    /// `scr_width`/`glw_state.initialized`; ширина символа — из текущего
    /// шрифта (charWidths['M']-1 при загруженной текстуре, иначе 8).
    /// Отличие от C: linewidth<=0 игнорируется вместо деления на ноль.
    pub fn check_resize(&mut self, screen_width: i32, gl_initialized: bool) {
        let mut char_width = 8i32;
        if let Some(font) = self.cur_font() {
            if font.has_texture {
                char_width = font.char_widths[b'M' as usize] - 1;
            }
        }
        if char_width <= 0 {
            char_width = 8;
        }
        let width = screen_width / char_width;
        if width == self.linewidth {
            return;
        }

        if !gl_initialized {
            self.linewidth = 80;
            self.totallines = CON_TEXTSIZE_I / self.linewidth;
            for c in self.text.iter_mut() {
                *c = DEFAULT_CELL;
            }
        } else {
            if width <= 0 || self.linewidth <= 0 || self.totallines <= 0 {
                return;
            }
            let oldwidth = self.linewidth;
            let oldtotallines = self.totallines;
            self.linewidth = width;
            self.totallines = CON_TEXTSIZE_I / width;
            let numlines = oldtotallines.min(self.totallines);
            let numchars = oldwidth.min(self.linewidth);
            let tbuf = self.text.clone();
            for c in self.text.iter_mut() {
                *c = DEFAULT_CELL;
            }
            // Копия снизу вверх; `+ self.x` как в оригинале. Индексы за
            // пределами буфера в C — UB, здесь тихо пропускаются.
            for i in 0..numlines {
                for j in 0..numchars {
                    let src_line =
                        mod_pos(self.current - i as i64 + oldtotallines as i64, oldtotallines as i64);
                    let src_idx = (src_line as i32 * oldwidth + j + self.x) as usize;
                    let dst_idx = ((self.totallines - 1 - i) * self.linewidth + j) as usize;
                    if src_idx < tbuf.len() && dst_idx < self.text.len() {
                        self.text[dst_idx] = tbuf[src_idx];
                    }
                }
            }
            self.clear_notify();
        }

        self.current = (self.totallines - 1) as i64;
        self.display = self.current;
        self.input.width_in_chars = self.linewidth;
        for h in self.history_lines.iter_mut() {
            h.width_in_chars = self.linewidth;
        }
    }

    // --- скролл ---

    pub fn page_up(&mut self, lines: i32) {
        self.display -= lines.unsigned_abs() as i64;
        if self.current - self.display >= self.totallines as i64 {
            self.display = self.current - self.totallines as i64 + 1;
        }
    }

    pub fn page_down(&mut self, lines: i32) {
        self.display += lines.unsigned_abs() as i64;
        if self.display > self.current {
            self.display = self.current;
        }
    }

    pub fn top(&mut self) {
        self.display = self.totallines as i64;
        if self.current - self.display >= self.totallines as i64 {
            self.display = self.current - self.totallines as i64 + 1;
        }
    }

    pub fn bottom(&mut self) {
        self.display = self.current;
    }

    /// C: `Con_Visible`.
    pub fn visible(&self) -> bool {
        self.display_frac != 0.0
    }

    // --- печать в буфер ---

    /// C: `Con_Linefeed`.
    pub fn linefeed(&mut self, realtime: f64) {
        if self.current >= 0 {
            self.times[mod_pos(self.current, CON_TIMES as i64)] = realtime;
        }
        self.x = 0;
        if self.display == self.current {
            self.display += 1;
        }
        self.current += 1;
        let row = mod_pos(self.current, self.totallines as i64);
        let base = row * self.linewidth.max(1) as usize;
        for i in 0..self.linewidth.max(0) as usize {
            if base + i < self.text.len() {
                self.text[base + i] = DEFAULT_CELL;
            }
        }
    }

    /// C: `Con_Print`. Word-wrap в оригинале закомментирован — сохранено
    /// (только жёсткий перенос по достижению linewidth).
    pub fn print(&mut self, txt: &[u8], realtime: f64) {
        if self.dedicated || !self.initialized {
            return;
        }
        let mut color = color_index(COLOR_DEFAULT);
        let mut i = 0usize;
        while i < txt.len() && txt[i] != 0 {
            if is_color_string(txt, i) {
                color = color_index(txt[i + 1]);
                i += 2;
                continue;
            }
            // count word length (в C результат не используется — wrap выкл.)
            let mut l = 0i32;
            while l < self.linewidth {
                let p = i + l as usize;
                if p >= txt.len() || txt[p] <= b' ' {
                    break;
                }
                l += 1;
            }
            let _ = l;

            let c = txt[i];
            i += 1;
            match c {
                b'\n' => self.linefeed(realtime),
                b'\r' => self.x = 0,
                _ => {
                    if self.x >= 0 && self.x < self.linewidth && self.totallines > 0 {
                        let row = mod_pos(self.current, self.totallines as i64);
                        let idx = row * self.linewidth as usize + self.x as usize;
                        if idx < self.text.len() {
                            self.text[idx] = ((color as i16) << 8) | ((c as i16) & 0xFF);
                        }
                    }
                    self.x += 1;
                    if self.x >= self.linewidth {
                        self.linefeed(realtime);
                        self.x = 0;
                    }
                }
            }
        }
    }

    pub fn print_str(&mut self, txt: &str, realtime: f64) {
        self.print(txt.as_bytes(), realtime);
    }

    /// Ячейка по абсолютному номеру строки и колонке.
    pub fn cell(&self, abs_line: i64, col: usize) -> i16 {
        let row = mod_pos(abs_line, self.totallines as i64);
        self.text[row * self.linewidth.max(1) as usize + col]
    }

    /// Текст строки (байты как есть, хвостовые пробелы срезаны), без цветов.
    pub fn line_string(&self, abs_line: i64) -> String {
        let row = mod_pos(abs_line, self.totallines as i64);
        let base = row * self.linewidth.max(1) as usize;
        let mut s = String::new();
        for col in 0..self.linewidth.max(0) as usize {
            let cell = self.text.get(base + col).copied().unwrap_or(DEFAULT_CELL);
            s.push((cell & 0xFF) as u8 as char);
        }
        s.trim_end_matches(' ').to_string()
    }

    pub fn current_line_string(&self) -> String {
        self.line_string(self.current)
    }

    // --- notify ---

    fn notify_set(&mut self, idx: i32, msg: &str, expire: f64, color: Rgba, dest: KeyDest) {
        if idx < 0 || idx >= MAX_DBG_NOTIFY as i32 {
            return;
        }
        let e = &mut self.notify[idx as usize];
        e.text = msg.chars().take(MAX_FIELD_LEN).collect();
        e.expire = expire;
        e.color = color;
        e.key_dest = dest;
        self.draw_notify = true;
    }

    /// C: `Con_NPrintf` (без varargs — готовая строка).
    pub fn nprintf(&mut self, idx: i32, msg: &str, realtime: f64) {
        self.notify_set(
            idx,
            msg,
            realtime + 4.0,
            Rgba::new(255, 255, 255, 255),
            KeyDest::Game,
        );
    }

    /// C: `Con_NXPrintf`.
    pub fn nxprintf(&mut self, info: &ConNPrint, msg: &str, realtime: f64) {
        if info.index < 0 || info.index >= MAX_DBG_NOTIFY as i32 {
            return;
        }
        let color = Rgba::new(
            (info.color[0] * 255.0) as u8,
            (info.color[1] * 255.0) as u8,
            (info.color[2] * 255.0) as u8,
            255,
        );
        self.notify_set(info.index, msg, realtime + info.time_to_live as f64, color, KeyDest::Game);
    }

    /// C: `UI_NPrintf`.
    pub fn ui_nprintf(&mut self, idx: i32, msg: &str, realtime: f64) {
        self.notify_set(
            idx,
            msg,
            realtime + 4.0,
            Rgba::new(255, 255, 255, 255),
            KeyDest::Menu,
        );
    }

    /// C: `UI_NXPrintf`.
    pub fn ui_nxprintf(&mut self, info: &ConNPrint, msg: &str, realtime: f64) {
        if info.index < 0 || info.index >= MAX_DBG_NOTIFY as i32 {
            return;
        }
        let color = Rgba::new(
            (info.color[0] * 255.0) as u8,
            (info.color[1] * 255.0) as u8,
            (info.color[2] * 255.0) as u8,
            255,
        );
        self.notify_set(info.index, msg, realtime + info.time_to_live as f64, color, KeyDest::Menu);
    }

    /// Активные строки для `Con_DrawNotify` (TRANSPARENT overlay-окно).
    pub fn active_notify_lines(&self, realtime: f64, notify_time: f32) -> Vec<i64> {
        let mut out = Vec::new();
        let mut i = self.current - CON_TIMES as i64 + 1;
        while i <= self.current {
            if i >= 0 {
                let t = self.times[mod_pos(i, CON_TIMES as i64)];
                if t != 0.0 && realtime - t <= notify_time as f64 {
                    out.push(i);
                }
            }
            i += 1;
        }
        out
    }

    /// Активные debug-записи для `Con_DrawDebugLines` (индексы слотов).
    pub fn debug_notify_visible(&self, realtime: f64, dest: KeyDest) -> Vec<usize> {
        self.notify
            .iter()
            .enumerate()
            .filter(|(_, e)| realtime < e.expire && e.key_dest == dest)
            .map(|(i, _)| i)
            .collect()
    }

    // --- команды con_color / messagemode / toggle ---

    /// C: `Con_SetColor_f` по готовым аргументам (аргумент 0 — имя команды).
    /// Возвращает строку, которую оригинал печатает через Msg.
    pub fn set_color_from_args(&mut self, args: &[String]) -> String {
        match args.len() {
            1 => {
                let c = self.color_table[7];
                format!("\"con_color\" is {} {} {}\n", c.r(), c.g(), c.b())
            }
            2 => {
                let cur = self.color_table[7];
                let v = parse_atov(&args[1], [cur.r() as i32, cur.g() as i32, cur.b() as i32]);
                self.default_color(v[0], v[1], v[2]);
                String::new()
            }
            4 => {
                let v = [
                    args[1].parse::<f64>().unwrap_or(0.0) as i32,
                    args[2].parse::<f64>().unwrap_or(0.0) as i32,
                    args[3].parse::<f64>().unwrap_or(0.0) as i32,
                ];
                self.default_color(v[0], v[1], v[2]);
                String::new()
            }
            _ => "Usage: con_color \"r g b\"\n".to_string(),
        }
    }

    /// C: `Con_MessageMode_f` (argc==2 -> argv1, иначе "say").
    pub fn message_mode(&mut self, arg: Option<&str>) -> KeyDest {
        let s = arg.unwrap_or("say");
        self.chat_cmd = s.chars().take(MAX_FIELD_LEN).collect();
        KeyDest::Message
    }

    /// C: `Con_MessageMode2_f`.
    pub fn message_mode2(&mut self) -> KeyDest {
        self.chat_cmd = "say_team".to_string();
        KeyDest::Message
    }

    /// C: `Con_ToggleConsole_f` без UI-вызовов: вызывающий применяет
    /// Key_SetKeyDest/UI_SetActiveMenu по исходу.
    pub fn toggle_console(
        &mut self,
        developer: bool,
        credits_active: bool,
        state: ClientState,
        key_dest: KeyDest,
        has_background: bool,
    ) -> Option<ToggleOutcome> {
        if !developer {
            return None;
        }
        if credits_active {
            return None;
        }
        if state != ClientState::Active || key_dest == KeyDest::Menu {
            return None;
        }
        self.clear_typing();
        self.clear_notify();
        if key_dest == KeyDest::Console {
            Some(ToggleOutcome::Close {
                activate_menu: has_background,
            })
        } else {
            Some(ToggleOutcome::OpenConsole)
        }
    }

    // --- шрифты (выбор) ---

    /// C: `Con_SetFont` (clamп 0..2).
    pub fn set_font(&mut self, font_num: i32) {
        self.cur_font_index = Some(font_num.clamp(0, 2) as usize);
    }

    /// C: `Con_RestoreFont`.
    pub fn restore_font(&mut self) {
        self.cur_font_index = self.last_used_font_index;
    }

    /// C: `Con_InvalidateFonts`.
    pub fn invalidate_fonts(&mut self) {
        self.fonts = std::array::from_fn(|_| ConsoleFont::default());
        self.cur_font_index = None;
        self.last_used_font_index = None;
    }

    /// C: выбор размера шрифта в `Con_LoadConchars` (без загрузки файлов).
    pub fn select_font_size(fontnum: i32, screen_width: i32) -> usize {
        if (0..=2).contains(&fontnum) {
            fontnum as usize
        } else if screen_width <= 640 {
            0
        } else if screen_width >= 1280 {
            2
        } else {
            1
        }
    }

    /// `Con_LoadConchars` с внешним загрузчиком (GL/ФС — в трейсе).
    pub fn load_conchars(&mut self, loader: &mut dyn FontLoader, screen_width: i32, fontnum: i32) {
        for i in 0..CON_NUMFONTS {
            if !self.fonts[i].valid {
                let mut f = self.fonts[i];
                if loader.load_font(i as i32 as usize, &mut f) {
                    self.fonts[i] = f;
                }
            }
        }
        let size = Self::select_font_size(fontnum, screen_width);
        self.cur_font_index = Some(size);
        self.last_used_font_index = Some(size);
    }

    /// Ветка charset/fontscale из `Con_RunConsole`: кодовая страница +
    /// utf8-флаг + инвалидация шрифтов (загрузка — вызывающим).
    pub fn apply_font_settings_changed(
        &mut self,
        con_charset: &str,
        cl_charset: &str,
        fontscale: f32,
    ) {
        let _effective_scale = if fontscale <= 0.0 { 1.0 } else { fontscale };
        self.utf_ctx.codepage = if con_charset.eq_ignore_ascii_case("cp1251") {
            1251
        } else if con_charset.eq_ignore_ascii_case("cp1252") {
            1252
        } else {
            0
        };
        self.utf_ctx.utf8 = cl_charset.eq_ignore_ascii_case("utf-8");
        self.invalidate_fonts();
    }

    // --- Key_Console / Key_Message / Con_CharEvent ---

    /// C: `Key_Console`. Эффекты возвращаются в `KeyOutcome`.
    pub fn key_console(
        &mut self,
        key: i32,
        mods: KeyMods,
        state: ClientState,
        source: &dyn CommandSource,
        clip: &dyn Clipboard,
    ) -> KeyOutcome {
        // ctrl-L clears screen
        if key == 'l' as i32 && mods.ctrl {
            return KeyOutcome {
                action: KeyAction::Cleared,
                cbuf: "clear\n".to_string(),
                ..Default::default()
            };
        }

        // enter finishes the line
        if key == K_ENTER || key == K_KP_ENTER {
            self.bottom();
            let active = state == ClientState::Active;
            let first = self.input.buffer.first().copied();
            if !active && first != Some(b'\\') && first != Some(b'/') {
                if self.input.len() < MAX_FIELD_LEN as i32 {
                    let mut buf = vec![b'\\'];
                    buf.extend_from_slice(&self.input.buffer.clone());
                    self.input.set_text_bytes(&buf);
                    self.input.cursor += 1;
                }
            }
            let text = self.input.text_str();
            let mut cbuf = String::new();
            if text.starts_with('\\') || text.starts_with('/') {
                cbuf.push_str(&text[1..]);
            } else {
                cbuf.push_str(&text);
            }
            cbuf.push('\n');
            let echo = format!(">{}\n", text);

            let slot = self.next_history_line.rem_euclid(CON_HISTORY as i64) as usize;
            self.history_lines[slot] = self.input.clone();
            self.next_history_line += 1;
            self.history_line = self.next_history_line;

            field_clear(&mut self.input);
            self.input.width_in_chars = self.linewidth;

            return KeyOutcome {
                action: KeyAction::Submitted,
                cbuf,
                echo: Some(echo),
                needs_screen_update: state == ClientState::Disconnected,
            };
        }

        // command completion
        if key == K_TAB {
            let mut input = std::mem::take(&mut self.input);
            complete_command(&mut input, source, &mut self.completion);
            let w = input.width_in_chars;
            self.input = input;
            self.input.width_in_chars = w;
            return KeyOutcome {
                action: KeyAction::Completed,
                ..Default::default()
            };
        }

        // command history (ctrl-p/ctrl-n unix style)
        if (key == K_MWHEELUP && mods.shift)
            || key == K_UPARROW
            || (tolower_i32(key) == 'p' as i32 && mods.ctrl)
        {
            if self.history_line == self.next_history_line {
                let slot = self.next_history_line.rem_euclid(CON_HISTORY as i64) as usize;
                self.history_lines[slot] = self.input.clone();
            }
            if self.next_history_line - self.history_line < CON_HISTORY as i64
                && self.history_line > 0
            {
                self.history_line -= 1;
            }
            let slot = self.history_line.rem_euclid(CON_HISTORY as i64) as usize;
            self.input = self.history_lines[slot].clone();
            return KeyOutcome {
                action: KeyAction::HistoryUp,
                ..Default::default()
            };
        }
        if (key == K_MWHEELDOWN && mods.shift)
            || key == K_DOWNARROW
            || (tolower_i32(key) == 'n' as i32 && mods.ctrl)
        {
            if self.history_line == self.next_history_line {
                return KeyOutcome::default();
            }
            self.history_line += 1;
            let slot = self.history_line.rem_euclid(CON_HISTORY as i64) as usize;
            self.input = self.history_lines[slot].clone();
            return KeyOutcome {
                action: KeyAction::HistoryDown,
                ..Default::default()
            };
        }

        // console scrolling
        if key == K_PGUP {
            self.page_up(2);
            return KeyOutcome {
                action: KeyAction::PageUp,
                ..Default::default()
            };
        }
        if key == K_PGDN {
            self.page_down(2);
            return KeyOutcome {
                action: KeyAction::PageDown,
                ..Default::default()
            };
        }
        if key == K_MWHEELUP {
            if mods.ctrl {
                self.page_up(8);
            } else {
                self.page_up(2);
            }
            return KeyOutcome {
                action: KeyAction::PageUp,
                ..Default::default()
            };
        }
        if key == K_MWHEELDOWN {
            if mods.ctrl {
                self.page_down(8);
            } else {
                self.page_down(2);
            }
            return KeyOutcome {
                action: KeyAction::PageDown,
                ..Default::default()
            };
        }
        if key == K_HOME && mods.ctrl {
            self.top();
            return KeyOutcome {
                action: KeyAction::Top,
                ..Default::default()
            };
        }
        if key == K_END && mods.ctrl {
            self.bottom();
            return KeyOutcome {
                action: KeyAction::Bottom,
                ..Default::default()
            };
        }

        // pass to the normal editline routine
        let utf = self.utf_ctx;
        field_key_down(
            &mut self.input,
            key,
            mods,
            &mut self.overstrike,
            clip,
            utf,
        );
        KeyOutcome {
            action: KeyAction::FieldKey,
            ..Default::default()
        }
    }

    /// C: `Key_Message`.
    pub fn key_message(
        &mut self,
        key: i32,
        mods: KeyMods,
        state: ClientState,
        clip: &dyn Clipboard,
    ) -> MessageOutcome {
        if key == K_ESCAPE {
            field_clear(&mut self.chat);
            return MessageOutcome {
                cbuf: None,
                log: None,
                new_dest: Some(KeyDest::Game),
            };
        }
        if key == K_ENTER || key == K_KP_ENTER {
            let mut out = MessageOutcome {
                cbuf: None,
                log: None,
                new_dest: Some(KeyDest::Game),
            };
            if !self.chat.buffer.is_empty() && state == ClientState::Active {
                let text = self.chat.text_str();
                out.cbuf = Some(format!("{} \"{}\"\n", self.chat_cmd, text));
                out.log = Some(format!("Server say \"{}\"\n", text));
            }
            field_clear(&mut self.chat);
            return out;
        }
        let utf = self.utf_ctx;
        field_key_down(&mut self.chat, key, mods, &mut self.overstrike, clip, utf);
        MessageOutcome::default()
    }

    /// C: `Con_CharEvent` — маршрутизация по key_dest.
    pub fn char_event(&mut self, key_dest: KeyDest, ch: i32, clip: &dyn Clipboard) {
        match key_dest {
            KeyDest::Console => {
                field_char_event(&mut self.input, ch, &mut self.overstrike, clip)
            }
            KeyDest::Message => {
                field_char_event(&mut self.chat, ch, &mut self.overstrike, clip)
            }
            _ => {}
        }
    }

    // --- run / close / draw-decision ---

    /// C: `Con_RunConsole` (анимация frac; charset-ветка — отдельно выше).
    pub fn run_console(
        &mut self,
        developer: bool,
        key_dest: KeyDest,
        state: ClientState,
        conspeed: f32,
        realframetime: f32,
    ) {
        if developer && key_dest == KeyDest::Console {
            self.final_frac = if state == ClientState::Disconnected {
                1.0
            } else {
                0.5
            };
        } else {
            self.final_frac = 0.0;
        }
        let step = conspeed.abs() * 0.002 * realframetime;
        if self.final_frac < self.display_frac {
            self.display_frac -= step;
            if self.final_frac > self.display_frac {
                self.display_frac = self.final_frac;
            }
        } else if self.final_frac > self.display_frac {
            self.display_frac += step;
            if self.final_frac < self.display_frac {
                self.display_frac = self.final_frac;
            }
        }
    }

    /// C: `Con_Close`.
    pub fn close(&mut self) {
        field_clear(&mut self.input);
        self.clear_notify();
        self.clear_typing();
        self.final_frac = 0.0;
        self.display_frac = 0.0;
    }

    /// Чистая часть `Con_DrawConsole`: какие именно draw-ветки оригинал
    /// выбирает (включая форсированку frac при connecting/connected).
    pub fn draw_console_decision(&mut self, p: &DrawConsoleParams) -> DrawOutcome {
        self.check_resize(p.screen_width, p.gl_initialized);

        if matches!(p.state, ClientState::Connecting | ClientState::Connected) {
            if !p.allow_levelshots {
                if p.has_background && p.key_dest != KeyDest::Console {
                    self.display_frac = 0.0;
                    self.final_frac = 0.0;
                } else {
                    self.display_frac = p.max_frac;
                    self.final_frac = p.max_frac;
                }
            } else if p.developer >= 4 {
                self.display_frac = p.half_frac;
            } else {
                self.final_frac = 0.0;
                self.run_console(
                    p.developer > 0,
                    p.key_dest,
                    p.state,
                    p.conspeed,
                    p.realframetime,
                );
                // C при developer>=2 тут же рисует notify; ветка ниже может
                // дополнительно нарисовать solid — вызывающий решает по
                // возвращённому исходу/флагу visible().
                if p.developer >= 2 && self.display_frac == 0.0 {
                    // fallthrough к switch ниже даст Notify только в active;
                    // для connecting возвращаем Notify напрямую.
                    if p.key_dest == KeyDest::Game || p.key_dest == KeyDest::Message {
                        // Не ранний выход: strong ниже может показать solid,
                        // но display_frac==0 — solid не будет.
                        return DrawOutcome::Notify;
                    }
                }
            }
        }

        match p.state {
            ClientState::Uninitialized => DrawOutcome::None,
            ClientState::Disconnected => {
                if p.key_dest != KeyDest::Menu && p.developer > 0 {
                    DrawOutcome::Solid {
                        frac: p.max_frac,
                        fill: true,
                    }
                } else {
                    DrawOutcome::None
                }
            }
            ClientState::Connecting | ClientState::Connected => {
                if self.display_frac != 0.0 {
                    DrawOutcome::Solid {
                        frac: self.display_frac,
                        fill: true,
                    }
                } else {
                    DrawOutcome::None
                }
            }
            ClientState::Active | ClientState::Cinematic => {
                if p.has_background {
                    if p.key_dest == KeyDest::Console {
                        DrawOutcome::Solid {
                            frac: p.max_frac,
                            fill: true,
                        }
                    } else {
                        DrawOutcome::None
                    }
                } else if self.display_frac != 0.0 {
                    DrawOutcome::Solid {
                        frac: self.display_frac,
                        fill: false,
                    }
                } else if p.state == ClientState::Active
                    && (p.key_dest == KeyDest::Game || p.key_dest == KeyDest::Message)
                {
                    DrawOutcome::Notify
                } else {
                    DrawOutcome::None
                }
            }
        }
    }

    // --- draw через Renderer (часть логики реальна, GL — в трейсе) ---

    /// Длина строки текущим шрифтом (C: `Con_DrawStringLen`).
    pub fn draw_string_len(&self, text: &[u8], dec: &mut UtfDecoder) -> (i32, i32) {
        match self.cur_font() {
            None => (0, 0),
            Some(font) => {
                let f = *font;
                draw_string_len(text, &f, dec, self.utf_ctx)
            }
        }
    }

    /// C: `Con_DrawInput` + `Field_DrawInputLine`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_input(
        &mut self,
        renderer: &mut dyn Renderer,
        dec: &mut UtfDecoder,
        key_dest: KeyDest,
        blink_off: bool,
    ) {
        if key_dest != KeyDest::Console {
            return;
        }
        let font = match self.cur_font() {
            Some(f) => *f,
            None => return,
        };
        let x = QCHAR_WIDTH;
        let y = self.vislines - font.char_height() * 2;
        let color = self.color_table[color_index(COLOR_DEFAULT) as usize];
        renderer.draw_character(QCHAR_WIDTH >> 1, y, b']', color);
        let mut edit = self.input.clone();
        let table = self.color_table;
        let utf = self.utf_ctx;
        let overstrike = self.overstrike;
        field_draw_input_line(
            renderer, &font, x, y, &mut edit, overstrike, blink_off, color, &table, dec, utf,
        );
        self.input.scroll = edit.scroll;
    }

    /// C: `Con_DrawProgress` (полоса загрузки знаком `=`).
    pub fn draw_progress(
        &mut self,
        renderer: &mut dyn Renderer,
        dec: &mut UtfDecoder,
        download: f32,
        loading: f32,
        screen_width: i32,
    ) -> bool {
        let font = match self.cur_font() {
            Some(f) => *f,
            None => return false,
        };
        let pct = if download > 0.0 {
            download
        } else if loading > 0.0 {
            loading
        } else {
            return false;
        };
        let mut x = QCHAR_WIDTH;
        let y = self.vislines - font.char_height() * 3;
        let limit = pct * (screen_width - QCHAR_WIDTH * 2) as f32 / 100.0;
        let color = self.color_table[7];
        let utf = self.utf_ctx;
        while (x as f32) < limit {
            let dx = draw_generic_char(renderer, &font, x, y, '=' as i32, color, dec, utf);
            if dx < 1 {
                break;
            }
            x += dx;
        }
        true
    }

    /// C: `Con_DrawNotify` — прозрачные последние строки + чат-строка.
    /// Прогресс-полоса и позиция чата от client.dll — упрощены (NEEDS).
    pub fn draw_notify(
        &mut self,
        renderer: &mut dyn Renderer,
        dec: &mut UtfDecoder,
        realtime: f64,
        notify_time: f32,
        developer: bool,
        has_background: bool,
        key_dest: KeyDest,
        blink_off: bool,
    ) {
        let font = match self.cur_font() {
            Some(f) => *f,
            None => return,
        };
        if developer && !has_background {
            let lines = self.active_notify_lines(realtime, notify_time);
            let mut current_color = 7usize;
            let mut v = 0i32;
            let utf = self.utf_ctx;
            for abs_line in lines {
                let row = mod_pos(abs_line, self.totallines as i64);
                let base = row * self.linewidth.max(1) as usize;
                let mut start = font.char_width(b' ');
                for col in 0..self.linewidth.max(0) as usize {
                    let cell = self.text.get(base + col).copied().unwrap_or(DEFAULT_CELL);
                    let ci = ((cell >> 8) & 7) as usize;
                    if ci != current_color {
                        current_color = ci;
                    }
                    start += draw_generic_char(
                        renderer,
                        &font,
                        start,
                        v,
                        (cell & 0xFF) as i32,
                        self.color_table[current_color],
                        dec,
                        utf,
                    );
                }
                v += font.char_height();
            }
        }
        if key_dest == KeyDest::Message {
            let utf = self.utf_ctx;
            let color = self.color_table[7];
            let start = font.char_width(b' ');
            let v = 0i32;
            let buf = format!("{}: ", self.chat_cmd);
            let (len, _) = draw_string_len(buf.as_bytes(), &font, dec, utf);
            let table = self.color_table;
            draw_generic_string(
                renderer,
                &font,
                start,
                v,
                buf.as_bytes(),
                color,
                false,
                -1,
                &table,
                dec,
                utf,
            );
            let mut chat = self.chat.clone();
            field_draw_input_line(
                renderer,
                &font,
                start + len,
                v,
                &mut chat,
                self.overstrike,
                blink_off,
                color,
                &table,
                dec,
                utf,
            );
            self.chat.scroll = chat.scroll;
        }
        renderer.set_color(Rgba::new(255, 255, 255, 255));
    }

    /// C: `Con_DrawDebugLines` (debug-строки справа сверху).
    pub fn draw_debug_lines(
        &mut self,
        renderer: &mut dyn Renderer,
        dec: &mut UtfDecoder,
        realtime: f64,
        key_dest: KeyDest,
        screen_width: i32,
        screen_height: i32,
        gl_width: i32,
    ) -> i32 {
        let font = match self.cur_font() {
            Some(f) => *f,
            None => return 0,
        };
        let default_x = gl_width / 4;
        let mut count = 0i32;
        let mut y = 20i32;
        let utf = self.utf_ctx;
        let table = self.color_table;
        for (i, e) in self.notify.iter().enumerate() {
            if realtime < e.expire && e.key_dest == key_dest {
                let (len, mut font_tall) = draw_string_len(e.text.as_bytes(), &font, dec, utf);
                let x = screen_width - default_x.max(len) - 10;
                font_tall += 1;
                if y + font_tall > screen_height - 20 {
                    return count;
                }
                count += 1;
                y = 20 + font_tall * i as i32;
                draw_generic_string(
                    renderer,
                    &font,
                    x,
                    y,
                    e.text.as_bytes(),
                    e.color,
                    false,
                    -1,
                    &table,
                    dec,
                    utf,
                );
            }
        }
        count
    }

    /// C: `Con_DrawDebug`.
    pub fn draw_debug(
        &mut self,
        renderer: &mut dyn Renderer,
        dec: &mut UtfDecoder,
        realtime: f64,
        key_dest: KeyDest,
        developer: bool,
        has_background: bool,
        screen_width: i32,
        screen_height: i32,
        gl_width: i32,
    ) {
        if !developer || has_background {
            return;
        }
        if self.draw_notify && !self.visible() {
            if self.draw_debug_lines(
                renderer,
                dec,
                realtime,
                key_dest,
                screen_width,
                screen_height,
                gl_width,
            ) == 0
            {
                self.draw_notify = false;
            }
        }
    }

    /// C: `Con_DrawSolidConsole` — логика строк реальна, фон/пиксели — Renderer.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_solid_console(
        &mut self,
        renderer: &mut dyn Renderer,
        dec: &mut UtfDecoder,
        frac: f32,
        fill: bool,
        screen_width: i32,
        screen_height: i32,
        black: bool,
        alpha: f32,
        developer: bool,
        progress_active: bool,
        key_dest: KeyDest,
        blink_off: bool,
        build_string: Option<&str>,
    ) {
        let mut lines = (screen_height as f32 * frac) as i32;
        if lines <= 0 {
            return;
        }
        if lines > screen_height {
            lines = screen_height;
        }

        // background
        let y_bg = if fill {
            screen_height as f32
        } else {
            screen_height as f32 * frac
        };
        if y_bg >= 1.0 {
            self.rect = RectF {
                x: 0.0,
                y: y_bg - screen_width as f32 * 3.0 / 4.0,
                w: screen_width as f32,
                h: screen_width as f32 * 3.0 / 4.0,
            };
            let a = if fill {
                255
            } else {
                (255.0 * alpha) as u8
            };
            renderer.draw_background(self.rect, black, a);
        }

        let font = match self.cur_font() {
            Some(f) => *f,
            None => return,
        };
        let utf = self.utf_ctx;
        let table = self.color_table;
        let mut rows = (lines - QCHAR_WIDTH) / QCHAR_WIDTH;
        if rows < 0 {
            rows = 0;
        }

        if developer {
            if let Some(build) = build_string {
                let (string_len, _) = draw_string_len(build.as_bytes(), &font, dec, utf);
                let start = screen_width - string_len;
                draw_generic_string(
                    renderer,
                    &font,
                    start,
                    0,
                    build.as_bytes(),
                    table[7],
                    false,
                    -1,
                    &table,
                    dec,
                    utf,
                );
            }
        }

        self.vislines = lines;
        let mut y = lines - font.char_height() * (if progress_active { 4 } else { 3 });

        if self.display != self.current {
            let start = font.char_width(b' ');
            let mut x = 0i32;
            while x < self.linewidth {
                renderer.draw_character((x + 1) * start, y, b'^', table[1]);
                x += 4;
            }
            y -= font.char_height();
            rows -= 1;
        }

        let mut row = self.display;
        if self.x == 0 {
            row -= 1;
        }
        let mut current_color = 7usize;
        for _ in 0..rows.max(0) {
            if row < 0 {
                break;
            }
            y -= font.char_height();
            // C: y уменьшается пост-декрементом в for-update; первая строка
            // рисуется при текущем y (без сдвига) — ниже поправлено циклом
            // через row/y синхронно, см. примечание в SUMMARY (NEEDS сверки).
            if self.current - row >= self.totallines as i64 {
                row -= 1;
                continue;
            }
            let r = mod_pos(row, self.totallines as i64);
            let base = r * self.linewidth.max(1) as usize;
            let mut start = font.char_width(b' ');
            for col in 0..self.linewidth.max(0) as usize {
                let cell = self.text.get(base + col).copied().unwrap_or(DEFAULT_CELL);
                let ci = ((cell >> 8) & 7) as usize;
                if ci != current_color {
                    current_color = ci;
                }
                start += draw_generic_char(
                    renderer,
                    &font,
                    start,
                    y + font.char_height(),
                    (cell & 0xFF) as i32,
                    table[current_color],
                    dec,
                    utf,
                );
            }
            row -= 1;
        }

        self.draw_input(renderer, dec, key_dest, blink_off);
        renderer.set_color(Rgba::new(255, 255, 255, 255));
    }
}

impl Default for Console {
    fn default() -> Self {
        Console::new()
    }
}

/// C: `Q_atov(s, &v[0], 3)` — разбор `r g b` (числа через пробел).
pub fn parse_atov(s: &str, init: [i32; 3]) -> [i32; 3] {
    let mut out = init;
    for (i, tok) in s.split_whitespace().take(3).enumerate() {
        out[i] = tok.parse::<f64>().unwrap_or(0.0) as i32;
    }
    out
}

/// C: cvar-ы из `Con_Init` (имена/дефолты — для справки вызывающего).
pub const CON_CVARS: [(&str, &str); 13] = [
    ("width", "640"),
    ("height", "480"),
    ("scr_conspeed", "600"),
    ("con_notifytime", "3"),
    ("con_fontsize", "1"),
    ("con_maxfrac", "1"),
    ("con_halffrac", "0.5"),
    ("con_charset", "cp1251"),
    ("con_alpha", "1.0"),
    ("con_black", "0"),
    ("con_fontscale", "1.0"),
    ("con_fontnum", "-1"),
    ("vgui_utf8", "0"),
];

/// Формат строки версии (`Con_DrawVersion`/`Con_DrawSolidConsole`).
pub fn format_build_string(
    protocol: i32,
    version: &str,
    buildnum: i32,
    commit: &str,
    os: &str,
    arch: &str,
    full: bool,
) -> String {
    if full {
        format!(
            "Xash3D FWGS {}/{} build {} {}-{}-{}",
            protocol, version, buildnum, commit, os, arch
        )
    } else {
        format!(
            "v{}/{} build {} {}-{}-{}",
            protocol, version, buildnum, commit, os, arch
        )
    }
}
